//! W4-g87 — the Demon Heart + Minecart Powerup + Pet License permanent
//! upgrade USE arms (`Player.ItemCheck_OwnerOnlyCode`'s `Player.cs:45664-
//! 45917` cluster, call ladder `:44011-44019`, the unclaimed remainder after
//! the sibling lanes):
//!
//! * **Demon Heart 3335** — `ItemCheck_UseDemonHeart` (`:45664-45672`): the
//!   permanent expert accessory slot (`extraAccessory`, `:45669`). THE
//!   headline of the lane.
//! * **Minecart Powerup 5289** — `ItemCheck_UseMinecartPowerUp` (`:45674-
//!   45686`): the Super Cart unlock (`unlockedSuperCart`, `:45681`) + the
//!   `QuickSpawnItem(3353)` Minecart Mech (`:45684`).
//! * **Pet Licenses 4829/4830/4910** — `ItemCheck_UsePetLicenses` (`:45824-
//!   45838`) → `LicenseOrExchangePet` (`:45910-45917`) → `NPC.UnlockOrExchangePet`
//!   (`NPC.cs:81873-81897`): the `boughtCat`/`boughtDog`/`boughtBunny` world
//!   unlocks + the `Misc.License*Used` world text.
//!
//! ## The sibling lane boundaries (the g90 DOC-SWEEP census, docs/ANALYSIS.md)
//!
//! The rest of the `:45664-45917` cluster is LANDED elsewhere and is NOT here:
//! the Life Crystal 29 / Mana Crystal 109 (`crystals.rs`, g88), the Life Fruit
//! 1291 (`life_fruit.rs`, g88), the Artisan Loaf 5326 (g90), the Torch God's
//! Favor 5043 (f33), the Combat Book 4382 / Volume Two 5336 + the Peddler's
//! Satchel 5343 (g89/g90), and the shimmer permanents 5337/5338/5339/5340/
//! 5341/5342 (g89/g90). This module owns ONLY the three unclaimed families
//! above (verified against every W4 branch tip).
//!
//! ## The machine
//!
//! The Demon Heart + Minecart Powerup ride the permanent-upgrade
//! `ItemCheck` machine (g88's `life_fruit::permanent_upgrade_item_check`
//! shape, inlined here so the branch is self-contained — the merge dedupes
//! onto g88's shared helper): the use START on the `controlUseItem &&
//! releaseUseItem && itemAnimation == 0` press edge (`:42733`), the grant on
//! the first action tick inside the animation at `ItemTimeIsZero`
//! (`StartActualUse` leaves `itemTime` 0 — the boss-spawner precedent). Both
//! stock `useTime 30 / useAnimation 30 / useStyle 4` (`Item.cs`'s 3335/5289
//! rows), `autoReuse` false — one use per press.
//!
//! The Pet Licenses' gate is DIFFERENT (`:45912`): `ItemTimeIsZero &&
//! (!petBoughtFlag || NPC.AnyNPCs(npcType))`. The first purchase always passes
//! (`!petBoughtFlag`); a re-use only passes while the pet is alive (the
//! exchange). The LIVE path is `powerups.rs` (`powerup_item_check` →
//! `use_pet_license_with` → `town_arrival_pets::exchange_resident_pet`), which
//! owns 4829/4830/4910 and posts `Misc.PetExchangeSuccess` /
//! `Misc.PetExchangeFail` (`NPC.cs:81889-81896`); the `pet_license_item_check`
//! below is a shadowed dead duplicate (its `editing.rs` call was removed).
//!
//! ## Persistence
//!
//! * The `.plr` (vanilla `Player.Serialize`) halves of `extraAccessory`
//!   (`:54776`) and the super-cart BitsByte (`:54914-54918`) are the f44
//!   verify-sweep's lane (`player_file.rs`, the G7 unlock-header block) —
//!   NOT this module's scope.
//! * The `.trplayer` live-session sidecar (`persist.rs`) carries
//!   `extra_accessory` + `unlocked_super_cart` on a new self-identifying
//!   post-loadout line (the g88 research/103 §6 rule-5 contract) — the
//!   line DEFAULT-DROPs at merge (research/263 §6.2: a6 138 §10.4 + f44
//!   132 §2f; the flags ride f44's L1 hydration); the pet `bought_*` flags
//!   are WORLD globals (`.wld`/`.trwld` — the v18 union, land-MD 115-byte
//!   head, seats them [57..60], research/263 §6.4 — never the sidecar).
//! * MERGE DIRECTION (research/263 §6.5): the three use arms dedup onto
//!   a6's `powerups.rs` machine (138 §12.3 SEALED); this module's witness
//!   assertions ride the surviving arms, the slot-8 UI port is g87's keep.
//!
//! RNG: the Demon Heart + Pet Licenses draw NOTHING. The Minecart Powerup's
//! `QuickSpawnItem` rolls the Mech's `Prefix(-1)` on the use's `UpdatePlayers`
//! swap (`Item.cs:528`'s `Main.rand`, the a6 `bb36e6ee` shape) — the Mech is
//! in no prefixable set, so the roll draws nothing; the per-slot pickup
//! chimes draw only when audible (the witnesses mute the listener). The
//! `NetMessage.SendData(4/7)` sync tails have no single-player port.

use crate::app::App;
use crate::item::ItemSlot;
use crate::registry;
use crate::world_sim::editing::start_swing_extras;

/// `ItemID.DemonHeart` 3335 (`ItemID.cs`, `Player.cs:45666`).
pub(crate) const DEMON_HEART: u16 = 3335;
/// `ItemID.MinecartPowerup` 5289 (`Player.cs:45676`).
pub(crate) const MINECART_POWERUP: u16 = 5289;
/// `ItemID.LicenseCat` 4829 / `LicenseDog` 4830 / `LicenseBunny` 4910
/// (`Player.cs:45824-45838`).
pub(crate) const LICENSE_CAT: u16 = 4829;
pub(crate) const LICENSE_DOG: u16 = 4830;
pub(crate) const LICENSE_BUNNY: u16 = 4910;
/// `ItemID.MinecartMech` 3353 — the Minecart Powerup's `QuickSpawnItem`
/// reward (`Player.cs:45684`).
const MINECART_MECH: u16 = 3353;

/// One 60 Hz tick in seconds (the `recall_teleport.rs` convention).
const ONE_TICK_SECS: f32 = 1.0 / 60.0;

/// The C# INTEGER tick comparisons out of the port's seconds timers
/// (`Player.cs:4051` `ItemTimeIsZero => itemTime == 0`). g88's
/// `life_fruit::ticks_of` twin (the merge dedupes).
fn ticks_of(secs: f32) -> i32 {
    (secs * 60.0).round() as i32
}

/// The held item's prefixed `useTime` in seconds — `ApplyItemTime`
/// (`Player.cs:4404-4407` → `SetItemTime(useTime)`), the instance value.
/// g88's `life_fruit::use_time_secs` twin (the merge dedupes).
fn use_time_secs(held: ItemSlot) -> f32 {
    crate::prefix::prefixed_stats(held.kind, held.prefix)
        .map(|s| s.use_time as f32 * ONE_TICK_SECS)
        .filter(|t| *t > 0.0)
        .unwrap_or_else(|| crate::item::use_time_secs(held.kind))
}

/// The generic consumable tail (`Player.cs:43691-43737`): one per use
/// (`CanConsumeConsumableItem` true, no ForceConsumption entry); on the
/// last stack the slot KEEPS its type with count 0 through the swing and
/// `itemTime = itemAnimation` (`:43732-43735`). The `TurnToAir` runs at the
/// `itemAnimation == 0` head (`:43234-43238`) in
/// [`permanent_upgrade_item_check`] / [`pet_license_item_check`] (the
/// `powerups.rs` / `crystals.rs` convention). g88's
/// `life_fruit::consume_one` twin (the merge dedupes).
fn consume_one(app: &mut App) {
    let empty = {
        let slot = &mut app.inventory[app.selected];
        if slot.count > 0 {
            slot.count -= 1; // `:43728-43731`
        }
        slot.count == 0
    };
    if empty {
        // `:43732-43735`: `if (item.stack <= 0) itemTime = itemAnimation;`
        app.item_time = app.swing;
    }
}

/// `Player.ItemCheck_CheckCanUse_Inner`'s Demon Heart refusal
/// (`Player.cs:52711-52714`): `extraAccessory || !Main.expertMode` refuses
/// the use START — no swing, no UseSound, no consume. The W4-a6 fold-input
/// adjudication (research/263): a6 `ea478936`'s `use_start_refused` is the
/// faithful half the grant gate alone misses — `ItemCheck_TryStartUse`
/// (`:52681-52700`) runs CheckCanUse BEFORE StartActualUse, so a used heart
/// or a classic world never even swings. The crystal/fruit caps gate the
/// GRANT, not the start (the C# has no cap leg here); only 3335 refuses.
fn use_start_refused(app: &App, kind: u16) -> bool {
    if kind == DEMON_HEART {
        return app
            .player
            .as_ref()
            .is_some_and(|p| p.extra_accessory || !p.buffs.expert_mode);
    }
    false
}

/// The permanent-upgrade `ItemCheck` machine — g88's
/// `life_fruit::permanent_upgrade_item_check` shape (inlined for branch
/// self-containment; the merge dedupes onto the shared helper). The use
/// START (`ItemCheck_StartActualUse` → `ApplyItemAnimation` + the item's
/// UseSound, `:52381-52423`) on the `controlUseItem && releaseUseItem &&
/// itemAnimation == 0` edge (`:43143`), gated by `ItemCheck_TryStartUse` →
/// `ItemCheck_CheckCanUse_Inner` (`:52681-52700`, the Demon Heart refusal
/// above); the grant on the first action tick inside the animation
/// (`ItemTimeIsZero`, `StartActualUse` leaves `itemTime` 0). `grant` is the
/// item's `ItemCheck_Use*` gate + body.
fn permanent_upgrade_item_check(
    app: &mut App,
    press_edge: bool,
    kind: u16,
    grant: fn(&mut App, ItemSlot) -> bool,
) -> bool {
    let held = app.inventory[app.selected];
    if held.kind != kind {
        return false;
    }
    // `:43003-43008` CCed → ItemCheck zeroes the animation and returns
    // BEFORE the `itemTime` countdown (`:43244-43246`), so `itemTime` is neither
    // reset nor drained on CCed ticks; it resumes once the CC ends. The dead
    // player runs UpdateDead instead (the recall machine's head).
    if app.player.as_ref().is_some_and(|p| p.dead || p.cced()) {
        app.swing = 0.0;
        app.swing_max = 0.0;
        return false;
    }
    if held.count == 0 {
        // `Player.cs:43234-43238`: the 0-stack slot keeps its type through
        // the swing (`itemTime = itemAnimation`, `:43732-43735`) and only
        // TurnsToAir once the animation reaches 0.
        if ticks_of(app.swing) == 0 {
            app.inventory[app.selected] = crate::item::EMPTY_SLOT;
        }
        return false;
    }
    // `Player.cs:43257` — the `ItemCheck_OwnerOnlyCode` head gate
    // `!JustDroppedAnItem && IsAllowedToHoldItems` wraps the whole use ladder
    // (`:43257-43265`), so a drop-tick press starts and pays nothing
    // (a08-pw01-1; `IsAllowedToHoldItems` folds true — only mounts 55/56/61
    // clear it, and they also set `noItems`).
    if app.player.as_ref().is_some_and(|p| p.just_dropped_an_item) {
        return false;
    }
    if ticks_of(app.swing) > 0 {
        // The per-tick arm (`:44011-44012` run every tick of the animation):
        // the grant fires when ItemTimeIsZero inside the swing.
        grant(app, held);
        return false;
    }
    // The press edge (`:43143`): useStyle 4 (HoldUp) ≠ 0, autoReuse false.
    if app.mine_down && !app.mouse_interface_now() && press_edge {
        // `ItemCheck_TryStartUse` (`:52681-52700`) → CheckCanUse_Inner
        // (`:52711-52714`): the used/non-expert Demon Heart refuses the
        // START — no swing, no sound (the a6 fold-input delta).
        if use_start_refused(app, kind) {
            return false;
        }
        // ItemCheck_StartActualUse → ApplyItemAnimation + the item's
        // UseSound (`:52381-52423`, the shared start_swing_extras seam).
        // `:43194` arms `itemAnimation = itemAnimationMax`, then the SAME
        // ItemCheck's `itemAnimation--` (`:43224`) leaves `max - 1` on the
        // press tick (the `start_use_timers` fold, editing.rs:723).
        app.swing_max = crate::item::use_animation_secs_of(held.kind, held.prefix);
        app.swing = (app.swing_max - ONE_TICK_SECS).max(0.0);
        start_swing_extras(app, held.kind);
        app.attack_cd = app.swing_max;
        // `ApplyItemAnimation`'s tail (`:4485`): reuseDelay = the PREFIXED
        // instance value (both stock items carry 0 — the a6 machine's arm).
        app.reuse_delay = crate::prefix::prefixed_stats(held.kind, held.prefix)
            .map_or(0.0, |s| s.reuse_delay as f32 * ONE_TICK_SECS);
        // `StartActualUse` never writes `itemTime`, and the C# `:43244-43246`
        // only decrements a residual timer: leave it untouched so the grant's
        // `ItemTimeIsZero` leg fires now when it is 0, or defers until the
        // residual drains inside the running swing (`:45666`/`:45676`).
        grant(app, held);
        app.mine_target = None;
        app.mine_timer = 0.0;
        return true;
    }
    false
}

/// `ItemCheck_UseDemonHeart`'s gate + body (`Player.cs:45194-45199`), run on
/// an action tick inside the animation. Returns true when the heart fired.
fn try_use_demon_heart(app: &mut App, held: ItemSlot) -> bool {
    // `:45194`: `!this.extraAccessory && Main.expertMode` + ItemTimeIsZero.
    // The caller owns the `itemAnimation > 0` half (the swing gate). The
    // expert mirror is `buffs.expert_mode` (the `is_item_slot_unlocked_and_usable`
    // slot-8 read's same flag, `player.rs:4880`).
    let can = app
        .player
        .as_ref()
        .is_some_and(|p| !p.extra_accessory && p.buffs.expert_mode);
    if !can || ticks_of(app.item_time) != 0 {
        return false;
    }
    // `:45196`: ApplyItemTime(sItem).
    app.item_time = use_time_secs(held);
    // `:45197`: extraAccessory = true — the permanent sixth accessory slot.
    // The `IsItemSlotUnlockedAndUsable` slot-8 gate (`:12587`) and the
    // equip-swap row-8 scan (`equip_swap.rs:104`) already consume the flag.
    if let Some(p) = app.player.as_mut() {
        p.extra_accessory = true;
    }
    // `:45198`: NetMessage.SendData(4) — the player-info sync, no SP port.
    // `:43280-43326`: the generic consumable tail — one per use.
    consume_one(app);
    true
}

/// The Demon Heart `ItemCheck` machine — called once per tick from
/// `update_editing` at the permanent-item seam (`Player.cs:43598`, after the
/// Mana Crystal `:43597`). Returns true when it STARTED a use this tick.
pub(crate) fn demon_heart_item_check(app: &mut App, press_edge: bool) -> bool {
    permanent_upgrade_item_check(app, press_edge, DEMON_HEART, try_use_demon_heart)
}

/// `ItemCheck_UseMinecartPowerUp`'s gate + body (`Player.cs:45204-45213`),
/// run on an action tick inside the animation. Unlike the other permanents
/// the use is NOT gated on the unlock flag — a second use still spawns a
/// Mech (the C# pays the stack each time, `:45204` has no `!unlockedSuperCart`).
fn try_use_minecart_powerup(app: &mut App, held: ItemSlot) -> bool {
    // `:45204`: `type == 5289 && itemAnimation > 0 && ItemTimeIsZero` — no
    // flag gate. The caller owns the swing half.
    if ticks_of(app.item_time) != 0 {
        return false;
    }
    // `:45206`: ApplyItemTime(sItem).
    app.item_time = use_time_secs(held);
    // `:45207-45211`: the Super Cart unlock ONCE.
    if let Some(p) = app.player.as_mut() {
        if !p.unlocked_super_cart {
            p.unlocked_super_cart = true; // `:45209`
            // `:45210`: NetMessage.SendData(4) — no SP port.
        }
    }
    // `:45212`: QuickSpawnItem(GetItemSource_OpenItem(5289), 3353) — the
    // Minecart Mech, ALWAYS (even on a re-use).
    quick_spawn_item(app, MINECART_MECH, 1);
    // `:43280-43326`: the generic consumable tail — one per use.
    consume_one(app);
    true
}

/// The Minecart Powerup `ItemCheck` machine — called once per tick from
/// `update_editing` at the permanent-item seam (`Player.cs:43599`, after the
/// Demon Heart `:43598`). Returns true when it STARTED a use this tick.
pub(crate) fn minecart_powerup_item_check(app: &mut App, press_edge: bool) -> bool {
    permanent_upgrade_item_check(app, press_edge, MINECART_POWERUP, try_use_minecart_powerup)
}

/// `Player.QuickSpawnItem(source, item, stack)` (`Player.cs:7170-7199`) →
/// `GetOrDropItem(item, GetItemSettings.PickupItemFromWorld)` (`:7187-7199`):
/// `GetItem`'s FULL deposit walk (`:39330-39399` — the shared
/// `item::deposit_pickup`, per-slot chime + `NotifyItemPickup`), the void
/// vault as the LAST resort (`:39395-39398`, `PickupItemFromWorld`'s
/// `CanGoIntoVoidVault: true`, `GetItemSettings.cs:57`), and the overflow
/// spawns a world drop at `base.Center` with the prefix PRESERVED
/// (`Item.RequestNewItem`, `:7196-7199` — no fresh roll; the shared
/// `items::spawn_item_drop_centre_prefix` seam does the C# two integer
/// velocity draws, the `centre − SIZE/2` box and the 400-slot pool). The a6
/// `bb36e6ee`
/// fold-input shape (research/263): the C# rolls `Prefix(-1)` ONCE on the
/// fresh instance (`:7176`) under the use's `UpdatePlayers` swap
/// (`Item.cs:528`'s `Main.rand`) — the Minecart Mech is in NO prefixable set
/// (`rollable_prefixes` → None: not a weapon, `accessory: false`), so the
/// roll draws NOTHING and the stream choice is census-identical.
/// `newAndShiny`/`enemyGrabDelayTime` are UI/MP-only (the SP
/// `ApplySpawnOwnership` arm is a no-op, `WorldItem.cs:296-305`).
fn quick_spawn_item(app: &mut App, kind: u16, stack: u32) {
    if stack == 0 {
        return;
    }
    let (vault_enabled, center) = app
        .player
        .as_ref()
        .map(|p| (p.void_vault_enabled, p.center()))
        .unwrap_or((false, (0.0, 0.0)));
    // `Item.Prefix(-1)` on the fresh instance (`:7176`) — `Main.rand` is the
    // use's UpdatePlayers swap; non-prefixable kinds draw nothing.
    let prefix =
        crate::prefix::roll_prefix(kind, -1, app.rngs.stream(crate::app::RngKey::UpdatePlayers));
    let inventory = &mut app.inventory;
    let ammo = &mut app.equip.ammo;
    let coins = &mut app.equip.coins;
    let audio = &mut app.audio;
    let achievements = &mut app.achievements;
    let rngs = &mut app.rngs;
    let favorite_slots = &app.favorite_slots;
    let favorite = |i: usize| favorite_slots.contains(&i);
    let mut remaining = crate::item::deposit_pickup(
        inventory,
        ammo,
        kind,
        prefix,
        stack,
        favorite,
        &mut |moved| {
            // One chime + one notify per accepted slot (`:39491`/`:39505`,
            // the `world_sim/items.rs` pickup convention).
            audio.play_pickup_sound(false, rngs.stream(crate::app::RngKey::UpdatePlayers));
            let _ = moved;
            let _ = achievements.notify(crate::achievements::CondKind::ItemPickup(kind));
        },
    );
    // The void vault is GetItem's LAST resort (`:39395-39398`).
    if remaining > 0 && vault_enabled && crate::bank::can_void_vault_accept(kind) {
        let mut carry = crate::item::carry_slots_mut(inventory, coins, None);
        let taken = crate::bank::void_vault_take(
            &mut app.player.as_mut().unwrap().banks[3],
            kind,
            prefix,
            remaining,
            registry::max_stack(kind),
            false,
            Some(&mut carry),
            audio,
            rngs.stream(crate::app::RngKey::UpdatePlayers),
            Some(&mut app.favorite_slots),
        );
        remaining -= taken;
    }
    // `GetOrDropItem`'s overflow leg (`:7196-7199`, `Item.RequestNewItem`
    // `:49730-49752`): the remainder becomes a world drop at `base.Center`,
    // prefix preserved (no fresh roll). The corrected seam does the two
    // integer velocity draws and the `centre − SIZE/2` box with the 400-slot
    // `push_world_drop` pool (a08-pw01-2/-3).
    if remaining > 0 {
        crate::world_sim::items::spawn_inventory_overflow_drop(
            &mut app.items,
            rngs.stream(crate::app::RngKey::UpdatePlayers),
            kind,
            remaining,
            glam::Vec2::new(center.0, center.1),
            prefix,
        );
    }
}

/// `ItemCheck_UsePetLicenses` (`Player.cs:45352-45366`) → `LicenseOrExchangePet`
/// (`:45438-45445`) → `NPC.UnlockOrExchangePet` (`NPC.cs:80894-80918`). The
/// grant gate (`:45440`) is `ItemTimeIsZero && (!petBoughtFlag ||
/// NPC.AnyNPCs(npcType))`.
fn try_use_pet_license(app: &mut App, held: ItemSlot, npc_type: i32, key: &str) -> bool {
    let bought = match npc_type {
        637 => app.world.bought_cat,
        638 => app.world.bought_dog,
        _ => app.world.bought_bunny,
    };
    // `NPC.AnyNPCs(npcType)` (`NPC.cs:89873-89883`): active && type match.
    // No ported kind carries these net ids today, so the scan never answers
    // — kept LIVE for the shape (a6 `d46221b2`'s arm, research/263): when a
    // town-pet kind lands, the exchange gate starts answering without a
    // re-edit here.
    let any_npcs = app
        .npcs
        .iter()
        .any(|n| n.hp > 0 && n.kind.net_id() == npc_type);
    // `:45440`: ItemTimeIsZero + (!bought || AnyNPCs). The caller owns the
    // outer `itemAnimation > 0` half (`:45354`).
    if ticks_of(app.item_time) != 0 || (bought && !any_npcs) {
        return false;
    }
    // `:45442`: ApplyItemTime(sItem).
    app.item_time = use_time_secs(held);
    // `NPC.UnlockOrExchangePet`'s `!petBoughtFlag` arm (`NPC.cs:80904-80909`):
    // raise the flag + broadcast the license text ONCE. The exchange arms
    // (`:80910-80917`, the bought && AnyNPCs pass) need the variation profile
    // — unported, they fold to the `Misc.PetExchangeFail` line WITHOUT a
    // re-raise or a license re-print (a6 `d46221b2`'s `!bought` guard,
    // research/263). The `NetMessage.TrySendData(7)` sync `:80908` has no SP
    // port.
    if !bought {
        match npc_type {
            637 => app.world.bought_cat = true,
            638 => app.world.bought_dog = true,
            _ => app.world.bought_bunny = true,
        }
        app.chat
            .new_text(crate::lang::text(key), crate::chat::COLOR_WORLD);
    } else {
        // `RerollVariationForNPCType` (`:80910`) — no TownNPCProfiles in the
        // port, always false → the fail line (`:80914-80917`). THE SUCCESS
        // LEG (g87c, research/263 §6.3, a6 138 §12.2's shared contract):
        // when f43b splices `town_arrival_pets::reroll_variation_for_npc_type`
        // (f43 `79a037f5e` :150-184, first-resident-only, the ≤100-draw cap,
        // the legacy-0 roll, the heal :178-179) onto the live Npc roster
        // (`PetVariationSlot` = active/npc_type/variation_index/hp/max_hp,
        // the roll on `RngKey::UpdatePlayers` next_max — `Profiles.cs:216`
        // Next(6), the §10.2 quick_spawn_item precedent; the name draw is
        // WorldGen.genRand, a DIFFERENT stream), this arm becomes:
        //   let success = reroll_variation_for_npc_type(&mut slots, npc_type,
        //       &mut |n| roll_rng.next_max(n));
        //   key = if success { "Misc.PetExchangeSuccess" } else { Fail };
        // — Success/Fail both consume one (`:45442`), no flag re-raise, no
        // license re-print; g10 `5dee28650`'s kinds make the scan answer.
        app.chat.new_text(
            crate::lang::text("Misc.PetExchangeFail"),
            crate::chat::COLOR_WORLD,
        );
    }
    // `:43280-43326`: the generic consumable tail — one per use.
    consume_one(app);
    true
}

/// The Pet License `ItemCheck` machine — called once per tick from
/// `update_editing` at the permanent-item seam (`Player.cs:43606`, after the
/// Peddler's Satchel `:43605`). The three licenses dispatch by kind; the
/// bought-flag gate lives inside the grant (the shared fn-pointer machine
/// cannot carry the per-license npc type + text key, so the license runs the
/// same press-edge start + per-tick grant inline). Returns true when it
/// STARTED a use this tick.
pub(crate) fn pet_license_item_check(app: &mut App, press_edge: bool) -> bool {
    let held = app.inventory[app.selected];
    let (kind, npc_type, key) = match held.kind {
        LICENSE_CAT => (LICENSE_CAT, 637, "Misc.LicenseCatUsed"),
        LICENSE_DOG => (LICENSE_DOG, 638, "Misc.LicenseDogUsed"),
        LICENSE_BUNNY => (LICENSE_BUNNY, 656, "Misc.LicenseBunnyUsed"),
        _ => return false,
    };
    // `:42597-42603` CCed → ItemCheck zeroes only the animation and returns
    // BEFORE the `itemTime` countdown (`:42836`), so `itemTime` is neither
    // reset nor drained on CCed ticks.
    if app.player.as_ref().is_some_and(|p| p.dead || p.cced()) {
        app.swing = 0.0;
        app.swing_max = 0.0;
        return false;
    }
    if held.count == 0 {
        // `Player.cs:43234-43238`: the 0-stack slot keeps its type through
        // the swing (`itemTime = itemAnimation`, `:43732-43735`) and only
        // TurnsToAir once the animation reaches 0.
        if ticks_of(app.swing) == 0 {
            app.inventory[app.selected] = crate::item::EMPTY_SLOT;
        }
        return false;
    }
    // `Player.cs:43257-43264` — `ItemCheck_OwnerOnlyCode` (which calls
    // `ItemCheck_UsePetLicenses`, `:44019`) runs inside
    // `if (!JustDroppedAnItem && IsAllowedToHoldItems)`: a drop-tick press
    // starts nothing and consumes nothing (the powerup_item_check head gate
    // returns false on the latch, so this inline arm must carry it too).
    if app.player.as_ref().is_some_and(|p| p.just_dropped_an_item) {
        return false;
    }
    if ticks_of(app.swing) > 0 {
        try_use_pet_license(app, held, npc_type, key);
        return false;
    }
    if app.mine_down && !app.mouse_interface_now() && press_edge {
        app.swing_max = crate::item::use_animation_secs_of(kind, held.prefix);
        app.swing = app.swing_max;
        start_swing_extras(app, kind);
        app.attack_cd = app.swing_max;
        app.item_time = 0.0;
        try_use_pet_license(app, held, npc_type, key);
        app.mine_target = None;
        app.mine_timer = 0.0;
        return true;
    }
    false
}

// ---- witnesses (W4-g87) — WRITTEN NOT RUN (code-only mode, no compiler) ----
//
// The rig follows g88's `crystals.rs` convention: the item selected, audio
// MUTED (the use-sound draws are audio-only; muting keeps the RNG witnesses
// off the UpdatePlayers stream). The Demon Heart / Minecart Powerup ride the
// shared permanent-upgrade machine (the press-edge start + the ItemTimeIsZero
// grant); the Pet Licenses run their own inline machine (the bought-flag gate).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;
    use tr_core::World;

    /// The g88 crystal rig: the item selected, audio muted, a fresh player.
    /// `expert` arms `buffs.expert_mode` (the Demon Heart gate's mirror).
    fn rig(kind: u16, count: u32, expert: bool) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("g87".into(), 64, 64);
        let mut p = Player::spawn(&app.world);
        p.buffs.expert_mode = expert;
        app.player = Some(p);
        app.inventory[app.selected] = ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        };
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

    fn press(app: &mut App) {
        app.mine_prev_down = false;
        app.mine_released = true;
        app.mine_down = true;
    }

    /// One per-tick decay + the machine's per-tick arm (the g88 `tick`
    /// convention — the swing/itemTime decay lives in the editing head, the
    /// witness drives it manually then runs the grant arm).
    fn tick_demon(app: &mut App) {
        app.swing = (app.swing - ONE_TICK_SECS).max(0.0);
        app.item_time = (app.item_time - ONE_TICK_SECS).max(0.0);
        demon_heart_item_check(app, false);
    }

    /// `:45194-45197`: in expert mode the Demon Heart grants the permanent
    /// `extraAccessory` slot, re-arms itemTime = useTime (30) and consumes one.
    #[test]
    fn w4_g87_the_demon_heart_grants_the_expert_slot_once() {
        let mut app = rig(DEMON_HEART, 2, true);
        press(&mut app);
        assert!(
            demon_heart_item_check(&mut app, true),
            "the press starts the use"
        );
        let p = app.player.as_ref().unwrap();
        assert!(p.extra_accessory, "extraAccessory = true (`:45197`)");
        assert_eq!(
            ticks_of(app.item_time),
            30,
            "ApplyItemTime re-arms useTime 30"
        );
        assert_eq!(app.inventory[app.selected].count, 1, "one consumed");
        // A second use refuses — the flag is already set (`:52051`'s
        // `extraAccessory` CheckCanUse leg now refuses the START itself).
        // Drain the swing + cadence, then re-press: no swing, no consume.
        for _ in 0..40 {
            tick_demon(&mut app);
        }
        app.swing = 0.0;
        app.item_time = 0.0;
        app.attack_cd = 0.0;
        press(&mut app);
        assert!(
            !demon_heart_item_check(&mut app, true),
            "the used heart refuses the start (`:52051`)"
        );
        assert_eq!(
            app.inventory[app.selected].count, 1,
            "the re-use is refused (once ever)"
        );
    }

    /// `:52051-52054`: in CLASSIC mode (no expert) the Demon Heart refuses
    /// the use START — `ItemCheck_TryStartUse`'s CheckCanUse leg shuts the
    /// whole use: no swing, no consume, the stack stays intact (the a6
    /// fold-input shape; the grant gate alone used to leave a free swing).
    #[test]
    fn w4_g87_the_demon_heart_refuses_in_classic_mode() {
        let mut app = rig(DEMON_HEART, 2, false);
        press(&mut app);
        // The START refuses (`:52051` `!Main.expertMode`): no animation.
        assert!(
            !demon_heart_item_check(&mut app, true),
            "the CheckCanUse refusal blocks the start"
        );
        assert_eq!(ticks_of(app.swing), 0, "no swing on a refused start");
        assert!(
            !app.player.as_ref().unwrap().extra_accessory,
            "classic stays locked"
        );
        assert_eq!(app.inventory[app.selected].count, 2, "the refusal is free");
    }

    /// `:52051`: a USED heart (`extraAccessory` already true) refuses the
    /// start too — the second half of the CheckCanUse gate (a6's
    /// `a_second_demon_heart_refuses` twin, research/263).
    #[test]
    fn w4_g87_a_used_demon_heart_refuses_the_start() {
        let mut app = rig(DEMON_HEART, 2, true);
        app.player.as_mut().unwrap().extra_accessory = true;
        press(&mut app);
        assert!(
            !demon_heart_item_check(&mut app, true),
            "the used heart refuses the start (`:52051`)"
        );
        assert_eq!(ticks_of(app.swing), 0, "no swing");
        assert_eq!(app.inventory[app.selected].count, 2, "no consume");
    }

    /// `:45204-45212`: the Minecart Powerup unlocks the Super Cart AND spawns
    /// the Minecart Mech (3353) into the inventory; a second use still spawns
    /// a Mech (no flag gate on the use, `:45204` — BOTH lanes agree, the
    /// census's "flag-gate" reading is wrong, research/263).
    #[test]
    fn w4_g87_the_minecart_powerup_unlocks_the_cart_and_spawns_the_mech() {
        let mut app = rig(MINECART_POWERUP, 2, false);
        press(&mut app);
        assert!(
            minecart_powerup_item_check(&mut app, true),
            "the press starts the use"
        );
        assert!(
            app.player.as_ref().unwrap().unlocked_super_cart,
            "Super Cart unlocked (`:45209`)"
        );
        assert_eq!(
            ticks_of(app.item_time),
            30,
            "ApplyItemTime re-arms useTime 30"
        );
        assert_eq!(app.inventory[app.selected].count, 1, "one powerup consumed");
        // The Mech (3353) landed in the inventory (QuickSpawnItem → GetItem).
        let mech_count = |app: &App| -> u32 {
            app.inventory
                .iter()
                .filter(|s| s.kind == MINECART_MECH)
                .map(|s| s.count)
                .sum()
        };
        assert_eq!(mech_count(&app), 1, "the Minecart Mech spawned (`:45212`)");
        // The RE-USE: drain the swing + cadence, re-press — the flag is
        // already set but `:45204` has no flag gate, so a SECOND Mech spawns
        // and the last powerup pays (`:43317`).
        for _ in 0..40 {
            app.swing = (app.swing - ONE_TICK_SECS).max(0.0);
            app.item_time = (app.item_time - ONE_TICK_SECS).max(0.0);
            minecart_powerup_item_check(&mut app, false);
        }
        app.swing = 0.0;
        app.item_time = 0.0;
        app.attack_cd = 0.0;
        press(&mut app);
        assert!(
            minecart_powerup_item_check(&mut app, true),
            "the re-use STARTS (no flag gate)"
        );
        assert_eq!(
            mech_count(&app),
            2,
            "a re-use still spawns a Mech (`:45212`)"
        );
        assert_eq!(
            app.inventory[app.selected].count, 0,
            "the last powerup consumed"
        );
    }

    /// `:45354-45357` / `NPC.cs:80904-80909`: the Cat License raises
    /// `boughtCat` once and posts the `Misc.LicenseCatUsed` world text; a
    /// re-use refuses (no live pet — `NPC.AnyNPCs` false).
    #[test]
    fn w4_g87_the_cat_license_unlocks_once_and_posts_the_text() {
        let mut app = rig(LICENSE_CAT, 2, false);
        press(&mut app);
        assert!(
            pet_license_item_check(&mut app, true),
            "the press starts the use"
        );
        assert!(app.world.bought_cat, "boughtCat = true");
        assert_eq!(app.inventory[app.selected].count, 1, "one license consumed");
        assert!(
            app.chat
                .messages
                .iter()
                .any(|m| m.color == crate::chat::COLOR_WORLD),
            "the license world text posted"
        );
        // Re-use refuses: the flag is set and no pet is alive.
        for _ in 0..40 {
            app.swing = (app.swing - ONE_TICK_SECS).max(0.0);
            app.item_time = (app.item_time - ONE_TICK_SECS).max(0.0);
            pet_license_item_check(&mut app, false);
        }
        app.swing = 0.0;
        app.item_time = 0.0;
        app.attack_cd = 0.0;
        press(&mut app);
        pet_license_item_check(&mut app, true);
        assert_eq!(
            app.inventory[app.selected].count, 1,
            "the re-use is refused"
        );
    }

    /// The Dog / Bunny licenses raise their own world flags (the three
    /// licenses dispatch by kind, `:45358-45365`).
    #[test]
    fn w4_g87_the_dog_and_bunny_licenses_raise_their_own_flags() {
        let mut dog = rig(LICENSE_DOG, 1, false);
        press(&mut dog);
        assert!(pet_license_item_check(&mut dog, true));
        assert!(dog.world.bought_dog, "boughtDog");
        assert!(!dog.world.bought_cat, "the cat flag stays false");

        let mut bunny = rig(LICENSE_BUNNY, 1, false);
        press(&mut bunny);
        assert!(pet_license_item_check(&mut bunny, true));
        assert!(bunny.world.bought_bunny, "boughtBunny");
        assert!(!bunny.world.bought_dog, "the dog flag stays false");
    }

    /// `NPC.AnyNPCs(npcType)` (`NPC.cs:89873-89883`) matches the NET ID, not
    /// mere liveness: a resident non-pet NPC does not open the exchange gate
    /// (a6 `d46221b2`'s live-scan shape). The positive exchange path needs a
    /// TownCat/Dog/Bunny kind (637/638/656) — unshipped, unwitnessable until
    /// the town-pet lane lands; the scan answers then without a re-edit.
    #[test]
    fn w4_g87_a_resident_non_pet_does_not_open_the_exchange() {
        let mut app = rig(LICENSE_CAT, 2, false);
        app.world.bought_cat = true; // the license was already used
        let mut npc = crate::npc::Npc::new(crate::npc::NpcKind::Slime, 32.0, 32.0, 1, 0.4);
        npc.hp = 10;
        npc.max_hp = 10;
        app.npcs.push(npc);
        press(&mut app);
        // The start runs (no CheckCanUse leg for licenses), the grant
        // refuses: bought && !AnyNPCs(637).
        pet_license_item_check(&mut app, true);
        assert_eq!(
            app.inventory[app.selected].count, 2,
            "a slime is not the cat — the exchange refuses, nothing consumed"
        );
        assert_eq!(ticks_of(app.item_time), 0, "no ApplyItemTime on refusal");
    }

    /// RNG census: the Demon Heart + Pet License uses draw NOTHING on the
    /// UpdatePlayers stream (the C# arms make no rand call; the muted sound
    /// draws nothing either). The Minecart Powerup's Mech `Prefix(-1)` rides
    /// UpdatePlayers (the use's swap) but the Mech is NON-prefixable, so it
    /// draws nothing either — and the muted pickup chime draws nothing.
    #[test]
    fn w4_g87_the_demon_heart_and_license_draw_no_updateplayers() {
        let mut app = rig(DEMON_HEART, 1, true);
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = tr_core::UnifiedRandom::new(0x687);
        press(&mut app);
        demon_heart_item_check(&mut app, true);
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone(),
            tr_core::UnifiedRandom::new(0x687),
            "the Demon Heart use draws nothing on UpdatePlayers"
        );

        let mut lic = rig(LICENSE_CAT, 1, false);
        *lic.rngs.stream(crate::app::RngKey::UpdatePlayers) = tr_core::UnifiedRandom::new(0x687);
        press(&mut lic);
        pet_license_item_check(&mut lic, true);
        assert_eq!(
            lic.rngs.stream(crate::app::RngKey::UpdatePlayers).clone(),
            tr_core::UnifiedRandom::new(0x687),
            "the license use draws nothing on UpdatePlayers"
        );

        let mut cart = rig(MINECART_POWERUP, 1, false);
        *cart.rngs.stream(crate::app::RngKey::UpdatePlayers) = tr_core::UnifiedRandom::new(0x687);
        press(&mut cart);
        minecart_powerup_item_check(&mut cart, true);
        assert_eq!(
            cart.rngs.stream(crate::app::RngKey::UpdatePlayers).clone(),
            tr_core::UnifiedRandom::new(0x687),
            "the non-prefixable Mech + the muted chime draw nothing"
        );
    }

    /// c2780: `Player.cs:43732-43735` — `if (item.stack <= 0) itemTime =
    /// itemAnimation;` — and `:43234-43238` — `if (itemAnimation == 0 &&
    /// item.IsAir && item.type != 0) item.TurnToAir();`. The last stack keeps
    /// its type through the swing and only airs out at `itemAnimation == 0`.
    #[test]
    fn c2780_the_last_minecart_powerup_keeps_its_type_until_the_swing_ends() {
        let mut app = rig(MINECART_POWERUP, 1, false);
        press(&mut app);
        assert!(minecart_powerup_item_check(&mut app, true));
        let slot = app.inventory[app.selected];
        assert_eq!(
            slot.kind, MINECART_POWERUP,
            "the 0-stack keeps its type through the swing (`:43234-43238`)"
        );
        assert_eq!(slot.count, 0, "the last powerup paid (`:43728-43731`)");
        assert_eq!(
            ticks_of(app.item_time),
            ticks_of(app.swing),
            "itemTime = itemAnimation on the empty stack (`:43734`)"
        );
        // Drain the swing: the head turns the 0-stack slot to air.
        app.item_time = 0.0;
        app.swing = 0.0;
        assert!(!minecart_powerup_item_check(&mut app, false));
        assert_eq!(
            app.inventory[app.selected],
            crate::item::EMPTY_SLOT,
            "TurnToAir at itemAnimation == 0 (`:43234-43238`)"
        );
    }

    /// c2780: the Pet License's inline machine carries the same consumable
    /// tail (`Player.cs:43732-43735` → `:43234-43238`): the 0-stack license
    /// keeps its type through the swing and re-arms `itemTime = itemAnimation`.
    #[test]
    fn c2780_the_last_license_keeps_its_type_until_the_swing_ends() {
        let mut app = rig(LICENSE_CAT, 1, false);
        press(&mut app);
        assert!(pet_license_item_check(&mut app, true));
        let slot = app.inventory[app.selected];
        assert_eq!(
            slot.kind, LICENSE_CAT,
            "the 0-stack keeps its type through the swing (`:43234-43238`)"
        );
        assert_eq!(slot.count, 0, "the last license paid (`:43728-43731`)");
        assert_eq!(
            ticks_of(app.item_time),
            ticks_of(app.swing),
            "itemTime = itemAnimation on the empty stack (`:43734`)"
        );
        app.item_time = 0.0;
        app.swing = 0.0;
        assert!(!pet_license_item_check(&mut app, false));
        assert_eq!(
            app.inventory[app.selected],
            crate::item::EMPTY_SLOT,
            "TurnToAir at itemAnimation == 0 (`:43234-43238`)"
        );
    }

    /// c2781: `Player.cs:43257-43264` wraps `ItemCheck_OwnerOnlyCode` (which
    /// calls `ItemCheck_UsePetLicenses`, `:44019`) in
    /// `if (!JustDroppedAnItem && IsAllowedToHoldItems)`. The drop tick
    /// refuses the Pet License start/consumption (`powerups.rs:510-512`
    /// returns false on the latch, so this inline arm carries its own gate).
    #[test]
    fn c2781_pet_license_drop_tick_is_refused_by_the_owner_only_head_gate() {
        let mut app = rig(LICENSE_CAT, 2, false);
        app.player.as_mut().unwrap().just_dropped_an_item = true;
        press(&mut app);
        assert!(
            !pet_license_item_check(&mut app, true),
            "the drop tick starts nothing (`:43257`)"
        );
        assert!(!app.world.bought_cat, "no unlock on the drop tick");
        assert_eq!(
            app.inventory[app.selected].count, 2,
            "nothing consumed on the drop tick"
        );
        assert_eq!(ticks_of(app.swing), 0, "no swing on the drop tick");
        // The latch clears next tick (`:43748-43751`): the same press works.
        app.player.as_mut().unwrap().just_dropped_an_item = false;
        assert!(
            pet_license_item_check(&mut app, true),
            "after the drop tick the license starts"
        );
        assert!(app.world.bought_cat, "the unlock lands");
        assert_eq!(app.inventory[app.selected].count, 1, "one license consumed");
    }
}
