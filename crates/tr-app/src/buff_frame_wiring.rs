//! W4-f12 -- the `Player.UpdateBuffs` frame WIRING: one slot-ordered pass over
//! the buff bar in the EXACT C# `else if` chain order (`Player.cs:9930-12143`),
//! driving the gathered wave modules + the canonical g27 orb module and
//! folding their accumulators onto the live `Player` fields.
//!
//! KEEP-ONE (`docs/research/W4-g27-orb-keep-one.md`): the 18 lunar-orb ids
//! (95-100 / 170-181) route EXCLUSIVELY to `buff_effects_orbs.rs::apply_orb_arm`
//! (the d73 arm core + c17 zero-seeding). The duplicate orb dispatches in
//! c17/d73/d74 are NOT called; their non-orb ids stay with their modules.
//!
//! OWNERSHIP (no id is applied twice): the live passes already own many ids --
//!   * the inline wave-A match (`player.rs`, runs in `update_with_grapple`)
//!     owns the potion block + scattered debuff/status/fed arms;
//!   * `update_summon_buff_arms` owns the 29 summon keep-alives + the
//!     110/150/348 cap rows + the 216 respawn;
//!   * `update_accessory_buff_arms` owns the accessory/pet/imbue block
//!     (`:11052-11480` + `:12088-12119`) incl. the pets 40/41/152/91/92/341.
//! This pass dispatches ONLY the genuinely-missing ids at their C# positions:
//!   - `:10010-10022` Sugar Rush 192 / Brain buff 321 (d73 stragglers)
//!   - `:10132-10392` the DEBUFF ids the inline match does NOT own (wave B)
//!   - `:10403-10416` Mana Heat 396 (d73)
//!   - `:10417-10536` the 18 orb ids (canonical g27)
//!   - `:10537-10560` Ice Barrier 62 completion (d73 -- the inline endurance
//!     half is folded out of the wave-A match so it is not applied twice)
//!   - `:11481-12087` the late-pet / status / hunger ids the inline match and
//!     the accessory pass do NOT own (wave E), plus the wave-D misc ids wave E
//!     does not own (the DoT flags 70/397/20/24/137/67/68/39/323/44/324; Wet
//!     103 stays with `refresh_wet_state`, Tipsy 25's COMPLETE arm is
//!     inline-owned — gap-1 keep-one, no second grant here).
//! The frame head/tails (`:9932-9939`, `:12121-12142`) ride
//! `buff_effects_frame.rs::run_buff_frame` around this pass.
//!
//! RNG census: this pass draws NOTHING -- the only draw in the wired blocks is
//! Rabid (148)'s `Main.rand` triple, already owned by the live accessory pass.
//!
//! Code-only worker: witnesses WRITTEN, NOT RUN (no cargo/tests/graphify).

use crate::buff_effects::{apply_debuff_effect_arm, DebuffEffectContext, DebuffEffects};
use crate::buff_effects_boosters::{
    apply_booster_effect_arm, BoosterArmResult, BoosterEffectContext, BoosterEffects, BoosterState,
};
use crate::buff_effects_frame::{
    lava_opacity_ladder, luck_potion_diff_tail, tick_new_head_grants,
    update_hunger_buffs_frame, update_starving_state, FrameContext, FrameEffects,
};
use crate::buff_effects_misc::{apply_misc_effect_arm, MiscEffectContext, MiscEffects};
use crate::buff_effects_orbs::{apply_orb_arm, OrbArmResult, OrbContext, OrbEffects};
use crate::buff_effects_status::{apply_status_effect_arm, StatusEffectContext, StatusEffects};
use crate::buffs::MAX_BUFFS;
use crate::player::Player;
use crate::projectile::ProjectilePool;
use tr_core::World;

/// The per-tick inputs the wiring reads besides the `Player` itself.
pub struct BuffFrameInputs<'a> {
    /// `Main.dayTime` -- the Werewolf gate (`Player.cs:11970`).
    pub day_time: bool,
    /// `Main.dontStarveWorld` / `Main.remixWorld` -- the frame's seed gates.
    pub dont_starve: bool,
    pub remix: bool,
    /// `WorldGen.SolidTile3` -- Shimmering's box scan (`:11886`).
    pub solid3: &'a dyn Fn(i32, i32) -> bool,
    /// `HeldItem.type` -- Tipsy's Ale branch (`:12000`).
    pub held_item_type: i32,
}

/// The ids the inline wave-A match already owns (the wiring skips them so no
/// effect is applied twice). Verbatim from the `player.rs` effect match.
const INLINE_OWNED: &[i32] = &[
    1, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14, 15, 17, 18, 21, 22, 23, 25, 26, 29,
    30, 31, 32, 33, 35, 43, 46, 47, 59, 69, 94, 104, 105, 107, 114, 120, 121,
    122, 123, 131, 149, 158, 159, 160, 165, 168, 194, 198, 205, 206, 207,
    215, 257, 265, 279, 305, 308, 311, 312, 314, 343, 365, 383,
];

/// The ids the live accessory pass owns (`buff_effects_accessory.rs`).
const ACCESSORY_OWNED: &[i32] = &[
    19, 27, 37, 38, 40, 41, 71, 73, 74, 75, 76, 77, 78, 79, 91, 92, 101, 102,
    // 148 (Rabid) is NOT here: its +0.2 adds run in the slot loop below at
    // the 148 slot (A01-0031); the roll/AddBuff half is pre-wiring.
    152, 155, 190, 191, 200, 201, 202, 217, 218, 219, 258, 259, 260, 261,
    262, 264, 266, 267, 268, 274, 284, 285, 286, 287, 288, 289, 290, 291, 292,
    293, 294, 295, 296, 297, 298, 299, 300, 301, 302, 303, 304, 317, 327, 328,
    329, 330, 331, 341, 345, 349, 351, 352, 354, 356, 371, 372, 373, 376, 382,
];

/// The ids the live summon pass owns (`player.rs::SUMMON_BUFF_ARMS` + the cap
/// rows + the 216 respawn).
const SUMMON_OWNED: &[i32] = &[
    49, 64, 83, 110, 125, 126, 133, 134, 135, 139, 140, 150, 161, 182, 187, 188,
    213, 214, 216, 263, 271, 322, 325, 335, 348, 355, 385, 386, 389, 390, 393,
    394,
];

/// The wave-D misc ids this pass dispatches (the genuinely-missing DoT flag
/// arms). Wet (103) is NOT here -- `player.rs::refresh_wet_state` already owns
/// it (the lava delete + the fire immunities). The misc module's OTHER ids
/// (pets/mounts/fed/flasks/Werewolf/Shimmering/Tipsy/Webbed) are owned by the
/// inline match, the accessory pass or wave E -- not dispatched (no double
/// grant). The DoT flags are read off the buff bar by `derive_dot_inputs`
/// (`holding()`); the flag fields are the C# write's faithful record.
const MISC_DISPATCH: &[i32] = &[
    70, 397, 20, 24, 137, 67, 68, 39, 323, 44, 324,
];

/// The wave-B debuff ids this pass dispatches (the block minus the ids the
/// inline match owns and the 110/150/348 cap rows the summon pass owns).
/// W4-f12 sweep gap 2: Stoned 156 (`:10132-10135`) was in NO dispatch set --
/// the module's arm existed but never fired; it joins here (the flag feeds
/// the `CCed`/control-lock readers through `Player.stoned`).
/// 165 (Dryad's Ward) is NOT here: the inline match owns its defense/thorns
/// halves and the equip pass owns its +6 regen (`accessory_life_regen`), so
/// the debuff module's copy is not dispatched (no double grant); the sweep
/// completes its missing `dryadWard` flag half INLINE (`:10382`).
const DEBUFF_DISPATCH: &[i32] = &[
    36, 48, 58, 88, 93, 106, 108, 109, 111, 112, 113, 115, 116, 117, 119, 124,
    144, 156, 306, 366, 398, 399, 400,
];

/// One tick of the `UpdateBuffs` frame + arm chain, in the C# statement order.
/// Runs at the `world_sim/player.rs` post-tick seam AFTER
/// `update_summon_buff_arms` and BEFORE `update_accessory_buff_arms`. The
/// timer head (`buffs.rs::update_buffs_tick`) already ran at the `UpdateBuffs`
/// seam in `update_with_grapple` (after the scene-buff grants, before the
/// inline match); the orb counters were zeroed there too.
pub fn update_buff_frame(
    p: &mut Player,
    pool: &mut ProjectilePool,
    world: &World,
    inputs: &BuffFrameInputs,
) {
    let frame_ctx = FrameContext {
        soul_drain: p.soul_drain,
        dont_starve: inputs.dont_starve,
        remix: inputs.remix,
        luck_potion: p.luck_state.luck_potion,
        lava_vision: p.lava_vision,
        lava_wet: p.lava_wet,
    };
    // The frame HEAD (`Player.cs:9932-9939`), BEFORE the arm chain: the
    // soulDrain 151 grant (`:9932-9935`) + the DontStarve 332 re-grant
    // (`:9936-9939`).
    let mut frame_e = FrameEffects::default();
    let soul_drain_granted = frame_ctx.soul_drain > 0;
    if soul_drain_granted {
        p.buffs.add_buff(151, 2); // `:9934`
    }
    // c0509 — C# runs `UpdateStarvingState` (`:9936-9938`, body `:12228-12258`)
    // BEFORE the loop's `:9946-9949` decrement, so its fed scan
    // (`buffTime[i] > 0 && IsFedState[buffType[i]]`, `:12237`) reads the
    // PRE-decrement timers. The live timer head (`buffs.rs::
    // update_buffs_tick`) already ran earlier in the tick, so the slots reach
    // this call one tick lower; the c0498 guard inside
    // `buff_effects_frame::update_starving_state` (the `timers_ticked = true`
    // argument: `t >= 0` for decrementable fed slots, `t > 0` for the
    // TimeLeftDoesNotDecrease 334; slots dead at head entry were marked -1)
    // recovers that pre-decrement liveness. Witness:
    // `c0509_starving_head_reads_the_pre_decrement_fed_timer_through_the_wiring`.
    let starving_granted = if frame_ctx.dont_starve {
        update_starving_state(
            &mut p.buffs,
            &mut frame_e,
            frame_ctx.dont_starve,
            frame_ctx.remix,
            true,
            true,
        ) // `:9938`
    } else {
        false
    };
    // C# `:9940-9949`: the SAME `UpdateBuffs` runs the timer loop right after
    // this head, so the slots it just granted are decremented once on their
    // grant tick. The live timer head (`buffs.rs::update_buffs_tick`) already
    // ran earlier in the tick, so apply that owed tick to the head grants now.
    // c0499/c4381: the 151 pre-decrement timer stashed by `update_buffs_tick`
    // (`tick_pre_151`) gives the C# `max(preHead, 2) - 1` result (a pre-head
    // timer of 3 stays 2, not 1).
    tick_new_head_grants(&mut p.buffs, soul_drain_granted, starving_granted);

    // The live set flags (`beetleDefense`/`beetleOffense`/`setSolar`, set by
    // the armor-set pass, `Player.cs:16405-16414` / `:16470` setSolar /
    // `:16603` beetleDefense / `:16634` beetleOffense): the C# orb arms gate
    // the orb counts/buffs on them (`:10441`/`:10476`/`:10508`).
    let orb_ctx = OrbContext {
        beetle_defense: p.beetle_defense,
        beetle_offense: p.beetle_offense,
        set_solar: p.set_solar,
    };
    let mut orb_e = OrbEffects::default();

    let mut booster_ctx = BoosterEffectContext {
        stat_life: p.hp,
        stat_life_max2: p.stat_life_max2,
        latest_mana_potion_damage_bonus: p.latest_mana_potion_damage_bonus,
        latest_mana_potion_duration: p.latest_mana_potion_duration,
        ..Default::default()
    };
    let mut booster_e = BoosterEffects::default();
    // `:10275` writes `statLifeMax2` inside the same slot pass; the Ice
    // Barrier gate (`:10539`) reads the live value, so track the running cap
    // instead of the pre-loop snapshot.
    let mut live_stat_life_max2 = booster_ctx.stat_life_max2;
    // The ice frame pair persists across ticks -- seed it from the live fields.
    let mut booster_s = BoosterState {
        ice_barrier_frame_counter: p.ice_barrier_frame_counter,
        ice_barrier_frame: p.ice_barrier_frame,
        ..Default::default()
    };

    let debuff_ctx = DebuffEffectContext {
        stat_life_max: p.max_hp,
        inferno_counter: p.inferno_counter,
    };
    let mut debuff_e = DebuffEffects::default();
    debuff_e.thorns = p.thorns; // the Dryad's Ward clamp is per-slot sequential

    let underworld = (world.height - 200) as f32; // Main.UnderworldLayer
    // A01-0033 — the fairy arm's `head/body/legs` check (`Player.cs:11357`)
    // reads the DISPLAYED trio (`PlayerFrame`): social fallback + the
    // werewolf/merman/face overrides, not the raw functional slots.
    let (armor_head, armor_body, armor_legs) = displayed_armor(p);
    // This pass draws nothing (Rabid 148 is accessory-owned and skipped), so a
    // scratch stream is safe -- the misc module's only draw is that arm.
    let mut misc_rng = tr_core::UnifiedRandom::default();

    // F609 c0510 — `UpdateBuffs`' moveSpeed writes are ONE slot-ordered
    // chain in C# (`Player.cs:9991` Kite 383 `+= 0.15`, `:10013` Sugar Rush
    // 192 `+= 0.2`, `:10029` Swiftness 3 `+= 0.25`, `:10207` Panic 63 `++`,
    // `:11076-11077` Sunflower 146 `+= 0.1; *= 1.1`, `:11951` Webbed 149
    // `= 0`, `:11978` Werewolf 28 `+= 0.05`, `:11991` Weak 33 `-= 0.1`,
    // `:12019`/`:12035`/`:12051` WellFed 26/206/207 `+= 0.2/0.3/0.4`),
    // interleaved with every other buff arm of the same `for (j = 0; j <
    // MAX_BUFFS; j++)` pass. The inline wave-A match in `player.rs` runs
    // BEFORE this function and applies the INLINE_OWNED ids' moveSpeed ops
    // (3/26/33/149/206/207/383) out of slot order relative to 63/146/192;
    // `ResetEffects` (`Player.cs:18449`) set `moveSpeed = 1f` at the tick
    // head and NOTHING else between that reset and this slot loop touches
    // `move_speed` (equipment runs later in `update_equips`), so reset to
    // the C# base here and replay every moveSpeed arm in the one slot loop
    // below. The inline writes stay for the no-pool `Player::update` test
    // wrapper (which skips this pass); in production this reset replaces
    // them with the faithful single-pass result.
    p.move_speed = 1.0;
    // A01-0032 — the SAME one-pass argument for the float stat fields the
    // inline wave-A match shares with this pass's arms (`Player.cs:9940-12119`
    // is ONE slot-ordered chain; f32 addition is not associative). The inline
    // arms ran BEFORE this function, out of slot order relative to the orb /
    // booster / debuff / status float adds; `ResetEffects` set these bases at
    // the tick head and nothing else between that reset and this pass touches
    // them (`UpdateEquips` runs later), so reset to the C# base and replay
    // every inline-owned float add at its own slot below (`:9968-9976` 7,
    // `:11961-11967` 29, `:10277-10280` 114, `:11986-12119` Weak/Weak-fed
    // tiers, `:10209-10212` 104, `:9991-9994` 383). Integer stats (crit /
    // defense / regen) are associative and stay inline-owned. The inline
    // writes stay for the no-pool `Player::update` wrapper, which skips this
    // pass.
    p.melee_damage = 1.0;
    p.ranged_damage = 1.0;
    p.magic_damage = 1.0;
    p.minion_damage = 1.0;
    p.minion_kb = 0.0;
    p.melee_speed_bonus = 0.0;
    p.endurance = 0.0;
    p.pick_speed_bonus = 0.0;

    let mut j = 0usize;
    while j < MAX_BUFFS {
        let buff = p.buffs.buff_type[j];
        // c13190 / A01-0030 — the entry `DelBuff` compacted into the deleted
        // Wet (103) slot is skipped by the C# `DelBuff(j); continue;` + `j++`
        // walk; match the buff type too (the slot index can shift).
        if p.wet_del_skips(j, buff) {
            j += 1;
            continue;
        }
        // F4-6 — the C# `buffTime <= 0` skip (`:9942-9945`) runs BEFORE the
        // decrement, so a buff that reached 0 THIS tick still runs its arm;
        // the purge moved to `:25791-25797`. `update_buffs_tick` already
        // marked a slot that was dead at loop entry with -1 (c4467-c4476),
        // so `time == 0` here is exactly the 1 -> 0 expiry tick: allow it.
        if buff <= 0 || p.buffs.buff_time[j] < 0 {
            j += 1; // `:9942-9945`
            continue;
        }
        let time = p.buffs.buff_time[j];

        // A01-0031 — the fresh Feral Bite debuff the pre-wiring Rabid (148)
        // arm's `AddBuff` placed in a later slot k > j: the C# `for j` loop
        // reaches slot k in this same pass (`Player.cs:9940-9949`) and runs
        // its arm HERE (`:10108-10119`, `:11798-11810`, `:11986-11992`).
        // Weak's `moveSpeed -= 0.1` (`:11991`) rides the slot match below.
        let fresh_feral = p.feral_fresh_debuff == Some(buff);
        if fresh_feral {
            p.feral_fresh_debuff = None;
            crate::buff_effects_accessory::feral_bite_debuff_stats(p, buff);
        }
        // A01-0032 — a fresh Feral Bite debuff that `AddBuff` dropped into an
        // earlier hole (`k < j`) carries the NEGATIVE marker: the C# loop has
        // already passed that slot, so it takes no arm (neither the moveSpeed
        // match nor the inline float replay below).
        if p.feral_fresh_debuff == Some(-buff) {
            j += 1;
            continue;
        }

        // F609 c0510 — the inline-owned moveSpeed arms at THIS slot, in the
        // same C# chain order (their other writes stay inline-owned: only the
        // `move_speed` mutation is applied here, once).
        match buff {
            3 => p.move_speed += 0.25,   // `:10029`
            33 => p.move_speed -= 0.1,   // `:11991`
            26 => p.move_speed += 0.2,   // `:12019`
            206 => p.move_speed += 0.3,  // `:12035`
            207 => p.move_speed += 0.4,  // `:12051`
            383 => p.move_speed += 0.15, // `:9991`
            149 => p.move_speed = 0.0,   // `:11951`
            _ => {}
        }

        // A01-0032 — the inline-owned FLOAT stat adds at THIS slot, replayed
        // in the C# chain position (`Player.cs:9940-12119`) on the fields the
        // reset above cleared. Only the inline ids that share a float field
        // with the frame/accessory arms live here; int/flag writes stay
        // inline-owned.
        match buff {
            7 => p.magic_damage += 0.2,             // `:9968-9976`
            29 => p.magic_damage += 0.05,           // `:11961-11967`
            114 => p.endurance += 0.1,              // `:10277-10280`
            104 => p.pick_speed_bonus += 0.25,      // `:10209-10212` (−pickSpeed)
            383 => p.pick_speed_bonus += 0.1,       // `:9991-9994` (−pickSpeed)
            33 => {
                // `:11986-11991` — an EXISTING Weak: its inline arm ran before
                // this pass. A FRESH Feral Bite Weak already took its full arm
                // at the loop head (`feral_bite_debuff_stats`), so only the
                // inline-owned slot is replayed.
                if !fresh_feral {
                    p.melee_damage -= 0.051;
                    p.melee_speed_bonus -= 0.051;
                }
            }
            25 => {
                // `:11993-12005` — Tipsy; the Ale (3821) adds the ranged pair.
                p.melee_damage += 0.1;
                p.melee_speed_bonus += 0.1;
                if inputs.held_item_type == 3821 {
                    p.ranged_damage += 0.1;
                }
            }
            26 => {
                // `:12006-12021` — Well Fed.
                p.melee_damage += 0.05;
                p.melee_speed_bonus += 0.05;
                p.ranged_damage += 0.05;
                p.magic_damage += 0.05;
                p.minion_damage += 0.05;
                p.minion_kb += 0.5;
                p.pick_speed_bonus += 0.05;
            }
            206 => {
                // `:12022-12037` — Well Fed (Plenty Satisfied).
                p.melee_damage += 0.075;
                p.melee_speed_bonus += 0.075;
                p.ranged_damage += 0.075;
                p.magic_damage += 0.075;
                p.minion_damage += 0.075;
                p.minion_kb += 0.75;
                p.pick_speed_bonus += 0.1;
            }
            207 => {
                // `:12038-12053` — Well Fed (Exquisitely Stuffed).
                p.melee_damage += 0.1;
                p.melee_speed_bonus += 0.1;
                p.ranged_damage += 0.1;
                p.magic_damage += 0.1;
                p.minion_damage += 0.1;
                p.minion_kb += 1.0;
                p.pick_speed_bonus += 0.15;
            }
            _ => {}
        }

        // Ids the live passes own -- the chain leaves the slot alone here.
        if owned_by_live_pass(buff) {
            j += 1;
            continue;
        }

        let mut next = j as i32 + 1;
        if is_orb_id(buff) {
            // `:10417-10536` -- the canonical g27 orb module (keep-one).
            if let OrbArmResult::NextSlot(n) =
                apply_orb_arm(&mut orb_e, &mut p.orb_scan, &mut p.buffs, &orb_ctx, j)
            {
                next = n;
            }
            // c4477 — the orb stat adds/flags land AT THIS SLOT (C# adds
            // them inline in the same `for j` chain: `:10506-10507` Might,
            // `:10526` Life regen, `:10532-10535` Nebula Damage), so the f32
            // addition order matches; then clear the accumulator.
            fold_orb(p, &orb_e);
            orb_e = OrbEffects::default();
        } else if matches!(buff, 192 | 321 | 396 | 62) {
            // `:10539` reads the LIVE `statLifeMax2`: the Lifeforce arm
            // (`:10275`) may have raised it earlier in this same slot
            // pass, so refresh the snapshot before the booster arm.
            booster_ctx.stat_life_max2 = live_stat_life_max2;
            // `:10010-10022` / `:10403-10416` / `:10537-10560` -- d73 non-orb ids.
            if let BoosterArmResult::NextSlot(n) = apply_booster_effect_arm(
                &mut booster_e,
                &mut booster_s,
                &mut p.buffs,
                &booster_ctx,
                j,
            ) {
                next = n;
            }
            // F609 c0510 — Sugar Rush 192's `moveSpeed += 0.2` (`:10013`) is
            // applied AT THIS SLOT (not deferred to `fold_booster`) so a
            // lower-slot 192 is multiplied by a higher-slot 146 and an
            // upper-slot one is added after the multiply, like the C# chain.
            p.move_speed += std::mem::take(&mut booster_e.move_speed);
            // c4477 — the booster stat adds / flags land AT THIS SLOT too
            // (Sugar Rush 192 `:10010-10022`, Brain 321 `:10018-10021`,
            // Mana Heat 396 `:10403-10416`, Ice Barrier 62 `:10537-10560`);
            // then clear the accumulator.
            fold_booster(p, &booster_e, &booster_s);
            booster_e = BoosterEffects::default();
        } else if buff == 146 {
            // `:11074-11079` -- the Sunflower movement tier: `moveSpeed +=
            // 0.1f; moveSpeed *= 1.1f`, evaluated at THIS slot. Lower-slot
            // inline adds / 63 / 192 have already landed in this slot loop.
            p.move_speed += 0.1;
            p.move_speed *= 1.1;
        } else if buff == 63 {
            // `Player.cs:10205-10208` — Panic: `moveSpeed++`. Applied AT
            // THIS SLOT (not through the deferred `fold_debuff`) so a
            // lower-slot Panic is added before a Sunflower 146 multiply
            // and an upper-slot one after it — the C# per-slot chain
            // `(m + 1 + 0.1) * 1.1` vs `(m + 0.1) * 1.1 + 1` (audit v2
            // `a08-be01-2`); 63 is no longer in `DEBUFF_DISPATCH`.
            p.move_speed += 1.0;
        } else if buff == 148 {
            // A01-0031 — `Player.cs:11425-11428`: the four +0.2 class damage
            // adds AT the Rabid slot (the flag / roll / `AddBuff` half runs
            // in the pre-wiring accessory pass; the fresh debuff's arm runs
            // at its slot via the marker check at the loop head).
            p.melee_damage += 0.2;
            p.magic_damage += 0.2;
            p.ranged_damage += 0.2;
            p.minion_damage += 0.2;
            // A01-0032 — an existing Weak (33) at k > j is now replayed by the
            // float-stat match above AT its own slot k (after the slots between
            // j and k), so the pre-wiring arm's `+0.051` restore (wiped by the
            // reset above) and this marker are only consumed here: the C#
            // `(x + 0.2) - 0.051` order comes from the slot order itself.
            p.feral_reapply_weak = false;
        } else if DEBUFF_DISPATCH.contains(&buff) {
            // `:10132-10392` -- the wave-B debuff ids the inline match lacks.
            // 110/150/348 are NOT here: the live summon pass owns the cap rows
            // (`update_summon_buff_arms`), so the debuff module's copy is not
            // dispatched (no double grant).
            let before = debuff_e.stat_life_max2;
            if apply_debuff_effect_arm(&mut debuff_e, buff, time, &debuff_ctx) {
                live_stat_life_max2 += debuff_e.stat_life_max2 - before;
                // c4477 — fold this arm's writes AT THIS SLOT (C# adds each
                // debuff stat inline in the chain): `:10132-10392`. The
                // Dryad's Ward `thorns` clamp is sequential across slots, so
                // carry the updated value into the cleared accumulator.
                fold_debuff(p, &debuff_e);
                debuff_e = DebuffEffects::default();
                debuff_e.thorns = p.thorns;
            }
        } else {
            // The status/misc blocks: per-slot accumulators (the arms delete /
            // pin the CURRENT slot, so the fold runs immediately). The contexts
            // borrow `p.owned_projectile_counts` live for the duration of the
            // arm call only (C# reads the array directly, no per-tick clone);
            // the borrow ends before `apply_*_slot` mutates `p`.
            let mut status_e = StatusEffects::default();
            let status_ctx = StatusEffectContext {
                owned_projectile_counts: &p.owned_projectile_counts,
                day_time: inputs.day_time,
                // `wolfAcc` (`Player.cs:2330`): the Moon Charm / Moon Shell /
                // Celestial Shell grant (`:15283-15290`/`:15235-15244`/`:15503-15512`,
                // W4-f12 gap 3). The equip pass arms it before this frame; the
                // `:25786` clear runs at the merman-derivation tail AFTER the buff
                // scan, so the flag is live here (the Werewolf 28 gate reads it).
                wolf_acc: p.wolf_acc,
                merman: p.merman,
                shimmer_wet: p.shimmer_wet,
                x: p.x,
                y: p.y,
                width: p.width as i32,
                height: p.height as i32,
                underworld_layer: underworld,
                solid3: inputs.solid3,
            };
            if apply_status_effect_arm(&mut status_e, &status_ctx, buff, time) {
                next = apply_status_slot(p, pool, &status_e, j);
            } else if MISC_DISPATCH.contains(&buff) {
                // The wave-D misc ids wave E / the inline match / the accessory
                // pass do NOT own: the DoT flag arms + Wet (103). The misc
                // module owns many other ids (pets/mounts/fed/flasks/Werewolf/
                // Shimmering/Tipsy) that are already live elsewhere -- they are
                // NOT dispatched here (no double grant). None of the dispatched
                // arms reads `projectiles` (only the undispached Crystal Leaf
                // 60 arm does; the status module owns its live pool walk), so
                // the context gets an empty slice with no pool snapshot.
                let mut misc_e = MiscEffects::default();
                let misc_ctx = MiscEffectContext {
                    owned_projectile_counts: &p.owned_projectile_counts,
                    projectiles: &[],
                    day_time: inputs.day_time,
                    // The misc module's 28 arm is NOT dispatched (the status module owns
                    // it), so this flag is read by no dispatched arm — kept faithful to
                    // the live field for the module's own witnesses.
                    wolf_acc: p.wolf_acc,
                    merman: p.merman,
                    held_item_type: inputs.held_item_type,
                    armor_head,
                    armor_body,
                    armor_legs,
                    lava_wet: p.lava_wet,
                    shimmer_wet: p.shimmer_wet,
                    x: p.x,
                    y: p.y,
                    width: p.width as i32,
                    height: p.height as i32,
                    direction: p.facing,
                    vy: p.vy,
                    underworld_layer: underworld,
                    solid3: inputs.solid3,
                };
                if apply_misc_effect_arm(&mut misc_e, &misc_ctx, &mut misc_rng, buff, time) {
                    next = apply_misc_slot(p, pool, &misc_e, j);
                }
            }
        }
        j = next.max(0) as usize;
    }

    // ---- fold the tick-level accumulators onto the live fields -----------
    fold_orb(p, &orb_e);
    fold_booster(p, &booster_e, &booster_s);
    fold_debuff(p, &debuff_e);

    // The frame TAILS (`:12121-12142`), AFTER the arm chain: the per-tick
    // hunger ladder, the luckPotion diff, the lavaOpacity fade. The luck diff
    // reads the POST-chain luckPotion (the `:10360-10377` arm may have set it).
    update_hunger_buffs_frame(&mut p.buffs, &mut frame_e, inputs.dont_starve, inputs.remix);
    let luck_ctx = FrameContext {
        luck_potion: p.luck_state.luck_potion,
        ..frame_ctx
    };
    luck_potion_diff_tail(&luck_ctx, &mut p.frame_state, &mut frame_e);
    lava_opacity_ladder(&frame_ctx, &mut p.frame_state);
    p.pending_frame_emotes.extend(frame_e.emotes.iter().copied());
    p.pending_hungry_sounds += frame_e.hungry_sounds;
    // `:12124`'s `luckNeedsSync` latch (the inline Kite arm at `:9999` sets
    // the same flag). Consumer chain: `Player::update_luck`'s tail (`:29288-29292`)
    // reads it, clears it and folds it into `pending_luck_sync`; the 134
    // `UpdatePlayerLuckFactors` body (`net.rs:3545+`) is sent from that latch
    // by `app/netglue.rs` (the a14-g27b-1 sender) -- this file only raises it.
    if frame_e.luck_needs_sync {
        p.luck_needs_sync = true;
    }
}

/// The ids the live passes own (`INLINE_OWNED` / `ACCESSORY_OWNED` /
/// `SUMMON_OWNED`, all kept sorted) via a binary search instead of three
/// linear `contains` scans per buff slot.
fn owned_by_live_pass(buff: i32) -> bool {
    INLINE_OWNED.binary_search(&buff).is_ok()
        || ACCESSORY_OWNED.binary_search(&buff).is_ok()
        || SUMMON_OWNED.binary_search(&buff).is_ok()
}

fn is_orb_id(buff: i32) -> bool {
    matches!(buff, 95..=97 | 170..=172 | 98..=100 | 176..=178 | 173..=175 | 179..=181)
}

/// A01-0033 — the DISPLAYED (effective) armor texture trio the fairy arm's
/// `head == 45 && body == 26 && legs == 25` check reads (`Player.cs:11357`).
/// `PlayerFrame` sets these from the social slots 10..12 when they define a
/// texture (`>= 0`), else the functional slots 0..2 (`:36103-36105`), then the
/// werewolf (38/21/20) and merman (39/22/21) look overrides (`:36233-36270`,
/// c4347) and the `OverrideHelmet` face drop (`:36310-36316`). Mirrors the
/// live accessory-pass computation (`buff_effects_accessory.rs` 27/101/102).
fn displayed_armor(p: &Player) -> (i32, i32, i32) {
    let slot_id = |kind: u16, f: fn(&crate::itemdata::ItemDef) -> i16| {
        crate::registry::get(kind).map_or(-1, f) as i32
    };
    let shown = |social: usize, functional: usize, f: fn(&crate::itemdata::ItemDef) -> i16| {
        let s = slot_id(p.equipped[social], f);
        if s >= 0 {
            s
        } else {
            slot_id(p.equipped[functional], f)
        }
    };
    let mut head = shown(10, 0, |d| d.head_slot);
    let mut body = shown(11, 1, |d| d.body_slot);
    let mut legs = shown(12, 2, |d| d.leg_slot);
    if (p.were_wolf || p.force_werewolf) && !p.hide_wolf {
        head = 38;
        body = 21;
        legs = 20;
    }
    if (p.merman || p.force_merman) && !p.hide_merman {
        head = 39;
        body = 22;
        legs = 21;
    }
    if head > 0
        && p.face > 0
        && (head != 287 || p.face != 23)
        && crate::id_tables::FACE_OVERRIDE_HELMET.contains(&(p.face as i32))
    {
        head = -1;
    }
    (head, body, legs)
}

/// `WorldGen.SolidTile3` (`WorldGen.cs:71226-71244`) — the Shimmering box scan's
/// solid predicate (`Player.cs:11886`). Shared by the frame pass and the
/// A01-0003 pre-tick delete precompute so both read the same world.
pub(crate) fn solid3_at(world: &World, x: i32, y: i32) -> bool {
    if x < 1 || x >= world.width - 1 || y < 1 || y >= world.height - 1 {
        return false;
    }
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && !t.inactive()
        && tr_core::tiledata::TILE_SOLID.has(t.kind)
        && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
}

/// A01-0003 — `Player.cs:11896-11900`: Shimmering (353) deletes via `DelBuff(j)`
/// with NO `j--` rescan, so the C# loop's `j++` skips the entry the compaction
/// moves into slot `j` this tick (no `:9948` decrement, no arm). The status arm
/// runs in the frame pass, AFTER the timer tick and the inline match, so
/// `player.rs` calls this at the timer head to precompute the skip with the
/// arm's own predicate. Returns the CURRENT `(slot, buff_type)` of the entry
/// the delete will compact into 353's slot — the next occupied slot `q` after
/// 353, which `DelBuff` moves to 353's slot. `None` when 353 is absent,
/// already skip-recorded, survives, the bar has a hole before 353 (the C#
/// `j++` then skips every hole-shifted entry at `<= j`; that rarer case is not
/// emulated), or the next occupied entry is slot 43 (never compacted).
pub(crate) fn shimmering_delete_skip(p: &Player, world: &World) -> Option<(usize, i32)> {
    let skip = p.wet_del_skipped.map(|(slot, _)| slot);
    for i in 0..MAX_BUFFS {
        // `:9942-9945` — the C# loop visits a slot only while buffTime > 0 at
        // loop entry (a 0/negative timer is marked -1 by the timer head and
        // skipped by the frame pass, so 353 would not delete this tick).
        if skip == Some(i) || p.buffs.buff_type[i] != 353 || p.buffs.buff_time[i] <= 0 {
            continue;
        }
        let solid3 = |x: i32, y: i32| solid3_at(world, x, y);
        let ctx = StatusEffectContext {
            owned_projectile_counts: &[],
            day_time: false,
            wolf_acc: false,
            merman: false,
            shimmer_wet: p.shimmer_wet,
            x: p.x,
            y: p.y,
            width: p.width as i32,
            height: p.height as i32,
            underworld_layer: (world.height - 200) as f32,
            solid3: &solid3,
        };
        let mut e = StatusEffects::default();
        if !apply_status_effect_arm(&mut e, &ctx, 353, p.buffs.buff_time[i])
            || !e.delete_buff
            || e.rescan_slot
        {
            continue;
        }
        // `DelBuff`'s occupied test (`buffs.rs::del_buff`, `Player.cs:5446-5465`).
        let occupied = |s: usize| p.buffs.buff_time[s] != 0 && p.buffs.buff_type[s] != 0;
        if (0..i).all(|s| occupied(s)) {
            // `del_buff` scans 0..MAX_BUFFS-1 only: an entry in slot 43 stays
            // there and the C# `j++` still reaches it (nothing skipped).
            if let Some(q) = (i + 1..MAX_BUFFS - 1).find(|&s| occupied(s)) {
                return Some((q, p.buffs.buff_type[q]));
            }
        }
        return None;
    }
    None
}

/// Apply one wave-E status arm's slot writes + fold its accumulator onto the
/// live fields. Returns the next slot index (the C# `j` after the arm + the
/// loop's `j++`): a Werewolf delete rescans (`j--`), a Shimmering delete
/// `continue`s (advance). The pet spawns ride the pool seam.
fn apply_status_slot(p: &mut Player, pool: &mut ProjectilePool, e: &StatusEffects, j: usize) -> i32 {
    if let Some(t) = e.buff_time_set {
        p.buffs.buff_time[j] = t;
    }
    // The pet flags are per-pet-projectile bools (`Player.pet_flags`).
    for &flag in &e.pet_flags {
        if let Some(proj) = status_pet_proj(flag) {
            p.pet_flags[usize::from(proj)] = true;
        }
    }
    // The pet spawn requests (`:11492` etc.) -- only when the owned count is 0
    // (the arm already gated). C# `NewProjectile` sets the projectile's
    // top-left from the passed position, so the position is the player's
    // CENTRE (`base.position + width/2, height/2`) -- not a centred sprite.
    for &proj in &e.pet_spawns {
        let cx = p.x + p.width * 0.5;
        let cy = p.y + p.height * 0.5;
        // H2-7 — the `SetDefaults` row when one exists (the 226 CrystalLeaf
        // needs its 22×42 box + aiStyle 42); c4478 — the 13 late-pet kinds
        // (127/200/208/209/210/236/268/269/314/319/324/398/499) now have their
        // own `proj_data` rows too (`Projectile.cs:2190-2199`, `:2896-2915`,
        // `:2996-3025`, `:3209-3218`, `:3572-3591`, `:4101-4110`, `:4154-4163`,
        // `:4206-4215`, `:4826-4835`, `:5462-5471`), so the rowless fallback is
        // only the last-resort stock 6×6 box. `spawn_pet_at_center` handles
        // both paths with the same centre -> top-left conversion.
        spawn_pet_at_center(pool, proj, cx, cy);
    }
    if e.crystal_leaf_dedupe {
        // `:11738-11748`: kill every owned 226 beyond the first.
        let mut seen = false;
        for i in 0..pool.slots().len() {
            let (active, owner, kind) = {
                let s = &pool.slots()[i];
                (s.active, s.owner, s.kind)
            };
            if active && owner == 0 && kind == 226 {
                if seen {
                    pool.kill(i);
                }
                seen = true;
            }
        }
    }
    if e.fall_start_set.is_some() {
        // `:11863` Shimmering's `fallStart` reset. The C# writes `fallStart`
        // ONLY; `reset_fall_damage` writes `fallStart2` too, so the second
        // field is restored around the call to keep that mechanic intact.
        let fall_start2 = p.fall_start2;
        p.reset_fall_damage();
        p.fall_start2 = fall_start2;
    }
    // The status flags.
    p.blackout |= e.blackout;
    p.dripping_sparkle_slime |= e.dripping_sparkle_slime;
    p.shimmering |= e.shimmering;
    p.frozen |= e.frozen;
    p.headcovered |= e.headcovered;
    p.bleed |= e.bleed;
    // `:11906-11909` — buff 164 (`vortexDebuff`) sets the `Player.vortexDebuff`
    // field, cleared by `ResetEffects` (`:18839`) and read by the wet statics
    // rebase's gravity pin (`:24612-24615`).
    p.vortex_debuff |= e.vortex_debuff;
    p.wind_pushed |= e.wind_pushed;
    p.withered_armor |= e.withered_armor;
    p.withered_weapon |= e.withered_weapon;
    p.slow_ogre_spit |= e.slow_ogre_spit;
    p.parry_damage_buff |= e.parry_damage_buff;
    p.moon_leech |= e.moon_leech;
    p.defended_by_paladin |= e.defended_by_paladin;
    p.were_wolf |= e.were_wolf;
    p.hungry |= e.hungry;
    p.starving |= e.starving;
    p.hearty_meal |= e.hearty_meal;
    // The stat adds (per-slot, summed like the C# chain).
    p.stat_defense += e.stat_defense;
    p.melee_crit += e.melee_crit;
    p.ranged_crit += e.ranged_crit;
    p.magic_crit += e.magic_crit;
    p.melee_damage += e.melee_damage;
    p.ranged_damage += e.ranged_damage;
    p.magic_damage += e.magic_damage;
    p.minion_damage += e.minion_damage;
    p.minion_kb += e.minion_kb;
    p.melee_speed_bonus += e.melee_speed;
    p.move_speed += e.move_speed;
    p.pick_speed_bonus -= e.pick_speed; // the positive-bonus convention
    p.buff_life_regen += e.life_regen;
    // The slot delete + rescan semantics.
    if e.delete_buff {
        p.buffs.del_buff(j);
        p.shift_wet_del_skipped(j); // A01-0030 — later slots shifted left
        if e.rescan_slot {
            return j as i32; // Werewolf's `j--` + the loop's `j++` -> rescan
        }
        // A01-0003 — `Player.cs:11898` `DelBuff(j)` without `j--`: the loop's
        // `j++` steps past the entry the compaction moved into slot `j`, so
        // it takes no arm this tick. Record it at its post-delete slot for the
        // accessory pass / `holding()` (the timer and inline passes were
        // covered by the pre-tick `shimmering_delete_skip` record at its
        // pre-delete slot, whose buff type is this same compacted entry).
        let shifted = p.buffs.buff_type[j];
        if shifted > 0
            && (p.wet_del_skipped.is_none()
                || matches!(p.wet_del_skipped, Some((_, ty)) if ty == shifted))
        {
            p.wet_del_skipped = Some((j, shifted));
        }
        return j as i32 + 1; // Shimmering's `continue` -> advance
    }
    j as i32 + 1
}

/// `Projectile.NewProjectile` pet spawn at a CENTRE point (`Projectile.cs:
/// 10943-10944`): `X`/`Y` is the projectile centre, so the stored top-left is
/// `(X - width/2, Y - height/2)`. Uses the `proj_data` `SetDefaults` row when
/// one exists; a rowless kind keeps the stock 6×6 `Projectile::default()` box
/// (`projectile.rs::SIZE` = 6.0) centred the same way instead of passing the
/// bare centre as the top-left (c4478/c4479/c4480). Both branches subtract
/// half the box, so the centre conversion is consistent.
fn spawn_pet_at_center(pool: &mut ProjectilePool, proj: u16, cx: f32, cy: f32) {
    if let Some(data) = crate::projectile::proj_data(proj) {
        pool.spawn_with_data(
            proj,
            cx - data.w as f32 * 0.5,
            cy - data.h as f32 * 0.5,
            0.0,
            0.0,
            0,
            0.0,
        );
    } else {
        pool.spawn(
            proj,
            0,
            glam::Vec2::new(cx - 3.0, cy - 3.0),
            glam::Vec2::ZERO,
            0,
            0.0,
            false,
        );
    }
}

/// The wave-E pet flag name -> pet projectile id (the `STATUS_PET_ARMS` rows).
fn status_pet_proj(flag: &str) -> Option<u16> {
    crate::buff_effects_status::STATUS_PET_ARMS
        .iter()
        .find(|a| a.flag == flag)
        .map(|a| a.proj)
        .or(match flag {
            "crystalLeaf" => Some(226),
            _ => None,
        })
}

/// Apply one wave-D misc arm's slot writes + fold its accumulator. This pass
/// dispatches ONLY the DoT flag arms (`MISC_DISPATCH`), so the fold covers
/// exactly those writes. Returns the next slot index (no delete in this set).
fn apply_misc_slot(p: &mut Player, _pool: &mut ProjectilePool, e: &MiscEffects, j: usize) -> i32 {
    if let Some(t) = e.buff_time_set {
        p.buffs.buff_time[j] = t;
    }
    // The DoT / status flags (`:11782-11858`).
    p.venom |= e.venom;
    p.chlorophyte_spore |= e.chlorophyte_spore;
    p.poisoned |= e.poisoned;
    p.on_fire |= e.on_fire;
    p.dripping |= e.dripping;
    p.dripping_slime |= e.dripping_slime;
    p.burned |= e.burned;
    p.suffocating |= e.suffocating;
    p.on_fire2 |= e.on_fire2;
    p.on_fire3 |= e.on_fire3;
    p.on_frost_burn |= e.on_frost_burn;
    p.on_frost_burn2 |= e.on_frost_burn2;
    if e.delete_buff {
        p.buffs.del_buff(j);
        p.shift_wet_del_skipped(j); // A01-0030 — later slots shifted left
        // A01-0003 — the non-rescan `DelBuff(j)` + `j++` skips the compacted
        // entry (same record as `apply_status_slot`).
        let shifted = p.buffs.buff_type[j];
        if shifted > 0
            && (p.wet_del_skipped.is_none()
                || matches!(p.wet_del_skipped, Some((_, ty)) if ty == shifted))
        {
            p.wet_del_skipped = Some((j, shifted));
        }
        return j as i32 + 1;
    }
    j as i32 + 1
}

fn fold_orb(p: &mut Player, e: &OrbEffects) {
    p.beetle_buff |= e.beetle_buff;
    p.melee_damage += e.melee_damage;
    p.melee_speed_bonus += e.melee_speed;
    p.ranged_damage += e.ranged_damage;
    p.magic_damage += e.magic_damage;
    p.minion_damage += e.minion_damage;
    p.buff_life_regen += e.life_regen;
    // F4-5 — the nebula tier bridge: the g27 writer stores the tiers on
    // `orb_scan` (zeroed in `ResetEffects`); the `Player` fields the regen /
    // mana consumers read are the ASSIGN copies the C# scan writes
    // (`Player.cs:10519-10536`, helper `:12145-12155`). The `0.15 * level`
    // damage add is `e` above.
    p.nebula_level_mana = p.orb_scan.nebula_level_mana;
    p.nebula_level_life = p.orb_scan.nebula_level_life;
    p.nebula_level_damage = p.orb_scan.nebula_level_damage;
    // The scan's `beetleOrbs`/`solarShields` ASSIGNs (`Player.cs:10440`,
    // `:10475`, `:10505`) — the `Player` fields the armor-set machines and
    // `Hurt`/`ConsumeSolarFlare` read.
    p.beetle_orbs = p.orb_scan.beetle_orbs;
    p.solar_shields = p.orb_scan.solar_shields;
}

fn fold_booster(p: &mut Player, e: &BoosterEffects, s: &BoosterState) {
    p.beetle_buff |= e.beetle_buff;
    p.ice_barrier |= e.ice_barrier;
    p.mana_heat += e.mana_heat;
    p.melee_damage += e.melee_damage;
    p.melee_speed_bonus += e.melee_speed;
    p.ranged_damage += e.ranged_damage;
    p.magic_damage += e.magic_damage;
    p.minion_damage += e.minion_damage;
    p.buff_life_regen += e.life_regen;
    p.endurance += e.endurance;
    p.melee_crit += e.melee_crit;
    p.ranged_crit += e.ranged_crit;
    p.magic_crit += e.magic_crit;
    // F609 c0510 — Sugar Rush 192's `move_speed` is taken at its own slot in
    // the loop (`buff == 192` branch), never folded here. `pick_speed` holds
    // the signed C# delta (`:10012` `pickSpeed -= 0.2f`); subtracting it
    // from `pick_speed_bonus` yields the positive bonus.
    p.pick_speed_bonus -= e.pick_speed;
    if let Some(d) = e.latest_mana_potion_duration_set {
        p.latest_mana_potion_duration = d;
    }
    p.ice_barrier_frame_counter = s.ice_barrier_frame_counter;
    p.ice_barrier_frame = s.ice_barrier_frame;
}

fn fold_debuff(p: &mut Player, e: &DebuffEffects) {
    p.chilled |= e.chilled;
    p.frozen |= e.frozen;
    p.stoned |= e.stoned;
    p.ichor |= e.ichor;
    p.broken_armor |= e.broken_armor;
    p.honey |= e.honey;
    p.shadow_dodge |= e.shadow_dodge;
    p.ammo_box |= e.ammo_box;
    p.palladium_regen |= e.palladium_regen;
    p.has_titanium_storm_buff |= e.has_titanium_storm_buff;
    p.chaos_state |= e.chaos_state;
    p.accelerate_poisons |= e.accelerate_poisons;
    p.blue_lightning |= e.blue_lightning;
    p.red_lightning |= e.red_lightning;
    p.cool_whip_buff |= e.cool_whip_buff;
    p.cob_whip_buff |= e.cob_whip_buff;
    p.life_magnet |= e.life_magnet;
    p.calmed |= e.calmed;
    p.sonar_potion |= e.sonar_potion;
    p.crate_potion |= e.crate_potion;
    p.kb_buff |= e.kb_buff;
    p.ignore_water |= e.ignore_water;
    p.acc_flipper |= e.acc_flipper;
    p.buffs.dead_cells_potion_station |= e.dead_cells_potion_station;
    p.danger_sense |= e.danger_sense;
    p.ammo_potion |= e.ammo_potion;
    p.life_force |= e.life_force;
    p.inferno |= e.inferno;
    p.love_struck |= e.love_struck;
    p.luck_state.stinky |= e.stinky;
    p.buffs.resist_cold |= e.resist_cold;
    p.dryad_ward |= e.dryad_ward;
    p.electrified |= e.electrified;
    // The stat adds.
    p.stat_defense += e.stat_defense;
    p.stat_life_max2 += e.stat_life_max2;
    p.summoner_weapon_speed_bonus += e.summoner_weapon_speed_bonus;
    p.move_speed += e.move_speed as f32;
    p.pick_speed_bonus -= e.pick_speed;
    p.fishing_skill += e.fishing_skill;
    p.tile_speed_bonus += e.tile_speed;
    p.wall_speed_bonus += e.wall_speed;
    p.block_range += e.block_range;
    p.max_minions += e.max_minions;
    p.max_turrets += e.max_turrets;
    p.endurance += e.endurance;
    p.melee_crit += e.melee_crit;
    p.ranged_crit += e.ranged_crit;
    p.magic_crit += e.magic_crit;
    p.melee_damage += e.melee_damage;
    p.ranged_damage += e.ranged_damage;
    p.magic_damage += e.magic_damage;
    p.minion_damage += e.minion_damage;
    p.buff_life_regen += e.life_regen;
    p.thorns = e.thorns;
    if e.luck_potion > 0 {
        p.luck_state.luck_potion = e.luck_potion as u8;
    }
    // The Inferno/Electrified lights ride the entity-light feed (player_lights
    // already reads the buffs); the aura damage scan is deferred (world roster).
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::World;

    fn world() -> World {
        World::new("t".into(), 64, 800)
    }

    fn player() -> Player {
        Player::spawn(&world())
    }

    fn inputs() -> BuffFrameInputs<'static> {
        static NO_SOLID: fn(i32, i32) -> bool = |_, _| false;
        BuffFrameInputs {
            day_time: true,
            dont_starve: false,
            remix: false,
            solid3: &NO_SOLID,
            held_item_type: 0,
        }
    }

    fn run(p: &mut Player, pool: &mut ProjectilePool) {
        let w = world();
        update_buff_frame(p, pool, &w, &inputs());
    }

    // ---- the keep-one orb routing ----------------------------------------

    #[test]
    fn w4_f12_orb_ids_route_to_the_canonical_module() {
        // The 18 orb ids are dispatched to `apply_orb_arm` (keep-one): with
        // the set flags false (the armor-set lane unported) the arms zero +
        // delete exactly like the C# without the set (`:10441-10446`).
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(95, 5);
        run(&mut p, &mut pool);
        assert_eq!(p.orb_scan.beetle_orbs, 0, "the gate failure zeroes the orbs");
        assert!(p.buffs.find_buff_index(95).is_none(), "the buff is deleted");
        assert!(!p.beetle_buff, "no set -> no beetleBuff flag");
    }

    #[test]
    fn w4_f12_final_g27_the_orb_set_is_exclusive_and_canonical() {
        // The W4-f12 final g27 cross-verify (origin/task/W4-g27-orb-keep-one-prep
        // tip 1cd7ac367): `buff_effects_orbs.rs` is BYTE-IDENTICAL between
        // the two branches (`git diff HEAD origin/... -- buff_effects_orbs.rs`
        // empty), so `apply_orb_arm`'s shape is still canonical — the d73
        // arm core (adjusted-j double-delete quirk, Might stats before the
        // gate) + the c17 ResetEffects zero-seeding + the c16/d74 request
        // view. This witness pins the ROUTING exclusivity on our side: the
        // 18 orb ids are exactly the six 3-id bands, none of them sits in
        // an ownership set (so the chain reaches `is_orb_id`), and no
        // non-orb id sneaks into the bands.
        let orb_ids: Vec<i32> = (95..=100).chain(170..=181).collect();
        assert_eq!(orb_ids.len(), 18);
        for &b in &orb_ids {
            assert!(is_orb_id(b), "orb {b} routes to apply_orb_arm");
            assert!(!INLINE_OWNED.contains(&b), "orb {b} not inline-owned");
            assert!(!ACCESSORY_OWNED.contains(&b), "orb {b} not accessory-owned");
            assert!(!SUMMON_OWNED.contains(&b), "orb {b} not summon-owned");
            assert!(!DEBUFF_DISPATCH.contains(&b), "orb {b} not debuff-dispatched");
            assert!(!MISC_DISPATCH.contains(&b), "orb {b} not misc-dispatched");
            // The d73 non-orb lane (192/321/396/62) never overlaps the orbs.
            assert!(!matches!(b, 192 | 321 | 396 | 62));
        }
        // The bands' boundaries: the ids just outside are NOT orbs.
        for b in [94, 101, 169, 182] {
            assert!(!is_orb_id(b), "{b} is outside the orb bands");
        }
        // The nebula-twin contract (research/W4-f12-sweep-census.md): the
        // ONE writer is `nebula_buffs` inside `apply_orb_arm` writing
        // `OrbScanState.nebula_level_mana` (base 176); the f49 regen read
        // side binds to that field at the merge — no second dispatch here.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.buff_type[0] = 177; // Nebula Mana tier 2
        p.buffs.buff_time[0] = 3600;
        run(&mut p, &mut pool);
        assert_eq!(p.orb_scan.nebula_level_mana, 2, "level = 1 + 177 - 176");
        assert_eq!(p.buffs.buff_type[0], 177, "no step-down above time 2");
    }

    /// W4-f12 closeout item 1 — the f49 R3 bridge hunk (research/
    /// W4-f12-closeout.md): f49's tip 6c0ee2aa2 still carries its three scan
    /// arms, so the merge hunk is PUBLISHED, not applied (the Player field
    /// exists only on their tree). This witness pins the hunk's premise:
    /// `OrbScanState.nebula_level_mana` is ASSIGN-shaped — the per-tick
    /// reset + `nebula_buffs`'s `:12148` derivation mean a buff-less frame
    /// leaves 0 (a `p.nebula_level_mana = p.orb_scan.nebula_level_mana`
    /// bridge can never carry a stale tier), and ONE dispatch steps the
    /// time-2 edge exactly once.
    #[test]
    fn w4_f12_closeout_orb_scan_is_assign_shaped() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.buff_type[0] = 177; // Nebula Mana tier 2
        p.buffs.buff_time[0] = 2;
        run(&mut p, &mut pool);
        assert_eq!(p.orb_scan.nebula_level_mana, 1, "the ONE step-down");
        assert_eq!(p.buffs.buff_type[0], 176, "tier 1 after the step");
        assert_eq!(p.buffs.buff_time[0], 480, "re-armed once (:12153)");
        // The next tick: the head reset (player.rs `orb_scan.reset_effects`)
        // + no buff in the bar -> the assign-derivation leaves 0.
        p.buffs.del_buff(0);
        p.orb_scan.reset_effects();
        run(&mut p, &mut pool);
        assert_eq!(p.orb_scan.nebula_level_mana, 0, "no stale tier survives");
    }

    /// W4-f12 SEAL item 2 — the f49-mana-seal bridge FINAL shape. f49's R3
    /// EXECUTED (8eb20d8b, their SEALED tip 0d1f941af): the three scan arms
    /// + helper are DELETED, `Player::fold_orb_nebula_bridge(mana, life,
    /// damage)` (their player.rs:3547-3551) is the ASSIGN stub this fold
    /// calls at the merge, and `update_survival` is LIFTED to the seam
    /// AFTER this pass (their world_sim/player.rs:1204). The SEAL ruling
    /// (research/28g-buff-family-seal.md item 2): bridge ALL THREE via the
    /// stub — `p.fold_orb_nebula_bridge(p.orb_scan.nebula_level_mana,
    /// p.orb_scan.nebula_level_life, p.orb_scan.nebula_level_damage)`
    /// after the `beetle_buff |=` line (their RT1 both-forms note; the
    /// three field reads evaluate before the `&mut p` call — borrow-clean).
    /// This witness pins the scan-side premise on THIS tree: all three
    /// tiers are ASSIGN-derived (`:12148`), the time-2 edge steps ONCE per
    /// family, and the head reset + buff-less frame leaves all three 0 (a
    /// stale tier cannot cross the bridge).
    #[test]
    fn w4_f12_seal_bridge_scan_tiers_are_assign_shaped_for_the_f49_stub() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        // One slot per nebula family, tier 2 at the step-down edge.
        p.buffs.buff_type[0] = 177; // mana tier 2
        p.buffs.buff_time[0] = 2;
        p.buffs.buff_type[1] = 174; // life tier 2
        p.buffs.buff_time[1] = 2;
        p.buffs.buff_type[2] = 180; // damage tier 2
        p.buffs.buff_time[2] = 2;
        run(&mut p, &mut pool);
        assert_eq!(p.orb_scan.nebula_level_mana, 1, "the ONE mana step");
        assert_eq!(p.orb_scan.nebula_level_life, 1, "the ONE life step");
        assert_eq!(p.orb_scan.nebula_level_damage, 1, "the ONE damage step");
        assert_eq!(p.buffs.buff_type[0], 176);
        assert_eq!(p.buffs.buff_type[1], 173);
        assert_eq!(p.buffs.buff_type[2], 179);
        for j in 0..3 {
            assert_eq!(p.buffs.buff_time[j], 480, "re-armed once (:12153)");
        }
        // The regen feed the bridge rides beside: the Life tier-1 add is
        // +6 (`:10526`), folded onto `buff_life_regen` — the extra_regen
        // sum (player.rs:11492) carries it to the LIFTED regen read.
        assert_eq!(p.buff_life_regen, 6, "the Life regen add lands once");
        // The next tick: head reset + empty bar -> all three scan tiers 0
        // (the stub's three ASSIGNs can never carry a stale tier).
        p.orb_scan.reset_effects();
        for j in (0..3).rev() {
            p.buffs.del_buff(j);
        }
        run(&mut p, &mut pool);
        assert_eq!(p.orb_scan.nebula_level_mana, 0);
        assert_eq!(p.orb_scan.nebula_level_life, 0);
        assert_eq!(p.orb_scan.nebula_level_damage, 0);
    }

    #[test]
    fn w4_f12_nebula_life_steps_down_and_adds_regen() {
        // `:10523-10527` + `:12145-12155`: tier 2 at time 2 steps to tier 1,
        // re-arms at 480, +6 regen (the canonical module's arm core).
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.buff_type[0] = 174;
        p.buffs.buff_time[0] = 2;
        run(&mut p, &mut pool);
        assert_eq!(p.buffs.buff_type[0], 173, "the tier step-down");
        assert_eq!(p.buffs.buff_time[0], 480);
        assert_eq!(p.orb_scan.nebula_level_life, 1);
        assert_eq!(p.buff_life_regen, 6, "the Nebula Life regen add");
    }

    // ---- the booster stragglers / Mana Heat / Ice Barrier ----------------

    #[test]
    fn w4_f12_sugar_rush_pick_and_move() {
        // `:10010-10014`: pickSpeed -= 0.2 (signed C# delta; fold_booster
        // subtracts it -> pick_speed_bonus +0.2), moveSpeed += 0.2.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let base_move = p.move_speed;
        p.buffs.add_buff(192, 100);
        run(&mut p, &mut pool);
        assert!((p.pick_speed_bonus - 0.2).abs() < 1e-6);
        assert!((p.move_speed - (base_move + 0.2)).abs() < 1e-6);
    }

    #[test]
    fn w4_f12_brain_buff_crits_and_minion_damage() {
        // `:10015-10022`: +10 melee/ranged/magic crit, minionDamage += 0.1.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let base_minion = p.minion_damage;
        p.buffs.add_buff(321, 240);
        run(&mut p, &mut pool);
        assert_eq!(p.melee_crit, 4 + 10);
        assert_eq!(p.ranged_crit, 4 + 10);
        assert_eq!(p.magic_crit, 4 + 10);
        assert!((p.minion_damage - (base_minion + 0.1)).abs() < 1e-6);
    }

    #[test]
    fn w4_f12_mana_heat_decays_the_bonus() {
        // `:10403-10416`: bonus 0.2, duration 120, time 60 -> manaHeat += 0.1.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.latest_mana_potion_damage_bonus = 0.2;
        p.latest_mana_potion_duration = 120.0;
        p.buffs.buff_type[0] = 396;
        p.buffs.buff_time[0] = 60;
        run(&mut p, &mut pool);
        assert!((p.mana_heat - 1.1).abs() < 1e-6, "the 1f base + 0.1");
    }

    #[test]
    fn w4_f12_ice_barrier_whole_arm_below_half_life() {
        // `:10537-10560`: at/below half life the flag + endurance +0.25 + the
        // frame advance; the inline endurance half is folded out (keep-one).
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.stat_life_max2 = p.max_hp; // the ResetEffects rebase (the direct call skips it)
        p.hp = p.max_hp / 2;
        p.buffs.add_buff(62, 600);
        run(&mut p, &mut pool);
        assert!(p.ice_barrier, "the flag arms");
        assert!((p.endurance - 0.25).abs() < 1e-6, "the endurance half, ONCE");
        assert_eq!(p.ice_barrier_frame_counter, 1, "the frame counter advances");
    }

    #[test]
    fn w4_f12_ice_barrier_above_half_life_deletes_and_rescans() {
        // `:10557-10558`: above half life DelBuff(j); j-- (the slot rescans).
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.stat_life_max2 = p.max_hp; // the ResetEffects rebase (the direct call skips it)
        p.hp = p.max_hp;
        p.buffs.add_buff(62, 600);
        run(&mut p, &mut pool);
        assert!(p.buffs.find_buff_index(62).is_none(), "the buff dies");
        assert!(!p.ice_barrier);
    }

    /// W4-f12 closeout item 2 — the buff-ANIMATION census (research/
    /// W4-f12-closeout.md): `Main.buffFrame`/`buffFrameCounter` DO NOT EXIST
    /// in the C# — `Main.DrawBuffIcon` (`Main.cs:44452`) draws the FULL
    /// `Buff_<id>` sheet (`:44460`), all 400 icons static. The ONE buff-driven
    /// frame animation is the Ice Barrier BODY overlay (62): `:10544-10553` steps
    /// the counter every tick, the frame advances on tick 3 (counter++
    /// BEFORE the >2 check), 12 frames wrap; the pair PERSISTS across ticks
    /// (no ResetEffects clear — only the `iceBarrier` flag resets) and the
    /// arm pauses above half life (the delete arm never touches the pair).
    /// Consumer: `PlayerDrawLayers.DrawPlayer_35_IceBarrier`
    /// (`PlayerDrawLayers.cs:4040-4049`, `new Rectangle(0, num *
    /// drawPlayer.iceBarrierFrame, ...)` at `:4046`) — the player-draw
    /// layer, unported (recorded remainder). This witness pins the sim
    /// half across wiring frames.
    #[test]
    fn w4_f12_closeout_ice_frame_persists_and_cycles_across_ticks() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.stat_life_max2 = p.max_hp;
        p.hp = p.max_hp / 2;
        p.buffs.add_buff(62, 600);
        // 36 below-half ticks: counter steps each tick, frame++ on tick 3,
        // 12 frames * 3 ticks = 36 -> frame wraps to 0, counter back to 0.
        for _ in 0..36 {
            run(&mut p, &mut pool);
        }
        assert_eq!(p.ice_barrier_frame, 0, "12 frames wrap (:10547-10552)");
        assert_eq!(p.ice_barrier_frame_counter, 0);
        // Tick 37: the pair persisted (seeded from the live fields) — the
        // counter resumes at 1, NOT reset by the frame head.
        run(&mut p, &mut pool);
        assert_eq!(p.ice_barrier_frame_counter, 1);
        assert_eq!(p.ice_barrier_frame, 0);
        // Above half life the arm deletes the buff and the pair FREEZES
        // (the C# else-arm never touches the counters).
        p.hp = p.max_hp;
        let (f, c) = (p.ice_barrier_frame, p.ice_barrier_frame_counter);
        run(&mut p, &mut pool);
        assert!(p.buffs.find_buff_index(62).is_none(), "the delete arm");
        assert_eq!((p.ice_barrier_frame, p.ice_barrier_frame_counter), (f, c));
    }

    // ---- the debuff block -------------------------------------------------

    /// W4-f12 closeout item 4 — the FINAL keep-one re-sweep vs the landed
    /// tips (research/W4-f12-closeout.md): f50 (ff56e6e51) adds an INLINE
    /// Panic-63 `move_speed += 1.0` reader in `player.rs`' effect match
    /// while OUR wiring owns 63 through its per-slot `buff == 63` branch
    /// (`buff_frame_wiring.rs`, the same `:10205-10208` write). The
    /// `buff_effects.rs:162` arm (after the witness comment block at
    /// 157-161) is WITNESS ONLY and is not in `DEBUFF_DISPATCH`; `buff_effects.rs:149`
    /// is the 399 blue_lightning arm. Merged as-is
    /// that would be +2 moveSpeed per tick — a NEW dup-grant, the sweep's 321
    /// pattern recurring. Keep-one ruling: the wiring's SLOT arm is canonical
    /// (this witness pins the single +1); f50's inline copy folds out at
    /// the merge (their hurt-head GRANT `AddBuff(63, 480)` stays theirs).
    /// Drain `a08-be01-2`: the arm moved out of the deferred `fold_debuff`
    /// into the per-slot chain (`Player.cs:10205-10208` sits between 59 and
    /// 104), so the Sunflower 146 multiply sees it in slot order.
    #[test]
    fn w4_f12_closeout_panic_63_grants_move_speed_once_through_the_wiring() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let base = p.move_speed;
        p.buffs.add_buff(63, 480);
        run(&mut p, &mut pool);
        assert!(
            (p.move_speed - (base + 1.0)).abs() < 1e-6,
            "ONE +1 (:10205-10208) — an inline twin would make it +2"
        );
        assert!(!DEBUFF_DISPATCH.contains(&63), "the slot arm owns the read");
        assert!(!INLINE_OWNED.contains(&63), "not inline-owned on this tree");
    }

    /// Drain `a08-be01-2` — Panic (63) is added at its slot, BEFORE the
    /// Sunflower (146) multiplier when it holds an earlier slot:
    /// `(m + 1 + 0.1) * 1.1` (`Player.cs:10207`, then `:11076-11077`), not
    /// the deferred fold's `(m + 0.1) * 1.1 + 1`.
    #[test]
    fn a08_be01_2_panic_add_precedes_the_sunflower_multiply_in_slot_order() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let base = p.move_speed;
        p.buffs.add_buff(63, 480); // slot 0 — the earlier slot
        p.buffs.add_buff(146, 480); // slot 1 — Sunflower
        run(&mut p, &mut pool);
        let expect = (base + 1.0 + 0.1) * 1.1;
        assert!(
            (p.move_speed - expect).abs() < 1e-5,
            "(m + 1 + 0.1) * 1.1 = {expect}, got {}",
            p.move_speed
        );
    }

    /// W4-f12 SEAL item 3 — Panic-63 canonical, the dispatch-keeper pin
    /// against BOTH third copies. The seal census re-read the two tips:
    /// f50 SEALED 51eefdf84 (player.rs blob 156fc3fec unchanged since
    /// 18eeb4f44 — the inline row :7168 + comment :7165-7167) and f48
    /// e5b66bb06 (blob 2120682ca — the inline row :6834 + comment
    /// :6829-6833, the THIRD copy f50's closeout sub-receipt found at
    /// 69d499c6b). BOTH fold out at the merge; this wiring's per-slot 63
    /// arm (`Player.cs:10205-10208`, the `moveSpeed++`) is the ONE reader
    /// — drain `a08-be01-2` moved it from `DEBUFF_DISPATCH`/`fold_debuff`
    /// into the slot loop so the Sunflower 146 multiply sees it in order.
    /// The beetle/solar ladder ids 95-100/170-172 likewise route ONLY to
    /// g27 `apply_orb_arm` — f50's `rederive_beetle_solar_buffs`
    /// (:4726-4828 at their tip) drops wholesale, the machines stay (the
    /// seal doc's drop-hunk table).
    #[test]
    fn w4_f12_seal_panic_63_and_the_ladder_keep_one_dispatch_owner() {
        // 63: no dispatch SET owns it — the slot arm does (one +1).
        assert!(!DEBUFF_DISPATCH.contains(&63), "the slot arm owns the reader");
        assert!(!INLINE_OWNED.contains(&63));
        assert!(!ACCESSORY_OWNED.contains(&63));
        assert!(!SUMMON_OWNED.contains(&63));
        assert!(!MISC_DISPATCH.contains(&63));
        assert!(!is_orb_id(63));
        assert!(!matches!(63, 192 | 321 | 396 | 62), "not a d73 booster id");
        // The 9 beetle/solar ladder ids: g27-only (the rederive copy drops).
        for b in (95..=100).chain(170..=172) {
            assert!(is_orb_id(b), "orb {b} routes to apply_orb_arm");
            assert!(!INLINE_OWNED.contains(&b));
            assert!(!ACCESSORY_OWNED.contains(&b));
            assert!(!SUMMON_OWNED.contains(&b));
            assert!(!DEBUFF_DISPATCH.contains(&b));
            assert!(!MISC_DISPATCH.contains(&b));
        }
        // The single +1 through the wiring (an inline twin would make +2).
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let base = p.move_speed;
        p.buffs.add_buff(63, 480);
        run(&mut p, &mut pool);
        assert!((p.move_speed - (base + 1.0)).abs() < 1e-6, "ONE moveSpeed++");
    }

    #[test]
    fn w4_f12_lifeforce_raises_stat_life_max2() {
        // `:10272-10276`: statLifeMax2 += statLifeMax / 5 / 20 * 20.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let base = p.stat_life_max2;
        p.buffs.add_buff(113, 600);
        run(&mut p, &mut pool);
        assert!(p.life_force);
        assert_eq!(p.stat_life_max2, base + p.max_hp / 5 / 20 * 20);
    }

    #[test]
    fn w4_f12_rage_adds_crit_to_three_classes() {
        // `:10281-10286`: +10 melee/ranged/magic crit (NOT minion).
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(115, 600);
        run(&mut p, &mut pool);
        assert_eq!(p.melee_crit, 4 + 10);
        assert_eq!(p.ranged_crit, 4 + 10);
        assert_eq!(p.magic_crit, 4 + 10);
    }

    /// W4-f12 sweep gap 2 — Stoned (156, `:10132-10135`) joins
    /// DEBUFF_DISPATCH: the module's arm existed but no dispatch set carried
    /// the id, so `Player.stoned` never armed (the `CCed` readers only saw
    /// the raw slot). One grant: the inline match has no 156 arm.
    #[test]
    fn w4_f12_sweep_stoned_dispatches_through_the_debuff_lane() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(156, 600);
        run(&mut p, &mut pool);
        assert!(p.stoned, "the flag arms through the wave-B fold");
        assert!(p.buffs.find_buff_index(156).is_some(), "the buff stays");
    }

    // ---- the status block -------------------------------------------------

    #[test]
    fn w4_f12_hungry_subtracts_the_fed_block() {
        // `:12054-12068`: Hungry (333) subtracts the fed-tier stat block.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(333, 600);
        run(&mut p, &mut pool);
        assert!(p.hungry);
        assert_eq!(p.stat_defense, -2);
        assert_eq!(p.melee_crit, 4 - 2);
    }

    #[test]
    fn w4_f12_werewolf_day_deletes_and_rescans() {
        // `:11968-11985`: dayTime -> the buff dies AND the slot rescans.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(28, 60);
        run(&mut p, &mut pool); // inputs().day_time = true
        assert!(p.buffs.find_buff_index(28).is_none(), "the day gate deletes");
        assert!(!p.were_wolf);
    }

    #[test]
    fn w4_f12_late_pet_pins_and_spawns() {
        // `:11481-11494`: Black Cat (84) pins 18000, sets the flag, spawns 319
        // when the owned count is 0.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(84, 600);
        run(&mut p, &mut pool);
        let i = p.buffs.find_buff_index(84).unwrap();
        assert_eq!(p.buffs.buff_time[i], 18000, "the pet pin");
        assert!(p.pet_flags[319], "the blackCat flag");
        let s = pool
            .slots()
            .iter()
            .find(|s| s.active && s.kind == 319)
            .expect("Black Cat spawned");
        // c4478/c4479/c4480 — the 319 `SetDefaults` row (`Projectile.cs:
        // 4154-4163`): 36x30, aiStyle 26, penetrate -1, timeLeft *= 5,
        // netImportant, and the box centred on the player centre
        // (`Projectile.cs:10943-10944`), not the bare centre as top-left.
        assert_eq!((s.w, s.h), (36.0, 30.0), "`:4156-4157`");
        assert_eq!(s.time_left, 18000, "timeLeft *= 5 (`:4162`)");
        assert_eq!(s.penetrate, -1, "`:4160`");
        assert!(s.net_important, "`:4155`");
        let cx = p.x + p.width * 0.5;
        let cy = p.y + p.height * 0.5;
        assert!(
            (s.pos.x - (cx - 18.0)).abs() < 1e-3 && (s.pos.y - (cy - 15.0)).abs() < 1e-3,
            "centred box: pos=({}, {}) centre=({cx}, {cy})",
            s.pos.x,
            s.pos.y
        );
        // c4479/c4480 — a rowless kind still centres the stock 6×6 box on
        // the centre (never passes the bare centre as the top-left).
        let mut bare = ProjectilePool::default();
        spawn_pet_at_center(&mut bare, 9_999, 100.0, 200.0);
        let b = &bare.slots()[0];
        assert_eq!((b.w, b.h), (6.0, 6.0), "the stock SIZE box");
        assert_eq!((b.pos.x, b.pos.y), (97.0, 197.0), "centre - half box");
    }

    // ---- the DoT flags ----------------------------------------------------

    #[test]
    fn w4_f12_dot_flags_arm() {
        // `:11782-11858`: the DoT flag arms set the C# bools.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(20, 600); // Poisoned
        p.buffs.add_buff(70, 600); // Venom
        run(&mut p, &mut pool);
        assert!(p.poisoned);
        assert!(p.venom);
    }

    // ---- the frame --------------------------------------------------------

    #[test]
    fn w4_f12_dont_starve_grants_well_fed() {
        // `:9936-9939` + `:12228-12258`: the DontStarve head re-grants 332.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let w = world();
        let mut inp = inputs();
        inp.dont_starve = true;
        update_buff_frame(&mut p, &mut pool, &w, &inp);
        assert!(p.buffs.find_buff_index(332).is_some(), "the 332 re-grant");
        assert!(p.pending_frame_emotes.contains(&146), "the starving emote");
    }

    /// c0509 — `UpdateStarvingState` (`Player.cs:9936-9939`, scan
    /// `:12235-12242`) runs at the `UpdateBuffs` HEAD, BEFORE the loop's
    /// `:9946-9949` timer decrement, so `buffTime[i] > 0` (`:12237`) reads the
    /// PRE-decrement timers. The live wiring ticks the timer head earlier in
    /// the tick, so a fed-state slot at timer 1 arrives here at 0; the merged
    /// c0498 guard inside `buff_effects_frame::update_starving_state` recovers
    /// the pre-decrement liveness, so 332 and emote 146 are NOT granted one
    /// tick early.
    #[test]
    fn c0509_starving_head_reads_the_pre_decrement_fed_timer_through_the_wiring() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let w = world();
        let mut inp = inputs();
        inp.dont_starve = true;
        p.buffs.add_buff(26, 1); // Well Fed, one tick left before the head
        p.buffs.update_buffs_tick(); // the live timer head (`:9946-9949`): 1 -> 0
        update_buff_frame(&mut p, &mut pool, &w, &inp);
        assert!(
            p.buffs.find_buff_index(332).is_none(),
            "pre-decrement timer 1 > 0 blocks the :12237 re-grant"
        );
        assert!(
            p.pending_frame_emotes.is_empty(),
            "no early emote 146 (:12255)"
        );
        // The end-of-update purge (`Player.cs:25791-25797`) removes the
        // expired slot; on the next tick the head is truly fed-less and grants
        // 332 (18000) + emote 146, then the grant is ticked once (`:9948`).
        let i = p
            .buffs
            .find_buff_slot_including_expired(26)
            .expect("the expired slot stays until the purge");
        p.buffs.del_buff(i);
        update_buff_frame(&mut p, &mut pool, &w, &inp);
        let j = p.buffs.find_buff_index(332).expect("the 332 re-grant");
        assert_eq!(
            p.buffs.buff_time[j], 17_999,
            "18000 - 1 on the grant tick (:9948)"
        );
        assert!(
            p.pending_frame_emotes.contains(&146),
            "the starving emote (:12255)"
        );
    }

    #[test]
    fn w4_f12_no_double_grant_on_inline_owned_ids() {
        // c4483 — C# 1.4.6.2 Swiftness (3) has ONE UpdateBuffs arm
        // (`Player.cs:10027-10030`): `moveSpeed += 0.25f` and nothing else
        // (no non-moveSpeed effects). The slot-ordered pass applies that
        // single +0.25 once; direct wiring gives +0.25 (not +0.50), and a
        // pre-mutated `move_speed` (the inline wave-A value) is reset to the
        // `ResetEffects` base (`:18449`) first, so production never doubles
        // it either.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        let base_move = p.move_speed;
        p.buffs.add_buff(3, 600);
        run(&mut p, &mut pool);
        assert!(
            (p.move_speed - (base_move + 0.25)).abs() < 1e-6,
            "ONE +0.25 in the slot loop (got {})",
            p.move_speed
        );
        // Simulate the inline pass having already added the same +0.25.
        p.move_speed = base_move + 0.25;
        run(&mut p, &mut pool);
        assert!(
            (p.move_speed - (base_move + 0.25)).abs() < 1e-6,
            "the inline transient is replaced, not stacked (got {})",
            p.move_speed
        );
    }

    /// F609 c0510 — the C# `UpdateBuffs` slot chain interleaves the 146
    /// Sunflower multiply with the inline-owned adds and the 149 Webbed zero
    /// (`Player.cs:11074-11079`, `:11938-11951`, `:12006-12053`). Slots:
    /// [146, 26] -> `(1 + 0.1) * 1.1 + 0.2 = 1.41` (not `(1 + 0.2 + 0.1) *
    /// 1.1 = 1.43`); [146, 149] -> `0` (not `0.11`); [149, 146] -> `(0 + 0.1)
    /// * 1.1 = 0.11`.
    #[test]
    fn c0510_sunflower_webbed_and_fed_share_the_slot_ordered_move_speed_chain() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(146, 480); // slot 0 — Sunflower
        p.buffs.add_buff(26, 480); // slot 1 — Well Fed (+0.2)
        run(&mut p, &mut pool);
        let expect = (1.0 + 0.1) * 1.1 + 0.2;
        assert!(
            (p.move_speed - expect).abs() < 1e-5,
            "146 then 26: expect {expect}, got {}",
            p.move_speed
        );

        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(146, 480);
        p.buffs.add_buff(149, 480); // Webbed zeroes AFTER the multiply
        run(&mut p, &mut pool);
        assert_eq!(p.move_speed, 0.0, "146 then 149: `:11951` zeroes");

        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(149, 480);
        p.buffs.add_buff(146, 480); // Sunflower adds after the zero
        run(&mut p, &mut pool);
        let expect = (0.0 + 0.1) * 1.1;
        assert!(
            (p.move_speed - expect).abs() < 1e-5,
            "149 then 146: expect {expect}, got {}",
            p.move_speed
        );
    }

    /// F609 c0510 — Sugar Rush 192's `moveSpeed += 0.2` (`:10013`) also rides
    /// the slot loop: slot order decides whether it is multiplied by 146.
    #[test]
    fn c0510_sugar_rush_and_sunflower_follow_slot_order() {
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(192, 480);
        p.buffs.add_buff(146, 480);
        run(&mut p, &mut pool);
        let expect = (1.0 + 0.2 + 0.1) * 1.1;
        assert!(
            (p.move_speed - expect).abs() < 1e-5,
            "192 then 146: expect {expect}, got {}",
            p.move_speed
        );

        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(146, 480);
        p.buffs.add_buff(192, 480);
        run(&mut p, &mut pool);
        let expect = (1.0 + 0.1) * 1.1 + 0.2;
        assert!(
            (p.move_speed - expect).abs() < 1e-5,
            "146 then 192: expect {expect}, got {}",
            p.move_speed
        );
    }

    /// c4467/c4468/c4469/c4470/c4471/c4472/c4473/c4475/c4476 — a slot already
    /// dead at loop entry (`buffTime <= 0`, C# `:9942`) is marked -1 by the
    /// timer tick and skipped by the `< 0` arm gate, while a slot decremented
    /// 1 -> 0 THIS tick still runs its expiry-tick arm once (`:9948-9949`).
    #[test]
    fn c4467_stale_zero_timer_slot_is_skipped_but_the_expiry_tick_arms() {
        // Pre-existing zero (e.g. TryToResetHungerToNeutral zeroed 333): the
        // tick marks it -1; the Hungry arm (333) must NOT run.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.buff_type[0] = 333;
        p.buffs.buff_time[0] = 0;
        p.buffs.update_buffs_tick();
        assert_eq!(p.buffs.buff_time[0], -1, "already-dead slot marked -1");
        run(&mut p, &mut pool);
        assert!(!p.hungry, "C# :9942 skips the stale zero-timer slot");
        assert_eq!(p.stat_defense, 0, "no Hungry stat block applied");
        // A live 1-timer slot decrements 1 -> 0 and still arms its expiry tick.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.buff_type[0] = 333;
        p.buffs.buff_time[0] = 1;
        p.buffs.update_buffs_tick();
        assert_eq!(p.buffs.buff_time[0], 0, "1 -> 0 this tick keeps the arm");
        run(&mut p, &mut pool);
        assert!(p.hungry, "the 1 -> 0 expiry tick runs the arm (C# :9948-9949)");
        assert_eq!(p.stat_defense, -2, "the Hungry fed-block penalty");
    }

    /// A01-0033 — the misc fairy arm's armor trio is the DISPLAYED trio
    /// (`PlayerFrame`: social 10..12 fallback + werewolf/merman/face
    /// overrides), not the raw functional slots 0..2 (`Player.cs:11357`).
    #[test]
    fn a01_0033_displayed_armor_trio_reads_social_slots_and_look_overrides() {
        let mut p = player();
        // Reds Helmet / Breastplate / Leggings (666/667/668): texture slots
        // 45 / 26 / 25 — the Red's set the fairy arm checks (`:11357`).
        assert_eq!(displayed_armor(&p), (-1, -1, -1), "nothing equipped");
        // Social column only (10..12) — the functional 0..2 are empty.
        p.equipped[10] = 666;
        p.equipped[11] = 667;
        p.equipped[12] = 668;
        assert_eq!(displayed_armor(&p), (45, 26, 25), "social trio shown");
        // Functional column only: the social slots read -1, so the functional
        // pieces fall through.
        p.equipped[10] = 0;
        p.equipped[11] = 0;
        p.equipped[12] = 0;
        p.equipped[0] = 666;
        p.equipped[1] = 667;
        p.equipped[2] = 668;
        assert_eq!(displayed_armor(&p), (45, 26, 25), "functional fallback");
        // A social piece overrides the functional one (`:36103-36105`).
        p.equipped[10] = 89; // Copper Helmet: head_slot 1, not 45
        let (head, body, legs) = displayed_armor(&p);
        assert_eq!(head, 1, "social helmet wins over the functional Reds Helmet");
        assert_eq!((body, legs), (26, 25), "empty social body/legs fall back");
        p.equipped[10] = 0;
        // Werewolf look (`:36233-36270`): 38/21/20, then merman 39/22/21 wins.
        p.force_werewolf = true;
        assert_eq!(displayed_armor(&p), (38, 21, 20), "werewolf override");
        p.force_merman = true;
        assert_eq!(displayed_armor(&p), (39, 22, 21), "merman override wins");
        p.hide_merman = true;
        assert_eq!(
            displayed_armor(&p),
            (38, 21, 20),
            "hideMerman restores the werewolf look"
        );
        p.force_werewolf = false;
        p.force_merman = false;
        p.hide_merman = false;
        // OverrideHelmet face item (2) drops the head (`:36310-36316`).
        p.face = 2;
        assert_eq!(displayed_armor(&p), (-1, 26, 25), "face override drops head");
    }

    /// A01-0003 — Shimmering (353) `DelBuff(j)` has no `j--` rescan
    /// (`Player.cs:11898`): the buff the compaction moves into slot j is
    /// skipped for the whole tick (no `:9948` timer decrement, no arm),
    /// exactly like C#'s `j++` after the delete.
    #[test]
    fn a01_0003_shimmering_delete_skips_the_compacted_buff_for_the_tick() {
        let w = world();
        let mut p = Player::spawn(&w);
        let mut pool = ProjectilePool::default();
        p.y = 10_000.0; // y/16 = 625 > UnderworldLayer (600): the arm deletes
        p.buffs.add_buff(353, 100); // slot 0 — Shimmering
        p.buffs.add_buff(3, 5); // slot 1 — Swiftness (+0.25 moveSpeed in the slot loop)

        // Pre-tick precompute (`update_with_grapple_pooled`): the entry
        // DelBuff(0) will compact into slot 0 is slot 1's Swiftness.
        let (q, ty) =
            shimmering_delete_skip(&p, &w).expect("353 deletes below the underworld layer");
        assert_eq!((q, ty), (1, 3), "the to-be-compacted Swiftness sits at slot 1");
        p.wet_del_skipped = Some((q, ty));

        // Timer head: 353 itself ticks 100 -> 99; the skipped Swiftness keeps 5.
        p.tick_buff_timers_with_del_skip();
        assert_eq!(p.buffs.buff_time[0], 99, "353 is decremented before its delete");
        assert_eq!(p.buffs.buff_time[1], 5, "compacted entry skips the :9948 decrement");
        assert!(p.wet_del_skips(1, 3), "inline pass skips slot 1 (`wet_del_skips`)");

        // Frame pass: 353 deletes, Swiftness moves to slot 0 and takes no arm:
        // its `moveSpeed += 0.25` (`:10029`) does NOT run.
        run(&mut p, &mut pool);
        assert!(
            p.buffs.find_buff_slot_including_expired(353).is_none(),
            "353 deleted"
        );
        assert!(p.shimmering && p.frozen, "the absorbed flags still arm (`:11861-11862`)");
        assert_eq!(p.buffs.buff_type[0], 3, "Swiftness compacted into slot 0");
        assert_eq!(p.buffs.buff_time[0], 5, "timer untouched");
        assert_eq!(p.move_speed, 1.0, "its Swiftness +0.25 arm was skipped");
        assert!(
            p.wet_del_skips(0, 3),
            "skip record re-pointed to the post-delete slot"
        );
        assert!(!p.holding(3), "holding() skips the compacted entry this tick");

        // The predicate is the arm's own: a solid tile in the box (buffTime
        // = 6) or shimmerWet (buffTime = 60) keeps 353 alive -> no skip.
        let mut w2 = world();
        let mut p2 = Player::spawn(&w2);
        p2.x = 320.0;
        p2.y = 160.0;
        let (tx, ty) = ((p2.x / 16.0) as i32, (p2.y / 16.0) as i32);
        {
            let t = w2.tile_mut(tx, ty).expect("inside the test world");
            t.kind = 1; // stone: solid, not solid-top
            t.flags |= tr_core::tile::FLAG_ACTIVE;
        }
        p2.buffs.add_buff(353, 100);
        p2.buffs.add_buff(3, 5);
        assert_eq!(
            shimmering_delete_skip(&p2, &w2),
            None,
            "a solid tile keeps 353 alive"
        );
        let mut p3 = Player::spawn(&w2);
        p3.shimmer_wet = true;
        p3.buffs.add_buff(353, 100);
        p3.buffs.add_buff(3, 5);
        assert_eq!(
            shimmering_delete_skip(&p3, &w2),
            None,
            "shimmerWet holds 353 at 60 ticks"
        );
    }

    /// A01-0032 — every float buff stat is added in the ONE C# slot-ordered
    /// chain (`Player.cs:9940-12119`), across the inline / frame / accessory
    /// ownership split; f32 order is observable at 1 ULP.
    #[test]
    fn a01_0032_float_stat_adds_follow_the_slot_ordered_chain() {
        // Slot 0 = Beetle Might tier III (100, orb/frame-owned: `0.1f * 3` to
        // meleeDamage + meleeSpeed, `:10506-10507`), slot 1 = Tipsy (25,
        // inline-owned: +0.1 meleeDamage + 0.1 meleeSpeed, `:11998-11999`).
        // C# order: (1 + 0.3) + 0.1; the old inline-first order gave
        // (1 + 0.1) + 0.3 (one ULP higher).
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(100, 600);
        p.buffs.add_buff(25, 600);
        run(&mut p, &mut pool);
        let csharp = (1.0f32 + 0.1f32 * 3.0f32) + 0.1f32;
        let inline_first = (1.0f32 + 0.1f32) + 0.1f32 * 3.0f32;
        assert_ne!(
            csharp.to_bits(),
            inline_first.to_bits(),
            "fixture is order-sensitive"
        );
        assert_eq!(
            p.melee_damage.to_bits(),
            csharp.to_bits(),
            "meleeDamage follows slot order: got {}, want {csharp}",
            p.melee_damage
        );

        // Rabid (148, +0.2 at its slot, `:11425-11428`) AFTER the frame orb
        // add (100, +0.3) and the inline Tipsy replay (25, +0.1): C# =
        // ((1 + 0.3) + 0.1) + 0.2; the old order (inline first, frame, then
        // Rabid from the accessory pass) gave ((1 + 0.1) + 0.3) + 0.2.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        p.buffs.add_buff(100, 600);
        p.buffs.add_buff(25, 600);
        p.buffs.add_buff(148, 600);
        run(&mut p, &mut pool);
        let csharp = ((1.0f32 + 0.1f32 * 3.0f32) + 0.1f32) + 0.2f32;
        let old = ((1.0f32 + 0.1f32) + 0.1f32 * 3.0f32) + 0.2f32;
        assert_ne!(csharp.to_bits(), old.to_bits(), "fixture is order-sensitive");
        assert_eq!(
            p.melee_damage.to_bits(),
            csharp.to_bits(),
            "Rabid +0.2 lands at the 148 slot: got {}, want {csharp}",
            p.melee_damage
        );
    }

    /// C0725 — the frame pass no longer clones `owned_projectile_counts` into
    /// a `Vec` every tick nor snapshots the projectile pool for Crystal Leaf
    /// 60; the arms borrow the live array / the dedupe walks the live pool.
    #[test]
    fn a5_c0725_buff_frame_borrows_live_counts_and_skips_pool_snapshot() {
        for arr in [INLINE_OWNED, ACCESSORY_OWNED, SUMMON_OWNED] {
            assert!(
                arr.windows(2).all(|w| w[0] < w[1]),
                "ownership tables must stay sorted for binary_search"
            );
        }
        for b in 0..=400 {
            let linear = INLINE_OWNED.contains(&b)
                || ACCESSORY_OWNED.contains(&b)
                || SUMMON_OWNED.contains(&b);
            assert_eq!(owned_by_live_pass(b), linear, "buff {b}");
        }

        // Crystal Leaf (60) still dedupes through the live pool walk.
        let mut p = player();
        let mut pool = ProjectilePool::default();
        spawn_pet_at_center(&mut pool, 226, 100.0, 100.0);
        spawn_pet_at_center(&mut pool, 226, 100.0, 100.0);
        p.owned_projectile_counts[226] = 2;
        p.buffs.add_buff(60, 600);
        run(&mut p, &mut pool);
        let alive = pool
            .slots()
            .iter()
            .filter(|s| s.active && s.kind == 226)
            .count();
        assert_eq!(alive, 1, "Crystal Leaf keeps exactly one owned 226");

        const SRC: &str = include_str!("buff_frame_wiring.rs");
        let prod = SRC.split("#[cfg(test)]").next().expect("production half");
        assert!(
            !prod.contains("p.owned_projectile_counts.to_vec()"),
            "no per-tick owned-count Vec clone"
        );
        assert!(
            !prod.contains("let crystal_pool") && !prod.contains("projectiles: &crystal_pool"),
            "no per-tick pool snapshot for buff 60"
        );
        assert!(prod.contains("owned_projectile_counts: &p.owned_projectile_counts"));
    }
}
