//! W4-e14 — FindFrame extra wave 2: the SECOND 15 remaining missing
//! case ids of `NPC.FindFrame` (`NPC.cs:67548-78323`), counted off the
//! ascending census (`ff_missing` — every C# case id whose port has no
//! arm) after the d46-d49 claims. The first 15 (37/43/46/47/48/56/61/
//! 62/63/64/67/69/73/74/83) ride `task/W4-e13-findframe-extra-1`; THIS
//! module implements **84/93/94/101/102/103/116/120/121/137/141/142/148/
//! 149/181** — the Enchanted Sword, the Giant Bat, the Corruptor, the
//! Clinger, the Angler Fish, the Green Jellyfish, the Hungry II, the
//! Chaos Elemental, the Slimer, the Illuminant Bat, the Toxic Sludge,
//! Santa Claus, the two Penguins and the Face Monster
//! (`ID/NPCID.cs:11239-11433`). It is NOT wired: the bridge
//! (`Npc::find_frame_wave_extra2`, `npc.rs`) has zero call sites. The 7
//! tail ids (121/137/141/142/148/149/181) are dispatched LIVE to the
//! verbatim `npc_findframe_extra1` arms, and the 8 head ids (84/93/94/
//! 101/102/103/116/120) are dispatched LIVE to `npc_findframe_low2` via
//! `Npc::find_frame_wave_low2`. Kept as the parity reference only;
//! wiring this module's lookup as-is would double-tick all 15 ids.
//!
//! Shape: the kinds ARE in `NpcKind` (their roster waves landed), but no
//! `find_frame` arm reaches this bridge — the 7 tail ids are claimed by
//! `npc_findframe_extra1` and the 8 head ids by `npc_findframe_low2`. The frame machines stay pure
//! functions over a small [`FrameState`]/[`FrameInput`] pair (the
//! `npc_findframe_a.rs` / `npc_findframe_b.rs` S1-D-3 wave-A/B shape).
//! No RNG is touched (none
//! of these 15 arms draws `Main.rand` — the bat group's dust spawns are
//! types 60/634's, the eye group's is type 23's; the humanoid town pose
//! chain is a frame-only port whose C# dust/emote draws are the
//! documented skip below), so the wiring cannot move a stream.
//!
//! Row convention: the port tracks frame ROW indices, not pixels — the
//! C#'s `num` (the sheet height / `Main.npcFrameCount[type]`,
//! `NPC.cs:67558`) cancels out of every comparison, exactly as in
//! `npc.rs::find_frame`'s existing arms. The per-kind row counts are
//! `Main.npcFrameCount` (`Main.cs:2047-2119`'s 697-entry initializer),
//! counted entry-by-entry in [`FindFrameExtra2Kind::frame_count`] and
//! cross-checked against the port's own `render/entities.rs::
//! NPC_FRAME_COUNT` table.
//!
//! Deliberate skips (recorded in docs/ANALYSIS.md "W4-e14 FindFrame
//! extra wave 2"):
//! * the bat group's type-60 dust (`NPC.cs:75788-75792`) and the
//!   type-634 `Main.rand.Next(10)` dust (`:75793-75799`) — neither is
//!   93/137; the 210/211 double-increment + `vx * 0.2` tilt
//!   (`:75809-75813`) and the 49/51/60/634 `num297--` (`:75817-75820`)
//!   are other kinds' too (93/137 flap the FULL 4 rows every 6 ticks);
//! * the eye group's type-23 dust (`:74955-74961`) and the 660-only
//!   6-tick cadence (`:74994-74997`) — the Slimer 121 rides the SECOND
//!   flip branch (`:74980-74991`, the vx-sign flip + `vx * 0.1` tilt)
//!   because the first list (`:74967`) does not carry 121, and its
//!   `localAI[0]` init (`:74962-74966`) IS carried (the row-2 pin);
//! * the fish group's out-of-slice siblings 55/57/58/241/465/592/607
//!   (`:75129-75136`) — the Angler Fish 102 shares the wet/dry bands;
//! * the jellyfish group's 256 exclusion from the pulse gate
//!   (`:74869` — the list is 63/64/103/242, so 103 pulses on
//!   `ai[1] == 1`);
//! * the humanoid group's town `ai[0]` pose-chain RNG/dust/emote side
//!   effects (`NPC.cs:69879-69893` `ai[0] == 6` dust,
//!   `:70177-70188` partner emote picks, `:69850`/`:69917`/`:69933`/
//!   `:70395-70396` chat bubbles for the 637/638/656 talk pairs — the
//!   port's `npc_findframe_pet` owns those kinds). The full pose chain
//!   (`:69541-70403`) IS carried for 142 (c1177) through
//!   `npc_findframe_mid1::humanoid_town_pose_full` (the
//!   `npc_findframe_extra3`/`extra11` precedent); the walk/idle/air
//!   tail is carried too, with Santa's `ExtraFramesCount[142]` = 9
//!   wrap (`NPCID.cs:4837`, `townNPC = true` `NPC.cs:10831-10844`) vs
//!   the fighters' 0;
//! * the cursed-hammer group's 83/179 siblings (`:75570-75572`) — the
//!   Enchanted Sword 84 shares the spin/bonk arm (179 rides d47).

// `#![allow(dead_code)]` — this module is an unwired parity twin: the
// kinds ARE in `NpcKind`, `find_frame` dispatches the 7 tail ids live to
// `npc_findframe_extra1` and the 8 head ids live to `npc_findframe_low2`;
// the bridge here (`Npc::find_frame_wave_extra2`) has zero call sites.
#![allow(dead_code)]

/// The 15 extra-wave-2 kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameExtra2Kind {
    /// `NPCID.EnchantedSword` = 84 (`NPCID.cs:11239`) — `case 84`
    /// (the 83/179 cursed-hammer group).
    EnchantedSword,
    /// `NPCID.GiantBat` = 93 (`NPCID.cs:11257`) — `case 93` (the
    /// 48/49/51/60/82/… bat/floater group).
    GiantBat,
    /// `NPCID.Corruptor` = 94 (`NPCID.cs:11259`) — `case 94`.
    Corruptor,
    /// `NPCID.Clinger` = 101 (`NPCID.cs:11273`) — `case 101`.
    Clinger,
    /// `NPCID.AnglerFish` = 102 (`NPCID.cs:11275`) — `case 102` (the
    /// 55/57/58/… fish group).
    AnglerFish,
    /// `NPCID.GreenJellyfish` = 103 (`NPCID.cs:11277`) — `case 103`
    /// (the 63/64/242/256 jellyfish group).
    GreenJellyfish,
    /// `NPCID.TheHungryII` = 116 (`NPCID.cs:11303`) — `case 116`.
    TheHungryII,
    /// `NPCID.ChaosElemental` = 120 (`NPCID.cs:11311`) — `case 120`
    /// (the humanoid fighter group).
    ChaosElemental,
    /// `NPCID.Slimer` = 121 (`NPCID.cs:11313`) — `case 121` (the
    /// case-2 eye group).
    Slimer,
    /// `NPCID.IlluminantBat` = 137 (`NPCID.cs:11345`) — `case 137`
    /// (the bat/floater group).
    IlluminantBat,
    /// `NPCID.ToxicSludge` = 141 (`NPCID.cs:11353`) — `case 141`.
    ToxicSludge,
    /// `NPCID.SantaClaus` = 142 (`NPCID.cs:11355`) — `case 142` (the
    /// humanoid TOWN group, `townNPC = true`).
    SantaClaus,
    /// `NPCID.Penguin` = 148 (`NPCID.cs:11367`) — `case 148` (the
    /// 149/168/470 penguin group).
    Penguin,
    /// `NPCID.PenguinBlack` = 149 (`NPCID.cs:11369`) — `case 149`.
    PenguinBlack,
    /// `NPCID.FaceMonster` = 181 (`NPCID.cs:11433`) — `case 181`
    /// (the humanoid fighter group).
    FaceMonster,
}

/// Every kind of this wave, in ascending vanilla-id order (the census
/// order; the strip-sweep witness walks it).
pub const ALL: [FindFrameExtra2Kind; 15] = [
    FindFrameExtra2Kind::EnchantedSword,
    FindFrameExtra2Kind::GiantBat,
    FindFrameExtra2Kind::Corruptor,
    FindFrameExtra2Kind::Clinger,
    FindFrameExtra2Kind::AnglerFish,
    FindFrameExtra2Kind::GreenJellyfish,
    FindFrameExtra2Kind::TheHungryII,
    FindFrameExtra2Kind::ChaosElemental,
    FindFrameExtra2Kind::Slimer,
    FindFrameExtra2Kind::IlluminantBat,
    FindFrameExtra2Kind::ToxicSludge,
    FindFrameExtra2Kind::SantaClaus,
    FindFrameExtra2Kind::Penguin,
    FindFrameExtra2Kind::PenguinBlack,
    FindFrameExtra2Kind::FaceMonster,
];

impl FindFrameExtra2Kind {
    /// The vanilla `NPC.type` (`ID/NPCID.cs`'s const rows).
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::EnchantedSword => 84,
            Self::GiantBat => 93,
            Self::Corruptor => 94,
            Self::Clinger => 101,
            Self::AnglerFish => 102,
            Self::GreenJellyfish => 103,
            Self::TheHungryII => 116,
            Self::ChaosElemental => 120,
            Self::Slimer => 121,
            Self::IlluminantBat => 137,
            Self::ToxicSludge => 141,
            Self::SantaClaus => 142,
            Self::Penguin => 148,
            Self::PenguinBlack => 149,
            Self::FaceMonster => 181,
        }
    }

    /// `Main.npcFrameCount[type]` — the row counts counted entry-by-entry
    /// out of the 697-entry initializer (`Main.cs:2047-2119`; entry
    /// `type` sits on line `2049 + type / 10`, slot `type % 10`),
    /// cross-checked against `render/entities.rs::NPC_FRAME_COUNT`.
    pub fn frame_count(self) -> u32 {
        match self {
            // Main.cs:2057 (entries 80-89): 84 = 6.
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
            // Main.cs:2061 (entries 120-129): 120 = 15, 121 = 4.
            Self::ChaosElemental => 15,
            Self::Slimer => 4,
            // Main.cs:2062 (entries 130-139): 137 = 4.
            Self::IlluminantBat => 4,
            // Main.cs:2063 (entries 140-149): 141 = 3, 142 = 25,
            // 148/149 = 12.
            Self::ToxicSludge => 3,
            Self::SantaClaus => 25,
            Self::Penguin => 12,
            Self::PenguinBlack => 12,
            // Main.cs:2067 (entries 180-189): 181 = 16.
            Self::FaceMonster => 16,
        }
    }
}

/// The vanilla `NPC.type` → extra-wave-2 kind map (all 15 kinds).
/// DEAD SEAM: no production caller. The 7 tail ids
/// (121/137/141/142/148/149/181) are dispatched LIVE to the verbatim
/// `npc_findframe_extra1` arms, and the 8 head ids (84/93/94/101/102/
/// 103/116/120) are dispatched LIVE to `npc_findframe_low2`
/// (`Npc::find_frame_wave_low2`), so wiring this lookup as-is would
/// double-tick them. Kept only as the parity reference the module
/// witnesses pin.
pub fn find_frame_kind_for_cs_id(cs_id: u16) -> Option<FindFrameExtra2Kind> {
    Some(match cs_id {
        84 => FindFrameExtra2Kind::EnchantedSword,
        93 => FindFrameExtra2Kind::GiantBat,
        94 => FindFrameExtra2Kind::Corruptor,
        101 => FindFrameExtra2Kind::Clinger,
        102 => FindFrameExtra2Kind::AnglerFish,
        103 => FindFrameExtra2Kind::GreenJellyfish,
        116 => FindFrameExtra2Kind::TheHungryII,
        120 => FindFrameExtra2Kind::ChaosElemental,
        121 => FindFrameExtra2Kind::Slimer,
        137 => FindFrameExtra2Kind::IlluminantBat,
        141 => FindFrameExtra2Kind::ToxicSludge,
        142 => FindFrameExtra2Kind::SantaClaus,
        148 => FindFrameExtra2Kind::Penguin,
        149 => FindFrameExtra2Kind::PenguinBlack,
        181 => FindFrameExtra2Kind::FaceMonster,
        _ => return None,
    })
}

/// The `NPC` fields `FindFrame` reads/writes for these arms:
/// `frame.Y / num` (the row), `frameCounter`, `spriteDirection`,
/// `rotation`, and `localAI[0]` (the Slimer's one-shot init writes it,
/// `NPC.cs:74962-74966`; the penguin group reads it as the colour bank,
/// `:77350-77361` — the same single NPC field the extra-1 twin reads off
/// `FrameState`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    /// `frame.Y / num` — the sheet row.
    pub row: u32,
    /// `NPC.frameCounter` (a C# `double`, `NPC.cs:6499`).
    pub counter: f64,
    /// `NPC.spriteDirection` (+/-1).
    pub sprite_dir: i32,
    /// `NPC.rotation`.
    pub rotation: f32,
    /// `NPC.localAI[0]` — the Slimer init latch / the penguin colour
    /// bank (the d48 `FrameState::local_ai0` precedent).
    pub local_ai0: f32,
}

/// The per-tick inputs the arms read: `velocity`, `direction`, the `ai`
/// slots, `localAI[0]` (the penguin bank, as a direct-caller fallback —
/// see the arm) and `wet` (the fish group's swim/flop split,
/// `NPC.cs:75139`).
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub vx: f32,
    pub vy: f32,
    /// `Entity.direction` (+/-1; 0 leaves `spriteDirection` alone in
    /// the arms that gate on `direction == 1` / `== -1`, but the
    /// unconditional-copy arms write it verbatim).
    pub direction: i32,
    pub ai: [f32; 4],
    /// `NPC.localAI[0]` — the penguin group's +3/+6/+9 colour bank
    /// (`NPC.cs:77350-77361`). The machine prefers `FrameState::local_ai0`
    /// (the C# field, the extra-1 twin's operand) and only falls back to
    /// this feed for callers that seed it alone; every other arm ignores
    /// both.
    pub local_ai0: f32,
    /// `Entity.wet` — the fish group's swim bands (`NPC.cs:75139`).
    pub wet: bool,
}

impl Default for FrameInput {
    fn default() -> Self {
        Self {
            vx: 0.0,
            vy: 0.0,
            direction: 1,
            ai: [0.0; 4],
            local_ai0: 0.0,
            wet: false,
        }
    }
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the extra-wave-2 kinds — one
/// tick.
pub fn find_frame_extra2(kind: FindFrameExtra2Kind, s: &mut FrameState, i: &FrameInput) {
    find_frame_extra2_with(kind, s, i, &crate::npc_findframe_extra3::FrameEnv::default());
}

/// `NPC.FindFrame` for the extra-wave-2 kinds with the humanoid-group
/// environment supplied (`Main.netMode` for the CanTalk 3/4 and 16/17
/// ladders and the pre-resolved `Main.rand.Next(20) == 0` roll of the
/// `ai[0] == 11` hold, `NPC.cs:69840`; the `find_frame_extra3_with`
/// shape). Audit 4 c12071.
pub fn find_frame_extra2_with(
    kind: FindFrameExtra2Kind,
    s: &mut FrameState,
    i: &FrameInput,
    env: &crate::npc_findframe_extra3::FrameEnv,
) {
    let count = kind.frame_count();
    match kind {
        // `case 83 : case 84 : case 179` (`NPC.cs:75570-75589`): the
        // cursed-hammer spin — `ai[0] == 2` (the bonked state) pins
        // row 0 and zeroes the counter; else the 4-tick counter walks
        // the strip and wraps at the frame count. The wrap check sits
        // INSIDE the step branch (the C#'s nesting), not after it.
        FindFrameExtra2Kind::EnchantedSword => {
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
        // `case 93` / `case 137` in the bat/floater group
        // (`NPC.cs:75772-75835`, shared with 48/49/51/60/82/182/210/
        // 211/253/316/634/662/664): the spriteDirection rides the
        // velocity's sign (0 leaves it alone), the tilt is
        // `rotation = vx * 0.1`, and the flap steps every 6 ticks
        // (`num296` = 6 — the 5 is type 48's, `:75821-75824`) over the
        // FULL 4 rows (`num297` — the `--` list 49/51/60/634
        // `:75817-75820` carries neither 93 nor 137). The 60/634 dust
        // spawns and the 210/211 double-increment are other kinds'.
        FindFrameExtra2Kind::GiantBat | FindFrameExtra2Kind::IlluminantBat => {
            // `:75800-75807`.
            if i.vx > 0.0 {
                s.sprite_dir = 1;
            }
            if i.vx < 0.0 {
                s.sprite_dir = -1;
            }
            // `:75808`.
            s.rotation = i.vx * 0.1;
            // `:75814` (the single increment — 210/211's extra one at
            // `:75809-75813` is not this group's).
            s.counter += 1.0;
            // `:75825-75829`.
            if s.counter >= 6.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            // `:75830-75833`.
            if s.row >= count {
                s.row = 0;
            }
        }
        // `case 94` (`NPC.cs:77895-77917`): the Corruptor's four-band
        // float — <6 row 0, <12 row 1, <18 row 2, else row 1 (the tail
        // writes `num`, NOT `num * 3` — the 3-row sheet's middle row
        // rides the long tail) with the counter resetting at >= 23.
        FindFrameExtra2Kind::Corruptor => {
            s.counter += 1.0;
            if s.counter < 6.0 {
                // `:77897-77901`.
                s.row = 0;
            } else if s.counter < 12.0 {
                // `:77902-77906`.
                s.row = 1;
            } else if s.counter < 18.0 {
                // `:77907-77911`.
                s.row = 2;
            } else {
                // `:77912-77916` — the tail holds row 1.
                s.row = 1;
                if s.counter >= 23.0 {
                    s.counter = 0.0;
                }
            }
        }
        // `case 101` (`NPC.cs:75968-75979`): the Clinger's +2 stride —
        // the >6 counter steps TWO rows, and the `> num * 2` wrap
        // fires on row 4 (4 > 2), so the 5-row sheet only ever shows
        // rows 0 and 2 (row 4 is written then immediately wrapped —
        // the vanilla quirk kept verbatim).
        FindFrameExtra2Kind::Clinger => {
            s.counter += 1.0;
            // `:75970-75974`.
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
        // UNCONDITIONALLY, then the wet/dry split — wet rides the
        // <6/<12/<18/<24 bands over rows 0/1/2/3 (the >= 24 tail
        // zeroes the counter and HOLDS the row), dry rides <6/<12 over
        // rows 4/5 (the >= 12 tail likewise holds).
        FindFrameExtra2Kind::AnglerFish => {
            // `:75137-75138`.
            s.sprite_dir = i.direction;
            s.counter += 1.0;
            if i.wet {
                // `:75139-75161`.
                if s.counter < 6.0 {
                    s.row = 0;
                } else if s.counter < 12.0 {
                    s.row = 1;
                } else if s.counter < 18.0 {
                    s.row = 2;
                } else if s.counter < 24.0 {
                    s.row = 3;
                } else {
                    // `:75157-75160` — the row holds.
                    s.counter = 0.0;
                }
            } else if s.counter < 6.0 {
                // `:75162-75165`.
                s.row = 4;
            } else if s.counter < 12.0 {
                // `:75166-75169`.
                s.row = 5;
            } else {
                // `:75170-75173` — the row holds.
                s.counter = 0.0;
            }
        }
        // `case 103` in the jellyfish group (`NPC.cs:74864-74908`,
        // shared with 63/64/242/256): the pulse gate
        // (`(type 63/64/103/242) && ai[1] == 1`, `:74869` — 103 IS in
        // the list, 256 is not) cycles rows 4..6 on the >4 counter
        // with BOTH clamps (the first pulse tick lifts any row into
        // the band) and RETURNS early; else the idle bands <6/<12/<18
        // over rows 0/1/2 with the row-3 tail resetting at >= 23.
        FindFrameExtra2Kind::GreenJellyfish => {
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
            } else if s.counter < 12.0 {
                s.row = 1;
            } else if s.counter < 18.0 {
                s.row = 2;
            } else {
                s.row = 3;
                if s.counter >= 23.0 {
                    s.counter = 0.0;
                }
            }
        }
        // `case 116` (`NPC.cs:75039-75060`): the Hungry II aims by
        // velocity — vx > 0 flips +1 and tilts `atan2(vy, vx)`, vx < 0
        // flips -1 and adds the literal `3.14f` (not PI); vx == 0
        // freezes both. The 5-tick strip walks the 6 rows and wraps
        // at the frame count (the wrap sits AFTER the step, outside
        // it — unlike the cursed-hammer group's nesting).
        FindFrameExtra2Kind::TheHungryII => {
            // `:75040-75049`.
            // A02-0133 / `NPC.cs:75043`: `(float)Math.Atan2(vy, vx)` is
            // the double atan2 rounded to f32, not `f32::atan2`.
            if i.vx > 0.0 {
                s.sprite_dir = 1;
                s.rotation = (i.vy as f64).atan2(i.vx as f64) as f32;
            }
            if i.vx < 0.0 {
                s.sprite_dir = -1;
                // The original adds the literal `3.14f`, not PI.
                s.rotation = (i.vy as f64).atan2(i.vx as f64) as f32 + 3.14;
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
        // `case 120` / `case 181` in the humanoid-group case list
        // (`NPC.cs:69422-69508`) → the shared fighter walk
        // (`NPC.cs:69513-70571`) via the wave-B keep-one helper.
        // Neither is `isLikeATownNPC` (`NPC.cs:6887-6897` — only 453 +
        // the town flag; 120's SetDefaults `:10493-10505` and 181's
        // `:11332-11355` set no townNPC), so `num57` = 0 and the walk
        // wraps at the FULL `npcFrameCount`; neither is a town slime,
        // so `num108` = 6 and `num109` = row 2. The Chaos Elemental
        // (120) IS in the airborne pin list (`:70562`) → row 0; the
        // Face Monster (181) is not → the group's row 1. Neither is
        // the 140/489 idle-row-1 pair (`:70425`).
        FindFrameExtra2Kind::ChaosElemental | FindFrameExtra2Kind::FaceMonster => {
            let air_row0 = kind == FindFrameExtra2Kind::ChaosElemental;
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
        // `case 121` in the eye group (`NPC.cs:74942-75008`, shared
        // with 2/23/169/190-194/317/318/660): the Slimer's one-shot
        // `localAI[0]` init (`:74962-74966` — while 0, latch 1 and pin
        // row 2) IS carried; the FIRST flip list (`:74967`) does not
        // carry 121, so the SECOND branch (`:74980-74991`) fires —
        // the vx-sign flip (no rotation atan2) + the `vx * 0.1` tilt.
        // The 8-tick strip (`num142` = 8 — the 6 is type 660's,
        // `:74994-74997`) walks the 4 rows. The type-23 dust is
        // another kind's.
        FindFrameExtra2Kind::Slimer => {
            // `:74962-74966`.
            if s.local_ai0 == 0.0 {
                s.local_ai0 = 1.0;
                s.row = 2;
            }
            // `:74980-74991` — the second flip branch.
            if i.vx > 0.0 {
                s.sprite_dir = 1;
            }
            if i.vx < 0.0 {
                s.sprite_dir = -1;
            }
            s.rotation = i.vx * 0.1;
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
        // `case 141` (`NPC.cs:73925-73942`): the Toxic Sludge flips
        // `spriteDirection = direction` UNCONDITIONALLY (no ground
        // gate), the air pins row 2, and the grounded 8-tick counter
        // walks rows 0/1 with the `> num` wrap (row > 1 → 0).
        FindFrameExtra2Kind::ToxicSludge => {
            // `:73926`.
            s.sprite_dir = i.direction;
            if i.vy != 0.0 {
                // `:73927-73931`.
                s.row = 2;
            } else {
                // `:73932-73941`.
                s.counter += 1.0;
                if s.counter >= 8.0 {
                    s.row += 1;
                    s.counter = 0.0;
                }
                if s.row > 1 {
                    s.row = 0;
                }
            }
        }
        // `case 142` in the humanoid-group case list
        // (`NPC.cs:69447`) → the shared TOWN walk
        // (`NPC.cs:69513-70571`). Santa IS `isLikeATownNPC`
        // (`townNPC = true`, `NPC.cs:10831-10844`, aiStyle 7), so
        // `num59` = `ExtraFramesCount[142]` = 9 (`NPCID.cs:4837`) and
        // the walk band wraps at row 25 - 9 = 16 (rows 2..15). He is
        // not a town slime (`num111` = 6, `num112` = row 2), not the
        // 140/489 idle-row-1 pair (idle snaps to row 0), and NOT in the
        // `:70562` air pin list (the air holds row 1). The full town
        // `ai[0]` pose chain (`NPC.cs:69541-70403`, c1177) is carried
        // through `npc_findframe_mid1::humanoid_town_pose_full`:
        // `num60` = 25 - AttackFrameCount[142] 4 = 21
        // (`NPCID.cs:4839`), AttackTime[142] = 34 (`NPCID.cs:4851`) and
        // `CanTalk` true (`isLikeATownNPC && aiStyle == 7 &&
        // velocity.Y == 0 && !IsTownPet[142]`, `NPC.cs:6664-6674`). The
        // RNG/dust/emote side effects are the frame-only skip (the
        // `npc_findframe_extra3`/`extra11` precedent).
        FindFrameExtra2Kind::SantaClaus => {
            if i.vy == 0.0 {
                // `:69528-69535` — only direction +/-1 writes.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                if let Some((row, counter)) =
                    crate::npc_findframe_mid1::humanoid_town_pose_full(
                        i.ai[0],
                        i.ai[1],
                        i.ai[2],
                        s.row,
                        s.counter,
                        count,
                        4,
                        34,
                        true,
                        env,
                    )
                {
                    s.row = row;
                    s.counter = counter;
                } else if i.vx == 0.0 {
                    // `:70430-70434`.
                    s.row = 0;
                    s.counter = 0.0;
                } else {
                    // `:70436-70499` — num111 = 6, num112 = row 2.
                    if s.row < 2 {
                        s.row = 2;
                    }
                    s.counter += (i.vx.abs() * 2.0) as f64;
                    s.counter += 1.0;
                    if s.counter > 6.0 {
                        s.row += 1;
                        s.counter = 0.0;
                    }
                    // `:70496-70499` — the ExtraFramesCount-9 wrap.
                    if s.row >= count - 9 {
                        s.row = 2;
                    }
                }
            } else {
                // `:70557-70561` — the group's air row 1 (142 is not
                // in the `:70562` pin list).
                s.counter = 0.0;
                s.row = 1;
            }
        }
        // `case 148 : case 149` in the penguin group
        // (`NPC.cs:77344-77409`, shared with 168/470): the
        // `localAI[0]` 2/3/4 colour bank
        // offsets EVERY row write +3/+6/+9 (`num42`, `:77349-77362`).
        // The grounded flip writes only on direction ±1; the idle
        // snaps to the bank's row 0 and zeroes the counter; the walk
        // rides the |vx| accumulator's <6/<12/<15 bands over rows
        // 0/1/2 (the >= 15 tail zeroes the counter and HOLDS row 2 —
        // the walker-band row-hold quirk); both air arms write row 2
        // + bank and zero the counter. The two penguins share ONE
        // machine (the C# groups the cases; the 168 CorruptPenguin
        // rides d47's slice, the 470 ViciousPenguin a later wave).
        FindFrameExtra2Kind::Penguin | FindFrameExtra2Kind::PenguinBlack => {
            // `:77349-77362` — num42, the colour bank. The C# reads the
            // single `NPC.localAI[0]` field, which is the `FrameState`
            // operand here (the extra-1 twin reads the same field); the
            // W4-g7 bridge seeds both operands from that one field, so
            // either feed resolves and direct callers that seed only
            // `FrameInput::local_ai0` keep working.
            let bank_src = if s.local_ai0 != 0.0 {
                s.local_ai0
            } else {
                i.local_ai0
            };
            let bank: u32 = if bank_src == 2.0 {
                3
            } else if bank_src == 3.0 {
                6
            } else if bank_src == 4.0 {
                9
            } else {
                0
            };
            if i.vy == 0.0 {
                // `:77363-77372`.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                if i.vx == 0.0 {
                    // `:77373-77377`.
                    s.row = bank;
                    s.counter = 0.0;
                } else {
                    // `:77379-77396`.
                    s.counter += (i.vx.abs() * 1.0) as f64;
                    if s.counter < 6.0 {
                        s.row = bank;
                    } else if s.counter < 12.0 {
                        s.row = 1 + bank;
                    } else if s.counter < 15.0 {
                        s.row = 2 + bank;
                    } else {
                        // `:77395-77396` — the tail holds row 2.
                        s.counter = 0.0;
                        s.row = 2 + bank;
                    }
                }
            } else {
                // `:77398-77407` — both vy-sign arms write the same
                // row 2 + bank.
                s.counter = 0.0;
                s.row = 2 + bank;
            }
        }
        // All 15 kinds are armed — no fall-through remains.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(vx: f32, vy: f32) -> FrameInput {
        FrameInput { vx, vy, ..Default::default() }
    }

    fn rows_over(kind: FindFrameExtra2Kind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_extra2(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The vanilla-id map covers all 15 wave-2 kinds (round-trip), and
    /// rejects an id outside the wave.
    #[test]
    fn w4_e14_the_cs_id_map_covers_all_fifteen_kinds() {
        for kind in ALL {
            assert_eq!(
                find_frame_kind_for_cs_id(kind.vanilla_type() as u16),
                Some(kind),
                "{kind:?} cs_id map"
            );
        }
        assert_eq!(find_frame_kind_for_cs_id(83), None, "83 belongs to extra-1");
    }

    /// The 15 `Main.npcFrameCount` rows, counted entry-by-entry out of
    /// the `Main.cs:2047` initializer and cross-checked against the
    /// port's `NPC_FRAME_COUNT` table.
    #[test]
    fn w4_e14_the_frame_counts_match_the_vanilla_table() {
        for kind in ALL {
            assert_eq!(
                kind.frame_count(),
                crate::render::entities::npc_rows(kind.vanilla_type() as u16),
                "{} ({})",
                kind.vanilla_type(),
                kind.frame_count()
            );
        }
    }

    /// `NPC.cs:75570-75589`: the Enchanted Sword spins every 4 ticks
    /// over its 6 rows; `ai[0] == 2` (the bonk) pins row 0 + counter 0.
    #[test]
    fn w4_e14_the_enchanted_sword_spins_and_bonks() {
        let rows = rows_over(FindFrameExtra2Kind::EnchantedSword, input(0.0, 0.0), 24);
        assert_eq!(&rows[..8], &[0, 0, 0, 1, 1, 1, 1, 2]);
        assert_eq!(rows[23], 0, "the wrap past row 5 lands back on 0");
        let mut s = FrameState { row: 3, counter: 2.0, ..Default::default() };
        let i = FrameInput { ai: [2.0, 0.0, 0.0, 0.0], ..Default::default() };
        find_frame_extra2(FindFrameExtra2Kind::EnchantedSword, &mut s, &i);
        assert_eq!((s.row, s.counter), (0, 0.0), "the bonk pins row 0");
    }

    /// `NPC.cs:75772-75835`: the Giant/Illuminant bats flap every 6
    /// ticks over the FULL 4 rows (no `num292--`), tilt `vx * 0.1`,
    /// and freeze the flip at `vx == 0`.
    #[test]
    fn w4_e14_the_bats_flap_six_ticks_over_four_rows() {
        for kind in [FindFrameExtra2Kind::GiantBat, FindFrameExtra2Kind::IlluminantBat] {
            let rows = rows_over(kind, input(1.0, 0.0), 24);
            assert_eq!(&rows[..7], &[0, 0, 0, 0, 0, 1, 1]);
            assert_eq!(rows[23], 0, "the 4-row strip wraps");
            let mut s = FrameState { sprite_dir: -1, ..Default::default() };
            find_frame_extra2(kind, &mut s, &input(0.0, 0.0));
            assert_eq!(s.sprite_dir, -1, "vx == 0 leaves the flip alone");
            assert_eq!(s.rotation, 0.0);
            find_frame_extra2(kind, &mut s, &input(-2.0, 0.0));
            assert_eq!(s.sprite_dir, -1);
            assert_eq!(s.rotation, -2.0 * 0.1);
        }
    }

    /// `NPC.cs:77895-77917`: the Corruptor's bands 0/1/2 then the
    /// row-1 tail (NOT row 3), the counter resetting at 23.
    #[test]
    fn w4_e14_the_corruptor_floats_the_row_one_tail() {
        let rows = rows_over(FindFrameExtra2Kind::Corruptor, input(0.0, 0.0), 23);
        assert_eq!(rows[0], 0);
        assert_eq!(rows[5], 1, "tick 6 enters the <12 band");
        assert_eq!(rows[11], 2, "tick 12 enters the <18 band");
        assert_eq!(rows[17], 1, "tick 18 enters the row-1 tail");
        assert_eq!(rows[22], 1, "the tail holds row 1 through tick 23");
        let mut s = FrameState::default();
        let i = input(0.0, 0.0);
        for _ in 0..23 {
            find_frame_extra2(FindFrameExtra2Kind::Corruptor, &mut s, &i);
        }
        assert_eq!(s.counter, 0.0, "the >= 23 reset fires on tick 23");
    }

    /// `NPC.cs:75968-75979`: the Clinger's +2 stride only ever shows
    /// rows 0 and 2 — row 4 is written then wrapped by `> 2`.
    #[test]
    fn w4_e14_the_clinger_strides_two_and_wraps_past_two() {
        let rows = rows_over(FindFrameExtra2Kind::Clinger, input(0.0, 0.0), 21);
        assert_eq!(&rows[..8], &[0, 0, 0, 0, 0, 0, 2, 2]);
        assert_eq!(rows[13], 0, "the second stride writes 4 then wraps to 0");
        assert!(rows.iter().all(|&r| r == 0 || r == 2), "rows 1/3/4 never ride: {rows:?}");
    }

    /// `NPC.cs:75129-75174`: the Angler Fish swims rows 0..3 wet and
    /// flops rows 4/5 dry; both tails zero the counter and HOLD the
    /// row; the flip copies `direction` unconditionally (even 0).
    #[test]
    fn w4_e14_the_angler_fish_swims_wet_and_flops_dry() {
        let wet = FrameInput { wet: true, ..input(0.0, 0.0) };
        let rows = rows_over(FindFrameExtra2Kind::AnglerFish, wet, 24);
        assert_eq!(rows[0], 0);
        assert_eq!(rows[5], 1);
        assert_eq!(rows[11], 2);
        assert_eq!(rows[17], 3);
        assert_eq!(rows[23], 3, "the >= 24 tail holds row 3");
        let dry = rows_over(FindFrameExtra2Kind::AnglerFish, input(0.0, 0.0), 12);
        assert_eq!(dry[0], 4);
        assert_eq!(dry[5], 5);
        assert_eq!(dry[11], 5, "the >= 12 tail holds row 5");
        let mut s = FrameState { sprite_dir: 1, ..Default::default() };
        let i = FrameInput { direction: 0, ..Default::default() };
        find_frame_extra2(FindFrameExtra2Kind::AnglerFish, &mut s, &i);
        assert_eq!(s.sprite_dir, 0, "the unconditional copy writes direction 0");
    }

    /// `NPC.cs:74864-74908`: the Green Jellyfish pulses rows 4..6 on
    /// `ai[1] == 1` (both clamps lift the first tick into the band,
    /// early return) and idles the 0/1/2/3 bands otherwise.
    #[test]
    fn w4_e14_the_green_jellyfish_pulses_and_idles() {
        let pulse = FrameInput { ai: [0.0, 1.0, 0.0, 0.0], ..input(0.0, 0.0) };
        let rows = rows_over(FindFrameExtra2Kind::GreenJellyfish, pulse, 15);
        assert_eq!(rows[0], 4, "the low clamp lifts row 0 into the band");
        assert_eq!(&rows[..6], &[4, 4, 4, 4, 5, 5]);
        assert_eq!(rows[14], 4, "the >6 wrap returns to row 4");
        let idle = rows_over(FindFrameExtra2Kind::GreenJellyfish, input(0.0, 0.0), 23);
        assert_eq!(idle[0], 0);
        assert_eq!(idle[5], 1);
        assert_eq!(idle[11], 2);
        assert_eq!(idle[17], 3);
        assert_eq!(idle[22], 3, "the >= 23 reset tick still shows row 3");
    }

    /// `NPC.cs:75039-75060`: the Hungry II aims by velocity (the
    /// literal 3.14f left-tilt), freezes at vx == 0, and flaps every
    /// 5 ticks over its 6 rows.
    #[test]
    fn w4_e14_the_hungry_two_aims_and_flaps_five_ticks() {
        let rows = rows_over(FindFrameExtra2Kind::TheHungryII, input(1.0, 0.0), 30);
        assert_eq!(&rows[..6], &[0, 0, 0, 0, 1, 1]);
        assert_eq!(rows[29], 0, "the 6-row strip wraps");
        let mut s = FrameState { sprite_dir: -1, rotation: 9.0, ..Default::default() };
        find_frame_extra2(FindFrameExtra2Kind::TheHungryII, &mut s, &input(0.0, 0.0));
        assert_eq!((s.sprite_dir, s.rotation), (-1, 9.0), "vx == 0 freezes both");
        find_frame_extra2(FindFrameExtra2Kind::TheHungryII, &mut s, &input(-1.0, 0.0));
        assert_eq!(s.sprite_dir, -1);
        assert_eq!(
            s.rotation,
            (0.0f64).atan2(-1.0) as f32 + 3.14,
            "the literal 3.14f, not PI"
        );
        find_frame_extra2(FindFrameExtra2Kind::TheHungryII, &mut s, &input(2.0, 1.0));
        assert_eq!(s.sprite_dir, 1);
        assert_eq!(s.rotation, (1.0f64).atan2(2.0) as f32);
    }

    /// A02-0133 / `NPC.cs:75043,75048`: the Hungry II aim is
    /// `(float)Math.Atan2(vy, vx)` — double atan2 rounded to f32, not
    /// `f32::atan2` (one ulp apart on e.g. vy 8.03 / vx 131.35).
    #[test]
    fn a02_0133_hungry_two_aim_uses_f64_atan2() {
        let pairs = [
            (1.0f32, 2.0f32),
            (-3.0, 4.0),
            (0.25, -7.5),
            (-1.0, 1.0),
            (8.03, 131.35),
            (0.0, -1.0),
        ];
        for (vy, vx) in pairs {
            let mut s = FrameState::default();
            find_frame_extra2(FindFrameExtra2Kind::TheHungryII, &mut s, &input(vx, vy));
            let want = (vy as f64).atan2(vx as f64) as f32;
            let want = if vx < 0.0 { want + 3.14 } else { want };
            assert_eq!(s.rotation.to_bits(), want.to_bits(), "vy {vy}, vx {vx}");
        }
        // The discriminating pair: f32::atan2(8.03, 131.35) is one ulp
        // below the double-rounded value.
        assert_ne!(
            8.03f32.atan2(131.35).to_bits(),
            ((8.03f64).atan2(131.35) as f32).to_bits(),
            "the pair must distinguish f32 and f64 atan2"
        );
    }

    /// `NPC.cs:69422-70570` via the wave-B helper: the Chaos Elemental
    /// walks rows 2..14 (15 rows, num57 = 0), idles row 0, and pins
    /// row 0 in the air (the `:70562` list); the Face Monster keeps
    /// the group's air row 1 and walks rows 2..15 (16 rows).
    #[test]
    fn w4_e14_the_humanoid_fighters_walk_and_air_split() {
        let walk = input(2.0, 0.0);
        let rows = rows_over(FindFrameExtra2Kind::ChaosElemental, walk, 60);
        assert!(rows.iter().all(|&r| (2..15).contains(&r)), "the wrap band 2..14: {rows:?}");
        let idle = rows_over(FindFrameExtra2Kind::ChaosElemental, input(0.0, 0.0), 3);
        assert_eq!(idle, vec![0, 0, 0]);
        let air = rows_over(FindFrameExtra2Kind::ChaosElemental, input(0.0, 1.0), 3);
        assert_eq!(air, vec![0, 0, 0], "120 IS in the :70562 pin list");
        let fm_air = rows_over(FindFrameExtra2Kind::FaceMonster, input(0.0, 1.0), 3);
        assert_eq!(fm_air, vec![1, 1, 1], "181 is NOT in the pin list");
        let fm_rows = rows_over(FindFrameExtra2Kind::FaceMonster, walk, 80);
        assert!(fm_rows.iter().all(|&r| (2..16).contains(&r)), "the wrap band 2..15: {fm_rows:?}");
        // The grounded flip writes only on direction +/-1.
        let mut s = FrameState { sprite_dir: 1, ..Default::default() };
        let i = FrameInput { direction: 0, vx: 1.0, ..Default::default() };
        find_frame_extra2(FindFrameExtra2Kind::FaceMonster, &mut s, &i);
        assert_eq!(s.sprite_dir, 1, "direction 0 leaves the flip alone");
    }

    /// `NPC.cs:74942-75007`: the Slimer's one-shot localAI[0] init
    /// pins row 2 on the first tick, then the SECOND flip branch
    /// (vx-sign + vx*0.1 tilt, no atan2) and the 8-tick 4-row strip.
    #[test]
    fn w4_e14_the_slimer_latches_and_tilts() {
        let mut s = FrameState::default();
        let i = input(1.0, 0.0);
        find_frame_extra2(FindFrameExtra2Kind::Slimer, &mut s, &i);
        assert_eq!((s.local_ai0, s.row), (1.0, 2), "the init latches and pins row 2");
        assert_eq!(s.sprite_dir, 1);
        assert_eq!(s.rotation, 0.1, "the vx * 0.1 tilt, not atan2");
        // The latch never re-fires; the strip walks on.
        let mut rows = Vec::new();
        for _ in 0..32 {
            find_frame_extra2(FindFrameExtra2Kind::Slimer, &mut s, &i);
            rows.push(s.row);
        }
        assert_eq!(s.local_ai0, 1.0);
        assert_eq!(&rows[..8], &[2, 2, 2, 2, 2, 2, 3, 3], "the step lands 7 ticks after the init tick");
        assert!(rows.iter().all(|&r| r < 4));
        // vx == 0 leaves the flip alone but still writes the 0 tilt.
        let mut t = FrameState { sprite_dir: -1, local_ai0: 1.0, ..Default::default() };
        find_frame_extra2(FindFrameExtra2Kind::Slimer, &mut t, &input(0.0, 0.0));
        assert_eq!(t.sprite_dir, -1);
        assert_eq!(t.rotation, 0.0);
    }

    /// `NPC.cs:73925-73942`: the Toxic Sludge flips unconditionally,
    /// pins row 2 in the air, and walks rows 0/1 every 8 ticks on the
    /// ground (the > num wrap).
    #[test]
    fn w4_e14_the_toxic_sludge_walks_two_rows() {
        let rows = rows_over(FindFrameExtra2Kind::ToxicSludge, input(0.0, 0.0), 16);
        assert_eq!(&rows[..9], &[0, 0, 0, 0, 0, 0, 0, 1, 1]);
        assert_eq!(rows[15], 0, "the > 1 wrap lands back on 0");
        let air = rows_over(FindFrameExtra2Kind::ToxicSludge, input(0.0, -1.0), 3);
        assert_eq!(air, vec![2, 2, 2]);
        let mut s = FrameState { sprite_dir: 1, ..Default::default() };
        let i = FrameInput { direction: 0, ..Default::default() };
        find_frame_extra2(FindFrameExtra2Kind::ToxicSludge, &mut s, &i);
        assert_eq!(s.sprite_dir, 0, "the unconditional copy writes direction 0");
    }

    /// `NPC.cs:69513-70565`: Santa's town walk wraps at row 16
    /// (25 - ExtraFramesCount 9), idles row 0, and holds row 1 in the
    /// air (not in the `:70562` pin list).
    #[test]
    fn w4_e14_santa_walks_the_extra_frames_band() {
        let rows = rows_over(FindFrameExtra2Kind::SantaClaus, input(2.0, 0.0), 80);
        assert!(rows.iter().all(|&r| (2..16).contains(&r)), "the wrap band 2..15: {rows:?}");
        let idle = rows_over(FindFrameExtra2Kind::SantaClaus, input(0.0, 0.0), 3);
        assert_eq!(idle, vec![0, 0, 0]);
        let air = rows_over(FindFrameExtra2Kind::SantaClaus, input(0.0, 1.0), 3);
        assert_eq!(air, vec![1, 1, 1]);
        // The first walk tick lifts row 0 into the band, THEN steps
        // (the C# order :70487-70495 — the lift precedes the >6 step).
        let mut s = FrameState::default();
        find_frame_extra2(FindFrameExtra2Kind::SantaClaus, &mut s, &input(3.0, 0.0));
        assert_eq!(s.row, 3, "|3|*2+1 = 7 > 6 lifts to 2 then steps to 3 on tick 1");
        assert_eq!(s.counter, 0.0);
    }

    /// S12 c1177 — Santa's (142) full town pose chain
    /// (`NPC.cs:69541-70403`, `num60` = 25 − AttackFrameCount[142] 4 =
    /// 21, AttackTime[142] = 34): 2/5/6/7/9/10/12/14/15/18/24/25/1001
    /// and the CanTalk 3/4 + 16/17 tables write their C# rows.
    #[test]
    fn w4_e14_santa_town_pose_chain_covers_the_ai0_states() {
        let pose = |ai0: f32, ai1: f32, ai2: f32| FrameInput {
            ai: [ai0, ai1, ai2, 0.0],
            ..input(0.0, 0.0)
        };
        let tick = |s: &mut FrameState, i: FrameInput| {
            find_frame_extra2(FindFrameExtra2Kind::SantaClaus, s, &i);
        };

        // ai[0] == 20..=22 (`:69559-69796`): the row + counter hold.
        for ai0 in [20.0f32, 21.0, 22.0] {
            let mut s = FrameState { row: 7, counter: 2.0, ..Default::default() };
            tick(&mut s, pose(ai0, 0.0, 0.0));
            assert_eq!((s.row, s.counter), (7, 2.0), "ai0 {ai0} holds");
        }
        // ai[0] == 2 (`:69797-69815`): the 40-tick bow toggle.
        let mut s = FrameState { row: 0, counter: 39.0, ..Default::default() };
        tick(&mut s, pose(2.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (20, 0.0), "40 ticks -> num60 - 1");
        // ai[0] == 5 (`:69858-69866`): seat row num60 - 3 = 18.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(5.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (18, 0.0));
        // ai[0] == 6 (`:69867-69899`): wave table at counter 16.
        let mut s = FrameState { row: 17, counter: 15.0, ..Default::default() };
        tick(&mut s, pose(6.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (17, 16.0), "counter 16 -> num60 - 4");
        // ai[0] == 7 (`:69900-69940`): 16/17 blink pair.
        let mut s = FrameState { row: 0, counter: 15.0, ..Default::default() };
        tick(&mut s, pose(7.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 16.0), "emote tick stays 0");
        tick(&mut s, pose(7.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (19, 17.0), "17 % 16 < 8 -> num60 - 2");
        // ai[0] == 9 (`:69941-69962`): ai[1] < 16 pins num60 - 5.
        let mut s = FrameState { row: 0, counter: 4.0, ..Default::default() };
        tick(&mut s, pose(9.0, 12.0, 0.0));
        assert_eq!((s.row, s.counter), (16, 5.0));
        // ai[0] == 10 (`:69997-70017`): [10,16) -> num60.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(10.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (21, 10.0));
        // ai[0] == 12 (`:70048-70060`): num60 + GetShootingFrame(ai[2]).
        let mut s = FrameState::default();
        tick(&mut s, pose(12.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (17, 1.0), "ai[2] 0 -> num60 - 4");
        let mut s = FrameState::default();
        tick(&mut s, pose(12.0, 0.0, 0.4));
        assert_eq!(s.row, 24, "ai[2] 0.4 -> num60 + 3");
        // ai[0] == 14 / 24 (`:70061-70089`): the 12-tick alternation and
        // the ai[0] == 24 >= 240 snap.
        let mut s = FrameState { row: 0, counter: 17.0, ..Default::default() };
        tick(&mut s, pose(14.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (22, 18.0), "num60 + 1");
        let mut s = FrameState { row: 0, counter: 239.0, ..Default::default() };
        tick(&mut s, pose(24.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 240.0));
        // ai[0] == 15 (`:70018-70043`): AttackTime[142] = 34.
        let mut s = FrameState::default();
        tick(&mut s, pose(15.0, 34.0, 0.0));
        assert_eq!((s.row, s.counter), (21, 1.0), "34/34 > 0.65 -> num60");
        let mut s = FrameState::default();
        tick(&mut s, pose(15.0, 17.0, 0.0));
        assert_eq!(s.row, 23, "17/34 = 0.5 -> num60 + 2");
        // ai[0] == 18 (`:69963-69996`): the count - 2 override (23).
        let mut s = FrameState::default();
        tick(&mut s, pose(18.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (23, 1.0));
        // ai[0] == 25 (`:70044-70047`): row 1, counter untouched.
        let mut s = FrameState { row: 5, counter: 7.0, ..Default::default() };
        tick(&mut s, pose(25.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (1, 7.0));
        // ai[0] == 1001 (`:70090-70094`): bow frame, counter zeroed.
        let mut s = FrameState { row: 5, counter: 7.0, ..Default::default() };
        tick(&mut s, pose(1001.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (20, 0.0));
        // CanTalk 3/4 (`:70095-70194`): talker [10,16) -> num60 - 5.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(3.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (16, 10.0));
        // CanTalk 16/17 (`:70195-70398`): nod [10,16) -> num60 - 5.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(16.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (16, 10.0));
        // ai[0] == 23 (`:69541-69557`): ai[1] == 0 pins num60 - 5.
        let mut s = FrameState::default();
        tick(&mut s, pose(23.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (16, 1.0));
    }

    /// `NPC.cs:77344-77409`: the Penguin's four colour banks offset
    /// every row write; the walk bands ride <6/<12/<15 and the tail
    /// HOLDS row 2; both air arms write row 2 + bank.
    #[test]
    fn w4_e14_the_penguin_rides_the_colour_banks() {
        for (bank_val, bank) in [(0.0f32, 0u32), (2.0, 3), (3.0, 6), (4.0, 9)] {
            let i = FrameInput { local_ai0: bank_val, vx: 1.0, ..Default::default() };
            let rows = rows_over(FindFrameExtra2Kind::Penguin, i, 15);
            assert_eq!(rows[0], bank, "the <6 band rides the bank's row 0");
            assert_eq!(rows[5], 1 + bank, "tick 6 enters the <12 band");
            assert_eq!(rows[11], 2 + bank, "tick 12 enters the <15 band");
            assert_eq!(rows[14], 2 + bank, "the >= 15 tail holds row 2");
            let idle = FrameInput { local_ai0: bank_val, ..Default::default() };
            let mut s = FrameState { row: 5, counter: 9.0, ..Default::default() };
            find_frame_extra2(FindFrameExtra2Kind::Penguin, &mut s, &idle);
            assert_eq!((s.row, s.counter), (bank, 0.0), "the idle snaps to the bank's row 0");
            for vy in [-1.0f32, 1.0] {
                let air = FrameInput { local_ai0: bank_val, vy, ..Default::default() };
                let mut a = FrameState { counter: 7.0, ..Default::default() };
                find_frame_extra2(FindFrameExtra2Kind::Penguin, &mut a, &air);
                assert_eq!((a.row, a.counter), (2 + bank, 0.0), "both air arms write row 2 + bank");
            }
        }
    }

    /// The two penguins share ONE machine — a mixed 40-tick run must
    /// be byte-identical (the keep-one witness, the d48 snail-delegate
    /// precedent).
    #[test]
    fn w4_e14_the_two_penguins_are_one_machine() {
        for bank_val in [0.0f32, 2.0, 3.0, 4.0] {
            let mut a = FrameState::default();
            let mut b = FrameState::default();
            for tick in 0..40 {
                let i = FrameInput {
                    local_ai0: bank_val,
                    vx: if tick % 7 < 4 { 1.5 } else { 0.0 },
                    vy: if tick % 11 == 0 { -1.0 } else if tick % 13 == 0 { 1.0 } else { 0.0 },
                    direction: if tick % 5 == 0 { -1 } else { 1 },
                    ..Default::default()
                };
                find_frame_extra2(FindFrameExtra2Kind::Penguin, &mut a, &i);
                find_frame_extra2(FindFrameExtra2Kind::PenguinBlack, &mut b, &i);
                assert_eq!(a, b, "tick {tick} bank {bank_val}");
            }
        }
    }

    /// The strip sweep: every arm over a mixed input grid, 40 ticks
    /// each — the row never leaves its own sheet (the d47 sweep
    /// precedent). The Slimer's localAI[0] latch is seeded 1 so the
    /// sweep exercises the steady state, not the init pin.
    #[test]
    fn w4_e14_every_arm_stays_inside_its_sheet() {
        for kind in ALL {
            for vx in [-2.0f32, -0.5, 0.0, 0.5, 2.0] {
                for vy in [-1.0f32, 0.0, 1.0] {
                    for dir in [-1i32, 0, 1] {
                        for wet in [false, true] {
                            for ai1 in [0.0f32, 1.0] {
                                let i = FrameInput {
                                    vx,
                                    vy,
                                    direction: dir,
                                    ai: [0.0, ai1, 0.0, 0.0],
                                    local_ai0: 0.0,
                                    wet,
                                };
                                let mut s = FrameState {
                                    local_ai0: if kind == FindFrameExtra2Kind::Slimer { 1.0 } else { 0.0 },
                                    ..Default::default()
                                };
                                for _ in 0..40 {
                                    find_frame_extra2(kind, &mut s, &i);
                                    assert!(
                                        s.row < kind.frame_count(),
                                        "{kind:?} row {} left its {}-row sheet (vx {vx}, vy {vy}, dir {dir}, wet {wet}, ai1 {ai1})",
                                        s.row,
                                        kind.frame_count()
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
