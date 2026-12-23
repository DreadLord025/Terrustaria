//! W4-f35 — the expert/master boss bag OPEN trees: `Player.OpenBossBag`
//! (`Player.cs:7189-7890`), the per-bag grant switch the inventory
//! right-click reaches through `ItemSlot.TryOpenContainer`
//! (`UI/ItemSlot.cs:1786-1811`, the `ItemID.Sets.BossBag` gate).
//!
//! The DEATH side (the `ItemDropDatabase` boss registrations — the bag
//! itself behind `ItemDropRule.BossBag`'s expert gate + the money reset,
//! the NotExpert weapons, the master relics/pets) already runs through
//! `tr_core::loot` + `loot_db_gen` (S1-E-14a). This module is the OTHER
//! half: what opening the bag grants, verbatim per boss — the
//! expert-exclusive items (Worm Scarf 3224, Brain of Confusion 3223,
//! Hive Backpack 3333, Bone Glove 3245, Demon Heart 3335, the mech cart
//! pieces 3354-3356, Spore Sac 3336, Shiny Stone 3337, Shrimpy Truffle
//! 3367, …), the master-mode stack bumps (the EoW/BoC ore/ingot counts),
//! the shared `TryGettingDevArmor` roll (`Player.cs:7892-8033`) and the
//! bag money tail (`:7750-7889`).
//!
//! Census: `docs/research/184-expert-drop-trees-census.md`.
//!
//! ## The RNG contract
//!
//! Every draw rides `Main.rand` — the open is a UI click OUTSIDE every
//! `SwapRandom` block, so the wiring feeds `NamedRngs::global()` (the
//! bare-`Main.rand` stand-in, the reforge/chest-transfer precedent).
//! The grant order IS the draw order: each `QuickSpawnItem`
//! (`Player.cs:7157-7167`) runs `SetDefaults` → `Prefix(-1)` (the
//! natural roll, `Item.cs:504-618`, on the SAME stream) → the stack
//! write, so a prefixable grant's prefix draws interleave between the
//! bag's chance rolls. [`quick_spawn`] keeps that order; the output
//! [`BagGrant`] list is the `GetOrDropItem` fill order.
//!
//! ## The e25 boundary
//!
//! The money tail builds a FRESH `NPC.SetDefaults(num10)` (`:7839-7840`),
//! whose `ScaleStats` tail (`NPC.cs:17900`) scales `value` by the
//! difficulty money curve: `value = (int)(value *
//! GameDifficultyData.EnemyMoneyDropMultiplier.Sample(difficulty))`
//! (`NPC.cs:18220`), the curve 1.0 classic / 2.5 expert / 2.5 master /
//! 3.5 legendary (`DataStructures/GameDifficultyData.cs:71`).
//! [`BagEnv::value_multiplier`] is that seam: the wiring
//! (`app/clicks.rs:5394-5397`) samples the full curve through
//! `npc_scaling::ENEMY_MONEY_KEYS` (`npc_scaling.rs:200`) at
//! `App::world_difficulty()` (`app/mod.rs:5267-5282`). The `(int)`
//! truncation of `ScaleStats_ByDifficulty` (`NPC.cs:18215`) is kept here.

#![allow(dead_code)] // `BagEnv::default` and the replay twins are test-only seams

use crate::prefix::PrefixRandom;

/// One `QuickSpawnItem` grant (`Player.cs:7157-7167`): the item, the
/// stack and the natural-roll prefix — the `GetOrDropItem` input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BagGrant {
    pub item: u16,
    pub stack: u32,
    pub prefix: u16,
}

/// The world/player scalars the bag trees read.
#[derive(Clone, Copy, Debug)]
pub struct BagEnv {
    /// `Main.masterMode` (`Player.cs:7191`) — the EoW/BoC stack bumps.
    pub master_mode: bool,
    /// `WorldGen.crimson` (`:7238-7244`) — the EoC bag's ore/bar kind.
    pub crimson: bool,
    /// `Main.remixWorld` (`:7565`) — the Fishron bag's option 6.
    pub remix: bool,
    /// `Main.tenthAnniversaryWorld` (`:7894`) — the dev-armor 1/8 gate.
    pub tenth_anniversary: bool,
    /// `Player.extraAccessory` (`:7384`) — the Demon Heart grant gate.
    pub extra_accessory: bool,
    /// `Player.HasItem(3384)` (`:7731`, `Player.cs:56621-56631`) — the
    /// Moon Lord bag's Portal Gun duplicate gate.
    pub has_portal_gun: bool,
    /// The fresh-`SetDefaults` money curve seam (the module header's
    /// e25 boundary): the full curve 1.0 classic / 2.5 expert / 2.5 master
    /// / 3.5 legendary - what `app/clicks.rs` samples
    /// (`GameDifficultyData.cs:71`).
    pub value_multiplier: f32,
}

impl Default for BagEnv {
    fn default() -> Self {
        Self {
            master_mode: false,
            crimson: false,
            remix: false,
            tenth_anniversary: false,
            extra_accessory: false,
            has_portal_gun: false,
            value_multiplier: 1.0,
        }
    }
}

/// `ItemID.Sets.BossBag` (`ItemID.cs:1213`): the 21 bag ids. 3861
/// (Ogre) / 3862 (Dark Mage) are in the set but have NO grant case in
/// `OpenBossBag` — opening them runs only the money tail.
pub fn is_boss_bag(kind: u16) -> bool {
    matches!(
        kind,
        3318..=3332 | 3860 | 3861 | 3862 | 4782 | 4957 | 5111
    )
}

/// `UnifiedRandom.Next(min, max)` (`UnifiedRandom.cs:120-132`) over the
/// [`PrefixRandom`] seam: for the small spans every bag roll uses,
/// `(int)(Sample() * (max - min)) + min` == `Next(max - min) + min`
/// (`:134-141`) — one draw, the same value. `pub(crate)` for the sibling
/// opener families (the crate trees, W4-f35).
pub(crate) fn range<R: PrefixRandom + ?Sized>(rng: &mut R, min: i32, max: i32) -> i32 {
    rng.next_max(max - min) + min
}

/// The per-grant sink (`QuickSpawnItem`'s `GetOrDropItem` consumer,
/// `Player.cs:7174-7187`): the C# hands EACH rolled grant to
/// `GetOrDropItem` between the bag's own `Main.rand.Next(...)` calls, so the
/// `Player.GetItem` deposit and its sound 7 chime (which draws
/// `Next(-10, 11)`) interleave with the loot rolls. A plain
/// `Vec<BagGrant>` only collects — `App`'s boss-bag open passes a sink that
/// deposits (and chimes) immediately.
pub trait GrantSink<R: PrefixRandom + ?Sized> {
    fn grant(&mut self, grant: BagGrant, rng: &mut R);
}

impl<R: PrefixRandom + ?Sized> GrantSink<R> for Vec<BagGrant> {
    fn grant(&mut self, grant: BagGrant, _rng: &mut R) {
        self.push(grant);
    }
}

/// `Player.QuickSpawnItem(source, int item, int stack)`
/// (`Player.cs:7157-7167`): the `stack > 0` gate, then `SetDefaults` →
/// `Prefix(-1)` (the natural roll on the same `Main.rand` stream,
/// `Item.cs:504-618`) → the stack write, then the sink's inline fill. The
/// prefix draws interleaved here ARE the C#'s loot-slot RNG order.
/// `pub(crate)` for the sibling opener families (the crate trees / presents /
/// herb bags, W4-f35).
pub(crate) fn quick_spawn<R: PrefixRandom + ?Sized, S: GrantSink<R> + ?Sized>(
    rng: &mut R,
    out: &mut S,
    item: i32,
    stack: i32,
) {
    if stack <= 0 {
        return; // `:7159`
    }
    let prefix = crate::prefix::roll_prefix(item as u16, -1, rng);
    out.grant(
        BagGrant {
            item: item as u16,
            stack: stack as u32,
            prefix,
        },
        rng,
    );
}

/// `Player.TryGettingDevArmor` (`Player.cs:7892-8033`): the
/// `Next(tenthAnniversary ? 8 : 16) == 0` gate, then `Next(21)` picks
/// one of the 21 dev sets; each piece rides its own `QuickSpawnItem`.
/// Runs FIRST inside the hardmode bags' arms (3325-3332, 3860, 4782 —
/// NOT the Queen Slime 4957 / Deerclops 5111 bags).
fn try_getting_dev_armor<R: PrefixRandom + ?Sized, S: GrantSink<R> + ?Sized>(
    rng: &mut R,
    out: &mut S,
    tenth_anniversary: bool,
) {
    // `:7894`
    if rng.next_max(if tenth_anniversary { 8 } else { 16 }) != 0 {
        return;
    }
    // `:7896-8031` — the 21 sets, in case order. The two torch grants
    // (cases 10/11) carry stack 4.
    let set = rng.next_max(21);
    let pieces: &[i32] = match set {
        0 => &[666, 667, 668, 665, 3287],
        1 => &[1554, 1555, 1556, 1586],
        2 => &[1554, 1587, 1588, 1586],
        3 => &[1557, 1558, 1559, 1585],
        4 => &[1560, 1561, 1562, 1584],
        5 => &[1563, 1564, 1565, 3582],
        6 => &[1566, 1567, 1568],
        7 => &[1580, 1581, 1582, 1583],
        8 => &[3226, 3227, 3228, 3288],
        9 => &[3583, 3581, 3578, 3579, 3580],
        10 => &[3585, 3586, 3587, 3588],
        11 => &[3589, 3590, 3591, 3592],
        12 => &[3368, 3921, 3922, 3923, 3924],
        13 => &[3925, 3926, 3927, 3928, 3929],
        14 => &[4732, 4733, 4734, 4730],
        15 => &[4747, 4748, 4749, 4746],
        16 => &[4751, 4752, 4753, 4750],
        17 => &[4755, 4756, 4757, 4754],
        18 => &[5583, 5584, 5585, 5586, 5587],
        19 => &[5683, 5684, 5685, 5686],
        _ => &[6137, 6138, 6139, 6140, 6141],
    };
    for &p in pieces {
        quick_spawn(rng, out, p, 1);
    }
    // `:7964` / `:7971` — the two sets' torch tails.
    match set {
        10 => quick_spawn(rng, out, 3024, 4),
        11 => quick_spawn(rng, out, 3599, 4),
        _ => {}
    }
}

/// The bag money tail's boss map (`Player.cs:7750-7834`): bag id →
/// the fresh `NPC.SetDefaults(num10)` type. `None` = `num10 <= 0`, the
/// `:7835-7838` early return (no money draws at all).
fn bag_money_boss(bag: u16) -> Option<i32> {
    Some(match bag {
        3318 => 50,
        3319 => 4,
        3320 => 13,
        3321 => 266,
        3322 => 222,
        3323 => 35,
        3324 => 113,
        3325 => 134,
        3326 => 125,
        3327 => 127,
        3328 => 262,
        3329 => 245,
        3330 => 370,
        3331 => 439,
        3332 => 398,
        3860 => 551,
        3861 => 576,
        3862 => 564,
        4782 => 636,
        4957 => 657,
        5111 => 668,
        _ => return None,
    })
}

/// The CLASSIC `NPC.SetDefaults` base values the money tail reads
/// (the census table; `Item.buyPrice(0, g)` = `g * 10000`,
/// `Item.cs:41608-41611`). The expert/master money curve rides
/// [`BagEnv::value_multiplier`] (the e25 `ScaleStats` seam).
fn boss_base_value(boss: i32) -> f32 {
    match boss {
        50 => 10000.0,    // NPC.cs:9440
        4 => 30000.0,     // :8757
        13 => 800.0,      // :8959 (the EoW HEAD — the bag's num10)
        266 => 50000.0,   // :12493
        222 => 50000.0,   // :11909
        35 => 50000.0,    // :9218
        113 => 80000.0,   // :10399
        134 => 120000.0,  // :10714
        125 => 120000.0,  // :10576
        127 => 120000.0,  // :10608
        262 => 150000.0,  // :12431 buyPrice(0, 15)
        245 => 150000.0,  // :12214 buyPrice(0, 15)
        370 => 250000.0,  // :13755
        439 => 100000.0,  // :14266
        398 => 1000000.0, // :14170
        551 => 0.0,       // :16568
        576 => 0.0,       // :16326
        564 => 0.0,       // :16496
        636 => 250000.0,  // :17244
        657 => 60000.0,   // :17366
        668 => 50000.0,   // :17507 buyPrice(0, 5)
        _ => 0.0,
    }
}

/// The bag money tail (`Player.cs:7839-7889`): the fresh-`SetDefaults`
/// value × the difficulty seam (the `(int)` truncation of
/// `ScaleStats_ByDifficulty`, `NPC.cs:18215`), the ±20 % spread, the
/// 1/5, 1/10, 1/15, 1/20 bonus chains, then the platinum/gold/silver/
/// copper split — NO >50 shrink rolls here (unlike
/// `NPCLoot_DropMoney`), the `(int)` truncations and the copper
/// `< 1 → 1` floor verbatim. Every coin rides `QuickSpawnItem` (coins
/// take no prefix, so no extra draws).
fn bag_money<R: PrefixRandom + ?Sized, S: GrantSink<R> + ?Sized>(
    rng: &mut R,
    out: &mut S,
    boss: i32,
    value_multiplier: f32,
) {
    // `:7841` — the fresh NPC's value, difficulty-scaled + truncated.
    let base = (boss_base_value(boss) * value_multiplier) as i32 as f32;
    let mut num10 = base * (1.0 + range(rng, -20, 21) as f32 * 0.01);
    // `:7842-7858` — the four bonus chains.
    if rng.next_max(5) == 0 {
        num10 *= 1.0 + range(rng, 5, 11) as f32 * 0.01;
    }
    if rng.next_max(10) == 0 {
        num10 *= 1.0 + range(rng, 10, 21) as f32 * 0.01;
    }
    if rng.next_max(15) == 0 {
        num10 *= 1.0 + range(rng, 15, 31) as f32 * 0.01;
    }
    if rng.next_max(20) == 0 {
        num10 *= 1.0 + range(rng, 20, 41) as f32 * 0.01;
    }
    // `:7859-7889` — the coin split.
    while num10 as i32 > 0 {
        if num10 > 1000000.0 {
            let num11 = (num10 / 1000000.0) as i32;
            num10 -= (1000000 * num11) as f32;
            quick_spawn(rng, out, 74, num11);
            continue;
        }
        if num10 > 10000.0 {
            let num12 = (num10 / 10000.0) as i32;
            num10 -= (10000 * num12) as f32;
            quick_spawn(rng, out, 73, num12);
            continue;
        }
        if num10 > 100.0 {
            let num13 = (num10 / 100.0) as i32;
            num10 -= (100 * num13) as f32;
            quick_spawn(rng, out, 72, num13);
            continue;
        }
        let mut num14 = num10 as i32;
        if num14 < 1 {
            num14 = 1; // `:7883-7886`
        }
        num10 -= num14 as f32;
        quick_spawn(rng, out, 71, num14);
    }
}

/// `Player.OpenBossBag(int type)` (`Player.cs:7189-7890`): the bag's
/// grant switch (the C# keeps two sequential switches — `:7193-7679`
/// and `:7680-7749`; they are disjoint per type, so one match keeps
/// the same per-bag order), then the money tail. Each grant is handed to
/// the [`GrantSink`] INSIDE its arm — `QuickSpawnItem` → `GetOrDropItem`
/// runs between the arm's own `Main.rand` draws (`Player.cs:7174-7187`), so
/// a sink that fills inline reproduces the C#'s roll,prefix,chime order; a
/// `Vec` sink only collects the grants.
pub fn open_boss_bag<R: PrefixRandom + ?Sized, S: GrantSink<R> + ?Sized>(
    bag: u16,
    env: &BagEnv,
    rng: &mut R,
    out: &mut S,
) {
    match bag {
        // King Slime (`Player.cs:7195-7227`).
        3318 => {
            if rng.next_max(2) == 0 {
                quick_spawn(rng, out, 2430, 1); // Slimy Saddle
            }
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2493, 1); // King Slime Mask
            }
            // `:7205-7211` — two DISTINCT slime-crown pieces: the
            // do-while re-picks the SECOND until it differs.
            let num3 = range(rng, 256, 259);
            let mut num4 = range(rng, 256, 259);
            while num4 == num3 {
                num4 = range(rng, 256, 259);
            }
            quick_spawn(rng, out, num3, 1);
            quick_spawn(rng, out, num4, 1);
            // `:7212-7219` — the hook/gun either-or.
            if rng.next_max(2) == 0 {
                quick_spawn(rng, out, 2610, 1); // Slime Gun
            } else {
                quick_spawn(rng, out, 2585, 1); // Slime Hook
            }
            quick_spawn(rng, out, 998, 1); // Solidifier
            if rng.next_max(30) == 0 {
                quick_spawn(rng, out, 1309, 1); // Slime Staff
            }
            quick_spawn(rng, out, 3090, 1); // Royal Gel
        }
        // Eye of Cthulhu (`Player.cs:7228-7250`).
        3319 => {
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2112, 1); // Eye Mask
            }
            if rng.next_max(30) == 0 {
                quick_spawn(rng, out, 1299, 1); // Binoculars
            }
            // `:7238-7242` — the ore stack is THREE Next(21)+10 draws
            // summed (the argument-evaluation order: left to right).
            let ore = if env.crimson { 880 } else { 56 };
            let stack = range(rng, 0, 21) + 10
                + (range(rng, 0, 21) + 10)
                + (range(rng, 0, 21) + 10);
            quick_spawn(rng, out, ore, stack);
            // `:7243-7245` — the seeds: Next(3)+1 (Corrupt 59 / Crimson 2171,
            // `ItemID.cs:1662` / `:5886`).
            let seeds = if env.crimson { 2171 } else { 59 };
            let stack = range(rng, 0, 3) + 1;
            quick_spawn(rng, out, seeds, stack);
            // `:7246` — the Unholy Arrows: Next(31)+20.
            let stack = range(rng, 0, 31) + 20;
            quick_spawn(rng, out, 47, stack);
            quick_spawn(rng, out, 3097, 1); // Shield of Cthulhu
        }
        // Eater of Worlds (`Player.cs:7251-7284`).
        3320 => {
            // `:7253` — the DISCARDED Next(15, 30): the C# draws num5
            // and never reads it (the stream still advances).
            let _num5 = range(rng, 15, 30);
            // `:7254-7263` — the ore stack: master 110..135, else 80..110.
            if env.master_mode {
                let stack = range(rng, 110, 136);
                quick_spawn(rng, out, 56, stack);
            } else {
                let stack = range(rng, 80, 111);
                quick_spawn(rng, out, 56, stack);
            }
            // `:7264-7273` — the Shadow Scales: master 30..50, else 20..40.
            if env.master_mode {
                let stack = range(rng, 30, 51);
                quick_spawn(rng, out, 86, stack);
            } else {
                let stack = range(rng, 20, 41);
                quick_spawn(rng, out, 86, stack);
            }
            if rng.next_max(20) == 0 {
                quick_spawn(rng, out, 994, 1); // Eater's Bone
            }
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2111, 1); // Eater Mask
            }
            quick_spawn(rng, out, 3224, 1); // Worm Scarf (expert-exclusive)
        }
        // Brain of Cthulhu (`Player.cs:7285-7318`).
        3321 => {
            // `:7287` — the DISCARDED Next(20, 46) (num6, never read).
            let _num6 = range(rng, 20, 46);
            // `:7288-7297` — the Crimtane Ore: master 110..135, else 80..110.
            if env.master_mode {
                let stack = range(rng, 110, 136);
                quick_spawn(rng, out, 880, stack);
            } else {
                let stack = range(rng, 80, 111);
                quick_spawn(rng, out, 880, stack);
            }
            // `:7298-7307` — the Tissue Samples: master 30..50, else 20..40.
            if env.master_mode {
                let stack = range(rng, 30, 51);
                quick_spawn(rng, out, 1329, stack);
            } else {
                let stack = range(rng, 20, 41);
                quick_spawn(rng, out, 1329, stack);
            }
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2104, 1); // Brain Mask
            }
            if rng.next_max(20) == 0 {
                quick_spawn(rng, out, 3060, 1); // Bone Rattle
            }
            quick_spawn(rng, out, 3223, 1); // Brain of Confusion (expert-exclusive)
        }
        // Queen Bee (`Player.cs:7319-7361`).
        3322 => {
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2108, 1); // Bee Mask
            }
            // `:7325-7338` — the weapon pick: Next(3) → 1121/1123/2888
            // (the Bee Gun / Bee Keeper / the BeesKnees bow,
            // `ItemID.cs:7320`).
            let num7 = match rng.next_max(3) {
                0 => 1121,
                1 => 1123,
                _ => 2888,
            };
            quick_spawn(rng, out, num7, 1);
            quick_spawn(rng, out, 3333, 1); // Hive Backpack (expert-exclusive)
            if rng.next_max(3) == 0 {
                quick_spawn(rng, out, 1132, 1); // Honey Comb
            }
            if rng.next_max(9) == 0 {
                quick_spawn(rng, out, 1170, 1); // Nectar
            }
            if rng.next_max(9) == 0 {
                quick_spawn(rng, out, 2502, 1); // Honeyed Goggles
            }
            if rng.next_max(9) == 0 {
                quick_spawn(rng, out, 5483, 1); // Queen of Bees (`ItemID.cs:12510`)
            }
            quick_spawn(rng, out, 1129, 1); // Hive Wand
            // `:7357` — the bottle pick: Next(842, 845).
            let item = range(rng, 842, 845);
            quick_spawn(rng, out, item, 1);
            // `:7358-7359` — the Beenades Next(10, 31), the Wax Next(17, 31).
            let stack = range(rng, 10, 31);
            quick_spawn(rng, out, 1130, stack);
            let stack = range(rng, 17, 31);
            quick_spawn(rng, out, 2431, stack);
        }
        // Skeletron (`Player.cs:7362-7376`).
        3323 => {
            quick_spawn(rng, out, 3245, 1); // Bone Glove (expert-exclusive)
            // `:7363-7375` — the weapon pick: Next(3) → 1281/1273/1313
            // (the Skeletron Mask / Hand / Book of Skulls).
            match rng.next_max(3) {
                0 => quick_spawn(rng, out, 1281, 1),
                1 => quick_spawn(rng, out, 1273, 1),
                _ => quick_spawn(rng, out, 1313, 1),
            }
        }
        // Wall of Flesh (`Player.cs:7377-7407`).
        3324 => {
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2105, 1); // Flesh Mask
            }
            quick_spawn(rng, out, 367, 1); // Pwnhammer
            // `:7384-7387` — the Demon Heart ONLY without the extra
            // accessory slot already granted (`!this.extraAccessory`).
            if !env.extra_accessory {
                quick_spawn(rng, out, 3335, 1); // Demon Heart (expert-exclusive)
            }
            // `:7388-7390` — the emblem: Next(4), 3 → the Summoner
            // Emblem 2998, else 489 + num8 (Sorcerer/Warrior/Ranger).
            let num8 = rng.next_max(4);
            quick_spawn(rng, out, if num8 != 3 { 489 + num8 } else { 2998 }, 1);
            // `:7391-7405` — the weapon: Next(4) → 514/426/434/4912
            // (Laser Rifle / Breaker Blade / Clockwork Assault Rifle /
            // Fire Whip… the 4912 row).
            match rng.next_max(4) {
                0 => quick_spawn(rng, out, 514, 1),
                1 => quick_spawn(rng, out, 426, 1),
                2 => quick_spawn(rng, out, 434, 1),
                _ => quick_spawn(rng, out, 4912, 1),
            }
        }
        // The Destroyer (`Player.cs:7408-7417`).
        3325 => {
            try_getting_dev_armor(rng, out, env.tenth_anniversary);
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2113, 1); // Destroyer Mask
            }
            // `:7414-7415` — Souls of Might Next(25, 41), Hallowed Bars
            // Next(20, 36).
            let stack = range(rng, 25, 41);
            quick_spawn(rng, out, 548, stack);
            let stack = range(rng, 20, 36);
            quick_spawn(rng, out, 1225, stack);
            quick_spawn(rng, out, 3355, 1); // Mechanical Wagon Piece
        }
        // The Twins (`Player.cs:7418-7427`).
        3326 => {
            try_getting_dev_armor(rng, out, env.tenth_anniversary);
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2106, 1); // Twin Mask
            }
            // `:7424-7425` — Souls of Sight Next(25, 41), Hallowed Bars
            // Next(20, 36).
            let stack = range(rng, 25, 41);
            quick_spawn(rng, out, 549, stack);
            let stack = range(rng, 20, 36);
            quick_spawn(rng, out, 1225, stack);
            quick_spawn(rng, out, 3354, 1); // Mechanical Wheel Piece
        }
        // Skeletron Prime (`Player.cs:7428-7437`).
        3327 => {
            try_getting_dev_armor(rng, out, env.tenth_anniversary);
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2107, 1); // Skeletron Prime Mask
            }
            // `:7434-7435` — Souls of Fright Next(25, 41), Hallowed Bars
            // Next(20, 36).
            let stack = range(rng, 25, 41);
            quick_spawn(rng, out, 547, stack);
            let stack = range(rng, 20, 36);
            quick_spawn(rng, out, 1225, stack);
            quick_spawn(rng, out, 3356, 1); // Mechanical Battery Piece
        }
        // Plantera (`Player.cs:7438-7490`).
        3328 => {
            try_getting_dev_armor(rng, out, env.tenth_anniversary);
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2109, 1); // Plantera Mask
            }
            quick_spawn(rng, out, 1141, 1); // Temple Key
            quick_spawn(rng, out, 3336, 1); // Spore Sac (expert-exclusive)
            if rng.next_max(15) == 0 {
                quick_spawn(rng, out, 1182, 1); // Seedling
            }
            if rng.next_max(20) == 0 {
                quick_spawn(rng, out, 1305, 1); // The Axe
            }
            if rng.next_max(2) == 0 {
                quick_spawn(rng, out, 1157, 1); // Pygmy Staff
            }
            if rng.next_max(10) == 0 {
                quick_spawn(rng, out, 3021, 1); // Thorn Hook
            }
            // `:7462-7489` — the weapon pick: Next(8); option 0 carries
            // the Grenade Launcher 758 + the Rocket I 771 Next(50, 151).
            match rng.next_max(8) {
                0 => {
                    quick_spawn(rng, out, 758, 1); // Grenade Launcher
                    let stack = range(rng, 50, 151);
                    quick_spawn(rng, out, 771, stack); // Rocket I
                }
                1 => quick_spawn(rng, out, 1255, 1), // Venus Magnum
                2 => quick_spawn(rng, out, 788, 1),   // Nettle Burst
                3 => quick_spawn(rng, out, 1178, 1), // Leaf Blower
                4 => quick_spawn(rng, out, 1259, 1), // Flower Pow
                5 => quick_spawn(rng, out, 1155, 1), // Wasp Gun
                6 => quick_spawn(rng, out, 3018, 1), // Seedler
                _ => quick_spawn(rng, out, 5477, 1), // Flower Whip
            }
        }
        // Golem (`Player.cs:7491-7532`).
        3329 => {
            try_getting_dev_armor(rng, out, env.tenth_anniversary);
            quick_spawn(rng, out, 3337, 1); // Shiny Stone (expert-exclusive)
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2110, 1); // Golem Mask
            }
            if rng.next_max(6) == 0 {
                quick_spawn(rng, out, 6158, 1); // Mobius Strip
            }
            if rng.next_max(3) == 0 {
                quick_spawn(rng, out, 1294, 1); // Picksaw
            }
            // `:7506-7530` — the weapon pick: Next(7); option 0 carries
            // the Stynger 1258 + the Stynger Bolts 1261 Next(60, 181).
            match rng.next_max(7) {
                0 => {
                    quick_spawn(rng, out, 1258, 1); // Stynger
                    let stack = range(rng, 60, 181);
                    quick_spawn(rng, out, 1261, stack);
                }
                1 => quick_spawn(rng, out, 1122, 1), // Possessed Hatchet
                2 => quick_spawn(rng, out, 899, 1),  // Sun Stone
                3 => quick_spawn(rng, out, 1248, 1), // Eye of the Golem
                4 => quick_spawn(rng, out, 1295, 1), // Heat Ray
                5 => quick_spawn(rng, out, 1296, 1), // Staff of Earth
                _ => quick_spawn(rng, out, 1297, 1), // Golem Fist
            }
            // `:7531` — the Beetle Husks Next(18, 24).
            let stack = range(rng, 18, 24);
            quick_spawn(rng, out, 2218, stack);
        }
        // Duke Fishron (`Player.cs:7533-7575`).
        3330 => {
            try_getting_dev_armor(rng, out, env.tenth_anniversary);
            quick_spawn(rng, out, 3367, 1); // Shrimpy Truffle (expert-exclusive)
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 2588, 1); // Duke Fishron Mask
            }
            if rng.next_max(10) == 0 {
                quick_spawn(rng, out, 2609, 1); // Fishron Wings
            }
            // `:7544-7574` — the weapon pick: Next(7); option 6 is the
            // remix-seed swap (the Aqua Scepter 157 vs the Bubble Gun
            // 2623).
            match rng.next_max(7) {
                0 => quick_spawn(rng, out, 5526, 1), // Flairon
                1 => quick_spawn(rng, out, 2624, 1), // Tsunami
                2 => quick_spawn(rng, out, 2622, 1), // Razorblade Typhoon
                3 => quick_spawn(rng, out, 2621, 1), // Tempest Staff
                4 => quick_spawn(rng, out, 5478, 1), // Eel Whip
                5 => quick_spawn(rng, out, 3291, 1), // Kraken
                _ => {
                    if env.remix {
                        quick_spawn(rng, out, 157, 1); // Aqua Scepter
                    } else {
                        quick_spawn(rng, out, 2623, 1); // Bubble Gun
                    }
                }
            }
        }
        // Lunatic Cultist (`Player.cs:7576-7582`).
        3331 => {
            try_getting_dev_armor(rng, out, env.tenth_anniversary);
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 3372, 1); // Ancient Cultist Mask
            }
        }
        // Moon Lord (`Player.cs:7720-7748` — the C#'s SECOND switch).
        3332 => {
            try_getting_dev_armor(rng, out, env.tenth_anniversary);
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 3373, 1); // Moon Lord Mask
            }
            if rng.next_max(10) == 0 {
                quick_spawn(rng, out, 4469, 1); // Meowmere Minecart
            }
            // `:7731-7734` — the Portal Gun ONLY without one already.
            if !env.has_portal_gun {
                quick_spawn(rng, out, 3384, 1); // Portal Gun
            }
            // `:7735-7738` — the Luminite Next(90, 111), then the three
            // always-grants.
            let stack = range(rng, 90, 111);
            quick_spawn(rng, out, 3460, stack);
            quick_spawn(rng, out, 1131, 1); // Gravity Globe
            quick_spawn(rng, out, 3577, 1); // Suspicious Looking Tentacle
            quick_spawn(rng, out, 4954, 1); // Long Rainbow Trail Wings
            // `:7739-7745` — TWO distinct weapons from the ten-option
            // list: Next(count) picks, RemoveAt shrinks the list.
            let mut list: Vec<i32> =
                vec![3063, 3389, 3065, 1553, 3930, 3541, 3570, 3571, 3569, 5480];
            for _ in 0..2 {
                let index = rng.next_max(list.len() as i32) as usize;
                let item = list[index];
                quick_spawn(rng, out, item, 1);
                list.remove(index);
            }
        }
        // Betsy (`Player.cs:7583-7609`).
        3860 => {
            try_getting_dev_armor(rng, out, env.tenth_anniversary);
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 3863, 1); // Betsy Mask
            }
            // `:7589-7603` — the weapon pick: Next(4) → 3859/3827/3870/
            // 3858 (Betsy's Bow / the Squire's Betsy sword / the
            // Apprentice's T3 staff / the Monk's T3 staff).
            match rng.next_max(4) {
                0 => quick_spawn(rng, out, 3859, 1), // DD2 Betsy Bow
                1 => quick_spawn(rng, out, 3827, 1), // DD2 Squire Betsy Sword
                2 => quick_spawn(rng, out, 3870, 1), // Apprentice Staff T3
                _ => quick_spawn(rng, out, 3858, 1), // Monk Staff T3
            }
            if rng.next_max(4) == 0 {
                quick_spawn(rng, out, 3883, 1); // Betsy Wings
            }
            // `:7608` — the Defender Medals Next(30, 51).
            let stack = range(rng, 30, 51);
            quick_spawn(rng, out, 3817, stack);
        }
        // Empress of Light (`Player.cs:7610-7648`).
        4782 => {
            try_getting_dev_armor(rng, out, env.tenth_anniversary);
            quick_spawn(rng, out, 4989, 1); // Empress Flight Booster (expert-exclusive)
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 4784, 1); // Empress Mask
            }
            if rng.next_max(10) == 0 {
                quick_spawn(rng, out, 4823, 1); // Rainbow Wings
            }
            if rng.next_max(20) == 0 {
                quick_spawn(rng, out, 4715, 1); // Sparkle Guitar
            }
            if rng.next_max(4) == 0 {
                quick_spawn(rng, out, 4778, 3); // Hallow Boss Dye ×3
            }
            if rng.next_max(20) == 0 {
                quick_spawn(rng, out, 5075, 1); // Rainbow Cursor
            }
            // `:7633-7647` — the weapon pick: Next(4) → 4923/4952/4953/
            // 4914 (Starlight / Nightglow / the Eventide bow / the
            // Rainbow Whip).
            match rng.next_max(4) {
                0 => quick_spawn(rng, out, 4923, 1), // Piercing Starlight
                1 => quick_spawn(rng, out, 4952, 1), // Fairy Queen Magic Item
                2 => quick_spawn(rng, out, 4953, 1), // Fairy Queen Ranged Item
                _ => quick_spawn(rng, out, 4914, 1), // Rainbow Whip
            }
        }
        // Queen Slime (`Player.cs:7649-7678`).
        4957 => {
            // NO dev-armor roll (the Queen Slime bag is not in the
            // hardmode dev-set group).
            quick_spawn(rng, out, 4987, 1); // Volatile Gelatin (expert-exclusive)
            // `:7652` — the Gel Balloon 4986 stack Next(25, 76).
            let stack = range(rng, 25, 76);
            quick_spawn(rng, out, 4986, stack);
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 4959, 1); // Queen Slime Mask
            }
            if rng.next_max(2) == 0 {
                quick_spawn(rng, out, 4981, 1); // Queen Slime Mount Saddle
            }
            if rng.next_max(3) == 0 {
                quick_spawn(rng, out, 4758, 1); // Smolstar
            }
            if rng.next_max(2) == 0 {
                quick_spawn(rng, out, 4980, 1); // Queen Slime Hook
            }
            // `:7669-7676` — two DISTINCT Crystal Ninja pieces: the
            // do-while re-picks the FIRST slot (num) until it differs
            // from num2 (the King Slime bag re-picks the SECOND — the
            // asymmetry).
            let mut num = range(rng, 4982, 4985);
            let num2 = range(rng, 4982, 4985);
            while num2 == num {
                num = range(rng, 4982, 4985);
            }
            quick_spawn(rng, out, num, 1);
            quick_spawn(rng, out, num2, 1);
        }
        // Deerclops (`Player.cs:7682-7719` — the C#'s SECOND switch).
        5111 => {
            // NO dev-armor roll (the Deerclops bag is not in the
            // hardmode dev-set group).
            quick_spawn(rng, out, 5100, 1); // Bone Helm (expert-exclusive)
            if rng.next_max(7) == 0 {
                quick_spawn(rng, out, 5109, 1); // Deerclops Mask
            }
            if rng.next_max(14) == 0 {
                quick_spawn(rng, out, 5385, 1); // Dizzy Hat
            }
            if rng.next_max(3) == 0 {
                quick_spawn(rng, out, 5098, 1); // Chester Pet Item
            }
            if rng.next_max(3) == 0 {
                quick_spawn(rng, out, 5101, 1); // Eyebrella
            }
            if rng.next_max(3) == 0 {
                quick_spawn(rng, out, 5113, 1); // Dont Starve Shader Item
            }
            // `:7704-7718` — the weapon pick: Next(4) → 5117/5118/5119/
            // 5095 (the Pew-matic Horn / Weather Pain / Houndius
            // Shootius / Lucy the Axe).
            match rng.next_max(4) {
                0 => quick_spawn(rng, out, 5117, 1), // Pew-matic Horn
                1 => quick_spawn(rng, out, 5118, 1), // Weather Pain
                2 => quick_spawn(rng, out, 5119, 1), // Houndius Shootius
                _ => quick_spawn(rng, out, 5095, 1), // Lucy the Axe
            }
        }
        _ => {}
    }
    // The money tail (`:7750-7889`) runs for EVERY bag id in the map —
    // including the grant-less Ogre/Dark Mage bags (3861/3862).
    if let Some(boss) = bag_money_boss(bag) {
        bag_money(rng, out, boss, env.value_multiplier);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use tr_core::UnifiedRandom;

    /// A scripted rng: forced draws pop off the script (each asserted
    /// inside its requested range); once the script runs out every
    /// draw returns the range's minimum. The `loot_db.rs` ScriptRng
    /// shape; records every requested range for the draw-census
    /// assertions.
    ///
    /// NOTE: the `Prefix(-1)` natural-roll draws interleave with the
    /// bag's chance rolls (the loot-slot order), so a forced script's
    /// positions depend on which grants are prefixable. The forced
    /// tests below therefore use only all-zero scripts (every prefix
    /// gate hits "no prefix" — one `Next(4)` draw, no category pick —
    /// and every chance roll hits its minimum) and assert the grant
    /// ORDER + the stack minima; the non-zero pick outcomes are pinned
    /// by the same-seed `UnifiedRandom` replays instead.
    struct ScriptRng {
        draws: VecDeque<i32>,
        ranges: Vec<(i32, i32)>,
    }
    impl ScriptRng {
        fn new(draws: &[i32]) -> Self {
            Self {
                draws: VecDeque::from(draws.to_vec()),
                ranges: Vec::new(),
            }
        }
    }
    impl PrefixRandom for ScriptRng {
        fn next_max(&mut self, max: i32) -> i32 {
            self.ranges.push((0, max));
            let v = self.draws.pop_front().unwrap_or(0);
            assert!((0..max).contains(&v), "draw {v} outside [0, {max})");
            v
        }
    }

    /// The grant items in order (the prefix is pinned separately).
    fn items(out: &[BagGrant]) -> Vec<u16> {
        out.iter().map(|g| g.item).collect()
    }

    /// The shared money tail's draw census for one bag: replay the
    /// C# expression order on a twin `UnifiedRandom` and compare the
    /// final stream state. The COIN VALUES are pinned literally by
    /// [`w4_f35_the_money_tail_coin_ladder_matches_the_csharp`]; this
    /// twin is a draw-consumption replay, not a second oracle.
    fn money_replay(seed: i32, boss: i32, mult: f32) -> (Vec<BagGrant>, UnifiedRandom) {
        let mut r = UnifiedRandom::new(seed);
        let mut out = Vec::new();
        money_replay_on(&mut r, boss, mult, &mut out);
        (out, r)
    }

    /// The money-tail replay continuing on an ALREADY-ADVANCED stream
    /// (the per-boss full replays: the grant arm drew first). The coin
    /// arithmetic here mirrors `bag_money` to consume the same draws;
    /// the ladder itself is pinned literally by
    /// [`w4_f35_the_money_tail_coin_ladder_matches_the_csharp`].
    fn money_replay_on(r: &mut UnifiedRandom, boss: i32, mult: f32, out: &mut Vec<BagGrant>) {
        let base = (boss_base_value(boss) * mult) as i32 as f32;
        let mut num10 = base * (1.0 + r.next_range(-20, 21) as f32 * 0.01);
        if r.next_max(5) == 0 {
            num10 *= 1.0 + r.next_range(5, 11) as f32 * 0.01;
        }
        if r.next_max(10) == 0 {
            num10 *= 1.0 + r.next_range(10, 21) as f32 * 0.01;
        }
        if r.next_max(15) == 0 {
            num10 *= 1.0 + r.next_range(15, 31) as f32 * 0.01;
        }
        if r.next_max(20) == 0 {
            num10 *= 1.0 + r.next_range(20, 41) as f32 * 0.01;
        }
        while num10 as i32 > 0 {
            let (id, count) = if num10 > 1000000.0 {
                let n = (num10 / 1000000.0) as i32;
                num10 -= (1000000 * n) as f32;
                (74u16, n)
            } else if num10 > 10000.0 {
                let n = (num10 / 10000.0) as i32;
                num10 -= (10000 * n) as f32;
                (73, n)
            } else if num10 > 100.0 {
                let n = (num10 / 100.0) as i32;
                num10 -= (100 * n) as f32;
                (72, n)
            } else {
                let n = (num10 as i32).max(1);
                num10 -= n as f32;
                (71, n)
            };
            // Coins take no prefix (`CanHavePrefixes` false) — no draw.
            out.push(BagGrant {
                item: id,
                stack: count as u32,
                prefix: 0,
            });
        }
    }

    /// The C# `QuickSpawnItem` replay helper for the per-boss twins.
    ///
    /// The prefix leg calls the SAME `roll_prefix` as production, so the
    /// equal-stream comparison pins the draw INTERLEAVE (where each
    /// natural roll sits among the chance rolls), not `prefix.rs`'s own
    /// draw count. That count is pinned independently - from the C#
    /// contract (`Item.cs:509` `CanHavePrefixes`, `Item.cs:538` the
    /// `Next(4)`) - by
    /// [`w4_f35_the_prefix_gate_is_one_draw_per_prefixable_grant`].
    fn spawn_replay(r: &mut UnifiedRandom, want: &mut Vec<BagGrant>, item: i32, stack: i32) {
        if stack <= 0 {
            return;
        }
        let prefix = crate::prefix::roll_prefix(item as u16, -1, r);
        want.push(BagGrant {
            item: item as u16,
            stack: stack as u32,
            prefix,
        });
    }

    /// The `TryGettingDevArmor` replay (`Player.cs:7892-8033`) for the
    /// mech-bag twins — the gate + the set pick + the pieces + the two
    /// torch tails, in the C# order. (A draw-interleave twin only: the
    /// 21 sets are pinned literally by
    /// [`w4_f35_dev_armor_all_21_sets_match_the_csharp_literals`].)
    fn dev_armor_replay(r: &mut UnifiedRandom, want: &mut Vec<BagGrant>, tenth: bool) {
        if r.next_max(if tenth { 8 } else { 16 }) != 0 {
            return;
        }
        let set = r.next_max(21);
        let pieces: &[i32] = match set {
            0 => &[666, 667, 668, 665, 3287],
            1 => &[1554, 1555, 1556, 1586],
            2 => &[1554, 1587, 1588, 1586],
            3 => &[1557, 1558, 1559, 1585],
            4 => &[1560, 1561, 1562, 1584],
            5 => &[1563, 1564, 1565, 3582],
            6 => &[1566, 1567, 1568],
            7 => &[1580, 1581, 1582, 1583],
            8 => &[3226, 3227, 3228, 3288],
            9 => &[3583, 3581, 3578, 3579, 3580],
            10 => &[3585, 3586, 3587, 3588],
            11 => &[3589, 3590, 3591, 3592],
            12 => &[3368, 3921, 3922, 3923, 3924],
            13 => &[3925, 3926, 3927, 3928, 3929],
            14 => &[4732, 4733, 4734, 4730],
            15 => &[4747, 4748, 4749, 4746],
            16 => &[4751, 4752, 4753, 4750],
            17 => &[4755, 4756, 4757, 4754],
            18 => &[5583, 5584, 5585, 5586, 5587],
            19 => &[5683, 5684, 5685, 5686],
            _ => &[6137, 6138, 6139, 6140, 6141],
        };
        for &p in pieces {
            spawn_replay(r, want, p, 1);
        }
        match set {
            10 => spawn_replay(r, want, 3024, 4),
            11 => spawn_replay(r, want, 3599, 4),
            _ => {}
        }
    }

    #[test]
    fn w4_f35_the_boss_bag_set_is_the_21_id_table() {
        // `ItemID.cs:1213` — 3318-3332 (15), 3860/3861/3862, 4782,
        // 4957, 5111. The grant-less Ogre/Dark Mage bags ARE in it.
        for k in 3318..=3332u16 {
            assert!(is_boss_bag(k), "{k}");
        }
        for k in [3860u16, 3861, 3862, 4782, 4957, 5111] {
            assert!(is_boss_bag(k), "{k}");
        }
        for k in [0u16, 3317, 3333, 3859, 3863, 4781, 4956, 5110, 5112] {
            assert!(!is_boss_bag(k), "{k} not a bag");
        }
    }

    #[test]
    fn w4_f35_quick_spawn_gates_the_stack_and_rolls_the_prefix() {
        // `Player.cs:7159` — stack <= 0 grants nothing, draws nothing.
        let mut rng = UnifiedRandom::new(7);
        let mut out = Vec::new();
        quick_spawn(&mut rng, &mut out, 2430, 0);
        quick_spawn(&mut rng, &mut out, 2430, -3);
        assert!(out.is_empty());
        assert_eq!(rng, UnifiedRandom::new(7), "no draws on the gate");
        // A non-prefixable kind (the Solidifier 998) grants with no
        // prefix draws (`Item.cs:509-512`'s CanHavePrefixes gate).
        quick_spawn(&mut rng, &mut out, 998, 1);
        assert_eq!(out, vec![BagGrant { item: 998, stack: 1, prefix: 0 }]);
        assert_eq!(rng, UnifiedRandom::new(7), "998 is not prefixable");
        // A prefixable kind (the Slime Staff 1309, a summon weapon)
        // rolls the natural prefix on the same stream.
        let mut twin = UnifiedRandom::new(7);
        let want = crate::prefix::roll_prefix(1309, -1, &mut twin);
        quick_spawn(&mut rng, &mut out, 1309, 1);
        assert_eq!(out[1].prefix, want);
        assert_eq!(rng, twin, "the prefix draws ride the same stream");
    }

    #[test]
    fn w4_f35_the_prefix_gate_is_one_draw_per_prefixable_grant() {
        // The natural roll's C# contract: `Item.cs:509` returns before
        // ANY draw when `CanHavePrefixes` is false, and `Item.cs:538`
        // takes exactly ONE `Next(4)` for a prefixable kind whose gate
        // hits. Pinned with a `ScriptRng` instead of on a replay leg that
        // calls `roll_prefix` itself, so a `prefix.rs` draw-count
        // regression fails a bag test.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        quick_spawn(&mut rng, &mut out, 998, 1);
        assert!(rng.ranges.is_empty(), "the Solidifier 998 is not prefixable");
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        quick_spawn(&mut rng, &mut out, 1309, 1);
        assert_eq!(rng.ranges, [(0, 4)], "the Slime Staff 1309 takes one Next(4)");
        // The 3/4 miss branch (`Item.cs:538-549`, `:1134-1143`): a
        // non-zero `Next(4)` falls into `RollAPrefix`, which draws
        // `Next(rollablePrefixes.Length)` — the Slime Staff 1309's summon
        // table has 22 entries (`PREFIXES_FOR_SUMMONS`), so `[1, 0]` picks
        // index 0 (Ruthless 85) and consumes exactly two draws.
        let mut rng = ScriptRng::new(&[1, 0]);
        let mut out = Vec::new();
        quick_spawn(&mut rng, &mut out, 1309, 1);
        assert_eq!(
            rng.ranges,
            [(0, 4), (0, 22)],
            "the Next(4) miss draws RollAPrefix's Next(22) table pick"
        );
        assert_eq!(out[0].prefix, 85, "the summon table's index 0 is prefix 85");
        // The King Slime arm end to end: the six chance rolls, then the
        // two prefix gates (the Slime Staff 1309 and the Royal Gel 3090 -
        // the arm's only prefixable grants), then the money tail.
        let mut rng = ScriptRng::new(&[0, 0, 0, 0, 1, 0, 0, 0]);
        let mut out = Vec::new();
        open_boss_bag(3318, &BagEnv::default(), &mut rng, &mut out);
        assert_eq!(
            rng.ranges[..9],
            [(0, 2), (0, 7), (0, 3), (0, 3), (0, 3), (0, 2), (0, 30), (0, 4), (0, 4)],
            "one Next(4) per prefixable grant, none for the rest"
        );
    }

    #[test]
    fn w4_f35_king_slime_bag_zero_script_grants_the_whole_arm() {
        // The neutral script (every roll hits its minimum) with ONE
        // forced 1 to break the piece do-while: saddle, mask, TWO
        // DISTINCT pieces (256 then a re-pick to 257), the Slime Gun,
        // the Solidifier, the Slime Staff, the Royal Gel — then money.
        // The saddle/mask/ninja-piece grants are not prefixable (no
        // draws); the staff/gel prefix draws fall back to the script's
        // 0 and only affect prefix values, never the item order.
        let mut rng = ScriptRng::new(&[0, 0, 0, 0, 1, 0, 0, 0]);
        let mut out = Vec::new();
        open_boss_bag(3318, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..8],
            [2430, 2493, 256, 257, 2610, 998, 1309, 3090],
            "the grant arm: {its:?}"
        );
        // The re-pick fired once: THREE Next(3) piece draws (num3=256,
        // num4=256, re-pick=257 breaks the loop).
        let piece_draws: Vec<_> = rng.ranges.iter().filter(|r| **r == (0, 3)).collect();
        assert_eq!(piece_draws.len(), 3, "the do-while re-picked once");
        // The money tail follows (the all-zero script hits every bonus
        // gate — the coin VALUES are the ladder test's pin);
        // here only that the remainder is coins.
        assert!(its[8..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_king_slime_bag_failed_rolls_skip_the_optionals() {
        // Forced misses: saddle 1/2 fails (1), mask 1/7 fails (1),
        // pieces 256/258 (distinct, no re-pick), hook/gun else arm
        // (1 → the Slime Hook 2585), staff 1/30 fails (1).
        let mut rng = ScriptRng::new(&[1, 1, 0, 2, 1, 1]);
        let mut out = Vec::new();
        open_boss_bag(3318, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..5], [256, 258, 2585, 998, 3090], "{its:?}");
        // Six scripted arm rolls, then the Royal Gel `Next(4)` natural
        // prefix gate (7th draw) — no re-pick.
        assert_eq!(rng.ranges[..6], [(0, 2), (0, 7), (0, 3), (0, 3), (0, 2), (0, 30)]);
        assert_eq!(rng.ranges[6], (0, 4), "the Royal Gel 3090 prefix gate");
    }

    #[test]
    fn w4_f35_king_slime_bag_replays_the_csharp_draw_order() {
        // The same-seed twin: the bag arm's rolls replayed in the C#
        // expression order on a raw UnifiedRandom — the grants AND the
        // final stream state match (the prefix draws interleaved).
        for seed in [1i32, 42, 20261121] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(3318, &BagEnv::default(), &mut got_rng, &mut got);

            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            if r.next_max(2) == 0 {
                spawn_replay(&mut r, &mut want, 2430, 1);
            }
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 2493, 1);
            }
            let num3 = r.next_range(256, 259);
            let mut num4 = r.next_range(256, 259);
            while num4 == num3 {
                num4 = r.next_range(256, 259);
            }
            spawn_replay(&mut r, &mut want, num3, 1);
            spawn_replay(&mut r, &mut want, num4, 1);
            if r.next_max(2) == 0 {
                spawn_replay(&mut r, &mut want, 2610, 1);
            } else {
                spawn_replay(&mut r, &mut want, 2585, 1);
            }
            spawn_replay(&mut r, &mut want, 998, 1);
            if r.next_max(30) == 0 {
                spawn_replay(&mut r, &mut want, 1309, 1);
            }
            spawn_replay(&mut r, &mut want, 3090, 1);
            money_replay_on(&mut r, 50, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}: the grants + prefixes");
            assert_eq!(got_rng, r, "seed {seed}: the stream state");
        }
    }

    #[test]
    fn w4_f35_eoc_bag_zero_script_grants_the_whole_arm() {
        // Corruption (crimson=false): the ore 56, the seeds 59. The
        // zero script: mask 1/7 hits, binoculars 1/30 hits, the three
        // ore draws all 10 (stack 30), seeds 1, arrows 20, the shield.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3319, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..6], [2112, 1299, 56, 59, 47, 3097], "{its:?}");
        assert_eq!(out[2].stack, 30, "three Next(21)+10 draws summed");
        assert_eq!(out[3].stack, 1, "Next(3)+1 minimum");
        assert_eq!(out[4].stack, 20, "Next(31)+20 minimum");
        // The ore stack's THREE draws are all Next(21) — the census.
        let ore_draws: Vec<_> = rng.ranges.iter().skip(2).take(3).copied().collect();
        assert_eq!(ore_draws, [(0, 21); 3], "the triple-draw ore stack");
        // The money tail follows (the all-zero script hits every bonus
        // gate — the coin VALUES are the ladder test's pin).
        assert!(its[6..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_eoc_bag_crimson_swaps_the_ore_and_seeds() {
        // `:7243` — the crimson world grants Crimtane Ore 880 + the
        // Crimson Seeds 2171 (`ItemID.cs:5886`; the corruption pair is
        // the Demonite Ore 56 / Corrupt Seeds 59).
        let env = BagEnv { crimson: true, ..Default::default() };
        let mut rng = ScriptRng::new(&[6, 29]); // mask + binoculars miss
        let mut out = Vec::new();
        open_boss_bag(3319, &env, &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..4], [880, 2171, 47, 3097], "{its:?}");
    }

    #[test]
    fn w4_f35_eoc_bag_replays_the_csharp_draw_order() {
        for seed in [5i32, 99] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(3319, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 2112, 1);
            }
            if r.next_max(30) == 0 {
                spawn_replay(&mut r, &mut want, 1299, 1);
            }
            let stack = r.next_range(0, 21) + 10 + (r.next_range(0, 21) + 10) + (r.next_range(0, 21) + 10);
            spawn_replay(&mut r, &mut want, 56, stack);
            let sr_stack = r.next_range(0, 3) + 1;
            spawn_replay(&mut r, &mut want, 59, sr_stack);
            let sr_stack = r.next_range(0, 31) + 20;
            spawn_replay(&mut r, &mut want, 47, sr_stack);
            spawn_replay(&mut r, &mut want, 3097, 1);
            money_replay_on(&mut r, 4, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}: the grants + prefixes");
            assert_eq!(got_rng, r, "seed {seed}: the stream state");
        }
    }

    #[test]
    fn w4_f35_eow_bag_zero_script_grants_the_whole_arm() {
        // The zero script: the discarded num5 draws Next(15,30) first
        // (the stream advances though the value is never read), ore
        // 80, scales 20, the bone 1/20 hits, the mask 1/7 hits, the
        // Worm Scarf — then the money tail (the all-zero script hits
        // every bonus gate; the coin VALUES are the ladder test's pin).
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3320, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..5], [56, 86, 994, 2111, 3224], "{its:?}");
        assert_eq!(out[0].stack, 80, "the classic ore range minimum");
        assert_eq!(out[1].stack, 20, "the classic scales minimum");
        assert!(its[5..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
        // The FIRST draw is the discarded Next(15, 30) — the census.
        assert_eq!(rng.ranges[0], (0, 15), "num5 Next(15,30) span 15");
    }

    #[test]
    fn w4_f35_eow_bag_master_mode_bumps_the_ore_and_scales() {
        // `:7254-7273` — master: ore Next(110,136), scales Next(30,51).
        // The all-zero script hits every chance (bone + mask grant too);
        // the ore/scales MINIMA pin the master ranges (110/30 vs the
        // classic 80/20). The ore 56 is NOT prefixable (CanHavePrefixes
        // false, `Item.cs:509`), so it draws nothing at all and the order
        // is unaffected.
        let env = BagEnv { master_mode: true, ..Default::default() };
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3320, &env, &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..5], [56, 86, 994, 2111, 3224], "{its:?}");
        assert_eq!(out[0].stack, 110, "the master ore minimum");
        assert_eq!(out[1].stack, 30, "the master scales minimum");
    }

    #[test]
    fn w4_f35_eow_bag_replays_the_csharp_draw_order_both_modes() {
        for master in [false, true] {
            for seed in [11i32, 2024] {
                let env = BagEnv { master_mode: master, ..Default::default() };
                let mut got_rng = UnifiedRandom::new(seed);
                let mut got = Vec::new();
                open_boss_bag(3320, &env, &mut got_rng, &mut got);
                let mut r = UnifiedRandom::new(seed);
                let mut want: Vec<BagGrant> = Vec::new();
                let _num5 = r.next_range(15, 30); // the discarded draw
                if master {
                    let sr_stack = r.next_range(110, 136);
                    spawn_replay(&mut r, &mut want, 56, sr_stack);
                    let sr_stack = r.next_range(30, 51);
                    spawn_replay(&mut r, &mut want, 86, sr_stack);
                } else {
                    let sr_stack = r.next_range(80, 111);
                    spawn_replay(&mut r, &mut want, 56, sr_stack);
                    let sr_stack = r.next_range(20, 41);
                    spawn_replay(&mut r, &mut want, 86, sr_stack);
                }
                if r.next_max(20) == 0 {
                    spawn_replay(&mut r, &mut want, 994, 1);
                }
                if r.next_max(7) == 0 {
                    spawn_replay(&mut r, &mut want, 2111, 1);
                }
                spawn_replay(&mut r, &mut want, 3224, 1);
                money_replay_on(&mut r, 13, 1.0, &mut want);
                assert_eq!(got, want, "master {master} seed {seed}");
                assert_eq!(got_rng, r, "master {master} seed {seed} stream");
            }
        }
    }

    #[test]
    fn w4_f35_boc_bag_zero_script_grants_the_whole_arm() {
        // The zero script: the discarded num6 Next(20,46) first, ore
        // 880×80, samples 1329×20, the mask 1/7 + rattle 1/20 hit, the
        // Brain of Confusion — then coins.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3321, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..5], [880, 1329, 2104, 3060, 3223], "{its:?}");
        assert_eq!(out[0].stack, 80);
        assert_eq!(out[1].stack, 20);
        assert!(its[5..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
        // The FIRST draw is the discarded Next(20, 46) — span 26.
        assert_eq!(rng.ranges[0], (0, 26), "num6 Next(20,46) span 26");
    }

    #[test]
    fn w4_f35_boc_bag_master_mode_bumps_the_ore_and_samples() {
        // The all-zero script hits every chance; the ore/samples MINIMA
        // pin the master ranges (110/30). The Crimtane ore 880 is not
        // prefixable, the Brain of Confusion 3223 is (its gate draws 0).
        let env = BagEnv { master_mode: true, ..Default::default() };
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3321, &env, &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..5], [880, 1329, 2104, 3060, 3223], "{its:?}");
        assert_eq!(out[0].stack, 110);
        assert_eq!(out[1].stack, 30);
    }

    #[test]
    fn w4_f35_boc_bag_replays_the_csharp_draw_order_both_modes() {
        for master in [false, true] {
            for seed in [13i32, 555] {
                let env = BagEnv { master_mode: master, ..Default::default() };
                let mut got_rng = UnifiedRandom::new(seed);
                let mut got = Vec::new();
                open_boss_bag(3321, &env, &mut got_rng, &mut got);
                let mut r = UnifiedRandom::new(seed);
                let mut want: Vec<BagGrant> = Vec::new();
                let _num6 = r.next_range(20, 46);
                if master {
                    let sr_stack = r.next_range(110, 136);
                    spawn_replay(&mut r, &mut want, 880, sr_stack);
                    let sr_stack = r.next_range(30, 51);
                    spawn_replay(&mut r, &mut want, 1329, sr_stack);
                } else {
                    let sr_stack = r.next_range(80, 111);
                    spawn_replay(&mut r, &mut want, 880, sr_stack);
                    let sr_stack = r.next_range(20, 41);
                    spawn_replay(&mut r, &mut want, 1329, sr_stack);
                }
                if r.next_max(7) == 0 {
                    spawn_replay(&mut r, &mut want, 2104, 1);
                }
                if r.next_max(20) == 0 {
                    spawn_replay(&mut r, &mut want, 3060, 1);
                }
                spawn_replay(&mut r, &mut want, 3223, 1);
                money_replay_on(&mut r, 266, 1.0, &mut want);
                assert_eq!(got, want, "master {master} seed {seed}");
                assert_eq!(got_rng, r, "master {master} seed {seed} stream");
            }
        }
    }

    #[test]
    fn w4_f35_queen_bee_bag_zero_script_grants_the_whole_arm() {
        // The zero script: mask hits, weapon pick 0 → the Bee Gun 1121,
        // the Hive Backpack, all four 1/3+1/9×3 optionals hit, the Hive
        // Wand, the bottle pick 842, Beenades 10, Wax 17 — then coins.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3322, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..10],
            [2108, 1121, 3333, 1132, 1170, 2502, 5483, 1129, 842, 1130],
            "{its:?}"
        );
        assert_eq!(its[10], 2431);
        assert_eq!(out[9].stack, 10, "Beenades Next(10,31) minimum");
        assert_eq!(out[10].stack, 17, "Wax Next(17,31) minimum");
        assert!(its[11..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_queen_bee_bag_weapon_and_bottle_picks() {
        // The weapon Next(3) maps 0/1/2 → 1121/1123/2888 and the bottle
        // Next(842,845) → 842..844. Across many seeds the replay pins the
        // mapping; here a sweep collects every weapon/bottle the arm can
        // grant and asserts the sets are exactly the C# tables (the
        // forced-script positions would depend on the prefixable grants'
        // interleaved draws, so the sweep is the robust pin).
        let mut weapons = std::collections::BTreeSet::new();
        let mut bottles = std::collections::BTreeSet::new();
        for seed in 0..400i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut out = Vec::new();
            open_boss_bag(3322, &BagEnv::default(), &mut rng, &mut out);
            let its = items(&out);
            // The weapon is the grant right before the Hive Backpack 3333.
            let bp = its.iter().position(|&i| i == 3333).unwrap();
            weapons.insert(its[bp - 1]);
            // The bottle is the grant right after the Hive Wand 1129.
            let hw = its.iter().position(|&i| i == 1129).unwrap();
            bottles.insert(its[hw + 1]);
        }
        assert_eq!(weapons, [1121, 1123, 2888].into_iter().collect(), "the weapon table");
        assert_eq!(bottles, [842, 843, 844].into_iter().collect(), "the bottle table");
    }

    #[test]
    fn w4_f35_queen_bee_bag_replays_the_csharp_draw_order() {
        for seed in [17i32, 808] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(3322, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 2108, 1);
            }
            let num7 = match r.next_max(3) {
                0 => 1121,
                1 => 1123,
                _ => 2888,
            };
            spawn_replay(&mut r, &mut want, num7, 1);
            spawn_replay(&mut r, &mut want, 3333, 1);
            if r.next_max(3) == 0 {
                spawn_replay(&mut r, &mut want, 1132, 1);
            }
            if r.next_max(9) == 0 {
                spawn_replay(&mut r, &mut want, 1170, 1);
            }
            if r.next_max(9) == 0 {
                spawn_replay(&mut r, &mut want, 2502, 1);
            }
            if r.next_max(9) == 0 {
                spawn_replay(&mut r, &mut want, 5483, 1);
            }
            spawn_replay(&mut r, &mut want, 1129, 1);
            let sr_item = r.next_range(842, 845);
            spawn_replay(&mut r, &mut want, sr_item, 1);
            let sr_stack = r.next_range(10, 31);
            spawn_replay(&mut r, &mut want, 1130, sr_stack);
            let sr_stack = r.next_range(17, 31);
            spawn_replay(&mut r, &mut want, 2431, sr_stack);
            money_replay_on(&mut r, 222, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_skeletron_bag_grants_the_glove_then_one_weapon() {
        // The Bone Glove ALWAYS leads, then exactly ONE of the three
        // weapons by Next(3) — then coins. A seed sweep asserts the glove
        // leads, the weapon is a table member, and every weapon appears
        // (the glove is prefixable, so a forced script's pick position
        // would depend on its interleaved draws).
        let mut weapons = std::collections::BTreeSet::new();
        for seed in 0..300i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut out = Vec::new();
            open_boss_bag(3323, &BagEnv::default(), &mut rng, &mut out);
            let its = items(&out);
            assert_eq!(its[0], 3245, "the Bone Glove leads");
            assert!([1281, 1273, 1313].contains(&its[1]), "a weapon: {}", its[1]);
            assert!(its[2..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
            weapons.insert(its[1]);
        }
        assert_eq!(weapons, [1281, 1273, 1313].into_iter().collect(), "the weapon table");
    }

    #[test]
    fn w4_f35_skeletron_bag_replays_the_csharp_draw_order() {
        for seed in [19i32, 313] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(3323, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            spawn_replay(&mut r, &mut want, 3245, 1);
            match r.next_max(3) {
                0 => spawn_replay(&mut r, &mut want, 1281, 1),
                1 => spawn_replay(&mut r, &mut want, 1273, 1),
                _ => spawn_replay(&mut r, &mut want, 1313, 1),
            }
            money_replay_on(&mut r, 35, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_wof_bag_zero_script_grants_the_whole_arm() {
        // The zero script: mask hits, the Pwnhammer, the Demon Heart
        // (no extra accessory), the emblem pick 0 → Sorcerer 489, the
        // weapon pick 0 → Laser Rifle 514 — then coins.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3324, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..5], [2105, 367, 3335, 489, 514], "{its:?}");
        assert!(its[5..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_wof_bag_demon_heart_skips_with_the_extra_slot() {
        // `:7384` — extraAccessory=true (the Demon Heart already used)
        // skips the second heart; the emblem/weapon picks still run. The
        // all-zero script hits every chance (mask grants, emblem 0 →
        // Sorcerer 489, weapon 0 → Laser Rifle 514); the heart is absent.
        let env = BagEnv { extra_accessory: true, ..Default::default() };
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3324, &env, &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..4], [2105, 367, 489, 514], "{its:?}");
        assert!(!its.contains(&3335), "no second Demon Heart");
    }

    #[test]
    fn w4_f35_wof_bag_emblem_and_weapon_picks() {
        // The emblem Next(4) maps 0/1/2 → 489/490/491 and 3 → Summoner
        // 2998; the weapon Next(4) → 514/426/434/4912. A seed sweep
        // collects every emblem/weapon the arm can grant and asserts the
        // sets are exactly the C# tables (the forced-script positions
        // would depend on the prefixable grants' interleaved draws).
        let mut emblems = std::collections::BTreeSet::new();
        let mut weapons = std::collections::BTreeSet::new();
        for seed in 0..400i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut out = Vec::new();
            open_boss_bag(3324, &BagEnv::default(), &mut rng, &mut out);
            let its = items(&out);
            // The emblem follows the Demon Heart 3335; the weapon follows
            // the emblem (the last two grants before the coins).
            let dh = its.iter().position(|&i| i == 3335).unwrap();
            emblems.insert(its[dh + 1]);
            weapons.insert(its[dh + 2]);
        }
        assert_eq!(emblems, [489, 490, 491, 2998].into_iter().collect(), "the emblem table");
        assert_eq!(weapons, [514, 426, 434, 4912].into_iter().collect(), "the weapon table");
    }

    #[test]
    fn w4_f35_wof_bag_replays_the_csharp_draw_order_both_accessory_states() {
        for extra in [false, true] {
            for seed in [23i32, 113113] {
                let env = BagEnv { extra_accessory: extra, ..Default::default() };
                let mut got_rng = UnifiedRandom::new(seed);
                let mut got = Vec::new();
                open_boss_bag(3324, &env, &mut got_rng, &mut got);
                let mut r = UnifiedRandom::new(seed);
                let mut want: Vec<BagGrant> = Vec::new();
                if r.next_max(7) == 0 {
                    spawn_replay(&mut r, &mut want, 2105, 1);
                }
                spawn_replay(&mut r, &mut want, 367, 1);
                if !extra {
                    spawn_replay(&mut r, &mut want, 3335, 1);
                }
                let num8 = r.next_max(4);
                spawn_replay(&mut r, &mut want, if num8 != 3 { 489 + num8 } else { 2998 }, 1);
                match r.next_max(4) {
                    0 => spawn_replay(&mut r, &mut want, 514, 1),
                    1 => spawn_replay(&mut r, &mut want, 426, 1),
                    2 => spawn_replay(&mut r, &mut want, 434, 1),
                    _ => spawn_replay(&mut r, &mut want, 4912, 1),
                }
                money_replay_on(&mut r, 113, 1.0, &mut want);
                assert_eq!(got, want, "extra {extra} seed {seed}");
                assert_eq!(got_rng, r, "extra {extra} seed {seed} stream");
            }
        }
    }

    #[test]
    fn w4_f35_destroyer_bag_zero_script_grants_the_whole_arm() {
        // The zero script: the dev-armor gate HITS (0) and set 0 grants
        // the five Red pieces FIRST, then the mask 1/7, Souls of Might
        // 25, Hallowed Bars 20, the Mechanical Wagon Piece — then coins.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3325, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..9],
            [666, 667, 668, 665, 3287, 2113, 548, 1225, 3355],
            "the dev set leads: {its:?}"
        );
        assert_eq!(out[6].stack, 25, "Souls Next(25,41) minimum");
        assert_eq!(out[7].stack, 20, "Bars Next(20,36) minimum");
        assert!(its[9..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_destroyer_bag_dev_armor_miss_skips_the_set() {
        // The gate draw 1 misses: no dev set, the arm starts at the mask.
        let mut rng = ScriptRng::new(&[1, 6]); // dev miss, mask miss
        let mut out = Vec::new();
        open_boss_bag(3325, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..3], [548, 1225, 3355], "{its:?}");
    }

    #[test]
    fn w4_f35_destroyer_bag_replays_the_csharp_draw_order() {
        for seed in [29i32, 134134] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(3325, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            dev_armor_replay(&mut r, &mut want, false);
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 2113, 1);
            }
            let sr_stack = r.next_range(25, 41);
            spawn_replay(&mut r, &mut want, 548, sr_stack);
            let sr_stack = r.next_range(20, 36);
            spawn_replay(&mut r, &mut want, 1225, sr_stack);
            spawn_replay(&mut r, &mut want, 3355, 1);
            money_replay_on(&mut r, 134, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_twins_bag_zero_script_grants_the_whole_arm() {
        // The dev set leads (gate 0, set 0), then the Twin Mask, Souls
        // of Sight 25, Hallowed Bars 20, the Mechanical Wheel Piece.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3326, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..9],
            [666, 667, 668, 665, 3287, 2106, 549, 1225, 3354],
            "{its:?}"
        );
        assert_eq!(out[6].stack, 25);
        assert_eq!(out[7].stack, 20);
        assert!(its[9..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_twins_bag_replays_the_csharp_draw_order() {
        for seed in [31i32, 125126] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(3326, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            dev_armor_replay(&mut r, &mut want, false);
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 2106, 1);
            }
            let sr_stack = r.next_range(25, 41);
            spawn_replay(&mut r, &mut want, 549, sr_stack);
            let sr_stack = r.next_range(20, 36);
            spawn_replay(&mut r, &mut want, 1225, sr_stack);
            spawn_replay(&mut r, &mut want, 3354, 1);
            money_replay_on(&mut r, 125, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_prime_bag_zero_script_grants_the_whole_arm() {
        // The dev set leads, then the Prime Mask, Souls of Fright 25,
        // Hallowed Bars 20, the Mechanical Battery Piece.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3327, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..9],
            [666, 667, 668, 665, 3287, 2107, 547, 1225, 3356],
            "{its:?}"
        );
        assert_eq!(out[6].stack, 25);
        assert_eq!(out[7].stack, 20);
        assert!(its[9..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_prime_bag_replays_the_csharp_draw_order() {
        for seed in [37i32, 127127] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(3327, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            dev_armor_replay(&mut r, &mut want, false);
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 2107, 1);
            }
            let sr_stack = r.next_range(25, 41);
            spawn_replay(&mut r, &mut want, 547, sr_stack);
            let sr_stack = r.next_range(20, 36);
            spawn_replay(&mut r, &mut want, 1225, sr_stack);
            spawn_replay(&mut r, &mut want, 3356, 1);
            money_replay_on(&mut r, 127, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_plantera_bag_zero_script_grants_the_whole_arm() {
        // The dev set leads, then the mask, the Temple Key, the Spore
        // Sac, all four optionals hit (Seedling/Axe/Pygmy/Thorn Hook),
        // the weapon pick 0 → Grenade Launcher + Rocket I 50 — coins.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3328, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..12],
            [666, 667, 668, 665, 3287, 2109, 1141, 3336, 1182, 1305, 1157, 3021],
            "{its:?}"
        );
        assert_eq!(its[12], 758, "the weapon pick 0");
        assert_eq!(its[13], 771, "the rocket tail");
        assert_eq!(out[13].stack, 50, "Rocket I Next(50,151) minimum");
        assert!(its[14..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_plantera_bag_weapon_picks_one_through_seven() {
        // The Next(8) pick: 0 → the Grenade Launcher 758 + Rocket I 771,
        // 1..7 → one weapon each. A seed sweep collects every weapon the
        // arm can grant and asserts the set is exactly the C# table (the
        // forced-script positions would depend on the prefixable grants'
        // interleaved draws). The weapon is the grant right after the
        // Spore Sac 3336 (the optionals vary, so anchor on the Sac).
        let mut weapons = std::collections::BTreeSet::new();
        for seed in 0..600i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut out = Vec::new();
            open_boss_bag(3328, &BagEnv::default(), &mut rng, &mut out);
            let its = items(&out);
            let sac = its.iter().position(|&i| i == 3336).unwrap();
            // The weapon block is the last grant(s) before the coins:
            // find the first coin after the Sac and take the grant before it.
            let coin = its[sac..].iter().position(|i| (71..=74).contains(i)).map(|p| sac + p);
            let end = coin.unwrap_or(its.len());
            // The weapon is the first non-optional grant after the Sac;
            // the optionals (1182/1305/1157/3021) may intervene. Collect
            // every grant in (sac, end) that is a weapon-table member.
            for &i in &its[sac + 1..end] {
                if [758, 1255, 788, 1178, 1259, 1155, 3018, 5477].contains(&i) {
                    weapons.insert(i);
                }
            }
        }
        assert_eq!(
            weapons,
            [758, 1255, 788, 1178, 1259, 1155, 3018, 5477].into_iter().collect(),
            "the weapon table"
        );
    }

    #[test]
    fn w4_f35_plantera_bag_replays_the_csharp_draw_order() {
        for seed in [41i32, 262262] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(3328, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            dev_armor_replay(&mut r, &mut want, false);
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 2109, 1);
            }
            spawn_replay(&mut r, &mut want, 1141, 1);
            spawn_replay(&mut r, &mut want, 3336, 1);
            if r.next_max(15) == 0 {
                spawn_replay(&mut r, &mut want, 1182, 1);
            }
            if r.next_max(20) == 0 {
                spawn_replay(&mut r, &mut want, 1305, 1);
            }
            if r.next_max(2) == 0 {
                spawn_replay(&mut r, &mut want, 1157, 1);
            }
            if r.next_max(10) == 0 {
                spawn_replay(&mut r, &mut want, 3021, 1);
            }
            match r.next_max(8) {
                0 => {
                    spawn_replay(&mut r, &mut want, 758, 1);
                    let sr_stack = r.next_range(50, 151);
                    spawn_replay(&mut r, &mut want, 771, sr_stack);
                }
                1 => spawn_replay(&mut r, &mut want, 1255, 1),
                2 => spawn_replay(&mut r, &mut want, 788, 1),
                3 => spawn_replay(&mut r, &mut want, 1178, 1),
                4 => spawn_replay(&mut r, &mut want, 1259, 1),
                5 => spawn_replay(&mut r, &mut want, 1155, 1),
                6 => spawn_replay(&mut r, &mut want, 3018, 1),
                _ => spawn_replay(&mut r, &mut want, 5477, 1),
            }
            money_replay_on(&mut r, 262, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_golem_bag_zero_script_grants_the_whole_arm() {
        // The dev set leads, then the Shiny Stone (always, BEFORE the
        // mask), the mask 1/7, the Mobius Strip 1/6, the Picksaw 1/3,
        // the weapon pick 0 → Stynger + Bolts 60, the Husks 18 — coins.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3329, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..11],
            [666, 667, 668, 665, 3287, 3337, 2110, 6158, 1294, 1258, 1261],
            "{its:?}"
        );
        assert_eq!(out[10].stack, 60, "Bolts Next(60,181) minimum");
        assert_eq!(its[11], 2218, "the husks close the arm");
        assert_eq!(out[11].stack, 18, "Husks Next(18,24) minimum");
        assert!(its[12..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_golem_bag_weapon_picks_one_through_six() {
        // The Next(7) pick: 0 → Stynger 1258 + Bolts 1261, 1..6 → one
        // weapon each. A seed sweep collects every weapon-table member
        // the arm grants (the weapon block sits between the Shiny Stone
        // 3337 and the Beetle Husks 2218; the forced-script positions
        // would depend on the prefixable grants' interleaved draws).
        let mut weapons = std::collections::BTreeSet::new();
        for seed in 0..600i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut out = Vec::new();
            open_boss_bag(3329, &BagEnv::default(), &mut rng, &mut out);
            let its = items(&out);
            let stone = its.iter().position(|&i| i == 3337).unwrap();
            let husk = its.iter().position(|&i| i == 2218).unwrap();
            for &i in &its[stone + 1..husk] {
                if [1258, 1122, 899, 1248, 1295, 1296, 1297].contains(&i) {
                    weapons.insert(i);
                }
            }
        }
        assert_eq!(
            weapons,
            [1258, 1122, 899, 1248, 1295, 1296, 1297].into_iter().collect(),
            "the weapon table"
        );
    }

    #[test]
    fn w4_f35_golem_bag_replays_the_csharp_draw_order() {
        for seed in [43i32, 245245] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(3329, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            dev_armor_replay(&mut r, &mut want, false);
            spawn_replay(&mut r, &mut want, 3337, 1);
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 2110, 1);
            }
            if r.next_max(6) == 0 {
                spawn_replay(&mut r, &mut want, 6158, 1);
            }
            if r.next_max(3) == 0 {
                spawn_replay(&mut r, &mut want, 1294, 1);
            }
            match r.next_max(7) {
                0 => {
                    spawn_replay(&mut r, &mut want, 1258, 1);
                    let sr_stack = r.next_range(60, 181);
                    spawn_replay(&mut r, &mut want, 1261, sr_stack);
                }
                1 => spawn_replay(&mut r, &mut want, 1122, 1),
                2 => spawn_replay(&mut r, &mut want, 899, 1),
                3 => spawn_replay(&mut r, &mut want, 1248, 1),
                4 => spawn_replay(&mut r, &mut want, 1295, 1),
                5 => spawn_replay(&mut r, &mut want, 1296, 1),
                _ => spawn_replay(&mut r, &mut want, 1297, 1),
            }
            let sr_stack = r.next_range(18, 24);
            spawn_replay(&mut r, &mut want, 2218, sr_stack);
            money_replay_on(&mut r, 245, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_fishron_bag_zero_script_grants_the_whole_arm() {
        // The dev set leads, then the Shrimpy Truffle (always), the
        // mask 1/7, the wings 1/10, the weapon pick 0 → Flairon — coins.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3330, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..8],
            [666, 667, 668, 665, 3287, 3367, 2588, 2609],
            "{its:?}"
        );
        assert_eq!(its[8], 5526, "the weapon pick 0");
        assert!(its[9..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_fishron_bag_option_six_swaps_on_the_remix_seed() {
        // `:7564-7573` — option 6: remix → the Aqua Scepter 157, else
        // the Bubble Gun 2623. The other options never swap.
        for (remix, want) in [(false, 2623u16), (true, 157)] {
            let env = BagEnv { remix, ..Default::default() };
            // dev miss, mask miss, wings miss, pick 6.
            let mut rng = ScriptRng::new(&[1, 6, 9, 6]);
            let mut out = Vec::new();
            open_boss_bag(3330, &env, &mut rng, &mut out);
            let its = items(&out);
            assert_eq!(its[..2], [3367, want], "remix {remix}: {its:?}");
        }
        // Option 3 (the Tempest Staff) is the same in both worlds.
        for remix in [false, true] {
            let env = BagEnv { remix, ..Default::default() };
            let mut rng = ScriptRng::new(&[1, 6, 9, 3]);
            let mut out = Vec::new();
            open_boss_bag(3330, &env, &mut rng, &mut out);
            assert_eq!(items(&out)[1], 2621, "remix {remix}");
        }
    }

    #[test]
    fn w4_f35_fishron_bag_replays_the_csharp_draw_order_both_seeds() {
        for remix in [false, true] {
            for seed in [47i32, 370370] {
                let env = BagEnv { remix, ..Default::default() };
                let mut got_rng = UnifiedRandom::new(seed);
                let mut got = Vec::new();
                open_boss_bag(3330, &env, &mut got_rng, &mut got);
                let mut r = UnifiedRandom::new(seed);
                let mut want: Vec<BagGrant> = Vec::new();
                dev_armor_replay(&mut r, &mut want, false);
                spawn_replay(&mut r, &mut want, 3367, 1);
                if r.next_max(7) == 0 {
                    spawn_replay(&mut r, &mut want, 2588, 1);
                }
                if r.next_max(10) == 0 {
                    spawn_replay(&mut r, &mut want, 2609, 1);
                }
                match r.next_max(7) {
                    0 => spawn_replay(&mut r, &mut want, 5526, 1),
                    1 => spawn_replay(&mut r, &mut want, 2624, 1),
                    2 => spawn_replay(&mut r, &mut want, 2622, 1),
                    3 => spawn_replay(&mut r, &mut want, 2621, 1),
                    4 => spawn_replay(&mut r, &mut want, 5478, 1),
                    5 => spawn_replay(&mut r, &mut want, 3291, 1),
                    _ => {
                        if remix {
                            spawn_replay(&mut r, &mut want, 157, 1);
                        } else {
                            spawn_replay(&mut r, &mut want, 2623, 1);
                        }
                    }
                }
                money_replay_on(&mut r, 370, 1.0, &mut want);
                assert_eq!(got, want, "remix {remix} seed {seed}");
                assert_eq!(got_rng, r, "remix {remix} seed {seed} stream");
            }
        }
    }

    #[test]
    fn w4_f35_cultist_bag_grants_only_the_dev_set_and_the_mask() {
        // The whole arm: the dev-armor roll + the mask 1/7 — nothing
        // else (the Cultist bag has no expert-exclusive item).
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3331, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..6], [666, 667, 668, 665, 3287, 3372], "{its:?}");
        assert!(its[6..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
        // Both miss: only coins.
        let mut rng = ScriptRng::new(&[1, 6]);
        let mut out = Vec::new();
        open_boss_bag(3331, &BagEnv::default(), &mut rng, &mut out);
        assert!(items(&out).iter().all(|i| (71..=74).contains(i)), "{out:?}");
    }

    #[test]
    fn w4_f35_cultist_bag_replays_the_csharp_draw_order() {
        for seed in [53i32, 439439] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(3331, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            dev_armor_replay(&mut r, &mut want, false);
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 3372, 1);
            }
            money_replay_on(&mut r, 439, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_moon_lord_bag_zero_script_grants_the_whole_arm() {
        // The dev set leads, then the mask 1/7, the minecart 1/10, the
        // Portal Gun (none owned), Luminite 90, the three always-grants,
        // then the bundle: pick 0 → 3063, RemoveAt, pick 0 → 3389.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3332, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..13],
            [666, 667, 668, 665, 3287, 3373, 4469, 3384, 3460, 1131, 3577, 4954, 3063],
            "{its:?}"
        );
        assert_eq!(out[8].stack, 90, "Luminite Next(90,111) minimum");
        assert_eq!(its[13], 3389, "the second bundle pick after RemoveAt");
        assert!(its[14..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_moon_lord_bag_portal_gun_skips_when_owned() {
        // `:7731` — HasItem(3384) skips the second Portal Gun; the
        // bundle still drops two distinct weapons.
        let env = BagEnv { has_portal_gun: true, ..Default::default() };
        let mut rng = ScriptRng::new(&[1, 6, 9]); // dev/mask/minecart miss
        let mut out = Vec::new();
        open_boss_bag(3332, &env, &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[..5], [3460, 1131, 3577, 4954, 3063], "{its:?}");
        assert!(!its.contains(&3384), "no second Portal Gun");
        assert_eq!(its[5], 3389);
    }

    #[test]
    fn w4_f35_moon_lord_bag_bundle_picks_two_distinct_weapons() {
        // The RemoveAt shrink grants TWO DISTINCT members of the ten-
        // option list. A seed sweep asserts the pair is always distinct
        // and both members of the C# table (the forced-script positions
        // would depend on the prefixable bundle weapons' interleaved
        // draws). The bundle is the last two grants before the coins.
        let table = [3063, 3389, 3065, 1553, 3930, 3541, 3570, 3571, 3569, 5480];
        for seed in 0..400i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut out = Vec::new();
            open_boss_bag(3332, &BagEnv::default(), &mut rng, &mut out);
            let its = items(&out);
            let coin = its.iter().position(|i| (71..=74).contains(i)).unwrap_or(its.len());
            let (a, b) = (its[coin - 2], its[coin - 1]);
            assert_ne!(a, b, "seed {seed}: the bundle never repeats");
            assert!(table.contains(&a), "seed {seed}: {a} in the table");
            assert!(table.contains(&b), "seed {seed}: {b} in the table");
        }
    }

    #[test]
    fn w4_f35_moon_lord_bag_replays_the_csharp_draw_order_both_portal_states() {
        for owned in [false, true] {
            for seed in [59i32, 398398] {
                let env = BagEnv { has_portal_gun: owned, ..Default::default() };
                let mut got_rng = UnifiedRandom::new(seed);
                let mut got = Vec::new();
                open_boss_bag(3332, &env, &mut got_rng, &mut got);
                let mut r = UnifiedRandom::new(seed);
                let mut want: Vec<BagGrant> = Vec::new();
                dev_armor_replay(&mut r, &mut want, false);
                if r.next_max(7) == 0 {
                    spawn_replay(&mut r, &mut want, 3373, 1);
                }
                if r.next_max(10) == 0 {
                    spawn_replay(&mut r, &mut want, 4469, 1);
                }
                if !owned {
                    spawn_replay(&mut r, &mut want, 3384, 1);
                }
                let sr_stack = r.next_range(90, 111);
                spawn_replay(&mut r, &mut want, 3460, sr_stack);
                spawn_replay(&mut r, &mut want, 1131, 1);
                spawn_replay(&mut r, &mut want, 3577, 1);
                spawn_replay(&mut r, &mut want, 4954, 1);
                let mut list: Vec<i32> =
                    vec![3063, 3389, 3065, 1553, 3930, 3541, 3570, 3571, 3569, 5480];
                for _ in 0..2 {
                    let index = r.next_max(list.len() as i32) as usize;
                    let item = list[index];
                    spawn_replay(&mut r, &mut want, item, 1);
                    list.remove(index);
                }
                money_replay_on(&mut r, 398, 1.0, &mut want);
                assert_eq!(got, want, "owned {owned} seed {seed}");
                assert_eq!(got_rng, r, "owned {owned} seed {seed} stream");
            }
        }
    }

    #[test]
    fn w4_f35_betsy_bag_zero_script_grants_the_whole_arm() {
        // The dev set leads, then the mask 1/7, the weapon pick 0 →
        // Betsy's Bow, the wings 1/4, the medals 30. Betsy's value is
        // 0f — the money tail still draws one ±20 % spread + the four
        // chance gates (plus each hitting gate's inner spread) and
        // mints NOTHING.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(3860, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its,
            [666, 667, 668, 665, 3287, 3863, 3859, 3883, 3817],
            "{its:?}"
        );
        assert_eq!(out[8].stack, 30, "Medals Next(30,51) minimum");
    }

    #[test]
    fn w4_f35_betsy_bag_weapon_picks() {
        // The Next(4) pick → 3859/3827/3870/3858. A seed sweep collects
        // every weapon the arm grants (the weapon sits right before the
        // wings 3883 / medals 3817; the forced-script positions would
        // depend on the prefixable grants' interleaved draws).
        let mut weapons = std::collections::BTreeSet::new();
        for seed in 0..400i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut out = Vec::new();
            open_boss_bag(3860, &BagEnv::default(), &mut rng, &mut out);
            let its = items(&out);
            let medals = its.iter().position(|&i| i == 3817).unwrap();
            // The weapon is the grant before the medals, skipping the
            // optional wings 3883.
            let w = if its[medals - 1] == 3883 { its[medals - 2] } else { its[medals - 1] };
            weapons.insert(w);
        }
        assert_eq!(weapons, [3859, 3827, 3870, 3858].into_iter().collect(), "the weapon table");
    }

    #[test]
    fn w4_f35_betsy_bag_replays_the_csharp_draw_order() {
        for seed in [61i32, 551551] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(3860, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            dev_armor_replay(&mut r, &mut want, false);
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 3863, 1);
            }
            match r.next_max(4) {
                0 => spawn_replay(&mut r, &mut want, 3859, 1),
                1 => spawn_replay(&mut r, &mut want, 3827, 1),
                2 => spawn_replay(&mut r, &mut want, 3870, 1),
                _ => spawn_replay(&mut r, &mut want, 3858, 1),
            }
            if r.next_max(4) == 0 {
                spawn_replay(&mut r, &mut want, 3883, 1);
            }
            let sr_stack = r.next_range(30, 51);
            spawn_replay(&mut r, &mut want, 3817, sr_stack);
            money_replay_on(&mut r, 551, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_empress_bag_zero_script_grants_the_whole_arm() {
        // The dev set leads, then the Flight Booster (always), the mask
        // 1/7, the wings 1/10, the guitar 1/20, the dye 1/4 ×3, the
        // cursor 1/20, the weapon pick 0 → Starlight — then coins.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(4782, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..12],
            [666, 667, 668, 665, 3287, 4989, 4784, 4823, 4715, 4778, 5075, 4923],
            "{its:?}"
        );
        assert_eq!(out[9].stack, 3, "the dye grants ×3");
        assert!(its[12..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_empress_bag_weapon_picks() {
        // The Next(4) pick → 4923/4952/4953/4914. A seed sweep collects
        // every weapon the arm grants (the weapon is the last grant
        // before the coins; the forced-script positions would depend on
        // the prefixable grants' interleaved draws).
        let mut weapons = std::collections::BTreeSet::new();
        for seed in 0..400i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut out = Vec::new();
            open_boss_bag(4782, &BagEnv::default(), &mut rng, &mut out);
            let its = items(&out);
            let coin = its.iter().position(|i| (71..=74).contains(i)).unwrap_or(its.len());
            weapons.insert(its[coin - 1]);
        }
        assert_eq!(weapons, [4923, 4952, 4953, 4914].into_iter().collect(), "the weapon table");
    }

    #[test]
    fn w4_f35_empress_bag_replays_the_csharp_draw_order() {
        for seed in [67i32, 636636] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(4782, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            dev_armor_replay(&mut r, &mut want, false);
            spawn_replay(&mut r, &mut want, 4989, 1);
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 4784, 1);
            }
            if r.next_max(10) == 0 {
                spawn_replay(&mut r, &mut want, 4823, 1);
            }
            if r.next_max(20) == 0 {
                spawn_replay(&mut r, &mut want, 4715, 1);
            }
            if r.next_max(4) == 0 {
                spawn_replay(&mut r, &mut want, 4778, 3);
            }
            if r.next_max(20) == 0 {
                spawn_replay(&mut r, &mut want, 5075, 1);
            }
            match r.next_max(4) {
                0 => spawn_replay(&mut r, &mut want, 4923, 1),
                1 => spawn_replay(&mut r, &mut want, 4952, 1),
                2 => spawn_replay(&mut r, &mut want, 4953, 1),
                _ => spawn_replay(&mut r, &mut want, 4914, 1),
            }
            money_replay_on(&mut r, 636, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_queen_slime_bag_zero_script_grants_the_whole_arm() {
        // NO dev-armor roll: the Volatile Gelatin leads, the Gel Balloon
        // 25, the mask 1/7, the saddle 1/2, the Smolstar 1/3, the hook
        // 1/2, then the pieces: num=4982, num2=4982, re-pick num=4983
        // (the forced 1) — then coins. The Gelatin (4987, an accessory)
        // and the Smolstar (4758, a summon weapon) are prefixable: their
        // natural-roll gate draws 0 here (no prefix, no extra draw), so
        // the script is ten draws — the last (1) breaks the piece loop.
        let mut rng = ScriptRng::new(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
        let mut out = Vec::new();
        open_boss_bag(4957, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..8],
            [4987, 4986, 4959, 4981, 4758, 4980, 4983, 4982],
            "the re-picked FIRST slot leads the pair: {its:?}"
        );
        assert_eq!(out[1].stack, 25, "Gel Balloon Next(25,76) minimum");
        assert!(its[8..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
        // FOUR Next(3) draws: the Smolstar gate + num + num2 + the num
        // re-pick (the King Slime bag has no Smolstar gate — three).
        let piece_draws: Vec<_> = rng.ranges.iter().filter(|r| **r == (0, 3)).collect();
        assert_eq!(piece_draws.len(), 4, "the Smolstar gate + 3 piece draws");
    }

    #[test]
    fn w4_f35_queen_slime_bag_re_pick_redraws_the_first_slot() {
        // The asymmetry vs the King Slime bag: num2 stays FIXED, num
        // re-rolls. Forced: num=4982, num2=4984 (pick 2), no re-pick;
        // the pair is (4982, 4984). The optionals all miss; the Gelatin's
        // prefix gate draws 0 (no prefix). Script: gelatin-gate 0,
        // balloon 0, mask 6 (miss), saddle 1 (miss), Smolstar 2 (miss),
        // hook 1 (miss), num 0, num2 2.
        let mut rng = ScriptRng::new(&[0, 0, 6, 1, 2, 1, 0, 2]);
        let mut out = Vec::new();
        open_boss_bag(4957, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(its[0], 4987);
        assert_eq!(its[1], 4986);
        assert_eq!(its[2], 4982, "num stays the first pick");
        assert_eq!(its[3], 4984, "num2 the second pick");
    }

    #[test]
    fn w4_f35_queen_slime_bag_replays_the_csharp_draw_order() {
        for seed in [71i32, 657657] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(4957, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            spawn_replay(&mut r, &mut want, 4987, 1);
            let sr_stack = r.next_range(25, 76);
            spawn_replay(&mut r, &mut want, 4986, sr_stack);
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 4959, 1);
            }
            if r.next_max(2) == 0 {
                spawn_replay(&mut r, &mut want, 4981, 1);
            }
            if r.next_max(3) == 0 {
                spawn_replay(&mut r, &mut want, 4758, 1);
            }
            if r.next_max(2) == 0 {
                spawn_replay(&mut r, &mut want, 4980, 1);
            }
            let mut num = r.next_range(4982, 4985);
            let num2 = r.next_range(4982, 4985);
            while num2 == num {
                num = r.next_range(4982, 4985);
            }
            spawn_replay(&mut r, &mut want, num, 1);
            spawn_replay(&mut r, &mut want, num2, 1);
            money_replay_on(&mut r, 657, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_deerclops_bag_zero_script_grants_the_whole_arm() {
        // NO dev-armor roll: the Bone Helm leads, the mask 1/7, the
        // Dizzy Hat 1/14, the three 1/3 optionals (Chester/Eyebrella/
        // Shader), the weapon pick 0 → Pew-matic Horn — then coins.
        let mut rng = ScriptRng::new(&[]);
        let mut out = Vec::new();
        open_boss_bag(5111, &BagEnv::default(), &mut rng, &mut out);
        let its = items(&out);
        assert_eq!(
            its[..7],
            [5100, 5109, 5385, 5098, 5101, 5113, 5117],
            "{its:?}"
        );
        assert!(its[7..].iter().all(|i| (71..=74).contains(i)), "coins: {its:?}");
    }

    #[test]
    fn w4_f35_deerclops_bag_weapon_picks() {
        // The Next(4) pick → 5117/5118/5119/5095. A seed sweep collects
        // every weapon the arm grants (the weapon is the last grant
        // before the coins; the forced-script positions would depend on
        // the prefixable Bone Helm 5100's interleaved draws).
        let mut weapons = std::collections::BTreeSet::new();
        for seed in 0..400i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut out = Vec::new();
            open_boss_bag(5111, &BagEnv::default(), &mut rng, &mut out);
            let its = items(&out);
            let coin = its.iter().position(|i| (71..=74).contains(i)).unwrap_or(its.len());
            weapons.insert(its[coin - 1]);
        }
        assert_eq!(weapons, [5117, 5118, 5119, 5095].into_iter().collect(), "the weapon table");
    }

    #[test]
    fn w4_f35_deerclops_bag_replays_the_csharp_draw_order() {
        for seed in [73i32, 668668] {
            let mut got_rng = UnifiedRandom::new(seed);
            let mut got = Vec::new();
            open_boss_bag(5111, &BagEnv::default(), &mut got_rng, &mut got);
            let mut r = UnifiedRandom::new(seed);
            let mut want: Vec<BagGrant> = Vec::new();
            spawn_replay(&mut r, &mut want, 5100, 1);
            if r.next_max(7) == 0 {
                spawn_replay(&mut r, &mut want, 5109, 1);
            }
            if r.next_max(14) == 0 {
                spawn_replay(&mut r, &mut want, 5385, 1);
            }
            if r.next_max(3) == 0 {
                spawn_replay(&mut r, &mut want, 5098, 1);
            }
            if r.next_max(3) == 0 {
                spawn_replay(&mut r, &mut want, 5101, 1);
            }
            if r.next_max(3) == 0 {
                spawn_replay(&mut r, &mut want, 5113, 1);
            }
            match r.next_max(4) {
                0 => spawn_replay(&mut r, &mut want, 5117, 1),
                1 => spawn_replay(&mut r, &mut want, 5118, 1),
                2 => spawn_replay(&mut r, &mut want, 5119, 1),
                _ => spawn_replay(&mut r, &mut want, 5095, 1),
            }
            money_replay_on(&mut r, 668, 1.0, &mut want);
            assert_eq!(got, want, "seed {seed}");
            assert_eq!(got_rng, r, "seed {seed} stream");
        }
    }

    #[test]
    fn w4_f35_the_money_tail_coin_ladder_matches_the_csharp() {
        // The C# ladder (`Player.cs:7859-7889`), pinned with LITERAL
        // coins - not with a second copy of the formula - so a wrong
        // threshold, base value or truncation fails here:
        //   value > 1,000,000 -> platinum 74, > 10,000 -> gold 73,
        //   > 100 -> silver 72, else copper 71.
        // A forced +0 % spread (the 40-span draw 20) with all four gates
        // missing isolates the coin split.
        let cases: &[(i32, f32, &[(u16, u32)])] = &[
            (50, 1.0, &[(72, 100)]),   // 10,000: NOT > 10,000 -> 100 silver
            (4, 1.0, &[(73, 3)]),      // 30,000 -> 3 gold
            (13, 1.0, &[(72, 8)]),     // the EoW head 800 -> 8 silver
            (266, 1.0, &[(73, 5)]),    // 50,000 -> 5 gold
            (262, 1.0, &[(73, 15)]),   // 150,000 -> 15 gold
            (398, 1.0, &[(73, 100)]),  // 1,000,000: NOT > 1,000,000 -> 100 gold
            (13, 0.0625, &[(71, 50)]), // 50 -> 50 copper (the < 100 tier)
            // The remaining C# NPC.cs value rows — every boss base pinned.
            (222, 1.0, &[(73, 5)]),    // NPC.cs:11909 50,000
            (35, 1.0, &[(73, 5)]),     // :9218 50,000
            (113, 1.0, &[(73, 8)]),    // :10399 80,000
            (134, 1.0, &[(73, 12)]),   // :10714 120,000
            (125, 1.0, &[(73, 12)]),   // :10576 120,000
            (127, 1.0, &[(73, 12)]),   // :10608 120,000
            (245, 1.0, &[(73, 15)]),   // :12214 buyPrice(0, 15)
            (370, 1.0, &[(73, 25)]),   // :13755 250,000
            (439, 1.0, &[(73, 10)]),   // :14266 100,000
            (636, 1.0, &[(73, 25)]),   // :17244 250,000
            (657, 1.0, &[(73, 6)]),    // :17366 60,000
            (668, 1.0, &[(73, 5)]),    // :17507 buyPrice(0, 5)
            (551, 1.0, &[]),           // the zero-value bosses mint nothing
            (576, 1.0, &[]),
            (564, 1.0, &[]),
        ];
        for &(boss, mult, coins) in cases {
            let mut rng = ScriptRng::new(&[20, 4, 9, 14, 19]);
            let mut out = Vec::new();
            bag_money(&mut rng, &mut out, boss, mult);
            let want: Vec<BagGrant> = coins
                .iter()
                .map(|&(item, stack)| BagGrant { item, stack, prefix: 0 })
                .collect();
            assert_eq!(out, want, "boss {boss} x{mult}");
        }
    }

    #[test]
    fn w4_f35_the_money_tail_bonus_gates_draw_the_csharp_inner_spreads() {
        // `Player.cs:7843-7858`: each of the four bonus gates draws
        // `Next(5)` / `Next(10)` / `Next(15)` / `Next(20)` and, on a hit,
        // the inner spread `Next(5,11)` / `Next(10,21)` / `Next(15,31)` /
        // `Next(20,41)`. LITERAL coins from the 10,000 base (boss 50): the
        // +0 % spread (draw 20) and a non-minimum inner draw 5 (+10 % /
        // +15 % / +20 % / +25 %), so a wrong inner bound or offset fails.
        let cases: &[(&[i32], &[(i32, i32)], &[(u16, u32)])] = &[
            (
                &[20, 0, 5, 1, 1, 1],
                &[(0, 41), (0, 5), (0, 6), (0, 10), (0, 15), (0, 20)],
                &[(73, 1), (72, 10)],
            ),
            (
                &[20, 1, 0, 5, 1, 1],
                &[(0, 41), (0, 5), (0, 10), (0, 11), (0, 15), (0, 20)],
                &[(73, 1), (72, 15)],
            ),
            (
                &[20, 1, 1, 0, 5, 1],
                &[(0, 41), (0, 5), (0, 10), (0, 15), (0, 16), (0, 20)],
                &[(73, 1), (72, 20)],
            ),
            (
                &[20, 1, 1, 1, 0, 5],
                &[(0, 41), (0, 5), (0, 10), (0, 15), (0, 20), (0, 21)],
                &[(73, 1), (72, 25)],
            ),
        ];
        for &(script, spans, coins) in cases {
            let mut rng = ScriptRng::new(script);
            let mut out = Vec::new();
            bag_money(&mut rng, &mut out, 50, 1.0);
            assert_eq!(rng.ranges.as_slice(), spans, "script {script:?}: the draw spans");
            let want: Vec<BagGrant> = coins
                .iter()
                .map(|&(item, stack)| BagGrant { item, stack, prefix: 0 })
                .collect();
            assert_eq!(out, want, "script {script:?}: the coins");
        }
    }

    #[test]
    fn w4_f35_the_money_tail_consumes_the_csharp_draws_for_every_boss() {
        // The tail alone (no bag arm): every boss bag maps to a money
        // boss and the tail consumes the C# draw order (one ±20 % spread
        // + the four chance gates + each hitting gate's inner spread).
        // The COIN VALUES are pinned literally by the ladder test above;
        // this one guards the per-boss stream consumption only.
        for bag in [3318u16, 3319, 3320, 3321, 3322, 3323, 3324, 3325, 3326, 3327,
                    3328, 3329, 3330, 3331, 3332, 3860, 3861, 3862, 4782, 4957, 5111] {
            let boss = bag_money_boss(bag).expect("every boss bag has a money boss");
            for seed in [3i32, 77] {
                let mut rng = UnifiedRandom::new(seed);
                let mut out = Vec::new();
                bag_money(&mut rng, &mut out, boss, 1.0);
                let (_, want_rng) = money_replay(seed, boss, 1.0);
                assert_eq!(rng, want_rng, "bag {bag} seed {seed} stream");
            }
        }
    }

    #[test]
    fn w4_f35_the_money_tail_expert_multiplier_truncates_like_scalestats() {
        // The e25 seam: `value = (int)(value * EnemyMoneyDropMultiplier)`
        // BEFORE the spread (`NPC.cs:18220`, `ScaleStats_ByDifficulty`
        // `NPC.cs:18215`). 800f × 2.5 = 2000 exactly -> 20 silver.
        let mut rng = ScriptRng::new(&[20, 4, 9, 14, 19]); // spread +0, all gates miss
        let mut out = Vec::new();
        bag_money(&mut rng, &mut out, 13, 2.5);
        // 2000 → 20 silver (the >100 tier), remainder 0.
        assert_eq!(out, vec![BagGrant { item: 72, stack: 20, prefix: 0 }]);
        // The Deerclops the comment used to only cite is really run: bag
        // 5111's boss 668 (`NPC.cs:17507` buyPrice(0, 5) = 50000) ×2.5 =
        // 125000 -> 12 gold + 50 silver.
        let mut rng = ScriptRng::new(&[20, 4, 9, 14, 19]);
        let mut out = Vec::new();
        bag_money(&mut rng, &mut out, 668, 2.5);
        assert_eq!(
            out,
            vec![
                BagGrant { item: 73, stack: 12, prefix: 0 },
                BagGrant { item: 72, stack: 50, prefix: 0 },
            ]
        );
        // The truncation is OBSERVABLE at a tier boundary: 10,000f ×
        // 1.00009 = 10,000.9 -> (int) 10,000 -> 100 silver, while the
        // un-truncated 10,000.9 would take the > 10,000 gold tier.
        let mut rng = ScriptRng::new(&[20, 4, 9, 14, 19]);
        let mut out = Vec::new();
        bag_money(&mut rng, &mut out, 50, 1.00009);
        assert_eq!(out, vec![BagGrant { item: 72, stack: 100, prefix: 0 }]);
        // The zero-value bosses (Betsy/Ogre/Dark Mage) draw one ±20 %
        // spread + the four chance gates (9 draws with the zero script)
        // and mint NOTHING (`while ((int)num10 > 0)` false).
        for boss in [551, 576, 564] {
            let mut rng = ScriptRng::new(&[]);
            let mut out = Vec::new();
            bag_money(&mut rng, &mut out, boss, 1.0);
            assert!(out.is_empty(), "boss {boss} mints nothing");
            // The zero script hits all four gates, so each draws its inner
            // spread too (`Player.cs:7842-7858`): 1 (the -20..20 spread) +
            // 4 gates + 4 inner spreads = 9.
            assert_eq!(rng.ranges.len(), 9, "the spread + 4 gates + 4 spreads drew");
        }
    }

    #[test]
    fn w4_f35_the_grantless_ooa_bags_run_only_the_money_tail() {
        // 3861/3862: no grant case in OpenBossBag — the money tail's
        // draws (one ±20 % spread + four chance gates, plus each hitting
        // gate's inner spread) are the WHOLE consumption (value 0).
        for bag in [3861u16, 3862] {
            let mut rng = UnifiedRandom::new(9);
            let mut out = Vec::new();
            open_boss_bag(bag, &BagEnv::default(), &mut rng, &mut out);
            assert!(out.is_empty());
            let (want, want_rng) = money_replay(9, bag_money_boss(bag).unwrap(), 1.0);
            assert!(want.is_empty());
            assert_eq!(rng, want_rng, "bag {bag}: only the tail drew");
        }
        // An unknown id draws nothing at all (the `num9 <= 0` return).
        let mut rng = UnifiedRandom::new(9);
        let mut out = Vec::new();
        open_boss_bag(1234, &BagEnv::default(), &mut rng, &mut out);
        assert!(out.is_empty());
        assert_eq!(rng, UnifiedRandom::new(9));
    }

    #[test]
    fn w4_f35_dev_armor_gate_miss_draws_once_and_grants_nothing() {
        // `:7894` — a non-zero gate draw consumes exactly one draw.
        let mut rng = ScriptRng::new(&[1]);
        let mut out = Vec::new();
        try_getting_dev_armor(&mut rng, &mut out, false);
        assert!(out.is_empty());
        assert_eq!(rng.ranges, vec![(0, 16)]);
        // The anniversary world halves the denominator to 8.
        let mut rng = ScriptRng::new(&[7]);
        let mut out = Vec::new();
        try_getting_dev_armor(&mut rng, &mut out, true);
        assert!(out.is_empty());
        assert_eq!(rng.ranges, vec![(0, 8)]);
    }

    #[test]
    fn w4_f35_dev_armor_set_zero_grants_the_five_pieces_in_order() {
        // Gate 0, set 0: the 666/667/668/665/3287 set (`:7898-7904`).
        let mut rng = ScriptRng::new(&[0, 0]);
        let mut out = Vec::new();
        try_getting_dev_armor(&mut rng, &mut out, false);
        assert_eq!(items(&out), [666, 667, 668, 665, 3287]);
        assert!(out.iter().all(|g| g.stack == 1));
    }

    #[test]
    fn w4_f35_dev_armor_sets_ten_and_eleven_carry_the_torch_tails() {
        // `:7964` / `:7971` — the 3024×4 / 3599×4 torch grants close sets
        // 10/11 (the only stack-4 grants in the whole switch).
        for (set, tail) in [(10i32, 3024u16), (11, 3599)] {
            let mut rng = ScriptRng::new(&[0, set]);
            let mut out = Vec::new();
            try_getting_dev_armor(&mut rng, &mut out, false);
            let last = out.last().unwrap();
            assert_eq!((last.item, last.stack), (tail, 4), "set {set}");
            assert_eq!(out.len(), 5, "4 pieces + the torch tail");
        }
        // Set 20 (the last case): the 6137-6141 set, no tail.
        let mut rng = ScriptRng::new(&[0, 20]);
        let mut out = Vec::new();
        try_getting_dev_armor(&mut rng, &mut out, false);
        assert_eq!(items(&out), [6137, 6138, 6139, 6140, 6141]);
    }

    #[test]
    fn w4_f35_dev_armor_all_21_sets_match_the_csharp_literals() {
        // `Player.cs:7898-8031` — every one of the 21 `Next(21)` cases
        // pinned piece-for-piece (ids + stacks) as a C# literal instead of
        // through the `dev_armor_replay` twin; sets 10/11 carry the
        // 3024/3599 ×4 torch tails (`:7964` / `:7971`).
        let sets: [&[(u16, u32)]; 21] = [
            &[(666, 1), (667, 1), (668, 1), (665, 1), (3287, 1)],
            &[(1554, 1), (1555, 1), (1556, 1), (1586, 1)],
            &[(1554, 1), (1587, 1), (1588, 1), (1586, 1)],
            &[(1557, 1), (1558, 1), (1559, 1), (1585, 1)],
            &[(1560, 1), (1561, 1), (1562, 1), (1584, 1)],
            &[(1563, 1), (1564, 1), (1565, 1), (3582, 1)],
            &[(1566, 1), (1567, 1), (1568, 1)],
            &[(1580, 1), (1581, 1), (1582, 1), (1583, 1)],
            &[(3226, 1), (3227, 1), (3228, 1), (3288, 1)],
            &[(3583, 1), (3581, 1), (3578, 1), (3579, 1), (3580, 1)],
            &[(3585, 1), (3586, 1), (3587, 1), (3588, 1), (3024, 4)],
            &[(3589, 1), (3590, 1), (3591, 1), (3592, 1), (3599, 4)],
            &[(3368, 1), (3921, 1), (3922, 1), (3923, 1), (3924, 1)],
            &[(3925, 1), (3926, 1), (3927, 1), (3928, 1), (3929, 1)],
            &[(4732, 1), (4733, 1), (4734, 1), (4730, 1)],
            &[(4747, 1), (4748, 1), (4749, 1), (4746, 1)],
            &[(4751, 1), (4752, 1), (4753, 1), (4750, 1)],
            &[(4755, 1), (4756, 1), (4757, 1), (4754, 1)],
            &[(5583, 1), (5584, 1), (5585, 1), (5586, 1), (5587, 1)],
            &[(5683, 1), (5684, 1), (5685, 1), (5686, 1)],
            &[(6137, 1), (6138, 1), (6139, 1), (6140, 1), (6141, 1)],
        ];
        for (set, want) in sets.into_iter().enumerate() {
            let mut rng = ScriptRng::new(&[0, set as i32]);
            let mut out = Vec::new();
            try_getting_dev_armor(&mut rng, &mut out, false);
            let got: Vec<(u16, u32)> = out.iter().map(|g| (g.item, g.stack)).collect();
            assert_eq!(got.as_slice(), want, "set {set}");
        }
    }
}
