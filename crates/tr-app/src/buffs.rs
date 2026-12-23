//! Player buff slots — the `buffType[44]` / `buffTime[44]` engine (`Player.AddBuff`
//! family, `Player.DelBuff`, the `UpdateBuffs` timer tick and the end-of-update
//! immune purge).
//!
//! Source map (all line numbers into `decompiled/Terraria/`):
//! - `Player.AddBuff` / helpers: `Player.cs:5258-5444`
//! - `Player.DelBuff`: `Player.cs:5446-5465`, `Player.ClearBuff`: `Player.cs:5467-5476`
//! - `Player.FindBuffIndex`: `Player.cs:5242-5256`
//! - `UpdateBuffs` timer head: `Player.cs:9940-9949`
//! - end-of-update immune purge: `Player.cs:26196-26202`
//! - `Player.maxBuffs = 44`: `Player.cs:1492`; `BuffID.Count = 401`: `BuffID.cs:973`
//! - the `Main.debuff` / `lightPet` / `vanityPet` / `meleeBuff` / `pvpBuff` tables are
//!   extracted verbatim from `Main.cs` (`debuff[20]` at `Main.cs:9151-9226`, `pvpBuff[20]`
//!   at `:9227-9246`, `meleeBuff[71]` at `:9247-9254`, `vanityPet[40]` at `:9500-9573`,
//!   `lightPet[19]` at `:9574-9585`).
//!
//! Per-buff *effects* (the long `UpdateBuffs` chain, `Player.cs:9950-12144`) are NOT
//! here — they land with M2-BUFF-3/4. This module is only the slot engine.

/// `Player.maxBuffs` (`Player.cs:1492`).
pub const MAX_BUFFS: usize = 44;
/// `BuffID.Count` (`BuffID.cs:973`) — the size of `Player.buffImmune`.
pub const BUFF_ID_COUNT: usize = 401;

/// `Main.debuff` — 76 entries, verbatim from `Main.cs:9151-9226`. Drives the
/// "first non-debuff slot" scan of `AddBuff_ActuallyTryToAddTheBuff`
/// (`Player.cs:5325-5337`); the empty slot id 0 is not in the set.
const DEBUFF_IDS: [i32; 76] = [
    20, 21, 22, 23, 24, 25, 28, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 43, 44, 46, 47, 67, 68,
    69, 70, 72, 80, 86, 87, 88, 89, 94, 103, 119, 120, 137, 144, 145, 146, 147, 148, 149, 153,
    156, 157, 158, 160, 163, 164, 169, 183, 186, 189, 194, 195, 196, 197, 199, 203, 204, 215,
    320, 321, 323, 324, 332, 333, 334, 344, 350, 353, 395, 397, 398, 399, 400,
];

/// `Main.lightPet` — 12 entries, verbatim from `Main.cs:9574-9585`.
const LIGHT_PET_IDS: [i32; 12] = [19, 27, 57, 101, 102, 152, 155, 190, 201, 294, 298, 299];

/// `Main.buffNoTimeDisplay` (`Main.cs:9360-9483`'s writes plus the
/// `BuffID.Sets.MountType` loop at `:9492-9499`) — the duration text hides
/// for these (`Main.TryGetBuffTime`, `Main.cs:44436-44450`). The last 66 ids
/// are the `CreateIntSet` keys of `BuffID.Sets.MountType`
/// (`ID/BuffID.cs:152`), where every mount buff is `!= -1`.
const BUFF_NO_TIME_DISPLAY: [i32; 190] = [
    19, 27, 28, 29, 34, 37, 38, 40, 41, 42, 43, 45, 49, 60, 62, 64, 68, 81, 82, 83, 90, 93, 95, 96,
    97, 98, 99, 100, 101, 102, 118, 125, 126, 128, 129, 130, 131, 132, 133, 134, 135, 136, 139,
    140, 141, 142, 143, 150, 159, 161, 162, 163, 165, 166, 168, 170, 171, 172, 182, 184, 186, 187,
    188, 193, 199, 200, 201, 202, 208, 210, 212, 213, 214, 216, 217, 219, 220, 222, 224, 226, 228,
    230, 231, 233, 235, 237, 239, 241, 243, 245, 247, 249, 251, 253, 255, 258, 259, 260, 261, 262,
    263, 264, 265, 266, 267, 268, 269, 271, 272, 274, 275, 276, 277, 278, 279, 280, 281, 282, 283,
    284, 285, 286, 287, 288, 289, 290, 291, 292, 293, 294, 295, 296, 297, 298, 299, 300, 301, 302,
    303, 304, 305, 312, 317, 318, 322, 325, 327, 328, 329, 330, 331, 334, 335, 338, 341, 342, 345,
    346, 348, 349, 351, 352, 353, 354, 355, 356, 365, 366, 370, 371, 372, 373, 374, 377, 378, 379,
    380, 381, 382, 384, 385, 386, 387, 388, 389, 390, 391, 392, 393, 394,
];

/// `Main.buffNoTimeDisplay[b]` — see [`BUFF_NO_TIME_DISPLAY`].
pub fn is_no_time_display(buff_type: i32) -> bool {
    in_set(&BUFF_NO_TIME_DISPLAY, buff_type)
}

/// `Main.persistentBuff[b]` (`Main.cs:9484-9491`): the eight rows vanilla
/// marks persistent (71 and 73..79). The dead tick keeps only these buffs;
/// every other slot is wiped (`Player.cs:17097-17104`).
const PERSISTENT_BUFF_IDS: [i32; 8] = [71, 73, 74, 75, 76, 77, 78, 79];

/// `Main.persistentBuff[b]` — see [`PERSISTENT_BUFF_IDS`].
pub fn is_persistent_buff(buff_type: i32) -> bool {
    in_set(&PERSISTENT_BUFF_IDS, buff_type)
}

/// `BuffID.Sets.NurseCannotRemoveDebuff` (`BuffID.cs:32`): the debuffs the
/// Nurse refuses to remove — they neither clear at the heal nor count in
/// `GetNurseHealCost`'s price (`Main.cs:41122-41132`/`:41128`).
// Sorted for `in_set`'s binary search — the C# `CreateBoolSet` order is
// preserved in the comment below.
const NURSE_CANNOT_REMOVE_DEBUFF: [i32; 20] = [
    // CreateBoolSet(28, 34, 87, 89, 21, 86, 199, 332, 333, 334, 165, 146,
    //               48, 158, 157, 350, 215, 147, 321, 43)
    21, 28, 34, 43, 48, 86, 87, 89, 146, 147, 157, 158, 165, 199, 215, 321,
    332, 333, 334, 350,
];

/// `BuffID.Sets.NurseCannotRemoveDebuff[b]` — see [`NURSE_CANNOT_REMOVE_DEBUFF`].
pub fn nurse_cannot_remove(buff_type: i32) -> bool {
    in_set(&NURSE_CANNOT_REMOVE_DEBUFF, buff_type)
}

/// `Main.vanityPet` — 74 entries, verbatim from `Main.cs:9500-9573`.
const VANITY_PET_IDS: [i32; 74] = [
    40, 41, 42, 45, 50, 51, 52, 53, 54, 55, 56, 61, 65, 66, 81, 82, 84, 85, 91, 92, 127, 136,
    154, 191, 200, 202, 217, 218, 219, 258, 259, 260, 261, 262, 264, 266, 267, 268, 274, 284,
    285, 286, 287, 288, 289, 290, 291, 292, 293, 295, 296, 297, 300, 301, 302, 303, 304, 317,
    327, 328, 329, 330, 331, 341, 345, 349, 351, 352, 354, 356, 371, 372, 373, 382,
];

/// `Main.meleeBuff` — 8 entries, verbatim from `Main.cs:9247-9254` (the flask buffs).
const MELEE_BUFF_IDS: [i32; 8] = [71, 73, 74, 75, 76, 77, 78, 79];

/// `Main.pvpBuff` — 20 entries, verbatim from `Main.cs:9227-9246`. Consulted by
/// the multiplayer remote-peer branch of `AddBuff` (`Player.cs:5264-5271`,
/// the `55 AddPlayerBuffPvP` send — `net_player_sync::add_buff_remote_pvp`).
const PVP_BUFF_IDS: [i32; 20] = [
    20, 24, 30, 31, 36, 39, 44, 69, 70, 103, 119, 120, 137, 320, 323, 324, 397, 398, 399, 400,
];

fn in_set(set: &[i32], buff_type: i32) -> bool {
    buff_type > 0 && set.binary_search(&buff_type).is_ok()
}

pub fn is_debuff(buff_type: i32) -> bool {
    in_set(&DEBUFF_IDS, buff_type)
}

pub fn is_light_pet(buff_type: i32) -> bool {
    in_set(&LIGHT_PET_IDS, buff_type)
}

pub fn is_vanity_pet(buff_type: i32) -> bool {
    in_set(&VANITY_PET_IDS, buff_type)
}

pub fn is_melee_buff(buff_type: i32) -> bool {
    in_set(&MELEE_BUFF_IDS, buff_type)
}

/// `BuffID.Sets.IsWellFed` (`ID/BuffID.cs:14`, `CreateBoolSet(26, 206, 207)`)
/// — the three Well Fed tiers. `QuickBuff_ShouldBotherUsingThisBuff`
/// (`Player.cs:5971-5975`) refuses a second well-fed buff while any tier
/// stands; the food-priority ladder (`Player.cs:5950-5959`) ranks the same
/// three ids. Distinct from [`is_fed_state`] (`IsFedState` adds the three
/// Exquisitely Stuffed ids 332-334).
pub fn is_well_fed(buff_type: i32) -> bool {
    matches!(buff_type, 26 | 206 | 207)
}

/// `Main.pvpBuff` — see [`PVP_BUFF_IDS`]. The `Player.AddBuff` remote-peer
/// gate (`Player.cs:5266`, the `55 AddPlayerBuffPvP` send); live callers are
/// the msg-55 reader (`app/netglue.rs:2087`) and the send helper
/// (`app/net_player_sync.rs:269`), so no `allow(dead_code)` is needed.
pub fn is_pvp_buff(buff_type: i32) -> bool {
    in_set(&PVP_BUFF_IDS, buff_type)
}

/// `BuffID.Sets.IsFedState` (`BuffID.cs:16`).
fn is_fed_state(buff_type: i32) -> bool {
    matches!(buff_type, 26 | 206 | 207 | 332 | 333 | 334)
}

/// `BuffID.Sets.TimeLeftDoesNotDecrease` (`BuffID.cs:22`).
fn time_left_does_not_decrease(buff_type: i32) -> bool {
    matches!(buff_type, 28 | 334 | 29 | 159 | 150 | 93 | 348 | 366)
}

/// `BuffID.Sets.BuffTimeIsExtendedWithGameDifficulty` (`BuffID.cs:28`).
fn buff_time_is_extended_with_game_difficulty(buff_type: i32) -> bool {
    matches!(
        buff_type,
        20 | 22 | 23 | 24 | 323 | 30 | 31 | 32 | 33 | 35 | 36 | 39 | 44 | 324 | 46 | 47 | 69
            | 70 | 80
    )
}

/// `BuffID.Sets.BuffTimeIsExtendedByDeadCellsPotionStationBuff` (`BuffID.cs:30`).
fn buff_time_is_extended_by_dead_cells_potion_station(buff_type: i32) -> bool {
    (1..=18).contains(&buff_type)
        || (104..=117).contains(&buff_type)
        || matches!(buff_type, 121 | 122 | 123 | 124 | 257 | 343)
}

/// `BuffID.Sets.AddBuffTimeAdditivelyToCap` (`BuffID.cs:34`,
/// `CreateIntSet(0, 94, 600, 383, 43200)`): returns the additive cap, 0 = none.
fn add_buff_time_additively_to_cap(buff_type: i32) -> i32 {
    match buff_type {
        94 => 600,
        383 => 43_200,
        _ => 0,
    }
}

/// The player's 44 buff slots plus the `buffImmune` table.
///
/// `resist_cold` / `dead_cells_potion_station` / `expert_mode` /
/// `master_mode` mirror `Player.resistCold`, `Player.deadCellsPotionStation`
/// and `Main.expertMode` / `Main.masterMode` (`Player.cs:1134`, `:2632`,
/// `Main.cs:2897-2899`). `buff_frame_wiring` (`fold_debuff`) ORs the per-tick
/// buff grants into `resist_cold`/`dead_cells_potion_station`
/// (`buff_frame_wiring.rs:712`, `:705`); both difficulty flags are stamped
/// from the world difficulty every
/// tick — `expert_mode` in `world_sim/player.rs` (`update_player`,
/// `app.expert_mode()`) and `master_mode` in `world_sim/npcs.rs`'s NPC tick
/// (`npc_master_mode(world)`), matching the live `Main.expertMode`/
/// `Main.masterMode` getters (a08-b01-4).
/// `ResetEffects` clears both flags per tick: `resist_cold` at `player.rs:16656`
/// (`update_with_grapple_pooled`) and `player.rs:9545` (`update_dead_impl`),
/// `dead_cells_potion_station` at `player.rs:16651`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuffSlots {
    /// `Player.buffType[44]`; 0 = empty slot.
    pub buff_type: [i32; MAX_BUFFS],
    /// `Player.buffTime[44]`, in ticks.
    pub buff_time: [i32; MAX_BUFFS],
    /// `Player.buffImmune[BuffID.Count]` (`Player.cs:1498`, `BuffID.cs:973`).
    pub buff_immune: [bool; BUFF_ID_COUNT],
    /// `Player.resistCold` - set by the Warmth buff (124, `Player.cs:10356-10359`)
    /// and cleared every tick by `ResetEffects`' `resistCold = false;`
    /// (`Player.cs:18835`, also `UpdateDead` `:17067`). The clear is wired per
    /// tick in `player.rs` (`update_with_grapple_pooled` `:16656`,
    /// `update_dead_impl` `:9545`).
    pub resist_cold: bool,
    /// c0499 — the pre-decrement `buffTime` of the 151 slot (0 when absent),
    /// stashed by [`BuffSlots::update_buffs_tick`] so the late head grant can
    /// apply C# `max(preHead, 2) - 1` (`Player.cs:5414`, `:9934`, `:9948`)
    /// (`buff_effects_frame::tick_new_head_grants`).
    pub tick_pre_151: i32,
    pub dead_cells_potion_station: bool,
    /// `Main.expertMode` (`Main.cs:2899`): `Main.Difficulty >= Expert`.
    pub expert_mode: bool,
    /// `Main.masterMode` (`Main.cs:2897`): `Main.Difficulty >= Master`. A
    /// Master world is also an Expert one, so
    /// `add_buff_determine_buff_time_to_add` reads `expert_mode` as the gate
    /// and this flag only picks 2.5 over 2.0 (`GameDifficultyData.cs:75`).
    pub master_mode: bool,
}

impl Default for BuffSlots {
    fn default() -> Self {
        Self {
            buff_type: [0; MAX_BUFFS],
            buff_time: [0; MAX_BUFFS],
            buff_immune: [false; BUFF_ID_COUNT],
            resist_cold: false,
            tick_pre_151: 0,
            dead_cells_potion_station: false,
            expert_mode: false,
            master_mode: false,
        }
    }
}

impl BuffSlots {
    /// `Player.AddBuff` (`Player.cs:5258-5293`) — the LOCAL apply path. The
    /// `Main.netMode == 1` remote-peer branch (`:5264-5271`, msg 55 +
    /// `Main.pvpBuff`) is the caller's gate (`net_player_sync::
    /// add_buff_remote_pvp`): a non-local target never reaches this apply.
    /// The port's `BuffSlots` has no whoAmI/netMode, so the remote gate lives
    /// at the App layer (the `pending_hurt_net` convention).
    pub fn add_buff(&mut self, buff_type: i32, time: i32) {
        self.add_buff_inner(buff_type, time, false);
    }

    /// `Player.AddBuff(type, time, fromNetPvP: true)` (`Player.cs:5258`,
    /// `:5282-5285`): the `55 AddPlayerBuffPvP` reader's call
    /// (`MessageBuffer.cs:2676-2689`) — the wire time is already final, so
    /// `AddBuff_DetermineBuffTimeToAdd` is skipped. W4-c27.
    pub fn add_buff_from_net_pvp(&mut self, buff_type: i32, time: i32) {
        self.add_buff_inner(buff_type, time, true);
    }

    fn add_buff_inner(&mut self, buff_type: i32, time: i32, from_net_pvp: bool) {
        // `Player.AddBuff`'s `buffImmune[type]` read (`Player.cs:5260`) is
        // unguarded in the C# — `type` is trusted there (`AddBuff` callers pass
        // a table id), so an out-of-range id throws. The port's ids can arrive
        // off the wire instead: `PlayerBuffPvp.buff_type` is a `u16` and the
        // msg-55 reader (`AddPlayerBuffPvP`, `MessageBuffer.cs:2676-2689`)
        // calls straight through, so any 401..=65535 would index past
        // `buffImmune[BuffID.Count]`. Drop the malformed id; this zero/range
        // guard is a PORT-ONLY defensive check — the C# `FindBuffIndex`
        // (`Player.cs:5242-5256`) and `AddBuff` have no such guard (they just
        // index `buffImmune[type]`). In-range ids keep the C# semantics bit
        // for bit.
        if buff_type <= 0 || buff_type as usize >= BUFF_ID_COUNT {
            return;
        }
        if self.buff_immune[buff_type as usize] {
            return;
        }
        if is_fed_state(buff_type) {
            for i in 0..MAX_BUFFS {
                if is_fed_state(self.buff_type[i]) {
                    self.del_buff(i);
                }
            }
        }
        // `:5282-5285` — `if (!fromNetPvP)` gates the time extension.
        let time = if from_net_pvp {
            time
        } else {
            self.add_buff_determine_buff_time_to_add(buff_type, time)
        };
        if !self.add_buff_try_updating_existing_buff_time(buff_type, time) {
            self.add_buff_remove_old_pet_buffs_of_matching_type(buff_type);
            self.add_buff_remove_old_melee_buffs_of_matching_type(buff_type);
            self.add_buff_reduce_time_of_related_buffs(buff_type);
            self.add_buff_actually_try_to_add_the_buff(buff_type, time);
        }
    }

    /// `Player.AddBuff_DetermineBuffTimeToAdd` (`Player.cs:5423-5444`). The
    /// C# is three *sequential* `if`s over one mutable `time`, so the stages
    /// compose (dead-cells × expert × resist-cold); they are not exclusive.
    fn add_buff_determine_buff_time_to_add(&self, buff_type: i32, time: i32) -> i32 {
        let mut time = time;
        // C# `(int)((float)time * 1.2f)` truncates toward zero; `as i32` matches.
        if self.dead_cells_potion_station
            && buff_time_is_extended_by_dead_cells_potion_station(buff_type)
        {
            time = (time as f32 * 1.2f32) as i32;
        }
        if self.expert_mode && buff_time_is_extended_with_game_difficulty(buff_type) {
            // `Player.cs:5429-5432`:
            // `if (Main.expertMode && BuffTimeIsExtendedWithGameDifficulty[type])
            //   time = (int)(GameDifficultyData.DebuffTimeMultiplier.Sample(
            //   Main.Difficulty) * (float)time);`
            // The curve is Classic 1 / Expert 2 / Master 2.5
            // (`GameDifficultyData.cs:75`); the gate is always false on
            // Classic, and `master_mode` picks 2.5 over 2.0 (the C# `(int)`
            // cast truncates toward zero, `as i32` matches).
            let multiplier = if self.master_mode { 2.5f32 } else { 2.0f32 };
            time = (multiplier * time as f32) as i32;
        }
        if self.resist_cold {
            match buff_type {
                46 => return time / 4,
                47 => return time / 2,
                _ => {}
            }
        }
        time
    }

    /// `Player.AddBuff_TryUpdatingExistingBuffTime` (`Player.cs:5397-5421`).
    fn add_buff_try_updating_existing_buff_time(&mut self, buff_type: i32, time: i32) -> bool {
        for i in 0..MAX_BUFFS {
            if self.buff_type[i] != buff_type {
                continue;
            }
            let cap = add_buff_time_additively_to_cap(buff_type);
            if cap > 0 {
                self.buff_time[i] += time;
                if self.buff_time[i] > cap {
                    self.buff_time[i] = cap;
                }
            } else if self.buff_time[i] < time {
                self.buff_time[i] = time;
            }
            return true;
        }
        false
    }

    /// `Player.AddBuff_RemoveOldPetBuffsOfMatchingType` (`Player.cs:5372-5395`).
    /// Unlike the melee loop below, the C# `for` here has **no** `i--`: after
    /// `DelBuff` compacts, the pet shifted into slot `i` is skipped.
    fn add_buff_remove_old_pet_buffs_of_matching_type(&mut self, buff_type: i32) {
        if is_light_pet(buff_type) {
            for i in 0..MAX_BUFFS {
                if is_light_pet(self.buff_type[i]) {
                    self.del_buff(i);
                }
            }
        }
        if !is_vanity_pet(buff_type) {
            return;
        }
        for j in 0..MAX_BUFFS {
            if is_vanity_pet(self.buff_type[j]) {
                self.del_buff(j);
            }
        }
    }

    /// `Player.AddBuff_RemoveOldMeleeBuffsOfMatchingType` (`Player.cs:5356-5370`).
    /// The C# `i--` after `DelBuff` rescans the index the compaction just filled.
    fn add_buff_remove_old_melee_buffs_of_matching_type(&mut self, buff_type: i32) {
        if !is_melee_buff(buff_type) {
            return;
        }
        let mut i = 0;
        while i < MAX_BUFFS {
            if self.buff_type[i] != buff_type && is_melee_buff(self.buff_type[i]) {
                self.del_buff(i);
            } else {
                i += 1;
            }
        }
    }

    /// `Player.AddBuff_ReduceTimeOfRelatedBuffs` (`Player.cs:5295-5318`): Warmth
    /// (124) shortens Chilled (46) to `max(5, t/4)` and Frozen (47) to
    /// `max(5, t/2)`, only when the time is above 5.
    fn add_buff_reduce_time_of_related_buffs(&mut self, buff_type: i32) {
        if buff_type != 124 {
            return;
        }
        for i in 0..MAX_BUFFS {
            let t = self.buff_time[i];
            if self.buff_type[i] == 46 && t > 5 {
                self.buff_time[i] = 5.max(t / 4);
            }
            if self.buff_type[i] == 47 && t > 5 {
                self.buff_time[i] = 5.max(t / 2);
            }
        }
    }

    /// `Player.AddBuff_ActuallyTryToAddTheBuff` (`Player.cs:5320-5354`): find the
    /// first non-debuff slot, then the first empty slot from there; when the tail
    /// has no empty slot, evict the first non-debuff buff and retry. A bar of 44
    /// debuffs rejects everything (the first scan finds no non-debuff slot).
    fn add_buff_actually_try_to_add_the_buff(&mut self, buff_type: i32, time: i32) -> bool {
        let mut num: i32 = -1;
        while num == -1 {
            let mut num2: i32 = -1;
            for i in 0..MAX_BUFFS {
                if !is_debuff(self.buff_type[i]) {
                    num2 = i as i32;
                    break;
                }
            }
            if num2 == -1 {
                return false;
            }
            for j in num2 as usize..MAX_BUFFS {
                if self.buff_type[j] == 0 {
                    num = j as i32;
                    break;
                }
            }
            if num == -1 {
                self.del_buff(num2 as usize);
            }
        }
        self.buff_type[num as usize] = buff_type;
        self.buff_time[num as usize] = time;
        true
    }

    /// `Player.DelBuff` (`Player.cs:5446-5465`). The compaction loop runs to
    /// `maxBuffs - 1`, so the last slot is never scanned: deleting from a
    /// completely full bar leaves a hole at 42 while slot 43 keeps its buff.
    /// Reproduced verbatim — it is observable through where `AddBuff` places the
    /// next buff.
    pub fn del_buff(&mut self, b: usize) {
        self.buff_time[b] = 0;
        self.buff_type[b] = 0;
        let mut num = 0usize;
        for i in 0..MAX_BUFFS - 1 {
            if self.buff_time[i] != 0 && self.buff_type[i] != 0 {
                if num < i {
                    self.buff_time[num] = self.buff_time[i];
                    self.buff_type[num] = self.buff_type[i];
                    self.buff_time[i] = 0;
                    self.buff_type[i] = 0;
                }
                num += 1;
            }
        }
    }

    /// `Player.ClearBuff` (`Player.cs:5467-5476`).
    pub fn clear_buff(&mut self, buff_type: i32) {
        for i in 0..MAX_BUFFS {
            if self.buff_type[i] == buff_type {
                self.del_buff(i);
            }
        }
    }

    /// `Player.CountBuffs` (`Player.cs:5478-5489`). Faithful quirk: the C#
    /// loop reads `buffType[num]` — the RUNNING COUNT, not the loop index
    /// (`for (i = 0; i < maxBuffs; i++) if (buffType[num] > 0) num++;`) —
    /// so it counts the LEADING RUN of non-empty slots and stops advancing
    /// at the first hole. `QuickBuff`'s full-bar gates (`Player.cs:5770`,
    /// `:5797`, `:5811`, `:5818`, `:5832`) read this, not a plain census.
    pub fn count_buffs(&self) -> i32 {
        let mut num = 0usize;
        for _ in 0..MAX_BUFFS {
            // The read index never exceeds 43: `num` advances at most once
            // per iteration and only AFTER the read (the C#'s bound too).
            if self.buff_type[num] > 0 {
                num += 1;
            }
        }
        num as i32
    }

    /// `Player.FindBuffIndex` (`Player.cs:5242-5256`). The C# reads
    /// `buffImmune[type]` and loops `buffTime[i] >= 1 && buffType[i] == type`
    /// with no zero/range guard (an out-of-range id throws there); the port's
    /// `buff_type <= 0 || >= BUFF_ID_COUNT` check is a defensive PORT-ONLY
    /// guard for wire-sourced ids — in-range ids match the C# bit for bit.
    pub fn find_buff_index(&self, buff_type: i32) -> Option<usize> {
        if buff_type <= 0 || buff_type as usize >= BUFF_ID_COUNT || self.buff_immune[buff_type as usize]
        {
            return None;
        }
        (0..MAX_BUFFS).find(|&i| self.buff_time[i] >= 1 && self.buff_type[i] == buff_type)
    }

    /// [`BuffSlots::find_buff_index`] without the live-time gate: the C# buff
    /// switch reads the slot it just decremented, so an expiry-tick entry
    /// (`buffTime == 0`, `buffType` still set, `Player.cs:9946-9950`) still
    /// runs its arm with time 0 (a08-po03-1). The same port-only range guard
    /// applies here.
    pub fn find_buff_slot_including_expired(&self, buff_type: i32) -> Option<usize> {
        if buff_type <= 0 || buff_type as usize >= BUFF_ID_COUNT {
            return None;
        }
        (0..MAX_BUFFS).find(|&i| self.buff_type[i] == buff_type)
    }

    /// The timer head of `Player.UpdateBuffs` (`Player.cs:9940-9949`): expired and
    /// empty slots are skipped, `TimeLeftDoesNotDecrease` ids never tick. The
    /// `whoAmI == Main.myPlayer` guard always holds in the single-player port.
    /// The mount refresh (`buffTime = 10`, `:9956-9959`) and the per-buff effect
    /// chain (`:9950-12144`) land with M2-MOUNT / M2-BUFF-3/4.
    ///
    /// c4467-c4476 — an occupied slot already at `buff_time <= 0` at loop entry
    /// is dead per the C# `:9942` skip (which runs BEFORE the `:9948` decrement)
    /// and stays dead until the `:25791-25797` purge. It is marked -1 here so
    /// the split arm passes' `< 0` gates (`buff_frame_wiring`, accessory,
    /// summon, lights, `holding_index` / starving-state `>= 0`) skip it: only a
    /// slot decremented 1 -> 0 THIS tick still reads `buff_time == 0` and runs
    /// its expiry-tick arm once.
    pub fn update_buffs_tick(&mut self) {
        // c0499 — stash the pre-decrement timer of the 151 slot (0 when
        // absent) for the late head grant's `max(preHead, 2) - 1`.
        let pre_151 = (0..MAX_BUFFS)
            .find(|&i| self.buff_type[i] == 151)
            .map_or(0, |i| self.buff_time[i]);
        self.tick_pre_151 = pre_151;
        for j in 0..MAX_BUFFS {
            if self.buff_type[j] <= 0 {
                continue;
            }
            if self.buff_time[j] <= 0 {
                self.buff_time[j] = -1;
                continue;
            }
            if !time_left_does_not_decrease(self.buff_type[j]) {
                self.buff_time[j] -= 1;
            }
        }
    }

    /// The per-frame `buffImmune` reset (`Player.cs:25742-25745`): every entry
    /// clears at the head of `Player.Update`, before `UpdateBuffs` re-grants this
    /// frame's immunities (Wet: 24/323/67, `Player.cs:11823-11825`) and long
    /// before the end-of-update purge consumes them.
    pub fn reset_buff_immune(&mut self) {
        self.buff_immune = [false; BUFF_ID_COUNT];
    }

    /// The end-of-update immune purge (`Player.cs:26196-26202`). Like the C#, the
    /// loop does not rescan after `DelBuff`: the buff compacted into slot `i` is
    /// skipped for this frame.
    pub fn purge_immune_buffs(&mut self) {
        for i in 0..MAX_BUFFS {
            let t = self.buff_type[i];
            if t > 0 && self.buff_time[i] > 0 && self.buff_immune[t as usize] {
                self.del_buff(i);
            }
        }
    }

    /// Types of the occupied slots, in slot order (HUD/test helper).
    pub fn active_types(&self) -> Vec<i32> {
        self.buff_type
            .iter()
            .copied()
            .filter(|&t| t > 0)
            .collect()
    }

    /// Number of occupied slots (HUD/test helper).
    pub fn active_count(&self) -> usize {
        self.buff_type.iter().filter(|&&t| t > 0).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Valid buff ids that are in none of the exclusion sets, ascending. Tests must
    /// use real ids: `buffImmune[type]` is a `BuffID.Count`-sized array in the C# too
    /// (`BuffID.cs:973`), so an out-of-range id would throw there as well.
    fn safe_ids() -> Vec<i32> {
        (1..BUFF_ID_COUNT as i32)
            .filter(|&id| {
                !is_debuff(id)
                    && !is_light_pet(id)
                    && !is_vanity_pet(id)
                    && !is_melee_buff(id)
                    && !is_fed_state(id)
                    && add_buff_time_additively_to_cap(id) == 0
                    && id != 124 // Warmth rewrites the 46/47 times
            })
            .collect()
    }

    /// Fill the first `n` slots with distinct positive buff ids; returns them.
    fn fill(b: &mut BuffSlots, n: usize) -> Vec<i32> {
        let ids: Vec<i32> = safe_ids().into_iter().take(n).collect();
        for (i, &id) in ids.iter().enumerate() {
            b.buff_type[i] = id;
            b.buff_time[i] = 100;
        }
        ids
    }

    #[test]
    fn add_to_empty_occupies_first_slot() {
        let mut b = BuffSlots::default();
        b.add_buff(2, 60);
        assert_eq!(b.buff_type[0], 2);
        assert_eq!(b.buff_time[0], 60);
        assert_eq!(b.active_count(), 1);
    }

    #[test]
    fn re_add_takes_max_not_additive() {
        let mut b = BuffSlots::default();
        b.add_buff(2, 60);
        b.add_buff(2, 30); // existing 60 > 30 → unchanged
        assert_eq!(b.buff_time[0], 60);
        b.add_buff(2, 90); // 90 > 60 → raised
        assert_eq!(b.buff_time[0], 90);
    }

    #[test]
    fn additive_caps_94_and_383() {
        let mut b = BuffSlots::default();
        b.add_buff(94, 500); // Mana Sickness cap 600 (BuffID.cs:34)
        b.add_buff(94, 500);
        assert_eq!(b.buff_time[0], 600);
        b.add_buff(383, 43_000); // luck kite cap 43200
        b.add_buff(383, 500);
        assert_eq!(b.buff_time[1], 43_200);
    }

    #[test]
    fn fed_state_wipes_previous_fed_buffs() {
        let mut b = BuffSlots::default();
        b.add_buff(206, 1000); // WellFed2
        b.add_buff(2, 1000); // a positive buff that must survive the wipe
        b.add_buff(26, 100); // WellFed — all IsFedState wiped first (Player.cs:5272-5281)
        assert!(!b.active_types().contains(&206));
        assert!(b.active_types().contains(&2));
        assert!(b.active_types().contains(&26));
    }

    #[test]
    fn light_and_vanity_pets_are_exclusive() {
        let mut b = BuffSlots::default();
        b.add_buff(19, 1000); // light pet
        b.add_buff(57, 1000); // other light pet replaces it
        assert!(b.active_types().contains(&57));
        assert!(!b.active_types().contains(&19));
        b.add_buff(40, 1000); // vanity pet
        b.add_buff(42, 1000); // other vanity pet replaces it
        assert!(b.active_types().contains(&42));
        assert!(!b.active_types().contains(&40));
        assert!(b.active_types().contains(&57)); // light pet untouched
    }

    #[test]
    fn melee_buffs_are_exclusive_with_rescan() {
        let mut b = BuffSlots::default();
        b.add_buff(73, 1000);
        b.add_buff(2, 1000); // a positive buff survives melee exclusivity
        b.add_buff(74, 1000); // removes 73 (Player.cs:5356-5370)
        let types = b.active_types();
        assert!(types.contains(&74) && types.contains(&2) && !types.contains(&73));
        b.add_buff(71, 1000); // weapon-imbue flask removes 74
        let types = b.active_types();
        assert_eq!(types.len(), 2);
        assert!(types.contains(&71) && types.contains(&2));
    }

    #[test]
    fn warmth_reduces_chilled_and_frozen() {
        let mut b = BuffSlots::default();
        b.add_buff(46, 100);
        b.add_buff(47, 100);
        b.add_buff(124, 60); // Warmth (Player.cs:5295-5318)
        let chilled = b.find_buff_index(46).unwrap();
        let frozen = b.find_buff_index(47).unwrap();
        assert_eq!(b.buff_time[chilled], 25); // max(5, 100/4)
        assert_eq!(b.buff_time[frozen], 50); // max(5, 100/2)
        // A second Warmth while already active only refreshes its timer —
        // `try_updating_existing_buff_time` short-circuits before the reduction
        // (Player.cs:5286-5292).
        b.add_buff(124, 60);
        assert_eq!(b.buff_time[b.find_buff_index(46).unwrap()], 25);
        // Fresh Warmth on a small Chilled time clamps to the floor of 5.
        let mut c = BuffSlots::default();
        c.add_buff(46, 6);
        c.add_buff(124, 60);
        assert_eq!(c.buff_time[c.find_buff_index(46).unwrap()], 5); // max(5, 6/4=1)
    }

    #[test]
    fn resist_cold_shortens_chilled_and_frozen_on_add() {
        let mut b = BuffSlots::default();
        b.resist_cold = true;
        b.add_buff(46, 100);
        assert_eq!(b.buff_time[0], 25); // Player.cs:5433-5444
        b.add_buff(47, 100);
        assert_eq!(b.buff_time[1], 50);
        b.resist_cold = false;
        b.add_buff(2, 100); // unaffected types pass through
        assert_eq!(b.buff_time[2], 100);
    }

    /// W4-f12 closeout item 3 — the stack-count SOURCE census
    /// (research/W4-f12-closeout.md): the HUD xN is NEVER a buff-stack
    /// count — `AddBuff` has no stack field at all. The full per-buff
    /// re-grant semantics: DEFAULT = refresh-to-max (`:5414-5418`, never
    /// additive, never a second slot); the ONLY additive ids are 94
    /// (cap 600) and 383 (cap 43200) (`BuffID.cs:34`); the tier families
    /// "stack" by REPLACING the id (fed wipe `:5272-5281`, pet/melee
    /// exclusivity, the orb/nebula ladders' clear+regrant) — one slot per
    /// id always. The xN text source is the 28-handler
    /// `ownedProjectileCounts` sum (ui/resources.rs `buff_text`), which
    /// beats the timer (`Main.cs:44462-44468`).
    #[test]
    fn w4_f12_closeout_regrant_is_refresh_except_the_two_additive_ids() {
        let mut b = BuffSlots::default();
        // DEFAULT refresh-to-max: a shorter re-grant never lowers, a longer
        // one raises, and NO second slot ever appears for the same id.
        b.add_buff(2, 600);
        b.add_buff(2, 60);
        assert_eq!(b.buff_time[0], 600, "max, not additive (:5414)");
        b.add_buff(2, 900);
        assert_eq!(b.buff_time[0], 900);
        assert_eq!(b.active_count(), 1, "one slot per id");
        // 94 Mana Sickness: additive to 600 (the f49 drink path re-arms
        // 300 per potion — two drinks inside the window stack the TIME).
        let mut m = BuffSlots::default();
        m.add_buff(94, 300);
        m.add_buff(94, 300);
        assert_eq!(m.buff_time[0], 600, "additive (:5406-5413)");
        m.add_buff(94, 300);
        assert_eq!(m.buff_time[0], 600, "capped (BuffID.cs:34)");
        // 383 Kite: additive to 43200 — the second additive id.
        let mut k = BuffSlots::default();
        k.add_buff(383, 43_000);
        k.add_buff(383, 400);
        assert_eq!(k.buff_time[0], 43_200);
        // The fed family REPLACES (the IsFedState wipe): tier upgrades are
        // id swaps, not stacks — the xN of a minion buff counts PROJECTILES.
        let mut f = BuffSlots::default();
        f.add_buff(26, 1000);
        f.add_buff(206, 1000);
        assert_eq!(f.active_count(), 1, "the fed wipe (:5272-5281)");
        assert!(f.active_types().contains(&206));
    }

    #[test]
    fn dead_cells_station_extends_by_1_2_truncating() {
        let mut b = BuffSlots::default();
        b.dead_cells_potion_station = true;
        b.add_buff(1, 100); // in BuffTimeIsExtendedByDeadCellsPotionStationBuff
        assert_eq!(b.buff_time[0], 120);
        b.add_buff(7, 7); // 8.4 → 8 (C# (int) cast truncates)
        assert_eq!(b.buff_time[1], 8);
        b.add_buff(100, 100); // not in the set
        assert_eq!(b.buff_time[2], 100);
    }

    #[test]
    fn full_positive_bar_evicts_first_positive_into_the_quirk_hole() {
        let mut b = BuffSlots::default();
        let ids = fill(&mut b, MAX_BUFFS);
        let extra = safe_ids()[MAX_BUFFS]; // a 45th distinct positive id
        b.add_buff(extra, 100);
        // DelBuff(0) compacts 1..=42 → 0..=41 and leaves a hole at 42 (the
        // `i < maxBuffs - 1` bound, Player.cs:5451); slot 43 keeps its buff.
        // The next AddBuff scan finds that hole, so the new buff lands at 42.
        assert_eq!(b.active_count(), MAX_BUFFS);
        assert!(b.active_types().contains(&extra));
        assert_eq!(b.buff_type[42], extra);
        assert_eq!(b.buff_type[43], ids[43]); // slot 43 keeps its original buff
        assert_eq!(b.buff_type[0], ids[1]); // first positive evicted
    }

    #[test]
    fn debuff_time_multiplier_follows_the_difficulty_curve() {
        // `GameDifficultyData.DebuffTimeMultiplier` (`GameDifficultyData.cs:75`):
        // Classic 1 / Expert 2 / Master 2.5, sampled only under the
        // `Main.expertMode` gate (`Player.cs:5429-5432`). On Fire (20) is one of
        // the `BuffTimeIsExtendedWithGameDifficulty` ids.
        let mut classic = BuffSlots::default();
        classic.add_buff(20, 100);
        assert_eq!(classic.buff_time[0], 100, "classic: the gate is false");
        let mut expert = BuffSlots {
            expert_mode: true,
            ..BuffSlots::default()
        };
        expert.add_buff(20, 100);
        assert_eq!(expert.buff_time[0], 200, "expert: x2");
        let mut master = BuffSlots {
            expert_mode: true,
            master_mode: true,
            ..BuffSlots::default()
        };
        master.add_buff(20, 7);
        assert_eq!(master.buff_time[0], 17, "master: x2.5, 17.5 truncates");
    }

    #[test]
    fn full_debuff_bar_rejects_everything() {
        let mut b = BuffSlots::default();
        for (i, &id) in DEBUFF_IDS.iter().enumerate().take(MAX_BUFFS) {
            b.buff_type[i] = id;
            b.buff_time[i] = 100;
        }
        b.add_buff(400, 100); // debuff not already present — no slot to evict
        b.add_buff(2, 100); // positive — same rejection (Player.cs:5334-5337)
        // Neither requested id may appear, and the bar is untouched: 400 is a
        // debuff (no non-debuff slot to find) and 2 would need one too.
        assert!(!b.active_types().contains(&400));
        assert!(!b.active_types().contains(&2));
        assert_eq!(b.active_types(), DEBUFF_IDS[..MAX_BUFFS].to_vec());
    }

    #[test]
    fn mixed_bar_debuff_evicts_a_positive_buff() {
        let mut b = BuffSlots::default();
        for i in 0..40 {
            b.buff_type[i] = DEBUFF_IDS[i]; // 40 debuffs
            b.buff_time[i] = 100;
        }
        let safe = safe_ids();
        for i in 40..44 {
            b.buff_type[i] = safe[i - 40]; // 4 positives
            b.buff_time[i] = 100;
        }
        b.add_buff(400, 100); // debuff not yet present — needs a slot
        assert_eq!(b.active_count(), MAX_BUFFS);
        assert!(b.active_types().contains(&400));
        // The first non-debuff slot (40) was evicted to make room.
        assert!(!b.active_types().contains(&safe[0]));
    }

    #[test]
    fn del_buff_quirk_leaves_hole_at_42_when_full() {
        let mut b = BuffSlots::default();
        let ids = fill(&mut b, MAX_BUFFS);
        b.del_buff(0);
        assert_eq!(b.buff_type[0], ids[1]); // compacted left
        assert_eq!(b.buff_type[41], ids[42]); // last scanned slot lands at 41
        assert_eq!(b.buff_type[42], 0); // hole — slot 42 is never scanned
        assert_eq!(b.buff_type[43], ids[43]); // slot 43 untouched
    }

    #[test]
    fn tick_decrements_and_honors_time_left_does_not_decrease() {
        let mut b = BuffSlots::default();
        b.add_buff(2, 3);
        b.add_buff(28, 100); // TimeLeftDoesNotDecrease (BuffID.cs:22)
        b.add_buff(159, 100); // also frozen
        for _ in 0..5 {
            b.update_buffs_tick();
        }
        // 3 -> 2 -> 1 -> 0 (the expiry tick, arm still runs) -> -1 (already
        // dead at loop entry, C# `:9942` skip; c4467-c4476 sentinel).
        assert_eq!(b.buff_time[0], -1);
        assert_eq!(b.buff_time[1], 100);
        assert_eq!(b.buff_time[2], 100);
    }

    #[test]
    fn immune_blocks_add_and_purge_removes_active() {
        let mut b = BuffSlots::default();
        b.buff_immune[24] = true; // OnFire immunity (Obsidian Skin sets this)
        b.add_buff(24, 100); // blocked by the first guard (Player.cs:5260)
        assert_eq!(b.active_count(), 0);
        b.add_buff(20, 100);
        b.buff_immune[20] = true;
        b.purge_immune_buffs(); // Player.cs:26196-26202
        assert_eq!(b.active_count(), 0);
    }

    #[test]
    fn find_buff_index_and_clear_buff() {
        let mut b = BuffSlots::default();
        assert_eq!(b.find_buff_index(2), None);
        b.add_buff(2, 60);
        b.add_buff(3, 60);
        let idx = b.find_buff_index(3).unwrap();
        assert_eq!(b.buff_type[idx], 3);
        b.buff_immune[2] = true;
        assert_eq!(b.find_buff_index(2), None); // immune hides the buff (Player.cs:5244)
        b.clear_buff(3);
        assert!(!b.active_types().contains(&3));
        assert!(b.active_types().contains(&2));
    }

    #[test]
    fn pvp_and_melee_sets_are_consistent_with_the_c_sharp_tables() {
        // Spot-check the verbatim extraction against known anchors.
        assert!(is_debuff(20) && is_debuff(400));
        assert!(!is_debuff(0) && !is_debuff(1));
        assert!(is_light_pet(19) && !is_light_pet(40));
        assert!(is_vanity_pet(40) && !is_vanity_pet(19));
        assert!(is_melee_buff(71) && is_melee_buff(79) && !is_melee_buff(72));
        assert!(is_pvp_buff(20) && is_pvp_buff(400));
    }

    /// Port-only defensive guard (NOT in C# `FindBuffIndex`/`AddBuff`, which
    /// index `buffImmune[type]` unguarded — `Player.cs:5242-5256`, `:5260`):
    /// zero, negative and >= `BuffID.Count` ids are dropped instead of
    /// indexing out of range.
    #[test]
    fn port_only_range_guard_drops_zero_negative_and_out_of_range_ids() {
        let mut b = BuffSlots::default();
        for id in [-1, 0, BUFF_ID_COUNT as i32, 65535] {
            assert_eq!(b.find_buff_index(id), None);
            assert_eq!(b.find_buff_slot_including_expired(id), None);
            b.add_buff(id, 60);
        }
        assert_eq!(b.active_count(), 0);
        // A zero id must not resolve to an empty slot either.
        b.buff_type[0] = 2;
        b.buff_time[0] = 60;
        assert_eq!(b.find_buff_slot_including_expired(0), None);
    }
}
