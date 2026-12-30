//! W4-d46 FindFrame mid-band slice 1 — the FIRST 12 candidate
//! `NPC.FindFrame` cases in the vanilla-id band 150-350
//! (`NPC.cs:67548-78323`) that neither `npc.rs::find_frame` nor the
//! wave-A (`npc_findframe_a.rs`) / wave-B (`npc_findframe_b.rs`) modules
//! carry yet. The census (ids 150-350, ascending, skipping every id that
//! already has a ported arm — the same census d47's header cites) yields
//! these eleven kinds (the census's 157 Arapaima is owned by
//! `npc_ai_style16::style16_find_frame`, so the dead duplicate arm was
//! removed — S12 c1183), landed in two batches (six, then five):
//!
//! | vanilla | kind            | C# case            | rows | batch |
//! |---------|-----------------|--------------------|------|-------|
//! | 150     | IceBat          | `:75734-75770`     | 4    | 1     |
//! | 151     | Lavabat         | `:75734-75770`     | 4    | 1     |
//! | 152     | GiantFlyingFox  | `:75734-75770`     | 4    | 1     |
//! | 156     | RedDevil        | `:74851-74863`     | 5    | 1     |
//! | 158     | VampireBat      | `:75734-75770`     | 4    | 1     |
//! | 159     | Vampire         | humanoid `:69448`  | 15   | 2     |
//! | 160     | Truffle         | humanoid `:69449`  | 23   | 2     |
//! | 162     | Frankenstein    | humanoid `:69450`  | 15   | 2     |
//! | 163     | BlackRecluse    | `:74175-74215`     | 8    | 2     |
//! | 164     | WallCreeper     | `:74031-74059`     | 5    | 2     |
//! | 165     | WallCreeperWall | `:74060-74093`     | 4    | 2     |
//!
//! Wave split (W4): d46 (this module) takes the first eleven (the
//! twelve-id census minus the style16-owned 157 Arapaima); d47
//! (`npc_findframe_mid2.rs`) takes the next 12 (166 SwampThing onward);
//! d48/d49 take the high band (d48's file is `npc_findframe_c.rs` — this
//! module follows d47's `mid1`/`mid2` naming to stay collision-free).
//! The frost legion 338-352, the pumpkin family 305-330, the martians,
//! the DD2/lunar families and the bosses with in-flight AI machines keep
//! their own `npc.rs` arms and are NOT re-ported here. The tortoises
//! 153/154 have no `FindFrame` case at all — their frames ride the
//! aiStyle-39 post-switch tail (`NPC.cs:78245-78320`), which
//! `npc_ai_style39.rs` documents as caller-owned; they are not "missing
//! cases" and stay out of the census.
//!
//! Shape: the machines are pure functions over a small
//! [`FrameState`]/[`FrameInput`] pair, dispatched by `NpcKind` in
//! `npc.rs::find_frame_unwired_waves` (`npc.rs:24437-24447`) via
//! `Npc::find_frame_wave_mid1` (`npc.rs:24855`);
//! [`find_frame_kind_for_cs_id`] is a test-only helper with no production
//! caller. All eleven kinds are in `NpcKind` and dispatched today, so the
//! machines are LIVE — the old "stream-inert until the roster wave adds the
//! kinds" note was false. The 157 Arapaima is dispatched earlier by the
//! style-16 group (`npc.rs:21200` →
//! `npc_ai_style16::style16_find_frame`, the same `NPC.cs:75082-75128`
//! case) and is NOT duplicated here.
//!
//! RNG: the machines themselves are RNG-free by construction (the
//! `npc_findframe_b.rs` precedent). Vanilla's IceBat/Lavabat arms are not:
//! their `Dust.NewDust` draws live in `npc.rs::Npc::find_frame_bat_dust`,
//! run from the live `update_style_axis` FindFrame tail (and the
//! `find_frame_dust` seam) on the same `UpdateNPCs` stream — see the dust
//! note below.
//!
//! Row convention: the port tracks frame ROW indices, not pixels — the
//! C#'s `num` (the sheet height / `Main.npcFrameCount[type]`,
//! `NPC.cs:67558`) cancels out of every comparison, exactly as in
//! `npc.rs::find_frame`'s existing arms. The per-kind row counts are
//! `Main.npcFrameCount` (`Main.cs:2047-2073`'s 697-entry initializer),
//! counted entry-by-entry in [`FindFrameMid1Kind::frame_count`] and
//! cross-checked against the port's `render::entities::NPC_FRAME_COUNT`
//! table.
//!
//! The bat group's dust spawns — the Lavabat's unconditional
//! `Dust.NewDust(6)` (`NPC.cs:75741-75743`) and the IceBat's
//! `Main.rand.Next(10) == 0`-gated `Dust.NewDust(67)` (`:75744-75751`) —
//! are ported in `npc.rs::Npc::find_frame_bat_dust` (the Lavabat path 7
//! draws; an IceBat 1 gate draw + 6 `NewDust` draws on a hit). They stay
//! OUT of the pure machines here (which remain RNG-free): the live
//! `update_style_axis` tail runs the seam before `find_frame`, on the same
//! `UpdateNPCs` stream. The humanoid arm's full town `ai[0]` pose chain
//! (`NPC.cs:69541-70403`) is carried by [`humanoid_town_pose_full`]:
//! 23, 20-22, 2, 11, 5, 6, 7/19, 9, 18, 10/13, 15, 25, 12, 14/24, 1001,
//! the `CanTalk` 3/4 talk table and the `CanTalk` 16/17 nod table (the
//! Truffle is the town member; the Vampire/Frankenstein keep `CanTalk`
//! false so their `ai[0]` stays 0/1; S12 c1184). The RNG side effects
//! stay skipped (the `npc_findframe_extra3`/`extra11` precedent): the
//! `Main.netMode` client arms, the `ai[0] == 11` `Next(20)` roll and the
//! `ai[0] == 6` dust / `16/17` partner emote picks arrive pre-resolved
//! through [`FrameEnv`] — the live bridge uses the single-player
//! no-roll default.
//! The Vampire/Frankenstein are aiStyle-3 fighters whose turn counter
//! leaves `ai[0]` at 0/1 (`NPC.cs:57381-57397`), so the zones are inert
//! for them. The disabled profile-texture block (`NPC.cs:69516`,
//! `if (false && …)`) and the `IsTownSlime` flip inversion
//! (`:69536-69539` — none of these kinds is a town slime) are likewise
//! not carried.

// The `find_frame` wiring is `NpcKind` dispatch in `find_frame_inner` (all
// eleven kinds are dispatched); the allow stays for the helper surface the
// bridge does not call directly (the `npc_findframe_b.rs` precedent).
#![allow(dead_code)]

use crate::npc_findframe_extra3::FrameEnv;

/// The wave mid-1 kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows — the ids
/// [`find_frame_kind_for_cs_id`] keys on; every one has an `NpcKind` row
/// and dispatches). 157 Arapaima is style16-owned (`NPC.cs:75082-75128`)
/// and is not repeated here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameMid1Kind {
    /// `NPCID.IceBat` = 150 (`NPCID.cs:11371`) — the bat flap group.
    IceBat,
    /// `NPCID.Lavabat` = 151 (`NPCID.cs:11373`) — the bat flap group.
    Lavabat,
    /// `NPCID.GiantFlyingFox` = 152 (`NPCID.cs:11375`) — the bat flap group.
    GiantFlyingFox,
    /// `NPCID.RedDevil` = 156 (`NPCID.cs:11383`) — `case 156`.
    RedDevil,
    /// `NPCID.VampireBat` = 158 (`NPCID.cs:11387`) — the bat flap group.
    VampireBat,
    /// `NPCID.Vampire` = 159 (`NPCID.cs:11389`) — the humanoid-group arm.
    Vampire,
    /// `NPCID.Truffle` = 160 (`NPCID.cs:11391`) — the humanoid-group arm
    /// (the town member, `ExtraFramesCount` 7).
    Truffle,
    /// `NPCID.Frankenstein` = 162 (`NPCID.cs:11395`) — the humanoid-group arm.
    Frankenstein,
    /// `NPCID.BlackRecluse` = 163 (`NPCID.cs:11397`) — `case 163`.
    BlackRecluse,
    /// `NPCID.WallCreeper` = 164 (`NPCID.cs:11399`) — `case 164`.
    WallCreeper,
    /// `NPCID.WallCreeperWall` = 165 (`NPCID.cs:11401`) — `case 165`.
    WallCreeperWall,
}

impl FindFrameMid1Kind {
    /// The vanilla `NPC.type` (`ID/NPCID.cs`'s const rows).
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::IceBat => 150,
            Self::Lavabat => 151,
            Self::GiantFlyingFox => 152,
            Self::RedDevil => 156,
            Self::VampireBat => 158,
            Self::Vampire => 159,
            Self::Truffle => 160,
            Self::Frankenstein => 162,
            Self::BlackRecluse => 163,
            Self::WallCreeper => 164,
            Self::WallCreeperWall => 165,
        }
    }

    /// `Main.npcFrameCount[type]` — the row counts counted entry-by-entry
    /// out of the 697-entry initializer (`Main.cs:2047-2073`; entry
    /// `type` sits on line `2049 + type / 10`, slot `type % 10`).
    pub fn frame_count(self) -> u32 {
        match self {
            // Main.cs:2064 (entries 150-159): 150/151/152 = 4, 156 = 5,
            // 158 = 4.
            Self::IceBat => 4,
            Self::Lavabat => 4,
            Self::GiantFlyingFox => 4,
            Self::RedDevil => 5,
            Self::VampireBat => 4,
            // Main.cs:2064-2065 (entries 159-165): 159 = 15, 160 = 23,
            // 162 = 15, 163 = 8, 164 = 5, 165 = 4.
            Self::Vampire => 15,
            Self::Truffle => 23,
            Self::Frankenstein => 15,
            Self::BlackRecluse => 8,
            Self::WallCreeper => 5,
            Self::WallCreeperWall => 4,
        }
    }
}

/// The `cs_id` → [`FindFrameMid1Kind`] mapping (test-only helper: the
/// production dispatch is by `NpcKind` in `npc.rs::find_frame_inner`).
/// Returns `None` for every id outside this wave's set.
pub fn find_frame_kind_for_cs_id(cs_id: u16) -> Option<FindFrameMid1Kind> {
    Some(match cs_id {
        150 => FindFrameMid1Kind::IceBat,
        151 => FindFrameMid1Kind::Lavabat,
        152 => FindFrameMid1Kind::GiantFlyingFox,
        156 => FindFrameMid1Kind::RedDevil,
        158 => FindFrameMid1Kind::VampireBat,
        159 => FindFrameMid1Kind::Vampire,
        160 => FindFrameMid1Kind::Truffle,
        162 => FindFrameMid1Kind::Frankenstein,
        163 => FindFrameMid1Kind::BlackRecluse,
        164 => FindFrameMid1Kind::WallCreeper,
        165 => FindFrameMid1Kind::WallCreeperWall,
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
    /// accumulator is exact f64: the float increments (`|vx| * 1.1f`,
    /// `(|vx| + |vy|) * 0.5f`) are promoted before adding, as in C#.
    pub counter: f64,
    /// `NPC.spriteDirection` (±1).
    pub sprite_dir: i32,
    /// `NPC.rotation` — only the bat group + RedDevil write it.
    pub rotation: f32,
}

/// The per-tick inputs the arms read: `velocity`, `direction`, `wet` and
/// the `ai` slots. `wet` is carried for the bridge's uniform shape
/// (`npc.rs::find_frame_wave_mid1`) but no mid-1 arm reads it — the
/// Arapaima's dry double-increment gate (`NPC.cs:75086`) lives in
/// `npc_ai_style16::style16_find_frame`; `ai` feeds the humanoid arm's
/// town pose chain ([`humanoid_town_pose_full`]) and the bat group
/// leaves it unread.
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub vx: f32,
    pub vy: f32,
    /// `Entity.direction` (±1; 0 leaves `spriteDirection` alone in the
    /// arms that gate on `direction == 1` / `== -1`).
    pub direction: i32,
    pub wet: bool,
    pub ai: [f32; 4],
}

impl Default for FrameInput {
    fn default() -> Self {
        Self { vx: 0.0, vy: 0.0, direction: 1, wet: false, ai: [0.0; 4] }
    }
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the mid-1 kinds — one tick.
pub fn find_frame_mid1(kind: FindFrameMid1Kind, s: &mut FrameState, i: &FrameInput) {
    find_frame_mid1_with(kind, s, i, &FrameEnv::default());
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the mid-1 kinds — one tick with the
/// non-`FrameInput` `Main.netMode` read supplied by `env` (audit 4 c12279:
/// the humanoid talk/nod ladders' client arms at `NPC.cs:70130`/`:70142`/
/// `:70154`, `:70232`/`:70260`/`:70288`).
pub fn find_frame_mid1_with(
    kind: FindFrameMid1Kind,
    s: &mut FrameState,
    i: &FrameInput,
    env: &FrameEnv,
) {
    match kind {
        // The bat flap group (`case 150/151/152/158/226`,
        // `NPC.cs:75734-75770`): the velocity-sign flip (0 leaves it),
        // the `vx * 0.1` tilt, and the 6-tick strip over the full 4 rows.
        // The Lavabat's unconditional dust (`:75739-75743`) and the
        // IceBat's `Next(10)`-gated dust (`:75744-75751`) are NOT drawn
        // here: the draws live in `npc.rs::Npc::find_frame_bat_dust` (the
        // dust seam, run at the live FindFrame tail), keeping this pure
        // machine RNG-free. 226 FlyingSnake is a later wave's kind, not
        // carried here.
        FindFrameMid1Kind::IceBat
        | FindFrameMid1Kind::Lavabat
        | FindFrameMid1Kind::GiantFlyingFox
        | FindFrameMid1Kind::VampireBat => {
            if i.vx > 0.0 {
                s.sprite_dir = 1;
            }
            if i.vx < 0.0 {
                s.sprite_dir = -1;
            }
            s.rotation = i.vx * 0.1;
            s.counter += 1.0;
            if s.counter >= 6.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= 4 {
                s.row = 0;
            }
        }
        // `case 156` (`NPC.cs:74851-74863`): the RedDevil faces by
        // `direction` (unconditional), tilts `vx * 0.1`, and the counter
        // wraps at 20 with the row read off `(int)counter / 4` (rows
        // 0..4 of the 5-row sheet).
        FindFrameMid1Kind::RedDevil => {
            s.sprite_dir = i.direction;
            s.rotation = i.vx * 0.1;
            s.counter += 1.0;
            if s.counter >= 20.0 {
                s.counter = 0.0;
            }
            s.row = (s.counter as i32 / 4) as u32;
        }
        // `case 157` (`NPC.cs:75082-75128`) — the Arapaima is NOT here:
        // `NpcKind::Arapaima` is intercepted earlier by the style-16 group
        // (`npc.rs:21200` → `npc_ai_style16::style16_find_frame`,
        // which carries the same 8-band 5-tick cycle). This arm was dead
        // code (S12 c1183).
        // The humanoid-group case list (`NPC.cs:69448-69450` carries
        // 159/160/162) → the shared fighter/town walk
        // (`NPC.cs:69513-70570`). None is `IsTownSlime`, so `num108` = 6
        // and `num109` = row 2 for all three. `num57` =
        // `isLikeATownNPC ? ExtraFramesCount[type] : 0` (`:69514`): the
        // Truffle (160) is `townNPC` (`SetDefaults` `:11043-11056`) with
        // `ExtraFramesCount[160]` = 7 (`NPCID.cs:4837`), so its walk
        // wraps at 23 - 7 = 16; the Vampire (159) and Frankenstein (162)
        // are not town-like, so `num57` = 0 and they wrap at the full 15.
        // The airborne pin list (`:70562`) carries 159 (row 0) but NOT
        // 160/162 (the group's row 1).
        FindFrameMid1Kind::Vampire
        | FindFrameMid1Kind::Truffle
        | FindFrameMid1Kind::Frankenstein => {
            let extra = if kind == FindFrameMid1Kind::Truffle { 7 } else { 0 };
            // `NPCID.Sets.AttackFrameCount` (`NPCID.cs:4839`): 160 = 2,
            // the non-town fighters default to 0 — `num58` in the pose
            // zones (`NPC.cs:69540`).
            let attack = if kind == FindFrameMid1Kind::Truffle { 2 } else { 0 };
            // `NPCID.Sets.AttackTime` (`NPCID.cs:4851`): 160 = 60; the
            // fighters default to -1 (their `ai[0]` stays 0/1).
            let attack_time = if kind == FindFrameMid1Kind::Truffle { 60 } else { -1 };
            let air_row0 = kind == FindFrameMid1Kind::Vampire;
            // `CanTalk` (`NPC.cs:6664-6674`): `isLikeATownNPC && aiStyle == 7
            // && velocity.Y == 0 && !IsTownPet[type]` — only the Truffle is
            // town-like and aiStyle 7 (`NPC.cs:11043-11056`); the grounded
            // call satisfies the `vy == 0` half.
            let can_talk = kind == FindFrameMid1Kind::Truffle;
            humanoid_frame_mid1(
                kind.vanilla_type() as i32,
                s,
                i,
                kind.frame_count(),
                extra,
                attack,
                attack_time,
                can_talk,
                air_row0,
                env,
            );
        }
        // `case 163` (`NPC.cs:74175-74215`): the BlackRecluse. The air
        // pins the counter to -12 and the row to 5 (rising) / 6
        // (falling); the ground faces by `direction`, accumulates
        // `|vx| * 1.1`, and the bands pick rows 6/7/1/2/3 with the
        // `else` resetting the counter WITHOUT writing the row (the
        // vanilla quirk — the row holds for that tick). Rows 0/4 of the
        // 8-row sheet are never written by this machine.
        FindFrameMid1Kind::BlackRecluse => {
            if i.vy != 0.0 {
                s.counter = -12.0;
                s.row = if i.vy < 0.0 { 5 } else { 6 };
            } else {
                s.sprite_dir = i.direction;
                s.counter += (i.vx.abs() * 1.1f32) as f64;
                if s.counter < -6.0 {
                    s.row = 6;
                } else if s.counter < 0.0 {
                    s.row = 7;
                } else if s.counter < 6.0 {
                    s.row = 1;
                } else if s.counter < 12.0 {
                    s.row = 2;
                } else if s.counter < 18.0 {
                    s.row = 3;
                } else {
                    s.counter = 0.0;
                }
            }
        }
        // `case 164` (`NPC.cs:74031-74059`, shared with 236/239/530):
        // the WallCreeper. The air zeroes the counter and pins row 4
        // (rising) / 0 (falling); the ground faces by `direction`,
        // accumulates `|vx| * 1.1`, and the WHILE loop steps a row per
        // 6 (keeping the remainder, possibly several rows a tick),
        // wrapping past row 3 back to 0.
        FindFrameMid1Kind::WallCreeper => {
            if i.vy != 0.0 {
                s.counter = 0.0;
                s.row = if i.vy < 0.0 { 4 } else { 0 };
            } else {
                s.sprite_dir = i.direction;
                s.counter += (i.vx.abs() * 1.1f32) as f64;
                while s.counter >= 6.0 {
                    s.counter -= 6.0;
                    s.row += 1;
                    if s.row > 3 {
                        s.row = 0;
                    }
                }
            }
        }
        // `case 165` (`NPC.cs:74060-74093`, shared with 237/238/240/531):
        // the WallCreeperWall. `num194` = 0.5 (the 0.4 is type 531's,
        // not this wave's); the counter accumulates
        // `(|vx| + |vy|) * 0.5` and the bands pick rows 0/1/2/3 with the
        // `else` resetting the counter WITHOUT writing the row (the
        // vanilla quirk). No sprite/rotation write.
        FindFrameMid1Kind::WallCreeperWall => {
            let num194 = 0.5f32;
            s.counter += ((i.vx.abs() + i.vy.abs()) * num194) as f64;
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
        }
    }
}

/// `NPC.GetShootingFrame` (`NPC.cs:67314-67345`): the four raw bands
/// (`-4` inside `[-0.1, 0.1]`; the two `< -0.3` / `< -0.1` ifs are
/// sequential, so any circle below `-0.1` ends on 0) plus the
/// type-specific post-shift for 228/229/209/22/368 (`:67333-67343`):
/// `-4` becomes 1 and every `circle_y >= -0.1` gains one row.
fn town_shooting_frame(type_id: i32, circle_y: f32) -> i32 {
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
    if matches!(type_id, 228 | 229 | 209 | 22 | 368) {
        if num == -4 {
            num = 1;
        }
        if circle_y >= -0.1 {
            num += 1;
        }
    }
    num
}

/// The humanoid-group `ai[0]` pose chain (`NPC.cs:69541-70403`) for the
/// town members of the group — the FULL branch ladder, in C# order:
/// 23 (`:69541-69558`), 20-22 (`:69559-69796`, hold for these kinds),
/// 2 (`:69797-69815`), 11 (`:69816-69857`), 5 (`:69858-69866`), 6
/// (`:69867-69899`), 7/19 (`:69900-69940`), 9 (`:69941-69962`), 18
/// (`:69963-69996`, the `count - 2` override at `:69994`), 10/13
/// (`:69997-70017`), 15 (`:70018-70043`, `ai[1] / AttackTime[type]`),
/// 25 (`:70044-70047`), 12 (`:70048-70060`, `GetShootingFrame(ai[2])`),
/// 14/24 (`:70061-70089`), 1001 (`:70090-70094`), the `CanTalk` 3/4 talk
/// table (`:70095-70194`) and the `CanTalk` 16/17 nod table
/// (`:70195-70403`). Returns `None` when the tick falls through to the
/// walk/idle tail, or `Some((row, counter))` when a zone owns the tick.
///
/// `count` is `Main.npcFrameCount[type]`, `attack` is
/// `NPCID.Sets.AttackFrameCount[type]` (`num60 = count - attack`,
/// `:69540`), `attack_time` is `NPCID.Sets.AttackTime[type]` and
/// `can_talk` is `NPC.CanTalk` (`:6664-6674`; the caller only invokes
/// this on the grounded tick, so it is the kind's town-like/aiStyle-7
/// half). The RNG/dust/emote side effects are skipped (the
/// `npc_findframe_extra3`/`extra11` precedent): the `Main.netMode == 1`
/// client arms (`:70130`/`:70142`/`:70154`, `:70232`/`:70260`/`:70288`)
/// and the `ai[0] == 11` `Main.rand.Next(20) == 0` reset (`:69840`)
/// arrive pre-resolved through `env`; the `ai[0] == 6` eight-dust burst
/// (`:69879-69893`) and the `16/17` partner emote loop (`:70296-70397`)
/// are not taken.
#[allow(clippy::too_many_arguments)]
pub(crate) fn humanoid_town_pose_full(
    ai0: f32,
    ai1: f32,
    ai2: f32,
    row: u32,
    // A02-0033: C# `frameCounter` is a `double` (`NPC.cs:6499`) — the pose
    // chain rides f64 (the caller's mirror).
    counter: f64,
    count: u32,
    attack: u32,
    attack_time: i32,
    can_talk: bool,
    env: &FrameEnv,
) -> Option<(u32, f64)> {
    humanoid_town_pose_full_typed(
        0, ai0, ai1, ai2, row, counter, count, attack, attack_time, can_talk, env,
    )
}

/// The type-aware variant of [`humanoid_town_pose_full`] (C# `NPC.type`
/// is `type_id`; `0` = no type-specific override):
/// * `ai[0] == 10/13`: `num80 = 10, num81 = 6`, overridden to `0/2`
///   for the Zoologist 633 (`NPC.cs:70007-70015`);
/// * `ai[0] == 12`: `GetShootingFrame(ai[2])` carries the 228/229/209/
///   22/368 post-shift (`NPC.cs:67333-67343`, `:70058`).
///
/// The live `Npc::humanoid_town_frame` bridge must call this variant with
/// `self.kind.net_id()` (C0331/C0332 cross-file wiring).
#[allow(clippy::too_many_arguments)]
pub(crate) fn humanoid_town_pose_full_typed(
    type_id: i32,
    ai0: f32,
    ai1: f32,
    ai2: f32,
    row: u32,
    // A02-0033: C# `frameCounter` is a `double` (`NPC.cs:6499`) — the pose
    // chain rides f64 (the caller's mirror).
    counter: f64,
    count: u32,
    attack: u32,
    attack_time: i32,
    can_talk: bool,
    env: &FrameEnv,
) -> Option<(u32, f64)> {
    // `:69540` — `num60 = npcFrameCount[type] - AttackFrameCount[type]`.
    let num60 = count.saturating_sub(attack);
    let mut row = row;
    let mut counter = counter;
    let client = env.net_mode == 1;
    // `(uint)(num60 - row - 1) > 1u && (uint)(num60 - row - 4) > 1u &&
    // row != 0` (`:69546` and its repeats): a non-zero row must sit on
    // one of `num60-1`, `num60-2`, `num60-4`, `num60-5`.
    let off_band = |row: u32| -> bool {
        let d = num60.wrapping_sub(row);
        d.wrapping_sub(1) > 1 && d.wrapping_sub(4) > 1 && row != 0
    };
    if ai0 == 23.0 {
        // `:69541-69557` — the two-frame raise; `ai[1] < 6` pins the
        // first frame.
        counter += 1.0;
        if off_band(row) {
            row = 0;
            counter = 0.0;
        }
        let mut num63 = if counter < 6.0 { num60 - 5 } else { num60 - 4 };
        if ai1 < 6.0 {
            num63 = num60 - 5;
        }
        row = num63;
        return Some((row, counter));
    }
    if (20.0..=22.0).contains(&ai0) {
        // `:69559-69796` — the town-pet idle bank; none of the kinds
        // routed here is 637/638/656 or a town slime, so every per-type
        // arm breaks without writing `num64` and the row HOLDS while
        // the walk is suppressed.
        return Some((row, counter));
    }
    if ai0 == 2.0 {
        // `:69797-69814` — the small-talk look-around (0 <-> last).
        counter += 1.0;
        let last = num60 - 1;
        if row == last && counter >= 5.0 {
            row = 0;
            counter = 0.0;
        } else if row == 0 && counter >= 40.0 {
            row = last;
            counter = 0.0;
        } else if row != 0 && row != last {
            row = 0;
            counter = 0.0;
        }
        return Some((row, counter));
    }
    if ai0 == 11.0 {
        // `:69816-69856` — the Tax Collector grumble. The counter-50
        // dust/gore block (`:69821-69838`) and the `:69850` emote are
        // skipped; the `Next(20)` reset (`:69840`) arrives pre-resolved
        // in `env.rand_next20_zero`.
        counter += 1.0;
        let last = num60 - 1;
        if row == last && counter >= 50.0 {
            if counter >= 100.0 && env.rand_next20_zero {
                row = 0;
                counter = 0.0;
            }
        } else if row == 0 && counter >= 20.0 {
            row = last;
            counter = 0.0;
        } else if row != 0 && row != last {
            row = 0;
            counter = 0.0;
        }
        return Some((row, counter));
    }
    if ai0 == 5.0 {
        // `:69858-69866` — the seat row (`:69863`'s type-637 override
        // does not apply).
        row = num60 - 3;
        counter = 0.0;
        return Some((row, counter));
    }
    if ai0 == 6.0 {
        // `:69867-69899` — the party-talk wave ladder. The eight-dust
        // burst on the `num60-4`/`num60-5` edge (`:69879-69893`) is
        // RNG-only and skipped (see the doc above).
        counter += 1.0;
        if off_band(row) {
            row = 0;
            counter = 0.0;
        }
        row = crate::npc_findframe_extra3::humanoid_wave_row(counter, num60);
        if counter >= 300.0 {
            counter = 0.0;
        }
        return Some((row, counter));
    }
    if ai0 == 7.0 || ai0 == 19.0 {
        // `:69900-69939` — the player-facing blink cycle. None of the
        // kinds routed here is a town pet, so the `!IsTownPet[type]`
        // gate passes; the `:69917`/`:69933` emote bubbles write no
        // row.
        counter += 1.0;
        if off_band(row) {
            row = 0;
            counter = 0.0;
        }
        let c = counter;
        row = if c < 16.0 {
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
        if counter >= 220.0 {
            counter = 0.0;
        }
        return Some((row, counter));
    }
    if ai0 == 9.0 {
        // `:69941-69962` — the `ai[1]`-gated look-down pose.
        counter += 1.0;
        if off_band(row) {
            row = 0;
            counter = 0.0;
        }
        let mut num76 = if counter < 10.0 {
            0
        } else if counter < 16.0 {
            num60 - 5
        } else {
            num60 - 4
        };
        if ai1 < 16.0 {
            num76 = num60 - 5;
        }
        if ai1 < 10.0 {
            num76 = 0;
        }
        row = num76;
        return Some((row, counter));
    }
    if ai0 == 18.0 {
        // `:69963-69995` — the three-band ladder is then overwritten at
        // `:69994` by `num78 = Main.npcFrameCount[type] - 2`, so the row
        // is the fixed `count - 2` (the counter/off-band writes still
        // run first).
        counter += 1.0;
        if off_band(row) {
            row = 0;
            counter = 0.0;
        }
        row = count - 2;
        return Some((row, counter));
    }
    if ai0 == 10.0 || ai0 == 13.0 {
        // `:69997-70017` — a 10-tick lead-in then the 6-tick sweep over
        // `num60..=num60 + 3`; the Zoologist 633 overrides num80/num81
        // to 0/2 (thresholds 0/2/4/6/8, `:70007-70013`).
        counter += 1.0;
        if row != 0 {
            let d = row.wrapping_sub(num60);
            if d > 3 {
                row = 0;
                counter = 0.0;
            }
        }
        let (num80, num81): (f64, f64) = if type_id == 633 { (0.0, 2.0) } else { (10.0, 6.0) };
        let c = counter;
        row = if c < num80 {
            0
        } else if c < num80 + num81 {
            num60
        } else if c < num80 + num81 * 2.0 {
            num60 + 1
        } else if c < num80 + num81 * 3.0 {
            num60 + 2
        } else if c < num80 + num81 * 4.0 {
            num60 + 3
        } else {
            0
        };
        return Some((row, counter));
    }
    if ai0 == 15.0 {
        // `:70018-70043` — `ai[1] / AttackTime[type]` picks the four
        // attack frames (160 -> 60, 142/453 -> 34, `NPCID.cs:4851`).
        counter += 1.0;
        if row != 0 {
            let d = row.wrapping_sub(num60);
            if d > 3 {
                row = 0;
                counter = 0.0;
            }
        }
        let num84 = ai1 / attack_time as f32;
        row = if num84 > 0.65 {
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
        return Some((row, counter));
    }
    if ai0 == 25.0 {
        // `:70044-70047` — frame.Y = num (row 1), counter untouched.
        return Some((1, counter));
    }
    if ai0 == 12.0 {
        // `:70048-70060` — `num60 + GetShootingFrame(ai[2])`.
        counter += 1.0;
        if row != 0 {
            let d = row.wrapping_sub(num60);
            if d > 4 {
                row = 0;
                counter = 0.0;
            }
        }
        row = (num60 as i32 + town_shooting_frame(type_id, ai2)) as u32;
        return Some((row, counter));
    }
    if ai0 == 14.0 || ai0 == 24.0 {
        // `:70061-70089` — the 12-tick alternation over
        // `num60`/`num60 + 1`; the `ai[0] == 24` emote bubbles
        // (`:70078`/`:70082`) write no row, and counter >= 240 snaps
        // the row to 0.
        counter += 1.0;
        if row != 0 {
            let d = row.wrapping_sub(num60);
            if d > 1 {
                row = 0;
                counter = 0.0;
            }
        }
        row = if (counter % 12.0) * 2.0 < 12.0 { num60 } else { num60 + 1 };
        if ai0 == 24.0 && counter >= 240.0 {
            row = 0;
        }
        return Some((row, counter));
    }
    if ai0 == 1001.0 {
        // `:70090-70094` — the bow frame, counter zeroed.
        row = num60 - 1;
        counter = 0.0;
        return Some((row, counter));
    }
    if can_talk && (ai0 == 3.0 || ai0 == 4.0) {
        // `:70095-70194` — the talk pair; the `:70182`/`:70186` emote
        // bubbles are skipped (the strips only differ at the emote
        // ticks, handled inside `humanoid_talk_row`).
        counter += 1.0;
        if off_band(row) {
            row = 0;
            counter = 0.0;
        }
        row = crate::npc_findframe_extra3::humanoid_talk_row(
            counter,
            num60,
            ai0 == 3.0,
            client,
        );
        if counter >= 420.0 {
            counter = 0.0;
        }
        return Some((row, counter));
    }
    if can_talk && (ai0 == 16.0 || ai0 == 17.0) {
        // `:70195-70403` — both halves write the same nod strip
        // (`flag6 ? num97 : num97`); the partner emote pick and its
        // `Main.rand` loop (`:70296-70397`) are skipped.
        counter += 1.0;
        if off_band(row) {
            row = 0;
            counter = 0.0;
        }
        row = crate::npc_findframe_extra3::humanoid_nod_row(counter, num60, client);
        if counter >= 420.0 {
            counter = 0.0;
        }
        return Some((row, counter));
    }
    None
}

/// The legacy five-argument shape kept for `npc_findframe_low1::OldMan`
/// (37): delegates to [`humanoid_town_pose_full_typed`] with the Old Man's
/// land defaults — `AttackFrameCount[37]` = 0 (`NPCID.cs:4839`),
/// `AttackTime[37]` = the default -1 (`NPCID.cs:4851`), `CanTalk` true
/// (`townNPC = true`, aiStyle 7, `NPC.cs` SetDefaults 37) and the
/// single-player no-roll [`FrameEnv::default`]. `num58` is the C#
/// `num60` (`npcFrameCount - attack`).
pub(crate) fn humanoid_town_pose(
    ai0: f32,
    ai1: f32,
    row: u32,
    counter: f64,
    num58: u32,
) -> Option<(u32, f64)> {
    humanoid_town_pose_full_typed(
        37,
        ai0,
        ai1,
        0.0,
        row,
        counter,
        num58,
        0,
        -1,
        true,
        &FrameEnv::default(),
    )
}

/// The humanoid-group walk (`NPC.cs:69513-70570`) for the mid-1
/// members: the grounded flip (`:69528-69535` — only `direction` ±1
/// writes), the full pose chain ([`humanoid_town_pose_full`] — c1184),
/// the idle snap to row 0 (`:70404-70434` — none of these is the
/// 140/489 idle-row-1 quirk), the `|vx| * 2 + 1` accumulator
/// (`:70467-70468`) stepping every > 6 (`num108` = 6) over rows
/// 2..count-1-extra (`num109` = row 2, the wrap at
/// `npcFrameCount - num57`, `:70496`), and the airborne row 1 → pin-0
/// tail (`:70559-70565`).
#[allow(clippy::too_many_arguments)]
fn humanoid_frame_mid1(
    type_id: i32,
    s: &mut FrameState,
    i: &FrameInput,
    count: u32,
    extra: u32,
    attack: u32,
    attack_time: i32,
    can_talk: bool,
    air_row0: bool,
    env: &FrameEnv,
) {
    if i.vy == 0.0 {
        if i.direction == 1 {
            s.sprite_dir = 1;
        }
        if i.direction == -1 {
            s.sprite_dir = -1;
        }
        // `:69540` — `num60`; the pose chain sits BETWEEN the flip and
        // the walk/idle tail (`:69541-70403`), so a pose tick skips the
        // walk entirely.
        if let Some((row, counter)) = humanoid_town_pose_full_typed(
            type_id,
            i.ai[0],
            i.ai[1],
            i.ai[2],
            s.row,
            s.counter,
            count,
            attack,
            attack_time,
            can_talk,
            env,
        ) {
            s.row = row;
            s.counter = counter;
            return;
        }
        if i.vx == 0.0 {
            // `NPC.cs:70404-70434`: the idle row 0.
            s.row = 0;
            s.counter = 0.0;
        } else {
            // `NPC.cs:70467-70468`: the accumulator.
            s.counter += (i.vx.abs() * 2.0) as f64;
            s.counter += 1.0;
            // `:70487-70490`: the walk band's floor (row 2).
            if s.row < 2 {
                s.row = 2;
            }
            // `:70491-70495`: the step.
            if s.counter > 6.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            // `:70496-70499`: the wrap at `npcFrameCount - num57`.
            if s.row >= count.saturating_sub(extra) {
                s.row = 2;
            }
        }
    } else {
        // `NPC.cs:70559-70565`: the group's air row 1, then the pin list.
        s.counter = 0.0;
        s.row = if air_row0 { 0 } else { 1 };
    }
}

/// The pose-chain side effects that need the live world: the `ai[0] == 6`
/// eight-dust burst (`NPC.cs:69879-69893`), the explicit
/// `EmoteBubble.NewBubble` arms (`:69850`, `:70078`, `:70082`) and the
/// `ai[0] == 16` partner emote picker (`:70296-70397`). Runs in the sim
/// right after the slot's `FindFrame` so every `Main.rand` draw and bubble
/// lands on the shared `UpdateNPCs` stream in slot order. `prev_row` is the
/// row BEFORE this tick's `FindFrame`; `self_index` is `whoAmI`.
#[derive(Default)]
pub(crate) struct TownPoseFx {
    /// `(emote, npc slot anchor, lifetime)` in C# call order.
    pub bubbles: Vec<(i32, u32, i32)>,
    /// `(partner slot, localAI index 2|3)` increment (one per tick).
    pub partner_inc: Option<(u32, usize)>,
}

/// `NPC.cs:69422-69512` — the `FindFrame` humanoid-group case list: the
/// only arm that runs the `ai[0]` pose chain (and so its emote/dust side
/// effects). `town_pose_fx_tail` runs after every slot's FindFrame, so the
/// side effects gate on the vanilla `NPC.type` here.
fn is_humanoid_group_type(cs_id: u16) -> bool {
    matches!(
        cs_id,
        17 | 18 | 19 | 20 | 21 | 22 | 26 | 27 | 28 | 31 | 37 | 38 | 44 | 54 | 73 | 77 | 78 | 79
            | 80 | 104 | 107 | 108 | 120 | 124 | 140 | 142 | 159 | 160 | 162 | 167 | 178 | 181
            | 185 | 196 | 197 | 198 | 201 | 202 | 203 | 207 | 208 | 209 | 212 | 213 | 227 | 228
            | 229 | 287 | 294 | 295 | 296 | 310 | 311 | 312 | 313 | 314 | 322 | 323 | 324 | 326
            | 338 | 339 | 340 | 353 | 368 | 369 | 441 | 453 | 460 | 462 | 463 | 489 | 534 | 550
            | 588 | 630 | 632 | 633 | 635 | 637 | 638 | 656 | 663 | 670 | 678 | 679 | 680 | 681
            | 682 | 683 | 684
    )
}

/// Audit 4 c12273-c12278/c12280 — the live side-effect pass of the humanoid
/// town pose chain ([`humanoid_town_pose_full`]). The machine itself stays
/// pure; this reads its post-tick state and emits the C# effects: the
/// `ai[0] == 6` eight-dust burst (`:69879-69893`), the `ai[0] == 11`
/// counter-50 dust/gore burst (`:69821-69838`), the explicit
/// `EmoteBubble.NewBubble` arms (`:69850`, `:70078`, `:70082`), the
/// `ai[0] == 16` partner emote picker (`:70296-70397`) and the
/// `EmoteBubble.NewBubbleNPC` arms (`:69917`, `:69933`, `:70182`, `:70186`)
/// through the ported `EmoteBubble.PickNPCEmote` (`emotes::pick_npc_emote`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn town_pose_fx_tail(
    npc: &crate::npc::Npc,
    self_index: u32,
    prev_row: u32,
    rng: &mut tr_core::UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    gore: &mut tr_core::gore::GorePool,
    world: &tr_core::World,
    npcs: &[crate::npc::Npc],
    // A08-0065: the resolved `Main.player[Player.FindClosest(anchor.Center,
    // 0, 0)]` view (local session player or nearest synced peer).
    emote_player: &crate::emotes::NpcEmotePlayer,
    // A08-0066: `Main.expertMode` (`Main.cs:2899`), the emote-59 gate.
    expert_mode: bool,
    party_is_up: bool,
    cloud_bg_active: f32,
) -> TownPoseFx {
    town_pose_fx_tail_with_partner(
        npc, self_index, prev_row, rng, dust, dust_ctx, gore, world, npcs,
        emote_player, None, expert_mode, party_is_up, cloud_bg_active,
    )
}

/// C0834 — [`town_pose_fx_tail`] with the partner-anchored player probe:
/// the `counter == 70` bubble is anchored on the partner NPC
/// (`EmoteBubble.NewBubbleNPC(new WorldUIAnchor(nPC), 90, new WorldUIAnchor(this))`,
/// `NPC.cs:70186`) and `PickNPCEmote` resolves `Player.FindClosest` from the
/// PARTNER's centre (`EmoteBubble.cs:241`). The caller passes the partner's
/// nearest-player view; `None` falls back to the speaker view.
#[allow(clippy::too_many_arguments)]
pub(crate) fn town_pose_fx_tail_with_partner(
    npc: &crate::npc::Npc,
    self_index: u32,
    prev_row: u32,
    rng: &mut tr_core::UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    gore: &mut tr_core::gore::GorePool,
    world: &tr_core::World,
    npcs: &[crate::npc::Npc],
    emote_player: &crate::emotes::NpcEmotePlayer,
    partner_emote_player: Option<&crate::emotes::NpcEmotePlayer>,
    expert_mode: bool,
    party_is_up: bool,
    cloud_bg_active: f32,
) -> TownPoseFx {
    let mut fx = TownPoseFx::default();
    if npc.vy != 0.0 {
        return fx;
    }
    let count = npc.kind.humanoid_frame_count();
    if count == 0 || !is_humanoid_group_type(npc.kind.cs_id()) {
        return fx;
    }
    let num60 = count.saturating_sub(npc.kind.attack_frame_count());
    let ai0 = npc.ai[0];
    let counter = npc.frame_counter as f64;
    let net_mode = npc.buffs.net_mode as i32;
    if ai0 == 6.0 {
        // `:69870`/`:69878-69893`: num69 is the row BEFORE this tick, num70
        // the post-increment wave row. The burst fires only on the
        // num60-5 -> num60-4 edge, BEFORE the row is written.
        let num70 = crate::npc_findframe_extra3::humanoid_wave_row(counter, num60);
        if num70 == num60.saturating_sub(4) && prev_row == num60.saturating_sub(5) {
            let (w, h) = npc.size();
            let dir = npc.facing as f32;
            let pos = glam::Vec2::new(npc.x + w * 0.5 + 10.0 * dir, npc.y + h * 0.5 - 4.0);
            for _ in 0..8 {
                let dust_type = rng.next_range(139, 143);
                let idx = dust.new_dust(
                    rng,
                    dust_ctx,
                    world,
                    pos,
                    0,
                    0,
                    dust_type,
                    npc.vx + dir,
                    npc.vy - 2.5,
                    0,
                    tr_core::particles::Color::default(),
                    1.2,
                );
                let d = dust.slot_mut(idx);
                d.velocity.x += dir * 1.5;
                d.position -= glam::Vec2::new(4.0, 4.0);
                d.velocity *= 2.0;
                d.scale = 0.7 + rng.next_float() * 0.3;
            }
        }
        return fx;
    }
    if ai0 == 11.0 && npc.frame == num60.saturating_sub(1) && counter == 50.0 {
        // `:69821-69838`: the counter-50 dust burst (Next(4) + 3+num66
        // type-216 dust) and the Next(30) gore 580..582 roll. Runs on every
        // netMode (the C# draws before any `Main.netMode` gate).
        let (cx, cy) = npc.center();
        let dir = npc.facing as f32;
        let num66 = rng.next_max(4);
        let pos = glam::Vec2::new(cx - dir * 8.0 - 5.0, cy + 3.0);
        for _ in 0..3 + num66 {
            let idx = dust.new_dust(
                rng,
                dust_ctx,
                world,
                pos,
                3,
                6,
                216,
                -dir,
                1.0,
                0,
                tr_core::particles::Color::default(),
                1.0,
            );
            let d = dust.slot_mut(idx);
            d.velocity /= 2.0;
            d.scale = 0.8;
        }
        // `:69831-69838` — the `Next(30)` gore 580..582 arm (the function
        // owns the gate/type/pos/post-writes verbatim).
        crate::npc_hit_effect_e::town_bunny_ear_flick_gore(npc, gore, rng, world);
    }
    if net_mode == 1 {
        return fx;
    }
    if ai0 == 11.0 {
        // `:69846-69850`: row 0 -> num60-1 with the counter reset, then
        // `EmoteBubble.NewBubble(89, new WorldUIAnchor(this), 90)`.
        if prev_row == 0 && npc.frame == num60.saturating_sub(1) && counter == 0.0 {
            fx.bubbles.push((89, self_index, 90));
        }
        return fx;
    }
    if ai0 == 24.0 {
        // `:70074-70083`: NewBubble(87, this, 60) at 60 and
        // NewBubble(3, this, 90) at 150.
        if counter == 60.0 {
            fx.bubbles.push((87, self_index, 60));
        }
        if counter == 150.0 {
            fx.bubbles.push((3, self_index, 90));
        }
        return fx;
    }
    let probe = crate::emotes::NpcEmoteProbe {
        world,
        player: *emote_player,
        npcs,
        party_is_up,
        cloud_bg_active,
        expert_mode,
    };
    if (ai0 == 7.0 || ai0 == 19.0) && !npc.kind.is_town_pet() {
        // `:69915-69918`/`:69931-69934`: `EmoteBubble.NewBubbleNPC(this,
        // 112/60)` (the emote is `PickNPCEmote`, `other = null`).
        if counter == 16.0 {
            let emote = crate::emotes::pick_npc_emote(rng, &probe, self_index, None);
            fx.bubbles.push((emote, self_index, 112));
        }
        if counter == 160.0 {
            let emote = crate::emotes::pick_npc_emote(rng, &probe, self_index, None);
            fx.bubbles.push((emote, self_index, 60));
        }
        return fx;
    }
    let can_talk = npc.kind.is_town_npc_like()
        && npc.kind.ai_style() == 7
        && !npc.kind.is_town_pet();
    if !can_talk {
        return fx;
    }
    if ai0 == 3.0 {
        // `:70130`/`:70148`/`:70175`/`:70180-70187`: `num94` 70 at 216 and
        // 100 at 320 (this anchor), `num95` 90 at 70 (the `ai[2]` partner,
        // only when its CanTalk holds). The `flag5 = ai[0] == 3` gate.
        let partner_f = npc.ai[2];
        let partner_index = if partner_f >= 0.0 && partner_f < npcs.len() as f32 {
            partner_f as usize
        } else {
            usize::MAX
        };
        let partner_other = if partner_index < npcs.len() {
            Some(partner_index as u32)
        } else {
            None
        };
        if counter == 70.0 {
            if let Some(pn) = npcs.get(partner_index) {
                let partner_can_talk = pn.vy == 0.0
                    && pn.kind.is_town_npc_like()
                    && pn.kind.ai_style() == 7
                    && !pn.kind.is_town_pet();
                if partner_can_talk {
                    let partner_probe = crate::emotes::NpcEmoteProbe {
                        world: probe.world,
                        player: *partner_emote_player.unwrap_or(emote_player),
                        npcs: probe.npcs,
                        party_is_up: probe.party_is_up,
                        cloud_bg_active: probe.cloud_bg_active,
                        expert_mode: probe.expert_mode,
                    };
                    let emote = crate::emotes::pick_npc_emote(
                        rng,
                        &partner_probe,
                        partner_index as u32,
                        Some(self_index),
                    );
                    fx.bubbles.push((emote, partner_index as u32, 90));
                }
            }
        }
        if counter == 216.0 || counter == 320.0 {
            let num94 = if counter == 216.0 { 70 } else { 100 };
            let emote =
                crate::emotes::pick_npc_emote(rng, &probe, self_index, partner_other);
            fx.bubbles.push((emote, self_index, num94));
        }
    }
    if ai0 == 16.0 && (counter == 40.0 || counter == 100.0 || counter == 160.0) {
        // `:70232`/`:70260`/`:70288` numbers and `:70296-70397` picker.
        let num98 = if counter == 160.0 { 75 } else { 45 };
        let partner_f = npc.ai[2];
        let partner_index = if partner_f >= 0.0 && partner_f < npcs.len() as f32 {
            partner_f as usize
        } else {
            usize::MAX
        };
        let partner = npcs.get(partner_index);
        let num99 = npc.local_ai[2] as i32;
        let num100 = npc.local_ai[3] as i32;
        let (mut num101, mut num102) = match partner {
            Some(p) => (p.local_ai[3] as i32, p.local_ai[2] as i32),
            None => (0, 0),
        };
        let num103 = 3 - num99 - num100;
        let num104 = if counter == 40.0 {
            1
        } else if counter == 100.0 {
            2
        } else {
            3
        };
        let num105 = 3 - num104;
        let mut num106: i32 = -1;
        let mut num107: i32 = 0;
        while num106 < 0 {
            num107 += 1;
            if num107 >= 100 {
                break;
            }
            num106 = rng.next_max(2);
            if num106 == 0 && num102 >= num100 {
                num106 = -1;
            }
            if num106 == 1 && num101 >= num99 {
                num106 = -1;
            }
            if num106 == -1 && num105 <= num103 {
                num106 = 2;
            }
        }
        if num106 == 0 {
            if partner.is_some() {
                fx.partner_inc = Some((partner_index as u32, 3));
            }
            num101 += 1;
        }
        if num106 == 1 {
            if partner.is_some() {
                fx.partner_inc = Some((partner_index as u32, 2));
            }
            num102 += 1;
        }
        // `Utils.SelectRandom<int>(Main.rand, 38, 37, 36)` (`Utils.cs:2620-2623`).
        let mut num108 = match rng.next_max(3) {
            0 => 38,
            1 => 37,
            _ => 36,
        };
        let mut num109 = num108;
        match num106 {
            0 => {
                num109 = match num108 {
                    38 => 37,
                    37 => 36,
                    _ => 38,
                };
            }
            1 => {
                num109 = match num108 {
                    38 => 36,
                    37 => 38,
                    _ => 37,
                };
            }
            _ => {}
        }
        if num105 == 0 {
            if num101 >= 2 {
                num108 -= 3;
            }
            if num102 >= 2 {
                num109 -= 3;
            }
        }
        fx.bubbles.push((num108, self_index, num98));
        let partner_anchor = if partner_f >= 0.0 { partner_f as u32 } else { 0 };
        fx.bubbles.push((num109, partner_anchor, num98));
    }
    fx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(vx: f32, vy: f32) -> FrameInput {
        FrameInput { vx, vy, ..Default::default() }
    }

    fn rows_over(kind: FindFrameMid1Kind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_mid1(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The eleven `Main.npcFrameCount` rows, counted entry-by-entry out of
    /// the `Main.cs:2047-2073` initializer and cross-checked against the
    /// port's `NPC_FRAME_COUNT` table.
    #[test]
    fn the_mid1_frame_counts_match_the_main_initializer() {
        let table = [
            (FindFrameMid1Kind::IceBat, 150, 4),
            (FindFrameMid1Kind::Lavabat, 151, 4),
            (FindFrameMid1Kind::GiantFlyingFox, 152, 4),
            (FindFrameMid1Kind::RedDevil, 156, 5),
            (FindFrameMid1Kind::VampireBat, 158, 4),
            (FindFrameMid1Kind::Vampire, 159, 15),
            (FindFrameMid1Kind::Truffle, 160, 23),
            (FindFrameMid1Kind::Frankenstein, 162, 15),
            (FindFrameMid1Kind::BlackRecluse, 163, 8),
            (FindFrameMid1Kind::WallCreeper, 164, 5),
            (FindFrameMid1Kind::WallCreeperWall, 165, 4),
        ];
        for (kind, vanilla, count) in table {
            assert_eq!(kind.vanilla_type(), vanilla, "{kind:?} id");
            assert_eq!(kind.frame_count(), count, "{kind:?} npcFrameCount");
            assert_eq!(
                crate::render::entities::npc_rows(vanilla as u16),
                count,
                "{kind:?} vs the port's NPC_FRAME_COUNT"
            );
            assert_eq!(find_frame_kind_for_cs_id(vanilla as u16), Some(kind), "{kind:?} cs_id map");
        }
    }

    /// The `cs_id` helper maps exactly the eleven mid-1 ids and nothing
    /// else — the 157 Arapaima stays `None` (style16-owned, S12 c1183).
    #[test]
    fn the_cs_id_hook_maps_only_the_eleven_mid1_ids() {
        for id in 0u16..=697 {
            let mapped = find_frame_kind_for_cs_id(id);
            let in_set = matches!(
                id,
                150 | 151 | 152 | 156 | 158 | 159 | 160 | 162 | 163 | 164 | 165
            );
            assert_eq!(mapped.is_some(), in_set, "cs_id {id}");
        }
        assert_eq!(find_frame_kind_for_cs_id(157), None, "157 is style16-owned");
    }

    /// The bat flap group (`NPC.cs:75734-75770`): the velocity-sign flip
    /// (0 leaves it), the 0.1 tilt, the 6-tick strip over the full 4
    /// rows. The flap rows here are pure/RNG-free; the Lavabat's
    /// unconditional dust (`:75741-75743`) and the IceBat's
    /// `Main.rand.Next(10) == 0`-gated dust (`:75744-75751`) are drawn in
    /// `npc.rs::Npc::find_frame_bat_dust` (the live `UpdateNPCs` stream).
    #[test]
    fn the_bat_group_flaps_four_rows_every_six_ticks() {
        for kind in [
            FindFrameMid1Kind::IceBat,
            FindFrameMid1Kind::Lavabat,
            FindFrameMid1Kind::GiantFlyingFox,
            FindFrameMid1Kind::VampireBat,
        ] {
            let mut s = FrameState::default();
            let i = input(-2.0, 0.0);
            find_frame_mid1(kind, &mut s, &i);
            assert_eq!(s.sprite_dir, -1, "{kind:?} flip");
            assert_eq!(s.rotation, -0.2, "{kind:?} tilt");
            assert_eq!(
                rows_over(kind, i, 24),
                [
                    0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 0
                ],
                "{kind:?} strip"
            );
            // vx == 0 leaves the flip alone.
            let mut s = FrameState { sprite_dir: -1, ..Default::default() };
            find_frame_mid1(kind, &mut s, &input(0.0, 0.0));
            assert_eq!(s.sprite_dir, -1, "{kind:?} zero-velocity flip hold");
        }
    }

    /// The RedDevil (`NPC.cs:74851-74863`): the `direction` flip, the
    /// 0.1 tilt, the 20-tick counter wrap with the row off
    /// `(int)counter / 4` (rows 0..4).
    #[test]
    fn the_red_devil_reads_its_row_off_the_twenty_tick_counter() {
        let mut i = input(3.0, 0.0);
        i.direction = -1;
        let mut s = FrameState::default();
        find_frame_mid1(FindFrameMid1Kind::RedDevil, &mut s, &i);
        assert_eq!(s.sprite_dir, -1);
        assert_eq!(s.rotation, 0.3);
        // counter 1..20 → rows 0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,0.
        assert_eq!(
            rows_over(FindFrameMid1Kind::RedDevil, i, 20),
            [0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 0]
        );
    }

    /// The humanoid group's idle/air split: the Vampire's air row is
    /// pinned to 0 (`NPC.cs:70562`), the Truffle/Frankenstein keep the
    /// group's row 1; the idle stands row 0; the airborne tick never
    /// writes `spriteDirection`.
    #[test]
    fn the_humanoid_group_idle_and_air_rows_follow_the_pin_list() {
        let mut s = FrameState { sprite_dir: -1, ..Default::default() };
        find_frame_mid1(FindFrameMid1Kind::Vampire, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
        // The idle tick ran with direction 1 → the grounded flip wrote
        // +1; the air tick itself never writes the flip.
        find_frame_mid1(FindFrameMid1Kind::Vampire, &mut s, &input(0.0, 2.0));
        assert_eq!((s.row, s.counter, s.sprite_dir), (0, 0.0, 1));
        for kind in [FindFrameMid1Kind::Truffle, FindFrameMid1Kind::Frankenstein] {
            find_frame_mid1(kind, &mut s, &input(0.0, 1.0));
            assert_eq!(s.row, 1, "{kind:?} air row");
        }
    }

    /// The Vampire/Frankenstein walk (`NPC.cs:70467-70499`): `|vx|*2+1`
    /// = 3 a tick at vx 1, the step at > 6 (every 3rd tick), the floor
    /// row 2 and the wrap at the full 15 back to 2 (num57 = 0).
    #[test]
    fn the_vampire_walk_wraps_at_the_full_fifteen_rows() {
        for kind in [FindFrameMid1Kind::Vampire, FindFrameMid1Kind::Frankenstein] {
            let mut s = FrameState::default();
            let i = input(1.0, 0.0);
            let mut rows = Vec::new();
            for _ in 0..6 {
                find_frame_mid1(kind, &mut s, &i);
                rows.push(s.row);
            }
            assert_eq!(rows, [2, 2, 3, 3, 3, 4], "{kind:?}");
            // Row 14 + one step = 15 → the wrap to 2.
            s.row = 14;
            s.counter = 6.0;
            find_frame_mid1(kind, &mut s, &i);
            assert_eq!(s.row, 2, "{kind:?} wrap");
        }
    }

    /// The Truffle walk (`NPC.cs:70496`'s `num57` = ExtraFramesCount[160]
    /// = 7): the wrap band stops at 23 - 7 = 16, so row 15 + one step =
    /// 16 wraps to 2 — the attack rows 16..22 are never walked.
    #[test]
    fn the_truffle_walk_wraps_before_its_seven_attack_rows() {
        let mut s = FrameState::default();
        let i = input(1.0, 0.0);
        s.row = 15;
        s.counter = 6.0;
        find_frame_mid1(FindFrameMid1Kind::Truffle, &mut s, &i);
        assert_eq!(s.row, 2, "the wrap at 23 - 7 = 16");
        // The grounded flip rides direction ±1 only.
        let mut s = FrameState { sprite_dir: -1, ..Default::default() };
        let mut i = input(1.0, 0.0);
        i.direction = 0;
        find_frame_mid1(FindFrameMid1Kind::Truffle, &mut s, &i);
        assert_eq!(s.sprite_dir, -1, "direction 0 leaves the flip");
    }

    /// The BlackRecluse (`NPC.cs:74175-74215`): the air pins counter -12
    /// and rows 5/6; the ground's `|vx|*1.1` bands pick rows 6/7/1/2/3
    /// from the -12 start, and the `else` reset holds the row.
    #[test]
    fn the_black_recluse_lands_from_minus_twelve_through_the_bands() {
        // Air rising → row 5, counter -12.
        let mut s = FrameState::default();
        find_frame_mid1(FindFrameMid1Kind::BlackRecluse, &mut s, &input(0.0, -1.0));
        assert_eq!((s.row, s.counter), (5, -12.0));
        // Air falling → row 6.
        find_frame_mid1(FindFrameMid1Kind::BlackRecluse, &mut s, &input(0.0, 1.0));
        assert_eq!((s.row, s.counter), (6, -12.0));
        // Ground at vx 0 adds NOTHING (`|vx| * 1.1` = 0): the -12
        // landing counter parks in the `< -6` band (row 6) forever.
        let ground = input(0.0, 0.0);
        let mut s = FrameState { counter: -12.0, ..Default::default() };
        for _ in 0..8 {
            find_frame_mid1(FindFrameMid1Kind::BlackRecluse, &mut s, &ground);
            assert_eq!((s.row, s.counter), (6, -12.0));
        }
        // The band boundaries (`:74191-74210`): preset counters ride
        // rows 6 (<-6), 7 (-6..0), 1 (0..6), 2 (6..12), 3 (12..18);
        // >= 18 resets the counter and HOLDS the row.
        for (counter, row) in
            [(-12.0, 6u32), (-6.0, 7), (-0.5, 7), (0.0, 1), (6.0, 2), (12.0, 3)]
        {
            let mut s = FrameState { counter, row: 0, ..Default::default() };
            find_frame_mid1(FindFrameMid1Kind::BlackRecluse, &mut s, &ground);
            assert_eq!((s.row, s.counter), (row, counter), "counter {counter}");
        }
        let mut s = FrameState { counter: 18.0, row: 3, ..Default::default() };
        find_frame_mid1(FindFrameMid1Kind::BlackRecluse, &mut s, &ground);
        assert_eq!((s.row, s.counter), (3, 0.0), "the else holds the row");
        // The walk at vx 10 (`10 * 1.1f` = 11.0 exactly in f32): from
        // the -12 landing, tick 1 → -1 (row 7), tick 2 → 10 (row 2),
        // tick 3 → 21 → the reset (row holds 2, counter 0).
        let run = input(10.0, 0.0);
        let mut s = FrameState { counter: -12.0, ..Default::default() };
        find_frame_mid1(FindFrameMid1Kind::BlackRecluse, &mut s, &run);
        assert_eq!((s.row, s.counter), (7, -1.0));
        find_frame_mid1(FindFrameMid1Kind::BlackRecluse, &mut s, &run);
        assert_eq!((s.row, s.counter), (2, 10.0));
        find_frame_mid1(FindFrameMid1Kind::BlackRecluse, &mut s, &run);
        assert_eq!((s.row, s.counter), (2, 0.0));
        // The direction flip on the ground.
        let mut i = input(0.0, 0.0);
        i.direction = -1;
        let mut s = FrameState::default();
        find_frame_mid1(FindFrameMid1Kind::BlackRecluse, &mut s, &i);
        assert_eq!(s.sprite_dir, -1);
    }

    /// The WallCreeper (`NPC.cs:74031-74059`): the air pins rows 4/0
    /// with counter 0; the ground's WHILE loop steps a row per 6 keeping
    /// the remainder, wrapping past row 3 to 0.
    #[test]
    fn the_wall_creeper_while_loop_keeps_the_remainder() {
        // Air rising → row 4; falling → row 0.
        let mut s = FrameState::default();
        find_frame_mid1(FindFrameMid1Kind::WallCreeper, &mut s, &input(0.0, -1.0));
        assert_eq!((s.row, s.counter), (4, 0.0));
        find_frame_mid1(FindFrameMid1Kind::WallCreeper, &mut s, &input(0.0, 1.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
        // Ground at vx 6: 6.6 a tick → one step a tick (remainder 0.6
        // accumulates); from row 0 the rows climb 1,2,3,0,1,…
        let run = input(6.0, 0.0);
        let mut s = FrameState::default();
        let mut rows = Vec::new();
        for _ in 0..5 {
            find_frame_mid1(FindFrameMid1Kind::WallCreeper, &mut s, &run);
            rows.push(s.row);
        }
        assert_eq!(rows, [1, 2, 3, 0, 1]);
        // A fast tick steps several rows at once: counter 0 + |vx|*1.1
        // = 26.4 → four steps (26.4-6*4 = 2.4), row 0 → 1 → 2 → 3 → 0.
        let mut s = FrameState::default();
        find_frame_mid1(FindFrameMid1Kind::WallCreeper, &mut s, &input(24.0, 0.0));
        assert_eq!(s.row, 0);
        assert!((s.counter - 2.4).abs() < 1e-4, "remainder {}", s.counter);
    }

    /// The WallCreeperWall (`NPC.cs:74060-74093`): the
    /// `(|vx|+|vy|)*0.5` accumulator's 6/12/18/24 bands over rows
    /// 0/1/2/3, the `else` reset holding the row, no sprite write.
    #[test]
    fn the_wall_creeper_wall_climbs_four_bands_and_holds_the_reset() {
        let mut s = FrameState { sprite_dir: -1, rotation: 0.5, ..Default::default() };
        // (|vx|+|vy|) = 4 → +2 a tick: counter 2,4,6,…,24.
        let i = input(2.0, 2.0);
        let mut rows = Vec::new();
        for _ in 0..13 {
            find_frame_mid1(FindFrameMid1Kind::WallCreeperWall, &mut s, &i);
            rows.push(s.row);
        }
        // 2,4 → 0; 6,8,10 → 1; 12,14,16 → 2; 18,20,22 → 3; 24 → reset
        // (row holds 3); then 2 → 0.
        assert_eq!(rows, [0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 0]);
        assert_eq!(s.sprite_dir, -1, "no flip write");
        assert_eq!(s.rotation, 0.5, "no rotation write");
    }

    /// S12 c1184 — the Truffle (160) town pose chain
    /// (`NPC.cs:69541-70403`, `num60` = 23 − AttackFrameCount[160] 2 =
    /// 21, AttackTime[160] = 60): the previously unported 6/9/10/13/
    /// 12/14/15/18/24/25/1001 and 3/4/16/17 states write their C# rows
    /// and counters (the host, `Main.netMode != 1` arms).
    #[test]
    fn the_truffle_town_pose_chain_covers_the_remaining_states() {
        let pose = |ai0: f32, ai1: f32, ai2: f32| FrameInput {
            ai: [ai0, ai1, ai2, 0.0],
            ..input(0.0, 0.0)
        };
        let tick = |s: &mut FrameState, i: FrameInput| {
            find_frame_mid1(FindFrameMid1Kind::Truffle, s, &i);
        };

        // ai[0] == 6 (`:69867-69899`): the wave table row at counter 16,
        // the off-band reset before the table, and the >= 300 wrap.
        let mut s = FrameState { row: 17, counter: 15.0, ..Default::default() };
        tick(&mut s, pose(6.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (17, 16.0), "counter 16 -> num60 - 4");
        let mut s = FrameState { row: 5, counter: 10.0, ..Default::default() };
        tick(&mut s, pose(6.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "off-band row resets first");
        let mut s = FrameState { row: 17, counter: 299.0, ..Default::default() };
        tick(&mut s, pose(6.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), ">= 300 resets the counter");

        // ai[0] == 9 (`:69941-69962`): the ai[1]-gated reach bands.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(9.0, 20.0, 0.0));
        assert_eq!((s.row, s.counter), (16, 10.0), "[10,16) -> num60 - 5");
        let mut s = FrameState { row: 0, counter: 4.0, ..Default::default() };
        tick(&mut s, pose(9.0, 12.0, 0.0));
        assert_eq!((s.row, s.counter), (16, 5.0), "ai[1] < 16 overrides to num60 - 5");
        let mut s = FrameState { row: 0, counter: 4.0, ..Default::default() };
        tick(&mut s, pose(9.0, 5.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 5.0), "ai[1] < 10 overrides to 0");

        // ai[0] == 18 (`:69963-69996`): the `count - 2` override at the
        // tail; the off-band reset still zeroes the counter.
        let mut s = FrameState { row: 20, counter: 3.0, ..Default::default() };
        tick(&mut s, pose(18.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (21, 4.0), "count 23 - 2 = 21, counter kept");
        let mut s = FrameState { row: 5, counter: 3.0, ..Default::default() };
        tick(&mut s, pose(18.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (21, 0.0), "off-band zeroes the counter");

        // ai[0] == 10 / 13 (`:69997-70017`): the 10/6/6/6/6 sweep over
        // num60..num60 + 3 (the type-633 override is not 160).
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(10.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (21, 10.0), "[10,16) -> num60");
        let mut s = FrameState { row: 0, counter: 15.0, ..Default::default() };
        tick(&mut s, pose(13.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (22, 16.0), "[16,22) -> num60 + 1");
        let mut s = FrameState { row: 23, counter: 15.0, ..Default::default() };
        tick(&mut s, pose(10.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (22, 16.0), "in-band row kept into the next band");
        let mut s = FrameState { row: 0, counter: 33.0, ..Default::default() };
        tick(&mut s, pose(10.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 34.0), ">= 34 falls back to 0");
        let mut s = FrameState { row: 5, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(10.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "off-band resets counter and row");

        // ai[0] == 15 (`:70018-70043`): AttackTime[160] = 60 picks the
        // four attack rows.
        let mut s = FrameState::default();
        tick(&mut s, pose(15.0, 40.0, 0.0));
        assert_eq!((s.row, s.counter), (21, 1.0), "40/60 > 0.65 -> num60");
        let mut s = FrameState::default();
        tick(&mut s, pose(15.0, 30.0, 0.0));
        assert_eq!(s.row, 23, "30/60 = 0.5 -> num60 + 2");
        let mut s = FrameState::default();
        tick(&mut s, pose(15.0, 21.0, 0.0));
        assert_eq!(s.row, 24, "21/60 = 0.35 -> num60 + 3");
        let mut s = FrameState::default();
        tick(&mut s, pose(15.0, 0.0, 0.0));
        assert_eq!(s.row, 0, "ai[1] == 0 -> 0");

        // ai[0] == 25 (`:70044-70047`): row 1, counter untouched.
        let mut s = FrameState { row: 5, counter: 7.0, ..Default::default() };
        tick(&mut s, pose(25.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (1, 7.0));

        // ai[0] == 12 (`:70048-70060`): num60 + GetShootingFrame(ai[2]).
        for (ai2, row) in [(0.0f32, 17u32), (0.2, 23), (0.4, 24), (-0.5, 21)] {
            let mut s = FrameState::default();
            tick(&mut s, pose(12.0, 0.0, ai2));
            assert_eq!((s.row, s.counter), (row, 1.0), "ai[2] = {ai2}");
        }
        let mut s = FrameState { row: 5, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(12.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (17, 0.0), "off-band resets the counter");

        // ai[0] == 14 / 24 (`:70061-70089`): 12-tick alternation and the
        // ai[0] == 24 >= 240 row-0 snap.
        let mut s = FrameState { row: 0, counter: 11.0, ..Default::default() };
        tick(&mut s, pose(14.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (21, 12.0), "12 % 12 * 2 < 12 -> num60");
        let mut s = FrameState { row: 0, counter: 17.0, ..Default::default() };
        tick(&mut s, pose(14.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (22, 18.0), "num60 + 1");
        let mut s = FrameState { row: 0, counter: 239.0, ..Default::default() };
        tick(&mut s, pose(24.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 240.0), "ai[0] == 24 snap at 240");

        // ai[0] == 1001 (`:70090-70094`): bow frame, counter zeroed.
        let mut s = FrameState { row: 5, counter: 7.0, ..Default::default() };
        tick(&mut s, pose(1001.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (20, 0.0));

        // CanTalk 3/4 (`:70095-70194`): the host arms at the exact
        // emote counters (216 talker / 320 talker / 70 listener) stay 0.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(3.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (16, 10.0), "talker [10,16) -> num60 - 5");
        let mut s = FrameState { row: 0, counter: 215.0, ..Default::default() };
        tick(&mut s, pose(3.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 216.0), "talker 216 emote arm");
        tick(&mut s, pose(3.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (19, 217.0), "talker 217 -> num60 - 2");
        let mut s = FrameState { row: 0, counter: 319.0, ..Default::default() };
        tick(&mut s, pose(3.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 320.0), "talker 320 emote arm");
        tick(&mut s, pose(3.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (19, 321.0), "321 % 16 < 8 -> num60 - 2");
        let mut s = FrameState { row: 0, counter: 69.0, ..Default::default() };
        tick(&mut s, pose(4.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 70.0), "listener 70 emote arm");
        tick(&mut s, pose(4.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (19, 71.0), "71 % 16 < 8 -> num60 - 2");
        let mut s = FrameState { row: 0, counter: 165.0, ..Default::default() };
        tick(&mut s, pose(4.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (17, 166.0), "[166,186) -> num60 - 4");
        let mut s = FrameState { row: 0, counter: 324.0, ..Default::default() };
        tick(&mut s, pose(4.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (20, 325.0), "[320,326) -> num60 - 1");
        let mut s = FrameState { row: 0, counter: 419.0, ..Default::default() };
        tick(&mut s, pose(4.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "420-tick wrap");

        // CanTalk 16/17 (`:70195-70398`): both halves share the nod
        // strip; 40/100/160 host emote arms stay 0.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(16.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (16, 10.0), "nod [10,16) -> num60 - 5");
        let mut s = FrameState { row: 0, counter: 39.0, ..Default::default() };
        tick(&mut s, pose(17.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 40.0), "nod 40 emote arm");
        tick(&mut s, pose(17.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (17, 41.0), "[40,70) -> num60 - 4");
        let mut s = FrameState { row: 0, counter: 99.0, ..Default::default() };
        tick(&mut s, pose(16.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 100.0), "nod 100 emote arm");
        let mut s = FrameState { row: 0, counter: 159.0, ..Default::default() };
        tick(&mut s, pose(16.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 160.0), "nod 160 emote arm");
        let mut s = FrameState { row: 0, counter: 219.0, ..Default::default() };
        tick(&mut s, pose(16.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (16, 220.0), "[220,226) -> num60 - 5");
        let mut s = FrameState { row: 0, counter: 225.0, ..Default::default() };
        tick(&mut s, pose(16.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 226.0), ">= 226 -> 0");
        let mut s = FrameState { row: 0, counter: 419.0, ..Default::default() };
        tick(&mut s, pose(16.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "420-tick wrap");

        // CanTalk is false for the Vampire/Frankenstein (aiStyle 3, no
        // townNPC): the 3/4 and 16/17 tables must NOT run.
        let mut s = FrameState { row: 17, counter: 5.0, ..Default::default() };
        find_frame_mid1(
            FindFrameMid1Kind::Vampire,
            &mut s,
            &FrameInput { ai: [3.0, 0.0, 0.0, 0.0], ..input(0.0, 0.0) },
        );
        assert_eq!((s.row, s.counter), (0, 0.0), "CanTalk false falls to idle");
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        find_frame_mid1(
            FindFrameMid1Kind::Frankenstein,
            &mut s,
            &FrameInput { ai: [16.0, 0.0, 0.0, 0.0], ..input(0.0, 0.0) },
        );
        assert_eq!((s.row, s.counter), (0, 0.0), "CanTalk false skips the nod table");
    }

    /// c12267 — `NPC.frameCounter` is a C# `double` (`NPC.cs:6499`): the
    /// WallCreeperWall float increment `(|vx| + |vy|) * 0.5f` (0.2f at
    /// vx = 0.4) promotes to f64 before adding, so 30 ticks reach
    /// 6.0000000894 >= 6.0 (row 1); an f32 sum stalls at ~5.9999986.
    #[test]
    fn the_wall_creeper_wall_counter_accumulates_in_double() {
        let mut s = FrameState::default();
        let i = input(0.4, 0.0);
        for _ in 0..29 {
            find_frame_mid1(FindFrameMid1Kind::WallCreeperWall, &mut s, &i);
        }
        assert_eq!(s.row, 0, "29 ticks: counter still < 6.0");
        find_frame_mid1(FindFrameMid1Kind::WallCreeperWall, &mut s, &i);
        assert_eq!(s.row, 1, "30 ticks: double counter 6.0000000894 >= 6.0");
    }

    /// A02-0070 — the humanoid town-pose side effects already live in
    /// [`town_pose_fx_tail`] for 550 DD2Bartender and 453 SkeletonMerchant:
    /// the `ai[0] == 6` bullet-hell wave-edge eight-dust burst
    /// (`NPC.cs:69879-69893`: 8x `Next(139, 143)` + `NextFloat` on the caller
    /// stream), the `ai[0] == 16` gossip picker (`:70296-70397`: the
    /// `Next(2)` loop, `SelectRandom(38, 37, 36)`, partner `localAI[2]/[3]`
    /// increment, two lifetime-45 bubbles) and the `ai[0] == 11` emote 89
    /// (`:69846-69850`), which is queued ONCE (the tail owns it; the
    /// DD2Bartender FindFrame arm no longer duplicates it on `wants_emote`).
    #[test]
    fn a02_0070_town_pose_side_effects_cover_453_and_550() {
        use crate::npc::{Npc, NpcKind};
        let world = tr_core::World::new("m067".into(), 60, 60);
        let dctx = crate::npc::permissive_dust_ctx(&world);
        let emote_player = crate::emotes::NpcEmotePlayer::default();
        for (kind, partner_kind) in [
            (NpcKind::DD2Bartender, NpcKind::SkeletonMerchant),
            (NpcKind::SkeletonMerchant, NpcKind::DD2Bartender),
        ] {
            let num60 = kind.humanoid_frame_count() - kind.attack_frame_count();
            // `:69879-69893`: grounded ai[0] == 6 on the num60-5 -> num60-4
            // edge spawns the eight-dust burst and advances the stream.
            let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            n.vy = 0.0;
            n.ai[0] = 6.0;
            n.frame = num60 - 4;
            n.frame_counter = 16.0;
            let mut rng = tr_core::UnifiedRandom::new(0x5eed);
            let rng_before = rng.clone();
            let mut dust = tr_core::particles::DustPool::new();
            let mut gore = tr_core::gore::GorePool::new();
            let fx = town_pose_fx_tail(
                &n, 0, num60 - 5, &mut rng, &mut dust, &dctx, &mut gore, &world,
                std::slice::from_ref(&n), &emote_player, false, false, 0.0,
            );
            let spawned = dust
                .slots()
                .iter()
                .filter(|d| d.active && (139..=142).contains(&d.dust_type))
                .count();
            assert_eq!(spawned, 8, "{kind:?}: the ai[0]==6 eight-dust burst");
            assert!(fx.bubbles.is_empty());
            assert!(rng != rng_before, "{kind:?}: the burst draws on the caller stream");
            // Off the edge (prev_row != num60 - 5) the burst is silent.
            let mut rng_off = tr_core::UnifiedRandom::new(0x5eed);
            let rng_off_before = rng_off.clone();
            let mut dust_off = tr_core::particles::DustPool::new();
            let mut gore_off = tr_core::gore::GorePool::new();
            let _ = town_pose_fx_tail(
                &n, 0, 0, &mut rng_off, &mut dust_off, &dctx, &mut gore_off, &world,
                std::slice::from_ref(&n), &emote_player, false, false, 0.0,
            );
            assert_eq!(rng_off, rng_off_before, "{kind:?}: no draw off the edge");
            assert!(!dust_off.slots().iter().any(|d| d.active));

            // `:70195-70397`: ai[0] == 16 at counter 40 picks the partner
            // emote pair (two lifetime-45 bubbles, anchors self + partner)
            // and increments the partner's localAI[2] or [3].
            let mut a = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            a.vy = 0.0;
            a.ai[0] = 16.0;
            a.ai[2] = 1.0;
            a.frame_counter = 40.0;
            a.local_ai[2] = 1.0;
            let p = Npc::new(partner_kind, 140.0, 100.0, -1, 0.0);
            let npcs = [a, p];
            let mut rng16 = tr_core::UnifiedRandom::new(0x5eed);
            let rng16_before = rng16.clone();
            let mut dust16 = tr_core::particles::DustPool::new();
            let mut gore16 = tr_core::gore::GorePool::new();
            let fx = town_pose_fx_tail(
                &npcs[0], 0, 0, &mut rng16, &mut dust16, &dctx, &mut gore16, &world,
                &npcs, &emote_player, false, true, 0.0,
            );
            assert_eq!(fx.bubbles.len(), 2, "{kind:?}: two gossip bubbles");
            assert!(fx.bubbles.iter().all(|&(_, _, life)| life == 45));
            assert_eq!(
                (fx.bubbles[0].1, fx.bubbles[1].1),
                (0, 1),
                "{kind:?}: self + partner anchors"
            );
            assert!(rng16 != rng16_before, "{kind:?}: the picker draws on the stream");
            assert!(
                matches!(fx.partner_inc, None | Some((1, 2))),
                "{kind:?}: partner localAI[2] bump or no bump (num106 1/2)"
            );

            // `:69846-69850`: ai[0] == 11 row 0 -> num60-1 queues exactly one
            // emote-89 bubble in the tail; FindFrame leaves `wants_emote` empty.
            let mut b = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            b.vy = 0.0;
            b.ai[0] = 11.0;
            b.frame = 0;
            b.frame_counter = 19.0;
            b.frame_counter_f64 = 19.0;
            let mut rng11 = tr_core::UnifiedRandom::new(0x5eed);
            b.find_frame_with_rng(&mut rng11);
            assert_eq!(
                (b.frame, b.frame_counter_f64),
                (num60 - 1, 0.0),
                "{kind:?}: counter 20 raises to num60 - 1"
            );
            assert!(
                b.wants_emote.is_none(),
                "{kind:?}: the FindFrame arm must not queue a second emote-89"
            );
            let mut dust11 = tr_core::particles::DustPool::new();
            let mut gore11 = tr_core::gore::GorePool::new();
            let fx = town_pose_fx_tail(
                &b, 0, 0, &mut rng11, &mut dust11, &dctx, &mut gore11, &world,
                std::slice::from_ref(&b), &emote_player, false, false, 0.0,
            );
            assert_eq!(fx.bubbles, vec![(89, 0, 90)], "{kind:?}: exactly one emote 89");
        }
    }

    /// C0331 — `NPC.cs:70007-70015`: the Zoologist (type 633) overrides
    /// `num80/num81` to 0/2 in the `ai[0] == 10/13` attack ladder
    /// (thresholds 0/2/4/6/8) instead of the default 10/6.
    #[test]
    fn a5_c0331_zoologist_633_uses_the_zero_two_attack_ladder() {
        let env = FrameEnv::default();
        // Real Zoologist row: npcFrameCount 23, AttackFrameCount 4 -> num60 = 19.
        let mut state = (0u32, 0.0f64);
        let expect = [
            (19u32, 1.0f64),
            (20, 2.0),
            (20, 3.0),
            (21, 4.0),
            (21, 5.0),
            (22, 6.0),
            (22, 7.0),
            (0, 8.0),
        ];
        for (i, want) in expect.into_iter().enumerate() {
            let ai0 = if i == 0 { 10.0 } else if i == 4 { 13.0 } else { 10.0 };
            let got = humanoid_town_pose_full_typed(
                633, ai0, 0.0, 0.0, state.0, state.1, 23, 4, 34, true, &env,
            )
            .expect("ai[0] 10/13 owns the tick");
            state = got;
            assert_eq!(state, want, "633 tick {}", i + 1);
        }
        // Counter 9.. keeps falling in the >= 8 row-0 tail.
        let got = humanoid_town_pose_full_typed(
            633, 10.0, 0.0, 0.0, state.0, state.1, 23, 4, 34, true, &env,
        )
        .unwrap();
        assert_eq!(got, (0, 9.0));
        // Off-band row still resets the counter first, then lands on num60.
        let got = humanoid_town_pose_full_typed(
            633, 10.0, 0.0, 0.0, 5, 9.0, 23, 4, 34, true, &env,
        )
        .unwrap();
        assert_eq!(got, (19, 0.0));

        // Other types keep the 10/6 ladder (num60 = 19 with count 23, attack 4).
        let got = humanoid_town_pose_full_typed(
            0, 10.0, 0.0, 0.0, 0, 8.0, 23, 4, 34, true, &env,
        )
        .unwrap();
        assert_eq!(got, (0, 9.0), "default type: counter 9 is still the lead-in");
        let got = humanoid_town_pose_full_typed(
            0, 10.0, 0.0, 0.0, 0, 9.0, 23, 4, 34, true, &env,
        )
        .unwrap();
        assert_eq!(got, (19, 10.0), "default type: counter 10 -> num60");
        let got = humanoid_town_pose_full_typed(
            0, 10.0, 0.0, 0.0, 0, 15.0, 23, 4, 34, true, &env,
        )
        .unwrap();
        assert_eq!(got, (20, 16.0), "default type: counter 16 -> num60 + 1");
        let got = humanoid_town_pose_full_typed(
            160, 10.0, 0.0, 0.0, 0, 33.0, 23, 2, 60, true, &env,
        )
        .unwrap();
        assert_eq!(got, (0, 34.0), "Truffle 160 keeps the >= 34 fallback");
    }

    /// C0332 — `NPC.cs:67333-67343` + `:70058`: GetShootingFrame adds the
    /// type-specific post-shift for 228/229/209/22/368 (`-4` -> 1, then
    /// `circle_y >= -0.1` -> `num++`), while the other humanoid types
    /// keep the raw `-4/0/2/3` values.
    #[test]
    fn a5_c0332_shooters_get_the_type_specific_shooting_frame_shift() {
        let env = FrameEnv::default();
        // All five types: npcFrameCount 26, AttackFrameCount 5 -> num60 = 21.
        for ty in [228i32, 229, 209, 22, 368] {
            for (ai2, raw_row, shifted_row) in [
                // `-0.5` lands on the sequential `< -0.1` override (`num = 0`)
                // for the non-shooter, so raw row 21.
                (-0.5f32, 21u32, 21u32),
                (-0.2, 21, 21),
                (-0.1, 17, 23),
                (0.0, 17, 23),
                (0.1, 17, 23),
                (0.2, 23, 24),
                (0.3, 23, 24),
                (0.4, 24, 25),
            ] {
                let (row, counter) = humanoid_town_pose_full_typed(
                    ty, 12.0, 0.0, ai2, 0, 0.0, 26, 5, 34, true, &env,
                )
                .expect("ai[0] == 12 owns the tick");
                assert_eq!(counter, 1.0);
                assert_eq!(row, shifted_row, "type {ty} ai[2] = {ai2}");
                // Control: a non-shooter keeps the raw GetShootingFrame row.
                let (raw, _) = humanoid_town_pose_full_typed(
                    160, 12.0, 0.0, ai2, 0, 0.0, 26, 5, 34, true, &env,
                )
                .unwrap();
                assert_eq!(raw, raw_row, "non-shooter ai[2] = {ai2}");
                // The legacy typeless wrapper is the raw ladder too.
                let (wrapped, _) = humanoid_town_pose_full(
                    12.0, 0.0, ai2, 0, 0.0, 26, 5, 34, true, &env,
                )
                .unwrap();
                assert_eq!(wrapped, raw_row, "typeless wrapper ai[2] = {ai2}");
            }
        }
    }

    /// C0834 — `NPC.cs:70186`: the `counter == 70` bubble is anchored on the
    /// partner NPC, so `PickNPCEmote` resolves `FindClosest` from the
    /// partner's centre (`EmoteBubble.cs:241`), not the speaker's.
    #[test]
    fn a5_c0834_partner_emote_uses_partner_anchored_player_probe() {
        use crate::npc::{Npc, NpcKind};
        let world = tr_core::World::new("c0834".into(), 80, 80);
        let dctx = crate::npc::permissive_dust_ctx(&world);
        let emote_player = crate::emotes::NpcEmotePlayer {
            hp: 100,
            stat_life_max2: 100,
            ..Default::default()
        };
        let partner_player = crate::emotes::NpcEmotePlayer {
            hp: 10,
            stat_life_max2: 100,
            ..Default::default()
        };
        let mut a = Npc::new(NpcKind::DD2Bartender, 100.0, 100.0, 1, 0.0);
        a.vy = 0.0;
        a.ai[0] = 3.0;
        a.ai[2] = 1.0;
        a.frame_counter = 70.0;
        let p = Npc::new(NpcKind::SkeletonMerchant, 160.0, 100.0, -1, 0.0);
        let npcs = [a, p];
        let mut chosen = None;
        for seed in 1..=256 {
            let probe_s = crate::emotes::NpcEmoteProbe {
                world: &world,
                player: emote_player,
                npcs: &npcs,
                party_is_up: false,
                cloud_bg_active: 0.0,
                expert_mode: false,
            };
            let mut r_s = tr_core::UnifiedRandom::new(seed);
            let e_s = crate::emotes::pick_npc_emote(&mut r_s, &probe_s, 1, Some(0));
            let probe_p = crate::emotes::NpcEmoteProbe {
                player: partner_player,
                ..probe_s
            };
            let mut r_p = tr_core::UnifiedRandom::new(seed);
            let e_p = crate::emotes::pick_npc_emote(&mut r_p, &probe_p, 1, Some(0));
            if e_s != e_p {
                chosen = Some((seed, e_s, e_p));
                break;
            }
        }
        let (seed, e_speaker, e_partner) = chosen.expect("some seed distinguishes the probes");
        let mut rng = tr_core::UnifiedRandom::new(seed);
        let mut dust = tr_core::particles::DustPool::new();
        let mut gore = tr_core::gore::GorePool::new();
        let fx = town_pose_fx_tail_with_partner(
            &npcs[0], 0, 0, &mut rng, &mut dust, &dctx, &mut gore, &world, &npcs,
            &emote_player, Some(&partner_player), false, false, 0.0,
        );
        assert_eq!(fx.bubbles, vec![(e_partner, 1, 90)], "partner-anchored probe");
        // The legacy wrapper keeps the speaker fallback until the live caller
        // (world_sim/npcs.rs) supplies the partner view.
        let mut rng_w = tr_core::UnifiedRandom::new(seed);
        let mut dust_w = tr_core::particles::DustPool::new();
        let mut gore_w = tr_core::gore::GorePool::new();
        let fx_w = town_pose_fx_tail(
            &npcs[0], 0, 0, &mut rng_w, &mut dust_w, &dctx, &mut gore_w, &world, &npcs,
            &emote_player, false, false, 0.0,
        );
        assert_eq!(fx_w.bubbles, vec![(e_speaker, 1, 90)], "fallback speaker probe");
    }
}
