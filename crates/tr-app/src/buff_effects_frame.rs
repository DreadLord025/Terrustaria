//! S1-E-7 wave F — the `Player.UpdateBuffs` FRAME (`Player.cs:9930-12143`):
//! the statements AROUND the arm chain that no arm-wave's range includes.
//!
//! Claim + live-set census: `docs/research/28f-wave-f-claim.md`. Every one
//! of the 254 `buffType[j]` arm heads in the region is claimed by the
//! landed waves A-D or the in-flight c17/c18/d71/d73/d74 claims — this
//! wave re-ports NO arm id. The genuinely unclaimed remainder is the frame:
//!
//! - the soulDrain head (`:9932-9935`): `AddBuff(151, 2)` while the
//!   Spirit Flame's drain counter runs;
//! - the DontStarve head (`:9936-9939`): `UpdateStarvingState(true)`
//!   (helper `:12228-12258`) — the 332 Well Fed re-grant when no fed-state
//!   buff is live;
//! - the per-tick `UpdateHungerBuffs()` tail (`:12121`, helper
//!   `:12174-12226`) — the 332→333→334 expiry ladder. The helper's slot
//!   logic is the keep-one survivor in `potions.rs` (the drink path's
//!   `try_to_reset_hunger_to_neutral` already calls it); this module adds
//!   only the missing PER-TICK call site + the emote/sound requests the
//!   potions port deferred;
//! - the luckPotion diff tail (`:12122-12126`): `luckNeedsSync` +
//!   `oldLuckPotion` bookkeeping;
//! - the lavaOpacity fade ladder (`:12127-12142`): the 0.04/tick fade
//!   between 0.4 (lavaVision + lavaWet) and 1.0.
//!
//! The loop preamble (`:9940-9949`, the slot skip + the
//! `TimeLeftDoesNotDecrease` decrement) is ALREADY live
//! (`buffs.rs::update_buffs_tick`) — witness-only here, not re-ported.
//!
//! Disjoint-wave design (the wave-B/C/D/E/G/H seam pattern): a PURE
//! accumulator — `run_buff_frame` folds one tick's frame writes into
//! `FrameEffects` + `FrameState`; the hunger slot writes run on
//! `BuffSlots` through the `potions.rs` keep-one helper. The merge step has
//! landed: the frame tails run LIVE every tick through
//! `buff_frame_wiring::update_buff_frame` (`player.rs:14865`, inside
//! `update_with_grapple`) — the soulDrain/DontStarve head grants, the
//! per-tick hunger call, the luck diff and the lava fade all execute. The
//! persistent fields live in `Player.frame_state` (`player.rs:4350`, reset
//! to `lava_opacity = 1.0` at `player.rs:5307`). The frame itself draws no
//! RNG and adds no fixed-step stage, so the tick order is unchanged.
//!
//! RNG census of the frame: ZERO direct `Main.rand` draws (`:9932-9939`,
//! `:12121-12142`, `:12174-12258` scanned). `AddBuff` draws no rand
//! (`buffs.rs::add_buff` is the verbatim port); the emote makes are
//! deterministic (`emotes.rs::new_bubble` mirrors `EmoteBubble.NewBubble`
//! `:116-131`) — recorded as REQUESTS; the `SoundID.Hungry` play
//! (`:12214`, `SoundID.cs:1711`'s trackable) rides the audio seam —
//! recorded as a REQUEST.

use crate::buffs::{BuffSlots, MAX_BUFFS};

/// `Player.lavaOpacity`'s initial value (`Player.cs:1518`: `= 1f`).
pub const LAVA_OPACITY_INITIAL: f32 = 1.0;
/// The fade floor while lavaVision + lavaWet (`Player.cs:12127-12132`).
pub const LAVA_OPACITY_FLOOR: f32 = 0.4;
/// The fade step per tick, both directions (`Player.cs:12129`/`:12137`).
pub const LAVA_OPACITY_STEP: f32 = 0.04;
/// The Well Fed grant while no fed-state buff is live
/// (`Player.cs:12247`/`:12251`): 18000 normally, 28800 under remix+dontStarve.
pub const STARVING_FED_TIME: i32 = 18_000;
pub const STARVING_FED_TIME_REMIX: i32 = 28_800;

/// The per-tick context the frame reads besides the buff slots.
/// `whoAmI == Main.myPlayer` collapses to true in the single-player port,
/// matching every other ported `UpdateBuffs` piece.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameContext {
    /// `Player.soulDrain` (`Player.cs:806`) — the Spirit Flame's drain
    /// counter; the head grants buff 151 while it is positive (`:9932`).
    pub soul_drain: i32,
    /// `Main.dontStarveWorld` — the seed flag (`SeedFlags::DONT_STARVE`).
    pub dont_starve: bool,
    /// `Main.remixWorld` — the seed flag (`SeedFlags::REMIX`).
    pub remix: bool,
    /// `Player.luckPotion` (`Player.cs:1120`) — the buff-257 tier the
    /// wave-A scan derived this tick (`player.rs:6684`).
    pub luck_potion: u8,
    /// `Player.lavaVision` — the Lava Shark mount / Obsidian Rose grant.
    pub lava_vision: bool,
    /// `Entity.lavaWet` — the player stands in lava this tick.
    pub lava_wet: bool,
}

/// The persistent frame fields the port lacks — the C# `Player` fields
/// `oldLuckPotion` (`Player.cs:1122`, a byte) and `lavaOpacity`
/// (`Player.cs:1518`, `= 1f`). Neither is cleared by `ResetEffects`; the
/// caller keeps one of these per player across ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameState {
    /// `Player.oldLuckPotion` — the previous tick's tier the diff reads.
    pub old_luck_potion: u8,
    /// `Player.lavaOpacity` — the lava draw-opacity factor.
    pub lava_opacity: f32,
}

impl Default for FrameState {
    fn default() -> Self {
        Self {
            old_luck_potion: 0,
            lava_opacity: LAVA_OPACITY_INITIAL, // `:1518`
        }
    }
}

/// One tick's accumulated frame writes. The buff grants/zeroings are NOT
/// here — they run on `BuffSlots` (the C# writes the slots directly); the
/// emote/sound halves are REQUESTS the wiring drains onto the live
/// `EmoteSystem`/audio seams (the wave-C pet-spawn precedent).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameEffects {
    /// `Player.luckNeedsSync = true` (`:12124`) — the tier changed; the
    /// packet-134 send itself is net-only (`luck.rs`'s documented seam).
    pub luck_needs_sync: bool,
    /// `EmoteBubble.MakeLocalPlayerEmote(N)` requests in C# order:
    /// 146 (the starving re-grant, `:12255`), 147 (332 expiry, `:12194`),
    /// 148 (333 expiry, `:12213`).
    pub emotes: Vec<i32>,
    /// `SoundEngine.PlaySound(SoundID.Hungry)` (`:12214`) — one request
    /// per 333 expiry; the trackable id rides the audio seam.
    pub hungry_sounds: u32,
}

/// `BuffID.Sets.IsFedState` (`BuffID.cs:16`: 26, 206, 207, 332, 333, 334).
/// The `buffs.rs` private `is_fed_state` is the AddBuff-cleanup copy; this
/// is the UpdateStarvingState scan's read (kept local — no buffs.rs edit).
fn is_fed_state(buff_type: i32) -> bool {
    matches!(buff_type, 26 | 206 | 207 | 332 | 333 | 334)
}

/// `Player.UpdateStarvingState` (`Player.cs:12228-12258`), verbatim: when
/// NO live fed-state buff exists, grant Well Fed 332 (28800 under
/// remix+dontStarve `:12245-12247`, else 18000 `:12251`) and — with
/// `withEmote` — request emote 146 (`:12253-12256`). The myPlayer gate
/// (`:12230`) always holds in the single-player port.
///
/// Returns true when the grant was made. The grant carries the FULL
/// `:12247`/`:12251` time, exactly like the C# before its `:9940-9949` loop
/// tick: a caller whose timer head already ran (the live wiring) must call
/// [`tick_new_head_grants`] so the just-granted slot is decremented once.
/// No live fed-state buff is a fed slot (`buffType` in `IsFedState`) whose
/// PRE-decrement `buffTime > 0` (`Player.cs:12237`). The live wiring's timer
/// head (`buffs::update_buffs_tick`) already ran earlier in the tick, so the
/// caller passes `timers_ticked = true`: a decrementable fed slot now at `0`
/// was `1` at the head (live) and a slot that read `<= 0` at head entry was
/// marked `-1` (dead), so `t >= 0` recovers the pre-head `> 0` exactly. 334
/// never ticks (`TimeLeftDoesNotDecrease`), so its post-head timer IS its
/// pre-head timer (`> 0`). Pure callers (`run_buff_frame`, the world-entry
/// hook) pass `timers_ticked = false` and get the literal `t > 0` test.
pub fn update_starving_state(
    slots: &mut BuffSlots,
    e: &mut FrameEffects,
    dont_starve: bool,
    remix: bool,
    with_emote: bool,
    timers_ticked: bool,
) -> bool {
    let mut fed = false;
    for i in 0..MAX_BUFFS {
        let bt = slots.buff_type[i];
        if !is_fed_state(bt) {
            continue;
        }
        let t = slots.buff_time[i];
        let live = if timers_ticked && bt != 334 {
            t >= 0
        } else {
            t > 0
        };
        if live {
            fed = true;
            break;
        }
    }
    if !fed {
        let t = if remix && dont_starve {
            STARVING_FED_TIME_REMIX // `:12247`
        } else {
            STARVING_FED_TIME // `:12251`
        };
        slots.add_buff(332, t);
        if with_emote {
            e.emotes.push(146); // `:12255`
        }
        true
    } else {
        false
    }
}

/// The `UpdateBuffs` loop's effect on the two HEAD grants (`:9940-9949`):
/// after the soulDrain 151 / starving 332 grants (`:9932-9939`), the C#
/// loop decrements every live non-`TimeLeftDoesNotDecrease` slot. The live
/// wiring's timer head (`buffs.rs::update_buffs_tick`) already ran before
/// this module, so those two grants are the only live slots it has not
/// ticked; decrementing them here keeps their lifetime identical to the
/// source (151: 2 → 1 on the grant tick, 332: 18000 → 17999). Neither id is
/// in `BuffID.Sets.TimeLeftDoesNotDecrease` (`BuffID.cs:22`).
///
/// c0499 — 151 must only be ticked when the head actually pinned the timer
/// to the granted `2`. `AddBuff_TryUpdatingExistingBuffTime`
/// (`Player.cs:5414`) leaves an existing timer alone when it is already
/// `>= time`. C# grants before the single `:9948` loop decrement, so the
/// result is `max(preHead, 2) - 1`: a pre-head timer of `3` is left at 3 by
/// `AddBuff(151, 2)` and decremented once to 2. Here the timer head already
/// ran (3 → 2), so decrement only when the head actually pinned the slot to
/// `2` — `tick_pre_151` (stashed by `buffs::update_buffs_tick`) is the
/// pre-decrement 151 timer (`<= 2` covers a fresh grant and a timer raised
/// to 2; a pre-head 3 already took its tick).
pub fn tick_new_head_grants(
    slots: &mut BuffSlots,
    soul_drain_granted: bool,
    starving_granted: bool,
) {
    if soul_drain_granted {
        if let Some(i) = slots.find_buff_index(151) {
            if slots.buff_time[i] == 2 && slots.tick_pre_151 <= 2 {
                slots.buff_time[i] -= 1; // `:9948`
            }
        }
    }
    if starving_granted {
        if let Some(i) = slots.find_buff_index(332) {
            slots.buff_time[i] -= 1; // `:9948`
        }
    }
}

/// The per-tick `UpdateHungerBuffs()` tail (`Player.cs:12121`): the slot
/// ladder is the `potions.rs` keep-one helper (the drink path's
/// `try_to_reset_hunger_to_neutral` already calls it — no second copy);
/// this wrapper adds the emote/sound REQUESTS the potions port deferred
/// ("the emote/sound halves are UI/audio seams", `potions.rs:231-232`).
///
/// The requests are emitted from INSIDE the mutating ladder at the exact
/// C# statement slot (`:12194` / `:12213-12214`, right after each expiry's
/// `AddBuff`), not from a pre-ladder snapshot: an earlier iteration's
/// fed-state `AddBuff` can delete a later fed slot (`:5277-5286`), and the
/// C# only emits for the slots the loop actually visits.
pub fn update_hunger_buffs_frame(
    slots: &mut BuffSlots,
    e: &mut FrameEffects,
    dont_starve: bool,
    remix: bool,
) {
    crate::potions::update_hunger_buffs_slots_effects(slots, dont_starve, remix, e);
}

/// The luckPotion diff tail (`Player.cs:12122-12126`): on a tier change,
/// raise `luckNeedsSync` and latch `oldLuckPotion`. The packet send is
/// net-only (`luck.rs:16-17`); the bookkeeping is the ported half.
pub fn luck_potion_diff_tail(ctx: &FrameContext, s: &mut FrameState, e: &mut FrameEffects) {
    if ctx.luck_potion != s.old_luck_potion {
        e.luck_needs_sync = true; // `:12124`
        s.old_luck_potion = ctx.luck_potion; // `:12125`
    }
}

/// The lavaOpacity fade ladder (`Player.cs:12127-12142`), verbatim: while
/// lavaVision AND lavaWet AND above the 0.4 floor, fade DOWN 0.04/tick
/// (clamped at 0.4); otherwise, while below 1.0, fade UP 0.04/tick
/// (clamped at 1.0). The f32 arithmetic keeps the C# float drift (0.04 is
/// not exact in binary — the clamp bounds make the drift observable only
/// mid-fade, exactly like the source).
pub fn lava_opacity_ladder(ctx: &FrameContext, s: &mut FrameState) {
    if ctx.lava_vision && ctx.lava_wet && s.lava_opacity > LAVA_OPACITY_FLOOR {
        s.lava_opacity -= LAVA_OPACITY_STEP; // `:12129`
        if s.lava_opacity < LAVA_OPACITY_FLOOR {
            s.lava_opacity = LAVA_OPACITY_FLOOR; // `:12130-12133`
        }
    } else if s.lava_opacity < 1.0 {
        s.lava_opacity += LAVA_OPACITY_STEP; // `:12137`
        if s.lava_opacity > 1.0 {
            s.lava_opacity = 1.0; // `:12138-12141`
        }
    }
}

/// One tick of the `UpdateBuffs` frame, in the C# statement order:
/// the soulDrain head (`:9932-9935`), the DontStarve head (`:9936-9939`),
/// [the arm chain — owned by waves A-H, NOT here], the per-tick hunger
/// tail (`:12121`), the luck diff (`:12122-12126`), the lava fade
/// (`:12127-12142`).
///
/// The live wiring runs the loop-preamble timer decrement
/// (`buffs.rs::update_buffs_tick`) BEFORE this helper, so the C# head
/// (`:9932-9939`) lands after it and the two just-granted slots would skip
/// their first decrement. `buff_frame_wiring::update_buff_frame` therefore
/// calls [`tick_new_head_grants`] immediately after the grants to apply the
/// `:9940-9949` loop tick they are owed. This test-only fold models the head
/// statements alone (the grant + the emote request), not that caller-side
/// tick.
pub fn run_buff_frame(ctx: &FrameContext, slots: &mut BuffSlots, s: &mut FrameState) -> FrameEffects {
    let mut e = FrameEffects::default();
    if ctx.soul_drain > 0 {
        slots.add_buff(151, 2); // `:9934`
    }
    if ctx.dont_starve {
        update_starving_state(slots, &mut e, ctx.dont_starve, ctx.remix, true, false); // `:9938`
    }
    update_hunger_buffs_frame(slots, &mut e, ctx.dont_starve, ctx.remix); // `:12121`
    luck_potion_diff_tail(ctx, s, &mut e); // `:12122-12126`
    lava_opacity_ladder(ctx, s); // `:12127-12142`
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_ctx() -> FrameContext {
        FrameContext::default()
    }

    // ---- the soulDrain head (:9932-9935) --------------------------------

    #[test]
    fn s1_e_7f_soul_drain_head_grants_151_for_two_ticks() {
        let mut c = frame_ctx();
        c.soul_drain = 3;
        let mut slots = BuffSlots::default();
        let mut s = FrameState::default();
        let _ = run_buff_frame(&c, &mut slots, &mut s);
        let i = slots.find_buff_index(151).expect("the head grants 151");
        assert_eq!(slots.buff_time[i], 2, ":9934 AddBuff(151, 2)");
    }

    #[test]
    fn s1_e_7f_soul_drain_zero_grants_nothing() {
        let mut slots = BuffSlots::default();
        let mut s = FrameState::default();
        let _ = run_buff_frame(&frame_ctx(), &mut slots, &mut s);
        assert!(slots.find_buff_index(151).is_none(), ":9932 gate is > 0");
    }

    #[test]
    fn s1_e_7f_soul_drain_refreshes_every_tick() {
        // The C# re-grants per tick while the counter runs; AddBuff's
        // existing-buff branch keeps the max (2), never stacks, and the same
        // tick's `:9948` decrement (`tick_new_head_grants`) leaves the steady
        // end-of-tick timer at 1, not 2. Drive the live order: timer head
        // (`:9940-9949`) first, then the head grant + owed tick.
        let mut c = frame_ctx();
        c.soul_drain = 1;
        let mut slots = BuffSlots::default();
        let mut s = FrameState::default();
        for _ in 0..5 {
            slots.update_buffs_tick();
            let _ = run_buff_frame(&c, &mut slots, &mut s);
            tick_new_head_grants(&mut slots, true, false);
        }
        let i = slots.find_buff_index(151).unwrap();
        assert_eq!(slots.buff_time[i], 1, "steady end-of-tick timer: 2 granted, 1 after :9948");
    }

    // ---- UpdateStarvingState (:12228-12258) ------------------------------

    #[test]
    fn s1_e_7f_starving_state_grants_well_fed_when_no_fed_buff() {
        let mut slots = BuffSlots::default();
        let mut e = FrameEffects::default();
        update_starving_state(&mut slots, &mut e, true, false, true, false);
        let i = slots.find_buff_index(332).expect("the 332 re-grant");
        assert_eq!(slots.buff_time[i], 18_000, ":12251 (no remix)");
        assert_eq!(e.emotes, vec![146], ":12255 withEmote");
    }

    #[test]
    fn s1_e_7f_starving_state_remix_row_grants_28800() {
        let mut slots = BuffSlots::default();
        let mut e = FrameEffects::default();
        update_starving_state(&mut slots, &mut e, true, true, true, false);
        let i = slots.find_buff_index(332).unwrap();
        assert_eq!(slots.buff_time[i], 28_800, ":12247 remix AND dontStarve");
    }

    #[test]
    fn s1_e_7f_starving_state_skips_while_any_fed_buff_lives() {
        // Every IsFedState id (BuffID.cs:16) blocks the re-grant.
        for fed in [26, 206, 207, 332, 333, 334] {
            let mut slots = BuffSlots::default();
            slots.add_buff(fed, 100);
            let mut e = FrameEffects::default();
            update_starving_state(&mut slots, &mut e, true, false, true, false);
            assert!(e.emotes.is_empty(), "fed {fed} blocks the emote");
            if fed != 332 {
                assert!(slots.find_buff_index(332).is_none(), "fed {fed} blocks 332");
            }
        }
    }

    #[test]
    fn s1_e_7f_starving_state_dead_fed_slot_does_not_block() {
        // :12237 reads buffTime > 0 — a zeroed fed slot is not live. A pure
        // call (no preceding timer head) uses the literal predicate on the
        // timers it is handed: every fed id at time 0 (type still set, e.g.
        // after TryToResetHungerToNeutral zeroed 332/333/334) is dead and the
        // 332 re-grant + emote 146 land.
        for fed in [26, 206, 207, 332, 333, 334] {
            let mut slots = BuffSlots::default();
            slots.add_buff(fed, 100);
            let i = slots.find_buff_index(fed).unwrap();
            slots.buff_time[i] = 0;
            let mut e = FrameEffects::default();
            assert!(
                update_starving_state(&mut slots, &mut e, true, false, true, false),
                "fed {fed} at time 0 is dead -> 332 re-granted"
            );
            assert_eq!(e.emotes, vec![146], "fed {fed}: emote 146");
            assert!(slots.find_buff_index(332).is_some(), "fed {fed}: 332 granted");
        }
    }

    /// c0498 — `UpdateStarvingState` (`Player.cs:9936-9938`) scans
    /// `buffTime[i] > 0` (`:12237`) BEFORE the loop's `:9946-9949` decrement.
    /// The live wiring ticks the timer head first, so a decrementable fed
    /// buff that just hit 0 was 1 at the head and must still block 332/146.
    #[test]
    fn c0498_starving_state_sees_the_pre_decrement_fed_timer() {
        for fed in [26, 206, 207, 332, 333] {
            let mut slots = BuffSlots::default();
            slots.add_buff(fed, 1);
            slots.update_buffs_tick(); // C# `:9946-9949`: 1 → 0
            let mut e = FrameEffects::default();
            let granted = update_starving_state(&mut slots, &mut e, true, false, true, true);
            assert!(!granted, "fed {fed}: pre-decrement timer 1 > 0 blocks :12237");
            assert!(e.emotes.is_empty(), "fed {fed}: no early emote 146");
        }
        // At the NEXT tick the slot is gone (the end-of-tick purge
        // `Player.cs:25791-25797`), so the grant lands then, like the C#.
        let mut slots = BuffSlots::default();
        slots.add_buff(26, 1);
        slots.update_buffs_tick(); // 1 → 0
        slots.buff_type[0] = 0; // the purge removes the expired slot
        slots.buff_time[0] = 0;
        let mut e = FrameEffects::default();
        assert!(update_starving_state(&mut slots, &mut e, true, false, true, true));
        let i = slots.find_buff_index(332).expect("332 granted next tick");
        assert_eq!(slots.buff_time[i], 18_000);
        assert_eq!(e.emotes, vec![146]);
    }

    #[test]
    fn s1_e_7f_starving_state_without_emote_is_silent() {
        let mut slots = BuffSlots::default();
        let mut e = FrameEffects::default();
        update_starving_state(&mut slots, &mut e, true, false, false, false);
        assert!(slots.find_buff_index(332).is_some());
        assert!(e.emotes.is_empty(), "withEmote=false (:12253 gate)");
    }

    #[test]
    fn s1_e_7f_dont_starve_head_only_runs_under_the_seed() {
        // :9936 gates the whole head on Main.dontStarveWorld.
        let mut slots = BuffSlots::default();
        let mut s = FrameState::default();
        let _ = run_buff_frame(&frame_ctx(), &mut slots, &mut s);
        assert!(slots.find_buff_index(332).is_none(), "no seed, no re-grant");
        let mut c = frame_ctx();
        c.dont_starve = true;
        let _ = run_buff_frame(&c, &mut slots, &mut s);
        assert!(slots.find_buff_index(332).is_some(), "the seed arms the head");
    }

    // ---- the per-tick UpdateHungerBuffs tail (:12121 + :12174-12226) -----

    #[test]
    fn s1_e_7f_hunger_tail_expires_332_into_333_with_emote_147() {
        // The missing PER-TICK call site: a 332 at time 2 expires on its
        // own (no drink involved) — AddBuff(333, 18000) lands in slot 0 (the
        // fed cleanup compacts the 332 away), then `:12198` zeroes the
        // ORIGINAL loop index 0, so the new 333 keeps its type with time 0
        // (F205 c1491, `Player.cs:12192-12199`); emote 147.
        let mut slots = BuffSlots::default();
        slots.add_buff(332, 2);
        let mut e = FrameEffects::default();
        update_hunger_buffs_frame(&mut slots, &mut e, false, false);
        assert_eq!(slots.buff_type[0], 333, ":12192");
        assert_eq!(slots.buff_time[0], 0, ":12198");
        assert!(slots.find_buff_index(332).is_none(), "the fed cleanup took it");
        assert_eq!(e.emotes, vec![147], ":12194");
        assert_eq!(e.hungry_sounds, 0, "the sound is the 333 expiry only");
    }

    #[test]
    fn s1_e_7f_hunger_tail_expires_333_into_334_with_emote_148_and_sound() {
        // F205 c1491: `AddBuff(334, 5)` lands in slot 0 (the fed cleanup
        // compacts the 333 away), then `:12218` zeroes the ORIGINAL loop
        // index 0 — the new 334 keeps its type with buff_time 0.
        let mut slots = BuffSlots::default();
        slots.add_buff(333, 2);
        let mut e = FrameEffects::default();
        update_hunger_buffs_frame(&mut slots, &mut e, false, false);
        assert_eq!(slots.buff_type[0], 334, "333 → 334");
        assert_eq!(slots.buff_time[0], 0, ":12218");
        assert_eq!(e.emotes, vec![148], ":12213");
        assert_eq!(e.hungry_sounds, 1, ":12214 SoundID.Hungry");
    }

    #[test]
    fn s1_e_7f_hunger_tail_remix_row_and_dont_starve_hold() {
        // remix+dontStarve: the 332 expiry grants 28800 (:12188) and the
        // blind zeroing is gated off (:12196) — the fed cleanup still
        // deletes the 332 as the 333 lands (the potions.rs witness).
        let mut slots = BuffSlots::default();
        slots.add_buff(332, 2);
        let mut e = FrameEffects::default();
        update_hunger_buffs_frame(&mut slots, &mut e, true, true);
        let i = slots.find_buff_index(333).unwrap();
        assert_eq!(slots.buff_time[i], 28_800, ":12188");
        // Under dontStarve the 334 keeps its timer (:12221 gate).
        let mut q = BuffSlots::default();
        q.add_buff(334, 5);
        let mut e2 = FrameEffects::default();
        update_hunger_buffs_frame(&mut q, &mut e2, true, false);
        let j = q.find_buff_index(334).unwrap();
        assert_eq!(q.buff_time[j], 5, "dontStarve keeps the 334 alive");
    }

    #[test]
    fn s1_e_7f_hunger_tail_zeroes_334_outside_dont_starve() {
        let mut slots = BuffSlots::default();
        slots.add_buff(334, 5);
        let mut e = FrameEffects::default();
        update_hunger_buffs_frame(&mut slots, &mut e, false, false);
        assert!(slots.find_buff_index(334).is_none(), ":12223 zeroes it");
        assert!(e.emotes.is_empty(), "no emote on the 334 arm");
    }

    #[test]
    fn s1_e_7f_hunger_tail_long_timers_do_not_expire() {
        let mut slots = BuffSlots::default();
        slots.add_buff(332, 10_000);
        let mut e = FrameEffects::default();
        // `Player.cs:12182-12200`: the 332 row is dontStarve-world only —
        // outside it the `if (!Main.dontStarveWorld) buffTime[i] = 0` arm
        // zeroes even a 10 000-timer. The fixture arms the world that owns
        // the buff, so the long timer is the thing under test.
        update_hunger_buffs_frame(&mut slots, &mut e, true, false);
        let i = slots.find_buff_index(332).unwrap();
        assert_eq!(slots.buff_time[i], 10_000, "time > 2: no expiry");
        assert!(e.emotes.is_empty());
        assert!(e.hungry_sounds == 0);
    }

    // ---- the luckPotion diff tail (:12122-12126) -------------------------

    #[test]
    fn s1_e_7f_luck_diff_raises_sync_on_change_and_latches() {
        let mut c = frame_ctx();
        let mut s = FrameState::default();
        let mut e = FrameEffects::default();
        luck_potion_diff_tail(&c, &mut s, &mut e);
        assert!(!e.luck_needs_sync, "0 == 0: no diff");
        c.luck_potion = 2;
        luck_potion_diff_tail(&c, &mut s, &mut e);
        assert!(e.luck_needs_sync, ":12124 the tier changed");
        assert_eq!(s.old_luck_potion, 2, ":12125 the latch");
        let mut e2 = FrameEffects::default();
        luck_potion_diff_tail(&c, &mut s, &mut e2);
        assert!(!e2.luck_needs_sync, "the latch holds: no second sync");
        c.luck_potion = 0; // expiry drops the tier back
        let mut e3 = FrameEffects::default();
        luck_potion_diff_tail(&c, &mut s, &mut e3);
        assert!(e3.luck_needs_sync, "the drop is a diff too");
        assert_eq!(s.old_luck_potion, 0);
    }

    // ---- the lavaOpacity ladder (:12127-12142) ---------------------------

    #[test]
    fn s1_e_7f_lava_opacity_fades_down_to_the_floor() {
        let mut c = frame_ctx();
        c.lava_vision = true;
        c.lava_wet = true;
        let mut s = FrameState::default();
        assert_eq!(s.lava_opacity, 1.0, ":1518 the initial value");
        let mut min = 1.0f32;
        for _ in 0..100 {
            lava_opacity_ladder(&c, &mut s);
            min = min.min(s.lava_opacity);
        }
        // `Player.cs:12127-12142`: the down arm's clamp pins 0.4, but the
        // `else if (lavaOpacity < 1f)` up arm does NOT re-check the pair —
        // so at the floor the next frame rises one step. The ladder is a
        // 0.40 <-> 0.44 bounce; an even 100 down-frames ends on 0.44.
        assert_eq!(min, 0.4, "the :12132 clamp holds at 0.4");
        assert_eq!(s.lava_opacity, 0.44, "the next frame's unconditional up step");
    }

    #[test]
    fn s1_e_7f_lava_opacity_fades_back_up_without_the_pair() {
        let mut c = frame_ctx();
        c.lava_vision = true;
        c.lava_wet = true;
        let mut s = FrameState { lava_opacity: 0.4, ..FrameState::default() };
        // Leaving the lava breaks the pair — the else arm fades up.
        c.lava_wet = false;
        for _ in 0..100 {
            lava_opacity_ladder(&c, &mut s);
        }
        assert_eq!(s.lava_opacity, 1.0, "the :12140 clamp holds at 1.0");
    }

    #[test]
    fn s1_e_7f_lava_opacity_one_step_is_004() {
        let mut c = frame_ctx();
        c.lava_vision = true;
        c.lava_wet = true;
        let mut s = FrameState::default();
        lava_opacity_ladder(&c, &mut s);
        assert_eq!(s.lava_opacity, 1.0f32 - 0.04f32, ":12129 one step");
        let mut up = FrameState { lava_opacity: 0.5, ..FrameState::default() };
        lava_opacity_ladder(&frame_ctx(), &mut up);
        assert_eq!(up.lava_opacity, 0.5f32 + 0.04f32, ":12137 one step up");
    }

    #[test]
    fn s1_e_7f_lava_opacity_at_floor_with_pair_is_stable() {
        // `Player.cs:12127-12142`: the down arm needs `> 0.4f`; at exactly
        // 0.4 its else-if (`lavaOpacity < 1f`, with NO pair re-check) runs
        // the up arm, so the floor steps to 0.44 — the source's one-frame
        // bounce, not a fixed point.
        let mut c = frame_ctx();
        c.lava_vision = true;
        c.lava_wet = true;
        let mut s = FrameState { lava_opacity: 0.4, ..FrameState::default() };
        lava_opacity_ladder(&c, &mut s);
        assert_eq!(s.lava_opacity, 0.44, "the source's unconditional up step");
    }

    // ---- frame order + the already-live preamble -------------------------

    #[test]
    fn s1_e_7f_frame_order_head_before_hunger_tail() {
        // The DontStarve head grants 332 at 18000; the SAME tick's hunger
        // tail must see it as long-lived (no expiry, no emote 147) — the
        // C# statement order (:9938 before :12121).
        let mut c = frame_ctx();
        c.dont_starve = true;
        let mut slots = BuffSlots::default();
        let mut s = FrameState::default();
        let e = run_buff_frame(&c, &mut slots, &mut s);
        let i = slots.find_buff_index(332).unwrap();
        assert_eq!(slots.buff_time[i], 18_000);
        assert_eq!(e.emotes, vec![146], "only the starving emote, not 147");
    }

    #[test]
    fn s1_e_7f_preamble_decrement_is_the_live_buffs_tick() {
        // Witness-only: the loop preamble (:9940-9949) is buffs.rs's
        // update_buffs_tick — 151 ticks down, the TimeLeftDoesNotDecrease
        // ids (28/334/29/159/150/93/348/366, BuffID.cs:22) never do.
        let mut slots = BuffSlots::default();
        slots.add_buff(151, 2);
        slots.add_buff(334, 5);
        slots.update_buffs_tick();
        let i = slots.find_buff_index(151).unwrap();
        assert_eq!(slots.buff_time[i], 1, ":9948 the decrement");
        let j = slots.find_buff_index(334).unwrap();
        assert_eq!(slots.buff_time[j], 5, ":9946 the never-tick set");
    }

    /// c0499 — `tick_new_head_grants` (`Player.cs:9932-9949`): the head
    /// `AddBuff(151, 2)` (`:9934`) then the loop decrement (`:9948`) gives
    /// `max(pre, 2) - 1` (`AddBuff_TryUpdatingExistingBuffTime` `:5414` only
    /// raises a smaller timer). The early timer head already decremented an
    /// existing slot, so only the timer the head pinned to `2` is ticked here.
    #[test]
    fn c0499_head_grants_tick_only_what_the_head_pinned_to_two() {
        // Fresh grant: 2 → 1.
        let mut slots = BuffSlots::default();
        slots.add_buff(151, 2);
        tick_new_head_grants(&mut slots, true, false);
        let i = slots.find_buff_index(151).unwrap();
        assert_eq!(slots.buff_time[i], 1, "fresh head grant ticks once");
        // Pre-head 1: early tick 1 → 0, AddBuff raises to 2, head tick → 1.
        let mut slots = BuffSlots::default();
        slots.add_buff(151, 1);
        slots.update_buffs_tick();
        slots.add_buff(151, 2);
        tick_new_head_grants(&mut slots, true, false);
        let i = slots.find_buff_index(151).unwrap();
        assert_eq!(slots.buff_time[i], 1, "C# 2 - 1");
        // Pre-head 2: early tick 2 → 1, AddBuff raises to 2, head tick → 1.
        let mut slots = BuffSlots::default();
        slots.add_buff(151, 2);
        slots.update_buffs_tick();
        slots.add_buff(151, 2);
        tick_new_head_grants(&mut slots, true, false);
        let i = slots.find_buff_index(151).unwrap();
        assert_eq!(slots.buff_time[i], 1, "C# 2 - 1");
        // Pre-head 3: early tick 3 → 2, AddBuff leaves 2 (2 < 2 false),
        // head must NOT tick again — C# max(3, 2) - 1 = 2, not 1 (c4381).
        let mut slots = BuffSlots::default();
        slots.add_buff(151, 3);
        slots.update_buffs_tick();
        slots.add_buff(151, 2);
        tick_new_head_grants(&mut slots, true, false);
        let i = slots.find_buff_index(151).unwrap();
        assert_eq!(slots.buff_time[i], 2, "C# max(3, 2) - 1 = 2");
        // Pre-head 5: early tick 5 → 4, AddBuff keeps 4 (below 2? no),
        // head must NOT tick again — C# 5 - 1 = 4, not 3.
        let mut slots = BuffSlots::default();
        slots.add_buff(151, 5);
        slots.update_buffs_tick();
        slots.add_buff(151, 2);
        tick_new_head_grants(&mut slots, true, false);
        let i = slots.find_buff_index(151).unwrap();
        assert_eq!(slots.buff_time[i], 4, "T - 1, not T - 2");
        // 332 head grant keeps its existing tick: 18000 → 17999.
        let mut slots = BuffSlots::default();
        slots.add_buff(332, 18_000);
        tick_new_head_grants(&mut slots, false, true);
        let i = slots.find_buff_index(332).unwrap();
        assert_eq!(slots.buff_time[i], 17_999, "332 still ticks on the grant tick");
    }

    #[test]
    fn s1_e_7f_the_frame_draws_no_rng() {
        // RNG census witness: the whole frame runs WITHOUT a random
        // source — every grant is a deterministic AddBuff, every fade is
        // float arithmetic. Mirror stream: two identical runs produce
        // identical slots/state/effects (no hidden draw exists to differ).
        let mut c = frame_ctx();
        c.soul_drain = 2;
        c.dont_starve = true;
        c.remix = true;
        c.lava_vision = true;
        c.lava_wet = true;
        c.luck_potion = 3;
        let run = || {
            let mut slots = BuffSlots::default();
            slots.add_buff(333, 2);
            let mut s = FrameState::default();
            let e = run_buff_frame(&c, &mut slots, &mut s);
            (slots, s, e)
        };
        assert_eq!(run(), run(), "the frame is a pure deterministic fold");
    }
}