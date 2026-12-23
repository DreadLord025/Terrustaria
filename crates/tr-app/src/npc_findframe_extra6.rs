//! W4-f26 slice 6 — FindFrame extra wave 6: the NEXT unclaimed missing
//! case ids of `NPC.FindFrame` (`NPC.cs:67548-78323`), counted off the
//! ascending census after the d44-d49/e13/e14/f26/f27 claims (the
//! pushed branches read: d44 owns 37/43/46/47/48/56/57/61/62/63/64/67,
//! d45 69/73/74/83/84/93/94/101/102/103/116/120, d46
//! 150/151/152/156/157/158/159/160/162/163/164/165, d47
//! 166/168/169/170/171/172/173/175/176/178/179/180, d48 355-366, d49
//! 367/374/375/377/378/379/380/430-436/591, e13
//! 121/137/141/142/148/149/181/182/185/195/196/198/199/201/202, e14's
//! declared next-15 203/204/205/209/217/218/219/220/221/224/226/229/
//! 230/231/232, f26 slice-3 182/185/195/196/198/199/201/202/203/204/
//! 205/209/217/218/219, f27 233/234/235/236/237/238/239/240/241/242/
//! 243/244/251/252/253, f26 slice-5 254/255/256/257/258/268/269/270/
//! 271/272/273/274/275/276/277 — the overlaps dedupe). The census
//! re-derived mechanically: 602 C# top-level case ids − 248
//! port-covered − 75 d44-d49 claims = 279 remaining (the e13 base,
//! re-confirmed); minus the 30 e13/e14-declared, f26's 15 + 15 and
//! f27's 15 = 219 unclaimed (the folded segment families — the
//! Destroyer body 135, the Golem heads 246/249, the Fishron hazards
//! 371/373 — resolve through their own `npc.rs::find_frame` arms, not
//! their bestiary folds, the f27 census note). THIS wave owns the
//! FIRST 15 of those from 278 up — **278/279/280/281/282/283/284/285/
//! 286/287/290/291/292/293/295** — the last three Hell Armored Bones,
//! the six post-Plantera dungeon casters, the Bone Lee, the Paladin,
//! the Sniper/Tactical/Commando skeletons and the Angry Bones Big
//! Muscle (`ID/NPCID.cs:11627-11661`). The band skips 288 (the port's
//! DungeonSpirit `npc.rs` arm), 289/294/296 (wave-B's
//! GiantCursedSkull/AngryBonesBig/AngryBonesBigHelmet) and 305 (the
//! port's Scarecrow1 arm) — all port-covered. The f27 co-lane takes
//! the 306+ band (its pushed claim doc read); the in-band remainder
//! 297..304 rides a later slice. Landed 5 kinds per commit.
//!
//! Status: RETIRED — witness only. The kinds ARE in `NpcKind`
//! (npc.rs:1171-1202, 1505-1588) and each one is wired by a live inline
//! `NpcKind::*` arm in `npc.rs::find_frame` — e.g. `BoneLee` →
//! `humanoid_town_frame` (the `NpcKind::BoneLee` arm, helper
//! `fn humanoid_town_frame`), the caster machine (`DiabolistWhite`
//! arm) and `AngryBonesBigMuscle` (its own arm); the d44 witnesses tag
//! them `287 - extra6 (WIRED d44)` (the
//! `w4_d38_final_the_seven_town_standins_are_the_wiring_gap` witness,
//! two copies). Line numbers in this 70k-line file drift between
//! fixers — resolve by symbol. The pure functions below are the
//! shipped frame maths kept as a cross-check, not the production call
//! path: the d44 wiring consumed them inline, and the
//! `find_frame_wave_extra6` bridge in `npc.rs` has zero call sites.
//! Do not re-wire the module. No arm
//! draws `Main.rand`, so the witnesses cannot move a stream.
//!
//! Row convention: the port tracks frame ROW indices, not pixels —
//! the C#'s `num` (the sheet height / `Main.npcFrameCount[type]`,
//! `NPC.cs:67551-67558`) cancels out of every comparison, exactly as in
//! `npc.rs::find_frame`'s existing arms. The per-kind row counts are
//! `Main.npcFrameCount` (`Main.cs:2047`'s 697-entry initializer),
//! counted entry-by-entry in [`FindFrameExtra6Kind::frame_count`] and
//! cross-checked against the port's own `render/entities.rs::
//! NPC_FRAME_COUNT` table.
//!
//! Deliberate skips (recorded in docs/ANALYSIS.md "W4-f26 FindFrame
//! extra wave 6"):
//! * the Armored Bones group's `type == 140` idle row-1 branch
//!   (`NPC.cs:76801-76805`) is DEAD inside the 269..280 case list (140
//!   has its own humanoid-group label, `:69446`, wave-B's
//!   PossessedArmor) — not carried; the group's idle always snaps
//!   row 0 (the slice-5 note);
//! * the caster group's `type == 32 && localAI[3] == 1` +3-row bank
//!   (`NPC.cs:78002-78005`) is DEAD inside the 281..286 case list (32
//!   is the DarkCaster, its own label `:77972` — the port's
//!   `npc.rs::find_frame` DarkCaster arm carries the bank) — not
//!   carried;
//! * the humanoid group's town `ai[0]` pose zones (`NPC.cs:69541-
//!   70403`) are unreachable for the aiStyle-3 fighters 287/295 (the
//!   wave-B `humanoid_fighter_frame` keep-one, the extra-3 delegate
//!   precedent);
//! * none of this wave's arms writes `rotation` — the field is not
//!   even in [`FrameState`] (the slice-5 shape).

// RETIRED — witness only: the kinds are in `NpcKind` and the live inline
// d44 arms in `npc.rs::find_frame` own the production path. Nothing but
// this module's tests and the (uncalled) `find_frame_wave_extra6` bridge
// calls in here, hence the `allow(dead_code)`.
#![allow(dead_code)]

/// The extra-wave-6 kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameExtra6Kind {
    /// `NPCID.HellArmoredBonesSpikeShield` = 278 (`NPCID.cs:11627`) —
    /// the 269..280 Armored Bones group (`NPC.cs:76786`).
    HellArmoredBonesSpikeShield,
    /// `NPCID.HellArmoredBonesMace` = 279 (`NPCID.cs:11629`) — the
    /// same group (`NPC.cs:76787`).
    HellArmoredBonesMace,
    /// `NPCID.HellArmoredBonesSword` = 280 (`NPCID.cs:11631`) — the
    /// same group (`NPC.cs:76788`).
    HellArmoredBonesSword,
    /// `NPCID.RaggedCaster` = 281 (`NPCID.cs:11633`) — the caster
    /// pose group (`NPC.cs:77975`).
    RaggedCaster,
    /// `NPCID.RaggedCasterOpenCoat` = 282 (`NPCID.cs:11635`) — the
    /// same caster group (`NPC.cs:77976`).
    RaggedCasterOpenCoat,
    /// `NPCID.Necromancer` = 283 (`NPCID.cs:11637`) — the same caster
    /// group (`NPC.cs:77977`).
    Necromancer,
    /// `NPCID.NecromancerArmored` = 284 (`NPCID.cs:11639`) — the same
    /// caster group (`NPC.cs:77978`).
    NecromancerArmored,
    /// `NPCID.DiabolistRed` = 285 (`NPCID.cs:11641`) — the same
    /// caster group (`NPC.cs:77979`).
    DiabolistRed,
    /// `NPCID.DiabolistWhite` = 286 (`NPCID.cs:11643`) — the same
    /// caster group (`NPC.cs:77980`).
    DiabolistWhite,
    /// `NPCID.BoneLee` = 287 (`NPCID.cs:11645`) — the humanoid-group
    /// fighter walk (`NPC.cs:69469`, the wave-B keep-one delegate).
    BoneLee,
    /// `NPCID.Paladin` = 290 (`NPCID.cs:11651`) — `case 290`
    /// (`NPC.cs:76915-76968`).
    Paladin,
    /// `NPCID.SkeletonSniper` = 291 (`NPCID.cs:11653`) — the
    /// sniper/tactical draw group (`NPC.cs:77091`).
    SkeletonSniper,
    /// `NPCID.TacticalSkeleton` = 292 (`NPCID.cs:11655`) — the same
    /// draw group (`NPC.cs:77092`).
    TacticalSkeleton,
    /// `NPCID.SkeletonCommando` = 293 (`NPCID.cs:11657`) — the
    /// 110/214/215/216 archer group (`NPC.cs:76973`).
    SkeletonCommando,
    /// `NPCID.AngryBonesBigMuscle` = 295 (`NPCID.cs:11661`) — the
    /// humanoid-group fighter walk (`NPC.cs:69471`, the wave-B
    /// keep-one delegate, the `:70562` air pin-0 member).
    AngryBonesBigMuscle,
}

impl FindFrameExtra6Kind {
    /// The vanilla `NPC.type` — the `FindFrame` switch key.
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::HellArmoredBonesSpikeShield => 278,
            Self::HellArmoredBonesMace => 279,
            Self::HellArmoredBonesSword => 280,
            Self::RaggedCaster => 281,
            Self::RaggedCasterOpenCoat => 282,
            Self::Necromancer => 283,
            Self::NecromancerArmored => 284,
            Self::DiabolistRed => 285,
            Self::DiabolistWhite => 286,
            Self::BoneLee => 287,
            Self::Paladin => 290,
            Self::SkeletonSniper => 291,
            Self::TacticalSkeleton => 292,
            Self::SkeletonCommando => 293,
            Self::AngryBonesBigMuscle => 295,
        }
    }

    /// `Main.npcFrameCount[type]` (`Main.cs:2047`'s initializer,
    /// entry `type` on line `2049 + type/10`, slot `type % 10`) —
    /// cross-checked against `render/entities.rs::NPC_FRAME_COUNT`.
    pub fn frame_count(self) -> u32 {
        match self {
            // Main.cs:2076 (entries 278/279): 15, 15; :2077 (280): 15.
            Self::HellArmoredBonesSpikeShield => 15,
            Self::HellArmoredBonesMace => 15,
            Self::HellArmoredBonesSword => 15,
            // Main.cs:2077 (entries 281..286): 3, 3, 3, 3, 3, 3.
            Self::RaggedCaster => 3,
            Self::RaggedCasterOpenCoat => 3,
            Self::Necromancer => 3,
            Self::NecromancerArmored => 3,
            Self::DiabolistRed => 3,
            Self::DiabolistWhite => 3,
            // Main.cs:2077 (entry 287): 16 — the ONE 16-row sheet in
            // this slice's humanoid pair (295 is 15).
            Self::BoneLee => 16,
            // Main.cs:2078 (entries 290..293): 12, 21, 21, 20.
            Self::Paladin => 12,
            Self::SkeletonSniper => 21,
            Self::TacticalSkeleton => 21,
            Self::SkeletonCommando => 20,
            // Main.cs:2078 (entry 295): 15.
            Self::AngryBonesBigMuscle => 15,
        }
    }
}

/// The wiring seam: the vanilla type → this module's kind (the
/// `find_frame_kind_extra5` precedent). `None` outside the slice.
pub fn find_frame_kind_extra6(vanilla_type: i16) -> Option<FindFrameExtra6Kind> {
    Some(match vanilla_type {
        278 => FindFrameExtra6Kind::HellArmoredBonesSpikeShield,
        279 => FindFrameExtra6Kind::HellArmoredBonesMace,
        280 => FindFrameExtra6Kind::HellArmoredBonesSword,
        281 => FindFrameExtra6Kind::RaggedCaster,
        282 => FindFrameExtra6Kind::RaggedCasterOpenCoat,
        283 => FindFrameExtra6Kind::Necromancer,
        284 => FindFrameExtra6Kind::NecromancerArmored,
        285 => FindFrameExtra6Kind::DiabolistRed,
        286 => FindFrameExtra6Kind::DiabolistWhite,
        287 => FindFrameExtra6Kind::BoneLee,
        290 => FindFrameExtra6Kind::Paladin,
        291 => FindFrameExtra6Kind::SkeletonSniper,
        292 => FindFrameExtra6Kind::TacticalSkeleton,
        293 => FindFrameExtra6Kind::SkeletonCommando,
        295 => FindFrameExtra6Kind::AngryBonesBigMuscle,
        _ => return None,
    })
}

/// The `NPC` fields `FindFrame` reads/writes for these arms:
/// `frame.Y / num` (the row), `frameCounter`, `spriteDirection`. No
/// slice-6 arm writes `rotation` (the header's skip) — the field is
/// not carried. The wiring step copies them to/from `Npc`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    /// `frame.Y / num` — the sheet row.
    pub row: u32,
    /// `NPC.frameCounter` (`NPC.cs:6499` — a C# `double`: each arm
    /// widens its f32 product to f64 before adding, and compares in f64).
    pub counter: f64,
    /// `NPC.spriteDirection` (±1).
    pub sprite_dir: i32,
}

/// The per-tick inputs the arms read: `velocity`, `direction` and the
/// `ai` slots (the casters' `ai[1]` windup, the Paladin's `ai[1]`/
/// `ai[2]` hammer ladder) — no slice-6 arm reads `wet` or `aiAction`.
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub vx: f32,
    pub vy: f32,
    /// `Entity.direction` (±1; 0 leaves `spriteDirection` alone in
    /// the arms that gate on `direction == 1` / `== -1`).
    pub direction: i32,
    pub ai: [f32; 4],
}

impl Default for FrameInput {
    fn default() -> Self {
        Self { vx: 0.0, vy: 0.0, direction: 1, ai: [0.0; 4] }
    }
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the extra-wave-6 kinds — one
/// tick.
pub fn find_frame_extra6(kind: FindFrameExtra6Kind, s: &mut FrameState, i: &FrameInput) {
    match kind {
        // `case 278..280` in the Armored Bones group (`NPC.cs:76777-
        // 76834`, the 269..280 list — the slice-5 nine are the SAME
        // machine, keep-one at the merge): the grounded ±1 flip
        // (`:76791-76798`); the grounded idle snaps row 0 + zeroes
        // the counter (`:76799-76812` — the `type == 140` row-1
        // branch is DEAD inside this case list, the header's skip);
        // the walk lifts any row < 2 to 2 FIRST (`:76813-76816`),
        // then accumulates `|vx| * 2` PLUS 1 (`:76817-76818`), the
        // > 6 counter steps a row (`:76819-76823`), wrapping at the
        // sheet's full count back to row 2 (`:76824-76827`); the AIR
        // branch zeroes the counter and pins row 0 (`:76829-76833`).
        // No rotation write.
        FindFrameExtra6Kind::HellArmoredBonesSpikeShield
        | FindFrameExtra6Kind::HellArmoredBonesMace
        | FindFrameExtra6Kind::HellArmoredBonesSword => {
            if i.vy == 0.0 {
                // `:76791-76798`.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                // `:76799-76812` — the dead 140 branch not carried.
                if i.vx == 0.0 {
                    s.row = 0;
                    s.counter = 0.0;
                    return;
                }
                // `:76813-76816`.
                if s.row < 2 {
                    s.row = 2;
                }
                // `:76817-76823`.
                s.counter += (i.vx.abs() * 2.0f32) as f64;
                s.counter += 1.0;
                if s.counter > 6.0 {
                    s.row += 1;
                    s.counter = 0.0;
                }
                // `:76824-76827`.
                if s.row >= kind.frame_count() {
                    s.row = 2;
                }
            } else {
                // `:76829-76833`.
                s.counter = 0.0;
                s.row = 0;
            }
        }
        // `case 281/282` in the caster pose group (`NPC.cs:77971-
        // 78006`, shared with 32/45/172/693 — the port's
        // GoblinSorcerer/Tim/DarkCaster arm `npc.rs:8066-8078` is the
        // same machine, keep-one at the merge): the grounded ±1 flip
        // (`:77982-77992`); the row snaps to 0 EVERY tick
        // (`:77993`), then the air lifts to row 2 (`:77994-77997`)
        // ELSE the `ai[1] > 0` cast windup lifts to row 1
        // (`:77998-78001`). The `type == 32 && localAI[3] == 1`
        // +3-row bank (`:78002-78005`) is DEAD inside this case list
        // (the header's skip). The counter is NEVER touched; no
        // rotation write.
        FindFrameExtra6Kind::RaggedCaster
        | FindFrameExtra6Kind::RaggedCasterOpenCoat
        | FindFrameExtra6Kind::Necromancer
        | FindFrameExtra6Kind::NecromancerArmored
        | FindFrameExtra6Kind::DiabolistRed
        | FindFrameExtra6Kind::DiabolistWhite => {
            // `:77982-77992`.
            if i.vy == 0.0 {
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
            }
            // `:77993-78001` — the dead 32 bank not carried.
            s.row = 0;
            if i.vy != 0.0 {
                s.row = 2;
            } else if i.ai[1] > 0.0 {
                s.row = 1;
            }
        }
        // The humanoid-group case list (`NPC.cs:69469`/`:69471`
        // carries 287/295) → the shared fighter walk (`NPC.cs:69526-
        // 70500`) via the wave-B keep-one helper (the extra-3
        // SnowFlinx/Nymph/Lihzahrd delegate precedent). Neither is
        // `isLikeATownNPC` (`NPC.cs:6887-6897` — only 453 + the town
        // flag; their SetDefaults arms `:12764-12777`/`:12878-12890`
        // set aiStyle 3, no townNPC), so `num57` = 0 and the walk
        // wraps at the FULL `npcFrameCount` (287 = 16, 295 = 15);
        // neither is a town slime, so `num108` = 6 and `num109` =
        // row 2. The airborne pin list (`:70562`) carries 295 (row
        // 0, with wave-B's 294/296) but NOT 287 (the group's row 1).
        // Neither is the 140/489 idle-row-1 pair (the idle snaps
        // row 0, `:70425-70434`).
        FindFrameExtra6Kind::BoneLee | FindFrameExtra6Kind::AngryBonesBigMuscle => {
            let bi = crate::npc_findframe_b::FrameInput {
                vx: i.vx,
                vy: i.vy,
                direction: i.direction,
                wet: false,
                ai: i.ai,
            };
            let mut bs = crate::npc_findframe_b::FrameState {
                row: s.row,
                counter: s.counter,
                sprite_dir: s.sprite_dir,
                rotation: 0.0,
            };
            // 287 holds the group's air row 1; 295 IS in the `:70562`
            // pin list (with wave-B's 294/296) — the air snaps row 0.
            let air_row0 = kind == FindFrameExtra6Kind::AngryBonesBigMuscle;
            crate::npc_findframe_b::humanoid_fighter_frame(
                &mut bs,
                &bi,
                kind.frame_count(),
                air_row0,
                false,
            );
            s.row = bs.row;
            s.counter = bs.counter;
            s.sprite_dir = bs.sprite_dir;
        }
        // `case 290` (`NPC.cs:76915-76968`): the Paladin. The
        // grounded ±1 flip (`:76917-76925`); the `ai[2] > 0` hammer
        // pose (`:76926-76941`) picks the row off `ai[1]`: < 10 row
        // 11, < 20 row 10, else row 9 — and BREAKS (the counter is
        // untouched). The idle snaps row 0 + zeroes the counter
        // (`:76942-76947`); the walk lifts any row < 2 to 2
        // (`:76948-76951`), accumulates `|vx| * 1` — NO +1
        // (`:76952`, unlike the bones/humanoid walkers), the > 6
        // counter steps a row (`:76953-76957`), and the wrap is the
        // STRICT `frame.Y > num * 8` (`:76958-76961` — row 9 wraps
        // to 2, NOT the sheet's full 12 rows: rows 9..11 are the
        // hammer poses). The air zeroes the counter and pins row 1
        // (`:76963-76967`). No rotation write.
        FindFrameExtra6Kind::Paladin => {
            if i.vy == 0.0 {
                // `:76917-76925`.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                // `:76926-76941`.
                if i.ai[2] > 0.0 {
                    s.row = if i.ai[1] < 10.0 {
                        11
                    } else if i.ai[1] < 20.0 {
                        10
                    } else {
                        9
                    };
                    return;
                }
                // `:76942-76947`.
                if i.vx == 0.0 {
                    s.counter = 0.0;
                    s.row = 0;
                    return;
                }
                // `:76948-76951`.
                if s.row < 2 {
                    s.row = 2;
                }
                // `:76952-76957`.
                s.counter += i.vx.abs() as f64;
                if s.counter > 6.0 {
                    s.row += 1;
                    s.counter = 0.0;
                }
                // `:76958-76961` — the strict > 8 wrap.
                if s.row > 8 {
                    s.row = 2;
                }
            } else {
                // `:76963-76967`.
                s.counter = 0.0;
                s.row = 1;
            }
        }
        // `case 291/292` (`NPC.cs:77091-77130`): the Sniper/Tactical
        // draw walk. The grounded ±1 flip (`:77094-77102`); the
        // `ai[2] > 0` draw pose (`:77103-77109`) copies `direction`
        // UNCONDITIONALLY (0 included — not the ±1 gate) and pins
        // row `(int)ai[2] - 1`, counter zeroed, BREAK. The walk
        // lifts any row < 7 to 7 (`:77110-77113`), accumulates
        // `|vx| * 3.3` (`:77114`), the > 6 counter steps a row
        // (`:77115-77119`), wrapping at the FULL 21 rows back to 7
        // (`:77120-77123` — rows 0..6 are the aim/draw poses). The
        // air zeroes the counter and pins row 6 (`:77125-77129`).
        // No rotation write.
        FindFrameExtra6Kind::SkeletonSniper | FindFrameExtra6Kind::TacticalSkeleton => {
            if i.vy == 0.0 {
                // `:77094-77102`.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                // `:77103-77109`.
                if i.ai[2] > 0.0 {
                    s.sprite_dir = i.direction;
                    // The C# writes `(int)ai[2] - 1` outright
                    // (`:77106`): for fractional 0 < ai[2] < 1 it yields
                    // row -1 (`frame.Y = -num`). The draw AI only ever
                    // sets whole 1.. poses; the u32 row port cannot
                    // carry -1, so `.max(0)` is a DELIBERATE saturate
                    // deviation (the ElfArcher 350 precedent,
                    // `npc.rs:8896-8900`; recorded in docs/ANALYSIS.md
                    // "W4-f26 FindFrame extra wave 6") — row 0 here is
                    // NOT the C# row -1.
                    s.row = ((i.ai[2] as i32) - 1).max(0) as u32;
                    s.counter = 0.0;
                    return;
                }
                // `:77110-77113`.
                if s.row < 7 {
                    s.row = 7;
                }
                // `:77114-77119`.
                s.counter += (i.vx.abs() * 3.3f32) as f64;
                if s.counter > 6.0 {
                    s.row += 1;
                    s.counter = 0.0;
                }
                // `:77120-77123`.
                if s.row >= kind.frame_count() {
                    s.row = 7;
                }
            } else {
                // `:77125-77129`.
                s.counter = 0.0;
                s.row = 6;
            }
        }
        // `case 293` in the 110/214/215/216 archer group (`NPC.cs:
        // 76969-77011`): the SAME machine as wave-B's SkeletonArcher
        // (110) / IcyMerman (206) arms (`npc_findframe_b.rs:434-463`)
        // — the keep-one delegate (the extra-3 humanoid precedent).
        // Both sheets are 20 rows (`Main.cs:2060` entry 110 =
        // `Main.cs:2078` entry 293, cross-checked in the witness),
        // so the wave-B arm's internal `frame_count()` is exactly
        // this kind's: the shot pose pins row `(int)ai[2]` (NO -1,
        // unlike 291/292), the walk climbs rows 6..19 at `|vx| * 3`,
        // the air holds row 0.
        FindFrameExtra6Kind::SkeletonCommando => {
            let bi = crate::npc_findframe_b::FrameInput {
                vx: i.vx,
                vy: i.vy,
                direction: i.direction,
                wet: false,
                ai: i.ai,
            };
            let mut bs = crate::npc_findframe_b::FrameState {
                row: s.row,
                counter: s.counter,
                sprite_dir: s.sprite_dir,
                rotation: 0.0,
            };
            crate::npc_findframe_b::find_frame_b(
                crate::npc_findframe_b::FindFrameKind::SkeletonArcher,
                &mut bs,
                &bi,
            );
            s.row = bs.row;
            s.counter = bs.counter;
            s.sprite_dir = bs.sprite_dir;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(vx: f32, vy: f32) -> FrameInput {
        FrameInput { vx, vy, ..Default::default() }
    }

    fn rows_over(kind: FindFrameExtra6Kind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_extra6(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The frame-count table agrees with the port's verbatim
    /// `NPC_FRAME_COUNT` (`Main.cs:2047` initializer cross-check).
    #[test]
    fn f26s6_frame_counts_match_the_port_table() {
        let table = crate::render::entities::NPC_FRAME_COUNT;
        for k in [
            FindFrameExtra6Kind::HellArmoredBonesSpikeShield,
            FindFrameExtra6Kind::HellArmoredBonesMace,
            FindFrameExtra6Kind::HellArmoredBonesSword,
            FindFrameExtra6Kind::RaggedCaster,
            FindFrameExtra6Kind::RaggedCasterOpenCoat,
            FindFrameExtra6Kind::Necromancer,
            FindFrameExtra6Kind::NecromancerArmored,
            FindFrameExtra6Kind::DiabolistRed,
            FindFrameExtra6Kind::DiabolistWhite,
            FindFrameExtra6Kind::BoneLee,
            FindFrameExtra6Kind::Paladin,
            FindFrameExtra6Kind::SkeletonSniper,
            FindFrameExtra6Kind::TacticalSkeleton,
            FindFrameExtra6Kind::SkeletonCommando,
            FindFrameExtra6Kind::AngryBonesBigMuscle,
        ] {
            assert_eq!(
                k.frame_count(),
                table[k.vanilla_type() as usize],
                "{k:?} ({})",
                k.vanilla_type()
            );
        }
    }

    /// The Hell bones walk at vx 3 steps EVERY tick (3*2+1 = 7 > 6):
    /// the first tick lifts idle row 0 to 2 then steps to 3, the
    /// stride reaches row 14 and the 13th tick wraps 15 → 2
    /// (`NPC.cs:76813-76827`, replay-derived).
    #[test]
    fn f26s6_the_hell_bones_stride_from_2_and_wrap_at_15() {
        for k in [
            FindFrameExtra6Kind::HellArmoredBonesSpikeShield,
            FindFrameExtra6Kind::HellArmoredBonesMace,
            FindFrameExtra6Kind::HellArmoredBonesSword,
        ] {
            assert_eq!(
                rows_over(k, input(3.0, 0.0), 13),
                vec![3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 2],
                "{k:?}"
            );
        }
    }

    /// The Hell bones' air pins row 0 + zeroes the counter; the
    /// grounded idle snaps row 0; the grounded flip gates on
    /// direction ±1 (0 leaves the flip alone).
    #[test]
    fn f26s6_the_hell_bones_air_idle_pins_and_flip_gate() {
        let k = FindFrameExtra6Kind::HellArmoredBonesSword;
        let mut s = FrameState { row: 9, counter: 4.0, sprite_dir: 1 };
        find_frame_extra6(k, &mut s, &input(2.0, -1.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
        find_frame_extra6(k, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
        let mut i = input(1.0, 0.0);
        i.direction = 0;
        find_frame_extra6(k, &mut s, &i);
        assert_eq!(s.sprite_dir, 1, "direction 0 leaves the flip");
        i.direction = -1;
        find_frame_extra6(k, &mut s, &i);
        assert_eq!(s.sprite_dir, -1);
    }

    /// The counter is the C# `double` (`NPC.cs:6499`): the Hell bones
    /// add the f32 product `|vx|*2` widened to f64 plus 1; at vx 0.1f
    /// the five-tick sum is 6.0000000149 > 6.0, so the row steps on
    /// tick 5 (an f32 sum would sit at exactly 6.0 and stall one tick).
    #[test]
    fn f26s6_the_counter_rides_the_csharp_double_accumulator() {
        assert_eq!(
            rows_over(FindFrameExtra6Kind::HellArmoredBonesSword, input(0.1, 0.0), 5),
            vec![2, 2, 2, 2, 3]
        );
    }

    /// The caster pose machine (`NPC.cs:77993-78001`): row 0 stands,
    /// `ai[1] > 0` winds up on row 1, ANY nonzero vy pins row 2 (the
    /// air wins over the windup); the counter is NEVER touched.
    #[test]
    fn f26s6_the_casters_pose_ladder_keeps_the_counter() {
        for k in [
            FindFrameExtra6Kind::RaggedCaster,
            FindFrameExtra6Kind::RaggedCasterOpenCoat,
            FindFrameExtra6Kind::Necromancer,
            FindFrameExtra6Kind::NecromancerArmored,
            FindFrameExtra6Kind::DiabolistRed,
            FindFrameExtra6Kind::DiabolistWhite,
        ] {
            let mut s = FrameState { row: 2, counter: 7.0, sprite_dir: 1 };
            find_frame_extra6(k, &mut s, &input(3.0, 0.0));
            assert_eq!((s.row, s.counter), (0, 7.0), "{k:?} stand");
            let mut windup = input(0.0, 0.0);
            windup.ai[1] = 0.5;
            find_frame_extra6(k, &mut s, &windup);
            assert_eq!((s.row, s.counter), (1, 7.0), "{k:?} windup");
            let mut air = input(0.0, -2.0);
            air.ai[1] = 3.0;
            find_frame_extra6(k, &mut s, &air);
            assert_eq!((s.row, s.counter), (2, 7.0), "{k:?} air wins");
            find_frame_extra6(k, &mut s, &input(0.0, 2.0));
            assert_eq!(s.row, 2, "{k:?} falling air too");
        }
    }

    /// The Bone Lee rides the wave-B humanoid fighter walk on the
    /// 16-row sheet (`NPC.cs:69526-70500`): vx 3 steps every tick
    /// (3*2+1 = 7 > 6), the stride lifts idle row 0 to 2 then steps
    /// to 3, reaches row 15 and the 14th tick wraps 16 → 2; the air
    /// holds row 1 (287 is NOT in the `:70562` pin list); the idle
    /// snaps row 0 (not the 140/489 pair).
    #[test]
    fn f26s6_the_bone_lee_walks_the_16_row_sheet() {
        let k = FindFrameExtra6Kind::BoneLee;
        assert_eq!(
            rows_over(k, input(3.0, 0.0), 14),
            vec![3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 2]
        );
        let mut s = FrameState { row: 9, counter: 4.0, sprite_dir: 1 };
        find_frame_extra6(k, &mut s, &input(2.0, -1.0));
        assert_eq!((s.row, s.counter), (1, 0.0), "air row 1, not 0");
        find_frame_extra6(k, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "idle row 0");
        // The slow walk keeps the accumulator: vx 1 → +3/tick, the
        // step fires on ticks 3/6 (9 > 6, remainder zeroed).
        assert_eq!(rows_over(k, input(1.0, 0.0), 7), vec![2, 2, 3, 3, 3, 4, 4]);
    }

    /// The Paladin's hammer pose ladder (`NPC.cs:76926-76941`):
    /// ai[2] > 0 picks row 11 / 10 / 9 off the ai[1] < 10 / < 20
    /// bands, the counter UNTOUCHED; the walk accumulates |vx| with
    /// NO +1 and wraps at the STRICT row > 8 (`:76952-76961` — rows
    /// 9..11 are hammer-only); the air pins row 1, the idle row 0.
    #[test]
    fn f26s6_the_paladin_hammer_ladder_and_strict_8_wrap() {
        let k = FindFrameExtra6Kind::Paladin;
        let mut s = FrameState { row: 4, counter: 5.0, sprite_dir: 1 };
        let mut hammer = input(3.0, 0.0);
        hammer.ai[2] = 1.0;
        hammer.ai[1] = 5.0;
        find_frame_extra6(k, &mut s, &hammer);
        assert_eq!((s.row, s.counter), (11, 5.0));
        hammer.ai[1] = 15.0;
        find_frame_extra6(k, &mut s, &hammer);
        assert_eq!((s.row, s.counter), (10, 5.0));
        hammer.ai[1] = 25.0;
        find_frame_extra6(k, &mut s, &hammer);
        assert_eq!((s.row, s.counter), (9, 5.0));
        // vx 7 → +7/tick > 6 steps every tick from the lift-to-2:
        // rows 3..8 then the 9-wrap → 2 (the strict > 8, replay).
        assert_eq!(rows_over(k, input(7.0, 0.0), 8), vec![3, 4, 5, 6, 7, 8, 2, 3]);
        // vx 3 → +3/tick, steps on ticks 3/6 (9 > 6, zeroed).
        assert_eq!(rows_over(k, input(3.0, 0.0), 6), vec![2, 2, 3, 3, 3, 4]);
        let mut s = FrameState { row: 7, counter: 2.0, sprite_dir: 1 };
        find_frame_extra6(k, &mut s, &input(0.0, 1.0));
        assert_eq!((s.row, s.counter), (1, 0.0), "air row 1");
        find_frame_extra6(k, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "idle row 0");
    }

    /// The Sniper/Tactical draw walk (`NPC.cs:77103-77129`): the
    /// ai[2] > 0 pose pins row (int)ai[2]-1 with the UNCONDITIONAL
    /// direction copy (0 included) and zeroes the counter; the walk
    /// lifts to 7 and accumulates |vx|*3.3 (vx 2 → 6.6 > 6 steps
    /// every tick), wrapping at 21 back to 7; the air pins row 6.
    #[test]
    fn f26s6_the_snipers_draw_pose_and_21_row_walk() {
        for k in [FindFrameExtra6Kind::SkeletonSniper, FindFrameExtra6Kind::TacticalSkeleton] {
            let mut s = FrameState { row: 9, counter: 4.0, sprite_dir: 1 };
            let mut draw = input(2.0, 0.0);
            draw.ai[2] = 3.0;
            draw.direction = 0;
            find_frame_extra6(k, &mut s, &draw);
            assert_eq!((s.row, s.counter, s.sprite_dir), (2, 0.0, 0), "{k:?} pose");
            // Port saturate, NOT the C# result: for ai[2] = 0.5 C#
            // writes (int)0.5 - 1 = -1 (frame.Y = -num); the u32 row
            // port saturates at 0 (documented deviation).
            draw.ai[2] = 0.5;
            find_frame_extra6(k, &mut s, &draw);
            assert_eq!(s.row, 0, "{k:?} port saturate (C# row is -1)");
            // vx 2 → 6.6/tick: lift 0→7, step to 8, stride to 20,
            // the 14th tick wraps 21 → 7 (replay-derived).
            assert_eq!(
                rows_over(k, input(2.0, 0.0), 14),
                vec![8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 7],
                "{k:?}"
            );
            let mut s = FrameState { row: 12, counter: 3.0, sprite_dir: 1 };
            find_frame_extra6(k, &mut s, &input(1.0, -1.0));
            assert_eq!((s.row, s.counter), (6, 0.0), "{k:?} air row 6");
        }
    }

    /// The Commando is the wave-B archer machine keep-one: both
    /// sheets are 20 rows, the shot pose pins row (int)ai[2] with
    /// NO -1 (unlike 291/292), the walk climbs 6..19 at |vx|*3, the
    /// air holds row 0 (`NPC.cs:76984-77009`).
    #[test]
    fn f26s6_the_commando_delegates_to_the_wave_b_archer() {
        let k = FindFrameExtra6Kind::SkeletonCommando;
        assert_eq!(
            k.frame_count(),
            crate::npc_findframe_b::FindFrameKind::SkeletonArcher.frame_count(),
            "the two 20-row sheets must agree for the delegate"
        );
        let mut s = FrameState { row: 3, counter: 5.0, sprite_dir: 1 };
        let mut shot = input(3.0, 0.0);
        shot.ai[2] = 4.0;
        shot.direction = -1;
        find_frame_extra6(k, &mut s, &shot);
        assert_eq!((s.row, s.counter, s.sprite_dir), (4, 0.0, -1), "no -1");
        // vx 2 → +6/tick never > 6: the row holds at the lift-to-6.
        // vx 2 -> +6/tick: tick 2's 12 > 6 steps (`NPC.cs:77000-77005`),
        // so the lift-to-6 holds one tick, then rows 7/7.
        assert_eq!(rows_over(k, input(2.0, 0.0), 3), vec![6, 7, 7]);
        // vx 3 → +9/tick steps every tick: 7..19 then wrap 20 → 6.
        assert_eq!(
            rows_over(k, input(3.0, 0.0), 14),
            vec![7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 6]
        );
        let mut s = FrameState { row: 11, counter: 2.0, sprite_dir: 1 };
        find_frame_extra6(k, &mut s, &input(0.0, 2.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "air row 0");
    }

    /// The Angry Bones Big Muscle is the `:70562` air pin-0 member:
    /// the air snaps row 0 (the Bone Lee twin holds row 1), the walk
    /// wraps at the 15-row sheet, the idle snaps row 0.
    #[test]
    fn f26s6_the_big_muscle_air_pins_0_on_the_15_row_sheet() {
        let k = FindFrameExtra6Kind::AngryBonesBigMuscle;
        let mut s = FrameState { row: 9, counter: 4.0, sprite_dir: 1 };
        find_frame_extra6(k, &mut s, &input(2.0, -1.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "air row 0 (the pin list)");
        assert_eq!(
            rows_over(k, input(3.0, 0.0), 13),
            vec![3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 2],
            "the 15-row wrap (287's 16-row twin reaches 15)"
        );
        find_frame_extra6(k, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "idle row 0");
    }

    /// The 15-kind strip sweep: every kind ticks 18 input combos
    /// (vx 0/1/3 × vy 0/-2/2 × ai[2] 0/2, ai[1] = 15, direction
    /// alternating) for 10 ticks each — every row stays inside its
    /// own sheet and no arm touches a field outside the triple
    /// (the slice-5 5x3x3 sweep precedent, replay-derived bounds).
    #[test]
    fn f26s6_the_15_kind_strip_sweep_stays_in_sheet() {
        let kinds = [
            FindFrameExtra6Kind::HellArmoredBonesSpikeShield,
            FindFrameExtra6Kind::HellArmoredBonesMace,
            FindFrameExtra6Kind::HellArmoredBonesSword,
            FindFrameExtra6Kind::RaggedCaster,
            FindFrameExtra6Kind::RaggedCasterOpenCoat,
            FindFrameExtra6Kind::Necromancer,
            FindFrameExtra6Kind::NecromancerArmored,
            FindFrameExtra6Kind::DiabolistRed,
            FindFrameExtra6Kind::DiabolistWhite,
            FindFrameExtra6Kind::BoneLee,
            FindFrameExtra6Kind::Paladin,
            FindFrameExtra6Kind::SkeletonSniper,
            FindFrameExtra6Kind::TacticalSkeleton,
            FindFrameExtra6Kind::SkeletonCommando,
            FindFrameExtra6Kind::AngryBonesBigMuscle,
        ];
        for k in kinds {
            let mut s = FrameState::default();
            let mut combo = 0;
            for vx in [0.0f32, 1.0, 3.0] {
                for vy in [0.0f32, -2.0, 2.0] {
                    for ai2 in [0.0f32, 2.0] {
                        let i = FrameInput {
                            vx,
                            vy,
                            direction: if combo % 2 == 0 { 1 } else { -1 },
                            ai: [0.0, 15.0, ai2, 0.0],
                        };
                        for _ in 0..10 {
                            find_frame_extra6(k, &mut s, &i);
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

    /// The seam maps exactly this slice's ids — the covered 288/289/
    /// 294/296/305 and the slice-5 277 stay `None`.
    #[test]
    fn f26s6_the_seam_maps_exactly_the_slice() {
        for (id, k) in [
            (278, FindFrameExtra6Kind::HellArmoredBonesSpikeShield),
            (279, FindFrameExtra6Kind::HellArmoredBonesMace),
            (280, FindFrameExtra6Kind::HellArmoredBonesSword),
            (281, FindFrameExtra6Kind::RaggedCaster),
            (282, FindFrameExtra6Kind::RaggedCasterOpenCoat),
            (283, FindFrameExtra6Kind::Necromancer),
            (284, FindFrameExtra6Kind::NecromancerArmored),
            (285, FindFrameExtra6Kind::DiabolistRed),
            (286, FindFrameExtra6Kind::DiabolistWhite),
            (287, FindFrameExtra6Kind::BoneLee),
            (290, FindFrameExtra6Kind::Paladin),
            (291, FindFrameExtra6Kind::SkeletonSniper),
            (292, FindFrameExtra6Kind::TacticalSkeleton),
            (293, FindFrameExtra6Kind::SkeletonCommando),
            (295, FindFrameExtra6Kind::AngryBonesBigMuscle),
        ] {
            assert_eq!(find_frame_kind_extra6(id), Some(k));
            assert_eq!(k.vanilla_type(), id);
        }
        for id in [277, 288, 289, 294, 296, 297, 305] {
            assert_eq!(find_frame_kind_extra6(id), None, "{id}");
        }
    }
}
