//! W4-f26 — FindFrame extra wave 3: the NEXT census batch of missing
//! case ids of `NPC.FindFrame` (`NPC.cs:67548-78849`), counted off the
//! ascending census after the d44/d46-d49/e13/e14 claims (the pushed
//! branches read: d44 owns 37/43/46/47/48/56/57/61/62/63/64/67, d46
//! 150/151/152/156/157/158/159/160/162/163/164/165, d47
//! 166/168/169/170/171/172/173/175/176/178/179/180, d48 355-366, d49
//! 367/374/375/377/378/379/380/430-434, e13 (per e14's header)
//! 37/43/46/47/48/56/61/62/63/64/67/69/73/74/83, e14
//! 84/93/94/101/102/103/116/120/121/137/141/142/148/149/181; the
//! wave-A/wave-B rosters on main cover the rest below 182). THIS
//! module implements **182/185/195/196/198/199/201/202/203/204/205/209/
//! 217/218/219** — the Floaty Gross, the Snow Flinx, the Lost Girl, the
//! Nymph, the Lihzahrd, the Lihzahrd Crawler, the three post-Plantera
//! dungeon skeletons, the Spiked Jungle Slime, the Moth, the Cyborg and
//! the three dye beetles (`ID/NPCID.cs:11435-11509`). It is NOT wired:
//! the bridge (`Npc::find_frame_wave_extra3`, `npc.rs`) has zero call
//! sites, and the first eight ids are dispatched LIVE to the verbatim
//! `npc_findframe_extra1` arms, so this module animates nothing (and
//! wiring its lookup as-is would double-tick that octet). The remaining
//! seven — 203/204/205/209 and 217/218/219 — have no arm reaching this
//! machine either: 217-219 are inlined in `npc.rs::find_frame`, and
//! 203/204/205/209 have no live `find_frame` arm anywhere. So the
//! "unclaimed" tally above is a census snapshot, not an ownership claim.
//! The next 15 (220/221/224/226/229/230/231/232/…) ride
//! `task/W4-f27-findframe-extra-4` (the co-lane).
//! Landed 6 kinds per commit; batch 3 carries the last 3.
//!
//! Shape: the kinds ARE in `NpcKind` (their roster waves landed), but no
//! `find_frame` arm reaches this bridge — see the liveness note above.
//! The frame machines stay pure functions over a small
//! [`FrameState`]/[`FrameInput`] pair (the `npc_findframe_a.rs` /
//! `npc_findframe_b.rs` S1-D-3 wave-A/B shape). The floater group's dust
//! spawns are types 60/634's (`NPC.cs:75788-75799` — neither is 182), but
//! the humanoid group DOES draw `Main.rand`: the `ai[0] == 6` wave burst
//! (8× `Main.rand.Next(139,143)` + `NextFloat`, dust 139-142,
//! `:69879-69893`) and the `ai[0] == 16/17` partner emote loop
//! (`:70296-70397`) are currently omitted here; they still owe the RNG +
//! dust/gore/emote context at wiring.
//!
//! Row convention: the port tracks frame ROW indices, not pixels —
//! the C#'s `num` (the sheet height / `Main.npcFrameCount[type]`,
//! `NPC.cs:67551-67558`) cancels out of every comparison, exactly as in
//! `npc.rs::find_frame`'s existing arms. The per-kind row counts are
//! `Main.npcFrameCount` (`Main.cs:2047`'s 697-entry initializer),
//! counted entry-by-entry in [`FindFrameExtra3Kind::frame_count`] and
//! cross-checked against the port's own `render/entities.rs::
//! NPC_FRAME_COUNT` table.
//!
//! Deliberate skips (recorded in docs/ANALYSIS.md "W4-f26 FindFrame
//! extra wave 3"):
//! * the floater group's type-60 dust (`NPC.cs:75788-75792`) and the
//!   type-634 `Main.rand.Next(10)` dust (`:75793-75799`) — neither is
//!   182; the 210/211 double-increment + `vx * 0.2` tilt
//!   (`:75809-75813`) and the 49/51/60/634 `num297--` (`:75817-75820`)
//!   are other kinds' too (182 flaps the FULL 5 rows every 6 ticks);
//! * the humanoid group's town `ai[0]` pose zones' side effects
//!   (`EmoteBubble.NewBubble*` with the `Main.rand` pick at
//!   `:70327`/`:70351`, the counter-50 dust/gore of `ai[0] == 11` at
//!   `:69821-69838`, the `ai[0] == 6` dust at `:69879-69893`; the
//!   637/638/656 talk pairs only — the port's `npc_findframe_pet`
//!   owns those kinds). The Cyborg (209) is the town member here: his
//!   20-22 zone (`:69559-69796`) has no case block, so the current row
//!   is held, and the town `ai[0]` ladder (`:69541-70402`,
//!   [`find_frame_extra3`]/[`find_frame_extra3_with`]) carries the pose
//!   strips with the emote/dust/gore side effects omitted. The two
//!   humanoid non-`FrameInput` reads — `Main.netMode` (the `3/4` and
//!   `16/17` ladders' `netMode == 1` client arms at `:70130`/`:70142`/
//!   `:70154` and `:70232`/`:70260`/`:70288`) and the
//!   `Main.rand.Next(20) == 0` roll of the `ai[0] == 11` hold
//!   (`:69840`) — arrive pre-resolved in [`FrameEnv`] on
//!   [`find_frame_extra3_with`]; the plain [`find_frame_extra3`] is
//!   their single-player / no-roll default. The walk/idle/air tail
//!   (`:70404-70570`) is carried too. The row ladders
//!   [`humanoid_wave_row`]/[`humanoid_talk_row`]/[`humanoid_nod_row`]
//!   are shared (`pub(crate)`) with `npc_findframe_extra11`'s
//!   DD2Bartender (the same `NPC.cs:69422-70571` case group). The
//!   aiStyle-3 fighters (185/196/198/201/202/203) never leave `ai[0]`
//!   0/1 (the turn counter, `NPC.cs:57381-57397` — the wave-B note).

// `#![allow(dead_code)]` — this module is a dead parity twin: the kinds
// ARE in `NpcKind`, but `find_frame` routes the 182..202 octet to
// `npc_findframe_extra1` and never calls the bridge here.
#![allow(dead_code)]

/// The extra-wave-3 kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameExtra3Kind {
    /// `NPCID.FloatyGross` = 182 (`NPCID.cs:11435`) — `case 182`
    /// (the 48/49/51/60/82/… floater group).
    FloatyGross,
    /// `NPCID.SnowFlinx` = 185 (`NPCID.cs:11441`) — the humanoid
    /// fighter group (`case 185`, `NPC.cs:69454`).
    SnowFlinx,
    /// `NPCID.LostGirl` = 195 (`NPCID.cs:11461`) — `case 195`.
    LostGirl,
    /// `NPCID.Nymph` = 196 (`NPCID.cs:11463`) — the humanoid fighter
    /// group (`case 196`, `NPC.cs:69455`).
    Nymph,
    /// `NPCID.Lihzahrd` = 198 (`NPCID.cs:11467`) — the humanoid
    /// fighter group (`case 198`, `NPC.cs:69457`).
    Lihzahrd,
    /// `NPCID.LihzahrdCrawler` = 199 (`NPCID.cs:11469`) — `case 199`.
    LihzahrdCrawler,
    /// `NPCID.HeadacheSkeleton` = 201 (`NPCID.cs:11473`) — the
    /// humanoid fighter group (`case 201`, `NPC.cs:69458`).
    HeadacheSkeleton,
    /// `NPCID.MisassembledSkeleton` = 202 (`NPCID.cs:11475`) — the
    /// humanoid fighter group (`case 202`, `NPC.cs:69459`).
    MisassembledSkeleton,
    /// `NPCID.PantlessSkeleton` = 203 (`NPCID.cs:11477`) — the
    /// humanoid fighter group (`case 203`, `NPC.cs:69460`).
    PantlessSkeleton,
    /// `NPCID.SpikedJungleSlime` = 204 (`NPCID.cs:11479`) — `case 204`
    /// (the 1/16/59/… slime group).
    SpikedJungleSlime,
    /// `NPCID.Moth` = 205 (`NPCID.cs:11481`) — `case 205`.
    Moth,
    /// `NPCID.Cyborg` = 209 (`NPCID.cs:11489`) — the humanoid TOWN
    /// group (`case 209`, `NPC.cs:69463`; `townNPC = true`,
    /// `NPC.cs:11724`).
    Cyborg,
    /// `NPCID.CochinealBeetle` = 217 (`NPCID.cs:11505`) — the crab
    /// group (`case 67/217/218/219`, `NPC.cs:75519-75522`).
    CochinealBeetle,
    /// `NPCID.CyanBeetle` = 218 (`NPCID.cs:11507`) — the crab group.
    CyanBeetle,
    /// `NPCID.LacBeetle` = 219 (`NPCID.cs:11509`) — the crab group.
    LacBeetle,
}

impl FindFrameExtra3Kind {
    /// The vanilla `NPC.type` — the `FindFrame` switch key.
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::FloatyGross => 182,
            Self::SnowFlinx => 185,
            Self::LostGirl => 195,
            Self::Nymph => 196,
            Self::Lihzahrd => 198,
            Self::LihzahrdCrawler => 199,
            Self::HeadacheSkeleton => 201,
            Self::MisassembledSkeleton => 202,
            Self::PantlessSkeleton => 203,
            Self::SpikedJungleSlime => 204,
            Self::Moth => 205,
            Self::Cyborg => 209,
            Self::CochinealBeetle => 217,
            Self::CyanBeetle => 218,
            Self::LacBeetle => 219,
        }
    }

    /// `Main.npcFrameCount[type]` (`Main.cs:2047`'s initializer,
    /// entry `type` on line `2049 + type/10`, slot `type % 10`) —
    /// cross-checked against `render/entities.rs::NPC_FRAME_COUNT`.
    pub fn frame_count(self) -> u32 {
        match self {
            Self::FloatyGross => 5,
            Self::SnowFlinx => 12,
            Self::LostGirl => 7,
            Self::Nymph => 14,
            Self::Lihzahrd => 16,
            Self::LihzahrdCrawler => 8,
            Self::HeadacheSkeleton => 15,
            Self::MisassembledSkeleton => 15,
            Self::PantlessSkeleton => 16,
            Self::SpikedJungleSlime => 2,
            Self::Moth => 3,
            Self::Cyborg => 26,
            Self::CochinealBeetle => 2,
            Self::CyanBeetle => 2,
            Self::LacBeetle => 2,
        }
    }
}

/// The vanilla type → this module's kind. DEAD SEAM: no production
/// caller. The 182..202 octet is dispatched LIVE to
/// `npc_findframe_extra1` (wiring this lookup as-is would double-tick
/// it), and the 203/204/205/209/217-219 half is not reached by
/// `find_frame` either. `None` outside the slice.
pub fn find_frame_kind_extra3(vanilla_type: i16) -> Option<FindFrameExtra3Kind> {
    Some(match vanilla_type {
        182 => FindFrameExtra3Kind::FloatyGross,
        185 => FindFrameExtra3Kind::SnowFlinx,
        195 => FindFrameExtra3Kind::LostGirl,
        196 => FindFrameExtra3Kind::Nymph,
        198 => FindFrameExtra3Kind::Lihzahrd,
        199 => FindFrameExtra3Kind::LihzahrdCrawler,
        201 => FindFrameExtra3Kind::HeadacheSkeleton,
        202 => FindFrameExtra3Kind::MisassembledSkeleton,
        203 => FindFrameExtra3Kind::PantlessSkeleton,
        204 => FindFrameExtra3Kind::SpikedJungleSlime,
        205 => FindFrameExtra3Kind::Moth,
        209 => FindFrameExtra3Kind::Cyborg,
        217 => FindFrameExtra3Kind::CochinealBeetle,
        218 => FindFrameExtra3Kind::CyanBeetle,
        219 => FindFrameExtra3Kind::LacBeetle,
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
    /// `NPC.frameCounter` — `double` in the C# (`NPC.cs:6499`): the
    /// accumulator stays f64 so the float addends (`|vx| * 2f`, `|vx|`)
    /// promote before adding and the `> 6.0` / `> 12.0` gates match the
    /// C# double rounding.
    pub counter: f64,
    /// `NPC.spriteDirection` (±1).
    pub sprite_dir: i32,
    /// `NPC.rotation` — only the floater arm writes it (the vx tilt).
    pub rotation: f32,
}

/// The per-tick inputs the arms read: `velocity`, `direction`, the
/// `ai` slots and `aiAction` (the slime group's `num2` motion class,
/// `NPC.cs:67560-67575`).
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub vx: f32,
    pub vy: f32,
    /// `Entity.direction` (±1; 0 leaves `spriteDirection` alone in
    /// the arms that gate on `direction == 1` / `== -1`).
    pub direction: i32,
    pub ai: [f32; 4],
    /// `NPC.aiAction` — 0 the motion class, 1 the attack (`num2 = 4`).
    pub ai_action: i32,
}

impl Default for FrameInput {
    fn default() -> Self {
        Self { vx: 0.0, vy: 0.0, direction: 1, ai: [0.0; 4], ai_action: 0 }
    }
}

/// The humanoid-group `FindFrame` reads beyond [`FrameInput`]:
/// `Main.netMode` (the `ai[0] == 3/4` and `16/17` talk ladders branch on
/// `netMode == 1` at exact counters — `NPC.cs:70130`/`:70142`/`:70154`,
/// `:70232`/`:70260`/`:70288`) and the `Main.rand.Next(20) == 0` roll
/// of the `ai[0] == 11` hold (`NPC.cs:69840`, read only while the hold
/// is active and `frameCounter >= 100`). `Default` is the single-player
/// (`netMode = 0`) no-roll tick — the behaviour of
/// [`find_frame_extra3`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameEnv {
    /// `Main.netMode` (`1` = client).
    pub net_mode: i32,
    /// `Main.rand.Next(20) == 0` (pre-resolved; consumed only on the
    /// `ai[0] == 11` hold ticks with `frameCounter >= 100`).
    pub rand_next20_zero: bool,
}

/// The Cyborg town-pose row guard repeated by the `ai[0]` branches
/// (`NPC.cs:69546-69550` and its five repeats): a non-zero row must sit
/// on the `num60` band's edge (`num60-1`, `-2`, `-4`, `-5`), else the
/// row resets to 0 with the counter.
fn cyborg_pose_guard(s: &mut FrameState, num60: u32) {
    if s.row != 0 {
        let d = num60.wrapping_sub(s.row);
        if d.wrapping_sub(1) > 1 && d.wrapping_sub(4) > 1 {
            s.row = 0;
            s.counter = 0.0;
        }
    }
}

/// The humanoid-group `ai[0] == 6` wave ladder (`NPC.cs:69878-69894`,
/// the Cyborg 209 and DD2Bartender 550 share the same case group): the
/// row alternates between `num60 - 5` (hand down) and `num60 - 4` (hand
/// up) with 6-tick blinks to row 0. The dust burst at `:69879-69893` is
/// a side effect the machine does not take.
pub(crate) fn humanoid_wave_row(counter: f32, num60: u32) -> u32 {
    if counter < 10.0 {
        0
    } else if counter < 16.0 {
        num60 - 5
    } else if counter < 46.0 {
        num60 - 4
    } else if counter < 60.0 {
        num60 - 5
    } else if counter < 66.0 {
        0
    } else if counter < 72.0 {
        num60 - 5
    } else if counter < 102.0 {
        num60 - 4
    } else if counter < 108.0 {
        num60 - 5
    } else if counter < 114.0 {
        0
    } else if counter < 120.0 {
        num60 - 5
    } else if counter < 150.0 {
        num60 - 4
    } else if counter < 156.0 {
        num60 - 5
    } else if counter < 162.0 {
        0
    } else if counter < 168.0 {
        num60 - 5
    } else if counter < 198.0 {
        num60 - 4
    } else if counter < 204.0 {
        num60 - 5
    } else if counter < 210.0 {
        0
    } else if counter < 216.0 {
        num60 - 5
    } else if counter < 246.0 {
        num60 - 4
    } else if counter < 252.0 {
        num60 - 5
    } else if counter < 258.0 {
        0
    } else if counter < 264.0 {
        num60 - 5
    } else if counter < 294.0 {
        num60 - 4
    } else if counter < 300.0 {
        num60 - 5
    } else {
        0
    }
}

/// The humanoid-group town `ai[0] == 3/4` talk ladder
/// (`NPC.cs:70105-70193`), shared with `npc_findframe_extra11`'s
/// DD2Bartender. `three` selects the `ai[0] == 3` strip (`num92`), else
/// the `ai[0] == 4` strip (`num93`); `client` is `Main.netMode == 1` —
/// the `:70130`/`:70142`/`:70154` emote arms are `netMode != 1`, so on
/// a client those exact counters fall through into the neighbouring
/// strips (`:70144`/`:70156`). The emote bubbles at `:70182`/`:70186`
/// are skipped.
pub(crate) fn humanoid_talk_row(
    counter: f32,
    num60: u32,
    three: bool,
    client: bool,
) -> u32 {
    if three {
        if counter < 10.0 {
            0
        } else if counter < 16.0 {
            num60 - 5
        } else if counter < 46.0 {
            num60 - 4
        } else if counter < 60.0 {
            num60 - 5
        } else if counter < 216.0 {
            0
        } else if counter == 216.0 && !client {
            // `:70130` — the emote arm (`num94 = 70`): the strip stays 0.
            0
        } else if counter < 286.0 {
            // `:70136` (a client's 216 falls in here: 216 % 12 = 0).
            if counter % 12.0 < 6.0 {
                num60 - 2
            } else {
                0
            }
        } else if counter < 320.0 {
            0
        } else if counter != 320.0 || client {
            // `:70142` — single-player at 320 is the emote arm
            // (`num94 = 100`, strip stays 0); a client falls in here.
            if counter < 420.0 {
                if counter % 16.0 < 8.0 {
                    num60 - 2
                } else {
                    0
                }
            } else {
                0
            }
        } else {
            0
        }
    } else if counter < 70.0 {
        0
    } else if counter != 70.0 || client {
        // `:70154` — single-player at 70 is the emote arm (`num95 = 90`,
        // strip stays 0); a client falls in here.
        if counter < 160.0 {
            if counter % 16.0 < 8.0 {
                num60 - 2
            } else {
                0
            }
        } else if counter < 166.0 {
            num60 - 5
        } else if counter < 186.0 {
            num60 - 4
        } else if counter < 200.0 {
            num60 - 5
        } else if counter < 320.0 {
            0
        } else if counter < 326.0 {
            num60 - 1
        } else {
            0
        }
    } else {
        0
    }
}

/// The humanoid-group `ai[0] == 16/17` nod ladder
/// (`NPC.cs:70208-70398`), shared with `npc_findframe_extra11`'s
/// DD2Bartender: both halves write the same `num97` strip, so `flag6`
/// does not matter. `client` is `Main.netMode == 1` — the
/// `:70232`/`:70260`/`:70288` emote arms are `netMode != 1`, so on a
/// client 40/100/160 fall through into the next strips. The
/// `localAI`/`Main.rand` emote pick at `:70296-70397` is skipped.
pub(crate) fn humanoid_nod_row(counter: f32, num60: u32, client: bool) -> u32 {
    if counter < 10.0 {
        0
    } else if counter < 16.0 {
        num60 - 5
    } else if counter < 22.0 {
        num60 - 4
    } else if counter < 28.0 {
        num60 - 5
    } else if counter < 34.0 {
        num60 - 4
    } else if counter < 40.0 {
        num60 - 5
    } else if counter == 40.0 && !client {
        0
    } else if counter < 70.0 {
        num60 - 4
    } else if counter < 76.0 {
        num60 - 5
    } else if counter < 82.0 {
        num60 - 4
    } else if counter < 88.0 {
        num60 - 5
    } else if counter < 94.0 {
        num60 - 4
    } else if counter < 100.0 {
        num60 - 5
    } else if counter == 100.0 && !client {
        0
    } else if counter < 130.0 {
        num60 - 4
    } else if counter < 136.0 {
        num60 - 5
    } else if counter < 142.0 {
        num60 - 4
    } else if counter < 148.0 {
        num60 - 5
    } else if counter < 154.0 {
        num60 - 4
    } else if counter < 160.0 {
        num60 - 5
    } else if counter == 160.0 && !client {
        0
    } else if counter < 220.0 {
        num60 - 4
    } else if counter < 226.0 {
        num60 - 5
    } else {
        0
    }
}

/// `NPC.GetShootingFrame` (`NPC.cs:67314-67345`) for type 209
/// (`:67333-67343` post-shift) — the `ai[0] == 12` shooting strip.
fn cyborg_shooting_frame(circle_y: f32) -> u32 {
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
    if num == -4 {
        num = 1;
    }
    if circle_y >= -0.1 {
        num += 1;
    }
    num as u32
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the extra-wave-3 kinds — one
/// tick at the single-player (`Main.netMode == 0`) / no-roll defaults of
/// [`FrameEnv`] (the existing bridge shape). Use
/// [`find_frame_extra3_with`] when the `Main.netMode` client arms or the
/// `ai[0] == 11` roll matter.
pub fn find_frame_extra3(kind: FindFrameExtra3Kind, s: &mut FrameState, i: &FrameInput) {
    find_frame_extra3_with(kind, s, i, &FrameEnv::default());
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the extra-wave-3 kinds — one
/// tick, with the humanoid-group non-`FrameInput` reads supplied by
/// `env` (`Main.netMode` for the `3/4`/`16/17` ladders and the
/// pre-resolved `Main.rand.Next(20) == 0` roll of the `ai[0] == 11`
/// hold, `NPC.cs:69840`).
pub fn find_frame_extra3_with(
    kind: FindFrameExtra3Kind,
    s: &mut FrameState,
    i: &FrameInput,
    env: &FrameEnv,
) {
    let count = kind.frame_count();
    match kind {
        // `case 182` in the floater group (`NPC.cs:75772-75835`,
        // shared with 48/49/51/60/82/93/137/210/211/253/316/634/662/
        // 664): faces by velocity sign (0 leaves the flip alone),
        // tilts `vx * 0.1`, and the 6-tick counter walks the FULL 5
        // rows — 182 is not in the `num297--` list (49/51/60/634,
        // `:75817-75820`), not the type-48 `num296 = 5` override
        // (`:75821-75824`), and not the 210/211 double-increment +
        // 0.2 tilt (`:75809-75813`). The group's dust spawns are
        // types 60/634's (the header's skip).
        FindFrameExtra3Kind::FloatyGross => {
            // `:75800-75807`.
            if i.vx > 0.0 {
                s.sprite_dir = 1;
            }
            if i.vx < 0.0 {
                s.sprite_dir = -1;
            }
            // `:75808`.
            s.rotation = i.vx * 0.1;
            // `:75814-75833` — num296 = 6, num297 = the full count.
            s.counter += 1.0;
            if s.counter >= 6.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= count {
                s.row = 0;
            }
        }
        // The humanoid-group case list (`NPC.cs:69454-69460` carries
        // 185/196/198/201/202/203) → the shared fighter walk
        // (`NPC.cs:69513-70570`) via the wave-B keep-one helper (the
        // e14 ChaosElemental/FaceMonster delegate precedent). None is
        // `isLikeATownNPC` (`NPC.cs:6887-6897` — only 453 + the town
        // flag; the six SetDefaults arms `:11401`/`:11546`/`:11573`/
        // `:11612`/`:11625`/`:11638` set aiStyle 3, no townNPC), so
        // `num59` = 0 and the walk wraps at the FULL `npcFrameCount`;
        // none is a town slime, so `num111` = 6 and `num112` = row 2.
        // The airborne pin list (`:70562`) carries 201/202 (row 0)
        // but NOT 185/196/198/203 (the group's row 1). None is the
        // 140/489 idle-row-1 pair.
        FindFrameExtra3Kind::SnowFlinx
        | FindFrameExtra3Kind::Nymph
        | FindFrameExtra3Kind::Lihzahrd
        | FindFrameExtra3Kind::HeadacheSkeleton
        | FindFrameExtra3Kind::MisassembledSkeleton
        | FindFrameExtra3Kind::PantlessSkeleton => {
            let air_row0 = matches!(
                kind,
                FindFrameExtra3Kind::HeadacheSkeleton | FindFrameExtra3Kind::MisassembledSkeleton
            );
            // The same fighter walk as `npc_findframe_b::humanoid_fighter_frame`
            // (`NPC.cs:70425-70500`), kept local so the accumulator stays the
            // C# double `frameCounter` (`:70467-70468`): `|vx| * 2f` is an f32
            // product widened before the add.
            if i.vy == 0.0 {
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                if i.vx == 0.0 {
                    s.row = 0;
                    s.counter = 0.0;
                } else {
                    if s.row < 2 {
                        s.row = 2;
                    }
                    s.counter += (i.vx.abs() * 2.0) as f64;
                    s.counter += 1.0;
                    if s.counter > 6.0 {
                        s.row += 1;
                        s.counter = 0.0;
                    }
                    if s.row >= count {
                        s.row = 2;
                    }
                }
            } else {
                // `:70557-70565` — the group's air row 1, then the pin list.
                s.counter = 0.0;
                s.row = if air_row0 { 0 } else { 1 };
            }
        }
        // `case 195` (`NPC.cs:74094-74119`): the Lost Girl's transform
        // ladder — `ai[0]` selects the row in six 3-tick bands
        // (<3/<6/<9/<12/<15 → rows 0..4, else row 5). No counter,
        // sprite or rotation write; the 7th sheet row is never shown
        // by this arm.
        FindFrameExtra3Kind::LostGirl => {
            s.row = if i.ai[0] < 3.0 {
                0
            } else if i.ai[0] < 6.0 {
                1
            } else if i.ai[0] < 9.0 {
                2
            } else if i.ai[0] < 12.0 {
                3
            } else if i.ai[0] < 15.0 {
                4
            } else {
                5
            };
        }
        // `case 199` (`NPC.cs:75980-76018`): the Lihzahrd Crawler.
        // The grounded flip writes only on direction ±1 (`:75981-
        // 75991`). While the row is below 3 the plain counter steps
        // every > 6 ticks (`:75992-76000` — the crawl-in band); at
        // row >= 3 the AIRBORNE tick breaks with NO write (the row
        // holds, `:76003-76006`), and the grounded tick accumulates
        // `|vx|` stepping every > 12 over rows 3..7, wrapping > 7
        // back to 3 (`:76007-76016`).
        FindFrameExtra3Kind::LihzahrdCrawler => {
            // `:75981-75991`.
            if i.vy == 0.0 {
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
            }
            if s.row < 3 {
                // `:75992-76000`.
                s.counter += 1.0;
                if s.counter > 6.0 {
                    s.counter = 0.0;
                    s.row += 1;
                }
            } else {
                // `:76003-76006` — the air hold.
                if i.vy != 0.0 {
                    return;
                }
                // `:76007-76016` — `Math.Abs(velocity.X)` is an f32
                // widened before the double add.
                s.counter += i.vx.abs() as f64;
                if s.counter > 12.0 {
                    s.counter = 0.0;
                    s.row += 1;
                    if s.row > 7 {
                        s.row = 3;
                    }
                }
            }
        }
        // `case 204` in the slime group (`NPC.cs:71716-71761`, shared
        // with 1/16/59/71/81/138/147/183/184/225/302/304/333-336/535/
        // 537/658/659/667/676): the `num2` motion class doubles the
        // counter while moving/airborne and triples it while
        // attacking; the 8-tick stride walks the 2-row sheet. The
        // `type == 302 || type == 304` spriteDirection snap
        // (`:71739-71742`) is the town slimes' — 204 writes no flip.
        // SAME machine as wave A's slime arm (`npc_findframe_a.rs`,
        // the 1/16/… group) — the verbatim twin keeps this branch
        // self-contained (the d49 scorpion precedent); the merger
        // dedupes to one shared arm.
        FindFrameExtra3Kind::SpikedJungleSlime => {
            // `NPC.cs:67560-67575` — the num2 motion class.
            let num2 = if i.ai_action == 0 {
                if i.vy < 0.0 {
                    2
                } else if i.vy > 0.0 {
                    3
                } else if i.vx != 0.0 {
                    1
                } else {
                    0
                }
            } else if i.ai_action == 1 {
                4
            } else {
                0
            };
            // `:71743-71760`.
            s.counter += 1.0;
            if num2 > 0 {
                s.counter += 1.0;
            }
            if num2 == 4 {
                s.counter += 1.0;
            }
            if s.counter >= 8.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= count {
                s.row = 0;
            }
        }
        // `case 205` (`NPC.cs:75885-75907`): the Moth's half-tick
        // flutter — `frameCounter += 0.5` then the <2/<4/<6/<8 bands
        // pick rows 0/1/2/1; the `else` zeroes the counter WITHOUT
        // writing the row (the vanilla quirk — the row HOLDS 1 for
        // that tick, then the cycle restarts at row 0).
        FindFrameExtra3Kind::Moth => {
            s.counter += 0.5;
            if s.counter < 2.0 {
                s.row = 0;
            } else if s.counter < 4.0 {
                s.row = 1;
            } else if s.counter < 6.0 {
                s.row = 2;
            } else if s.counter < 8.0 {
                s.row = 1;
            } else {
                s.counter = 0.0;
            }
        }
        // `case 209` in the humanoid-group case list
        // (`NPC.cs:69463`) → the shared TOWN walk
        // (`NPC.cs:69513-70570`). The Cyborg IS `isLikeATownNPC`
        // (`townNPC = true`, `NPC.cs:11724`), so `num60` =
        // `Main.npcFrameCount[209] - AttackFrameCount[209]` = 26 - 5 =
        // 21 (`NPCID.cs:4837` ExtraFramesCount[209] = 10 for the walk
        // wrap, `NPCID.cs:4839` AttackFrameCount[209] = 5,
        // `NPCID.cs:4851` AttackTime[209] = 60) and the walk band wraps
        // at row 26 - 10 = 16 (rows 2..15). He is not a town slime
        // (`num111` = 6, the row floor is 2), not the 140/489
        // idle-row-1 pair (idle snaps to row 0), and NOT in the
        // `:70562` air pin list (the air holds row 1). The town `ai[0]`
        // ladder (`NPC.cs:69541-70402`) picks the dedicated pose
        // strips; the 20-22 zone (`:69559-69796`) has no case block for
        // 209 (not a 637/638/656 pet, not a town slime), so the row
        // holds. The EmoteBubble / Dust / Gore side effects and the
        // `Main.rand` emote picks (`:70327`, `:70351`) are skipped; the
        // `:69840` roll arrives pre-resolved in `env.rand_next20_zero`
        // and the `Main.netMode == 1` arms through `env.net_mode`.
        FindFrameExtra3Kind::Cyborg => {
            // `:69540` — `npcFrameCount[209] - AttackFrameCount[209]`.
            let num60 = count - 5;
            if i.vy == 0.0 {
                // `:69528-69535` — only direction ±1 writes.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                // `CanTalk` (`NPC.cs:6664-6674`) is true for 209 across
                // this grounded branch: `isLikeATownNPC && aiStyle == 7
                // && velocity.Y == 0 && !IsTownPet[209]`.
                if i.ai[0] == 23.0 {
                    // `:69541-69557` — the two-frame raise, `ai[1] < 6`
                    // pins the first frame.
                    s.counter += 1.0;
                    cyborg_pose_guard(s, num60);
                    let mut num63 = if s.counter < 6.0 { num60 - 5 } else { num60 - 4 };
                    if i.ai[1] < 6.0 {
                        num63 = num60 - 5;
                    }
                    s.row = num63;
                } else if (20.0..=22.0).contains(&i.ai[0]) {
                    // `:69559-69796` — the pose zone: hold the current
                    // row and counter (no case block matches 209).
                } else if i.ai[0] == 2.0 {
                    // `:69797-69815` — the 40/5 ping-pong between row 0
                    // and the `num60 - 1` bow frame.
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
                } else if i.ai[0] == 11.0 {
                    // `:69816-69857` — the raise-and-hold pair: row 0 ->
                    // `num60 - 1` at counter >= 20; at `num60 - 1` the
                    // pose holds from counter 50 and from counter 100 the
                    // `Main.rand.Next(20) == 0` roll (`:69840`) resets
                    // the row + counter. The roll is a pre-resolved
                    // input (`env.rand_next20_zero`); the counter-50
                    // dust 216 / gore 580-582 side effects are skipped.
                    s.counter += 1.0;
                    if s.row == num60 - 1 && s.counter >= 50.0 {
                        // `:69819-69845` — the hold.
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
                } else if i.ai[0] == 5.0 {
                    // `:69858-69866` — the fixed midpoint frame.
                    s.row = num60 - 3;
                    s.counter = 0.0;
                } else if i.ai[0] == 6.0 {
                    // `:69867-69899` — the wave ladder.
                    s.counter += 1.0;
                    cyborg_pose_guard(s, num60);
                    s.row = humanoid_wave_row(s.counter as f32, num60);
                    if s.counter >= 300.0 {
                        s.counter = 0.0;
                    }
                } else if i.ai[0] == 7.0 || i.ai[0] == 19.0 {
                    // `:69900-69940` — 209 is not a town pet, so the
                    // gate passes (the `:69917`/`:69933` emote bubbles
                    // are skipped).
                    s.counter += 1.0;
                    cyborg_pose_guard(s, num60);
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
                } else if i.ai[0] == 9.0 {
                    // `:69941-69962` — the `ai[1]`-gated reach.
                    s.counter += 1.0;
                    cyborg_pose_guard(s, num60);
                    let mut num76 = if s.counter < 10.0 {
                        0
                    } else if s.counter < 16.0 {
                        num60 - 5
                    } else {
                        num60 - 4
                    };
                    if i.ai[1] < 16.0 {
                        num76 = num60 - 5;
                    }
                    if i.ai[1] < 10.0 {
                        num76 = 0;
                    }
                    s.row = num76;
                } else if i.ai[0] == 18.0 {
                    // `:69963-69996` — the three-band ladder is then
                    // overwritten by `num78 = npcFrameCount[209] - 2` at
                    // `:69994`, so the row is the fixed count - 2.
                    s.counter += 1.0;
                    cyborg_pose_guard(s, num60);
                    s.row = count - 2;
                } else if i.ai[0] == 10.0 || i.ai[0] == 13.0 {
                    // `:69997-70017` — a 10-tick lead-in then the
                    // 6-tick sweep over `num60..=num60 + 3`.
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
                } else if i.ai[0] == 15.0 {
                    // `:70018-70043` — `ai[1] / AttackTime[209] = 60`
                    // picks the four attack frames.
                    s.counter += 1.0;
                    if s.row != 0 {
                        let d = s.row.wrapping_sub(num60);
                        if d > 3 {
                            s.row = 0;
                            s.counter = 0.0;
                        }
                    }
                    let num84 = i.ai[1] / 60.0;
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
                } else if i.ai[0] == 25.0 {
                    // `:70044-70047`.
                    s.row = 1;
                } else if i.ai[0] == 12.0 {
                    // `:70048-70060` — `num60 + GetShootingFrame(ai[2])`.
                    s.counter += 1.0;
                    if s.row != 0 {
                        let d = s.row.wrapping_sub(num60);
                        if d > 4 {
                            s.row = 0;
                            s.counter = 0.0;
                        }
                    }
                    s.row = num60 + cyborg_shooting_frame(i.ai[2]);
                } else if i.ai[0] == 14.0 || i.ai[0] == 24.0 {
                    // `:70061-70089` — the 12-tick alternation over the
                    // two raised frames; the `ai[0] == 24` emote/reset
                    // tail (`:70074-70088`) is carried for completeness.
                    s.counter += 1.0;
                    if s.row != 0 {
                        let d = s.row.wrapping_sub(num60);
                        if d > 1 {
                            s.row = 0;
                            s.counter = 0.0;
                        }
                    }
                    s.row =
                        if (s.counter % 12.0) * 2.0 < 12.0 { num60 } else { num60 + 1 };
                    if i.ai[0] == 24.0 && s.counter >= 240.0 {
                        s.row = 0;
                    }
                } else if i.ai[0] == 1001.0 {
                    // `:70090-70094`.
                    s.row = num60 - 1;
                    s.counter = 0.0;
                } else if i.ai[0] == 3.0 || i.ai[0] == 4.0 {
                    // `:70095-70194` — the talk pair (`CanTalk` holds).
                    s.counter += 1.0;
                    cyborg_pose_guard(s, num60);
                    s.row = humanoid_talk_row(s.counter as f32, num60, i.ai[0] == 3.0, env.net_mode == 1);
                    if s.counter >= 420.0 {
                        s.counter = 0.0;
                    }
                } else if i.ai[0] == 16.0 || i.ai[0] == 17.0 {
                    // `:70195-70403` — both halves write the same nod
                    // strip (`flag6 ? num97 : num97`).
                    s.counter += 1.0;
                    cyborg_pose_guard(s, num60);
                    s.row = humanoid_nod_row(s.counter as f32, num60, env.net_mode == 1);
                    if s.counter >= 420.0 {
                        s.counter = 0.0;
                    }
                } else if i.vx == 0.0 {
                    // `:70404-70434` — the idle snap (209 keeps row 0).
                    s.row = 0;
                    s.counter = 0.0;
                } else {
                    // `:70436-70499` — num111 = 6, the row floor 2.
                    if s.row < 2 {
                        s.row = 2;
                    }
                    // `:70467-70468` — `|vx| * 2f` is an f32 product
                    // widened before the double add.
                    s.counter += (i.vx.abs() * 2.0) as f64;
                    s.counter += 1.0;
                    if s.counter > 6.0 {
                        s.row += 1;
                        s.counter = 0.0;
                    }
                    // `:70496-70499` — the `count - ExtraFramesCount`
                    // (26 - 10) wrap.
                    if s.row >= count - 10 {
                        s.row = 2;
                    }
                }
            } else {
                // `:70557-70561` — the group's air row 1 (209 is not
                // in the `:70562` pin list).
                s.counter = 0.0;
                s.row = 1;
            }
        }
        // `case 67/217/218/219` — the crab group
        // (`NPC.cs:75519-75537`; the Crab 67 is main's, the three dye
        // beetles are this wave's). The grounded tick writes
        // `spriteDirection = direction` UNCONDITIONALLY (0 included
        // — not the humanoid ±1 gate), the airborne tick leaves the
        // flip alone; the counter ticks EVERY tick (grounded or air)
        // and the 6-tick stride walks the FULL 2-row sheet.
        FindFrameExtra3Kind::CochinealBeetle
        | FindFrameExtra3Kind::CyanBeetle
        | FindFrameExtra3Kind::LacBeetle => {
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

    fn rows_over(kind: FindFrameExtra3Kind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_extra3(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The frame-count table agrees with the port's verbatim
    /// `NPC_FRAME_COUNT` (`Main.cs:2047` initializer cross-check).
    #[test]
    fn f26_frame_counts_match_the_port_table() {
        let table = crate::render::entities::NPC_FRAME_COUNT;
        for k in [
            FindFrameExtra3Kind::FloatyGross,
            FindFrameExtra3Kind::SnowFlinx,
            FindFrameExtra3Kind::LostGirl,
            FindFrameExtra3Kind::Nymph,
            FindFrameExtra3Kind::Lihzahrd,
            FindFrameExtra3Kind::LihzahrdCrawler,
            FindFrameExtra3Kind::HeadacheSkeleton,
            FindFrameExtra3Kind::MisassembledSkeleton,
            FindFrameExtra3Kind::PantlessSkeleton,
            FindFrameExtra3Kind::SpikedJungleSlime,
            FindFrameExtra3Kind::Moth,
            FindFrameExtra3Kind::Cyborg,
            FindFrameExtra3Kind::CochinealBeetle,
            FindFrameExtra3Kind::CyanBeetle,
            FindFrameExtra3Kind::LacBeetle,
        ] {
            assert_eq!(
                k.frame_count(),
                table[k.vanilla_type() as usize],
                "type {}",
                k.vanilla_type()
            );
        }
    }

    /// 182 FloatyGross: the 6-tick stride over the FULL 5 rows, the
    /// vx-sign flip (0 holds) and the `vx * 0.1` tilt
    /// (`NPC.cs:75800-75833`).
    #[test]
    fn f26_floaty_gross_flaps_the_full_five_rows() {
        let rows = rows_over(FindFrameExtra3Kind::FloatyGross, input(2.0, -1.0), 31);
        // ticks 1-5 hold row 0, tick 6 steps to 1, … tick 30 wraps to 0.
        assert_eq!(&rows[..6], &[0, 0, 0, 0, 0, 1]);
        assert_eq!(rows[29], 0);
        assert_eq!(rows[30], 0);
        let mut s = FrameState { sprite_dir: -1, ..Default::default() };
        find_frame_extra3(FindFrameExtra3Kind::FloatyGross, &mut s, &input(0.0, 0.0));
        assert_eq!(s.sprite_dir, -1, "vx == 0 leaves the flip alone");
        assert_eq!(s.rotation, 0.0);
        find_frame_extra3(FindFrameExtra3Kind::FloatyGross, &mut s, &input(-3.0, 0.0));
        assert_eq!(s.sprite_dir, -1);
        assert_eq!(s.rotation, -3.0f32 * 0.1, "the C#'s vx * 0.1f product");
    }

    /// 185 SnowFlinx: the fighter walk — idle row 0, the |vx|*2+1
    /// accumulator over rows 2..11 (the FULL 12), the air row 1 (185
    /// is NOT in the `:70562` pin list).
    #[test]
    fn f26_snow_flinx_walks_the_full_twelve() {
        let idle = rows_over(FindFrameExtra3Kind::SnowFlinx, input(0.0, 0.0), 3);
        assert_eq!(idle, vec![0, 0, 0]);
        let walk = rows_over(FindFrameExtra3Kind::SnowFlinx, input(1.0, 0.0), 40);
        assert!(walk.iter().all(|&r| (2..12).contains(&r)));
        assert!(walk.windows(2).any(|w| w[0] == 11 && w[1] == 2), "wraps at 12");
        let air = rows_over(FindFrameExtra3Kind::SnowFlinx, input(1.0, 2.0), 3);
        assert_eq!(air, vec![1, 1, 1]);
    }

    /// 195 LostGirl: the ai[0] transform ladder — six bands, rows
    /// 0..5, no counter/sprite writes (`NPC.cs:74094-74119`).
    #[test]
    fn f26_lost_girl_ladder_reads_ai0() {
        for (ai0, row) in
            [(0.0, 0), (2.9, 0), (3.0, 1), (6.0, 2), (9.0, 3), (12.0, 4), (15.0, 5), (99.0, 5)]
        {
            let mut s = FrameState { row: 6, counter: 4.0, sprite_dir: -1, rotation: 0.5 };
            let i = FrameInput { ai: [ai0, 0.0, 0.0, 0.0], ..Default::default() };
            find_frame_extra3(FindFrameExtra3Kind::LostGirl, &mut s, &i);
            assert_eq!(s.row, row, "ai[0] = {ai0}");
            assert_eq!(s.counter, 4.0, "no counter write");
            assert_eq!(s.sprite_dir, -1, "no sprite write");
            assert_eq!(s.rotation, 0.5, "no rotation write");
        }
    }

    /// 196 Nymph / 198 Lihzahrd: the same fighter walk over their own
    /// full sheets (14/16 rows); neither is in the `:70562` air pin
    /// list.
    #[test]
    fn f26_nymph_and_lihzahrd_walk_their_full_sheets() {
        for (k, top) in [(FindFrameExtra3Kind::Nymph, 14), (FindFrameExtra3Kind::Lihzahrd, 16)] {
            let walk = rows_over(k, input(1.0, 0.0), 80);
            assert!(walk.iter().all(|&r| (2..top).contains(&r)), "type {}", k.vanilla_type());
            assert!(
                walk.windows(2).any(|w| w[0] == top - 1 && w[1] == 2),
                "type {} wraps at {top}",
                k.vanilla_type()
            );
            let air = rows_over(k, input(1.0, -2.0), 3);
            assert_eq!(air, vec![1, 1, 1]);
        }
    }

    /// 199 LihzahrdCrawler: the crawl-in band (rows 0..3 at > 6
    /// ticks), then the |vx| walk over rows 3..7 at > 12; the air
    /// tick at row >= 3 HOLDS everything (`NPC.cs:75980-76018`).
    #[test]
    fn f26_lihzahrd_crawler_two_bands_and_the_air_hold() {
        // Grounded idle: the plain counter climbs 0..3 (7 ticks a row).
        let rows = rows_over(FindFrameExtra3Kind::LihzahrdCrawler, input(0.0, 0.0), 22);
        assert_eq!(&rows[..7], &[0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(rows[21], 3);
        // At row 3 the |vx| band takes over: vx 3 → 5 ticks a step.
        let mut s = FrameState { row: 3, ..Default::default() };
        let mut seen = Vec::new();
        for _ in 0..25 {
            find_frame_extra3(FindFrameExtra3Kind::LihzahrdCrawler, &mut s, &input(3.0, 0.0));
            seen.push(s.row);
        }
        assert!(seen.iter().all(|&r| (3..=7).contains(&r)));
        assert!(seen.windows(2).any(|w| w[0] == 7 && w[1] == 3), "wraps > 7 to 3");
        // The air hold at row >= 3: no row/counter write.
        let mut s = FrameState { row: 5, counter: 7.0, ..Default::default() };
        find_frame_extra3(FindFrameExtra3Kind::LihzahrdCrawler, &mut s, &input(3.0, -2.0));
        assert_eq!((s.row, s.counter), (5, 7.0));
        // Below row 3 the air still ticks the crawl-in counter.
        let mut s = FrameState { row: 1, counter: 6.0, ..Default::default() };
        find_frame_extra3(FindFrameExtra3Kind::LihzahrdCrawler, &mut s, &input(0.0, -2.0));
        assert_eq!((s.row, s.counter), (2, 0.0));
    }

    /// `NPC.frameCounter` is a `double` (`NPC.cs:6499`): the f32 addend is
    /// widened before the add, so the `> 6.0` / `> 12.0` gates step one tick
    /// before an f32 accumulator would (the case-520 precedent).
    #[test]
    fn f26_frame_counter_is_double_precision() {
        // 203 humanoid walk: `|0.1f| * 2f` = 0.2f -> 0.20000000298… as f64;
        // tick 5 reaches 6.0000000149 > 6.0 (f32 lands on exactly 6.0).
        let rows = rows_over(FindFrameExtra3Kind::PantlessSkeleton, input(0.1, 0.0), 5);
        assert_eq!(rows, vec![2, 2, 2, 2, 3]);
        // 209 Cyborg walk carries the same accumulator (`:70467-70468`).
        let rows = rows_over(FindFrameExtra3Kind::Cyborg, input(0.1, 0.0), 5);
        assert_eq!(rows, vec![2, 2, 2, 2, 3]);
        // 199 crawler grounded band: `|0.4f|` = 0.40000000596… as f64; tick
        // 30 reaches 12.0000001788 > 12.0 (f32 only crosses on tick 31).
        let mut s = FrameState { row: 3, ..Default::default() };
        let i = input(0.4, 0.0);
        for _ in 0..29 {
            find_frame_extra3(FindFrameExtra3Kind::LihzahrdCrawler, &mut s, &i);
        }
        assert_eq!((s.row, s.counter < 12.0), (3, true));
        find_frame_extra3(FindFrameExtra3Kind::LihzahrdCrawler, &mut s, &i);
        assert_eq!(s.row, 4);
    }

    /// 201/202 pin row 0 in the air (the `:70562` list); 203 keeps
    /// the group's row 1. All three walk their full sheets.
    #[test]
    fn f26_dungeon_skeletons_air_pins_split() {
        for k in [FindFrameExtra3Kind::HeadacheSkeleton, FindFrameExtra3Kind::MisassembledSkeleton] {
            let air = rows_over(k, input(1.0, -2.0), 3);
            assert_eq!(air, vec![0, 0, 0], "type {} pins 0", k.vanilla_type());
        }
        let air = rows_over(FindFrameExtra3Kind::PantlessSkeleton, input(1.0, -2.0), 3);
        assert_eq!(air, vec![1, 1, 1]);
        let walk = rows_over(FindFrameExtra3Kind::PantlessSkeleton, input(1.0, 0.0), 60);
        assert!(walk.iter().all(|&r| (2..16).contains(&r)));
        assert!(walk.windows(2).any(|w| w[0] == 15 && w[1] == 2));
    }

    /// 204 SpikedJungleSlime: the num2 motion class — idle steps
    /// every 8 ticks, moving every 4, attacking every ~3 (the wave-A
    /// slime shape, `NPC.cs:71743-71760`).
    #[test]
    fn f26_spiked_jungle_slime_motion_class() {
        let idle = rows_over(FindFrameExtra3Kind::SpikedJungleSlime, input(0.0, 0.0), 9);
        assert_eq!(&idle[..8], &[0, 0, 0, 0, 0, 0, 0, 1]);
        let moving = rows_over(FindFrameExtra3Kind::SpikedJungleSlime, input(1.0, 0.0), 5);
        assert_eq!(moving, vec![0, 0, 0, 1, 1]);
        let mut s = FrameState::default();
        let i = FrameInput { ai_action: 1, ..Default::default() };
        for _ in 0..3 {
            find_frame_extra3(FindFrameExtra3Kind::SpikedJungleSlime, &mut s, &i);
        }
        assert_eq!(s.row, 1, "3 ticks x 3 = 9 >= 8");
        // No sprite write (the 302/304 snap is the town slimes').
        let mut s = FrameState { sprite_dir: -1, ..Default::default() };
        find_frame_extra3(FindFrameExtra3Kind::SpikedJungleSlime, &mut s, &input(2.0, 0.0));
        assert_eq!(s.sprite_dir, -1);
    }

    /// 205 Moth: the half-tick 0/1/2/1 flutter with the reset-tick
    /// row-HOLD quirk (`NPC.cs:75885-75907`).
    #[test]
    fn f26_moth_flutter_holds_on_the_reset_tick() {
        let rows = rows_over(FindFrameExtra3Kind::Moth, input(0.0, 0.0), 17);
        // counter 0.5..1.5 → row 0 (3 ticks), 2..3.5 → 1 (4), 4..5.5
        // → 2 (4), 6..7.5 → 1 (4), 8 → reset (row HOLDS 1), restart.
        assert_eq!(&rows[..16], &[0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 1, 1, 1, 1, 1]);
        assert_eq!(rows[16], 0, "the cycle restarts after the hold");
    }

    /// 209 Cyborg: the town walk wraps at 26 - 10 = 16 (rows 2..15,
    /// `ExtraFramesCount[209]` = 10), idle row 0, air row 1.
    #[test]
    fn f26_cyborg_town_band_wraps_at_sixteen() {
        let idle = rows_over(FindFrameExtra3Kind::Cyborg, input(0.0, 0.0), 3);
        assert_eq!(idle, vec![0, 0, 0]);
        let walk = rows_over(FindFrameExtra3Kind::Cyborg, input(1.0, 0.0), 60);
        assert!(walk.iter().all(|&r| (2..16).contains(&r)), "rows 2..15 only");
        assert!(walk.windows(2).any(|w| w[0] == 15 && w[1] == 2));
        let air = rows_over(FindFrameExtra3Kind::Cyborg, input(1.0, 2.0), 3);
        assert_eq!(air, vec![1, 1, 1]);
        // direction 0 leaves the flip alone (the ±1-only writes).
        let mut s = FrameState { sprite_dir: -1, ..Default::default() };
        let i = FrameInput { direction: 0, ..input(1.0, 0.0) };
        find_frame_extra3(FindFrameExtra3Kind::Cyborg, &mut s, &i);
        assert_eq!(s.sprite_dir, -1);
    }

    /// 209 Cyborg: the town `ai[0]` pose ladder — `5` is the fixed
    /// `num60 - 3` midpoint, `25` is row 1, `1001` is the `num60 - 1`
    /// bow, `10/13` sweep `num60..=num60 + 3`, `15` reads `ai[1] / 60`
    /// (`NPC.cs:69541-70402`; `num60` = 26 - 5 = 21).
    #[test]
    fn f26_cyborg_pose_ladder_picks_the_strips() {
        let pose = |ai0: f32, ai1: f32| {
            let mut s = FrameState::default();
            let i = FrameInput { ai: [ai0, ai1, 0.0, 0.0], ..Default::default() };
            find_frame_extra3(FindFrameExtra3Kind::Cyborg, &mut s, &i);
            s.row
        };
        assert_eq!(pose(5.0, 0.0), 18, "num60 - 3");
        assert_eq!(pose(25.0, 0.0), 1);
        assert_eq!(pose(1001.0, 0.0), 20, "num60 - 1");
        assert_eq!(pose(10.0, 0.0), 0, "the 10-tick lead-in");
        assert_eq!(pose(13.0, 10.0), 0, "the sweep starts after the lead-in");
        assert_eq!(pose(15.0, 0.0), 0, "ai[1] = 0 -> row 0");
        assert_eq!(pose(15.0, 60.0), 21, "ai[1] = AttackTime -> num60");
        // The 20-22 zone still holds whatever the row was.
        let mut s = FrameState { row: 7, counter: 3.0, ..Default::default() };
        let i = FrameInput { ai: [20.0, 0.0, 0.0, 0.0], ..Default::default() };
        find_frame_extra3(FindFrameExtra3Kind::Cyborg, &mut s, &i);
        assert_eq!((s.row, s.counter), (7, 3.0));
    }

    /// 209 Cyborg: the humanoid-group `Main.netMode == 1` client arms
    /// (`NPC.cs:70130`/`:70142`/`:70154`, `:70232`/`:70260`/`:70288`) —
    /// on a client the exact-counter emote arms are skipped and the
    /// counters fall into the neighbouring strips (talk ai[0] == 3 at
    /// 216 → `216 % 12 = 0` → `num60 - 2`; at 320 → `320 % 16 = 0`;
    /// talk ai[0] == 4 at 70 → `70 % 16 = 6`; nod ai[0] == 16/17 at
    /// 40/100/160 → `num60 - 4`) — and the `ai[0] == 11`
    /// `Main.rand.Next(20) == 0` reset at counter >= 100 (`:69840`).
    #[test]
    fn f26_cyborg_client_arms_and_ai11_roll_reset() {
        let k = FindFrameExtra3Kind::Cyborg;
        let row_at = |ai0: f32, target: f32, net_mode: i32| {
            let mut s = FrameState { counter: (target - 1.0) as f64, ..Default::default() };
            let i = FrameInput { ai: [ai0, 0.0, 0.0, 0.0], ..Default::default() };
            let env = FrameEnv { net_mode, rand_next20_zero: false };
            find_frame_extra3_with(k, &mut s, &i, &env);
            (s.row, s.counter)
        };
        // Talk ai[0] == 3: the 216 and 320 arms (num60 = 21, so -2 = 19).
        assert_eq!(row_at(3.0, 216.0, 0), (0, 216.0), "single-player 216");
        assert_eq!(row_at(3.0, 216.0, 1), (19, 216.0), "client 216 → %12");
        assert_eq!(row_at(3.0, 320.0, 0), (0, 320.0), "single-player 320");
        assert_eq!(row_at(3.0, 320.0, 1), (19, 320.0), "client 320 → %16");
        assert_eq!(row_at(3.0, 321.0, 0), (19, 321.0), "321 % 16 = 1 < 8");
        // Talk ai[0] == 4: the 70 arm.
        assert_eq!(row_at(4.0, 70.0, 0), (0, 70.0), "single-player 70");
        assert_eq!(row_at(4.0, 70.0, 1), (19, 70.0), "client 70 → %16");
        assert_eq!(row_at(4.0, 186.0, 0), (16, 186.0), "186 < 200 → num60 - 5");
        assert_eq!(row_at(4.0, 321.0, 0), (20, 321.0), "321 < 326 → num60 - 1");
        // Nod ai[0] == 16/17: the 40/100/160 arms (num60 - 4 = 17).
        for c in [40.0f32, 100.0, 160.0] {
            assert_eq!(row_at(16.0, c, 0), (0, c), "single-player {c}");
            assert_eq!(row_at(16.0, c, 1), (17, c), "client {c}");
            assert_eq!(row_at(17.0, c, 1), (17, c), "client 17/{c}");
        }
        assert_eq!(row_at(16.0, 220.0, 0), (16, 220.0), "220 < 226 → num60 - 5");
        assert_eq!(row_at(16.0, 226.0, 0), (0, 226.0), "226 falls out");
        // ai[0] == 11: row num60 - 1 (20) holds from counter 50; at
        // counter >= 100 the pre-resolved roll resets row + counter.
        let i = FrameInput { ai: [11.0, 0.0, 0.0, 0.0], ..Default::default() };
        let hold = FrameState { row: 20, counter: 99.0, ..Default::default() };
        let mut s = hold;
        let env = FrameEnv { net_mode: 0, rand_next20_zero: false };
        find_frame_extra3_with(k, &mut s, &i, &env);
        assert_eq!((s.row, s.counter), (20, 100.0), "roll false holds");
        let mut s = hold;
        let env = FrameEnv { net_mode: 0, rand_next20_zero: true };
        find_frame_extra3_with(k, &mut s, &i, &env);
        assert_eq!((s.row, s.counter), (0, 0.0), "roll true resets");
        // The raise: row 0 + counter 20 → num60 - 1, counter 0.
        let mut s = FrameState { row: 0, counter: 19.0, ..Default::default() };
        find_frame_extra3(k, &mut s, &i);
        assert_eq!((s.row, s.counter), (20, 0.0));
        // The invalid-row snap.
        let mut s = FrameState { row: 5, counter: 3.0, ..Default::default() };
        find_frame_extra3(k, &mut s, &i);
        assert_eq!((s.row, s.counter), (0, 0.0));
    }

    /// 217/218/219 the dye beetles: the crab group's 6-tick stride
    /// over the full 2 rows, the grounded UNCONDITIONAL flip (0
    /// included), the air tick keeps ticking but holds the flip
    /// (`NPC.cs:75519-75537`).
    #[test]
    fn f26_dye_beetles_crab_group_six_tick_stride() {
        for k in [
            FindFrameExtra3Kind::CochinealBeetle,
            FindFrameExtra3Kind::CyanBeetle,
            FindFrameExtra3Kind::LacBeetle,
        ] {
            let rows = rows_over(k, input(1.0, 0.0), 13);
            assert_eq!(
                rows,
                // `NPC.cs:75527-75536`: `++frameCounter >= 6` steps on the
                // 6th tick (not after it), so row 1 holds ticks 6..11.
                vec![0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 0, 0],
                "type {}",
                k.vanilla_type()
            );
            // The air tick still strides (no air hold in this group).
            let air = rows_over(k, input(1.0, -2.0), 7);
            assert_eq!(air, vec![0, 0, 0, 0, 0, 1, 1]);
        }
        // Grounded direction 0 writes 0 (the unconditional snap).
        let mut s = FrameState { sprite_dir: -1, ..Default::default() };
        let i = FrameInput { direction: 0, ..input(1.0, 0.0) };
        find_frame_extra3(FindFrameExtra3Kind::CyanBeetle, &mut s, &i);
        assert_eq!(s.sprite_dir, 0);
        // Airborne leaves the flip alone.
        let mut s = FrameState { sprite_dir: -1, ..Default::default() };
        find_frame_extra3(FindFrameExtra3Kind::CyanBeetle, &mut s, &input(1.0, 2.0));
        assert_eq!(s.sprite_dir, -1);
    }

    /// The seam maps exactly the 15 vanilla types and nothing else.
    #[test]
    fn f26_seam_covers_exactly_the_slice() {
        for t in 0..697i16 {
            let k = find_frame_kind_extra3(t);
            let claimed = [
                182, 185, 195, 196, 198, 199, 201, 202, 203, 204, 205, 209, 217, 218, 219,
            ];
            assert_eq!(k.is_some(), claimed.contains(&t), "type {t}");
            if let Some(k) = k {
                assert_eq!(k.vanilla_type(), t);
            }
        }
    }

    /// Audit 4 p01652 c12085/c12086/c12088 — the live dispatch now reaches
    /// the extra-3 machines (203/205/209) and the Cyborg `ai[0] == 11` hold
    /// consumes the production `Next(20)` roll.
    #[test]
    fn f26_live_dispatch_203_205_209_and_cyborg_next20() {
        use crate::npc::{Npc, NpcKind};
        let mut moth = Npc::new(NpcKind::Moth, 0.0, 0.0, 1, 0.0);
        let rows: Vec<u32> = (0..4)
            .map(|_| {
                moth.find_frame();
                moth.frame
            })
            .collect();
        assert_eq!(rows, vec![0, 0, 0, 1], "Moth live half-tick flutter");
        let mut skel = Npc::new(NpcKind::PantlessSkeleton, 0.0, 0.0, 1, 0.0);
        skel.vx = 1.0;
        skel.find_frame();
        assert_eq!(skel.frame, 2, "203 live walk floor");
        // Cyborg hold: production `find_frame_with_rng` draws Next(20) once
        // on the hold tick (row 20, counter 99 -> 100).
        let mut expected_rng = tr_core::UnifiedRandom::new(0x5eed);
        let roll_zero = expected_rng.next_max(20) == 0;
        let mut rng = tr_core::UnifiedRandom::new(0x5eed);
        let mut cy = Npc::new(NpcKind::Cyborg, 0.0, 0.0, 1, 0.0);
        cy.ai[0] = 11.0;
        cy.frame = 20;
        cy.frame_counter = 99.0;
        cy.frame_counter_f64 = 99.0;
        cy.find_frame_with_rng(&mut rng);
        if roll_zero {
            assert_eq!((cy.frame, cy.frame_counter_f64), (0, 0.0));
        } else {
            assert_eq!((cy.frame, cy.frame_counter_f64), (20, 100.0));
        }
    }
}
