//! Potion USE machinery (S1-P-i37) — the `Player.ItemCheck` potion arm
//! (`Player.cs:43166-43169` + `:43277-43293`), `ApplyPotionDelay`
//! (`Player.cs:52508-52543`), `ApplyLifeAndOrMana` (`Player.cs:52545-52612`),
//! the buff-potion grant (`Player.cs:43286-43293`), the generic consumable
//! tail (`Player.cs:43691-43737`), the quick-use family (`QuickHeal`
//! `Player.cs:5496-5591`, `QuickMana` `Player.cs:5593-5644`) and the
//! per-tick sickness clocks (`potionDelay`/`manaPotionDelay` decrements
//! `Player.cs:24896-24903`, the buff-21 mirror `:11794-11796`, the buff-94
//! Mana Sickness arm `:10393-10402`).
//!
//! Scope note (census): the buff EFFECTS themselves (Ironskin +8 defense,
//! Swiftness +0.25 move speed, …) already landed with S1-E-7 waves A-D
//! (`player.rs`'s buff scan + `buff_effects*.rs`); this module only ports
//! the USE side — the sickness gates, the durations/buff ids the item rows
//! carry, the heal/mana restore and the stack consume. `QuickBuff`
//! (`Player.cs:5763-6002`) lands with W4-a5: the food-priority ladder
//! (`quick_buff_pick_best_food_item`), the slot-order buff ladder, the
//! `ShouldUseItem`/`ShouldBotherUsingThisBuff` exclusions + the
//! `TryStartUse` gate (`quick_buff_should_use_item`), the buff-27 fairy trio
//! roll and the last-used `UseSound` play (`quick_buff`). The B-key is a
//! LEVEL trigger, not an edge (`TriggersSet.cs:801-804`: QuickBuff runs every
//! held tick; `world_sim/player.rs` calls `potions::quick_buff` while the
//! key is held).
//!
//! Coordination: `QuickHeal`'s H-key EDGE + the hotbar chooser also land on
//! the i54 branch (`hotbar.rs` + `world_sim/player.rs`); this module is the
//! canonical USE machinery (`Player.QuickHeal` proper) — the merge takes
//! i54's edge latch calling THIS `quick_heal`, not its inline drink copy.
//! The mana-flower auto-QuickMana inside `CheckMana` (`Player.cs:53249-
//! 53269`) is i19's seam: it calls this module's `quick_mana`. The magic-
//! damage sickness TAIL (`apply_magic_damage_sickness_tail` below) is
//! exported for i19's `Update` fold (`Player.cs:26082-26093`).
//!
//! Deliberate seams (ANALYSIS "Potion use (S1-P-i37)"):
//! - the mid-swing `ItemTimeIsZero` heal/buff window (`:43266-43293`) folds
//!   onto the press tick (the food arm's existing swing seam) — the RNG
//!   ORDER is preserved (delay roll before heal roll), only the tick shifts;
//! - the `AdjustRemainingPotionSickness` hook sits after the port's whole
//!   equip fold rather than strictly after `UpdateEquips` (`:25814`) — no
//!   other pass writes buff-21 timers, so the rescale is order-identical.
//!
//! C# source map (all line numbers into `decompiled/Terraria/`):
//! - `Item.potionDelay = 3600`, `restorationDelay = 2700`, `eggnogDelay =
//!   2400`, `mushroomDelay = 1800`: `Item.cs:86-92`.
//! - `Player.manaSickTime = 300`: `Player.cs:958`;
//!   `PhilosopherStoneDurationMultiplier = 0.75f`: `Player.cs:2390`.
//! - the delay-time fields' per-tick rebuild + pStone scaling:
//!   `Player.cs:25659-25667`; `AdjustRemainingPotionSickness`:
//!   `Player.cs:29178-29191` (called at `:25821-25824` on a pStone change).
//! - `DebugOptions.ManaPotionDelay` is a false static field initializer
//!   (`Testing/DebugOptions.cs:28`) — its arms stay
//!   constants-off, cited inline. `DebugOptions.ManaV2` is TRUE in the
//!   shipped build (`:26`) — but that lane (cast-at-0-mana,
//!   the ×2.5 slow, `CheckMana`'s flower arm `:53249-53269`) is the i19
//!   magic-mana worker's machinery; THIS module only ports the ManaV2-
//!   independent halves: the full-mana QuickMana gate reads `!ManaV2`
//!   (`:5595`) so it does NOT block, and the `:52606-52609` UndoSlowMagicUse
//!   arm is noted at its site.
//!
//! RNG order (the drink-path draws, both Strange Brew 3001):
//! 1. `ApplyPotionDelay`: `Main.rand.Next(2400, 4200 + 1)` (`:52514`) —
//!    drawn at the use START (`:43168`), BEFORE the heal;
//! 2. the `ItemCheck_StartActualUse` sound's pitch draw (`:52405-52422`);
//! 3. the mouth particles (`ItemCheck_EmitFoodParticles` /
//!    `EmitDrinkParticles`, called at `:43260-43261` BEFORE the mid-swing
//!    window): the food gate `Next(2)` + 5 argument draws (`:44149-44156`)
//!    and/or the drink's 5 (`:44168-44175`), then each
//!    `Dust.NewDustPerfect`'s six `NewDust` internals;
//! 4. `ApplyLifeAndOrMana`: `Main.rand.Next(healLife, 120 + 1)` (`:52553`)
//!    then `Main.rand.NextFloat()` (`:52556`, the i-frame roll 240/120/60
//!    at <=0.1 / <=0.3 / <=0.6).
//! The QuickBuff path adds ONE `Main.rand.Next(3)` per buff-27 (fairy)
//! candidate (`:5886`, unconditional — even on a refused pet), then the
//! tail use-sound's pitch draw. All ride the `UpdatePlayers` named stream
//! (`Player.ItemCheck` under the `Main.cs:18034` swap); the callers hand
//! it in.
//! Mouth particles: the C# calls both emitters on EVERY animation tick
//! (`itemAnimation >= 1`, `:43260-43261`); the port folds those ticks onto
//! the press tick and currently emits ONCE per use: the bodies (tables,
//! gate, mouth draws, type-284 dust) are verbatim, but the per-tick draw
//! COUNT still needs a per-tick hook from the swing tick (`world_sim/editing.rs`,
//! cross-file; tracked as PARTIAL in the F520 report, c1495/a05-380).

use glam::Vec2;
use tr_core::particles::Color;
use tr_core::UnifiedRandom;

use crate::app::App;
use crate::buffs::BuffSlots;
use crate::item::ItemSlot;
use crate::player::Player;
use crate::registry::{self, ItemDef};

/// `BuffID.PotionSickness` (`ID/BuffID.cs:195`).
pub const POTION_SICKNESS: i32 = 21;
/// `BuffID.ManaSickness` (`ID/BuffID.cs:341`).
pub const MANA_SICKNESS: i32 = 94;
/// `Player.manaSickTime = 300` (`Player.cs:958`) — the Mana Sickness
/// duration `ApplyLifeAndOrMana` grants (`:52597`) and the reduction's
/// denominator (`:10401`).
pub const MANA_SICK_TIME: i32 = 300;
/// `Item.potionDelay = 3600` (`Item.cs:86`) — 60 s.
pub const POTION_DELAY: i32 = 3600;
/// `Item.restorationDelay = 2700` (`Item.cs:88`) — 45 s.
pub const RESTORATION_DELAY: i32 = 2700;
/// `Item.eggnogDelay = 2400` (`Item.cs:90`) — 40 s.
pub const EGGNOG_DELAY: i32 = 2400;
/// `Item.mushroomDelay = 1800` (`Item.cs:92`) — 30 s.
pub const MUSHROOM_DELAY: i32 = 1800;
/// `Player.PhilosopherStoneDurationMultiplier = 0.75f` (`Player.cs:2390`).
pub const PHILOSOPHER_STONE_MULTIPLIER: f32 = 0.75;

/// The `Player.potionDelayTime`/`restorationDelayTime`/`mushroomDelayTime`
/// trio (`Player.cs:2870-2876`), rebuilt every tick from the `Item` statics
/// and scaled by 0.75 under the Philosopher's Stone family
/// (`Player.cs:25659-25667`). `eggnogDelayTime` is NOT scaled (`:25659-25661`
/// rebuilds only the three; the eggnog field keeps its `Item.eggnogDelay`
/// initializer, `:2874`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PotionDelayTimes {
    pub potion: i32,
    pub restoration: i32,
    pub mushroom: i32,
}

impl PotionDelayTimes {
    /// `Player.cs:25659-25667`: the bases, then the pStone `(int)(f32 *
    /// 0.75f)` truncation on the three scaled rows.
    pub fn rebuild(p_stone: bool) -> Self {
        let mut t = Self {
            potion: POTION_DELAY,
            restoration: RESTORATION_DELAY,
            mushroom: MUSHROOM_DELAY,
        };
        if p_stone {
            t.potion = (t.potion as f32 * PHILOSOPHER_STONE_MULTIPLIER) as i32;
            t.restoration = (t.restoration as f32 * PHILOSOPHER_STONE_MULTIPLIER) as i32;
            t.mushroom = (t.mushroom as f32 * PHILOSOPHER_STONE_MULTIPLIER) as i32;
        }
        t
    }
}

/// `Player.ApplyPotionDelay` (`Player.cs:52508-52543`): the Potion Sickness
/// duration by item type, then `AddBuff(21, potionDelay)`. The Strange Brew
/// 3001 draws `Next(2400, 4201)` FIRST (`:52514`) and scales the roll by
/// 0.75 under pStone (`:52515-52518`); the Restoration 227/126 pair rides
/// `restorationDelayTime` (`:52521-52525`); the Eggnog 1912 and the Mushroom
/// 5 ride their own times AND reset hunger (`:52526-52537`); everything
/// else rides `potionDelayTime` (`:52538-52542`).
///
/// W4-e10 — returns the hunger transition flag: true when the passed-through
/// `UpdateHungerBuffs` fired the 333-expiry arm (`Player.cs:12201-12215`).
/// The Eggnog/Mushroom `TryToResetHungerToNeutral` call is SILENT: it zeroes
/// the 332/333/334 timers first (`:12164`), so its follow-up ladder skips
/// every one of them (`:12178-12181`) — no 334 grant, no
/// `PlaySound(SoundID.Hungry)`. The chime belongs to the per-tick frame
/// ladder (`buff_effects_frame::update_hunger_buffs_frame`); these `false`
/// returns keep the source shape.
pub fn apply_potion_delay(
    p: &mut Player,
    def: &ItemDef,
    times: &PotionDelayTimes,
    rng: &mut UnifiedRandom,
    dont_starve: bool,
    remix: bool,
) -> bool {
    if def.id == 3001 {
        // `:52514`: `Next(2400, 4200 + 1)` — the upper bound is EXCLUSIVE in
        // the C# `Next(min, max)`, the +1 makes 4200 reachable.
        p.potion_delay = rng.next_range(2400, 4200 + 1);
        if p.p_stone {
            // `:52517`: `(int)((float)potionDelay * 0.75f)`.
            p.potion_delay = (p.potion_delay as f32 * PHILOSOPHER_STONE_MULTIPLIER) as i32;
        }
        p.buffs.add_buff(POTION_SICKNESS, p.potion_delay); // `:52519`
        false
    } else if def.id == 227 || def.id == 126 {
        p.potion_delay = times.restoration; // `:52523`
        p.buffs.add_buff(POTION_SICKNESS, p.potion_delay); // `:52524`
        false
    } else if def.id == 1912 {
        p.potion_delay = EGGNOG_DELAY; // `:52528` (`eggnogDelayTime`, unscaled)
        p.buffs.add_buff(POTION_SICKNESS, p.potion_delay); // `:52529`
        try_to_reset_hunger_to_neutral(p, dont_starve, remix) // `:52530`
    } else if def.id == 5 {
        p.potion_delay = times.mushroom; // `:52534`
        p.buffs.add_buff(POTION_SICKNESS, p.potion_delay); // `:52535`
        try_to_reset_hunger_to_neutral(p, dont_starve, remix) // `:52536`
    } else {
        p.potion_delay = times.potion; // `:52540`
        p.buffs.add_buff(POTION_SICKNESS, p.potion_delay); // `:52541`
        false
    }
}

/// `Player.ApplyLifeAndOrMana` (`Player.cs:52545-52612`): the heal/mana
/// restore with the max clamps, the Strange Brew's random heal + i-frame
/// roll, the HealLife combat text and the Mana Sickness grant. Returns the
/// two text amounts `(HealEffect, ManaEffect)` (`:52588-52591`,
/// `:52604-52611`) — the caller owns `Main.combatText` and spawns them
/// INLINE, in that order (the C# calls the two spawns from inside this
/// body; the port has no `&mut App` here, so it hands the amounts back
/// instead of queueing the mana one on the next-tick drain).
///
/// RNG order: the Strange Brew heal roll `Next(healLife, 121)` (`:52553`)
/// THEN the i-frame `NextFloat()` (`:52556`). Both only for type 3001.
pub fn apply_life_and_or_mana(
    p: &mut Player,
    def: &ItemDef,
    rng: &mut UnifiedRandom,
) -> (Option<i32>, Option<i32>) {
    let mut num = def.heal_life; // `:52547`
    let mut heal_mana = def.heal_mana; // `:52548`
    if def.id == 3001 {
        // `:52549-52574`: the Strange Brew heals a RANDOM amount in
        // [healLife, 120] and rolls bonus i-frames on the local player.
        num = rng.next_range(def.heal_life, 120 + 1); // `:52553`
        // `Main.myPlayer == whoAmI` is always true in the single-player port.
        let num2 = rng.next_float(); // `:52556`
        let mut num3 = 0;
        if num2 <= 0.1 {
            num3 = 240; // `:52558-52561`
        } else if num2 <= 0.3 {
            num3 = 120; // `:52562-52565`
        } else if num2 <= 0.6 {
            num3 = 60; // `:52566-52569`
        }
        if num3 > 0 {
            p.set_immune_time_for_all_types(num3); // `:52570-52573`
        }
    }
    // `:52576`: `healMana = (int)((float)healMana * 1f)` — the identity
    // multiply (a ManaV2 hook in the source), truncation included.
    heal_mana = (heal_mana as f32 * 1.0f32) as i32;
    p.hp += num; // `:52578` `statLife += num`
    p.mana += heal_mana; // `:52579` `statMana += healMana`
    if p.hp > p.stat_life_max2 {
        p.hp = p.stat_life_max2; // `:52580-52583` (the effective statLifeMax2)
    }
    if p.mana > p.mana_max {
        p.mana = p.mana_max; // `:52584-52587`
    }
    let heal_text = if num > 0 {
        Some(num) // `:52588-52591` `HealEffect(num)` (myPlayer always)
    } else {
        None
    };
    if heal_mana <= 0 {
        return (heal_text, None); // `:52592-52595`
    }
    p.mana_potion_delay = 0; // `:52596`
    p.buffs.add_buff(MANA_SICKNESS, MANA_SICK_TIME); // `:52597`
    // `:52598-52603`: `DebugOptions.ManaPotionDelay` is false (static field
    // `Testing/DebugOptions.cs:28`) — the 8*60 delay + re-grant stay
    // constants-off.
    // `:52604-52611`: `ManaEffect(healMana)` spawns the HealMana text INLINE
    // in the source. The caller returns the raw amount to spawn it on the
    // same tick/stream (no `pending_mana_effect` queue on the potion path).
    // The `DebugOptions.ManaV2 && slowMagicUse` -> `UndoSlowMagicUse` arm
    // (`:52606-52609`) is the CALLER's (`use_potion_item`/`quick_heal`/`quick_mana_on`),
    // which run it before this text draw, like the C# order.
    (heal_text, Some(heal_mana)) // `:52610`
}

/// `Player.TryToResetHungerToNeutral` (`Player.cs:12157-12172`): zero the
/// timers of the 332/333/334 hunger buffs, then `UpdateHungerBuffs`
/// (`:12174-12226`). The `Main.dontStarveWorld`/`Main.remixWorld` arms read
/// the world seed flags the caller hands in; the emote half is a UI seam.
/// NOTE: like the C#, the follow-up `UpdateHungerBuffs` skips every slot
/// whose timer was just zeroed (`:12178-12181`) — the call is a structural
/// no-op on the reset slots, kept for the source shape. The reset is
/// therefore SILENT: no 334 grant and no `SoundID.Hungry` play on this path
/// (`Player.cs:12157-12172` + `:12178-12181`); the chime is the per-tick
/// frame ladder's (`buff_effects_frame`). W4-e10 keeps the bool return (the
/// 333-expiry flag) for shape, always `false` here.
pub fn try_to_reset_hunger_to_neutral(p: &mut Player, dont_starve: bool, remix: bool) -> bool {
    let mut flag = false;
    for i in 0..crate::buffs::MAX_BUFFS {
        let bt = p.buffs.buff_type[i];
        if bt > 0 && p.buffs.buff_time[i] > 0 && matches!(bt, 332 | 333 | 334) {
            p.buffs.buff_time[i] = 0; // `:12164`
            flag = true; // `:12165`
        }
    }
    if flag {
        update_hunger_buffs(p, dont_starve, remix) // `:12168-12171`
    } else {
        false
    }
}

/// `Player.UpdateHungerBuffs` (`Player.cs:12174-12226`): an index walk over
/// the 44 slots, re-reading `buffType[i]`/`buffTime[i]` at visit time. The
/// 332 expiry's remix+dontStarve arm grants 28800 (`:12186-12189`),
/// every other world 18000 (`:12192`). W4-e10: returns true when the
/// 333-expiry arm fired (`:12201-12215`) — its `PlaySound(SoundID.Hungry)`
/// (`:12214`) is the app-level caller's (the emote `:12213` stays a UI seam).
fn update_hunger_buffs(p: &mut Player, dont_starve: bool, remix: bool) -> bool {
    update_hunger_buffs_slots(&mut p.buffs, dont_starve, remix)
}

/// The slot-level keep-one of `UpdateHungerBuffs` (S1-E-7 wave F): the
/// per-tick frame call site (`buff_effects_frame.rs`, `Player.cs:12121`)
/// runs the SAME ladder on `BuffSlots` — no second copy of the expiry
/// logic. This thin shape keeps the drink path's call site unchanged: the
/// drink path only needs the `hungry` bool and discards the emote/sound
/// requests.
pub fn update_hunger_buffs_slots(slots: &mut BuffSlots, dont_starve: bool, remix: bool) -> bool {
    let mut e = crate::buff_effects_frame::FrameEffects::default();
    update_hunger_buffs_slots_effects(slots, dont_starve, remix, &mut e)
}

/// [`update_hunger_buffs_slots`] with the frame's request sink: the emote /
/// `SoundID.Hungry` requests are emitted from INSIDE the mutating ladder at
/// the C# statement slots (`:12194` / `:12213-12214`, right after each
/// expiry's `AddBuff`), not from a pre-ladder snapshot. That matters when a
/// fed-state `AddBuff` deletes a later fed slot (`:5272-5281`): the C# only
/// emits for the slots the loop actually visits.
///
/// The loop is the C# INDEX walk (`:12176-12225`): the slot index is the
/// loop counter, and the `!dontStarveWorld` write (`:12198` / `:12218` /
/// `:12223`) lands on that ORIGINAL index — whatever the fed-state
/// `DelBuff` compaction (`:5272-5281`, `:5446-5465`) shifted into it (the
/// freshly added 333/334 when the bar was otherwise empty, or an unrelated
/// buff moved down). Re-finding the type after `AddBuff` instead zeroes the
/// wrong slot (audit 3 c1491).
pub fn update_hunger_buffs_slots_effects(
    slots: &mut BuffSlots,
    dont_starve: bool,
    remix: bool,
    e: &mut crate::buff_effects_frame::FrameEffects,
) -> bool {
    let mut hungry = false;
    for i in 0..crate::buffs::MAX_BUFFS {
        if slots.buff_type[i] <= 0 || slots.buff_time[i] <= 0 {
            continue; // `:12178-12181`
        }
        match slots.buff_type[i] {
            332 => {
                if slots.buff_time[i] <= 2 {
                    // `:12182-12195`: remix AND dontStarve → 28800, else 18000.
                    let t = if remix && dont_starve { 28800 } else { 18000 };
                    slots.add_buff(333, t);
                    e.emotes.push(147); // `:12194` (myPlayer gate always true)
                }
                if !dont_starve {
                    slots.buff_time[i] = 0; // `:12196-12199` (the ORIGINAL index)
                }
            }
            333 => {
                if slots.buff_time[i] <= 2 {
                    slots.add_buff(334, 5); // `:12207`/`:12211` (both arms 5)
                    // `:12213`: `EmoteBubble.MakeLocalPlayerEmote(148)`.
                    // `:12214`: `SoundEngine.PlaySound(SoundID.Hungry)` —
                    // UNPOSITIONED, the case-42 trackable (one variation,
                    // no gameplay draw; the façade NextFloat audio-only).
                    e.emotes.push(148);
                    e.hungry_sounds += 1;
                    hungry = true;
                }
                if !dont_starve {
                    slots.buff_time[i] = 0; // `:12216-12219` (the ORIGINAL index)
                }
            }
            334 => {
                if !dont_starve {
                    slots.buff_time[i] = 0; // `:12221-12223`
                }
            }
            _ => {}
        }
    }
    hungry
}

/// The buff-94 Mana Sickness effect arm (`Player.cs:10393-10402`):
/// `manaSick = true` and `manaSickReduction = 0.25f * buffTime /
/// manaSickTime`. The `DebugOptions.ManaPotionDelay` mirror (`:10395-10398`)
/// is constants-off (false retail static). Called from the per-tick buff
/// scan for every live 94 slot; the LAST live slot wins, like the C# chain.
/// W4-f49 stacking census: the grant stacks ADDITIVELY on the drink —
/// `AddBuff_TryUpdatingExistingBuffTime` (`:5405-5418`) reads
/// `BuffID.Sets.AddBuffTimeAdditivelyToCap[94] = 600` (`BuffID.cs:34`):
/// `buffTime += 300` capped at 600, so a second drink inside the window
/// lifts the timer (and, on the next scan, the reduction) instead of
/// refreshing it. The reduction can therefore EXCEED 0.25 — up to 0.5 at
/// the 600 cap; it is one ASSIGN per scan tick (`:10401`), not a multiply,
/// so the damage cut never compounds across ticks. The 94 id is absent
/// from `BuffTimeIsExtendedWithGameDifficulty` (`BuffID.cs:28`) — expert
/// worlds do NOT extend it. 94 is NOT `Main.persistentBuff` — the death
/// sweep (`:17097-17104`) drops it.
pub fn apply_mana_sickness_arm(p: &mut Player, buff_time: i32) {
    p.mana_sick = true; // `:10400`
    p.mana_sick_reduction = 0.25f32 * (buff_time as f32 / MANA_SICK_TIME as f32); // `:10399-10401`
}

/// The `Player.Update` magic-damage tail (`Player.cs:26082-26093`):
/// `if (manaSick) magicDamage *= 1f - manaSickReduction;` then
/// `magicDamage *= manaHeat` (the `0f == 0f` branch always taken). The
/// manaHeat multiplier stays 1f in the use path — `ApplyManaPotionManaHeat`
/// (`Player.cs:52628-52664`) has NO caller in the retail source (verified:
/// the only references are its own definition and `TryApplyManaHeat`, which
/// is reached only by the mana-star pickups `:35406`/`:35424`, an unported
/// lane), so drinking a mana potion grants NO ManaHeat buff.
pub fn apply_magic_damage_sickness_tail(p: &mut Player) {
    if p.mana_sick {
        p.magic_damage *= 1.0f32 - p.mana_sick_reduction; // `:26082-26085`
    }
    p.magic_damage *= p.mana_heat; // `:26086-26089`
}

/// `Player.AdjustRemainingPotionSickness` (`Player.cs:29178-29191`): on a
/// pStone change (`:25821-25824`), rescale the live buff-21 timer —
/// `pStone ? time * 0.75 : time / 0.75`, truncated. The myPlayer gate is
/// always true in the single-player port.
pub fn adjust_remaining_potion_sickness(p: &mut Player) {
    if let Some(i) = p.buffs.find_buff_index(POTION_SICKNESS) {
        let t = p.buffs.buff_time[i] as f32;
        let scaled = if p.p_stone {
            t * PHILOSOPHER_STONE_MULTIPLIER
        } else {
            t / PHILOSOPHER_STONE_MULTIPLIER
        };
        p.buffs.buff_time[i] = scaled as i32; // `:29188`
    }
}

/// `Player.ItemCheck_CheckCanUse_Inner`'s potion gate (`Player.cs:52878-
/// 52881`): `if (sItem.potion && this.potionDelay > 0) flag = false;`.
pub fn potion_use_blocked(p: &Player, def: &ItemDef) -> bool {
    def.potion && p.potion_delay > 0
}

/// W4-f49 — `Player.CheckMana` WITH the mana-flower auto-drink lane
/// (`Player.cs:53237-53278`), the App-level twin of [`crate::regen::check_mana`]
/// for callers that can reach the inventory: the entry clear (`:53239`), the
/// enough-mana pay (`:53240-53247`), then the flower arm (`:53249-53269`) —
/// `QuickMana()` (`:53253`, the C#'s vestigial `if (true)` wrapper included)
/// and the post-drink RE-CHECK/pay (`:53255-53262`); a failed/absent drink
/// falls to the SAME ManaV2 empty arm as the plain lane (`:53263-53268` /
/// `:53271-53276`: drain to 0, `DoRunOutOfManaEffect`, true). The entry
/// clear runs BEFORE the drink, so the drink's `UndoSlowMagicUse` gate
/// (`:52606`) sees `slowMagicUse == false` — the mid-swing timer shrink
/// never fires on the flower path (the C# order, witnessed).
/// (`Player.cs:53237-53278`, two args like the source; the flower lane is
/// unconditional — `if (true) { QuickMana(); }` `:53251-53254`, no
/// `blockQuickMana` gate exists in C#).
pub fn check_mana_with_flower(app: &mut App, amount: i32, pay: bool) -> bool {
    check_mana_with_flower_on(app, amount, pay, crate::app::RngKey::UpdatePlayers)
}

/// W4-f49 — [`check_mana_with_flower`] with an explicit named-stream key for
/// the flower drink's draws (the Last Prism interval pay runs under
/// `UpdateProjectiles`, `Main.cs:18055`; the weapon use path under
/// `UpdatePlayers`, `:18034`).
pub fn check_mana_with_flower_on(
    app: &mut App,
    amount: i32,
    pay: bool,
    key: crate::app::RngKey,
) -> bool {
    let (num, flower) = {
        let Some(p) = app.player.as_mut() else {
            return false;
        };
        p.slow_magic_use = false; // `:53239`
        let num = (amount as f32 * p.mana_cost) as i32; // `:53240`
        if p.mana >= num {
            if pay {
                p.mana -= num; // `:53245`
            }
            return true; // `:53247`
        }
        (num, p.mana_flower)
    };
    if flower {
        quick_mana_on(app, key); // `:53251-53254` — the drink's own gates decide
        let Some(p) = app.player.as_mut() else {
            return false;
        };
        if p.mana >= num {
            if pay {
                p.mana -= num; // `:53257-53260`
            }
            return true; // `:53261`
        }
        // `:53263-53268` — the flower lane's ManaV2 twin of the empty arm.
        p.mana = 0;
        p.slow_magic_use = true; // `DoRunOutOfManaEffect` `:53280-53283`
        return true;
    }
    // No flower: the plain lane's V2 empty arm (`:53271-53276`).
    let Some(p) = app.player.as_mut() else {
        return false;
    };
    p.mana = 0;
    p.slow_magic_use = true;
    true
}

/// W4-f49 MANA FINAL — the CheckMana constants-copy convention for the
/// AI-lane ports (research/85 FINAL-STATUS): the d-lanes' projectile AI
/// bodies call `crate::regen::check_mana` (the pure pool-side pay) and,
/// where the flower lane is owed, record the shared
/// `wants_prism_flower_drink` intent — the pass-tail drain re-runs the
/// FULL CheckMana through [`check_mana_with_flower_on`] on the
/// `UpdateProjectiles` stream. The five R1-census sites:
/// - `Projectile.cs:67235` (AI_075 type 439, Laser Machinegun) — the AI
///   body is STILL unported (the i22 OUT list; no d-lane covers the 75
///   holder's 439 arm). The site rides that lane; the constants below
///   are its pay's shape when it lands.
/// - `Projectile.cs:37558` (AI_208, Glacier Fang 1115) — d21 LANDED the
///   body (`projectile_ai_201_210.rs::ai_glacier_fang_shot`, tip
///   9fa9e9ba0): the every-20-tick `ai[0] <= 60` charge pay rides
///   `check_mana` on the held row's mana (6153: 10).
/// - `Projectile.cs:43397` (AI_185, Life Drain / Soul Drain 476) — d19
///   LANDED the body (`projectile_ai_sword_styles.rs::ai_life_drain`,
///   tip 1054c396a): the first-tick overlap pay rides `check_mana` on
///   the held row's mana (3006: 10), then latches `localAI[0] = 1`.
/// - `Projectile.cs:45356` (AI_100, Medusa Head 535) — d10 LANDED the
///   body (`projectile_ai_91_100.rs::ai_medusa_head`, tip 1f0b60e96):
///   the fire-cadence pay rides `check_mana` on the held row's mana
///   (3269: 15); the `!flag ||` short-circuit never skips it.
/// - `Player.cs:57624` (CommandForbiddenStorm) — the storm command's
///   lane (deferred, ANALYSIS): the flat 20-mana pay + the
///   ApplyManaRegenerationDelay follow-up. The constants-copy below
///   pins the pay's shape for that lane.
/// The held-row mana values are the generated itemdata rows (the
/// constants-copy: the AI lanes read `registry::item(...).mana`, never
/// a hand-typed number — these constants are the WITNESS pins only).
pub const LASER_MACHINEGUN_MANA: i32 = 6; // itemdata 2795 (Item.cs row)
pub const GLACIER_FANG_MANA: i32 = 10; // itemdata 6153
pub const SOUL_DRAIN_MANA: i32 = 10; // itemdata 3006
pub const MEDUSA_HEAD_MANA: i32 = 15; // itemdata 3269
/// `Player.CommandForbiddenStorm`'s flat pay (`Player.cs:57624`:
/// `this.CheckMana(20, pay: true)`) — NOT a held-row read.
pub const FORBIDDEN_STORM_MANA: i32 = 20;

/// Whether the held kind rides the potion/buff drink arm: a `potion`-flagged
/// item, one carrying healLife/healMana, or a buff consumable in the
/// EatFood/DrinkLiquid styles (2/9). The summon staffs carry buffType too
/// but use style 1 (the pet staffs are style 1/4, none is a 2/9 drink
/// style) and are not `consumable` — the shoot path owns them (`Player.cs:43980-43982`'s
/// gate; `Item.cs:13616-13632` = `useStyle = 1;` on the Slime Staff).
/// The WellFed food kinds (26/206/207) are the FOOD arm's (editing.rs's
/// `can_eat` branch runs first and owns the 14400 fallback) — excluded here
/// so a well-fed player's food never re-consumes through the drink seam.
fn drinkable(def: &ItemDef) -> bool {
    def.consumable
        && !matches!(def.buff_type, 26 | 206 | 207)
        && (def.id == 678 // the Red Potion's dedicated `ItemCheck` arm (`:43294-43384`)
            || def.potion
            || def.heal_life > 0
            || def.heal_mana > 0
            || (def.buff_type > 0 && matches!(def.use_style, 2 | 9)))
}

/// One potion/buff-item USE through the port's swing seam — the C#
/// `ItemCheck` order: the can-use gate (`:52878`), `ApplyPotionDelay` at the
/// use start (`:43166-43169`), the `ItemCheck_StartActualUse` sound
/// (`:52405-52422`), then at `ItemTimeIsZero` the `ApplyLifeAndOrMana` heal
/// (`:43277-43285`), the `buffType > 0` grant (`:43286-43293`, the 90/27
/// exclusions) and the generic consumable tail (`:43691-43737`). The port
/// folds the mid-swing `ItemTimeIsZero` window onto the press tick (the
/// swing/`attack_cd` seam the food arm already uses), so the heal + buff +
/// consume land together; the RNG order is the source's (delay roll →
/// use-sound pitch roll → heal roll → HealEffect jitter). Returns true when
/// the use fired.
pub fn use_potion_item(app: &mut App, held: ItemSlot) -> bool {
    let Some(def) = registry::get(held.kind) else {
        return false;
    };
    if !drinkable(def) {
        return false;
    }
    let dont_starve = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::DONT_STARVE);
    let remix = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::REMIX);
    let good_world = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    // The gates (immutable reads).
    {
        let Some(p) = app.player.as_ref() else {
            return false;
        };
        // `:52878-52881`: the Potion Sickness clock blocks every `potion`-
        // flagged item (buff potions are NOT potion-flagged in the source —
        // `Item.cs:4281-4292`'s Ironskin row — so they drink through sickness).
        if potion_use_blocked(p, def) {
            return false;
        }
        // `:52806-52809`: the noItems gate (`ItemCheck_CheckCanUse_Inner`
        // via `ItemCheck_TryStartUse`, `Player.cs:52801-52809`; the cursed
        // buff 23 arms `noItems`/`cursed`, `:11806-11810`, and a
        // dismounts-on-item-use mount that can dismount and is not cursed
        // widens the bypass).
        if !p.can_use_item_past_no_items(&app.world, false) {
            return false;
        }
    }
    // Phase 1 — the use START: `ApplyPotionDelay` (`:43166-43169`, the
    // Strange Brew delay roll FIRST) then `ItemCheck_StartActualUse`'s sound
    // (`:52405-52422`). The animation/timers arm here too — the heal phase
    // below reads nothing from them, so the order is the C#'s.
    let hungry = {
        let Some(p) = app.player.as_mut() else {
            return false;
        };
        let times = PotionDelayTimes::rebuild(p.p_stone);
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        if def.potion {
            apply_potion_delay(p, def, &times, rng, dont_starve, remix)
        } else {
            false
        }
    };
    // W4-e10 — the Eggnog reset's 333-expiry gate. It is always false here:
    // `TryToResetHungerToNeutral` zeroes the 333 timer (`Player.cs:12164`)
    // before its `UpdateHungerBuffs` call, whose `buffTime <= 0` skip
    // (`:12178-12181`) leaves the ladder nothing to expire — no 334, no
    // `PlaySound(SoundID.Hungry)` (`:12214`) on the drink path. The play
    // below stays for the source shape (the per-tick `buff_effects_frame`
    // ladder owns the actual chime).
    if hungry {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        app.audio.play_voice_style("Hungry", -1.0, -1.0, 0.0, rng);
    }
    // The swing seam (`ApplyItemAnimation`, `Player.cs:4451-4486` + the
    // sound). The reuse lock (`SetItemAnimation`'s tail, `:4485`) rides the
    // use start like the weapon arm's.
    app.swing_max = crate::item::use_animation_secs_of(held.kind, held.prefix);
    // `Player.cs:43194` (`ApplyItemAnimation`) arms `itemAnimation =
    // itemAnimationMax`, then the same ItemCheck's `itemAnimation--`
    // (`:43224`) leaves `max - 1` on the press tick (the head decay already
    // ran this tick on the prior zero state — see `start_use_timers`).
    app.swing = (app.swing_max - 1.0 / 60.0).max(0.0);
    crate::world_sim::editing::start_swing_extras(app, held.kind);
    // `Player.cs:52402` (`ItemCheck_StartActualUse`): `attackCD = 0;` — the
    // drink never arms the melee cooldown (`ApplyAttackCooldown` is called
    // only from the melee-hit paths, `:44581`/`:44699`/`:44871`).
    app.attack_cd = 0.0;
    app.reuse_delay = crate::prefix::prefixed_stats(held.kind, held.prefix)
        .map_or(0.0, |s| s.reuse_delay as f32 / 60.0);
    app.mine_target = None;
    app.mine_timer = 0.0;
    // `:43260-43261`: the mouth-particle pair runs from `ItemCheck`'s
    // animation block, AFTER the arming/`itemAnimation--` and BEFORE the
    // mid-swing heal window (`:43279`) — this is the press tick's emission;
    // the remaining animation ticks emit from `update_editing`'s swing decay
    // (same post-decrement `itemAnimation >= 1` gate).
    emit_food_particles(app, def);
    emit_drink_particles(app, def);
    // Phase 2 — the mid-swing window folded onto this tick: the heal/mana
    // restore (`:43277-43285`), the buff grant (`:43286-43293`) and the
    // Bottled Water drowning check (`:43281-43284`).
    let (heal_text, mana_text, drowning) = {
        let Some(p) = app.player.as_mut() else {
            return false;
        };
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let (heal_text, mana_text) = if def.heal_life > 0 || def.heal_mana > 0 {
            apply_life_and_or_mana(p, def, rng)
        } else {
            (None, None)
        };
        let drowning = def.id == 126 && p.breath == 0;
        // The buffTime 0 fallback is NOT applied here — the C# passes
        // item.buffTime verbatim on the ItemCheck path (the 3600 fallback is
        // QuickHeal/QuickBuff-only, `:5521-5529`/`:5782-5787`).
        if def.buff_type > 0 && def.buff_type != 90 && def.buff_type != 27 {
            p.buffs.add_buff(def.buff_type, def.buff_time);
        }
        // `Player.cs:43294-43384`: the Red Potion's dedicated arm. On a Good
        // World it rolls three 108000 buffs from `Main.rand.Next(18)`; on a
        // normal world it grants the eleven 216000 debuffs in listed order.
        if def.id == 678 {
            if good_world {
                for _ in 0..3 {
                    let kind = match rng.next_max(18) {
                        0 => 16,
                        1 => 111,
                        2 => 114,
                        3 => 8,
                        4 => 105,
                        5 => 17,
                        6 => 116,
                        7 => 5,
                        8 => 113,
                        9 => 7,
                        10 => 6,
                        11 => 104,
                        12 => 115,
                        13 => 2,
                        14 => 9,
                        15 => 3,
                        16 => 117,
                        _ => 1,
                    };
                    p.buffs.add_buff(kind, 108000);
                }
            } else {
                for kind in [20, 22, 23, 24, 30, 31, 32, 33, 35, 36, 68] {
                    p.buffs.add_buff(kind, 216000);
                }
            }
        }
        (heal_text, mana_text, drowning)
    };
    // The HealLife text (`HealEffect`, `Player.cs:52588-52591`) and then,
    // after the `UndoSlowMagicUse` arm below, the HealMana text
    // (`ManaEffect`, `:52610`) — both INLINE on the drink tick in source
    // order (the mana text no longer rides the next-tick
    // `pending_mana_effect` drain).
    if let Some(amount) = heal_text {
        spawn_heal_text(app, amount);
    }
    // `:52606-52609`: the ManaV2 `UndoSlowMagicUse` arm (the i19 fold —
    // the i37 coordination note deferred it to the mana worker; it lives
    // inside `ApplyLifeAndOrMana`, so the QuickMana path `:5613` rides it
    // too). The restore above just ran; a mid-swing drink stretches the
    // timers back by `GetSlowMagicUseRate()` = 1/2.5 (`:47521-47543`, int
    // truncation, floor 2 ticks), then clears the flag. The gate is
    // `itemAnimation != 0 && itemTime != 0` — the swing seam above armed
    // the animation, so the press-tick drink's itemTime (0) keeps the arm
    // a no-op there, exactly like the C#'s use-start order.
    undo_slow_magic_use_for_mana(app, def.heal_mana);
    if let Some(amount) = mana_text {
        spawn_mana_text_on(app, amount, crate::app::RngKey::UpdatePlayers);
    }
    // `:43280` / `:43292` / `:43298` / `:43368`: `ApplyItemTime(item)` ->
    // `SetItemTime(sItem.useTime)` (`:4394-4407`), i.e. `itemTime =
    // itemTimeMax = useTime` (17 ticks for the potion rows), applied AFTER
    // the heal arm's `UndoSlowMagicUse` (`:43279`) so the press-tick drink
    // keeps that arm a no-op (`itemTime` was 0 there). `ItemTimeIsZero`
    // stays closed for the action cadence.
    if def.heal_life > 0 || def.heal_mana > 0 || def.buff_type > 0 || def.id == 678 {
        let t = crate::life_fruit::use_time_secs(held);
        app.item_time = t;
        app.item_time_max = t;
    }
    // `:43691-43737`: the generic consumable tail — one per use; the
    // ForceConsumption set (`ItemID.cs:159-173`) does not touch the drink
    // kinds, `CanConsumeConsumableItem` is `return true` (`:5491-5494`).
    // `:43728-43735`: only the stack decrements here; the 0-stack slot keeps
    // its type (`item.IsAir` is `stack <= 0`, `Item.cs:379-389`) through the
    // swing, and `itemTime = itemAnimation` (the remaining swing) locks the
    // cadence. The head `TurnToAir` (`:43234-43238`) clears it once
    // `itemAnimation == 0` (`potion_item_check_tick`).
    let slot = &mut app.inventory[app.selected];
    if slot.count > 0 {
        slot.count -= 1; // `:43728-43731`
    }
    let now_empty = slot.count == 0;
    if now_empty {
        app.item_time = app.swing; // `:43732-43735` `itemTime = itemAnimation`
    }
    if drowning {
        // HandleSpecialEvent(25) → DRINK_BOTTLED_WATER_WHILE_DROWNING "Use"
        // (`AchievementsHelper.cs:370-372`). W4-c36: the C# names ONE row's
        // condition (`GetCondition(row, "Use").Complete()`), never a
        // flag-wide broadcast — the old `notify_custom("Use")` also closed
        // STAR_POWER/GET_A_LIFE/TOPPED_OFF/… on a drowned sip.
        let _ = app
            .achievements
            .complete_condition("DRINK_BOTTLED_WATER_WHILE_DROWNING", "Use");
    }
    true
}

/// `Player.QuickHeal_GetItemToUse_TryChoosingItem` (`Player.cs:5563-5591`):
/// the best-fit healing potion for the missing life. The Restoration 227
/// gets a +30 forgiveness when it would overheal (`:5570-5577`); the
/// selection prefers the smallest non-negative overshoot, falling back to
/// the largest under-heal while nothing covers the gap (`:5578-5590`).
fn quick_heal_try_choosing(
    life_difference: i32,
    best: &mut Option<(ItemSlot, i32)>,
    next: ItemSlot,
) {
    let Some(def) = registry::get(next.kind) else {
        return;
    };
    // `:5565`: stack > 0, type > 0, potion, healLife > 0.
    if next.count == 0 || next.kind == 0 || !def.potion || def.heal_life <= 0 {
        return;
    }
    let mut num = def.heal_life - life_difference; // `:5569`
    if next.kind == 227 && num < 0 {
        num += 30; // `:5572`
        if num > 0 {
            num = 0; // `:5573-5576`
        }
    }
    match best {
        None => {
            // `bestDifference` starts at `-statLifeMax2` (`:5548`); the C#
            // `bestDifference < 0` branch takes any `num > bestDifference`.
            // The port models the initial sentinel as None and accepts the
            // first candidate outright (every real num > -statLifeMax2).
            *best = Some((next, num));
        }
        Some((_, best_diff)) => {
            if *best_diff < 0 {
                if num > *best_diff {
                    *best = Some((next, num)); // `:5580-5584`
                }
            } else if num < *best_diff && num >= 0 {
                *best = Some((next, num)); // `:5586-5590`
            }
        }
    }
}

/// A quick-use slot location: the inventory grid, the coin/ammo rows or the
/// void bag (bank4). The C# `inventory[0..58]` spans all three port arrays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickSlot {
    Inventory(usize),
    Coin(usize),
    Ammo(usize),
    VoidBag(usize),
}

impl QuickSlot {
    /// A01-0064 (`Player.cs:5553-5558`): the slot lookup is total — a missing
    /// player (void bag) or an out-of-range index yields `None` instead of
    /// panicking; callers bail out on `None`.
    fn slot(self, app: &App) -> Option<ItemSlot> {
        match self {
            QuickSlot::Inventory(i) => app.inventory.get(i).copied(),
            QuickSlot::Coin(i) => app.equip.coins.get(i).copied(),
            QuickSlot::Ammo(i) => app.equip.ammo.get(i).copied(),
            QuickSlot::VoidBag(i) => app.player.as_ref()?.banks[3].get(i).copied(),
        }
    }
    fn consume(self, app: &mut App) {
        let dec = |slot: &mut ItemSlot| {
            if slot.count > 0 {
                slot.count -= 1;
            }
            if slot.count == 0 {
                *slot = crate::item::EMPTY_SLOT; // `TurnToAir`
            }
        };
        match self {
            QuickSlot::Inventory(i) => {
                if let Some(s) = app.inventory.get_mut(i) {
                    dec(s);
                }
            }
            QuickSlot::Coin(i) => {
                if let Some(s) = app.equip.coins.get_mut(i) {
                    dec(s);
                }
            }
            QuickSlot::Ammo(i) => {
                if let Some(s) = app.equip.ammo.get_mut(i) {
                    dec(s);
                }
            }
            QuickSlot::VoidBag(i) => {
                if let Some(s) = app.player.as_mut().and_then(|p| p.banks[3].get_mut(i)) {
                    dec(s);
                }
            }
        }
    }
}

/// `Player.QuickHeal_GetItemToUse` (`Player.cs:5544-5561`): scan the 58
/// inventory slots (the port's 50 grid + 4 coin + 4 ammo rows), then the
/// void bag's 40 when enabled. Returns the chosen slot's location.
pub fn quick_heal_get_item_to_use(app: &App) -> Option<QuickSlot> {
    let p = app.player.as_ref()?;
    let life_difference = p.stat_life_max2 - p.hp; // `:5546` (statLifeMax2)
    let mut best: Option<(ItemSlot, i32)> = None;
    let mut best_loc: Option<QuickSlot> = None;
    let mut consider = |slot: ItemSlot, loc: QuickSlot| {
        let before = best;
        quick_heal_try_choosing(life_difference, &mut best, slot);
        if best != before {
            best_loc = Some(loc);
        }
    };
    for (i, slot) in app.inventory.iter().enumerate() {
        consider(*slot, QuickSlot::Inventory(i));
    }
    for (i, slot) in app.equip.coins.iter().enumerate() {
        consider(*slot, QuickSlot::Coin(i));
    }
    for (i, slot) in app.equip.ammo.iter().enumerate() {
        consider(*slot, QuickSlot::Ammo(i));
    }
    if p.void_vault_enabled {
        for (i, slot) in p.banks[3].iter().enumerate() {
            consider(*slot, QuickSlot::VoidBag(i));
        }
    }
    best_loc
}

/// `Player.QuickMana_GetItemToUse` (`Player.cs:5624-5644`): the FIRST
/// healMana > 0 item in slot order (no best-fit), skipping `potion`-flagged
/// items while the Potion Sickness clock runs (`:5628`/`:5637`).
pub fn quick_mana_get_item_to_use(app: &App) -> Option<QuickSlot> {
    let p = app.player.as_ref()?;
    let sick = p.potion_delay > 0;
    let ok = |slot: &ItemSlot| -> bool {
        let Some(def) = registry::get(slot.kind) else {
            return false;
        };
        slot.count > 0 && slot.kind > 0 && def.heal_mana > 0 && (!sick || !def.potion)
    };
    for (i, slot) in app.inventory.iter().enumerate() {
        if ok(slot) {
            return Some(QuickSlot::Inventory(i));
        }
    }
    for (i, slot) in app.equip.coins.iter().enumerate() {
        if ok(slot) {
            return Some(QuickSlot::Coin(i));
        }
    }
    for (i, slot) in app.equip.ammo.iter().enumerate() {
        if ok(slot) {
            return Some(QuickSlot::Ammo(i));
        }
    }
    if p.void_vault_enabled {
        for (i, slot) in p.banks[3].iter().enumerate() {
            if ok(slot) {
                return Some(QuickSlot::VoidBag(i));
            }
        }
    }
    None
}

/// `Player.QuickHeal` (`Player.cs:5496-5542`): the hotkey heal. The gates
/// (`:5498`): pending inventory actions / cursed / CCed / dead / full life /
/// `potionDelay > 0`. Then the best-fit item, the can-use gate, the mount
/// early-dismount, the use sound, the potion delay, the heal, the buff grant
/// WITH the 3600 fallback (`:5521-5529`), the consume and the Bottled Water
/// achievement. Returns true when a potion was drunk.
pub fn quick_heal(app: &mut App) -> bool {
    // The gates (`:5498`): `Main.LocalPlayerHasPendingInventoryActions()` —
    // an armed `FakeCursorItem` only, NOT a held `Main.mouseItem`
    // (`Main.cs:43731-43738`, `FakeCursorItem.cs:17-32`; A01-0002); cursed =
    // the live buff-23 slot.
    {
        let Some(p) = app.player.as_ref() else {
            return false;
        };
        if crate::app::clicks::local_player_has_pending_inventory_actions(app)
            || p.cursed
            || !p.can_use_item_past_no_items(&app.world, false)
            || p.cced()
            || p.dead
            || p.hp == p.stat_life_max2
            || p.potion_delay > 0
        {
            return false;
        }
    }
    let Some(loc) = quick_heal_get_item_to_use(app) else {
        return false; // `:5502-5506` (item == null)
    };
    let Some(held) = loc.slot(app) else {
        return false; // A01-0064: a malformed/out-of-range slot is a no-op
    };
    let Some(def) = registry::get(held.kind) else {
        return false;
    };
    let dont_starve = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::DONT_STARVE);
    let remix = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::REMIX);
    let (heal_text, mana_text, hungry) = {
        let Some(p) = app.player.as_mut() else {
            return false;
        };
        if potion_use_blocked(p, def) {
            return false; // `ItemCheck_TryStartUse`'s can-use gate
        }
        let times = PotionDelayTimes::rebuild(p.p_stone);
        // `:5507-5510`: the mount early-dismount (DismountsOnItemUse).
        if p.mount.is_active() && p.mount.dismount_on_item_use() {
            p.try_dismount(&app.world);
        }
        // `:5511`: `PlaySound(item.UseSound, base.position)` — the TOP-LEFT
        // (not Center), the quick-use sound site. The C# plays the sound
        // BEFORE ApplyPotionDelay (`:5512-5515`), so the pitch draw precedes the
        // Strange Brew delay roll on this path (the ItemCheck path's order
        // is the reverse — delay at `:43168`, sound at `:52420`).
        if let Some((idx, pitch)) = crate::item::initial_use_sound(held.kind) {
            let (x, y) = (p.x, p.y);
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            app.audio.play_use_sound(idx, x, y, pitch, rng);
        }
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let mut hungry = false;
        if def.potion {
            hungry = apply_potion_delay(p, def, &times, rng, dont_starve, remix); // `:5512-5515`
        }
        let (heal_text, mana_text) = apply_life_and_or_mana(p, def, rng); // `:5516`
        if def.id == 5 {
            hungry |= try_to_reset_hunger_to_neutral(p, dont_starve, remix); // `:5517-5520`
        }
        // `:5521-5529`: the buff grant WITH the buffTime 0 → 3600 fallback.
        if def.buff_type > 0 {
            let time = if def.buff_time == 0 { 3600 } else { def.buff_time };
            p.buffs.add_buff(def.buff_type, time);
        }
        // `:5538`: the drowning test reads the item AFTER the consume below
        // (see the post-consume arm) — not this pre-consume snapshot.
        (heal_text, mana_text, hungry)
    };
    // W4-e10 — the reset's 333-expiry gate. Always false: the reset zeroes
    // the 333 timer (`Player.cs:12164`) before its ladder call, whose
    // `buffTime <= 0` skip (`:12178-12181`) expires nothing — no chime from
    // this path (the per-tick `buff_effects_frame` ladder owns it). Kept for
    // the source shape.
    if hungry {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        app.audio.play_voice_style("Hungry", -1.0, -1.0, 0.0, rng);
    }
    if let Some(amount) = heal_text {
        spawn_heal_text(app, amount);
    }
    // `:5516` -> `ApplyLifeAndOrMana` ManaV2 `UndoSlowMagicUse` arm
    // (`:52606-52609`): a heal item that also restores mana shrinks the
    // mid-swing timers before the `ManaEffect` text (`:52610`).
    undo_slow_magic_use_for_mana(app, def.heal_mana);
    if let Some(amount) = mana_text {
        spawn_mana_text_on(app, amount, crate::app::RngKey::UpdatePlayers);
    }
    // `:5530-5537`: `CanConsumeConsumableItem` is true → stack--, TurnToAir.
    loc.consume(app);
    // `:5538`: the source consumes FIRST and then tests the MUTATED item —
    // `TurnToAir` zeroes `item.type`, so the last Bottled Water of a stack
    // never fires the event. Read the live slot after the consume.
    let drowning = app.player.as_ref().is_some_and(|p| p.breath == 0)
        && loc.slot(app).is_some_and(|s| s.kind == 126);
    if drowning {
        // `:5538-5541` → HandleSpecialEvent(25), the row-targeted form
        // (`AchievementsHelper.cs:370-372`, W4-c36 — the quick-heal sip must
        // not close the other "Use" rows).
        let _ = app
            .achievements
            .complete_condition("DRINK_BOTTLED_WATER_WHILE_DROWNING", "Use");
    }
    true
}

/// `Player.QuickMana` (`Player.cs:5593-5622`): the hotkey mana restore. The
/// gates (`:5595`): pending actions / cursed / CCed / dead / full mana /
/// `manaPotionDelay > 0`. The full-mana arm is `!DebugOptions.ManaV2 &&
/// statMana == statManaMax2` — ManaV2 is TRUE in the shipped build
/// (`Testing/DebugOptions.cs:26`), so full mana does NOT block (the arm is
/// constants-off); `manaPotionDelay` stays 0 on the retail path
/// (`ManaPotionDelay` false, `:28`) but the gate is kept for structure.
/// Then the first healMana item, the can-use gate, the dismount, the sound,
/// the potion delay (mana potions are NOT potion-flagged, so this is a no-op
/// for them — kept for the C# structure), the restore and the consume.
pub fn quick_mana(app: &mut App) -> bool {
    quick_mana_on(app, crate::app::RngKey::UpdatePlayers)
}

/// W4-f49 — [`quick_mana`] with an explicit named-stream key. The hotkey /
/// mana-flower weapon path runs under `UpdatePlayers` (`Main.cs:18034`); the
/// Last Prism's interval-pay flower drink runs under `UpdateProjectiles`
/// (`Main.cs:18055`, the `AI_075` caller). Every draw + the heal text ride
/// the passed key so the two callers keep their own streams.
pub fn quick_mana_on(app: &mut App, key: crate::app::RngKey) -> bool {
    {
        let Some(p) = app.player.as_ref() else {
            return false;
        };
        if crate::app::clicks::local_player_has_pending_inventory_actions(app)
            || p.cursed
            || !p.can_use_item_past_no_items(&app.world, false)
            || p.cced()
            || p.dead
            // `:5595`: `!ManaV2 && statMana == statManaMax2` — ManaV2 true,
            // the full-mana refusal is constants-off (i19's machinery).
            || p.mana_potion_delay > 0
        {
            return false;
        }
    }
    let Some(loc) = quick_mana_get_item_to_use(app) else {
        return false;
    };
    let Some(held) = loc.slot(app) else {
        return false; // A01-0064
    };
    let Some(def) = registry::get(held.kind) else {
        return false;
    };
    let dont_starve = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::DONT_STARVE);
    let remix = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::REMIX);
    let (heal_text, mana_text, hungry) = {
        let Some(p) = app.player.as_mut() else {
            return false;
        };
        if potion_use_blocked(p, def) {
            return false;
        }
        let times = PotionDelayTimes::rebuild(p.p_stone);
        if p.mount.is_active() && p.mount.dismount_on_item_use() {
            p.try_dismount(&app.world); // `:5604-5607`
        }
        if let Some((idx, pitch)) = crate::item::initial_use_sound(held.kind) {
            let (x, y) = (p.x, p.y);
            let rng = app.rngs.stream(key);
            app.audio.play_use_sound(idx, x, y, pitch, rng); // `:5608`
        }
        let rng = app.rngs.stream(key);
        let hungry = if def.potion {
            apply_potion_delay(p, def, &times, rng, dont_starve, remix) // `:5609-5612`
        } else {
            false
        };
        let (heal_text, mana_text) = apply_life_and_or_mana(p, def, rng); // `:5613`
        (heal_text, mana_text, hungry)
    };
    // W4-e10 — the reset's 333-expiry gate. Always false (the reset zeroes
    // the timer before its ladder call, `Player.cs:12164` + `:12178-12181`);
    // no chime on this path (the per-tick `buff_effects_frame` ladder owns
    // it). Kept for the source shape.
    if hungry {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        app.audio.play_voice_style("Hungry", -1.0, -1.0, 0.0, rng);
    }
    if let Some(amount) = heal_text {
        spawn_heal_text_on(app, amount, key);
    }
    // `:5613` → `ApplyLifeAndOrMana`'s ManaV2 `UndoSlowMagicUse` arm
    // (`:52606-52609`) — the QuickMana drink rides it too (the i19 fold).
    undo_slow_magic_use_for_mana(app, def.heal_mana);
    // `:5613` → the inline `ManaEffect(healMana)` (`:52610`), on the
    // caller's stream (the prism flower drink's key included).
    if let Some(amount) = mana_text {
        spawn_mana_text_on(app, amount, key);
    }
    loc.consume(app); // `:5614-5621`
    true
}

/// `Player.UndoSlowMagicUse` (`Player.cs:52614-52626`): the ManaV2
/// mid-swing mana-potion drink stretches the four use timers back by
/// `GetSlowMagicUseRate()` (= 1/2.5 while the flag is armed — the caller
/// gates on `slowMagicUse`, `:52606`), int-truncated and floored at 2
/// ticks, then clears the flag. The `itemAnimation != 0 && itemTime != 0`
/// gate keeps the press-tick drink (no action timer yet) a no-op. The
/// port's `app.swing`/`app.swing_max`/`app.item_time`/`app.item_time_max`
/// stand in for the C# `itemAnimation`/`itemAnimationMax`/`itemTime`/
/// `itemTimeMax` (`:52620-52623`, all four timers scaled).
pub fn undo_slow_magic_use(app: &mut App) {
    let Some(p) = app.player.as_mut() else {
        return;
    };
    if !p.slow_magic_use {
        return;
    }
    if app.swing > 0.0 && app.item_time > 0.0 {
        // `:52618-52623`: each timer is an int tick count, scaled and then
        // `(int)Math.Max(2, …)`. The port stores seconds, so ROUND the
        // second->tick conversion (the C# scales `itemAnimationMax` = 25
        // ticks; `(25/60)*60` in f32 is 24.99999940 and a truncation would
        // give 24 -> 9 instead of the source's 25 -> 10), scale the tick
        // count, floor at 2, and convert back to seconds.
        let rate = 1.0 / crate::regen::SLOW_MAGIC_MULTIPLIER;
        let scaled = |secs: f32| -> f32 {
            ((((secs * 60.0).round() as i32) as f32 * rate).max(2.0) as i32) as f32 / 60.0
        };
        app.swing_max = scaled(app.swing_max);
        app.swing = scaled(app.swing);
        app.item_time_max = scaled(app.item_time_max);
        app.item_time = scaled(app.item_time);
        p.slow_magic_use = false;
    }
}

/// `ApplyLifeAndOrMana` ManaV2 `UndoSlowMagicUse` arm (`Player.cs:52606-52609`):
/// runs when the item restored mana (`healMana > 0`, `:52592-52595`), before
/// the inline `ManaEffect` text (`:52610`). Shared by `use_potion_item`,
/// `quick_heal` (`:5516`) and `quick_mana_on` (`:5613`).
fn undo_slow_magic_use_for_mana(app: &mut App, heal_mana: i32) {
    if heal_mana > 0 {
        undo_slow_magic_use(app);
    }
}

/// The HealLife combat-text spawn (`Player.HealEffect`, `Player.cs:4511-
/// 4518`): the player hitbox rect, the HealLife colour, the UpdatePlayers
/// stream. Shared by the ItemCheck and quick-use paths. Reads the player
/// coords into locals first so the pool/rng borrows stay disjoint.
pub(crate) fn spawn_heal_text(app: &mut App, amount: i32) {
    spawn_heal_text_on(app, amount, crate::app::RngKey::UpdatePlayers);
}

/// W4-f49 — [`spawn_heal_text`] with an explicit stream key (the prism
/// flower drink's text rides `UpdateProjectiles`, `Main.cs:18055`).
fn spawn_heal_text_on(app: &mut App, amount: i32, key: crate::app::RngKey) {
    let mut rng = app.rngs.stream(key).clone();
    spawn_heal_text_with(app, amount, &mut rng);
    *app.rngs.stream(key) = rng;
}

/// The HealMana combat-text spawn (`Player.ManaEffect`, `Player.cs:4520-
/// 4527` called at `:52610`, and `ItemCheck_UseManaCrystal` `:45756`): the
/// player hitbox rect, the HealMana colour, the UpdatePlayers stream.
/// `ApplyLifeAndOrMana` spawns it INLINE in the source, so the drink paths
/// and the Mana Crystal (`powerups::use_mana_crystal`) call this on the
/// grant tick — the same body the `pending_mana_effect` drain
/// (`world_sim/player.rs`) runs for the OTHER queued sources (cuffs
/// `:38643-38656`, the star pickups). `pub(crate)` for the crystal caller
/// (audit 3 c1504).
pub(crate) fn spawn_mana_text_on(app: &mut App, amount: i32, key: crate::app::RngKey) {
    let Some(p) = app.player.as_ref() else {
        return;
    };
    // `:4522`: `new Rectangle((int)position.X, (int)position.Y, width, height)`
    // — the float hitbox origin truncates toward zero (c5106).
    let (x, y, width, height) = (p.x as i32 as f32, p.y as i32 as f32, p.width, p.height);
    let text = amount.to_string();
    let size = match app.lookups.combat_text_font.as_ref() {
        Some(f) => crate::ui::text::font_text_size(f, &text),
        None => [text.chars().count() as f32 * 8.0, 10.0],
    };
    let location = crate::combat_text::Rect {
        x,
        y,
        width,
        height,
    };
    let rng = app.rngs.stream(key);
    crate::combat_text::spawn_amount(
        &mut app.combat_texts,
        location,
        crate::combat_text::HEAL_MANA,
        amount,
        false,
        false,
        size,
        1.0,
        crate::bug_net::role_net_mode(&app.net),
        rng,
    );
}

/// W4-f37 — [`spawn_heal_text`] with the caller's stream — the nurse-heal
/// click (`NPCChatText_DoNurseHeal`, `Main.cs:41172`) draws the two
/// `CombatText.NewText` position jitters (`CombatText.cs:88-89`) on the
/// bare-`Main.rand` stand-in (`app.rngs.global()`, the S1-A-11 §4
/// click convention), NOT the UpdatePlayers swap.
/// (batch-L compose: f49's stream-KEY wrapper [`spawn_heal_text_on`] above
/// + f37's stream-REF core here, ONE body — the duplicate declarations
/// fused by an earlier merge are deduped).
pub(crate) fn spawn_heal_text_with(app: &mut App, amount: i32, rng: &mut tr_core::UnifiedRandom) {
    let Some(p) = app.player.as_ref() else {
        return;
    };
    // `:4513`: `new Rectangle((int)position.X, (int)position.Y, width, height)`.
    let (x, y, height) = (p.x as i32 as f32, p.y as i32 as f32, p.height);
    let text = amount.to_string();
    let size = match app.lookups.combat_text_font.as_ref() {
        Some(f) => crate::ui::text::font_text_size(f, &text),
        None => [text.chars().count() as f32 * 8.0, 10.0],
    };
    let location = crate::combat_text::Rect {
        x,
        y,
        width: p.width,
        height,
    };
    crate::combat_text::spawn_amount(
        &mut app.combat_texts,
        location,
        crate::combat_text::HEAL_LIFE,
        amount,
        false,
        false,
        size,
        1.0,
        crate::bug_net::role_net_mode(&app.net),
        rng,
    );
}

// ---- QuickBuff (W4-a5: Player.cs:5763-6002) -------------------------------
//
// The B-key buff hotkey. Phase 1 ported the ladder proper: the gates, the
// food-priority pick (`QuickBuff_PickBestFoodItem` :5903-5948 + the
// `FindFoodPriority` table :5950-5959), the 58-slot inventory scan, the
// void-bag scan and the last-used `UseSound` play (:5839-5842). Phase 2
// fills `ShouldUseItem` (:5863-5901): the ShouldBotherUsingThisBuff
// exclusions (:5961-6002), the TryStartUse gate (:5870), the pet/603
// refusals and the buff-27 fairy trio roll; the B-key is a level trigger
// (`world_sim/player.rs` calls `quick_buff` while the key is held).

/// `Player.QuickBuff_FindFoodPriority` (`Player.cs:5950-5959`): the three
/// Well Fed tiers rank 1/2/3 (the [`crate::buffs::is_well_fed`] set),
/// everything else 0.
fn quick_buff_find_food_priority(buff_type: i32) -> i32 {
    match buff_type {
        26 => 1,
        206 => 2,
        207 => 3,
        _ => 0,
    }
}

/// `Player.QuickBuff_PickBestFoodItem` (`Player.cs:5903-5948`): the live
/// well-fed tier sets the floor (`num = priority + 1`, so only a STRICTLY
/// higher tier re-feeds), then the 58 inventory slots + the void bag are
/// scanned for the best food: priority ≥ floor, and among equals the
/// LONGER `buffTime` wins (`item.buffTime < item2.buffTime || num3 > num`).
/// The port's 58 slots span the grid + coin + ammo rows (the `quick_heal`
/// convention); `useVoidBag` (`Player.cs:23343-23353`) is the port's
/// per-tick `void_vault_enabled` refresh stand-in.
pub fn quick_buff_pick_best_food_item(app: &App) -> Option<QuickSlot> {
    let p = app.player.as_ref()?;
    let mut num = 0; // `:5905`
    for i in 0..crate::buffs::MAX_BUFFS {
        if p.buffs.buff_time[i] >= 1 {
            let num2 = quick_buff_find_food_priority(p.buffs.buff_type[i]);
            if num <= num2 {
                num = num2 + 1; // `:5912-5915`
            }
        }
    }
    // (loc, the stored item's buffTime, its priority) — the C# keeps the
    // Item reference; the port keeps the two fields the compare reads.
    let mut best: Option<(QuickSlot, i32, i32)> = None;
    let mut consider = |slot: ItemSlot, loc: QuickSlot| {
        if slot.count == 0 || slot.kind == 0 {
            return; // `!item2.IsAir` (`Item.cs:379-389`)
        }
        let Some(def) = registry::get(slot.kind) else {
            return;
        };
        let num3 = quick_buff_find_food_priority(def.buff_type);
        // `:5924`: num3 > 0 && num3 >= num && (item == null ||
        // item.buffTime < item2.buffTime || num3 > num).
        let take = num3 > 0
            && num3 >= num
            && match best {
                None => true,
                Some((_, best_time, _)) => best_time < def.buff_time || num3 > num,
            };
        if take {
            best = Some((loc, def.buff_time, num3));
            num = num3;
        }
    };
    for (i, slot) in app.inventory.iter().enumerate() {
        consider(*slot, QuickSlot::Inventory(i));
    }
    for (i, slot) in app.equip.coins.iter().enumerate() {
        consider(*slot, QuickSlot::Coin(i));
    }
    for (i, slot) in app.equip.ammo.iter().enumerate() {
        consider(*slot, QuickSlot::Ammo(i));
    }
    if p.void_vault_enabled {
        for (i, slot) in p.banks[3].iter().enumerate() {
            consider(*slot, QuickSlot::VoidBag(i));
        }
    }
    best.map(|(loc, _, _)| loc)
}

/// `Player.QuickBuff_ShouldBotherUsingThisBuff` (`Player.cs:5961-6002`):
/// refuse the attempted buff while the bar already carries it, its family
/// or its pet class. The loop breaks on the first refusal (`:5964-5986`):
/// the buff-27 fairy trio (27/101/102), any Well Fed tier against any
/// (`BuffID.Sets.IsWellFed`, `ID/BuffID.cs:14`), the exact id, any melee
/// (flask) buff against any (`Main.meleeBuff`). The pet tail (`:5987-6000`)
/// re-scans WITHOUT break: a light pet refuses while any light pet stands,
/// a vanity pet while any vanity pet stands. NOTE the C# scans `buffType`
/// with NO `buffTime >= 1` gate — an expired-but-unpurged slot still
/// refuses (the `FindBuffIndex` gate is NOT this scan).
fn quick_buff_should_bother_using_this_buff(p: &Player, attempted: i32) -> bool {
    let mut result = true;
    for i in 0..crate::buffs::MAX_BUFFS {
        let held = p.buffs.buff_type[i];
        if attempted == 27 && matches!(held, 27 | 101 | 102) {
            result = false;
            break; // `:5966-5970`
        }
        if crate::buffs::is_well_fed(attempted) && crate::buffs::is_well_fed(held) {
            result = false;
            break; // `:5971-5975`
        }
        if held == attempted {
            result = false;
            break; // `:5976-5980`
        }
        if crate::buffs::is_melee_buff(attempted) && crate::buffs::is_melee_buff(held) {
            result = false;
            break; // `:5981-5985`
        }
    }
    if crate::buffs::is_light_pet(attempted) || crate::buffs::is_vanity_pet(attempted) {
        for j in 0..crate::buffs::MAX_BUFFS {
            let held = p.buffs.buff_type[j];
            if crate::buffs::is_light_pet(held) && crate::buffs::is_light_pet(attempted) {
                result = false; // `:5991-5994`
            }
            if crate::buffs::is_vanity_pet(held) && crate::buffs::is_vanity_pet(attempted) {
                result = false; // `:5995-5998`
            }
        }
    }
    result
}

/// `Player.QuickBuff_ShouldUseItem` (`Player.cs:5863-5901`): the `:5866`
/// row gates (stack/type/buffType/summon), the `:5870` `ItemCheck_TryStartUse`
/// can-use gate (the potion arm - buff potions are NOT potion-flagged,
/// `Item.cs:4281-4292` - plus the `:52882-52885` silence gate that survives
/// ManaV2), the ShouldBother exclusions (`:5875`), the pet refusal
/// (`:5876-5879`), the Carrot-603 collector refusal (`:5880-5883`) and
/// the buff-27 fairy trio roll (`:5884-5899`). Returns the (possibly
/// re-rolled) `btype` the C# writes through its `out` param.
///
/// 1.4.6.2 has NO mana arm in `QuickBuff_ShouldUseItem` (`Player.cs:5863-
/// 5901`): the mana is paid inside `ItemCheck_TryStartUse` (`:5870`) ->
/// `ItemCheck_CheckCanUse_Inner` (`:52886-52889` predict, always true under
/// ManaV2) -> `ItemCheck_ActuallyPayMana` (`:53299-53316`) -> `CheckMana`
/// (`:53237-53278`; the ManaV2 empty arm drains to 0 and returns true, plus
/// the `manaFlower` retry). No shipped item carries BOTH mana > 0 and
/// buffType > 0 (verified over the generated item table), so that arm is
/// constants-off on retail data; the port drops the old direct pay arm
/// rather than guessing a refusal. Silence and the Carrot refuse EARLIER
/// inside `TryStartUse` (`:52882`/`:52781`).
fn quick_buff_should_use_item(app: &mut App, loc: QuickSlot) -> Option<i32> {
    let slot = loc.slot(app)?; // A01-0064: no slot → refuse
    if slot.count == 0 || slot.kind == 0 {
        return None; // `:5866` stack <= 0 || type <= 0
    }
    let def = registry::get(slot.kind)?;
    if def.buff_type <= 0 || def.summon {
        return None; // `:5866` buffType <= 0 || summon
    }
    let mut btype = def.buff_type; // `:5874`
    // `Main.runningCollectorsEdition` (`Main.cs:4480-4490`): the port's
    // `TR_CE` env stand-in, the same flag `Player::update_pet_grant`
    // (`Player.cs:17404`) reads.
    let ce = crate::env::present_raw("TR_CE");
    let mut flag = {
        let p = app.player.as_ref()?;
        if potion_use_blocked(p, def) {
            return None; // `:5870` (`:52878-52881`)
        }
        if !p.can_use_item_past_no_items(&app.world, false) {
            return None; // `:5870` (`:52801-52809`, `:52806-52808`)
        }
        if def.mana > 0 && p.silence {
            return None; // `:5870` (`:52882-52885`)
        }
        // `:5870` (`:52781-52784`): the Carrot (603) without the
        // Collector's Edition refuses inside TryStartUse; the `:5880-5883`
        // twin arm below repeats the gate.
        if slot.kind == 603 && !ce {
            return None;
        }
        quick_buff_should_bother_using_this_buff(p, btype) // `:5875`
    };
    if crate::buffs::is_light_pet(btype) || crate::buffs::is_vanity_pet(btype) {
        flag = false; // `:5876-5879`
    }
    // `:5880-5883`: the 603 twin (`item.type == 603 && !Main.runningCollectorsEdition`;
    // the C# carries both).
    if slot.kind == 603 && !ce {
        flag = false;
    }
    // `:5884-5899`: the fairy bell's 27 rolls one of 27/101/102 — ONE
    // `Main.rand.Next(3)` draw, even when flag is already false (the C#
    // re-rolls btype unconditionally; the UpdatePlayers stream, the
    // `Player.ItemCheck` swap `Main.cs:18034`).
    if btype == 27 {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        btype = match rng.next_max(3) {
            0 => 27,
            1 => 101,
            _ => 102,
        };
    }
    flag.then_some(btype) // `:5900`
}

/// `Player.QuickBuff_UseItemForBuff` (`Player.cs:5845-5861`): the buffTime
/// 0 → 3600 fallback (`:5847-5851`), `AddBuff(btype, num)` and the
/// consumable stack-- / TurnToAir (`:5853-5860`).
fn quick_buff_use_item_for_buff(app: &mut App, loc: QuickSlot, btype: i32) {
    let Some(slot) = loc.slot(app) else {
        return; // A01-0064
    };
    let Some(def) = registry::get(slot.kind) else {
        return;
    };
    let time = if def.buff_time == 0 { 3600 } else { def.buff_time };
    if let Some(p) = app.player.as_mut() {
        p.buffs.add_buff(btype, time); // `:5852`
    }
    if def.consumable {
        loc.consume(app); // `:5853-5860`
    }
}

/// One `QuickBuff_ShouldUseItem` → dismount → sound-record → use step of
/// the `:5800-5816`/`:5821-5837` loops. Returns whether the item was used
/// (the C# loop's `if` body ran).
fn quick_buff_ladder_step(
    app: &mut App,
    loc: QuickSlot,
    last_sound: &mut Option<(u16, f32)>,
) -> bool {
    let Some(btype) = quick_buff_should_use_item(app, loc) else {
        return false;
    };
    let Some(held) = loc.slot(app) else {
        return false; // A01-0064
    };
    if let Some(p) = app.player.as_mut() {
        // `:5805-5808`/`:5826-5829`: `Mount.DismountsOnItemUse` →
        // `TryEarlyDismount` (the mount helper carries its own gates).
        p.try_early_dismount(&app.world);
    }
    if let Some(def) = registry::get(held.kind) {
        // `:5809`/`:5830`: `legacySoundStyle = item2.UseSound` — the LAST
        // used item's sound wins; it plays once at the tail (`:5841`).
        *last_sound = def.use_sound.map(|idx| (idx, def.use_sound_pitch));
    }
    quick_buff_use_item_for_buff(app, loc, btype); // `:5810`/`:5831`
    true
}

/// The `CountBuffs() == Player.maxBuffs` full-bar read (`Player.cs:5770`,
/// `:5797`, `:5811`, `:5818`, `:5832`) — the leading-run count, NOT a
/// census (see [`crate::buffs::BuffSlots::count_buffs`]).
fn quick_buff_bar_full(app: &App) -> bool {
    app.player
        .as_ref()
        .is_some_and(|p| p.buffs.count_buffs() == crate::buffs::MAX_BUFFS as i32)
}

/// `Player.QuickBuff` (`Player.cs:5763-5843`): the B-key buff hotkey. The
/// gates (`:5765`): pending inventory actions (an armed `FakeCursorItem`,
/// not a held `Main.mouseItem` — A01-0002) / cursed / CCed / dead /
/// spectating (no port field — single-player,
/// constants-off like `recall_teleport.rs`'s note) / the full buff bar.
/// Then the best food (`:5774-5796`, the TryStartUse gate, the early
/// dismount, the buff grant WITH the 3600 fallback, the consume), the
/// 58-slot buff ladder (`:5797-5817`) and the void-bag ladder
/// (`:5818-5838`), each breaking at the full bar. The LAST used item's
/// `UseSound` plays ONCE at `base.position` (`:5839-5842`, the top-left
/// like the other quick-use paths). Returns true when any item was used
/// (the C# is void; the bool is the port's latch-witness seam).
pub fn quick_buff(app: &mut App) -> bool {
    {
        let Some(p) = app.player.as_ref() else {
            return false;
        };
        if crate::app::clicks::local_player_has_pending_inventory_actions(app)
            || p.cursed
            || p.cced()
            || p.dead
        {
            return false; // `:5765-5768` (`cursed` is the cached Player flag, `:2318`)
        }
        if p.buffs.count_buffs() == crate::buffs::MAX_BUFFS as i32 {
            return false; // `:5770-5773`
        }
    }
    let mut used = false;
    let mut last_sound: Option<(u16, f32)> = None; // `LegacySoundStyle`
    // The food arm (`:5774-5796`).
    if let Some(loc) = quick_buff_pick_best_food_item(app)
        && let Some(held) = loc.slot(app)
    {
        if let Some(def) = registry::get(held.kind) {
            let can_use = app.player.as_ref().is_some_and(|p| {
                // `:5775` `ItemCheck_TryStartUse` (`potionDelay`, then the
                // `:52801-52809` noItems gate).
                !potion_use_blocked(p, def) && p.can_use_item_past_no_items(&app.world, false)
            });
            if can_use {
                if let Some(p) = app.player.as_mut() {
                    p.try_early_dismount(&app.world); // `:5777-5780`
                }
                // `:5781`: `legacySoundStyle = item.UseSound`.
                last_sound = def.use_sound.map(|idx| (idx, def.use_sound_pitch));
                // `:5782-5795`: the grant + consume (the same body as
                // UseItemForBuff, with the item's own buffType).
                quick_buff_use_item_for_buff(app, loc, def.buff_type);
                used = true;
            }
        }
    }
    // The 58-slot ladder (`:5797-5817`): the port's grid + coin + ammo
    // rows in C# inventory order.
    let inv_n = app.inventory.len();
    let coin_n = app.equip.coins.len();
    let ammo_n = app.equip.ammo.len();
    if !quick_buff_bar_full(app) {
        for i in 0..(inv_n + coin_n + ammo_n) {
            let loc = if i < inv_n {
                QuickSlot::Inventory(i)
            } else if i < inv_n + coin_n {
                QuickSlot::Coin(i - inv_n)
            } else {
                QuickSlot::Ammo(i - inv_n - coin_n)
            };
            if quick_buff_ladder_step(app, loc, &mut last_sound) {
                used = true;
                if quick_buff_bar_full(app) {
                    break; // `:5811-5814`
                }
            }
        }
    }
    // The void-bag ladder (`:5818-5838`), gated on `useVoidBag()`.
    let bag_enabled = app.player.as_ref().is_some_and(|p| p.void_vault_enabled);
    let bag_n = app.player.as_ref().map_or(0, |p| p.banks[3].len());
    if !quick_buff_bar_full(app) && bag_enabled {
        for j in 0..bag_n {
            if quick_buff_ladder_step(app, QuickSlot::VoidBag(j), &mut last_sound) {
                used = true;
                if quick_buff_bar_full(app) {
                    break; // `:5832-5835`
                }
            }
        }
    }
    // `:5839-5842`: `SoundEngine.PlaySound(legacySoundStyle, base.position)`
    // — ONE play of the last used item's sound, at the top-left.
    if let Some((idx, pitch)) = last_sound {
        let pos = app.player.as_ref().map(|p| (p.x, p.y));
        if let Some((x, y)) = pos {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            app.audio.play_use_sound(idx, x, y, pitch, rng);
        }
    }
    used
}

// ---- the `ItemCheck` mouth-particle emitters (a08-po01-1) ------------------
//
// `Player.ItemCheck` calls `ItemCheck_EmitFoodParticles` /
// `ItemCheck_EmitDrinkParticles` from its animation block (`:43260-43261`,
// after the `itemAnimation--` at `:43224` and BEFORE the mid-swing heal
// window at `:43279`) once per tick while `itemAnimation >= 1` (`:44144` /
// `:44163` return on 0). The port folds the mid-swing ticks onto the press
// tick, so each emitter runs ONCE per use on the press tick: the per-call
// body (the colour row, the gate, the mouth draws, the type-284 dust) is
// verbatim, while the per-tick repeat still needs a hook in the swing tick
// (`world_sim/editing.rs`, cross-file) - tracked as PARTIAL in the F520
// report (c1495/a05-380).

/// `Player.MouthPosition` (`Player.cs:4159-4174`): the active mount's
/// MouthPosition delegate first (`:4163-4170`) — the Wolf (52) and
/// Velociraptor (54) overrides (`Mount.cs:2253`/`:2317`,
/// `DelegateMethods.cs:203-215`, the same helper as the drowning dust) —
/// then the default arm:
/// `RotatedRelativePoint(MountedCenter, reverseRotation: false,
/// addGfxOffY: false) + (direction*8, -gravDir*4).RotatedBy(fullRotation)`
/// with the port `gravDir == 1`. `rotated_relative_point` always adds
/// `gfx_off_y` to `pos` (`Player.cs:4225-4228`), so pre-subtract it to match
/// the source `addGfxOffY: false` (`:4172`).
fn mouth_position(p: &Player) -> Vec2 {
    if p.mount.is_active() {
        let dir = p.facing as f32;
        match p.mount.kind() {
            52 => return p.mount_mouth_position(Vec2::new(dir * 22.0, -6.0)),
            54 => return p.mount_mouth_position(Vec2::new(dir * 24.0, -12.0)),
            _ => {}
        }
    }
    let (mcx, mcy) = p.mounted_center();
    let base = p.rotated_relative_point(Vec2::new(mcx, mcy - p.gfx_off_y), 0);
    let spin = Vec2::new(p.facing as f32 * 8.0, -4.0).rotate(Vec2::from_angle(p.full_rotation));
    base + spin
}

/// `:44144` / `:44163`: `itemAnimation < 1` returns. The C# decremented the
/// animation (`:43224`) before the emitters, so the gate reads the CURRENT
/// post-decrement counter — the port's `app.swing` holds that value (`max - 1`
/// tick on the press tick, then decaying), unlike `swing_max`.
fn particles_animation_live(app: &App) -> bool {
    (app.swing * 60.0).round() as i32 > 0
}

/// The sparse colour-row lookup (`ItemID.Sets.FoodParticleColors` /
/// `DrinkParticleColors`, both `Factory.CreateCustomSet(new Color[0], ...)`):
/// an absent kind is the C# empty default row.
fn particle_colors(table: &'static [(u16, &'static [Color])], kind: u16) -> &'static [Color] {
    table
        .iter()
        .find(|entry| entry.0 == kind)
        .map_or(&[], |&(_, row)| row)
}

/// The shared `Dust.NewDustPerfect(..., 284, ..., 0, colour, scale).fadeIn =
/// 0f` spawn (`:44156` / `:44175`). The argument draws (the jitter pair, the
/// rotated velocity, the colour index and the scale) are the caller's; the
/// six `NewDust` internals ride the pool.
fn mouth_particle(app: &mut App, pos: Vec2, velocity: Vec2, color: Color, scale: f32) {
    let ctx = app.spawn_ctx();
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    let idx = app.dust.new_dust_perfect(
        rng,
        &ctx,
        &app.world,
        pos,
        284,
        Some(velocity),
        0,
        color,
        scale,
    );
    // `:44156` / `:44175`: `.fadeIn = 0f` (the default block already writes
    // 0; the explicit write keeps the source shape).
    app.dust.slot_mut(idx).fade_in = 0.0;
}

/// `Player.ItemCheck_EmitFoodParticles` (`Player.cs:44142-44159`): the
/// `Next(2)` gate over the row, then the `NextVector2Square(-4, 4)` mouth
/// jitter, the `direction`/`-0.8` velocity turned by `pi/5 * dir`, the colour
/// `Next(len)` and the `0.8 + 0.2 * NextFloat` scale.
pub(crate) fn emit_food_particles(app: &mut App, def: &ItemDef) {
    if !particles_animation_live(app) {
        return;
    }
    let colors = particle_colors(FOOD_PARTICLE_COLORS, def.id);
    if colors.is_empty() {
        return; // `:44148-44149`: no row (or an empty one) draws nothing
    }
    let Some((mouth, facing)) = app
        .player
        .as_ref()
        .map(|p| (mouth_position(p), p.facing as f32))
    else {
        return;
    };
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    if rng.next_max(2) == 0 {
        return; // `:44149`: the short-circuited 1/2 gate
    }
    let jitter = Vec2::new(rng.next_float() * 8.0 - 4.0, rng.next_float() * 8.0 - 4.0);
    let spin = Vec2::new(facing, -0.8)
        .rotate(Vec2::from_angle(std::f32::consts::PI / 5.0 * rng.next_float_direction()));
    let color = colors[rng.next_max(colors.len() as i32) as usize];
    let scale = 0.8 + 0.2 * rng.next_float();
    mouth_particle(app, mouth + jitter, spin * 1.3, color, scale);
}

/// `Player.ItemCheck_EmitDrinkParticles` (`Player.cs:44161-44178`): no
/// `Next(2)` gate (the row alone decides), then the same jitter pair, the
/// `(direction*0.1, -0.1)` velocity turned by `-pi/5 * dir`, the colour
/// `Next(len) * 0.7f` and the `0.8 + 0.2 * NextFloat` scale.
pub(crate) fn emit_drink_particles(app: &mut App, def: &ItemDef) {
    if !particles_animation_live(app) {
        return;
    }
    let colors = particle_colors(DRINK_PARTICLE_COLORS, def.id);
    if colors.is_empty() {
        return; // `:44167-44168`
    }
    let Some((mouth, facing)) = app
        .player
        .as_ref()
        .map(|p| (mouth_position(p), p.facing as f32))
    else {
        return;
    };
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    let jitter = Vec2::new(rng.next_float() * 8.0 - 4.0, rng.next_float() * 8.0 - 4.0);
    let spin = Vec2::new(facing * 0.1, -0.1).rotate(Vec2::from_angle(
        -(std::f32::consts::PI / 5.0) * rng.next_float_direction(),
    ));
    let base = colors[rng.next_max(colors.len() as i32) as usize];
    // `array[...] * 0.7f` (`:44175`): the XNA `Color * float` truncating
    // scale, alpha included.
    let color = Color::new(
        (base.r as f32 * 0.7) as u8,
        (base.g as f32 * 0.7) as u8,
        (base.b as f32 * 0.7) as u8,
        (base.a as f32 * 0.7) as u8,
    );
    let scale = 0.8 + 0.2 * rng.next_float();
    mouth_particle(app, mouth + jitter, spin * 1.3, color, scale);
}

/// `Player.ItemCheck`'s animation head (`Player.cs:43234-43238`): a consumed
/// 0-stack drink slot stays `IsAir` (`stack <= 0`, `Item.cs:379-389`) with its
/// type intact until `itemAnimation == 0` (`app.swing <= 0` AFTER the head
/// decay), when `TurnToAir` clears it. Called every tick from
/// `update_editing` right after the animation/itemTime head decay.
pub(crate) fn potion_item_check_tick(app: &mut App) {
    let held = app.inventory[app.selected];
    if held.count > 0 || held.kind == 0 || app.swing > 0.0 {
        return;
    }
    if registry::get(held.kind).is_some_and(|def| drinkable(def)) {
        app.inventory[app.selected] = crate::item::EMPTY_SLOT;
    }
}

/// `ItemID.Sets.FoodParticleColors` (`ItemID.cs:264-582`): the sparse
/// `Factory.CreateCustomSet(new Color[0], ...)` rows - a kind absent from
/// the table has an empty row, and an empty row means no food particle.
/// The `* 0.5f` row (4023) is the XNA `Color * float` truncation baked in
/// ALL FOUR channels: RGB `(int)(v * 0.5f)` and alpha `(int)(255 * 0.5f)`
/// = 127 (`:385-386`; audit 3 c1496).
static FOOD_PARTICLE_COLORS: &[(u16, &[Color])] = &[
    (357, &[Color::new(253, 209, 77, 255), Color::new(253, 178, 78, 255)]),
    (1787, &[Color::new(215, 146, 96, 255), Color::new(250, 160, 15, 255),
        Color::new(226, 130, 33, 255)]),
    (1911, &[Color::new(219, 219, 213, 255), Color::new(255, 228, 133, 255),
        Color::new(237, 159, 85, 255), Color::new(207, 32, 51, 255)]),
    (1919, &[Color::new(206, 168, 119, 255), Color::new(73, 182, 126, 255),
        Color::new(230, 89, 92, 255), Color::new(228, 238, 241, 255)]),
    (1920, &[Color::new(218, 167, 69, 255), Color::new(204, 209, 219, 255),
        Color::new(204, 22, 40, 255), Color::new(0, 212, 47, 255)]),
    (2267, &[Color::new(229, 129, 82, 255), Color::new(255, 223, 126, 255),
        Color::new(190, 226, 65, 255)]),
    (2268, &[Color::new(250, 232, 220, 255), Color::new(216, 189, 157, 255),
        Color::new(190, 226, 65, 255)]),
    (2425, &[Color::new(199, 166, 129, 255), Color::new(127, 105, 81, 255),
        Color::new(128, 151, 43, 255), Color::new(193, 14, 7, 255)]),
    (2426, &[Color::new(246, 187, 165, 255), Color::new(255, 134, 86, 255)]),
    (2427, &[Color::new(235, 122, 128, 255), Color::new(216, 193, 186, 255),
        Color::new(252, 108, 40, 255)]),
    (3195, &[Color::new(139, 86, 218, 255), Color::new(218, 86, 104, 255),
        Color::new(218, 182, 86, 255), Color::new(36, 203, 185, 255)]),
    (3532, &[Color::new(218, 113, 90, 255), Color::new(183, 65, 68, 255)]),
    (4009, &[Color::new(221, 67, 87, 255), Color::new(255, 252, 217, 255)]),
    (4011, &[Color::new(224, 143, 91, 255), Color::new(214, 170, 105, 255)]),
    (4012, &[Color::new(255, 236, 184, 255), Color::new(242, 183, 236, 255),
        Color::new(215, 137, 122, 255), Color::new(242, 70, 88, 255)]),
    (4013, &[Color::new(216, 93, 61, 255), Color::new(159, 48, 28, 255)]),
    (4014, &[Color::new(216, 93, 61, 255), Color::new(205, 150, 71, 255),
        Color::new(123, 72, 27, 255)]),
    (4015, &[Color::new(197, 136, 85, 255), Color::new(143, 86, 59, 255),
        Color::new(100, 156, 58, 255), Color::new(216, 93, 61, 255)]),
    (4016, &[Color::new(241, 167, 70, 255), Color::new(215, 121, 64, 255)]),
    (4017, &[Color::new(200, 133, 84, 255), Color::new(141, 71, 19, 255),
        Color::new(103, 54, 18, 255)]),
    (4019, &[Color::new(248, 234, 196, 255), Color::new(121, 92, 18, 255),
        Color::new(128, 151, 43, 255)]),
    (4020, &[Color::new(237, 243, 248, 255), Color::new(255, 200, 82, 255)]),
    (4021, &[Color::new(255, 221, 119, 255), Color::new(241, 167, 70, 255),
        Color::new(215, 121, 64, 255)]),
    (4022, &[Color::new(255, 249, 181, 255), Color::new(203, 179, 73, 255),
        Color::new(216, 93, 61, 255)]),
    (4023, &[Color::new(94, 0, 53, 127), Color::new(61, 0, 28, 127)]),
    (4024, &[Color::new(217, 134, 83, 255), Color::new(179, 80, 54, 255)]),
    (4025, &[Color::new(229, 114, 63, 255), Color::new(255, 184, 51, 255),
        Color::new(197, 136, 85, 255)]),
    (4026, &[Color::new(245, 247, 250, 255), Color::new(142, 96, 60, 255),
        Color::new(204, 209, 219, 255), Color::new(234, 85, 79, 255)]),
    (4028, &[Color::new(255, 250, 184, 255), Color::new(217, 123, 0, 255),
        Color::new(209, 146, 33, 255)]),
    (4029, &[Color::new(255, 250, 184, 255), Color::new(167, 57, 68, 255),
        Color::new(209, 146, 33, 255), Color::new(220, 185, 152, 255)]),
    (4030, &[Color::new(247, 237, 127, 255), Color::new(215, 187, 59, 255),
        Color::new(174, 139, 43, 255)]),
    (4031, &[Color::new(255, 198, 134, 255), Color::new(219, 109, 68, 255),
        Color::new(160, 83, 63, 255)]),
    (4032, &[Color::new(228, 152, 107, 255), Color::new(170, 81, 57, 255),
        Color::new(128, 49, 49, 255)]),
    (4033, &[Color::new(190, 226, 65, 255), Color::new(63, 69, 15, 255),
        Color::new(173, 50, 37, 255)]),
    (4034, &[Color::new(255, 134, 86, 255), Color::new(193, 57, 37, 255),
        Color::new(186, 155, 130, 255), Color::new(178, 206, 46, 255)]),
    (4035, &[Color::new(234, 244, 82, 255), Color::new(255, 182, 121, 255),
        Color::new(205, 89, 0, 255), Color::new(240, 157, 81, 255)]),
    (4036, &[Color::new(223, 207, 74, 255), Color::new(189, 158, 36, 255),
        Color::new(226, 45, 38, 255), Color::new(131, 9, 0, 255)]),
    (4037, &[Color::new(195, 109, 68, 255), Color::new(162, 69, 59, 255),
        Color::new(209, 194, 189, 255)]),
    (4282, &[Color::new(237, 169, 78, 255), Color::new(211, 106, 62, 255)]),
    (4283, &[Color::new(242, 235, 172, 255), Color::new(254, 247, 177, 255),
        Color::new(255, 230, 122, 255)]),
    (4284, &[Color::new(59, 81, 114, 255), Color::new(105, 62, 118, 255),
        Color::new(35, 22, 57, 255)]),
    (4285, &[Color::new(231, 115, 68, 255), Color::new(212, 42, 55, 255),
        Color::new(168, 16, 37, 255)]),
    (4286, &[Color::new(185, 27, 68, 255), Color::new(124, 17, 53, 255)]),
    (4287, &[Color::new(199, 163, 121, 255), Color::new(250, 245, 218, 255),
        Color::new(252, 250, 235, 255)]),
    (4288, &[Color::new(209, 44, 90, 255), Color::new(83, 83, 83, 255),
        Color::new(245, 245, 245, 255), Color::new(250, 250, 250, 255)]),
    (4289, &[Color::new(59, 81, 114, 255), Color::new(105, 62, 118, 255),
        Color::new(35, 22, 57, 255)]),
    (4290, &[Color::new(247, 178, 52, 255), Color::new(221, 60, 96, 255),
        Color::new(225, 83, 115, 255)]),
    (4291, &[Color::new(254, 231, 67, 255), Color::new(253, 239, 117, 255)]),
    (4292, &[Color::new(231, 121, 68, 255), Color::new(216, 139, 33, 255),
        Color::new(251, 220, 77, 255)]),
    (4293, &[Color::new(242, 153, 80, 255), Color::new(248, 208, 52, 255)]),
    (4294, &[Color::new(253, 208, 17, 255), Color::new(253, 239, 117, 255)]),
    (4295, &[Color::new(192, 47, 129, 255), Color::new(247, 178, 52, 255),
        Color::new(251, 220, 77, 255)]),
    (4296, &[Color::new(212, 42, 55, 255), Color::new(250, 245, 218, 255),
        Color::new(252, 250, 235, 255)]),
    (4297, &[Color::new(253, 239, 117, 255), Color::new(254, 247, 177, 255)]),
    (4403, &[Color::new(255, 134, 86, 255), Color::new(193, 57, 37, 255),
        Color::new(242, 202, 174, 255), Color::new(128, 151, 43, 255)]),
    (4411, &[Color::new(191, 157, 174, 255), Color::new(222, 196, 197, 255)]),
    (4625, &[Color::new(255, 230, 122, 255), Color::new(216, 69, 33, 255),
        Color::new(128, 151, 43, 255)]),
    (5092, &[Color::new(247, 178, 52, 255), Color::new(221, 60, 96, 255),
        Color::new(225, 83, 115, 255)]),
    (5093, &[Color::new(197, 136, 85, 255), Color::new(143, 86, 59, 255),
        Color::new(100, 156, 58, 255), Color::new(216, 93, 61, 255),
        Color::new(255, 200, 40, 255), Color::new(50, 160, 30, 255)]),
    (5277, &[Color::new(255, 204, 130, 255), Color::new(238, 102, 70, 255),
        Color::new(206, 47, 47, 255)]),
    (5278, &[Color::new(255, 204, 130, 255), Color::new(215, 67, 51, 255),
        Color::new(150, 30, 84, 255)]),
    (5537, &[Color::new(241, 163, 120, 255), Color::new(166, 87, 48, 255),
        Color::new(72, 28, 23, 255)]),
    (5645, &[Color::new(255, 255, 255, 255), Color::new(120, 207, 238, 255),
        Color::new(33, 184, 115, 255), Color::new(238, 200, 75, 255),
        Color::new(233, 115, 255, 255), Color::new(245, 46, 48, 255)]),
];

/// `ItemID.Sets.DrinkParticleColors` (`ItemID.cs:584-1066`): the sparse
/// `Factory.CreateCustomSet(new Color[0], ...)` rows. The `* 0.5f` /
/// `* 0.3f` rows bake the XNA `Color * float` truncation in ALL FOUR
/// channels (RGB and alpha): `(int)(255 * 0.5f)` = 127 and
/// `(int)(255 * 0.3f)` = 76 (`:965-976`; audit 3 c1496).
static DRINK_PARTICLE_COLORS: &[(u16, &[Color])] = &[
    (28, &[Color::new(164, 16, 47, 255), Color::new(246, 34, 79, 255),
        Color::new(255, 95, 129, 255)]),
    (110, &[Color::new(16, 45, 152, 255), Color::new(11, 61, 245, 255),
        Color::new(93, 127, 255, 255)]),
    (126, &[Color::new(9, 61, 191, 255), Color::new(30, 84, 220, 255),
        Color::new(51, 107, 249, 255)]),
    (188, &[Color::new(164, 16, 47, 255), Color::new(246, 34, 79, 255),
        Color::new(255, 95, 129, 255)]),
    (189, &[Color::new(16, 45, 152, 255), Color::new(11, 61, 245, 255),
        Color::new(93, 127, 255, 255)]),
    (226, &[Color::new(200, 25, 116, 255), Color::new(229, 30, 202, 255),
        Color::new(254, 149, 210, 255)]),
    (227, &[Color::new(200, 25, 116, 255), Color::new(229, 30, 202, 255),
        Color::new(254, 149, 210, 255)]),
    (288, &[Color::new(58, 48, 102, 255), Color::new(90, 72, 168, 255),
        Color::new(132, 116, 199, 255)]),
    (289, &[Color::new(174, 13, 97, 255), Color::new(255, 156, 209, 255),
        Color::new(255, 56, 162, 255)]),
    (290, &[Color::new(83, 137, 13, 255), Color::new(100, 164, 16, 255),
        Color::new(134, 230, 10, 255)]),
    (291, &[Color::new(13, 74, 137, 255), Color::new(16, 89, 164, 255),
        Color::new(10, 119, 230, 255)]),
    (292, &[Color::new(164, 159, 16, 255), Color::new(230, 222, 10, 255),
        Color::new(255, 252, 159, 255)]),
    (293, &[Color::new(137, 13, 86, 255), Color::new(230, 10, 139, 255),
        Color::new(255, 144, 210, 255)]),
    (294, &[Color::new(66, 13, 137, 255), Color::new(103, 10, 230, 255),
        Color::new(163, 95, 255, 255)]),
    (295, &[Color::new(13, 106, 137, 255), Color::new(10, 176, 230, 255),
        Color::new(146, 229, 255, 255)]),
    (296, &[Color::new(146, 102, 14, 255), Color::new(225, 185, 22, 255),
        Color::new(250, 213, 64, 255)]),
    (297, &[Color::new(9, 101, 110, 255), Color::new(15, 164, 177, 255),
        Color::new(34, 229, 246, 255)]),
    (298, &[Color::new(133, 137, 13, 255), Color::new(222, 230, 10, 255),
        Color::new(252, 254, 161, 255)]),
    (299, &[Color::new(92, 137, 13, 255), Color::new(121, 184, 11, 255),
        Color::new(189, 255, 73, 255)]),
    (300, &[Color::new(81, 60, 120, 255), Color::new(127, 96, 184, 255),
        Color::new(165, 142, 208, 255)]),
    (301, &[Color::new(112, 137, 13, 255), Color::new(163, 202, 7, 255),
        Color::new(204, 246, 34, 255)]),
    (302, &[Color::new(12, 63, 131, 255), Color::new(16, 79, 164, 255),
        Color::new(34, 124, 246, 255)]),
    (303, &[Color::new(164, 96, 16, 255), Color::new(230, 129, 10, 255),
        Color::new(255, 200, 134, 255)]),
    (304, &[Color::new(137, 63, 13, 255), Color::new(197, 87, 13, 255),
        Color::new(230, 98, 10, 255)]),
    (305, &[Color::new(69, 13, 131, 255), Color::new(134, 34, 246, 255),
        Color::new(170, 95, 255, 255)]),
    (499, &[Color::new(164, 16, 47, 255), Color::new(246, 34, 79, 255),
        Color::new(255, 95, 129, 255)]),
    (500, &[Color::new(16, 45, 152, 255), Color::new(11, 61, 245, 255),
        Color::new(93, 127, 255, 255)]),
    (678, &[Color::new(254, 0, 38, 255), Color::new(199, 29, 15, 255)]),
    (967, &[Color::new(221, 226, 229, 255), Color::new(180, 189, 194, 255)]),
    (969, &[Color::new(150, 99, 69, 255), Color::new(219, 170, 132, 255),
        Color::new(251, 244, 240, 255)]),
    (1134, &[Color::new(235, 144, 10, 255), Color::new(254, 194, 20, 255),
        Color::new(254, 246, 37, 255)]),
    (1340, &[Color::new(151, 79, 162, 255), Color::new(185, 128, 193, 255),
        Color::new(240, 185, 217, 255)]),
    (1353, &[Color::new(77, 227, 45, 255), Color::new(218, 253, 9, 255),
        Color::new(96, 248, 2, 255)]),
    (1354, &[Color::new(235, 36, 1, 255), Color::new(255, 127, 39, 255),
        Color::new(255, 203, 83, 255)]),
    (1355, &[Color::new(148, 126, 24, 255), Color::new(233, 207, 137, 255),
        Color::new(255, 249, 183, 255)]),
    (1356, &[Color::new(253, 152, 0, 255), Color::new(254, 202, 80, 255),
        Color::new(255, 251, 166, 255)]),
    (1357, &[Color::new(106, 107, 134, 255), Color::new(118, 134, 207, 255),
        Color::new(120, 200, 226, 255)]),
    (1358, &[Color::new(202, 0, 147, 255), Color::new(255, 66, 222, 255),
        Color::new(255, 170, 253, 255)]),
    (1359, &[Color::new(45, 174, 76, 255), Color::new(112, 218, 138, 255),
        Color::new(182, 236, 195, 255)]),
    (1977, &[Color::new(221, 0, 0, 255), Color::new(146, 17, 17, 255),
        Color::new(51, 21, 21, 255)]),
    (1978, &[Color::new(24, 92, 248, 255), Color::new(97, 112, 169, 255),
        Color::new(228, 228, 228, 255)]),
    (1979, &[Color::new(128, 128, 128, 255), Color::new(151, 107, 75, 255),
        Color::new(13, 101, 36, 255), Color::new(28, 216, 94, 255)]),
    (1980, &[Color::new(122, 92, 10, 255), Color::new(185, 164, 23, 255),
        Color::new(241, 227, 75, 255)]),
    (1981, &[Color::new(255, 186, 0, 255), Color::new(87, 20, 170, 255)]),
    (1982, &[Color::new(218, 183, 59, 255), Color::new(59, 218, 85, 255),
        Color::new(59, 149, 218, 255), Color::new(218, 59, 59, 255)]),
    (1983, &[Color::new(208, 80, 80, 255), Color::new(109, 106, 174, 255),
        Color::new(143, 215, 29, 255), Color::new(30, 150, 72, 255)]),
    (1984, &[Color::new(255, 9, 172, 255), Color::new(219, 4, 121, 255),
        Color::new(111, 218, 171, 255), Color::new(72, 175, 130, 255)]),
    (1985, &[Color::new(176, 101, 239, 255), Color::new(101, 238, 239, 255),
        Color::new(221, 0, 0, 255), Color::new(62, 235, 137, 255)]),
    (1986, &[Color::new(55, 246, 211, 255), Color::new(20, 223, 168, 255),
        Color::new(0, 181, 128, 255)]),
    (1990, &[Color::new(254, 254, 254, 255), Color::new(214, 232, 240, 255),
        Color::new(234, 242, 246, 255)]),
    (2209, &[Color::new(16, 45, 152, 255), Color::new(11, 61, 245, 255),
        Color::new(93, 127, 255, 255)]),
    (2322, &[Color::new(55, 92, 95, 255), Color::new(84, 149, 154, 255),
        Color::new(149, 196, 200, 255)]),
    (2323, &[Color::new(91, 8, 106, 255), Color::new(184, 9, 131, 255),
        Color::new(250, 64, 188, 255)]),
    (2324, &[Color::new(21, 40, 138, 255), Color::new(102, 101, 201, 255),
        Color::new(122, 147, 196, 255)]),
    (2325, &[Color::new(100, 67, 50, 255), Color::new(141, 93, 68, 255),
        Color::new(182, 126, 97, 255)]),
    (2326, &[Color::new(159, 224, 124, 255), Color::new(92, 175, 46, 255),
        Color::new(51, 95, 27, 255)]),
    (2327, &[Color::new(95, 194, 255, 255), Color::new(12, 109, 167, 255),
        Color::new(13, 76, 115, 255)]),
    (2328, &[Color::new(215, 241, 109, 255), Color::new(150, 178, 31, 255),
        Color::new(105, 124, 25, 255)]),
    (2329, &[Color::new(251, 105, 29, 255), Color::new(220, 73, 4, 255),
        Color::new(140, 33, 10, 255)]),
    (2344, &[Color::new(166, 166, 166, 255), Color::new(255, 186, 0, 255),
        Color::new(165, 58, 0, 255)]),
    (2345, &[Color::new(239, 17, 0, 255), Color::new(209, 15, 0, 255),
        Color::new(136, 9, 0, 255)]),
    (2346, &[Color::new(156, 157, 153, 255), Color::new(99, 99, 99, 255),
        Color::new(63, 62, 58, 255)]),
    (2347, &[Color::new(243, 11, 11, 255), Color::new(255, 188, 55, 255),
        Color::new(252, 136, 58, 255)]),
    (2348, &[Color::new(255, 227, 0, 255), Color::new(255, 135, 0, 255),
        Color::new(226, 56, 0, 255)]),
    (2349, &[Color::new(120, 36, 30, 255), Color::new(216, 73, 63, 255),
        Color::new(233, 125, 117, 255)]),
    (2351, &[Color::new(255, 95, 252, 255), Color::new(147, 0, 240, 255),
        Color::new(67, 0, 150, 255)]),
    (2354, &[Color::new(117, 233, 164, 255), Color::new(40, 199, 103, 255),
        Color::new(30, 120, 66, 255)]),
    (2355, &[Color::new(217, 254, 161, 255), Color::new(69, 110, 9, 255),
        Color::new(135, 219, 11, 255)]),
    (2356, &[Color::new(233, 175, 117, 255), Color::new(199, 120, 40, 255),
        Color::new(143, 89, 36, 255)]),
    (2359, &[Color::new(255, 51, 0, 255), Color::new(248, 184, 0, 255),
        Color::new(255, 215, 0, 255)]),
    (2756, &[Color::new(178, 236, 255, 255), Color::new(92, 214, 255, 255),
        Color::new(184, 96, 163, 255), Color::new(255, 78, 178, 255)]),
    (2863, &[Color::new(97, 199, 224, 255), Color::new(98, 152, 177, 255),
        Color::new(26, 232, 249, 255)]),
    (3001, &[Color::new(104, 25, 103, 255), Color::new(155, 32, 154, 255),
        Color::new(190, 138, 223, 255)]),
    (3259, &[Color::new(40, 20, 66, 255), Color::new(186, 68, 255, 255),
        Color::new(26, 8, 49, 255), Color::new(255, 122, 255, 255)]),
    (3544, &[Color::new(164, 16, 47, 255), Color::new(246, 34, 79, 255),
        Color::new(255, 95, 129, 255)]),
    (353, &[Color::new(102, 76, 1, 127), Color::new(120, 104, 44, 127),
        Color::new(125, 121, 107, 127)]),
    (1912, &[Color::new(237, 159, 85, 255), Color::new(255, 228, 133, 255),
        Color::new(149, 97, 45, 255)]),
    (2266, &[Color::new(69, 69, 65, 76)]),
    (4018, &[Color::new(107, 85, 52, 127), Color::new(90, 66, 36, 127)]),
    (4027, &[Color::new(242, 183, 236, 255), Color::new(245, 242, 193, 255),
        Color::new(226, 133, 217, 255), Color::new(242, 70, 88, 255)]),
    (4477, &[Color::new(161, 192, 220, 255), Color::new(143, 154, 201, 255)]),
    (4478, &[Color::new(40, 60, 70, 255), Color::new(26, 27, 36, 255)]),
    (4479, &[Color::new(224, 0, 152, 255), Color::new(137, 13, 126, 255)]),
    (4614, &[Color::new(153, 62, 2, 255), Color::new(208, 166, 59, 255)]),
    (4615, &[Color::new(164, 88, 178, 255), Color::new(124, 64, 152, 255)]),
    (4616, &[Color::new(255, 245, 109, 255), Color::new(235, 210, 89, 255)]),
    (4617, &[Color::new(245, 247, 250, 255), Color::new(255, 250, 133, 255)]),
    (4618, &[Color::new(255, 175, 133, 255), Color::new(237, 93, 85, 255)]),
    (4619, &[Color::new(247, 245, 224, 255), Color::new(232, 214, 179, 255)]),
    (4620, &[Color::new(181, 215, 0, 255), Color::new(255, 112, 4, 255)]),
    (4621, &[Color::new(242, 134, 81, 255), Color::new(153, 2, 42, 255)]),
    (4622, &[Color::new(90, 62, 123, 255), Color::new(59, 49, 104, 255)]),
    (4623, &[Color::new(255, 175, 152, 255), Color::new(147, 255, 228, 255),
        Color::new(231, 247, 150, 255)]),
    (4624, &[Color::new(155, 0, 67, 255), Color::new(208, 124, 59, 255)]),
    (5009, &[Color::new(210, 130, 10, 255), Color::new(255, 195, 20, 255)]),
    (5041, &[Color::new(221, 226, 229, 255), Color::new(180, 189, 194, 255)]),
    (5042, &[Color::new(70, 43, 21, 255), Color::new(142, 96, 60, 255)]),
    (5275, &[Color::new(70, 43, 21, 255), Color::new(142, 96, 60, 255)]),
    (5496, &[Color::new(164, 16, 47, 255), Color::new(246, 34, 79, 255),
        Color::new(255, 95, 129, 255)]),
    (5211, &[Color::new(255, 206, 237, 255), Color::new(253, 160, 197, 255),
        Color::new(251, 126, 73, 255)]),
];

// ---- witnesses (S1-P-i37) ----
//
// The RNG expectations below were derived from a JS mirror of
// `tr_core::UnifiedRandom` (the .NET subtractive stream) validated against
// the crate's own `GOLDEN_42` prefix (unified_random.rs:264-274) — the
// mirror reproduced all 8 pinned draws exactly before the seeds were
// picked. The audio fixtures pin the listener either silent (`sound_volume
// 0` — the attenuation gate refuses BEFORE the pitch draw, sound.rs:82) or
// on the player (audible — the Item3 style-3 default pitch arm draws
// `Next(-6, 7)`, sound.rs:307-316), so the draw counts are exact.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::ItemSlot;
    use crate::player::{Player, PlayerInput};
    use tr_core::UnifiedRandom;

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        }
    }

    /// A headless drink rig: the flow app's seed-0 streams, a spawned player
    /// at 100/100 life and 20/20 mana, the SILENT listener (no pitch draws).
    fn drink_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app
    }

    /// The folded press-tick mouth-particle ledger (`ItemCheck`
    /// `:43260-43261` -> `:44142-44178`): the food row's `Next(2)` gate, then
    /// its 5 argument draws + the 6 `Dust.NewDust` internals when the gate
    /// passes, then the drink row's 5 + 6 (no gate). The `*_colors` arguments
    /// are the ROW LENGTHS, so a kind with an empty row draws nothing for
    /// that arm (and the food arm's gate is only drawn when its row exists).
    fn replay_mouth_particles(rng: &mut UnifiedRandom, food_colors: usize, drink_colors: usize) {
        if food_colors > 0 && rng.next_max(2) != 0 {
            let _ = rng.next_float(); // NextVector2Square(-4, 4) x
            let _ = rng.next_float(); // NextVector2Square(-4, 4) y
            let _ = rng.next_float_direction();
            let _ = rng.next_max(food_colors as i32);
            let _ = rng.next_float();
            new_dust_draws(rng);
        }
        if drink_colors > 0 {
            let _ = rng.next_float();
            let _ = rng.next_float();
            let _ = rng.next_float_direction();
            let _ = rng.next_max(drink_colors as i32);
            let _ = rng.next_float();
            new_dust_draws(rng);
        }
    }

    /// The six `Dust.NewDust` internals one 0x0-box spawn draws on a free
    /// early slot: `Next(1)` x2 (the 5-min jitter box), `Next(-20,21)` x2
    /// (the velocity), `Next(3)` (the frame row) and `Next(-20,21)` (the
    /// scale) — `Dust.cs:177-197`.
    fn new_dust_draws(rng: &mut UnifiedRandom) {
        let _ = rng.next_max(1);
        let _ = rng.next_max(1);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_max(3);
        let _ = rng.next_range(-20, 21);
    }

    /// The emitter's colour-row length for a kind (`0` = no row).
    fn drink_row_len(kind: u16) -> usize {
        particle_colors(DRINK_PARTICLE_COLORS, kind).len()
    }

    fn player_with(kind: u16) -> Player {
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.equipped[3] = kind;
        for _ in 0..2 {
            p.update(&w, PlayerInput::default());
        }
        p
    }

    // ---- PotionDelayTimes / the Item statics ------------------------------

    #[test]
    fn delay_times_rebuild_matches_the_item_statics() {
        // `Item.cs:86-92` + `Player.cs:25659-25661`.
        let t = PotionDelayTimes::rebuild(false);
        assert_eq!((t.potion, t.restoration, t.mushroom), (3600, 2700, 1800));
        assert_eq!(EGGNOG_DELAY, 2400);
    }

    #[test]
    fn p_stone_scales_the_three_rows_by_f32_truncation() {
        // `Player.cs:25662-25667`: `(int)((float)t * 0.75f)`.
        let t = PotionDelayTimes::rebuild(true);
        assert_eq!((t.potion, t.restoration, t.mushroom), (2700, 2025, 1350));
        // The eggnog field is NOT rebuilt/scaled (`:25659-25661` rebuilds
        // only the three; `eggnogDelayTime` keeps `Item.eggnogDelay`).
        assert_eq!(EGGNOG_DELAY, 2400);
    }

    // ---- ApplyPotionDelay (Player.cs:52508-52543) -------------------------

    #[test]
    fn apply_potion_delay_the_per_kind_rows() {
        let w = crate::test_world_helpers::ground();
        let mut rng = UnifiedRandom::new(0);
        let times = PotionDelayTimes::rebuild(false);
        let rows: [(u16, i32); 5] = [
            (28, 3600),   // the else arm `:52540`
            (227, 2700),  // restoration `:52523`
            (126, 2700),  // bottled water shares the restoration row
            (1912, 2400), // eggnog `:52528` (unscaled)
            (5, 1800),    // mushroom `:52534`
        ];
        for (kind, want) in rows {
            let mut p = Player::spawn(&w);
            let def = registry::get(kind).unwrap();
            apply_potion_delay(&mut p, def, &times, &mut rng, false, false);
            assert_eq!(p.potion_delay, want, "kind {kind}");
            let i = p.buffs.find_buff_index(POTION_SICKNESS).unwrap();
            assert_eq!(p.buffs.buff_time[i], want, "buff 21 rides the delay");
        }
    }

    #[test]
    fn apply_potion_delay_p_stone_scales_the_rows_not_eggnog() {
        let w = crate::test_world_helpers::ground();
        let mut rng = UnifiedRandom::new(0);
        let times = PotionDelayTimes::rebuild(true);
        for (kind, want) in [(28u16, 2700i32), (227, 2025), (5, 1350), (1912, 2400)] {
            let mut p = Player::spawn(&w);
            p.p_stone = true;
            apply_potion_delay(
                &mut p,
                registry::get(kind).unwrap(),
                &times,
                &mut rng,
                false,
                false,
            );
            assert_eq!(p.potion_delay, want, "kind {kind} under pStone");
        }
    }

    #[test]
    fn strange_brew_rolls_the_delay_first_and_scales_it() {
        // Seed 9 (JS-mirror derived): `Next(2400, 4201)` = 3170, then the
        // pStone truncation `(int)(3170f * 0.75f)` = 2377 (`:52514-52518`).
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        let mut rng = UnifiedRandom::new(9);
        let mut twin = UnifiedRandom::new(9);
        let times = PotionDelayTimes::rebuild(false);
        apply_potion_delay(
            &mut p,
            registry::get(3001).unwrap(),
            &times,
            &mut rng,
            false,
            false,
        );
        assert_eq!(p.potion_delay, 3170);
        assert_eq!(p.potion_delay, twin.next_range(2400, 4201));
        assert_eq!(rng, twin, "exactly ONE draw at the delay");
        let i = p.buffs.find_buff_index(POTION_SICKNESS).unwrap();
        assert_eq!(p.buffs.buff_time[i], 3170);
        // pStone: same roll, ×0.75 truncated.
        let mut q = Player::spawn(&w);
        q.p_stone = true;
        let mut rng2 = UnifiedRandom::new(9);
        apply_potion_delay(
            &mut q,
            registry::get(3001).unwrap(),
            &times,
            &mut rng2,
            false,
            false,
        );
        assert_eq!(q.potion_delay, 2377);
    }

    // ---- ApplyLifeAndOrMana (Player.cs:52545-52612) -----------------------

    #[test]
    fn flat_heal_clamps_and_spawns_the_heal_text_amount() {
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.hp = 90;
        let mut rng = UnifiedRandom::new(0);
        let (got, mana_text) = apply_life_and_or_mana(&mut p, registry::get(188).unwrap(), &mut rng);
        assert_eq!(got, Some(100), "the TEXT keeps the raw num (`:52590`)");
        assert_eq!(mana_text, None, "a life-only potion has no ManaEffect");
        assert_eq!(p.hp, 100, "the life clamps at statLifeMax2 (`:52580`)");
        assert!(p.buffs.find_buff_index(MANA_SICKNESS).is_none());
        assert_eq!(rng, UnifiedRandom::new(0), "a flat heal draws NOTHING");
    }

    #[test]
    fn mana_potion_restores_clamps_and_grants_buff_94() {
        // The Lesser Mana Potion 110 (`Item.cs:2465-2474`): healMana 50,
        // NOT potion-flagged. `:52578-52597`.
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.mana = 0;
        p.mana_max = 200;
        let mut rng = UnifiedRandom::new(0);
        let (got, mana_text) = apply_life_and_or_mana(&mut p, registry::get(110).unwrap(), &mut rng);
        assert_eq!(got, None, "healLife 0 -> no HealLife text");
        assert_eq!(p.mana, 50);
        assert_eq!(p.mana_potion_delay, 0, "`:52596` (ManaPotionDelay off)");
        let i = p
            .buffs
            .find_buff_index(MANA_SICKNESS)
            .expect("buff 94, NOT 89");
        assert_eq!(p.buffs.buff_time[i], MANA_SICK_TIME);
        assert_eq!(mana_text, Some(50), "the inline ManaEffect amount (`:52610`)");
        assert_eq!(p.take_mana_effect(), None, "no next-tick queue on the drink path");
        assert_eq!(p.potion_delay, 0, "no Potion Sickness from a mana potion");
        // The clamp arm (`:52584-52587`).
        let mut q = Player::spawn(&w);
        q.mana = 190;
        q.mana_max = 200;
        apply_life_and_or_mana(&mut q, registry::get(110).unwrap(), &mut rng);
        assert_eq!(q.mana, 200);
    }

    #[test]
    fn strange_brew_heal_roll_then_iframe_roll_in_order() {
        // Seed 9: delay 3170 (consumed by ApplyPotionDelay first), then
        // `Next(70, 121)` = 93 and `NextFloat()` = 0.0589 <= 0.1 -> 240
        // i-frames (`:52553-52573`). RNG ORDER: heal roll BEFORE the float.
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.hp = 10;
        p.max_hp = 400; // headroom: the rolled heal must not clamp
        // `Player.cs:18489` — ResetEffects derives `statLifeMax2 = statLifeMax`
        // each tick; the headless rig bypasses it, so mirror it or the heal
        // clamps through the field's 100 default.
        p.stat_life_max2 = p.max_hp;
        let mut rng = UnifiedRandom::new(9);
        let mut twin = UnifiedRandom::new(9);
        let times = PotionDelayTimes::rebuild(false);
        apply_potion_delay(
            &mut p,
            registry::get(3001).unwrap(),
            &times,
            &mut rng,
            false,
            false,
        );
        let (got, _mana_text) = apply_life_and_or_mana(&mut p, registry::get(3001).unwrap(), &mut rng);
        assert_eq!(got, Some(93));
        assert_eq!(p.hp, 103);
        assert_eq!(twin.next_range(2400, 4201), 3170);
        assert_eq!(twin.next_range(70, 121), 93);
        let f = twin.next_float();
        assert!(f <= 0.1, "the fixture seed rolls the 240 arm, got {f}");
        assert_eq!(rng, twin, "delay -> heal -> float, exactly three draws");
        assert!(p.immune);
        assert_eq!(p.immune_time, 240);
    }

    #[test]
    fn strange_brew_iframe_table_arms() {
        // Seeds 1/2/3 (exact-stream derived, gate V4 re-pin — the original
        // JS-mirror values 0.166/0.467/0.865 mis-modelled the subtractive
        // index pair): after the heal roll `Next(70,121)`, the floats are
        // 0.11074 / 0.40416 / 0.69758 -> the 120 / 60 / none arms
        // (`:52558-52569`).
        let w = crate::test_world_helpers::ground();
        for (seed, want) in [(1i32, 120i32), (2, 60), (3, 0)] {
            let mut p = Player::spawn(&w);
            let mut rng = UnifiedRandom::new(seed);
            apply_life_and_or_mana(&mut p, registry::get(3001).unwrap(), &mut rng);
            if want > 0 {
                assert_eq!(p.immune_time, want, "seed {seed}");
                assert!(p.immune);
            } else {
                assert!(!p.immune, "seed {seed}: >0.6 grants no i-frames");
            }
        }
    }

    // ---- the sickness arms + the pStone rescale ---------------------------

    #[test]
    fn mana_sickness_arm_assigns_the_quarter_scale_reduction() {
        // `:10399-10401`: `0.25f * buffTime / 300`.
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        apply_mana_sickness_arm(&mut p, 300);
        assert!(p.mana_sick);
        assert!((p.mana_sick_reduction - 0.25).abs() < 1e-6);
        apply_mana_sickness_arm(&mut p, 150);
        assert!((p.mana_sick_reduction - 0.125).abs() < 1e-6);
    }

    #[test]
    fn magic_damage_tail_multiplies_the_sickness_and_heat() {
        // `:26082-26089` (the i19 fold's consumer; exported here).
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.magic_damage = 1.2;
        p.mana_sick = true;
        p.mana_sick_reduction = 0.25;
        apply_magic_damage_sickness_tail(&mut p);
        assert!((p.magic_damage - 0.9).abs() < 1e-6, "1.2 * 0.75");
        // manaHeat stays 1 on the use path (no ApplyManaPotionManaHeat caller).
        assert_eq!(p.mana_heat, 1.0);
    }

    #[test]
    fn adjust_remaining_potion_sickness_rescales_both_directions() {
        // `:29178-29191`: pStone ? t*0.75 : t/0.75, truncated.
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.buffs.add_buff(POTION_SICKNESS, 3600);
        p.p_stone = true;
        adjust_remaining_potion_sickness(&mut p);
        let i = p.buffs.find_buff_index(POTION_SICKNESS).unwrap();
        assert_eq!(p.buffs.buff_time[i], 2700);
        p.p_stone = false;
        adjust_remaining_potion_sickness(&mut p);
        let i = p.buffs.find_buff_index(POTION_SICKNESS).unwrap();
        assert_eq!(p.buffs.buff_time[i], 3600);
        // No buff: a quiet no-op.
        let mut q = Player::spawn(&w);
        adjust_remaining_potion_sickness(&mut q);
    }

    #[test]
    fn the_stone_family_grants_p_stone_and_a_change_rescales_the_live_buff() {
        // 535 (`:15675-15678`), 860 (`:15251-15254`), 6185 (`:14708-14712`).
        for kind in [535u16, 860, 6185] {
            let p = player_with(kind);
            assert!(p.p_stone, "kind {kind} arms pStone");
        }
        // Equip mid-sickness: the `:25821-25824` change hook rescales the
        // live buff-21 timer. Tick order: the buff decrements FIRST
        // (`update_buffs_tick`), the scan mirrors it, then the post-equip
        // adjust reads the decremented value — 3600 -> 3599 (tick 1) ->
        // 3598 (tick 2's decrement) -> `(int)(3598f * 0.75f)` = 2698.
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.buffs.add_buff(POTION_SICKNESS, 3600);
        p.update(&w, PlayerInput::default()); // tick: 3599, no pStone
        assert_eq!(p.potion_delay, 3599, "the buff-21 mirror (`:11796`)");
        p.equipped[3] = 535;
        p.update(&w, PlayerInput::default());
        let i = p.buffs.find_buff_index(POTION_SICKNESS).unwrap();
        assert_eq!(p.buffs.buff_time[i], 2698, "(int)(3598f * 0.75f)");
        // Unequip: ÷0.75 truncation (2697 after tick 3's decrement -> 3596).
        p.equipped[3] = 0;
        p.update(&w, PlayerInput::default());
        let i = p.buffs.find_buff_index(POTION_SICKNESS).unwrap();
        assert_eq!(p.buffs.buff_time[i], 3596, "(int)(2697f / 0.75f)");
    }

    #[test]
    fn the_buff_94_scan_arms_the_sickness_and_the_reset_clears_it() {
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.buffs.add_buff(MANA_SICKNESS, 300);
        p.update(&w, PlayerInput::default());
        assert!(p.mana_sick);
        // buffTime decremented to 299 before the scan read it.
        assert!((p.mana_sick_reduction - 0.25 * 299.0 / 300.0).abs() < 1e-5);
        // Expiry tick: the decremented slot still runs its arm with time 0
        // (`Player.cs:9946-9949`, `:10393-10401`), so the flag is set with a
        // zero reduction this tick and drops on the next one.
        let i = p.buffs.find_buff_index(MANA_SICKNESS).unwrap();
        p.buffs.buff_time[i] = 1;
        p.update(&w, PlayerInput::default());
        assert!(p.mana_sick, "the expiry tick still runs the 94 arm");
        assert_eq!(p.mana_sick_reduction, 0.0, "0.25 * 0 / 300");
    }

    #[test]
    fn the_dead_tick_zeroes_both_sickness_clocks() {
        // `Player.UpdateDead` `:17119-17120`.
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.potion_delay = 1234;
        p.mana_potion_delay = 42;
        p.update_dead(false, false, false, false, false);
        assert_eq!((p.potion_delay, p.mana_potion_delay), (0, 0));
    }

    // ---- the can-use gate --------------------------------------------------

    #[test]
    fn potion_use_blocked_reads_the_clock_not_the_buff_slot() {
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        let heal = registry::get(188).unwrap();
        let buff = registry::get(292).unwrap();
        assert!(!potion_use_blocked(&p, heal));
        p.potion_delay = 1;
        assert!(potion_use_blocked(&p, heal), "`:52878-52881`");
        assert!(
            !potion_use_blocked(&p, buff),
            "buff potions are NOT potion-flagged"
        );
    }

    // ---- the ItemCheck drink seam (use_potion_item) ------------------------

    #[test]
    fn use_healing_potion_heals_grants_sickness_and_consumes_one() {
        let mut app = drink_app();
        app.inventory[0] = slot(188, 3);
        app.selected = 0;
        app.player.as_mut().unwrap().hp = 50;
        let held = app.inventory[0];
        assert!(use_potion_item(&mut app, held));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.hp, 100);
        assert_eq!(p.potion_delay, 3600);
        let i = p.buffs.find_buff_index(POTION_SICKNESS).unwrap();
        assert_eq!(p.buffs.buff_time[i], 3600);
        assert_eq!(app.inventory[0].count, 2);
        assert!(app.swing > 0.0, "the swing seam armed");
        assert_eq!(
            (app.swing * 60.0).round() as i32,
            16,
            "ApplyItemAnimation 17 - same-tick itemAnimation-- (`:43224`)"
        );
        assert_eq!(
            app.attack_cd, 0.0,
            "StartActualUse zeroes attackCD (`:52402`); drinks never re-arm it"
        );
        assert_eq!(
            (app.item_time * 60.0).round() as i32,
            17,
            "ApplyItemTime -> SetItemTime(useTime) (`:43280`, `:4404-4407`)"
        );
        assert_eq!((app.item_time_max * 60.0).round() as i32, 17);
        // The HealLife text spawned (silent listener: no pitch draw; the
        // folded press-tick mouth particle (`:43260-43261`) draws its 11,
        // then the text's 2 jitters — see `replay_mouth_particles`).
        let t = app.combat_texts.iter().find(|t| t.active).expect("heal text");
        assert_eq!(t.color, crate::combat_text::HEAL_LIFE);
        assert_eq!(t.text, "100");
        let mut twin = UnifiedRandom::new(0);
        replay_mouth_particles(&mut twin, 0, drink_row_len(188));
        twin.next_range(-10, 11);
        twin.next_range(-21, 22);
        assert_eq!(*app.rngs.stream(crate::app::RngKey::UpdatePlayers), twin);
    }

    /// `ApplyLifeAndOrMana` ManaV2 `UndoSlowMagicUse` arm (`Player.cs:52606-
    /// 52609`) runs before the inline `ManaEffect` text (`:52610`) whenever
    /// `healMana > 0` (`:52592-52595`). Every drink path - ItemCheck,
    /// QuickHeal (`:5516`) and QuickMana (`:5613`) - shares this arm; a
    /// mana-0 heal potion leaves the slow-cast timers untouched. No retail
    /// row carries both healLife and healMana, so the unit witness drives the
    /// shared helper directly with the mana amount.
    #[test]
    fn undo_slow_magic_use_for_mana_shrinks_timers_only_when_mana_restored() {
        let mut app = drink_app();
        app.swing = 25.0 / 60.0;
        app.swing_max = 25.0 / 60.0;
        app.item_time = 25.0 / 60.0;
        app.item_time_max = 25.0 / 60.0;
        app.player.as_mut().unwrap().slow_magic_use = true;
        // healMana 0 -> no arm.
        undo_slow_magic_use_for_mana(&mut app, 0);
        assert!((app.swing - 25.0 / 60.0).abs() < 1e-6, "no mana, no shrink");
        assert!(app.player.as_ref().unwrap().slow_magic_use);
        // healMana > 0 -> the `:52606-52609` arm fires (25 -> 10 ticks).
        undo_slow_magic_use_for_mana(&mut app, 50);
        let tick = 1.0 / 60.0;
        assert_eq!((app.swing / tick).round() as i32, 10);
        assert_eq!((app.swing_max / tick).round() as i32, 10);
        assert_eq!((app.item_time_max / tick).round() as i32, 10);
        assert_eq!((app.item_time / tick).round() as i32, 10);
        assert!(!app.player.as_ref().unwrap().slow_magic_use);
    }

    /// a08-po01-1 — `ItemCheck_EmitDrinkParticles` (`Player.cs:44161-44178`):
    /// the PRESS tick's emission spawns one type-284 dust near the mouth
    /// (`MouthPosition` + `NextVector2Square(-4, 4)`) with the row's colour
    /// scaled by 0.7 (alpha included), `fadeIn = 0` and the
    /// `(direction*0.1, -0.1)` velocity turned by `-pi/5 * dir` and scaled
    /// 1.3. Seed 0 picks row index 1 (`Next(3) = 1`). `ItemCheck` calls the
    /// emitter on EVERY animation tick while `itemAnimation >= 1`
    /// (`:43261`, `:44163`), so the next swing tick adds a second dust.
    #[test]
    fn the_drink_emits_one_type_284_mouth_particle() {
        let mut app = drink_app();
        app.inventory[0] = slot(188, 3);
        app.selected = 0;
        app.player.as_mut().unwrap().hp = 50;
        let mouth = {
            let p = app.player.as_ref().unwrap();
            mouth_position(p)
        };
        let held = app.inventory[0];
        assert!(use_potion_item(&mut app, held));
        let dust: Vec<_> = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 284)
            .collect();
        assert_eq!(dust.len(), 1, "exactly one mouth particle");
        let d = dust[0];
        assert!(
            (d.position.x - mouth.x).abs() <= 4.0 && (d.position.y - mouth.y).abs() <= 4.0,
            "the jitter stays in the -4..4 mouth square: {:?} vs {mouth:?}",
            d.position
        );
        // `array[Next(3)] * 0.7f` on the 188 row (164,16,47) / (246,34,79) /
        // (255,95,129): the XNA truncating `Color * float`, alpha included.
        assert!(
            [
                Color::new(114, 11, 32, 178),
                Color::new(172, 23, 55, 178),
                Color::new(178, 66, 90, 178),
            ]
            .contains(&d.color),
            "the row colour * 0.7, got {:?}",
            d.color
        );
        assert_eq!(d.fade_in, 0.0, "`:44175` .fadeIn = 0f");
        // `1.3f * (direction*0.1, -0.1).RotatedBy(-pi/5 * dir)`: the
        // rotation preserves the length, so |v| = 1.3 * sqrt(0.02).
        let speed = (d.velocity.x * d.velocity.x + d.velocity.y * d.velocity.y).sqrt();
        assert!(
            (speed - 1.3 * (0.02f32).sqrt()).abs() < 1e-4,
            "drink velocity magnitude {speed}"
        );
        // `:43260-43261` runs every ItemCheck tick while `itemAnimation >= 1`:
        // the next swing tick (16 -> 15) emits a second type-284 dust.
        assert_eq!(crate::life_fruit::ticks_of(app.swing), 16);
        app.swing = (app.swing - 1.0 / 60.0).max(0.0);
        let def = registry::get(188).unwrap();
        emit_food_particles(&mut app, def);
        emit_drink_particles(&mut app, def);
        let after = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 284)
            .count();
        assert_eq!(after, 2, "one more dust on the next animation tick");
    }

    /// a08-po01-1 — `ItemCheck_EmitFoodParticles` (`Player.cs:44142-44159`):
    /// a strict 1/2 gate, then one type-284 dust in the row's RAW colour (no
    /// 0.7 scale) with the `(direction, -0.8)` velocity turned by
    /// `pi/5 * dir` and scaled 1.3. Seed 0 passes the gate (and row 357's
    /// two colours are the only legal picks).
    #[test]
    fn the_food_emitter_gates_on_one_half_and_spawns_the_row_colour() {
        let mut app = drink_app();
        // The `ItemCheck` arm sets the animation; `:44144` needs >= 1 after
        // the `:43224` decrement (every food row is a 17-tick use).
        app.swing_max = 17.0 / 60.0;
        app.swing = app.swing_max;
        let def = registry::get(357).expect("the food row exists");
        emit_food_particles(&mut app, def);
        let dust: Vec<_> = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 284)
            .collect();
        assert_eq!(dust.len(), 1, "seed 0 passes the Next(2) gate");
        let d = dust[0];
        assert!(
            [
                Color::new(253, 209, 77, 255),
                Color::new(253, 178, 78, 255),
            ]
            .contains(&d.color),
            "the raw food row colour, got {:?}",
            d.color
        );
        // `1.3f * (direction, -0.8).RotatedBy(pi/5 * dir)`:
        // |v| = 1.3 * sqrt(1 + 0.64).
        let speed = (d.velocity.x * d.velocity.x + d.velocity.y * d.velocity.y).sqrt();
        assert!(
            (speed - 1.3 * (1.64f32).sqrt()).abs() < 1e-4,
            "food velocity magnitude {speed}"
        );
    }

    /// c1496 — the `* 0.5f` / `* 0.3f` rows of `ItemID.Sets.FoodParticleColors` /
    /// `DrinkParticleColors` bake the XNA `Color * float` scale into ALL FOUR
    /// channels: `Color * float` is `new Color((int)(c.R * scale), ..., (int)(c.A
    /// * scale))`, so alpha 255 * 0.5f = 127 and 255 * 0.3f = 76
    /// (`ItemID.cs:385-386` 4023, `:965-967` 353, `:973` 2266, `:975-976` 4018).
    /// The RGB truncations are pinned alongside the alpha.
    #[test]
    fn food_and_drink_scaled_particle_rows_bake_the_alpha() {
        assert_eq!(
            particle_colors(FOOD_PARTICLE_COLORS, 4023),
            &[Color::new(94, 0, 53, 127), Color::new(61, 0, 28, 127)],
            "4023: (189,0,107)*0.5f / (123,0,57)*0.5f, alpha 127.5 -> 127"
        );
        assert_eq!(
            particle_colors(DRINK_PARTICLE_COLORS, 353),
            &[
                Color::new(102, 76, 1, 127),
                Color::new(120, 104, 44, 127),
                Color::new(125, 121, 107, 127),
            ],
            "353: the *0.5f row, alpha 127"
        );
        assert_eq!(
            particle_colors(DRINK_PARTICLE_COLORS, 2266),
            &[Color::new(69, 69, 65, 76)],
            "2266: (233,233,218)*0.3f, alpha 255*0.3f = 76.5 -> 76"
        );
        assert_eq!(
            particle_colors(DRINK_PARTICLE_COLORS, 4018),
            &[Color::new(107, 85, 52, 127), Color::new(90, 66, 36, 127)],
            "4018: the *0.5f pair, alpha 127"
        );
        // The drink emitter's `* 0.7f` (`:44175`) then truncates the ALREADY
        // baked 127 alpha: 127 * 0.7f = 88.9 -> 88 (`Color * float`).
        let base = particle_colors(DRINK_PARTICLE_COLORS, 353)[0];
        assert_eq!(
            (base.a as f32 * 0.7) as u8,
            88,
            "the emission alpha after the 0.7f scale"
        );
    }

    /// `Player.MouthPosition` (`Player.cs:4172`): passes `addGfxOffY: false`,
    /// so `RotatedRelativePoint(MountedCenter, false, false)` does NOT add the
    /// `gfxOffY` to the mouth vector (the pivot still carries it, `:4221`).
    /// With `fullRotation == 0` the rotation drops out, so the mouth is
    /// exactly `MountedCenter + (direction*8, -4)` even with a nonzero
    /// `gfx_off_y`.
    #[test]
    fn mouth_position_matches_mouthposition_with_add_gfx_off_y_false() {
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.gfx_off_y = 17.0;
        p.full_rotation = 0.0;
        let (mcx, mcy) = p.mounted_center();
        let got = mouth_position(&p);
        assert!((got.x - (mcx + p.facing as f32 * 8.0)).abs() < 1e-4);
        assert!((got.y - (mcy - 4.0)).abs() < 1e-4, "no gfxOffY added: {got:?}");
    }

    /// `Player.MouthPosition` (`Player.cs:4163-4170`): the active mount's
    /// delegate overrides the default arm — Wolf (52) `(dir*22, -6)` and
    /// Velociraptor (54) `(dir*24, -12)` (`DelegateMethods.cs:203-215`).
    #[test]
    fn mouth_position_uses_the_wolf_and_velociraptor_mount_overrides() {
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        assert!(p.set_mount(52, false), "the Wolf mount mounts");
        p.full_rotation = 0.0;
        let (mcx, mcy) = p.mounted_center();
        let got = mouth_position(&p);
        assert!((got.x - (mcx + p.facing as f32 * 22.0)).abs() < 1e-4, "{got:?}");
        assert!((got.y - (mcy - 6.0)).abs() < 1e-4, "Wolf spin (dir*22, -6): {got:?}");
        assert!(p.set_mount(54, false), "the Velociraptor mount mounts");
        p.full_rotation = 0.0;
        let (mcx, mcy) = p.mounted_center();
        let got = mouth_position(&p);
        assert!((got.x - (mcx + p.facing as f32 * 24.0)).abs() < 1e-4, "{got:?}");
        assert!(
            (got.y - (mcy - 12.0)).abs() < 1e-4,
            "Velociraptor spin (dir*24, -12): {got:?}"
        );
    }

    #[test]
    fn use_is_blocked_while_the_sickness_clock_runs() {
        let mut app = drink_app();
        app.inventory[0] = slot(188, 3);
        app.selected = 0;
        app.player.as_mut().unwrap().hp = 50;
        app.player.as_mut().unwrap().potion_delay = 100;
        let held = app.inventory[0];
        assert!(!use_potion_item(&mut app, held));
        assert_eq!(app.player.as_ref().unwrap().hp, 50);
        assert_eq!(app.inventory[0].count, 3, "no consume on a refused use");
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            UnifiedRandom::new(0),
            "a refused use draws nothing"
        );
    }

    #[test]
    fn buff_potions_grant_their_buff_and_drink_through_sickness() {
        // Ironskin 292: buffType 5, buffTime 28800 (`Item.cs:4281-4292`),
        // NOT potion-flagged — the sickness clock does not gate it.
        let mut app = drink_app();
        app.inventory[0] = slot(292, 2);
        app.selected = 0;
        app.player.as_mut().unwrap().potion_delay = 3000;
        let held = app.inventory[0];
        assert!(use_potion_item(&mut app, held));
        let p = app.player.as_ref().unwrap();
        let i = p.buffs.find_buff_index(5).expect("Ironskin granted");
        assert_eq!(p.buffs.buff_time[i], 28800, "the row's buffTime verbatim");
        assert_eq!(p.potion_delay, 3000, "no NEW sickness from a buff potion");
        assert_eq!(app.inventory[0].count, 1);
    }

    /// W4-e26 — the Luck Potion factor end to end: the three items
    /// (`Item.cs:31947-31979` — 4477/4478/4479, buff 257 at
    /// 18000/36000/54000) drink through the shared seam, the `UpdateBuffs`
    /// arm (`Player.cs:10360-10376`) tiers by REMAINING time (>36000 → 3,
    /// >18000 → 2, else 1), and `RecalculateLuck` weights the tier ×0.1
    /// (`:29383`). No new RNG draws — the buff grant itself is draw-free.
    #[test]
    fn w4_e26_the_luck_potions_feed_the_tiered_luck_factor() {
        for (kind, time, tier) in [(4477u16, 18000i32, 1u8), (4478, 36000, 2), (4479, 54000, 3)] {
            let mut app = drink_app();
            app.inventory[0] = slot(kind, 2);
            app.selected = 0;
            let held = app.inventory[0];
            assert!(use_potion_item(&mut app, held), "{kind} drinks");
            let p = app.player.as_ref().unwrap();
            let i = p.buffs.find_buff_index(257).expect("Lucky granted");
            assert_eq!(p.buffs.buff_time[i], time, "{kind}'s buffTime verbatim");
            assert_eq!(p.potion_delay, 0, "not potion-flagged, no sickness");
            // One player tick derives the tier + recalculates.
            let w = app.world.clone();
            let p = app.player.as_mut().unwrap();
            p.update(&w, PlayerInput::default());
            assert_eq!(p.luck_state.luck_potion, tier, "{kind} tiers to {tier}");
            let want = tier as f32 * 0.1;
            assert!(
                (p.luck() - want).abs() < 1e-6,
                "{kind}: luck {} vs {want}",
                p.luck()
            );
        }
        // The strict `>` boundaries (`:10364`/`:10368`): exactly 36000
        // tiers 2, exactly 18000 tiers 1 — the C# tests are strict. The
        // timer head (`:9940-9949`) decrements BEFORE the effect chain
        // reads, so seed time+1 to probe the exact boundary value.
        let w = crate::test_world_helpers::ground();
        for (time, tier) in [(36001, 3u8), (36000, 2), (18001, 2), (18000, 1), (60, 1)] {
            let mut p = Player::spawn(&w);
            p.buffs.add_buff(257, time + 1);
            p.update(&w, PlayerInput::default());
            assert_eq!(p.luck_state.luck_potion, tier, "remaining {time}");
        }
        // Expiry: `ResetEffects` zeroes `luckPotion` (`:18915`) and the
        // gone buff grants no tier — the factor drops to 0 next tick.
        let mut p = Player::spawn(&w);
        p.buffs.add_buff(257, 54000);
        p.update(&w, PlayerInput::default());
        assert_eq!(p.luck_state.luck_potion, 3);
        let i = p.buffs.find_buff_index(257).unwrap();
        p.buffs.buff_time[i] = 0;
        p.buffs.buff_type[i] = 0;
        p.update(&w, PlayerInput::default());
        assert_eq!(p.luck_state.luck_potion, 0, "expiry clears the tier");
        assert_eq!(p.luck(), 0.0);
    }

    #[test]
    fn use_mana_potion_grants_94_and_spawns_the_mana_text() {
        let mut app = drink_app();
        app.inventory[0] = slot(110, 2);
        app.selected = 0;
        let p = app.player.as_mut().unwrap();
        p.mana = 0;
        p.mana_max = 200;
        let held = app.inventory[0];
        assert!(use_potion_item(&mut app, held));
        assert_eq!(app.player.as_ref().unwrap().mana, 50);
        assert!(app
            .player
            .as_ref()
            .unwrap()
            .buffs
            .find_buff_index(MANA_SICKNESS)
            .is_some());
        // `:52610`: the HealMana text spawns INLINE on the drink tick.
        let spawned = app
            .combat_texts
            .iter()
            .find(|t| t.active && t.color == crate::combat_text::HEAL_MANA)
            .expect("the HealMana combat text");
        assert_eq!(spawned.text, "50");
        assert_eq!(
            app.player.as_mut().unwrap().take_mana_effect(),
            None,
            "no next-tick queue"
        );
        assert_eq!(app.player.as_ref().unwrap().potion_delay, 0);
        assert_eq!(app.inventory[0].count, 1);
    }

    #[test]
    fn the_last_potion_turns_the_slot_to_air() {
        let mut app = drink_app();
        app.inventory[0] = slot(188, 1);
        app.selected = 0;
        app.player.as_mut().unwrap().hp = 50;
        let held = app.inventory[0];
        assert!(use_potion_item(&mut app, held));
        // `:43728-43735`: the consume decrements the stack and arms
        // `itemTime = itemAnimation`; the 0-stack slot stays `IsAir`
        // (`Item.cs:379-389`) with its type through the swing — `TurnToAir`
        // runs only at the `itemAnimation == 0` head (`:43234-43238`).
        assert_eq!(app.inventory[0].kind, 188, "type kept through the swing");
        assert_eq!(app.inventory[0].count, 0);
        assert_eq!(
            (app.item_time * 60.0).round() as i32,
            (app.swing * 60.0).round() as i32,
            "`itemTime = itemAnimation` (`:43734`), not useTime"
        );
        assert_eq!((app.swing * 60.0).round() as i32, 16);
        // Mid-swing: the head tick leaves the 0-stack slot alone.
        app.swing = (app.swing - 1.0 / 60.0).max(0.0);
        potion_item_check_tick(&mut app);
        assert_eq!(app.inventory[0].kind, 188, "still mid-swing");
        // Walk the remaining animation ticks: the head TurnToAir fires when
        // `itemAnimation` reaches 0.
        while app.swing > 0.0 {
            app.swing = (app.swing - 1.0 / 60.0).max(0.0);
            potion_item_check_tick(&mut app);
        }
        assert_eq!(app.inventory[0], crate::item::EMPTY_SLOT);
    }

    #[test]
    fn strange_brew_use_draws_delay_pitch_particles_heal_float_jitter_in_order() {
        // AUDIBLE listener pinned on the player: the Item3 pitch draw
        // `Next(-6,7)` sits BETWEEN the delay roll and the press-tick mouth
        // particle (`Player.cs:43168` -> `:52514` -> `:52420` ->
        // `LegacySoundPlayer.cs:632` -> `:43261` -> `:43279`). Seed 0
        // (mirror-derived): delay 3707, pitch 4, the drink emitter's 11
        // draws (row 3001), heal 93, i-frame float 0.982 (NO arm), jitters
        // -10 / 16.
        let mut app = drink_app();
        let (px, py) = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (px, py),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app.inventory[0] = slot(3001, 2);
        app.selected = 0;
        let p = app.player.as_mut().unwrap();
        p.hp = 10;
        p.max_hp = 400; // headroom: the rolled heal must not clamp
        // `Player.cs:18489` — the ResetEffects mirror (see the seed-9 test).
        p.stat_life_max2 = p.max_hp;
        let held = app.inventory[0];
        assert!(use_potion_item(&mut app, held));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.potion_delay, 3707);
        assert_eq!(p.hp, 103, "10 + the rolled 93");
        assert_eq!(p.immune_time, 0, "0.982 > 0.6 grants no i-frames");
        assert!(!p.immune);
        let mut twin = UnifiedRandom::new(0);
        assert_eq!(twin.next_range(2400, 4201), 3707);
        assert_eq!(twin.next_range(-6, 7), 4);
        replay_mouth_particles(&mut twin, 0, drink_row_len(3001));
        assert_eq!(twin.next_range(70, 121), 93);
        let f = twin.next_float();
        assert!(f > 0.6, "the particle draws move the heal float past 0.6: {f}");
        assert_eq!(twin.next_range(-10, 11), -10);
        assert_eq!(twin.next_range(-21, 22), 16);
        assert_eq!(*app.rngs.stream(crate::app::RngKey::UpdatePlayers), twin);
    }

    #[test]
    fn bottled_water_while_drowning_completes_the_achievement() {
        // `:43281-43284` -> HandleSpecialEvent(25) -> the "Use" flag
        // (`AchievementsHelper.cs:370-372`).
        let mut app = drink_app();
        app.inventory[0] = slot(126, 2);
        app.selected = 0;
        let p = app.player.as_mut().unwrap();
        p.hp = 50;
        p.breath = 0;
        let held = app.inventory[0];
        assert!(use_potion_item(&mut app, held));
        // The "Use" flag is shared (`AchievementsHelper.cs:368-371`'s
        // GetCondition(row, "Use")) — several rows complete; the pin is the
        // drowning row's membership, not an exclusive queue.
        let events = app.achievements.take_completed_events();
        assert!(
            events.contains(&"DRINK_BOTTLED_WATER_WHILE_DROWNING"),
            "the drowning row completed: {events:?}"
        );
        // Breath > 0: no event.
        let mut app2 = drink_app();
        app2.inventory[0] = slot(126, 2);
        app2.selected = 0;
        app2.player.as_mut().unwrap().hp = 50;
        let held2 = app2.inventory[0];
        assert!(use_potion_item(&mut app2, held2));
        assert!(app2.achievements.take_completed_events().is_empty());
    }

    #[test]
    fn the_cursed_buff_refuses_the_drink() {
        let mut app = drink_app();
        app.inventory[0] = slot(188, 2);
        app.selected = 0;
        app.player.as_mut().unwrap().hp = 50;
        {
            // Buff 23's effect arm sets `noItems` + `cursed` (`:11806-11810`).
            let p = app.player.as_mut().unwrap();
            p.buffs.add_buff(23, 600);
            p.no_items = true;
            p.cursed = true;
        }
        let held = app.inventory[0];
        assert!(!use_potion_item(&mut app, held));
        assert_eq!(app.inventory[0].count, 2);
    }

    // ---- QuickHeal_GetItemToUse (Player.cs:5544-5591) ----------------------

    #[test]
    fn quick_heal_chooser_prefers_the_smallest_overheal() {
        let mut app = drink_app();
        let p = app.player.as_mut().unwrap();
        p.max_hp = 400;
        // `Player.cs:18489` — ResetEffects sets `statLifeMax2 = statLifeMax`;
        // the headless rig bypasses it (the chooser reads `stat_life_max2`).
        p.stat_life_max2 = p.max_hp;
        p.hp = 300; // missing 100
        app.inventory[0] = slot(28, 1); // 50 -> -50
        app.inventory[1] = slot(227, 1); // 90 -> -10 (+30 grace -> 0)
        app.inventory[2] = slot(499, 1); // 150 -> +50
        let loc = quick_heal_get_item_to_use(&app).expect("a potion found");
        assert_eq!(loc, QuickSlot::Inventory(1), "the 227 grace wins at 0");
    }

    #[test]
    fn quick_heal_chooser_falls_back_to_the_largest_underheal() {
        let mut app = drink_app();
        let p = app.player.as_mut().unwrap();
        p.max_hp = 400;
        // `Player.cs:18489` — the ResetEffects mirror (see the
        // smallest-overheal test).
        p.stat_life_max2 = p.max_hp;
        p.hp = 100; // missing 300 — nothing covers it
        app.inventory[0] = slot(28, 1); // -250
        app.inventory[1] = slot(188, 1); // -200
        app.inventory[2] = slot(499, 1); // -150
        let loc = quick_heal_get_item_to_use(&app).expect("a potion found");
        assert_eq!(loc, QuickSlot::Inventory(2), "the largest under-heal");
    }

    #[test]
    fn quick_heal_chooser_scans_the_coin_ammo_rows_and_the_void_bag() {
        let mut app = drink_app();
        let p = app.player.as_mut().unwrap();
        p.hp = 50;
        app.equip.ammo[2] = slot(188, 1);
        // Synthetic scan-order witness: a potion can never sit in an ammo
        // slot in the game (the ammo row admits ammo only), so this arm is
        // unreachable via the UI — it still pins the `inventory[0..58]` loop
        // (`:5549-5552`) covering the ammo row. The REACHABLE positives are
        // the void-bag cases below.
        assert_eq!(
            quick_heal_get_item_to_use(&app),
            Some(QuickSlot::Ammo(2)),
            "the 58-slot loop must still span the ammo row (unreachable via UI)"
        );
        // The void bag only when enabled (`useVoidBag`, `:23341-23351`).
        let mut app2 = drink_app();
        let p2 = app2.player.as_mut().unwrap();
        p2.hp = 50;
        p2.banks[3][7] = slot(188, 1);
        assert_eq!(quick_heal_get_item_to_use(&app2), None, "bag disabled");
        app2.player.as_mut().unwrap().void_vault_enabled = true;
        assert_eq!(
            quick_heal_get_item_to_use(&app2),
            Some(QuickSlot::VoidBag(7))
        );
    }

    #[test]
    fn quick_heal_drinks_the_chosen_potion_and_consumes_it() {
        let mut app = drink_app();
        app.player.as_mut().unwrap().hp = 50;
        app.inventory[3] = slot(227, 2);
        assert!(quick_heal(&mut app));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.hp, 100, "50 + 90 clamped");
        assert_eq!(p.potion_delay, 2700, "the restoration row");
        assert_eq!(app.inventory[3].count, 1);
        // The HealLife text: silent listener, seed-0 jitter (5, 14).
        let t = app.combat_texts.iter().find(|t| t.active).expect("heal text");
        assert_eq!(t.text, "90");
        assert_eq!(t.color, crate::combat_text::HEAL_LIFE);
        // NO swing on the quick path (the C# QuickHeal has no animation).
        assert_eq!(app.swing, 0.0);
    }

    #[test]
    fn quick_heal_gates_full_life_sickness_dead_and_cursed() {
        // Full life (`:5498`).
        let mut app = drink_app();
        app.inventory[0] = slot(188, 1);
        assert!(!quick_heal(&mut app), "hp == max_hp blocks");
        // Sickness.
        let mut app2 = drink_app();
        app2.inventory[0] = slot(188, 1);
        let p = app2.player.as_mut().unwrap();
        p.hp = 50;
        p.potion_delay = 1;
        assert!(!quick_heal(&mut app2));
        // Dead.
        let mut app3 = drink_app();
        app3.inventory[0] = slot(188, 1);
        let p = app3.player.as_mut().unwrap();
        p.hp = 50;
        p.dead = true;
        assert!(!quick_heal(&mut app3));
        // Cursed (buff 23 arms `noItems` + `cursed`, `:11806-11810`).
        let mut app4 = drink_app();
        app4.inventory[0] = slot(188, 1);
        let p = app4.player.as_mut().unwrap();
        p.hp = 50;
        p.buffs.add_buff(23, 600);
        p.no_items = true;
        p.cursed = true;
        assert!(!quick_heal(&mut app4));
        // `noItems` without Cursed (mounts 55/56/61 / Drill mount) blocks the
        // QuickHeal `ItemCheck_TryStartUse` gate (`:52801-52809`).
        let mut app6 = drink_app();
        app6.inventory[0] = slot(188, 1);
        let p = app6.player.as_mut().unwrap();
        p.hp = 50;
        p.no_items = true;
        assert!(!quick_heal(&mut app6));
        // Pending inventory actions: an armed FakeCursorItem (not a held
        // mouseItem) refuses (`Main.cs:43731-43738`; A01-0002).
        let mut app5 = drink_app();
        app5.inventory[0] = slot(188, 1);
        app5.player.as_mut().unwrap().hp = 50;
        app5.fake_cursor.add(99, 1, 0);
        assert!(!quick_heal(&mut app5));
    }

    /// A01-0064: `QuickSlot::slot` is total — a missing player (void bag) or
    /// an out-of-range index returns `None` instead of panicking; `consume`
    /// ignores an invalid location. The C# reads plain array elements
    /// (`Player.cs:5553-5558`) with no null dereference.
    #[test]
    fn a01_0064_quickslot_slot_and_consume_are_total() {
        let mut app = drink_app();
        app.inventory[3] = slot(188, 2);
        assert_eq!(QuickSlot::Inventory(3).slot(&app), Some(app.inventory[3]));
        assert_eq!(QuickSlot::Inventory(app.inventory.len()).slot(&app), None);
        assert_eq!(QuickSlot::Coin(app.equip.coins.len()).slot(&app), None);
        assert_eq!(QuickSlot::Ammo(app.equip.ammo.len()).slot(&app), None);
        let bag_len = app.player.as_ref().unwrap().banks[3].len();
        assert_eq!(QuickSlot::VoidBag(bag_len).slot(&app), None);
        // Missing player: the void-bag arm yields None, not an unwrap panic.
        let mut no_player = drink_app();
        no_player.player = None;
        assert_eq!(QuickSlot::VoidBag(0).slot(&no_player), None);
        QuickSlot::VoidBag(0).consume(&mut no_player);
        // Out-of-range consume touches nothing.
        let before = app.inventory[0];
        QuickSlot::Inventory(app.inventory.len()).consume(&mut app);
        QuickSlot::Coin(app.equip.coins.len()).consume(&mut app);
        QuickSlot::Ammo(app.equip.ammo.len()).consume(&mut app);
        QuickSlot::VoidBag(bag_len).consume(&mut app);
        assert_eq!(app.inventory[0], before);
    }

    // ---- QuickMana (Player.cs:5593-5644) -----------------------------------

    #[test]
    fn quick_mana_chooser_takes_the_first_heal_mana_item() {
        let mut app = drink_app();
        app.inventory[5] = slot(110, 1);
        app.inventory[2] = slot(189, 1);
        assert_eq!(
            quick_mana_get_item_to_use(&app),
            Some(QuickSlot::Inventory(2)),
            "slot order, no best-fit"
        );
        // While sick, potion-flagged healMana items are skipped (`:5628`) —
        // the mana potions are not potion-flagged, so they stay eligible.
        app.player.as_mut().unwrap().potion_delay = 100;
        assert_eq!(
            quick_mana_get_item_to_use(&app),
            Some(QuickSlot::Inventory(2))
        );
    }

    #[test]
    fn quick_mana_drinks_at_full_mana_under_the_shipped_mana_v2() {
        // `:5595`: `!ManaV2 && statMana == statManaMax2` — ManaV2 TRUE
        // (`Testing/DebugOptions.cs:26`), so the full-mana arm does NOT block.
        let mut app = drink_app();
        app.inventory[0] = slot(110, 2);
        let p = app.player.as_mut().unwrap();
        p.mana = p.mana_max; // full bar
        assert!(quick_mana(&mut app), "the V2 build drinks at full mana");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, p.mana_max, "the clamp keeps the bar full");
        assert!(p.buffs.find_buff_index(MANA_SICKNESS).is_some());
        assert_eq!(app.inventory[0].count, 1, "the stack still drains");
    }

    #[test]
    fn quick_mana_gates_dead_cursed_and_the_mana_potion_delay() {
        let mut app = drink_app();
        app.inventory[0] = slot(110, 1);
        app.player.as_mut().unwrap().dead = true;
        assert!(!quick_mana(&mut app));
        let mut app2 = drink_app();
        app2.inventory[0] = slot(110, 1);
        {
            let p = app2.player.as_mut().unwrap();
            p.buffs.add_buff(23, 600);
            p.no_items = true;
            p.cursed = true;
        }
        assert!(!quick_mana(&mut app2));
        // `noItems` without Cursed blocks via `ItemCheck_TryStartUse`
        // (`:52801-52809`).
        let mut app4 = drink_app();
        app4.inventory[0] = slot(110, 1);
        app4.player.as_mut().unwrap().no_items = true;
        assert!(!quick_mana(&mut app4));
        let mut app3 = drink_app();
        app3.inventory[0] = slot(110, 1);
        app3.player.as_mut().unwrap().mana_potion_delay = 1;
        assert!(!quick_mana(&mut app3), "the gate stays for structure");
    }

    // ---- the hunger reset (Player.cs:12157-12226) --------------------------

    #[test]
    fn mushroom_and_eggnog_zero_the_hunger_timers() {
        let w = crate::test_world_helpers::ground();
        for kind in [5u16, 1912] {
            let mut p = Player::spawn(&w);
            p.buffs.add_buff(332, 10000);
            let mut rng = UnifiedRandom::new(0);
            let times = PotionDelayTimes::rebuild(false);
            apply_potion_delay(
                &mut p,
                registry::get(kind).unwrap(),
                &times,
                &mut rng,
                false,
                false,
            );
            // The reset zeroes the live hunger slot; the follow-up
            // UpdateHungerBuffs skips zeroed slots (`:12178-12181`), so no
            // 333 is granted — exactly the C# observable.
            assert!(p.buffs.find_buff_index(332).is_none(), "kind {kind}");
            assert!(p.buffs.find_buff_index(333).is_none());
        }
    }

    // ---- QuickBuff phase 1 (W4-a5, Player.cs:5763-5843) ----

    /// The food floor: a live tier blocks equal/lower foods, only a
    /// strictly higher tier re-feeds (`:5907-5917` num = priority + 1).
    #[test]
    fn quick_buff_food_pick_respects_the_live_tier_floor() {
        let mut app = drink_app();
        // No live food: the highest-priority food wins (4029 Pizza, 207).
        app.inventory[0] = slot(4009, 1); // Apple, 26, 18000
        app.inventory[1] = slot(4029, 1); // Pizza, 207, 28800
        assert_eq!(
            quick_buff_pick_best_food_item(&app),
            Some(QuickSlot::Inventory(1))
        );
        // A live 206 floor = 3: the Pizza (207) still wins.
        app.player.as_mut().unwrap().buffs.add_buff(206, 1000);
        assert_eq!(
            quick_buff_pick_best_food_item(&app),
            Some(QuickSlot::Inventory(1))
        );
        // A live 207 floor = 4: nothing outranks it — no food pick.
        app.player.as_mut().unwrap().buffs.add_buff(207, 1000);
        assert_eq!(quick_buff_pick_best_food_item(&app), None);
    }

    /// Among equal-priority foods the longer buffTime wins (`:5924`).
    #[test]
    fn quick_buff_food_pick_prefers_the_longer_buff_time_at_equal_tier() {
        let mut app = drink_app();
        app.inventory[0] = slot(967, 1); // Marshmallow, 26, 3600
        app.inventory[1] = slot(2425, 1); // Cooked Fish, 26, 28800
        assert_eq!(
            quick_buff_pick_best_food_item(&app),
            Some(QuickSlot::Inventory(1)),
            "28800 > 3600 at the same tier"
        );
    }

    /// The void bag joins the food scan only while enabled (`:5931-5946`).
    #[test]
    fn quick_buff_food_pick_scans_the_void_bag_when_enabled() {
        let mut app = drink_app();
        app.player.as_mut().unwrap().banks[3][2] = slot(4029, 1);
        assert_eq!(quick_buff_pick_best_food_item(&app), None, "bag disabled");
        app.player.as_mut().unwrap().void_vault_enabled = true;
        assert_eq!(
            quick_buff_pick_best_food_item(&app),
            Some(QuickSlot::VoidBag(2))
        );
    }

    /// The ladder grants every distinct buff potion, consumes the stacks,
    /// skips summon staffs, and plays ONE use sound at the tail.
    #[test]
    fn quick_buff_ladder_grants_consumes_and_skips_summons() {
        let mut app = drink_app();
        app.inventory[0] = slot(292, 2); // Ironskin, buff 5, 28800
        app.inventory[1] = slot(290, 1); // Swiftness, buff 3, 28800
        app.inventory[2] = slot(1309, 1); // Slime Staff — summon, skipped
        assert!(quick_buff(&mut app));
        let p = app.player.as_ref().unwrap();
        let i5 = p.buffs.find_buff_index(5).expect("Ironskin granted");
        assert_eq!(p.buffs.buff_time[i5], 28800);
        assert!(p.buffs.find_buff_index(3).is_some(), "Swiftness granted");
        assert!(p.buffs.find_buff_index(64).is_none(), "the summon skipped");
        assert_eq!(app.inventory[0].count, 1);
        assert_eq!(app.inventory[1].count, 0, "TurnToAir at 0");
        assert_eq!(app.inventory[1].kind, 0);
        assert_eq!(app.inventory[2].count, 1, "the staff untouched");
        // No swing on the quick path (the C# QuickBuff has no animation).
        assert_eq!(app.swing, 0.0);
    }

    /// The buffTime 0 → 3600 fallback (`:5782-5786`/`:5847-5851`). No
    /// shipped NON-pet buff item carries buffTime 0 (the fairy/pet rows do,
    /// but `:5876-5879` refuses those), so the fallback's live witness is
    /// the well-fed tier's row value passing through unchanged; the 0-arm
    /// stays cited for structure.
    #[test]
    fn quick_buff_grants_the_row_buff_time_verbatim() {
        let mut app = drink_app();
        app.inventory[0] = slot(291, 1); // Gills, buff 4, 14400 (not 28800)
        assert!(quick_buff(&mut app));
        let p = app.player.as_ref().unwrap();
        let i = p.buffs.find_buff_index(4).expect("the Gills grant");
        assert_eq!(p.buffs.buff_time[i], 14400, "the row value, not 3600");
        assert_eq!(app.inventory[0].count, 0);
    }

    /// The food arm feeds first, then the ladder; the well-fed grant's
    /// IsFedState cleanup keeps only the new tier.
    #[test]
    fn quick_buff_feeds_the_best_food_before_the_buff_ladder() {
        let mut app = drink_app();
        app.inventory[0] = slot(292, 1); // Ironskin
        app.inventory[1] = slot(4029, 1); // Pizza, 207
        assert!(quick_buff(&mut app));
        let p = app.player.as_ref().unwrap();
        assert!(p.buffs.find_buff_index(207).is_some(), "the food fed");
        assert!(p.buffs.find_buff_index(5).is_some(), "the ladder ran too");
        assert_eq!(app.inventory[1].count, 0);
        assert_eq!(app.inventory[0].count, 0);
    }

    /// The gates (`:5765-5775`): dead / cursed / CCed / pending inventory
    /// (an armed fake cursor) / the full buff bar (CountBuffs' leading-run
    /// quirk included).
    #[test]
    fn quick_buff_gates_dead_cursed_cced_cursor_and_the_full_bar() {
        let mut app = drink_app();
        app.inventory[0] = slot(292, 1);
        app.player.as_mut().unwrap().dead = true;
        assert!(!quick_buff(&mut app));
        let mut app2 = drink_app();
        app2.inventory[0] = slot(292, 1);
        {
            let p = app2.player.as_mut().unwrap();
            p.buffs.add_buff(23, 600);
            p.no_items = true;
            p.cursed = true;
        }
        assert!(!quick_buff(&mut app2), "cursed flag blocks (`:5765`)");
        // `noItems` without Cursed blocks through TryStartUse (`:5870` ->
        // `:52801-52809`) on both the ladder and the food arm.
        let mut app2b = drink_app();
        app2b.inventory[0] = slot(292, 1);
        app2b.player.as_mut().unwrap().no_items = true;
        assert!(!quick_buff(&mut app2b), "noItems blocks the ladder");
        let mut app2c = drink_app();
        app2c.inventory[0] = slot(4029, 1); // Pizza, food arm
        app2c.player.as_mut().unwrap().no_items = true;
        assert!(!quick_buff(&mut app2c), "noItems blocks the food arm");
        assert_eq!(app2c.inventory[0].count, 1, "no consume on the refusal");
        let mut app3 = drink_app();
        app3.inventory[0] = slot(292, 1);
        app3.player.as_mut().unwrap().frozen = true;
        assert!(!quick_buff(&mut app3), "CCed (frozen) blocks");
        let mut app4 = drink_app();
        app4.inventory[0] = slot(292, 1);
        app4.fake_cursor.add(99, 1, 0);
        assert!(!quick_buff(&mut app4), "pending inventory (fake cursor) blocks");
        // The full bar: 44 leading non-empty slots (CountBuffs == 44).
        let mut app5 = drink_app();
        app5.inventory[0] = slot(292, 1);
        {
            let p = app5.player.as_mut().unwrap();
            for i in 0..crate::buffs::MAX_BUFFS {
                p.buffs.buff_type[i] = 5;
                p.buffs.buff_time[i] = 100;
            }
        }
        assert!(!quick_buff(&mut app5), "the full bar refuses");
        assert_eq!(app5.inventory[0].count, 1);
    }

    /// A01-0002 — QuickHeal/QuickMana/QuickBuff gate on
    /// `Main.LocalPlayerHasPendingInventoryActions` (`Main.cs:43731-43738`):
    /// an armed `FakeCursorItem` refuses, a held `Main.mouseItem` does NOT
    /// (`FakeCursorItem.cs:17-32`, `Item.cs:379-387`; `Player.cs:5498`,
    /// `:5595`, `:5765`).
    #[test]
    fn a01_0002_quick_hotkeys_gate_on_fake_cursor_not_mouse_item() {
        // QuickHeal.
        let mut app = drink_app();
        app.inventory[0] = slot(188, 1);
        app.player.as_mut().unwrap().hp = 50;
        app.mouse_item = slot(2, 1);
        assert!(
            quick_heal(&mut app),
            "a held mouseItem does not block QuickHeal"
        );
        let mut app = drink_app();
        app.inventory[0] = slot(188, 1);
        app.player.as_mut().unwrap().hp = 50;
        app.fake_cursor.add(99, 1, 0);
        assert!(!quick_heal(&mut app), "an armed fake cursor blocks QuickHeal");
        // QuickMana.
        let mut app = drink_app();
        app.inventory[0] = slot(110, 1);
        app.mouse_item = slot(2, 1);
        assert!(
            quick_mana(&mut app),
            "a held mouseItem does not block QuickMana"
        );
        let mut app = drink_app();
        app.inventory[0] = slot(110, 1);
        app.fake_cursor.add(99, 1, 0);
        assert!(!quick_mana(&mut app), "an armed fake cursor blocks QuickMana");
        // QuickBuff.
        let mut app = drink_app();
        app.inventory[0] = slot(292, 1);
        app.mouse_item = slot(2, 1);
        assert!(
            quick_buff(&mut app),
            "a held mouseItem does not block QuickBuff"
        );
        let mut app = drink_app();
        app.inventory[0] = slot(292, 1);
        app.fake_cursor.add(99, 1, 0);
        assert!(!quick_buff(&mut app), "an armed fake cursor blocks QuickBuff");
        assert_eq!(app.inventory[0].count, 1, "refused buff consumes nothing");
    }

    // ---- QuickBuff phase 2 (W4-a5, Player.cs:5863-6002) ----

    /// The ShouldBother exclusions (`:5964-6000`): the exact-id refusal,
    /// the well-fed family, the melee-flask family, the fairy trio and the
    /// two pet classes — each against a live bar slot.
    #[test]
    fn quick_buff_should_bother_refuses_the_families() {
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        assert!(quick_buff_should_bother_using_this_buff(&p, 5));
        p.buffs.add_buff(5, 1000);
        assert!(!quick_buff_should_bother_using_this_buff(&p, 5), "exact id");
        // Well-fed family: any tier refuses any (`:5971-5975`).
        let mut q = Player::spawn(&w);
        q.buffs.add_buff(26, 1000);
        assert!(!quick_buff_should_bother_using_this_buff(&q, 207));
        assert!(!quick_buff_should_bother_using_this_buff(&q, 26));
        assert!(quick_buff_should_bother_using_this_buff(&q, 5), "non-food passes");
        // Melee family: any flask refuses any (`:5981-5985`).
        let mut r = Player::spawn(&w);
        r.buffs.add_buff(71, 1000);
        assert!(!quick_buff_should_bother_using_this_buff(&r, 76));
        assert!(quick_buff_should_bother_using_this_buff(&r, 5));
        // Fairy trio: 27 refuses while 27/101/102 stands (`:5966-5970`).
        for trio in [27, 101, 102] {
            let mut s = Player::spawn(&w);
            s.buffs.buff_type[0] = trio;
            s.buffs.buff_time[0] = 1000;
            assert!(!quick_buff_should_bother_using_this_buff(&s, 27));
        }
        // Light pets refuse light pets, vanity pets refuse vanity pets —
        // but NOT across classes (`:5987-6000`).
        let mut t = Player::spawn(&w);
        t.buffs.buff_type[0] = 19; // Shadow Orb light pet
        t.buffs.buff_time[0] = 1000;
        assert!(!quick_buff_should_bother_using_this_buff(&t, 57));
        assert!(quick_buff_should_bother_using_this_buff(&t, 40), "vanity passes");
        let mut u = Player::spawn(&w);
        u.buffs.buff_type[0] = 40; // Bunny vanity pet
        u.buffs.buff_time[0] = 1000;
        assert!(!quick_buff_should_bother_using_this_buff(&u, 41));
        assert!(quick_buff_should_bother_using_this_buff(&u, 19), "light passes");
    }

    /// The scan reads `buffType` with NO time gate (`:5964-5986` — not
    /// FindBuffIndex): an expired-but-unpurged slot still refuses.
    #[test]
    fn quick_buff_should_bother_scans_type_without_the_time_gate() {
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.buffs.buff_type[3] = 5;
        p.buffs.buff_time[3] = 0; // expired, not yet purged
        assert!(!quick_buff_should_bother_using_this_buff(&p, 5));
        assert!(p.buffs.find_buff_index(5).is_none(), "FindBuffIndex skips it");
    }

    /// The ladder skips a buff already standing — no second consume.
    #[test]
    fn quick_buff_ladder_skips_the_already_standing_buff() {
        let mut app = drink_app();
        app.inventory[0] = slot(292, 2); // Ironskin
        app.player.as_mut().unwrap().buffs.add_buff(5, 1000);
        assert!(!quick_buff(&mut app), "nothing to use");
        assert_eq!(app.inventory[0].count, 2, "no consume on the refusal");
    }

    /// The flask family: a live Venom refuses the Ichor flask (`:5981-5985`).
    #[test]
    fn quick_buff_ladder_refuses_a_second_flask() {
        let mut app = drink_app();
        app.inventory[0] = slot(1356, 1); // Flask of Ichor, buff 76
        app.player.as_mut().unwrap().buffs.add_buff(71, 1000);
        assert!(!quick_buff(&mut app));
        assert_eq!(app.inventory[0].count, 1);
        // With no flask standing the Ichor grants.
        let mut app2 = drink_app();
        app2.inventory[0] = slot(1356, 1);
        assert!(quick_buff(&mut app2));
        assert!(app2.player.as_ref().unwrap().buffs.find_buff_index(76).is_some());
        assert_eq!(app2.inventory[0].count, 0);
    }

    /// The pet refusal (`:5876-5879`): light/vanity pets never quick-buff,
    /// even with an empty bar; the fairy bell rolls its trio draw anyway.
    #[test]
    fn quick_buff_refuses_pets_but_still_rolls_the_fairy_trio() {
        let mut app = drink_app();
        app.inventory[0] = slot(115, 1); // Shadow Orb, buff 19 (light pet)
        let before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        assert!(!quick_buff(&mut app));
        assert!(app.player.as_ref().unwrap().buffs.find_buff_index(19).is_none());
        assert_eq!(app.inventory[0].count, 1);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            before,
            "no 27 roll for a non-fairy pet"
        );
        // The Fairy Bell (425, buff 27): refused, but the `:5884-5899` roll
        // runs unconditionally — exactly ONE Next(3) on UpdatePlayers.
        let mut app2 = drink_app();
        app2.inventory[0] = slot(425, 1);
        let mut twin = app2.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        assert!(!quick_buff(&mut app2));
        let _ = twin.next_max(3);
        assert_eq!(
            *app2.rngs.stream(crate::app::RngKey::UpdatePlayers),
            twin,
            "exactly one fairy-trio draw"
        );
        assert_eq!(app2.inventory[0].count, 1, "not consumable, not used");
    }

    /// The Carrot 603 refuses without the Collector's Edition (`:5880-5883`
    /// / `:52781-52784`): the port's `Main.runningCollectorsEdition` is the
    /// `TR_CE` env stand-in, absent in this run.
    #[test]
    fn quick_buff_refuses_the_carrot_without_collectors() {
        let mut app = drink_app();
        app.inventory[0] = slot(603, 1); // Carrot, buff 40 (vanity pet)
        assert!(!quick_buff(&mut app));
        assert!(app.player.as_ref().unwrap().buffs.find_buff_index(40).is_none());
        assert_eq!(app.inventory[0].count, 1);
    }

    /// 1.4.6.2 has NO mana-pay arm in `QuickBuff_ShouldUseItem`
    /// (`Player.cs:5863-5901`): the mana cost is paid inside
    /// `ItemCheck_TryStartUse` (`:5870`) -> `ItemCheck_CheckCanUse_Inner`
    /// (`:52886-52889`) -> `ItemCheck_ActuallyPayMana` (`:53299-53316`) ->
    /// `CheckMana` (`:53237-53278`), whose ManaV2 empty arm drains the bar
    /// to 0, arms the slow cast and returns TRUE (`:53271-53276`) - never a
    /// silent refusal. A buff potion carries mana 0, so `quick_buff` leaves
    /// the bar untouched; the App-level `CheckMana` twin keeps the V2
    /// empty-arm semantics (F553 c1499 rewrote the old helper witness).
    #[test]
    fn quick_buff_has_no_mana_pay_arm_and_check_mana_takes_the_v2_empty_arm() {
        let mut app = drink_app();
        app.inventory[0] = slot(292, 1);
        app.player.as_mut().unwrap().mana = 10;
        let before = app.player.as_ref().unwrap().regen.mana_regen_delay;
        assert!(quick_buff(&mut app));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 10, "mana 0 buff item leaves the bar untouched");
        assert_eq!(p.regen.mana_regen_delay, before, "no QuickBuff pay arm");
        assert!(p.buffs.find_buff_index(5).is_some());
        // `CheckMana` (the 53237 two-arg form) with a short bar and no
        // flower: the ManaV2 empty arm (`:53271-53276`) drains to 0, arms
        // `DoRunOutOfManaEffect` (`:53280-53283`) and returns true.
        let mut app2 = drink_app();
        app2.player.as_mut().unwrap().mana = 5;
        app2.player.as_mut().unwrap().mana_cost = 0.5;
        assert!(check_mana_with_flower(&mut app2, 40, true));
        let p = app2.player.as_ref().unwrap();
        assert_eq!(p.mana, 0, "the V2 empty arm drains to 0");
        assert!(p.slow_magic_use, "DoRunOutOfManaEffect armed");
    }

    /// Silence refuses a mana-carrying buff item inside TryStartUse
    /// (`:52882-52885`) — constants-off on retail data (no shipped item
    /// carries both mana and buffType), witnessed through the gate order.
    #[test]
    fn quick_buff_silenced_mana_item_refuses_before_the_pay() {
        let mut app = drink_app();
        // No retail row carries mana + buffType, so the silence arm is
        // witnessed structurally: a mana-0 buff potion passes silence.
        app.inventory[0] = slot(292, 1);
        app.player.as_mut().unwrap().silence = true;
        assert!(quick_buff(&mut app), "mana 0 — silence does not gate it");
        assert!(app.player.as_ref().unwrap().buffs.find_buff_index(5).is_some());
    }

    /// The well-fed ladder refusal: a live 207 blocks every food (the
    /// food pick's floor AND ShouldBother's family check agree).
    #[test]
    fn quick_buff_well_fed_bar_refuses_every_food() {
        let mut app = drink_app();
        app.inventory[0] = slot(4022, 1); // Golden Delight, 207, 172800
        app.inventory[1] = slot(4009, 1); // Apple, 26
        app.player.as_mut().unwrap().buffs.add_buff(207, 1000);
        assert!(!quick_buff(&mut app));
        assert_eq!(app.inventory[0].count, 1);
        assert_eq!(app.inventory[1].count, 1);
    }

    /// `CountBuffs`' verbatim quirk (`Player.cs:5478-5489`): the read index
    /// is the RUNNING COUNT, so a hole mid-bar stops the count — a plain
    /// census would say 44, the C# says 22.
    #[test]
    fn count_buffs_counts_the_leading_run_not_a_census() {
        let mut b = crate::buffs::BuffSlots::default();
        // Fill every slot, then punch a hole at 22.
        for i in 0..crate::buffs::MAX_BUFFS {
            b.buff_type[i] = 5;
            b.buff_time[i] = 100;
        }
        assert_eq!(b.count_buffs(), 44);
        b.buff_type[22] = 0;
        b.buff_time[22] = 0;
        assert_eq!(b.count_buffs(), 22, "the leading run stops at the hole");
    }

    #[test]
    fn hunger_expiry_grants_the_next_tier_with_the_remix_row() {
        // `UpdateHungerBuffs` direct: a 332 at time 2 expires into 333 —
        // 18000 normally (`:12192`), 28800 under remix+dontStarve (`:12188`).
        // `AddBuff(333)`'s IsFedState cleanup (`:5272-5281`, 332/333/334 are
        // all fed-state) DelBuff-deletes the 332 and compacts; the new 333
        // lands in the first free slot (slot 0 here). C# then writes
        // `buffTime[i] = 0` on the ORIGINAL loop index i (`:12196-12199`),
        // zeroing that freshly added 333: the slot keeps type 333 with
        // time 0 (FindBuffIndex misses it, `buffTime >= 1`).
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.buffs.add_buff(332, 2);
        assert!(!update_hunger_buffs(&mut p, false, false), "the 332 tier is silent");
        assert!(p.buffs.find_buff_index(332).is_none(), "the fed cleanup took it");
        assert_eq!(p.buffs.buff_type[0], 333, "AddBuff placed 333 in slot 0");
        assert_eq!(p.buffs.buff_time[0], 0, "buffTime[0] = 0 at :12198");
        assert!(
            p.buffs.find_buff_index(333).is_none(),
            "the zeroed 333 is invisible to FindBuffIndex"
        );
        let mut q = Player::spawn(&w);
        q.buffs.add_buff(332, 2);
        update_hunger_buffs(&mut q, true, true);
        let i = q.buffs.find_buff_index(333).unwrap();
        assert_eq!(q.buffs.buff_time[i], 28800, "the remix+dontStarve row");
    }

    /// c1491 — the `!dontStarveWorld` zeroing follows the loop INDEX, not
    /// the buff type (`Player.cs:12176-12225`): with 332@0, 5@1, 333@2 the
    /// fed-state cleanup of `AddBuff(333)` deletes both 332 and 333 and
    /// compacts buff 5 into slot 0; `buffTime[0] = 0` (`:12198`) then
    /// zeroes the UNRELATED buff 5, while the new 333 sits in slot 1 and is
    /// itself zeroed when the loop reaches slot 1 (`:12218`). Under
    /// dontStarve the compaction is identical but neither timer is zeroed.
    #[test]
    fn hunger_zeroing_follows_the_loop_index_after_compaction() {
        let mut slots = BuffSlots::default();
        slots.buff_type[0] = 332;
        slots.buff_time[0] = 2;
        slots.buff_type[1] = 5;
        slots.buff_time[1] = 100;
        slots.buff_type[2] = 333;
        slots.buff_time[2] = 1000;
        let mut e = crate::buff_effects_frame::FrameEffects::default();
        assert!(!update_hunger_buffs_slots_effects(&mut slots, false, false, &mut e));
        assert_eq!(slots.buff_type[0], 5, "buff 5 shifted into slot 0");
        assert_eq!(slots.buff_time[0], 0, ":12198 zeroed the shifted slot");
        assert_eq!(slots.buff_type[1], 333, "the new 333 landed in slot 1");
        assert_eq!(slots.buff_time[1], 0, ":12218 zeroed it on the next visit");
        assert_eq!(e.emotes, vec![147], "the 332 expiry emote");

        let mut keep = BuffSlots::default();
        keep.buff_type[0] = 332;
        keep.buff_time[0] = 2;
        keep.buff_type[1] = 5;
        keep.buff_time[1] = 100;
        keep.buff_type[2] = 333;
        keep.buff_time[2] = 1000;
        let mut e2 = crate::buff_effects_frame::FrameEffects::default();
        assert!(!update_hunger_buffs_slots_effects(&mut keep, true, false, &mut e2));
        assert_eq!(keep.buff_type[0], 5, "buff 5 shifted into slot 0");
        assert_eq!(keep.buff_time[0], 100, "dontStarve: no indexing write");
        assert_eq!(keep.buff_type[1], 333, "the new 333 (18000, non-remix)");
        assert_eq!(keep.buff_time[1], 18000);
    }

    // ---- W4-e10: the Hungry cue (Player.cs:12214) --------------------------

    /// W4-e10 — the 333-expiry flag: true ONLY on the `time <= 2` arm
    /// (`Player.cs:12201-12215`), false on a fresh 333 and on the 332 tier.
    #[test]
    fn w4_e10_the_hungry_flag_rides_only_the_333_expiry() {
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.buffs.add_buff(333, 2);
        assert!(update_hunger_buffs(&mut p, false, false), "the expiry arm");
        // `:12207`/`:12211` grant 334, then `:12216-12219` zeroes the
        // original loop index (slot 0, where the new 334 landed): the slot
        // keeps type 334 with time 0 (c1491; the emote/sound already fired).
        assert_eq!(p.buffs.buff_type[0], 334, "334 granted (:12207)");
        assert_eq!(p.buffs.buff_time[0], 0, ":12218 zeroed it");
        let mut q = Player::spawn(&w);
        q.buffs.add_buff(333, 1000);
        assert!(!update_hunger_buffs(&mut q, false, false), "a fresh 333");
        let mut r = Player::spawn(&w);
        r.buffs.add_buff(332, 2);
        assert!(!update_hunger_buffs(&mut r, false, false), "the 332 tier is silent");
    }

    /// W4-e10 — the Eggnog drink's reset is SILENT (`Player.cs:12157-12172`
    /// + `:12178-12181`): `TryToResetHungerToNeutral` zeroes the 333 timer
    /// (`:12164`) BEFORE its `UpdateHungerBuffs` call, so the ladder's
    /// `buffTime <= 0` skip expires nothing — no 334 grant, no
    /// `SoundID.Hungry` (`:12214`). The audible listener hears only the
    /// Item3 use sound; the gameplay stream sees the use-sound pitch draw +
    /// the heal jitter pair. (The chime is the per-tick frame ladder's —
    /// `buff_effects_frame::update_hunger_buffs_frame`.) The silent twin
    /// plays nothing.
    #[test]
    fn w4_e10_the_eggnog_reset_is_silent_and_draw_free() {
        // The audible rig: a live 333 at time 2, the listener on the player.
        let mut app = drink_app();
        let (px, py) = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (px, py),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app.inventory[0] = slot(1912, 2);
        app.selected = 0;
        let p = app.player.as_mut().unwrap();
        p.hp = 10;
        p.buffs.add_buff(333, 2);
        let before = app.audio.played_count();
        let mut mirror = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        // The Eggnog delay is a constant (2400, no roll) and its heal is
        // the fixed 80 (`ApplyLifeAndOrMana` rolls ONLY for the Strange
        // Brew 3001) — the gameplay draws are the Item128 use-sound's
        // case-2 default pitch (`LegacySoundPlayer.cs:632`, played via
        // `Player.cs:52420`), the folded press-tick drink particle
        // (`:43261`, row 1912), then the heal text's jitter pair.
        // The silent reset adds NOTHING.
        let held = app.inventory[0];
        assert!(use_potion_item(&mut app, held));
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the Item use sound only — the reset is silent"
        );
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.potion_delay, EGGNOG_DELAY);
        // `:12164`: the live 333's timer is zeroed in place — the slot keeps
        // its type, but `FindBuffIndex`'s `buffTime >= 1` read misses it
        // (`:12178-12181`); the reset grants NO 334.
        let zeroed = p
            .buffs
            .buff_type
            .iter()
            .position(|&t| t == 333)
            .expect("the zeroed 333 slot survives the reset");
        assert_eq!(p.buffs.buff_time[zeroed], 0, "the reset zeroed the timer");
        assert!(p.buffs.find_buff_index(333).is_none());
        assert!(
            p.buffs.find_buff_index(334).is_none(),
            "no 334: the zeroed slot never reaches the expiry arm"
        );
        // `:43260-43261` / `:44163`: the drink emitter runs on EVERY tick
        // while `itemAnimation >= 1` — the press tick emitted once inside
        // `use_potion_item` (swing = 16 ticks), the remaining 15 animation
        // ticks emit one 11-draw emission each, and the tick that decays the
        // animation to 0 emits nothing (`:44163` gate).
        let egg = registry::get(1912).unwrap();
        assert_eq!(crate::life_fruit::ticks_of(app.swing), 16);
        for _ in 0..15 {
            app.swing = (app.swing - 1.0 / 60.0).max(0.0);
            emit_food_particles(&mut app, egg);
            emit_drink_particles(&mut app, egg);
        }
        assert_eq!(crate::life_fruit::ticks_of(app.swing), 1);
        app.swing = (app.swing - 1.0 / 60.0).max(0.0);
        emit_food_particles(&mut app, egg);
        emit_drink_particles(&mut app, egg);
        assert_eq!(crate::life_fruit::ticks_of(app.swing), 0);
        // The gameplay stream twin: pitch draw, the press-tick particle's 11,
        // the heal-text jitter pair, then the 15 remaining animation ticks'
        // emissions — NO draw for the silent reset.
        let _ = mirror.next_range(-6, 7); // the Item128 use pitch (default arm)
        replay_mouth_particles(&mut mirror, 0, drink_row_len(1912));
        let _ = mirror.next_range(-10, 11); // the heal text jitter x
        let _ = mirror.next_range(-21, 22); // the heal text jitter y
        for _ in 0..15 {
            replay_mouth_particles(&mut mirror, 0, drink_row_len(1912));
        }
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            mirror,
            "the reset adds no gameplay draw"
        );
        // The silent twin: the gate refuses both plays, the stream matches
        // the draw-free chain (no pitch; the drink particle + the jitter
        // pair only).
        let mut app2 = drink_app();
        app2.inventory[0] = slot(1912, 2);
        app2.selected = 0;
        let held2 = app2.inventory[0];
        let p = app2.player.as_mut().unwrap();
        p.hp = 10;
        p.buffs.add_buff(333, 2);
        let before2 = app2.audio.played_count();
        let mut mirror2 = app2.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        assert!(use_potion_item(&mut app2, held2));
        assert_eq!(app2.audio.played_count(), before2, "silent: no plays");
        for _ in 0..15 {
            app2.swing = (app2.swing - 1.0 / 60.0).max(0.0);
            emit_food_particles(&mut app2, egg);
            emit_drink_particles(&mut app2, egg);
        }
        replay_mouth_particles(&mut mirror2, 0, drink_row_len(1912));
        let _ = mirror2.next_range(-10, 11);
        let _ = mirror2.next_range(-21, 22);
        for _ in 0..15 {
            replay_mouth_particles(&mut mirror2, 0, drink_row_len(1912));
        }
        assert_eq!(
            *app2.rngs.stream(crate::app::RngKey::UpdatePlayers),
            mirror2
        );
    }

    /// W4-e10 — the QuickHeal Mushroom path (`Player.cs:5517-5520` →
    /// `TryToResetHungerToNeutral` → `UpdateHungerBuffs` `:12214`) is
    /// SILENT: both reset calls (`ApplyPotionDelay` `:52536` and the
    /// explicit `:5519`) zero the 333 timer first (`:12164`), so the
    /// ladder's `buffTime <= 0` skip (`:12178-12181`) grants no 334 and
    /// plays no chime. Only the Mushroom use sound plays. (The chime is the
    /// per-tick `buff_effects_frame` ladder's.)
    #[test]
    fn w4_e10_the_quick_heal_mushroom_reset_is_silent() {
        let mut app = drink_app();
        let (px, py) = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (px, py),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app.inventory[0] = slot(5, 2);
        let p = app.player.as_mut().unwrap();
        p.hp = 50;
        p.buffs.add_buff(333, 2);
        let before = app.audio.played_count();
        assert!(quick_heal(&mut app));
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the Mushroom use sound only — the reset is silent"
        );
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.potion_delay, 1800, "the mushroom delay row");
        // The reset zeroed the live 333 in place (`:12164`) and granted no
        // 334 (`:12178-12181` skips the zeroed slot).
        let zeroed = p
            .buffs
            .buff_type
            .iter()
            .position(|&t| t == 333)
            .expect("the zeroed 333 slot survives the reset");
        assert_eq!(p.buffs.buff_time[zeroed], 0, "the reset zeroed the timer");
        assert!(p.buffs.find_buff_index(334).is_none());
    }

    // ---- W4-f49: the mana-flower auto-drink lane + the sickness stacking ----

    /// `Player.CheckMana`'s flower lane (`Player.cs:53249-53269`): a short
    /// bar with the Mana Flower armed drinks the FIRST healMana potion
    /// (`QuickMana` `:53253`) and re-pays the scaled cost (`:53255-53262`).
    /// The Lesser Mana Potion 110 restores 50 capped at the 20 max; the
    /// Ruby Staff's 9-mana pay then leaves 11. The drink grants Mana
    /// Sickness 94 for 300 (`ApplyLifeAndOrMana` `:52597`) and consumes one.
    #[test]
    fn w4_f49_the_flower_drinks_and_repays_on_a_short_bar() {
        let mut app = drink_app();
        app.inventory[0] = slot(110, 3); // Lesser Mana Potion, healMana 50
        app.selected = 0;
        {
            let p = app.player.as_mut().unwrap();
            p.mana_flower = true;
            p.mana = 0; // short of the 9-mana pay
        }
        assert!(check_mana_with_flower(&mut app, 9, true));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 11, "50 restored capped at 20, then 9 paid");
        assert!(!p.slow_magic_use, "the drink covered the cost — no slow cast");
        let i = p.buffs.find_buff_index(MANA_SICKNESS).expect("the drink grants 94");
        assert_eq!(p.buffs.buff_time[i], 300);
        assert_eq!(app.inventory[0].count, 2, "one potion consumed");
    }

    /// The flower lane with NO potion available: the failed drink falls to
    /// the SAME ManaV2 empty arm as the plain lane (`:53263-53268`) — drain
    /// to 0, arm the slow cast, return true (never refuse).
    #[test]
    fn w4_f49_the_flower_without_a_potion_keeps_the_v2_empty_arm() {
        let mut app = drink_app();
        app.selected = 0; // empty inventory — no healMana item
        {
            let p = app.player.as_mut().unwrap();
            p.mana_flower = true;
            p.mana = 3; // short of 9, and nothing to drink
        }
        assert!(check_mana_with_flower(&mut app, 9, true));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 0, "the V2 empty arm drains the bar");
        assert!(p.slow_magic_use, "DoRunOutOfManaEffect armed");
        assert!(p.buffs.find_buff_index(MANA_SICKNESS).is_none(), "no drink, no 94");
    }

    /// The flower lane is UNCONDITIONAL (C# 1.4.6.2 `CheckMana(int amount,
    /// bool pay = false)` has two args, `:53237`, and the flower lane's
    /// `if (true)` is unconditional, `:53249-53254`; no `blockQuickMana`
    /// exists in the source): with the Mana Flower armed and a potion in the
    /// inventory a short bar ALWAYS drinks it.
    #[test]
    fn w4_f49_the_flower_lane_always_drinks_when_mana_flower_is_armed() {
        let mut app = drink_app();
        app.inventory[0] = slot(110, 3);
        app.selected = 0;
        {
            let p = app.player.as_mut().unwrap();
            p.mana_flower = true;
            p.mana = 0;
        }
        assert!(check_mana_with_flower(&mut app, 9, true));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 11, "50 capped at 20, then the 9-mana pay");
        assert!(!p.slow_magic_use, "the drink covered the cost");
        assert_eq!(app.inventory[0].count, 2, "the flower lane drinks");
    }

    /// The enough-mana arm (`:53240-53247`) returns BEFORE the flower gate:
    /// a full bar pays the scaled cost and never drinks, even with the
    /// flower armed. The entry clear (`:53239`) drops a stale slowMagicUse.
    #[test]
    fn w4_f49_the_enough_mana_arm_never_drinks() {
        let mut app = drink_app();
        app.inventory[0] = slot(110, 3);
        app.selected = 0;
        {
            let p = app.player.as_mut().unwrap();
            p.mana_flower = true;
            p.mana = 20;
            p.slow_magic_use = true; // stale — the entry clear drops it
        }
        assert!(check_mana_with_flower(&mut app, 9, true));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 11, "20 − 9, no drink");
        assert!(!p.slow_magic_use, "the entry clear (:53239)");
        assert_eq!(app.inventory[0].count, 3, "no consume");
        assert!(p.buffs.find_buff_index(MANA_SICKNESS).is_none());
    }

    /// The mana-flower drink's `UndoSlowMagicUse` gate (`:52606`) sees
    /// `slowMagicUse == false`: CheckMana's entry clear (`:53239`) runs
    /// BEFORE the flower lane, so the mid-swing timer shrink never fires on
    /// the flower path (the C# order). A stale armed flag + a running swing
    /// must NOT shrink the timers through the flower drink.
    #[test]
    fn w4_f49_the_flower_drink_does_not_shrink_the_swing_timers() {
        let mut app = drink_app();
        app.inventory[0] = slot(110, 3);
        app.selected = 0;
        app.swing = 0.5;
        app.swing_max = 0.5;
        app.item_time = 0.5;
        {
            let p = app.player.as_mut().unwrap();
            p.mana_flower = true;
            p.mana = 0;
            p.slow_magic_use = true; // stale — cleared at the entry
        }
        assert!(check_mana_with_flower(&mut app, 9, true));
        // The entry clear dropped the flag before the drink, so
        // UndoSlowMagicUse's gate (`:52606`) refused — the timers are intact.
        assert!((app.swing - 0.5).abs() < 1e-6, "no 1/2.5 shrink");
        assert!((app.item_time - 0.5).abs() < 1e-6);
    }

    /// MED fix witness — `UndoSlowMagicUse` scales the int TICK count, not
    /// the f32 seconds image (`Player.cs:52620-52623`): a 25-tick timer is
    /// `25 * 0.4 = 10` in the source, while `(25/60f32)*60 = 24.99999940`
    /// truncated would give 24 -> 9. The round-trip must keep 25.
    #[test]
    fn undo_slow_magic_use_rounds_the_second_to_tick_conversion() {
        let mut app = drink_app();
        app.swing_max = 25.0 / 60.0;
        app.swing = 25.0 / 60.0;
        app.item_time = 25.0 / 60.0;
        app.item_time_max = 25.0 / 60.0;
        app.player.as_mut().unwrap().slow_magic_use = true;
        undo_slow_magic_use(&mut app);
        let tick = 1.0 / 60.0;
        assert_eq!((app.swing_max / tick).round() as i32, 10, "25 -> 10, not 24 -> 9");
        assert_eq!((app.swing / tick).round() as i32, 10);
        assert_eq!((app.item_time_max / tick).round() as i32, 10);
        assert_eq!((app.item_time / tick).round() as i32, 10);
        assert!(!app.player.as_ref().unwrap().slow_magic_use, "flag cleared");
    }

    /// W4-f49 stacking census: the Mana Sickness grant stacks ADDITIVELY to
    /// the 600 cap (`AddBuff_TryUpdatingExistingBuffTime` `:5405-5413`,
    /// `BuffID.Sets.AddBuffTimeAdditivelyToCap[94] = 600`, `ID/BuffID.cs:34`).
    /// Two drinks inside the window lift the timer 300 → 600; a third caps.
    /// The reduction is one ASSIGN per scan (`:10401`), so it can exceed
    /// 0.25 (up to 0.5 at the cap) but never compounds across ticks.
    #[test]
    fn w4_f49_mana_sickness_stacks_additively_to_the_six_hundred_cap() {
        let w = crate::test_world_helpers::ground();
        let mut p = Player::spawn(&w);
        p.buffs.add_buff(MANA_SICKNESS, MANA_SICK_TIME); // 300
        let i = p.buffs.find_buff_index(MANA_SICKNESS).unwrap();
        assert_eq!(p.buffs.buff_time[i], 300);
        p.buffs.add_buff(MANA_SICKNESS, MANA_SICK_TIME); // +300 → 600
        assert_eq!(p.buffs.buff_time[i], 600, "additive, not a refresh");
        p.buffs.add_buff(MANA_SICKNESS, MANA_SICK_TIME); // +300 → capped 600
        assert_eq!(p.buffs.buff_time[i], 600, "the 600 cap");
        // The scan assigns 0.25 × 600/300 = 0.5 — the stacked reduction.
        apply_mana_sickness_arm(&mut p, 600);
        assert!((p.mana_sick_reduction - 0.5).abs() < 1e-6);
        // One assign per tick: re-running the arm does NOT compound.
        apply_mana_sickness_arm(&mut p, 600);
        assert!((p.mana_sick_reduction - 0.5).abs() < 1e-6, "assign, not multiply");
        // 94 is absent from BuffTimeIsExtendedWithGameDifficulty — expert
        // worlds do not extend it (the add_buff path keeps 300).
        let mut q = Player::spawn(&w);
        q.buffs.expert_mode = true;
        q.buffs.add_buff(MANA_SICKNESS, MANA_SICK_TIME);
        let j = q.buffs.find_buff_index(MANA_SICKNESS).unwrap();
        assert_eq!(q.buffs.buff_time[j], 300, "no expert extension for 94");
    }

    /// W4-f49 lane 12 drink-while-sick census — the FULL interaction: mana
    /// potions are NOT `potion`-flagged (`Item.cs`'s 110 row sets no
    /// `potion`), so the Potion Sickness clock (`:52878-52881`) never gates
    /// them, and Mana Sickness itself has NO use gate anywhere in
    /// `ItemCheck` — a sick player drinks freely. Each drink's `AddBuff(94,
    /// 300)` (`:52597`) stacks ADDITIVELY to the 600 cap
    /// (`AddBuff_TryUpdatingExistingBuffTime` `:5405-5413`,
    /// `ID/BuffID.cs:34`), the next buff scan assigns `0.25 × time/300`
    /// (`:10401` — up to 0.5 at the cap), and the recalc tail multiplies
    /// `magicDamage` by `1 − reduction` ONCE per tick (`:26082-26085`).
    /// The `manaPotionDelay = 0` write (`:52596`) keeps the QuickMana gate
    /// open (the retail `ManaPotionDelay` debug flag is false).
    #[test]
    fn w4_f49_drinking_while_mana_sick_stacks_the_timer_and_deepens_the_cut() {
        let mut app = drink_app();
        app.inventory[0] = slot(110, 5);
        app.selected = 0;
        {
            let p = app.player.as_mut().unwrap();
            p.mana = 0;
            p.mana_max = 200;
        }
        // Drink 1 — grants 94 @ 300 even with a Potion Sickness clock up
        // (the mana potion is not potion-flagged, `:52878` never fires).
        app.player.as_mut().unwrap().potion_delay = 3000;
        let held = app.inventory[0];
        assert!(use_potion_item(&mut app, held));
        {
            let p = app.player.as_ref().unwrap();
            let i = p.buffs.find_buff_index(MANA_SICKNESS).unwrap();
            assert_eq!(p.buffs.buff_time[i], 300);
            assert_eq!(p.mana, 50);
            assert_eq!(p.mana_potion_delay, 0, ":52596 keeps QuickMana open");
        }
        // Drink 2 WHILE SICK — no gate refuses; the timer stacks to 600.
        app.swing = 0.0;
        app.attack_cd = 0.0;
        let held = app.inventory[0];
        assert!(use_potion_item(&mut app, held), "no sick-drink gate exists");
        {
            let p = app.player.as_ref().unwrap();
            let i = p.buffs.find_buff_index(MANA_SICKNESS).unwrap();
            assert_eq!(p.buffs.buff_time[i], 600, "additive to the cap");
            assert_eq!(p.mana, 100);
        }
        // Drink 3 — capped at 600, never beyond.
        app.swing = 0.0;
        app.attack_cd = 0.0;
        let held = app.inventory[0];
        assert!(use_potion_item(&mut app, held));
        {
            let p = app.player.as_ref().unwrap();
            let i = p.buffs.find_buff_index(MANA_SICKNESS).unwrap();
            assert_eq!(p.buffs.buff_time[i], 600, "the 600 cap");
        }
        // The scan + recalc: the stacked timer halves magic damage (0.5 at
        // the cap), ONE multiply per tick — not compounded. The 601 grant
        // leaves 600 after the tick-head decrement (`:9948`), the
        // editing.rs i19 witness convention.
        let w = crate::test_world_helpers::ground();
        {
            let mut p = Player::spawn(&w);
            p.buffs.add_buff(MANA_SICKNESS, 601);
            p.update(&w, PlayerInput::default());
            assert!(
                (p.mana_sick_reduction - 0.5).abs() < 1e-4,
                "0.25 × 600/300 after the head decrement: {}",
                p.mana_sick_reduction
            );
            assert!(
                (p.magic_damage - 0.5).abs() < 1e-4,
                "the tail cut once: {}",
                p.magic_damage
            );
            // A second tick at the same timer re-derives from the reset 1.0
            // base — still 0.5, never 0.25 (no compounding).
            p.buffs.buff_time[p.buffs.find_buff_index(MANA_SICKNESS).unwrap()] = 601;
            p.update(&w, PlayerInput::default());
            assert!(
                (p.magic_damage - 0.5).abs() < 1e-4,
                "assign-per-tick, not multiply: {}",
                p.magic_damage
            );
        }
        // The QuickMana path drinks while sick too (the chooser's only
        // sickness gate is the POTION clock on potion-flagged rows).
        let mut app2 = drink_app();
        app2.inventory[0] = slot(110, 2);
        {
            let p = app2.player.as_mut().unwrap();
            p.mana = 0;
            p.mana_max = 200;
            p.buffs.add_buff(MANA_SICKNESS, 600);
            p.mana_sick = true;
            p.mana_sick_reduction = 0.5;
        }
        assert!(quick_mana(&mut app2), "QuickMana has no mana-sick gate");
        let p = app2.player.as_ref().unwrap();
        let i = p.buffs.find_buff_index(MANA_SICKNESS).unwrap();
        assert_eq!(p.buffs.buff_time[i], 600, "the quick drink stacks to the cap");
    }

    /// The flower drink's draws ride the PASSED stream key: the weapon path
    /// uses UpdatePlayers, the Last Prism interval pay uses UpdateProjectiles
    /// (`Main.cs:18055`; its `CheckMana` call is `Projectile.cs:67651`).
    /// A pure mana potion (healLife 0) spawns only the ManaEffect text
    /// INLINE (`Player.cs:52610` — two `CombatText.NewText` position
    /// jitters, `CombatText.cs:88-89`). The use sound's `GetRandomPitch`
    /// roll always advances the AUDIO-ONLY `sound_style_random` stream
    /// before the attenuation gate (`SoundEngine.cs:99`, mirrored in
    /// `audio.rs`), even for the silent listener, so the PASSED gameplay
    /// key receives only those two jitters.
    #[test]
    fn w4_f49_the_flower_drink_rides_the_passed_stream_key() {
        let mut app = drink_app();
        app.inventory[0] = slot(110, 3);
        app.selected = 0;
        {
            let p = app.player.as_mut().unwrap();
            p.mana_flower = true;
            p.mana = 0;
        }
        assert!(check_mana_with_flower_on(
            &mut app,
            9,
            true,
            crate::app::RngKey::UpdateProjectiles,
        ));
        // healLife 0 → no HealEffect text; the use-sound pitch roll rides
        // the audio-only `sound_style_random` stream (`SoundEngine.cs:99`),
        // not the passed key. The ManaEffect text's two jitters land on the
        // PASSED key.
        let (pw, ph) = {
            let p = app.player.as_ref().unwrap();
            (p.width, p.height)
        };
        let mut twin = UnifiedRandom::new(0);
        twin.next_range(-((pw * 0.5) as i32), (pw * 0.5) as i32 + 1);
        twin.next_range(-((ph * 0.5) as i32), (ph * 0.5) as i32 + 1);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            twin,
            "the mana text draws ride the passed key"
        );
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            UnifiedRandom::new(0),
            "UpdatePlayers untouched"
        );
        // The HealMana text spawned INLINE (the RAW 50); nothing queued.
        let spawned = app
            .combat_texts
            .iter()
            .find(|t| t.active && t.color == crate::combat_text::HEAL_MANA)
            .expect("the HealMana combat text");
        assert_eq!(spawned.text, "50");
        assert_eq!(app.player.as_mut().unwrap().take_mana_effect(), None);
    }

    /// W4-f49 residuals — the mana-potion TIER census: the four rows'
    /// healMana against the C# `SetDefaults` arms (ItemID.cs:1764/1922/
    /// 2544/5962 → Item.cs:2465-2474/3328-3338/6349-6359/18753-18763):
    /// 110 Lesser 50, 189 Mana 100, 500 Greater 200, 2209 Super 400. All
    /// four are useStyle 9 / consumable / useTurn, NONE `potion`-flagged
    /// (no Potion Sickness — only Mana Sickness 94 via `:52597`), and the
    /// drink through `ApplyLifeAndOrMana` restores the RAW amount capped
    /// at `statManaMax2` (`:52584-52587`), calls the RAW ManaEffect
    /// inline (`:52610`) and keeps `manaPotionDelay = 0` (`:52596`).
    #[test]
    fn w4_f49_the_mana_potion_tiers_match_the_csharp_rows() {
        // (id, C# healMana, Item.cs SetDefaults line).
        let rows = [(110u16, 50i32), (189, 100), (500, 200), (2209, 400)];
        for (id, heal) in rows {
            let def = registry::get(id).expect("the generated row exists");
            assert_eq!(def.heal_mana, heal, "item {id}: the C# healMana");
            assert_eq!(def.heal_life, 0, "item {id}: mana-only");
            assert_eq!(def.use_style, 9, "item {id}: the drink style");
            assert!(def.consumable && def.use_turn, "item {id}");
            assert_eq!(def.use_time, 17, "item {id}");
            assert_eq!(def.use_animation, 17, "item {id}");
            assert!(!def.potion, "item {id}: NOT potion-flagged (no 21)");
            // The drink: cap at max, RAW ManaEffect, sickness 300, delay 0.
            let w = crate::test_world_helpers::ground();
            let mut p = Player::spawn(&w);
            p.mana_max = 300;
            p.mana = 300 - heal / 2; // the cap eats half the restore
            let mut rng = UnifiedRandom::new(0);
            let (heal_text, mana_text) = apply_life_and_or_mana(&mut p, def, &mut rng);
            assert_eq!(heal_text, None, "item {id}: no HealLife text");
            assert_eq!(p.mana, 300, "item {id}: capped at statManaMax2");
            assert_eq!(mana_text, Some(heal), "item {id}: the RAW ManaEffect text");
            assert_eq!(p.take_mana_effect(), None, "item {id}: no next-tick queue");
            let i = p.buffs.find_buff_index(MANA_SICKNESS).expect("94 granted");
            assert_eq!(p.buffs.buff_time[i], MANA_SICK_TIME);
            assert!(p.buffs.find_buff_index(POTION_SICKNESS).is_none());
            assert_eq!(p.mana_potion_delay, 0, ":52596");
            assert!(drinkable(def), "item {id}: rides the drink seam");
        }
        // The chooser takes the FIRST healMana row in slot order — a Super
        // behind a Lesser does NOT win (QuickMana_GetItemToUse :5624-5644
        // is first-fit, not best-fit).
        let mut app = drink_app();
        app.inventory[0] = slot(110, 1);
        app.inventory[1] = slot(2209, 1);
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 500;
            p.mana = 0;
        }
        assert!(quick_mana(&mut app));
        assert_eq!(app.player.as_ref().unwrap().mana, 50, "the Lesser won");
        assert_eq!(app.inventory[0].count, 0);
        assert_eq!(app.inventory[1].count, 1, "the Super untouched");
    }

    /// W4-f49 MANA FINAL item 2 — the five R1-census CheckMana sites'
    /// pay shapes, armed through the SHARED machinery via the
    /// constants-copy (the d-lane AI bodies read `registry::item(...).mana`,
    /// never a hand-typed number; the constants are the witness pins).
    /// The d-lanes LANDED three of the five bodies on their own branches
    /// (d21 AI_208 Glacier Fang 1115, d19 AI_185 Life Drain 476, d10
    /// AI_100 Medusa Head 535) — each already calls `regen::check_mana`;
    /// the 439 Laser Machinegun (AI_075's holder arm) and the
    /// CommandForbiddenStorm stay their lanes'. This witness pins the
    /// pay contract those bodies ride: the generated row's mana, the
    /// `manaCost` scale, the shipped ManaV2 empty arm (drain to 0, slow
    /// cast, never refuse), and the flower lane's full re-check.
    #[test]
    fn w4_f49_the_five_checkmana_sites_pay_through_the_shared_machine() {
        // The four held-row sites: (item id, the constants-copy pin).
        let rows = [
            (2795u16, LASER_MACHINEGUN_MANA), // 439 holder, AI_075 :67235
            (6153, GLACIER_FANG_MANA),        // 1115, AI_208 :37558 (d21)
            (3006, SOUL_DRAIN_MANA),          // 476, AI_185 :43397 (d19)
            (3269, MEDUSA_HEAD_MANA),         // 535, AI_100 :45356 (d10)
        ];
        for (id, pin) in rows {
            let def = registry::get(id).expect("the generated row exists");
            assert_eq!(def.mana, pin, "item {id}: the constants-copy pin");
            // The enough-mana pay scales by manaCost (`:53240`).
            let mut mana = 100;
            let mut slow = false;
            assert!(crate::regen::check_mana(&mut mana, &mut slow, pin, 0.5, true));
            assert_eq!(mana, 100 - (pin as f32 * 0.5) as i32, "item {id}: scaled");
            assert!(!slow, "the exact pay never arms the slow cast");
            // The short bar takes the ManaV2 empty arm (`:53271-53276`):
            // drain to 0, arm the slow cast, return true (never refuse).
            let mut mana = 1;
            let mut slow = false;
            assert!(crate::regen::check_mana(&mut mana, &mut slow, pin, 1.0, true));
            assert_eq!(mana, 0, "item {id}: the V2 empty arm drains");
            assert!(slow, "item {id}: DoRunOutOfManaEffect armed");
        }
        // The flower lane's full re-check (the pass-tail drain convention):
        // a short bar with the flower armed drinks the first healMana
        // potion and re-pays. The Soul Drain's 10-mana pay at manaCost 1
        // needs 10; the Lesser 50 restores capped at 20, then 10 paid → 10.
        let mut app = drink_app();
        app.inventory[0] = slot(110, 2);
        app.selected = 0;
        {
            let p = app.player.as_mut().unwrap();
            p.mana_flower = true;
            p.mana = 0;
        }
        assert!(check_mana_with_flower_on(
            &mut app,
            SOUL_DRAIN_MANA,
            true,
            crate::app::RngKey::UpdateProjectiles,
        ));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 10, "50 capped at 20, then the 10-mana pay");
        assert!(!p.slow_magic_use, "the drink covered the cost");
        // CommandForbiddenStorm's FLAT 20 pay (`Player.cs:57624`) — NOT a
        // held-row read — plus the ApplyManaRegenerationDelay follow-up
        // (`:57627`). The storm command's lane owns the spawn; this pins
        // the pay + the delay reset the constants-copy carries.
        let mut mana = 100;
        let mut slow = false;
        assert!(crate::regen::check_mana(
            &mut mana,
            &mut slow,
            FORBIDDEN_STORM_MANA,
            1.0,
            true,
        ));
        assert_eq!(mana, 80, "the flat 20 pay");
        let mut st = crate::regen::RegenState::default();
        crate::regen::apply_mana_regen_delay(&mut st, 200, mana, false);
        assert_eq!(st.mana_regen_delay, 4.0, "the V2 pin after the pay (:57627)");
    }
}