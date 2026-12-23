//! W4-e13 FindFrame coverage extra-1 — the FIRST 15 remaining
//! `NPC.FindFrame` case ids (`NPC.cs:67548-78323`) after the d44-d49
//! waves' claims, landed 6 kinds per commit. The ascending census
//! (every C# top-level `case` label of the switch on `this.type`,
//! `NPC.cs:67576`, diffed against the port's `npc.rs::find_frame` arms
//! mapped through `cs_id` + the wave-A/B rosters, minus the d44 low-1
//! 37/43/46/47/48/56/57/61/62/63/64/67, the d45 low-2 claim
//! 69/73/74/83/84/93/94/101/102/103/116/120, the d46 mid-1
//! 150/151/152/156/157/158/159/160/162/163/164/165, the d47 mid-2
//! 166/168/169/170/171/172/173/175/176/178/179/180, the d48 high-1
//! 355-366 and the d49 high-2 367/374/375/377/378/379/380/430-436/591)
//! leaves 279 ids; this module owns the first 15:
//! **121, 137, 141, 142, 148, 149, 181, 182, 185, 195, 196, 198, 199,
//! 201, 202**. That tally is NOT a uniqueness claim: this is the live
//! owner, but the same C# cases are re-implemented as DEAD parity twins
//! — `npc_findframe_extra2` carries the 121/137/141/142/148/149/181
//! tail, `npc_findframe_extra3` the 182/185/195/196/198/199/201/202
//! tail, and `npc_findframe_low2` the 84..120 band; all three bridges
//! have zero call sites, so only this module is reached from
//! `find_frame` (`find_frame_unwired_waves`). Commit 1 carries the first
//! 6 (121/137/141/142/148/149); the next 15 (203/204/205/209/217/218/
//! 219/220/221/224/226/229/230/231/232) ride
//! `task/W4-e14-findframe-extra-2`.
//!
//! Shape: the kinds ARE in `NpcKind` (the roster waves landed) and this
//! module is dispatched live — `npc.rs::find_frame`'s wildcard calls
//! `find_frame_unwired_waves`, which routes each of these `NpcKind`s to
//! `Npc::find_frame_wave_extra1` (the copy-in/copy-out bridge). The
//! frame machines stay pure functions over a [`FrameState`]/
//! [`FrameInput`] pair, the `npc_findframe_b.rs` (S1-D-3 wave B) /
//! `npc_findframe_mid1.rs` (W4-d46) precedent. The `cs_id`-keyed
//! [`find_frame_kind_for_cs_id`] is the vanilla-id seam only: it has no
//! production caller (the live bridge keys on `NpcKind`, not `cs_id`).
//! The pure machines draw nothing; the one `Main.rand` consumer is the
//! Santa arm's `ai[0] == 11` `Next(20) == 0` hold roll (`NPC.cs:69840`),
//! resolved on the live bridge's tick RNG and passed in `FrameInput::env`
//! (the floater group's dust is types 60/634's, the eye group's is type
//! 23's).
//!
//! Row convention: the port tracks frame ROW indices, not pixels —
//! the C#'s `num` (the sheet height / `Main.npcFrameCount[type]`,
//! `NPC.cs:67558`) cancels out of every comparison, exactly as in
//! `npc.rs::find_frame`'s existing arms. The per-kind row counts are
//! `Main.npcFrameCount` (`Main.cs:2047`'s 697-entry initializer),
//! counted entry-by-entry in [`FindFrameExtra1Kind::frame_count`] and
//! cross-checked against the port's `NPC_FRAME_COUNT` in the tests.
//!
//! Humanoid town pose chain: the full `ai[0]` ladder of
//! `NPC.cs:69541-70403` is carried for Santa (142) — the 3/4 talk table
//! by [`talk_pose_extra1`] and every other zone (5, 23, 20-22, 2, 11, 6,
//! 7/19, 9, 18, 10/13, 15, 25, 12, 14/24, 1001, the `CanTalk` 16/17
//! nod) by `npc_findframe_mid1::humanoid_town_pose_full` (the extra-2/
//! extra-8/extra-11 precedent). The `Main.netMode` client arms and the
//! `ai[0] == 11` `Main.rand.Next(20) == 0` reset roll (`:69840`) ride
//! `FrameInput::env` from the live bridge's tick RNG. The dust/gore/
//! emote draws (`:69823-69838`, `:69850`, `:69879-69893`, `:69917`/
//! `:69933`, `:70078`/`:70082`, `:70182`/`:70186`, `:70296-70397`) and
//! the `ai[0] == 6` eight-dust burst are the same documented frame-only
//! skip as the extra-3/extra-8/extra-11 humanoid arms (they need the
//! Dust/Gore pools and NPC-anchored emote bubbles the frame path lacks).
//! The fighter kinds keep `ai[0]` at 0/1 (`can_talk = false`), so the
//! town zones are inert for them.
//! Also skipped: the case-group
//! siblings outside this wave's 15 (the eye group's 23/169/317/318/660,
//! the floater group's 253/316/634/662/664, the penguin group's
//! 168/470 — d47 owns 168, the humanoid list's many later-wave ids).
//! The penguin arm is the SAME machine as d47's 168 CorruptPenguin
//! (`case 148/149/168/470`, `NPC.cs:77344`), but d47 is an in-flight
//! sibling branch — the verbatim twin lands here so this branch
//! compiles alone; the merger dedupes to one shared arm (the keep-one
//! pattern, the d49 scorpion precedent), noted in ANALYSIS.

// The `#![allow(dead_code)]` covers the vanilla-id/`cs_id` seam
// ([`find_frame_kind_for_cs_id`], no production caller — the live bridge
// keys on `NpcKind`) and the [`FindFrameExtra1Kind::vanilla_type`]
// accessor, which only the witnesses call.
#![allow(dead_code)]

/// The extra-1 kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows; the `NpcKind` variants
/// exist and are the live dispatch key).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameExtra1Kind {
    /// `NPCID.Slimer` = 121 — the `case 2` eye group's winged slime.
    Slimer,
    /// `NPCID.IlluminantBat` = 137 — the floater group.
    IlluminantBat,
    /// `NPCID.ToxicSludge` = 141 — `case 141` (the sludge hop).
    ToxicSludge,
    /// `NPCID.SantaClaus` = 142 — the humanoid town group.
    SantaClaus,
    /// `NPCID.Penguin` = 148 — the `case 148/149/168/470` group.
    Penguin,
    /// `NPCID.PenguinBlack` = 149 — the penguin group.
    PenguinBlack,
    /// `NPCID.FaceMonster` = 181 — the humanoid fighter group.
    FaceMonster,
    /// `NPCID.FloatyGross` = 182 — the floater group.
    FloatyGross,
    /// `NPCID.SnowFlinx` = 185 — the humanoid fighter group.
    SnowFlinx,
    /// `NPCID.LostGirl` = 195 — `case 195` (the ai[0] pose ladder).
    LostGirl,
    /// `NPCID.Nymph` = 196 — the humanoid fighter group.
    Nymph,
    /// `NPCID.Lihzahrd` = 198 — the humanoid fighter group.
    Lihzahrd,
    /// `NPCID.LihzahrdCrawler` = 199 — `case 199` (the crawl/climb
    /// two-clock).
    LihzahrdCrawler,
    /// `NPCID.HeadacheSkeleton` = 201 — the humanoid fighter group
    /// (the `:70562` air pin-0 pair).
    HeadacheSkeleton,
    /// `NPCID.MisassembledSkeleton` = 202 — the fighter group (the
    /// air pin-0 pair).
    MisassembledSkeleton,
}

impl FindFrameExtra1Kind {
    /// The vanilla `NPC.type` (`ID/NPCID.cs`'s const rows).
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::Slimer => 121,
            Self::IlluminantBat => 137,
            Self::ToxicSludge => 141,
            Self::SantaClaus => 142,
            Self::Penguin => 148,
            Self::PenguinBlack => 149,
            Self::FaceMonster => 181,
            Self::FloatyGross => 182,
            Self::SnowFlinx => 185,
            Self::LostGirl => 195,
            Self::Nymph => 196,
            Self::Lihzahrd => 198,
            Self::LihzahrdCrawler => 199,
            Self::HeadacheSkeleton => 201,
            Self::MisassembledSkeleton => 202,
        }
    }

    /// `Main.npcFrameCount[type]` — the row counts counted entry-by-entry
    /// out of the 697-entry initializer (`Main.cs:2047-2119`; entry
    /// `type` sits on line `2049 + type / 10`, slot `type % 10`).
    pub fn frame_count(self) -> u32 {
        match self {
            // Main.cs:2061 (entries 120-129): 121 = 4.
            Self::Slimer => 4,
            // Main.cs:2062 (entries 130-139): 137 = 4.
            Self::IlluminantBat => 4,
            // Main.cs:2063 (entries 140-149): 141 = 3, 142 = 25,
            // 148 = 12, 149 = 12.
            Self::ToxicSludge => 3,
            Self::SantaClaus => 25,
            Self::Penguin => 12,
            Self::PenguinBlack => 12,
            // Main.cs:2067 (entries 180-189): 181 = 16, 182 = 5,
            // 185 = 12.
            Self::FaceMonster => 16,
            Self::FloatyGross => 5,
            Self::SnowFlinx => 12,
            // Main.cs:2068 (entries 190-199): 195 = 7, 196 = 14,
            // 198 = 16, 199 = 8.
            Self::LostGirl => 7,
            Self::Nymph => 14,
            Self::Lihzahrd => 16,
            Self::LihzahrdCrawler => 8,
            // Main.cs:2069 (entries 200-209): 201 = 15, 202 = 15.
            Self::HeadacheSkeleton => 15,
            Self::MisassembledSkeleton => 15,
        }
    }
}

/// The vanilla `cs_id` → [`FindFrameExtra1Kind`] seam. NO production
/// caller: the live dispatch (`npc.rs::find_frame_unwired_waves`) keys on
/// `NpcKind` and calls `Npc::find_frame_wave_extra1` directly, so these
/// kinds ARE live today (the roster wave landed them). Returns `None` for
/// every id outside this set.
pub fn find_frame_kind_for_cs_id(cs_id: u16) -> Option<FindFrameExtra1Kind> {
    Some(match cs_id {
        121 => FindFrameExtra1Kind::Slimer,
        137 => FindFrameExtra1Kind::IlluminantBat,
        141 => FindFrameExtra1Kind::ToxicSludge,
        142 => FindFrameExtra1Kind::SantaClaus,
        148 => FindFrameExtra1Kind::Penguin,
        149 => FindFrameExtra1Kind::PenguinBlack,
        181 => FindFrameExtra1Kind::FaceMonster,
        182 => FindFrameExtra1Kind::FloatyGross,
        185 => FindFrameExtra1Kind::SnowFlinx,
        195 => FindFrameExtra1Kind::LostGirl,
        196 => FindFrameExtra1Kind::Nymph,
        198 => FindFrameExtra1Kind::Lihzahrd,
        199 => FindFrameExtra1Kind::LihzahrdCrawler,
        201 => FindFrameExtra1Kind::HeadacheSkeleton,
        202 => FindFrameExtra1Kind::MisassembledSkeleton,
        _ => return None,
    })
}

/// The `NPC` fields `FindFrame` reads/writes for these arms:
/// `frame.Y / num` (the row), `frameCounter`, `spriteDirection`,
/// `rotation` (the Slimer/floater tilt) and `localAI[0]` (the Slimer's
/// one-shot latch `NPC.cs:74962`, the penguin colour bank
/// `NPC.cs:77349-77362`). The wiring step copies them to/from `Npc`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    /// `frame.Y / num` — the sheet row.
    pub row: u32,
    /// `NPC.frameCounter` — a C# `double` (`NPC.cs:6499`), so the
    /// accumulator is exact f64: the float increments (`|vx| * 2 + 1`,
    /// the penguin `|vx|`, `1`) are promoted before adding, as in C#.
    pub counter: f64,
    /// `NPC.spriteDirection` (±1).
    pub sprite_dir: i32,
    /// `NPC.rotation` — only the Slimer + the floater group write it.
    pub rotation: f32,
    /// `NPC.localAI[0]` — the Slimer latch writes it, the penguin bank
    /// reads it.
    pub local_ai0: f32,
}

/// The per-tick inputs the arms read: `velocity`, `direction`, the `ai`
/// slots (the humanoid arm reads `ai[0..3]` for the town pose chain) and
/// the resolved humanoid pose environment (`Main.netMode` + the
/// `ai[0] == 11` `Next(20) == 0` roll).
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub vx: f32,
    pub vy: f32,
    /// `Entity.direction` (±1; 0 leaves `spriteDirection` alone in the
    /// arms that gate on `direction == 1` / `== -1`).
    pub direction: i32,
    pub ai: [f32; 4],
    /// `Main.netMode` (`1` = client) + the `ai[0] == 11` `Next(20) == 0`
    /// roll (`NPC.cs:69840`); `Default` is the single-player no-roll tick.
    pub env: crate::npc_findframe_extra3::FrameEnv,
}

impl Default for FrameInput {
    fn default() -> Self {
        Self {
            vx: 0.0,
            vy: 0.0,
            direction: 1,
            ai: [0.0; 4],
            env: crate::npc_findframe_extra3::FrameEnv::default(),
        }
    }
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the extra-1 kinds — one tick.
pub fn find_frame_extra1(kind: FindFrameExtra1Kind, s: &mut FrameState, i: &FrameInput) {
    match kind {
        // `case 121` in the eye group (`NPC.cs:74942-75008`, shared
        // with 2/23/169/190-194/317/318/660): the one-shot
        // `localAI[0] == 0` latch pins row 2 and sets the flag
        // (`:74962-74966` — 660 shares it, not this wave's). 121 is in
        // NEITHER flip list's first arm (`:74967` carries
        // 2/190-194/317/318), so the `else if` (`:74980`, the 2/121/660
        // arm) runs: the velocity-sign flip (0 leaves it) + the
        // `vx * 0.1` tilt. The 8-tick strip (`num142` = 8 — the 6 is
        // type 660's, `:74994-74997`) walks the full 4 rows. The type-23
        // dust (`:74955-74961`) is another member's, skipped.
        FindFrameExtra1Kind::Slimer => {
            if s.local_ai0 == 0.0 {
                s.local_ai0 = 1.0;
                s.row = 2;
            }
            if i.vx > 0.0 {
                s.sprite_dir = 1;
            }
            if i.vx < 0.0 {
                s.sprite_dir = -1;
            }
            s.rotation = i.vx * 0.1;
            s.counter += 1.0;
            if s.counter >= 8.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= 4 {
                s.row = 0;
            }
        }
        // `case 137` in the floater group (`NPC.cs:75772-75835`, shared
        // with 48/49/51/60/82/93/182/210/211/253/316/634/662/664): the
        // velocity-sign flip (0 leaves it), the `vx * 0.1` tilt (the
        // 210/211 0.2 + double-increment override `:75809-75813` is
        // other members'), the 6-tick strip (`num291` = 6 — the 5 is
        // type 48's, `:75821-75824`) over the FULL 4 rows (`num292` —
        // the `--` list 49/51/60/634 `:75817-75820` does not carry 137).
        // The group's dust spawns (60's flame `:75788-75792`, 634's
        // `Next(10)`-gated `:75793-75799`) are other members' — no RNG
        // for 137.
        FindFrameExtra1Kind::IlluminantBat => {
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
        // `case 141` (`NPC.cs:73925-73942`): the ToxicSludge faces by
        // `direction` UNCONDITIONALLY (0 included, `:73926`); the air
        // pins row 2 and breaks BEFORE the counter (`:73927-73931` —
        // the counter holds); the ground steps every 8 ticks and wraps
        // past row 1 back to 0 (`:73938-73941` — the `> num` check, so
        // row 2 is air-only on the 3-row sheet).
        FindFrameExtra1Kind::ToxicSludge => {
            s.sprite_dir = i.direction;
            if i.vy != 0.0 {
                s.row = 2;
                return;
            }
            s.counter += 1.0;
            if s.counter >= 8.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row > 1 {
                s.row = 0;
            }
        }
        // The humanoid-group case list (`NPC.cs:69447` carries 142) →
        // the shared fighter/town walk (`NPC.cs:69513-70571`). Santa is
        // `townNPC` (`SetDefaults` `:10833`), so `num59` =
        // `ExtraFramesCount[142]` = 9 (`NPCID.cs:4837`) — the walk
        // wraps at 25 - 9 = 16 (the attack rows 16..24 are never
        // walked). Not `IsTownSlime` (`NPCID.cs:4448`), so `num111` = 6
        // / `num112` = row 2; the idle snaps to row 0 (142 is not the
        // 140/489 idle-row-1 pair, `:70425`); the air holds the group's
        // row 1 (142 is NOT in the `:70562` pin list). The FULL town
        // `ai[0]` pose chain (`:69541-70403`) is carried: the 3/4 talk
        // table (`:70095-70194`, `AttackFrameCount[142]` = 4) by
        // `talk_pose_extra1` and the other zones (5 rest, 23, 20-22, 2,
        // 11, 6, 7/19, 9, 18, 10/13, 15, 25, 12, 14/24, 1001, the
        // `CanTalk` 16/17 gossip) by `humanoid_town_pose_full` with
        // `AttackTime[142]` = 34 (`NPCID.cs:4851`) and `CanTalk` true
        // (`townNPC`, aiStyle 7, grounded, not a town pet); the RNG roll
        // + netMode ride `i.env`.
        FindFrameExtra1Kind::SantaClaus => {
            humanoid_frame_extra1(s, i, kind.frame_count(), 9, 4, 34, true, false);
        }
        // The penguin group (`case 148/149/168/470`,
        // `NPC.cs:77344-77409`): the `localAI[0]` 2/3/4 colour bank
        // offsets EVERY row write +3/+6/+9 (`num40`, `:77349-77362`).
        // The grounded flip writes only on direction ±1; the idle
        // snaps to the bank row + zero counter (`:77373-77377`); the
        // walk accumulates `|vx| * 1` and the <6/<12/<15 bands pick
        // rows 0/1/2 (+bank), the >=15 tail zeroes the counter AND
        // writes row 2 (+bank) (`:77395-77396` — unlike the case-3
        // walker's hold quirk, the penguin tail writes the row). Both
        // air arms write row 2 (+bank) + zero counter
        // (`:77398-77407`). 168/470 are d47/later-wave kinds — the
        // verbatim twin of d47's machine (the keep-one note above).
        FindFrameExtra1Kind::Penguin | FindFrameExtra1Kind::PenguinBlack => {
            let bank: u32 = if s.local_ai0 == 2.0 {
                3
            } else if s.local_ai0 == 3.0 {
                6
            } else if s.local_ai0 == 4.0 {
                9
            } else {
                0
            };
            if i.vy == 0.0 {
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                if i.vx == 0.0 {
                    s.row = bank;
                    s.counter = 0.0;
                    return;
                }
                s.counter += (i.vx.abs() * 1.0) as f64;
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
            } else {
                // `:77398-77407` — the rise and fall arms are identical.
                s.counter = 0.0;
                s.row = 2 + bank;
            }
        }
        // The humanoid-group case list (`NPC.cs:69453-69457` carries
        // 181/185/196/198) → the shared fighter walk
        // (`NPC.cs:69513-70571`). None is `isLikeATownNPC` (the
        // `townNPC = true` census over `SetDefaults` carries none of
        // the four), so `num59` = 0 and the walk wraps at the FULL
        // `npcFrameCount`; none is `IsTownSlime`, so `num111` = 6 /
        // `num112` = row 2. None is in the airborne pin list
        // (`:70562` — 201/202 are, later in this wave), so the air
        // holds the group's row 1; none is the 140/489 idle-row-1 pair.
        FindFrameExtra1Kind::FaceMonster
        | FindFrameExtra1Kind::SnowFlinx
        | FindFrameExtra1Kind::Nymph
        | FindFrameExtra1Kind::Lihzahrd => {
            humanoid_frame_extra1(s, i, kind.frame_count(), 0, 0, -1, false, false);
        }
        // `case 182` in the floater group (`NPC.cs:75772-75835`): the
        // same machine as the IlluminantBat above — the velocity-sign
        // flip, the `vx * 0.1` tilt, the 6-tick strip — over the FULL
        // 5 rows (`num292` = 5; the `--` list 49/51/60/634 does not
        // carry 182). No dust, no RNG.
        FindFrameExtra1Kind::FloatyGross => {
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
            if s.row >= 5 {
                s.row = 0;
            }
        }
        // `case 195` (`NPC.cs:74094-74119`): the LostGirl's pose ladder
        // — `ai[0]` <3/<6/<9/<12/<15 picks rows 0/1/2/3/4, the `else`
        // row 5. No counter, no sprite/rotation write; row 6 of the
        // 7-row sheet is never written by this machine.
        FindFrameExtra1Kind::LostGirl => {
            if i.ai[0] < 3.0 {
                s.row = 0;
            } else if i.ai[0] < 6.0 {
                s.row = 1;
            } else if i.ai[0] < 9.0 {
                s.row = 2;
            } else if i.ai[0] < 12.0 {
                s.row = 3;
            } else if i.ai[0] < 15.0 {
                s.row = 4;
            } else {
                s.row = 5;
            }
        }
        // `case 199` (`NPC.cs:75980-76018`): the LihzahrdCrawler's
        // two-clock. The grounded flip writes only on direction ±1
        // (`:75981-75991` — the air keeps the old facing). Rows 0..2
        // climb on the +1 counter stepping every > 6 (`:75992-76000`);
        // at row >= 3 the AIR breaks without a write (`:76003-76006` —
        // the row AND counter hold), the ground accumulates `|vx|`
        // stepping every > 12 over rows 3..7, wrapping past 7 back to
        // 3 (`:76007-76016`).
        FindFrameExtra1Kind::LihzahrdCrawler => {
            if i.vy == 0.0 {
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
            }
            if s.row < 3 {
                s.counter += 1.0;
                if s.counter > 6.0 {
                    s.counter = 0.0;
                    s.row += 1;
                }
            } else {
                if i.vy != 0.0 {
                    return;
                }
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
        // The humanoid-group case list (`NPC.cs:69458-69459` carries
        // 201/202) → the shared fighter walk. Neither is town-like, so
        // `num59` = 0 and the walk wraps at the full 15; BOTH are in
        // the airborne pin list (`:70562`), so the air snaps to row 0
        // (the 201/202 pair, the wave-B AngryBones precedent).
        FindFrameExtra1Kind::HeadacheSkeleton | FindFrameExtra1Kind::MisassembledSkeleton => {
            humanoid_frame_extra1(s, i, kind.frame_count(), 0, 0, -1, false, true);
        }
    }
}

/// The humanoid-group walk (`NPC.cs:69513-70571`) for the extra-1
/// members: the grounded flip (`:69528-69535` — only `direction` ±1
/// writes), the town `ai[0]` pose chain (`:69541-70403` — the 3/4 talk
/// table via [`talk_pose_extra1`] and every other zone via
/// `npc_findframe_mid1::humanoid_town_pose_full`, the extra-8
/// precedent; `can_talk = false` on the fighter kinds, whose aiStyle-3
/// `ai[0]` stays 0/1 so the chain returns `None`), the idle snap to row 0
/// (`:70430-70434` — none of these is the 140/489 idle-row-1 quirk),
/// the `|vx| * 2 + 1` accumulator (`:70467-70468`, the f32 product
/// widened into the f64 `frameCounter` like C#) stepping every > 6
/// (`num111` = 6) over rows 2..count-1-extra (`num112` = row 2, the
/// wrap at `npcFrameCount - num59`, `:70496-70499`), and the airborne
/// row 1 → pin-0 tail (`:70557-70565`).
#[allow(clippy::too_many_arguments)]
fn humanoid_frame_extra1(
    s: &mut FrameState,
    i: &FrameInput,
    count: u32,
    extra: u32,
    attack: u32,
    attack_time: i32,
    can_talk: bool,
    air_row0: bool,
) {
    if i.vy == 0.0 {
        if i.direction == 1 {
            s.sprite_dir = 1;
        }
        if i.direction == -1 {
            s.sprite_dir = -1;
        }
        // `NPC.cs:70095-70194` — the 3/4 talk table (the `CanTalk`
        // gate holds for the town member; aiStyle-3 fighters keep
        // `ai[0]` at 0/1). The emote-bubble draws are the skip.
        if can_talk && (i.ai[0] == 3.0 || i.ai[0] == 4.0) {
            talk_pose_extra1(s, i, count.saturating_sub(attack));
            return;
        }
        // `NPC.cs:69541-69857`, `:69858-70094` and `:70195-70403` — the
        // remaining town `ai[0]` zones (5 rest, 23, 20-22, 2, 11, 6,
        // 7/19, 9, 18, 10/13, 15 attack, 25, 12 shoot, 14/24, 1001 and
        // the 16/17 nod) through the shared full chain.
        if let Some((row, counter)) = crate::npc_findframe_mid1::humanoid_town_pose_full(
            i.ai[0],
            i.ai[1],
            i.ai[2],
            s.row,
            s.counter as f32,
            count,
            attack,
            attack_time,
            can_talk,
            &i.env,
        ) {
            s.row = row;
            s.counter = counter as f64;
            return;
        }
        if i.vx == 0.0 {
            // `NPC.cs:70430-70434`: the idle row 0.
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
            // `:70496-70499`: the wrap at `npcFrameCount - num59`.
            if s.row >= count.saturating_sub(extra) {
                s.row = 2;
            }
        }
    } else {
        // `NPC.cs:70557-70565`: the group's air row 1, then the pin list.
        s.counter = 0.0;
        s.row = if air_row0 { 0 } else { 1 };
    }
}

/// The town talk pose (`NPC.cs:70095-70194`, `ai[0]` 3 = talker, 4 =
/// listener). `CanTalk` is assumed: only the town member of the
/// extra-1 humanoid group reaches these states (the aiStyle-3 fighters
/// keep `ai[0]` at 0/1). The `:70182-70187` emote-bubble side effects
/// are the documented skip — only the row/counter writes are ported,
/// and they are the only state this pass can observe.
fn talk_pose_extra1(s: &mut FrameState, i: &FrameInput, num60: u32) {
    let mut counter = s.counter + 1.0;
    // `:70098-70104` — reset a row outside {0, n-1, n-2, n-4, n-5}.
    let row = s.row as i64;
    let n = num60 as i64;
    let keep = row == 0 || n - 1 == row || n - 2 == row || n - 4 == row || n - 5 == row;
    if !keep {
        s.row = 0;
        counter = 0.0;
    }
    let n = num60;
    let row = if i.ai[0] == 3.0 {
        // `:70110-70149` — num92 (the talker's table).
        if counter < 10.0 {
            0
        } else if counter < 16.0 {
            n.saturating_sub(5)
        } else if counter < 46.0 {
            n.saturating_sub(4)
        } else if counter < 60.0 {
            n.saturating_sub(5)
        } else if counter < 216.0 {
            0
        } else if counter == 216.0 && i.env.net_mode != 1 {
            // `:70130` — the emote arm (`num94 = 70`): num92 stays 0.
            0
        } else if counter < 286.0 {
            if counter % 12.0 < 6.0 { n.saturating_sub(2) } else { 0 }
        } else if counter < 320.0 {
            0
        } else if counter != 320.0 || i.env.net_mode == 1 {
            // `:70142` — a client's 320 falls in here (`320 % 16 = 0`).
            if counter < 420.0 && counter % 16.0 < 8.0 { n.saturating_sub(2) } else { 0 }
        } else {
            // `:70146` — the emote arm (`num94 = 100`): num92 stays 0.
            0
        }
    } else {
        // `:70150-70176` — num93 (the listener's table).
        if counter < 70.0 {
            0
        } else if counter != 70.0 || i.env.net_mode == 1 {
            // `:70154` — a client's 70 falls in here (`70 % 16 = 6`).
            if counter < 160.0 {
                if counter % 16.0 < 8.0 { n.saturating_sub(2) } else { 0 }
            } else if counter < 166.0 {
                n.saturating_sub(5)
            } else if counter < 186.0 {
                n.saturating_sub(4)
            } else if counter < 200.0 {
                n.saturating_sub(5)
            } else if counter < 320.0 {
                0
            } else if counter < 326.0 {
                n.saturating_sub(1)
            } else {
                0
            }
        } else {
            // `:70175` — the emote arm (`num95 = 90`): num93 stays 0.
            0
        }
    };
    s.row = row;
    s.counter = counter;
    // `:70190-70193` — the 420-tick loop.
    if s.counter >= 420.0 {
        s.counter = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(vx: f32, vy: f32) -> FrameInput {
        FrameInput { vx, vy, ..Default::default() }
    }

    fn rows_over(kind: FindFrameExtra1Kind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_extra1(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The `Main.npcFrameCount` rows, counted entry-by-entry out of
    /// the `Main.cs:2047` initializer and cross-checked against the
    /// port's `NPC_FRAME_COUNT` table.
    #[test]
    fn the_extra1_frame_counts_match_the_main_initializer() {
        let table = [
            (FindFrameExtra1Kind::Slimer, 121, 4),
            (FindFrameExtra1Kind::IlluminantBat, 137, 4),
            (FindFrameExtra1Kind::ToxicSludge, 141, 3),
            (FindFrameExtra1Kind::SantaClaus, 142, 25),
            (FindFrameExtra1Kind::Penguin, 148, 12),
            (FindFrameExtra1Kind::PenguinBlack, 149, 12),
            (FindFrameExtra1Kind::FaceMonster, 181, 16),
            (FindFrameExtra1Kind::FloatyGross, 182, 5),
            (FindFrameExtra1Kind::SnowFlinx, 185, 12),
            (FindFrameExtra1Kind::LostGirl, 195, 7),
            (FindFrameExtra1Kind::Nymph, 196, 14),
            (FindFrameExtra1Kind::Lihzahrd, 198, 16),
            (FindFrameExtra1Kind::LihzahrdCrawler, 199, 8),
            (FindFrameExtra1Kind::HeadacheSkeleton, 201, 15),
            (FindFrameExtra1Kind::MisassembledSkeleton, 202, 15),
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

    /// The `cs_id` hook maps exactly the wave's ids and nothing else —
    /// the inertness seam (no current kind's `cs_id` is in the set).
    #[test]
    fn the_cs_id_hook_maps_only_the_extra1_ids() {
        for id in 0u16..=697 {
            let mapped = find_frame_kind_for_cs_id(id);
            let in_set = matches!(
                id,
                121 | 137
                    | 141
                    | 142
                    | 148
                    | 149
                    | 181
                    | 182
                    | 185
                    | 195
                    | 196
                    | 198
                    | 199
                    | 201
                    | 202
            );
            assert_eq!(mapped.is_some(), in_set, "cs_id {id}");
        }
    }

    /// The Slimer (`NPC.cs:74942-75008`): the one-shot latch pins row 2
    /// on the first tick, then the 8-tick strip walks rows 2/3/0/1;
    /// the flip + tilt ride the velocity sign.
    #[test]
    fn the_slimer_latches_row_two_then_walks_the_eight_tick_strip() {
        let mut s = FrameState::default();
        let i = input(2.0, 0.0);
        let mut rows = Vec::new();
        for _ in 0..16 {
            find_frame_extra1(FindFrameExtra1Kind::Slimer, &mut s, &i);
            rows.push(s.row);
        }
        // Tick 1 latches row 2; ticks 2-7 hold it; tick 8 steps to 3;
        // ticks 9-15 hold 3; tick 16 steps to 4 → wraps 0.
        assert_eq!(
            rows,
            vec![2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, 0]
        );
        assert_eq!(s.local_ai0, 1.0, "the latch flag stays set");
        assert_eq!(s.sprite_dir, 1, "the velocity-sign flip");
        assert_eq!(s.rotation, 0.2, "the vx * 0.1 tilt");
        // The latch does not re-fire (localAI[0] == 1 now).
        let before = s.row;
        find_frame_extra1(FindFrameExtra1Kind::Slimer, &mut s, &i);
        assert_ne!(s.row, 2, "no second latch pin (row {before} + tick)");
        // vx == 0 leaves the flip alone but still writes rotation 0.
        let mut t = FrameState { sprite_dir: -1, ..Default::default() };
        find_frame_extra1(FindFrameExtra1Kind::Slimer, &mut t, &input(0.0, 0.0));
        assert_eq!(t.sprite_dir, -1, "0 leaves the flip");
        assert_eq!(t.rotation, 0.0);
    }

    /// The IlluminantBat (`NPC.cs:75772-75835`): the 6-tick strip over
    /// the full 4 rows, the velocity-sign flip + 0.1 tilt.
    #[test]
    fn the_illuminant_bat_flaps_four_rows_every_six_ticks() {
        let mut s = FrameState::default();
        let i = input(-2.0, 0.0);
        find_frame_extra1(FindFrameExtra1Kind::IlluminantBat, &mut s, &i);
        assert_eq!(s.sprite_dir, -1, "flip");
        assert_eq!(s.rotation, -0.2, "tilt");
        assert_eq!(
            rows_over(FindFrameExtra1Kind::IlluminantBat, i, 24),
            vec![
                0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 0
            ]
        );
    }

    /// The ToxicSludge (`NPC.cs:73925-73942`): the ground 0/1 cycle on
    /// the 8-tick clock (the `> num` wrap keeps row 2 air-only), the
    /// air pins row 2 WITHOUT ticking the counter, the flip is
    /// unconditional (direction 0 writes 0).
    #[test]
    fn the_toxic_sludge_hops_two_ground_rows_and_pins_the_air_row() {
        assert_eq!(
            rows_over(FindFrameExtra1Kind::ToxicSludge, input(1.0, 0.0), 16),
            vec![0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 0]
        );
        let mut s = FrameState { row: 1, counter: 5.0, ..Default::default() };
        find_frame_extra1(FindFrameExtra1Kind::ToxicSludge, &mut s, &input(0.0, -3.0));
        assert_eq!((s.row, s.counter), (2, 5.0), "the air break holds the counter");
        let mut t = FrameState { sprite_dir: 1, ..Default::default() };
        let mut i = input(0.0, 0.0);
        i.direction = 0;
        find_frame_extra1(FindFrameExtra1Kind::ToxicSludge, &mut t, &i);
        assert_eq!(t.sprite_dir, 0, "the unconditional direction copy");
    }

    /// Santa (`NPC.cs:69447` → `:69513-70571`): the walk wraps at
    /// 25 - 9 = 16 (ExtraFramesCount[142] = 9, `NPCID.cs:4837`), the
    /// idle snaps to row 0, the air holds row 1 (not in the pin list).
    #[test]
    fn santa_walks_rows_two_to_fifteen_and_wraps_at_sixteen() {
        // vx 1 → +3 a tick; the step fires every 3rd tick (> 6).
        let rows = rows_over(FindFrameExtra1Kind::SantaClaus, input(1.0, 0.0), 45);
        assert_eq!(rows[0], 2, "the first walk tick floors to row 2");
        assert_eq!(rows[2], 3, "the third tick steps");
        // Rows 2..15 = 14 rows; row r (r >= 2) lands on tick 3(r-2),
        // so row 15 lands on tick 39 and holds through tick 41; tick
        // 42 steps to 16 → the wrap at npcFrameCount - num59 = 16.
        assert_eq!(rows[38], 15);
        assert_eq!(rows[40], 15);
        assert_eq!(rows[41], 2, "the wrap at npcFrameCount - num59 = 16");
        let mut s = FrameState { row: 9, counter: 4.0, ..Default::default() };
        find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "the idle snap");
        find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &input(1.0, -2.0));
        assert_eq!((s.row, s.counter), (1, 0.0), "the air row 1");
    }

    /// The extra-1 town pose minimum (`NPC.cs:69858-69866`,
    /// `:70095-70194`): the `ai[0] == 5` rest row (num60 = 25 - 4 = 21
    /// → row 18) and the 3/4 talk tables (`num92` = 16/17/16/0,
    /// `num93` = 0/19). The `:70182-70187` emote draws are skipped.
    #[test]
    fn santa_rests_on_row_eighteen_and_runs_the_talk_tables() {
        let mut i = input(1.0, 0.0);
        i.ai[0] = 5.0;
        let mut s = FrameState { row: 2, counter: 3.0, ..Default::default() };
        find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &i);
        assert_eq!((s.row, s.counter), (18, 0.0), "the ai[0] == 5 rest row");

        // Talker (ai[0] == 3): the counter bands 10/16/46/60.
        let mut i = input(0.0, 0.0);
        i.ai[0] = 3.0;
        let mut s = FrameState::default();
        let mut rows = Vec::new();
        for _ in 0..321 {
            find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &i);
            rows.push(s.row);
        }
        assert_eq!(rows[9], 16, "counter 10..15 → num60-5");
        assert_eq!(rows[15], 17, "counter 16..45 → num60-4");
        assert_eq!(rows[45], 16, "counter 46..59 → num60-5");
        assert_eq!(rows[60], 0, "counter 60..215 → row 0");
        assert_eq!(rows[215], 0, "SP counter 216 is the emote arm (`:70130`) → row 0");
        assert_eq!(rows[319], 0, "SP counter 320 is the emote arm (`:70146`) → row 0");

        // Listener (ai[0] == 4): the <70 idle then the 16-tick flicker.
        let mut i = input(0.0, 0.0);
        i.ai[0] = 4.0;
        let mut s = FrameState::default();
        let mut rows = Vec::new();
        for _ in 0..81 {
            find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &i);
            rows.push(s.row);
        }
        assert_eq!(rows[68], 0, "the <70 band");
        assert_eq!(rows[69], 0, "SP counter 70 is the emote arm (`:70154`) → row 0");
        assert_eq!(rows[75], 0, "76 % 16 = 12 → row 0");
        assert_eq!(rows[79], 19, "80 % 16 = 0 → num60-2");
        // A client (netMode == 1) falls into the flicker at 70.
        let mut ic = i;
        ic.env.net_mode = 1;
        let client_rows = rows_over(FindFrameExtra1Kind::SantaClaus, ic, 71);
        assert_eq!(client_rows[69], 19, "client counter 70 % 16 = 6 → num60-2");

        // The `:70098-70104` out-of-band reset.
        let mut s = FrameState { row: 5, counter: 2.0, ..Default::default() };
        find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &i);
        assert_eq!((s.row, s.counter), (0, 0.0), "row 5 is outside the table");
    }

    /// The penguins (`NPC.cs:77344-77409`): the walk bands <6/<12/<15
    /// over rows 0/1/2, the >=15 tail zeroes the counter AND writes
    /// row 2, the idle snaps to row 0, both air arms pin row 2.
    #[test]
    fn the_penguins_walk_three_bands_and_hold_the_tail_row() {
        for kind in [FindFrameExtra1Kind::Penguin, FindFrameExtra1Kind::PenguinBlack] {
            // vx 1 → +1 a tick: rows 0 (c1-5), 1 (c6-11), 2 (c12-14),
            // then c15 → tail: counter 0, row 2 again.
            assert_eq!(
                rows_over(kind, input(1.0, 0.0), 15),
                vec![0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2],
                "{kind:?}"
            );
            let mut s = FrameState { row: 1, counter: 14.0, ..Default::default() };
            find_frame_extra1(kind, &mut s, &input(1.0, 0.0));
            assert_eq!((s.row, s.counter), (2, 0.0), "{kind:?} the tail write");
            find_frame_extra1(kind, &mut s, &input(0.0, 0.0));
            assert_eq!((s.row, s.counter), (0, 0.0), "{kind:?} the idle snap");
            find_frame_extra1(kind, &mut s, &input(0.0, -1.0));
            assert_eq!((s.row, s.counter), (2, 0.0), "{kind:?} the rise pin");
            find_frame_extra1(kind, &mut s, &input(0.0, 1.0));
            assert_eq!((s.row, s.counter), (2, 0.0), "{kind:?} the fall pin");
        }
    }

    /// The penguin colour banks (`NPC.cs:77349-77362`): localAI[0]
    /// 2/3/4 offset every row write +3/+6/+9.
    #[test]
    fn the_penguin_banks_offset_every_row_write() {
        for (flag, bank) in [(2.0f32, 3u32), (3.0, 6), (4.0, 9)] {
            let mut s = FrameState { local_ai0: flag, ..Default::default() };
            let i = input(0.0, 0.0);
            find_frame_extra1(FindFrameExtra1Kind::Penguin, &mut s, &i);
            assert_eq!(s.row, bank, "bank {flag} idle");
            find_frame_extra1(FindFrameExtra1Kind::Penguin, &mut s, &input(0.0, 2.0));
            assert_eq!(s.row, 2 + bank, "bank {flag} air");
            // A non-bank flag (1) keeps offset 0.
            let mut t = FrameState { local_ai0: 1.0, ..Default::default() };
            find_frame_extra1(FindFrameExtra1Kind::Penguin, &mut t, &i);
            assert_eq!(t.row, 0);
        }
    }

    /// The fighter group (`NPC.cs:69453-69457` → `:69513-70571`):
    /// num59 = 0 so the walk wraps at the FULL count; the air holds
    /// row 1 (none of the four is in the `:70562` pin list); the idle
    /// snaps to row 0.
    #[test]
    fn the_fighter_group_wraps_at_the_full_count_and_holds_air_row_one() {
        for (kind, count) in [
            (FindFrameExtra1Kind::FaceMonster, 16u32),
            (FindFrameExtra1Kind::SnowFlinx, 12),
            (FindFrameExtra1Kind::Nymph, 14),
            (FindFrameExtra1Kind::Lihzahrd, 16),
        ] {
            // vx 1 → +3 a tick; row r (r >= 2) lands on tick 3(r-2);
            // the last walk row count-1 holds 3 ticks, then the wrap.
            let rows = rows_over(kind, input(1.0, 0.0), 3 * (count as usize - 2) + 1);
            assert_eq!(rows[0], 2, "{kind:?} floor");
            assert_eq!(rows[3 * (count as usize - 3)], count - 1, "{kind:?} last row");
            assert_eq!(rows[3 * (count as usize - 2)], 2, "{kind:?} full-count wrap");
            let mut s = FrameState { row: 7, counter: 4.0, ..Default::default() };
            find_frame_extra1(kind, &mut s, &input(1.0, -2.0));
            assert_eq!((s.row, s.counter), (1, 0.0), "{kind:?} air row 1");
            find_frame_extra1(kind, &mut s, &input(0.0, 0.0));
            assert_eq!((s.row, s.counter), (0, 0.0), "{kind:?} idle row 0");
        }
    }

    /// The FloatyGross (`NPC.cs:75772-75835`): the floater machine over
    /// the FULL 5 rows (the `--` list does not carry 182).
    #[test]
    fn the_floaty_gross_flaps_five_rows_every_six_ticks() {
        let mut s = FrameState::default();
        let i = input(3.0, 0.0);
        find_frame_extra1(FindFrameExtra1Kind::FloatyGross, &mut s, &i);
        assert_eq!(s.sprite_dir, 1);
        assert_eq!(s.rotation, 0.3, "the vx * 0.1 tilt");
        assert_eq!(
            rows_over(FindFrameExtra1Kind::FloatyGross, i, 29),
            vec![
                0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 4,
                4, 4, 4, 4, 4
            ]
        );
    }

    /// The LostGirl (`NPC.cs:74094-74119`): the ai[0] <3/<6/<9/<12/<15
    /// ladder over rows 0..5; no counter/sprite/rotation write.
    #[test]
    fn the_lost_girl_pose_ladder_reads_ai_zero() {
        for (ai0, row) in [
            (0.0f32, 0u32),
            (2.9, 0),
            (3.0, 1),
            (5.9, 1),
            (6.0, 2),
            (9.0, 3),
            (12.0, 4),
            (14.9, 4),
            (15.0, 5),
            (100.0, 5),
        ] {
            let mut s = FrameState { counter: 9.0, sprite_dir: -1, rotation: 0.5, ..Default::default() };
            let mut i = input(1.0, 1.0);
            i.ai[0] = ai0;
            find_frame_extra1(FindFrameExtra1Kind::LostGirl, &mut s, &i);
            assert_eq!(s.row, row, "ai[0] {ai0}");
            assert_eq!(s.counter, 9.0, "the ladder never touches the counter");
            assert_eq!(s.sprite_dir, -1, "no sprite write");
            assert_eq!(s.rotation, 0.5, "no rotation write");
        }
    }

    /// The LihzahrdCrawler (`NPC.cs:75980-76018`): the rows 0..2 climb
    /// on the 7-tick +1 clock (step at > 6), the rows 3..7 crawl on the
    /// |vx| > 12 clock wrapping past 7 to 3; the air at row >= 3 holds
    /// BOTH row and counter; the flip is ground-only.
    #[test]
    fn the_lihzahrd_crawler_climbs_then_crawls_and_holds_in_the_air() {
        // The climb: row 0 holds 7 ticks (counter 1..6, step at 7 →
        // row 1), rows 1/2 the same; row 3 lands on tick 21.
        let rows = rows_over(FindFrameExtra1Kind::LihzahrdCrawler, input(0.0, 0.0), 21);
        assert_eq!(rows[6], 1, "the first climb step at counter 7");
        assert_eq!(rows[13], 2);
        assert_eq!(rows[20], 3);
        // The crawl at vx 4: +4 a tick, step at > 12 (tick 4 of the
        // band), rows 3..7 then wrap to 3.
        let mut s = FrameState { row: 3, counter: 0.0, ..Default::default() };
        let i = input(4.0, 0.0);
        let mut crawl = Vec::new();
        for _ in 0..20 {
            find_frame_extra1(FindFrameExtra1Kind::LihzahrdCrawler, &mut s, &i);
            crawl.push(s.row);
        }
        assert_eq!(
            crawl,
            vec![3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 6, 6, 6, 6, 7, 7, 7, 7, 3]
        );
        // The air at row >= 3 holds row AND counter.
        let mut t = FrameState { row: 5, counter: 8.0, sprite_dir: 1, ..Default::default() };
        find_frame_extra1(FindFrameExtra1Kind::LihzahrdCrawler, &mut t, &input(-4.0, -2.0));
        assert_eq!((t.row, t.counter, t.sprite_dir), (5, 8.0, 1), "the air hold");
        // The air at row < 3 still climbs (the C# checks the row first).
        let mut u = FrameState { row: 1, counter: 6.0, ..Default::default() };
        find_frame_extra1(FindFrameExtra1Kind::LihzahrdCrawler, &mut u, &input(0.0, -2.0));
        assert_eq!((u.row, u.counter), (2, 0.0), "the climb runs in the air too");
    }

    /// The 201/202 skeleton pair (`NPC.cs:69458-69459` → `:70562`):
    /// the fighter walk wraps at the full 15, the air snaps to row 0
    /// (both are in the pin list).
    #[test]
    fn the_skeleton_pair_wraps_at_fifteen_and_pins_air_row_zero() {
        for kind in [
            FindFrameExtra1Kind::HeadacheSkeleton,
            FindFrameExtra1Kind::MisassembledSkeleton,
        ] {
            let rows = rows_over(kind, input(1.0, 0.0), 3 * 13 + 1);
            assert_eq!(rows[0], 2, "{kind:?} floor");
            assert_eq!(rows[3 * 12], 14, "{kind:?} last row");
            assert_eq!(rows[3 * 13], 2, "{kind:?} the wrap at 15");
            let mut s = FrameState { row: 9, counter: 4.0, ..Default::default() };
            find_frame_extra1(kind, &mut s, &input(1.0, 2.0));
            assert_eq!((s.row, s.counter), (0, 0.0), "{kind:?} the air pin-0");
        }
    }

    /// Audit 4 c11966/c11968-c11973: Santa's town `ai[0]` zones run the
    /// full pose chain (`NPC.cs:69541-70403`) through
    /// `humanoid_town_pose_full` and the walk accumulates in f64 like the
    /// C# `double frameCounter` (c11967).
    #[test]
    fn santa_runs_the_full_town_pose_chain_and_the_f64_walk() {
        // `ai[0] == 2` small talk: row 0 holds 40 ticks, then num60 - 1
        // (= 20) for 5 ticks, then back to 0 (`NPC.cs:69797-69814`).
        let mut i = input(0.0, 0.0);
        i.ai[0] = 2.0;
        let rows = rows_over(FindFrameExtra1Kind::SantaClaus, i, 46);
        assert_eq!(rows[38], 0, "small talk tick 39");
        assert_eq!(rows[39], 20, "tick 40 → num60 - 1");
        assert_eq!(rows[43], 20, "tick 44 still num60 - 1");
        assert_eq!(rows[44], 0, "tick 45 resets at 5");
        // `ai[0] == 25` pins row 1 (`NPC.cs:70044-70047`).
        let mut i = input(0.0, 0.0);
        i.ai[0] = 25.0;
        let mut s = FrameState { row: 7, counter: 3.0, ..Default::default() };
        find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &i);
        assert_eq!(s.row, 1, "ai[0] == 25 row 1");
        // `ai[0] == 1001` pins num60 - 1 = 20 and zeroes the counter.
        let mut i = input(0.0, 0.0);
        i.ai[0] = 1001.0;
        let mut s = FrameState { row: 7, counter: 9.0, ..Default::default() };
        find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &i);
        assert_eq!((s.row, s.counter), (20, 0.0), "ai[0] == 1001 bow row");
        // `ai[0] == 15`: attack rows num60..num60+3 from ai[1] / 34.
        for (ai1, row) in [(30.0f32, 21u32), (20.0, 22), (14.0, 23), (3.0, 24), (0.0, 0)] {
            let mut i = input(0.0, 0.0);
            i.ai[0] = 15.0;
            i.ai[1] = ai1;
            let mut s = FrameState { row: 7, counter: 3.0, ..Default::default() };
            find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &i);
            assert_eq!(s.row, row, "ai[0] == 15, ai[1] {ai1}");
        }
        // `ai[0] == 11` hold: counter 100 resets only when the bridge's
        // `Next(20) == 0` roll resolved true (`NPC.cs:69840`).
        let mut i = input(0.0, 0.0);
        i.ai[0] = 11.0;
        let mut s = FrameState { row: 20, counter: 99.0, ..Default::default() };
        find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &i);
        assert_eq!((s.row, s.counter), (20, 100.0), "hold without the roll");
        let mut s = FrameState { row: 20, counter: 99.0, ..Default::default() };
        i.env.rand_next20_zero = true;
        find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &i);
        assert_eq!((s.row, s.counter), (0, 0.0), "hold reset on the roll");
        // The walk counter is the C# dynamic `double` (`NPC.cs:6499`).
        let mut s = FrameState { row: 2, counter: 1.25, ..Default::default() };
        find_frame_extra1(FindFrameExtra1Kind::SantaClaus, &mut s, &input(0.5, 0.0));
        assert_eq!(std::mem::size_of_val(&s.counter), 8, "frameCounter is f64");
        assert_eq!((s.row, s.counter), (2, 3.25), "walk counter 1.25 + 2.0");
    }
}
