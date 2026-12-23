//! W4-f27 — FindFrame extra wave 8 (slice 8): the humanoid-group trio
//! **453 (the Skeleton Merchant) / 460 (the Butcher) / 462 (Fritz)** of
//! `NPC.FindFrame` (`NPC.cs:67548-78847`) — the only ids of this wave
//! that `npc.rs::find_frame_wave_extra8` (the bridge; called for
//! 453/460/462 from `npc.rs::find_frame_inner`) dispatches; it calls
//! [`find_frame_extra8`] once per tick.
//!
//! a05-S05-053-1 — one owner per case. This module used to carry the
//! whole 15-id wave (443-452/453/454/460/461/462); the other twelve ids
//! — the six gold critters 443-448, the four bone-throwing skeletons
//! 449-452, the Cultist Dragon Head 454 and the Creature From The Deep
//! 461 — are owned INLINE by `npc.rs::find_frame` (the W4-c8/W4-c9
//! arms), and no dispatcher routes them here: the
//! `_ => find_frame_unwired_waves` fallthrough in
//! `npc.rs::find_frame_inner` covers 657-662 only. Their duplicate
//! machines were DELETED;
//! the matching arms in [`find_frame_extra8`] are a documented no-op.
//! The `FindFrameExtra8Kind` variants and [`find_frame_kind_extra8`]
//! stay as the slice's type table (the mapper keyed on them; the tests
//! sweep every variant's frame count against `NPC_FRAME_COUNT`).
//!
//! Shape: the machines are pure functions over a small
//! [`FrameState`]/[`FrameInput`] pair; the wiring seam is
//! `npc.rs::find_frame_wave_extra8`, which copies `row`/`counter`/
//! `sprite_dir`/`rotation`/`localAI[0]` out, runs one tick and copies
//! them back (the `Npc::find_frame_wave_a` bridge precedent). The 453
//! arm reads the real `Main.netMode` (`FrameEnv::net_mode`, from the
//! `NpcBuffs::net_mode` mirror) and the pre-resolved
//! `Main.rand.Next(20) == 0` hold roll (`FrameEnv::rand_next20_zero`,
//! drawn by the wiring on the `ai[0] == 11` hold ticks with
//! `frameCounter + 1 >= 100`, `NPC.cs:69840`). The dust/gore/emote side
//! effects of that chain (the `ai[0] == 11` counter-50 burst, the
//! `ai[0] == 6` eight-dust burst, the emote bubbles and the `16/17`
//! partner emote loop) stay skipped — the
//! `npc_findframe_extra3`/`extra11` precedent (audit c12210/c12211).
//!
//! Row convention: the port tracks frame ROW indices, not pixels —
//! the C#'s `num` (the sheet height / `Main.npcFrameCount[type]`,
//! `NPC.cs:67558`) cancels out of every comparison, exactly as in
//! `npc.rs::find_frame`'s existing arms. The per-kind row counts are
//! `Main.npcFrameCount` (`Main.cs:2047`'s 697-entry initializer),
//! counted entry-by-entry in [`FindFrameExtra8Kind::frame_count`] and
//! cross-checked against the port's own `render/entities.rs::
//! NPC_FRAME_COUNT` table.
//!
//! Deliberate skips (recorded in docs/ANALYSIS.md "W4-f27 FindFrame
//! extra wave 8"):
//! * the 446/444/448 group skips (the grasshopper's bestiary-icon dummy
//!   branch, the butterfly's type-356-only colour bank, the worm's
//!   tile-slope probe) now belong to the inline `npc.rs::find_frame`
//!   arms that own those cases; [`FrameInput::slope`] is read by no
//!   live arm (kept as the seam's input slot, the worm's probe belongs
//!   to the inline 448 arm);
//! * the humanoid group's town `ai[0]` pose chain (`NPC.cs:69541-70403`)
//!   is carried for 453 (the Skeleton Merchant, c1180) through
//!   `npc_findframe_mid1::humanoid_town_pose_full`; 460/462 are aiStyle-3
//!   fighters (`NPC.cs:15538`/`:15564`, no `townNPC`), the wave-B
//!   `humanoid_fighter_frame` keep-one precedent, so their zones are
//!   inert. 453 IS `isLikeATownNPC` (`NPC.cs:6887` — the hard-coded type
//!   gate), so its walk wraps at count − `ExtraFramesCount[453]` =
//!   26 − 9 = 17 (`NPCID.cs:4837`), the extra-3 Cyborg precedent. The
//!   pose chain's RNG/dust/emote side effects (the `ai[0] == 6` dust
//!   burst, the emote bubbles and the `16/17` partner emote loop) stay
//!   skipped (the `npc_findframe_extra3`/`extra11` precedent; audit
//!   c12210/c12211); the `Main.netMode` client arms and the
//!   `ai[0] == 11` `Next(20)` roll arrive through the resolved
//!   `FrameEnv`.

// The dead-code gate covers the slice-table variants the inline-owned
// cases keep (a05-S05-053-1).
#![allow(dead_code)]

/// The extra-wave-8 kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows).
///
/// Only 453/460/462 have a live machine in [`find_frame_extra8`]; the
/// other variants are the slice's type-table keys and their arms are a
/// documented no-op (a05-S05-053-1 — `npc.rs::find_frame` owns those
/// cases inline).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameExtra8Kind {
    /// `NPCID.GoldBunny` = 443 (`NPCID.cs:11953`) — the bunny hop
    /// group (`NPC.cs:77807`, shared with 46/47/303/337/464/540/
    /// 614/646-652).
    GoldBunny,
    /// `NPCID.GoldButterfly` = 444 (`NPCID.cs:11955`) — the butterfly
    /// flap group (`NPC.cs:73686`, shared with 356/653/661).
    GoldButterfly,
    /// `NPCID.GoldFrog` = 445 (`NPCID.cs:11957`) — the frog group
    /// (`NPC.cs:77571`, shared with 361/687).
    GoldFrog,
    /// `NPCID.GoldGrasshopper` = 446 (`NPCID.cs:11959`) — the
    /// grasshopper group (`NPC.cs:71874`, shared with 377).
    GoldGrasshopper,
    /// `NPCID.GoldMouse` = 447 (`NPCID.cs:11961`) — the mouse group
    /// (`NPC.cs:77466`, shared with 300).
    GoldMouse,
    /// `NPCID.GoldWorm` = 448 (`NPCID.cs:11963`) — the worm group
    /// (`NPC.cs:73721`, shared with 357/484/606).
    GoldWorm,
    /// `NPCID.BoneThrowingSkeleton` = 449 (`NPCID.cs:11965`) —
    /// `case 449-452` (`NPC.cs:72316-72371`), the bone-toss ladder.
    BoneThrowingSkeleton,
    /// `NPCID.BoneThrowingSkeleton2` = 450 (`NPCID.cs:11967`) — the
    /// same group (`NPC.cs:72317`).
    BoneThrowingSkeleton2,
    /// `NPCID.BoneThrowingSkeleton3` = 451 (`NPCID.cs:11969`) — the
    /// same group (`NPC.cs:72318`).
    BoneThrowingSkeleton3,
    /// `NPCID.BoneThrowingSkeleton4` = 452 (`NPCID.cs:11971`) — the
    /// same group (`NPC.cs:72319`), the ONE 20-row sheet of the four.
    BoneThrowingSkeleton4,
    /// `NPCID.SkeletonMerchant` = 453 (`NPCID.cs:11973`) — the
    /// humanoid-group TOWN member (`NPC.cs:69489`), the hard-coded
    /// `isLikeATownNPC` gate (`NPC.cs:6887`).
    SkeletonMerchant,
    /// `NPCID.CultistDragonHead` = 454 (`NPCID.cs:11975`) —
    /// `case 454` (`NPC.cs:71867-71872`), the counter/2 row.
    CultistDragonHead,
    /// `NPCID.Butcher` = 460 (`NPCID.cs:11987`) — the humanoid-group
    /// fighter (`NPC.cs:69490`, aiStyle 3 `NPC.cs:15538`).
    Butcher,
    /// `NPCID.CreatureFromTheDeep` = 461 (`NPCID.cs:11989`) —
    /// `case 461` (`NPC.cs:76267-76311`), the wet swimmer.
    CreatureFromTheDeep,
    /// `NPCID.Fritz` = 462 (`NPCID.cs:11991`) — the humanoid-group
    /// fighter (`NPC.cs:69491`, aiStyle 3 `NPC.cs:15564`), the ONE
    /// 9-row sheet with the `num111 = 9` stride + the air rows 1/2.
    Fritz,
}

impl FindFrameExtra8Kind {
    /// The vanilla `NPC.type` — the `FindFrame` switch key.
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::GoldBunny => 443,
            Self::GoldButterfly => 444,
            Self::GoldFrog => 445,
            Self::GoldGrasshopper => 446,
            Self::GoldMouse => 447,
            Self::GoldWorm => 448,
            Self::BoneThrowingSkeleton => 449,
            Self::BoneThrowingSkeleton2 => 450,
            Self::BoneThrowingSkeleton3 => 451,
            Self::BoneThrowingSkeleton4 => 452,
            Self::SkeletonMerchant => 453,
            Self::CultistDragonHead => 454,
            Self::Butcher => 460,
            Self::CreatureFromTheDeep => 461,
            Self::Fritz => 462,
        }
    }

    /// `Main.npcFrameCount[type]` (`Main.cs:2047`'s initializer,
    /// entry `type` on line `2049 + type/10`, slot `type % 10`) —
    /// cross-checked against `render/entities.rs::NPC_FRAME_COUNT`.
    pub fn frame_count(self) -> u32 {
        match self {
            // Main.cs:2093 (entries 443-448): 7, 3, 13, 2, 6, 2.
            Self::GoldBunny => 7,
            Self::GoldButterfly => 3,
            Self::GoldFrog => 13,
            Self::GoldGrasshopper => 2,
            Self::GoldMouse => 6,
            Self::GoldWorm => 2,
            // Main.cs:2093 (449): 19; :2094 (450-454): 19, 19, 20, 26, 3.
            Self::BoneThrowingSkeleton => 19,
            Self::BoneThrowingSkeleton2 => 19,
            Self::BoneThrowingSkeleton3 => 19,
            Self::BoneThrowingSkeleton4 => 20,
            Self::SkeletonMerchant => 26,
            Self::CultistDragonHead => 3,
            // Main.cs:2095 (460/461/462): 16, 21, 9.
            Self::Butcher => 16,
            Self::CreatureFromTheDeep => 21,
            Self::Fritz => 9,
        }
    }
}

/// The wiring seam: the vanilla type → this module's kind (the
/// `find_frame_kind_extra7` precedent). `None` outside the slice.
pub fn find_frame_kind_extra8(vanilla_type: i16) -> Option<FindFrameExtra8Kind> {
    Some(match vanilla_type {
        443 => FindFrameExtra8Kind::GoldBunny,
        444 => FindFrameExtra8Kind::GoldButterfly,
        445 => FindFrameExtra8Kind::GoldFrog,
        446 => FindFrameExtra8Kind::GoldGrasshopper,
        447 => FindFrameExtra8Kind::GoldMouse,
        448 => FindFrameExtra8Kind::GoldWorm,
        449 => FindFrameExtra8Kind::BoneThrowingSkeleton,
        450 => FindFrameExtra8Kind::BoneThrowingSkeleton2,
        451 => FindFrameExtra8Kind::BoneThrowingSkeleton3,
        452 => FindFrameExtra8Kind::BoneThrowingSkeleton4,
        453 => FindFrameExtra8Kind::SkeletonMerchant,
        454 => FindFrameExtra8Kind::CultistDragonHead,
        460 => FindFrameExtra8Kind::Butcher,
        461 => FindFrameExtra8Kind::CreatureFromTheDeep,
        462 => FindFrameExtra8Kind::Fritz,
        _ => return None,
    })
}

/// The `NPC` fields `FindFrame` reads/writes for these arms:
/// `frame.Y / num` (the row), `frameCounter`, `spriteDirection`,
/// `rotation`, `localAI[0]`. The wiring step copies them to/from
/// `Npc`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    /// `NPC.frame.Y / num` — the sheet row.
    pub row: u32,
    /// `NPC.frameCounter` — C#'s `double frameCounter` (`NPC.cs:6499`).
    /// Kept in f64 for the walk accumulator: `|vx| * 2` is an f32 term
    /// added into the double (`NPC.cs:70467-70468`), so e.g. `vx = 0.1f`
    /// reaches `6.0000000149… > 6` on tick 5 (f32 would sit at exactly
    /// `6.0` and step on tick 6 — audit c12214).
    pub counter: f64,
    /// `NPC.spriteDirection` (±1).
    pub sprite_dir: i32,
    /// `NPC.rotation` — no arm left here writes it (the tilt/spin arms
    /// are owned inline by `npc.rs::find_frame`); the 460 fighter
    /// delegate copies it in/out untouched (the humanoid fighter never
    /// sets it).
    pub rotation: f32,
    /// `NPC.localAI[0]` — no arm left here writes it (the worm's
    /// `-2f` pin / slope lift, `NPC.cs:73725`/`:73766`/`:73771`, rides
    /// the inline `npc.rs` case-448 arm); the field stays because
    /// `npc.rs::find_frame_wave_extra8` copies it in/out.
    pub local_ai0: f32,
}

/// The per-tick inputs the arms read: `velocity`, `direction`, `wet`,
/// the `ai` slots, the 453 `FrameEnv` (`Main.netMode` + the pre-resolved
/// `Main.rand.Next(20) == 0` hold roll) and the seam's resolved tile
/// slope. `ai_action` is not carried — none of these arms reads the
/// `num2` motion class (`NPC.cs:67560-67575`).
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub vx: f32,
    pub vy: f32,
    /// `Entity.direction` (±1). The 453/460/462 arms only gate on
    /// `direction == 1` / `== -1` — a 0 leaves `spriteDirection`
    /// alone.
    pub direction: i32,
    pub wet: bool,
    pub ai: [f32; 4],
    /// The 453 town pose chain's resolved `Main.netMode` and
    /// `Main.rand.Next(20) == 0` roll (`NPC.cs:70130`/`:69840`).
    pub env: crate::npc_findframe_extra3::FrameEnv,
    /// The resolved tile slope (`NPC.cs:73753-73772`, the d48 wave-C
    /// `npc_findframe_c.rs` precedent). No arm here reads it — the
    /// worm's slope probe rides the inline `npc.rs::find_frame` case-448
    /// arm; the field stays as the seam's input slot.
    pub slope: i32,
}

impl Default for FrameInput {
    fn default() -> Self {
        Self {
            vx: 0.0,
            vy: 0.0,
            direction: 1,
            wet: false,
            ai: [0.0; 4],
            env: crate::npc_findframe_extra3::FrameEnv::default(),
            slope: 0,
        }
    }
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the routed extra-wave-8 kinds
/// (453/460/462) — one tick. The 443-452/454/461 arms are owned inline
/// by `npc.rs::find_frame` and are a documented no-op here
/// (a05-S05-053-1).
pub fn find_frame_extra8(kind: FindFrameExtra8Kind, s: &mut FrameState, i: &FrameInput) {
    match kind {
        // a05-S05-053-1 — OWNED INLINE: 443 (`NPC.cs:77807`), 444
        // (`:73686`), 445 (`:77571`), 446 (`:71874`), 447 (`:77466`),
        // 448 (`:73721`), 449-452 (`:72316-72371`), 454 (`:71867`) and
        // 461 (`:76267`) ship as the `npc.rs::find_frame` arms (the
        // W4-c8/W4-c9 waves); only 453/460/462 are routed here. The
        // duplicate machines that used to live here are deleted — one
        // owner per case. The variants stay as the slice's type-table
        // keys (the mapper + frame-count tests).
        FindFrameExtra8Kind::GoldBunny
        | FindFrameExtra8Kind::GoldButterfly
        | FindFrameExtra8Kind::GoldFrog
        | FindFrameExtra8Kind::GoldGrasshopper
        | FindFrameExtra8Kind::GoldMouse
        | FindFrameExtra8Kind::GoldWorm
        | FindFrameExtra8Kind::BoneThrowingSkeleton
        | FindFrameExtra8Kind::BoneThrowingSkeleton2
        | FindFrameExtra8Kind::BoneThrowingSkeleton3
        | FindFrameExtra8Kind::BoneThrowingSkeleton4
        | FindFrameExtra8Kind::CultistDragonHead
        | FindFrameExtra8Kind::CreatureFromTheDeep => {}
        // `case 453` in the humanoid-group case list
        // (`NPC.cs:69489`) → the shared TOWN walk
        // (`NPC.cs:69513-70571`). The Skeleton Merchant IS
        // `isLikeATownNPC` — the hard-coded type gate
        // (`NPC.cs:6887-6894`, NOT the townNPC flag; his SetDefaults
        // row `:14439-14453` sets aiStyle 7, no townNPC), so
        // `num59` = `ExtraFramesCount[453]` = 9 (`NPCID.cs:4837`)
        // and the walk band wraps at row 26 − 9 = 17 (rows 2..16 —
        // the extra-3 Cyborg precedent). He is not a town slime
        // (`num111` = 6, `num112` = row 2), not the 140/489
        // idle-row-1 pair (idle snaps to row 0), and NOT in the
        // `:70562` air pin list (the air holds row 1). The full town
        // `ai[0]` pose chain (`NPC.cs:69541-70403`, c1180) is carried
        // through `npc_findframe_mid1::humanoid_town_pose_full`:
        // `num60` = 26 − AttackFrameCount[453] 4 = 22
        // (`NPCID.cs:4839`), AttackTime[453] = 34 (`NPCID.cs:4851`)
        // and `CanTalk` true (`isLikeATownNPC && aiStyle == 7 &&
        // velocity.Y == 0 && !IsTownPet[453]`, `NPC.cs:6664-6674`).
        // The dust/gore/emote side effects stay the frame-only skip
        // (the `npc_findframe_extra3`/`extra11` precedent); the
        // `Main.netMode` client arms and the `ai[0] == 11` `Next(20)`
        // roll ride the live `i.env`. The walk accumulator runs in f64
        // (`NPC.cs:70467-70468` adds the f32 `|vx| * 2` term into the
        // double `frameCounter`).
        FindFrameExtra8Kind::SkeletonMerchant => {
            if i.vy == 0.0 {
                // `:69528-69535` — only direction ±1 writes.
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
                        s.counter as f32,
                        kind.frame_count(),
                        4,
                        34,
                        true,
                        &i.env,
                    )
                {
                    s.row = row;
                    s.counter = counter as f64;
                } else if i.vx == 0.0 {
                    // `:70430-70434`.
                    s.row = 0;
                    s.counter = 0.0;
                } else {
                    // `:70462-70499` — num111 = 6, num112 = row 2.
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
                    if s.row >= kind.frame_count() - 9 {
                        s.row = 2;
                    }
                }
            } else {
                // `:70557-70561` — the group's air row 1 (453 is not
                // in the `:70562` pin list).
                s.counter = 0.0;
                s.row = 1;
            }
        }
        // `case 460` in the humanoid-group case list
        // (`NPC.cs:69490`) → the shared fighter walk
        // (`NPC.cs:69513-70571`) via the wave-B keep-one helper (the
        // extra-7 costume-skeleton delegate precedent). The Butcher
        // is NOT `isLikeATownNPC` (his SetDefaults row
        // `:15534-15546` sets aiStyle 3, no townNPC), so `num59` = 0
        // and the walk wraps at the FULL 16 rows; not a town slime
        // (`num111` = 6, `num112` = row 2), not the 140/489
        // idle-row-1 pair, NOT in the `:70562` air pin list (the air
        // holds row 1). The town pose zones are the documented skip.
        FindFrameExtra8Kind::Butcher => {
            // The same humanoid fighter body as `humanoid_fighter_frame`
            // (air_row0 = false, idle_row1 = false), kept inline so the
            // accumulator runs in f64 (`NPC.cs:70467-70468` adds the f32
            // `|vx| * 2` term into the double `frameCounter`; audit
            // c12214).
            if i.vy == 0.0 {
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                if i.vx == 0.0 {
                    // `:70425-70429`.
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
                    if s.row >= kind.frame_count() {
                        s.row = 2;
                    }
                }
            } else {
                // `:70557-70561` — the group's air row 1.
                s.counter = 0.0;
                s.row = 1;
            }
        }
        // `case 462` in the humanoid-group case list
        // (`NPC.cs:69491`) → the shared fighter walk with Fritz's
        // THREE per-type overrides: the walk stride `num111` = 9
        // (`:70470-70473` — the > 9 step, not the group's > 6), the
        // air branch pins row 1 rising / row 2 falling
        // (`:70503-70514` — BEFORE the group's air tail, an early
        // break), and the sheet is 9 rows (`Main.cs:2095`). NOT
        // `isLikeATownNPC` (aiStyle 3, `:15560-15572`), not a town
        // slime, not the 140/489 pair; the `:70562` pin list is
        // unreachable (the 462 air branch breaks first). The walk
        // accumulator is the group's `|vx| * 2 + 1` (`:70467-70468`),
        // the lift-to-2 and the full-count wrap-to-2 stand.
        FindFrameExtra8Kind::Fritz => {
            if i.vy == 0.0 {
                // `:69528-69535`.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                if i.vx == 0.0 {
                    // `:70430-70434`.
                    s.row = 0;
                    s.counter = 0.0;
                } else {
                    // `:70462-70499` — num111 = 9 (the 462 override),
                    // num112 = row 2; f64 accumulator as in the 453 arm.
                    if s.row < 2 {
                        s.row = 2;
                    }
                    s.counter += (i.vx.abs() * 2.0) as f64;
                    s.counter += 1.0;
                    if s.counter > 9.0 {
                        s.row += 1;
                        s.counter = 0.0;
                    }
                    if s.row >= kind.frame_count() {
                        s.row = 2;
                    }
                }
            } else {
                // `:70503-70514` — the 462 air branch: rise row 1 /
                // fall row 2, the counter zeroed, the group tail
                // never runs.
                s.counter = 0.0;
                s.row = if i.vy < 0.0 { 1 } else { 2 };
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

    fn rows_over(kind: FindFrameExtra8Kind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_extra8(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The frame-count table agrees with the port's verbatim
    /// `NPC_FRAME_COUNT` (`Main.cs:2047` initializer cross-check).
    #[test]
    fn f27s8_frame_counts_match_the_port_table() {
        let table = crate::render::entities::NPC_FRAME_COUNT;
        for k in [
            FindFrameExtra8Kind::GoldBunny,
            FindFrameExtra8Kind::GoldButterfly,
            FindFrameExtra8Kind::GoldFrog,
            FindFrameExtra8Kind::GoldGrasshopper,
            FindFrameExtra8Kind::GoldMouse,
            FindFrameExtra8Kind::GoldWorm,
            FindFrameExtra8Kind::BoneThrowingSkeleton,
            FindFrameExtra8Kind::BoneThrowingSkeleton2,
            FindFrameExtra8Kind::BoneThrowingSkeleton3,
            FindFrameExtra8Kind::BoneThrowingSkeleton4,
            FindFrameExtra8Kind::SkeletonMerchant,
            FindFrameExtra8Kind::CultistDragonHead,
            FindFrameExtra8Kind::Butcher,
            FindFrameExtra8Kind::CreatureFromTheDeep,
            FindFrameExtra8Kind::Fritz,
        ] {
            assert_eq!(
                k.frame_count(),
                table[k.vanilla_type() as usize],
                "type {}",
                k.vanilla_type()
            );
        }
    }

    /// 453 SkeletonMerchant: the town walk wraps at 26 − 9 = 17
    /// (rows 2..16), the idle snaps row 0, the air holds row 1
    /// (`NPC.cs:70462-70499` + `NPCID.cs:4837`'s
    /// ExtraFramesCount[453] = 9; the extra-3 Cyborg precedent).
    #[test]
    fn f27s8_merchant_town_band_wraps_at_seventeen() {
        let rows = rows_over(FindFrameExtra8Kind::SkeletonMerchant, input(0.0, 0.0), 3);
        assert_eq!(rows, vec![0, 0, 0]);
        // vx 1: +3 a tick, the > 6 step every 3rd tick.
        let rows = rows_over(FindFrameExtra8Kind::SkeletonMerchant, input(1.0, 0.0), 6);
        assert_eq!(rows, vec![2, 2, 3, 3, 3, 4]);
        // vx 3: +7 a tick — the walk reaches row 16 then wraps to 2
        // (row 17 >= 26 - 9).
        let rows = rows_over(FindFrameExtra8Kind::SkeletonMerchant, input(3.0, 0.0), 16);
        assert_eq!(rows[12], 15);
        assert_eq!(rows[13], 16, "the last town row");
        assert_eq!(rows[14], 2, "row 17 wraps to 2");
        let mut s = FrameState { row: 5, counter: 4.0, ..Default::default() };
        find_frame_extra8(FindFrameExtra8Kind::SkeletonMerchant, &mut s, &input(1.0, -2.0));
        assert_eq!((s.row, s.counter), (1, 0.0), "the air holds row 1");
    }

    /// S12 c1180 — the Skeleton Merchant (453) town pose chain
    /// (`NPC.cs:69541-70403`, `num60` = 26 − AttackFrameCount[453] 4 =
    /// 22, AttackTime[453] = 34): the previously skipped sit/talk/attack
    /// states now write their C# rows and counters (host arms).
    #[test]
    fn f27s8_merchant_town_pose_chain_covers_the_ai0_states() {
        let pose = |ai0: f32, ai1: f32, ai2: f32| FrameInput {
            ai: [ai0, ai1, ai2, 0.0],
            ..input(0.0, 0.0)
        };
        let tick = |s: &mut FrameState, i: FrameInput| {
            find_frame_extra8(FindFrameExtra8Kind::SkeletonMerchant, s, &i);
        };

        // ai[0] == 2 (`:69797-69815`): the 40-tick bow toggle.
        let mut s = FrameState { row: 0, counter: 39.0, ..Default::default() };
        tick(&mut s, pose(2.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (21, 0.0), "40 ticks -> num60 - 1");

        // ai[0] == 3 (`:70095-70194`): talker [10,16) -> num60 - 5.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(3.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (17, 10.0));

        // ai[0] == 5 (`:69858-69866`): seat row num60 - 3 = 19.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(5.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (19, 0.0));

        // ai[0] == 6 (`:69867-69899`): wave table at counter 16.
        let mut s = FrameState { row: 17, counter: 15.0, ..Default::default() };
        tick(&mut s, pose(6.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (18, 16.0), "counter 16 -> num60 - 4");

        // ai[0] == 7 (`:69900-69940`): blink at the 16/17 ticks.
        let mut s = FrameState { row: 0, counter: 15.0, ..Default::default() };
        tick(&mut s, pose(7.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 16.0), "emote tick stays 0");
        tick(&mut s, pose(7.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (20, 17.0), "17 % 16 < 8 -> num60 - 2");

        // ai[0] == 9 (`:69941-69962`): [10,16) -> num60 - 5.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(9.0, 20.0, 0.0));
        assert_eq!((s.row, s.counter), (17, 10.0));

        // ai[0] == 10 / 13 (`:69997-70017`): [10,16) -> num60.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(10.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (22, 10.0));
        let mut s = FrameState { row: 0, counter: 15.0, ..Default::default() };
        tick(&mut s, pose(13.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (23, 16.0), "[16,22) -> num60 + 1");

        // ai[0] == 12 (`:70048-70060`): num60 + GetShootingFrame(ai[2]).
        let mut s = FrameState::default();
        tick(&mut s, pose(12.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (18, 1.0), "ai[2] 0 -> num60 - 4");
        let mut s = FrameState::default();
        tick(&mut s, pose(12.0, 0.0, 0.4));
        assert_eq!(s.row, 25, "ai[2] 0.4 -> num60 + 3");

        // ai[0] == 15 (`:70018-70043`): AttackTime[453] = 34.
        let mut s = FrameState::default();
        tick(&mut s, pose(15.0, 34.0, 0.0));
        assert_eq!((s.row, s.counter), (22, 1.0), "34/34 > 0.65 -> num60");
        let mut s = FrameState::default();
        tick(&mut s, pose(15.0, 17.0, 0.0));
        assert_eq!(s.row, 24, "17/34 = 0.5 -> num60 + 2");

        // ai[0] == 18 (`:69963-69996`): the count - 2 override (24).
        let mut s = FrameState::default();
        tick(&mut s, pose(18.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (24, 1.0));

        // ai[0] == 24 (`:70061-70089`): >= 240 snaps to row 0.
        let mut s = FrameState { row: 0, counter: 239.0, ..Default::default() };
        tick(&mut s, pose(24.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 240.0));

        // ai[0] == 25 (`:70044-70047`): row 1, counter untouched.
        let mut s = FrameState { row: 5, counter: 7.0, ..Default::default() };
        tick(&mut s, pose(25.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (1, 7.0));

        // ai[0] == 1001 (`:70090-70094`): bow frame, counter zeroed.
        let mut s = FrameState { row: 5, counter: 7.0, ..Default::default() };
        tick(&mut s, pose(1001.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (21, 0.0));

        // CanTalk 16/17 (`:70195-70398`): nod [10,16) -> num60 - 5.
        let mut s = FrameState { row: 0, counter: 9.0, ..Default::default() };
        tick(&mut s, pose(16.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (17, 10.0));
        // ai[0] == 23 (`:69541-69557`): ai[1] == 0 pins num60 - 5.
        let mut s = FrameState::default();
        tick(&mut s, pose(23.0, 0.0, 0.0));
        assert_eq!((s.row, s.counter), (17, 1.0));
    }

    /// 460 Butcher: the wave-B fighter delegate — the |vx|*2+1
    /// stride, the FULL-16 wrap, the idle row 0, the air row 1
    /// (`NPC.cs:70462-70499`/`:70557-70561`).
    #[test]
    fn f27s8_butcher_walks_the_fighter_bands() {
        let rows = rows_over(FindFrameExtra8Kind::Butcher, input(1.0, 0.0), 6);
        assert_eq!(rows, vec![2, 2, 3, 3, 3, 4]);
        // vx 3: +7 a tick — the walk reaches row 15 then wraps to 2.
        let rows = rows_over(FindFrameExtra8Kind::Butcher, input(3.0, 0.0), 15);
        assert_eq!(rows[11], 14);
        assert_eq!(rows[12], 15);
        assert_eq!(rows[13], 2, "the full-count wrap");
        let mut s = FrameState { row: 5, counter: 4.0, ..Default::default() };
        find_frame_extra8(FindFrameExtra8Kind::Butcher, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
        find_frame_extra8(FindFrameExtra8Kind::Butcher, &mut s, &input(1.0, -2.0));
        assert_eq!((s.row, s.counter), (1, 0.0), "not in the pin list");
    }

    /// 462 Fritz: the num111 = 9 stride (the > 9 step), the FULL-9
    /// wrap, the air rows 1 rising / 2 falling (the early-break
    /// branch, `NPC.cs:70470-70473`/`:70503-70514`).
    #[test]
    fn f27s8_fritz_strides_at_nine_and_pins_the_air_pair() {
        // vx 1: +3 a tick — the > 9 step every 4th tick.
        let rows = rows_over(FindFrameExtra8Kind::Fritz, input(1.0, 0.0), 12);
        assert_eq!(rows, vec![2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5]);
        // vx 3: +7 a tick — the walk reaches row 8 then wraps to 2.
        let rows = rows_over(FindFrameExtra8Kind::Fritz, input(3.0, 0.0), 15);
        assert_eq!(rows[10], 7);
        assert_eq!(rows[11], 8);
        assert_eq!(rows[12], 8);
        assert_eq!(rows[13], 2, "the full-9 wrap");
        // The air pair: rise row 1 / fall row 2 (NOT the group's
        // row-1-both tail).
        let mut s = FrameState { row: 5, counter: 4.0, ..Default::default() };
        find_frame_extra8(FindFrameExtra8Kind::Fritz, &mut s, &input(1.0, -2.0));
        assert_eq!((s.row, s.counter), (1, 0.0));
        find_frame_extra8(FindFrameExtra8Kind::Fritz, &mut s, &input(1.0, 2.0));
        assert_eq!((s.row, s.counter), (2, 0.0));
        // The idle snap.
        find_frame_extra8(FindFrameExtra8Kind::Fritz, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
    }

    /// The 15-kind strip sweep: a 5x3x3 vx/vy/direction input grid
    /// (plus the wet/ai/slope variants the 453/460/462 arms read),
    /// 40 ticks each — every row stays inside its sheet (the extra-7
    /// precedent). The 12 inline-owned kinds (a05-S05-053-1) are a
    /// no-op here, so their rows stay 0; the sweep keeps them so a
    /// re-added arm cannot write an out-of-sheet row.
    #[test]
    fn f27s8_fifteen_kind_strip_sweep_stays_inside_the_sheets() {
        let kinds = [
            FindFrameExtra8Kind::GoldBunny,
            FindFrameExtra8Kind::GoldButterfly,
            FindFrameExtra8Kind::GoldFrog,
            FindFrameExtra8Kind::GoldGrasshopper,
            FindFrameExtra8Kind::GoldMouse,
            FindFrameExtra8Kind::GoldWorm,
            FindFrameExtra8Kind::BoneThrowingSkeleton,
            FindFrameExtra8Kind::BoneThrowingSkeleton2,
            FindFrameExtra8Kind::BoneThrowingSkeleton3,
            FindFrameExtra8Kind::BoneThrowingSkeleton4,
            FindFrameExtra8Kind::SkeletonMerchant,
            FindFrameExtra8Kind::CultistDragonHead,
            FindFrameExtra8Kind::Butcher,
            FindFrameExtra8Kind::CreatureFromTheDeep,
            FindFrameExtra8Kind::Fritz,
        ];
        for k in kinds {
            let count = k.frame_count();
            for vx in [-4.0f32, -1.0, 0.0, 1.0, 4.0] {
                for vy in [-3.0f32, 0.0, 3.0] {
                    for direction in [-1i32, 0, 1] {
                        for &(wet, ai1, ai2, slope) in &[
                            (false, 0.0, 0.0, 0),
                            (true, 45.0, 1.0, 1),
                            (false, 30.0, 2.0, 2),
                        ] {
                            let i = FrameInput {
                                vx,
                                vy,
                                direction,
                                wet,
                                ai: [0.0, ai1, ai2, 0.0],
                                env: Default::default(),
                                slope,
                            };
                            let mut s = FrameState::default();
                            for tick in 0..40 {
                                find_frame_extra8(k, &mut s, &i);
                                // A no-op arm (the inline-owned kinds,
                                // a05-S05-053-1) leaves the row as-is;
                                // every live arm must stay inside its
                                // sheet.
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

    /// The seam maps exactly the slice's vanilla types and nothing
    /// else.
    #[test]
    fn f27s8_seam_covers_exactly_the_slice() {
        for t in 0..697i16 {
            let k = find_frame_kind_extra8(t);
            let claimed = [
                443, 444, 445, 446, 447, 448, 449, 450, 451, 452, 453, 454, 460, 461, 462,
            ];
            assert_eq!(k.is_some(), claimed.contains(&t), "type {t}");
            if let Some(k) = k {
                assert_eq!(k.vanilla_type(), t);
            }
        }
    }

    /// Audit c12214 — the walk accumulator is the C# double: the f32
    /// `|vx| * 2` term added into f64 crosses the strict gate on tick 5
    /// for 453/460 (`0.1f`) and 462 (`0.4f`), where an f32 accumulator
    /// sits exactly on the gate and steps a tick late.
    #[test]
    fn f27s8_walk_counter_is_double_like_the_csharp() {
        assert_eq!(rows_over(FindFrameExtra8Kind::SkeletonMerchant, input(0.1, 0.0), 5)[4], 3);
        assert_eq!(rows_over(FindFrameExtra8Kind::Butcher, input(0.1, 0.0), 5)[4], 3);
        assert_eq!(rows_over(FindFrameExtra8Kind::Fritz, input(0.4, 0.0), 5)[4], 3);
    }

    /// Audit c12212/c12213 — the 453 `FrameEnv`: the `ai[0] == 11` hold
    /// reset (`NPC.cs:69840`) only fires with `env.rand_next20_zero`, and
    /// the `Main.netMode == 1` talk ladder differs from the host at the
    /// exact counters (`NPC.cs:70130`: 216 -> talk row 0 on a client, the
    /// `% 12` strip otherwise).
    #[test]
    fn f27s8_merchant_reads_the_frame_env() {
        let pose = |ai0: f32, counter: f32, net_mode: i32, roll: bool| {
            (
                FrameInput {
                    ai: [ai0, 0.0, 0.0, 0.0],
                    env: crate::npc_findframe_extra3::FrameEnv {
                        net_mode,
                        rand_next20_zero: roll,
                    },
                    ..input(0.0, 0.0)
                },
                FrameState { row: 21, counter: counter as f64, ..Default::default() },
            )
        };
        // ai[0] == 11 hold: counter 99 -> 100, roll true resets the row.
        let (i, mut s) = pose(11.0, 99.0, 0, true);
        find_frame_extra8(FindFrameExtra8Kind::SkeletonMerchant, &mut s, &i);
        assert_eq!((s.row, s.counter), (0, 0.0));
        let (i, mut s) = pose(11.0, 99.0, 0, false);
        find_frame_extra8(FindFrameExtra8Kind::SkeletonMerchant, &mut s, &i);
        assert_eq!((s.row, s.counter), (21, 100.0));
        // Talk at frameCounter == 216: host -> 70 (row 0), client -> the
        // `< 286` %12 strip (216 % 12 = 0 -> num60 - 2 = 20).
        let (i, mut s) = pose(3.0, 215.0, 0, false);
        find_frame_extra8(FindFrameExtra8Kind::SkeletonMerchant, &mut s, &i);
        assert_eq!((s.row, s.counter), (0, 216.0));
        let (i, mut s) = pose(3.0, 215.0, 1, false);
        find_frame_extra8(FindFrameExtra8Kind::SkeletonMerchant, &mut s, &i);
        assert_eq!((s.row, s.counter), (20, 216.0));
    }
}
