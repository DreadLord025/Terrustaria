//! World item drops and the inventory slot record, the first pass of `Terraria.Item`.
//!
//! Blocks broken by the player spawn a small physics entity instead of teleporting into
//! the inventory. Drops fall with gravity, bounce off solid tiles, and are magnetised to
//! the player once they are close and old enough, then added to the first matching or
//! empty hotbar slot. Rendering resolves the per-item `Item_<id>` sheet through
//! `Lookups::item_icon` / `item_icon_frame` (falling back to the pick/place tile, coin,
//! wall or shuriken texture) and tints it by the light map.

use glam::Vec2;
use tr_core::lighting::{LightMap, LightStyle};
use tr_core::{World, TILE_PX};

use crate::assets;
use crate::registry;

// --- Inventory slots (`Main.inventory` entries) -----------------------------

pub(crate) const HOTBAR: usize = 10;
/// `Player.inventory` length: hotbar plus the four storage rows of the open grid.
pub(crate) const INV: usize = 50;
/// `Player.SetItemAnimation` fallback for kinds outside [`registry::ITEMS`]:
/// 100 ticks — `Item.ResetStats`'s default (`Item.cs:41218-41219`: `useTime
/// = 100; useAnimation = 100;`). `Item.SetDefaults` clamps a type at or past
/// `ItemID.Count` to 0 (`Item.cs:40861-40864`) and the `type == 0` arm only
/// writes `stack = 0` (`:40875-40878`), so no `SetDefaults1..5` case runs
/// and the ResetStats 100 stands. (The old 15 was a `SetDefaults1` block
/// value — torches etc. — not the default.)
pub(crate) const DEFAULT_USE_ANIMATION_TICKS: u16 = 100;
/// `Item.ResetStats`'s `useTime` default (`Item.cs:41218`: `useTime = 100;`):
/// the value a type clamped to 0 keeps (`Item.SetDefaults` `:40861-40864` /
/// `:40875-40878`), read verbatim by `ApplyItemTime` (`Player.cs:4404-4407`).
pub(crate) const DEFAULT_USE_TIME_TICKS: u16 = 100;

/// The held item's raw `useAnimation` in seconds — `itemAnimation =
/// itemAnimationMax = useAnimation` at the 60 Hz simulation rate
/// (`Item.useAnimation`, default 100 at `Item.cs:41219`; `Player.cs:4451`
/// `ApplyItemAnimation` reads the instance's `useAnimation`). NOTE
/// (c0666): this is the RAW duration only; `ApplyItemAnimation`'s branch
/// multipliers (melee/summon/tile/wall/slow-magic) and the `+num` frame bump
/// (`Player.cs:4451-4486`) are `world_sim::editing::apply_item_animation_secs`,
/// not this helper. The raw helper's callers (the potion/teleport/bug-net
/// `swing_max` timers) still use the unscaled value — a recorded deviation.
pub(crate) fn use_animation_secs(kind: u16) -> f32 {
    // Registered rows keep their `useAnimation` verbatim — 0 is a real value
    // for the 27 `Main.projHook` hook kinds (`Item.cs:41083-41088`); only an
    // unregistered kind falls back to `ResetStats`'s 100.
    let ticks = match registry::get(kind) {
        Some(d) => d.use_animation as u16,
        None => DEFAULT_USE_ANIMATION_TICKS,
    };
    ticks as f32 / 60.0
}

/// The prefix-aware variant: `Item.Prefix` scales `useAnimation` (`spd`,
/// `Item.cs:572`), and the swing paces off the prefixed value
/// (`Player.cs:4451` reads the instance). Falls back to the raw kind when
/// the prefix is absent. Like [`use_animation_secs`], this is the raw
/// prefixed `useAnimation` without `ApplyItemAnimation`'s multipliers/`+num`
/// (c0666 deviation).
pub(crate) fn use_animation_secs_of(kind: u16, prefix: u16) -> f32 {
    if prefix == 0 {
        return use_animation_secs(kind);
    }
    crate::prefix::prefixed_stats(kind, prefix)
        .map(|s| s.use_animation as f32 / 60.0)
        .unwrap_or_else(|| use_animation_secs(kind))
}

/// `Player.ApplyItemTime(sItem)` (`Player.cs:4404-4407` →
/// `SetItemTime(sItem.useTime)`, `:4394-4402`: `itemTime = itemTimeMax =
/// frames`): the kind's `useTime` in seconds at the 60 Hz rate — the ACTION
/// cadence re-arm the mid-swing use arms (the boss spawners / event items,
/// `Player.cs:43759`/`:43925`) read. A kind with `useTime == 0` yields 0.0
/// (`itemTime = 0` immediately, with no animation fallback; e.g. the
/// Grappling Hook 84, `itemdata.rs:354`); an unregistered kind keeps
/// `ResetStats`'s 100 ticks (`Item.cs:41218`, [`DEFAULT_USE_TIME_TICKS`]).
pub(crate) fn use_time_secs(kind: u16) -> f32 {
    match registry::get(kind) {
        Some(d) => d.use_time as f32 / 60.0,
        None => DEFAULT_USE_TIME_TICKS as f32 / 60.0,
    }
}

/// `Item.useStyle` of the kind (`Item.SetDefaults`; the
/// `ItemUseStyleID.cs` constants — 1 Swing, 2 EatFood, 3 Thrust, 4 HoldUp,
/// 5 Shoot, 6 DrinkLong, 7 DrinkOld, 8 GolfPlay, 9 DrinkLiquid, 10 Hidden,
/// 11 MowTheLawn, 12 Guitar, 13 Rapier, 14 RaiseLamp, 15 HoldOrb, 16
/// PlaySound), 0 when unregistered.
pub(crate) fn use_style(kind: u16) -> u8 {
    registry::get(kind).map_or(0, |d| d.use_style)
}

/// `Item.holdStyle` of the kind (`Item.SetDefaults`), 0 when unregistered.
pub(crate) fn hold_style(kind: u16) -> u8 {
    registry::get(kind).map_or(0, |d| d.hold_style)
}

/// `Item.noUseGraphic` (`Item.cs:263`, the field; `ResetStats` defaults it
/// false `:48991`): the held-item DRAW suppression — the use animation still
/// runs (the arm swings, the shot fires) but no item sprite is drawn in the
/// hand. `DrawPlayer_27_HeldItem` returns on it (`PlayerDrawLayers.cs:3089`)
/// and `DrawPlayer_30_BladedGlove` skips on it (`:3760`). The release
/// lanterns/doves (4682/4702), the boomerangs, the spears, the whips, the
/// kites, the golf balls, the bombs and the captured critters all carry it —
/// the projectile IS the visual.
///
/// G3-9: this reads the generated `ItemDef.no_use_graphic` column (G3-2)
/// rather than the old hand census. The census missed the drills that inherit
/// case 2774 (2779 Nebula, 2784 Solar Flare, 3464 Stardust — `Item.cs:
/// 26576-26581`, `:26603-26608`, `:31066-31071`) and the 2778/2783/3463
/// chainsaw clones; the generator now propagates them from the C# bodies and
/// the `DefaultTo*` helpers.
pub(crate) fn no_use_graphic(kind: u16) -> bool {
    registry::get(kind).map_or(false, |d| d.no_use_graphic)
}

/// `Item.noMelee` (`Item.cs:265`, the field; `ResetStats` defaults it false
/// `:48990`): the item deals no melee contact damage, so the melee dust/proc
/// gates must skip it (`Player.ItemCheck_EmitUseVisuals`' frostBurn
/// `:44918`, meleeEnchant `:44925` and magmaStone `:45017` arms all read
/// `sItem.melee && !sItem.noMelee && !sItem.noUseGraphic`).
///
/// G3-1: this reads the generated `ItemDef.no_melee` column (682 rows) rather
/// than a hand-kept census; f8-player-dust's melee-dust gates consume it.
pub(crate) fn no_melee(kind: u16) -> bool {
    registry::get(kind).map_or(false, |d| d.no_melee)
}
// S1-P-i43's not_ammo/fits_ammo_slot/can_fill_empty_ammo_slot copies were
// deduped at gate V4 — the S1-P-i47 canonical block below (the pickup
// predicates section) carries the same Item.cs:1364-1380 seam.

/// `Player.ItemCheck_StartActualUse`'s sound gate (`Player.cs:51681-51682`):
/// `sItem.UseSound != null && !ItemID.Sets.SkipsInitialUseSound[sItem.type]`
/// — the set is `{2350, 4870}` (`ItemID.cs:408`, the Recall Potion / Potion
/// of Return: their cue plays at the teleport, not the use start). Returns
/// the kind's `SOUND_STYLES` index + `useSoundPitch`
/// (`Player.cs:51696`'s `PlaySound(sItem.UseSound, base.Center,
/// sItem.useSoundPitch)`), `None` when the use start is silent.
pub(crate) fn initial_use_sound(kind: u16) -> Option<(u16, f32)> {
    if matches!(kind, 2350 | 4870) {
        return None;
    }
    let d = registry::get(kind)?;
    Some((d.use_sound?, d.use_sound_pitch))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ItemSlot {
    pub(crate) kind: u16,
    pub(crate) name: &'static str,
    pub(crate) count: u32,
    /// The rolled prefix (`Item.prefix`, `Item.cs:302`'s field); 0 = none.
    /// Two slots stack only when both match (`Item.CanStack`,
    /// `Item.cs:42057-42064`: same type AND same prefix).
    pub(crate) prefix: u16,
}

/// `Item.CommonMaxStack` (`Item.cs:82`) �?" the default stack limit applied
/// by `ResetStats`/`SetDefaults` before id-specific overrides.
pub(crate) const COMMON_MAX_STACK: u32 = 9999;
/// Compatibility alias; prefer [`COMMON_MAX_STACK`].
pub(crate) const MAX_STACK: u32 = COMMON_MAX_STACK;

pub(crate) const EMPTY_SLOT: ItemSlot = ItemSlot {
    kind: 0,
    name: "",
    count: 0,
    prefix: 0,
};

impl ItemSlot {
    /// `Item.IsAir` (`Item.cs:379-389`) for the inventory slot snapshot: type 0
    /// or a non-positive stack. `Main.mouseItem.IsAir` reads this in the plain
    /// mouse-text `+34` X offset (`Main.cs:20208-20211`, K8-4).
    pub fn is_air(&self) -> bool {
        self.kind == 0 || self.count == 0
    }

    /// `Item.Clone` (`Item.cs:42029-42032`, S1-F-10): a memberwise copy of the
    /// item instance snapshot.
    pub(crate) fn clone_item(self) -> Self {
        self
    }

    /// `Item.Refresh` (`Item.cs:42137-42150`, S1-F-10, simplified): re-apply
    /// the kind's default name and keep the slot's own `prefix`. The stack is
    /// restored VERBATIM — C# snapshots `int num = this.stack` and writes it
    /// back after `SetDefaults` (`:42142`, `:42147`), so an over-`maxStack`
    /// stack is NOT clamped. Air slots are skipped entirely (`!this.IsAir`,
    /// `:42139`) and keep their fields. The port has no variant system, so
    /// `onlyIfVariantChanged` is ignored and a live slot always refreshes.
    pub(crate) fn refresh(&mut self, _only_if_variant_changed: bool) {
        // `if (!this.IsAir && ...)` (`:42139`): an air slot is untouched.
        if self.is_air() {
            return;
        }
        // `SetDefaults(type)` clamping `type >= ItemID.Count` (6196) to 0
        // (`Item.cs:40861-40864`; `ItemID.cs:13936`): an unregistered kind
        // becomes air 0 ("None"). `Prefix(prefixWeWant)` (`:42146`): the
        // port's `name` is the base name and `prefix` is the roll, so only
        // the name is re-derived; `count`/`prefix` stay as they were.
        if self.kind >= 6196 || registry::get(self.kind).is_none() {
            self.kind = 0;
        }
        self.name = registry::name(self.kind);
    }

    /// `Item.TryAddStack(itemType, ref amountLeftToAdd)` (`Item.cs:41734-41763`,
    /// W4-e24): merge `amount` of `kind` into this slot. `IsAir`
    /// (`kind == 0 || count == 0`) is checked FIRST — an air slot takes the
    /// kind (`SetDefaults`) and absorbs up to `maxStack`, even for a zero
    /// request (`SetDefaults(itemType); amountLeftToAdd -= (stack =
    /// Math.Min(amountLeftToAdd, maxStack)); return true;`, `:41740-41745`);
    /// a matching kind absorbs up to its remaining room; a mismatched kind or
    /// a full stack refuses. Returns whether ANY was added and decrements
    /// `amount` by the absorbed count (the C#'s `ref` out param; the C#
    /// negative clamp `:41736-41739` is vacuous for `u32`). The caller drops
    /// the remainder (`HandleBannerClaimResponse`'s `QuickSpawnItem` overflow).
    pub(crate) fn try_add_stack(&mut self, mut kind: u16, amount: &mut u32) -> bool {
        // `SetDefaults(itemType)` clamps `type >= ItemID.Count` (6196) to 0
        // (`Item.cs:40861-40864`, `ItemID.cs:13936`).
        if kind >= 6196 {
            kind = 0;
        }
        let max = registry::max_stack(kind);
        if self.kind == 0 || self.count == 0 {
            // `IsAir` (`Item.cs:41740-41745`) → `SetDefaults(itemType)`; the
            // fresh slot's stack is the min of the request and the kind's cap
            // (a zero request writes stack 0 and still returns true).
            *self = ItemSlot {
                kind,
                name: registry::name(kind),
                count: (*amount).min(max),
                prefix: 0,
            };
            *amount -= self.count;
            return true;
        }
        if self.kind != kind {
            return false;
        }
        if self.count >= max {
            return false;
        }
        let room = (max - self.count).min(*amount);
        if room == 0 {
            return false;
        }
        self.count += room;
        *amount -= room;
        true
    }
}

/// The `Player.GetItem` target across the port's split carry storage
/// (`Player.cs:39719-39789`, S1-P-i47/G1-7): the main grid, the four coin
/// rows 50..53 and the four ammo rows 54..57.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PickupSlot {
    Inventory(usize),
    Coin(usize),
    Ammo(usize),
}

impl PickupSlot {
    /// The slot this target names (read half).
    #[allow(dead_code)] // the shared fill helper only needs the mutable half
    pub(crate) fn get<'a>(
        self,
        inventory: &'a [ItemSlot; INV],
        coins: &'a [ItemSlot; crate::inv::COINS],
        ammo: &'a [ItemSlot; crate::inv::AMMO],
    ) -> &'a ItemSlot {
        match self {
            PickupSlot::Inventory(i) => &inventory[i],
            PickupSlot::Coin(i) => &coins[i],
            PickupSlot::Ammo(i) => &ammo[i],
        }
    }

    /// The slot this target names (write half).
    pub(crate) fn get_mut<'a>(
        self,
        inventory: &'a mut [ItemSlot; INV],
        coins: &'a mut [ItemSlot; crate::inv::COINS],
        ammo: &'a mut [ItemSlot; crate::inv::AMMO],
    ) -> &'a mut ItemSlot {
        match self {
            PickupSlot::Inventory(i) => &mut inventory[i],
            PickupSlot::Coin(i) => &mut coins[i],
            PickupSlot::Ammo(i) => &mut ammo[i],
        }
    }
}

/// `Player.GetItem`'s grid/coin/ammo passes (`Player.cs:39719-39789`,
/// S1-P-i47/G1-7), consulted one slot at a time by [`fill_pickup`]:
///
/// * `FillAmmo` (`:39653-39717`) runs first for `FitsAmmoSlot` kinds: the
///   forward merge into the ammo rows 54..57, then an EMPTY ammo row when
///   `CanFillEmptyAmmoSlot` says yes.
/// * Occupied-stack merge (`:39742-39753` — `type > 0 && stack < maxStack &&
///   CanStack`): a coin seeds the scan at `num2 = -4` (`:39729-39733`), which
///   remaps to the coin rows 50..53 (`54 + i`) BEFORE the grid 0..49.
/// * Empty hotbar forward 0..9 only for `!isACoin && useStyle != 0`
///   (`:39754-39763`).
/// * Empty reverse: ordinary items scan 49..0 (`num = 50`), coins scan
///   53..0 (`num = 54`, the coin rows first, `:39776-39782`); a favorited
///   incoming item scans forward 0..num instead (`:39764-39773`).
///
/// The stacking rule is `Item.CanStack` (`Item.cs:42057-42064`): same kind
/// AND same prefix. The occupied arms ride `CanItemSlotAcceptPickup`
/// (`Player.cs:39609-39624`, the `GetItem_FillIntoOccupiedSlot` gate
/// `:39877`), so a FAVORITED `OnlyNeedOneInInventory` destination refuses the
/// merge — [`slot_for_pickup_fav`] takes the `App::is_favorite` closure. The
/// unique-stack and void-vault tails are the callers' (unported) arms.
pub(crate) fn slot_for_pickup(
    inventory: &mut [ItemSlot; INV],
    coins: &mut [ItemSlot; crate::inv::COINS],
    ammo: &mut [ItemSlot; crate::inv::AMMO],
    kind: u16,
    prefix: u16,
) -> Option<PickupSlot> {
    slot_for_pickup_fav(inventory, coins, ammo, kind, prefix, false, |_| false)
}

/// The favorite-aware [`slot_for_pickup`] (`fill_pickup_with_favorite`'s
/// worker): the occupied merge arms use `Player.CanItemSlotAcceptPickup`
/// (`Player.cs:39609-39624`, called from `GetItem_FillIntoOccupiedSlot`,
/// `:39877`) so a FAVORITED `OnlyNeedOneInInventory` destination refuses the
/// merge. `favorite` reads the vanilla slot index space (`crate::inv`'s
/// `coin_slot_index`/`ammo_slot_index`); the plain [`slot_for_pickup`] passes
/// `|_| false`, which keeps the pre-guard behaviour for callers that never
/// favorite (a world drop / craft result is never favorited).
pub(crate) fn slot_for_pickup_fav(
    inventory: &mut [ItemSlot; INV],
    coins: &mut [ItemSlot; crate::inv::COINS],
    ammo: &mut [ItemSlot; crate::inv::AMMO],
    kind: u16,
    prefix: u16,
    incoming_favorited: bool,
    favorite: impl Fn(usize) -> bool,
) -> Option<PickupSlot> {
    let max = registry::max_stack(kind);
    let is_a_coin = registry::is_coin(kind);
    // `FillAmmo` (`Player.cs:39655-39660`) merges on the plain `CanStack`
    // triple — no favorite guard. Emptiness is `type <= 0` (`kind == 0`),
    // not `stack == 0`: a `type > 0` stack-0 slot is an occupied match and
    // still merges (`inventory[i].type <= 0 || inventory[i].stack >=
    // inventory[i].maxStack || !Item.CanStack(newItem, inventory[i])`).
    let stacks = |s: &ItemSlot| {
        s.kind != 0 && s.count < max && s.kind == kind && s.prefix == prefix
    };
    // The occupied pass: `type > 0` (an air slot is not an occupied match)
    // + `stack < maxStack` + `CanItemSlotAcceptPickup` (`:39877`). A
    // `type > 0` stack-0 slot IS occupied here (`IsAir` is not this gate),
    // so only `kind != 0` is required — no `count > 0`.
    let merge = |s: &ItemSlot, idx: usize| {
        s.kind != 0 && can_item_slot_accept_pickup(s, kind, prefix, favorite(idx))
    };
    // `FillAmmo` (`Player.cs:39653-39717`).
    if fits_ammo_slot(kind) {
        for j in 0..ammo.len() {
            if stacks(&ammo[j]) {
                return Some(PickupSlot::Ammo(j));
            }
        }
        if can_fill_empty_ammo_slot(kind) {
            if let Some(j) = ammo.iter().position(|s| s.kind == 0) {
                return Some(PickupSlot::Ammo(j));
            }
        }
    }
    // The occupied merge pass. Coin seed: rows 50..53 first (`:39729-39733`
    // seed, `:39742-39753` scan).
    if is_a_coin {
        for j in 0..coins.len() {
            if merge(&coins[j], crate::inv::coin_slot_index(j)) {
                return Some(PickupSlot::Coin(j));
            }
        }
    }
    for i in 0..INV {
        if merge(&inventory[i], i) {
            return Some(PickupSlot::Inventory(i));
        }
    }
    // The usable-kind hotbar arm (`:39754-39763`), coin-gated. Empty is
    // `type == 0` (`GetItem_FillEmptyInventorySlot` refuses `type != 0`,
    // `:39943-39946`), not `stack == 0`.
    if !is_a_coin && use_style(kind) != 0 {
        for i in 0..HOTBAR {
            if inventory[i].kind == 0 {
                return Some(PickupSlot::Inventory(i));
            }
        }
    }
    // The empty-slot pass (`Player.cs:39764-39783`): a FAVORITED incoming
    // item fills the FIRST empty slot forward over `0..num` — grid 0..49
    // then, for a coin (`num = 54`, `:39729-39732`), the coin rows 50..53
    // (`:39764-39773`); an ordinary item scans in reverse, coin rows
    // 53..50 before the grid 49..0 (`:39776-39782`); empty is `type == 0`.
    if incoming_favorited {
        for i in 0..INV {
            if inventory[i].kind == 0 {
                return Some(PickupSlot::Inventory(i));
            }
        }
        if is_a_coin {
            for j in 0..coins.len() {
                if coins[j].kind == 0 {
                    return Some(PickupSlot::Coin(j));
                }
            }
        }
        return None;
    }
    if is_a_coin {
        for j in (0..coins.len()).rev() {
            if coins[j].kind == 0 {
                return Some(PickupSlot::Coin(j));
            }
        }
    }
    for i in (0..INV).rev() {
        if inventory[i].kind == 0 {
            return Some(PickupSlot::Inventory(i));
        }
    }
    None
}

/// `Player.GetItem`'s fill loop over the port's split carry storage: merges
/// into partial stacks up to `maxStack` and dumps the remainder into the first
/// empty slot (`GetItem_FillEmptyInventorySlot`'s whole-item assign,
/// `Player.cs:39941-39968`), running `DoCoins` on a coin-row fill
/// (`Player.cs:39675`/`:39690`/`:39708`/`:39893`/`:39909`/`:39959`). Returns
/// the leftover the caller drops (the C# `GetItem` return item).
pub(crate) fn fill_pickup(
    inventory: &mut [ItemSlot; INV],
    coins: &mut [ItemSlot; crate::inv::COINS],
    ammo: &mut [ItemSlot; crate::inv::AMMO],
    kind: u16,
    prefix: u16,
    count: u32,
) -> u32 {
    fill_pickup_with_favorite(inventory, coins, ammo, kind, prefix, count, false, |_| false, None)
}

/// The favorite-aware [`fill_pickup`]: `favorite` reads the vanilla slot index
/// space, so the occupied merge refuses a favorited `OnlyNeedOneInInventory`
/// destination (`Player.CanItemSlotAcceptPickup`, `Player.cs:39615-39618`).
/// The plain wrapper passes `|_| false`; the App seam (`App::is_favorite`)
/// is the caller that must thread it.
pub(crate) fn fill_pickup_with_favorite(
    inventory: &mut [ItemSlot; INV],
    coins: &mut [ItemSlot; crate::inv::COINS],
    ammo: &mut [ItemSlot; crate::inv::AMMO],
    kind: u16,
    prefix: u16,
    count: u32,
    incoming_favorited: bool,
    favorite: impl Fn(usize) -> bool,
    favorites: Option<&mut Vec<usize>>,
) -> u32 {
    fill_pickup_with_sound(
        inventory, coins, ammo, kind, prefix, count, incoming_favorited, favorite, favorites,
        |_| {},
    )
}

/// [`fill_pickup_with_favorite`] with the per-fill-site `GetItem` chime
/// (`SoundEngine.PlaySound(newItem.IsACoin ? 38 : 7)` at
/// `GetItem_FillIntoOccupiedSlot` `Player.cs:39881`, including a partial merge
/// that keeps the loop going, and `GetItem_FillEmptyInventorySlot` `:39949`):
/// `on_sound(is_coin)` fires once for every slot that accepted part of the
/// stack, so the caller draws the pitch on the same RNG stream per site.
pub(crate) fn fill_pickup_with_sound(
    inventory: &mut [ItemSlot; INV],
    coins: &mut [ItemSlot; crate::inv::COINS],
    ammo: &mut [ItemSlot; crate::inv::AMMO],
    kind: u16,
    prefix: u16,
    count: u32,
    incoming_favorited: bool,
    favorite: impl Fn(usize) -> bool,
    // The positional favourite set (`App.favorite_slots`, C# inventory
    // index order) — `do_coins_fav` drops each slot `DoCoins` converts or
    // airs from it (c5778: `ResetStats` clears `favorited`, `Item.cs:41237`).
    mut favorites: Option<&mut Vec<usize>>,
    mut on_sound: impl FnMut(bool),
) -> u32 {
    let mut left = count;
    // The incoming item's `SetDefaults` clamp (`Item.cs:40861-40864`): an
    // out-of-range type is air 0, which GetItem leaves unfilled.
    let kind = if kind >= 6196 { 0 } else { kind };
    if left == 0 || kind == 0 {
        return 0;
    }
    let max = registry::max_stack(kind);
    while left > 0 {
        let Some(target) =
            slot_for_pickup_fav(inventory, coins, ammo, kind, prefix, incoming_favorited, &favorite)
        else {
            break;
        };
        {
            let slot = target.get_mut(inventory, coins, ammo);
            if slot.kind == 0 {
                // `GetItem_FillEmptyInventorySlot` (`Player.cs:39941-39951`,
                // refuses `inventory[i].type != 0` at `:39943`):
                // `this.inventory[i] = returnItem` — the WHOLE remaining grant
                // lands in the empty slot, with NO `maxStack` clamp (C# keeps
                // an over-max stack as-is). Mirrored by `deposit_pickup`'s
                // empty arm; unlike a split, the empty pass then stops. A
                // `type > 0` stack-0 slot is NOT empty — it merges below.
                *slot = ItemSlot {
                    kind,
                    name: registry::name(kind),
                    count: left,
                    prefix,
                };
                // A09-0061 / `Player.cs:39951`: `inventory[i] = returnItem`
                // carries the incoming `favorited` bit — mirror it into the
                // positional favorite set for the destination slot.
                if incoming_favorited {
                    if let Some(fav) = favorites.as_mut() {
                        let idx = match target {
                            PickupSlot::Inventory(i) => i,
                            PickupSlot::Coin(j) => crate::inv::coin_slot_index(j),
                            PickupSlot::Ammo(j) => crate::inv::ammo_slot_index(j),
                        };
                        if !fav.contains(&idx) {
                            fav.push(idx);
                        }
                    }
                }
                left = 0;
                on_sound(registry::is_coin(kind));
            } else {
                // `GetItem_FillIntoOccupiedSlot` (`:39875-39914`): merge only
                // up to `maxStack` and let the remainder try the next slot.
                let room = max.saturating_sub(slot.count);
                if room == 0 {
                    break;
                }
                // `Player.cs:39881`: the chime fires before the merge, at
                // every accepted occupied slot (a partial merge loops on).
                on_sound(registry::is_coin(kind));
                let take = left.min(room);
                slot.count += take;
                left -= take;
            }
        }
        // `DoCoins` runs after every fill arm (`Player.cs:39675`/`:39690`/
        // `:39708`/`:39893`/`:39909`/`:39959`, and the empty-slot helpers too)
        // — it is a no-op for
        // non-coin types, so only the coin kind pays for the scan.
        if registry::is_coin(kind) {
            let idx = match target {
                PickupSlot::Inventory(i) => i,
                PickupSlot::Coin(j) => INV + j,
                PickupSlot::Ammo(_) => usize::MAX,
            };
            if idx != usize::MAX {
                let mut slots = carry_slots_mut(inventory, coins, None);
                do_coins_fav(&mut slots, idx, favorites.as_mut().map(|f| &mut **f));
            }
        }
    }
    left
}

// --- The pickup predicates (S1-P-i47) ----------------------------------------

/// `ItemID.Sets.IsAPickup` (`ID/ItemID.cs:252`): the hearts/stars/nebula/mana
/// pickups — `Player.ItemSpace` always answers `CanTakeItem` for them
/// (`Player.cs:39542-39547`). Their consume-on-touch effects are i52's.
pub(crate) fn is_a_pickup(kind: u16) -> bool {
    matches!(
        kind,
        58 | 184 | 1734 | 1735 | 1867 | 1868 | 3453 | 3454 | 3455 | 4143
    )
}

/// `Item.notAmmo` (`Item.cs`'s `SetDefaults` cases): the acorn 27 (`:1709`),
/// the coins 71-74 (`:2225-2286`), the sand family 169/370/408/1246
/// (`:3464`/`:5721`/`:6146`/`:15462`) and the ale 353 (`:48384`) carry
/// `ammo > 0` but refuse the ammo slots. No other kind sets the flag.
pub(crate) fn not_ammo(kind: u16) -> bool {
    matches!(kind, 27 | 71..=74 | 169 | 353 | 370 | 408 | 1246)
}

/// `Item.PaintOrCoating` (`Item.cs:346-356`): `paint > 0 || paintCoating > 0`.
pub(crate) fn paint_or_coating(kind: u16) -> bool {
    registry::get(kind).is_some_and(|d| d.paint > 0 || d.paint_coating > 0)
}

/// `Player.FindPaintOrCoating` (`Player.cs:42327-42344`): the paint the held
/// brush/roller applies (and the cursor preview shows, `Main.TryGetAmmo`
/// `Main.cs:45134`). The FIRST stocked `PaintOrCoating` in the ammo slots
/// 54..57 wins; else the first over the whole 0..58 carry range — grid
/// 0..49, coins 50..53, then the ammo slots again. `None` = nothing
/// selected. The port's split arrays (`App.inventory` + `EquipSlots`) keep
/// the C# index order (`inv.rs`'s slot-numbering note).
pub(crate) fn find_paint_or_coating(
    inventory: &[ItemSlot; INV],
    equip: &crate::inv::EquipSlots,
) -> Option<ItemSlot> {
    // `:41929-41935` — `for (int i = 54; i < 58; i++)`.
    for s in equip.ammo.iter() {
        if s.count > 0 && paint_or_coating(s.kind) {
            return Some(*s);
        }
    }
    // `:41936-41942` — `for (int j = 0; j < 58; j++)`.
    for s in inventory
        .iter()
        .chain(equip.coins.iter())
        .chain(equip.ammo.iter())
    {
        if s.count > 0 && paint_or_coating(s.kind) {
            return Some(*s);
        }
    }
    None
}

/// `Main.TryGetAmmo`'s brush/roller arm (`Main.cs:46282-46309`), the paint
/// preview riding the cursor beside the held tool icon
/// (`DrawInterface_40_InteractItemIcon` `:45093-45099`): the brush
/// (1071/1543) offsets the preview by (22, 22), the roller (1072/1544) by
/// (28, 28); the previewed item is `FindPaintOrCoating`'s pick. The C#
/// out-defaults are `Color.White` / scale `0.8f` (`:46285-46286`); the draw
/// site re-reads them through `ammoItem.GetAlpha(ammoColor)`
/// (`:45096`; the spectre tools themselves ride the gFade alpha arm
/// `Item.cs:41443` — `Main.gFade` unported — while a previewed paint
/// takes `GetAlpha`'s default arm, `Item.cs:41515-41531`, white at alpha 0).
///
/// The `FlexibleTileWand` arm (`Main.cs:46302-46307`): a wand whose
/// `ShowsHoverAmmoIcon` is true (`5324/5329/5330/5464/5481`,
/// `FlexibleTileWand.cs:40-98`) previews the first non-air accepted
/// consumable `TryGetPlacementOption` finds (`FlexibleTileWand.cs:176-197`),
/// at offset (28, 28).
pub(crate) fn paint_tool_preview(
    held_kind: u16,
    inventory: &[ItemSlot; INV],
    equip: &crate::inv::EquipSlots,
    mouse_item: &ItemSlot,
) -> Option<(ItemSlot, [f32; 2])> {
    let offset = match held_kind {
        1071 | 1543 => [22.0, 22.0],
        1072 | 1544 => [28.0, 28.0],
        _ => {
            // `Main.cs:46302-46307`: `flexibleTileWand != null &&
            // flexibleTileWand.ShowsHoverAmmoIcon && TryGetPlacementOption`.
            let types = flexible_wand_preview_items(held_kind)?;
            // `FlexibleTileWand.cs:182-195`: scan `inventory[0..59]` (i < 58 + 1)
            // skipping the coin rows 50..53; the port's split arrays put the
            // ammo rows at 54..57 and slot 58 is the cursor-item mirror
            // (`inventory[58] = Main.mouseItem.Clone()`, Player.cs:5125), not
            // the separate `trashItem` field (Player.cs:1480).
            let picked = inventory
                .iter()
                .chain(equip.ammo.iter())
                .chain(std::iter::once(mouse_item))
                .find(|s| s.count > 0 && types.contains(&s.kind))?;
            return Some((*picked, [28.0, 28.0]));
        }
    };
    Some((find_paint_or_coating(inventory, equip)?, offset))
}

/// The consumable item-type sets of the flexible wands whose
/// `ShowsHoverAmmoIcon` stays true (`Item.GetFlexibleTileWand`,
/// `Item.cs:41697-41731`; `FlexibleTileWand.cs:40-98`: the
/// `WithoutAmmoIcon` wands never reach `Main.TryGetAmmo`'s arm). Mirrors
/// `ui::slot::flexible_wand_consumables`' tables (`FlexibleTileWand.cs:199-377`); the consuming-hover set is 5324 Rubble Small, 5329 Rubble Medium,
/// 5330 Rubble Large, 5464 Mitey Titey and 5481 Portable Kiln (4460
/// SandCastleBucket is `WithoutAmmoIcon()`, `:48`).
fn flexible_wand_preview_items(kind: u16) -> Option<&'static [u16]> {
    const RUBBLE_SMALL_ITEMS: [u16; 19] = [
        3, 2, 154, 9, 593, 664, 150, 3271, 3086, 3081, 62, 169, 276, 5114, 5333, 208, 331, 223,
        165,
    ];
    const RUBBLE_MEDIUM_ITEMS: [u16; 24] = [
        195, 62, 331, 3, 154, 71, 72, 73, 181, 180, 177, 179, 178, 182, 593, 9, 150, 3271, 3086,
        3081, 169, 276, 1291, 5667,
    ];
    const RUBBLE_LARGE_ITEMS: [u16; 24] = [
        154, 3, 71, 72, 73, 9, 593, 183, 195, 174, 4144, 150, 989, 1101, 3271, 3086, 3081, 62,
        331, 501, 276, 369, 2171, 59,
    ];
    const MITEY_TITEY_ITEMS: [u16; 13] =
        [664, 3, 1124, 409, 61, 836, 3271, 3086, 3081, 834, 833, 835, 150];
    const PORTABLE_KILN_ITEMS: [u16; 12] =
        [133, 664, 4564, 154, 173, 61, 150, 836, 3272, 1101, 3081, 3271];
    Some(match kind {
        5324 => &RUBBLE_SMALL_ITEMS,
        5329 => &RUBBLE_MEDIUM_ITEMS,
        5330 => &RUBBLE_LARGE_ITEMS,
        5464 => &MITEY_TITEY_ITEMS,
        5481 => &PORTABLE_KILN_ITEMS,
        _ => return None,
    })
}

/// `Item.FitsAmmoSlot` (`Item.cs:1369-1376`): the `GetItem` ammo pre-pass
/// gate (`Player.cs:39345`). A kind with no ammo/bait value (and not the
/// two special ids 530/849, not painted) fits only when it is the ale 353.
pub(crate) fn fits_ammo_slot(kind: u16) -> bool {
    let d = registry::get(kind);
    let ammo = d.map_or(0, |d| d.ammo);
    let bait = d.map_or(0, |d| d.bait);
    if (kind != 0 && ammo <= 0 && bait == 0 && kind != 530 && kind != 849 && !paint_or_coating(kind))
        || not_ammo(kind)
    {
        return kind == 353;
    }
    true
}

/// `Item.CanFillEmptyAmmoSlot` (`Item.cs:1378-1385`): the bait, the painted
/// items and the nine listed kinds never claim an EMPTY ammo slot; the rest
/// fit unless `notAmmo`.
pub(crate) fn can_fill_empty_ammo_slot(kind: u16) -> bool {
    let bait = registry::get(kind).map_or(0, |d| d.bait);
    if bait == 0
        && !paint_or_coating(kind)
        && !matches!(kind, 353 | 849 | 169 | 75 | 23 | 408 | 370 | 1246)
    {
        return !not_ammo(kind);
    }
    false
}

/// `Item.CanBeEquipped` (`Item.cs:1159-1174`): an armour/accessory/hook/
/// mount/pet kind. `Main.projHook` is the aiStyle-7 set
/// (`projectile_id::is_hook_projectile`), `Main.vanityPet`/`lightPet` the
/// buff tables (`buffs.rs`).
fn can_be_equipped(kind: u16) -> bool {
    let Some(d) = registry::get(kind) else {
        return false;
    };
    let hook = d
        .projectile
        .is_some_and(|p| crate::projectile_id::is_hook_projectile(p as i32));
    if d.head_slot < 0
        && d.body_slot < 0
        && d.leg_slot < 0
        && !d.accessory
        && !hook
        && d.mount_type < 0
    {
        if d.buff_type > 0 {
            if !crate::buffs::is_vanity_pet(d.buff_type) {
                return crate::buffs::is_light_pet(d.buff_type);
            }
            return true;
        }
        return false;
    }
    true
}

/// `Item.OnlyNeedOneInInventory` (`Item.cs:1176-1192`) with the
/// `ItemID.Sets.OnlyNeedOneInInventoryOverride` table (`ItemID.cs:1221-1279`):
/// the large gems/capture items force true, the buckets/doll/actuator force
/// false; otherwise a non-consumable is one-per-inventory unless it is a
/// `useStyle 0` non-equippable material.
pub(crate) fn only_need_one_in_inventory(kind: u16) -> bool {
    // The `true` overrides (`ItemID.cs:1223-1266`).
    if matches!(
        kind,
        1522..=1527
            | 3643
            | 3103
            | 3104
            | 856
            | 1299
            | 329
            | 4346
            | 5391
            | 4767
            | 5453
            | 5309
            | 5454
            | 5323
            | 5455
            | 6190
            | 6195
    ) {
        return true;
    }
    // The `false` overrides (`ItemID.cs:1267-1278`).
    if matches!(kind, 205 | 206 | 207 | 1128 | 267 | 849) {
        return false;
    }
    let Some(d) = registry::get(kind) else {
        return false;
    };
    if !d.consumable {
        if d.use_style == 0 {
            return can_be_equipped(kind);
        }
        return true;
    }
    false
}

/// `Item.CanPassivelyStackInWorld` (`Item.cs:49573-49593`) with the
/// `CanPassivelyStackInWorldOverride` table (`ItemID.cs:1283-1307`): the
/// gate on `WorldItem.TryCombiningIntoNearbyItems` (`WorldItem.cs:159`).
pub(crate) fn can_passively_stack_in_world(kind: u16) -> bool {
    let Some(d) = registry::get(kind) else {
        return false;
    };
    if d.max_stack == 1 {
        return false;
    }
    // The overrides: coins/fallen star never, medals/buckets/wire always.
    if matches!(kind, 71..=74 | 75) {
        return false;
    }
    if matches!(kind, 3817 | 205 | 206 | 207 | 1128 | 530) {
        return true;
    }
    if only_need_one_in_inventory(kind) {
        return false;
    }
    // `createTile < 0 && createWall <= 0` — the port's `Option` walls map
    // `None` to the C# stock -1 and `Some(0)` to the C# 0 (both `<= 0`).
    let no_tile = d.tile.is_none();
    let no_wall = d.wall.map_or(true, |w| w == 0);
    if no_tile && no_wall && (d.ammo <= 0 || not_ammo(kind)) && !d.consumable && d.dye <= 0 && !paint_or_coating(kind)
    {
        return d.material;
    }
    true
}

/// `Player.ItemSpaceStatus` (`Player.cs:245-263`): the pull gate's answer —
/// whether the item can be taken at all, and whether its destination is the
/// void vault (the faster `PullItem_ToVoidVault` arm, `:34957-34960`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ItemSpaceStatus {
    pub can_take: bool,
    pub to_void_vault: bool,
}

/// `Player.CanItemSlotAcceptPickup` (`Player.cs:39609-39624`): an empty slot
/// always accepts; a favorited one-per-inventory slot refuses; otherwise a
/// partial `Item.CanStack` match accepts. `favorite` reads the vanilla slot
/// index space (grid 0..50, ammo 54..58 — `App::is_favorite`).
fn can_item_slot_accept_pickup(
    slot: &ItemSlot,
    kind: u16,
    prefix: u16,
    favorited: bool,
) -> bool {
    if slot.kind == 0 {
        return true;
    }
    if favorited && only_need_one_in_inventory(slot.kind) {
        return false;
    }
    slot.count < registry::max_stack(slot.kind) && slot.kind == kind && slot.prefix == prefix
}

/// `Player.ItemSpace` (`Player.cs:39153-39197`, S1-P-i47): the pickup pull
/// gate. `IsAPickup` kinds always fit; the `uniqueStack && HasItem` refusal
/// (`:39159-39162`) is unreachable in vanilla — `uniqueStack` is only ever
/// written `false` (`Item.cs:49046`, no `true` site in the decompile); then
/// the grid scan (`num = 54` for a coin, 50 otherwise — the coin rows are the
/// caller's [`item_space_with_coins`] slice), the `ammo > 0 && !notAmmo` ammo-slot
/// arm (`CanGoIntoAmmoOnPickup`, `:39626-39633`), the ungated same-kind ammo
/// merge scan (`:39574-39580`), and the Cofveve void-vault scan
/// (`ItemSpaceForCofveve`, `:39588-39607`). `vault` is `Some` only when
/// `IsVoidVaultEnabled`; `vault_favorite` reads the vault slot's own
/// `favorited` flag for the Cofveve accept probe (W4-g56 — the vault slots
/// CAN favorite, `canFavoriteAt[32]`; the other callers pass `|_| false`).
pub(crate) fn item_space(
    inventory: &[ItemSlot; INV],
    ammo: &[ItemSlot; crate::inv::AMMO],
    kind: u16,
    prefix: u16,
    favorite: impl Fn(usize) -> bool,
    vault: Option<&crate::bank::BankStore>,
    vault_favorite: impl Fn(usize) -> bool,
) -> ItemSpaceStatus {
    item_space_scan(
        inventory,
        ammo,
        None,
        kind,
        prefix,
        favorite,
        vault,
        vault_favorite,
    )
}

/// The coin-aware [`item_space`]: `Player.ItemSpace` sets `num = 54` for an
/// `IsACoin` and scans the coin rows `inventory[50..54]` too
/// (`Player.cs:39552-39556`). The port keeps the four coin rows in
/// `EquipSlots::coins`, so the grab-pass pull gate must feed them here; the
/// plain [`item_space`] entry stops at the 50-slot grid (the deposit walk in
/// `chest.rs` probes the coin rows itself).
pub(crate) fn item_space_with_coins(
    inventory: &[ItemSlot; INV],
    ammo: &[ItemSlot; crate::inv::AMMO],
    coins: &[ItemSlot; crate::inv::COINS],
    kind: u16,
    prefix: u16,
    favorite: impl Fn(usize) -> bool,
    vault: Option<&crate::bank::BankStore>,
    vault_favorite: impl Fn(usize) -> bool,
) -> ItemSpaceStatus {
    item_space_scan(
        inventory,
        ammo,
        Some(coins),
        kind,
        prefix,
        favorite,
        vault,
        vault_favorite,
    )
}

fn item_space_scan(
    inventory: &[ItemSlot; INV],
    ammo: &[ItemSlot; crate::inv::AMMO],
    coins: Option<&[ItemSlot; crate::inv::COINS]>,
    kind: u16,
    prefix: u16,
    favorite: impl Fn(usize) -> bool,
    vault: Option<&crate::bank::BankStore>,
    vault_favorite: impl Fn(usize) -> bool,
) -> ItemSpaceStatus {
    if is_a_pickup(kind) {
        return ItemSpaceStatus { can_take: true, to_void_vault: false };
    }
    // `int num = 50; if (newItem.IsACoin) num = 54;` (`Player.cs:39552-39556`). With
    // the coin slice the grid scan continues into the four coin rows.
    let grid_len = if registry::is_coin(kind) { INV + crate::inv::COINS } else { INV };
    for i in 0..grid_len {
        let accept = if i < INV {
            can_item_slot_accept_pickup(&inventory[i], kind, prefix, favorite(i))
        } else {
            coins.is_some_and(|coins| {
                let j = i - INV;
                can_item_slot_accept_pickup(
                    &coins[j],
                    kind,
                    prefix,
                    favorite(crate::inv::coin_slot_index(j)),
                )
            })
        };
        if accept {
            return ItemSpaceStatus { can_take: true, to_void_vault: false };
        }
    }
    let d = registry::get(kind);
    if d.is_some_and(|d| d.ammo > 0) && !not_ammo(kind) {
        for j in 0..crate::inv::AMMO {
            // `CanGoIntoAmmoOnPickup` (`Player.cs:39626-39633`): an empty
            // (`type == 0`) ammo slot needs `CanFillEmptyAmmoSlot`; the rest
            // ride the normal accept (`CanItemSlotAcceptPickup`).
            let slot = &ammo[j];
            let ok = if slot.kind == 0 {
                can_fill_empty_ammo_slot(kind)
            } else {
                can_item_slot_accept_pickup(slot, kind, prefix, favorite(crate::inv::ammo_slot_index(j)))
            };
            if ok {
                return ItemSpaceStatus { can_take: true, to_void_vault: false };
            }
        }
    }
    // The ungated merge scan over the ammo rows (`Player.cs:39574-39580`:
    // `inventory[k].type > 0 && inventory[k].stack < inventory[k].maxStack
    // && Item.CanStack(newItem, inventory[k])`).
    for slot in ammo.iter() {
        if slot.kind != 0
            && slot.count < registry::max_stack(slot.kind)
            && slot.kind == kind
            && slot.prefix == prefix
        {
            return ItemSpaceStatus { can_take: true, to_void_vault: false };
        }
    }
    // `ItemSpaceForCofveve` (`Player.cs:39588-39607`). The accept probe reads the
    // vault slot's OWN favorited flag (`CanItemSlotAcceptPickup(item[i],
    // newItem)`, `:39601` — W4-g56: the vault slots CAN favorite).
    if let Some(vault) = vault {
        if crate::bank::can_void_vault_accept(kind) {
            for (i, slot) in vault.iter().enumerate() {
                if can_item_slot_accept_pickup(slot, kind, prefix, vault_favorite(i)) {
                    return ItemSpaceStatus { can_take: true, to_void_vault: true };
                }
            }
        }
    }
    ItemSpaceStatus { can_take: false, to_void_vault: false }
}

/// `Player.GetItem`'s deposit walk for a NON-COIN world pickup
/// (`Player.cs:39719-39789`, S1-P-i47): the `FitsAmmoSlot` → `FillAmmo`
/// pre-pass (`:39734-39741`, `FillAmmo` `:39653-39717` — partial ammo merges
/// forward, then the first empty ammo slot for `CanFillEmptyAmmoSlot`
/// kinds), the occupied grid merge forward 0..49 with the favorite guard, the
/// usable-kind empty hotbar arm, then the empty grid REVERSE scan.
/// `on_fill(index, moved, was_empty)` fires once per accepted slot — the
/// C#'s per-site `PlaySound(7)` + `NotifyItemPickup` (`:39881`/`:39895`/`:39949`/`:39961`,
/// `FillAmmo` `:39663`/`:39710`); `index` is the C# inventory index (grid
/// `i`, ammo `INV + 4 + j`) and `was_empty` is true only for an empty-slot
/// `inventory[i] = returnItem` write (the `newAndShiny` carrier, `:39951`).
/// Returns the remainder the caller keeps in
/// the world (`PickupItem`'s `ReplaceWith`, `:35440`) or routes to the void
/// vault — the vault is `GetItem`'s LAST resort (`:39784`), the caller's
/// step after this walk. The coin arm (`num2 = -4`, `:39729-39733`) is
/// i50's; `DoCoins` (`:39635-39651`) rides with it.
pub(crate) fn deposit_pickup(
    inventory: &mut [ItemSlot; INV],
    ammo: &mut [ItemSlot; crate::inv::AMMO],
    kind: u16,
    prefix: u16,
    count: u32,
    favorite: impl Fn(usize) -> bool,
    on_fill: &mut dyn FnMut(usize, u32, bool),
) -> u32 {
    let mut left = count;
    if left == 0 || kind == 0 {
        return 0;
    }
    let max = registry::max_stack(kind);
    // `FillAmmo` (`Player.cs:39653-39717`): `inventory[i].type <= 0 ||
    // inventory[i].stack >= inventory[i].maxStack || !Item.CanStack(...)`
    // continues — `slot.kind != kind` already covers `type <= 0` (kind != 0
    // here), and a `type > 0` stack-0 slot still merges.
    if fits_ammo_slot(kind) {
        for j in 0..crate::inv::AMMO {
            let slot = &mut ammo[j];
            if slot.count >= max || slot.kind != kind || slot.prefix != prefix {
                continue;
            }
            let moved = left.min(max - slot.count);
            slot.count += moved;
            left -= moved;
            on_fill(INV + 4 + j, moved, false); // `Player.cs:39663` — one chime per merge
            if left == 0 {
                return 0;
            }
        }
        if can_fill_empty_ammo_slot(kind) {
            for (j, slot) in ammo.iter_mut().enumerate() {
                if slot.kind == 0 {
                    *slot = ItemSlot { kind, name: registry::name(kind), count: left, prefix };
                    on_fill(INV + 4 + j, left, true); // `:39710`
                    return 0;
                }
            }
        }
    }
    // The occupied grid pass, forward (`:39742-39753` + `:39875-39914` —
    // `type > 0 && stack < maxStack && CanItemSlotAcceptPickup`).
    for i in 0..INV {
        if left == 0 {
            return 0;
        }
        if inventory[i].kind == 0
            || !can_item_slot_accept_pickup(&inventory[i], kind, prefix, favorite(i))
        {
            continue;
        }
        let room = max.saturating_sub(inventory[i].count);
        let moved = left.min(room);
        inventory[i].count += moved;
        left -= moved;
        on_fill(i, moved, false);
    }
    if left == 0 {
        return 0;
    }
    // The usable-kind empty hotbar arm (`:39754-39763`) —
    // `GetItem_FillEmptyInventorySlot` gates on `type != 0` (`:39943`).
    if use_style(kind) != 0 {
        for i in 0..HOTBAR {
            if inventory[i].kind == 0 {
                inventory[i] = ItemSlot { kind, name: registry::name(kind), count: left, prefix };
                on_fill(i, left, true);
                return 0;
            }
        }
    }
    // The non-favorited empty grid REVERSE scan (`:39774-39783`) — a world
    // drop is never favorited, so the forward arm `:39764-39773` is out.
    for i in (0..INV).rev() {
        if inventory[i].kind == 0 {
            inventory[i] = ItemSlot { kind, name: registry::name(kind), count: left, prefix };
            on_fill(i, left, true);
            return 0;
        }
    }
    left
}

/// `WorldItem.width = height = 16` (`WorldItem.cs:138`, the ctor's
/// `base.width = (base.height = 16)`) — the drop's hitbox side. Keep-one
/// 144 (the e19 round-3 fold, `e2003946b`): the old 14 px stand-in is
/// retired; every probe (grab rect, WetCollision, LavaCollision, conveyor,
/// TileCollision, the repulsion span, the splash width+12) reads the C#
/// 16. The DRAW uses the native frame size anchored bottom-centre in the
/// 16 px box (`Main.cs:39650-39652`); the 14 px stand-in survives only as
/// the synthetic-shader fallback when no sheet size exists.
pub const SIZE: f32 = 16.0;
/// `Player.defaultItemGrabRange = 42` (`Player.cs:2524`), the base of
/// `GetItemGrabRange` (`Player.cs:35467-35503`) — the px margin the grab
/// rectangle expands the player's hitbox by (`:35258`).
pub(crate) const DEFAULT_ITEM_GRAB_RANGE: i32 = 42;
/// `Item.coinGrabRange = 350` / `manaGrabRange = 300` / `lifeGrabRange = 250`
/// / `treasureGrabRange = 150` (`Item.cs:40-46`).
pub(crate) const COIN_GRAB_RANGE: i32 = 350;
pub(crate) const MANA_GRAB_RANGE: i32 = 300;
pub(crate) const LIFE_GRAB_RANGE: i32 = 250;
pub(crate) const TREASURE_GRAB_RANGE: i32 = 150;
/// `Player.itemGrabSpeed = 0.45f` / `itemGrabSpeedMax = 4f`
/// (`Player.cs:2526-2528`) — `PullItem_Common`'s per-tick acceleration and
/// velocity cap (`:35315-35361`).
pub(crate) const ITEM_GRAB_SPEED: f32 = 0.45;
pub(crate) const ITEM_GRAB_SPEED_MAX: f32 = 4.0;
/// `WorldItem.DefaultGrabDelay = 100` (`WorldItem.cs:110`) — the tick count
/// a `GrabDelayForLocalPlayer`/`ForAllPlayers` spawn locks the drop for
/// (`ApplySpawnOwnership`, `:296-330`), decremented per `UpdateItem`
/// (`:450-453`). The old port's 0.35 s age gate had no C# counterpart:
/// tile-break drops spawn `ReserveForLocalPlayer`, which in netMode 0 sets
/// NO delay (`:304-314`).
pub(crate) const DEFAULT_GRAB_DELAY: i32 = 100;
/// `Player.PickupItem`'s heart family (`Player.cs:35392`): the Heart 58, the
/// Candy Apple 1734 (Halloween) and the Candy Cane 1867 (Christmas) — the
/// `Item.NewItem` seasonal remap's products (`Item.cs:41860-41906`).
pub const HEART_KINDS: [u16; 3] = [58, 1734, 1867];
/// `Player.PickupItem`'s star family (`Player.cs:35398`): the Mana Star 184,
/// the Soul Cake 1735 and the Sugar Plum 1868.
pub const STAR_KINDS: [u16; 3] = [184, 1735, 1868];
/// `ItemID.Sets.IsAPickup`'s heart/star subset (`ID/ItemID.cs:252` — the full
/// set also holds the nebula trio 3453-3455 and the Mana Cloak star 4143,
/// whose consume arms landed with W4-f49 lane 12 / W4-d79): `Player.ItemSpace`
/// returns `CanTakeItem: true` unconditionally for them
/// (`Player.cs:39544-39547`) — an inventory-full player still grabs them,
/// and a FULL-life/full-mana player consumes them too (the heal/restore
/// caps; only the star's PULL is gated at full mana,
/// `Player.cs:35274-35280` — the 4143 is NOT in that gate's flag2 list).
#[allow(dead_code)] // the skip-gate caller landed out with W4-f49 lane 12
pub fn is_heart_or_star(kind: u16) -> bool {
    HEART_KINDS.contains(&kind) || STAR_KINDS.contains(&kind)
}
/// `Player.DoCoins` (`Player.cs:39635-39651`, S1-P-i50): a coin slot at
/// exactly 100 of copper/silver/gold (71/72/73) converts to ONE of the next
/// denomination — `SetDefaults(type + 1)` resets the stack to 1 and the
/// prefix to 0 (`Item.cs:2100`/`:2119`; `ResetStats` `Item.cs:41237` also
/// clears `favorited`) — then merges into the first OTHER same-type slot
/// below 54 that has room (`stack++`, the source `TurnToAir`'d, the merge
/// re-run recursively). Platinum (74) never converts (the C# guard excludes
/// it), and the merge scan never reaches the ammo slots 54-57.
/// `i` is the C# `Player.inventory` index (grid 0..50, coins 50..54, ammo
/// 54..58); `slots` is the port's split storage in that same order
/// ([`carry_slots_mut`]).
///
/// Range quirk (accepted deviation, docs/ANALYSIS.md "Audit 4 item-sorting
/// deviations (c5895-c5898)"): the C# loop at `Player.cs:39642-39650` has no `break`.
/// After `TurnToAir` the source is air (type 0, stack 0, maxStack 9999 from
/// `ResetStats`, `Item.cs:41207`), so every LATER empty slot `j`
/// (`type 0 == type 0`, `stack < maxStack`) takes `stack++` (= 1, type stays
/// 0; its recursive `DoCoins(j)` returns at once). `IsAir`
/// (`Item.cs:379-388`) still reads those slots air in C#, so the phantom
/// stack is invisible to gameplay; the port keeps the air slots at
/// `count = 0` (its `count == 0` emptiness checks rely on that) and lets the
/// merged slot become the new `i` — the exact tail recursion. The stored
/// stack of the trailing air slots therefore differs from C# (1 vs 0).
pub(crate) fn do_coins(slots: &mut [&mut ItemSlot], i: usize) {
    do_coins_fav(slots, i, None);
}

/// [`do_coins`] plus the positional favourite set (`App.favorite_slots`, in
/// C# `Player.inventory` index order): the C# `SetDefaults(type + 1)` and
/// `TurnToAir` -> `SetDefaults(0)` both run `ResetStats`, which writes
/// `favorited = false` (`Item.cs:41237`), so every slot converted or aired
/// here loses its favourite (c5778).
pub(crate) fn do_coins_fav(
    slots: &mut [&mut ItemSlot],
    mut i: usize,
    mut favorites: Option<&mut Vec<usize>>,
) {
    loop {
        // `:39637` — `stack != 100 || (type != 71 && type != 72 && type != 73)`.
        if slots[i].count != 100 || !matches!(slots[i].kind, 71 | 72 | 73) {
            return;
        }
        // `:39641` — `SetDefaults(type + 1)`: one coin of the next
        // denomination, prefix cleared (`ResetStats`, `Item.cs:41237`).
        let upgraded = slots[i].kind + 1;
        *slots[i] = ItemSlot {
            kind: upgraded,
            name: registry::name(upgraded),
            count: 1,
            prefix: 0,
        };
        if let Some(fav) = favorites.as_mut() {
            fav.retain(|&f| f != i);
        }
        // `:39642-39650` — the `j < 54` merge scan, ascending.
        let mut merged = None;
        for j in 0..crate::item::INV + crate::inv::COINS {
            if j == i
                || slots[j].kind != upgraded
                || slots[j].count >= registry::max_stack(upgraded)
            {
                continue;
            }
            // `inventory[j].stack++`, `inventory[i].TurnToAir()`, `DoCoins(j)`.
            slots[j].count += 1;
            *slots[i] = EMPTY_SLOT;
            // `TurnToAir` -> `SetDefaults(0)` -> `ResetStats` `favorited = false`.
            if let Some(fav) = favorites.as_mut() {
                fav.retain(|&f| f != i);
            }
            merged = Some(j);
            break;
        }
        match merged {
            Some(j) => i = j,
            None => return,
        }
    }
}

/// The carry slots in C# `Player.inventory` index order — grid 0..50, coin
/// rows 50..54, ammo rows 54..58 (the port's split storage; `Player.cs:1560`'s
/// single 59-slot array, the trash 58 excluded). [`do_coins`] walks this
/// view; the ammo tail is optional (the bank transfers hold no ammo rows —
/// `DoCoins`' merge scan never reads past 54 anyway).
pub(crate) fn carry_slots_mut<'a>(
    inventory: &'a mut [ItemSlot],
    coins: &'a mut [ItemSlot],
    ammo: Option<&'a mut [ItemSlot]>,
) -> Vec<&'a mut ItemSlot> {
    let mut v: Vec<&'a mut ItemSlot> = inventory.iter_mut().chain(coins.iter_mut()).collect();
    if let Some(ammo) = ammo {
        v.extend(ammo.iter_mut());
    }
    v
}

// S1-P-i50 retry note: the former `do_coins_sweep` (a post-fill conversion
// sweep) is REMOVED — its "conversions commute with the fills" claim was
// false. `Player.DoCoins` runs IMMEDIATELY per fill (`Player.cs:39893`/
// `:39909`/`:39959`): a conversion can merge-and-air a coin row that the
// later empty pass (`:39774-39783`, descending) then refills, so a deferred
// sweep changes slot placement. Every fill site now calls [`do_coins_fav`] on
// the slot it just filled, over the [`carry_slots_mut`] view.

/// `WorldItem.UpdateItem`'s air constants (`WorldItem.cs:363-364`):
/// `float gravity = 0.1f; float maxFallSpeed = 7f;` — the wet/shimmer/honey
/// arms override them (`:380-396`), the air case is this pair.
const GRAVITY: f32 = 0.1;
const MAX_FALL: f32 = 7.0;
/// `WorldItem.MoveInWorld` (`WorldItem.cs:854-860`): the horizontal friction
/// `base.velocity.X *= 0.95f` and the snap to rest below `0.1`.
const FRICTION_X: f32 = 0.95;
const FRICTION_EPSILON: f32 = 0.1;

/// `WorldItem.UpdateItem`'s gravity ladder (`WorldItem.cs:364-396`):
/// `(gravity, maxFallSpeed, wetVelocity_scale)` — air 0.1/7/0.5,
/// shimmerWet 0.065/4/0.375 FIRST, honeyWet 0.05/3/0.25, else wet
/// 0.08/5/0.5. `UpdateShimmer` zeroes the gravity for a shimmered drop
/// (`:483`) — the caller applies that override after this pair.
pub fn item_gravity_ladder(wet: bool, shimmer_wet: bool, honey_wet: bool) -> (f32, f32, f32) {
    // `WorldItem.cs:379-396`: the carried wet-family flags are read BEFORE
    // the current-tick probe, so `shimmerWet`/`honeyWet` win even when the
    // drop reads dry this tick (the e19 witness pins the 0.065/4 carried
    // flag). `wet` is only the fallback arm.
    if shimmer_wet {
        (0.065, 4.0, 0.375) // :380-385
    } else if honey_wet {
        (0.05, 3.0, 0.25) // :386-391
    } else if wet {
        (0.08, 5.0, 0.5) // :392-396
    } else {
        (GRAVITY, MAX_FALL, 0.5) // :364-365 + :379
    }
}

/// `ItemID.Sets.ItemNoGravity` (`ItemID.cs:1320`): `CreateBoolSet(520, 521,
/// 575, 549, 548, 547, 3453, 3454, 3455, 3456, 3457, 3458, 3459, 3580, 3581,
/// 4143)` — the souls/fragments/lunar fragments + the Mana pickup 4143 that
/// float (`MoveInWorld`'s no-gravity head, `WorldItem.cs:774-786`): both axes
/// damp ×0.95 with the 0.1 rest snap, NO gravity, NO fall cap.
/// 347 §2.3 keep-one: g15 == e19 byte-equal sets; e19's form wins (it rides
/// the wet-gravity `move_in_world` signature the merge keeps).
const ITEM_NO_GRAVITY: &[u16] = &[
    520, 521, 575, 549, 548, 547, 3453, 3454, 3455, 3456, 3457, 3458, 3459, 3580, 3581, 4143,
];
/// `ItemID.Sets.ItemNoGravity[type]` (`ItemID.cs:1320`).
pub fn item_no_gravity(kind: u16) -> bool {
    ITEM_NO_GRAVITY.contains(&kind)
}

/// The accessory flags `GetItemGrabRange`/`GrabItems` read
/// (`Player.cs:35470-35498`/`:35270-35303`). The Gold Ring's `gold_ring`
/// flag is live (S1-P-i50); the Mana Magnet family landed in S1-P-i52
/// (`player.rs` 2219/2220/2221/4000); the Treasure Magnet 5010 / Hand Of
/// Creation 5126 grants landed in W4-g15 lane 5 (`player.rs`
/// `treasure_magnet`); the Heartreach buff 105 arms `life_magnet`
/// (`player.rs:6518`).
/// (`Player.cs:35470-35498`/`:35270-35303`). ALL grants are live: the
/// `manaMagnet` family (2219/2220/2221/4000, S1-P-i52) + the Heartreach
/// buff-105 `lifeMagnet` arm (i52) + the Treasure Magnet 5010 / Hand Of
/// Creation 5126 (W4-f49) + the Gold Ring (S1-P-i50); the `world_sim/
/// items.rs` grab pass feeds them from the live Player fields each tick
/// (the pre-i52 "unported seam" note is superseded — W4-f49 residuals).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct GrabFlags {
    pub gold_ring: bool,
    pub mana_magnet: bool,
    pub life_magnet: bool,
    pub treasure_magnet: bool,
    /// `difficulty == 3 && FarPlacementRangePower.IsEnabledForPlayer`
    /// (`Player.cs:35498-35501`) — the port's Journey power flag.
    pub journey_far_range: bool,
}

/// `Player.GetItemGrabRange(Item)` (`Player.cs:35467-35503`): the base 42
/// plus the per-accessory/per-kind margins. The 4143 mana-restore pickup
/// gets the mana margin unconditionally (`:35478-35481`); the void lens
/// 3822 +50 (`:35490-35493`); the nebula pickups +100 (`:35494-35497`).
pub(crate) fn get_item_grab_range(kind: u16, flags: GrabFlags) -> i32 {
    let mut num = DEFAULT_ITEM_GRAB_RANGE;
    if flags.gold_ring && registry::is_coin(kind) {
        num += COIN_GRAB_RANGE;
    }
    if flags.mana_magnet && matches!(kind, 184 | 1735 | 1868) {
        num += MANA_GRAB_RANGE;
    }
    if kind == 4143 {
        num += MANA_GRAB_RANGE;
    }
    if flags.life_magnet && matches!(kind, 58 | 1734 | 1867) {
        num += LIFE_GRAB_RANGE;
    }
    if flags.treasure_magnet {
        num += TREASURE_GRAB_RANGE;
    }
    if kind == 3822 {
        num += 50;
    }
    if matches!(kind, 3453 | 3454 | 3455) {
        num += 100; // `ItemID.Sets.NebulaPickup` (`ItemID.cs:1324`)
    }
    if flags.journey_far_range {
        num += 240;
    }
    num
}

/// `Rectangle.Intersects` (XNA): strict edge overlap on both axes — the
/// touching edges do NOT intersect. The C# casts the float positions to
/// int first (`Player.cs:35258`'s `(int)base.position.X`).
pub(crate) fn rects_intersect(
    ax: f32,
    ay: f32,
    aw: f32,
    ah: f32,
    bx: f32,
    by: f32,
    bw: f32,
    bh: f32,
) -> bool {
    let (ax, ay, bx, by) = (ax as i32, ay as i32, bx as i32, by as i32);
    let (aw, ah, bw, bh) = (aw as i32, ah as i32, bw as i32, bh as i32);
    bx < ax + aw && ax < bx + bw && by < ay + ah && ay < by + bh
}

/// `GrabItems`' expanded grab rectangle (`Player.cs:35258`):
/// `new Rectangle((int)position.X - itemGrabRange, (int)position.Y -
/// itemGrabRange, width + itemGrabRange * 2, height + itemGrabRange * 2)`
/// against the drop's 16x16 hitbox. The C# truncates `position` to int
/// BEFORE subtracting the integer `itemGrabRange`; pre-subtracting in `f32`
/// shifts the left/top edge by one near the world origin (truncation of a
/// negative rounds toward zero).
pub(crate) fn grab_rect_intersects(
    px: f32,
    py: f32,
    pw: f32,
    ph: f32,
    range: f32,
    drop_pos: Vec2,
) -> bool {
    rects_intersect(
        (px as i32 - range as i32) as f32,
        (py as i32 - range as i32) as f32,
        pw + range * 2.0,
        ph + range * 2.0,
        drop_pos.x,
        drop_pos.y,
        SIZE,
        SIZE,
    )
}

/// `Player.PullItem_Common` (`Player.cs:35315-35361`): the axis-wise
/// acceleration toward the player — `±itemGrabSpeed` per tick while under
/// the `±itemGrabSpeedMax + playerVx` cap (X only; the Y cap carries no
/// player term, `:35341`/`:35352`), plus the extra `itemGrabSpeed *
/// xPullSpeed` brake while the velocity still points AWAY from the player.
/// `xPullSpeed` is 0.75 for the common arm (`:35303`).
pub(crate) fn pull_item_common(
    drop_center: Vec2,
    vel: &mut Vec2,
    player_center: Vec2,
    player_vx: f32,
    x_pull_speed: f32,
) {
    if player_center.x > drop_center.x {
        if vel.x < ITEM_GRAB_SPEED_MAX + player_vx {
            vel.x += ITEM_GRAB_SPEED;
        }
        if vel.x < 0.0 {
            vel.x += ITEM_GRAB_SPEED * x_pull_speed;
        }
    } else {
        if vel.x > -ITEM_GRAB_SPEED_MAX + player_vx {
            vel.x -= ITEM_GRAB_SPEED;
        }
        if vel.x > 0.0 {
            vel.x -= ITEM_GRAB_SPEED * x_pull_speed;
        }
    }
    if player_center.y > drop_center.y {
        if vel.y < ITEM_GRAB_SPEED_MAX {
            vel.y += ITEM_GRAB_SPEED;
        }
        if vel.y < 0.0 {
            vel.y += ITEM_GRAB_SPEED * x_pull_speed;
        }
    } else {
        if vel.y > -ITEM_GRAB_SPEED_MAX {
            vel.y -= ITEM_GRAB_SPEED;
        }
        if vel.y > 0.0 {
            vel.y -= ITEM_GRAB_SPEED * x_pull_speed;
        }
    }
}

/// `Player.PullItem_Pickup` (`Player.cs:35363-35374`): the magnet/void-vault
/// pull — a `speed`-magnitude vector toward the player's centre, blended
/// into the velocity with weight `1/acc` (`(v*(acc-1) + pull)/acc`).
pub(crate) fn pull_item_pickup(
    drop_center: Vec2,
    vel: &mut Vec2,
    player_center: Vec2,
    speed: f32,
    acc: i32,
) {
    let d = player_center - drop_center;
    let num3 = speed / (d.x * d.x + d.y * d.y).sqrt();
    let pull = d * num3;
    let acc = acc as f32;
    vel.x = (vel.x * (acc - 1.0) + pull.x) / acc;
    vel.y = (vel.y * (acc - 1.0) + pull.y) / acc;
}

/// `NewItemOwnership.GrabDelayForLocalPlayer` (`Item.NewItem`'s ownership
/// argument on the player drop, `Player.cs:5194`): `grabDelayTime = 100`,
/// `grabDelayPlayer = localPlayerIndex` (`WorldItem.cs:315-318`) — the
/// dropping player cannot re-grab for 100 ticks, everyone else can at once.
/// The port's local player index is 0 (S1-P-i51).
pub(crate) const GRAB_DELAY_LOCAL: u8 = 0;
/// `NewItemOwnership.GrabDelayForAllPlayers` — `grabDelayPlayer = 255`
/// (`WorldItem.cs:319-322`); the set is `ItemID.Sets
/// .DropWithGrabDelayForAllPlayers = CreateBoolSet(267)` (`ID/ItemID.cs:179`,
/// the Guide Voodoo Doll alone).
pub(crate) const GRAB_DELAY_ALL: u8 = 255;

/// One armed liquid splash (`WorldItem.cs:886-954` entry / `:965-1033`
/// exit, doc-sweep lane 36): the arm-time gate snapshot + the drop's
/// position. The C# arms run inline inside `MoveInWorld`; the port latches
/// them here and the items pass drains ([`ItemDrop::splash`]) right after
/// the drop's update — same tick, same slot order, the `UpdateItems`
/// stream. The gates are snapshotted because the `:1036-1041` dry clear
/// runs before the drain (the exit arm reads the pre-clear sticky flags).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    /// The `:959` exit arm (vs the `:879` entry arm).
    pub exit: bool,
    /// Entry: the LOCAL `flag2` (`:886`, this tick's LavaCollision);
    /// exit: the sticky `base.lavaWet` (`:965`).
    pub lava: bool,
    /// The sticky `base.shimmerWet` at arm time (`:888`/`:967`).
    pub shimmer: bool,
    /// The sticky `base.honeyWet` at arm time (`:915`/`:994`).
    pub honey: bool,
    /// `base.position` at arm time (the dust box + the sound anchor).
    pub pos: Vec2,
}

#[derive(Clone, Debug)]
pub struct ItemDrop {
    pub kind: u16,
    pub count: u32,
    /// `WorldItem.shimmerTime` (`WorldItem.cs:34`) — the 0..1 ramp while the
    /// drop rests in shimmer liquid; the transform fires above 0.9.
    pub shimmer_time: f32,
    /// `WorldItem.shimmered` (`WorldItem.cs:32`) — the item has transformed at
    /// least once (it floats in the liquid afterwards).
    pub shimmered: bool,
    /// The ramp crossed 0.9 during the last [`Self::update`] — the transform
    /// fires that same tick (`WorldItem.cs:531-534` sets `shimmerTime = 0.9f`
    /// and calls `GetShimmered` inside `UpdateShimmer`).
    pub shimmer_pending: bool,
    /// `Entity.shimmerWet` (`Entity.cs:28`) — the drop's box overlaps shimmer
    /// liquid this tick.
    pub shimmer_wet: bool,
    /// `Entity.wet` — the liquid-overlap flag (`Collision.WetCollision`'s
    /// inset probe, `WorldItem.cs:870-956`, doc-sweep lane 36); the
    /// SpawnShimmeredItem modifier also writes it (`:635`).
    pub wet: bool,
    /// `Entity.honeyWet` (`WorldItem.cs:871-874`) — the honey gravity arm
    /// (`:386-391`).
    pub honey_wet: bool,
    /// `Entity.lavaWet` (`WorldItem.cs:865-869`) — the lava-death gate.
    pub lava_wet: bool,
    /// `Entity.wetCount` (`WorldItem.cs:883-885`/`:1042-1045`): the
    /// 20-tick splash cooldown, decremented every update. The splash
    /// dust/sound arms (`:886-954`/`:965-1033`) are PORTED (doc-sweep
    /// lane 36) — [`Self::splash`], drained by the items pass on the
    /// `UpdateItems` stream at the C# call position.
    pub wet_count: i32,
    /// The entry/exit splash latch (doc-sweep lane 36): `move_in_world`
    /// arms it when `wetCount` resets to 20 (`WorldItem.cs:885` entry /
    /// `:964` exit), snapshotting the arm-time gates + position; the items
    /// pass spends it on [`Self::splash`] after the update (the C# runs the
    /// arms inline — the drain is same-tick, pool-pass order, ANALYSIS 121).
    pub splash_due: Option<Splash>,
    /// The shimmered-repulsion brake (`WorldItem.cs:789-862`'s `flag`):
    /// the items pass runs the slice-level scan ([`Self::repel_shimmered`],
    /// the e19 KEEP form per 379) before the drop's update and parks the
    /// result here; the movement half spends it on the extra
    /// `velocity.X *= 0.8f` and clears it. Transient.
    pub repulsion_brake: bool,
    /// The velocity captured BEFORE the items pass's
    /// [`Self::repel_shimmered`] scan (`WorldItem.cs:388-394` captures
    /// `wetVelocity` before `MoveInWorld`'s repulsion, which only writes
    /// `velocity.X`). [`Self::update`] scales THIS for `wet_vel` when set.
    /// Transient.
    pub repulsion_pre_vel: Option<Vec2>,
    /// The natural roll's prefix (`Item.NewItem`'s `prefix` argument,
    /// `Item.cs:41841-41846`); 0 = none.
    pub prefix: u16,
    /// Top-left of the 16x16 item box, world pixels.
    pub pos: Vec2,
    pub vel: Vec2,
    /// `WorldItem.timeSinceItemSpawned`'s seconds stand-in (the C# counts
    /// ticks, `WorldItem.cs:446-449`); no longer gates pickup — the vanilla
    /// gate is [`Self::grab_delay_time`].
    pub age: f32,
    /// The spawn scatter's third draw (`Item.NewItem`'s velocity triplet,
    /// the port's pinned RNG order). Vanilla draws no positional bob
    /// (`Main.DrawItem` `Main.cs:39642-39838`); the field survives only to
    /// keep the spawn stream's draw count.
    pub phase: f32,
    /// `WorldItem.grabDelayTime` (`WorldItem.cs:26`): ticks the drop refuses
    /// every grabber (255) or one player; decremented per update
    /// (`:450-453`).
    pub grab_delay_time: i32,
    /// `WorldItem.grabDelayPlayer` (`WorldItem.cs:24`): the locked player
    /// index, 255 = all players (`GrabItems`' gate, `Player.cs:35243`).
    pub grab_delay_player: u8,
    /// `WorldItem.enemyGrabDelayTime` (`WorldItem.cs:28`): the monster-grab
    /// lock, decremented per update (`:449-452`). The monster-grab gate
    /// itself (`:405`) is unported (no enemy item grab); the field rides the
    /// `21` wire's bit 3 (`NetMessage.cs:652`/`:665-668`, S1-I-1 wave I).
    pub enemy_grab_delay_time: i32,
    /// `WorldItem.beingGrabbed` (`WorldItem.cs:40`): the pull step sets it;
    /// the next update skips the ground physics and just applies the
    /// velocity (`UpdateItem`'s else arm, `:425-435` → `ApplyMovement`
    /// `:1074-1084`), then clears it.
    pub being_grabbed: bool,
    /// `WorldItem.onConveyor` (`WorldItem.cs:864`'s stored bool): the belt
    /// contact suppresses the draw-side velocity spin (`Main.cs:39653`).
    pub on_conveyor: bool,
    // 347 §2/§3 keep-one: the g15 wet/wetCount/lavaWet/honeyWet field copies
    // deduped onto the e19 declarations above (same C# fields, same maths).
    /// `WorldItem.timeSinceItemSpawned`'s TICK counter (`WorldItem.cs:38`,
    /// incremented at `:437-440` with the 2147483547 cap) — the `% 12`
    /// fallen-star / boss-bag sparkle gate (`:1627`/`:1639`) and the 4143
    /// expiry's `> 300` (`:657`). The seconds stand-in [`Self::age`] stays
    /// for its own consumers.
    pub age_ticks: i32,
    /// `Main.itemFrameCounter[slot]` (`Main.cs:1740`, the 401-entry draw
    /// counter): advanced once per RENDERED frame for each drawn drop by
    /// [`ItemDrop::advance_render_frame`] from the render loop before
    /// [`ItemDrop::draw`] reads the frame, mirroring `DrawItem_AnimateSlot`
    /// (`Main.cs:39634-39640`) in `DrawItem_GetBasics` (`:39577-39623`). The
    /// fixed 60 Hz `tick_age` no longer advances it. The `itemTemplate` frame
    /// index itself is derived by [`item_anim_frame`].
    pub item_frame_counter: i32,
    /// `WorldItem.instanced` (`WorldItem.cs:36`): a per-player loot split drop.
    /// The `SendData(21)` pre-switch refuses to sync it (`NetMessage.cs:92-95`)
    /// — it exists only for its reserved owner. No host spawn path sets it yet
    /// (the instanced-loot split is unported); the `90` client apply carries the
    /// reservation through `net_reserved` (W4-g50).
    pub instanced: bool,
    /// `Item.inner`'s network-tweakable fields (`ItemTweaker`, msg 88,
    /// `MessageBuffer.cs:3400-3462`): `None` = the `SetDefaults` value; the
    /// bitsByte-gated writes overwrite only the flagged ones.
    pub inner: ItemInner,
}

/// `Item.inner`'s mutable per-instance stats (`MessageBuffer.cs:3411-3459`).
/// The port's world drops carry no full `Item` copy, so the tweaked fields
/// live here; `color` also drives the drop's second tinted draw
/// (`Main.cs:39782-39785`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemInner {
    /// `inner.color.PackedValue` (RGBA bytes, bit 0).
    pub color: Option<[u8; 4]>,
    pub damage: Option<u16>,
    pub knock_back: Option<f32>,
    pub use_animation: Option<u16>,
    pub use_time: Option<u16>,
    pub shoot: Option<i16>,
    pub shoot_speed: Option<f32>,
    pub scale: Option<f32>,
    pub ammo: Option<i16>,
    pub use_ammo: Option<i16>,
    pub not_ammo: Option<bool>,
}

// 347 §2.1 — the g15 `SplashKind` enum RETIRED with the splash third form;
// the `Splash` struct carries the resolved kind as its lava/shimmer/honey
// flags (the same `:886-954`/`:965-1033` precedence).

// --- `Main.itemAnimations` / `Main.itemFrameCounter` (G1-6) ------------------

/// `Main.DrawItem_AnimateSlot`'s per-kind wrap (`Main.cs:39634-39640` plus
/// the call sites at `:39582`, `:39600`, `:39606`, `:39613`):
/// `++counter >= ticks * frames` → 0. Kinds with no `DrawItem_AnimateSlot`
/// call never advance (`Main.itemFrameCounter` stays at its initial 0), so
/// they are absent here. 5644 is reset to -1 each draw (`:39617`).
fn item_frame_wrap(kind: u16) -> Option<i32> {
    Some(match kind {
        71..=74 => 6 * 8,                 // `:39593-39602` coin strip
        3858 => 5 * 3,                    // `:39604-39606`
        75 => 5 * (8 * 2 - 1),            // `:39611-39613` ping-pong (15 rows)
        575 | 547 | 520 | 548 | 521 | 549 | 3453 | 3454 | 3455 | 3580 => 6 * 4,
        3581 => 4 * 4,
        _ => return None,
    })
}

/// Advance the per-slot `Main.itemFrameCounter` for one rendered frame.
/// The C# `DrawItem_AnimateSlot` (`Main.cs:39634-39640`) runs once per
/// RENDERED frame from `DrawItem_GetBasics` (`:39577-39623`); the render loop
/// calls it through [`ItemDrop::advance_render_frame`] before [`ItemDrop::draw`].
pub(crate) fn advance_item_frame_counter(kind: u16, counter: &mut i32) {
    if let Some(wrap) = item_frame_wrap(kind) {
        *counter += 1;
        if *counter >= wrap {
            *counter = 0;
        }
    }
}

/// `DrawAnimationVertical.GetFrame(texture, frameCounterOverride)`
/// (`DataStructures/DrawAnimationVertical.cs:41-68`): the override frame is
/// `counter / TicksPerFrame` (integer), wrapped over `frames` (or the
/// ping-pong `frames * 2 - 1`); the returned rect trims 2 px off the height.
fn vertical_frame(counter: i32, ticks: i32, frames: i32, ping_pong: bool) -> (i32, i32, i32) {
    let num = counter / ticks;
    let span = if ping_pong { frames * 2 - 1 } else { frames };
    let mut frame = num % span;
    if ping_pong && frame >= frames {
        frame = frames * 2 - 2 - frame;
    }
    (frame, frames, 2)
}

/// The `Main.itemAnimations[type]` frame (`Main.cs:39624-39627`) — the
/// `(frame_y, rows, trim)` the icon UV needs. `None` = no `DrawAnimation`,
/// i.e. the whole sheet (`texture.Frame()`).
///
/// Registered set (`Main.cs:3854-3892`):
/// * `DrawAnimationVertical(4, 4)` 3581, `(6, 4)` 3580/575/547/520/548/521/
///   549/3453/3454/3455, `(6, 4)` NotActuallyAnimating 4068-4070: the C#
///   `DrawItem_GetBasics` takes the `default:` arm for them (no
///   `DrawItem_AnimateSlot`), then `itemAnimations[type].GetFrame(texture,
///   itemFrameCounter[slot])` (`Main.cs:39624-39626`) takes the override
///   branch of `DrawAnimationVertical.GetFrame`, which ignores
///   `NotActuallyAnimating` and computes `(counter / 6) % 4`
///   (`DrawAnimationVertical.cs:43-58`). `counter` is this drop's own
///   `item_frame_counter` (it never advances for 4068-4070, so a fresh drop
///   draws frame 0; C#'s persistent per-slot counter surviving a drop
///   replacement is not modelled — docs/ANALYSIS.md);
/// * `(5, 8, PingPong)` 75;
/// * every `ItemID.Sets.IsFood` kind as `(int.MaxValue, 3)` — the counter
///   never moves it, frame 0 of three rows;
/// * `DrawAnimationScryingOrb` 5644 `(7, 9)` — the live per-type state
///   machine ([`crate::ui::slot::scrying_orb_frame`], ticked once per game
///   update by `update_item_animations` on `Main.rand`); `DrawItem_GetBasics`
///   sets `itemFrameCounter[slot] = -1` for 5644 (`Main.cs:39615-39618`), so
///   `GetFrame` takes the override -1 arm and returns the live `Frame`
///   (0 in `FrozenCenter`), `Frame(..., frameY, -2)` (c5785/c5787).
/// 3858 is the full `texture.Frame()`; its glowmask half is the animated
/// `Glow_233.Frame(1, 3, 0, itemFrameCounter/5)` (`Main.cs:39604-39610`,
/// resolved by [`world_item_glow_frame`]).
pub(crate) fn item_anim_frame(kind: u16, counter: i32) -> Option<(i32, i32, i32)> {
    match kind {
        71..=74 | 3858 => None,
        75 => Some(vertical_frame(counter, 5, 8, true)),
        575 | 547 | 520 | 548 | 521 | 549 | 3453 | 3454 | 3455 | 3580 => {
            Some(vertical_frame(counter, 6, 4, false))
        }
        3581 => Some(vertical_frame(counter, 4, 4, false)),
        4068 | 4069 | 4070 => Some(vertical_frame(counter, 6, 4, false)),
        5644 => Some((crate::ui::slot::scrying_orb_frame() as i32, 9, 2)),
        _ if crate::sortdata::IS_FOOD.get(kind) => Some((0, 3, 2)),
        _ => None,
    }
}

/// Whether the drop's `itemAnimations` frame (or its glowmask frame) actually
/// changes per tick — the G6 key must carry the counter for these (coins, the
/// fallen star and the soul/nebula strips). 3858's sprite frame is static but
/// its glowmask strip row is `itemFrameCounter / 5` (resolved by
/// [`world_item_glow_frame`], `Main.cs:39608-39609`), so the counter must
/// ride the key; 5644 rides its shared `DrawAnimationScryingOrb` frame
/// ([`crate::ui::slot::scrying_orb_frame`]); food/4068-4070 do not advance.
pub(crate) fn item_frame_visible_animates(kind: u16) -> bool {
    matches!(
        kind,
        71..=74
            | 75
            | 575
            | 547
            | 520
            | 548
            | 521
            | 549
            | 3453
            | 3454
            | 3455
            | 3580
            | 3581
            | 3858
            | 5644
    )
}

/// `Glow_233.Frame(1, 3, 0, itemFrameCounter / 5)` with `Height -= 2`
/// (`Main.cs:39608-39609`, the 3858 glowmask rect): returns the row and the
/// trimmed row height in pixels.
fn glow_233_row(counter: i32, sheet_h: u32) -> (i32, u32) {
    let row_h = sheet_h / 3;
    let row = (counter / 5).clamp(0, 2);
    (row, row_h.saturating_sub(2))
}

/// `Main.DrawItem_GetBasics`'s `glowmaskFrame` on the `Glow_<glowMask>`
/// sheet (`Main.cs:39604-39631`) for the world drop. The rect is the item's
/// own frame (`frame = glowmaskFrame = ...` at `:39626`/`:39630`), EXCEPT
/// 3858's animated three-row `Glow_233` strip (`:39608-39609`). The gate is
/// `item.glowMask != -1 && item.type != 46 && item.type != 5462` with 3779
/// forced to -1 (`:39676`, `:39773-39776`, `:39786`) —
/// [`crate::ui::slot::item_glow_active`]. Returns `(uv, frame_w, frame_h)`.
fn world_item_glow_frame(
    lookups: &assets::Lookups,
    kind: u16,
    frame_src: Option<[i32; 4]>,
    frame_counter: i32,
) -> Option<([f32; 4], f32, f32)> {
    if !crate::ui::slot::item_glow_active(kind) {
        return None;
    }
    let def = registry::get(kind)?;
    if kind == 3858 {
        let rect = lookups.glow_sheets.get("Glow_233")?;
        let (row, h) = glow_233_row(frame_counter, rect.height);
        let row_h = rect.height / 3;
        let uv = lookups.glow_uv(
            "Glow_233",
            0,
            row * row_h as i32,
            rect.width,
            h,
        )?;
        return Some((uv, rect.width as f32, h as f32));
    }
    // A5 C0239 — reuse one name buffer per thread instead of `format!` on
    // every glow item draw (`Lookups::glow_uv`/`glow_frame_uv` take `&str`).
    thread_local! {
        static GLOW_NAME_BUF: std::cell::RefCell<String> =
            const { std::cell::RefCell::new(String::new()) };
    }
    GLOW_NAME_BUF.with(|buf| {
        let mut name = buf.borrow_mut();
        name.clear();
        use std::fmt::Write as _;
        let _ = write!(name, "Glow_{}", def.glow_mask);
        let name = name.as_str();
        if let Some([sx, sy, sw, sh]) = frame_src {
            if sw <= 0 || sh <= 0 {
                return None;
            }
            let uv = lookups.glow_uv(name, sx, sy, sw as u32, sh as u32)?;
            return Some((uv, sw as f32, sh as f32));
        }
        lookups.glow_frame_uv(name)
    })
}

/// `Main.DrawItem`'s frame anchor (`Main.cs:39650-39652`): `vector =
/// frame.Size()/2`, `vector2 = (item.width/2 - vector.X, item.height -
/// frame.Height)`, `vector3 = item.position + vector + vector2`. A
/// `WorldItem`'s box is 16×16 (`WorldItem.cs:138`), so a frame of height
/// `frame_h` lands bottom-centre at `(pos.x + 8, pos.y + 16 - frame_h/2)`.
fn world_drop_center(pos: Vec2, frame_h: f32) -> [f32; 2] {
    [pos.x + SIZE * 0.5, pos.y + SIZE - frame_h * 0.5]
}

/// `Vector2.RotatedBy(angle)` (`Utils.cs:1744-1753`) in f32.
fn rotated_by(v: [f32; 2], angle: f32) -> [f32; 2] {
    let (s, c) = angle.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

/// `item.scale` in `Main.DrawItem`'s badge offsets (`Main.cs:39828`,
/// `:39835`) is `WorldItem.scale => inner.scale` (`WorldItem.cs:100`): a
/// msg 88 scale tweak overrides the `SetDefaults` registry row (A10-0053).
fn drop_item_scale(kind: u16, inner: &ItemInner) -> f32 {
    inner
        .scale
        .unwrap_or_else(|| registry::get(kind).map_or(1.0, |d| d.scale))
}

/// `Item.SetDefaults`'s non-`Color.Transparent` `item.color` rows for the
/// `Main.DrawItem` second pass (`Main.cs:39782-39785`): 22 `[160,145,130,110]`
/// (`Item.cs:1600`), 23 Gel `[0,80,255,100]` (`:1614`), 65
/// `[150,150,150,0]` (`:2028`) and 319 `[123,167,163,255]` (`:4546`); the
/// `[255,255,255,0]` rows 282/286/823/3002/3112/4776
/// (`:4164/4204/9438/23336/24285/33220`) — NOT `Color.Transparent` (which is
/// `(0,0,0,0)`, the `ResetStats` `color = default` at `:41195`), the second
/// pass draws their alpha-0 additive env-light copy; and the player-colour
/// rows 269/270/271 (shirt/pants/hair, `:4008/4014/4020`), 5104-5106 (hair,
/// `:34619`) and 5136/5305 (skin, `:34843`/`:35638`) read the live
/// `Main.player[Main.myPlayer]` colours carried by `player_colors` (same rows
/// as `ui::slot::item_color`).
fn world_item_color(kind: u16, player_colors: crate::ui::PlayerColors) -> Option<[u8; 4]> {
    if let Some(color) = crate::registry::get(kind).and_then(|d| d.color) {
        return Some(color);
    }
    use crate::itemdata::PlayerColorSource::{Hair, Pants, Shirt, Skin};
    Some(match crate::itemdata::player_color_source(kind)? {
        Shirt => player_colors.shirt,
        Pants => player_colors.pants,
        Hair => player_colors.hair,
        Skin => player_colors.skin,
    })
}

/// The `World` → `ShimmerContext` snapshot `Item.CanShimmer` /
/// `WorldItem.GetShimmered` read (the world flags `npc_ai_slime`/`shimmer`
/// consume; same fields as `shimmer::live_context`).
fn shimmer_ctx(world: &World) -> crate::shimmer::ShimmerContext {
    crate::shimmer::ShimmerContext {
        slime_rain: world.slime_rain,
        unlocked_slime_rainbow: world.unlocked_slime_rainbow_spawn,
        downed_moonlord: world.downed_moon_lord,
        downed_skeletron: world.downed_skeletron,
        downed_golem: world.downed_golem,
        moon_phase: world.moon_phase,
        world_crimson: world.crimson,
    }
}

/// The `WorldItem.UpdateItem` state carried between [`ItemDrop::shimmer_phase`]
/// and [`ItemDrop::move_phase`] (`WorldItem.cs:373-422`): the gravity-ladder
/// outputs and the pre-repulsion `wetVelocity`.
pub struct MovePhase {
    gravity: f32,
    max_fall: f32,
    wet_vel: Vec2,
}

impl ItemDrop {
    pub fn new(
        kind: u16,
        count: u32,
        prefix: u16,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        phase: f32,
    ) -> Self {
        Self {
            kind,
            count,
            shimmer_time: 0.0,
            shimmered: false,
            shimmer_pending: false,
            shimmer_wet: false,
            wet: false,
            honey_wet: false,
            lava_wet: false,
            wet_count: 0,
            splash_due: None,
            repulsion_brake: false,
            repulsion_pre_vel: None,
            prefix,
            pos: Vec2::new(x, y),
            vel: Vec2::new(vx, vy),
            age: 0.0,
            phase,
            grab_delay_time: 0,
            // `WorldItem.grabDelayPlayer` (`WorldItem.cs:24`) has no
            // initializer: a fresh drop is 0. `255` is only the explicit
            // `GrabDelayForAllPlayers` arm of `ApplySpawnOwnership`
            // (`WorldItem.cs:319-322`, via `apply_grab_delay`).
            grab_delay_player: 0,
            enemy_grab_delay_time: 0,
            being_grabbed: false,
            on_conveyor: false,
            age_ticks: 0,
            item_frame_counter: 0,
            instanced: false,
            inner: ItemInner::default(),
        }
    }

    /// `Item.IsAir` (`Item.cs:385-395`): type 0 is air, otherwise a non-positive
    /// stack is air. The `SendData(21)` pre-switch reads it to rewrite the send
    /// to `151 SyncItemDespawn` (`NetMessage.cs:96-99`).
    pub fn is_air(&self) -> bool {
        self.kind == 0 || self.count == 0
    }

    /// `WorldItem.ApplySpawnOwnership`'s `GrabDelayForLocalPlayer` /
    /// `GrabDelayForAllPlayers` arms (`WorldItem.cs:306-313`): the 100-tick
    /// lock. `Player.DropSelectedItem` spawns with the local-player delay
    /// (the voodoo doll 267 with the all-players one, `Player.cs:5199`,
    /// `ID/ItemID.cs:179`).
    pub fn apply_grab_delay(&mut self, player: u8) {
        self.grab_delay_time = DEFAULT_GRAB_DELAY;
        self.grab_delay_player = player;
    }

    /// `Item.NewItem`'s `enemyGrabDelayTime` arm (`Item.cs:41949-41952`):
    /// the `ReserveForLocalPlayer` / `GrabDelayForLocalPlayer` ownership
    /// sets the monster-grab clock to `DefaultGrabDelay` (100). W4-g15
    /// lane 5 — the player-drop spawn calls it for the named-player arm
    /// (the `GrabDelayForAllPlayers` arm does NOT set it, `:41949-41952`'s
    /// `ownership == ReserveForLocalPlayer || ownership ==
    /// GrabDelayForLocalPlayer` gate).
    pub fn apply_enemy_grab_delay(&mut self) {
        self.enemy_grab_delay_time = DEFAULT_GRAB_DELAY;
    }

    pub fn center(&self) -> Vec2 {
        self.pos + Vec2::splat(SIZE * 0.5)
    }

    /// `WorldItem.CanShimmerAtPosition` (`WorldItem.cs:756-770`): the RAMP
    /// gate's tile probe — `(int)(Center.X / 16)`, `(int)(position.Y / 16 -
    /// 1f)` (the tile above the drop's top-left), `liquid != 0 && shimmer()`.
    /// Distinct from the shimmered-float rise scan ([`Self::rise_over_shimmer`],
    /// `:493-504`'s two-row centre probe). W4-e19: the C# subtracts 1f BEFORE
    /// the (int) truncation.
    pub fn over_shimmer(&self, world: &World) -> bool {
        let tx = (self.center().x / tr_core::TILE_PX) as i32;
        let ty = (self.pos.y / tr_core::TILE_PX - 1.0) as i32;
        world.tile(tx, ty)
            .is_some_and(|t| tr_core::shimmer::tile_is_shimmer(t))
    }

    /// `WorldItem.CanShimmerAtPosition` (`WorldItem.cs:756-770`): the ramp
    /// gate. The C# first refuses any drop whose `Item.CanShimmer`
    /// (`Item.cs:49448-49464`) cannot transform/decraft/release it — dirt and
    /// the other map-less, recipe-less kinds — and only then runs the tile
    /// probe. Both predicates are pure, so the port checks the cheap tile probe
    /// first and only then the `CanShimmer` chain (same answer, no recipe scan
    /// for dry drops).
    pub fn can_shimmer_at_position(&self, world: &World) -> bool {
        if !self.over_shimmer(world) {
            return false; // `:762-769`
        }
        let ctx = shimmer_ctx(world);
        // `:758-761` — `inner.CanShimmer()`.
        crate::shimmer::can_shimmer(&ctx, self.kind, self.count, registry::make_npc(self.kind))
    }

    /// `WorldItem.UpdateShimmer`'s shimmered-float rise scan
    /// (`WorldItem.cs:493-504`, W4-e19): when NOT `shimmerWet`, the two rows
    /// at the CENTRE (`(int)(Center.X/16)`, `(int)(Center.Y/16)` and `+1`) -
    /// any shimmer liquid cell rises the drop. The old port reused the
    /// ramp's single above-top-left tile (a different probe).
    fn rise_over_shimmer(&self, world: &World) -> bool {
        let tx = (self.center().x / tr_core::TILE_PX) as i32;
        let ty = (self.center().y / tr_core::TILE_PX) as i32;
        (ty..ty + 2).any(|y| {
            world.tile(tx, y)
                .is_some_and(|t| tr_core::shimmer::tile_is_shimmer(t))
        })
    }

    /// `Collision.WetCollision(position, width, height)` (`WorldItem.cs:870`,
    /// `Collision.cs:1572-1651`): the CENTRE-INSET probe — the box shrunk to
    /// `min(10, width) × min(height/2, height)` (integer halves), the liquid
    /// surface drop, the FIRST-cell-wins kind flags and the sloped-tile-under-
    /// liquid arm. Returns `(wet, honey, shimmer)` — the `Collision.honey`/
    /// `Collision.shimmer` statics the caller copies (`:871-877`). The shared
    /// NPC-side port (`npc_ai_slime.rs::wet_collision`, W4-f47 phase 2) is the
    /// engine half; doc-sweep lane 36 retired the full-box stand-in. For the
    /// 16x16 drop box the probe is 10x8 at `(pos.x+3, pos.y+4)` (keep-one
    /// 144: the e19 round-3 box fix; the old 14-box read 10x7 at +2/+4).
    pub fn wet_probe(&self, world: &World) -> (bool, bool, bool) {
        crate::npc_ai_slime::wet_collision(world, self.pos.x, self.pos.y, SIZE as i32, SIZE as i32)
    }

    /// `Collision.WetCollision(position, width, height)`'s bool half
    /// (`WorldItem.cs:870`, `Collision.cs:1572-1651`) — the CARRIED
    /// `base.wet` read the `UpdateItem_VisualEffects` light arms gate on
    /// (`app/frame/draw.rs`'s feed). The faithful centre-inset probe (the
    /// `player::wet_collision` port — the same box maths as
    /// [`Self::wet_probe`]'s `npc_ai_slime` engine, minus the kind statics).
    /// Keep-one 144: the e19 lane's `box_is_wet` name kept (its draw-feed
    /// caller), the doc-sweep 36 deletion retired — both probes clamp their
    /// scan to `height - 40` for every world with `height >= 41`
    /// (`Collision.cs:1597-1598`'s `Utils.Clamp(..., 0, Main.maxTilesY - 40)`),
    /// matching on every real world; `npc_ai_slime::wet_collision`'s
    /// `scan_bottom` falls back to `height - 1` only for synthetic worlds of
    /// 40 rows or fewer (the cross-file unification concerns those only).
    /// Only the carried-flag vs
    /// fresh-probe read differs (the C# light arms read the Entity flag; the
    /// draw feed re-probes — the recorded S1-E-5 draw-side convention).
    pub fn box_is_wet(&self, world: &World) -> bool {
        crate::player::wet_collision(world, self.pos.x, self.pos.y, SIZE, SIZE)
    }

    /// `Collision.LavaCollision(position, width, height)` (`WorldItem.cs:865`,
    /// `Collision.cs:1653-1684`): the FULL-box probe (no inset) against the
    /// liquid-surface-dropped lava cells — the shared player-side port
    /// (`player.rs::lava_collision`). Doc-sweep lane 36 retired the cell-grid
    /// stand-in (it ignored the surface drop).
    pub fn lava_probe(&self, world: &World) -> bool {
        crate::player::lava_collision(world, self.pos.x, self.pos.y, SIZE, SIZE)
    }

    /// Whether the last [`Self::update`]'s `UpdateShimmer` armed the transform
    /// (`WorldItem.cs:528-535` — the C# caps the ramp at 0.9 and fires for the
    /// local player's drops; the port is SP-only, so the fire is unconditional
    /// here and the client re-own branch is out).
    pub fn shimmer_transform_due(&self) -> bool {
        self.shimmer_pending && !self.shimmered
    }

    /// Whether this tick's `UpdateShimmer` 0.9 latch fired (`shimmer_pending`):
    /// the post-loop shimmer pass reads it for every armed drop, including the
    /// Transform arm whose kind/`shimmered`/tail state already applied inline
    /// (`WorldItem.cs:540-544`).
    pub fn shimmer_effects_due(&self) -> bool {
        self.shimmer_pending
    }

    /// `WorldItem.UpdateShimmer` (`WorldItem.cs:455-546`): the shimmered
    /// physics (no gravity, the 0.05 rise over shimmer), the ramp ±0.01 and the
    /// 0.9 trigger check. The dust/light arms are render-layer notes.
    /// `gravity` is the `ref float` the C# zeroes for a shimmered drop
    /// (`:483`) — the movement half reads the overridden value.
    /// `can_trigger` is the `playerIndexTheItemIsReservedFor == Main.myPlayer`
    /// gate (`:534`, A05-0068): a host's unreserved drop ramps to 1f but never
    /// calls `GetShimmered`.
    fn update_shimmer(&mut self, world: &World, dt: f32, gravity: &mut f32, can_trigger: bool) {
        if self.shimmered {
            // `:457-516` - gravity is zero for the transformed item (`:483`).
            *gravity = 0.0; // :483
            // The rise (W4-e19 KEEP per 379): `shimmerWet` directly
            // (`:484-490`), else the two-row centre scan (`:493-504`);
            // floor -4, else the ×0.9 dry damp.
            let over = if self.shimmer_wet {
                true
            } else {
                self.rise_over_shimmer(world)
            };
            if over {
                if self.vel.y > -4.0 {
                    self.vel.y -= 0.05;
                }
            } else {
                self.vel.y *= 0.9;
            }
        }
        if self.shimmer_wet && !self.shimmered && self.can_shimmer_at_position(world) {
            // `WorldItem.cs:529-533` — `shimmerTime += 0.01f; if (> 1f) = 1f`.
            self.shimmer_time += 0.01;
            if self.shimmer_time > 1.0 {
                self.shimmer_time = 1.0;
            }
            // `:540-544` — `else if (shimmerTime > 0.9f) { shimmerTime = 0.9f;
            // GetShimmered(); }`: the trigger caps the ramp at exactly 0.9
            // BEFORE the call, so a refused `GetShimmered` (early return) keeps
            // 0.9 and decays from 0.9, not from the raw 0.91..1.0. The whole
            // block sits inside `if (playerIndexTheItemIsReservedFor ==
            // Main.myPlayer)` (`:534`, A05-0068): without the gate the ramp
            // keeps climbing to 1f and never fires.
            if !can_trigger {
                self.shimmer_pending = false;
            } else if self.shimmer_time > 0.9 {
                self.shimmer_time = 0.9;
                self.shimmer_pending = false;
                // `:540-544` — `GetShimmered()` runs INLINE here, BEFORE
                // `TryCombiningIntoNearbyItems` (`:413`) and `MoveInWorld`
                // (`:422`): the Transform arm's in-place state (`:1720-1726`)
                // and the shared tail (`:1867-1877`: `shimmerTime`, the wet
                // flags, `velocity *= 0.1`) take effect THIS tick. Only the
                // app-wholesale side effects (`ShimmerEffect` dust/sound,
                // spawns, coin luck, world flags) stay in the post-loop pass
                // (`shimmer::apply_due_transforms`).
                let ctx = shimmer_ctx(world);
                let make_npc = registry::make_npc(self.kind);
                if crate::shimmer::can_shimmer(&ctx, self.kind, self.count, make_npc) {
                    match crate::shimmer::resolve_shimmer(&ctx, self.kind, self.count, make_npc) {
                        crate::shimmer::ShimmerOutcome::Transform { new_type } => {
                            self.kind = new_type;
                            self.prefix = 0;
                            self.shimmered = true;
                            self.shimmer_time = if self.count > 0 { 1.0 } else { 0.0 };
                            self.shimmer_wet = true;
                            self.wet = true;
                            self.vel *= 0.1;
                            self.shimmer_pending = true; // post-pass: ShimmerEffect + progression
                        }
                        crate::shimmer::ShimmerOutcome::Nothing
                        | crate::shimmer::ShimmerOutcome::Refused => {}
                        // The app-side arms (coins, 4986/560, the release, the
                        // decraft) keep their existing post-loop apply.
                        _ => self.shimmer_pending = true,
                    }
                }
            } else {
                self.shimmer_pending = false;
            }
        } else if self.shimmer_time > 0.0 {
            // `:538-545` — the decay is NOT gated on `!shimmered`: a
            // transformed drop's 1.0 ramp dries back to 0 over 100 ticks,
            // which is what re-opens `GrabItems`' `shimmerTime != 0` gate
            // (`Player.cs:34911`, S1-P-i47).
            self.shimmer_pending = false;
            self.shimmer_time = (self.shimmer_time - 0.01).max(0.0);
        }
    }

    /// `WorldItem.TryCombiningIntoNearbyItems` (`WorldItem.cs:157-186`,
    /// S1-P-i47): the drop sucks later same-kind drops within the 30 px
    /// Manhattan window into itself, up to its own `maxStack`. The C# scans
    /// `Main.item[whoAmI+1..400]` — the port's list order is the slot order
    /// (the removals are `swap_remove`, a recorded list-vs-array deviation).
    /// The merge lerps position AND velocity by `moved/newStack` toward the
    /// survivor (`:172-174`), and airs the drained source out. The gates:
    /// `shimmerTime == 0`, `CanPassivelyStackInWorld`, `stack < maxStack`
    /// (`:159`); per target `CanStack` + equal `shimmered` (`:167`). The
    /// reservation equality is the net-only term — the caller passes the
    /// `net_reserved` answer (`reserved_elsewhere`, the `:159` gate; the
    /// host owns every drop in SP so it is false there). RNG-free. Returns
    /// the indices the caller must remove
    /// (descending — the caller `swap_remove`s them highest-first so the
    /// lower indices stay valid; the port's compaction deviation).
    /// W4-g15 lane 5 — the reservation gate `playerIndexTheItemIsReservedFor
    /// != Main.myPlayer` (`WorldItem.cs:159`): a drop reserved for ANOTHER
    /// peer does not combine. The port's host owns every drop in SP (the
    /// gate is vacuous there); the MP reservation lives in `net_reserved`
    /// and the caller passes the answer. `reserved_for` is the per-drop
    /// reservation identity (255 = unreserved, `WorldItem.cs:167`'s
    /// `worldItem.playerIndexTheItemIsReservedFor == playerIndexTheItemIsReservedFor`
    /// equality; an empty slice treats every drop as equal).
    pub(crate) fn combine_nearby(
        drops: &mut [ItemDrop],
        i: usize,
        reserved_elsewhere: bool,
        reserved_for: &[u8],
    ) -> Vec<usize> {
        let mut drained = Vec::new();
        let max = registry::max_stack(drops[i].kind);
        if reserved_elsewhere
            || drops[i].shimmer_time != 0.0
            || !can_passively_stack_in_world(drops[i].kind)
            || drops[i].count >= max
        {
            return drained;
        }
        for j in i + 1..drops.len() {
            // `WorldItem.cs:184-187` — `if (stack >= maxStack) { break; }`
            // right after the merge/net-sync tail; the port's `Push`/`Sync` is
            // net-only, so the break follows the drained-source push below.
            // `Item.CanStack` (`Item.cs:42057-42064`) is type + prefix
            // equality; the `!IsAir` gate is `count > 0` (the port's list
            // has no air slots, but a drained source keeps count 0 until
            // the caller removes it). The reservation-equality term
            // (`worldItem.playerIndexTheItemIsReservedFor == this.…`,
            // `:167`) is the MP per-target gate: `reserved_for` carries each
            // drop's reservation identity (255 = unreserved), so a target
            // reserved for a different player never merges.
            let same = drops[j].count > 0
                && drops[j].kind == drops[i].kind
                && drops[j].prefix == drops[i].prefix
                && drops[j].shimmered == drops[i].shimmered
                && reserved_for.get(i).copied().unwrap_or(255)
                    == reserved_for.get(j).copied().unwrap_or(255)
                && ((drops[i].pos.x - drops[j].pos.x).abs()
                    + (drops[i].pos.y - drops[j].pos.y).abs())
                    <= 30.0;
            if !same {
                continue;
            }
            let moved = drops[j].count.min(max - drops[i].count);
            drops[j].count -= moved;
            drops[i].count += moved;
            // `amount = num2 / this.stack` AFTER the add (`:172`).
            let amount = moved as f32 / drops[i].count as f32;
            let (src_pos, src_vel) = (drops[j].pos, drops[j].vel);
            // `Vector2.Lerp(position, worldItem.position, amount)` (`:172-174`)
            // — the SURVIVOR is the lerp start, the drained drop the target.
            drops[i].pos = drops[i].pos.lerp(src_pos, amount);
            drops[i].vel = drops[i].vel.lerp(src_vel, amount);
            if drops[j].count == 0 {
                drained.push(j); // `TurnToAir` (`:175-178`)
            }
            // `:184-187` — the survivor filled: stop scanning.
            if drops[i].count >= max {
                break;
            }
        }
        drained
    }

    /// `WorldItem.MoveInWorld`'s shimmered-item repulsion scan
    /// (`WorldItem.cs:790-847`, W4-e19): the C# scan runs per-drop inside
    /// MoveInWorld on the LIVE velocities — a shimmered drop pushes apart from
    /// every other shimmered drop whose centre lies within the half-width span
    /// on BOTH axes, up to a 50-neighbour budget. The push scales by `span / distance`
    /// (capped at 10) and nudges each side's `velocity.X` by `0.1 * span` toward
    /// separation, bounded at `±3 * span` for self and `±3` for the neighbour
    /// (the equal-centre tie-break uses `±3 * span` for both and only fires for
    /// the lower slot). Returns the C#'s `flag` (any neighbour touched), which
    /// the caller parks in [`Self::repulsion_brake`] for the `velocity.X *= 0.8f` tail
    /// (`:859-862`). Runs on the live slice so neighbours feel the push this
    /// tick; the port's list order stands in for `Main.item` slot order (the
    /// `combine_nearby` deviation). The span is the drop box [`SIZE`] — the
    /// C# 16 (`WorldItem.width = 16`, `:138`; W4-e19 round 3 retired the old
    /// 14 px stand-in).
    pub(crate) fn repel_shimmered(items: &mut [ItemDrop], i: usize) -> bool {
        if !items[i].shimmered {
            return false;
        }
        let mut flag = false;
        let mut budget = 50i32;
        let self_center = items[i].center();
        for j in 0..items.len() {
            // `:795` — skip self and non-shimmered slots (every port drop is
            // active, so the C# `!Main.item[i].active` term is vacuous).
            if j == i || !items[j].shimmered {
                continue;
            }
            // `:799-802` — `if (num-- <= 0) break`: the budget counts only
            // shimmered candidates, 50 of them.
            if budget <= 0 {
                break;
            }
            budget -= 1;
            let other_center = items[j].center();
            // `:803` — `num2 = (width + item[i].width) / 2`.
            let mut span = SIZE;
            let dx = self_center.x - other_center.x;
            let dy = self_center.y - other_center.y;
            // `:804` — both axes must lie within the span.
            if !(dx.abs() <= span) || !(dy.abs() <= span) {
                continue;
            }
            flag = true;
            // `:809-813` — `num2 /= Distance`, capped at 10. A zero distance
            // (coincident centres) divides to +inf and caps to 10, like the C#.
            let dist = (dx * dx + dy * dy).sqrt();
            span /= dist;
            if span > 10.0 {
                span = 10.0;
            }
            let (mut svx, mut ovx) = (items[i].vel.x, items[j].vel.x);
            if self_center.x < other_center.x {
                // `:814-824` — self is left of the neighbour: push self left,
                // neighbour right.
                if svx > -3.0 * span {
                    svx -= 0.1 * span;
                }
                if ovx < 3.0 {
                    ovx += 0.1 * span;
                }
            } else if self_center.x > other_center.x {
                // `:825-835` — self is right: push self right, neighbour left.
                if svx < 3.0 * span {
                    svx += 0.1 * span;
                }
                if ovx > -3.0 {
                    ovx -= 0.1 * span;
                }
            } else if i < j {
                // `:836-846` — coincident X: the lower slot pushes left, the
                // higher right (both bounded at `±3 * span`).
                if svx > -3.0 * span {
                    svx -= 0.1 * span;
                }
                if ovx < 3.0 * span {
                    ovx += 0.1 * span;
                }
            }
            items[i].vel.x = svx;
            items[j].vel.x = ovx;
        }
        flag
    }

    /// One fixed 60 Hz step of `WorldItem.UpdateItem`'s physics half
    /// (`WorldItem.cs:338-453`): the shimmer update, the ground movement and
    /// the grab-delay decrement. The pickup pull/pick lives in the
    /// `GrabItems` step (`world_sim/items.rs`, S1-P-i47) — the C# runs it
    /// from `Player.Update` (`Player.cs:27428`), not from the item update.
    /// `being_grabbed` skips the ground physics for the tick after a pull
    /// (`:425-435`): wet flags clear, the velocity applies raw
    /// (`ApplyMovement`, `:1074-1084`), the flag resets.
    ///
    /// **RNG-free** (W4-g15): the `UpdateShimmer` sparkle (`:459-481`) and the
    /// splash bursts (`:879-1035`) draw `Main.rand`, so they run in the
    /// dedicated `item_dust` drains at their C# positions, not here. This
    /// method keeps the flag/cooldown arithmetic (`move_in_world`'s edge
    /// arms queue [`Self::splash_due`], which [`Self::splash`] drains —
    /// the 347 §2.1 keep-one: e19's `Splash` form).
    pub fn update(&mut self, world: &World, dt: f32) {
        if let Some(mut phase) = self.shimmer_phase(world, dt, true) {
            self.move_phase(world, &mut phase);
        }
        self.tick_delays();
    }

    /// `WorldItem.UpdateItem`'s pre-`MoveInWorld` half (`WorldItem.cs:373-412`):
    /// the age tick, the gravity ladder off the PRE-tick wet flags, the
    /// `wetVelocity` capture, the grabbed arm (`:425-435`) and `UpdateShimmer`
    /// (`:412`, which applies the 0.9 `GetShimmered` transform inline). Returns
    /// the movement state for [`Self::move_phase`], or `None` when the grabbed
    /// arm already ran `ApplyMovement`. The items pass splits the two phases so
    /// the shimmered-repulsion scan (`:801`, inside MoveInWorld) sees the
    /// transformed drop on the trigger tick. `can_trigger` is the
    /// `playerIndexTheItemIsReservedFor == Main.myPlayer` gate (`:534`); the
    /// standalone `update` passes `true`, the items pass `!reserved_elsewhere`.
    pub fn shimmer_phase(&mut self, world: &World, dt: f32, can_trigger: bool) -> Option<MovePhase> {
        self.age += dt;
        // `WorldItem.cs:379-396` — the gravity ladder + the wetVelocity
        // scale, read from the PRE-tick wet flags (the probe that refreshes
        // them runs inside MoveInWorld, `:865-877`, AFTER UpdateShimmer).
        let (mut gravity, max_fall, wet_scale) =
            item_gravity_ladder(self.wet, self.shimmer_wet, self.honey_wet);
        // `WorldItem.cs:388-394` captures `wetVelocity` BEFORE
        // `MoveInWorld`'s repulsion scan; the scan only writes `velocity.X`,
        // so the pre-repulsion velocity parked by the items pass feeds the
        // wet integration.
        let wet_vel_src = if self.repulsion_brake {
            self.repulsion_pre_vel.unwrap_or(self.vel)
        } else {
            self.vel
        };
        let wet_vel = wet_vel_src * wet_scale;
        if self.being_grabbed {
            // `UpdateItem`'s grabbed arm (`WorldItem.cs:425-435`): the wet
            // flags + wetCount clear, the flag resets, ApplyMovement runs
            // with the ladder's wetVelocity (wet is now false → raw).
            self.wet = false;
            self.wet_count = 0;
            self.lava_wet = false;
            self.honey_wet = false;
            self.shimmer_wet = false;
            self.being_grabbed = false;
            self.on_conveyor = false;
            self.pos += self.vel; // ApplyMovement, wet false (`:1082`)
            None
        } else {
            // `UpdateShimmer` (`:403`) reads the PREVIOUS tick's
            // `Entity.shimmerWet` — MoveInWorld's probe (`:875-877`) refreshes
            // it later in this same update. The old pre-update full-box
            // re-probe is retired (doc-sweep lane 36): the flag now carries
            // across ticks exactly like the C# Entity field.
            self.update_shimmer(world, dt, &mut gravity, can_trigger);
            Some(MovePhase {
                gravity,
                max_fall,
                wet_vel,
            })
        }
    }

    /// `WorldItem.MoveInWorld` (`WorldItem.cs:422`): the movement half after
    /// the shimmer phase.
    pub fn move_phase(&mut self, world: &World, phase: &mut MovePhase) {
        self.move_in_world(world, phase.gravity, phase.max_fall, &mut phase.wet_vel);
    }

    /// `WorldItem.UpdateItem`'s end-of-tick clocks (`WorldItem.cs:450-461`):
    /// the grab-delay and enemy-grab-delay decrements (the items pass restores
    /// `grab_delay_time` for the Heroicis grant read and defers its decrement).
    pub fn tick_delays(&mut self) {
        // `WorldItem.cs:441-444` — the grab delay ticks down every update,
        // grabbed or not.
        if self.grab_delay_time > 0 {
            self.grab_delay_time -= 1;
        }
        // `WorldItem.cs:449-452` — the enemy-grab delay ticks down every
        // update too (W4-g15 lane 5). The `timeToKeepReservation` decrement
        // (`:445-448`) is the MP reservation clock — the port's host owns
        // every drop in SP, so it has no live consumer (the net_reserved
        // hold rides the client's `22 ItemOwner` handler).
        if self.enemy_grab_delay_time > 0 {
            self.enemy_grab_delay_time -= 1;
        }
    }

    /// `WorldItem.MoveInWorld` (`WorldItem.cs:772-1072`, W4-f47): the
    /// NoGravity / gravity-friction head, the conveyor bend, the wet probes
    /// (the splash arms latch [`Splash`] for the items pass's drain —
    /// doc-sweep lane 36), the
    /// `ignoreAetheriumPlatforms: true` tile collision, `ApplyMovement`
    /// (the wetVelocity integration) and the slope pass. `gravity` /
    /// `max_fall` / `wet_vel` come from `update`'s ladder (the shimmered
    /// override already applied). The shimmered-repulsion scan runs as the
    /// items pass's per-drop slice call ([`Self::repel_shimmered`], the e19
    /// KEEP form per 379); the flag rides `repulsion_brake` - spent here on the extra ×0.8 X friction.
    fn move_in_world(&mut self, world: &World, gravity: f32, max_fall: f32, wet_vel: &mut Vec2) {
        if !self.shimmered && item_no_gravity(self.kind) {
            // `:774-786` — the floater arm: both axes ×0.95 + the 0.1 snap.
            self.vel.x *= FRICTION_X;
            if self.vel.x.abs() < FRICTION_EPSILON {
                self.vel.x = 0.0;
            }
            self.vel.y *= FRICTION_X;
            if self.vel.y.abs() < FRICTION_EPSILON {
                self.vel.y = 0.0;
            }
        } else {
            // `:849-862` — the gravity fall + cap, the X friction + snap,
            // then the repulsion brake's extra ×0.8.
            self.vel.y = (self.vel.y + gravity).min(max_fall);
            self.vel.x *= FRICTION_X;
            if self.vel.x.abs() < FRICTION_EPSILON {
                self.vel.x = 0.0;
            }
            if self.repulsion_brake {
                self.vel.x *= 0.8; // :859-862
            }
        }
        self.repulsion_brake = false;
        self.repulsion_pre_vel = None;
        // `:864` — the belt contacts bend the velocity before the collision.
        let mut bp = [self.pos.x, self.pos.y];
        let mut bv = [self.vel.x, self.vel.y];
        self.on_conveyor = crate::collision::apply_conveyor_belt_movement_to_velocity(
            world,
            &mut bp,
            &mut bv,
            SIZE as i32,
            SIZE as i32,
        );
        self.pos = Vec2::new(bp[0], bp[1]);
        self.vel = Vec2::new(bv[0], bv[1]);
        // `:865-877` — the probes (doc-sweep lane 36): LavaCollision is the
        // FULL box against the surface-dropped lava cells (`:865`, sticky —
        // only ever SET here); WetCollision is the centre-inset probe whose
        // FIRST overlapping cell wins and sets the honey/shimmer statics
        // (`:870-877`, also sticky). The full-box stand-ins are retired.
        let lava_now = self.lava_probe(world);
        if lava_now {
            self.lava_wet = true; // :866-869
        }
        let (now_wet, honey, shimmer) = self.wet_probe(world);
        if honey {
            self.honey_wet = true; // :871-874
        }
        if shimmer {
            self.shimmer_wet = true; // :875-878
        }
        if now_wet {
            if !self.wet && self.wet_count == 0 {
                self.wet_count = 20; // :883-885
                // `:886-954` — the entry splash: the lava gate reads THIS
                // tick's flag2 (the LOCAL, `:886`), the shimmer/honey gates
                // read the sticky Entity flags. The arms drain post-update
                // on the UpdateItems stream ([`Self::splash`]).
                self.splash_due = Some(Splash {
                    exit: false,
                    lava: lava_now,
                    shimmer: self.shimmer_wet,
                    honey: self.honey_wet,
                    pos: self.pos,
                });
            }
            self.wet = true; // :956
        } else if self.wet {
            self.wet = false; // :961
            if self.wet_count == 0 {
                self.wet_count = 20; // :962-964
                // `:965-1033` — the exit splash reads the STICKY flags
                // (`:965` base.lavaWet) BEFORE the `:1036-1041` dry clear —
                // the snapshot keeps them past the clear for the drain.
                self.splash_due = Some(Splash {
                    exit: true,
                    lava: self.lava_wet,
                    shimmer: self.shimmer_wet,
                    honey: self.honey_wet,
                    pos: self.pos,
                });
            }
        }
        // `:1036-1045` — the dry clear + the wetCount decrement.
        if !self.wet {
            self.lava_wet = false;
            self.honey_wet = false;
            self.shimmer_wet = false;
        }
        if self.wet_count > 0 {
            self.wet_count -= 1;
        }
        // `:1058-1077` — the tile collision with ignoreAetheriumPlatforms.
        // The wet arm copies the blocked axes into wetVelocity; the dry arm
        // just collides.
        let pre = self.vel;
        let tc = crate::collision::tile_collision_opts(
            world,
            [self.pos.x, self.pos.y],
            [self.vel.x, self.vel.y],
            SIZE,
            SIZE,
            false,
            false,
            true,
        );
        self.vel = Vec2::new(tc.vel[0], tc.vel[1]);
        if self.wet {
            if self.vel.x != pre.x {
                wet_vel.x = self.vel.x; // :1052-1055
            }
            if self.vel.y != pre.y {
                wet_vel.y = self.vel.y; // :1056-1059
            }
        }
        // `ApplyMovement` call (`:1078`, helper `:1086-1096`): wet
        // integrates wetVelocity, dry the full velocity.
        if self.wet {
            self.pos += *wet_vel;
        } else {
            self.pos += self.vel;
        }
        // `:1079-1083` — the slope pass (ignoreAetheriumPlatforms true).
        let sc = crate::collision::slope_collision_opts(
            world,
            [self.pos.x, self.pos.y],
            [self.vel.x, self.vel.y],
            SIZE,
            SIZE,
            false,
            true,
        );
        self.pos = Vec2::new(sc.pos[0], sc.pos[1]);
        self.vel = Vec2::new(sc.vel[0], sc.vel[1]);
    }

    /// `WorldItem.cs:437-440` — the `timeSinceItemSpawned` tick (the cap
    /// included). The C# runs it AFTER `UpdateItem_VisualEffects` (`:436`),
    /// so the `% 12` sparkle gate and the 4143 `> 300` expiry read the
    /// PRE-increment value this tick; the items pass calls this after the
    /// visual drains (W4-g15). The animation counter is NOT ticked here: the
    /// C# `DrawItem_AnimateSlot` (`Main.cs:39634-39640`) runs once per
    /// RENDERED drop ([`Self::advance_render_frame`] before [`Self::draw`]).
    pub fn tick_age(&mut self) {
        if self.age_ticks < 2147483547 {
            self.age_ticks += 1;
        }
    }

    /// `Main.DrawItem_AnimateSlot` (`Main.cs:39634-39640`): the once-per-
    /// rendered-frame increment of `Main.itemFrameCounter` for this drop
    /// (`++counter >= ticks*frames` → 0), called by the render loop for every
    /// drawn drop BEFORE [`Self::draw`] reads the frame (the C# increments in
    /// `DrawItem_GetBasics`, `Main.cs:39600-39601`, before the frame pick).
    pub fn advance_render_frame(&mut self) {
        advance_item_frame_counter(self.kind, &mut self.item_frame_counter);
    }

    /// The armed splash's dust + sound arms (`WorldItem.cs:886-954` entry /
    /// `:965-1033` exit, doc-sweep lane 36 — the cited skip retired). The
    /// items pass calls this right after [`Self::update`] with the
    /// `UpdateItems` stream (`Main.cs:18024`'s swap — the C# arms draw
    /// `Main.rand` inline inside `MoveInWorld`). Verbatim per-kind bodies:
    /// * shimmer: 10x dust 308 at `(pos.X-6, pos.Y + height/2 - 8)` box
    ///   `(width+12, 24)`, each `vy -= 4`, `vx *= 2.5`, `scale = 0.8`,
    ///   `noGravity`, then ONE `Next(6)` colour pick (0 → (255,255,210),
    ///   1 → (190,245,255), 2 → (255,150,255), default → (190,175,255));
    ///   `PlaySound(19, x, y, 4)` entry (`:913`) / style 5 exit (`:992`).
    /// * honey: 5x dust 152, `vy -= 1`, `vx *= 2.5`, `scale = 1.3`,
    ///   `alpha = 100`, `noGravity`; `PlaySound(19, x, y)` (style 1).
    /// * water: 10x `Dust.dustWater()` at the same box (exit: NO −8 on Y,
    ///   `:1011`), `vy -= 4`, `vx *= 2.5`, `scale *= 0.8`, `alpha = 100`,
    ///   `noGravity`; style-1 cue.
    /// * lava: 5x dust 35, `vy -= 1.5`, `vx *= 2.5`, `scale = 1.3`,
    ///   `alpha = 100`, `noGravity`; style-1 cue.
    /// The per-dust `NewDust` draws (position pair, velocity pair, frame
    /// `Next(3)`, scale `Next(-20,21)`, the pressure bands) ride the pool
    /// port; the type-308/33/35/152 tweak chains run inside it. The colour
    /// `Next(6)` draws AFTER the spawn — a culled spawn (sentinel) still
    /// spends its colour draw, the C# writes into dust[6000] verbatim.
    /// `water_style` is `Main.waterStyle` (the caller feeds the live
    /// biome style); the sound draws ride the same stream AFTER the dust
    /// loop (the case-19 pitch roll, `LegacySoundPlayer.cs:881-888`).
    pub fn splash(
        &mut self,
        dust: &mut tr_core::particles::DustPool,
        ctx: &tr_core::particles::SpawnCtx,
        world: &World,
        audio: &mut crate::audio::Audio,
        rng: &mut tr_core::unified_random::UnifiedRandom,
        water_style: i32,
    ) {
        let Some(s) = self.splash_due.take() else {
            return;
        };
        use tr_core::particles::Color;
        // The dust box anchor (`:892` etc.): height/2 is the INTEGER half
        // (16/2 = 8, keep-one 144); the exit water arm drops the −8 (`:1011`).
        let half = SIZE as i32 / 2;
        let (count, dtype, dy, scale_mul, scale_set, alpha, y_fix): (
            i32, i32, f32, bool, f32, i32, f32,
        ) = if s.lava {
            (5, 35, -1.5, false, 1.3, 100, -8.0) // :944-953 / :1023-1032
        } else if s.shimmer {
            (10, 308, -4.0, false, 0.8, 0, -8.0) // :890-913 / :969-992
        } else if s.honey {
            (5, 152, -1.0, false, 1.3, 100, -8.0) // :917-926 / :996-1005
        } else {
            let y_fix = if s.exit { 0.0 } else { -8.0 }; // :1011 vs :932
            (10, tr_core::particles::dust_water(water_style), -4.0, true, 0.8, 100, y_fix)
        };
        let anchor = Vec2::new(s.pos.x - 6.0, s.pos.y + half as f32 + y_fix);
        for _ in 0..count {
            let i = dust.new_dust(
                rng, ctx, world, anchor, SIZE as i32 + 12, 24, dtype,
                0.0, 0.0, 0, Color::default(), 1.0,
            );
            let d = dust.slot_mut(i);
            d.velocity.y += dy;
            d.velocity.x *= 2.5;
            if scale_mul {
                d.scale *= scale_set; // the water arm's `scale *= 0.8f`
            } else {
                d.scale = scale_set; // the others SET the scale
            }
            if alpha != 0 {
                // The shimmer arm sets NO alpha (`:890-896`) — the C# leaves
                // NewDust's default 0; the others write 100 explicitly.
                d.alpha = alpha;
            }
            d.no_gravity = true;
            if !s.lava && s.shimmer {
                // `:897-911` / `:976-990` — the colour pick belongs to the
                // SHIMMER arm; the lava arm (which also sets `shimmer` via
                // the sticky flags) wins the gate and draws no colour.
                d.color = match rng.next_max(6) {
                    0 => Color { r: 255, g: 255, b: 210, a: 255 },
                    1 => Color { r: 190, g: 245, b: 255, a: 255 },
                    2 => Color { r: 255, g: 150, b: 255, a: 255 },
                    _ => Color { r: 190, g: 175, b: 255, a: 255 },
                };
            }
        }
        // The cue: shimmer entry style 4 (`:913`), exit style 5 (`:992`);
        // every other arm the 3-arg overload's default style 1
        // (`SoundEngine.cs:102`).
        let style = Self::splash_cue_style(&s);
        audio.play_splash_sound(style, s.pos.x as i32 as f32, s.pos.y as i32 as f32, rng);
    }

    /// The `play_splash_sound` style index for an armed splash: the lava arm
    /// keeps the 3-arg overload's default style 1 (`SoundEngine.cs:102`,
    /// `WorldItem.cs:944-953` / `:1023-1032`) even when the sticky shimmer
    /// flag is also set — lava wins the gate. Shimmer entry is style 4
    /// (`:913`), shimmer exit style 5 (`:992`); everything else style 1.
    fn splash_cue_style(s: &Splash) -> i32 {
        if s.lava {
            1
        } else if s.shimmer {
            if s.exit { 5 } else { 4 }
        } else {
            1
        }
    }

    /// Draws the drop in world space. Vanilla has NO positional bob —
    /// `Main.DrawItem` (`Main.cs:39642-39837`) draws at the resting position
    /// with the velocity spin `rotation = velocity.X * 0.2f` (`:39653`),
    /// suppressed on a conveyor (`item.onConveyor`) or after a shimmer
    /// transform (`:39654-39657`). The rotation pivots on the frame centre
    /// (`vector = frame.Size()/2`, `:39650-39652`). Returns the quad count.
    ///
    /// W4-g15 lane 5 — the draw-side family the single-quad pass skipped:
    /// * the shimmer colour fade (`:39661-39674`): a `shimmered` drop draws
    ///   `255*(1-shimmerTime)` on ALL channels; a ramping one scales its lit
    ///   colour by `(1-shimmerTime)` (the per-channel byte truncation),
    /// * the aura echo copies (`:39707-39767`): the boss bags / the fallen
    ///   star / the mana-cloak star orbit tinted ghost copies (the
    ///   `timeSinceItemSpawned/240 + GlobalTimeWrappedHourly*0.04` phase, the
    ///   `%4`/`%5` triangle radius pulse),
    /// * the large-gem/amber pulse (`:39768-39772`): 1522-1527/3643 draw
    ///   `(250,250,250, mouseTextColor/2)` at `mouseTextColor/1000 + 0.8`,
    /// * the shimmered additive second copy (`:39778-39781`): alpha 0 rides
    ///   the premultiplied pipeline as additive (the pylon-ring convention).
    /// `mouse_text_color` is `Main.mouseTextColor`; `anim_time % 3600` is
    /// `Main.GlobalTimeWrappedHourly` (the caller folds it).
    /// `ess_scale` is `Main.essScale` (the ItemIconPulse/58/184/4143 scale
    /// arm, `ItemSlot.cs:3782-3799`), `disco` is `Main.DiscoR/G/B`;
    /// `player_colors` is `Main.player[Main.myPlayer]`'s shirt/pants/hair/skin
    /// colours (`Item.SetDefaults`'s `item.color` rows for the second pass,
    /// `Main.cs:39782-39785`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        r: &mut tr_render::SpriteRenderer,
        lookups: &assets::Lookups,
        light: &LightMap,
        style: &LightStyle,
        anim_time: f32,
        mouse_text_color: u8,
        ess_scale: f32,
        disco: [u8; 3],
        // `Main.LocalPlayer.miscCounter` (`Player.cs:29538-29545`, wrapped
        // 0..300 by `Player.Update`; 0 when there is no local player).
        misc_counter: u32,
        player_colors: crate::ui::PlayerColors,
    ) -> u32 {
        // `Main.cs:39604-39631` — the frame. Coins use the `Coin_<n>` strip
        // (`TextureAssets.Coin`, `:39593-39603`); every `itemAnimations`
        // kind uses its vertical frame (`:39624-39631`); everything else the
        // whole sheet (`texture.Frame()`).
        let mut frame_dims: Option<(f32, f32)> = None;
        let mut frame_src: Option<[i32; 4]> = None;
        let uv = if let Some(coin) = registry::coin_index(self.kind) {
            // `DrawItem_AnimateSlot(slot, 6, 8)` + `_coinOnWorldAnimation`
            // (`Main.cs:39598-39602`): frame = counter / 6 mod 8.
            let frame = self.item_frame_counter / 6 % 8;
            match lookups.coin_anim_world_uv(coin, frame) {
                Some((uv, w, h)) => {
                    frame_dims = Some((w, h));
                    // `_coinOnWorldAnimation` is `DrawAnimationVertical(6, 8)`:
                    // the trimmed frame height is `fh - 2`, so `fh = h + 2`.
                    frame_src = Some([0, frame * (h as i32 + 2), w as i32, h as i32]);
                    Some(uv)
                }
                None => lookups.coin_uv(coin),
            }
        } else if let Some((frame_y, rows, trim)) =
            item_anim_frame(self.kind, self.item_frame_counter)
        {
            match lookups.item_icon_frame(self.kind, frame_y, rows, trim) {
                Some((uv, w, h)) => {
                    frame_dims = Some((w, h));
                    frame_src = lookups.item_icon(self.kind).map(|(_, iw, ih)| {
                        let fh = ih as i32 / rows;
                        [0, frame_y * fh, w as i32, h as i32]
                    });
                    Some(uv)
                }
                None => lookups.item_icon(self.kind).map(|(uv, _, _)| uv),
            }
        } else if let Some((uv, w, h)) = lookups.item_icon(self.kind) {
            // Non-animated drops keep the native texture frame
            // (`frame = texture.Frame()`, `Main.cs:39630`): size and
            // bottom-centre anchor both come from the real sheet.
            frame_dims = Some((w, h));
            frame_src = Some([0, 0, w as i32, h as i32]);
            Some(uv)
        } else if registry::projectile(self.kind).is_some() {
            lookups.shuriken_uv()
        } else if let Some(wall) = registry::place_wall(self.kind) {
            lookups.wall_icon_uv(wall)
        } else if let Some(tile) = registry::place_tile(self.kind) {
            lookups.plain_tex(tile).map(|t| t.uv)
        } else {
            None
        };
        let Some(uv) = uv else {
            return 0;
        };
        // `Main.cs:39659` — `Lighting.GetColor(item.Center.ToTileCoordinates())`:
        // the CENTRE cell, not the top-left one.
        let tx = ((self.pos.x + SIZE * 0.5) / TILE_PX) as i32;
        let ty = ((self.pos.y + SIZE * 0.5) / TILE_PX) as i32;
        let l = light.get(tx, ty);
        let c = style.shade(l, tx, ty, anim_time);
        // `Main.cs:39653-39657` — the spin, gated by conveyor/shimmered.
        let rot = if self.on_conveyor || self.shimmered {
            0.0
        } else {
            self.vel.x * 0.2
        };
        // `Main.cs:39650-39652` — the frame anchor: `vector = frame.Size()/2`,
        // `vector2 = (16/2 - vector.X, 16 - frame.Height)`, so the native
        // frame is bottom-centre anchored in the 16 px box. The 14 px
        // stand-in is only the synthetic-shader fallback (no sheet size).
        const VIS: f32 = SIZE - 2.0;
        let (vis_w, vis_h) = frame_dims.unwrap_or((VIS, VIS));
        let center = if frame_dims.is_some() {
            world_drop_center(self.pos, vis_h)
        } else {
            [self.pos.x + SIZE * 0.5, self.pos.y + SIZE * 0.5]
        };
        // `Main.cs:39660` — `currentColor = item.inner.GetAlpha(color)`, then
        // the `:39661-39674` shimmer fade over the resulting RGBA.
        // `Main.gFade` (the ghost items 1446/1506/1507/1543-1545,
        // `Item.cs:41437-41443`) replays the C# f32 accumulator
        // (`Main.cs:722-726`, :19849-19869) from the monotonic 60 Hz update
        // tick count: 0-start ramp then the 1020-tick steady cycle. Not from
        // `anim_time`, which wraps at 3600 s and would replay the ramp (A5 C0238).
        let g_fade = world_item_g_fade();
        let def_alpha = registry::get(self.kind).map_or(0, |d| d.alpha);
        let lit_bytes = [
            (c[0] * 255.0) as u8,
            (c[1] * 255.0) as u8,
            (c[2] * 255.0) as u8,
            255,
        ];
        let alpha4 = crate::render::te_furniture::item_get_alpha(
            self.kind,
            def_alpha,
            g_fade,
            disco,
            lit_bytes,
        );
        let mut col = shimmer_fade_color(
            [
                alpha4[0] as f32 / 255.0,
                alpha4[1] as f32 / 255.0,
                alpha4[2] as f32 / 255.0,
                alpha4[3] as f32 / 255.0,
            ],
            self.shimmered,
            self.shimmer_time,
        );
        // `Main.cs:39675` — `ItemSlot.GetItemLight(ref currentColor, ref
        // scale, item.inner)` (`ItemSlot.cs:3760-3801`). `scale` starts 1 and
        // only the pulse arms write it.
        let mut scale = 1.0f32;
        {
            let cb = [
                (col[0] * 255.0) as u8,
                (col[1] * 255.0) as u8,
                (col[2] * 255.0) as u8,
                (col[3] * 255.0) as u8,
            ];
            let (light_c, light_scale) =
                crate::render::te_furniture::get_item_light(cb, self.kind, ess_scale, disco);
            col = [
                light_c[0] as f32 / 255.0,
                light_c[1] as f32 / 255.0,
                light_c[2] as f32 / 255.0,
                light_c[3] as f32 / 255.0,
            ];
            scale *= light_scale;
        }
        // `Main.cs:39768-39772` — the large gems (1522-1527) and Large Amber
        // (3643) pulse override the colour and SET the scale (after
        // GetItemLight).
        if matches!(self.kind, 1522..=1527 | 3643) {
            let (c2, s2) = mana_crystal_pulse(mouse_text_color, self.shimmer_time);
            col = c2;
            scale = s2;
        }
        let mut quads = 0u32;
        let half = [vis_w * 0.5 * scale, vis_h * 0.5 * scale];
        // `Main.cs:39707-39767` — the aura echo copies, drawn BEFORE the
        // main sprite (the offsets/tints ride `aura_echo_offsets_into`).
        // A5 C0239 — the per-thread scratch Vec avoids a fresh allocation
        // on every drop draw.
        let gtw = anim_time % 3600.0;
        AURA_ECHO_BUF.with(|buf| {
            let mut echoes = buf.borrow_mut();
            aura_echo_offsets_into(self.kind, self.age_ticks, gtw, &mut echoes);
            for &(off, col4) in echoes.iter() {
                let pos = [
                    center[0] + off[0] - half[0],
                    center[1] + off[1] - half[1],
                ];
                r.push_sprite_origin_rot(
                    pos,
                    [vis_w * scale, vis_h * scale],
                    uv,
                    col4,
                    rot,
                    half,
                );
                quads += 1;
            }
        });
        if self.kind == 4143 {
            // `:39766` — the white 128-alpha copy at the anchor, BEFORE the
            // lit main draw.
            r.push_sprite_origin_rot(
                [center[0] - half[0], center[1] - half[1]],
                [vis_w * scale, vis_h * scale],
                uv,
                [1.0, 1.0, 1.0, 128.0 / 255.0],
                rot,
                half,
            );
            quads += 1;
        }
        // The main lit sprite (the g15 draw family rides ON this quad; the
        // scale multiplies the visual size, the C# anchors by the frame).
        if rot == 0.0 && scale == 1.0 {
            r.push_sprite(
                [center[0] - vis_w * 0.5, center[1] - vis_h * 0.5],
                [vis_w, vis_h],
                uv,
                col,
            );
        } else {
            r.push_sprite_origin_rot(
                [center[0] - half[0], center[1] - half[1]],
                [vis_w * scale, vis_h * scale],
                uv,
                col,
                rot,
                half,
            );
        }
        quads += 1;
        // `Main.cs:39778-39781` — the shimmered additive copy: the same
        // tint with A=0 (the premultiplied pipeline adds it, the pylon
        // glow-ring convention).
        if self.shimmered {
            let add = [col[0], col[1], col[2], 0.0];
            if rot == 0.0 && scale == 1.0 {
                r.push_sprite(
                    [center[0] - vis_w * 0.5, center[1] - vis_h * 0.5],
                    [vis_w, vis_h],
                    uv,
                    add,
                );
            } else {
                r.push_sprite_origin_rot(
                    [center[0] - half[0], center[1] - half[1]],
                    [vis_w * scale, vis_h * scale],
                    uv,
                    add,
                    rot,
                    half,
                );
            }
            quads += 1;
        }
        // `Main.cs:39782-39785` — a non-`Color.Transparent` `item.color`
        // draws the drop a second time tinted `item.inner.GetColor(color)`
        // over the RAW lighting `color` (`:39659`, before GetAlpha/shimmer).
        if let Some(item_color) = self
            .inner
            .color
            .or_else(|| world_item_color(self.kind, player_colors))
        {
            let g = crate::render::te_furniture::item_get_color(item_color, lit_bytes);
            let c2 = [
                g[0] as f32 / 255.0,
                g[1] as f32 / 255.0,
                g[2] as f32 / 255.0,
                g[3] as f32 / 255.0,
            ];
            if rot == 0.0 && scale == 1.0 {
                r.push_sprite(
                    [center[0] - vis_w * 0.5, center[1] - vis_h * 0.5],
                    [vis_w, vis_h],
                    uv,
                    c2,
                );
            } else {
                r.push_sprite_origin_rot(
                    [center[0] - half[0], center[1] - half[1]],
                    [vis_w * scale, vis_h * scale],
                    uv,
                    c2,
                    rot,
                    half,
                );
            }
            quads += 1;
        }
        // `Main.cs:39676` / `:39786-39825` — the glow-mask overlay: the
        // `Glow_<Item.glowMask>` sheet over `glowmaskFrame` at the item
        // anchor, origin `glowmaskFrame.Size()/2`, the main `scale`, tinted
        // `color2` (White, the 5670/5671 phase pair, 5146 Disco, 5669 lerp,
        // 3858 `(255,255,255,63)*0.75`, the Trusty Pal hue).
        if let Some((glow_uv, gw, gh)) = world_item_glow_frame(
            lookups,
            self.kind,
            frame_src,
            self.item_frame_counter,
        ) {
            let shoot = registry::get(self.kind)
                .and_then(|d| d.projectile)
                .unwrap_or(0);
            let pulse = crate::ui::UiPulse {
                // `Main.LocalPlayer.miscCounter` (`Player.cs:29538-29545`,
                // `Main.cs:39803` `LocalPlayer.miscCounter % 100` for 5669,
                // `Item.cs:41289` `miscCounterNormalized` for 5670/5671):
                // the caller threads the local player's 0..300 counter in.
                misc_counter,
                disco,
                global_time: anim_time % 3600.0,
                ess_scale,
                g_fade,
                ..Default::default()
            };
            let to_col = |c: [u8; 4]| {
                [
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                    c[3] as f32 / 255.0,
                ]
            };
            let glow_size = [gw * scale, gh * scale];
            let glow_origin = [glow_size[0] * 0.5, glow_size[1] * 0.5];
            let glow_pos = [
                center[0] - glow_origin[0],
                center[1] - glow_origin[1],
            ];
            let tint = crate::ui::slot::item_glow_tint(self.kind, shoot, pulse);
            r.push_sprite_origin_rot(
                glow_pos,
                glow_size,
                glow_uv,
                to_col(tint),
                rot,
                glow_origin,
            );
            quads += 1;
            if matches!(self.kind, 5670 | 5671) {
                // `:39819-39824`: the second copy at `GetPhaseColor(shoot,
                // drawColor: true)` (A 127).
                let second =
                    crate::ui::slot::phase_color(shoot, pulse.misc_counter, true);
                r.push_sprite_origin_rot(
                    glow_pos,
                    glow_size,
                    glow_uv,
                    to_col(second),
                    rot,
                    glow_origin,
                );
                quads += 1;
            }
        }
        // `Main.cs:39826-39829` — the TrapSigned wire badge: the Wires
        // `(4,58,8,8)` cell at `center + frame.Size().RotatedBy(num - π/2) *
        // 0.45 * item.scale`, origin (4,4), rotation 0.
        if crate::id_tables::item_trap_signed(self.kind) {
            if let Some(wire) = lookups.wire.as_ref() {
                let item_scale = drop_item_scale(self.kind, &self.inner);
                let off = rotated_by(
                    [vis_w, vis_h],
                    rot - std::f32::consts::FRAC_PI_2,
                );
                let px = center[0] + off[0] * 0.45 * item_scale;
                let py = center[1] + off[1] * 0.45 * item_scale;
                let uv_w = crate::assets::uv_rect(wire, lookups.atlas_size, 4, 58, 8, 8);
                r.push_sprite([px - 4.0, py - 4.0], [8.0, 8.0], uv_w, col);
                quads += 1;
            }
        }
        // `Main.cs:39830-39836` — the `Extra[258]` unsafe indicator: whole
        // frame at `center + (frame.Size()*0.45 + (-4,-4)).RotatedBy(num -
        // π/2) * item.scale`, origin frame.Size()/2, rotation num.
        if crate::id_tables::item_draw_unsafe_indicator(self.kind) {
            if let Some(rect) = lookups.extra_258.as_ref() {
                if let Some(uv_u) = lookups.hud_uv(Some(rect)) {
                    let item_scale = drop_item_scale(self.kind, &self.inner);
                    let off = rotated_by(
                        [vis_w * 0.45 - 4.0, vis_h * 0.45 - 4.0],
                        rot - std::f32::consts::FRAC_PI_2,
                    );
                    let (w, h) = (rect.width as f32, rect.height as f32);
                    let half_u = [w * 0.5, h * 0.5];
                    let px = center[0] + off[0] * item_scale - half_u[0];
                    let py = center[1] + off[1] * item_scale - half_u[1];
                    r.push_sprite_origin_rot(
                        [px, py],
                        [w, h],
                        uv_u,
                        col,
                        rot,
                        half_u,
                    );
                    quads += 1;
                }
            }
        }
        quads
    }
}

/// `Main.gFade` / `Main.gFader` / `Main.gFadeDir` (`Main.cs:722-726`,
/// `DoUpdate_AnimateVisualPlayerAura` `Main.cs:19849-19869`, called once per
/// update at `Main.cs:17422`): the C# state is a persistent f32 accumulator
/// seeded at `gFader = 0`, `gFadeDir = 1`, stepped with
///   dir 1: `gFader += 0.1f; gFade = (byte)gFader; if (gFade > 150) dir = 0`
///   dir 0: `gFader -= 0.1f; gFade = (byte)gFader; if (gFade < 100) dir = 1`.
/// The port keeps no ticking static, so replay the same f32 operations from
/// the app clock's 60 Hz tick count. The 0→99 start-up ramp lasts the first
/// 1000 updates (byte 0 at ticks 0..9, first 99 at tick 991, first 100 at
/// tick 1001, first 151 at tick 1510), after which the `(gFader, dir)` pair
/// repeats exactly every 1020 updates (byte 150 occurs 18 times per cycle
/// and 151 once — `0.1f` is not exact in f32).
pub(crate) fn main_g_fade(anim_time: f32) -> u8 {
    main_g_fade_ticks((anim_time.max(0.0) * 60.0) as i64)
}

/// [`main_g_fade`] from a monotonic 60 Hz update tick count instead of the
/// wrapped `GlobalTimeWrappedHourly` seconds: `DoUpdate_AnimateVisualPlayerAura`
/// (`Main.cs:17422`) ticks once per game update and `Main.gFade` is static
/// state that never resets at the 3600 s wrap (A07-0233).
///
/// A5 C0239 — the C# `gFade` byte is updated once per update tick and read
/// O(1) by every draw site (`Main.cs:722-726`, `:19849-19869`); replaying
/// the 0..=2020-step f32 loop per call was a hot-path tax (ItemDrop::draw
/// per drop/frame, UI pulses, player layers, jars). The last `(ticks, fade)`
/// pair is memoised per thread: all draws of one frame share the same tick,
/// so the replay runs once per tick instead of once per call. Out-of-order
/// tick queries simple recompute the exact same byte.
thread_local! {
    static G_FADE_CACHE: std::cell::Cell<(i64, u8)> =
        const { std::cell::Cell::new((i64::MIN, 0)) };
}

pub(crate) fn main_g_fade_ticks(ticks: i64) -> u8 {
    const RAMP_TICKS: i64 = 1000;
    const CYCLE_TICKS: i64 = 1020;
    if ticks <= 0 {
        return 0;
    }
    if let Some(fade) = G_FADE_CACHE.with(|c| {
        let (t, fade) = c.get();
        (t == ticks).then_some(fade)
    }) {
        return fade;
    }
    // Replay at most the ramp plus one full steady-state cycle; the state at
    // update 1000 equals the state at update 2020 (period 1020).
    let n = if ticks >= RAMP_TICKS {
        RAMP_TICKS + (ticks - RAMP_TICKS) % CYCLE_TICKS
    } else {
        ticks
    };
    let mut fader = 0.0f32;
    let mut dir = 1u8;
    let mut fade = 0u8;
    for _ in 0..n {
        if dir == 1 {
            fader += 0.1f32;
            fade = fader as u8;
            if fade > 150 {
                dir = 0;
            }
        } else {
            fader -= 0.1f32;
            fade = fader as u8;
            if fade < 100 {
                dir = 1;
            }
        }
    }
    G_FADE_CACHE.with(|c| c.set((ticks, fade)));
    fade
}

/// The world-drop read of `Main.gFade` (`Item.cs:41443`): driven by the
/// monotonic 60 Hz update tick (`ui::slot::item_animation_tick`, advanced once
/// per update by `update_item_animations` like
/// `DoUpdate_AnimateVisualPlayerAura`, `Main.cs:17422`), NOT the wrapped
/// `anim_time` - so the hourly wall-clock wrap does not reset the ramp
/// (A5 C0238).
fn world_item_g_fade() -> u8 {
    main_g_fade_ticks(crate::ui::slot::item_animation_tick() as i64)
}

/// `Main.DrawItem`'s shimmer colour fade (`Main.cs:39661-39674`; `:39654-39657`
/// the `shimmered` spin zero), W4-g15
/// lane 5 / G1-4. The C# writes BYTES on ALL FOUR channels: a `shimmered`
/// drop replaces each with `(byte)(255f * (1 - shimmerTime))`; a ramping one
/// scales the `GetAlpha` colour per channel with the same truncation. The
/// port's tint is the 0..1 float the pipeline multiplies — the byte
/// round-trip keeps the truncation (`(byte)(c*255)` then `*(1-t)` then
/// `/255`). `lit` is the `Item.GetAlpha` RGBA (the caller applies it first).
pub(crate) fn shimmer_fade_color(lit: [f32; 4], shimmered: bool, shimmer_time: f32) -> [f32; 4] {
    if shimmered {
        let v = (255.0 * (1.0 - shimmer_time)) as u8 as f32 / 255.0;
        [v, v, v, v]
    } else if shimmer_time > 0.0 {
        let mut col = lit;
        for ch in col.iter_mut() {
            let b = (*ch * 255.0) as u8;
            *ch = (b as f32 * (1.0 - shimmer_time)) as u8 as f32 / 255.0;
        }
        col
    } else {
        lit
    }
}

/// `Main.DrawItem`'s large-gem/amber pulse (`Main.cs:39768-39772`), W4-g15
/// lane 5 (the ids are the large gems 1522-1527 / Large Amber 3643; the fn
/// name is historical): they draw `(250, 250, 250, mouseTextColor/2)`
/// (integer division) at scale `(int)mouseTextColor/1000 + 0.8`; a live
/// shimmer ramp scales all four channels by `(1 - shimmerTime)` with the
/// per-channel byte truncation (`:39770`). Returns (colour, scale).
pub(crate) fn mana_crystal_pulse(mouse_text_color: u8, shimmer_time: f32) -> ([f32; 4], f32) {
    let v = 250.0 / 255.0;
    // `Main.mouseTextColor / 2` — INTEGER division (`:39770`).
    let half = (mouse_text_color / 2) as f32;
    let a = half / 255.0;
    let col = if shimmer_time > 0.0 {
        let f = 1.0 - shimmer_time;
        let vb = (250.0 * f) as u8 as f32 / 255.0;
        let ab = (half * f) as u8 as f32 / 255.0;
        [vb, vb, vb, ab]
    } else {
        [v, v, v, a]
    };
    let scale = (mouse_text_color as i32 as f32) / 1000.0 + 0.8;
    (col, scale)
}

/// `Main.DrawItem`'s aura echo copies (`Main.cs:39707-39766`), W4-g15
/// lane 5: the boss bags (`ItemID.Sets.BossBag`), the fallen star 75 and
/// the mana-cloak star 4143 orbit tinted ghost copies about the draw
/// anchor. The phase is `timeSinceItemSpawned/240 +
/// GlobalTimeWrappedHourly*0.04`; the radius pulse is the `%period/2`
/// triangle folded to 0.5..1. Each copy sits at
/// `(0, radius).RotatedBy((k + phase) * 2π) * pulse` with a FIXED colour
/// (no light). Returns (offset, colour) pairs in draw order — the caller
/// adds the anchor and spins each copy with the main sprite's `rot`.
/// `gtw` is `Main.GlobalTimeWrappedHourly` (`anim_time % 3600`).
///
/// A5 C0239 — the body is [`aura_echo_offsets_into`] over a reusable buffer.
pub(crate) fn aura_echo_offsets(kind: u16, age_ticks: i32, gtw: f32) -> Vec<([f32; 2], [f32; 4])> {
    let mut out = Vec::new();
    aura_echo_offsets_into(kind, age_ticks, gtw, &mut out);
    out
}

thread_local! {
    /// Reusable aura-echo scratch buffer for [`ItemDrop::draw`] (A5 C0239).
    static AURA_ECHO_BUF: std::cell::RefCell<Vec<([f32; 2], [f32; 4])>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Buffer-writing form of [`aura_echo_offsets`] (A5 C0239): clears `out` and
/// pushes the copies; no allocation once `out` has grown.
pub(crate) fn aura_echo_offsets_into(
    kind: u16,
    age_ticks: i32,
    gtw: f32,
    out: &mut Vec<([f32; 2], [f32; 4])>,
) {
    out.clear();
    // (radius, k-step, pulse period, tint) per ring, in the C# draw order.
    let rings: &[(f32, f32, f32, [u8; 4])] = if crate::entity_lights::BOSS_BAG.contains(&kind) {
        // `:39707-39726` — 4 copies at radius 8 step 0.25, then 3 at
        // radius 4 step 0.34; the `%4` triangle.
        &[
            (8.0, 0.25, 4.0, [90, 70, 255, 50]),
            (4.0, 0.34, 4.0, [140, 120, 255, 77]),
        ]
    } else if kind == 75 {
        // `:39727-39746` — the fallen star: the same two rings, the `%5`
        // triangle, the blue tints.
        &[
            (8.0, 0.25, 5.0, [50, 50, 255, 50]),
            (4.0, 0.34, 5.0, [120, 120, 255, 127]),
        ]
    } else if kind == 4143 {
        // `:39747-39766` — the mana-cloak star: TWO 0.34 rings (8 then 4),
        // the `%5` triangle (the white 128-alpha main copy is the caller's).
        &[
            (8.0, 0.34, 5.0, [30, 30, 155, 60]),
            (4.0, 0.34, 5.0, [60, 60, 127, 57]),
        ]
    } else {
        return;
    };
    let phase = age_ticks as f32 / 240.0 + gtw * 0.04;
    out.reserve(7);
    for &(radius, step, period, tint) in rings {
        // `Main.cs:39711-39712` `% 4f / 2f`, `:39731-39732`/`:39751-39752` `% 5f / 2.5f` — the
        // divisor is `period / 2`, NOT a fixed 2.0 (G1-2).
        let mut pulse = gtw % period / (period * 0.5);
        if pulse >= 1.0 {
            pulse = 2.0 - pulse;
        }
        pulse = pulse * 0.5 + 0.5;
        let col = [
            tint[0] as f32 / 255.0,
            tint[1] as f32 / 255.0,
            tint[2] as f32 / 255.0,
            tint[3] as f32 / 255.0,
        ];
        // The C# `for (float k = 0f; k < 1f; k += step)` — the f32
        // accumulation is load-bearing (0.34 lands 3 copies).
        let mut k = 0.0f32;
        while k < 1.0 {
            // `(num6 + num4) * ((float)Math.PI * 2f)` — the f32 sum times
            // the f32 2π; `RotatedBy` takes the double angle and casts its
            // cos/sin to f32 (`Utils.cs:1675-1684`).
            let ang = ((k + phase) * (std::f32::consts::PI * 2.0)) as f64;
            // `(0, radius).RotatedBy(ang)`: `(-sin·r, cos·r)`.
            let off = [
                -(ang.sin() as f32) * radius * pulse,
                (ang.cos() as f32) * radius * pulse,
            ];
            out.push((off, col));
            k += step;
        }
    }
}

/// Hash of the item list for the G6 world-range key; includes the animation
/// step, the velocity spin's source (`Main.cs:39653`'s `velocity.X * 0.2`)
/// and its conveyor suppression (`on_conveyor` holds the spin at 0) so a
/// rolling or released drop redraws.
///
/// W4-g15 lane 5 — the new draw inputs ride the key ONLY when a drop
/// consumes them (the waterfall/vine zero-when-absent convention):
/// * the `shimmered` flag itself ALWAYS (it zeroes the spin, forces the flat
///   `(byte)(255*(1-t))` fade and adds the A=0 copy, `Main.cs:39654-39657`/
///   `:39661-39667`/`:39778-39781`), plus `shimmer_time`'s bits while a
///   fade is live;
/// * the aura families' `age_ticks` + the full `GlobalTimeWrappedHourly`
///   (`anim_time % 3600`, the `:39709` phase / radius pulse) — a boss bag /
///   fallen star / mana-cloak star on screen animates every frame, so the
///   world range rebuilds every frame while one lies in view;
/// * the gFade ghost kinds' clock (1446/1506/1507/1543-1545,
///   `Item.cs:41437-41443`'s `A = Main.gFade`), same wrapped `anim_time`;
/// * the large-gem/amber pulse reads `mouseTextColor`, already covered by
///   `light_params` (`LightParams::identity` hashes it).
pub fn render_key(items: &[ItemDrop], anim_step: u32, anim_time: f32) -> u32 {
    let mut h = items.len() as u32 ^ (anim_step << 24);
    let mut aura = false;
    let mut g_fade = false;
    for it in items {
        h = h.wrapping_mul(31).wrapping_add(it.kind as u32);
        h = h.wrapping_mul(31).wrapping_add(it.pos.x.to_bits());
        h = h.wrapping_mul(31).wrapping_add(it.pos.y.to_bits());
        h = h.wrapping_mul(31).wrapping_add(it.count);
        h = h.wrapping_mul(31).wrapping_add(it.vel.x.to_bits());
        h = h.wrapping_mul(31).wrapping_add(it.on_conveyor as u32);
        h = h.wrapping_mul(31).wrapping_add(it.shimmered as u32);
        // A10-0054 / `Main.cs:39782-39785` — a tweaked `item.inner.color`
        // selects the second `GetColor` pass, and `inner.scale`
        // (`WorldItem.cs:100`) moves the TrapSigned/unsafe badges
        // (`:39828`, `:39835`): both must invalidate the cached range.
        if let Some(c) = it.inner.color {
            h = h.wrapping_mul(31).wrapping_add(u32::from_le_bytes(c));
        }
        if let Some(s) = it.inner.scale {
            h = h.wrapping_mul(31).wrapping_add(s.to_bits());
        }
        if it.shimmered || it.shimmer_time > 0.0 {
            h = h.wrapping_mul(31).wrapping_add(it.shimmer_time.to_bits());
        }
        // G1-6: an `itemAnimations` drop's frame advances every tick — the
        // range must rebuild while one is visible (coins/75/soul strips).
        // 5644's frame is the shared `DrawAnimationScryingOrb` state
        // (`scrying_orb_frame`), not the drop-local counter.
        if item_frame_visible_animates(it.kind) {
            let frame = if it.kind == 5644 {
                crate::ui::slot::scrying_orb_frame()
            } else {
                it.item_frame_counter as u32
            };
            h = h.wrapping_mul(31).wrapping_add(frame);
        }
        if it.kind == 75 || it.kind == 4143 || crate::entity_lights::BOSS_BAG.contains(&it.kind) {
            aura = true;
            h = h.wrapping_mul(31).wrapping_add(it.age_ticks as u32);
        }
        if matches!(it.kind, 1446 | 1506 | 1507 | 1543 | 1544 | 1545) {
            g_fade = true;
        }
    }
    if aura || g_fade {
        h = h.wrapping_mul(31).wrapping_add((anim_time % 3600.0).to_bits());
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// Audit 3 F616 c0666 (`12/a12-059`/`12/a12-062`): the unknown-kind
    /// fallback is `Item.ResetStats`'s 100 ticks (`Item.cs:41218-41219`),
    /// not a `SetDefaults1` block value: `Item.SetDefaults` clamps an
    /// out-of-range type to 0 (`:40861-40864`) and the `type == 0` arm only
    /// zeroes the stack (`:40875-40878`), leaving the ResetStats values.
    ///
    /// CROSS-FILE NOTE: `crates/tr-app/src/registry.rs`'s
    /// `unregistered_kinds_fall_back_to_the_vanilla_default` (`:1038`, 9999)
    /// and `test_dw_2_3_out_of_range_fallbacks_unchanged` (`:1139`, 6196)
    /// already assert 100.0 / 60.0; the only 0.25 assertion there is Torch 8
    /// (`:1040`, 15 ticks), a live SetDefaults1 row, not a fallback.
    #[test]
    fn c0666_unknown_kind_falls_back_to_the_reset_stats_100_ticks() {
        assert_eq!(DEFAULT_USE_ANIMATION_TICKS, 100);
        assert!(
            (use_animation_secs(9999) - 100.0 / 60.0).abs() < 1e-6,
            "out-of-range kind → ResetStats useAnimation = 100"
        );
        assert!(
            (use_animation_secs(6196) - 100.0 / 60.0).abs() < 1e-6,
            "type >= ItemID.Count clamps to type 0, keeping 100"
        );
        // A live row still reads its own useAnimation (Iron Pickaxe 1 = 20).
        let pick = registry::get(1).expect("Iron Pickaxe row").use_animation as f32 / 60.0;
        assert!((use_animation_secs(1) - pick).abs() < 1e-6);
        // Torch 8 is a live SetDefaults1 row (useAnimation 15, not fallback).
        assert!((use_animation_secs(8) - 15.0 / 60.0).abs() < 1e-6);
        // Hooks really carry useAnimation 0 (`Main.projHook[shoot]`,
        // `Item.cs:41083-41088`; itemdata.rs:366): a registered 0 stays 0
        // instead of becoming the 100-tick ResetStats fallback.
        assert_eq!(use_animation_secs(84), 0.0, "Grappling Hook useAnimation 0");
        assert_eq!(use_animation_secs_of(84, 0), 0.0);
    }

    /// Audit 3 F501 c0667 (`12/a12-060`): `Player.ApplyItemTime(sItem)` →
    /// `SetItemTime(sItem.useTime)` (`Player.cs:4404-4407`, `:4394-4402`);
    /// `itemTime = itemTimeMax = frames`, so `useTime == 0` gives `itemTime =
    /// 0` immediately — no animation-length fallback. An unregistered kind
    /// keeps `ResetStats`'s 100 (`Item.cs:41218`, the c0666 default).
    #[test]
    fn c0667_use_time_secs_is_the_use_time_with_zero_rather_than_animation() {
        // Grappling Hook 84: `Item.cs:2208-2221` sets useTime/useAnimation 20
        // and useStyle 5, but the `SetDefaults` epilogue zeroes all three when
        // `Main.projHook[shoot]` (`Item.cs:41083-41088`; shoot 13 is a hook
        // projectile) -> 0/0/0 (`itemdata.rs:366`), so itemTime 0.
        assert_eq!(use_time_secs(84), 0.0, "useTime 0 → itemTime 0, no fallback");
        // Iron Pickaxe 1: useTime 13 vs useAnimation 20 — reads useTime.
        assert!((use_time_secs(1) - 13.0 / 60.0).abs() < 1e-6);
        // Torch 8: useTime 10 vs useAnimation 15 — reads useTime.
        assert!((use_time_secs(8) - 10.0 / 60.0).abs() < 1e-6);
        // Out-of-range kind: SetDefaults clamps to type 0, ResetStats 100.
        assert!(
            (use_time_secs(9999) - DEFAULT_USE_TIME_TICKS as f32 / 60.0).abs() < 1e-6
        );
    }

    /// G3-9: the held-item draw gate reads the generated `no_use_graphic`
    /// column, so the drills/chainsaws that inherit the 2773/2774 template are
    /// included. The old hand census stopped at 398 kinds and missed
    /// 2779 (Nebula Drill, `Item.cs:26576-26581`), 2784 (Solar Flare Drill,
    /// `:26603-26608`) and 3464 (Stardust Drill, `:31066-31071`).
    #[test]
    fn g3_9_no_use_graphic_covers_the_inherited_drills() {
        assert!(no_use_graphic(2779), "Nebula Drill draws no held sprite");
        assert!(no_use_graphic(2784), "Solar Flare Drill draws no held sprite");
        assert!(no_use_graphic(3464), "Stardust Drill draws no held sprite");
        // F054 c2059: 2773 Vortex Chainsaw is in `ItemID.Sets.Deprecated`
        // (`ItemID.cs:1098`) → `SetDefaults` `TurnToAir`s it to the id-0 air
        // row (`Item.cs:41112-41115` / `:42076-42082`), so no held sprite.
        assert!(!no_use_graphic(2773), "deprecated 2773 is the air row");
        // A plain held item still draws.
        assert!(!no_use_graphic(4), "Iron Broadsword keeps its held sprite");
        assert!(!no_use_graphic(1), "Iron Pickaxe keeps its held sprite");
    }

    /// W4-g15 lane 5 — `Main.DrawItem`'s shimmer fade (`Main.cs:39661-
    /// 39674`): a shimmered drop replaces ALL channels with the byte
    /// `(byte)(255*(1-t))`; a ramping drop scales the lit colour per
    /// channel with the same truncation. At t=0.5 the shimmered colour is
    /// `(byte)127.5 = 127` on every channel; a lit 1.0 channel ramps
    /// `(byte)(255*0.5) = 127` too, a lit 0.5 channel `(byte)127.5 = 127`
    /// then `(byte)63.5 = 63`.
    #[test]
    fn w4_g15_the_shimmer_fade_truncates_per_channel() {
        let c = shimmer_fade_color([1.0, 0.5, 0.0, 1.0], true, 0.5);
        assert_eq!(c, [127.0 / 255.0; 4], "the shimmered flat fade");
        let c = shimmer_fade_color([1.0, 0.5, 0.0, 1.0], false, 0.5);
        assert_eq!(c[0], 127.0 / 255.0);
        assert_eq!(c[1], 63.0 / 255.0);
        assert_eq!(c[2], 0.0);
        assert_eq!(c[3], 127.0 / 255.0, "the ramp scales GetAlpha's A too");
        // t=0: the lit colour passes through untouched.
        let c = shimmer_fade_color([0.2, 0.4, 0.6, 1.0], false, 0.0);
        assert_eq!(c, [0.2, 0.4, 0.6, 1.0]);
        // t=1: the shimmered drop is fully transparent black.
        assert_eq!(shimmer_fade_color([1.0; 4], true, 1.0), [0.0; 4]);
    }

    /// W4-g15 lane 5 — the large-gem/amber pulse (`Main.cs:39768-39772`):
    /// `(250,250,250, mouseTextColor/2)` at `mouseTextColor/1000 + 0.8`.
    /// At 225: alpha `(byte)112` (225/2 integer division), scale 1.025.
    /// The shimmer ramp scales all four channels (`:39770`).
    #[test]
    fn w4_g15_the_mana_crystal_pulse_reads_mouse_text_color() {
        let (c, s) = mana_crystal_pulse(225, 0.0);
        assert_eq!(c[0], 250.0 / 255.0);
        assert_eq!(c[3], 112.0 / 255.0, "225/2 = 112 (int division)");
        assert!((s - 1.025).abs() < 1e-6, "225/1000 + 0.8");
        let (c, s) = mana_crystal_pulse(190, 0.0);
        assert_eq!(c[3], 95.0 / 255.0);
        assert!((s - 0.99).abs() < 1e-6);
        // The shimmer ramp at t=0.5: RGB (byte)125, A (byte)(112.5*0.5)=56.
        let (c, _) = mana_crystal_pulse(225, 0.5);
        assert_eq!(c[0], 125.0 / 255.0);
        assert_eq!(c[3], 56.0 / 255.0);
    }

    /// a09-S06-2 — `Main.gFade`'s f32 accumulator (`Main.cs:722-726`,
    /// `DoUpdate_AnimateVisualPlayerAura` `Main.cs:19849-19869`): starts at
    /// `gFader = 0` / `gFadeDir = 1`, ramps 0→99 over the first 1000
    /// updates, then cycles every 1020 updates (f32 `0.1f` accumulation):
    /// byte 150 18 times and 151 exactly once (tick 1510, then +1020).
    #[test]
    fn w4_g15_the_g_fade_triangle_is_the_100_to_151_ramp() {
        let at = |t: u32| main_g_fade((t as f32 + 0.5) / 60.0);
        assert_eq!(at(0), 0, "gFade starts at 0 before the first update");
        assert_eq!(at(1), 0, "(byte)0.1f = 0");
        assert_eq!(at(9), 0);
        assert_eq!(at(10), 1, "(byte)1.0f = 1 after ten +0.1f steps");
        assert_eq!(at(990), 98);
        assert_eq!(at(991), 99, "first 99 on the start-up ramp");
        assert_eq!(at(1000), 99, "the last ramp tick before the cycle");
        assert_eq!(at(1001), 100, "first 100");
        assert_eq!(at(1501), 150, "first 150");
        assert_eq!(at(1510), 151, "the single peak tick");
        assert_eq!(at(2529), 150);
        assert_eq!(at(2530), 151, "the next peak is 1020 ticks later");
        assert_eq!(at(3040), 99, "period 1020: tick 1000 + 2*1020");
        let peak = (1000..2020).filter(|&t| at(t) == 151).count();
        let dwell = (1000..2020).filter(|&t| at(t) == 150).count();
        assert_eq!(peak, 1, "one 151 tick per steady 1020-tick cycle");
        assert_eq!(dwell, 18, "nine 150 ticks up and nine down");
    }

    /// A5 C0239 — `Main.gFade` is a once-per-update static (`Main.cs:722-726`,
    /// `:19849-19869`), not a per-draw replay: `main_g_fade_ticks` memoises
    /// the last `(ticks, byte)` pair so every draw of one frame hits the
    /// O(1) cache instead of rerunning up to 2020 f32 steps, and
    /// `aura_echo_offsets_into` clears and refills a caller-owned buffer
    /// without reallocating once it is warm.
    #[test]
    fn a5_c0239_g_fade_is_memoised_and_aura_buffer_reused() {
        // A cold call computes and stores `(ticks, byte)`.
        let first = main_g_fade_ticks(1234);
        G_FADE_CACHE.with(|c| assert_eq!(c.get(), (1234, first)));
        // Poison the cached byte: a same-tick call must return the cached
        // value verbatim (cache hit, no replay) — the hot draw path.
        G_FADE_CACHE.with(|c| c.set((1234, 0xAB)));
        assert_eq!(main_g_fade_ticks(1234), 0xAB, "same tick is O(1) cached");
        // A different tick is a miss and recomputes the exact C# byte
        // (tick 1001 = first 100, tick 1510 = the single 151 peak, above).
        assert_eq!(main_g_fade_ticks(1001), 100);
        assert_eq!(main_g_fade_ticks(1510), 151);
        G_FADE_CACHE.with(|c| assert_eq!(c.get(), (1510, 151)));

        // The per-thread aura scratch buffer: `_into` clears and matches the
        // allocating wrapper, and keeps its capacity across calls.
        let mut buf = Vec::new();
        aura_echo_offsets_into(3318, 0, 0.0, &mut buf);
        assert_eq!(buf, aura_echo_offsets(3318, 0, 0.0), "boss bag 4+3 echoes");
        assert_eq!(buf.len(), 7);
        let cap = buf.capacity();
        aura_echo_offsets_into(75, 0, 0.0, &mut buf);
        assert_eq!(buf, aura_echo_offsets(75, 0, 0.0), "fallen star echoes");
        aura_echo_offsets_into(4143, 0, 0.0, &mut buf);
        assert_eq!(buf, aura_echo_offsets(4143, 0, 0.0), "mana-cloak star echoes");
        aura_echo_offsets_into(2, 0, 0.0, &mut buf);
        assert!(buf.is_empty(), "non-aura kind clears the buffer");
        assert!(buf.capacity() >= cap, "the scratch storage survives reuse");
    }

    /// A5 C0238 - `ItemDrop::draw` reads `Main.gFade` from the monotonic
    /// update tick, not the 3600 s-wrapped `anim_time` (which replayed the
    /// 1000-tick start-up ramp at every wall-clock hour boundary).
    #[test]
    fn a5_c0238_world_drop_g_fade_uses_monotonic_update_tick() {
        let src = include_str!("item.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("#[cfg(test)]").expect("tests module")];
        assert!(prod.contains("let g_fade = world_item_g_fade();"));
        assert!(!prod.contains("main_g_fade(anim_time)"));
        let tick = crate::ui::slot::item_animation_tick() as i64;
        assert_eq!(world_item_g_fade(), main_g_fade_ticks(tick));
        // 216000 updates (one wall-clock hour) is past the 1000-tick ramp.
        assert!(main_g_fade_ticks(216000) >= 100);
    }

    /// W4-g15 lane 5 — the aura echoes (`Main.cs:39707-39766`): the boss
    /// bag draws 4+3 copies, the fallen star 4+3, the mana-cloak star 3+3;
    /// every other kind draws none. At gtw=0/age=0 the phase is 0 and the
    /// pulse is 0.5 (`0%4/2 = 0 → 0*0.5+0.5`), so the k=0 copy of the
    /// radius-8 ring sits at `(0, 8*0.5) = (0, 4)` — straight DOWN from
    /// the anchor (`(0,r).RotatedBy(0) = (0,r)`).
    #[test]
    fn w4_g15_the_aura_echo_rings_orbit_the_anchor() {
        let e = aura_echo_offsets(3318, 0, 0.0);
        assert_eq!(e.len(), 7, "the boss bag's 4 + 3 copies");
        assert!((e[0].0[0]).abs() < 1e-6);
        assert!((e[0].0[1] - 4.0).abs() < 1e-6, "k=0 at (0, 8*0.5)");
        assert_eq!(e[0].1, [90.0 / 255.0, 70.0 / 255.0, 1.0, 50.0 / 255.0]);
        // The k=0.25 copy: angle π/2 → (-8*0.5, 0) = (-4, 0) (left).
        assert!((e[1].0[0] + 4.0).abs() < 1e-4);
        assert!(e[1].0[1].abs() < 1e-4);
        // The second ring's first copy: radius 4 → (0, 2).
        assert!((e[4].0[1] - 2.0).abs() < 1e-6);
        assert_eq!(e[4].1, [140.0 / 255.0, 120.0 / 255.0, 1.0, 77.0 / 255.0]);
        // The fallen star: the same shape, the blue tints, the %5 pulse.
        let e = aura_echo_offsets(75, 0, 0.0);
        assert_eq!(e.len(), 7);
        assert_eq!(e[0].1, [50.0 / 255.0, 50.0 / 255.0, 1.0, 50.0 / 255.0]);
        // The mana-cloak star: 3 + 3 (both rings step 0.34).
        let e = aura_echo_offsets(4143, 0, 0.0);
        assert_eq!(e.len(), 6);
        assert_eq!(e[0].1, [30.0 / 255.0, 30.0 / 255.0, 155.0 / 255.0, 60.0 / 255.0]);
        // A plain drop: no echoes.
        assert!(aura_echo_offsets(2, 0, 0.0).is_empty());
        // The pulse triangle: gtw=2 → 2%4/2 = 1 → folded 2-1 = 1 →
        // 1*0.5+0.5 = 1.0, so the k=0 copy sits at radius (0, 8); the
        // phase also carries `gtw*0.04` (`Main.cs:39709`), so the copy is
        // rotated — the length, not the y, is the pulse peak.
        let e = aura_echo_offsets(3318, 0, 2.0);
        assert!(
            (e[0].0[0].hypot(e[0].0[1]) - 8.0).abs() < 1e-4,
            "the pulse peak"
        );
        // G1-2: the %5 families divide by period/2 = 2.5, so gtw=2.5 is the
        // peak (radius 8); the old fixed /2.0 gave 7.0 here.
        let e = aura_echo_offsets(75, 0, 2.5);
        assert!(
            (e[0].0[0].hypot(e[0].0[1]) - 8.0).abs() < 1e-4,
            "the fallen star's 5-second pulse peak"
        );
        // The age phase: age_ticks=240 → phase 1.0 → the k=0 copy wraps
        // the full turn back to (0, 4) at gtw=0.
        let e = aura_echo_offsets(3318, 240, 0.0);
        assert!((e[0].0[0]).abs() < 1e-4);
        assert!((e[0].0[1] - 4.0).abs() < 1e-4);
    }

    /// W4-g15 lane 5 — the G6 key coverage: an aura drop's `age_ticks` and
    /// the wrapped clock ride `render_key` (the echoes animate every
    /// frame); a plain-drop world's key ignores the clock (the
    /// zero-when-absent convention keeps the old cache behaviour).
    #[test]
    fn w4_g15_the_render_key_covers_the_aura_inputs_only_when_present() {
        let plain = vec![ItemDrop::new(2, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0)];
        assert_eq!(
            render_key(&plain, 0, 1.0),
            render_key(&plain, 0, 2.0),
            "a plain world ignores the clock"
        );
        let mut star = ItemDrop::new(75, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        let aura = vec![star.clone()];
        assert_ne!(
            render_key(&aura, 0, 1.0),
            render_key(&aura, 0, 2.0),
            "the fallen star's echoes read the clock"
        );
        star.age_ticks = 5;
        assert_ne!(
            render_key(&aura, 0, 1.0),
            render_key(&[star], 0, 1.0),
            "the age phase rides the key"
        );
        // The shimmer fade rides the key while live.
        let mut sh = ItemDrop::new(2, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        sh.shimmered = true;
        sh.shimmer_time = 0.5;
        let k1 = render_key(&[sh.clone()], 0, 1.0);
        sh.shimmer_time = 0.4;
        assert_ne!(k1, render_key(&[sh], 0, 1.0));
        // a09-S06-3 — the conveyor suppression rides the key even with the
        // position and velocity held fixed (`Main.cs:39653-39657`).
        let mut conv = ItemDrop::new(2, 1, 0, 100.0, 100.0, 3.0, 0.0, 0.0);
        let k2 = render_key(&[conv.clone()], 0, 1.0);
        conv.on_conveyor = true;
        assert_ne!(k2, render_key(&[conv], 0, 1.0), "on_conveyor rides the key");
    }

    /// F111 c0675 — the G6 key must separate a `shimmered` drop from a
    /// ramping one at the same `shimmer_time` (`Main.cs:39654-39657` zeroes
    /// the spin, `:39661-39667` the flat fade and `:39778-39781` the extra
    /// A=0 copy), a shimmered t=0 drop from a plain t=0 drop, the gFade
    /// ghost kinds' clock (1446/1506/1507/1543-1545, `Item.cs:41437-41443`
    /// `A = Main.gFade`) and 3858's animated glowmask counter
    /// (`Main.cs:39608-39609`).
    #[test]
    fn f111_render_key_covers_shimmered_and_g_fade_clock() {
        let mut ramping = ItemDrop::new(2, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        ramping.shimmer_time = 0.5;
        let mut shimmered = ramping.clone();
        shimmered.shimmered = true;
        assert_ne!(
            render_key(&[ramping.clone()], 0, 1.0),
            render_key(&[shimmered.clone()], 0, 1.0),
            "shimmered vs ramping at the same time"
        );
        let plain = ItemDrop::new(2, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        shimmered.shimmer_time = 0.0;
        assert_ne!(
            render_key(&[plain.clone()], 0, 1.0),
            render_key(&[shimmered], 0, 1.0),
            "shimmered t=0 vs plain t=0"
        );
        for kind in [1446u16, 1506, 1507, 1543, 1544, 1545] {
            let ghost = vec![ItemDrop::new(kind, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0)];
            assert_ne!(
                render_key(&ghost, 0, 1.0),
                render_key(&ghost, 0, 2.0),
                "ghost {kind} reads the gFade clock"
            );
        }
        assert!(item_frame_visible_animates(3858));
        let mut staff = ItemDrop::new(3858, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        let k = render_key(&[staff.clone()], 0, 1.0);
        staff.item_frame_counter = 5;
        assert_ne!(k, render_key(&[staff], 0, 1.0), "3858 glowmask row counter");
    }

    /// F111 c0674 — `Main.DrawItem`'s native frame anchor
    /// (`Main.cs:39650-39652`): `vector = frame.Size()/2`, `vector2 =
    /// (item.width/2 - vector.X, item.height - frame.Height)` over the 16 px
    /// `WorldItem` box (`WorldItem.cs:138`) puts `(pos.x + 8, pos.y + 16 -
    /// frame_h/2)`, not the old 14 px stand-in centred at `pos + (8, 8)`.
    #[test]
    fn f111_world_drop_frame_is_native_sized_and_bottom_center_anchored() {
        let c = world_drop_center(Vec2::new(100.0, 200.0), 28.0);
        assert_eq!(c, [108.0, 202.0]);
        let c = world_drop_center(Vec2::new(0.0, 0.0), 10.0);
        assert_eq!(c, [8.0, 11.0]);
        assert_ne!(c, [8.0, 8.0], "the 14 px stand-in centre is retired");
    }

    /// F111 c0670 — 3858's glowmask rect: `Glow_233.Frame(1, 3, 0,
    /// itemFrameCounter/5)` with `Height -= 2` (`Main.cs:39608-39609`).
    #[test]
    fn f111_glow_233_row_and_trim_follow_the_counter() {
        assert_eq!(glow_233_row(0, 48), (0, 14));
        assert_eq!(glow_233_row(4, 48), (0, 14));
        assert_eq!(glow_233_row(5, 48), (1, 14));
        assert_eq!(glow_233_row(10, 48), (2, 14));
        assert_eq!(glow_233_row(14, 48), (2, 14));
    }

    /// F111 c0673 — the static `item.color` rows (`Item.cs:1600/1614/2028/
    /// 4546`), the transparent rows skipped (`Main.cs:39782-39785`), the
    /// `GetColor` math (`Item.cs:41535-41574`) and the rotated badge offsets
    /// (`Main.cs:39828`/`:39832-39835`).
    #[test]
    fn f111_world_item_color_and_badge_rotation_follow_csharp() {
        let pc = crate::ui::PlayerColors::default();
        assert_eq!(world_item_color(22, pc), Some([160, 145, 130, 110]));
        assert_eq!(world_item_color(23, pc), Some([0, 80, 255, 100]));
        assert_eq!(world_item_color(65, pc), Some([150, 150, 150, 0]));
        assert_eq!(world_item_color(319, pc), Some([123, 167, 163, 255]));
        assert_eq!(world_item_color(2, pc), None);
        // `[255,255,255,0]` is NOT `Color.Transparent` `(0,0,0,0)`: the second
        // pass draws an additive env-light copy (`Main.cs:39782-39785`).
        for kind in [282, 286, 823, 3002, 3112, 4776] {
            assert_eq!(world_item_color(kind, pc), Some([255, 255, 255, 0]), "additive {kind}");
        }
        // Player-colour rows read the local player's live colours.
        assert_eq!(world_item_color(269, pc), Some(pc.shirt));
        assert_eq!(world_item_color(270, pc), Some(pc.pants));
        for kind in [271, 5104, 5105, 5106] {
            assert_eq!(world_item_color(kind, pc), Some(pc.hair), "hair {kind}");
        }
        for kind in [5136, 5305] {
            assert_eq!(world_item_color(kind, pc), Some(pc.skin), "skin {kind}");
        }
        // Gel 23 over half-lit (128,128,128,255): (0,0,128,100).
        let g =
            crate::render::te_furniture::item_get_color([0, 80, 255, 100], [128, 128, 128, 255]);
        assert_eq!(g, [0, 0, 128, 100]);
        // RotatedBy(-π/2) maps (x, y) -> (y, -x) (`Utils.cs:1744-1753`).
        let off = rotated_by([16.0, 16.0], -std::f32::consts::FRAC_PI_2);
        assert!((off[0] - 16.0).abs() < 1e-5);
        assert!((off[1] + 16.0).abs() < 1e-5);
        let off = rotated_by([3.2, 3.2], -std::f32::consts::FRAC_PI_2);
        assert!((off[0] - 3.2).abs() < 1e-5);
        assert!((off[1] + 3.2).abs() < 1e-5);
    }

    /// A10-0053 / `Main.cs:39828,39835` — the TrapSigned/unsafe badge
    /// radius multiplies `item.scale`, which is `WorldItem.scale =>
    /// inner.scale` (`WorldItem.cs:100`): a msg 88 scale tweak wins over
    /// the registry `SetDefaults` row.
    #[test]
    fn a10_0053_badge_scale_reads_tweaked_inner_scale() {
        let plain = ItemDrop::new(3665, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        assert!(crate::id_tables::item_trap_signed(plain.kind));
        let reg = registry::get(plain.kind).map_or(1.0, |d| d.scale);
        assert_eq!(drop_item_scale(plain.kind, &plain.inner), reg);
        let mut tweaked = plain.clone();
        tweaked.inner.scale = Some(1.5);
        assert_eq!(drop_item_scale(tweaked.kind, &tweaked.inner), 1.5);
        let unsafe_drop = ItemDrop::new(5363, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        assert!(crate::id_tables::item_draw_unsafe_indicator(unsafe_drop.kind));
        let mut tweaked_unsafe = unsafe_drop.clone();
        tweaked_unsafe.inner.scale = Some(0.5);
        assert_eq!(drop_item_scale(tweaked_unsafe.kind, &tweaked_unsafe.inner), 0.5);
    }

    /// A10-0054 / `Main.cs:39782-39785` — a tweaked `inner.color` selects
    /// the second `GetColor` pass, so the G6 key must change; a tweaked
    /// `inner.scale` (`WorldItem.cs:100`) moves the TrapSigned/unsafe badge
    /// (`Main.cs:39828`, `:39835`) and must invalidate the range too.
    #[test]
    fn a10_0054_render_key_hashes_tweaked_inner_color_and_scale() {
        let plain = ItemDrop::new(3665, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        let k0 = render_key(&[plain.clone()], 0, 1.0);
        let mut tinted = plain.clone();
        tinted.inner.color = Some([0, 80, 255, 100]);
        let k1 = render_key(&[tinted.clone()], 0, 1.0);
        assert_ne!(k0, k1, "inner.color rides the key");
        let mut retinted = tinted.clone();
        retinted.inner.color = Some([255, 0, 0, 255]);
        assert_ne!(k1, render_key(&[retinted], 0, 1.0), "a new tint re-keys");
        let mut scaled = plain.clone();
        scaled.inner.scale = Some(1.5);
        assert_ne!(k0, render_key(&[scaled], 0, 1.0), "inner.scale rides the key");
    }

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot { kind, name: "", count, prefix: 0 }
    }

    #[test]
    fn w4_g79_find_paint_or_coating_prefers_the_ammo_slots() {
        // `Player.cs:42327-42344` (`FindPaintOrCoating`): the FIRST stocked PaintOrCoating in
        // 54..57 wins over anything in the grid; else the first over 0..58.
        let mut inv = [EMPTY_SLOT; INV];
        let mut equip = crate::inv::EquipSlots::empty();
        // Red Paint 1073 in grid slot 2, Glow Paint 4668 in ammo slot 1.
        inv[2] = slot(1073, 50);
        equip.ammo[1] = slot(4668, 99);
        assert_eq!(
            find_paint_or_coating(&inv, &equip).map(|s| s.kind),
            Some(4668),
            "the ammo-slot scan runs first"
        );
        // Ammo slot 0 beats ammo slot 1 (index order).
        equip.ammo[0] = slot(5344, 1);
        assert_eq!(find_paint_or_coating(&inv, &equip).map(|s| s.kind), Some(5344));
        // An EMPTY ammo slot does not shadow the grid pick.
        equip.ammo = [EMPTY_SLOT; crate::inv::AMMO];
        assert_eq!(find_paint_or_coating(&inv, &equip).map(|s| s.kind), Some(1073));
        // A zero-count grid slot is skipped; the coin row counts (index
        // 50..53 before the ammo re-scan).
        inv[2] = slot(1073, 0);
        equip.coins[3] = slot(1074, 7);
        assert_eq!(find_paint_or_coating(&inv, &equip).map(|s| s.kind), Some(1074));
        // Nothing painted anywhere: None (the C#'s null).
        equip.coins[3] = EMPTY_SLOT;
        inv[9] = slot(8, 99); // torches are not PaintOrCoating
        assert_eq!(find_paint_or_coating(&inv, &equip), None);
    }

    #[test]
    fn w4_g79_the_brush_and_roller_preview_offsets_are_verbatim() {
        // `Main.TryGetAmmo` (`Main.cs:46282-46309`): brush 1071/1543 at
        // (22, 22), roller 1072/1544 at (28, 28); the previewed item is the
        // FindPaintOrCoating pick; every other kind returns false.
        let mut inv = [EMPTY_SLOT; INV];
        let equip = crate::inv::EquipSlots::empty();
        inv[0] = slot(1073, 50);
        for (tool, offset) in [
            (1071u16, [22.0, 22.0]),
            (1543, [22.0, 22.0]),
            (1072, [28.0, 28.0]),
            (1544, [28.0, 28.0]),
        ] {
            let (item, off) =
                paint_tool_preview(tool, &inv, &equip, &EMPTY_SLOT).expect("the tool previews its paint");
            assert_eq!(item.kind, 1073);
            assert_eq!(off, offset, "tool {tool}");
        }
        assert_eq!(paint_tool_preview(8, &inv, &equip, &EMPTY_SLOT), None, "a torch: no arm");
        // C# `Main.cs:46302-46307`: RubblePlacementSmall's placement options
        // (`FlexibleTileWand.cs:276-301`) do not contain Red Paint 1073, so
        // `TryGetPlacementOption` refuses this inventory (`:187`).
        assert_eq!(
            paint_tool_preview(5324, &inv, &equip, &EMPTY_SLOT),
            None,
            "paint 1073 is not a rubble option"
        );
        // No paint in the inventory: the arm returns false (`:46299-46300`).
        inv[0] = EMPTY_SLOT;
        assert_eq!(paint_tool_preview(1071, &inv, &equip, &EMPTY_SLOT), None);
    }

    /// F111 c0676 — `Main.TryGetAmmo`'s `FlexibleTileWand` arm
    /// (`Main.cs:46302-46307`): a `ShowsHoverAmmoIcon` wand previews the
    /// first non-air accepted consumable `TryGetPlacementOption` finds
    /// (`FlexibleTileWand.cs:176-197`) at offset `(28, 28)`.
    #[test]
    fn f111_paint_tool_preview_ports_the_flexible_wand_arm() {
        let mut inv = [EMPTY_SLOT; INV];
        let mut equip = crate::inv::EquipSlots::empty();
        // 5324 RubblePlacementSmall accepts item 3 (`:280`).
        inv[1] = slot(3, 10);
        for wand in [5324u16, 5329, 5330] {
            let (item, off) = paint_tool_preview(wand, &inv, &equip, &EMPTY_SLOT)
                .expect("the wand previews an accepted rubble item");
            assert_eq!(item.kind, 3, "wand {wand}");
            assert_eq!(off, [28.0, 28.0], "Main.cs:46305");
        }
        // 5464 MiteyTitey also accepts item 3 (`FlexibleTileWand.cs:316`).
        let (item, off) =
            paint_tool_preview(5464, &inv, &equip, &EMPTY_SLOT).expect("the wand previews");
        assert_eq!(item.kind, 3);
        assert_eq!(off, [28.0, 28.0]);
        // 133 is overall in PortableKiln's table only (`:364`): 5324 refuses
        // it, 5481 previews it.
        inv[1] = slot(133, 4);
        assert_eq!(paint_tool_preview(5324, &inv, &equip, &EMPTY_SLOT), None);
        assert_eq!(
            paint_tool_preview(5481, &inv, &equip, &EMPTY_SLOT).map(|(s, o)| (s.kind, o)),
            Some((133, [28.0, 28.0]))
        );
        // `TryGetPlacementOption` skips the coin slots 50..54
        // (`FlexibleTileWand.cs:184`): coin item 71 is a RubbleLarge option
        // (`:205`) but sits in the coin row here.
        inv[1] = EMPTY_SLOT;
        equip.coins[0] = slot(71, 99);
        assert_eq!(paint_tool_preview(5330, &inv, &equip, &EMPTY_SLOT), None);
        // The same option in an ammo slot (54..57) is scanned (`:182-186`).
        equip.ammo[0] = slot(71, 99);
        let (item, off) =
            paint_tool_preview(5330, &inv, &equip, &EMPTY_SLOT).expect("ammo slot scanned");
        assert_eq!(item.kind, 71);
        assert_eq!(off, [28.0, 28.0]);
        // Slot 58 in C# is the cursor-item mirror (`inventory[58] =
        // Main.mouseItem.Clone()`, `Player.cs:5125`), scanned after the ammo
        // rows (`FlexibleTileWand.cs:182-187`): an accepted consumable held on
        // the mouse previews.
        equip.ammo[0] = EMPTY_SLOT;
        let mouse = slot(71, 1);
        let (item, off) =
            paint_tool_preview(5330, &inv, &equip, &mouse).expect("mouse slot 58 scanned");
        assert_eq!((item.kind, off), (71, [28.0, 28.0]));
        // 4460 SandCastleBucket is `WithoutAmmoIcon()` (`FlexibleTileWand.cs:48`):
        // the `ShowsHoverAmmoIcon` gate refuses it even with its 169 option.
        inv[2] = slot(169, 5);
        assert_eq!(paint_tool_preview(4460, &inv, &equip, &EMPTY_SLOT), None);
    }
    /// W4-e24 — `Item.TryAddStack` (`Item.cs:41734-41763`): the air slot takes
    /// the kind up to its cap, a matching kind absorbs its remaining room, a
    /// mismatched kind or a full stack refuses; the `ref` amount decrements by
    /// the absorbed count (the banner-claim delivery's cursor merge).
    /// c0677: `IsAir` is checked BEFORE any amount check (`:41740-41745`), so
    /// an air slot with amount 0 still runs `SetDefaults(itemType)`, sets
    /// `stack = Math.Min(0, maxStack) = 0` and returns true.
    #[test]
    fn w4_e24_try_add_stack_merges_up_to_the_cap() {
        // The Slime Banner 1683 stacks to 9999 (`itemdata.rs`).
        let mut air = EMPTY_SLOT;
        let mut amount = 5u32;
        assert!(air.try_add_stack(1683, &mut amount));
        assert_eq!((air.kind, air.count, amount), (1683, 5, 0));
        // A matching kind absorbs more.
        amount = 3;
        assert!(air.try_add_stack(1683, &mut amount));
        assert_eq!((air.count, amount), (8, 0));
        // A mismatched kind refuses (the amount is untouched).
        amount = 2;
        assert!(!air.try_add_stack(1684, &mut amount));
        assert_eq!((air.kind, air.count, amount), (1683, 8, 2));
        // A full stack refuses.
        air.count = registry::max_stack(1683);
        amount = 1;
        assert!(!air.try_add_stack(1683, &mut amount));
        assert_eq!(amount, 1);
        // The air slot caps at maxStack (the request overflow stays).
        let mut big = EMPTY_SLOT;
        amount = registry::max_stack(1683) + 10;
        assert!(big.try_add_stack(1683, &mut amount));
        assert_eq!(big.count, registry::max_stack(1683));
        assert_eq!(amount, 10);
        // `Item.cs:41740-41745`: on an air slot `TryAddStack(type, 0)` still
        // runs `SetDefaults(itemType)`, writes `stack = Math.Min(0, maxStack)
        // = 0` and returns true (`IsAir` is checked before the clamp/amount).
        let mut fresh = EMPTY_SLOT;
        amount = 0;
        assert!(fresh.try_add_stack(1683, &mut amount));
        assert_eq!((fresh.kind, fresh.count, amount), (1683, 0, 0));
        // A full non-air stack refuses through `stack >= maxStack`
        // (`:41750-41753`), not through an early `amount == 0` check.
        amount = 0;
        assert!(!big.try_add_stack(1683, &mut amount));
    }

    /// S1-E-21 wave A — the per-site cue selection: `Item.UseSound` rows
    /// (`Item.cs`'s `SetDefaults` cases + the `DefaultTo*` helpers) resolve
    /// through `SOUND_STYLES` to the legacy `(SoundId 2, Style)` pair, and
    /// the `SkipsInitialUseSound` gate keeps 2350/4870 silent at the use
    /// start (`Player.cs:52405-52406`, `ItemID.cs:149`).
    #[test]
    fn s1_e_21a_the_item_use_cue_selection_follows_the_vanilla_rows() {
        let style_of = |kind: u16| {
            let (idx, _) = initial_use_sound(kind).expect("the kind plays at the use start");
            let s = &crate::soundid::SOUND_STYLES[idx as usize];
            (s.sound_id, s.style, s.name)
        };
        // The Iron Pickaxe 1 (`Item.cs:1386-1398`, UseSound :1394) and the Iron
        // Broadsword 4 (`:1417-1428`, UseSound :1424) → SoundID.Item1
        // (`SoundID.cs:416`).
        assert_eq!(style_of(1), (2, 1, "Item1"));
        assert_eq!(style_of(4), (2, 1, "Item1"));
        // The Mushroom 5 (`Item.cs:1429-1439`, UseSound :1431) → Item2
        // (`SoundID.cs:418`).
        assert_eq!(style_of(5), (2, 2, "Item2"));
        // The Lesser Healing Potion 28 — its own case sets Item3
        // (`Item.cs:1660-1670`, UseSound :1661, `SoundID.cs:420`).
        assert_eq!(style_of(28), (2, 3, "Item3"));
        // The Wooden Bow 39 — its own case sets Item5 (`Item.cs:1757-1769`,
        // UseSound :1763, `SoundID.cs:424`).
        assert_eq!(style_of(39), (2, 5, "Item5"));
        // The Storm Tiger Staff 4607 — its own case row's Item44
        // (`Item.cs:32262`, `SoundID.cs:502`); the `DefaultToStaff` helper's
        // Item43 (`Item.cs:40234`) is not reached by a 6171 staff any more
        // (F054 c2059: deprecated → air row).
        assert_eq!(style_of(4607), (2, 44, "Item44"));
        // The whips — `DefaultToWhip`'s Item152 (`Item.cs:40042`,
        // `SoundID.cs:720`).
        assert_eq!(style_of(4672), (2, 152, "Item152"));
        // Abigail's Flower 5114 → the AbigailSummon trackable
        // (`SoundID.cs:1046`).
        assert_eq!(style_of(5114).2, "AbigailSummon");
        assert_eq!(crate::soundid::SOUND_STYLES[440].sound_id, 42);
        // F054 c2059: the deprecated Bejeweled Staff 6171
        // (`ItemID.cs:1098`, `Item.cs:41112-41115` TurnToAir) is the id-0 air
        // row — no use sound at all.
        assert_eq!(initial_use_sound(6171), None);
        // The Paladin's Hammer 1513 keeps its -0.5 pitch offset
        // (`Item.cs:15568`).
        let (_, pitch) = initial_use_sound(1513).unwrap();
        assert_eq!(pitch, -0.5);
        // The gate: 2350 (Recall Potion) / 4870 (Potion of Return) skip the
        // initial sound (`ItemID.cs:149`); the null rows play nothing —
        // the Compass 393 (`DefaultToInfoAccessory`, `Item.cs:5230-5234`,
        // UseSound left null from ResetStats `:41217`) and the golf clubs
        // (`DefaultToGolfClub`, `Item.cs:40725-40735`, `UseSound = null`
        // `:40732`).
        assert_eq!(initial_use_sound(2350), None);
        assert_eq!(initial_use_sound(4870), None);
        assert_eq!(initial_use_sound(393), None);
        assert_eq!(initial_use_sound(4039), None);
        // The Dirt Block 2 has no UseSound row (`Item.cs:1399-1407`).
        assert_eq!(initial_use_sound(2), None);
    }

    #[test]
    fn s1_e_21a_every_use_sound_style_resolves_to_a_registered_cue() {
        // Every distinct `use_sound` index the generated table names must
        // land on a cue the bank registers: the id-2 family → `Item_<style>`
        // in SFX_CUES (plus 18/19, the style-1 remap targets), the id-42
        // trackables → the pinned first variation in ITEM_CUSTOM_CUES.
        for d in crate::itemdata::ITEMS.iter() {
            let Some(idx) = d.use_sound else { continue };
            let s = &crate::soundid::SOUND_STYLES[idx as usize];
            if s.sound_id == 42 {
                let base = s.trackable.unwrap();
                let cue = if s.variations == 1 {
                    base.to_string()
                } else {
                    format!("{base}_0")
                };
                assert!(
                    crate::audio::ITEM_CUSTOM_CUES.contains(&cue.as_str()),
                    "item {}'s trackable {cue} is unregistered",
                    d.id
                );
            } else {
                assert_eq!(s.sound_id, 2, "item {}'s style id", d.id);
                let cue = format!("Item_{}", s.style);
                assert!(
                    crate::audio::sfx_cue_registered(&cue),
                    "item {}'s cue {cue} is unregistered",
                    d.id
                );
            }
        }
    }

    /// W4-g25 batch 1 — the food/range-if sound provisions (10 sites).
    /// `Item.cs` has ZERO `PlaySound` calls; these pin the `UseSound` data
    /// rows the `SetFoodDefaults` gulp split and the four range-if blocks
    /// provision (the play call is wave A's `Player.cs:52405-52422` seam).
    /// WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_g25_batch1_the_food_and_range_if_sound_rows() {
        let row = |kind: u16| {
            let d = registry::get(kind).expect("the kind is registered");
            let style = d.use_sound.map(|i| crate::soundid::SOUND_STYLES[i as usize].name);
            (style, d.use_style, d.use_sound_pitch)
        };
        // 1. Ale 353 — `SetFoodDefaults` case 353 (`Item.cs:40590-40596`) calls
        //    `DefaultToFood(25, 7200, useGulpSound: true)` (`:40591`, helper
        //    `:40747-40772`): gulp → Item3 (`:40751`) + useStyle 9 (`:40759`).
        assert_eq!(row(353), (Some("Item3"), 9, 0.0));
        // 2. Marshmallow 967 — `SetFoodDefaults` case 967 (`:40512-40516`)
        //    calls NON-gulp `DefaultToFood` (`:40513` → Item2 `:40755`) → Item2,
        //    then the case re-styles to 9 AFTER (`:40515`) — the sound stays
        //    Item2 (the style write does not touch UseSound).
        assert_eq!(row(967), (Some("Item2"), 9, 0.0));
        // 3. Cooked Marshmallow 969 — the same non-gulp + post-style pair
        //    (`:40443-40447`: DefaultToFood `:40444`, useStyle = 9 `:40446`).
        assert_eq!(row(969), (Some("Item2"), 9, 0.0));
        // 4. Rock Candy 5645 — case 5645 (`:40581-40585`) gulp `DefaultToFood`
        //    (`:40582`) provisions Item3, then the case OVERRIDES to Item2
        //    (`:40583`); useStyle 9 from the gulp helper stands.
        assert_eq!(row(5645), (Some("Item2"), 9, 0.0));
        // 5. Eggnog 1912 — `IsFood` (`ItemID.cs:262`) routes to
        //    `SetFoodDefaults` (`Item.cs:40251`), whose case 1912
        //    (`:40597-40600`) calls `DefaultToHealingPotion` (`:40598` →
        //    `:40776` Item3) — NOT the `SetDefaults2` case 1912
        //    (`:17383-17394`, unreachable for food).
        assert_eq!(row(1912), (Some("Item3"), 9, 0.0));
        // 6. Golden Delight 4022 — `SetFoodDefaults` case 4022 (`:40255-40258`)
        //    non-gulp `DefaultToFood` (`:40256`): Item2 (`:40755`) + useStyle 2
        //    (`:40763`), no post-override.
        assert_eq!(row(4022), (Some("Item2"), 2, 0.0));
        // 7. Life Hair Dye 1977 — the range-if `type >= 1977 && type <= 1986`
        //    (`:17792`) provisions Item3 + useStyle 9 (`:17808-17809`); the
        //    case-label group 1970-1976 (`:17776-17790`) is the gemspark
        //    blocks, NOT this block (1976 stays silent).
        assert_eq!(row(1977), (Some("Item3"), 9, 0.0));
        assert_eq!(row(1976).0, None);
        // 8. Fleshcatcher 2421 — the range-if `type >= 2421 && type <= 2422`
        //    (`:19377`) provisions Item1 (`:19382`), useStyle 1 (`:19379`).
        assert_eq!(row(2421), (Some("Item1"), 1, 0.0));
        // 9. Rockfish 2320 — the `if (type == 2320)` block (`:19400`)
        //    provisions Item1 (`:19411`), useStyle 1 (`:19404`).
        assert_eq!(row(2320), (Some("Item1"), 1, 0.0));
        // 10. Flaming Mace 5012 — the shared 5011/5012 case (`:34135-34136`)
        //     provisions Item1 (`:34151`), useStyle 5 (`:34138`); the
        //     `if (type == 5012)` arm (`:34146`) only swaps the shoot.
        assert_eq!(row(5012), (Some("Item1"), 5, 0.0));
        // The provisions draw NOTHING: `initial_use_sound` is a pure table
        // read (no RNG parameter), and the pitch column is 0 everywhere in
        // this batch (the only nonzero pitch is 1513, wave A's pin).
        for kind in [353u16, 967, 969, 5645, 1912, 4022, 1977, 2421, 2320, 5012] {
            let (_, pitch) = initial_use_sound(kind).expect("the batch plays at the use start");
            assert_eq!(pitch, 0.0, "kind {kind}");
        }
    }

    /// W4-g25 batch 2 — the null/trackable/deprecated/override sound
    /// provisions (10 sites). The explicit `UseSound = null` rows, the
    /// non-`ItemN` style names, the `Deprecated` → air zeroing, and the
    /// post-helper overrides. WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_g25_batch2_the_null_trackable_deprecated_and_override_rows() {
        let row = |kind: u16| {
            let d = registry::get(kind).expect("the kind is registered");
            let style = d.use_sound.map(|i| crate::soundid::SOUND_STYLES[i as usize].name);
            (style, d.use_style, d.use_sound_pitch)
        };
        // 1. Medusa Head 3269 — explicit `UseSound = null` (`Item.cs:25625`),
        //    useStyle 4 (`:25617`): the use start is silent.
        assert_eq!(row(3269), (None, 4, 0.0));
        assert_eq!(initial_use_sound(3269), None);
        // 2. Zenith 4956 — explicit null (`:33858`), useStyle 1 (`:33857`).
        assert_eq!(row(4956), (None, 1, 0.0));
        // 3. Portal Gun 3384 — explicit null (`:26161`), useStyle 5 (`:26156`).
        assert_eq!(row(3384), (None, 5, 0.0));
        // 4. Leaf Blower 1178 — `SoundID.LeafBlower` (`:12158`), a NAMED
        //    id-2 style: `(2, 34).WithVolume(0.13)` (`SoundID.cs:1100`),
        //    NOT a trackable. The volume override rides the style row.
        let leaf = &crate::soundid::SOUND_STYLES[registry::get(1178).unwrap().use_sound.unwrap() as usize];
        assert_eq!((leaf.sound_id, leaf.style, leaf.trackable), (2, 34, None));
        assert_eq!(leaf.volume, 0.13);
        // 5. Palworld Pet Chillet 5665 — `SoundID.PalSummon` (`:37600`), a
        //    TRACKABLE (id 42, `CreateTrackable("pal_summon").WithVolume(0.15)`,
        //    `SoundID.cs:1072`); useStyle 1 (`:37599`).
        let pal = &crate::soundid::SOUND_STYLES[registry::get(5665).unwrap().use_sound.unwrap() as usize];
        assert_eq!((pal.sound_id, pal.trackable), (42, Some("pal_summon")));
        assert_eq!(pal.volume, 0.15);
        assert_eq!(row(5665).1, 1);
        // 6. Glacier Fang 6153 — `SoundID.GlacierFang_Charging` (`:39681`),
        //    a NAMED id-2 style `(2, 210)` (`SoundID.cs:836`), useStyle 5.
        let glacier = &crate::soundid::SOUND_STYLES[registry::get(6153).unwrap().use_sound.unwrap() as usize];
        assert_eq!((glacier.sound_id, glacier.style, glacier.trackable), (2, 210, None));
        assert_eq!(row(6153).1, 5);
        // 7. Vortex Axe 2772 — the case provisions Item1 (`:22295`) BUT the
        //    id is `Deprecated` (`ItemID.cs:1098`), so the epilogue
        //    `TurnToAir` (`Item.cs:41112-41115`) zeroes it: name "None",
        //    useStyle 0, no sound.
        assert_eq!(row(2772), (None, 0, 0.0));
        assert_eq!(registry::get(2772).unwrap().name, "None");
        // 8. First Fractal 4722 — same Deprecated → air zeroing (case
        //    `:32813` Item1, `ItemID.cs:1098`).
        assert_eq!(row(4722), (None, 0, 0.0));
        // 9. Whoopie Cushion 215 — `DefaultToVoiceOverrideAccessory` sets
        //    null (case `:3624` → helper `:40017`), then the case OVERRIDES to
        //    Item16 (`:3630`) + useStyle 10 (`:3629`). The override wins.
        assert_eq!(row(215), (Some("Item16"), 10, 0.0));
        // 10. Arc Surge 6173 — case 6173 (`:39799-39806`) `DefaultToStaff`
        //     (`:39800` → helper `:40234` Item43), then the case OVERRIDES to
        //     Item15 (`:39804`); useStyle 5 from the staff helper stands.
        assert_eq!(row(6173), (Some("Item15"), 5, 0.0));
        // The deprecated ids answer None through the use-start gate too.
        assert_eq!(initial_use_sound(2772), None);
        assert_eq!(initial_use_sound(4722), None);
    }

    #[test]
    fn s1_f_10_item_slot_clone_and_refresh_snapshot() {
        // `Item.Clone`/`Item.Refresh` (`Item.cs:42029-42032`, `:42137-42150`,
        // S1-F-10): clone copies the instance snapshot; refresh re-applies the
        // kind's defaults, keeps the prefix, and restores the stack VERBATIM
        // (an over-`maxStack` stack is NOT clamped, `:42142`/`:42147`).
        let slot = ItemSlot {
            kind: 2, // Dirt Block, max stack 9999
            name: "Dirt Block",
            count: 10,
            prefix: 0,
        };
        assert_eq!(slot.clone_item(), slot);
        // `Refresh` -> `SetDefaults(6196)` clamps `type >= ItemID.Count`
        // (6196, `ItemID.cs:13936`) to 0 (`Item.cs:40861-40864`): air, name
        // "None" (`itemdata.rs:282`); the snapshotted stack is restored after
        // (`:42147`), so the over-`maxStack` count stays.
        let mut over = ItemSlot {
            kind: 6196, // out of range -> clamps to air 0
            name: "Wrong",
            count: 12_000,
            prefix: 0,
        };
        over.refresh(false);
        assert_eq!(over.kind, 0);
        assert_eq!(over.name, "None");
        // `Item.Refresh` snapshots `int num = this.stack` and restores it after
        // `SetDefaults` (`Item.cs:42142`, `:42147`) — an over-`maxStack` stack
        // is NOT clamped.
        assert_eq!(over.count, 12_000);
        // A registered kind keeps its own name and the over-`maxStack` stack.
        let mut dirt_over = ItemSlot {
            kind: 2,
            name: "Wrong",
            count: 12_000,
            prefix: 0,
        };
        dirt_over.refresh(false);
        assert_eq!(
            (dirt_over.kind, dirt_over.name, dirt_over.count),
            (2, "Dirt Block", 12_000)
        );
        let mut air = EMPTY_SLOT;
        air.refresh(false);
        assert_eq!(air, EMPTY_SLOT);
    }

    #[test]
    fn pickup_prefers_stacks_then_empty_slots() {
        // `Player.GetItem` (S1-P-i47): the occupied merge forward first,
        // then the usable-kind empty hotbar arm, then the REVERSE empty
        // grid scan (`Player.cs:39719-39789`).
        let mut inv: [ItemSlot; INV] =
            std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        inv[0] = ItemSlot {
            kind: 3,
            name: "Stone Block",
            count: 4,
            prefix: 0,
        };
        assert_eq!(
            slot_for_pickup(&mut inv, &mut coins, &mut ammo, 3, 0),
            Some(PickupSlot::Inventory(0))
        );
        // The Copper Ore 12 places a tile (useStyle 1) — the empty hotbar
        // arm takes slot 1 (`Player.cs:39754-39763`).
        assert_eq!(fill_pickup(&mut inv, &mut coins, &mut ammo, 12, 0, 1), 0);
        assert_eq!(inv[1].kind, 12);
        assert_eq!(inv[1].name, "Copper Ore");
        assert_eq!(inv[1].count, 1);
        // A full inventory: every slot holds a full unrelated kind with a
        // non-matching prefix. C# emptiness is `type == 0`
        // (`GetItem_FillEmptyInventorySlot` refuses `inventory[i].type != 0`,
        // `Player.cs:39943-39946`), so a `kind == 0` slot is empty even if its
        // stack were non-zero; fill real kinds.
        for (i, slot) in inv.iter_mut().enumerate() {
            let kind = if i % 2 == 0 { 2 } else { 3 };
            *slot = ItemSlot {
                kind,
                name: registry::name(kind),
                count: registry::max_stack(kind),
                prefix: if i % 2 == 0 { 1 } else { 2 },
            };
        }
        assert_eq!(
            slot_for_pickup(&mut inv, &mut coins, &mut ammo, 53, 0),
            None,
            "full inventory must refuse"
        );
        // A `kind == 0` slot with a non-zero stack is still an EMPTY
        // destination: C# gates only on `inventory[i].type != 0`
        // (`Player.cs:39943`), so the reverse scan fills slot 49.
        let mut inv2 = inv;
        inv2[INV - 1] = ItemSlot { kind: 0, name: "", count: 1, prefix: 0 };
        assert_eq!(
            slot_for_pickup(&mut inv2, &mut coins, &mut ammo, 53, 0),
            Some(PickupSlot::Inventory(INV - 1)),
            "type==0 stack 1 is empty per GetItem_FillEmptyInventorySlot"
        );
        // A useStyle-0 kind (the Lens 38) skips the hotbar arm and lands on
        // the LAST empty grid slot (`Player.cs:39776-39782`'s reverse scan).
        let mut inv: [ItemSlot; INV] = [EMPTY_SLOT; INV];
        assert_eq!(
            slot_for_pickup(&mut inv, &mut coins, &mut ammo, 38, 0),
            Some(PickupSlot::Inventory(INV - 1))
        );
        // A FULL same-kind stack never answers the merge pass (`Player.cs:39877`'s
        // `stack < maxStack`); the drop opens a new slot instead.
        let mut inv: [ItemSlot; INV] = [EMPTY_SLOT; INV];
        inv[0] = ItemSlot { kind: 3, name: "Stone Block", count: registry::max_stack(3), prefix: 0 };
        let i = slot_for_pickup(&mut inv, &mut coins, &mut ammo, 3, 0).unwrap();
        assert_ne!(i, PickupSlot::Inventory(0), "the full stack refuses the merge");
    }

    /// G1-7: `GetItem`'s coin seed / ammo prepass / `!isACoin` hotbar gate
    /// (`Player.cs:39719-39789`).
    #[test]
    fn pickup_seeds_coins_and_ammo_before_the_grid() {
        let mut inv: [ItemSlot; INV] = [EMPTY_SLOT; INV];
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        // A copper coin fills the high coin row first (reverse 53..0).
        assert_eq!(
            slot_for_pickup(&mut inv, &mut coins, &mut ammo, 71, 0),
            Some(PickupSlot::Coin(crate::inv::COINS - 1))
        );
        // Ammo (a Wooden Arrow 40) takes the first empty ammo row before the
        // grid (`FillAmmo`, `Player.cs:39734-39741`).
        assert_eq!(
            slot_for_pickup(&mut inv, &mut coins, &mut ammo, 40, 0),
            Some(PickupSlot::Ammo(0))
        );
        // A coin is barred from the hotbar arm even when the grid is empty:
        // it still prefers the coin rows (`Player.cs:39754`, `!isACoin`).
        let mut coins2 = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo2 = [EMPTY_SLOT; crate::inv::AMMO];
        assert_eq!(
            slot_for_pickup(&mut inv, &mut coins2, &mut ammo2, 72, 0),
            Some(PickupSlot::Coin(crate::inv::COINS - 1))
        );
    }

    pub(super) fn ground() -> World {
        // 80 rows tall: `Collision.cs:1597-1598` clamps the liquid scans to
        // `maxTilesY - 40` (= 40 here), so rows 18-19 sit inside the scan
        // exactly like in a real world (a 32-row fixture would fall below the
        // 40-row clamp and exercise the slime engine's small-world fallback).
        let mut w = World::new("items".into(), 32, 80);
        for x in 0..32 {
            for y in 20..80 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    #[test]
    fn registry_maps_items_to_tiles_walls_and_coins() {
        // `Terraria.ID.ItemID` ids: Dirt Block 2, Stone Wall 26, Shuriken 42.
        assert_eq!(registry::place_wall(30), Some(16)); // WallID.Dirt = 16 (WallID.cs:101)
        assert_eq!(registry::name(30), "Dirt Wall");
        assert_eq!(registry::name(3), "Stone Block");
        assert_eq!(registry::by_wall(16), Some(30)); // the placed (safe) wall
        assert_eq!(registry::by_wall(2), Some(5546)); // DefaultToPlaceableWall(2), Item.cs case 5546
        assert_eq!(registry::projectile(42), Some(crate::projectile::SHURIKEN));
        assert!(registry::has_projectile(42));
        assert_eq!(registry::by_tile(0), Some(2));
        assert_eq!(registry::coin_index(73), Some(2));
        assert_eq!(registry::coin_value(73), 10_000);
        assert_eq!(registry::name(73), "Gold Coin");
        assert_eq!(registry::migrate_kind(0), 2);
        assert_eq!(registry::migrate_kind(10_002), 30);
        assert_eq!(registry::migrate_kind(20_001), 42);
        assert_eq!(registry::migrate_kind(30_002), 73);
    }

    #[test]
    fn drops_fall_and_rest_on_the_ground() {
        let w = ground();
        let mut it = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 0.0, 0.0, 0.0);
        for _ in 0..240 {
            it.update(&w, 1.0 / 60.0);
        }
        let feet = it.pos.y + SIZE;
        assert!(
            (feet - 20.0 * TILE_PX).abs() < 2.0,
            "rested at {feet} instead of the floor"
        );
    }

    #[test]
    fn drops_bounce_off_walls() {
        let mut w = ground();
        for y in 14..20 {
            let i = w.index(14, y);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut it = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 19.0 * TILE_PX, 6.0, 0.0, 0.0);
        for _ in 0..120 {
            it.update(&w, 1.0 / 60.0);
        }
        assert!(it.pos.x + SIZE <= 14.0 * TILE_PX, "x {}", it.pos.x);
    }

    // -----------------------------------------------------------------
    // W4-f47 — the fall-through physics witnesses (WRITTEN NOT RUN)
    // -----------------------------------------------------------------

    /// `WorldItem.cs:388-405` — the gravity ladder: shimmerWet first
    /// (0.065/4/0.375), honeyWet (0.05/3/0.25), wet (0.08/5/0.5), air
    /// (0.1/7/0.5).
    #[test]
    fn w4_f47_the_gravity_ladder_order() {
        assert_eq!(item_gravity_ladder(true, true, true), (0.065, 4.0, 0.375));
        assert_eq!(item_gravity_ladder(true, false, true), (0.05, 3.0, 0.25));
        assert_eq!(item_gravity_ladder(true, false, false), (0.08, 5.0, 0.5));
        assert_eq!(item_gravity_ladder(false, false, false), (0.1, 7.0, 0.5));
        // The carried wet-family flags are read BEFORE the current probe
        // (`WorldItem.cs:389-405`), so a set `shimmerWet` wins even when the
        // drop reads dry this tick — the e19 carried-flag witness pins the
        // same 0.065/4 arm.
        assert_eq!(item_gravity_ladder(false, true, true), (0.065, 4.0, 0.375));
    }

    /// `ItemID.cs:1106` — the NoGravity set membership.
    #[test]
    fn w4_f47_the_no_gravity_set() {
        for k in [520, 521, 575, 549, 548, 547, 3453, 3454, 3455, 3456, 3457, 3458, 3459, 3580, 3581, 4143] {
            assert!(item_no_gravity(k), "kind {k}");
        }
        assert!(!item_no_gravity(2)); // Dirt Block falls
        assert!(!item_no_gravity(11)); // Iron Ore falls
    }

    /// `WorldItem.cs:783-797` — a NoGravity drop damps both axes ×0.95 with
    /// the 0.1 snap instead of falling.
    #[test]
    fn w4_f47_a_no_gravity_drop_damps_instead_of_falling() {
        let w = ground();
        // Soul of Light 520, mid-air, velocity (2, 2).
        let mut d = ItemDrop::new(520, 1, 0, 10.0 * TILE_PX, 5.0 * TILE_PX, 2.0, 2.0, 0.0);
        d.update(&w, 1.0 / 60.0);
        // Both axes ×0.95, no gravity added.
        assert!((d.vel.x - 1.9).abs() < 1e-5, "vx {}", d.vel.x);
        assert!((d.vel.y - 1.9).abs() < 1e-5, "vy {}", d.vel.y);
        // Below 0.1 snaps to 0.
        let mut d2 = ItemDrop::new(520, 1, 0, 10.0 * TILE_PX, 5.0 * TILE_PX, 0.05, 0.05, 0.0);
        d2.update(&w, 1.0 / 60.0);
        assert_eq!(d2.vel.x, 0.0);
        assert_eq!(d2.vel.y, 0.0);
    }

    /// `Collision.cs:2339-2342` — the aetherium platform (tile 19,
    /// frameY/18 == 50) is non-solid for the item pass but solid for the
    /// general collision.
    #[test]
    fn w4_f47_the_aetherium_platform_is_item_only_nonsolid() {
        let mut w = World::new("aeth".into(), 32, 32);
        // A platform row at y = 20, style 50 (frameY = 50*18 = 900).
        for x in 0..32 {
            let i = w.index(x, 20);
            w.tiles[i] = Tile { kind: 19, frame_y: 900, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        w.compute_chunks();
        let pos = [10.0 * TILE_PX, 19.0 * TILE_PX];
        let vel = [0.0, 4.0];
        // The item pass skips the aetherium platform (frameY/18 == 50) —
        // the velocity passes through untouched.
        let item_tc = crate::collision::tile_collision_opts(&w, pos, vel, SIZE, SIZE, false, false, true);
        assert_eq!(item_tc.vel[1], 4.0, "the item falls through the aetherium platform");
        // A NORMAL platform (frameY 0) still blocks the item pass: the
        // residual is ry - (pos.y + SIZE) = 320 - 320 = 0 (the 16 box's
        // bottom lies flush at the platform top — keep-one 144).
        for x in 0..32 {
            let i = w.index(x, 20);
            w.tiles[i].frame_y = 0;
        }
        let item_tc2 = crate::collision::tile_collision_opts(&w, pos, vel, SIZE, SIZE, false, false, true);
        assert!((item_tc2.vel[1] - 0.0).abs() < 1e-5, "a normal platform still blocks: {}", item_tc2.vel[1]);
    }

    /// `WorldItem.cs:800-860` - two overlapping shimmered drops repel: the
    /// left one pushes left, the right one pushes right, and the brake arms.
    /// (Re-pinned at the batch-K merge onto the e19 slice form per 379 - the
    /// items pass parks the returned flag in `repulsion_brake`.)
    #[test]
    fn w4_f47_the_shimmered_repulsion_pushes_apart() {
        // Two shimmered drops 8 px apart (centres), within the 16 px window.
        let mut a = ItemDrop::new(11, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        let mut b = ItemDrop::new(11, 1, 0, 108.0, 100.0, 0.0, 0.0, 0.0);
        a.shimmered = true;
        b.shimmered = true;
        let mut drops = vec![a, b];
        drops[0].repulsion_brake = ItemDrop::repel_shimmered(&mut drops, 0);
        drops[1].repulsion_brake = ItemDrop::repel_shimmered(&mut drops, 1);
        assert!(drops[0].vel.x < 0.0, "the left drop pushes left: {}", drops[0].vel.x);
        assert!(drops[1].vel.x > 0.0, "the right drop pushes right: {}", drops[1].vel.x);
        assert!(drops[0].repulsion_brake && drops[1].repulsion_brake);
        // Far apart - no push, no brake.
        let mut c = ItemDrop::new(11, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        let mut d = ItemDrop::new(11, 1, 0, 200.0, 100.0, 0.0, 0.0, 0.0);
        c.shimmered = true;
        d.shimmered = true;
        let mut far = vec![c, d];
        far[0].repulsion_brake = ItemDrop::repel_shimmered(&mut far, 0);
        assert_eq!(far[0].vel.x, 0.0);
        assert!(!far[0].repulsion_brake);
    }

    /// Keep-one 144 (the e19 round-3 fold, `939e45dc8`'s witness pair):
    /// `Collision.cs:2401`/`:2451` - the blocked-Y flush residual is the
    /// velocity in BOTH arms (the port's `tile_collision_opts` keeps it
    /// verbatim; no dry snap-and-zero stand-in ever existed on this lane).
    /// A dry drop one px above the floor lands flush in ONE tick with the
    /// residual as velocity (`ApplyMovement:1094`); at flush rest the
    /// residual is 0, so the resting drop reads vel 0 (no bounce, no drift).
    #[test]
    fn w4_f47k1_the_dry_flush_landing_carries_the_residual_then_rests() {
        let w = ground();
        // Floor top 20*16 = 320, the 16 box lies flush at pos.y 304.
        let mut land = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 303.0, 0.0, 2.0, 0.0);
        land.update(&w, 1.0 / 60.0);
        assert!((land.pos.y - 304.0).abs() < 1e-4, "dry flush landing: {}", land.pos.y);
        assert!((land.vel.y - 1.0).abs() < 1e-4, "the dry residual: {}", land.vel.y);
        // The next tick: gravity 0.1, the collision re-blocks at residual 0.
        land.update(&w, 1.0 / 60.0);
        assert!((land.pos.y - 304.0).abs() < 1e-4, "flush rest: {}", land.pos.y);
        assert_eq!(land.vel.y, 0.0, "the rest residual is zero");
    }

    /// The wet twin (`:1064-1071` → `ApplyMovement:1090`): the blocked-Y
    /// residual copies FULL into wetVelocity, so the wet drop lands flush
    /// the same tick (the e19 round-3 witness folded, re-derived on this
    /// lane's probe: the inset box finds the shimmer row mid-fall).
    #[test]
    fn w4_f47k1_the_wet_landing_keeps_the_flush_residual() {
        let mut w = ground();
        let j = w.index(10, 19);
        w.tiles[j] = Tile::default();
        w.tiles[j].set_liquid_kind(tr_core::tile::LiquidKind::Shimmer);
        w.tiles[j].liquid = 255;
        // One px above flush (303), falling at 2 — the probe's inset box
        // (y 307..315) overlaps row 19, so the tick latches wet.
        let mut d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 303.0, 0.0, 2.0, 0.0);
        d.update(&w, 1.0 / 60.0);
        assert!(d.wet && d.shimmer_wet, "the probe latched");
        assert!((d.pos.y - 304.0).abs() < 1e-4, "flush landing: {}", d.pos.y);
        assert!((d.vel.y - 1.0).abs() < 1e-4, "the residual velocity: {}", d.vel.y);
    }

    // -----------------------------------------------------------------
    // Doc-sweep lane 36 — the faithful wet probes + the splash arms
    // (WRITTEN NOT RUN, code-only)
    // -----------------------------------------------------------------

    /// `Collision.cs:1579-1590` — the item's WetCollision probe box is the
    /// CENTRE-INSET 10x8 at (pos+3, pos+4), NOT the full 16x16 box (keep-one
    /// 144: the e19 round-3 box fix; the probe grows with the C# box): a
    /// liquid cell that only the full box's edge overlaps leaves the drop
    /// dry. A shimmer cell at tile (11, 10) spans x 176..192; the drop at
    /// x = 163 has full-box right edge 179 (overlaps) but probe right edge
    /// 163+3+10 = 176 (TOUCHES — strict > fails) — the old full-box
    /// stand-in read wet.
    #[test]
    fn w4_f47ds_the_wet_probe_is_the_centre_inset_box() {
        let mut w = World::new("probe".into(), 32, 80);
        let i = w.index(11, 10);
        w.tiles[i].liquid = 255;
        w.tiles[i].set_liquid_kind(tr_core::tile::LiquidKind::Shimmer);
        w.compute_column_surface();
        w.compute_chunks();
        // pos (163, 160): probe box x 166..176, y 164..172 — the cell
        // x 176..192, y 160..160+0 (liquid 255 → surface drop (1/32)*2 =
        // 0.0625, th 16) — the touching X edge is not an overlap → dry.
        let d = ItemDrop::new(2, 1, 0, 163.0, 160.0, 0.0, 0.0, 0.0);
        assert_eq!(d.wet_probe(&w), (false, false, false));
        // Shift 2 px right: probe x 168..178 overlaps 176..192 → wet +
        // shimmer (the FIRST-cell-wins kind flag).
        let d2 = ItemDrop::new(2, 1, 0, 165.0, 160.0, 0.0, 0.0, 0.0);
        assert_eq!(d2.wet_probe(&w), (true, false, true));
    }

    /// `Collision.cs:1613-1616` — the liquid-surface drop: a quarter-full
    /// cell (liquid 64) drops its surface by (256-64)/32*2 = 12 px, so the
    /// probe box must reach BELOW y+12 to count. The old cell-grid
    /// stand-in ignored the drop.
    #[test]
    fn w4_f47ds_the_wet_probe_respects_the_liquid_surface_drop() {
        let mut w = World::new("surf".into(), 32, 80);
        let i = w.index(10, 10);
        w.tiles[i].liquid = 64; // surface at y 160+12 = 172, depth 4
        w.compute_column_surface();
        w.compute_chunks();
        // Probe y 164..172 — its bottom TOUCHES the 172 surface (strict >
        // fails) → dry.
        let d = ItemDrop::new(2, 1, 0, 160.0, 160.0, 0.0, 0.0, 0.0);
        assert_eq!(d.wet_probe(&w).0, false);
        // Probe y 168..176 overlaps 172..176 → wet.
        let d2 = ItemDrop::new(2, 1, 0, 160.0, 164.0, 0.0, 0.0, 0.0);
        assert_eq!(d2.wet_probe(&w).0, true);
        // LavaCollision keeps the FULL box (no inset) but the same surface
        // drop: pos (160, 156) box y 156..172 TOUCHES 172 — strict > fails.
        let j = w.index(10, 10);
        w.tiles[j].set_liquid_kind(tr_core::tile::LiquidKind::Lava);
        let d3 = ItemDrop::new(2, 1, 0, 160.0, 156.0, 0.0, 0.0, 0.0);
        assert!(!d3.lava_probe(&w), "the touching edge is not an overlap");
        let d4 = ItemDrop::new(2, 1, 0, 160.0, 157.0, 0.0, 0.0, 0.0);
        assert!(d4.lava_probe(&w), "box y 157..173 overlaps the 172 surface");
    }

    /// `Collision.cs:1613-1616` — the surface drops by (256-liquid)/32*2.
    /// A half-full shimmer cell (liquid 128) has its surface 8 px down; a
    /// drop whose centre-shrunk box sits in the top 8 px is NOT wet. The
    /// old naive full-box overlap reported wet there. (Keep-one 144: the
    /// e19 lane's `box_is_wet` witness folded — the draw-feed bool probe
    /// runs the same box maths as `wet_probe`.)
    #[test]
    fn w4_f47ds_the_box_is_wet_probe_uses_the_liquid_surface_offset() {
        // This witness reads `player::wet_collision` (via `box_is_wet`), which
        // clamps its scan bottom to `height - 40` (`player.rs:24461`,
        // `Collision.cs:1572-1651`); an 80-row world keeps rows 18-19 inside
        // that scan (real worlds are ≫ 40). NB the `npc_ai_slime::wet_collision`
        // engine behind `wet_probe` falls back to `height - 1` on worlds
        // ≤ 40 rows tall (`npc_ai_slime.rs:907-913`), so the two engines
        // disagree only on such synthetic worlds — the item fixtures are 80
        // rows tall so neither path takes that fallback.
        let mut w = World::new("items".into(), 32, 80);
        let j = w.index(10, 19);
        w.tiles[j] = Tile::default();
        w.tiles[j].set_liquid_kind(tr_core::tile::LiquidKind::Shimmer);
        w.tiles[j].liquid = 128; // half-full: surface at 19*16 + 8
        // The drop's box top at 19*16 (the cell top), 16 tall → the centre-
        // shrunk probe (8 tall, centred) spans 19*16+4 .. +12; the liquid
        // starts at +8, so it DOES overlap. Park it higher: top at 19*16-8 →
        // probe spans -4 .. +4 relative to the cell → above the +8 surface.
        let d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 19.0 * TILE_PX - 8.0, 0.0, 0.0, 0.0);
        assert!(!d.box_is_wet(&w), "above the half-full surface is dry");
        // A full cell (liquid 255, surface at +0.06) IS wet at the same spot.
        w.tiles[j].liquid = 255;
        assert!(d.box_is_wet(&w), "the full cell wets the box");
    }

    /// `WorldItem.cs:891-970` — the entry latch: a dry drop whose inset
    /// probe finds shimmer arms wetCount 20 + the ENTRY splash (the sticky
    /// shimmer flag gates the arm); the `:1054-1057` decrement runs the
    /// same tick (20 → 19). The flags are STICKY (`:882-890` only sets).
    #[test]
    fn w4_f47ds_the_entry_splash_latches_with_the_sticky_flags() {
        let mut w = World::new("entry".into(), 40, 80);
        for x in 0..40 {
            let i = w.index(x, 12);
            w.tiles[i].liquid = 255;
            w.tiles[i].set_liquid_kind(tr_core::tile::LiquidKind::Shimmer);
        }
        w.compute_column_surface();
        w.compute_chunks();
        // Keep-one 144 re-pin: the 16-box probe spans pos.y+4 .. pos.y+12;
        // the row-12 surface sits at 192.06, so pos.y 176 (the old 11*16)
        // gives 180..188 — dry. Park at 184: probe 188..196 overlaps.
        let mut d = ItemDrop::new(2, 1, 0, 30.0 * TILE_PX, 184.0, 0.0, 0.0, 0.0);
        d.update(&w, 1.0 / 60.0);
        assert!(d.wet && d.shimmer_wet);
        assert_eq!(d.wet_count, 19, "20 armed, decremented same tick");
        let s = d.splash_due.expect("the entry splash armed");
        assert!(!s.exit && s.shimmer && !s.lava && !s.honey);
        // The next tick: already wet → no second latch.
        d.splash_due = None;
        d.update(&w, 1.0 / 60.0);
        assert!(d.splash_due.is_none(), "the entry fires once");
    }

    /// `WorldItem.cs:971-1053` — the exit latch snapshots the STICKY flags
    /// BEFORE the `:1048-1053` dry clear: the drained splash still sees
    /// shimmer even though the drop's flags read false afterwards.
    #[test]
    fn w4_f47ds_the_exit_splash_snapshots_the_pre_clear_flags() {
        let w = World::new("exit".into(), 40, 80);
        let mut d = ItemDrop::new(2, 1, 0, 30.0 * TILE_PX, 11.0 * TILE_PX, 0.0, 0.0, 0.0);
        d.wet = true;
        d.shimmer_wet = true;
        d.update(&w, 1.0 / 60.0);
        assert!(!d.wet && !d.shimmer_wet, "the dry clear ran");
        let s = d.splash_due.expect("the exit splash armed");
        assert!(s.exit && s.shimmer, "the snapshot keeps the pre-clear flag");
        assert_eq!(d.wet_count, 19);
    }

    /// `WorldItem.cs:898-925` — the shimmer entry arm's draw census: 10
    /// dust-308 spawns (6 draws each: pos pair, vel pair, frame Next(3),
    /// scale Next(-20,21)) + 10 Next(6) colours + the style-4 cue's
    /// Next(-20,1) pitch (`LegacySoundPlayer.cs:881-885`) = 71 draws on the caller's stream; the per-dust
    /// modifiers (vy −4 after the 308 tweak's +1, vx ×2.5 after its ×0.5,
    /// scale SET 0.8, noGravity) and the four-colour switch land verbatim.
    #[test]
    fn w4_f47ds_the_shimmer_entry_splash_draws_71_and_colours_verbatim() {
        let w = World::new("splash".into(), 40, 80);
        let mut pool = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: 6000,
            ..Default::default()
        };
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = tr_core::unified_random::UnifiedRandom::new(4242);
        let mut d = ItemDrop::new(2, 1, 0, 300.0, 300.0, 0.0, 0.0, 0.0);
        d.splash_due = Some(Splash {
            exit: false,
            lava: false,
            shimmer: true,
            honey: false,
            pos: d.pos,
        });
        d.splash(&mut pool, &ctx, &w, &mut audio, &mut rng, 0);
        assert!(d.splash_due.is_none(), "the latch spent");
        // The twin: 10 x (6 NewDust draws + 1 colour) + 1 pitch.
        let mut twin = tr_core::unified_random::UnifiedRandom::new(4242);
        let mut colours = Vec::new();
        for _ in 0..10 {
            twin.next_max(24); // width+12-4 = 24 (the 16 box, keep-one 144)
            twin.next_max(20); // 24-4 = 20
            twin.next_range(-20, 21);
            twin.next_range(-20, 21);
            twin.next_max(3);
            twin.next_range(-20, 21);
            colours.push(twin.next_max(6));
        }
        twin.next_range(-20, 1); // the style-4 pitch (`LegacySoundPlayer.cs:884`)
        assert_eq!(rng, twin, "71 draws exactly, in C# order");
        // The dust modifiers: slot 0's scale SET 0.8 (not the roll), the
        // colour from the first pick, noGravity, alpha untouched (0).
        let d0 = pool.slot_mut(0);
        assert_eq!(d0.dust_type, 308);
        assert_eq!(d0.scale, 0.8);
        assert!(d0.no_gravity);
        assert_eq!(d0.alpha, 0, "the shimmer arm sets no alpha");
        let expect = match colours[0] {
            0 => (255u8, 255u8, 210u8),
            1 => (190, 245, 255),
            2 => (255, 150, 255),
            _ => (190, 175, 255),
        };
        assert_eq!((d0.color.r, d0.color.g, d0.color.b), expect);
        // ARBITER 144 fold — the e19 16-box anchor bands (its
        // `..._draws_71_at_the_16_box` witness, re-driven through the
        // keeper method): anchor x = pos.X−6, the roll +4..+27 → 298..321;
        // anchor y = pos.Y + height/2 − 8 = pos.Y + 0 at the 16 box, the
        // roll +4..+23 → 304..323. The old 14-box sat 1 px high.
        assert!((298.0..=321.0).contains(&d0.position.x), "x: {}", d0.position.x);
        assert!((304.0..=323.0).contains(&d0.position.y), "y: {}", d0.position.y);
    }

    /// `WorldItem.cs:954-966` — the lava gate WINS over shimmer/honey (the
    /// `!flag2` else): 5 dust-35, scale 1.3, alpha 100, vy −1.5 after the
    /// type-35 tweak's −0.5 pin, the style-1 cue (one Next(-10,11)).
    #[test]
    fn w4_f47ds_the_lava_splash_wins_the_gate_and_draws_31() {
        let w = World::new("lsplash".into(), 40, 80);
        let mut pool = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: 6000,
            ..Default::default()
        };
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = tr_core::unified_random::UnifiedRandom::new(7);
        let mut d = ItemDrop::new(2, 1, 0, 300.0, 300.0, 0.0, 0.0, 0.0);
        d.splash_due = Some(Splash {
            exit: true,
            lava: true,
            shimmer: true, // the lava gate still wins
            honey: true,
            pos: d.pos,
        });
        // a09-S03-1 — the cue style follows the WINNING arm: lava keeps the
        // style-1 default even with the sticky shimmer flag set, so the pitch
        // window is -10..11, not the shimmer 4/5 window (`SoundEngine.cs:102`).
        let lava_cue = Splash { exit: true, lava: true, shimmer: true, honey: true, pos: d.pos };
        assert_eq!(ItemDrop::splash_cue_style(&lava_cue), 1, "the lava arm's style-1 cue");
        let shimmer_entry = Splash { exit: false, lava: false, shimmer: true, honey: false, pos: d.pos };
        assert_eq!(ItemDrop::splash_cue_style(&shimmer_entry), 4, "the shimmer entry style");
        let shimmer_exit = Splash { exit: true, lava: false, shimmer: true, honey: false, pos: d.pos };
        assert_eq!(ItemDrop::splash_cue_style(&shimmer_exit), 5, "the shimmer exit style");
        d.splash(&mut pool, &ctx, &w, &mut audio, &mut rng, 0);
        let mut twin = tr_core::unified_random::UnifiedRandom::new(7);
        for _ in 0..5 {
            twin.next_max(24); // width+12-4 = 24 (the 16 box)
            twin.next_max(20);
            twin.next_range(-20, 21);
            twin.next_range(-20, 21);
            twin.next_max(3);
            twin.next_range(-20, 21);
        }
        twin.next_range(-10, 11); // the style-1 pitch (`LegacySoundPlayer.cs:888`)
        assert_eq!(rng, twin, "5x6 + 1 = 31 draws (no colour picks)");
        let d0 = pool.slot_mut(0);
        assert_eq!(d0.dust_type, 35);
        assert_eq!(d0.scale, 1.3);
        assert_eq!(d0.alpha, 100);
        // vy: the roll, then the type-35 pin −0.5 (`Dust.cs:251-254`), then
        // the arm's −1.5 — the pin is overwritten by the arm's += only in
        // part: −0.5 + −1.5 = −2.0.
        assert_eq!(d0.velocity.y, -2.0);
        assert!(d0.no_gravity);
        // ARBITER 144 fold — the e19 lava census's family count: exactly 5
        // active dust-35 slots, no 308/152 strays (the gate picks ONE arm).
        let n35 = pool.slots().iter().filter(|d| d.active && d.dust_type == 35).count();
        assert_eq!(n35, 5, "the lava family, not 308/152");
    }

    /// ARBITER 144 fold — the e19 `w4_e19_the_water_exit_anchor_drops_the_
    /// minus_8` witness re-driven through the keeper method: the water EXIT
    /// anchor drops the −8 (`WorldItem.cs:1023` vs `:944`); at the 16 box
    /// the exit anchor is `pos.Y + 8` vs the entry's `pos.Y + 0`
    /// (`height/2 − 8` cancels). Same seed → same rolls; the only delta is
    /// the anchor's 8 px. WRITTEN NOT RUN (code-only lane).
    #[test]
    fn w4_f47k1_the_water_exit_anchor_drops_the_minus_8() {
        let w = World::new("spw".into(), 40, 80);
        let ctx = tr_core::particles::SpawnCtx {
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: 6000,
            ..Default::default()
        };
        let mut ys = Vec::new();
        for exit in [false, true] {
            let mut pool = tr_core::particles::DustPool::new();
            let mut audio = crate::audio::Audio::new(None);
            let mut rng = tr_core::unified_random::UnifiedRandom::new(99);
            let mut d = ItemDrop::new(2, 1, 0, 300.0, 300.0, 0.0, 0.0, 0.0);
            d.splash_due = Some(Splash {
                exit,
                lava: false,
                shimmer: false,
                honey: false,
                pos: d.pos,
            });
            d.splash(&mut pool, &ctx, &w, &mut audio, &mut rng, 0);
            let d0 = pool.slot_mut(0);
            assert_eq!(d0.dust_type, tr_core::particles::dust_water(0));
            ys.push(d0.position.y);
        }
        assert_eq!(ys[1] - ys[0], 8.0, "entry {:?} exit {:?}", ys[0], ys[1]);
        assert!((304.0..=323.0).contains(&ys[0]), "entry band at pos.Y+0");
    }

    /// ARBITER FINAL v2 fold тАФ the e19 seal witness
    /// `w4_e19_the_entry_splash_gate_reads_the_local_lava_probe` re-driven
    /// through the keeper latch: the `:898` entry gate reads the LOCAL
    /// `flag2` (this tick's `LavaCollision`), NOT the sticky `base.lavaWet`.
    /// A drop whose sticky lava flag is FALSE at the tick head still queues
    /// the LAVA family when the local probe hits lava this tick: the latch
    /// reads `lava_now`, and the `:878-881` arm sets the sticky flag the
    /// same tick. The e19 seal landed the identical verbatim read тАФ this
    /// twin completes the keeper's witness superset (v2 §fold 4).
    /// WRITTEN NOT RUN (code-only lane).
    #[test]
    fn w4_f47k2_the_entry_splash_gate_reads_the_local_lava_probe() {
        // The f47 entry-latch fixture shape: a 40x80 world (the slime-engine
        // probe clamps its scan to `height - 40`), the lava pool at row 12.
        let mut w = World::new("entrylava".into(), 40, 80);
        for x in 0..40 {
            let j = w.index(x, 12);
            w.tiles[j].liquid = 255;
            w.tiles[j].set_liquid_kind(tr_core::tile::LiquidKind::Lava);
        }
        w.compute_column_surface();
        w.compute_chunks();
        // Park at y 184: the inset probe (y+4..+12 = 188..196) overlaps the
        // row-12 surface (192.06); the full-box LavaCollision hits too.
        let mut d = ItemDrop::new(2, 1, 0, 30.0 * TILE_PX, 184.0, 0.0, 0.0, 0.0);
        assert!(!d.lava_wet, "the sticky flag starts false");
        d.update(&w, 1.0 / 60.0);
        assert!(d.wet && d.lava_wet, "the :878-881 arm set the sticky flag");
        let s = d.splash_due.expect("the entry splash armed");
        assert!(!s.exit && s.lava, "the gate read the LOCAL probe (:898)");
        assert_eq!(d.wet_count, 19, "20 armed, decremented same tick");
    }
}

/// S1-P-i47 — the ground-item pickup/stacking witnesses (`Player.GrabItems`
/// `Player.cs:35237-35308`, `GetItem` `Player.cs:39719-39789`, `ItemSpace`
/// `Player.cs:39542-39586`, `WorldItem.TryCombiningIntoNearbyItems`
/// `WorldItem.cs:157-186`). Written, not run (the code-only swarm).
#[cfg(test)]
mod s1_p_i47_tests {
    use super::*;
    use super::tests::ground;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot { kind, name: registry::name(kind), count, prefix: 0 }
    }

    fn empty_inv() -> [ItemSlot; INV] {
        [EMPTY_SLOT; INV]
    }

    /// `GetItemGrabRange` (`Player.cs:35467-35503`): the base 42 plus each
    /// margin — the accessory flags, the unconditional 4143/3822/nebula
    /// rows, the Journey far-range +240.
    #[test]
    fn the_grab_range_margins_follow_the_csharp_rows() {
        let f = GrabFlags::default();
        assert_eq!(get_item_grab_range(3, f), 42, "the base");
        assert_eq!(get_item_grab_range(4143, f), 42 + 300, "the mana pickup");
        assert_eq!(get_item_grab_range(3822, f), 42 + 50, "the void lens");
        assert_eq!(get_item_grab_range(3453, f), 42 + 100, "the nebula row");
        let gold = GrabFlags { gold_ring: true, ..f };
        assert_eq!(get_item_grab_range(71, gold), 42 + 350, "the gold ring");
        assert_eq!(get_item_grab_range(3, gold), 42, "non-coins unaffected");
        let life = GrabFlags { life_magnet: true, ..f };
        assert_eq!(get_item_grab_range(58, life), 42 + 250, "the heart");
        assert_eq!(get_item_grab_range(1734, life), 42 + 250);
        let mana = GrabFlags { mana_magnet: true, ..f };
        assert_eq!(get_item_grab_range(184, mana), 42 + 300, "the star");
        let treasure = GrabFlags { treasure_magnet: true, ..f };
        assert_eq!(get_item_grab_range(3, treasure), 42 + 150);
        let journey = GrabFlags { journey_far_range: true, ..f };
        assert_eq!(get_item_grab_range(3, journey), 42 + 240);
        // The margins stack (`:35470-35502`'s independent ifs).
        let all = GrabFlags {
            gold_ring: true,
            treasure_magnet: true,
            journey_far_range: true,
            ..f
        };
        assert_eq!(get_item_grab_range(73, all), 42 + 350 + 150 + 240);
    }

    /// `PullItem_Common` (`Player.cs:35315-35361`): ±0.45 per tick under the
    /// ±4 cap (X carries the player's vx, Y does not), plus the 0.75 brake
    /// while the velocity points away.
    #[test]
    fn the_common_pull_accelerates_and_brakes() {
        // Drop to the LEFT/ABOVE the player, at rest: one tick adds 0.45
        // on both axes toward the player.
        let mut vel = Vec2::ZERO;
        pull_item_common(Vec2::ZERO, &mut vel, Vec2::new(30.0, 30.0), 0.0, 0.75);
        assert!((vel.x - 0.45).abs() < 1e-6);
        assert!((vel.y - 0.45).abs() < 1e-6);
        // Moving AWAY at -1: the base step plus the 0.45*0.75 brake.
        let mut vel = Vec2::new(-1.0, -1.0);
        pull_item_common(Vec2::ZERO, &mut vel, Vec2::new(30.0, 30.0), 0.0, 0.75);
        assert!((vel.x - (-1.0 + 0.45 + 0.3375)).abs() < 1e-6);
        assert!((vel.y - (-1.0 + 0.45 + 0.3375)).abs() < 1e-6);
        // At the cap: no further acceleration (X's cap carries the player
        // velocity term `:35319`, Y's does not `:35341`).
        let mut vel = Vec2::new(4.0, 4.0);
        pull_item_common(Vec2::ZERO, &mut vel, Vec2::new(30.0, 30.0), 0.0, 0.75);
        assert_eq!(vel, Vec2::new(4.0, 4.0));
        let mut vel = Vec2::new(4.0, 4.0);
        pull_item_common(Vec2::ZERO, &mut vel, Vec2::new(30.0, 30.0), 2.0, 0.75);
        assert!((vel.x - 4.45).abs() < 1e-6, "the player's run widens the X cap");
        assert_eq!(vel.y, 4.0, "Y's cap carries no player term");
    }

    /// `PullItem_Pickup` (`Player.cs:35363-35374`): the blended
    /// `(v*(acc-1) + speed*dir)/acc` — the magnet arms' (12, 5) pair.
    #[test]
    fn the_magnet_pull_blends_with_weight_one_over_acc() {
        // 3-4-5 geometry: the pull vector is (12*3/5, 12*4/5) = (7.2, 9.6).
        let mut vel = Vec2::new(1.0, -1.0);
        pull_item_pickup(Vec2::ZERO, &mut vel, Vec2::new(3.0, 4.0), 12.0, 5);
        assert!((vel.x - (1.0 * 4.0 + 7.2) / 5.0).abs() < 1e-5);
        assert!((vel.y - (-1.0 * 4.0 + 9.6) / 5.0).abs() < 1e-5);
    }

    /// `ItemSpace` (`Player.cs:39542-39586`): the grid/ammo/vault scans and
    /// the favorited one-per-inventory guard.
    #[test]
    fn item_space_scans_grid_ammo_and_vault() {
        let no_fav = |_: usize| false;
        // An empty grid accepts.
        let s = item_space(&empty_inv(), &[EMPTY_SLOT; 4], 3, 0, no_fav, None, no_fav);
        assert!(s.can_take && !s.to_void_vault);
        // A full grid refuses…
        let full: [ItemSlot; INV] = std::array::from_fn(|_| slot(2, 9999));
        let s = item_space(&full, &[EMPTY_SLOT; 4], 3, 0, no_fav, None, no_fav);
        assert!(!s.can_take);
        // …but a partial same-kind AMMO stack answers the ungated scan
        // (`:39574-39580`).
        let mut ammo = [EMPTY_SLOT; 4];
        ammo[2] = slot(3, 10);
        let s = item_space(&full, &ammo, 3, 0, no_fav, None, no_fav);
        assert!(s.can_take);
        // An empty ammo slot takes an arrow (`CanFillEmptyAmmoSlot`,
        // `Item.cs:1373-1380` — the wooden arrow 40 is not on the refusal
        // list), but not the gel 23 (`:1375`'s explicit id).
        let s = item_space(&full, &[EMPTY_SLOT; 4], 40, 0, no_fav, None, no_fav);
        assert!(s.can_take, "the arrow claims an empty ammo row");
        let s = item_space(&full, &[EMPTY_SLOT; 4], 23, 0, no_fav, None, no_fav);
        assert!(!s.can_take, "the gel never claims an empty ammo row");
        // The vault answers with the to-vault flag (`:39581-39584`).
        let vault: crate::bank::BankStore = [EMPTY_SLOT; 40];
        let s = item_space(&full, &[EMPTY_SLOT; 4], 3, 0, no_fav, Some(&vault), no_fav);
        assert!(s.can_take && s.to_void_vault);
        // `IsAPickup` always fits (`:39544-39547`), even with everything full.
        let full_vault: crate::bank::BankStore = std::array::from_fn(|_| slot(2, 9999));
        let s = item_space(&full, &[slot(2, 9999); 4], 58, 0, no_fav, Some(&full_vault), no_fav);
        assert!(s.can_take && !s.to_void_vault);
        // The favorited one-per-inventory guard (`CanItemSlotAcceptPickup`
        // `:39615-39618`): the large gem 1522 is an override-true kind
        // (`ItemID.cs:1221-1279`) with a stackable maxStack — a PARTIAL
        // favorited stack refuses the merge, the same stack unfavorited
        // accepts it.
        let mut inv = full;
        inv[0] = slot(1522, 1);
        let fav0 = |i: usize| i == 0;
        let s = item_space(&inv, &[slot(2, 9999); 4], 1522, 0, fav0, None, no_fav);
        assert!(!s.can_take, "the favorited gem stack refuses");
        let s = item_space(&inv, &[slot(2, 9999); 4], 1522, 0, no_fav, None, no_fav);
        assert!(s.can_take, "unfavorited it merges");
        // A consumable favorite still merges (`OnlyNeedOneInInventory`
        // false for the dirt 2, `Item.cs:1171-1187`).
        let mut inv2 = full;
        inv2[0] = slot(2, 10);
        let s = item_space(&inv2, &[EMPTY_SLOT; 4], 2, 0, fav0, None, no_fav);
        assert!(s.can_take, "a consumable favorite still merges");
    }

    /// W4-g56 — `ItemSpaceForCofveve`'s accept probe reads the vault slot's
    /// OWN favorited flag (`Player.cs:39601` → `CanItemSlotAcceptPickup`
    /// `:39615-39618`): a PARTIAL favorited one-per-inventory vault stack
    /// refuses the merge (the large gem 1522 is an override-true kind),
    /// the same stack unfavorited accepts it. An EMPTY vault slot always
    /// accepts regardless of the flag.
    #[test]
    fn w4_g56_the_cofveve_probe_reads_the_vault_favorite() {
        let no_fav = |_: usize| false;
        let full: [ItemSlot; INV] = std::array::from_fn(|_| slot(2, 9999));
        let mut vault: crate::bank::BankStore = std::array::from_fn(|_| slot(2, 9999));
        vault[0] = slot(1522, 1); // a partial favorited gem stack
        let fav0 = |i: usize| i == 0;
        let s = item_space(&full, &[slot(2, 9999); 4], 1522, 0, no_fav, Some(&vault), fav0);
        assert!(!s.can_take, "the favorited vault gem refuses the merge");
        let s = item_space(&full, &[slot(2, 9999); 4], 1522, 0, no_fav, Some(&vault), no_fav);
        assert!(s.can_take && s.to_void_vault, "unfavorited it merges");
        // An empty vault slot accepts even with the flag set (`:39611-39613`).
        let mut vault2: crate::bank::BankStore = std::array::from_fn(|_| slot(2, 9999));
        vault2[5] = EMPTY_SLOT;
        let fav5 = |i: usize| i == 5;
        let s = item_space(&full, &[slot(2, 9999); 4], 3, 0, no_fav, Some(&vault2), fav5);
        assert!(s.can_take && s.to_void_vault, "the empty slot takes it");
    }

    /// `Item.FitsAmmoSlot`/`CanFillEmptyAmmoSlot` (`Item.cs:1364-1380`):
    /// the notAmmo set and the empty-slot refusal list.
    #[test]
    fn the_ammo_predicates_match_the_csharp_sets() {
        assert!(fits_ammo_slot(40), "the wooden arrow");
        assert!(!fits_ammo_slot(9), "the wood is no ammo");
        assert!(fits_ammo_slot(353), "the ale's carve-out (:1368)");
        assert!(!fits_ammo_slot(27), "the acorn is notAmmo");
        assert!(!fits_ammo_slot(71), "the coins are notAmmo");
        assert!(!fits_ammo_slot(169), "the sand is notAmmo");
        assert!(can_fill_empty_ammo_slot(40));
        assert!(!can_fill_empty_ammo_slot(23), "the gel refusal (:1375)");
        assert!(!can_fill_empty_ammo_slot(75), "the fallen star refusal");
        assert!(!can_fill_empty_ammo_slot(353), "the ale refusal");
        assert!(!can_fill_empty_ammo_slot(27), "notAmmo refuses");
    }

    /// `Item.CanPassivelyStackInWorld` (`Item.cs:41765-41785` + the
    /// `ItemID.cs:1283-1307` overrides).
    #[test]
    fn the_passive_stack_predicate_matches_the_overrides() {
        assert!(can_passively_stack_in_world(9), "the wood stacks");
        assert!(can_passively_stack_in_world(2), "the dirt stacks");
        assert!(!can_passively_stack_in_world(71), "the coins never");
        assert!(!can_passively_stack_in_world(75), "the fallen star never");
        assert!(can_passively_stack_in_world(205), "the empty bucket override");
        assert!(can_passively_stack_in_world(3817), "the medal override");
        // The pickaxe's maxStack is 9999 but it is a useStyle-1
        // non-consumable → OnlyNeedOneInInventory true → refuses.
        assert!(!can_passively_stack_in_world(1));
        assert!(only_need_one_in_inventory(1));
        assert!(!only_need_one_in_inventory(9), "the consumable wood");
        assert!(only_need_one_in_inventory(50), "the magic mirror");
        assert!(only_need_one_in_inventory(1522), "the large gem override");
        assert!(!only_need_one_in_inventory(267), "the doll override");
    }

    /// `deposit_pickup` — the `GetItem` walk order (S1-P-i47): ammo pre-pass
    /// first, occupied forward, usable hotbar, empty REVERSE.
    #[test]
    fn the_deposit_walk_follows_the_getitem_order() {
        // The arrow lands in a PARTIAL ammo stack first (`FillAmmo`
        // `:39653-39693`); the overflow 16 then rides FillAmmo's OWN empty
        // pass (`CanFillEmptyAmmoSlot`, `:39694-39716`) into ammo[0] — the
        // grid never sees it.
        let mut inv = empty_inv();
        let mut ammo = [EMPTY_SLOT; 4];
        ammo[1] = slot(40, 9990);
        let mut fills = Vec::new();
        let left = deposit_pickup(&mut inv, &mut ammo, 40, 0, 25, |_| false, &mut |_, m, _| fills.push(m));
        assert_eq!(left, 0);
        assert_eq!(ammo[1].count, 9999, "the ammo partial took 9");
        assert_eq!(ammo[0].count, 16, "the overflow claimed the empty ammo row");
        // C# empty-destination gate is `type == 0` (`Player.cs:39943`), not
        // `count == 0`; an untouched slot is the canonical air `EMPTY_SLOT`.
        assert!(inv.iter().all(|s| *s == EMPTY_SLOT), "the grid stayed out");
        assert_eq!(fills, vec![9, 16], "one notify per accepted slot");
        // With NO empty ammo row left, the overflow falls to the grid —
        // the arrow's useStyle is 0 (`Item.cs` case 40), so the hotbar arm
        // skips it and the REVERSE grid scan takes it (`:39776-39782`).
        let mut inv = empty_inv();
        let mut ammo = [slot(2, 9999), slot(40, 9990), slot(2, 9999), slot(2, 9999)];
        let left = deposit_pickup(&mut inv, &mut ammo, 40, 0, 25, |_| false, &mut |_, _, _| {});
        assert_eq!(left, 0);
        assert_eq!(ammo[1].count, 9999);
        assert_eq!(inv[0], EMPTY_SLOT, "the useStyle-0 kind skips the hotbar");
        assert_eq!(inv[INV - 1].kind, 40);
        assert_eq!(inv[INV - 1].count, 16);
        // An empty ammo slot takes a whole arrow stack when no partial
        // exists (`CanFillEmptyAmmoSlot`, `:39694-39716`).
        let mut inv = empty_inv();
        let mut ammo = [EMPTY_SLOT; 4];
        let left = deposit_pickup(&mut inv, &mut ammo, 40, 0, 7, |_| false, &mut |_, _, _| {});
        assert_eq!(left, 0);
        assert_eq!(ammo[0].count, 7, "the first empty ammo row");
        assert!(inv.iter().all(|s| *s == EMPTY_SLOT));
        // The gel never claims an ammo row — it rides the grid.
        let mut inv = empty_inv();
        let mut ammo = [EMPTY_SLOT; 4];
        let left = deposit_pickup(&mut inv, &mut ammo, 23, 0, 5, |_| false, &mut |_, _, _| {});
        assert_eq!(left, 0);
        assert!(ammo.iter().all(|s| *s == EMPTY_SLOT));
        assert_eq!(inv[INV - 1].kind, 23, "the useStyle-0 gel goes REVERSE");
        // A usable kind (the stone 3, useStyle 1) takes the empty hotbar.
        let mut inv = empty_inv();
        let left = deposit_pickup(&mut inv, &mut [EMPTY_SLOT; 4], 3, 0, 5, |_| false, &mut |_, _, _| {});
        assert_eq!(left, 0);
        assert_eq!(inv[0].kind, 3);
        // The occupied merge runs FORWARD before any empty slot: a partial
        // stone in row 30 takes the drop even with the hotbar empty.
        let mut inv = empty_inv();
        inv[30] = slot(3, 100);
        let left = deposit_pickup(&mut inv, &mut [EMPTY_SLOT; 4], 3, 0, 5, |_| false, &mut |_, _, _| {});
        assert_eq!(left, 0);
        assert_eq!(inv[30].count, 105);
        assert_eq!(inv[0], EMPTY_SLOT);
        // A favorited CONSUMABLE stack still merges — the guard only fires
        // for `OnlyNeedOneInInventory` kinds (`:39615-39618`; the Work
        // Bench 36 is consumable, `Item.cs:1171`).
        let mut inv = empty_inv();
        inv[49] = slot(36, 1);
        let left = deposit_pickup(&mut inv, &mut [EMPTY_SLOT; 4], 36, 0, 1, |i| i == 49, &mut |_, _, _| {});
        assert_eq!(left, 0);
        assert_eq!(inv[49].count, 2);
        // A full grid returns the remainder (the caller's vault/world step).
        let full: [ItemSlot; INV] = std::array::from_fn(|_| slot(2, 9999));
        let mut inv = full;
        let left = deposit_pickup(&mut inv, &mut [slot(2, 9999); 4], 3, 0, 5, |_| false, &mut |_, _, _| {});
        assert_eq!(left, 5, "nothing fit — the remainder returns");
    }

    /// Audit 3 F501 c0668 (`12/a12-061`): C# inventory emptiness is `type ==
    /// 0` (`Player.cs:39943` `if (inventory[i].type != 0) return false;`,
    /// `:39698` `if (inventory[j].type == 0)`, `:39877` `type > 0 && stack <
    /// maxStack && CanItemSlotAcceptPickup`), NOT `stack == 0`. A saved `.plr`
    /// slot can carry `type > 0` with `stack <= 0` (F616 c0200,
    /// `Player.cs:56070-56084`): it is occupied (merges into itself) and is
    /// never an empty-slot destination. Also covers the sibling
    /// `item_space_scan` / `deposit_pickup` (`FillAmmo`) scans.
    #[test]
    fn c0668_inventory_emptiness_is_kind_zero_not_count_zero() {
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        let full_dirt: [ItemSlot; INV] = std::array::from_fn(|_| slot(2, 9999));
        // (a) A `kind != 0, count == 0` slot is NOT an empty destination:
        // kind 53 (Cloudina Bottle, useStyle 0) has no matching stack and no
        // empty hotbar/reverse slot (the only count-0 slot has kind 3) → None.
        let mut inv = full_dirt;
        inv[0] = slot(3, 0);
        assert_eq!(
            slot_for_pickup(&mut inv, &mut coins, &mut ammo, 53, 0),
            None,
            "a type>0 stack-0 slot is occupied, not empty"
        );
        // (b) The same slot is an OCCUPIED merge target for its own kind:
        // `GetItem_FillIntoOccupiedSlot` (`:39877`) accepts `type > 0`,
        // `stack 0 < maxStack`, `CanStack` → it merges up to maxStack
        // (`:39883-39898`) and the remainder (1) stays unplaced (no empty).
        let mut inv = full_dirt;
        inv[0] = slot(3, 0);
        let left = fill_pickup(&mut inv, &mut coins, &mut ammo, 3, 0, 10_000);
        assert_eq!(inv[0].kind, 3);
        assert_eq!(inv[0].count, registry::max_stack(3), "merged up to maxStack");
        assert_eq!(left, 10_000 - registry::max_stack(3), "overflow returns");
        // (c) `FillAmmo` (`Player.cs:39655-39693`): `type > 0` stack-0 merges
        // in place (not the `type == 0` empty assign), splitting at
        // maxStack; the overflow has no empty type-0 ammo row left.
        let mut inv = full_dirt;
        let mut ammo = [slot(2, 9999); crate::inv::AMMO];
        ammo[0] = slot(40, 0); // Wooden Arrow type>0, stack 0
        let left = fill_pickup(&mut inv, &mut coins, &mut ammo, 40, 0, 10_000);
        assert_eq!(ammo[0].count, registry::max_stack(40), "arrow stack filled");
        assert_eq!(left, 10_000 - registry::max_stack(40), "remainder returns");
        // (d) `deposit_pickup`'s FillAmmo mirror: same stack-0 merge and the
        // empty-ammo scan checks `kind == 0` (C# `type == 0`, `:39698`).
        let mut inv = full_dirt;
        let mut ammo = [slot(2, 9999); crate::inv::AMMO];
        ammo[0] = slot(40, 0);
        let left = deposit_pickup(&mut inv, &mut ammo, 40, 0, 10_000, |_| false, &mut |_, _, _| {});
        assert_eq!(ammo[0].count, registry::max_stack(40));
        assert_eq!(left, 10_000 - registry::max_stack(40));
        // (e) `item_space`'s `CanGoIntoAmmoOnPickup` empty gate is
        // `type == 0` (`Player.cs:39626-39633`): a type-2 stack-0 ammo slot
        // is not an empty slot for an arrow (CanFillEmptyAmmoSlot(40) true),
        // and fails CanStack; the same kind type-40 stack-0 slot accepts.
        let no_fav = |_: usize| false;
        let ammo_mismatch = [slot(2, 0); 4];
        let s = item_space(&full_dirt, &ammo_mismatch, 40, 0, no_fav, None, no_fav);
        assert!(!s.can_take, "type-2 stack-0 ammo slot is not an empty type-0 slot");
        let mut ammo_zero_arrow = [slot(2, 9999); 4];
        ammo_zero_arrow[0] = slot(40, 0);
        let s = item_space(&full_dirt, &ammo_zero_arrow, 40, 0, no_fav, None, no_fav);
        assert!(s.can_take, "type>0 stack-0 same-kind ammo still accepts");
        // (f) The ungated ammo merge scan (`:39574-39580`, `type > 0`) is not
        // gated on `ammo > 0` and accepts a type>0 stack-0 same-kind slot
        // even when the pickup's own ammo value is 0 (kind 2 in an ammo row).
        let ammo_zero_dirt = [slot(2, 0); 4];
        let s = item_space(&full_dirt, &ammo_zero_dirt, 2, 0, no_fav, None, no_fav);
        assert!(s.can_take, "ungated type>0 stack-0 ammo merge");
    }

    /// `GetItem_FillIntoOccupiedSlot` gates the merge on
    /// `CanItemSlotAcceptPickup` (`Player.cs:39877` → `:39615-39618`): a
    /// FAVORITED partial stack of a `OnlyNeedOneInInventory` kind refuses the
    /// merge, so the fill skips it and lands in the empty reverse slot; the
    /// unfavorited twin merges into the same stack. a09-S01-1.
    #[test]
    fn s1_p_i47_the_occupied_merge_honors_the_favorite_guard() {
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        // Unfavorited: the partial Large Amethyst stack merges.
        let mut inv = empty_inv();
        inv[3] = slot(1522, 1);
        let left =
            fill_pickup_with_favorite(&mut inv, &mut coins, &mut ammo, 1522, 0, 1, false, |_| false, None);
        assert_eq!(left, 0);
        assert_eq!(inv[3].count, 2, "unfavorited it merges");
        // Favorited: the same stack refuses; the empty reverse scan takes it.
        let mut inv = empty_inv();
        inv[3] = slot(1522, 1);
        let left = fill_pickup_with_favorite(
            &mut inv,
            &mut coins,
            &mut ammo,
            1522,
            0,
            1,
            false,
            |i| i == 3,
            None,
        );
        assert_eq!(left, 0);
        assert_eq!(inv[3].count, 1, "the favorited one-per-inventory refuses");
        assert_eq!(inv[INV - 1].count, 1, "the empty reverse slot took it");
    }

    /// `Player.GetItem` (`Player.cs:39764-39783`): a FAVORITED incoming item
    /// fills the FIRST empty slot forward (`0..num`: grid 0..49, then the coin
    /// rows for a coin), while an ordinary one scans in reverse. c5764/c5765.
    #[test]
    fn pickup_favorited_incoming_scans_empty_slots_forward() {
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        // Lens 38 (useStyle 0): unfavorited goes to the last grid slot.
        let mut inv = empty_inv();
        assert_eq!(
            slot_for_pickup_fav(&mut inv, &mut coins, &mut ammo, 38, 0, false, |_| false),
            Some(PickupSlot::Inventory(INV - 1))
        );
        // Favorited: the first empty slot 0.
        assert_eq!(
            slot_for_pickup_fav(&mut inv, &mut coins, &mut ammo, 38, 0, true, |_| false),
            Some(PickupSlot::Inventory(0))
        );
        // A coin's favorited forward scan runs grid 0..49 before the coin
        // rows (`num = 54`, `:39764-39773`); unfavorited runs coin rows first.
        assert_eq!(
            slot_for_pickup_fav(&mut inv, &mut coins, &mut ammo, 71, 0, true, |_| false),
            Some(PickupSlot::Inventory(0))
        );
        assert_eq!(
            slot_for_pickup_fav(&mut inv, &mut coins, &mut ammo, 71, 0, false, |_| false),
            Some(PickupSlot::Coin(crate::inv::COINS - 1))
        );
        // fill_pickup_with_favorite threads the flag (leftover 0).
        let left =
            fill_pickup_with_favorite(&mut inv, &mut coins, &mut ammo, 38, 0, 1, true, |_| false, None);
        assert_eq!(left, 0);
        assert_eq!((inv[0].kind, inv[0].count), (38, 1));
    }

    /// c5763: `SetDefaults` clamps `type >= ItemID.Count` (6196) to air 0
    /// (`Item.cs:40861-40864`), so the empty-slot arms name it "None" and
    /// keep type 0.
    #[test]
    fn out_of_range_kind_clamps_to_air_zero() {
        let mut air = EMPTY_SLOT;
        let mut amount = 5u32;
        assert!(air.try_add_stack(6196, &mut amount));
        assert_eq!((air.kind, air.name, air.count), (0, "None", 5));
        let mut coins = [EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [EMPTY_SLOT; crate::inv::AMMO];
        let mut inv = empty_inv();
        let left = fill_pickup(&mut inv, &mut coins, &mut ammo, 6196, 0, 1);
        assert_eq!(left, 0);
        assert_eq!(inv, empty_inv());
    }

    /// `TryCombiningIntoNearbyItems` (`WorldItem.cs:157-186`): the 30 px
    /// Manhattan merge, the cap, the lerp and the drained-source removal.
    #[test]
    fn nearby_drops_combine_up_to_the_cap() {
        let mut drops = vec![
            ItemDrop::new(9, 9990, 0, 100.0, 100.0, 0.0, 0.0, 0.0),
            ItemDrop::new(9, 20, 0, 110.0, 105.0, 0.0, 0.0, 0.0),
            ItemDrop::new(9, 5, 0, 200.0, 100.0, 0.0, 0.0, 0.0), // out of range
        ];
        let drained = ItemDrop::combine_nearby(&mut drops, 0, false, &[]);
        assert!(drained.is_empty(), "the source kept 10 — no TurnToAir");
        assert_eq!(drops[0].count, 9999, "the cap");
        assert_eq!(drops[1].count, 11, "20 - 9");
        // The lerp: amount = 9/9999, the survivor lerped TOWARD the drained
        // drop (`Vector2.Lerp(position, worldItem.position, amount)`, `:172-174`).
        let amount = 9.0f32 / 9999.0;
        let want_x = 100.0 + (110.0 - 100.0) * amount;
        assert!((drops[0].pos.x - want_x).abs() < 1e-4);
        assert_eq!(drops[2].count, 5, "the far drop untouched");
        // A small survivor drains the source completely.
        let mut drops = vec![
            ItemDrop::new(9, 5, 0, 100.0, 100.0, 0.0, 0.0, 0.0),
            ItemDrop::new(9, 3, 0, 110.0, 100.0, 0.0, 0.0, 0.0),
        ];
        let drained = ItemDrop::combine_nearby(&mut drops, 0, false, &[]);
        assert_eq!(drained, vec![1]);
        assert_eq!(drops[0].count, 8);
        // The Manhattan window: |dx| + |dy| <= 30 (`:167`).
        let mut drops = vec![
            ItemDrop::new(9, 5, 0, 100.0, 100.0, 0.0, 0.0, 0.0),
            ItemDrop::new(9, 3, 0, 120.0, 111.0, 0.0, 0.0, 0.0), // 20+11=31
        ];
        let drained = ItemDrop::combine_nearby(&mut drops, 0, false, &[]);
        assert!(drained.is_empty());
        assert_eq!(drops[0].count, 5, "31 > 30 — no merge");
        // A different prefix never stacks (`Item.CanStack`).
        let mut drops = vec![
            ItemDrop::new(9, 5, 0, 100.0, 100.0, 0.0, 0.0, 0.0),
            ItemDrop::new(9, 3, 81, 105.0, 100.0, 0.0, 0.0, 0.0),
        ];
        assert!(ItemDrop::combine_nearby(&mut drops, 0, false, &[]).is_empty());
        assert_eq!(drops[0].count, 5);
        // The shimmering drop waits (`:159`'s shimmerTime gate).
        let mut drops = vec![
            ItemDrop::new(9, 5, 0, 100.0, 100.0, 0.0, 0.0, 0.0),
            ItemDrop::new(9, 3, 0, 105.0, 100.0, 0.0, 0.0, 0.0),
        ];
        drops[0].shimmer_time = 0.5;
        assert!(ItemDrop::combine_nearby(&mut drops, 0, false, &[]).is_empty());
        // W4-g15 lane 5 — the reservation gate (`:159`): a drop reserved
        // for another peer never combines, even inside the window.
        drops[0].shimmer_time = 0.0;
        assert!(ItemDrop::combine_nearby(&mut drops, 0, true, &[]).is_empty());
        assert_eq!(drops[0].count, 5, "the reserved drop kept its stack");
        // `:167` — the per-target reservation equality: a target reserved for
        // another player never merges; same reservation does.
        let mut drops = vec![
            ItemDrop::new(9, 5, 0, 100.0, 100.0, 0.0, 0.0, 0.0),
            ItemDrop::new(9, 3, 0, 105.0, 100.0, 0.0, 0.0, 0.0),
        ];
        assert!(ItemDrop::combine_nearby(&mut drops, 0, false, &[255, 0]).is_empty());
        assert_eq!(drops[0].count, 5);
        assert_eq!(ItemDrop::combine_nearby(&mut drops, 0, false, &[255, 255]), vec![1]);
        assert_eq!(drops[0].count, 8);
    }

    /// W4-g15 lane 5 — `MoveInWorld`'s ItemNoGravity arm (`WorldItem.cs:783-797`):
    /// a soul/essence/nebula/fragment (the 16-kind set, `ItemID.cs:1106`)
    /// damps BOTH axes ×0.95 with the 0.1 rest snap, no gravity, no fall cap.
    /// A normal drop keeps the 0.1 gravity + 7 cap. The shimmered case routes
    /// to the float branch (never here).
    #[test]
    fn w4_g15_the_no_gravity_kinds_damp_both_axes_without_falling() {
        let mut w = World::new("float".into(), 32, 32);
        w.compute_column_surface();
        w.compute_chunks();
        // A Soul of Light (520) with a diagonal velocity: both axes ×0.95,
        // no gravity added.
        let mut d = ItemDrop::new(520, 1, 0, 100.0, 100.0, 2.0, 3.0, 0.0);
        d.update(&w, 1.0 / 60.0);
        assert!((d.vel.x - 2.0 * 0.95).abs() < 1e-6, "X damped, got {}", d.vel.x);
        assert!((d.vel.y - 3.0 * 0.95).abs() < 1e-6, "Y damped (no gravity), got {}", d.vel.y);
        // The rest snap: a small velocity snaps to 0 on both axes.
        let mut d = ItemDrop::new(521, 1, 0, 100.0, 100.0, 0.05, -0.05, 0.0);
        d.update(&w, 1.0 / 60.0);
        assert_eq!(d.vel, Vec2::ZERO, "the 0.1 rest snap on both axes");
        // A normal drop (dirt 2) keeps gravity: Y += 0.1 then the cap.
        let mut d = ItemDrop::new(2, 1, 0, 100.0, 100.0, 2.0, 3.0, 0.0);
        d.update(&w, 1.0 / 60.0);
        assert!((d.vel.x - 2.0 * 0.95).abs() < 1e-6);
        assert!((d.vel.y - (3.0 + 0.1)).abs() < 1e-6, "gravity added, got {}", d.vel.y);
        // The fall cap: a fast-falling normal drop caps at 7.
        let mut d = ItemDrop::new(2, 1, 0, 100.0, 100.0, 0.0, 20.0, 0.0);
        d.update(&w, 1.0 / 60.0);
        assert_eq!(d.vel.y, 7.0, "the fall cap");
        // A no-gravity kind does NOT cap (it damps): 20 × 0.95 = 19.
        let mut d = ItemDrop::new(4143, 1, 0, 100.0, 100.0, 0.0, 20.0, 0.0);
        d.update(&w, 1.0 / 60.0);
        assert!((d.vel.y - 19.0).abs() < 1e-6, "no cap on the float kinds");
    }

    /// `WorldItem.Update`'s grabbed arm (`:434-444` → `ApplyMovement`
    /// `:1086-1096`): the tick after a pull applies the velocity RAW (no
    /// gravity, no friction, no collision) and clears the flag; the grab
    /// delay decrements every tick (`:450-453`).
    #[test]
    fn the_grabbed_tick_applies_the_velocity_raw() {
        let mut w = World::new("grab".into(), 32, 32);
        for x in 0..32 {
            for y in 20..32 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w.compute_chunks();
        let mut d = ItemDrop::new(2, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        d.being_grabbed = true;
        d.vel = Vec2::new(3.0, -2.0);
        d.grab_delay_time = 100;
        d.update(&w, 1.0 / 60.0);
        assert_eq!(d.pos, Vec2::new(103.0, 98.0), "the raw velocity");
        assert_eq!(d.vel, Vec2::new(3.0, -2.0), "no gravity/friction on the grabbed tick");
        assert!(!d.being_grabbed, "the flag cleared");
        assert_eq!(d.grab_delay_time, 99, "the delay ticks down");
        // The next tick is normal physics again (gravity 0.1).
        d.update(&w, 1.0 / 60.0);
        assert!((d.vel.y - (-2.0 + 0.1)).abs() < 1e-6);
        assert_eq!(d.grab_delay_time, 98);
    }

    /// `Rectangle.Intersects` (XNA): the touching edges do NOT intersect;
    /// the grab rectangle expands by the range on every side
    /// (`Player.cs:35258`).
    #[test]
    fn the_grab_rectangle_is_the_expanded_hitbox() {
        // The player at (100, 100) 20x42, range 42: the rect spans
        // x 58..162, y 58..184. A 16x16 drop at x 42 (42+16 = 58) TOUCHES
        // the left edge — no intersect; at 43 (43+16 = 59) it overlaps.
        assert!(!grab_rect_intersects(100.0, 100.0, 20.0, 42.0, 42.0, Vec2::new(42.0, 100.0)));
        assert!(grab_rect_intersects(100.0, 100.0, 20.0, 42.0, 42.0, Vec2::new(43.0, 100.0)));
        // The direct hitbox: strict overlap.
        assert!(rects_intersect(100.0, 100.0, 20.0, 42.0, 110.0, 120.0, 14.0, 14.0));
        assert!(!rects_intersect(100.0, 100.0, 20.0, 42.0, 120.0, 120.0, 14.0, 14.0));
    }

    // --- S1-P-i50: DoCoins + the Gold Ring grab range ---------------------

    fn coin_slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        }
    }

    /// `Player.DoCoins` (`Player.cs:39635-39651`): 100 copper → 1 silver,
    /// the source slot converts in place when no merge target exists.
    #[test]
    fn s1_p_i50_do_coins_converts_100_copper_to_one_silver() {
        let mut inv: [ItemSlot; INV] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut equip = crate::inv::EquipSlots::empty();
        equip.coins[0] = coin_slot(71, 100);
        equip.coins[0].prefix = 5; // a prefixed source: ResetStats must clear it
        let mut slots = carry_slots_mut(&mut inv, &mut equip.coins, Some(&mut equip.ammo));
        do_coins(&mut slots, INV); // C# index 50
        assert_eq!(equip.coins[0].kind, 72, "SetDefaults(type + 1)");
        assert_eq!(equip.coins[0].count, 1, "the stack resets to 1");
        assert_eq!(equip.coins[0].prefix, 0, "ResetStats clears the prefix");
    }

    /// The merge arm (`:39642-39650`): the converted coin joins the first
    /// other same-type slot below 54 with room, the source airs out.
    #[test]
    fn s1_p_i50_do_coins_merges_into_the_first_roomy_slot_and_airs_the_source() {
        let mut inv: [ItemSlot; INV] = std::array::from_fn(|_| EMPTY_SLOT);
        inv[7] = coin_slot(72, 40); // a grid silver partial — the merge target
        let mut equip = crate::inv::EquipSlots::empty();
        equip.coins[0] = coin_slot(71, 100);
        let mut slots = carry_slots_mut(&mut inv, &mut equip.coins, Some(&mut equip.ammo));
        do_coins(&mut slots, INV);
        assert_eq!(inv[7].count, 41, "stack++ on the target");
        assert_eq!(equip.coins[0], EMPTY_SLOT, "TurnToAir on the source");
    }

    /// The chain (`:39648`'s recursive `DoCoins(j)`): 100 copper → silver
    /// merges into a 99-silver → 100 silver → 1 gold.
    #[test]
    fn s1_p_i50_do_coins_chains_through_the_recursive_merge() {
        let mut inv: [ItemSlot; INV] = std::array::from_fn(|_| EMPTY_SLOT);
        inv[3] = coin_slot(72, 99);
        let mut equip = crate::inv::EquipSlots::empty();
        equip.coins[0] = coin_slot(71, 100);
        let mut slots = carry_slots_mut(&mut inv, &mut equip.coins, Some(&mut equip.ammo));
        do_coins(&mut slots, INV);
        assert_eq!(inv[3].kind, 73, "the 100th silver converts to gold");
        assert_eq!(inv[3].count, 1);
        assert_eq!(equip.coins[0], EMPTY_SLOT);
    }

    /// The guard (`:39637`): only exactly 100 of 71/72/73 converts —
    /// platinum (74) never does, 99/101 never do, non-coins never do.
    #[test]
    fn s1_p_i50_do_coins_guard_is_exact_100_of_71_72_73() {
        for (kind, count) in [(71u16, 99u32), (71, 101), (74, 100), (72, 100), (73, 100), (3, 100)] {
            let mut inv: [ItemSlot; INV] = std::array::from_fn(|_| EMPTY_SLOT);
            let mut equip = crate::inv::EquipSlots::empty();
            equip.coins[0] = coin_slot(kind, count);
            let before = equip.coins[0];
            let mut slots = carry_slots_mut(&mut inv, &mut equip.coins, Some(&mut equip.ammo));
            do_coins(&mut slots, INV);
            if matches!(kind, 72 | 73) && count == 100 {
                assert_eq!(equip.coins[0].kind, kind + 1, "{kind} x100 converts");
            } else {
                assert_eq!(equip.coins[0], before, "{kind} x{count} stays");
            }
        }
    }

    /// The merge scan never reaches the ammo slots 54-57 (`j < 54`,
    /// `Player.cs:39642`): a silver in ammo row 0 is NOT a merge target.
    #[test]
    fn s1_p_i50_do_coins_merge_scan_stops_below_54() {
        let mut inv: [ItemSlot; INV] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut equip = crate::inv::EquipSlots::empty();
        equip.ammo[0] = coin_slot(72, 40); // C# index 54 — out of the scan
        equip.coins[0] = coin_slot(71, 100);
        let mut slots = carry_slots_mut(&mut inv, &mut equip.coins, Some(&mut equip.ammo));
        do_coins(&mut slots, INV);
        assert_eq!(equip.ammo[0].count, 40, "the ammo silver untouched");
        assert_eq!(equip.coins[0].kind, 72, "the conversion stays in place");
        assert_eq!(equip.coins[0].count, 1);
    }

    /// c5778 — `Player.DoCoins`'s `SetDefaults(type + 1)` and `TurnToAir`
    /// both run `ResetStats`, which writes `favorited = false`
    /// (`Item.cs:41237`): `do_coins_fav` drops the converted/emptied slot
    /// from the positional favourite set (both the in-place conversion and
    /// the merged-and-aired source).
    #[test]
    fn c5778_do_coins_fav_clears_the_converted_and_aired_favorites() {
        // In-place conversion: coin row 0 (C# index 50) is favourited.
        let mut inv: [ItemSlot; INV] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut equip = crate::inv::EquipSlots::empty();
        equip.coins[0] = coin_slot(71, 100);
        let mut favs = vec![INV];
        let mut slots = carry_slots_mut(&mut inv, &mut equip.coins, Some(&mut equip.ammo));
        do_coins_fav(&mut slots, INV, Some(&mut favs));
        assert_eq!(equip.coins[0].kind, 72);
        assert!(favs.is_empty(), "SetDefaults cleared favorited on the source");
        // Merge: the source airs (`TurnToAir`) and loses its favourite; the
        // merge target's favourite is untouched (`stack++` only).
        let mut inv: [ItemSlot; INV] = std::array::from_fn(|_| EMPTY_SLOT);
        inv[7] = coin_slot(72, 40);
        let mut equip = crate::inv::EquipSlots::empty();
        equip.coins[0] = coin_slot(71, 100);
        let mut favs = vec![7, INV];
        let mut slots = carry_slots_mut(&mut inv, &mut equip.coins, Some(&mut equip.ammo));
        do_coins_fav(&mut slots, INV, Some(&mut favs));
        assert_eq!(inv[7].count, 41);
        assert_eq!(favs, vec![7], "the aired source lost its favourite, the target keeps it");
    }

    /// `Player.GetItemGrabRange` (`Player.cs:35467-35503`): base 42, the
    /// Gold Ring adds `Item.coinGrabRange = 350` (`Item.cs:40`) for
    /// coins ONLY.
    #[test]
    fn s1_p_i50_the_gold_ring_extends_the_coin_grab_range_only() {
        let plain = GrabFlags::default();
        let gold = GrabFlags { gold_ring: true, ..plain };
        assert_eq!(get_item_grab_range(71, plain), 42);
        assert_eq!(get_item_grab_range(71, gold), 392, "42 + 350");
        assert_eq!(get_item_grab_range(74, gold), 392, "platinum is a coin too");
        assert_eq!(get_item_grab_range(3, gold), 42, "stone gets no extension");
        assert_eq!(get_item_grab_range(75, gold), 42, "fallen star is not a coin");
    }

    /// The Gold Ring's pull (`GrabItems`, `Player.cs:35293-35296` →
    /// `PullItem_Pickup(12f, 5)`, `:35363-35374`): a coin 200 px out — far
    /// beyond the base 42 — is pulled with the 4:1 blend
    /// `(v*4 + pull)/5`, `pull = d * (12/dist)`; the grabbed tick applies
    /// the velocity raw (`WorldItem.cs:434-444`). The end-to-end wiring
    /// witness lives in `world_sim/items.rs`
    /// (`s1_p_i50_the_gold_ring_collects_a_far_coin_in_the_world`).
    #[test]
    fn s1_p_i50_the_gold_ring_pulls_a_far_coin_with_the_pickup_blend() {
        let w = ground();
        let pc = Vec2::new(10.0 * TILE_PX, 10.0 * TILE_PX);
        // Centre 200 px to the right of the player, same height.
        let mut it = ItemDrop::new(71, 1, 0, pc.x + 200.0 - SIZE * 0.5, pc.y - SIZE * 0.5, 0.0, 0.0, 0.0);
        // The grab pass arms `being_grabbed` and writes the pull velocity.
        it.being_grabbed = true;
        pull_item_pickup(it.center(), &mut it.vel, pc, 12.0, 5);
        // pull = d * (12/200); v was 0 → v = pull/5 = d * 12/200/5.
        let expect_vx = -200.0f32 * (12.0 / 200.0) / 5.0;
        assert!((it.vel.x - expect_vx).abs() < 1e-4, "vx {}", it.vel.x);
        assert!(it.vel.y.abs() < 1e-6, "no vertical pull");
        // The grabbed tick applies it raw — no gravity, no friction.
        let before = it.pos;
        it.update(&w, 1.0 / 60.0);
        assert!((it.pos.x - (before.x + expect_vx)).abs() < 1e-4);
        assert_eq!(it.pos.y, before.y, "no gravity on the grabbed tick");
        assert!(!it.being_grabbed, "the flag cleared");
    }

    // ---- S1-P-i52 — the heart/star grab families (gate V4: re-derived on
    // the merged S1-P-i47 GrabItems shape — the range rows ride GrabFlags,
    // the pulls ride pull_item_pickup; the end-to-end arms live in
    // world_sim/items.rs's pickup_tests) ----

    /// `Player.GetItemGrabRange` (`Player.cs:35467-35503`): the 42 base
    /// (`Player.cs:2524`), +250 `Item.lifeGrabRange` (`Item.cs:44`) for the heart
    /// trio under `lifeMagnet` (`:35482-35485`), +300 `Item.manaGrabRange`
    /// (`Item.cs:42`) for the star trio under `manaMagnet` (`:35474-35477`).
    /// The candy variants ride the SAME rows — the C# tests the type lists,
    /// not the base ids.
    #[test]
    fn s1_p_i52_the_grab_range_rows_add_the_magnet_bonuses() {
        let plain = GrabFlags::default();
        for k in HEART_KINDS {
            assert_eq!(get_item_grab_range(k, plain), 42, "heart {k} plain");
        }
        for k in STAR_KINDS {
            assert_eq!(get_item_grab_range(k, plain), 42, "star {k} plain");
        }
        let life = GrabFlags { life_magnet: true, ..plain };
        for k in HEART_KINDS {
            assert_eq!(get_item_grab_range(k, life), 292, "heart {k} + lifeMagnet");
        }
        for k in STAR_KINDS {
            assert_eq!(get_item_grab_range(k, life), 42, "lifeMagnet ignores stars");
        }
        let mana = GrabFlags { mana_magnet: true, ..plain };
        for k in STAR_KINDS {
            assert_eq!(get_item_grab_range(k, mana), 342, "star {k} + manaMagnet");
        }
        for k in HEART_KINDS {
            assert_eq!(get_item_grab_range(k, mana), 42, "manaMagnet ignores hearts");
        }
        // A generic kind never earns either bonus (`:35474`/`:35482`'s
        // type gates).
        let both = GrabFlags { life_magnet: true, mana_magnet: true, ..plain };
        assert_eq!(get_item_grab_range(12, both), 42);
    }

    /// `Player.PullItem_Pickup` (`Player.cs:35363-35374`): a resting drop
    /// 100 px to the RIGHT of the player, heart + lifeMagnet (speed 15,
    /// acc 5): the pull vector is (-15, 0), the blend `(0*4 + (-15))/5` =
    /// -3 — the first magnet tick moves the heart 3 px. The star +
    /// manaMagnet arm (12/5) blends to -2.4. The grabbed tick
    /// (`WorldItem.cs:434-444`) applies the velocity raw.
    #[test]
    fn s1_p_i52_the_magnet_pull_blends_at_the_csharp_speed_and_acc() {
        let w = ground();
        let pc = Vec2::new(200.0, 200.0);
        // centre at (300, 200) — pos = centre - 8 (the 16x16 box).
        // centre at (300, 200) — pos = centre - 8 (the 16x16 box; the
        // research/145 SHIMMER SEAL repin, `WorldItem.cs:138`).
        let mut heart = ItemDrop::new(58, 1, 0, 292.0, 192.0, 0.0, 0.0, 0.0);
        heart.being_grabbed = true;
        pull_item_pickup(heart.center(), &mut heart.vel, pc, 15.0, 5);
        // f32: 15/100 is inexact, so the blend lands within an ulp of -3
        // (the C# runs the same f32 arithmetic).
        assert!((heart.vel.x - -3.0).abs() < 1e-4, "15/5 blend from rest: {}", heart.vel.x);
        assert_eq!(heart.vel.y, 0.0);
        heart.update(&w, 1.0 / 60.0);
        assert!((heart.pos.x - 289.0).abs() < 1e-3, "the blend moves the drop: {}", heart.pos.x);
        assert_eq!(heart.pos.y, 192.0);
        // The second tick blends again: (−3*4 + −15)/5 = −5.4.
        heart.being_grabbed = true;
        pull_item_pickup(heart.center(), &mut heart.vel, pc, 15.0, 5);
        assert!((heart.vel.x - -5.4).abs() < 1e-4, "vel {}", heart.vel.x);
        let mut star = ItemDrop::new(184, 1, 0, 292.0, 192.0, 0.0, 0.0, 0.0);
        star.being_grabbed = true;
        pull_item_pickup(star.center(), &mut star.vel, pc, 12.0, 5);
        assert!((star.vel.x - -2.4).abs() < 1e-4, "12/5 blend: {}", star.vel.x);
    }

    // ---- W4-e19 — the shimmer liquid-interaction physics census ----------
    // ---- W4-e19 KEEP family (379-ARBITER-v2: keeper-agnostic hunks) --------

    /// A 32x32 world with a stone floor at y = 20 and a shimmer pool filling
    /// rows 18-19 (the drop rests in the liquid).
    fn shimmer_pool() -> World {
        let mut w = ground();
        for x in 0..32 {
            for y in 18..=19 {
                let j = w.index(x, y);
                w.tiles[j] = Tile::default();
                w.tiles[j].set_liquid_kind(tr_core::tile::LiquidKind::Shimmer);
                w.tiles[j].liquid = 255;
            }
        }
        w
    }
    /// G1 — `WorldItem.CanShimmerAtPosition` (`WorldItem.cs:767-781`) gates the
    /// ramp on `Item.CanShimmer` (`Item.cs:41639-41656`): the tile probe alone
    /// must not ramp a non-shimmerable drop (dirt — no transform, no decraft
    /// recipe, not a coin, no makeNPC), while shimmerable kinds still ramp.
    #[test]
    fn g1_the_shimmer_ramp_requires_can_shimmer() {
        let w = shimmer_pool();
        // Top-left at row 19 -> the probe tile above (row 18) is shimmer, so
        // the old tile-only gate ramped every kind at this spot.
        let (px, py) = (10.0 * TILE_PX, 19.0 * TILE_PX);
        let ctx = crate::shimmer::ShimmerContext::default();
        // Dirt Block (2) is the audit's repro: `ItemID.Sets.ShimmerTransformToItem[2]`
        // is unset, there is no recipe creating it, and `CommonCoin[2]` is
        // false -> `CanShimmer` false.
        let mut dirt = ItemDrop::new(2, 1, 0, px, py, 0.0, 0.0, 0.0);
        dirt.shimmer_wet = true;
        assert!(dirt.over_shimmer(&w), "fixture: tile probe is true for dirt");
        assert!(
            !crate::shimmer::can_shimmer(&ctx, 2, 1, registry::make_npc(2)),
            "Dirt Block must not be Item.CanShimmer"
        );
        dirt.update(&w, 1.0 / 60.0);
        assert_eq!(dirt.shimmer_time, 0.0, "non-shimmerable dirt must not ramp");
        // Shimmerable kinds still ramp. Note the C# map transforms Stone Block
        // 3 -> Dirt 2 and Wood 9 -> Dirt 2 (`ItemID.Sets.ShimmerTransformToItem`,
        // `ItemID.cs:353`), and coin 71 is `CommonCoin` — all three are
        // `CanShimmer` true.
        for kind in [3u16, 9, 71] {
            assert!(
                crate::shimmer::can_shimmer(&ctx, kind, 1, registry::make_npc(kind)),
                "kind {kind} must be Item.CanShimmer"
            );
            let mut d = ItemDrop::new(kind, 1, 0, px, py, 0.0, 0.0, 0.0);
            d.shimmer_wet = true;
            d.update(&w, 1.0 / 60.0);
            assert!(
                (d.shimmer_time - 0.01).abs() < 1e-6,
                "shimmerable kind {kind} ramps one tick: {}",
                d.shimmer_time
            );
        }
    }

    /// Audit 3 F501 c0671 (`12/a12-090`) + c5795-c5797: `WorldItem.UpdateShimmer`
    /// (`WorldItem.cs:540-544`) caps `shimmerTime = 0.9f` on the `> 0.9f`
    /// crossing BEFORE calling `GetShimmered()`, and `GetShimmered` runs inline
    /// BEFORE this tick's `MoveInWorld` (`:422`): the Transform arm's in-place
    /// state (`:1720-1726`) and the tail (`:1867-1877`: `shimmerTime = 1`, wet
    /// flags, `velocity *= 0.1`) land on the trigger tick. The dry decay
    /// subtracts 0.01 from the cap.
    #[test]
    fn c0671_shimmer_trigger_caps_at_09_before_the_transform_fires() {
        let w = shimmer_pool();
        let (px, py) = (10.0 * TILE_PX, 19.0 * TILE_PX);
        // Stone Block 3: CanShimmer true (`ShimmerTransformToItem[3] = 2`,
        // `ItemID.cs:86`). The trigger tick transforms 3 -> 2 inline.
        let mut d = ItemDrop::new(3, 1, 0, px, py, 0.0, 0.0, 0.0);
        d.shimmer_wet = true;
        d.shimmer_time = 0.9;
        d.vel = Vec2::new(8.0, 0.0);
        d.update(&w, 1.0 / 60.0);
        assert_eq!(d.kind, 2, "GetShimmered ran inline this tick (3 -> 2)");
        assert_eq!(d.prefix, 0, "SetDefaults resets the prefix");
        assert!(d.shimmered, "the transformed drop is shimmered");
        assert_eq!(d.shimmer_time, 1.0, "tail: stack > 0 -> shimmerTime = 1");
        assert!(d.shimmer_wet && d.wet, "tail sets both wet flags");
        assert!(d.shimmer_pending, "the post-loop side-effect pass is armed");
        // This tick's MoveInWorld saw the transform: the x0.1 velocity cut
        // (`:1877`) then the x0.95 friction → vel.x = 8 * 0.1 * 0.95 = 0.76.
        // The gravity 0.065 (the shimmerWet ladder read pre-tick, `:389-393`)
        // is consumed by the floor at row 20 below the (non-solid) shimmer
        // pool rows 18-19: TileCollision blocks the descent and zeroes vel.y
        // (`WorldItem.cs:1058-1077`), the drop landing flush on the floor.
        assert!((d.vel.x - 0.76).abs() < 1e-4, "tick-N x cut: {}", d.vel.x);
        assert_eq!(d.vel.y, 0.0, "tick-N landing: the floor at row 20 blocks the 0.065 fall");
        // Next tick: the shimmered drop does not re-ramp; pending clears and
        // the 1.0 ramp dries back by 0.01 (`:547-554`).
        d.shimmer_wet = false;
        d.update(&w, 1.0 / 60.0);
        assert!(!d.shimmer_pending, "pending clears after the trigger tick");
        assert!(
            (d.shimmer_time - 0.99).abs() < 1e-6,
            "the dry decay starts from 1.0: {}",
            d.shimmer_time
        );
        // Dry non-shimmered drop: the decay subtracts 0.01 from 0.9 and
        // disarms a stale pending flag.
        let dry = ground();
        let mut dry_drop = ItemDrop::new(3, 1, 0, px, py, 0.0, 0.0, 0.0);
        dry_drop.shimmer_time = 0.9;
        dry_drop.shimmer_pending = true; // a stale arm from the previous tick
        dry_drop.update(&dry, 1.0 / 60.0);
        assert!(!dry_drop.shimmer_pending, "the dry decay disarms the transform");
        assert!(
            (dry_drop.shimmer_time - 0.89).abs() < 1e-6,
            "the dry decay starts from 0.9: {}",
            dry_drop.shimmer_time
        );
    }
    #[test]
    fn w4_e19_the_shimmer_wet_gravity_is_0065_cap_4() {
        // `WorldItem.cs:389-394` — a shimmerWet drop falls at 0.065 / cap 4,
        // not the air 0.1 / 7 (`:373-374`). The flag is read from the PREVIOUS
        // tick.
        let w = shimmer_pool();
        let mut d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 0.0, 0.0, 0.0);
        d.shimmer_wet = true; // the previous tick's probe
        d.update(&w, 1.0 / 60.0);
        // gravity 0.065 applied (the drop is above the pool, dry this tick,
        // but the head read the carried shimmerWet).
        assert!((d.vel.y - 0.065).abs() < 1e-6, "shimmer gravity: {}", d.vel.y);
        // The cap: a fast fall clamps at 4, not 7.
        let mut fast = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 0.0, 6.0, 0.0);
        fast.shimmer_wet = true;
        fast.update(&w, 1.0 / 60.0);
        assert!((fast.vel.y - 4.0).abs() < 1e-6, "shimmer cap 4: {}", fast.vel.y);
    }
    #[test]
    fn w4_e19_the_shimmered_drop_rises_over_the_two_row_centre_scan() {
        // `WorldItem.cs:502-524` — a shimmered drop NOT shimmerWet rises when
        // either of the two centre rows is shimmer (`:506-519`). The probe is
        // at (int)(Center.X/16), (int)(Center.Y/16) and +1 — NOT the ramp's
        // above-top-left tile.
        // Centre in row 18 (the pool's top row): pos.y = 18*16 → centre
        // y = 18*16 + 8 → row 18. shimmerWet false (the box probe is forced
        // off by parking the drop so only the centre row hits).
        let w = shimmer_pool();
        let mut d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 18.0 * TILE_PX, 0.0, 0.0, 0.0);
        d.shimmered = true;
        d.shimmer_wet = false;
        d.vel = Vec2::new(0.0, 0.0);
        d.update(&w, 1.0 / 60.0);
        // The rise scan finds row 18 shimmer → vel.y -= 0.05 (`:516-519`).
        assert!(
            (d.vel.y - (-0.05)).abs() < 1e-6,
            "the shimmered drop rises one step: {}",
            d.vel.y
        );
        // The step is gated on `velocity.Y > -4f`: at -4 it does not apply,
        // just above it the last step lands at -4.04.
        let mut at_cap = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 18.0 * TILE_PX, 0.0, -4.0, 0.0);
        at_cap.shimmered = true;
        at_cap.shimmer_wet = false;
        at_cap.update(&w, 1.0 / 60.0);
        assert!(
            (at_cap.vel.y - (-4.0)).abs() < 1e-6,
            "no rise step at the -4 floor: {}",
            at_cap.vel.y
        );
        let mut above =
            ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 18.0 * TILE_PX, 0.0, -3.99, 0.0);
        above.shimmered = true;
        above.shimmer_wet = false;
        above.update(&w, 1.0 / 60.0);
        assert!(
            (above.vel.y - (-4.04)).abs() < 1e-5,
            "the rise step applies above the -4 floor: {}",
            above.vel.y
        );
    }
    #[test]
    fn w4_e19_the_shimmered_drop_damps_dry_with_09() {
        // `WorldItem.cs:521-524` — a shimmered drop with NO shimmer under the
        // centre scan damps vel.y *= 0.9 (not the rise).
        let w = ground(); // dry world, no shimmer
        let mut d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 0.0, 2.0, 0.0);
        d.shimmered = true; // the damp arm's gate (`:521-524`)
        d.update(&w, 1.0 / 60.0);
        // vel.y 2.0 * 0.9 = 1.8, then gravity 0 (shimmered) → 1.8.
        assert!((d.vel.y - 1.8).abs() < 1e-5, "the dry damp: {}", d.vel.y);
    }
    #[test]
    fn w4_e19_the_wet_probe_uses_the_liquid_surface_offset() {
        // `Collision.cs:1613-1616` — the surface drops by (256-liquid)/32*2.
        // A half-full shimmer cell (liquid 128) has its surface 8 px down; a
        // drop whose centre-shrunk box sits in the top 8 px is NOT wet. The
        // old naive full-box overlap reported wet there.
        // `player::wet_collision` clamps its scan to `height - 40`
        // (`Collision.cs:1597-1598`); the 80-row fixture keeps row 19 in it.
        let mut w = World::new("items".into(), 32, 80);
        let j = w.index(10, 19);
        w.tiles[j] = Tile::default();
        w.tiles[j].set_liquid_kind(tr_core::tile::LiquidKind::Shimmer);
        w.tiles[j].liquid = 128; // half-full: surface at 19*16 + 8
        // The drop's box top at 19*16 (the cell top), 16 tall → the centre-
        // shrunk probe (8 tall, centred) spans 19*16+4 .. +12; the liquid
        // starts at +8, so it DOES overlap. Park it higher: top at 19*16-8 →
        // probe spans -4 .. +4 relative to the cell → above the +8 surface.
        let d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 19.0 * TILE_PX - 8.0, 0.0, 0.0, 0.0);
        assert!(!d.box_is_wet(&w), "above the half-full surface is dry");
        // A full cell (liquid 255, surface at +0.06) IS wet at the same spot.
        w.tiles[j].liquid = 255;
        assert!(d.box_is_wet(&w), "the full cell wets the box");
    }

    /// W4-e19 — the shimmered-item repulsion scan (`WorldItem.cs:800-860`).
    /// Two shimmered drops 8 px apart (within the 16 span): the left one is
    /// pushed left, the right one right, by `0.1 * span/distance` capped at
    /// 10 — here distance 8, span 16/8 = 2 → each nudge 0.2.
    #[test]
    fn w4_e19_shimmered_drops_push_apart() {
        let mut a = ItemDrop::new(2, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        let mut b = ItemDrop::new(2, 1, 0, 108.0, 100.0, 0.0, 0.0, 0.0);
        a.shimmered = true;
        b.shimmered = true;
        let mut items = vec![a, b];
        let flag = ItemDrop::repel_shimmered(&mut items, 0);
        assert!(flag, "the neighbour was touched");
        // distance 8 → num2 = 16/8 = 2 (≤ 10); the left drop: vx -= 0.1*2.
        assert!((items[0].vel.x - -0.2).abs() < 1e-5, "self pushed left: {}", items[0].vel.x);
        // The neighbour (right): vx += 0.1*2 (`:832-835`, bound < 3).
        assert!((items[1].vel.x - 0.2).abs() < 1e-5, "neighbour pushed right: {}", items[1].vel.x);
        // Running from slot 1 mirrors the pushes (self right, neighbour left).
        let flag1 = ItemDrop::repel_shimmered(&mut items, 1);
        assert!(flag1);
        assert!((items[1].vel.x - 0.4).abs() < 1e-5);
        assert!((items[0].vel.x - -0.4).abs() < 1e-5);
    }
    /// The scan's gates: the self must be shimmered (`:801`), non-shimmered
    /// neighbours are skipped (`:806`) and a neighbour beyond the span on
    /// either axis is skipped (`:814-818`).
    #[test]
    fn w4_e19_the_repulsion_gates() {
        // Plain drops: no scan at all.
        let mut items = vec![
            ItemDrop::new(2, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0),
            ItemDrop::new(2, 1, 0, 101.0, 100.0, 0.0, 0.0, 0.0),
        ];
        assert!(!ItemDrop::repel_shimmered(&mut items, 0));
        assert_eq!(items[0].vel.x, 0.0);
        assert_eq!(items[1].vel.x, 0.0);
        // A shimmered self with a NON-shimmered neighbour: the neighbour
        // gate skips it (`:806-809`), the call returns false and nothing
        // is pushed.
        items[0].shimmered = true;
        assert!(!ItemDrop::repel_shimmered(&mut items, 0));
        assert_eq!(items[0].vel.x, 0.0, "the shimmered self is not pushed");
        assert_eq!(items[1].vel.x, 0.0, "the plain neighbour is not pushed");
        // Both shimmered but 20 px apart on Y (> the 16 span): the span
        // gate skips it (`:814-818`), the call returns false and nothing is
        // pushed.
        items[1].shimmered = true;
        items[1].pos.y = 120.0;
        assert!(!ItemDrop::repel_shimmered(&mut items, 0));
        assert_eq!(items[0].vel.x, 0.0, "out of Y span: the self is not pushed");
        assert_eq!(items[1].vel.x, 0.0, "out of Y span: the neighbour is not pushed");
    }
    /// The `span / distance` cap at 10 (`:822-825`): coincident centres give
    /// +inf → 10, and the equal-X tie-break (`:848-858`) pushes the lower slot
    /// left / the higher right, both bounded at `±3 * 10`.
    #[test]
    fn w4_e19_the_repulsion_caps_the_span_at_10_and_breaks_ties_by_slot() {
        let mut a = ItemDrop::new(2, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        let mut b = ItemDrop::new(2, 1, 0, 100.0, 100.0, 0.0, 0.0, 0.0);
        a.shimmered = true;
        b.shimmered = true;
        let mut items = vec![a, b];
        let flag = ItemDrop::repel_shimmered(&mut items, 0);
        assert!(flag);
        // distance 0 → num2 capped 10 → the tie-break nudge 0.1*10 = 1.0.
        assert!((items[0].vel.x - -1.0).abs() < 1e-5, "lower slot left: {}", items[0].vel.x);
        assert!((items[1].vel.x - 1.0).abs() < 1e-5, "higher slot right: {}", items[1].vel.x);
        // From the higher slot the tie-break refuses (`whoAmI < i` false).
        let flag1 = ItemDrop::repel_shimmered(&mut items, 1);
        assert!(flag1, "flag set even when the tie-break declines the push");
        assert!((items[0].vel.x - -1.0).abs() < 1e-5, "no second push");
        assert!((items[1].vel.x - 1.0).abs() < 1e-5);
    }
    /// The ×0.8 damp tail (`:871-874`): `move_in_world` applies friction THEN
    /// the repulsion damp. A repulsed drop with vx 1.0: ×0.95 → 0.95, ×0.8 →
    /// 0.76. The flag clears after the tick.
    #[test]
    fn w4_e19_the_repulsion_flag_damps_x_by_08_after_friction() {
        let w = ground();
        let mut d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 1.0, 0.0, 0.0);
        d.repulsion_brake = true;
        d.update(&w, 1.0 / 60.0);
        assert!((d.vel.x - 0.76).abs() < 1e-5, "0.95 then 0.8: {}", d.vel.x);
        assert!(!d.repulsion_brake, "the flag cleared");
        // Without the flag: plain friction only.
        let mut plain = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 1.0, 0.0, 0.0);
        plain.update(&w, 1.0 / 60.0);
        assert!((plain.vel.x - 0.95).abs() < 1e-5);
    }
    /// W4-e19 — the `ItemNoGravity` float (`WorldItem.cs:785-797`): a Soul of
    /// Light (520, `ItemID.cs:1106`) damps BOTH axes ×0.95 with the 0.1 snap
    /// and takes NO gravity add — it never falls.
    #[test]
    fn w4_e19_the_no_gravity_kinds_float() {
        let w = ground();
        assert!(item_no_gravity(520) && item_no_gravity(4143) && !item_no_gravity(2));
        let mut soul = ItemDrop::new(520, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 2.0, 2.0, 0.0);
        soul.update(&w, 1.0 / 60.0);
        // ×0.95 on both axes, no +0.1 gravity on Y.
        assert!((soul.vel.x - 1.9).abs() < 1e-5, "X damped: {}", soul.vel.x);
        assert!((soul.vel.y - 1.9).abs() < 1e-5, "Y damped, no gravity: {}", soul.vel.y);
        // The 0.1 rest snap on Y too: a slow float settles to zero.
        let mut slow = ItemDrop::new(521, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 0.105, 0.105, 0.0);
        slow.update(&w, 1.0 / 60.0);
        assert_eq!(slow.vel.x, 0.0, "0.105*0.95 < 0.1 snaps");
        assert_eq!(slow.vel.y, 0.0);
        // A plain kind still falls (the else arm).
        let mut dirt = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 0.0, 0.0, 0.0);
        dirt.update(&w, 1.0 / 60.0);
        assert!((dirt.vel.y - 0.1).abs() < 1e-6);
    }
    /// The float's `!shimmered` gate (`:785`): a shimmered no-gravity kind
    /// takes the ELSE arm — gravity (0 for shimmered) + the X-only friction.
    #[test]
    fn w4_e19_a_shimmered_no_gravity_kind_takes_the_gravity_arm() {
        let w = ground(); // dry: the shimmered drop damps Y ×0.9 (UpdateShimmer)
        let mut soul = ItemDrop::new(520, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 2.0, 2.0, 0.0);
        soul.shimmered = true;
        soul.update(&w, 1.0 / 60.0);
        // UpdateShimmer's dry damp: Y 2.0×0.9 = 1.8, gravity 0, no Y friction
        // (the else arm frictions X only).
        assert!((soul.vel.y - 1.8).abs() < 1e-5, "the else arm: {}", soul.vel.y);
        assert!((soul.vel.x - 1.9).abs() < 1e-5);
    }
    /// W4-e19 — the `wetVelocity` blend (`WorldItem.cs:388-405`/`:1062-1096`):
    /// a wet drop's collision pass runs at FULL velocity but `ApplyMovement`
    /// integrates the free axes at the liquid fraction — shimmer-wet 0.375
    /// (`:393`), the air default 0.5 (`:388`, the water arm's stand-in until
    /// the per-drop wet flag lands).
    #[test]
    fn w4_e19_the_wet_drop_integrates_at_the_liquid_fraction() {
        // A drop INSIDE the pool (rows 18-19), shimmerWet carried from the
        // previous tick: gravity 0.065, wet_step 0.375. `update` snapshots
        // `wetVelocity = velocity * wet_step` BEFORE the gravity/friction
        // arms (`:388-405`), so the wet arm integrates that pre-tick
        // snapshot, not the post-friction values.
        let w = shimmer_pool();
        let mut d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 18.0 * TILE_PX + 4.0, 2.0, 0.0, 0.0);
        d.shimmer_wet = true;
        let before = d.pos;
        d.update(&w, 1.0 / 60.0);
        // X: the pre-tick 2.0 × 0.375 snapshot = 0.75 (not 1.9 × 0.375).
        assert!(
            (d.pos.x - (before.x + 2.0 * 0.375)).abs() < 1e-4,
            "the shimmer fraction: {}",
            d.pos.x - before.x
        );
        // Y: the pre-tick 0.0 snapshot — the wet integration skips gravity.
        assert!(
            (d.pos.y - before.y).abs() < 1e-4,
            "the Y fraction: {}",
            d.pos.y - before.y
        );
        // The velocity itself carries the full ladder: X ×0.95, Y +0.065.
        assert!((d.vel.x - 1.9).abs() < 1e-5);
        assert!((d.vel.y - 0.065).abs() < 1e-6);
    }
    /// The dry arm: full-velocity integration (`:1078`, `:1094`); at flush rest the
    /// collision residual is 0, so the resting drop stays still (round 3
    /// retired the snap-and-zero stand-in — both arms run the C# residual).
    /// SPLIT per 379: the landing/rest half DROPS (the f47 `w4_f47k1_the_dry_
    /// flush_landing_carries_the_residual_then_rests` covers it); the full-
    /// velocity half is e19-unique and KEEPS.
    #[test]
    fn w4_e19_the_dry_drop_integrates_at_full_velocity() {
        let w = ground();
        let mut d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 2.0, 0.0, 0.0);
        let before = d.pos;
        d.update(&w, 1.0 / 60.0);
        assert!((d.pos.x - (before.x + 1.9)).abs() < 1e-5, "full X: {}", d.pos.x - before.x);
        assert!((d.pos.y - (before.y + 0.1)).abs() < 1e-5, "full Y: {}", d.pos.y - before.y);
        // A dry drop one px above the floor lands flush in ONE tick with the
        // residual as velocity (`Collision.cs:2401` → `ApplyMovement:1078`,
        // `:1094`), the same shape as the wet arm.
        let mut land = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 303.0, 0.0, 2.0, 0.0);
        land.update(&w, 1.0 / 60.0);
        assert!((land.pos.y - 304.0).abs() < 1e-4, "dry flush landing: {}", land.pos.y);
        assert!((land.vel.y - 1.0).abs() < 1e-4, "the dry residual: {}", land.vel.y);
        // The next tick: gravity 0.1, the collision re-blocks at residual 0 —
        // the drop lies flush, vel 0 (no bounce, no drift).
        land.update(&w, 1.0 / 60.0);
        assert!((land.pos.y - 304.0).abs() < 1e-4, "flush rest: {}", land.pos.y);
        assert_eq!(land.vel.y, 0.0, "the rest residual is zero");
    }
    /// The wet blocked-Y arm keeps the flush residual (`:1064-1071` →
    /// `wetVelocity.Y` full): a shimmer-wet drop landing on the pool floor
    /// steps flush in ONE tick and carries the residual velocity, not the
    /// dry arm's zero.
    #[test]
    fn w4_e19_the_wet_landing_keeps_the_flush_residual() {
        // Resting one px above the floor (floor top 20*16 = 320, box 16 →
        // flush pos.y = 304): pos.y 303, falling at 2 (air ladder: +0.1
        // gravity, air cap 7 → 2.1). A full water cell in row 19 makes the
        // centre-inset probe latch `wet`, so the blocked-Y residual takes the
        // `:1064-1071` copy.
        let mut w = ground();
        let j = w.index(10, 19);
        w.tiles[j].liquid = 255;
        let mut d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 303.0, 0.0, 2.0, 0.0);
        d.update(&w, 1.0 / 60.0);
        assert!(d.wet, "the water cell latched the wet flag");
        // The blocked Y: residual 304 - 303 = 1.0, copied FULL into
        // wetVelocity.Y → the drop lands flush this tick.
        assert!((d.pos.y - 304.0).abs() < 1e-4, "flush landing: {}", d.pos.y);
        assert!((d.vel.y - 1.0).abs() < 1e-4, "the residual velocity: {}", d.vel.y);
    }

    /// W4-e19 - the honey/water gravity arms (`WorldItem.cs:389-405`): the
    /// ELSE-IF chain reads the PREVIOUS tick's per-drop flags. Honey 0.05 /
    /// cap 3 / wet_step 0.25; water 0.08 / cap 5 / the 0.5 air wet_step.
    #[test]
    fn w4_e19_the_honey_and_water_gravity_arms() {
        let w = ground(); // dry world — the flags are the carried ones
        // Honey-wet: gravity 0.05, cap 3.
        let mut h = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 0.0, 0.0, 0.0);
        h.honey_wet = true;
        h.update(&w, 1.0 / 60.0);
        assert!((h.vel.y - 0.05).abs() < 1e-6, "honey gravity: {}", h.vel.y);
        let mut hfast = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 0.0, 6.0, 0.0);
        hfast.honey_wet = true;
        hfast.update(&w, 1.0 / 60.0);
        assert!((hfast.vel.y - 3.0).abs() < 1e-6, "honey cap 3: {}", hfast.vel.y);
        // Water-wet: gravity 0.08, cap 5.
        let mut aq = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 0.0, 0.0, 0.0);
        aq.wet = true;
        aq.update(&w, 1.0 / 60.0);
        assert!((aq.vel.y - 0.08).abs() < 1e-6, "water gravity: {}", aq.vel.y);
        let mut afast = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 0.0, 6.0, 0.0);
        afast.wet = true;
        afast.update(&w, 1.0 / 60.0);
        assert!((afast.vel.y - 5.0).abs() < 1e-6, "water cap 5: {}", afast.vel.y);
        // The chain order: shimmerWet beats honeyWet beats wet (`:388-405`).
        let mut both = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 0.0, 0.0, 0.0);
        both.shimmer_wet = true;
        both.honey_wet = true;
        both.wet = true;
        both.update(&w, 1.0 / 60.0);
        assert!((both.vel.y - 0.065).abs() < 1e-6, "shimmer wins: {}", both.vel.y);
    }

    /// The per-drop wet flags latch from the faithful probes (`:877-890`)
    /// and clear via the `!wet` tail (`:1048-1053`): a drop in a honey pool
    /// carries honeyWet + wet; parked dry, both clear.
    #[test]
    fn w4_e19_the_wet_flags_latch_and_clear() {
        let mut w = ground();
        let j = w.index(10, 18);
        w.tiles[j] = Tile::default();
        w.tiles[j].set_liquid_kind(tr_core::tile::LiquidKind::Honey);
        w.tiles[j].liquid = 255;
        // Inside the honey pool: the probe sets honeyWet + wet.
        let mut d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 18.0 * TILE_PX + 4.0, 0.0, 0.0, 0.0);
        d.update(&w, 1.0 / 60.0);
        assert!(d.wet && d.honey_wet, "the honey probe latched");
        assert!(!d.shimmer_wet && !d.lava_wet);
        // The NEXT tick's head reads the carried honey flag (0.05).
        let mut d2 = d.clone();
        d2.vel = Vec2::ZERO;
        d2.update(&w, 1.0 / 60.0);
        assert!((d2.vel.y - 0.05).abs() < 1e-6, "the carried honey gravity: {}", d2.vel.y);
        // Parked dry (high above the pool): the exit clears wet, the !wet
        // tail clears honeyWet.
        let mut dry = d.clone();
        dry.pos.y = 5.0 * TILE_PX;
        dry.update(&w, 1.0 / 60.0);
        assert!(!dry.wet && !dry.honey_wet, "the dry tail cleared the flags");
    }
    /// The grabbed arm clears ALL the wet flags (`WorldItem.cs:434-444`).
    #[test]
    fn w4_e19_the_grabbed_arm_clears_every_wet_flag() {
        let w = ground();
        let mut d = ItemDrop::new(2, 1, 0, 10.0 * TILE_PX, 10.0 * TILE_PX, 1.0, 0.0, 0.0);
        d.wet = true;
        d.honey_wet = true;
        d.lava_wet = true;
        d.being_grabbed = true;
        d.update(&w, 1.0 / 60.0);
        assert!(!d.wet && !d.honey_wet && !d.lava_wet && !d.shimmer_wet);
        assert!(!d.being_grabbed);
        // The full-velocity ApplyMovement (`:1078`, `:1094`): pos += vel, no fraction.
        assert!((d.pos.x - (10.0 * TILE_PX + 1.0)).abs() < 1e-5);
    }
    /// The SHIMMER-seal entry-gate witness: `:898` reads the LOCAL `flag2`
    /// (this tick's `LavaCollision`), NOT the sticky `base.lavaWet`. A drop
    /// whose sticky lava flag is FALSE (hand-set state — the C# never has
    /// this divergence at a reachable entry edge, the seal's verdict) still
    /// bursts the LAVA family when the local probe hits lava this tick: the
    /// queued splash reads `lava_now`, and the sticky flag is set by the
    /// `:877-881` arm the same tick.
    #[test]
    fn w4_e19_the_entry_splash_gate_reads_the_local_lava_probe() {
        // A 40x80 world (the slime-engine probe clamps its scan to
        // `height - 40` = 40 for worlds over 40 rows, `Collision.cs:1597-1598`),
        // the lava pool at row 12 — the f47 entry-latch fixture shape.
        let mut w = World::new("entrylava".into(), 40, 80);
        for x in 0..40 {
            let j = w.index(x, 12);
            w.tiles[j].liquid = 255;
            w.tiles[j].set_liquid_kind(tr_core::tile::LiquidKind::Lava);
        }
        w.compute_column_surface();
        w.compute_chunks();
        // Park at y 184: the inset probe (y+4..+12 = 188..196) overlaps the
        // row-12 surface (192.06); the full-box LavaCollision hits too.
        let mut d = ItemDrop::new(2, 1, 0, 30.0 * TILE_PX, 184.0, 0.0, 0.0, 0.0);
        assert!(!d.lava_wet, "the sticky flag starts false");
        d.update(&w, 1.0 / 60.0);
        assert!(d.wet && d.lava_wet, "the :877-881 arm set the sticky flag");
        let s = d.splash_due.take().expect("the entry splash armed");
        assert!(!s.exit && s.lava, "the gate read the LOCAL probe (:898)");
        assert_eq!(d.wet_count, 19, "20 armed, decremented same tick");
    }
    /// Folded from the f47 keep-one 144 (`w4_f47ds_the_wet_probe_is_the_
    /// centre_inset_box`, SHIMMER seal): the inset probe is 10x8 at
    /// (pos+3, pos+4) (`Collision.cs:1576-1587` integer halves) — a probe
    /// right edge that TOUCHES the cell's left edge is NOT an overlap
    /// (strict `>`), the old full-box stand-in read wet there. The probe
    /// engine is the `npc_ai_slime::wet_collision` port `move_in_world`
    /// calls (`:882`); the kind statics come from the FIRST overlapping
    /// cell.
    #[test]
    fn w4_e19_the_wet_probe_is_the_centre_inset_box() {
        let mut w = World::new("probe".into(), 32, 80);
        let i = w.index(11, 10);
        w.tiles[i].liquid = 255;
        w.tiles[i].set_liquid_kind(tr_core::tile::LiquidKind::Shimmer);
        // pos (163, 160): probe box x 166..176 — the cell x 176..192; the
        // touching X edge fails the strict overlap -> dry.
        let hit = crate::npc_ai_slime::wet_collision(&w, 163.0, 160.0, SIZE as i32, SIZE as i32);
        assert_eq!(hit, (false, false, false));
        // Shift 2 px right: probe x 168..178 overlaps 176..192 -> wet +
        // shimmer (the FIRST-cell-wins kind flag).
        let hit2 = crate::npc_ai_slime::wet_collision(&w, 165.0, 160.0, SIZE as i32, SIZE as i32);
        assert_eq!(hit2, (true, false, true));
    }
    /// Folded from the f47 keep-one 144 (`w4_f47ds_the_wet_probe_respects_
    /// the_liquid_surface_drop`, SHIMMER seal): the surface drops by
    /// `(256-liquid)/32*2` (`Collision.cs:1613-1616`) — a quarter-full cell
    /// (liquid 64) drops 12 px, the probe bottom TOUCHING the surface is
    /// dry. `LavaCollision` keeps the FULL box (no inset,
    /// `Collision.cs:1657-1689`) with the SAME surface drop.
    #[test]
    fn w4_e19_the_wet_probe_respects_the_liquid_surface_drop() {
        let mut w = World::new("surf".into(), 32, 80);
        let i = w.index(10, 10);
        w.tiles[i].liquid = 64; // surface at y 160+12 = 172, depth 4
        // Probe y 164..172 — bottom TOUCHES the 172 surface -> dry.
        let hit = crate::npc_ai_slime::wet_collision(&w, 160.0, 160.0, SIZE as i32, SIZE as i32);
        assert!(!hit.0);
        // Probe y 168..176 overlaps 172..176 -> wet.
        let hit2 = crate::npc_ai_slime::wet_collision(&w, 160.0, 164.0, SIZE as i32, SIZE as i32);
        assert!(hit2.0);
        // Lava: FULL box, same surface drop. Box y 156..172 TOUCHES -> dry;
        // y 157..173 overlaps the 172 surface -> wet.
        w.tiles[i].set_liquid_kind(tr_core::tile::LiquidKind::Lava);
        assert!(!crate::player::lava_collision(&w, 160.0, 156.0, SIZE, SIZE));
        assert!(crate::player::lava_collision(&w, 160.0, 157.0, SIZE, SIZE));

    }
}
