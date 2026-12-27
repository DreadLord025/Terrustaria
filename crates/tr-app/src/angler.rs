//! The Angler's quest (`Main.AnglerQuestSwap` / `Main.NPCChatText_DoAnglerQuest`
//! / `Player.GetAnglerReward`) — M4-TOWN-15.
//!
//! The vanilla keeps the quest on the Main statics: a 41-entry item pool
//! (`Main.anglerQuestItemNetIDs`, `Main.cs:1888-1895`), a per-day re-roll
//! (`AnglerQuestSwap`, `Main.cs:3967-4115`) that runs from
//! `UpdateTime_StartDay` (`Main.cs:67206-67215`, call at `:67214`), a turn-in
//! (`NPCChatText_DoAnglerQuest`, `Main.cs:41297-41333`) and a four-part
//! reward (`Player.GetAnglerReward`, `Player.cs:57033-57043`).
//! The port carries the state on the World (the single player collapses
//! `anglerWhoFinishedToday`'s name list to one flag) and this module holds
//! the pool, the roll ladder and the reward table.

use tr_core::UnifiedRandom;

/// `Main.anglerQuestItemNetIDs` (`Main.cs:1888-1895`): the 41 quest fish —
/// the 39 Dye/Trap/Oyster/Boot/Mucus rows 2450-2488 plus the two Legendary
/// quest fish 4393/4394.
pub const QUEST_POOL: [u16; 41] = [
    2450, 2451, 2452, 2453, 2454, 2455, 2456, 2457, 2458, 2459, 2460, 2461, 2462, 2463, 2464, 2465,
    2466, 2467, 2468, 2469, 2470, 2471, 2472, 2473, 2474, 2475, 2476, 2477, 2478, 2479, 2480, 2481,
    2482, 2483, 2484, 2485, 2486, 2487, 2488, 4393, 4394,
];

/// `Main.AnglerQuestSwap`'s `flag` (`Main.cs:3975`): the "any progression"
/// gate the 2476/2453/2473 rows need — `downedBoss1 || downedBoss2 ||
/// downedBoss3 || hardMode || downedSlimeKing || downedQueenBee` (the port's
/// `downed_eoc`/`downed_eow`/`downed_skeletron` are the C#'s Boss1/2/3).
#[derive(Clone)]
pub struct QuestGates {
    pub hard_mode: bool,
    pub crimson: bool,
    pub downed_boss1: bool,
    pub downed_boss2: bool,
    pub downed_boss3: bool,
    pub downed_slime_king: bool,
    pub downed_queen_bee: bool,
    /// `Main.isThereAWorldSurface` — the constants-off "don't starve" seed.
    pub has_world_surface: bool,
}

/// `Player.GetAnglerRewardRarityMultiplier` (`Player.cs:57045-57061`): the
/// rarity reduction that scales every reward denominator. The C# multiplies
/// the tier result by 0.9.
pub fn reward_rarity_multiplier(quests_done: i32) -> f32 {
    let tier = if quests_done <= 50 {
        1.0 - quests_done as f32 * 0.01
    } else if quests_done <= 100 {
        0.5 - (quests_done - 50) as f32 * 0.005
    } else if quests_done > 150 {
        0.15
    } else {
        0.25 - (quests_done - 100) as f32 * 0.002
    };
    tier * 0.9
}

/// The one-reward-item record the C#'s `QuickSpawnItem` calls produce — the
/// port spawns the drops from the caller.
#[derive(Clone, Debug, PartialEq)]
pub struct RewardLine {
    pub item: u16,
    pub stack: u32,
}

/// The per-grant sink (`QuickSpawnItem`'s `GetOrDropItem` consumer,
/// `Player.cs:7174-7187`): the C# hands EACH rolled reward line to
/// `GetOrDropItem` the moment its sub-reward rolls it, so an inventory
/// overflow's `Item.NewItem` scatter draws interleave with the later
/// sub-reward rolls. A plain `Vec<RewardLine>` only collects; the turn-in
/// passes a sink that fills/overspills inline.
pub trait RewardSink {
    fn grant(&mut self, line: RewardLine, rng: &mut UnifiedRandom);
}

impl RewardSink for Vec<RewardLine> {
    fn grant(&mut self, line: RewardLine, _rng: &mut UnifiedRandom) {
        self.push(line);
    }
}

/// `Main.AnglerQuestSwap` (`Main.cs:3967-4115`): the per-day quest re-roll.
///
/// The `netMode == 1` early return, the `anglerWhoFinishedToday.Clear()` and
/// `anglerQuestFinished = false` day reset ride the caller (the World's
/// fields); this rolls the pool with the vanilla's reject ladder — a rejected
/// id draws a fresh `Next(41)` (the global `Main.rand` stream, so the
/// re-rolls consume it in order). The stream is the caller's
/// `UpdateTime` (the swap runs from `UpdateTime_StartDay`,
/// `Main.cs:67206-67215`).
pub fn angler_quest_swap(gates: &QuestGates, rng: &mut UnifiedRandom) -> u16 {
    // `:3975`'s progression gate.
    let progressed = gates.downed_boss1
        || gates.downed_boss2
        || gates.downed_boss3
        || gates.hard_mode
        || gates.downed_slime_king
        || gates.downed_queen_bee;
    loop {
        let idx = rng.next_max(41) as usize;
        let item = QUEST_POOL[idx];
        // The reject ladder, in the C#'s if-order.
        let mut reject = false;
        if item == 2454 && (!gates.hard_mode || gates.crimson) {
            reject = true;
        }
        if item == 2457 && gates.crimson {
            reject = true;
        }
        if item == 2462 && !gates.hard_mode {
            reject = true;
        }
        if item == 2463 && (!gates.hard_mode || !gates.crimson) {
            reject = true;
        }
        if item == 2465 && !gates.hard_mode {
            reject = true;
        }
        if item == 2468 && !gates.hard_mode {
            reject = true;
        }
        if item == 2471 && !gates.hard_mode {
            reject = true;
        }
        if item == 2473 && !gates.hard_mode {
            reject = true;
        }
        if item == 2477 && !gates.crimson {
            reject = true;
        }
        if item == 2480 && !gates.hard_mode {
            reject = true;
        }
        if item == 2483 && !gates.hard_mode {
            reject = true;
        }
        if item == 2484 && !gates.hard_mode {
            reject = true;
        }
        if item == 2485 && gates.crimson {
            reject = true;
        }
        if (item == 2476 || item == 2453 || item == 2473) && !progressed {
            reject = true;
        }
        // `:4038-4112`: the no-surface world's exclusions.
        if !gates.has_world_surface {
            const NO_SURFACE: [u16; 18] = [
                2476, 2479, 2480, 2452, 2453, 2481, 2483, 2456, 2458, 2459, 2461, 2467, 2468, 2487,
                2488, 2470, 2473, 2474,
            ];
            if NO_SURFACE.contains(&item) {
                reject = true;
            }
        }
        if !reject {
            return idx as u16;
        }
    }
}

/// `Player.GetAnglerReward` (`Player.cs:57033-57043`): the four sub-rolls in
/// the C#'s order — MainReward, Decoration, Money, Bait — each on the global
/// `Main.rand` stream.
///
/// `owned_ids` is the reward's accessory filter input
/// (`DropAnglerAccByMissing`'s inventory/armor/bank/loadout scan,
/// `Player.cs:57336-57395`): the caller collects the inventory, the armor
/// slots, the four banks and the three stored loadouts' Armor
/// (`:57371-57378`, W4-g55 loadout-rest — the Dye arrays are not scanned).
/// The price adjustment is the Angler's mood multiplier (the merchant's
/// `currentShoppingSettings.PriceAdjustment`, `:57038`).
pub fn angler_reward(
    quests_done: i32,
    hard_mode: bool,
    expert_mode: bool,
    quest_item: u16,
    price_adjustment: f32,
    owned_ids: &[u16],
    rng: &mut UnifiedRandom,
) -> Vec<RewardLine> {
    let mut lines = Vec::new();
    angler_reward_into(
        quests_done,
        hard_mode,
        expert_mode,
        quest_item,
        price_adjustment,
        owned_ids,
        rng,
        &mut lines,
    );
    lines
}

/// The inline-sink form of [`angler_reward`]: each `QuickSpawnItem` line is
/// handed to `out` AT ITS C# CALL SITE inside its sub-reward (MainReward
/// including the 2418/2419 and 2499/2500 pair drops, then Decoration, Money,
/// Bait — `Player.cs:57191-57333`), so an overflow's scatter draws interleave
/// with the later sub-reward rolls.
pub fn angler_reward_into<S: RewardSink + ?Sized>(
    quests_done: i32,
    hard_mode: bool,
    expert_mode: bool,
    quest_item: u16,
    price_adjustment: f32,
    owned_ids: &[u16],
    rng: &mut UnifiedRandom,
    out: &mut S,
) {
    let rarity = reward_rarity_multiplier(quests_done);
    let reduction = rarity * ((price_adjustment + 1.0) / 2.0);
    reward_main(quests_done, hard_mode, quest_item, reduction, owned_ids, rng, out);
    reward_decoration(quests_done, reduction, rng, out);
    reward_money(quests_done, hard_mode, expert_mode, rng, out);
    reward_bait(quests_done, reduction, rng, out);
}

/// `Player.GetAnglerReward_MainReward` (`Player.cs:57063-57210`): the
/// milestone table (5/10/15/20/25/30 quests), the hardmode 2451 fish rows,
/// the scaled rarity rolls and the accessory pool.
fn reward_main<S: RewardSink + ?Sized>(
    quests_done: i32,
    hard_mode: bool,
    quest_item: u16,
    reduction: f32,
    owned_ids: &[u16],
    rng: &mut UnifiedRandom,
    out: &mut S,
) {
    let item = match quests_done {
        5 => Some(2428u16),
        10 => Some(2367),
        15 => Some(2368),
        20 => Some(2369),
        25 => Some(3031),
        30 => Some(2294),
        _ => None,
    };
    let picked = if let Some(mile) = item {
        Some((mile, 1u32))
    } else {
        // `:57089-57098`: the 2451 quest-fish row (the Jellyfish). The
        // hardmode arm is UNCONDITIONAL (always `SetDefaults(5303/5302)` and
        // exactly one `Next(2)` draw, I10-2); the classic arm keeps its
        // `Next(2) == 0` gate before the reward draw.
        let mut picked = None;
        if quest_item == 2451 && hard_mode {
            picked = Some((if rng.next_max(2) == 0 { 5303 } else { 5302 }, 1));
        } else if quest_item == 2451 && !hard_mode && rng.next_max(2) == 0 {
            picked = Some((if rng.next_max(2) == 0 { 5303 } else { 5302 }, 1));
        }
        if picked.is_none() {
            // `:57099-57111`: the accessory bookkeeping (the C# computes the
            // failure product the `DropAnglerAccByMissing` arm reads).
            let wanted: [u16; 7] = [2373, 2374, 2375, 3120, 3037, 3096, 5139];
            let mut num = 1.0f32;
            for _ in 0..3 {
                num *= 1.0 - 1.0 / (40.0 * reduction) as i32 as f32;
            }
            for _ in 0..3 {
                num *= 1.0 - 1.0 / (30.0 * reduction) as i32 as f32;
            }
            let num2 = (1.0 - num * (1.0 - 1.0 / (25.0 * reduction) as i32 as f32)) * 0.8;
            if quests_done > 75 && rng.next_max((250.0 * reduction) as i32) == 0 {
                picked = Some((2294, 1));
            } else if hard_mode && quests_done > 25 && rng.next_max((100.0 * reduction) as i32) == 0
            {
                picked = Some((2422, 1));
            } else if hard_mode && quests_done > 10 && rng.next_max((70.0 * reduction) as i32) == 0 {
                picked = Some((2494, 1));
            } else if quests_done > 10 && rng.next_max((70.0 * reduction) as i32) == 0 {
                picked = Some((3031, 1));
            } else if quests_done > 10 && rng.next_max((70.0 * reduction) as i32) == 0 {
                picked = Some((3032, 1));
            } else if rng.next_max((80.0 * reduction) as i32) == 0 {
                picked = Some((3183, 1));
            } else if rng.next_max((60.0 * reduction) as i32) == 0 {
                picked = Some((2360, 1));
            } else if rng.next_max((60.0 * reduction) as i32) == 0 {
                picked = Some((4067, 1));
            } else if rng.next_max((80.0 * reduction) as i32) == 0 {
                picked = Some((2417, 1));
            } else if rng.next_max((80.0 * reduction) as i32) == 0 {
                picked = Some((2498, 1));
            } else {
                // `:57162-57172`: the missing-accessory pool.
                let mut pool: Vec<u16> = wanted.to_vec();
                for id in owned_ids {
                    remove_acc_options(&mut pool, *id);
                }
                // `DropAnglerAccByMissing`'s inner gate (`Player.cs:57379-57395`):
                // a non-empty pool sets `botheredRollingForADrop` and draws
                // one `NextDouble() < totalChance`; a pass picks
                // `NextFromList(pool)`.
                let mut bothered = false;
                if pool.is_empty() {
                    picked = None;
                } else {
                    bothered = true;
                    if rng.next_double() < num2 as f64 {
                        picked =
                            Some((pool[rng.next_max(pool.len() as i32) as usize], 1));
                    }
                }
                // The caller's fallback keeps the C# `!botheredRollingForADrop`
                // gate (`Player.cs:57167`) — a bothered miss must NOT draw
                // again.
                if picked.is_none() && !bothered && rng.next_double() < num2 as f64 {
                    picked = Some((wanted[rng.next_max(7) as usize], 1));
                }
                picked = picked.or_else(|| {
                    // `:57173-57187`: the three potion rows, `Next(3)` and
                    // the `Next(2, 6)` stack.
                    Some((
                        match rng.next_max(3) {
                            0 => 2354,
                            1 => 2355,
                            _ => 2356,
                        },
                        rng.next_range(2, 6) as u32,
                    ))
                });
            }
        }
        picked
    };
    if let Some((id, stack)) = picked {
        out.grant(RewardLine { item: id, stack }, rng);
        // `:57192-57209`: the two accessory pairs ride their own drops.
        if id == 2417 {
            out.grant(RewardLine { item: 2418, stack: 1 }, rng);
            out.grant(RewardLine { item: 2419, stack: 1 }, rng);
        } else if id == 2498 {
            out.grant(RewardLine { item: 2499, stack: 1 }, rng);
            out.grant(RewardLine { item: 2500, stack: 1 }, rng);
        }
    }
}

/// `Player.RemoveAnglerAccOptionsFromRewardPool` (`Player.cs:57397-57434`):
/// an owned item removes its row — and the upgrade families remove their
/// three ingredients (3721/5064 = the Angler & Lavaproof Tackle Bags → the
/// fishing-accessory 2373 High Test Fishing Line / 2374 Angler Earring /
/// 2375 Tackle Box; 3036/3123/3124/5358-5361 the Fish Finder/PDA/Cell/
/// Shellphone line; 5140-5146 the fishing bobbers).
fn remove_acc_options(pool: &mut Vec<u16>, owned: u16) {
    match owned {
        3721 | 5064 => {
            pool.retain(|v| !matches!(v, 2373 | 2374 | 2375));
        }
        3036 | 3123 | 3124 | 5358 | 5359 | 5360 | 5361 => {
            pool.retain(|v| !matches!(v, 3120 | 3037 | 3096));
        }
        5140 | 5141 | 5142 | 5143 | 5144 | 5145 | 5146 => {
            pool.retain(|v| *v != 5139);
        }
        _ => pool.retain(|v| *v != owned),
    }
}

/// The `remove_acc_options` filter as a test seam — the W4-g55 loadout-rest
/// witness in `world_sim/npcs.rs` drives the same pool filter the reward roll
/// reads, over the stored-loadout owned-ids the `give_angler_reward` caller
/// collects (`Player.cs:57371-57378`).
#[cfg(test)]
pub(crate) fn remove_acc_options_for_test(pool: &mut Vec<u16>, owned: u16) {
    remove_acc_options(pool, owned);
}

/// `Player.GetAnglerReward_Decoration` (`Player.cs:57212-57245`): the
/// wall-decoration roll, its chance lerped up with the quest count.
fn reward_decoration<S: RewardSink + ?Sized>(
    quests_done: i32,
    reduction: f32,
    rng: &mut UnifiedRandom,
    out: &mut S,
) {
    let num = (1.0 - reduction).lerp(1.0, (quests_done as f32 / 100.0).min(1.0));
    // `Main.rand.NextFloat() <= num` (`Player.cs:57217`).
    if num >= 1.0 || rng.next_float() <= num {
        let item = match rng.next_max(19) {
            1 => 2443,
            2 => 2444,
            3 => 2445,
            4 => 2497,
            5 => 2495,
            6 => 2446,
            7 => 2447,
            8 => 2448,
            9 => 2449,
            10 => 2490,
            11 => 2496,
            12 => 5235,
            13 => 5252,
            14 => 5256,
            15 => 5259,
            16 => 5263,
            17 => 5264,
            18 => 5265,
            _ => 2442,
        };
        out.grant(RewardLine { item, stack: 1 }, rng);
    }
}

/// `Player.GetAnglerReward_Money` (`Player.cs:57292-57334`): the gold/silver
/// coin roll (the hardmode/expert-mode ×2 rides `Player.cs:57298-57305`).
fn reward_money<S: RewardSink + ?Sized>(
    quests_done: i32,
    hard_mode: bool,
    expert_mode: bool,
    rng: &mut UnifiedRandom,
    out: &mut S,
) {
    // `Main.rand.Next(50, 201)` (`Player.cs:57296`).
    let raw = (((quests_done + 50) / 2 * rng.next_range(50, 201)) as f32) * 0.015f32;
    // `(int)((double)(int)raw * 1.5)` — truncate, widen, multiply, truncate.
    let mut num = (raw as i32 as f64 * 1.5) as i32;
    if hard_mode {
        num *= 2;
    }
    if expert_mode {
        num *= 2;
    }
    if num > 100 {
        num /= 100;
        num = num.clamp(1, 10);
        out.grant(RewardLine {
            item: 73, // `ItemID.GoldCoin`
            stack: num as u32,
        }, rng);
    } else {
        num = num.clamp(1, 99);
        out.grant(RewardLine {
            item: 72, // `ItemID.SilverCoin`
            stack: num as u32,
        }, rng);
    }
}

/// `Player.GetAnglerReward_Bait` (`Player.cs:57247-57290`): the bait roll
/// with the six quest-count stack bumps.
fn reward_bait<S: RewardSink + ?Sized>(
    quests_done: i32,
    reduction: f32,
    rng: &mut UnifiedRandom,
    out: &mut S,
) {
    if rng.next_max((100.0 * reduction) as i32) <= 50 {
        let mut stack = 1u32;
        let item = if rng.next_max((15.0 * reduction) as i32) == 0 {
            2676
        } else if rng.next_max((5.0 * reduction) as i32) == 0 {
            2675
        } else {
            2674
        };
        for gate in [25, 50, 100, 150, 200, 250] {
            if rng.next_max(gate) <= quests_done {
                stack += 1;
            }
        }
        out.grant(RewardLine { item, stack }, rng);
    }
}

/// The lerp the C#'s `MathHelper.Lerp` does (`Player.cs:57216`).
trait Lerp {
    fn lerp(self, to: f32, t: f32) -> f32;
}

impl Lerp for f32 {
    fn lerp(self, to: f32, t: f32) -> f32 {
        self + (to - self) * t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Player.cs:4927-4935`'s ceiling: the score clamps at 1e9.
    #[test]
    fn the_golf_score_clamps_at_a_billion() {
        assert_eq!(accumulate_golfing_score(0, 400), 400);
        assert_eq!(accumulate_golfing_score(0, 1_000_000_000), 1_000_000_000);
        assert_eq!(accumulate_golfing_score(1_000_000_000, 50), 1_000_000_000);
        assert_eq!(accumulate_golfing_score(900_000_000, 200_000_000), 1_000_000_000);
    }

    /// A03-0091 / `Player.cs:4930-4934`: unchecked C# arithmetic wraps instead
    /// of panicking in debug on an out-of-range saved `golferScoreAccumulated`.
    #[test]
    fn a03_0091_golf_score_wraps_like_unchecked_csharp() {
        assert_eq!(
            accumulate_golfing_score(i32::MIN, 400),
            i32::MIN.wrapping_add(400)
        );
        assert_eq!(
            accumulate_golfing_score(1_500_000_000, 1_000_000_000),
            1_500_000_000i32.wrapping_add(1_000_000_000)
        );
    }

    /// `Main.cs:1888-1895`: the 41-id pool — the 39 rows of 2450-2488 and
    /// the two Legendary fish (4393/4394).
    #[test]
    fn the_quest_pool_carries_forty_one_fish() {
        assert_eq!(QUEST_POOL.len(), 41);
        assert_eq!(QUEST_POOL[0], 2450);
        assert_eq!(QUEST_POOL[38], 2488);
        assert_eq!(QUEST_POOL[39], 4393);
        assert_eq!(QUEST_POOL[40], 4394);
    }

    /// `Main.AnglerQuestSwap`'s reject ladder (`Main.cs:3982-4112`): a classic
    /// corruption world can never roll 2454 (it needs hardmode and a non-
    /// crimson world), while the hardmode gate opens it.
    #[test]
    fn the_quest_swap_rejects_the_gated_fish() {
        let classic = QuestGates {
            hard_mode: false,
            crimson: false,
            downed_boss1: false,
            downed_boss2: false,
            downed_boss3: false,
            downed_slime_king: false,
            downed_queen_bee: false,
            has_world_surface: true,
        };
        let mut rng = UnifiedRandom::new(7);
        for _ in 0..20_000 {
            let idx = angler_quest_swap(&classic, &mut rng);
            assert!(QUEST_POOL[idx as usize] != 2454, "the classic 2454 re-rolls");
            // 2457/2485 are corruption-only rows (rejected when WorldGen.crimson
            // — `Main.cs:3986-3989`/`4030-4033`), so they stay available in a
            // corruption world; 2462 needs hardmode.
            assert!(QUEST_POOL[idx as usize] != 2462, "the classic 2462 re-rolls");
            assert!(QUEST_POOL[idx as usize] != 2465, "the classic 2465 re-rolls");
        }
        // The hardmode arm opens 2454 — the sword-fish row.
        let mut hard = classic.clone();
        hard.hard_mode = true;
        let mut rng = UnifiedRandom::new(7);
        let mut saw = false;
        for _ in 0..20_000 {
            if QUEST_POOL[angler_quest_swap(&hard, &mut rng) as usize] == 2454 {
                saw = true;
                break;
            }
        }
        assert!(saw, "hardmode reaches 2454");
    }

    /// I10-4 — the no-surface exclusions are the C# 18 ids (`Main.cs:4038-
    /// 4112`); 4394 is a valid pool row and must remain reachable.
    #[test]
    fn i10_4_the_no_surface_list_keeps_the_legendary_4394() {
        let gates = QuestGates {
            hard_mode: false,
            crimson: false,
            downed_boss1: false,
            downed_boss2: false,
            downed_boss3: false,
            downed_slime_king: false,
            downed_queen_bee: false,
            has_world_surface: false,
        };
        let mut rng = UnifiedRandom::new(7);
        let mut saw = false;
        for _ in 0..50_000 {
            if QUEST_POOL[angler_quest_swap(&gates, &mut rng) as usize] == 4394 {
                saw = true;
                break;
            }
        }
        assert!(saw, "4394 is not in the no-surface list");
    }

    /// The roll is deterministic for a seed and the classic default has no
    /// progression rows: the first draw of seed 7 pins the index.
    #[test]
    fn the_quest_swap_is_seed_deterministic() {
        let gates = QuestGates {
            hard_mode: false,
            crimson: false,
            downed_boss1: false,
            downed_boss2: false,
            downed_boss3: false,
            downed_slime_king: false,
            downed_queen_bee: false,
            has_world_surface: true,
        };
        let a = angler_quest_swap(&gates, &mut UnifiedRandom::new(7));
        let b = angler_quest_swap(&gates, &mut UnifiedRandom::new(7));
        let c = angler_quest_swap(&gates, &mut UnifiedRandom::new(8));
        assert_eq!(a, b, "the same seed rolls the same index");
        // The all-false classic gates reject the hard_mode / crimson /
        // progression rows (`Main.cs:3975-4112`), so the loop can only stop
        // on an ACCEPTED row - a broken ladder would let one of these out.
        let item = QUEST_POOL[a as usize];
        assert!(
            !matches!(
                item,
                2454 | 2462 | 2463 | 2465 | 2468 | 2471 | 2473 | 2477 | 2480 | 2483 | 2484 | 2476
                    | 2453
            ),
            "rejected row {item} rolled under the classic gates"
        );
        assert_ne!(a, c, "the next seed moves");
    }

    /// `Player.GetAnglerRewardRarityMultiplier` (`Player.cs:57045-57061`):
    /// the 1 - 0.01n / 0.5 - 0.005n-50 / 0.25 - 0.002n-100 / 0.15 tiers,
    /// each x0.9.
    #[test]
    fn the_reward_rarity_multiplier_halves_by_quest_count() {
        assert!((reward_rarity_multiplier(0) - 0.9).abs() < 1e-6);
        assert!((reward_rarity_multiplier(50) - 0.45).abs() < 1e-6);
        assert!((reward_rarity_multiplier(100) - 0.225).abs() < 1e-6);
        assert!((reward_rarity_multiplier(200) - 0.135).abs() < 1e-6);
    }

    /// `GetAnglerReward_MainReward`'s milestone switch (`Player.cs:57067-57087`):
    /// the 5/10/15/20/25/30 rows hand their exact items, and the accessory
    /// pair (2417) drags its two companions (`:57192-57209`).
    #[test]
    fn the_reward_milestones_hand_their_rows() {
        for (done, id) in [(5, 2428), (10, 2367), (15, 2368), (20, 2369), (25, 3031), (30, 2294)] {
            // The milestone rows draw nothing — any stream yields the row.
            let lines = angler_reward(done, false, false, 0, 1.0, &[], &mut UnifiedRandom::new(99));
            assert_eq!(lines[0].item, id, "the {done}-quest milestone");
        }
        // The 2417 toy row drags 2418 + 2419.
        let mut saw = false;
        for seed in 0..400i32 {
            let lines = angler_reward(3, false, false, 0, 1.0, &[], &mut UnifiedRandom::new(seed + 1));
            if lines.iter().any(|l| l.item == 2417) {
                saw = true;
                assert!(lines.iter().any(|l| l.item == 2418), "the toy's pair");
                assert!(lines.iter().any(|l| l.item == 2419), "the toy's second pair");
                break;
            }
        }
        assert!(saw, "the 2417 row appears within 400 seeds");
    }

    /// `GetAnglerReward_Money` (`Player.cs:57292-57334`): the classic roll
    /// lands on silver (72), the hardmode roll on gold (73), and both stacks
    /// clamp into the coin's range.
    #[test]
    fn the_reward_money_clamps_into_the_coin_ranges() {
        for seed in 0..80i32 {
            let lines = angler_reward(10, false, false, 0, 1.0, &[], &mut UnifiedRandom::new(seed + 1));
            let money = lines.iter().find(|l| l.item == 72 || l.item == 73).expect("a coin");
            if money.item == 72 {
                assert!(money.stack >= 1 && money.stack <= 99, "the silver stack");
            } else {
                assert!(money.stack >= 1 && money.stack <= 10, "the gold stack");
            }
        }
        let lines = angler_reward(10, true, false, 0, 1.0, &[], &mut UnifiedRandom::new(3));
        assert!(
            lines.iter().any(|l| l.item == 72 || l.item == 73),
            "the hardmode roll still lands a coin"
        );
    }

    /// `GetAnglerReward_Bait` (`Player.cs:57247-57290`): the bait line carries
    /// one of 2674/2675/2676 with the quest-count stack bumps.
    #[test]
    fn the_reward_bait_carries_a_known_bait_row() {
        for seed in 0..80i32 {
            let lines = angler_reward(10, false, false, 0, 1.0, &[], &mut UnifiedRandom::new(seed + 1));
            if let Some(bait) = lines.iter().find(|l| matches!(l.item, 2674 | 2675 | 2676)) {
                assert!(bait.stack >= 1 && bait.stack <= 7, "the bait stack {bait:?}");
            }
        }
    }

    /// `DropAnglerAccByMissing`'s pool filter (`Player.cs:57336-57395`): an
    /// owned 3721 (Angler Tackle Bag) removes its fishing-accessory family
    /// (2373/2374/2375) from the pool, so a 3721-owner never sees one of the
    /// three.
    #[test]
    fn the_reward_accessory_pool_drops_the_owned_families() {
        let mut pool: Vec<u16> = vec![2373, 2374, 2375, 3120, 5139];
        remove_acc_options(&mut pool, 3721);
        assert!(pool.iter().all(|v| !matches!(v, 2373 | 2374 | 2375)), "the 3721 family");
        remove_acc_options(&mut pool, 5140);
        assert!(!pool.contains(&5139), "the 5140 family");
    }

    /// I10-2 — hardmode quest fish 2451 ALWAYS grants 5303/5302 and draws
    /// exactly one `Next(2)` (`Player.cs:57089-57093`), independent of the
    /// first draw's value.
    #[test]
    fn i10_2_hardmode_jellyfish_always_pays_the_5302_or_5303() {
        // A seed whose first Next(2) is 1 — the old gate would fall through.
        let seed = (0..10_000i32)
            .find(|s| UnifiedRandom::new(*s).next_max(2) == 1)
            .expect("a Next(2)==1 seed");
        let lines = angler_reward(
            0,
            true,
            false,
            2451,
            1.0,
            &[],
            &mut UnifiedRandom::new(seed),
        );
        assert!(
            matches!(lines.first().map(|l| l.item), Some(5302 | 5303)),
            "the hardmode 2451 arm is unconditional: {:?}",
            lines.first().map(|l| l.item)
        );
        // And the classic arm keeps the 50 % gate (a 1 draw falls through).
        let lines = angler_reward(
            0,
            false,
            false,
            2451,
            1.0,
            &[],
            &mut UnifiedRandom::new(seed),
        );
        assert!(
            !matches!(lines.first().map(|l| l.item), Some(5302 | 5303)),
            "the classic arm is gated"
        );
    }

    /// I10-3 — the money formula: truncate, ×1.5, truncate, then ×2 per
    /// hardmode/expert (`Player.cs:57295-57305`). `Next(50,201) == 200`
    /// with questsDone 0 gives 75 → 112 → one gold coin.
    #[test]
    fn i10_3_the_money_reward_applies_the_one_and_a_half_and_expert_doubles() {
        let seed = (0..20_000i32)
            .find(|s| UnifiedRandom::new(*s).next_range(50, 201) == 200)
            .expect("a 200 roll seed");
        let mut lines = Vec::new();
        reward_money(0, false, false, &mut UnifiedRandom::new(seed), &mut lines);
        assert_eq!(lines[0].item, 73, "1.5x crosses the gold threshold");
        assert_eq!(lines[0].stack, 1);
        // Expert doubles 112 → 224 → 2 gold.
        let mut lines = Vec::new();
        reward_money(0, false, true, &mut UnifiedRandom::new(seed), &mut lines);
        assert_eq!(lines[0].item, 73);
        assert_eq!(lines[0].stack, 2);
        // Hardmode doubles too.
        let mut lines = Vec::new();
        reward_money(0, true, false, &mut UnifiedRandom::new(seed), &mut lines);
        assert_eq!(lines[0].stack, 2);
        // Without the 1.5 the same roll would be 75 silver — the regression
        // witness: 75 ≤ 100 must NOT be the silver branch's 75 after 1.5.
        assert_ne!(lines[0].item, 72);
    }
}

/// `Player.AccumulateGolfingScore` (`Player.cs:4927-4935`): the golf score
/// grows to the 1,000,000,000 ceiling — the only ported piece of the golf
/// system (the balls/cups/scoring ride M4-GOLF-1); the Golfer's shop and
/// chatter tier read it.
pub fn accumulate_golfing_score(current: i32, score: i32) -> i32 {
    // A03-0091 / `Player.cs:4930-4934`: the C# is unchecked, so wrap like the
    // CLR instead of panicking in debug on an out-of-range saved score.
    let mut num = score;
    if current.wrapping_add(num) > 1_000_000_000 {
        num = 1_000_000_000i32.wrapping_sub(current);
    }
    current.wrapping_add(num)
}
