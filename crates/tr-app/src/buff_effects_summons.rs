//! S1-E-7 wave D (W4-c18) — the THIRD missing block of `Player.UpdateBuffs`
//! (`Player.cs:10537-11051`): Ice Barrier (62) + the 29 summon keep-alive arms
//! (49 … 161). Claim + census: `docs/research/28d-wave-d-claim.md`.
//!
//! Disjoint-wave design (c16 owns `:9914-10048`, c17 `:10318-10461`; the live
//! `player.rs::SUMMON_BUFF_ARMS` path stays authoritative until the waves
//! merge): this module is a PURE effect table — `apply_summon_effect_arm`
//! matches one `buffType[j]` id and folds its writes into a `SummonEffects`
//! accumulator, exactly like the C# arm writes into the `Player` fields. The
//! pool side effects (216's respawn, 335/263's status updaters) are recorded
//! as REQUESTS, never executed here — the wiring step maps them onto
//! `ProjectilePool` exactly as `run_baby_bird_arm` (`player.rs:10002`) does.
//!
//! Caller census (a08-besum01-1): [`run_summon_buff_chain`] and
//! [`apply_summon_effect_arm`] have NO production caller — the live arm table
//! is `player.rs::SUMMON_BUFF_ARMS` (`:5430`, matched at `:9946` in
//! `update_summon_buff_arms` at `:9913`), and this module duplicates that
//! block (`Player.cs:10537-11051`). What IS live from here: the two companion
//! decision cores (`abigail_status_decision`, `storm_tiger_status_decision`)
//! called by `player.rs:10074-10075` / `:10095-10096`
//! (`update_abigail_status` / `update_storm_tiger_status`), and
//! `STORM_TIGER_IDS` (`:10125`). The 335/263 updaters now run on BOTH the keep
//! and `DelBuff` paths in `player.rs:9969-9973`, as `Player.cs:10947-10950`/
//! `:10967-10970` do, so the table's own unconditional record (`:266-272`) no
//! longer diverges (the keep-alive chain here is a test-only parity mirror of
//! the live `player.rs::update_summon_buff_arms`, kept in lockstep).
//! Deleting this module or routing the live pass through it needs
//! `player.rs`/`main.rs` changes, outside this file's scope.
//!
//! RNG census (`Player.cs:10537-11051`): ZERO direct draws. The indirect draws
//! ride the deferred spawn seams (216's `NewProjectile` init at `:10787`; the
//! Abigail/StormTiger status updaters' Kill/spawn pairs, live at
//! `player.rs:10073`/`:10094`). No stream moves.

use crate::buffs::{BuffSlots, MAX_BUFFS};

/// The per-tick context the arms read besides `buffType`/`buffTime`.
/// `whoAmI == Main.myPlayer` collapses to true in the single-player port,
/// matching every other ported `UpdateBuffs` arm.
pub struct SummonEffectContext<'a> {
    /// `ownedProjectileCounts` (`Player.cs:12184-12215` recount) — every
    /// keep-alive gate reads it (`:10565` etc.).
    pub owned_projectile_counts: &'a [i32],
    /// `statLife` (`:10539`) — Ice Barrier's half-life gate.
    pub stat_life: i32,
    /// `statLifeMax2` (`:10539`) — the POST-buff cap the C# reads.
    pub stat_life_max2: i32,
    /// `numMinions` (`:10781`) — the baby-bird respawn's cap gate. The live
    /// driver reads the chain-accumulated value (the 110/150 raises run
    /// slot-ordered BEFORE the arms, `:10173-10180`).
    pub num_minions: i32,
    /// `maxMinions` (`:10781`) — same slot-order note as `num_minions`.
    pub max_minions: i32,
    /// `FindItem(4281)` (`:10783`, `Player.cs:56699-56709`) — the first
    /// inventory slot holding the Baby Bird Staff with a stack; `None` when
    /// absent. Supplied by the caller so this table stays inventory-free.
    pub baby_bird_staff: Option<BabyBirdStaff>,
}

/// The `FindItem(4281)` hit's spawn inputs (`:10786-10788`): the staff row's
/// `shoot`/`damage`/`knockBack`. The port's data-row spawn seam writes
/// `originalDamage = item.damage` for minion rows (the live arm's note).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BabyBirdStaff {
    pub shoot: i32,
    pub damage: i32,
    pub knock_back: f32,
}

/// The `Player` minion-flag fields the block's arms set. One variant per C#
/// field name; the wiring step maps each onto the live `Player` field (the
/// `flag_*` accessors of `player.rs::SUMMON_BUFF_ARMS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinionFlag {
    Pygmy,                     // 49, `Player.cs:10567`
    Raven,                     // 83, `:10584`
    Slime,                     // 64, `:10600`
    HornetMinion,              // 125, `:10616`
    ImpMinion,                 // 126, `:10632`
    SpiderMinion,              // 133, `:10648`
    TwinsMinion,               // 134, `:10664`
    PirateMinion,              // 135, `:10680`
    VampireFrog,               // 214, `:10696`
    SharknadoMinion,           // 139, `:10712`
    UfoMinion,                 // 140, `:10728` (`UFOMinion`)
    StardustMinion,            // 182, `:10744`
    BatsOfLight,               // 213, `:10760`
    BabyBird,                  // 216, `:10777`/`:10789`
    DeadCellsMushroomBoiMinion, // 355, `:10808`
    PalworldCattivaMinion,     // 385, `:10824`
    ClayPotMinion,             // 393, `:10840`
    ForbiddenMinion,           // 394, `:10856`
    PalworldFoxsparksMinion,   // 386, `:10872`
    PalworldTrustyCattivaMinion, // 389, `:10888`
    PalworldTrustyFoxsparksMinion, // 390, `:10904`
    FlinxMinion,               // 325, `:10920`
    AbigailMinion,             // 335, `:10936`
    StormTiger,                // 263, `:10956`
    Smolstar,                  // 271, `:10976`
    EmpressBlade,              // 322, `:10992`
    StardustGuardian,          // 187, `:11008`
    StardustDragon,            // 188, `:11024`
    DeadlySphereMinion,        // 161, `:11040`
}

/// One tick's accumulated writes of the block. Flags are OR-ed per slot like
/// the C# chain; the timer refresh / DelBuff ride the arm's RETURN value (the
/// slot writes belong to the driver, [`run_summon_buff_chain`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SummonEffects {
    /// The minion flags the kept arms set this tick (in slot order).
    pub flags: u32, // one bit per `MinionFlag` discriminant
    /// `iceBarrier = true` (62, `:10542`) — only below half life.
    pub ice_barrier: bool,
    /// `Lighting.AddLight(Center/16, 0.1, 0.2, 0.45)` (62, `:10541`) — the
    /// RGB request; tile coords come from the caller (the wave-B pattern).
    pub ice_barrier_light: Option<[f32; 3]>,
    /// 216's respawn request (`Player.cs:10787`): spawn the staff's shoot at
    /// the player's Top with zero velocity, the staff's damage/knockBack.
    /// The wiring maps it onto `spawn_with_data_ai_owned` (the live arm); on
    /// a failed spawn the slot is DelBuff'd instead (the C# `flag2` guard,
    /// `:10792-10797`) — see [`SummonArmOutcome::BabyBirdRespawn`]. The
    /// `BabyBird` flag arms only on the successful spawn (`:10789`).
    pub baby_bird_respawn: Option<BabyBirdStaff>,
    /// 335's `UpdateAbigailStatus` request (`:10947-10950`) — UNCONDITIONAL
    /// after the arm (the C# runs it even when the buff was DelBuff'd: that
    /// is the orphan-963 cleanup path, `:12353-12363`). The live port also
    /// runs it on both paths (`player.rs:9969-9973`), so this request no
    /// longer records a deviation.
    pub abigail_status: bool,
    /// 263's `UpdateStormTigerStatus` request (`:10967-10970`) — same
    /// unconditional shape (`:12394-12403` kills the wrong-rank tigers).
    pub storm_tiger_status: bool,
    /// 62's frame advance (`:10544-10553`): one step per kept slot per tick.
    /// The wiring folds it through [`advance_ice_barrier_frame`].
    pub ice_barrier_frame_steps: u32,
}

impl SummonEffects {
    fn set_flag(&mut self, f: MinionFlag) {
        self.flags |= 1u32 << (f as u32);
    }
    /// Whether the tick's chain set `f` (the wiring's per-flag copy-out).
    pub fn has_flag(&self, f: MinionFlag) -> bool {
        self.flags & (1u32 << (f as u32)) != 0
    }
}

/// The keep-alive rows in the C# chain's verbatim order
/// (`Player.cs:10561-11051`): (buff id, watched projectile kinds, flag).
/// 216/335/263 carry extra halves the dispatcher special-cases.
pub const SUMMON_ARMS: &[(i32, &[i32], MinionFlag)] = &[
    (49, &[191, 192, 193, 194], MinionFlag::Pygmy), // :10561
    (83, &[317], MinionFlag::Raven),                // :10580
    (64, &[266], MinionFlag::Slime),                // :10596
    (125, &[373], MinionFlag::HornetMinion),        // :10612
    (126, &[375], MinionFlag::ImpMinion),           // :10628
    (133, &[390, 391, 392], MinionFlag::SpiderMinion), // :10644
    (134, &[387, 388], MinionFlag::TwinsMinion),    // :10660
    (135, &[393, 394, 395], MinionFlag::PirateMinion), // :10676
    (214, &[758], MinionFlag::VampireFrog),         // :10692
    (139, &[407], MinionFlag::SharknadoMinion),     // :10708
    (140, &[423], MinionFlag::UfoMinion),           // :10724
    (182, &[613], MinionFlag::StardustMinion),      // :10740
    (213, &[755], MinionFlag::BatsOfLight),         // :10756
    (216, &[759], MinionFlag::BabyBird),            // :10772 (+respawn)
    (355, &[1022], MinionFlag::DeadCellsMushroomBoiMinion), // :10804
    (385, &[1093], MinionFlag::PalworldCattivaMinion), // :10820
    (393, &[1118], MinionFlag::ClayPotMinion),      // :10836
    (394, &[1119], MinionFlag::ForbiddenMinion),    // :10852
    (386, &[1094], MinionFlag::PalworldFoxsparksMinion), // :10868
    (389, &[1112], MinionFlag::PalworldTrustyCattivaMinion), // :10884
    (390, &[1113], MinionFlag::PalworldTrustyFoxsparksMinion), // :10900
    (325, &[951], MinionFlag::FlinxMinion),         // :10916
    (335, &[970], MinionFlag::AbigailMinion),       // :10932 (+status)
    (263, &[831], MinionFlag::StormTiger),          // :10952 (+status)
    (271, &[864], MinionFlag::Smolstar),            // :10972
    (322, &[946], MinionFlag::EmpressBlade),        // :10988
    (187, &[623], MinionFlag::StardustGuardian),    // :11004
    (188, &[625], MinionFlag::StardustDragon),      // :11020
    (161, &[533], MinionFlag::DeadlySphereMinion),  // :11036
];

/// The keep-alive refresh every kept summon arm writes (`buffTime[j] =
/// 18000`, `:10577` etc.).
pub const SUMMON_REFRESH: i32 = 18000;

/// One arm's outcome — the slot write the C# arm performs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummonArmOutcome {
    /// The id is not this block's — the chain leaves the slot alone.
    NotHandled,
    /// Keep the slot: flag set, `buffTime[j] = 18000` (62 keeps its timer).
    Kept,
    /// `DelBuff(j); j--` — the driver deletes and rescans the index.
    Deleted,
    /// 216's respawn path (`Player.cs:10772-10803`): the spawn REQUEST is
    /// recorded (`baby_bird_respawn`); on a successful spawn the slot is kept
    /// + refreshed and `BabyBird` is set (`:10789`), on a failed spawn (pool
    /// full / no row) it is DelBuff'd (the C# `flag2` guard, `:10792-10797`).
    /// The pure driver models the success path; the wiring maps the failure
    /// onto a delete (the live arm's pool-full stand-in,
    /// `player.rs:10002-10066`).
    BabyBirdRespawn,
}

/// One arm of the block (`Player.cs:10537-11051`). Returns the slot outcome;
/// the flag/timer writes ride the accumulator + the driver. The keep-alive
/// gate reads the ACCUMULATED flag as well as the counts — the C# reads the
/// `this.X` field (`if (!this.pygmy)` at `:10570`), which `ResetEffects`
/// (`:18721-18748`) clears every tick, so an earlier slot's keep set earlier
/// in the SAME tick's slot loop keeps a later count-0 slot of the same buff.
pub fn apply_summon_effect_arm(
    e: &mut SummonEffects,
    buff_type: i32,
    ctx: &SummonEffectContext,
) -> SummonArmOutcome {
    if buff_type == 62 {
        // `:10537-10560` — Ice Barrier: below-or-at half of statLifeMax2.
        if (ctx.stat_life as f32) <= (ctx.stat_life_max2 as f32) * 0.5 {
            e.ice_barrier_light = Some([0.1, 0.2, 0.45]); // `:10541`
            e.ice_barrier = true; // `:10542`
            // F4-1 keep-one: the `endurance += 0.25f` half (`:10543`) is
            // owned by `buff_frame_wiring`'s `ice_barrier_arm`; this dead
            // chain must not carry a second copy.
            e.ice_barrier_frame_steps += 1; // `:10544-10553`
            return SummonArmOutcome::Kept; // NO timer refresh in this arm
        }
        return SummonArmOutcome::Deleted; // `:10557-10558`
    }
    let Some(&(_, kinds, flag)) = SUMMON_ARMS.iter().find(|&&(b, _, _)| b == buff_type)
    else {
        return SummonArmOutcome::NotHandled;
    };
    let counted = kinds
        .iter()
        .any(|&k| ctx.owned_projectile_counts[k as usize] > 0);
    if counted {
        e.set_flag(flag);
    }
    if buff_type == 216 {
        // `Player.cs:10772-10803` — the respawn arm. SP: the myPlayer gate
        // is true. A counted 759 already armed the flag above (`:10775-10778`).
        if counted {
            return SummonArmOutcome::Kept; // `:10799-10802` (flag2)
        }
        if ctx.num_minions < ctx.max_minions {
            if let Some(staff) = ctx.baby_bird_staff {
                // `:10783-10789` — the spawn request; C# sets `babyBird = true`
                // only after NewProjectile succeeds, so the flag arms in the
                // driver's `BabyBirdRespawn` success path.
                e.baby_bird_respawn = Some(staff);
                return SummonArmOutcome::BabyBirdRespawn;
            }
        }
        // `:10792-10797` — `if (!babyBird) { DelBuff(j); j--; flag2 = false; }`:
        // the delete is gated on the per-tick `babyBird` flag (cleared each
        // tick by `ResetEffects`, `:18732`), so an earlier 216 slot's
        // keep/spawn in the same tick's chain keeps this count-0 slot and
        // refreshes it (`:10799-10802`).
        if e.has_flag(MinionFlag::BabyBird) {
            return SummonArmOutcome::Kept;
        }
        return SummonArmOutcome::Deleted;
    }
    let outcome = if e.has_flag(flag) {
        SummonArmOutcome::Kept
    } else {
        SummonArmOutcome::Deleted
    };
    // `:10947-10950` / `:10967-10970` — the status updaters run AFTER the
    // keep/delete decision, unconditionally (the orphan-cleanup path).
    match buff_type {
        335 => e.abigail_status = true,
        263 => e.storm_tiger_status = true,
        _ => {}
    }
    outcome
}

/// The slot-ordered driver over the buff bar — the C# `for j` loop with the
/// `DelBuff(j); j--` rescan (`Player.cs:10557-10558` etc.): after a delete
/// the compaction shifts the later buffs left, so index `j` is re-examined.
/// The timer tick already ran (`buffs.rs::update_buffs_tick`): it marks a slot
/// already at `buff_time <= 0` at loop entry as `-1` and decrements the rest,
/// so the C# pre-decrement skip `Player.cs:9942-9945`
/// (`buffType[j] <= 0 || buffTime[j] <= 0`) becomes the post-tick gate
/// `buff_time[j] < 0` — a slot decremented `1 -> 0` THIS tick is the expiry
/// tick and its arm still runs (the live twins use the same `< 0` gate:
/// `buff_frame_wiring.rs:290` / `player.rs:9929`). 62 keeps its own timer;
/// every kept summon slot refreshes to 18000 (`Player.cs:10577` etc.).
pub fn run_summon_buff_chain(
    slots: &mut BuffSlots,
    e: &mut SummonEffects,
    ctx: &SummonEffectContext,
) {
    let mut j = 0usize;
    while j < MAX_BUFFS {
        let buff = slots.buff_type[j];
        // `Player.cs:9942-9945` (`buffType[j] <= 0 || buffTime[j] <= 0`)
        // evaluated BEFORE the `:9948` decrement: `update_buffs_tick` marks a
        // slot already dead at loop entry `-1`, so post-tick `< 0` skips only
        // those; `buff_time == 0` is the `1 -> 0` expiry tick whose arm runs.
        if buff <= 0 || slots.buff_time[j] < 0 {
            j += 1;
            continue;
        }
        match apply_summon_effect_arm(e, buff, ctx) {
            SummonArmOutcome::NotHandled => j += 1,
            SummonArmOutcome::Kept => {
                if buff != 62 {
                    slots.buff_time[j] = SUMMON_REFRESH;
                }
                j += 1;
            }
            SummonArmOutcome::BabyBirdRespawn => {
                // The success path (see the variant's note): the flag arms
                // only after the spawn succeeds (`Player.cs:10789`), then
                // the slot refreshes (`:10799-10802`).
                e.set_flag(MinionFlag::BabyBird);
                slots.buff_time[j] = SUMMON_REFRESH;
                j += 1;
            }
            SummonArmOutcome::Deleted => {
                slots.del_buff(j); // rescan index j
            }
        }
    }
}

/// `iceBarrierFrameCounter`/`iceBarrierFrame` advance (`Player.cs:10544-
/// 10553`): every 3rd kept tick steps the 12-frame cycle. One call per kept
/// slot per tick, in chain order (the wiring folds `ice_barrier_frame_steps`).
pub fn advance_ice_barrier_frame(counter: &mut i32, frame: &mut i32) {
    *counter += 1;
    if *counter > 2 {
        *counter = 0;
        *frame += 1;
        if *frame >= 12 {
            *frame = 0;
        }
    }
}

/// `GetDesiredStormTigerMinionRank` (`Player.cs:12413-12430`): the 831 gem
/// count's tier — `>0` → 1, `>3` → 2, `>6` → 3 (the sequential ifs, last
/// wins). Deterministic; no draws.
pub fn desired_storm_tiger_rank(gem_count: i32) -> i32 {
    let mut result = 0;
    if gem_count > 0 {
        result = 1;
    }
    if gem_count > 3 {
        result = 2;
    }
    if gem_count > 6 {
        result = 3;
    }
    result
}

/// `ProjectileID.Sets.StormTigerIds` (`ID/ProjectileID.cs:417-419`).
pub const STORM_TIGER_IDS: [i32; 3] = [833, 834, 835];

/// The rank → attack-form map (`Player.cs:12373-12379`): 1→833, 2→834,
/// 3→835, else −1 (the C# sentinel).
pub fn storm_tiger_form(rank: i32) -> i32 {
    match rank {
        1 => 833,
        2 => 834,
        3 => 835,
        _ => -1,
    }
}

/// The status updaters' DETERMINISTIC decision cores — the pool side effects
/// (Kill / NewProjectile) are the wiring's; these mirror the live bodies
/// (`player.rs:10073/:10094`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompanionDecision {
    /// No pool change this tick.
    Idle,
    /// Kill every owned projectile of `kind` (Abigail's orphan 963 cleanup,
    /// `:12355-12362`) or every wrong-rank StormTiger form (`:12396-12403`,
    /// `kind == -1` kills ALL forms — the rank-0 sentinel).
    Kill { kind: i32, storm_tiger_family: bool },
    /// Spawn `kind` beside the newest base minion (`FindNewestAI_164Minion`,
    /// `:12336-12348`), zero damage, the base's knockBack; the tiger form
    /// additionally pins `localAI[0] = 60` (`:12409`).
    Spawn { kind: i32, base_minion: i32, tiger_cooldown: bool },
}

/// `UpdateAbigailStatus`' decision (`Player.cs:12350-12369`): no 970 → kill
/// the 963 companions; else no 963 → spawn one beside the newest 970.
pub fn abigail_status_decision(counts: &[i32]) -> CompanionDecision {
    if counts[970] < 1 {
        CompanionDecision::Kill { kind: 963, storm_tiger_family: false }
    } else if counts[963] < 1 {
        CompanionDecision::Spawn { kind: 963, base_minion: 970, tiger_cooldown: false }
    } else {
        CompanionDecision::Idle
    }
}

/// `UpdateStormTigerStatus`' decision (`Player.cs:12371-12411`): the desired
/// form by gem rank; any wrong-form tiger alive (or rank 0) → kill the
/// wrong forms; else none of the desired form → spawn it beside the newest
/// 831 gem with the 60-tick `localAI[0]` pin.
pub fn storm_tiger_status_decision(counts: &[i32]) -> CompanionDecision {
    let form = storm_tiger_form(desired_storm_tiger_rank(counts[831]));
    let wrong_alive = form == -1
        || STORM_TIGER_IDS
            .iter()
            .any(|&k| k != form && counts[k as usize] >= 1);
    if wrong_alive {
        CompanionDecision::Kill { kind: form, storm_tiger_family: true }
    } else if counts[form as usize] < 1 {
        CompanionDecision::Spawn { kind: form, base_minion: 831, tiger_cooldown: true }
    } else {
        CompanionDecision::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zeroed 1137-wide counts vector (the `PROJ_COUNT` width).
    fn counts() -> Vec<i32> {
        vec![0; crate::projectile::PROJ_COUNT]
    }

    fn ctx<'a>(c: &'a [i32]) -> SummonEffectContext<'a> {
        SummonEffectContext {
            owned_projectile_counts: c,
            stat_life: 200,
            stat_life_max2: 400,
            num_minions: 0,
            max_minions: 1,
            baby_bird_staff: None,
        }
    }

    fn slots_with(pairs: &[(i32, i32)]) -> BuffSlots {
        let mut s = BuffSlots::default();
        for (i, &(b, t)) in pairs.iter().enumerate() {
            s.buff_type[i] = b;
            s.buff_time[i] = t;
        }
        s
    }

    /// Per-id witness, part 1 — the first 15 keep-alive rows: each watched
    /// kind keeps the buff, arms its flag and refreshes to 18000; count 0
    /// deletes. (`Player.cs:10561-10819`.)
    #[test]
    fn s1_e_7d_summon_rows_1_keep_refresh_delete() {
        let rows: &[(i32, &[i32], MinionFlag)] = &SUMMON_ARMS[..15];
        for &(buff, kinds, flag) in rows {
            for &kind in kinds {
                let mut c = counts();
                c[kind as usize] = 1;
                let mut e = SummonEffects::default();
                let mut s = slots_with(&[(buff, 100)]);
                run_summon_buff_chain(&mut s, &mut e, &ctx(&c));
                assert!(e.has_flag(flag), "buff {buff} kind {kind} arms its flag");
                assert_eq!(s.buff_type[0], buff, "buff {buff} kept");
                assert_eq!(s.buff_time[0], 18000, "buff {buff} refresh (:10577)");
            }
            let c = counts();
            let mut e = SummonEffects::default();
            let mut s = slots_with(&[(buff, 100)]);
            run_summon_buff_chain(&mut s, &mut e, &ctx(&c));
            assert!(!e.has_flag(flag), "buff {buff} count-0 sets no flag");
            assert_eq!(s.buff_type[0], 0, "buff {buff} count-0 DelBuff'd");
        }
    }

    /// Per-id witness, part 2 — the remaining 14 rows (`:10820-11051`),
    /// same shape; 335/263 also request their status updater on keep.
    #[test]
    fn s1_e_7d_summon_rows_2_keep_refresh_delete() {
        let rows: &[(i32, &[i32], MinionFlag)] = &SUMMON_ARMS[15..];
        for &(buff, kinds, flag) in rows {
            for &kind in kinds {
                let mut c = counts();
                c[kind as usize] = 1;
                let mut e = SummonEffects::default();
                let mut s = slots_with(&[(buff, 100)]);
                run_summon_buff_chain(&mut s, &mut e, &ctx(&c));
                assert!(e.has_flag(flag), "buff {buff} kind {kind} arms its flag");
                assert_eq!(s.buff_type[0], buff, "buff {buff} kept");
                assert_eq!(s.buff_time[0], 18000, "buff {buff} refresh");
                if buff == 335 {
                    assert!(e.abigail_status, ":10949");
                }
                if buff == 263 {
                    assert!(e.storm_tiger_status, ":10969");
                }
            }
            let c = counts();
            let mut e = SummonEffects::default();
            let mut s = slots_with(&[(buff, 100)]);
            run_summon_buff_chain(&mut s, &mut e, &ctx(&c));
            assert!(!e.has_flag(flag), "buff {buff} count-0 sets no flag");
            assert_eq!(s.buff_type[0], 0, "buff {buff} count-0 DelBuff'd");
        }
    }

    /// 62 Ice Barrier (`:10537-10560`): at-or-below half life keeps the
    /// slot WITHOUT a refresh, adds the flag, the light and one frame step;
    /// above half DelBuff's. Boundary: exactly half keeps. (The `:10543`
    /// endurance half is `buff_frame_wiring`'s, F4-1 keep-one.)
    #[test]
    fn s1_e_7d_ice_barrier_half_life_gate_and_frame() {
        let c = counts();
        let mut e = SummonEffects::default();
        let mut s = slots_with(&[(62, 100)]);
        let mut cc = ctx(&c);
        cc.stat_life = 200; // == 400 * 0.5 — the <= gate keeps
        run_summon_buff_chain(&mut s, &mut e, &cc);
        assert!(e.ice_barrier);
        assert_eq!(e.ice_barrier_light, Some([0.1, 0.2, 0.45]));
        assert_eq!(e.ice_barrier_frame_steps, 1);
        assert_eq!(s.buff_time[0], 100, "62 writes NO 18000 refresh");
        // Above half: deleted, no writes.
        let mut e2 = SummonEffects::default();
        let mut s2 = slots_with(&[(62, 100)]);
        cc.stat_life = 201;
        run_summon_buff_chain(&mut s2, &mut e2, &cc);
        assert_eq!(s2.buff_type[0], 0, ":10557 DelBuff");
        assert!(!e2.ice_barrier);
        // Two kept slots stack the frame steps per slot.
        let mut e3 = SummonEffects::default();
        let mut s3 = slots_with(&[(62, 100), (62, 100)]);
        cc.stat_life = 100;
        run_summon_buff_chain(&mut s3, &mut e3, &cc);
        assert_eq!(e3.ice_barrier_frame_steps, 2);
    }

    /// The frame machine (`:10544-10553`): counter > 2 wraps to 0 and steps
    /// the frame; frame >= 12 wraps to 0. 36 steps = one full cycle.
    #[test]
    fn s1_e_7d_ice_barrier_frame_cycle() {
        let (mut counter, mut frame) = (0, 0);
        for _ in 0..2 {
            advance_ice_barrier_frame(&mut counter, &mut frame);
        }
        assert_eq!((counter, frame), (2, 0), "the >2 gate holds two ticks");
        advance_ice_barrier_frame(&mut counter, &mut frame);
        assert_eq!((counter, frame), (0, 1), "the 3rd tick steps");
        for _ in 0..33 {
            advance_ice_barrier_frame(&mut counter, &mut frame);
        }
        assert_eq!((counter, frame), (0, 0), "36 steps = the 12-frame cycle");
    }

    /// 216's respawn (`:10772-10803`): count-0 below cap WITH the staff
    /// records the spawn request (the staff's verbatim row) and keeps;
    /// at cap or without the staff DelBuff's. The count keep needs no staff.
    #[test]
    fn s1_e_7d_baby_bird_respawn_gates() {
        let c = counts();
        let staff = BabyBirdStaff { shoot: 759, damage: 12, knock_back: 2.0 };
        let mut cc = ctx(&c);
        cc.baby_bird_staff = Some(staff);
        let mut e = SummonEffects::default();
        let mut s = slots_with(&[(216, 100)]);
        run_summon_buff_chain(&mut s, &mut e, &cc);
        assert_eq!(e.baby_bird_respawn, Some(staff), ":10787 the request");
        assert!(e.has_flag(MinionFlag::BabyBird));
        assert_eq!(s.buff_time[0], 18000, "the success path refreshes");
        // At cap: no request, deleted.
        cc.num_minions = 1;
        let mut e2 = SummonEffects::default();
        let mut s2 = slots_with(&[(216, 100)]);
        run_summon_buff_chain(&mut s2, &mut e2, &cc);
        assert_eq!(e2.baby_bird_respawn, None);
        assert_eq!(s2.buff_type[0], 0, ":10794 DelBuff at cap");
        // Below cap, no staff: deleted too.
        cc.num_minions = 0;
        cc.baby_bird_staff = None;
        let mut e3 = SummonEffects::default();
        let mut s3 = slots_with(&[(216, 100)]);
        run_summon_buff_chain(&mut s3, &mut e3, &cc);
        assert_eq!(s3.buff_type[0], 0, ":10794 DelBuff without the staff");
        // The count keep needs neither cap nor staff.
        let mut c4 = counts();
        c4[759] = 1;
        let mut e4 = SummonEffects::default();
        let mut s4 = slots_with(&[(216, 100)]);
        run_summon_buff_chain(&mut s4, &mut e4, &ctx(&c4));
        assert_eq!(e4.baby_bird_respawn, None);
        assert_eq!(s4.buff_time[0], 18000);
    }

    /// 216's `babyBird = true` (`Player.cs:10789`) is set only after
    /// `Projectile.NewProjectile` succeeds: the pure arm records the spawn
    /// request and leaves the flag to the driver's success path.
    #[test]
    fn s1_e_7d_baby_bird_flag_waits_for_spawn_success() {
        let c = counts();
        let staff = BabyBirdStaff { shoot: 759, damage: 12, knock_back: 2.0 };
        let mut cc = ctx(&c);
        cc.baby_bird_staff = Some(staff);
        let mut e = SummonEffects::default();
        let out = apply_summon_effect_arm(&mut e, 216, &cc);
        assert_eq!(out, SummonArmOutcome::BabyBirdRespawn);
        assert_eq!(e.baby_bird_respawn, Some(staff));
        assert!(
            !e.has_flag(MinionFlag::BabyBird),
            "the flag waits for a successful spawn (:10789)"
        );
        // The driver's success path sets the flag and refreshes the slot.
        let mut e2 = SummonEffects::default();
        let mut s = slots_with(&[(216, 100)]);
        run_summon_buff_chain(&mut s, &mut e2, &cc);
        assert!(e2.has_flag(MinionFlag::BabyBird));
        assert_eq!(s.buff_time[0], 18000);
    }

    /// `Player.cs:10792-10797` — `if (!babyBird) { DelBuff(j); j--; ... }`:
    /// the count-0 delete is gated on the per-tick flag (cleared each tick by
    /// `ResetEffects`, `:18721-18748`), so an earlier same-tick 216 slot's
    /// keep/spawn keeps a later count-0 slot and refreshes it (`:10799-10802`).
    #[test]
    fn s1_e_7d_baby_bird_same_tick_flag_keeps_a_count_zero_slot() {
        let c = counts();
        let mut cc = ctx(&c);
        cc.num_minions = 1;
        cc.max_minions = 1; // at cap: no respawn, only the flag can keep it
        let mut e = SummonEffects::default();
        e.set_flag(MinionFlag::BabyBird); // an earlier 216 slot kept/spawned
        let mut s = slots_with(&[(216, 100)]);
        run_summon_buff_chain(&mut s, &mut e, &cc);
        assert_eq!(s.buff_type[0], 216, "!babyBird is false -> no DelBuff");
        assert_eq!(s.buff_time[0], 18000, "flag2 still refreshes");
        // Without the flag the same slot is deleted.
        let mut e2 = SummonEffects::default();
        let mut s2 = slots_with(&[(216, 100)]);
        run_summon_buff_chain(&mut s2, &mut e2, &cc);
        assert_eq!(s2.buff_type[0], 0, "no flag -> :10794 DelBuff");
        assert!(!e2.has_flag(MinionFlag::BabyBird));
    }

    /// `Player.cs:9942-9945` — `buffType[j] <= 0 || buffTime[j] <= 0`
    /// (checked BEFORE the `:9948` decrement), as the post-tick driver sees
    /// it: `update_buffs_tick` marks a slot already dead at loop entry `-1`
    /// (skipped here), while a slot decremented 1 -> 0 THIS tick is the
    /// expiry tick and its arm still runs (`buff_time == 0` is not skipped).
    #[test]
    fn s1_e_7d_expiry_tick_runs_and_dead_slot_is_skipped() {
        let mut c = counts();
        c[266] = 1; // slime alive: the arm keeps + refreshes a live slot
        c[317] = 1; // raven alive, but its slot is already dead
        let mut e = SummonEffects::default();
        // (64, 0) = the 1 -> 0 expiry tick this tick: arm runs, kept + 18000.
        // (83, -1) = occupied slot already <= 0 at loop entry: skipped.
        let mut s = slots_with(&[(64, 0), (83, -1)]);
        run_summon_buff_chain(&mut s, &mut e, &ctx(&c));
        assert_eq!(s.buff_type[0], 64, "expiry tick keeps the slot");
        assert_eq!(s.buff_time[0], 18000, "the arm refreshed 1 -> 0 to 18000");
        assert!(e.has_flag(MinionFlag::Slime));
        assert_eq!(s.buff_type[1], 83, "dead slot skipped, not deleted");
        assert_eq!(s.buff_time[1], -1, "already-dead slot untouched");
        assert!(!e.has_flag(MinionFlag::Raven));
    }

    /// The `DelBuff(j); j--` rescan (`:10557-10558`): a dead 64 at slot 0
    /// shifts the live 83 into slot 0, whose arm runs the SAME tick.
    #[test]
    fn s1_e_7d_the_chain_rescans_after_delbuff() {
        let mut c = counts();
        c[317] = 1; // the raven lives; the slime (266) does not
        let mut e = SummonEffects::default();
        let mut s = slots_with(&[(64, 100), (83, 100)]);
        run_summon_buff_chain(&mut s, &mut e, &ctx(&c));
        assert!(s.buff_type[0] == 83, "the shifted-in buff took slot 0");
        assert_eq!(s.buff_time[0], 18000, "its arm ran in the same tick");
        assert!(e.has_flag(MinionFlag::Raven));
        assert!(!e.has_flag(MinionFlag::Slime));
    }

    /// The same-tick flag read (`if (!this.pygmy)`, `:10570`): the flag is set
    /// earlier in the SAME tick's slot loop and keeps a later count-0 slot;
    /// `ResetEffects` clears it every tick (`:18721-18748`), so a fresh tick
    /// deletes the count-0 slot.
    #[test]
    fn s1_e_7d_the_accumulated_flag_keeps_a_later_slot_same_tick() {
        let mut c = counts();
        c[266] = 1; // the minion is alive: the first 64 slot keeps + arms slime
        let mut e = SummonEffects::default();
        let mut s0 = slots_with(&[(64, 100)]);
        run_summon_buff_chain(&mut s0, &mut e, &ctx(&c));
        assert!(e.has_flag(MinionFlag::Slime));
        c[266] = 0; // a later same-tick 64 slot with count 0 still sees the flag
        let mut s = slots_with(&[(64, 100)]);
        run_summon_buff_chain(&mut s, &mut e, &ctx(&c));
        assert_eq!(s.buff_type[0], 64, "the same-tick field keeps the slot (:10602)");
        assert_eq!(s.buff_time[0], 18000);
        // A fresh tick's accumulator (ResetEffects cleared the flags): deleted.
        let mut e2 = SummonEffects::default();
        let mut s2 = slots_with(&[(64, 100)]);
        run_summon_buff_chain(&mut s2, &mut e2, &ctx(&c));
        assert_eq!(s2.buff_type[0], 0, "fresh tick -> :10604 DelBuff");
    }

    /// 335/263's status requests are UNCONDITIONAL (`:10947-10950` /
    /// `:10967-10970`) — the count-0 delete still requests the updater (the
    /// orphan-cleanup path; the live port runs it on both paths too,
    /// `player.rs:9969-9973`).
    #[test]
    fn s1_e_7d_status_requests_run_even_on_delete() {
        let c = counts();
        let mut e = SummonEffects::default();
        let mut s = slots_with(&[(335, 100), (263, 100)]);
        run_summon_buff_chain(&mut s, &mut e, &ctx(&c));
        assert_eq!(s.buff_type[0], 0, "both deleted");
        assert!(e.abigail_status, ":10949 runs after the DelBuff");
        assert!(e.storm_tiger_status, ":10969 runs after the DelBuff");
    }

    /// The StormTiger rank ladder (`:12413-12430`) + the form map
    /// (`:12373-12379`): the >0/>3/>6 boundaries and the −1 sentinel.
    #[test]
    fn s1_e_7d_storm_tiger_rank_and_form() {
        for (gems, rank, form) in
            [(0, 0, -1), (1, 1, 833), (3, 1, 833), (4, 2, 834), (6, 2, 834), (7, 3, 835)]
        {
            assert_eq!(desired_storm_tiger_rank(gems), rank, "gems {gems}");
            assert_eq!(storm_tiger_form(rank), form);
        }
        assert_eq!(STORM_TIGER_IDS, [833, 834, 835]);
    }

    /// The Abigail decision (`:12350-12369`): orphan cleanup, spawn-beside,
    /// idle — the three arms in C# order.
    #[test]
    fn s1_e_7d_abigail_status_decision() {
        let mut c = counts();
        c[963] = 2; // companions with no flower: kill them
        assert_eq!(
            abigail_status_decision(&c),
            CompanionDecision::Kill { kind: 963, storm_tiger_family: false }
        );
        c[970] = 1;
        c[963] = 0; // flower without companion: spawn
        assert_eq!(
            abigail_status_decision(&c),
            CompanionDecision::Spawn { kind: 963, base_minion: 970, tiger_cooldown: false }
        );
        c[963] = 1;
        assert_eq!(abigail_status_decision(&c), CompanionDecision::Idle);
    }

    /// The StormTiger decision (`:12371-12411`): rank 0 kills ALL forms
    /// (the −1 sentinel), a wrong-rank form kills the family, the missing
    /// desired form spawns with the 60-tick pin, the matched form idles.
    #[test]
    fn s1_e_7d_storm_tiger_status_decision() {
        let mut c = counts();
        c[833] = 1; // gems 0 → rank 0 → kill everything
        assert_eq!(
            storm_tiger_status_decision(&c),
            CompanionDecision::Kill { kind: -1, storm_tiger_family: true }
        );
        c[831] = 4; // rank 2 wants 834; the 833 is wrong-rank
        assert_eq!(
            storm_tiger_status_decision(&c),
            CompanionDecision::Kill { kind: 834, storm_tiger_family: true }
        );
        c[833] = 0; // only gems: spawn the rank-2 form
        assert_eq!(
            storm_tiger_status_decision(&c),
            CompanionDecision::Spawn { kind: 834, base_minion: 831, tiger_cooldown: true }
        );
        c[834] = 1;
        assert_eq!(storm_tiger_status_decision(&c), CompanionDecision::Idle);
    }

    /// The chain leaves foreign ids alone (the block's dispatch boundary:
    /// 37 Horrified at `:11052` is the accessory wave's, 94 the c17 wave's).
    #[test]
    fn s1_e_7d_foreign_ids_pass_through() {
        let c = counts();
        let mut e = SummonEffects::default();
        let mut s = slots_with(&[(37, 100), (94, 100), (46, 100)]);
        run_summon_buff_chain(&mut s, &mut e, &ctx(&c));
        assert_eq!(s.buff_type[..3], [37, 94, 46]);
        assert_eq!(s.buff_time[..3], [100, 100, 100]);
        assert_eq!(e, SummonEffects::default());
        assert_eq!(
            apply_summon_effect_arm(&mut e, 161 + 1, &ctx(&c)),
            SummonArmOutcome::NotHandled
        );
    }

    /// The table's census witness: 29 rows, the verbatim C# order, every id
    /// once — the block's summon half (`:10561-11036`).
    #[test]
    fn s1_e_7d_the_table_is_the_29_row_census() {
        assert_eq!(SUMMON_ARMS.len(), 29);
        let ids: Vec<i32> = SUMMON_ARMS.iter().map(|&(b, _, _)| b).collect();
        assert_eq!(
            ids,
            [49, 83, 64, 125, 126, 133, 134, 135, 214, 139, 140, 182, 213, 216,
             355, 385, 393, 394, 386, 389, 390, 325, 335, 263, 271, 322, 187,
             188, 161]
        );
    }
}


