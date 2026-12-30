//! World item drops (plan stage A4): the fixed 60 Hz `Item.Update` physics and
//! pickup step, plus the `Item.NewItem`-shaped drop spawner.

use glam::Vec2;
use tr_core::TILE_PX;
use tr_core::UnifiedRandom;

use crate::achievements;
use crate::app::{App, NetRole};
use crate::item::ItemDrop;
use crate::registry;

/// Item physics and pickup on a fixed 60 Hz step (`Item.Update`).
/// `ItemID.Sets.IsLavaImmuneRegardlessOfRarity` (`ItemID.cs`'s
/// `CreateBoolSet(false, 318, 312, 173, 174, 175, 4422, 2701, 205, 206,
/// 207, 1128, 2340, 2739, 2492, 1127, 85, 581, 582)`): the drops that
/// survive lava regardless of their rarity.
const LAVA_IMMUNE: &[u16] = &[
    318, 312, 173, 174, 175, 4422, 2701, 205, 206, 207, 1128, 2340, 2739, 2492, 1127, 85, 581, 582,
];

/// `NPCID.Sets.CantTakeLunchMoney` (`NPCID.cs:10133`):
/// `CreateBoolSet(394, 393, 392, 690, 492, 491, 662, 384, 478, 535, 658,
/// 659, 660, 128, 131, 129, 130, 139, 267, 247, 248, 246, 249, 245, 409,
/// 410, 397, 396, 401, 400, 440, 68, 534, 316, 259, 260, 43, 175, 101)` —
/// the NPCs the revenge coin-suck refuses (`WorldItem.cs:1124`).
const CANT_TAKE_LUNCH_MONEY: &[u16] = &[
    394, 393, 392, 690, 492, 491, 662, 384, 478, 535, 658, 659, 660, 128, 131, 129, 130, 139, 267,
    247, 248, 246, 249, 245, 409, 410, 397, 396, 401, 400, 440, 68, 534, 316, 259, 260, 43, 175,
    101,
];

/// `NPCID.Sets.CanConvertIntoCopperSlimeTownNPC` (`NPCID.cs:10120`):
/// `CreateBoolSet(1, 302, 335, 336, 333, 334)` — the Blue Slime (1) and the
/// five zombie/skeleton family rows a dropped Copper Helmet (89) /
/// Copper Shortsword (3507) converts into the Copper Town Slime
/// (`WorldItem.GetPickedUpByMonsters_Special`, `WorldItem.cs:1105`).
const CAN_CONVERT_COPPER_SLIME: &[u16] = &[1, 302, 335, 336, 333, 334];

/// `ItemID.Sets.IgnoresEncumberingStone` (`ItemID.cs:248`): the drops the
/// Encumbering Stone still lets the player pick up (`CanAcceptItemIntoInventory`,
/// `Player.cs:35228-35235`).
pub(crate) const IGNORES_ENCUMBERING_STONE: &[u16] = &[
    58, 184, 1734, 1735, 1867, 1868, 3453, 3454, 3455, 4143,
];

/// `WorldItem.GetPickedUpByMonsters_Special` (`WorldItem.cs:1098-1128`):
/// the first convertible hostile NPC whose hitbox intersects the drop's
/// consumes it and triggers `NPC.TransformCopperSlime` (`NPC.cs:19208-19230`)
/// on that slot. The C# `break`s on the first match (`:1121`) — the port
/// returns the first matching index (the caller runs the transform inline on
/// the host/SP and sends the `140` request on a client). `None` when no
/// convertible NPC overlaps, so the drop is not consumed. RNG-free scan.
/// The disjoint-borrow shape (the `DustSink` convention): the scan reads the
/// NPC list only; the caller's post-tick pass sets the unlock flag + the `7`
/// re-push (the closure holds `world = &app.world`).
fn copper_slime_pickup(npcs: &[crate::npc::Npc], drop: &ItemDrop) -> Option<usize> {
    let (dx0, dy0) = (drop.pos.x as i32, drop.pos.y as i32);
    let dsz = crate::item::SIZE as i32;
    // `:1102-1110` — the first intersecting convertible NPC wins.
    npcs.iter().position(|n| {
        let (nw, nh) = n.size();
        n.hp > 0
            && CAN_CONVERT_COPPER_SLIME.contains(&n.kind.cs_id())
            && dx0 < (n.x as i32) + nw as i32
            && dx0 + dsz > n.x as i32
            && dy0 < (n.y as i32) + nh as i32
            && dy0 + dsz > n.y as i32
    })
}

/// `playerIndexTheItemIsReservedFor != Main.myPlayer`'s port answer for slot
/// `slot` (`WorldItem.cs:159`, `:414`, `:534`, `:602`, `:652`, `:694`;
/// `Player.cs:35243`'s `!= i` for the local player is the same test). In
/// singleplayer the ctor/join leaves every drop local (`WorldItem.cs:139`); in
/// multiplayer (client 1, host 2) an unreserved drop (255 — no `net_reserved`
/// entry) belongs to nobody yet and is NOT the local player's (A05-0068).
fn reserved_elsewhere(
    net_reserved: &std::collections::HashMap<i16, (u8, u32)>,
    local_id: u32,
    slot: i16,
    role_mode: u8,
) -> bool {
    match net_reserved.get(&slot) {
        Some((who, _)) => {
            if role_mode == 0 {
                // SP keeps the permissive shape: 255 reads local, an explicit
                // foreign entry still refuses.
                *who != local_id as u8 && *who != 255
            } else {
                *who != local_id as u8
            }
        }
        // The `ItemOwner` handler drops the entry for 255 (`netglue.rs`), so
        // an absent key is the C# 255 (unreserved) state.
        None => role_mode != 0,
    }
}

/// C0132 — renumber a slot-keyed net table after the dense `app.items`
/// compaction: `remap[old_slot]` is the new slot index, `-1` (or a key past
/// the old pool) means the slot was removed and its entry is dropped.
fn remap_slot_keys<K>(map: &mut std::collections::HashMap<i16, K>, remap: &[i16]) {
    if map.is_empty() {
        return;
    }
    let old = std::mem::take(map);
    for (slot, value) in old {
        let new_slot = if slot >= 0 {
            remap.get(slot as usize).copied().unwrap_or(-1)
        } else {
            -1
        };
        if new_slot >= 0 {
            map.insert(new_slot, value);
        }
    }
}

/// `PopupText.NewText(context, newItem, Player.Center, stack, noStack: false,
/// longText: false)` (`PopupText.cs:194-393`) as `Player.GetItem`'s fill arms
/// call it under `GetItemSettings.PickupItemFromWorld`
/// (`GetItemSettings.cs:13`: `NoText: false`, `LongText: false`,
/// `CanGoIntoVoidVault: true`). `newItem` is the WORLD drop: `name` is
/// `Item.Name` (`Lang.GetItemNameValue`, `Item.cs:331`), `affix_name` is
/// `Item.AffixName()` (`Item.cs:1189-1196`), and `rare` is the PREFIXED
/// item's rarity (`Item.Prefix`, `Item.cs:587-613`). The `Main.showItemText`
/// gate rides `show_item_text` (`settings.pickup_text`); the spawn draws no
/// RNG and `netMode == 2` never holds in the single-player port.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_pickup_popup(
    popup_texts: &mut crate::popup_text::Pool,
    lookups: &crate::assets::Lookups,
    show_item_text: bool,
    bottom_world: f32,
    context: crate::popup_text::Context,
    kind: u16,
    prefix: u16,
    stack: u32,
    position: [f32; 2],
) {
    if stack == 0 {
        return;
    }
    let name = crate::lang::item_name(kind);
    let affix_name = crate::lang::prefixed_item_name(kind, prefix);
    let rare = crate::prefix::prefixed_stats(kind, prefix).map_or(0, |s| s.rare);
    let item = crate::popup_text::ItemPopup {
        name: &name,
        affix_name: &affix_name,
        type_id: i32::from(kind),
        rare,
        expert: crate::registry::expert(kind), // `PopupText.cs:401` — `newItem.expert`
    };
    // `FontAssets.MouseText.MeasureString` (`PopupText.cs:222-223`/`:253`/
    // `:317`): the renderer-free `ui_font_*` twins with the bitmap estimate
    // fallback (`app/frame/world.rs`'s `update_popup_texts` convention).
    let mut measure = |s: &str| -> [f32; 2] {
        [
            crate::ui::text::ui_font_width(lookups, s, 1.0)
                .unwrap_or(s.chars().count() as f32 * 8.0),
            crate::ui::text::ui_font_text_height(lookups, s, 1.0).unwrap_or(8.0),
        ]
    };
    let _ = crate::popup_text::spawn_item_pickup(
        popup_texts,
        context,
        &item,
        position,
        stack as i32,
        false,
        false,
        show_item_text,
        bottom_world,
        &mut measure,
    );
}

/// A09-0003 — the asking client's half of `PickupItem` (`Player.cs:35438-35446`):
/// `GetItem(itemToPickUp.inner, GetItemSettings.PickupItemFromWorld)` runs
/// LOCALLY on the picker (the host's `151` handler only turns the world drop
/// to air, `MessageBuffer.cs:1589-1602`). The deposit walk is `App::fill_pickup`
/// (grid/coin/ammo carry slots), the coin purse mirror follows the inventory
/// take, and the Void Vault is the last resort (`GetItemSettings.cs:13`
/// `CanGoIntoVoidVault`). Returns the count that did NOT fit; the caller keeps
/// it in the local drop (C# `ReplaceWith`).
fn grant_client_pickup(app: &mut App, drop: &ItemDrop) -> u32 {
    // A05-0009 — the consume-on-touch kinds never enter `GetItem`
    // (`Player.cs:35378-35435`): they apply their local effect on the picker
    // and count as fully consumed (0 leftover → the caller sends `151` and
    // hides the drop).
    if client_pickup_consumable(app, drop.kind) {
        return 0;
    }
    let is_coin = registry::is_coin(drop.kind);
    let before = drop.count;
    let mut remaining = app.fill_pickup(drop.kind, drop.prefix, before);
    if is_coin {
        let into_inventory = before - remaining;
        if into_inventory > 0 {
            app.coins = app
                .coins
                .saturating_add(registry::coin_value(drop.kind) * into_inventory as u64);
        }
    }
    let vault_enabled = app.player.as_ref().is_some_and(|p| p.void_vault_enabled);
    if remaining > 0 && vault_enabled && crate::bank::can_void_vault_accept(drop.kind) {
        let cap = registry::max_stack(drop.kind);
        let mut carry =
            crate::item::carry_slots_mut(&mut app.inventory, &mut app.equip.coins, None);
        let taken = crate::bank::void_vault_take(
            &mut app.player.as_mut().unwrap().banks[3],
            drop.kind,
            drop.prefix,
            remaining,
            cap,
            is_coin,
            Some(&mut carry),
            &mut app.audio,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            Some(&mut app.favorite_slots),
        );
        remaining -= taken;
    }
    remaining
}

/// A05-0009 — `Player.PickupItem`'s consume-on-touch arms
/// (`Player.cs:35378-35435`) on the asking client: the nebula trio
/// (3453/3454/3455), the heart family (`HEART_KINDS`), the star family
/// (`STAR_KINDS`) and the Mana Cloak star 4143 are NOT `GetItem` — C#
/// applies them to `Main.LocalPlayer` LOCALLY on the picker (netMode 1) and
/// then calls `SyncItem()` (`:35446`); the host's `151` only airs the drop.
/// Returns true when `kind` was one of these kinds; the caller then treats
/// the drop as fully consumed (sends `151` and hides it locally).
fn client_pickup_consumable(app: &mut App, kind: u16) -> bool {
    let net_mode = u8::from(app.is_client());
    if matches!(kind, 3453 | 3454 | 3455) {
        // `:35378-35391`: positioned `PlaySound(7)` at the player's top-left
        // (case-7 pitch draw on `UpdatePlayers`), `TurnToAir`, then
        // `SendData(102, -1, -1, null, whoAmI, buffType, Center.X,
        // Center.Y)`. On netMode 1 the client does NOT call `NebulaLevelup`
        // itself: the host relays `102` back and `apply_nebula_levelup`
        // (`MessageBuffer.cs:3747-3803`) runs the team/700 px fan + the
        // local `NebulaLevelup`.
        let buff_kind = crate::registry::get(kind).map_or(0, |d| d.buff_type);
        let Some(p) = app.player.as_ref() else {
            return true;
        };
        let (px, py) = (p.x, p.y);
        let (cx, cy) = p.center();
        app.audio.play_grab_sound(
            px as i32 as f32,
            py as i32 as f32,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
        );
        if let NetRole::Client(client) = &app.net {
            client.send(&crate::net::C2s::NebulaLevelupRequest(
                crate::net::NebulaLevelupRequest {
                    player_id: app.local_id as u8,
                    buff_type: buff_kind as u16,
                    x: cx,
                    y: cy,
                },
            ));
        }
        return true;
    }
    let is_heart = crate::item::HEART_KINDS.contains(&kind);
    let is_star = crate::item::STAR_KINDS.contains(&kind);
    if !is_heart && !is_star && kind != 4143 {
        return false;
    }
    let Some(p) = app.player.as_ref() else {
        return true;
    };
    let (px, py, pw, ph) = (p.x, p.y, p.width, p.height);
    // `:35394`/`:35400`/`:35417` — unpositioned `PlaySound(7)` (the Grab
    // pitch draw rides `UpdatePlayers`).
    app.audio.play_pickup_sound(
        false,
        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
    );
    if is_heart {
        // `:35392-35397`: `Heal(20)` + the `HealEffect(20)` text and the
        // client `35 PlayerHeal` send (`Player.cs:4511-4518`); the drop
        // airs out and never enters the inventory.
        let mut pending = Vec::new();
        if let Some(p) = app.player.as_mut() {
            p.heal(20);
            // The whole FIFO drains (an earlier queued orb heal too), the
            // same order as the host/SP arm.
            while let Some(amount) = p.take_heal_effect() {
                pending.push(amount);
            }
        }
        let location = crate::combat_text::Rect {
            x: (px as i32) as f32,
            y: (py as i32) as f32,
            width: pw,
            height: ph,
        };
        for amount in pending {
            crate::app::net_player_sync::heal_effect(
                amount,
                true,
                net_mode,
                &mut app.net_player_outbox,
            );
            let text = amount.to_string();
            let size = match app.lookups.combat_text_font.as_ref() {
                Some(f) => crate::ui::text::font_text_size(f, &text),
                None => [text.chars().count() as f32 * 8.0, 10.0],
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
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
        }
        return true;
    }
    // `:35398-35414` (star family, +100) / `:35415-35435` (Mana Cloak star
    // 4143, +50): `statMana += amount`, the local-player
    // `TryApplyManaHeat(0.2f, 2f)` + `ManaEffect(amount)` (the RAW amount
    // text and the client `43 ManaEffect` send, `Player.cs:4520-4527`), then
    // the `statManaMax2` cap.
    let amount: i32 = if kind == 4143 { 50 } else { 100 };
    if let Some(p) = app.player.as_mut() {
        p.mana += amount;
        p.try_apply_mana_heat(0.2, 2.0);
    }
    crate::app::net_player_sync::mana_effect(amount, net_mode, &mut app.net_player_outbox);
    let text = amount.to_string();
    let size = match app.lookups.combat_text_font.as_ref() {
        Some(f) => crate::ui::text::font_text_size(f, &text),
        None => [text.chars().count() as f32 * 8.0, 10.0],
    };
    let location = crate::combat_text::Rect {
        x: px,
        y: py,
        width: pw,
        height: ph,
    };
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
        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
    );
    if let Some(p) = app.player.as_mut() {
        if p.mana > p.mana_max {
            p.mana = p.mana_max;
        }
    }
    true
}

/// A09-0035 — `Player.GrabItems`' pull-arm selection (`Player.cs:35267-35306`):
/// the magnet / nebula / void-vault / gold-ring / Journey far-range / common
/// velocity arms, shared by the host/SP pass and the client's local pull. The
/// caller has already written `shimmered = false`, `being_grabbed = true` and
/// checked `ItemSpace` + `CanPullItem`.
#[allow(clippy::too_many_arguments)]
fn apply_pull_arms(
    drop: &mut ItemDrop,
    flags: crate::item::GrabFlags,
    held_magic: bool,
    mana: i32,
    mana_max: i32,
    to_void_vault: bool,
    player_center: Vec2,
    player_vx: f32,
) {
    let kind = drop.kind;
    // `flag2` = the star family; at full mana without the Mana Magnet stars
    // are not pulled at all (`:35279`). The C# arm order (`:35274-35304`):
    // manaMagnet-star → lifeMagnet-heart → nebula → void-vault →
    // goldRing-coin → journey far-range → common.
    let flag2 = matches!(kind, 184 | 1735 | 1868);
    if flags.mana_magnet && flag2 {
        // `:35275-35278` — `PullItem_Pickup(worldItem, 12f, 5)`.
        crate::item::pull_item_pickup(drop.center(), &mut drop.vel, player_center, 12.0, 5);
    } else if !flag2 || held_magic || mana != mana_max {
        if flags.life_magnet && matches!(kind, 58 | 1734 | 1867) {
            // `:35281-35284` — `PullItem_Pickup(worldItem, 15f, 5)`.
            crate::item::pull_item_pickup(drop.center(), &mut drop.vel, player_center, 15.0, 5);
        } else if matches!(kind, 3453 | 3454 | 3455) {
            // `:35285-35288` — `ItemID.Sets.NebulaPickup` →
            // `PullItem_Pickup(worldItem, 12f, 5)`.
            crate::item::pull_item_pickup(drop.center(), &mut drop.vel, player_center, 12.0, 5);
        } else if to_void_vault {
            // `PullItem_ToVoidVault` (`:35289-35292`).
            crate::item::pull_item_pickup(drop.center(), &mut drop.vel, player_center, 12.0, 5);
        } else if flags.gold_ring && registry::is_coin(kind) {
            // `:35293-35296` — the Gold Ring's coin pull, the
            // 4:1 velocity blend `(v*4 + pull)/5`.
            crate::item::pull_item_pickup(drop.center(), &mut drop.vel, player_center, 12.0, 5);
        } else if flags.journey_far_range {
            // `:35297-35300` — the Journey far-range pull,
            // `PullItem_Pickup(7f, 1)` (no blend).
            crate::item::pull_item_pickup(drop.center(), &mut drop.vel, player_center, 7.0, 1);
        } else {
            crate::item::pull_item_common(
                drop.center(),
                &mut drop.vel,
                player_center,
                player_vx,
                0.75,
            );
        }
    }
}

/// A09-0035 — the client's `Player.GrabItems` pull half (`Player.cs:35256-35306`)
/// for the local player, plus `WorldItem.UpdateItem`'s grabbed arm
/// (`WorldItem.cs:434-444`, raw `position += velocity`). A drop inside the
/// expanded grab rectangle (`GetItemGrabRange`: grab range, magnets, Gold Ring,
/// Treasure Magnet, Journey far-range) that does NOT overlap the hitbox is
/// pulled locally (the C# client pulls locally and syncs only the pickup via
/// `SyncItem` → `21`; the port's pickup stays the caller's `C2s::Pickup`/`151`).
/// The moved state is mirrored into `app.net_items` while the dense `app.items`
/// projection is slot-aligned, so an unrelated `net_rebuild_lists` keeps it —
/// the host's next `21`/`160` overwrite stays authoritative.
fn client_pull_items(app: &mut App) {
    let Some(p) = app.player.as_ref() else {
        return;
    };
    // `Player.cs:27426-27428` — a dead player grabs nothing.
    if p.dead {
        return;
    }
    let (px, py, pw, ph, pvx) = (p.x, p.y, p.width, p.height, p.vx);
    let pc = Vec2::new(p.center().0, p.center().1);
    let (mana, mana_max) = (p.mana, p.mana_max);
    let vault_enabled = p.void_vault_enabled;
    let flags = crate::item::GrabFlags {
        gold_ring: p.gold_ring,
        mana_magnet: p.mana_magnet,
        life_magnet: p.life_magnet,
        treasure_magnet: p.treasure_magnet,
        journey_far_range: p.far_placement_range,
    };
    let prevent_all_pickups = p.prevent_all_item_pickups;
    let local_id = app.local_id as u8;
    let held_magic = registry::get(app.inventory[app.selected].kind).is_some_and(|d| d.magic);
    // Host-slot mapping: `net_rebuild_lists` sorts the `net_items` keys and
    // copies the drops into `app.items` 1:1, so the slot of `items[i]` is the
    // i-th sorted key while the two lengths agree.
    let slot_keys: Vec<i16> = {
        let mut k: Vec<i16> = app.net_items.keys().copied().collect();
        k.sort_unstable();
        k
    };
    let aligned = slot_keys.len() == app.items.len();
    let slot_of = |i: usize| -> i16 {
        if aligned {
            slot_keys[i]
        } else {
            i as i16
        }
    };
    let mut pulled: Vec<(usize, i16)> = Vec::new();
    for i in 0..app.items.len() {
        let it = &app.items[i];
        if it.kind == 0 || it.count == 0 {
            continue;
        }
        let (kind, prefix, pos) = (it.kind, it.prefix, it.pos);
        // `:35243` gate row, the same one the direct-pickup pass applies.
        if it.shimmer_time != 0.0
            || (it.grab_delay_time > 0
                && (it.grab_delay_player == local_id || it.grab_delay_player == 255))
            || (prevent_all_pickups && !IGNORES_ENCUMBERING_STONE.contains(&kind))
            || (it.shimmered && it.vel.length() >= 0.2)
        {
            continue;
        }
        let slot = slot_of(i);
        // `playerIndexTheItemIsReservedFor != i` (`:35243`).
        if app
            .net_reserved
            .get(&slot)
            .is_some_and(|(who, _)| *who != local_id && *who != 255)
        {
            continue;
        }
        // Direct hitbox overlap is the pickup arm (`:35249-35254`), handled by
        // the caller; the pull is its `else` (`:35256-35306`).
        if crate::item::rects_intersect(
            px,
            py,
            pw,
            ph,
            pos.x,
            pos.y,
            crate::item::SIZE,
            crate::item::SIZE,
        ) {
            continue;
        }
        let range = crate::item::get_item_grab_range(kind, flags) as f32;
        if !crate::item::grab_rect_intersects(px, py, pw, ph, range, pos) {
            continue;
        }
        // `ItemSpace` + `CanPullItem` (`:35262-35266`): no room, no pull.
        let status = {
            let favorite = |idx: usize| app.favorite_slots.contains(&idx);
            let vault = app.player.as_ref().unwrap();
            crate::item::item_space_with_coins(
                &app.inventory,
                &app.equip.ammo,
                &app.equip.coins,
                kind,
                prefix,
                favorite,
                if vault_enabled {
                    Some(&vault.banks[3])
                } else {
                    None
                },
                |v| vault.vault_favorites[v],
            )
        };
        if !status.can_take || (prevent_all_pickups && !IGNORES_ENCUMBERING_STONE.contains(&kind)) {
            continue;
        }
        // `:35267-35305` — the pull arm, then `WorldItem.UpdateItem`'s grabbed
        // arm (`WorldItem.cs:434-444`): the wet family clears, `beingGrabbed`
        // resets and `ApplyMovement` integrates the raw velocity (`:1094`).
        let drop = &mut app.items[i];
        drop.shimmered = false;
        drop.being_grabbed = true;
        apply_pull_arms(
            drop,
            flags,
            held_magic,
            mana,
            mana_max,
            status.to_void_vault,
            pc,
            pvx,
        );
        drop.wet = false;
        drop.wet_count = 0;
        drop.lava_wet = false;
        drop.honey_wet = false;
        drop.shimmer_wet = false;
        drop.being_grabbed = false;
        drop.on_conveyor = false;
        drop.pos += drop.vel;
        pulled.push((i, slot));
    }
    if aligned {
        for (i, slot) in pulled {
            let d = &app.items[i];
            if let Some(nd) = app.net_items.get_mut(&slot) {
                nd.pos = d.pos;
                nd.vel = d.vel;
                nd.shimmered = d.shimmered;
                nd.wet = d.wet;
                nd.wet_count = d.wet_count;
                nd.lava_wet = d.lava_wet;
                nd.honey_wet = d.honey_wet;
                nd.shimmer_wet = d.shimmer_wet;
                nd.being_grabbed = d.being_grabbed;
                nd.on_conveyor = d.on_conveyor;
            }
        }
    }
}

pub(crate) fn update_items(app: &mut App, dt: f32) {
    if app.is_client() {
        // A09-0028 — `Item.RequestNewItem` on a netMode 1 client
        // (`Item.cs:41831-41838`): `NewItem` always lands on the overflow slot
        // 400 (`Item.cs:41912`) and the request travels as `21 ItemDrop`
        // (`SendData(21, -1, -1, null, 400, ownership)`); the host picks the
        // real slot and broadcasts the authoritative `21` back. A client's
        // local spawns append past the `net_items` projection (only when the
        // projection is in sync, i.e. not awaiting a dirty rebuild), so the
        // unsynced tail is the request queue: ship each drop as a slot-400
        // `21` and drop the local copy (the host's echo recreates it in its
        // real slot).
        let synced = app.net_items.len();
        if !app.net_items_dirty && app.items.len() > synced {
            let extras: Vec<ItemDrop> = app.items.drain(synced..).collect();
            if let NetRole::Client(client) = &app.net {
                for d in extras {
                    if d.is_air() || d.count == 0 {
                        continue;
                    }
                    client.send(&crate::net::C2s::ItemState(Box::new(crate::net::ItemState {
                        slot: 400,
                        x: d.pos.x,
                        y: d.pos.y,
                        vx: d.vel.x,
                        vy: d.vel.y,
                        stack: d.count.min(i16::MAX as u32) as i16,
                        prefix: d.prefix.min(255) as u8,
                        kind: d.kind as i16,
                        shimmered: d.shimmered,
                        shimmer_time: d.shimmer_time,
                        enemy_grab_delay: d.enemy_grab_delay_time.clamp(0, 255) as u8,
                        // `DefaultAssignNewItemsToPlayer` turns None into
                        // `ReserveForLocalPlayer` (`Item.cs:41945-41948`); the
                        // client's own spawns are its drop/overflow asks.
                        ownership: 1,
                    })));
                }
            }
        }
        // `Player.GrabItems` (`Player.cs:35237-35308`) also runs on the
        // client for the local player: only a DIRECT hitbox overlap asks the
        // host to pick the drop up (`:35249-35254`); the expanded grab
        // rectangle is the pull range (`:35258-35306`), not pickup range.
        // The requested drop hides locally until the host's authoritative
        // `ItemDead` (the C# `PickupItem` → `ReplaceWith`).
        let Some(p) = app.player.as_ref() else {
            return;
        };
        let (px, py, pw, ph) = (p.x, p.y, p.width, p.height);
        // `Player.cs:27426-27428` — a dead player grabs nothing.
        if p.dead {
            return;
        }
        // `CanAcceptItemIntoInventory` (`Player.cs:35228-35235`): the
        // Encumbering Stone (`prevent_all_item_pickups`, 4346) refuses every
        // drop except `ItemID.Sets.IgnoresEncumberingStone`.
        let prevent_all_pickups = p.prevent_all_item_pickups;
        // `:35251` — a direct pickup is refused while the held slot is empty
        // and a swing is in progress.
        let held_swing_gate = app.inventory[app.selected].kind == 0 && app.swing > 0.0;
        let in_range = |it: &ItemDrop| {
            // The `:35243` gate row, the client's half: shimmering drops wait,
            // the grab delay locks its player (255 = everyone), the Encumbering
            // Stone refuses non-ignored kinds, and a shimmered drop must nearly
            // rest (`velocity.Length() < 0.2`).
            if it.shimmer_time != 0.0
                || (it.grab_delay_time > 0
                    && (it.grab_delay_player == app.local_id as u8
                        || it.grab_delay_player == 255))
                || (prevent_all_pickups && !IGNORES_ENCUMBERING_STONE.contains(&it.kind))
                || (it.shimmered && it.vel.length() >= 0.2)
                || held_swing_gate
            {
                return false;
            }
            // `:35249` — `Hitbox.Intersects(worldItem.Hitbox)`: direct hitbox
            // overlap only (the expanded grab rectangle only pulls).
            crate::item::rects_intersect(
                px,
                py,
                pw,
                ph,
                it.pos.x,
                it.pos.y,
                crate::item::SIZE,
                crate::item::SIZE,
            )
        };
        // Host-slot mapping: on a client `app.items` is a dense projection of
        // `app.net_items` sorted by the host slot (`net_rebuild_lists`), so the
        // reservation/Pickup keys are the host slot ids, not the Vec indices.
        let slot_keys: Vec<i16> = {
            let mut k: Vec<i16> = app.net_items.keys().copied().collect();
            k.sort_unstable();
            k
        };
        let slot_of = |i: usize| -> i16 {
            if slot_keys.len() == app.items.len() {
                slot_keys[i]
            } else {
                i as i16
            }
        };
        let ids: Vec<usize> = app
            .items
            .iter()
            .enumerate()
            .filter(|(i, it)| {
                it.kind != 0
                    && it.count != 0
                    && in_range(it)
                    // `22 ItemOwner` gate (`GrabItems`, `Player.cs:35237-35255`):
                    // a drop reserved for another peer is not grabbable yet.
                    && !app
                        .net_reserved
                        .get(&slot_of(*i))
                        .is_some_and(|(who, _)| *who != app.local_id as u8 && *who != 255)
                    // The grab-delay gate (`Player.cs:35243`, S1-P-i51): the
                    // host's `22 ItemOwner` carries the drop's live delay —
                    // a player drop locked for us (or everyone) is not
                    // grabbable until it expires.
                    && !(it.grab_delay_time > 0
                        && (it.grab_delay_player == app.local_id as u8
                            || it.grab_delay_player == 255))
            })
            .map(|(i, _)| i)
            .collect();
        if matches!(app.net, NetRole::Client(_)) {
            let host_slot: Vec<i16> = (0..ids.len()).map(|k| slot_of(ids[k])).collect();
            let mut asked: Vec<(usize, i16)> = Vec::new();
            for (k, &i) in ids.iter().enumerate() {
                // A09-0003: the local `GetItem` grant runs BEFORE the request
                // (the C# `PickupItem` picks into the inventory on the asking
                // client); a fully consumed drop sends `151` and hides
                // locally, a partial take leaves the leftover in the drop.
                let drop = app.items[i].clone();
                let leftover = grant_client_pickup(app, &drop);
                if leftover == 0 {
                    asked.push((i, host_slot[k]));
                } else {
                    app.items[i].count = leftover;
                }
            }
            if let NetRole::Client(client) = &app.net {
                for &(_, slot) in &asked {
                    client.send(&crate::net::C2s::Pickup { drop: slot as u32 });
                }
            }
            // Only the REQUESTED drops hide locally — a delayed/reserved drop
            // stays visible until its lock expires (the C# keeps it in
            // `Main.item`; the grab gate just refuses it, S1-P-i51). The host
            // answers `151` with `ignoreClient = whoAmI` (`MessageBuffer.cs:1599`),
            // so the picker must hide the slot itself; the client's `app.items`
            // is a projection of `net_items`, so the hidden slot is removed
            // from both (a later `net_items_dirty` rebuild must not resurrect
            // the already-claimed drop).
            for &(i, slot) in &asked {
                app.items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                app.net_items.remove(&slot);
                app.net_reserved.remove(&slot);
                app.net_reserved_age.remove(&slot);
                app.net_items_dirty = true;
            }
            // A09-0035 — the pull half of `GrabItems` (`Player.cs:35256-35306`)
            // for the drops the direct pass left lying in the world.
            client_pull_items(app);
            return;
        }
    }
    // The splash drain's cull ctx + water style (doc-sweep lane 36,
    // `WorldItem.cs:886-954`/`:965-1033`) — computed BEFORE the mutable
    // field borrows (whole-`app` reads). `Main.waterStyle` is the live
    // biome style the `Dust.dustWater()` arm reads (`Dust.cs:402-418`);
    // the TR_WATER_STYLE pin caps at 14 like the draw pass
    // (`app/frame/draw.rs:734-737`).
    let splash_ctx = app.spawn_ctx();
    let splash_water_style = crate::env::water_style()
        .map(|n| n.min(14) as i32)
        .unwrap_or_else(|| app.water_style() as i32);
    let dust_ctx = app.spawn_ctx();
    // `Main.netMode` for the event-site sends (`HealEffect`'s `35` is a
    // client send, `Player.cs:4514-4517`); read before the field borrows.
    let net_mode = u8::from(app.is_client());
    // A09-0198 — the local player's `HealEffect`/`ManaEffect` half
    // (`Player.cs:4511-4527`): Host & Play's local client is `netMode == 1`
    // (its `35`/`43` loop through `drain_player_outbox_host` as S2c
    // broadcasts and `CombatText.NewText` spawns on the host's own screen);
    // SP stays 0. Never the dispatch role 2, which suppresses the host text.
    let pickup_net_mode: u8 = match &app.net {
        NetRole::Host(_) => 1,
        _ => 0,
    };
    // The 3-way `Main.netMode` (0 SP / 1 client / 2 host) for the
    // `playerIndexTheItemIsReservedFor != Main.myPlayer` gates (A05-0068) and
    // the host's 146 ShimmerAction sends (A05-0069).
    let role_mode = crate::bug_net::role_net_mode(&app.net);
    // `Main.showItemText` (`PopupText.cs:196-199`, the port's
    // `settings.pickup_text`) and `Main.bottomWorld` for the pickup popups.
    let show_item_text = app.settings.pickup_text;
    let bottom_world = app.world.height as f32 * TILE_PX;
    // A05-0148 — `TryGrantingMakeAWishSet` reads the CLOSEST player's
    // `ZoneDesert` (`Player.FindClosest(position, width, height)`,
    // `WorldItem.cs:604-605`), not the local player's last-scan metrics.
    // Snapshot the roster before the field borrows below.
    let wish_players = make_a_wish_players(app);
    let world = &app.world;
    let player = &mut app.player;
    // `Main.expertMode` — the port's `buffs.expert_mode` mirror; gates the
    // revenge coin-suck (`WorldItem.cs:417-420`).
    let expert_mode = player.as_ref().is_some_and(|p| p.buffs.expert_mode);
    let items = &mut app.items;
    let coins = &mut app.coins;
    let inventory = &mut app.inventory;
    // The coin rows only — the ammo rows stay reachable through `app.equip`
    // (the deposit walk borrows them; a whole-`equip` alias would collide).
    let (coin_rows, ammo_rows) = (&mut app.equip.coins, &mut app.equip.ammo);
    let audio = &mut app.audio;
    // The splash arms draw `Main.rand` under the `UpdateItems` swap, so
    // the RNG borrows stay per-call inside the step closure.
    // `VoodooDollLavaDeath`'s `NPC.SpawnWOF(position)` calls (one per type-22
    // NPC struck), parked here: the WOF spawn takes `app` wholesale and is
    // RNG-free; the kill half + its `UpdateItems` draws run inline at the slot.
    let mut voodoo_wof: Vec<Vec2> = Vec::new();
    // A05-0149 — the bestiary credits of the voodoo kills (`WorldItem.cs:724-
    // 729`, `:757-762`), applied in the post-tick pass (the broadcast/100 %
    // achievement tail takes the whole `App`).
    let mut voodoo_credits: Vec<(&'static str, i32)> = Vec::new();
    // W4-g15 lane 5 — the copper-slime unlock latch: the world flag write +
    // the `7` re-push (and the client's `140` request) ride the post-tick
    // pass (the closure holds the world borrow); the latch carries the
    // converted NPC slot and makes a second sword this tick see the lock the
    // C#'s in-loop flag write would show.
    let mut copper_slime: Option<usize> = None;
    // A09-0199 — the host-local nebula booster pickups (`3453/3454/3455`):
    // buff kind and the picker's `Center` (`Player.cs:35385`), replayed after
    // the pass as the `102 NebulaLevelupRequest` relay + its loopback.
    let mut nebula_due: Vec<(i32, f32, f32)> = Vec::new();
    // The drops whose shimmer ramp crossed 0.9 this step (the post-pass apply).
    let mut shimmer_due: Vec<u32> = Vec::new();
    // Inline-transformed drops whose RNG-free `NotifyProgressionEvent(27)` runs
    // after the pass (their ShimmerEffect draws already ran in slot order).
    let mut shimmer_progression_due: u32 = 0;
    // W4-g15 — the dust spawn ctx captured ONCE per tick, before the items
    // borrow (the `world_sim/npcs.rs` dust convention / the
    // `world_sim/player.rs:426` snapshot pattern). The day/remix/DD2 gates
    // the despawn burns read are captured here too (they cannot change
    // mid-tick).
    // 347 §2.1 keep-one — the e19 splash drain's water style wins (the f47b
    // adopt): `Main.waterStyle` is the live biome style the `Dust.dustWater()`
    // arm reads (`Dust.cs:402-418`); the `TR_WATER_STYLE` pin caps at 14 like
    // the draw pass so the splash dust family matches the pinned liquid
    // draws (`app/frame/draw.rs`). The g15 unpinned camera recompute retired.
    // The e19 splash drain's water style (captured above, before the field
    // borrows — `App::water_style()` reads the whole `App`).
    let water_style = splash_water_style;
    let day_time = app.world.day_time;
    let remix_world = app.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    let dd2_ongoing = app.world.dd2_event_ongoing;
    // W4-g15 lane 5 — the TryFillBucket gates (`WorldItem.cs:550-563`): the
    // rain toggle + intensity, the world-surface presence (`Main.cs:2788`'s
    // `worldSurface > 50`), the remix flag and the day rate. Captured once
    // per tick (they cannot change mid-tick).
    let raining = app.rain.is_raining();
    let max_raining = app.rain.max_raining();
    let has_world_surface = app.world.world_surface > 50.0;
    let day_rate = app.world.day_rate();
    app.item_step.tick(dt.min(0.25), |step| {
        // `Item.NewItem` (`Item.cs:41929`) seeds
        // `wet = Collision.WetCollision(...)` at spawn, BEFORE the first
        // `WorldItem.UpdateItem` reads the gravity ladder
        // (`WorldItem.cs:388-405`). The world-less spawn seams
        // (`spawn_item_drop*`, `spawn_nebula_pickup`) cannot probe there; a
        // fresh drop (`ItemDrop::new` starts `age = 0.0`, `update` advances
        // it) is still at its spawn position on its first pass, so seed the
        // flag here — the C# spawn-time write. Explicit `wet = true` spawns
        // (the shimmered pieces) keep their value.
        for drop in items.iter_mut() {
            if drop.age == 0.0 && !drop.wet {
                drop.wet = crate::player::wet_collision(
                    world,
                    drop.pos.x,
                    drop.pos.y,
                    crate::item::SIZE,
                    crate::item::SIZE,
                );
            }
        }
        // A10-0038 — host instanced-loot placeholders: remember them so a
        // grabbed copy releases its 54000-tick `net_reserved` hold before the
        // end-of-pass compaction renumbers the Vec indices (`net_reserved` is
        // keyed by the slot index).
        let instanced_slots: Vec<i16> = items
            .iter()
            .enumerate()
            .filter(|(_, d)| d.instanced)
            .map(|(i, _)| i as i16)
            .collect();
        // --- `Player.GrabItems` (`Player.cs:35237-35308`, S1-P-i47) ---------
        // The C# runs it from `Player.Update` (`:27428`) BEFORE the item
        // physics (`Main.cs:17754`'s UpdatePlayers swap precedes `:18024`'s
        // UpdateItems); the port keeps both in the items pass, grab first.
        // A direct hitbox overlap picks the drop up; the expanded grab
        // rectangle only PULLS (the velocity applies in the physics half
        // below via `being_grabbed`).
        let mut i = 0;
        // `CanAcceptItemIntoInventory` (`Player.cs:35228-35235`): the
        // Encumbering Stone (`prevent_all_item_pickups`, 4346) refuses every
        // drop except `ItemID.Sets.IgnoresEncumberingStone` (`ItemID.cs:248`).
        let prevent_all_pickups = player
            .as_ref()
            .is_some_and(|p| p.prevent_all_item_pickups);
        while i < items.len() {
            // A10-0038 — an air tombstone (instanced reservation placeholder
            // after its host copy was grabbed, or any TurnToAir'd slot) is not
            // a pickup candidate.
            if items[i].kind == 0 || items[i].count == 0 {
                i += 1;
                continue;
            }
            let kind = items[i].kind;
            // The `:35243` gate row: shimmering drops wait, the grab delay
            // locks its player (255 = everyone), a foreign reservation is
            // not grabbable, and a shimmered drop must nearly rest first.
            // `CanAcceptItemIntoInventory` (`:35228-35235`) refuses the drop
            // under the Encumbering Stone unless `IgnoresEncumberingStone`.
            let reserved_elsewhere =
                reserved_elsewhere(&app.net_reserved, app.local_id, i as i16, role_mode);
            let delay_locked = items[i].grab_delay_time > 0
                && (items[i].grab_delay_player == app.local_id as u8
                    || items[i].grab_delay_player == 255);
            if items[i].shimmer_time != 0.0
                || delay_locked
                || reserved_elsewhere
                || (prevent_all_pickups && !IGNORES_ENCUMBERING_STONE.contains(&kind))
                || (items[i].shimmered && items[i].vel.length() >= 0.2)
            {
                i += 1;
                continue;
            }
            // The `IsAPickup` consume-on-touch arms (`PickupItem`
            // `:35376-35429`): hearts/stars ride the i52 arms below; the
            // nebula trio + the Mana Cloak star 4143 their consume arms
            // (W4-f49 lane 12 / W4-d79). Every `IsAPickup` kind is consumed
            // on touch — none enters the inventory walk. The S1 receipt
            // keeps f49's gate-REMOVED shape (d79's exclusion-list skip
            // gate is the same admission expressed as a skip — dropped).
            let Some(pl) = player.as_ref() else {
                break;
            };
            // `Player.cs:27426-27428` — `if (!this.dead) this.GrabItems(i)`:
            // a dead player grabs nothing (the death drops lie until respawn).
            if pl.dead {
                break;
            }
            // The player scalars the grab reads, snapshotted so the vault
            // write below can take `player` mutably.
            let (px, py, pw, ph, pvx) = (pl.x, pl.y, pl.width, pl.height, pl.vx);
            let pc = Vec2::new(pl.center().0, pl.center().1);
            let (mana, mana_max) = (pl.mana, pl.mana_max);
            let vault_enabled = pl.void_vault_enabled;
            let flags = crate::item::GrabFlags {
                gold_ring: pl.gold_ring,
                mana_magnet: pl.mana_magnet,
                life_magnet: pl.life_magnet,
                // W4-g15 lane 5 — the 5010/5126 grants now arm the flag
                // (`player.rs`, `Player.cs:14552`/`:15292`).
                // W4-f49 — the Treasure Magnet 5010 / Hand Of Creation 5126
                // flag (`Player.cs:14551-14553`/`:15292`): +150 on EVERY kind
                // (`:35149-35152`), the range row was already live.
                treasure_magnet: pl.treasure_magnet,
                journey_far_range: pl.far_placement_range,
            };
            let range = crate::item::get_item_grab_range(kind, flags) as f32;
            let drop_pos = items[i].pos;
            if crate::item::rects_intersect(
                px,
                py,
                pw,
                ph,
                drop_pos.x,
                drop_pos.y,
                crate::item::SIZE,
                crate::item::SIZE,
            ) {
                // `:35249-35254` — the direct pickup, gated on the held
                // slot being non-air OR the swing finished (`:35251`).
                if inventory[app.selected].kind == 0 && app.swing > 0.0 {
                    i += 1;
                    continue;
                }
                // W4-f49 lane 12 — `PickupItem`'s Nebula arm FIRST in the
                // C# chain (`:35378-35391`, `ItemID.Sets.NebulaPickup` =
                // 3453/3454/3455, `ID/ItemID.cs:1114`): the POSITIONED
                // `PlaySound(7, (int)position.X, (int)position.Y)` (the
                // player's top-left — this one attenuates against the
                // camera; the heart/star arms are unpositioned), then the
                // `buffType` read + `TurnToAir`, then `NebulaLevelup(buffType)`
                // (the netMode-1 SendData 102 arm is MP-only). The buffType
                // rides the item row (`Item.cs:26200-26212`: 3453→179 Damage,
                // 3454→173 Life, 3455→176 Mana). S1 keep-one: f49's
                // registry-read arm survives (d79's hardcoded-map twin
                // dropped), REWIRED onto d79's `play_grab_sound` — the
                // faithful `:718-722` Stop-then-recreate on the
                // SoundInstanceGrab slot (f49's `_at` emit-only twin
                // retires). The case-7 pitch draw rides `UpdatePlayers`
                // (the `GrabItems` caller, `Main.cs:17754`); `NebulaLevelup`
                // draws nothing (the buff grant is RNG-free).
                if matches!(kind, 3453 | 3454 | 3455) {
                    let buff_kind = crate::registry::get(kind).map_or(0, |d| d.buff_type);
                    // `:35380` — `(int)position.X/(int)position.Y` truncates
                    // (the positioned façade's casts; `as i32 as f32` ≡ trunc).
                    audio.play_grab_sound(
                        px as i32 as f32,
                        py as i32 as f32,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                    // A09-0199 — `:35383-35390`: `netMode == 0` calls
                    // `NebulaLevelup(num)` directly; `netMode == 1` (Host &
                    // Play's local client) sends `102 NebulaLevelupRequest`
                    // (picker `whoAmI`, buffType, `Center.X/Y`) so the server
                    // relays it and every client's receive arm
                    // (`apply_nebula_levelup`, team/700 px fan-out) runs.
                    // The host replay is parked in `nebula_due` (post-pass).
                    if matches!(app.net, NetRole::Host(_)) {
                        nebula_due.push((buff_kind, pc.x, pc.y));
                    } else if let Some(p) = player.as_mut() {
                        p.nebula_levelup(buff_kind);
                    }
                    items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                    i += 1;
                    continue;
                }
                // S1-P-i52 — `Player.PickupItem`'s heart/star arms
                // (`Player.cs:35392-35414`), BEFORE the coin/inventory walk
                // (the C#'s `else if` chain order). `ItemID.Sets.IsAPickup`
                // (`ID/ItemID.cs:252`) makes `ItemSpace` unconditionally true
                // (`:39544-39547`) — the pickup fires even with a FULL
                // inventory, and a full-life/full-mana player still consumes
                // the drop (the heal/restore caps at the max). The
                // `SyncItem` tail (`:35446`) is the MP send seam.
                if crate::item::HEART_KINDS.contains(&kind) {
                    // `:35392-35397`: `PlaySound(7)` (unpositioned), `Heal(20)`,
                    // `TurnToAir`. The case-7 pitch draw rides `UpdatePlayers`
                    // (the `GrabItems` caller under the `Main.cs:17754` swap).
                    // The HealLife text spawns HERE, synchronously at the
                    // pickup site (`Heal` → `HealEffect`, `:35449-35460` →
                    // `:4511-4518`) — the text carries the RAW 20 even when
                    // the cap eats part of the heal.
                    audio.play_pickup_sound(
                        false,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                    if let Some(p) = player.as_mut() {
                        p.heal(20);
                        // c26661/63: drain the whole FIFO (own heal first in
                        // call order, any earlier queued orb heal too).
                        while let Some(amount) = p.take_heal_effect() {
                            // `HealEffect` (`Player.cs:4511-4518`): the text
                            // AND the `35 PlayerHeal` client send
                            // (`:4514-4516`, a14-g24-8 — the only Heal
                            // producer in the port today).
                            crate::app::net_player_sync::heal_effect(
                                amount,
                                true,
                                pickup_net_mode,
                                &mut app.net_player_outbox,
                            );
                            let text = amount.to_string();
                            let size = match app.lookups.combat_text_font.as_ref() {
                                Some(f) => crate::ui::text::font_text_size(f, &text),
                                None => [text.chars().count() as f32 * 8.0, 10.0],
                            };
                            // c26664/c26665 — `(int)position.X/Y` truncation
                            // (`Player.cs:4513` builds an int `Rectangle`).
                            let location = crate::combat_text::Rect {
                                x: (p.x as i32) as f32,
                                y: (p.y as i32) as f32,
                                width: p.width,
                                height: p.height,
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
                                pickup_net_mode,
                                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                            );
                        }
                    }
                    items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                    i += 1;
                    continue;
                }
                if crate::item::STAR_KINDS.contains(&kind) {
                    // `:35398-35414`: `PlaySound(7)`, `statMana += 100`, the
                    // local-player `TryApplyManaHeat(0.2f, 2f)` +
                    // `ManaEffect(100)` (the RAW 100 — the cap comes AFTER
                    // the text, `:35409-35412`), then `TurnToAir`.
                    audio.play_pickup_sound(
                        false,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                    if let Some(p) = player.as_mut() {
                        p.mana += 100;
                        p.try_apply_mana_heat(0.2, 2.0);
                        // `ManaEffect(100)` (`Player.cs:4520-4527`): the text
                        // plus the client `43 ManaEffect` send.
                        crate::app::net_player_sync::mana_effect(
                            100,
                            pickup_net_mode,
                            &mut app.net_player_outbox,
                        );
                        let text = "100".to_string();
                        let size = match app.lookups.combat_text_font.as_ref() {
                            Some(f) => crate::ui::text::font_text_size(f, &text),
                            None => [text.chars().count() as f32 * 8.0, 10.0],
                        };
                        let location = crate::combat_text::Rect {
                            x: p.x,
                            y: p.y,
                            width: p.width,
                            height: p.height,
                        };
                        crate::combat_text::spawn_amount(
                            &mut app.combat_texts,
                            location,
                            crate::combat_text::HEAL_MANA,
                            100,
                            false,
                            false,
                            size,
                            1.0,
                            pickup_net_mode,
                            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        );
                        if p.mana > p.mana_max {
                            p.mana = p.mana_max;
                        }
                    }
                    items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                    i += 1;
                    continue;
                }
                // W4-f49 lane 12 - the Mana Cloak star 4143 (`:35415-
                // 35435`, the S1 keep-one survivor; d79's line-equivalent
                // twin dropped): the UNPOSITIONED `PlaySound(7)` (one
                // `Next(-10, 11)` pitch on `UpdatePlayers` after the gate),
                // `statMana += 50`, the local-player `TryApplyManaHeat(0.2f,
                // 2f)` + `ManaEffect(50)` (the RAW 50 before the cap, the
                // `num2 != 0` gate always true), then `TurnToAir`. NOT in
                // `STAR_KINDS` (`:35274`'s flag2 excludes it — the full-mana
                // pull gate and the Mana Magnet row never apply; the +12
                // grab margin is unconditional, `:35478-35481`). The star
                // SPAWN (the 723 projectile's Kill, `Projectile.cs:75174-
                // 75177`) is the projectile-Kill lane's — the consume arm
                // is complete for any 4143 drop.
                if kind == 4143 {
                    audio.play_pickup_sound(
                        false,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                    if let Some(p) = player.as_mut() {
                        p.mana += 50;
                        p.try_apply_mana_heat(0.2, 2.0);
                        // `ManaEffect(50)` (`Player.cs:4520-4527`): the text
                        // plus the client `43 ManaEffect` send.
                        crate::app::net_player_sync::mana_effect(
                            50,
                            pickup_net_mode,
                            &mut app.net_player_outbox,
                        );
                        let text = "50".to_string();
                        let size = match app.lookups.combat_text_font.as_ref() {
                            Some(f) => crate::ui::text::font_text_size(f, &text),
                            None => [text.chars().count() as f32 * 8.0, 10.0],
                        };
                        let location = crate::combat_text::Rect {
                            x: p.x,
                            y: p.y,
                            width: p.width,
                            height: p.height,
                        };
                        crate::combat_text::spawn_amount(
                            &mut app.combat_texts,
                            location,
                            crate::combat_text::HEAL_MANA,
                            50,
                            false,
                            false,
                            size,
                            1.0,
                            pickup_net_mode,
                            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        );
                        if p.mana > p.mana_max {
                            p.mana = p.mana_max;
                        }
                    }
                    items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                    i += 1;
                    continue;
                }
                if registry::is_coin(kind) {
                    // S1-P-i50 — the coin routing: `Player.GetItem`'s isACoin
                    // arm (`Player.cs:39729-39733`) fills the coin slots 50-53
                    // first (occupied merges ascending, then empty fills
                    // DESCENDING — the `num = 54` reverse scan `:39776-39783`),
                    // then the grid 0..49 occupied merges (`:39742-39753`), then
                    // the grid empty fills descending. Coins have `useStyle 1`
                    // but the `!isACoin` gate (`:39754`) skips their
                    // hotbar-first empty pass. The stacks are the 1:1 storage;
                    // the `App.coins` purse stays a mirror for the
                    // shop/death/save lanes (the recorded deviation, ANALYSIS
                    // S1-P-i50).
                    //
                    // The `GetPickedUpByMonsters_Money` revenge suck runs in
                    // the item-physics half (`WorldItem.UpdateItem`
                    // `:417-420`), AFTER `Player.GrabItems` (`Main.cs:18036`
                    // UpdatePlayers precedes `:18061` UpdateItems), so an
                    // overlapping coin is taken by the player here and never
                    // reaches the monster arm.
                    let drop = items[i].clone();
                    let mut remaining = drop.count;
                    let cap = registry::max_stack(kind);
                    // The purse mirror credits what the INVENTORY stacks take
                    // (the vault remainder is banked, not spendable).
                    let purse_before = remaining;
                    {
                        // The carry view in C# `Player.inventory` index order
                        // (grid 0..50, coin rows 50..54; the ammo rows 54..58
                        // are never touched — coins are `notAmmo`, so
                        // `FitsAmmoSlot` is false and both `GetItem` scans
                        // stop at 54). S1-P-i50 retry: `DoCoins` runs
                        // IMMEDIATELY per fill (`Player.cs:39893`/`:39909`/
                        // `:39959`), NOT as a post-sweep - a conversion can
                        // merge-and-air a coin row the later empty pass then
                        // refills, so the deferred sweep changed slot
                        // placement. The conversion is RNG-free; the chime
                        // fires per accepted slot BEFORE the fill (`:39491`/
                        // `:39559`, S1-P-i43's faithful-cue decision), on the
                        // `UpdatePlayers` stream (the GrabItems caller).
                        let mut slots =
                            crate::item::carry_slots_mut(inventory, coin_rows, None);
                        let n = slots.len(); // INV + COINS = 54
                        // Occupied pass, C# `i = -4..50` (`num2 = -4`,
                        // `:39742-39753`): coin rows 50-53 first, then the
                        // grid 0-49, ascending.
                        for i in (crate::item::INV..n).chain(0..crate::item::INV) {
                            if remaining == 0 {
                                break;
                            }
                            let s = &mut *slots[i];
                            if s.count > 0
                                && s.kind == kind
                                && s.prefix == drop.prefix
                                && s.count < cap
                            {
                                let room = cap - s.count;
                                audio.play_pickup_sound(
                                    true,
                                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                                ); // `:39491` — before the fill
                                if remaining <= room {
                                    let moved = remaining;
                                    s.count += remaining;
                                    remaining = 0;
                                    // `GetItem_FillIntoOccupiedSlot`'s
                                    // `!settings.NoText` (`Player.cs:39887-
                                    // 39890`), BEFORE `DoCoins`.
                                    spawn_pickup_popup(
                                        &mut app.popup_texts,
                                        &app.lookups,
                                        show_item_text,
                                        bottom_world,
                                        crate::popup_text::Context::RegularItemPickup,
                                        kind,
                                        drop.prefix,
                                        moved,
                                        [pc.x, pc.y],
                                    );
                                    crate::item::do_coins_fav(&mut slots, i, Some(&mut app.favorite_slots)); // `:39893`
                                    // `AchievementsHelper.NotifyItemPickup(this, returnItem)`
                                    // (`Player.cs:39895`) — unconditional, coins included.
                                    if let Some(_done) = app
                                        .achievements
                                        .notify(achievements::CondKind::ItemPickup(kind))
                                    {
                                        log::info!("achievement completed");
                                    }
                                    break;
                                }
                                let moved = room;
                                s.count = cap;
                                remaining -= room;
                                // `AchievementsHelper.NotifyItemPickup(this, returnItem, moved)`
                                // (`Player.cs:39900`) — before the popup/DoCoins.
                                if let Some(_done) = app
                                    .achievements
                                    .notify(achievements::CondKind::ItemPickup(kind))
                                {
                                    log::info!("achievement completed");
                                }
                                // The partial fill's popup (`:39902-39905`).
                                spawn_pickup_popup(
                                    &mut app.popup_texts,
                                    &app.lookups,
                                    show_item_text,
                                    bottom_world,
                                    crate::popup_text::Context::RegularItemPickup,
                                    kind,
                                    drop.prefix,
                                    moved,
                                    [pc.x, pc.y],
                                );
                                crate::item::do_coins_fav(&mut slots, i, Some(&mut app.favorite_slots)); // `:39909`
                            }
                        }
                        // Empty pass, C# `i = 53..0` DESCENDING (the
                        // non-favorited reverse scan `:39776-39783`; the
                        // `!isACoin` gate `:39754` skips the coin hotbar-first
                        // empty pass; world drops are never favorited).
                        for i in (0..n).rev() {
                            if remaining == 0 {
                                break;
                            }
                            if slots[i].count == 0 {
                                audio.play_pickup_sound(
                                    true,
                                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                                ); // `:39559`
                                let moved = remaining;
                                *slots[i] = crate::item::ItemSlot {
                                    kind,
                                    name: registry::name(kind),
                                    count: remaining,
                                    prefix: drop.prefix,
                                };
                                remaining = 0;
                                // `GetItem_FillEmptyInventorySlot`'s popup
                                // (`Player.cs:39953-39956`), BEFORE `DoCoins`.
                                spawn_pickup_popup(
                                    &mut app.popup_texts,
                                    &app.lookups,
                                    show_item_text,
                                    bottom_world,
                                    crate::popup_text::Context::RegularItemPickup,
                                    kind,
                                    drop.prefix,
                                    moved,
                                    [pc.x, pc.y],
                                );
                                crate::item::do_coins_fav(&mut slots, i, Some(&mut app.favorite_slots)); // `:39959`
                                // `AchievementsHelper.NotifyItemPickup(this, returnItem)`
                                // (`Player.cs:39961`) — unconditional, coins included.
                                if let Some(_done) = app
                                    .achievements
                                    .notify(achievements::CondKind::ItemPickup(kind))
                                {
                                    log::info!("achievement completed");
                                }
                            }
                        }
                    }
                    let into_inventory = purse_before - remaining;
                    if into_inventory > 0 {
                        *coins = (*coins)
                            .saturating_add(registry::coin_value(kind) * into_inventory as u64);
                    }
                    // The vault last resort (`Player.cs:39784-39787`,
                    // `PickupItemFromWorld`'s `CanGoIntoVoidVault: true`,
                    // `GetItemSettings.cs:13`) — coins included; the fills
                    // chime per accepted slot INSIDE the helper (`:39834`/
                    // `:39924`, S1-P-i43) on the `UpdatePlayers` stream.
                    if remaining > 0 && vault_enabled && crate::bank::can_void_vault_accept(kind)
                    {
                        let mut carry =
                            crate::item::carry_slots_mut(inventory, coin_rows, None);
                        let taken = crate::bank::void_vault_take(
                            &mut player.as_mut().unwrap().banks[3],
                            kind,
                            drop.prefix,
                            remaining,
                            cap,
                            true,
                            Some(&mut carry),
                            audio,
                            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                            Some(&mut app.favorite_slots),
                        );
                        // `GetItem_FillIntoOccupiedSlot_VoidBag` /
                        // `GetItem_FillEmptyInventorySlot_VoidBag`'s
                        // `ItemPickupToVoidContainer` popup (`:39840-39855`).
                        // The vault fills merge in the pool to one popup whose
                        // stack is the total moved (`taken`).
                        spawn_pickup_popup(
                            &mut app.popup_texts,
                            &app.lookups,
                            show_item_text,
                            bottom_world,
                            crate::popup_text::Context::ItemPickupToVoidContainer,
                            kind,
                            drop.prefix,
                            taken,
                            [pc.x, pc.y],
                        );
                        // `AchievementsHelper.NotifyItemPickup` per accepted
                        // void-bag fill (`Player.cs:39844`/`:39850`/`:39936`).
                        if taken > 0 {
                            if let Some(_done) = app
                                .achievements
                                .notify(achievements::CondKind::ItemPickup(kind))
                            {
                                log::info!("achievement completed");
                            }
                        }
                        remaining -= taken;
                    }
                    if remaining == 0 {
                        items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                        i += 1;
                        continue;
                    }
                    // `PickupItem`'s `ReplaceWith(item)` (`Player.cs:
                    // 35440`) - the surplus stays a world drop.
                    items[i].count = remaining;
                    i += 1;
                    continue;
                }
                // `PickupItem`'s inventory arm (`:35438-35445`): `GetItem`
                // with `PickupItemFromWorld` (`GetItemSettings.cs:13` —
                // `CanGoIntoVoidVault`), the remainder `ReplaceWith`'d back
                // into the world drop. The deposit walk is the C#'s order:
                // ammo pre-pass → occupied forward → usable hotbar → empty
                // REVERSE → the void vault LAST (`Player.cs:39719-39789`).
                // S1-C-9: the inventory receives the `remaining` count
                // exactly once — the walk never re-adds a merged stack.
                let count = items[i].count;
                let prefix = items[i].prefix;
                let favorite = |idx: usize| app.favorite_slots.contains(&idx);
                let mut remaining = crate::item::deposit_pickup(
                    inventory,
                    ammo_rows,
                    kind,
                    prefix,
                    count,
                    favorite,
                    &mut |_idx, moved, _was_empty| {
                        // S1-E-21f — one chime per accepted slot
                        // (`:39491`/`:39559`, `FillAmmo` `:39274`/`:39321`),
                        // the Grab pitch draw on `UpdatePlayers`; the
                        // achievement notify rides each fill
                        // (`AchievementsHelper.NotifyItemPickup`, `:39505`).
                        audio.play_pickup_sound(
                            false,
                            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        );
                        // `Player.PickupItem` uses
                        // `GetItemSettings.PickupItemFromWorld`
                        // (`GetItemSettings.cs:13`): every accepted fill
                        // spawns `PopupText.NewText(RegularItemPickup,
                        // newItem, Center, moved, noStack: false, LongText:
                        // false)` (`:39671`/`:39685`/`:39704` ammo,
                        // `:39889`/`:39904`/`:39955` grid) — no
                        // `MakeNewAndShiny` on this settings row.
                        spawn_pickup_popup(
                            &mut app.popup_texts,
                            &app.lookups,
                            show_item_text,
                            bottom_world,
                            crate::popup_text::Context::RegularItemPickup,
                            kind,
                            prefix,
                            moved,
                            [pc.x, pc.y],
                        );
                        if let Some(_done) = app
                            .achievements
                            .notify(achievements::CondKind::ItemPickup(kind))
                        {
                            log::info!("achievement completed");
                        }
                    },
                );
                // `:39784-39787` — the vault is the LAST resort, after every
                // inventory pass failed (the old port routed it FIRST).
                // S1-P-i43 — the fills chime per accepted slot INSIDE the
                // helper (`Player.cs:39834`/`:39924`), `IsACoin ? 38 : 7`,
                // on the `UpdatePlayers` stream (the GrabItems caller).
                // W4-g56 void-chain item 3 (census): this auto-route IS the
                // C# `GetItem` void-bag arm — `IsVoidVaultEnabled` (the
                // per-tick `HasItem(4131)` refresh, `Player.cs:24550-24553`)
                // gates `vault_enabled`, `CanVoidVaultAccept` the kinds, and
                // `GetItem_VoidVault` (`:39791-39812`) fills occupied then
                // empty. Already landed (S1-P-i43/i47/i50); the e19
                // quicksell/shimmer co-lane keeps these calls untouched. The
                // `DoCoins(i)` inside the vault fills (`:39934`)
                // reads `this.inventory[i]`, NOT the vault array — a vanilla
                // quirk the port records as a deviation (bank.rs:51), not a
                // re-port. No new code: the arm is complete and claimed.
                if remaining > 0
                    && vault_enabled
                    && crate::bank::can_void_vault_accept(kind)
                {
                    let mut carry =
                        crate::item::carry_slots_mut(inventory, coin_rows, None);
                    let taken = crate::bank::void_vault_take(
                        &mut player.as_mut().unwrap().banks[3],
                        kind,
                        prefix,
                        remaining,
                        registry::max_stack(kind),
                        registry::is_coin(kind),
                        Some(&mut carry),
                        audio,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                        Some(&mut app.favorite_slots),
                    );
                    // The void-bag fills' `ItemPickupToVoidContainer` popup
                    // (`Player.cs:39840-39855`): the fills merge to one pool
                    // slot whose stack is the total moved (`taken`).
                    spawn_pickup_popup(
                        &mut app.popup_texts,
                        &app.lookups,
                        show_item_text,
                        bottom_world,
                        crate::popup_text::Context::ItemPickupToVoidContainer,
                        kind,
                        prefix,
                        taken,
                        [pc.x, pc.y],
                    );
                    // `AchievementsHelper.NotifyItemPickup` per accepted
                    // void-bag fill (`Player.cs:39844`/`:39850`/`:39936`).
                    if taken > 0 {
                        if let Some(_done) = app
                            .achievements
                            .notify(achievements::CondKind::ItemPickup(kind))
                        {
                            log::info!("achievement completed");
                        }
                    }
                    remaining -= taken;
                }
                if remaining == 0 {
                    items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                    i += 1;
                    continue;
                }
                // The surplus stays where it fell (`ReplaceWith(item)`).
                items[i].count = remaining;
                i += 1;
                continue;
            }
            if !crate::item::grab_rect_intersects(
                px,
                py,
                pw,
                ph,
                range,
                drop_pos,
            ) {
                i += 1;
                continue;
            }
            // `ItemSpace` + `CanPullItem` (`:35262-35266`): no room, no pull.
            // The coin-aware scan feeds the four coin rows so an `IsACoin`
            // drop is pullable with a full grid (`:39553-39563`).
            let vault = player.as_ref().unwrap();
            let status = crate::item::item_space_with_coins(
                inventory,
                &*ammo_rows,
                &*coin_rows,
                kind,
                items[i].prefix,
                |idx| app.favorite_slots.contains(&idx),
                if vault_enabled { Some(&vault.banks[3]) } else { None },
                |i| vault.vault_favorites[i],
            );
            if !status.can_take
                || (prevent_all_pickups && !IGNORES_ENCUMBERING_STONE.contains(&kind))
            {
                i += 1;
                continue;
            }
            // `:35267-35305` — the pull arms, shared with the client's local
            // pull (`apply_pull_arms`). The treasure magnet's RANGE row is
            // live via GrabFlags.
            let drop = &mut items[i];
            drop.shimmered = false;
            drop.being_grabbed = true;
            let held_magic = registry::get(inventory[app.selected].kind)
                .is_some_and(|d| d.magic);
            apply_pull_arms(
                drop,
                flags,
                held_magic,
                mana,
                mana_max,
                status.to_void_vault,
                pc,
                pvx,
            );
            i += 1;
        }
        // A10-0038 — a host instanced placeholder the local player just grabbed
        // stays as an air tombstone with its 54000-tick reservation: the C#
        // `timeItemSlotCannotBeReusedFor[whoAmI]` hold keeps the slot unusable
        // for other clients' instanced copies until expiry (`net_tick`).
        for slot in instanced_slots {
            let idx = slot as usize;
            if items
                .get(idx)
                .map_or(false, |it| it.kind == 0 || it.count == 0)
            {
                let mut tomb = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                tomb.instanced = true;
                items[idx] = tomb;
            }
        }
        // --- `WorldItem.UpdateItem`'s physics half -------------------------
        // The shimmered-repulsion scan runs PER-DROP below (the e19 KEEP
        // slice form per 379 - the C# scan (WorldItem.cs:790-847) runs inside
        // each drop's MoveInWorld on the LIVE velocities; the f47 whole-list
        // pre-pass is superseded).
        // C0568 — `TryCombiningIntoNearbyItems` reads each drop's
        // `playerIndexTheItemIsReservedFor` directly (`WorldItem.cs:167,413`);
        // materialize the slot -> reservation table once per tick instead of
        // allocating a Vec + n HashMap lookups on every drop. Neither `items`
        // slots nor `net_reserved` change during this loop (compaction/remap
        // happens after it).
        let mut reserved_for: Vec<u8> = Vec::with_capacity(items.len());
        for idx in 0..items.len() {
            reserved_for.push(match app.net_reserved.get(&(idx as i16)) {
                Some((who, _)) if *who != 255 => *who,
                _ => 255,
            });
        }
        let mut i = 0;
        while i < items.len() {
            // `Main.item` visits fixed slots in ascending order; `TurnToAir`
            // only clears a slot. Tombstoned (air / drained) entries keep
            // their index during the pass and are compacted once at the end.
            if items[i].kind == 0 || items[i].count == 0 {
                i += 1;
                continue;
            }
            // A10-0038 — host instanced-loot placeholder (`WorldItem.MakeInstanced`,
            // `WorldItem.cs:330-345`): the C# server slot is `TurnToAir`'d at once
            // and held only by `timeItemSlotCannotBeReusedFor`; the port keeps the
            // entry in `app.items` as the slot reservation and skips its physics
            // until the `net_reserved` 54000-tick hold expires (turned air in
            // `net_tick`) or the host grabs its own eligible copy (`Player.GrabItems`).
            if items[i].instanced {
                i += 1;
                continue;
            }
            let mut drop = items[i].clone();
            // W4-g15 lane 5 — the reservation gate
            // `playerIndexTheItemIsReservedFor != Main.myPlayer`
            // (`WorldItem.cs:534` UpdateShimmer / `:692` CheckLavaDeath /
            // `:159` TryCombining / `:602` Heroicis / `:414` monster arms /
            // `:652` DespawnIfMeetingConditions): a drop not reserved for the
            // local player neither shimmers nor burns/combines/despawns.
            // In SP every drop is local (`WorldItem.cs:139`); in MP the
            // `ItemOwner` encoding makes an ABSENT key / `who == 255` the C#
            // 255 (unreserved) state, which is NOT `Main.myPlayer` on a
            // host/client (A05-0068 — see `reserved_elsewhere`).
            let reserved_elsewhere =
                reserved_elsewhere(&app.net_reserved, app.local_id, i as i16, role_mode);
            let was_grabbed = drop.being_grabbed;
            // W4-g15 lane 5 — `TryFillBucket` (`WorldItem.cs:408-411`,
            // `:557-580`): an empty bucket (205) resting in the rain on a
            // wind-allowing wall at the surface fills into a water bucket
            // (206), keeping its stack. The C# runs it BEFORE UpdateShimmer
            // and MoveInWorld; the two draws (`Next(num3)`, `NextFloat`) ride
            // the `UpdateItems` stream. The gate reads the drop's pre-move
            // position (the C# checks before MoveInWorld).
            if !was_grabbed && drop.kind == 205 && !reserved_elsewhere {
                // The kind swaps to 206 in place; the stack is kept. The drop
                // continues through the rest of the update as a water bucket
                // (the C# mutates `this.inner` in place).
                try_fill_bucket(
                    app.rngs.stream(crate::app::RngKey::UpdateItems),
                    &mut drop,
                    world,
                    raining,
                    max_raining,
                    has_world_surface,
                    remix_world,
                    day_rate,
                );
            }
            // `WorldItem.cs:464-490` — `UpdateShimmer`'s shimmered sparkle runs
            // INSIDE UpdateShimmer (`:403`, `:412`) BEFORE the `:527-554` ramp
            // and BEFORE `TryCombiningIntoNearbyItems` (`:413`) / the monster
            // arms (`:414-421`), same slot order on the `UpdateItems` stream.
            if !was_grabbed && drop.shimmered {
                let mut s = crate::item_dust::DustSink {
                    rng: app.rngs.stream(crate::app::RngKey::UpdateItems),
                    dust: &mut app.dust,
                    world,
                    ctx: &dust_ctx,
                    audio: &mut *audio,
                    gore: &mut app.gore,
                };
                crate::item_dust::shimmered_sparkle(&mut s, &drop);
            }
            // `WorldItem.UpdateItem` (`WorldItem.cs:406-422`): UpdateShimmer
            // (`:412`) precedes TryCombiningIntoNearbyItems (`:413`), the
            // monster arms (`:414-421`) and MoveInWorld (`:422`). The 0.9
            // `GetShimmered` transform arm applies its in-place state inline
            // (item.rs `update_shimmer`) and its `ShimmerEffect` draws ride
            // this slot's position (below), before combine/monster/move.
            let grab_delay_pre = drop.grab_delay_time;
            let (shimmered_pre, shimmer_time_pre, pos_pre) =
                (drop.shimmered, drop.shimmer_time, drop.pos);
            let move_state = drop.shimmer_phase(world, step, !reserved_elsewhere);
            if !was_grabbed && move_state.is_some() {
                // `WorldItem.UpdateShimmer`'s shimmered glow (`WorldItem.cs:491`).
                if let Some((x, y, rgb)) = crate::entity_lights::shimmer_light(
                    shimmered_pre,
                    shimmer_time_pre,
                    pos_pre,
                    crate::item::SIZE,
                ) {
                    app.entity_lights.add(x, y, rgb);
                }
                // A05-0071 / `WorldItem.cs:1729-1751,1881-1884`: the CommonCoin
                // arm (`stack *= multiplier`, `AddCoinLuck`, 146 kind 1,
                // `type = 0; stack = 0`) runs INSIDE the inline `GetShimmered`
                // call (`:543`), so the air drop skips combine, the monster
                // money-suck (`:417-420`), MoveInWorld and the visual arms.
                let mut coin_merge = false;
                if drop.shimmer_effects_due() && !drop.shimmered {
                    if let Some(multiplier) = crate::shimmer::coin_merge_multiplier(drop.kind) {
                        coin_merge = true;
                        // `:1739-1744` — platinum floors the stack to 1 first;
                        // copper has no switch case (×1).
                        let stack = if multiplier == 1_000_000 {
                            drop.count.min(1)
                        } else {
                            drop.count
                        };
                        let merged = stack.saturating_mul(multiplier);
                        let center = drop.center();
                        // `:1747` — `Main.player[Main.myPlayer].AddCoinLuck(Center, stack)`.
                        if let Some(p) = player.as_mut() {
                            p.add_coin_luck((center.x, center.y), merged as i32);
                        }
                        // `:1748` — `NetMessage.SendData(146, -1, -1, null, 1,
                        // Center.X, Center.Y, stack)`.
                        if role_mode == 2 {
                            if let NetRole::Host(server) = &app.net {
                                server.broadcast(&crate::net::S2c::ShimmerAction(
                                    crate::net::ShimmerAction::CoinLuck {
                                        x: center.x,
                                        y: center.y,
                                        amount: merged as i32,
                                    },
                                ));
                            }
                        }
                    }
                }
                // `WorldItem.cs:540-544` -> `GetShimmered` (`:1723-1885`) ->
                // `ShimmerEffect(Center)` (`:1878`): the inline-transformed drop
                // (`shimmer_pending && shimmered`) and the inline CoinMerge arm
                // emit their Item176 cue + 20 type-309 dust draws HERE, on the
                // `UpdateItems` stream in slot order, before combine/monster/
                // move. A netMode 2 host sends 146 kind 0 and returns without
                // the local sound/dust/RNG (`:1695-1699`, A05-0069). The
                // RNG-free `NotifyProgressionEvent(27)` rides the post-tick
                // pass; the non-Transform non-coin arms (decraft / releases)
                // keep the app-wholesale post-loop apply
                // (`shimmer::apply_due_transforms`).
                if drop.shimmer_effects_due() && (drop.shimmered || coin_merge) {
                    let center = drop.center();
                    if role_mode == 2 {
                        if let NetRole::Host(server) = &app.net {
                            server.broadcast(&crate::net::S2c::ShimmerAction(
                                crate::net::ShimmerAction::Effect {
                                    x: center.x,
                                    y: center.y,
                                },
                            ));
                        }
                    } else {
                        let sh_idx = crate::soundid::SOUND_STYLES
                            .iter()
                            .position(|s| s.name == "Item176")
                            .expect("Item176 is in the generated style table")
                            as u16;
                        let sx = center.x as i32 as f32;
                        let sy = center.y as i32 as f32;
                        let rng = app.rngs.stream(crate::app::RngKey::UpdateItems);
                        let _ = audio.play_use_sound(sh_idx, sx, sy, 0.0, rng);
                        let rng = app.rngs.stream(crate::app::RngKey::UpdateItems);
                        for _ in 0..20 {
                            let di = app.dust.new_dust(
                                rng,
                                &dust_ctx,
                                world,
                                center,
                                1,
                                1,
                                309,
                                0.0,
                                0.0,
                                0,
                                tr_core::particles::Color::default(),
                                1.0,
                            );
                            let d = app.dust.slot_mut(di);
                            d.scale *= 1.2;
                            d.color = match rng.next_max(6) {
                                0 => tr_core::particles::Color {
                                    r: 255,
                                    g: 255,
                                    b: 210,
                                    a: 255,
                                },
                                1 => tr_core::particles::Color {
                                    r: 190,
                                    g: 245,
                                    b: 255,
                                    a: 255,
                                },
                                2 => tr_core::particles::Color {
                                    r: 255,
                                    g: 150,
                                    b: 255,
                                    a: 255,
                                },
                                _ => tr_core::particles::Color {
                                    r: 190,
                                    g: 175,
                                    b: 255,
                                    a: 255,
                                },
                            };
                        }
                    }
                    shimmer_progression_due += 1;
                }
                if coin_merge {
                    // `:1881-1884` — `stack == 0` -> `TurnToAir()`.
                    items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                    i += 1;
                    continue;
                }
                // `WorldItem.cs:413` — `TryCombiningIntoNearbyItems` right after
                // UpdateShimmer and BEFORE the monster arms (`:414-421`) and
                // MoveInWorld (`:422`): the lerp targets and the 30 px window
                // read the pre-move positions/velocities, and a drained source
                // is air before its own update this tick.
                items[i] = drop;
                let _ = crate::item::ItemDrop::combine_nearby(
                    items,
                    i,
                    reserved_elsewhere,
                    &reserved_for,
                );
                drop = items[i].clone();
            }
            // W4-g15 lane 5 — `GetPickedUpByMonsters_Special`
            // (`WorldItem.cs:414-416`, `:1098-1128`): a dropped Copper
            // Helmet (89) / Copper Shortsword (3507) touching a convertible
            // hostile NPC while the Copper Town Slime is locked is consumed
            // and drives `NPC.TransformCopperSlime` (`NPC.cs:19208-19230`) on
            // the first matching slot: `unlockedSlimeCopperSpawn = true`,
            // `NetMessage.SendData(7)`, `nPC.Transform(684)`, then the
            // `TownSlimeTransform` particle (`UniqueInfoPiece = 1`,
            // `ParticleOrchestrator.cs:2410-2424` → `CopperSlimeEffect`).
            // The C# gate (`:414`) is `enemyGrabDelayTime == 0 &&
            // playerIndexTheItemIsReservedFor == Main.myPlayer`; the
            // reservation is `reserved_elsewhere`. The host/SP branch runs
            // the transform + particle inline on the `UpdateItems` stream
            // (`Main.cs:18059-18062`); a client only sends the `140` kind-1
            // request (`:19210-19212`). The unlock flag + the `7` re-push
            // ride the post-tick pass (the closure holds `world =
            // &app.world`); `copper_slime` carries the first-grant latch so
            // a second sword this tick sees the lock the C#'s in-loop flag
            // write would show.
            if !was_grabbed
                && (drop.kind == 89 || drop.kind == 3507)
                && !reserved_elsewhere
                && drop.enemy_grab_delay_time == 0
                && copper_slime.is_none()
                && !app.world.unlocked_slime_copper_spawn
            {
                if let Some(slot) = copper_slime_pickup(&app.npcs, &drop) {
                    copper_slime = Some(slot);
                    if net_mode != 1 {
                        if let Some(p) = player.as_ref() {
                            app.npcs[slot].transform_to_kind(
                                world,
                                p,
                                crate::npc::NpcKind::TownSlimeCopper,
                            );
                            // `NPC.TransformCopperSlime` (`NPC.cs:19222-19227`)
                            // reads `nPC.Center` AFTER the transform and
                            // broadcasts `TownSlimeTransform` with
                            // `UniqueInfoPiece = 1`; the synchronous
                            // `BroadcastParticleSpawn` runs on `Main.rand` =
                            // the `UpdateItems` swap here.
                            let (cx, cy) = app.npcs[slot].center();
                            crate::orch_dust_town::copper_slime_effect(
                                app.rngs.stream(crate::app::RngKey::UpdateItems),
                                &mut app.dust,
                                &dust_ctx,
                                world,
                                Vec2::new(cx, cy),
                                Vec2::ZERO,
                            );
                            // A09-0208 — `BroadcastParticleSpawn(TownSlimeTransform,
                            // { PositionInWorld = nPC.Center, UniqueInfoPiece = 1 })`
                            // (`NPC.cs:19222-19227`, `ParticleOrchestrator.cs:66-77`):
                            // the host relays the module to its clients (SP no-op;
                            // the local body above is this host's own copy).
                            let settings = crate::orchestrator_dust::OrchestraSettings {
                                position: Vec2::new(cx, cy),
                                movement: Vec2::ZERO,
                                info: 1,
                                invoker: app.local_id as u8,
                            };
                            crate::app::netmodules::net_send_particle_on(
                                &app.net,
                                crate::orch_dispatch::d54_kind::TOWN_SLIME_TRANSFORM,
                                &settings,
                            );
                        }
                    }
                    items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                    i += 1;
                    continue;
                }
            }
            // `MoveInWorld`'s repulsion scan (`WorldItem.cs:790-847`) runs at
            // the head of the movement half, AFTER `UpdateShimmer` (`:412`), the
            // combine (`:413`) and the monster arms (`:414-421`) — it runs
            // below, so a drop whose 0.9 shimmer trigger fired this tick
            // (`shimmered` applied inline) is scanned on the trigger tick like
            // the C#.
            // S1-P-i50 — `GetPickedUpByMonsters_Money`
            // (`WorldItem.cs:417-420`, `:1130-1219`): EXPERT-ONLY
            // (`Main.expertMode && IsACoin`), a nearby hostile NPC
            // (`lifeMax > 5`, not friendly/immortal/dontTakeDamage/
            // statue-spawned, not `NPCID.Sets.CantTakeLunchMoney`,
            // `:1136`) whose hitbox intersects the drop's sucks 50-75% of
            // the stack into `extraValue` while the CARRIER's
            // `extraValue < value && extraValue + value < 999000000`
            // (`realLife` redirect, `:1155-1167`). The C# runs the arm in
            // `UpdateItem`'s `!beingGrabbed` branch (`:406-421`), AFTER
            // `Player.GrabItems` (`Main.cs:18036` UpdatePlayers precedes
            // `:18061` UpdateItems), so a coin overlapping the player was
            // already picked up in the grab pass. The reservation gate is
            // `playerIndexTheItemIsReservedFor == Main.myPlayer`
            // (`reserved_elsewhere`) and the enemy-delay clock:
            // `enemyGrabDelayTime == 0`.
            if !was_grabbed
                && expert_mode
                && !reserved_elsewhere
                && drop.enemy_grab_delay_time == 0
                && registry::is_coin(drop.kind)
            {
                let kind = drop.kind;
                // The C# walks Main.npc in index order and processes EVERY
                // intersecting NPC (no break, `:1133-1218`); the port's
                // compacted list keeps the same order.
                let (dx0, dy0) = (drop.pos.x as i32, drop.pos.y as i32);
                let dsz = crate::item::SIZE as i32;
                let mut n_idx = 0;
                while n_idx < app.npcs.len() && drop.count > 0 {
                    // `:1140,1154` — the C# recomputes the budget
                    // `num = this.stack * num2` from the CURRENT remaining
                    // stack each NPC (B3), so the gate below sees the
                    // post-share remainder.
                    let coin_copper = registry::coin_value(kind) * drop.count as u64;
                    let eligible = {
                        let n = &app.npcs[n_idx];
                        let (nw, nh) = n.size();
                        // `:1136`'s gate row + `:1171-1172`'s rectangle
                        // intersection (truncated int boxes).
                        n.max_hp > 5
                            && !n.friendly
                            && !n.immortal
                            && !n.dont_take_damage
                            && !n.spawned_from_statue
                            && !CANT_TAKE_LUNCH_MONEY.contains(&n.kind.cs_id())
                            && dx0 < (n.x as i32) + nw as i32
                            && dx0 + dsz > n.x as i32
                            && dy0 < (n.y as i32) + nh as i32
                            && dy0 + dsz > n.y as i32
                    };
                    if eligible {
                        // `:1155-1167` — the realLife redirect: the
                        // carrier's extraValue is the budget and the
                        // deposit target (`Npc::carrier_index`, the port's
                        // stable worm_id/seg_index link).
                        let target = crate::npc::Npc::carrier_index(&app.npcs, n_idx)
                            .unwrap_or(n_idx);
                        let extra = app.npcs[target].extra_value;
                        // `:1167` — the f32 compares, widened exactly.
                        if (extra as f32) < coin_copper as f32
                            && (extra as f32 + coin_copper as f32) < 999_000_000.0
                        {
                            // `num5 = Main.rand.Next(50, 76) * 0.01f` + the
                            // copper (71) `Next(51)` and silver (72)
                            // `Next(26)` extras, clamped at 1f;
                            // `num6 = (int)(stack * num5)` clamped 1..stack
                            // (`WorldItem.cs:1174-1195`). NO count==1
                            // short-circuit — a 1-stack draws the same pair.
                            // The draws ride the `UpdateItems` stream
                            // (`Main.cs:18059-18062`).
                            let rng = app.rngs.stream(crate::app::RngKey::UpdateItems);
                            let mut num5 = rng.next_range(50, 76) as f32 * 0.01;
                            if kind == 71 {
                                num5 += rng.next_max(51) as f32 * 0.01;
                            }
                            if kind == 72 {
                                num5 += rng.next_max(26) as f32 * 0.01;
                            }
                            num5 = num5.min(1.0);
                            let share =
                                ((drop.count as f32 * num5) as u32).clamp(1, drop.count);
                            let picked = registry::coin_value(kind) * share as u64;
                            // `nPC2.extraValue += num7` (`:1203`): the C# `int`
                            // field wraps like `wrapping_add`.
                            let total = app.npcs[target].extra_value.wrapping_add(picked as i32);
                            app.npcs[target].extra_value = total;
                            drop.count -= share;
                            // `:1204-1211` — `Main.netMode == 0` runs
                            // `moneyPing(position)` locally; otherwise the host
                            // sends `92` with the carrier slot (`number`), the
                            // picked copper value and the drop's top-left
                            // position (`position.X/Y`). The port's S2c leg
                            // carries the running TOTAL (netglue case 92
                            // assigns it and pings on the client).
                            if let NetRole::Host(server) = &app.net {
                                server.broadcast(&crate::net::S2c::NpcExtraValue(
                                    crate::net::NpcExtraValue {
                                        npc: target as i16,
                                        value: total,
                                        x: drop.pos.x,
                                        y: drop.pos.y,
                                    },
                                ));
                                // A09-0388 — Host & Play's own client receives
                                // the broadcast through the C# server loopback
                                // (`MessageBuffer.cs:3543-3546`): `moneyPing`
                                // runs BEFORE the total is assigned (the dust
                                // tier keys on the OLD `extra`) on the bare
                                // `Main.rand` stream (the client arm
                                // `S2c::NpcExtraValue` convention), then the
                                // host's `extraValue` already holds `total`.
                                audio.play_coin_ping(
                                    drop.pos.x,
                                    drop.pos.y,
                                    app.rngs.global(),
                                );
                                let dust_type = if extra >= 1_000_000 {
                                    247
                                } else if extra >= 10_000 {
                                    246
                                } else if extra >= 100 {
                                    245
                                } else {
                                    244
                                };
                                let dust_pos = Vec2::new(drop.pos.x - 1.0, drop.pos.y - 2.0);
                                for _ in 0..20 {
                                    let idx = {
                                        let rng = app.rngs.global();
                                        app.dust.new_dust(
                                            rng,
                                            &dust_ctx,
                                            world,
                                            dust_pos,
                                            10,
                                            14,
                                            dust_type,
                                            0.0,
                                            0.0,
                                            254,
                                            tr_core::particles::Color::default(),
                                            0.25,
                                        )
                                    };
                                    if idx != tr_core::particles::DUST_SENTINEL {
                                        app.dust.slot_mut(idx).velocity *= 0.2;
                                    }
                                }
                            } else {
                                // `NPC.moneyPing` (`NPC.cs:91316-91337`): the
                                // positioned case-38 cue, then the 20-dust burst
                                // (type ladder on the UPDATED `extraValue`,
                                // `pos - (1, 2)`, 10x14 box, alpha 254, scale
                                // 0.25, `velocity *= 0.2`) on the `UpdateItems`
                                // stream (each `Dust.NewDust` draws 6 values).
                                audio.play_coin_ping(
                                    drop.pos.x,
                                    drop.pos.y,
                                    app.rngs.stream(crate::app::RngKey::UpdateItems),
                                );
                                let dust_type = if total >= 1_000_000 {
                                    247
                                } else if total >= 10_000 {
                                    246
                                } else if total >= 100 {
                                    245
                                } else {
                                    244
                                };
                                let dust_pos = Vec2::new(drop.pos.x - 1.0, drop.pos.y - 2.0);
                                for _ in 0..20 {
                                    let idx = {
                                        let rng =
                                            app.rngs.stream(crate::app::RngKey::UpdateItems);
                                        app.dust.new_dust(
                                            rng,
                                            &dust_ctx,
                                            world,
                                            dust_pos,
                                            10,
                                            14,
                                            dust_type,
                                            0.0,
                                            0.0,
                                            254,
                                            tr_core::particles::Color::default(),
                                            0.25,
                                        )
                                    };
                                    if idx != tr_core::particles::DUST_SENTINEL {
                                        app.dust.slot_mut(idx).velocity *= 0.2;
                                    }
                                }
                            }
                        }
                    }
                    n_idx += 1;
                }
                if drop.count == 0 {
                    // `:1212-1215` — `TurnToAir` (then `SyncItem`).
                    items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                    i += 1;
                    continue;
                }
            }
            // `WorldItem.UpdateItem` (`WorldItem.cs:422-426`): MoveInWorld runs
            // after the monster arms (`:414-421`); the Heroicis grant below
            // reads the pre-decrement `grabDelayTime` captured at the top of
            // this slot (`:450-453` decrements at the end of UpdateItem).
            if let Some(mut phase) = move_state {
                if drop.shimmered {
                    // `MoveInWorld`'s repulsion scan (`WorldItem.cs:790-847`)
                    // runs at the head of the movement half; the pre-repulsion
                    // `wetVelocity` was already captured by `shimmer_phase`
                    // (`:388-394`).
                    let pre_repulsion_vel = drop.vel;
                    drop.repulsion_brake = crate::item::ItemDrop::repel_shimmered(items, i);
                    drop.vel.x = items[i].vel.x;
                    drop.repulsion_pre_vel = Some(pre_repulsion_vel);
                }
                drop.move_phase(world, &mut phase);
            }
            drop.tick_delays();
            drop.grab_delay_time = grab_delay_pre;
            // Doc-sweep lane 36 — the splash arms (`WorldItem.cs:886-954`
            // Doc-sweep lane 36 - the splash arms (`WorldItem.cs:886-954`
            // entry / `:965-1033` exit) run INSIDE MoveInWorld in the C#;
            // the port latches them in `update` and drains here, same tick,
            // same slot order, BEFORE the visual-effects draws (`:436` runs
            // after `:413`'s MoveInWorld). All draws ride `UpdateItems`.
            if drop.splash_due.is_some() {
                drop.splash(
                    &mut app.dust,
                    &splash_ctx,
                    world,
                    audio,
                    app.rngs.stream(crate::app::RngKey::UpdateItems),
                    splash_water_style,
                );
            }
            // W4-g15 — `DespawnIfMeetingConditions` (`WorldItem.cs:432`,
            // `:650-690`): the fallen-star daytime burn / the 4143 expiry /
            // the 3822 DD2 despawn, AFTER CheckInWorld and BEFORE the visual
            // effects. A fired burn airs the drop out (`TurnToAirAndSync`).
            // The whole method early-returns for a drop reserved for another
            // peer (`:652-655`), so the reservation gate shares the
            // lava/combine policy (`reserved_elsewhere`).
            if !was_grabbed {
                // `WorldItem.cs:423-426` — the Heroicis-set grant
                // (`TryGrantingMakeAWishSet`, `:600-620`) runs per-drop AFTER
                // MoveInWorld and BEFORE CheckLavaDeath / CheckInWorld /
                // DespawnIfMeetingConditions, so a coin that would burn, air
                // out or despawn this tick still grants. `TurnToAirAndSync`
                // clears slot i; each `SpawnShimmeredItem` takes the first free
                // slot (`PickAnItemSlotToSpawnItemOn`), so the pieces landing in
                // slots > i are updated by this same pass while the ones in
                // slots <= i wait for the next tick (`Main.cs:18307-18311`).
                if drop.kind == 74
                    && !reserved_elsewhere
                    && drop.wet
                    && drop.count == 1
                    && !drop.shimmer_wet
                    && drop.grab_delay_time > 0
                    && drop.grab_delay_player != 255
                    && closest_make_a_wish_zone_desert(&wish_players, drop.center())
                {
                    let center = drop.center();
                    let half = crate::item::SIZE * 0.5;
                    // `:607` — TurnToAirAndSync (the tombstone is compacted
                    // after the pass).
                    items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                    // `:608-613` — the five SpawnShimmeredItem pieces
                    // (`WorldItem.cs:633-648`, draw-free, spread
                    // `(0, +1, -2, +3, -4)`).
                    for (num, kind) in [5655u16, 5656, 5657, 5658, 5661].into_iter().enumerate() {
                        let vx = num as f32 * ((num % 2 * 2) as f32 - 1.0);
                        let mut piece = ItemDrop::new(
                            kind,
                            1,
                            0,
                            center.x - half,
                            center.y - half,
                            vx,
                            0.0,
                            0.0,
                        );
                        piece.shimmer_time = 1.0;
                        piece.shimmered = true;
                        piece.shimmer_wet = true;
                        piece.wet = true;
                        // First free slot (`PickAnItemSlotToSpawnItemOn`): a
                        // tombstone left this pass, else the next free slot at
                        // the tail (the 400-slot pool cap).
                        let free = items.iter().position(|d| d.kind == 0 || d.count == 0);
                        match free {
                            Some(slot) => items[slot] = piece,
                            None => {
                                push_world_drop(items, piece);
                            }
                        }
                    }
                    // `:614-617` — the HeroicisSetSpawnSound particle cue
                    // (the RainbowBoulder cue at the coin's centre).
                    audio.play_rainbow_boulder(center.x, center.y);
                    i += 1;
                    continue;
                }
                // `WorldItem.cs:427-430` — `if (base.lavaWet) this.CheckLavaDeath()`
                // runs AFTER MoveInWorld (the full-box `lava_wet` latch set by
                // the probe) and BEFORE CheckInWorld / DespawnIfMeetingConditions.
                // The check itself gates on the reservation and air (`:694-697`).
                if drop.lava_wet && !reserved_elsewhere {
                    if drop.kind == 267 {
                        // `:698-702`, `:710-765` — `VoodooDollLavaDeath` runs
                        // inline per slot: `TurnToAir`, the type-22 (Guide)
                        // sweep with `SpawnWOF(position)` at the TOP-LEFT
                        // `position` (`:732`), then the stack's remainder
                        // across `isLikeATownNPC` with `Main.rand.Next(list.Count)`
                        // on the `UpdateItems` stream. `SpawnWOF` is RNG-free
                        // and takes `app` wholesale, so it resolves after the
                        // items borrow drops; the kills + draws stay inline so
                        // later slots keep the C# RNG order.
                        let mut num = drop.count.max(1) as i32;
                        let mut flag = false;
                        for n_idx in 0..app.npcs.len() {
                            if app.npcs[n_idx].kind == crate::npc::NpcKind::Guide
                                && app.npcs[n_idx].hp > 0
                            {
                                app.npcs[n_idx].hp = 0;
                                // A05-0149 — `WorldItem.cs:724-729`:
                                // `if (IsNPCValidForBestiaryKillCredit())
                                // RegisterKill(npc)` before the strike.
                                if let Some(entry) = voodoo_kill_credit(&app.npcs[n_idx]) {
                                    voodoo_credits.push((entry.credit_id, entry.net_id));
                                }
                                num -= 1;
                                flag = true;
                                voodoo_wof.push(drop.pos);
                            }
                        }
                        if flag {
                            let mut list: Vec<usize> = app
                                .npcs
                                .iter()
                                .enumerate()
                                .filter(|(_, n)| n.hp > 0 && n.kind.is_town_npc_like())
                                .map(|(idx, _)| idx)
                                .collect();
                            while num > 0 && !list.is_empty() {
                                let pick = app
                                    .rngs
                                    .stream(crate::app::RngKey::UpdateItems)
                                    .next_max(list.len() as i32)
                                    as usize;
                                let j = list.remove(pick);
                                app.npcs[j].hp = 0;
                                // A05-0149 — `WorldItem.cs:757-762`: the same
                                // bestiary credit for the selected town NPC.
                                if let Some(entry) = voodoo_kill_credit(&app.npcs[j]) {
                                    voodoo_credits.push((entry.credit_id, entry.net_id));
                                }
                                num -= 1;
                            }
                        }
                        items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                        i += 1;
                        continue;
                    }
                    // `:703-707`: `inner.rare` (the PREFIX-shifted rarity,
                    // `Item.Prefix`, `Item.cs:587-613`) 0/-1 drops burn unless
                    // the item rides `ItemID.Sets.IsLavaImmuneRegardlessOfRarity`.
                    let lava_immune = LAVA_IMMUNE.contains(&drop.kind);
                    let rare = crate::prefix::prefixed_stats(drop.kind, drop.prefix)
                        .map_or(0, |s| s.rare);
                    if (rare == 0 || rare == -1) && !lava_immune {
                        // `TurnToAirAndSync` — the drop vanishes.
                        items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                        i += 1;
                        continue;
                    }
                }
                // W4-g15 lane 5 — `CheckInWorld` (`WorldItem.cs:431`, `:582-598`):
                // a drop whose position leaves the world (20-tile fluff) is
                // recovered to the spawn if it is a `RecoverableImportantItem`
                // (the boss bags, `ItemID.cs:1386` — the same 21-row set as
                // `BossBag`), else aired out (`TurnToAir` sets type = 0, so the
                // later `DespawnIfMeetingConditions` tests are false). C# order:
                // CheckLavaDeath -> CheckInWorld -> DespawnIfMeetingConditions.
                // The recover target is the world spawn in SP
                // (`Main.LocalPlayer.SpawnX < 0` when no bed is set; the port's
                // `bed_spawn` is the override).
                let ptx = (drop.pos.x as i32) >> 4;
                let pty = (drop.pos.y as i32) >> 4;
                let fluff = 20;
                let in_world = ptx >= fluff
                    && ptx < world.width - fluff
                    && pty >= fluff
                    && pty < world.height - fluff;
                if !in_world {
                    if crate::entity_lights::BOSS_BAG.contains(&drop.kind) {
                        // `:586-590` — the recover: `Center = spawn.ToWorldCoordinates()`
                        // (the +8/+8 cell centre), `velocity = Zero`. The SP
                        // target is the world spawn; a validated bed overrides.
                        // `CheckInWorld` `:582-598` — `((!instanced && Main.netMode != 0)
                        // || Main.LocalPlayer.SpawnX < 0) ? (Main.spawnTileX/Y) :
                        // (LocalPlayer.SpawnX/Y)`: any multiplayer session (host or
                        // client) recovers to the world spawn; the validated bed
                        // override applies only in singleplayer (netMode == 0).
                        // `bed_spawn` is the port's saved per-player spawn.
                        let (sx, sy) = match world.bed_spawn {
                            Some((bx, by))
                                if crate::bug_net::role_net_mode(&app.net) == 0
                                    && crate::world_sim::editing::bed_spawn_valid(world, bx, by)
                                        .is_ok() =>
                            {
                                (bx, by)
                            }
                            _ => (world.spawn_x, world.spawn_y),
                        };
                        let cx = sx as f32 * TILE_PX + 8.0;
                        let cy = sy as f32 * TILE_PX + 8.0;
                        drop.pos = Vec2::new(cx - crate::item::SIZE * 0.5, cy - crate::item::SIZE * 0.5);
                        drop.vel = Vec2::ZERO;
                    } else {
                        // `:594` — `TurnToAir`.
                        items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                        i += 1;
                        continue;
                    }
                }
                let burned = if reserved_elsewhere {
                    // `WorldItem.cs:652-655` — reserved for another player:
                    // the burns are skipped (the drop stays for its owner).
                    false
                } else {
                    let mut s = crate::item_dust::DustSink {
                        rng: app.rngs.stream(crate::app::RngKey::UpdateItems),
                        dust: &mut app.dust,
                        world,
                        ctx: &dust_ctx,
                        audio: &mut *audio,
                        gore: &mut app.gore,
                    };
                    // The C#'s three independent `if`s (`:656`/`:668`/`:676`);
                    // the kinds are mutually exclusive, so at most one fires.
                    let a = crate::item_dust::fallen_star_burn(&mut s, &drop, day_time, remix_world, was_grabbed);
                    let b = crate::item_dust::mana_cloak_star_expiry(&mut s, &drop);
                    let c = crate::item_dust::dd2_energy_despawn(&mut s, &drop, dd2_ongoing);
                    a || b || c
                };
                if burned {
                    items[i] = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
                    i += 1;
                    continue;
                }
            }
            // S1-E-5 — `WorldItem.UpdateItem_VisualEffects`'s rand/essScale
            // head (`WorldItem.cs:1206-1293`, `item_lights.rs`): the C# runs
            // it at `:436`, after the movement half, per live drop in
            // `Main.item` slot order, under the `UpdateItems` swap
            // (`Main.cs:18024`) — so the flicker draws ride this stream, in
            // this order. A collected drop was `TurnToAir`'d in the grab
            // pass above and never reaches here; the lava-burned drops are
            // the same. The RNG-free arms stay in the frame feed
            // (`entity_lights::item_light`).
            //
            // W4-g15 — the 116 meteorite arm is now ported (it was deferred
            // here): its flicker + 1/250 dust gate ride `item_dust`. The 501
            // pixie-dust arm is dust-only. The 75 / boss-bag `% 12` sparkles
            // follow the (RNG-free) light halves.
            let ess = app.ess_scale;
            if drop.kind == 116 {
                let light = {
                    let mut s = crate::item_dust::DustSink {
                        rng: app.rngs.stream(crate::app::RngKey::UpdateItems),
                        dust: &mut app.dust,
                        world,
                        ctx: &dust_ctx,
                        audio: &mut *audio,
                        gore: &mut app.gore,
                    };
                    crate::item_dust::meteorite_visual(&mut s, &drop)
                };
                if let Some((x, y, rgb)) = light {
                    app.entity_lights.add(x, y, rgb);
                }
            } else if let Some((x, y, rgb)) = crate::item_lights::rand_light(
                drop.kind,
                drop.pos,
                crate::item::SIZE,
                ess,
                app.rngs.stream(crate::app::RngKey::UpdateItems),
            ) {
                app.entity_lights.add(x, y, rgb);
            }
            if drop.kind == 501 {
                let mut s = crate::item_dust::DustSink {
                    rng: app.rngs.stream(crate::app::RngKey::UpdateItems),
                    dust: &mut app.dust,
                    world,
                    ctx: &dust_ctx,
                    audio: &mut *audio,
                    gore: &mut app.gore,
                };
                crate::item_dust::pixie_dust_visual(&mut s, &drop);
            }
            if drop.kind == 75 || crate::entity_lights::BOSS_BAG.contains(&drop.kind) {
                let mut s = crate::item_dust::DustSink {
                    rng: app.rngs.stream(crate::app::RngKey::UpdateItems),
                    dust: &mut app.dust,
                    world,
                    ctx: &dust_ctx,
                    audio: &mut *audio,
                    gore: &mut app.gore,
                };
                crate::item_dust::fallen_star_sparkle(&mut s, &drop);
                crate::item_dust::boss_bag_sparkle(&mut s, &drop);
            }
            // W4-g15 — `WorldItem.cs:437-440`: the `timeSinceItemSpawned` tick
            // runs AFTER `UpdateItem_VisualEffects` (`:436`), so the sparkle /
            // expiry gates above read the pre-increment value this tick.
            drop.tick_age();
            // `WorldItem.UpdateShimmer`'s 0.9 trigger (`WorldItem.cs:540-544`):
            // the transform arm's in-place state already applied inline in
            // `update_shimmer`; the remaining app side effects (the
            // `ShimmerEffect` dust/sound and the app-side arms) run after the
            // step's items borrow is released.
            // The inline-transformed drops already emitted their `ShimmerEffect`
            // in their own slot above (RNG draws done), and the CoinMerge arm is
            // applied inline too (A05-0071); only the remaining non-Transform
            // app-wholesale arms (decraft / releases / 4986 / 560) still need
            // the post-tick apply, and the RNG-free progression notify below.
            if drop.shimmer_effects_due() && !drop.shimmered {
                shimmer_due.push(i as u32);
            }
            items[i] = drop;
            // `TryCombiningIntoNearbyItems` already ran between the shimmer
            // phase and MoveInWorld above (`WorldItem.cs:413`).
            i += 1;
        }
        // `Main.item` visits fixed slots in ascending order and `TurnToAir`
        // only clears the slot; compact the tombstoned/air drops once here
        // preserving order (a mid-loop `swap_remove` moved the last drop into
        // the freed slot and re-processed it ahead of later drops).
        //
        // C0132 — the dense `Vec` index IS the host item slot (`net_reserved`
        // / `net_reserved_age` / `net_items` / `22 ItemOwner` keys; see
        // `push_world_drop`), so every compaction renumbers all later drops:
        // the slot-keyed net tables must be renumbered with them, or a
        // reservation lands on a foreign drop and the owner loses the item.
        if items.iter().any(|d| d.kind == 0 || d.count == 0) {
            let old_len = items.len();
            // A10-0038 — an `instanced` entry is the host's 54000-tick slot
            // reservation tombstone (`WorldItem.MakeInstanced`): keep it until
            // `net_tick` clears the hold and turns it into a plain air slot.
            let keep = |d: &ItemDrop| d.instanced || (d.kind != 0 && d.count != 0);
            if !shimmer_due.is_empty() {
                let removed: Vec<bool> = items.iter().map(|d| !keep(d)).collect();
                for idx in shimmer_due.iter_mut() {
                    let old = *idx as usize;
                    if old < removed.len() {
                        *idx -= removed[..old].iter().filter(|&&r| r).count() as u32;
                    }
                }
            }
            // old slot index -> new slot index (-1 = slot removed).
            let mut remap: Vec<i16> = Vec::with_capacity(old_len);
            let mut next = 0i16;
            for d in items.iter() {
                if keep(d) {
                    remap.push(next);
                    next += 1;
                } else {
                    remap.push(-1);
                }
            }
            items.retain(|d| d.instanced || (d.kind != 0 && d.count != 0));
            // Slot-keyed tables follow their drops to the new indices; entries
            // of removed slots are dropped. The host's `net_item_last` is
            // deliberately NOT remapped: the `21` diff keys on the same dense
            // indices and sees the moved drops as changed slots (21 for each
            // new index, 151 ItemDead for the vacated tail).
            let old_reserved = app.net_reserved.clone();
            remap_slot_keys(&mut app.net_reserved, &remap);
            remap_slot_keys(&mut app.net_reserved_age, &remap);
            remap_slot_keys(&mut app.net_items, &remap);
            // Keep the clients' `22 ItemOwner` reservations aligned with the
            // renumbered slots: announce every slot whose owner changed
            // (`reserved_for = 255` clears a vacated slot).
            if matches!(app.net, NetRole::Host(_)) {
                let new_len = items.len();
                for slot in 0..old_len.max(new_len) {
                    let slot_i16 = slot as i16;
                    let old_who = old_reserved
                        .get(&slot_i16)
                        .map(|&(who, _)| who)
                        .unwrap_or(255);
                    let new_entry = app.net_reserved.get(&slot_i16).copied();
                    let new_who = new_entry.map(|(who, _)| who).unwrap_or(255);
                    if old_who == new_who {
                        continue;
                    }
                    let live = items
                        .get(slot)
                        .filter(|it| it.kind != 0 && it.count != 0);
                    let (grab_delay_player, grab_delay, x, y) = match live {
                        Some(it) => (
                            it.grab_delay_player,
                            it.grab_delay_time.max(0) as u32,
                            it.pos.x,
                            it.pos.y,
                        ),
                        None => (0, 0, 0.0, 0.0),
                    };
                    if let NetRole::Host(server) = &app.net {
                        server.broadcast(&crate::net::S2c::ItemOwner(Box::new(
                            crate::net::ItemOwner {
                                slot: slot_i16,
                                reserved_for: new_who,
                                hold: new_entry.map(|(_, h)| h).unwrap_or(0),
                                grab_delay_player,
                                grab_delay,
                                x,
                                y,
                            },
                        )));
                    }
                }
            }
        }
    });
    app.item_step.cap_backlog();
    // A09-0199 — Host & Play's local nebula pickup replay
    // (`Player.cs:35383-35390` → server `MessageBuffer.cs:3747-3756` relays
    // `102`; the host's own client half `:3758-3802` = `apply_nebula_levelup`):
    // broadcast for the peers, then run the same 102 fan locally so the host's
    // player levels and nearby teammates' trails draw.
    for (buff_kind, x, y) in nebula_due {
        let relayed = crate::net::NebulaLevelupRequest {
            player_id: app.local_id as u8,
            buff_type: buff_kind as u16,
            x,
            y,
        };
        if let NetRole::Host(server) = &app.net {
            server.broadcast(&crate::net::S2c::NebulaLevelupRequest(relayed));
        }
        app.apply_nebula_levelup(&relayed);
    }
    // W4-g15 lane 5 — `NPC.TransformCopperSlime`'s unlock + `7 WorldData`
    // re-push (`NPC.cs:19210-19221`): the host/SP half sets the world flag
    // here (the closure holds the `world` borrow) and broadcasts the `7`
    // header; a client only sends the `140` kind-1 request (`:19210-19212`)
    // and waits for the host's `7`/transform update. The transform (684) and
    // the `TownSlimeTransform` particle ran inline in the host/SP branch.
    if let Some(slot) = copper_slime {
        if net_mode == 1 {
            app.send_town_slime_transform(slot, 1);
        } else {
            app.world.unlocked_slime_copper_spawn = true;
            app.net_world_repush();
        }
    }
    // A05-0149 — the queued voodoo bestiary credits (`WorldItem.cs:724-730`,
    // `:757-762`), the same RegisterKill + broadcast + 100 % tail the normal
    // dead batch runs (`npcs.rs`). RNG-free, before the WOF spawns.
    for (credit_id, net_id) in voodoo_credits {
        app.bestiary.kills.register_kill(credit_id);
        app.broadcast_bestiary_kill(net_id, app.bestiary.kills.get_kill_count(credit_id));
        let _ = app.try_grant_bestiary_100_net();
    }
    // `NPC.SpawnWOF(position)` for each type-22 NPC struck by a burning doll
    // (the kill half + its `UpdateItems` draws ran inline at the slot; the WOF
    // spawn takes the `UpdateItems` stream for busy `NewNPC`'s getGoodWorld
    // `Next(3)`, A03-0057).
    for pos in voodoo_wof {
        crate::world_sim::npcs::spawn_wof_at(app, pos, Some(crate::app::RngKey::UpdateItems));
    }
    // The shimmer transforms apply in the list order (the C#'s single-item
    // `GetShimmered` per tick; a step fires at most one per drop). They run
    // AFTER the physics pass; the Heroicis-set grant already ran per-drop
    // inside that pass at its C# position (`WorldItem.cs:423-426`, before
    // CheckLavaDeath / CheckInWorld / DespawnIfMeetingConditions).
    crate::shimmer::apply_due_transforms(app, &shimmer_due);
    // `WorldItem.GetShimmered`'s `AchievementsHelper.NotifyProgressionEvent(27)`
    // (`WorldItem.cs:1880`) for the inline-transformed drops whose
    // `ShimmerEffect` drew in slot order inside the pass (RNG-free notify).
    for _ in 0..shimmer_progression_due {
        let _ = app.notify_progression_net(27);
    }
    // The deferred `WorldItem.cs:450-453` decrement: one tick off every live
    // drop's grab delay, AFTER the grant read the pre-decrement value
    // (`:602`). Removed drops are already gone; the freshly spawned
    // shimmered pieces start at 0, so the clamp is a no-op for them.
    for drop in app.items.iter_mut() {
        if drop.grab_delay_time > 0 {
            drop.grab_delay_time -= 1;
        }
    }
}

/// A05-0149 — `VoodooDollLavaDeath`'s bestiary kill credit
/// (`WorldItem.cs:724-729`, `:757-762`): `if (IsNPCValidForBestiaryKillCredit())
/// Main.BestiaryTracker.Kills.RegisterKill(npc)`. `None` for kinds that never
/// credit (Slimer 121, non-boss EoW segments) or have no entry.
fn voodoo_kill_credit(
    npc: &crate::npc::Npc,
) -> Option<&'static crate::bestiary::BestiaryEntryDef> {
    if !crate::banners::is_npc_valid_for_bestiary_kill_credit(npc.kind.cs_id() as i32, npc.boss) {
        return None;
    }
    crate::bestiary::try_entry_for_npc(npc.kind, npc.slime)
}

/// A05-0148 — one `Main.player[i]` row as `Player.FindClosest(position, width,
/// height)` (`Player.cs:4939-4967`) sees it.
#[derive(Clone, Copy)]
struct MakeAWishPlayer {
    /// C# player-slot order (local session player + synced peers).
    slot: u32,
    cx: f32,
    cy: f32,
    active: bool,
    dead: bool,
    zone_desert: bool,
}

/// A05-0148 — snapshot the roster for
/// [`closest_make_a_wish_zone_desert`]: the local session player carries
/// `scene_metrics.zone_desert` (the port's last-scan copy of
/// `Main.player[myPlayer].ZoneDesert`), each synced peer its `36
/// SyncPlayerZone` `zone2[5]` bit (`Player.ZoneDesert`).
fn make_a_wish_players(app: &App) -> Vec<MakeAWishPlayer> {
    let mut rows = Vec::new();
    if let Some(p) = app.player.as_ref() {
        let (cx, cy) = p.center();
        rows.push(MakeAWishPlayer {
            slot: app.local_id,
            cx,
            cy,
            active: true,
            dead: p.dead,
            zone_desert: app.scene_metrics.zone_desert,
        });
    }
    for (&id, peer) in app.remote_players.iter() {
        let (_, _, w, h) = peer.hitbox();
        rows.push(MakeAWishPlayer {
            slot: id,
            cx: peer.x + w as f32 * 0.5,
            cy: peer.y + h as f32 * 0.5,
            active: peer.active,
            dead: peer.dead,
            zone_desert: peer.zone.zone2.get(5),
        });
    }
    rows.sort_by_key(|r| r.slot);
    rows
}

/// A05-0148 — `Player.FindClosest(position, width, height)`
/// (`Player.cs:4939-4967`): the first active slot is the fallback, then every
/// `active && !dead` slot competes by Manhattan centre-to-centre distance
/// (strict `<`, so ties keep the lower slot). Then `Main.player[b].ZoneDesert`
/// (`WorldItem.cs:604-605`). No active slot at all (the port has no
/// `Main.player[0]` row then) refuses the grant.
fn closest_make_a_wish_zone_desert(rows: &[MakeAWishPlayer], center: Vec2) -> bool {
    let Some(first) = rows.iter().find(|r| r.active) else {
        return false;
    };
    let mut pick = first;
    let mut best = -1.0f32;
    for r in rows.iter().filter(|r| r.active && !r.dead) {
        let d = (r.cx - center.x).abs() + (r.cy - center.y).abs();
        if best == -1.0 || d < best {
            best = d;
            pick = r;
        }
    }
    pick.zone_desert
}

/// `WorldItem.TryGrantingMakeAWishSet` (`WorldItem.cs:600-620`, W4-g15
/// lane 5): a platinum coin (74) that is WET (water), a single stack, NOT
/// shimmer-wet, still grab-delayed for a NAMED player (`grabDelayTime > 0 &&
/// grabDelayPlayer != 255` — a player drop, not a tile drop), and whose
/// closest player stands in the DESERT, is consumed and spawns the five
/// Heroicis pieces (5655/5656/5657/5658/5661) as shimmered items, plus the
/// RainbowBoulder cue.
///
/// The live path runs this grant INLINE per drop inside `update_items`'s
/// physics loop at the C# position (`WorldItem.cs:423-426`, after
/// MoveInWorld and before CheckLavaDeath / CheckInWorld /
/// DespawnIfMeetingConditions), placing the pieces into the vacated slot and
/// the following slots so the later-slot pieces are updated by the same
/// `Main.item` pass (`Main.cs:18307-18311`). This standalone function is the
/// direct/test entry (same gate + spawn, pieces appended via the pool).
///
/// The gate `playerIndexTheItemIsReservedFor == Main.myPlayer` (`:602`) is
/// the port's `net_reserved` answer (a foreign reservation refuses). The
/// `Player.FindClosest` (`Player.cs:4939-4967`) scans the local session
/// player + the synced peers in slot order (see
/// [`closest_make_a_wish_zone_desert`]); `Main.player[b].ZoneDesert` is the
/// local player's last-scan `scene_metrics.zone_desert` or the peer's
/// `zone2[5]` bit (A05-0148).
///
/// `SpawnShimmeredItem` (`WorldItem.cs:633-648`): `Item.RequestNewItem` with
/// the explicit velocity `(itemNumber * (itemNumber % 2 * 2 - 1), 0)` — the
/// alternating ±itemNumber X spread (0, +1, -2, +3, -4 for the five) — and
/// the modifier sets `shimmerTime = 1; shimmered = true; shimmerWet = true;
/// wet = true`. The explicit-velocity arm draws NO scatter (`Item.cs:41930-
/// 41933`), and `prefix: 0` draws nothing (`Item.cs:505-508`) — the spawn is
/// DRAW-FREE, so the port's pinned triplet is skipped entirely.
///
/// The `grabDelayTime > 0` gate (`WorldItem.cs:602`) must read the value
/// BEFORE `UpdateItem`'s end-of-tick decrement (`:450-453`): `update_items`
/// snapshots `grab_delay_time` before `drop.update` and defers the decrement
/// until after the pass (c2792).
#[cfg(test)]
fn try_granting_make_a_wish_set(app: &mut App) {
    // A05-0148 — the desert zone belongs to the coin's CLOSEST active player
    // (`:604-605`); snapshot the roster once (it cannot change during the scan).
    let wish_players = make_a_wish_players(app);
    let n = app.items.len();
    let mut i = 0;
    while i < n {
        let Some(drop) = app.items.get(i) else {
            break;
        };
        if drop.kind != 74 {
            i += 1;
            continue;
        }
        // `:602` — the gate row. `wet` is the water flag (the C# `base.wet`),
        // `shimmerWet` the shimmer-liquid flag; a coin in shimmer is refused.
        let reserved_elsewhere = reserved_elsewhere(
            &app.net_reserved,
            app.local_id,
            i as i16,
            crate::bug_net::role_net_mode(&app.net),
        );
        if reserved_elsewhere
            || !drop.wet
            || drop.count != 1
            || drop.shimmer_wet
            || drop.grab_delay_time <= 0
            || drop.grab_delay_player == 255
        {
            i += 1;
            continue;
        }
        let center = drop.center();
        if !closest_make_a_wish_zone_desert(&wish_players, center) {
            i += 1;
            continue;
        }
        // `:607` — `TurnToAirAndSync`.
        app.items.swap_remove(i);
        // `:608-613` — the five pieces, `SpawnShimmeredItem(num++, type)`.
        for (num, kind) in [5655u16, 5656, 5657, 5658, 5661].into_iter().enumerate() {
            let vx = num as f32 * ((num % 2 * 2) as f32 - 1.0);
            let mut piece = ItemDrop::new(
                kind,
                1,
                0,
                center.x - crate::item::SIZE * 0.5,
                center.y - crate::item::SIZE * 0.5,
                vx,
                0.0,
                0.0,
            );
            // The `SpawnShimmeredItem` modifier (`:643-647`).
            piece.shimmer_time = 1.0;
            piece.shimmered = true;
            piece.shimmer_wet = true;
            piece.wet = true;
            push_world_drop(&mut app.items, piece);
        }
        // `:614-617` — the `HeroicisSetSpawnSound` particle broadcast is the
        // RainbowBoulder cue at the coin's centre (`ParticleOrchestrator.cs:
        // 897-900`); the port has no particle-orchestrator pass, the sound is
        // the whole observable effect.
        app.audio.play_rainbow_boulder(center.x, center.y);
        // The swap brought a new drop into slot i — re-check it (do not
        // advance). The appended pieces sit beyond the original length n.
    }
}

/// `WorldItem.TryFillBucket` (`WorldItem.cs:557-580`, W4-g15 lane 5): an
/// empty bucket (205) resting in the rain on a wind-allowing wall at the
/// surface fills into a water bucket (206), keeping its stack. The gate
/// (`:559`): the reservation (the caller passes it), `Main.raining`,
/// `Main.isThereAWorldSurface || Main.remixWorld`, and
/// `WorldGen.IsSurfaceForAtmospherics(position.ToTileCoordinates())`. The
/// cell (`:563-565`) is the drop's CENTRE tile, and its wall must ride
/// `WallID.Sets.AllowsWind`. The fill chance (`:567-572`): `num3 = 600`,
/// divided by `dayRate` when `0 < dayRate < 600`; then `Next(num3) == 0 &&
/// NextFloat() < maxRaining`. Both draws ride the `UpdateItems` stream (the
/// C# runs TryFillBucket inside UpdateItem under the `Main.cs:18024` swap).
/// The fill is `SetDefaults(206)` + the stack kept (`:574-576`) — the port
/// swaps the kind in place (the bucket's other stats are not modelled on a
/// drop, the kind is the whole observable identity).
#[allow(clippy::too_many_arguments)]
fn try_fill_bucket(
    rng: &mut UnifiedRandom,
    drop: &mut ItemDrop,
    world: &tr_core::world::World,
    raining: bool,
    max_raining: f32,
    has_world_surface: bool,
    remix_world: bool,
    day_rate: i32,
) {
    // `:559` — the gate row (the reservation is the caller's).
    if !raining || (!has_world_surface && !remix_world) {
        return;
    }
    // `WorldGen.IsSurfaceForAtmospherics` (`WorldGen.cs:10976-10987`): the
    // remix branch reads the rock layer + the maxTilesY-350 floor, else the
    // world surface. The position is the drop's top-left (`base.position`).
    let ptx = (drop.pos.x as i32) >> 4;
    let pty = (drop.pos.y as i32) >> 4;
    let surface = if remix_world {
        (pty as f64) > world.rock_layer && pty < world.height - 350
    } else {
        (pty as f64) <= world.world_surface
    };
    if !surface {
        return;
    }
    // `:563-565` — the CENTRE tile's wall must allow wind.
    let cx = (drop.center().x as i32) / 16;
    let cy = (drop.center().y as i32) / 16;
    let Some(tile) = world.tile(cx, cy) else {
        return;
    };
    if !tr_core::wind::wall_allows_wind(tile.wall) {
        return;
    }
    // `:567-572` — the two draws, in order, on the UpdateItems stream.
    let mut num3 = 600;
    if day_rate > 0 && day_rate < num3 {
        num3 /= day_rate;
    }
    if rng.next_max(num3) == 0 && rng.next_float() < max_raining {
        // `:574-576` — SetDefaults(206), the stack kept.
        drop.kind = 206;
    }
}

/// Spawns the drop left by a broken tile, with a small random pop like
/// `Item.NewItem` — `count` carries the C# stack (`Item.NewItem`'s `stack`
/// argument; the pot/pile/herb loot rolls spawn several items at once).
///
/// `rng` is the CALLER's stage stream (`Item.NewItem` draws `Main.rand` = the
/// active swap's stream, `Item.cs:41846-41963`) — shared by every pass, so
/// each caller feeds its own; no field lookups here (the drop list comes in
/// too, so the caller's stream borrow and the list stay disjoint).
/// `(tx, ty)` is the tile-cell spawn point: the C# rect overload
/// `Item.NewItem(..., tx*16, ty*16, 16, 16, ...)` centres at
/// `(tx*16+8, ty*16+8)` (`Item.cs:41841-41843`), so the 16x16 box lands at
/// `(tx*16, ty*16)` — no +1 bias (A05-0151).
pub(crate) fn spawn_item_drop(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    tx: i32,
    ty: i32,
) {
    let _ = spawn_item_drop_at(
        items,
        rng,
        kind,
        count,
        Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX),
        0.0,
    );
}

/// The carried-prefix tile-cell variant: `Item.NewItem(..., X, Y, 16, 16,
/// type, stack, ..., prefix)` with the prefix ALREADY decided — unlike
/// [`spawn_item_drop`] it runs NO natural `Prefix(-1)` roll. `prefix == 0` is
/// the rect overload's default (`Item.cs:41841`) and draws nothing
/// (`Item.cs:505-508` returns before `CanHavePrefixes`); the caller passes
/// the `Prefix(-4)` result for the `noPrefix ? -4 : 0` arm (`WorldGen.cs:
/// 63851`). All other `Item.NewItem` draws (the velocity pair) stay identical.
pub(crate) fn spawn_item_drop_with_prefix(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    tx: i32,
    ty: i32,
    prefix: u16,
) {
    // `Item.cs:41852-41855` — `stack <= 0` returns 400 BEFORE the seasonal
    // remap/`Prefix` draws (A05-0152).
    if count == 0 {
        return;
    }
    // `Item.cs:41860-41906` — the carried-prefix entry is still an
    // `Item.NewItem` head: remap BEFORE the velocity draws (`:41934-41943`).
    let kind = seasonal_remap(kind, rng);
    let _ = spawn_item_drop_at_with_prefix(
        items,
        rng,
        kind,
        count,
        Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX),
        0.0,
        prefix,
    );
}

/// The pixel-position variant of [`spawn_item_drop`] — the spawn points that
/// name a world position instead of a tile cell (`Item.RequestNewItem`'s
/// `center`, e.g. the extractinator's cursor drop,
/// `Player.DropItemFromExtractinator` `Player.cs:42081-42089`). `pos` is the
/// `WorldItem` CENTER (`Item.cs:41928 worldItem.Center = center`), so the
/// 16×16 box is placed at `pos - SIZE/2` exactly like
/// [`spawn_item_drop_centre`]. The draws keep the C# `Item.NewItem` order
/// (`Item.cs:41922` `item.Prefix(prefix)` → `:41934-41943` the two integer
/// velocity draws) — all on `rng`, the site's stage stream (`Item.Prefix`
/// reads `Main.rand` = the active swap, `Item.cs:522`).
pub(crate) fn spawn_item_drop_px(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    pos: Vec2,
) {
    spawn_item_drop_centre(items, rng, kind, count, pos);
}

/// `Item.NewItem(X, Y, Width, Height, type, 1, noBroadcast: false, prefix: -1,
/// ownership, velocity)` — the `Npc::wants_item_drop` drain's spawn
/// (audit 4 c7721): the aiStyle-87 stuff-cannon burst (`NPC.cs:45359`:
/// explicit velocity, `GrabDelayForAllPlayers`) and the Pal's reward
/// (`NPC.cs:43521`: no velocity, `None` ownership). `center` is the rect
/// overload's `(X + Width/2, Y + Height/2)` (`Item.cs:41841-41843`),
/// written to `WorldItem.Center` (`:41928`). `Prefix(-1)` rolls first
/// (`:41922`), then the explicit velocity (`:41930-41933`, no scatter
/// draws) or the default scatter pair (`:41934-41943`).
pub(crate) fn spawn_npc_item_drop(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    center: Vec2,
    velocity: Option<Vec2>,
    grab_delay_all: bool,
) {
    // `Item.cs:41860-41906` — the seasonal Heart 58 / Star 184 remap runs
    // BEFORE `Item.Prefix` (`:41922`).
    let kind = seasonal_remap(kind, rng);
    let prefix = crate::prefix::roll_prefix(kind, -1, rng);
    let pos = center - Vec2::splat(crate::item::SIZE * 0.5);
    let vel = velocity.unwrap_or_else(|| {
        let vel_x = rng.next_range(-30, 31) as f32 * 0.1;
        let vel_y = if crate::item::item_no_gravity(kind) {
            rng.next_range(-30, 31) as f32 * 0.1
        } else {
            rng.next_range(-40, -15) as f32 * 0.1
        };
        Vec2::new(vel_x, vel_y)
    });
    let mut drop = ItemDrop::new(kind, 1, prefix, pos.x, pos.y, vel.x, vel.y, 0.0);
    // `Item.cs:41944` — `timeSinceItemSpawned = OverflowProtectionTimeOffset`.
    drop.age_ticks = overflow_protection_offset(kind);
    // `WorldItem.cs:319-321` — `GrabDelayForAllPlayers`: grabDelayTime = 100,
    // grabDelayPlayer = 255 (the monster-grab clock is NOT armed, `:41949`).
    if grab_delay_all {
        drop.apply_grab_delay(crate::item::GRAB_DELAY_ALL);
    }
    push_world_drop(items, drop);
}

/// `ItemID.Sets.OverflowProtectionTimeOffset` (`ItemID.cs:357`) — the
/// `timeSinceItemSpawned` seed `Item.NewItem` writes at spawn
/// (`Item.cs:41944`). Kinds outside the set keep 0.
pub(crate) fn overflow_protection_offset(kind: u16) -> i32 {
    match kind {
        2 | 172 | 593 => 200,
        3 | 61 | 836 | 409 | 3271 | 3277 | 3339 | 3276 | 3272 | 3274 | 3275 | 3338 => 150,
        664 | 834 | 833 | 835 | 169 | 370 | 1246 | 408 | 176 | 3087 | 3066 => 100,
        424 | 1103 => 50,
        _ => 0,
    }
}

/// `Item.PickupReplacementTime` (`Item.cs:327`) — the `IsAPickup` arm of
/// `PickAnItemSlotToSpawnItemOn` only reuses a pickup slot once its
/// `timeSinceItemSpawned` exceeds this (`Item.cs:41979`).
const PICKUP_REPLACEMENT_TIME: i32 = 1200;

/// The C# `Main.item` fixed-array length (`Item.cs:41971`/`:42006`); slot
/// `400` is the emergency overflow slot (`Item.cs:41854`'s `return 400`).
const MAX_WORLD_DROPS: usize = 400;

/// `Item.SlotsRemainingBeforeEmergencyStackingInMultiplayer` (`Item.cs:329`):
/// a server (`netMode == 2`) reserves the last 40 slots for emergency stacking
/// in `PickAnItemSlotToSpawnItemOn` (`Item.cs:41985-42000`).
const SLOTS_REMAINING_BEFORE_EMERGENCY_STACKING: usize = 40;

/// The port's stand-in for `Item.PickAnItemSlotToSpawnItemOn`
/// (`Item.cs:41966-42027`) over the compacted drop `Vec`, parameterised by
/// `Main.netMode`. The `Vec` has no holes and no
/// `timeItemSlotCannotBeReusedFor` table (its only raiser,
/// `WorldItem.MakeInstanced`, is unported — a14-g25-2), so the first free slot
/// is `items.len()` and every cannot-reuse test reads 0. The C# arms in order:
/// 1. the first scan also records `num2`: the oldest `ItemID.Sets.IsAPickup`
///    drop older than `PICKUP_REPLACEMENT_TIME` (`:41979-41983`);
/// 2. on the server (`num4 = 400 - 40`) a free slot at index >= 360 yields to
///    that pickup candidate first (`:41990-41995`); the emergency-stacking arm
///    (`:41996-41999`) is unported (docs/ANALYSIS.md), so it falls through;
/// 3. the free slot (`:42001-42004`);
/// 4. at capacity the drop with the greatest `timeSinceItemSpawned`
///    (`:42005-42017`; the pass-3 `timeSince - cannotReuse` comparison
///    `:42018-42026` coincides with it while cannotReuse is 0);
/// 5. C# returns slot `400` (the overflow `Main.item[400]`) when every age is
///    0 (`:42014-42026`); the port returns `MAX_WORLD_DROPS` and stores it at
///    the 401st index instead of clobbering slot 0.
pub(crate) fn pick_drop_slot_to_spawn(items: &[ItemDrop], net_mode: u8) -> usize {
    let mut num = MAX_WORLD_DROPS;
    let mut num2 = None;
    let mut pickup_age = PICKUP_REPLACEMENT_TIME;
    for (i, d) in items.iter().take(MAX_WORLD_DROPS).enumerate() {
        if crate::item::is_a_pickup(d.kind) && d.age_ticks > pickup_age {
            pickup_age = d.age_ticks;
            num2 = Some(i);
        }
    }
    if items.len() < MAX_WORLD_DROPS {
        num = items.len();
    }
    let num4 = if net_mode == 2 {
        MAX_WORLD_DROPS - SLOTS_REMAINING_BEFORE_EMERGENCY_STACKING
    } else {
        MAX_WORLD_DROPS
    };
    if num >= num4 {
        if let Some(i) = num2 {
            return i;
        }
    }
    if num != MAX_WORLD_DROPS {
        return num;
    }
    let mut oldest_age = 0;
    let mut slot = MAX_WORLD_DROPS;
    for (i, d) in items.iter().take(MAX_WORLD_DROPS).enumerate() {
        if d.age_ticks > oldest_age {
            oldest_age = d.age_ticks;
            slot = i;
        }
    }
    slot
}

/// Single-player / pool-only entry: [`pick_drop_slot_to_spawn`] with
/// `netMode == 0` (no 40-slot reserve). `push_world_drop` carries no `App` to
/// read `Main.netMode` from; the host placement path passes mode 2 directly.
fn pick_drop_slot_to_replace(items: &[ItemDrop]) -> usize {
    pick_drop_slot_to_spawn(items, 0)
}

/// Push a new world drop into the 400-slot pool. At capacity the reused slot
/// follows [`pick_drop_slot_to_replace`] — replacing IN PLACE (the C# writes
/// `Main.item[num]` too), so every other drop keeps its `Vec` index, which is
/// also the port's item id (`net_reserved` / `ItemOwner` keys).
///
/// `pub(crate)`: the shimmer decraft/NPC-drain spawns (`shimmer.rs`'s
/// `SpawnShimmeredItem` / `apply_decraft`) also route through this pool so
/// their spawns never shift an index (`a20-s34-1`).
pub(crate) fn push_world_drop(items: &mut Vec<ItemDrop>, drop: ItemDrop) -> usize {
    if items.len() < MAX_WORLD_DROPS {
        items.push(drop);
        return items.len() - 1;
    }
    let slot = pick_drop_slot_to_replace(items);
    if slot == MAX_WORLD_DROPS {
        // `Item.cs:42001-42026`: C# keeps `num = 400` — the 401st overflow
        // slot `Main.item[400]` (`Item.cs:41971`) — instead of overwriting 0.
        if items.len() <= MAX_WORLD_DROPS {
            items.push(drop);
        } else {
            items[MAX_WORLD_DROPS] = drop;
        }
        return MAX_WORLD_DROPS;
    }
    items[slot] = drop;
    slot
}

/// The shared spawn body. `x_bias` is 0 for every caller since A05-0151: the
/// C# rect overload's centre `(x*16+8, y*16+8)` (`Item.cs:41841-41843`) puts
/// the 16x16 `WorldItem` box at `centre - SIZE/2 = (x*16, y*16)`, so both the
/// tile-cell and CENTRE entries land exactly on `pos - SIZE/2` (W4-g78).
fn spawn_item_drop_at(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    pos: Vec2,
    x_bias: f32,
) -> Option<usize> {
    // `Item.cs:41852-41855` — `if (stack <= 0) return 400;` runs BEFORE the
    // seasonal remap/`Prefix`/scatter, so a zero or negative stack spawns
    // nothing and draws nothing. (`spawn_player_drop` already mirrors this.)
    if count == 0 {
        return None;
    }
    // `Item.cs:41860-41906` — the seasonal Heart 58 / Star 184 remap runs
    // BEFORE `Item.Prefix` (`:41922`) and draws on the anniversary /
    // both-seasons arms.
    let kind = seasonal_remap(kind, rng);
    // `Item.NewItem`'s `prefix: -1` on the tile/pot loot calls
    // (`WorldGen.cs:54248+`): the natural roll. Non-prefixable kinds draw
    // nothing (`Prefix(-1)`'s `CanHavePrefixes` gate). `Item.Prefix` runs
    // BEFORE the velocity scatter (`Item.cs:41922` vs `:41941-41942`).
    let prefix = crate::prefix::roll_prefix(kind, -1, rng);
    spawn_item_drop_at_with_prefix(items, rng, kind, count, pos, x_bias, prefix)
}

/// The shared spawn body after the prefix is decided — the `Prefix` roll is
/// either the natural `-1` draw ([`spawn_item_drop_at`]) or the carried-value
/// entry points, which run the carried byte through `roll_prefix` like
/// `Item.Prefix(prefix)` (`Item.cs:41922`). Everything after the prefix — the
/// velocity pair and `timeSinceItemSpawned` — is identical.
fn spawn_item_drop_at_with_prefix(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    pos: Vec2,
    x_bias: f32,
    prefix: u16,
) -> Option<usize> {
    let drop = build_item_drop(rng, kind, count, pos, x_bias, prefix)?;
    Some(push_world_drop(items, drop))
}

/// `Item.NewItem`'s `WorldItem` construction after `Item.Prefix`: `None` when
/// `stack <= 0` (no draw), else the scatter (`Item.cs:41941-41942`) and
/// `timeSinceItemSpawned = OverflowProtectionTimeOffset` (`:41944`).
fn build_item_drop(
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    pos: Vec2,
    x_bias: f32,
    prefix: u16,
) -> Option<ItemDrop> {
    if count == 0 {
        return None;
    }
    // `Item.cs:41941-41942`: the default scatter is TWO integer `Main.rand`
    // draws on the 0.1 lattice (X ∈ [-3.0, 3.0], Y ∈ [-4.0, -1.6]). The old
    // 3-float triplet (r1/r2/r3 + a phantom `phase`) is superseded.
    // `Item.cs:41934-41943` — `ItemNoGravity` items take the same X draw but
    // Y ∈ [-3.0, 3.0]; each arm performs exactly ONE Y draw.
    let vel_x = rng.next_range(-30, 31) as f32 * 0.1;
    let vel_y = if crate::item::item_no_gravity(kind) {
        rng.next_range(-30, 31) as f32 * 0.1
    } else {
        rng.next_range(-40, -15) as f32 * 0.1
    };
    let mut drop = ItemDrop::new(
        kind,
        count,
        prefix,
        pos.x + x_bias,
        pos.y,
        vel_x,
        vel_y,
        0.0,
    );
    // `Item.cs:41944` — `timeSinceItemSpawned = OverflowProtectionTimeOffset`.
    // The `:41929` `wet` seed needs the world (not available in this spawn
    // seam); the first update's `wet_probe` re-derives it.
    drop.age_ticks = overflow_protection_offset(kind);
    Some(drop)
}

/// The carried-prefix CENTRE variant — `Item.NewItem` with an explicit prefix
/// (`Item.cs:41922`): `item.Prefix(prefix)` validates the carried byte
/// (`Item.cs:498-613`): `0` and non-prefixable kinds draw nothing, a valid
/// positive prefix is kept without a draw, a rejected one re-rolls on the
/// passed `Main.rand` stream — BEFORE the velocity pair. The closed-inventory
/// cursor return (`Player.GetOrDropItem`, `Player.cs:7193-7199`) uses this
/// with `base.Center`, `item2.prefix` and `ReserveForLocalPlayer`.
pub(crate) fn spawn_item_drop_centre_prefix(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    centre: Vec2,
    prefix: u16,
) {
    // `Item.cs:41852-41855` — `stack <= 0` returns 400 BEFORE the seasonal
    // remap/`Prefix` draws (A05-0152).
    if count == 0 {
        return;
    }
    // `Item.cs:41860-41906` — remap BEFORE `Item.Prefix` (`:41922`).
    let kind = seasonal_remap(kind, rng);
    let prefix = crate::prefix::roll_prefix(kind, i32::from(prefix), rng);
    spawn_item_drop_at_with_prefix(
        items,
        rng,
        kind,
        count,
        centre - Vec2::splat(crate::item::SIZE * 0.5),
        0.0,
        prefix,
    );
}

/// Spawns the explicit-prefix object drops (`ObjectDrop::prefix = Some`) —
/// the TE `DropItem` arms (`TEItemFrame.cs:64` etc.) and the old weapons rack
/// 334 (`WorldGen.cs:64264`) — through the carried-prefix centre seam.
/// `break_drop_events` skips them so every break caller drains them once in
/// the C# `Item.NewItem(..., prefix)` form.
pub(crate) fn spawn_prefixed_object_drops(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    drops: &[tr_core::edit::ObjectDrop],
) {
    for drop in drops {
        let Some(prefix) = drop.prefix else {
            continue;
        };
        let Some(id) = drop
            .item
            .map(|item| item as u16)
            .or_else(|| crate::registry::object_drop(drop.tile_kind, drop.style))
        else {
            continue;
        };
        let (px, py) = drop.spawn_center_px();
        spawn_item_drop_centre_prefix(
            items,
            rng,
            id,
            1,
            Vec2::new(px, py),
            prefix.clamp(0, i32::from(u16::MAX)) as u16,
        );
    }
}

/// Explicit-slot centre variant for the host's `Item.NewItem` path: the slot
/// came from `PickAnItemSlotToSpawnItemOn` (`Item.cs:41912`), so the drop is
/// written there instead of re-picking through `push_world_drop`, and the
/// carried prefix goes through `Item.Prefix` (`Item.cs:41922`) first.
pub(crate) fn spawn_item_drop_centre_prefix_at(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    centre: Vec2,
    prefix: u16,
    slot: usize,
) {
    // `Item.cs:41852-41855` — `stack <= 0` returns 400 BEFORE the seasonal
    // remap/`Prefix` draws (A05-0152).
    if count == 0 {
        return;
    }
    // `Item.cs:41860-41906` — remap BEFORE `Item.Prefix` (`:41922`).
    let kind = seasonal_remap(kind, rng);
    let prefix = crate::prefix::roll_prefix(kind, i32::from(prefix), rng);
    let Some(drop) = build_item_drop(
        rng,
        kind,
        count,
        centre - Vec2::splat(crate::item::SIZE * 0.5),
        0.0,
        prefix,
    ) else {
        return;
    };
    if slot < items.len() {
        items[slot] = drop;
    } else {
        items.push(drop);
    }
}

/// `Player.GetOrDropItem`'s inventory-overflow spawn (`Player.cs:7185`):
/// `Item.RequestNewItem(..., Center, item2.type, item2.stack, item2.prefix,
/// NewItemOwnership.ReserveForLocalPlayer)` — the centre-prefix spawn (the
/// same two velocity draws, `timeSinceItemSpawned` and the 400-slot pool)
/// plus the `enemyGrabDelayTime = DefaultGrabDelay` arm the ownership sets
/// (`Item.cs:41944-41952`).
pub(crate) fn spawn_inventory_overflow_drop(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    centre: Vec2,
    prefix: u16,
) {
    // `Item.cs:41852-41855` — `stack <= 0` returns 400 BEFORE the seasonal
    // remap/`Prefix` draws (A05-0152).
    if count == 0 {
        return;
    }
    // `RequestNewItem` -> `Item.NewItem` -> the seasonal remap (`Item.cs:41860-41906`)
    // then `item.Prefix(prefix)` (`Item.cs:41922`).
    let kind = seasonal_remap(kind, rng);
    let prefix = crate::prefix::roll_prefix(kind, i32::from(prefix), rng);
    if let Some(i) = spawn_item_drop_at_with_prefix(
        items,
        rng,
        kind,
        count,
        centre - Vec2::splat(crate::item::SIZE * 0.5),
        0.0,
        prefix,
    ) {
        items[i].apply_enemy_grab_delay();
    }
}

/// `Item.RequestNewItem(..., centre, kind, stack, 0,
/// NewItemOwnership.ReserveForLocalPlayer)` with a plain `0` prefix (the Tax
/// Collector coin payout, `Main.cs:41262-41285`, A03-0052): the centre spawn
/// (`worldItem.Center = center`, `Item.cs:41928`) with the seasonal remap and
/// `Item.Prefix(0)` (`:41922`, no draw for coins), the scatter pair and
/// `timeSinceItemSpawned` (`:41941-41944`), plus the `ReserveForLocalPlayer`
/// arm `enemyGrabDelayTime = DefaultGrabDelay` (`:41949-41952`, every mode).
/// `grabDelayTime`/`grabDelayPlayer` stay untouched: `ApplySpawnOwnership`'s
/// `ReserveForLocalPlayer` arm (`WorldItem.cs:304-314`) only reserves on the
/// host (`ReserveFor(local, DefaultGrabDelay)`) and that MP hold/`22 ItemOwner`
/// has no server seam on the world_sim path (the `editing/paint.rs` c25012
/// fold). Returns the spawned slot.
pub(crate) fn spawn_reserve_for_local_drop(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    centre: Vec2,
) -> Option<usize> {
    // `Item.cs:41852-41855` — `stack <= 0` returns 400 BEFORE the seasonal
    // remap/`Prefix` draws (A05-0152).
    if count == 0 {
        return None;
    }
    let kind = seasonal_remap(kind, rng);
    let prefix = crate::prefix::roll_prefix(kind, 0, rng);
    let i = spawn_item_drop_at_with_prefix(
        items,
        rng,
        kind,
        count,
        centre - Vec2::splat(crate::item::SIZE * 0.5),
        0.0,
        prefix,
    )?;
    items[i].apply_enemy_grab_delay();
    Some(i)
}

/// The CENTRE-position variant — W4-g78's FIX-ONCE for the object-drop
/// centre gap (research/375 §2). The C# `Check*` routines spawn through the
/// obsolete rect overload (`Item.cs:41841-41844`: `center = (X + Width/2,
/// Y + Height/2)`), so `Item.NewItem(…, x*16, y*16, 32, 32, …)` centres the
/// 16×16 `WorldItem` box (`WorldItem.cs:138`) at `(x*16+16, y*16+16)`; the
/// tile variant above used to feed the tile TOP-LEFT, landing every object
/// drop ~15 px left/up of the C# centre (the remaining 16×16-family offset is
/// documented; the extra +1 px was removed by A05-0151). This entry takes the
/// CENTRE (the
/// `ObjectDrop::spawn_center_px` conversion) and places the port's 16×16
/// box at `centre − SIZE/2` — the same box-centre convention, no +1. The
/// draws are identical to [`spawn_item_drop_px`] (the same body). The per-cell
/// / pot / tree / wall drops keep the tile variant (their own gap is the
/// separate 16×16-family residual, research/375 §2).
pub(crate) fn spawn_item_drop_centre(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    centre: Vec2,
) {
    let _ = spawn_item_drop_at(
        items,
        rng,
        kind,
        count,
        centre - Vec2::splat(crate::item::SIZE * 0.5),
        0.0,
    );
}

/// The CENTRE-position variant with `NewItemOwnership.ReserveForLocalPlayer`
/// (`Item.RequestNewItem`, `Item.cs:41949-41952`): the same draws and slot
/// pick as [`spawn_item_drop_centre`], plus `enemyGrabDelayTime =
/// WorldItem.DefaultGrabDelay` on the spawned slot.
///
/// A05-0065: `Player.DropItemFromExtractinator` (`Player.cs:42488`) spawns
/// with `ReserveForLocalPlayer`, so both extractinator arms arm the 100-tick
/// monster-grab delay (the `spawn_inventory_overflow_drop` pattern).
pub(crate) fn spawn_item_drop_centre_reserved(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    centre: Vec2,
) {
    if let Some(i) = spawn_item_drop_at(
        items,
        rng,
        kind,
        count,
        centre - Vec2::splat(crate::item::SIZE * 0.5),
        0.0,
    ) {
        if let Some(drop) = items.get_mut(i) {
            drop.apply_enemy_grab_delay();
        }
    }
}

/// The field-wise pixel variant of [`spawn_item_drop_px`] — the call sites that
/// already hold a borrow of one of the app's fields (the player, inside the
/// fixed-step closure) and therefore cannot take the whole `&mut App`; the
/// caller feeds its stage stream, exactly like the pixel entry point above
/// (S1-L-6b1's field-wise split kept, with one stream instead of the old
/// item/prefix pair).
pub(crate) fn spawn_item_drop_px_fields(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    pos: Vec2,
) {
    spawn_item_drop_px(items, rng, kind, count, pos);
}

/// The field-wise tile variant of [`spawn_item_drop`] — same borrow reason;
/// the tile cell is the top-left spawn point `(tx*16, ty*16)` (A05-0151).
pub(crate) fn spawn_item_drop_fields(
    items: &mut Vec<ItemDrop>,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    tx: i32,
    ty: i32,
) {
    let _ = spawn_item_drop_at(
        items,
        rng,
        kind,
        count,
        Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX),
        0.0,
    );
}

/// `Player.dropItemCheck` (`Player.cs:5107-5156`) — the drop/throw key pass,
/// one call per fixed player tick at the `Player.cs:25214-25217` site
/// (`itemAnimation == 0 && ItemTimeIsZero && reuseDelay == 0`).
///
/// The port's folds (ANALYSIS "S1-P-i51"):
/// - the guide/reforge `GetOrDropItem` returns (`:5118-5127`) ride the shop
///   close seam (`App::close_shop`) already;
/// - `inventory[58] = Main.mouseItem.Clone()` (`:5130`) is the port's single
///   `App.mouse_item` — no second copy exists;
/// - the `tileTargetX/Y` cursor refresh (`:5132-5140`) feeds the smart-cursor
///   pass, not the drop spawn (which rides `base.Center`, `:5199`);
/// - the closed-inventory cursor return (`:5141-5146`) runs inline below
///   (`GetOrDropItem`'s inventory fill + the overflow spawn).
///
/// `right_click_drop` is the `Main.mouseRight && !mouseInterface &&
/// Main.mouseRightRelease` arm of the `:5142` gate — the C# draw latch
/// (`Main.cs:62458-62465`) makes it the right PRESS edge; the port reads
/// `place_down && !place_prev_down` outside every slot hit (the
/// `mouseInterface` stand-in).
pub(crate) fn drop_item_check(app: &mut App, right_click_drop: bool) {
    // The dead-player skip is the port's fold of the C# call sites: the
    // local `Player.Update` reaches `:25214` only on the alive path
    // (`UpdateDead` returns first), and death returns the cursor to the
    // inventory FIRST (`KillMe`, `Player.cs:39318-39325`) — so a dead
    // player neither throws nor drops, and the noThrow timer does not tick.
    let alive = app.player.as_ref().is_some_and(|p| !p.dead);
    if !alive {
        return;
    }
    // `:5109-5112`: a closed inventory zeroes noThrow...
    if !app.inventory_open {
        app.no_throw = 0;
    }
    // `:5113-5116`: ...then the timer counts down one per check.
    if app.no_throw > 0 {
        app.no_throw -= 1;
    }
    // `:5113-5117` — a closed guide crafting menu returns `Main.guideItem`
    // (`App.guide_item`) to the inventory (`GetOrDropItem`, `ReturnItemFromSlot`:
    // the pickup stack first, the overflow as a world drop at the player's
    // centre with the prefix preserved) and airs the slot.
    if !app.in_guide_craft_menu && app.guide_item.kind > 0 {
        let it = app.guide_item;
        // A05-0072 / A09-0200 — `GetOrDropItem(Main.guideItem, ReturnItemFromSlot)`
        // fills like the cursor arm (`ReturnItemFromSlot` is NoSound=false,
        // `GetItemSettings.cs:17`): `GetItem_FillIntoOccupiedSlot`
        // (`Player.cs:39879-39882`, before each merge, partial merges
        // included) and `GetItem_FillEmptyInventorySlot` (`:39947-39950`)
        // each play the `IsACoin ? 38 : 7` chime and spend one pitch draw on
        // the `UpdatePlayers` stream, BEFORE the overflow spawn's draws.
        let favorite_slots = app.favorite_slots.clone();
        let audio = &mut app.audio;
        let rngs = &mut app.rngs;
        let pending = crate::item::fill_pickup_with_sound(
            &mut app.inventory,
            &mut app.equip.coins,
            &mut app.equip.ammo,
            it.kind,
            it.prefix,
            it.count,
            false,
            |i| favorite_slots.contains(&i),
            Some(&mut app.favorite_slots),
            |is_coin| {
                audio.play_pickup_sound(is_coin, rngs.stream(crate::app::RngKey::UpdatePlayers));
            },
        );
        app.guide_item = crate::item::EMPTY_SLOT;
        if pending > 0 {
            let (cx, cy) = app
                .player
                .as_ref()
                .map(|p| p.center())
                .unwrap_or((app.camera.x, app.camera.y));
            spawn_inventory_overflow_drop(
                &mut app.items,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                it.kind,
                pending,
                Vec2::new(cx, cy),
                it.prefix,
            );
        }
    }
    // `:5141-5146` — a closed inventory returns the cursor stack first
    // (`GetOrDropItem(Main.mouseItem, ReturnItemFromSlot)`,
    // `Player.cs:7193-7200`): the inventory takes what fits; the overflow
    // spawns at `base.Center` under `ReserveForLocalPlayer` with the item's
    // OWN prefix (`item2.prefix`) — `item.Prefix(prefix)` (`Item.cs:41922`)
    // validates it (a valid positive prefix is kept without a draw, a rejected
    // one re-rolls on `Main.rand`, `Item.cs:498-613`), and no `velocity`
    // argument means only `Item.NewItem`'s velocity pair is drawn
    // (`:41941-41942`). `ReserveForLocalPlayer` also sets
    // `enemyGrabDelayTime = WorldItem.DefaultGrabDelay` (`Item.cs:41949-41952`)
    // in single-player, which `spawn_inventory_overflow_drop` applies.
    // A09-0200 — the fill plays the `IsACoin ? 38 : 7` chime at every
    // accepted fill site (`GetItem_FillIntoOccupiedSlot` `Player.cs:39879-39882`
    // — a partial merge loops on to the next slot — and
    // `GetItem_FillEmptyInventorySlot` `:39947-39950`; `ReturnItemFromSlot`
    // is NOT NoSound, `GetItemSettings.cs:17`), each drawing its pitch on the
    // `UpdatePlayers` stream.
    if app.mouse_item.kind > 0 && !app.inventory_open {
        let it = app.mouse_item;
        // A09-0061: the cursor's `favorited` bit (`Main.mouseItem`) rides
        // `GetOrDropItem(Main.mouseItem, ReturnItemFromSlot)`.
        let favorited = app.mouse_favorited;
        let favorite_slots = app.favorite_slots.clone();
        let audio = &mut app.audio;
        let rngs = &mut app.rngs;
        let pending = crate::item::fill_pickup_with_sound(
            &mut app.inventory,
            &mut app.equip.coins,
            &mut app.equip.ammo,
            it.kind,
            it.prefix,
            it.count,
            favorited,
            |i| favorite_slots.contains(&i),
            Some(&mut app.favorite_slots),
            |is_coin| {
                audio.play_pickup_sound(is_coin, rngs.stream(crate::app::RngKey::UpdatePlayers));
            },
        );
        if pending > 0 {
            let (cx, cy) = app.player.as_ref().unwrap().center();
            spawn_inventory_overflow_drop(
                &mut app.items,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                it.kind,
                pending,
                Vec2::new(cx, cy),
                it.prefix,
            );
        }
        app.mouse_item = crate::item::EMPTY_SLOT;
        app.mouse_favorited = false;
    }
    // The `controlThrow && releaseThrow` latch read (`:5142`): the C#
    // updates `releaseThrow` at the tick TAIL (`:25248-25255`), so the check
    // reads LAST tick's latch — the edge fires on the press tick only.
    let throw_edge =
        app.control_throw && app.player.as_ref().is_some_and(|p| p.release_throw);
    let held = app.inventory[app.selected];
    let throw_arm = throw_edge
        && !app.is_favorite(app.selected)
        && held.kind > 0
        && !app.chat.open; // `!Main.drawingPlayerChat`
    let cursor_arm = (right_click_drop || !app.inventory_open)
        && app.mouse_item.kind > 0
        && app.mouse_item.count > 0;
    // `:5142`'s `(noThrow <= 0 || (controlThrow && releaseThrow))` tail: the
    // throw key bypasses the NPC-hover noThrow window, the cursor arm waits.
    if (throw_arm || cursor_arm) && (app.no_throw <= 0 || throw_edge) {
        drop_selected_item(app, right_click_drop);
        // `Player.cs:5145-5149`: after the drop, a fresh right-click with the
        // inventory open consumes the click (`releaseUseTile = false;
        // Main.mouseRightRelease = false`), so the same press cannot also
        // open a chest/use a tile later in the tick (`update_editing`).
        if right_click_drop && app.inventory_open {
            app.ui_right_release_latch = false;
            app.place_released = false;
            app.drop_right_edge = false;
            app.place_prev_down = app.place_down;
        }
    }
}

/// `Player.DropSelectedItem()` (`Player.cs:5158-5168`): the cursor stack
/// first (slot 58), else the selected hotbar slot. The
/// `inventoryChestStack[selectedItem]` gate (`:5164`) has no port state
/// (the quick-stack-to-chest feature is unported) and folds open.
pub(crate) fn drop_selected_item(app: &mut App, right_click_drop: bool) {
    if app.mouse_item.kind > 0 && app.mouse_item.count > 0 {
        drop_selected_item_slot(app, true, right_click_drop);
    } else {
        drop_selected_item_slot(app, false, right_click_drop);
    }
}

/// `Player.DropSelectedItem(int slot, ref Item)` (`Player.cs:5170-5217`).
/// `cursor` selects the slot-58 (`Main.mouseItem`) arm; the favorited guard
/// (`:5173-5184`) returns the item to the inventory instead of dropping it.
fn drop_selected_item_slot(app: &mut App, cursor: bool, right_click_drop: bool) {
    let slot = if cursor { 58 } else { app.selected };
    let mut item = if cursor {
        app.mouse_item
    } else {
        app.inventory[app.selected]
    };
    // `Player.cs:5168-5179`: a favorited dropped stack is first handed to
    // `GetItem(theItemWeDrop, ReturnItemFromSlot)` (it fills existing stacks
    // and empty slots, carrying the favourite bit); for slot 58 the leftover
    // goes back on the cursor and only a zero leftover sets `flag = true` to
    // skip the world drop.
    if cursor && app.mouse_favorited {
        let favorite_slots = app.favorite_slots.clone();
        let audio = &mut app.audio;
        let rngs = &mut app.rngs;
        let pending = crate::item::fill_pickup_with_sound(
            &mut app.inventory,
            &mut app.equip.coins,
            &mut app.equip.ammo,
            item.kind,
            item.prefix,
            item.count,
            true,
            |i| favorite_slots.contains(&i),
            Some(&mut app.favorite_slots),
            |is_coin| {
                audio.play_pickup_sound(is_coin, rngs.stream(crate::app::RngKey::UpdatePlayers));
            },
        );
        if pending == 0 {
            // `:5171-5178`: the cursor takes the now-air return item and
            // `flag = true` skips both the drop and the swing.
            app.mouse_item = crate::item::EMPTY_SLOT;
            app.mouse_favorited = false;
            return;
        }
        // `:5173`: the leftover goes back on the cursor (`Main.mouseItem`)
        // and is the stack that falls through to the drop below.
        item.count = pending;
        app.mouse_item = item;
    }
    // The hotbar arm's `:5142` gate already refused a favorited selected slot
    // (`!inventory[selectedItem].favorited`), so the non-cursor guard keeps
    // its old no-op shape; the cursor's favourite is `mouse_favorited`
    // (handled above).
    if !cursor && app.is_favorite(slot) {
        return;
    }
    // `:5188-5194` — the right-click/closed-inventory SWAP: the slot item
    // goes to the cursor and the cursor stack is what drops.
    let mut swapped_in = crate::item::EMPTY_SLOT;
    if (right_click_drop || !app.inventory_open)
        && app.mouse_item.kind > 0
        && app.mouse_item.count > 0
    {
        swapped_in = item;
        item = app.mouse_item;
        // `delayUseItem = true; controlUseItem = false` (`:5192-5193`,
        // `Player.cs:5187-5188`): the latch gates item use until the button is
        // released (`TriggersSet.cs:853-860`, applied in `update_editing`);
        // `SetItemAnimation(10)` only runs in the non-swap `else` at `:5207`.
        app.delay_use_item = true;
    }
    // `:5195-5198` — Lucy the Axe's ThrownAway message: no port chat-bubble
    // system (ANALYSIS fold).
    // `:5199` — the spawn itself.
    let (cx, cy) = app
        .player
        .as_ref()
        .map(|p| p.center())
        .unwrap_or((app.camera.x, app.camera.y));
    let (vx_player, facing) = app
        .player
        .as_ref()
        .map(|p| (p.vx, p.facing))
        .unwrap_or((0.0, 1));
    let velocity = Vec2::new(4.0 * facing as f32 + vx_player, -2.0);
    // `ItemID.Sets.DropWithGrabDelayForAllPlayers = CreateBoolSet(267)`
    // (`ID/ItemID.cs:179`): the doll delays EVERY player, everything else the
    // local one only (`Player.cs:5199`).
    let grab_delay_player = if item.kind == 267 {
        crate::item::GRAB_DELAY_ALL
    } else {
        crate::item::GRAB_DELAY_LOCAL
    };
    spawn_player_drop(
        &mut app.items,
        &app.world,
        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
        item.kind,
        item.count,
        item.prefix,
        Vec2::new(cx, cy),
        velocity,
        grab_delay_player,
    );
    // `:5200-5204` — the dropped slot airs out.
    if cursor {
        app.mouse_item = crate::item::EMPTY_SLOT;
        app.mouse_favorited = false;
    } else {
        app.inventory[app.selected] = crate::item::EMPTY_SLOT;
    }
    // `:5205-5209` — the swap-back reads the cursor AFTER the drop:
    // `((mouseRight && !mouseInterface) || !playerInventory) &&
    // Main.mouseItem.type > 0` → `theItemWeDrop = item; Main.mouseItem =
    // new Item()`: the hotbar slot KEEPS its own item and the cursor airs
    // out (the cursor stack was what dropped). The C# restores `item` even
    // when it is air (no kind gate). The slot-58 arm aired the cursor at
    // `:5203`, so its gate is false and the animation runs.
    if !cursor
        && (right_click_drop || !app.inventory_open)
        && app.mouse_item.kind > 0
    {
        app.inventory[app.selected] = swapped_in;
        app.mouse_item = crate::item::EMPTY_SLOT;
    } else {
        // `:5207-5209` - `SetItemAnimation(10)` (`Player.cs:4431-4439`:
        // itemAnimation = itemAnimationMax = 10) + `JustDroppedAnItem`.
        app.swing = 10.0 / 60.0;
        app.swing_max = 10.0 / 60.0;
        app.swing_style = 0;
        if let Some(p) = app.player.as_mut() {
            p.just_dropped_an_item = true;
        }
        drop_interrupt_actions(app);
    }
}

/// `Player.DropSelectedItem_InterruptActionsThatUseAnimations`
/// (`Player.cs:5222-5240`): the held projectile dies first (`:5224-5231`),
/// then every owned aiStyle-61/160 projectile (the fishing bobbers
/// `AI_061_FishingBobber` `Projectile.cs:53658` and the kites `AI_160_Kites`
/// `:48421`). A05-0153: `Player.held_proj` is mirrored now, so the heldProj
/// arm kills the active owned slot before the sweep.
fn drop_interrupt_actions(app: &mut App) {
    let owner = app.local_id as u8;
    // `Player.cs:5224-5231`: `if (heldProj >= 0) { projectile = Main.projectile[heldProj];
    // if (projectile.active && projectile.owner == whoAmI) projectile.Kill(); }`.
    if let Some(held) = app
        .player
        .as_ref()
        .map(|p| p.held_proj)
        .filter(|&h| h >= 0)
    {
        let held = held as usize;
        if app
            .projectiles
            .slots()
            .get(held)
            .is_some_and(|pr| pr.active && pr.owner == owner)
        {
            app.projectiles.kill(held);
        }
    }
    let doomed: Vec<usize> = app
        .projectiles
        .slots()
        .iter()
        .enumerate()
        .filter(|(_, pr)| {
            pr.active
                && pr.owner == owner
                && crate::projectile::proj_data(pr.kind)
                    .is_some_and(|d| d.ai_style == 61 || d.ai_style == 160)
        })
        .map(|(i, _)| i)
        .collect();
    for i in doomed {
        app.projectiles.kill(i);
    }
}

/// `Item.RequestNewItem` → `Item.NewItem` (`Item.cs:41846-41964`) with the
/// player drop's EXPLICIT velocity (`Player.cs:5194`): the `velocity.HasValue`
/// arm (`Item.cs:41930-41933`) skips the scatter draws entirely, and
/// `item.Prefix(prefix)` with the carried prefix draws nothing either
/// (`Item.cs:511-514`: only `-1/-2` roll) — a player drop is DRAW-FREE.
///
/// `center` is `base.Center` — the WorldItem's CENTER, so the port's
/// top-left box sits at `center - SIZE/2` (`WorldItem.Center` setter).
/// The ownership arms `grabDelayTime = DefaultGrabDelay` for the named
/// player (`WorldItem.ApplySpawnOwnership`, `:306-313`); the
/// `enemyGrabDelayTime` twin (`Item.cs:41949-41952`) gates the monster
/// grab (`WorldItem.cs:405`) — W4-g15 lane 5 ports it (the named-player
/// arm sets it, the all-players 255 arm does not).
fn spawn_player_drop(
    items: &mut Vec<ItemDrop>,
    world: &tr_core::World,
    rng: &mut UnifiedRandom,
    kind: u16,
    count: u32,
    prefix: u16,
    center: Vec2,
    velocity: Vec2,
    grab_delay_player: u8,
) {
    if count == 0 {
        // `Item.NewItem`'s `stack <= 0` early return (`Item.cs:41852-41855`).
        return;
    }
    // `Item.cs:41860-41906` — the seasonal Heart 58 / Star 184 remap runs
    // BEFORE `SetDefaults`/`Prefix`; the anniversary / both-seasons arms draw
    // `Main.rand.NextFromList` on this spawn's stream.
    let tenth = world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let kind = seasonal_pickup_kind(kind, tenth, world.halloween, world.xmas, rng);
    let mut drop = ItemDrop::new(
        kind,
        count,
        prefix,
        center.x - crate::item::SIZE * 0.5,
        center.y - crate::item::SIZE * 0.5,
        velocity.x,
        velocity.y,
        0.0,
    );
    // `Item.cs:41929` — `wet = Collision.WetCollision(position, width, height)`
    // (the C# runs it right after `Center` is assigned).
    drop.wet = crate::player::wet_collision(
        world,
        drop.pos.x,
        drop.pos.y,
        crate::item::SIZE,
        crate::item::SIZE,
    );
    drop.apply_grab_delay(grab_delay_player);
    // `Item.cs:41944` — `timeSinceItemSpawned = OverflowProtectionTimeOffset`.
    drop.age_ticks = overflow_protection_offset(kind);
    // `Item.cs:41949-41952` — the named-player ownership arm also sets the
    // monster-grab clock (the all-players 255 arm does not). W4-g15 lane 5.
    if grab_delay_player != 255 {
        drop.apply_enemy_grab_delay();
    }
    push_world_drop(items, drop);
}

/// W4-d11 DOC-SWEEP — the Nebula set's magic on-hit pickup drop
/// (`Projectile.cs:13829` → `Item.RequestNewItem` → `Item.NewItem`,
/// `Item.cs:41846-41964`): the proc's explicit velocity (`:41930-41933`'s
/// `velocity.HasValue` arm) skips the scatter draws, `prefix: 0` draws
/// nothing (`Item.Prefix`'s `:511-514` early return), and `ownership: None`
/// arms NO grab delay in single-player (`WorldItem.ApplySpawnOwnership`'s
/// switch falls through, `WorldItem.cs:293-313`) — the drop is immediately
/// grabbable and the spawn is DRAW-FREE. `center` is the victim's centre
/// (`targetNPC.Center`); the port's top-left box sits at `center - SIZE/2`
/// (the `WorldItem.Center` setter convention; the C# 16×16 pickup box,
/// `WorldItem.cs:138`, equals the port's uniform 16 px `SIZE`, `item.rs:1028`).
pub(crate) fn spawn_nebula_pickup(
    items: &mut Vec<ItemDrop>,
    kind: u16,
    center: Vec2,
    velocity: Vec2,
) {
    let drop = ItemDrop::new(
        kind,
        1,
        0,
        center.x - crate::item::SIZE * 0.5,
        center.y - crate::item::SIZE * 0.5,
        velocity.x,
        velocity.y,
        0.0,
    );
    push_world_drop(items, drop);
}

/// `Item.NewItem`'s heart/star seasonal remap (`Item.cs:41860-41906`),
/// S1-P-i52. The C# branch order: `tenthAnniversaryWorld` first (ONE
/// `NextFromList` = `Next(len)` draw per remapped kind, `Utils.cs:1213-1216`),
/// else halloween AND xMas (one `Next(2)`), else halloween alone (58→1734,
/// 184→1735 — no draw) then xMas alone (58→1867, 184→1868 — no draw). Every
/// other kind passes through untouched and draws NOTHING. W4-f39: the flags
/// ride the RESOLVED season statics (`Main.halloween`/`Main.xMas` =
/// `World.halloween`/`xmas`, re-derived at dawn + load from the date windows
/// + the force flags; the endless micro seeds feed them through
/// `forceHalloweenForever`/`forceXMasForever`, `world_sim/npcs.rs`'s loot-flag
/// precedent).
pub fn seasonal_pickup_kind(
    kind: u16,
    tenth_anniversary: bool,
    halloween: bool,
    xmas: bool,
    rng: &mut UnifiedRandom,
) -> u16 {
    if tenth_anniversary {
        // `:41860-41870` — the two independent `if`s, list order verbatim.
        if kind == 58 {
            return [1734u16, 1867, 58][rng.next_max(3) as usize];
        }
        if kind == 184 {
            return [1735u16, 1868, 184][rng.next_max(3) as usize];
        }
    } else if halloween && xmas {
        // `:41871-41881`.
        if kind == 58 {
            return [1734u16, 1867][rng.next_max(2) as usize];
        }
        if kind == 184 {
            return [1735u16, 1868][rng.next_max(2) as usize];
        }
    } else {
        // `:41882-41906` — the deterministic remaps, no draws.
        if halloween {
            if kind == 58 {
                return 1734;
            }
            if kind == 184 {
                return 1735;
            }
        }
        if xmas {
            if kind == 58 {
                return 1867;
            }
            if kind == 184 {
                return 1868;
            }
        }
    }
    kind
}

/// `Item.NewItem`'s head (`Item.cs:41860-41906`): the seasonal Heart 58 / Star
/// 184 remap reads the C# `Main.tenthAnniversaryWorld` / `Main.halloween` /
/// `Main.xMas` statics. The world-less spawn funnel cannot borrow `World`, so
/// the world's resolved flags are mirrored here whenever the world derives
/// them ([`install_season_flags`], called from `App::enter_loaded_world` and
/// the net world-info / install season re-derives — the same shape as
/// `registry::install_variant_flags`). Thread-local so parallel test rigs
/// never cross-talk.
std::thread_local! {
    static MAIN_SEASON: std::cell::Cell<(bool, bool, bool)> =
        const { std::cell::Cell::new((false, false, false)) };
}

/// Mirrors the world's resolved `Main.tenthAnniversaryWorld` ->
/// `World.seeds[TENTH_ANNIVERSARY]`, `Main.halloween` -> `World.halloween`,
/// `Main.xMas` -> `World.xmas` into [`MAIN_SEASON`] for the world-less
/// `Item.NewItem` funnel.
pub(crate) fn install_season_flags(world: &tr_core::World) {
    let flags = (
        world
            .seeds
            .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
        world.halloween,
        world.xmas,
    );
    MAIN_SEASON.with(|c| c.set(flags));
}

/// The funnel-side `Item.NewItem` seasonal remap: reads the mirrored season
/// statics and runs [`seasonal_pickup_kind`]. Called ONCE per spawn, before
/// the prefix roll and the velocity draws — never on an already-remapped kind
/// (the tenth-anniversary `Next(3)` list can return 58/184 itself).
fn seasonal_remap(kind: u16, rng: &mut UnifiedRandom) -> u16 {
    let (tenth, halloween, xmas) = MAIN_SEASON.with(|c| c.get());
    seasonal_pickup_kind(kind, tenth, halloween, xmas, rng)
}

#[cfg(test)]
mod shimmer_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;
    use tr_core::shimmer;
    use tr_core::tile::{FLAG_ACTIVE, Tile};
    use tr_core::world::World;

    /// A 100x100 world with a stone floor at y = 60 and a shimmer pool on top
    /// of it (rows 58-59), the player standing beside it. The world is wide
    /// and deep enough for `CheckInWorld`'s 20-tile fluff
    /// (`WorldGen.InWorld(pos, 20)`, `WorldItem.cs:582-598`): the old 40x40
    /// fixture put the drop at y = 19 / x = 30, inside the top/side fluff
    /// bands, so every drop was aired out on its first tick and the pool was
    /// empty. The geometry relative to the pool is unchanged (floor +1 row,
    /// pool rows −1/−2, drop flush on the floor).
    fn shimmer_world() -> App {
        let mut w = World::new("sh".into(), 100, 100);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        w.compute_column_surface();
        w.compute_chunks();
        // The floor row 60 (solid) with the two-row shimmer pool 58-59 on top
        // (a drop resting in the liquid has shimmer both in its box and in the
        // tile above it — `CanShimmerAtPosition`'s `position.Y/16 - 1`,
        // `WorldItem.cs:767`).
        for x in 0..100 {
            let i = w.index(x, 60);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            for y in 58..=59 {
                let j = w.index(x, y);
                w.tiles[j] = Tile::default();
                w.tiles[j].set_liquid_kind(tr_core::tile::LiquidKind::Shimmer);
                w.tiles[j].liquid = 255;
            }
        }
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 9.0 * TILE_PX;
        player.y = 57.0 * TILE_PX;
        app.player = Some(player);
        app.camera = Vec2::new(9.0 * TILE_PX, 57.0 * TILE_PX);
        app
    }

    /// A drop resting on the pool's floor, the box overlapping the shimmer
    /// row (pos y = 59*16, flush on the 60-row floor — keep-one 144), parked
    /// at x = 30 tiles — outside the 42 px pickup magnet of the player at
    /// x = 9 (`ItemUpdate`'s magnet, `item.rs:176-188`) but inside the
    /// coin-luck 1000 px window.
    fn resting_drop(kind: u16, count: u32) -> ItemDrop {
        let mut d = ItemDrop::new(
            kind,
            count,
            0,
            30.0 * TILE_PX,
            59.0 * TILE_PX,
            0.0,
            0.0,
            0.0,
        );
        d.vel = Vec2::ZERO;
        // A pre-existing dry drop parked in place (not an `Item.NewItem`
        // spawn, which seeds `wet` at `Item.cs:41929`): `age > 0` keeps the
        // first-pass spawn wet seed from pre-wetting it, so the entry splash
        // arms through `MoveInWorld`'s probe as the witnesses expect.
        d.age = 1.0;
        d
    }

    #[test]
    fn a_drop_in_shimmer_transforms_on_the_ninety_second_tick() {
        let mut app = shimmer_world();
        app.items.push(resting_drop(11, 3)); // Iron Ore → Tin Ore (the set)
        // Doc-sweep lane 36 re-pin (91 → 92): `UpdateShimmer` (`:403`) reads
        // the PREVIOUS tick's `Entity.shimmerWet` — a fresh drop's flag is
        // false, so tick 1 only PROBES (MoveInWorld `:875-877` sets it) and
        // the ramp starts on tick 2. The old pre-update full-box re-probe
        // started the ramp on tick 1 (the stale-by-design 91). The ramp
        // itself is the C#'s `+= 0.01f` accumulation: the f32 undershoot at
        // the 90th sum puts the >0.9 crossing on ramp-tick 91 = update-tick
        // 92 (`WorldItem.cs:527-546`, the same arithmetic both sides).
        // The ramp is the C#'s `+= 0.01f` accumulation crossing >0.9
        // (`WorldItem.cs:527-546`); the f32 sum crosses on the 91st ramping
        // tick. W4-e19: the faithful `WetCollision` surface offset
        // (`Collision.cs:1610-1612`, liquid 255 → surface +0.0625 px) means
        // the resting drop's centre-shrunk probe first overlaps on tick 2
        // (the naive full-box probe overlapped on tick 1), so the ramp starts
        // one tick later — the transform lands ~tick 92. The exact start tick
        // is probe-geometry, not the ramp arithmetic; pin the outcome + the
        // 91-tick ramp duration loosely.
        let mut ticks = 0;
        while !app.items[0].shimmered && ticks < 120 {
            update_items(&mut app, 1.0 / 60.0);
            ticks += 1;
        }
        if std::env::var("SHIMMER_TRACE").is_ok() {
            eprintln!("transformed after {ticks} ticks");
        }
        assert_eq!(ticks, 92, "the >0.9 crossing tick count (one-tick probe lag)");
        assert!((90..=93).contains(&ticks), "the >0.9 crossing tick count: {ticks}");
        let d = &app.items[0];
        assert!(d.shimmered, "the transform fired");
        assert_eq!(d.kind, 699); // Tin Ore
        assert_eq!(d.count, 3); // the stack is kept
    }

    #[test]
    fn the_ramp_decays_out_of_shimmer() {
        let mut app = shimmer_world();
        // Park the drop above the pool (y = 52), so it is dry.
        app.items.push(ItemDrop::new(
            11,
            1,
            0,
            30.0 * TILE_PX,
            52.0 * TILE_PX,
            0.0,
            0.0,
            0.0,
        ));
        // In shimmer it ramps; the C#'s `shimmerWet` must be set for the ramp.
        for _ in 0..3 {
            let d = &mut app.items[0];
            d.shimmer_wet = true;
            d.shimmer_time = 0.5;
        }
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items[0].shimmer_time < 0.5, "the dry tick decays");
    }

    #[test]
    fn the_coin_merge_multiplies_and_airs_out() {
        let mut app = shimmer_world();
        app.items.push(resting_drop(72, 4)); // Silver coins → x100
        for _ in 0..120 {
            update_items(&mut app, 1.0 / 60.0);
        }
        // The coin arm airs the drop out (`WorldItem.cs:1747-1750`).
        assert!(app.items.is_empty(), "the coin drop vanished");
        // The luck got the merged stack (4 * 100) within 1000 px of the player.
        let luck = app.player.as_ref().unwrap().luck_state.coin_luck;
        assert_eq!(luck, 400.0);
    }

    #[test]
    fn a_decraftable_item_spawns_its_ingredients() {
        let mut app = shimmer_world();
        app.items.push(resting_drop(3077, 60)); // Silk Rope x30 (recipe 62)
        for _ in 0..120 {
            update_items(&mut app, 1.0 / 60.0);
        }
        // The decraft spawns one item of 2 units (amount 2 x the 1-unit
        // ingredient — `WorldItem.cs:1853-1858`'s maxStack chunking) and airs
        // the source out (60 - 2*30).
        let spawns: Vec<&ItemDrop> = app.items.iter().filter(|d| d.kind == 225).collect();
        assert_eq!(spawns.len(), 1);
        assert_eq!(spawns[0].count, 2);
        assert!(!app.items.iter().any(|d| d.kind == 3077), "source gone");
    }

    /// DW-4.1 (the items pass) + DW-4.4: the decraft arm's draws (the
    /// ingredient spawns' velocity/prefix, plus the alchemy discount when the
    /// recipe is one) ride the `UpdateItems` stream (`Main.cs:18024`'s
    /// `UpdateItems` swap) and every other stage stream stays pristine; two
    /// same-seed runs replay byte-equal (the pair).
    #[test]
    fn test_dw_4_1_items_pass_draws_the_update_items_stream() {
        let run = || {
            let mut app = shimmer_world();
            app.items.push(resting_drop(3077, 60)); // Silk Rope x30 (recipe 62)
            for _ in 0..120 {
                update_items(&mut app, 1.0 / 60.0);
            }
            let drops: Vec<(u16, u32)> =
                app.items.iter().map(|d| (d.kind, d.count)).collect();
            let streams: Vec<_> = crate::app::RngKey::ALL
                .iter()
                .map(|k| (k.name(), app.rngs.stream(*k).clone()))
                .collect();
            (drops, streams)
        };
        let a = run();
        let b = run();
        // The pair: byte-equal drops and stream states (DW-4.4).
        assert_eq!(a.0, b.0, "the decraft replayed byte-equal");
        assert_eq!(a.1, b.1, "every stream replayed identically");
        // The decraft ran and drew the items stream.
        assert!(a.0.iter().any(|(k, _)| *k == 225), "the decraft ran");
        assert_ne!(
            a.1.iter().find(|(n, _)| *n == "UpdateItems").unwrap().1,
            UnifiedRandom::new(0),
            "UpdateItems drew"
        );
        // The isolation: no other stage stream moved (flow_app's seed is 0,
        // so pristine == the seed state).
        for (name, state) in &a.1 {
            if *name == "UpdateItems" {
                continue;
            }
            assert_eq!(*state, UnifiedRandom::new(0), "{name} stayed pristine");
        }
    }

    #[test]
    fn a_non_transformable_item_never_transforms() {
        let mut app = shimmer_world();
        app.items.push(resting_drop(2, 5)); // Dirt Block — no transform
        for _ in 0..120 {
            update_items(&mut app, 1.0 / 60.0);
        }
        let d = &app.items[0];
        assert!(!d.shimmered);
        assert_eq!(d.count, 5);
        // S1-E-18e — a drop the C# never hands to `GetShimmered`
        // (`CanShimmer()` false) credits nothing.
        assert!(!progression(&app, 27), "no transmute, no TRANSMUTE_ITEM");
    }

    /// S1-E-18e — `WorldItem.cs:1875-1880`'s shared tail notifies progression 27
    /// (TRANSMUTE_ITEM) after any arm that reaches it, the decraft included.
    #[test]
    fn s1_e_18e_a_shimmer_transmute_credits_transmute_item() {
        let mut app = shimmer_world();
        app.items.push(resting_drop(3077, 60)); // Silk Rope — decraftable
        for _ in 0..120 {
            update_items(&mut app, 1.0 / 60.0);
        }
        assert!(app.items.iter().any(|d| d.kind == 225), "the decraft ran");
        assert!(
            progression(&app, 27),
            "the shimmer tail credits TRANSMUTE_ITEM"
        );
    }

    /// Whether the `PROGRESSION_EVENT_<id>` condition (`AchievementCondition
    /// .Name`, the save key) is completed on any row.
    fn progression(app: &App, id: u32) -> bool {
        let key = format!("PROGRESSION_EVENT_{id}");
        app.achievements
            .list
            .iter()
            .flat_map(|a| a.conditions.iter())
            .any(|c| c.name == key && c.completed)
    }

    #[test]
    fn the_shimmered_item_floats_without_gravity() {
        let mut app = shimmer_world();
        let mut d = resting_drop(11, 3);
        d.shimmered = true;
        d.shimmer_wet = true;
        d.vel = Vec2::ZERO;
        app.items.push(d);
        let before = app.items[0].pos.y;
        // W4-f47 re-derivation onto the faithful MoveInWorld: `wetVelocity`
        // is captured at UpdateItem's head (`WorldItem.cs:388-393`) from the
        // PRE-UpdateShimmer velocity (0 here), so the rise UpdateShimmer arms
        // (`velocity.Y -= 0.05`, `:486-489`) does not integrate until the
        // NEXT tick — the C#'s ref-wetVelocity lag. Tick 1 holds position
        // but arms the rise velocity.
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.items[0].pos.y, before, "tick 1 holds (pre-rise wetVelocity capture)");
        assert!(app.items[0].vel.y < 0.0, "the rise velocity armed");
        // Tick 2: wetVelocity = velocity * 0.375 (the shimmer scale, `:384`)
        // integrates the rise (`ApplyMovement`, `:1076-1078`).
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items[0].pos.y < before, "the item rises");
    }

    // -----------------------------------------------------------------
    // Keep-one 144 — the e19 lane's pass-level splash witnesses folded
    // (7d3cb5e3's four, re-pinned at the 16 geometry; the unit-level
    // draw-census twins live in item.rs's w4_f47ds block).
    // -----------------------------------------------------------------

    /// The entry splash (`WorldItem.cs:887-970`): a dry drop falling into
    /// the shimmer pool arms `wetCount = 20` and bursts 10 dust 308 (the
    /// `Next(6)` colour switch) through the shared pool, all on the
    /// `UpdateItems` stream. The camera parks at the pool so the spawn
    /// cull passes.
    #[test]
    fn w4_f47k1_the_shimmer_entry_splash_bursts_10_dust_308() {
        let mut app = shimmer_world();
        // The full dust budget (the flow_app default is 0 — every spawn
        // would hit the >90% pressure band's Next(4) refusal).
        app.gfx_quality.max_dust_to_draw = 6000;
        // Above the pool (rows 58-59), dry, falling - parked at x = 30
        // tiles (outside the player's grab magnet).
        app.items.push(ItemDrop::new(
            2, 1, 0, 30.0 * TILE_PX, 56.0 * TILE_PX, 0.0, 2.0, 0.0,
        ));
        app.camera = Vec2::new(30.0 * TILE_PX, 58.0 * TILE_PX);
        let mut entered = false;
        for _ in 0..30 {
            update_items(&mut app, 1.0 / 60.0);
            if app.items[0].wet {
                entered = true;
                break;
            }
        }
        assert!(entered, "the drop reached the pool");
        let n308 = app.dust.slots().iter().filter(|d| d.active && d.dust_type == 308).count();
        assert!(n308 >= 10, "the entry burst: {n308} dust 308");
        // The cooldown armed 20 then decremented to 19 on the entry tick.
        assert_eq!(app.items[0].wet_count, 19, "wetCount 20 - 1");
        // The colours ride the four-colour switch only.
        for d in app.dust.slots().iter().filter(|d| d.active && d.dust_type == 308) {
            assert!(
                matches!(
                    (d.color.r, d.color.g, d.color.b),
                    (255, 255, 210) | (190, 245, 255) | (255, 150, 255) | (190, 175, 255)
                ),
                "the Next(6) palette: {:?}",
                d.color
            );
            assert!(d.no_gravity, "the splash dust floats");
        }
    }

    /// The exit splash (`:959-1035`): a wet drop lifted out of the pool
    /// bursts again once the cooldown expired — the shimmer exit arm reads
    /// the OLD shimmerWet (the latch snapshot keeps it past the dry clear).
    #[test]
    fn w4_f47k1_the_shimmer_exit_splash_after_the_cooldown() {
        let mut app = shimmer_world();
        app.gfx_quality.max_dust_to_draw = 6000;
        // Resting IN the pool (the entry burst fires on tick 1).
        app.items.push(resting_drop(2, 1));
        app.camera = Vec2::new(30.0 * TILE_PX, 58.0 * TILE_PX);
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items[0].wet, "the entry latched");
        let after_entry = app.dust.slots().iter().filter(|d| d.active && d.dust_type == 308).count();
        // Let the cooldown expire (20 ticks), then lift the drop dry.
        for _ in 0..25 {
            update_items(&mut app, 1.0 / 60.0);
        }
        assert_eq!(app.items[0].wet_count, 0, "the cooldown drained");
        app.items[0].pos.y = 50.0 * TILE_PX; // high above the pool — dry
        update_items(&mut app, 1.0 / 60.0);
        assert!(!app.items[0].wet, "the exit cleared wet");
        let after_exit = app.dust.slots().iter().filter(|d| d.active && d.dust_type == 308).count();
        assert!(after_exit > after_entry, "the exit burst added dust 308");
        assert_eq!(app.items[0].wet_count, 19, "the exit re-armed the cooldown");
    }

    /// The cooldown suppresses re-entry churn (`:883`/`:962`): a drop that
    /// exits and re-enters within 20 ticks bursts ONCE.
    #[test]
    fn w4_f47k1_the_wet_count_suppresses_the_second_burst() {
        let mut app = shimmer_world();
        app.gfx_quality.max_dust_to_draw = 6000;
        app.items.push(resting_drop(2, 1));
        app.camera = Vec2::new(30.0 * TILE_PX, 58.0 * TILE_PX);
        update_items(&mut app, 1.0 / 60.0); // entry burst
        let n0 = app.dust.slots().iter().filter(|d| d.active && d.dust_type == 308).count();
        // Out and back in within the cooldown window.
        app.items[0].pos.y = 50.0 * TILE_PX;
        update_items(&mut app, 1.0 / 60.0); // exit edge, wetCount > 0 → no burst
        app.items[0].pos.y = 59.0 * TILE_PX;
        update_items(&mut app, 1.0 / 60.0); // re-entry, wetCount > 0 → no burst
        let n1 = app.dust.slots().iter().filter(|d| d.active && d.dust_type == 308).count();
        assert_eq!(n1, n0, "the cooldown suppressed both edges");
    }

    /// The water entry arm (`:930-939`): 10 `dustWater()` dust with the
    /// scale MULTIPLY (×0.8) and alpha 100 — the water family, not 308.
    #[test]
    fn w4_f47k1_the_water_entry_splash_uses_the_water_style_dust() {
        let mut app = shimmer_world();
        app.gfx_quality.max_dust_to_draw = 6000;
        // Replace the shimmer pool with water.
        for x in 0..100 {
            for y in 58..=59 {
                let j = app.world.index(x, y);
                app.world.tiles[j].set_liquid_kind(tr_core::tile::LiquidKind::Water);
            }
        }
        app.items.push(ItemDrop::new(
            2, 1, 0, 30.0 * TILE_PX, 56.0 * TILE_PX, 0.0, 2.0, 0.0,
        ));
        app.camera = Vec2::new(30.0 * TILE_PX, 58.0 * TILE_PX);
        for _ in 0..30 {
            update_items(&mut app, 1.0 / 60.0);
            if app.items[0].wet {
                break;
            }
        }
        assert!(app.items[0].wet, "the drop reached the water");
        let ws = crate::env::water_style()
            .map(|n| n.min(14) as i32)
            .unwrap_or_else(|| app.water_style() as i32);
        let want = tr_core::particles::dust_water(ws);
        let hits: Vec<_> = app.dust.slots().iter().filter(|d| d.active && d.dust_type == want).collect();
        assert!(hits.len() >= 10, "the water burst: {} dust {want}", hits.len());
        for d in hits {
            assert_eq!(d.alpha, 100, "the water arm sets alpha 100");
            assert!(d.no_gravity);
        }
    }

    // --- W4-e19: the shared tail + the decraft spawn shape ----------------

    #[test]
    fn w4_e19_the_transform_tail_cuts_velocity_and_resets_shimmer_time() {
        // `WorldItem.cs:1867-1878` — after the transform the surviving drop
        // gets shimmerTime = 1, shimmerWet = true, velocity *= 0.1.
        let mut app = shimmer_world();
        let mut d = resting_drop(11, 3);
        d.vel = Vec2::new(2.0, 3.0);
        app.items.push(d);
        for _ in 0..120 {
            update_items(&mut app, 1.0 / 60.0);
        }
        let d = &app.items[0];
        assert!(d.shimmered);
        assert_eq!(d.kind, 699);
        // The tail set shimmerTime = 1 at the transform tick (the stack
        // survived). The decay arm (`:547-554`) is NOT gated on `!shimmered`
        // (a shimmered drop's ramp condition is false, so it falls to the
        // decay), so the 1.0 dries 0.01/tick over the remaining ~28 ticks —
        // it is below 1 but still positive (the GrabItems gate re-opens at 0).
        assert!(d.shimmer_time < 1.0 && d.shimmer_time > 0.0,
            "the tail reset then decayed: {}", d.shimmer_time);
        assert!(d.shimmer_wet, "the tail set shimmerWet");
        // The velocity was cut ×0.1 at the transform tick (2.0→0.2, 3.0→0.3),
        // then the shimmered float damps/rises it; the X friction (×0.95/tick)
        // decays 0.2 toward 0. The cut is verified by the magnitude bound.
        assert!(d.vel.x.abs() <= 0.2, "the ×0.1 cut bound: {}", d.vel.x);
    }

    #[test]
    fn w4_e19_the_transform_spawns_the_shimmer_effect_dust() {
        // `WorldItem.cs:1878` → `ShimmerEffect` (`:1693-1721`): 20 dust 309.
        let mut app = shimmer_world();
        // The full dust budget (the flow_app default is 0 — every spawn
        // would hit the >90% pressure band's `Next(4)` refusal, leaving only
        // the lucky few; the sibling splash witnesses set the same budget).
        app.gfx_quality.max_dust_to_draw = 6000;
        app.camera = Vec2::new(30.0 * TILE_PX, 58.0 * TILE_PX);
        app.items.push(resting_drop(11, 3));
        for _ in 0..120 {
            update_items(&mut app, 1.0 / 60.0);
        }
        let n309 = app.dust.slots().iter().filter(|d| d.active && d.dust_type == 309).count();
        assert!(n309 >= 20, "the ShimmerEffect burst: {n309} dust 309");
    }

    #[test]
    fn w4_e19_the_decraft_spawns_shimmered_ingredients_at_the_center() {
        // `WorldItem.cs:1853-1858` → `SpawnShimmeredItem` (`:633-648`): the
        // ingredient spawns shimmered (shimmerTime 1, shimmerWet) at the
        // source's Centre with the alternating fan velocity, prefix 0.
        let mut app = shimmer_world();
        app.items.push(resting_drop(3077, 60)); // Silk Rope → 2 Cobweb units
        for _ in 0..120 {
            update_items(&mut app, 1.0 / 60.0);
        }
        let spawn = app.items.iter().find(|d| d.kind == 225).expect("the cobweb spawn");
        assert!(spawn.shimmered, "the ingredient is shimmered");
        assert!(spawn.shimmer_wet, "SpawnShimmeredItem sets shimmerWet");
        assert_eq!(spawn.prefix, 0, "SpawnShimmeredItem passes prefix 0");
        // The first spawn (n=0) has fan velocity (0 * (0%2*2-1), 0) = (0, 0);
        // the X friction keeps 0 at 0 (the shimmered float only writes vel.Y).
        assert_eq!(spawn.vel.x, 0.0, "the n=0 fan has no horizontal velocity");
        // The source aired out (60 - 2*30 = 0).
        assert!(!app.items.iter().any(|d| d.kind == 3077));
    }

    #[test]
    fn w4_e19_the_coin_merge_does_not_recalculate_luck_eagerly() {
        // `Player.cs:18191-18202` — AddCoinLuck sets coinLuck + luckNeedsSync
        // only; RecalculateLuck runs on the per-tick UpdateLuck, NOT here.
        // The port's add_coin_luck adds the merged stack without rebuilding
        // `luck` (the old apply called recalculate_luck eagerly).
        let mut app = shimmer_world();
        app.items.push(resting_drop(72, 4)); // Silver → 400 copper-equivalent
        let luck_before = app.player.as_ref().unwrap().luck_state.luck;
        for _ in 0..120 {
            update_items(&mut app, 1.0 / 60.0);
        }
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.luck_state.coin_luck, 400.0, "the merged stack fed coinLuck");
        // `luck` is rebuilt by the luck pass, not the coin arm — the items
        // pass alone does not touch it (no UpdateLuck in update_items).
        assert_eq!(p.luck_state.luck, luck_before, "no eager RecalculateLuck");
    }

    /// A05-0071 — `WorldItem.cs:1729-1751,1881-1884`: the CommonCoin arm runs
    /// inside the inline `GetShimmered` call (`:543`), BEFORE the monster arms
    /// (`:417-420`) and MoveInWorld. The coin is TurnToAir immediately, so an
    /// expert-mode monster overlapping it never sucks a share and the full
    /// merged stack feeds AddCoinLuck; the ShimmerEffect burst still fires.
    #[test]
    fn a05_0071_coin_merge_airs_out_before_the_monster_money_suck() {
        use crate::npc::{Npc, NpcKind};
        let mut app = shimmer_world();
        app.gfx_quality.max_dust_to_draw = 6000;
        app.camera = Vec2::new(30.0 * TILE_PX, 58.0 * TILE_PX);
        app.player.as_mut().unwrap().buffs.expert_mode = true;
        let mut drop = resting_drop(72, 4); // silver → ×100
        drop.shimmer_wet = true;
        drop.shimmer_time = 0.9; // next tick: +0.01 > 0.9 → GetShimmered
        let dc = drop.center();
        let mut zombie = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        zombie.hp = zombie.max_hp;
        let (zw, zh) = zombie.size();
        zombie.x = dc.x - zw * 0.5;
        zombie.y = dc.y - zh * 0.5;
        app.npcs.push(zombie);
        app.items.push(drop);
        *app.rngs.stream(crate::app::RngKey::UpdateItems) = UnifiedRandom::new(4242);
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the merged coin aired out this tick");
        assert_eq!(
            app.npcs[0].extra_value, 0,
            "no revenge money-suck after TurnToAir (`:417-420` skipped)"
        );
        assert_eq!(
            app.player.as_ref().unwrap().luck_state.coin_luck,
            400.0,
            "AddCoinLuck got the full merged stack (4 x 100)"
        );
        let n309 = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 309)
            .count();
        assert!(n309 >= 20, "the ShimmerEffect burst ran: {n309} dust 309");
    }

    /// A05-0069 — `WorldItem.cs:1695-1699`: on a netMode 2 host the inline
    /// `ShimmerEffect` only broadcasts 146 ShimmerAction kind 0 — no Item176
    /// cue, no 20x309 dust and no `Next(6)` draws on UpdateItems; SP keeps the
    /// local effect.
    #[test]
    fn a05_0069_host_inline_shimmer_effect_skips_local_fx() {
        let mut host = shimmer_world();
        host.gfx_quality.max_dust_to_draw = 6000;
        host.camera = Vec2::new(30.0 * TILE_PX, 58.0 * TILE_PX);
        host.net = NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        let me = host.local_id as u8;
        // Reserved for the local host player so UpdateShimmer fires
        // GetShimmered (`WorldItem.cs:534`; A05-0068).
        host.net_reserved.insert(0, (me, 15));
        let mut drop = resting_drop(11, 3); // Iron Ore → Tin Ore
        drop.wet = true;
        drop.wet_count = 1;
        drop.shimmer_wet = true;
        drop.shimmer_time = 0.9;
        host.items.push(drop);
        update_items(&mut host, 1.0 / 60.0);
        assert_eq!(host.items[0].kind, 699, "the host still transforms the drop");
        let n309 = host
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 309)
            .count();
        assert_eq!(n309, 0, "the host draws no local ShimmerEffect dust");

        let mut sp = shimmer_world();
        sp.gfx_quality.max_dust_to_draw = 6000;
        sp.camera = Vec2::new(30.0 * TILE_PX, 58.0 * TILE_PX);
        let mut drop = resting_drop(11, 3);
        drop.wet = true;
        drop.wet_count = 1;
        drop.shimmer_wet = true;
        drop.shimmer_time = 0.9;
        sp.items.push(drop);
        update_items(&mut sp, 1.0 / 60.0);
        assert_eq!(sp.items[0].kind, 699, "SP transforms too");
        let n309 = sp
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 309)
            .count();
        assert!(n309 >= 20, "SP plays the local ShimmerEffect burst: {n309}");
    }

}

#[cfg(test)]
mod rand_light_witness {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::player::Player;
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::world::World;

    /// A dry 100x100 world, stone floor from row 60 down, the player parked
    /// at x = 10 tiles — the drops sit at x = 28..34 tiles, outside the pickup
    /// magnet. The world clears `CheckInWorld`'s 20-tile fluff
    /// (`WorldGen.InWorld(pos, 20)`, `WorldItem.cs:582-598`); the old 40x40
    /// fixture put the drops at y = 19, inside the top band, so the items pass
    /// aired them out before the flicker arms ran.
    fn dry_world() -> App {
        let mut w = World::new("rl".into(), 100, 100);
        for x in 0..100 {
            for y in 60..100 {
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
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 10.0 * TILE_PX;
        player.y = 58.0 * TILE_PX;
        app.player = Some(player);
        app
    }

    fn resting(kind: u16, tx: f32) -> ItemDrop {
        let mut d = ItemDrop::new(kind, 1, 0, tx * TILE_PX, 59.0 * TILE_PX, 0.0, 0.0, 0.0);
        d.vel = Vec2::ZERO;
        d
    }

    /// S1-E-5 witness: the flicker arms draw the `UpdateItems` stream in
    /// `Main.item` slot order — exactly one `Next(90, 111)` per flicker drop,
    /// interleaved with the draw-free skips (116, 501, a plain block) — and
    /// the lights land in the shared `EntityLights` list with the C#
    /// products. Every other stage stream stays pristine.
    #[test]
    fn the_flicker_arms_draw_the_item_stream_in_slot_order() {
        let mut app = dry_world();
        // Slot order: 520 (draw), 2 (draw-free skip), 521 (draw), 2 (skip),
        // 58 (draw), 2 (no arm), 3456 (essScale, draw-free). (116/501 gained
        // their own faithful dust draws in the W4-g15 dust port —
        // `WorldItem.cs:1229-1241`/`:1324-1332` — so they are no longer
        // draw-free skips and the witness uses plain blocks for that role.)
        for (i, kind) in [520u16, 2, 521, 2, 58, 2, 3456].iter().enumerate() {
            app.items.push(resting(*kind, 28.0 + i as f32));
        }
        *app.rngs.stream(RngKey::UpdateItems) = UnifiedRandom::new(4242);
        update_items(&mut app, 1.0 / 60.0);
        // The twin: three Next(90,111) draws, in slot order, nothing else.
        let mut twin = UnifiedRandom::new(4242);
        let d0 = twin.next_range(90, 111);
        let d1 = twin.next_range(90, 111);
        let d2 = twin.next_range(90, 111);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateItems),
            twin,
            "exactly the three flicker draws, in slot order"
        );
        // The lights: swap the list pair, then read the frame's sources.
        app.entity_lights.end_frame();
        let lights = app.entity_lights.visible();
        assert_eq!(lights.len(), 4, "3 flickers + 1 fragment");
        let n0 = d0 as f32 * 0.01 * 1.0; // essScale seeds 1.0
        assert_eq!(lights[0].rgb, [0.5 * n0, 0.1 * n0, 0.25 * n0]);
        let n1 = d1 as f32 * 0.01 * 1.0;
        assert_eq!(lights[1].rgb, [0.25 * n1, 0.1 * n1, 0.5 * n1]);
        let n2 = d2 as f32 * 0.01 * (1.0f32 * 0.5);
        assert_eq!(lights[2].rgb, [0.5 * n2, 0.1 * n2, 0.1 * n2]);
        // The fragment arm: no draw, the fixed Vector3 at essScale 1.0.
        assert_eq!(lights[3].rgb, [0.2, 0.4, 0.5]);
        // The isolation: no other stage stream moved (flow_app seeds 0).
        for k in RngKey::ALL {
            if k == RngKey::UpdateItems {
                continue;
            }
            assert!(
                !app.rngs.is_created(k) || *app.rngs.stream(k) == UnifiedRandom::new(0),
                "{} stayed pristine",
                k.name()
            );
        }
    }

    /// The muted path: a world with only draw-free kinds spends nothing on
    /// the item stream across many ticks.
    #[test]
    fn a_world_without_flicker_kinds_stays_draw_free() {
        let mut app = dry_world();
        // 116/501 now draw their dust gates (`WorldItem.cs:1229-1241`/
        // `:1324-1332`), so this muted-path witness uses only the genuinely
        // draw-free kinds: blocks and the two essScale fragments.
        for (i, kind) in [2u16, 3456, 2, 3459, 2].iter().enumerate() {
            app.items.push(resting(*kind, 28.0 + i as f32));
        }
        *app.rngs.stream(RngKey::UpdateItems) = UnifiedRandom::new(9);
        for _ in 0..30 {
            update_items(&mut app, 1.0 / 60.0);
            // One frame per tick, like the draw pass's swap.
            app.entity_lights.end_frame();
        }
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateItems),
            UnifiedRandom::new(9),
            "the skipped arms and the fragment arms draw nothing"
        );
        // The fragments still light every tick (RNG-free).
        assert_eq!(app.entity_lights.visible().len(), 2);
    }
}

#[cfg(test)]
mod spawn_rng_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::npc::{Npc, NpcKind};
    use crate::player::Player;
    use tr_core::UnifiedRandom;

    /// DW-4.2 (with DW-4.1): `Item.NewItem`'s draws — the `Prefix(-1)` roll
    /// (`Item.cs:41922`) then the velocity PAIR (`:41941-41942`, integer
    /// `Next` calls on the 0.1 lattice) — ride the CALLER's stage stream as
    /// one stream; the stream joins, the C# order is preserved.
    #[test]
    fn the_spawn_draws_ride_the_callers_stream() {
        let mut app = flow_app(None, vec![], vec![]);
        *app.rngs.stream(RngKey::UpdateItems) = UnifiedRandom::new(4242);
        // The twin: the same draws replayed directly, in `Item.NewItem`'s
        // order - `Prefix` first (`:41922`), then the two velocity ints
        // (`:41941-41942`).
        let mut expect = UnifiedRandom::new(4242);
        // Independent oracle: replay `Item.Prefix(-1)`'s C# draws by hand
        // instead of calling `roll_prefix` — `Next(4)` no-prefix gate
        // (`Item.cs:538`), then RollAPrefix's `Next(40)` on kind 1's sword
        // table (`Item.cs:1141`); index 19 is prefix 54, which is not in
        // `ReducedNaturalChance`, so `:550` draws nothing on this seed.
        assert_eq!(expect.next_max(4), 3, "the 1/4 no-prefix gate misses (Item.cs:538)");
        assert_eq!(expect.next_max(40), 19, "RollAPrefix index on the sword table (Item.cs:1141)");
        let expected_prefix = 54u16;
        let _ = expect.next_range(-30, 31);
        let _ = expect.next_range(-40, -15);

        let rng = app.rngs.stream(RngKey::UpdateItems);
        spawn_item_drop_px(&mut app.items, rng, 1, 1, Vec2::new(5.0, 5.0));

        assert_eq!(app.items[0].prefix, expected_prefix);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateItems),
            expect,
            "the prefix roll, then the velocity pair (Item.cs:41922/41941-41942)"
        );
    }

    /// W4-g78 FIX-ONCE (research/375 §2): the centre entry places the 16×16
    /// box at `centre − SIZE/2` — a chest's (21) 32×32 rect at tile (10, 18)
    /// centres the drop's box at (176, 304) exactly (`WorldItem.cs:138`
    /// width = height = 16). The OLD top-left feed landed the box centre
    /// 8 px left / 9 px up of the rect centre; only the CENTRE is fixed
    /// here. The draws stay byte-identical to the px entry (only the
    /// position differs).
    #[test]
    fn w4_g78_the_centre_spawn_lands_the_box_on_the_rect_centre() {
        let mut items = Vec::new();
        let mut rng = UnifiedRandom::new(777);
        let mut twin = UnifiedRandom::new(777);
        let centre = Vec2::new(176.0, 304.0);
        spawn_item_drop_centre(&mut items, &mut rng, 48, 1, centre);
        assert_eq!(items[0].center(), centre, "the box centres on the rect");
        assert_eq!(items[0].pos, centre - Vec2::splat(crate::item::SIZE * 0.5));
        // The draw-stream twin: the px entry takes the CENTRE and lands the
        // same box position, drawing the SAME stream state (velocity/prefix
        // identical).
        let mut twin_items = Vec::new();
        spawn_item_drop_px(&mut twin_items, &mut twin, 48, 1, centre);
        assert_eq!(rng, twin);
        assert_eq!(twin_items[0].center(), centre, "the px entry is centre-based");
        assert_eq!(items[0].pos, twin_items[0].pos);
        assert_eq!(items[0].vel, twin_items[0].vel);
        assert_eq!(items[0].prefix, twin_items[0].prefix);
    }

    /// A05-0151 — tile-cell spawns land the 16x16 box at the C# rect
    /// top-left `(tx*16, ty*16)`: `Item.NewItem(..., tx*16, ty*16, 16, 16, ...)`
    /// centres at `(tx*16+8, ty*16+8)` (`Item.cs:41841-41843`) and
    /// `worldItem.Center = center` (`:41928`) puts the 16x16 box back at the
    /// tile top-left, with no +1 px bias. All three tile-cell entries agree.
    #[test]
    fn a05_0151_tile_cell_spawns_land_on_the_tile_top_left() {
        let want = Vec2::new(10.0 * TILE_PX, 20.0 * TILE_PX);
        let mut items = Vec::new();
        let mut rng = UnifiedRandom::new(7);
        spawn_item_drop(&mut items, &mut rng, 2, 1, 10, 20);
        assert_eq!(items[0].pos, want, "spawn_item_drop: (tx*16, ty*16)");
        assert_eq!(items[0].center(), want + Vec2::splat(8.0), "centre x*16+8");

        let mut items = Vec::new();
        let mut rng = UnifiedRandom::new(7);
        spawn_item_drop_with_prefix(&mut items, &mut rng, 2, 1, 10, 20, 0);
        assert_eq!(items[0].pos, want, "spawn_item_drop_with_prefix");

        let mut items = Vec::new();
        let mut rng = UnifiedRandom::new(7);
        spawn_item_drop_fields(&mut items, &mut rng, 2, 1, 10, 20);
        assert_eq!(items[0].pos, want, "spawn_item_drop_fields");
    }

    /// A05-0152 — `Item.NewItem`'s `stack <= 0` early return
    /// (`Item.cs:41852-41855`) runs BEFORE the seasonal 58/184 remap
    /// (`:41860-41906`) and `Item.Prefix` (`:41922`), so a zero-stack spawn
    /// draws nothing and spawns nothing at every prefix/centre seam.
    #[test]
    fn a05_0152_zero_stack_draws_nothing_in_the_prefix_and_centre_seams() {
        let prev = MAIN_SEASON.with(|c| c.get());
        MAIN_SEASON.with(|c| c.set((true, false, false))); // tenth anniversary: 58/184 draw Next(3)
        let centre = Vec2::new(160.0, 320.0);
        let mut rng = UnifiedRandom::new(7);
        let twin = UnifiedRandom::new(7);
        let mut items: Vec<ItemDrop> = Vec::new();

        spawn_item_drop_with_prefix(&mut items, &mut rng, 58, 0, 10, 20, 0);
        assert_eq!(rng, twin, "spawn_item_drop_with_prefix: no seasonal draw");
        spawn_item_drop_centre_prefix(&mut items, &mut rng, 58, 0, centre, 0);
        assert_eq!(rng, twin, "spawn_item_drop_centre_prefix: no remap/prefix draw");
        spawn_item_drop_centre_prefix_at(&mut items, &mut rng, 58, 0, centre, 0, 3);
        assert_eq!(rng, twin, "spawn_item_drop_centre_prefix_at: no remap/prefix draw");
        spawn_inventory_overflow_drop(&mut items, &mut rng, 58, 0, centre, 0);
        assert_eq!(rng, twin, "spawn_inventory_overflow_drop: no remap/prefix draw");
        assert!(spawn_reserve_for_local_drop(&mut items, &mut rng, 58, 0, centre).is_none());
        assert_eq!(rng, twin, "spawn_reserve_for_local_drop: no remap/prefix draw");
        assert!(items.is_empty(), "no drop spawned at stack 0");

        // Control: stack 1 through the same head does remap and spawn.
        spawn_item_drop_with_prefix(&mut items, &mut rng, 58, 1, 10, 20, 0);
        assert_ne!(rng, twin, "the control spawn draws the seasonal remap");
        assert_eq!(items.len(), 1);
        MAIN_SEASON.with(|c| c.set(prev));
    }

    /// A05-0153 — `Player.DropSelectedItem_InterruptActionsThatUseAnimations`
    /// (`Player.cs:5222-5240`): the owned active `heldProj` slot dies first,
    /// then the owned aiStyle-61/160 sweep still runs.
    #[test]
    fn a05_0153_drop_interrupt_kills_the_owned_held_projectile() {
        let mut app = flow_app(None, vec![], vec![]);
        app.local_id = 3; // whoAmI
        let mut player = Player::spawn(&app.world);
        let slot = app
            .projectiles
            .spawn(7, 3, Vec2::ZERO, Vec2::ZERO, 0, 0.0, false)
            .expect("free projectile slot");
        // A foreign player's held projectile stays alive.
        let foreign = app
            .projectiles
            .spawn(7, 4, Vec2::ZERO, Vec2::ZERO, 0, 0.0, false)
            .expect("free projectile slot");
        player.held_proj = slot as i32;
        app.player = Some(player);

        drop_interrupt_actions(&mut app);

        assert!(!app.projectiles.slots()[slot].active, "the owned heldProj dies");
        assert!(app.projectiles.slots()[foreign].active, "a foreign heldProj lives");
    }

    /// The revenge coin-suck's faithful share shape
    /// (`WorldItem.cs:1174-1195`): `Next(50, 76) * 0.01f` plus the copper (71)
    /// `Next(51)` and silver (72) `Next(26)` extras on the `UpdateItems`
    /// stream — a copper stack spends exactly two draws. S1-P-i50: the arm
    /// is EXPERT-ONLY (`WorldItem.cs:417-420`), so the fixture arms
    /// `buffs.expert_mode`; the classic-mode twin draws nothing. c2794 — the
    /// coin sits OUTSIDE the player's grab rectangle so it is still in the
    /// world when the item-physics half runs the monster arm.
    #[test]
    fn the_revenge_share_draws_next_50_76_plus_the_coin_extras() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = crate::test_world_helpers::ground();
        w.compute_column_surface();
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.buffs.expert_mode = true; // `Main.expertMode` (`:417`)
        app.player = Some(player);
        let (px, py) = app.player.as_ref().unwrap().center();
        // Keep the coin on screen so `Dust.NewDust`'s cull admits the
        // `moneyPing` burst (`NPC.cs:91332-91336` draws on the visible path).
        app.camera = Vec2::new(px + 200.0, py);
        // A copper coin stack 200 px right of the player — clear of the
        // 42 px grab rectangle (`get_item_grab_range`), so the grab pass
        // leaves it for `GetPickedUpByMonsters_Money`.
        let mut drop = ItemDrop::new(
            71,
            10,
            0,
            px + 200.0 - crate::item::SIZE * 0.5,
            py - crate::item::SIZE * 0.5,
            0.0,
            0.0,
            0.0,
        );
        drop.age = 1.0;
        // A hostile NPC straddling the drop's box (lifeMax > 5, not
        // friendly/immortal/statue-spawned, hitbox intersection `:1171`):
        // its center pinned to the drop's.
        let mut zombie = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        zombie.hp = zombie.max_hp;
        let (zw, zh) = zombie.size();
        let dc = drop.center();
        zombie.x = dc.x - zw * 0.5;
        zombie.y = dc.y - zh * 0.5;
        app.npcs.push(zombie);
        app.items.push(drop);
        *app.rngs.stream(RngKey::UpdateItems) = UnifiedRandom::new(4242);
        update_items(&mut app, 1.0 / 60.0);
        // The coin was (partly) sucked into the NPC's extraValue.
        let sucked = app.npcs[0].extra_value;
        assert!(sucked > 0, "the revenge share ran");
        assert!((sucked as u64) <= 10 * registry::coin_value(71), "at most the stack");
        // The twin: the share draws (Next(50,76), then copper's Next(51)),
        // then `NPC.moneyPing`'s case-38 pair (Next(5) slot, Next(-40,41)
        // pitch — `NPC.cs:91318`, the same UpdateItems stream), then the
        // 20 `Dust.NewDust` bursts (`NPC.cs:91332-91336`): 6 draws each
        // (Next(6), Next(10), Next(-20,21) x2, Next(3), Next(-20,21)) when
        // the revenge arm ran.
        let mut expect = UnifiedRandom::new(4242);
        if sucked > 0 {
            expect.next_range(50, 76);
            expect.next_max(51);
            expect.next_range(0, 5);
            expect.next_range(-40, 41);
            for _ in 0..20 {
                expect.next_max(6);
                expect.next_max(10);
                expect.next_range(-20, 21);
                expect.next_range(-20, 21);
                expect.next_max(3);
                expect.next_range(-20, 21);
            }
        }
        assert!(
            app.dust
                .slots()
                .iter()
                .any(|d| d.active && matches!(d.dust_type, 244..=247)),
            "moneyPing's 20-dust burst spawned (`NPC.cs:91332-91336`)"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateItems),
            expect,
            "the share pair + the ping pair + the 20-dust burst when sucked, else draw-free"
        );
        // The classic-mode twin: the arm never runs (`:417`'s expert gate),
        // zero revenge draws.
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = crate::test_world_helpers::ground();
        w.compute_column_surface();
        app.world = w;
        app.player = Some(Player::spawn(&app.world)); // expert_mode false
        let (px, py) = app.player.as_ref().unwrap().center();
        let mut drop = ItemDrop::new(
            71,
            10,
            0,
            px + 200.0 - crate::item::SIZE * 0.5,
            py - crate::item::SIZE * 0.5,
            0.0,
            0.0,
            0.0,
        );
        drop.age = 1.0;
        let mut zombie = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        zombie.hp = zombie.max_hp;
        let (zw, zh) = zombie.size();
        let dc = drop.center();
        zombie.x = dc.x - zw * 0.5;
        zombie.y = dc.y - zh * 0.5;
        app.npcs.push(zombie);
        app.items.push(drop);
        *app.rngs.stream(RngKey::UpdateItems) = UnifiedRandom::new(4242);
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.npcs[0].extra_value, 0, "classic mode: no suck");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateItems),
            UnifiedRandom::new(4242),
            "the classic-mode revenge arm is draw-free"
        );
    }

    /// c2794 — `Player.GrabItems` runs inside `UpdatePlayers`
    /// (`Main.cs:18034-18037`, `Player.cs:27612-27615`) BEFORE
    /// `UpdateWorld_Items` (`Main.cs:18059-18062`), so a coin overlapping
    /// the player is taken by `PickupItem` (`Player.cs:35249-35254`) and is
    /// gone before `WorldItem.UpdateItem`'s expert
    /// `GetPickedUpByMonsters_Money` (`WorldItem.cs:417-420`, `:1130-1219`)
    /// can run: the monster never steals a coin the player touches.
    #[test]
    fn a_coin_at_the_player_is_picked_up_before_the_monster_revenge_arm() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = crate::test_world_helpers::ground();
        w.compute_column_surface();
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.buffs.expert_mode = true;
        app.player = Some(player);
        let (px, py) = app.player.as_ref().unwrap().center();
        let mut drop = ItemDrop::new(
            71,
            10,
            0,
            px - crate::item::SIZE * 0.5,
            py - crate::item::SIZE * 0.5,
            0.0,
            0.0,
            0.0,
        );
        drop.age = 1.0;
        let mut zombie = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        zombie.hp = zombie.max_hp;
        let (zw, zh) = zombie.size();
        let dc = drop.center();
        zombie.x = dc.x - zw * 0.5;
        zombie.y = dc.y - zh * 0.5;
        app.npcs.push(zombie);
        app.items.push(drop);
        *app.rngs.stream(RngKey::UpdateItems) = UnifiedRandom::new(4242);
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.npcs[0].extra_value, 0,
            "the player grabbed the coin first (`Player.cs:35249-35254`)"
        );
        assert!(app.items.is_empty(), "the coin left the world");
        assert!(
            app.equip.coins.iter().any(|s| s.kind == 71 && s.count == 10),
            "the player picked the coin up"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateItems),
            UnifiedRandom::new(4242),
            "no revenge draws: the coin was gone before the monster arm"
        );
    }
}

#[cfg(test)]
mod lava_burn_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::ItemDrop;
    use crate::npc::{Npc, NpcKind};
    use tr_core::tile::{FLAG_ACTIVE, LiquidKind, Tile};
    use tr_core::world::World;

    /// A hell world with the lava pool at rows 498-499, columns 190-210
    /// (the `hell_world` shape from the voodoo tests).
    fn hell_world() -> World {
        let mut w = World::new("hell".into(), 400, 700);
        for x in 0..w.width {
            for y in 500..w.height {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for x in 190..210 {
            for y in 498..500 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
                w.tiles[i].liquid = 255;
                w.tiles[i].set_liquid_kind(LiquidKind::Lava);
            }
        }
        w.compute_column_surface();
        w
    }

    #[test]
    fn rare0_drops_burn_in_lava_and_the_immune_set_survives() {
        // `CheckLavaDeath`'s non-doll arm: the rare-0 drop vanishes, the
        // lava-immune set (318 = the Obsidian Skin-ish row family, 173-175
        // = the ores...) and the rare-1+ drops survive.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = hell_world();
        let mut player = crate::player::Player::spawn(&app.world);
        // Far from the lava pool (S1-P-i47): `GrabItems` runs BEFORE the
        // item physics in the C# too — a player standing over the drops
        // would pick them up before they burn.
        player.x = 150.0 * TILE_PX;
        player.y = 496.0 * TILE_PX;
        app.player = Some(player);
        // The rare-0 dirt block: burns.
        app.items.push(ItemDrop::new(
            2,
            1,
            0,
            200.0 * TILE_PX,
            498.0 * TILE_PX,
            0.0,
            0.0,
            0.0,
        ));
        // The lava-immune obsidian (173): survives.
        app.items.push(ItemDrop::new(
            173,
            1,
            0,
            201.0 * TILE_PX,
            498.0 * TILE_PX,
            0.0,
            0.0,
            0.0,
        ));
        // A rare-1+ drop: survives (the rarity gate).
        let rare_item = (200..500)
            .find_map(|id| registry::get(id).filter(|d| d.rare >= 1))
            .expect("a rare row");
        app.items.push(ItemDrop::new(
            rare_item.id,
            1,
            0,
            202.0 * TILE_PX,
            498.0 * TILE_PX,
            0.0,
            0.0,
            0.0,
        ));
        let before = app.items.len();
        update_items(&mut app, 1.0 / 60.0);
        assert!(
            !app.items.iter().any(|it| it.kind == 2),
            "the rare-0 dirt burned"
        );
        assert!(
            app.items.iter().any(|it| it.kind == 173),
            "the immune obsidian survived"
        );
        assert!(
            app.items.iter().any(|it| it.kind == rare_item.id),
            "the rare drop survived"
        );
        let _ = before;
    }

    #[test]
    fn the_doll_still_triggers_the_sacrifice() {
        // The voodoo arm rides the same lava read (M4-BOSS-6c): the doll
        // does NOT burn silently — the sacrifice runs (the Guide dies, the
        // wall spawns).
        let mut app = flow_app(None, vec![], vec![]);
        app.world = hell_world();
        let mut player = crate::player::Player::spawn(&app.world);
        // Out of grab range (S1-P-i47) — the doll must reach the lava, not
        // the player's inventory.
        player.x = 150.0 * TILE_PX;
        player.y = 496.0 * TILE_PX;
        app.player = Some(player);
        let mut guide = Npc::new(NpcKind::Guide, 196.0 * TILE_PX, 496.0 * TILE_PX, 1, 0.0);
        guide.hp = guide.max_hp;
        app.npcs.push(guide);
        app.items.push(ItemDrop::new(
            267,
            1,
            0,
            200.0 * TILE_PX,
            498.0 * TILE_PX,
            0.0,
            0.0,
            0.0,
        ));
        update_items(&mut app, 1.0 / 60.0);
        assert!(
            app.npcs
                .iter()
                .all(|n| n.kind != NpcKind::Guide || n.hp <= 0),
            "the sacrifice ran"
        );
        assert!(
            app.npcs.iter().any(|n| n.kind == NpcKind::WallOfFlesh),
            "the wall awoke"
        );
    }

    /// A05-0149 — `VoodooDollLavaDeath` credits the bestiary for the killed
    /// Guide (`WorldItem.cs:724-729`: `if (IsNPCValidForBestiaryKillCredit())
    /// RegisterKill(npc)` before `StrikeNPCNoInteraction`), regardless of
    /// `GetWereThereAnyInteractions` (the dead batch's own NPCLoot gate).
    #[test]
    fn a05_0149_voodoo_doll_kill_credits_the_bestiary() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = hell_world();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 150.0 * TILE_PX;
        player.y = 496.0 * TILE_PX;
        app.player = Some(player);
        let mut guide = Npc::new(NpcKind::Guide, 196.0 * TILE_PX, 496.0 * TILE_PX, 1, 0.0);
        guide.hp = guide.max_hp;
        guide.player_interaction = [false; 256];
        app.npcs.push(guide);
        app.items.push(ItemDrop::new(
            267,
            1,
            0,
            200.0 * TILE_PX,
            498.0 * TILE_PX,
            0.0,
            0.0,
            0.0,
        ));
        assert_eq!(app.bestiary.kills.get_kill_count("Guide"), 0);
        update_items(&mut app, 1.0 / 60.0);
        assert!(
            app.npcs
                .iter()
                .all(|n| n.kind != NpcKind::Guide || n.hp <= 0),
            "the sacrifice ran"
        );
        assert_eq!(
            app.bestiary.kills.get_kill_count("Guide"),
            1,
            "the voodoo kill registers the Guide bestiary credit"
        );
    }

    /// W4-g15 lane 5 — the reservation gate (`WorldItem.cs:694` / `:159`):
    /// a drop reserved for ANOTHER peer neither burns in lava nor combines
    /// with its neighbours — the `:167` equal-reservation term refuses to
    /// merge an unreserved neighbour into it. The port's `net_reserved` map
    /// carries the MP reservation; SP leaves it empty (the gate is vacuous
    /// there).
    #[test]
    fn w4_g15_a_foreign_reserved_drop_neither_burns_nor_combines() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = hell_world();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 150.0 * TILE_PX;
        player.y = 496.0 * TILE_PX;
        app.player = Some(player);
        // Two rare-0 dirt drops inside the 30 px merge window, both in the
        // lava pool: slot 0 is UNRESERVED, slot 1 is reserved for peer 3
        // (not us, not 255). Putting the unreserved stack in the lower slot
        // makes its upward combine scan reach slot 1, so the `:167`
        // equal-reservation gate is exercised.
        app.items.push(ItemDrop::new(
            2, 5, 0, 200.0 * TILE_PX, 498.0 * TILE_PX, 0.0, 0.0, 0.0,
        ));
        app.items.push(ItemDrop::new(
            2, 3, 0, 200.0 * TILE_PX + 10.0, 498.0 * TILE_PX, 0.0, 0.0, 0.0,
        ));
        app.net_reserved.insert(1, (3, 15));
        update_items(&mut app, 1.0 / 60.0);
        // Slot 0 scans slot 1 but the reservations differ (`:167`), so the
        // stacks do not combine; `CheckLavaDeath` burns the unreserved slot 0
        // and skips the foreign-reserved slot 1 (`:694`).
        assert_eq!(app.items.len(), 1, "only the reserved drop survived the lava");
        assert_eq!(app.items[0].count, 3, "and did not combine (:167)");
        // The reservation cleared: the remaining reserved drop burns (the
        // player is far outside the grab rectangle, so the grab pass never
        // touches it — the lava check is the only consumer).
        app.net_reserved.clear();
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the unreserved drop burned");
    }

    /// A05-0068 — `playerIndexTheItemIsReservedFor != Main.myPlayer`
    /// (`WorldItem.cs:534`, `:694`, `:159`): in multiplayer (host 2 / client
    /// 1) an unreserved drop (255 — no `net_reserved` entry) is not the local
    /// player's; only singleplayer (netMode 0) reads 255/absent as local.
    #[test]
    fn a05_0068_host_unreserved_drop_skips_the_local_player_gates() {
        let empty = std::collections::HashMap::new();
        let mut map = std::collections::HashMap::new();
        map.insert(0i16, (0u8, 15u32));
        map.insert(1i16, (255u8, 15u32));
        map.insert(2i16, (3u8, 15u32));
        assert!(!reserved_elsewhere(&empty, 0, 0, 0), "SP absent = local");
        assert!(!reserved_elsewhere(&map, 0, 1, 0), "SP 255 = local");
        assert!(reserved_elsewhere(&map, 0, 2, 0), "SP foreign = elsewhere");
        for role in [1u8, 2u8] {
            assert!(
                reserved_elsewhere(&empty, 0, 0, role),
                "MP absent = 255 = elsewhere"
            );
            assert!(reserved_elsewhere(&map, 0, 1, role), "MP 255 = elsewhere");
            assert!(!reserved_elsewhere(&map, 0, 0, role), "MP local reservation");
            assert!(reserved_elsewhere(&map, 0, 2, role), "MP foreign = elsewhere");
        }
        // Host integration: a rare-0 drop in lava whose reservation is 255
        // survives CheckLavaDeath (`:694`); reserved for the host's player it burns.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = hell_world();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 150.0 * TILE_PX;
        player.y = 496.0 * TILE_PX;
        app.player = Some(player);
        app.net = NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        app.items.push(ItemDrop::new(
            2,
            1,
            0,
            200.0 * TILE_PX,
            498.0 * TILE_PX,
            0.0,
            0.0,
            0.0,
        ));
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.items.len(),
            1,
            "host: reservation 255 != Main.myPlayer -> CheckLavaDeath early-returns"
        );
        let me = app.local_id as u8;
        app.net_reserved.insert(0, (me, 15));
        update_items(&mut app, 1.0 / 60.0);
        assert!(
            app.items.is_empty(),
            "host: the drop reserved for the local player burns"
        );
    }
}

#[cfg(test)]
mod make_a_wish_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::ItemDrop;
    use crate::player::Player;

    /// A desert world with a water pool at rows 18-19, columns 18-22; the
    /// player stands in the desert (the scene flag is set directly — the
    /// grant reads `scene_metrics.zone_desert`, the last-scan convention).
    fn desert_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = tr_core::world::World::new("desert".into(), 40, 40);
        for x in 18..22 {
            for y in 18..20 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
                w.tiles[i].set_liquid_kind(tr_core::tile::LiquidKind::Water);
            }
        }
        w.compute_column_surface();
        app.world = w;
        let mut player = Player::spawn(&app.world);
        // Far from the coin (outside the grab rectangle) so the grab pass
        // never touches it — the grant is the only consumer.
        player.x = 2.0 * TILE_PX;
        player.y = 10.0 * TILE_PX;
        app.player = Some(player);
        app.scene_metrics.zone_desert = true;
        // The listener at the coin so the positioned RainbowBoulder cue is
        // audible (the attenuation gate, `sound.rs:105`'s 2500 px).
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (20.0 * TILE_PX, 18.0 * TILE_PX),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app
    }

    /// A wet, single-stack, grab-delayed platinum coin in the desert grants
    /// the five Heroicis pieces as shimmered items with the alternating
    /// ±itemNumber X spread, and plays the RainbowBoulder cue.
    #[test]
    fn w4_g15_a_wet_desert_platinum_coin_grants_the_heroicis_set() {
        let mut app = desert_app();
        let mut coin = ItemDrop::new(74, 1, 0, 20.0 * TILE_PX, 18.0 * TILE_PX, 0.0, 0.0, 0.0);
        coin.wet = true;
        coin.apply_grab_delay(0); // a player drop, named-player delay
        app.items.push(coin);
        let before = app.audio.played_count();
        try_granting_make_a_wish_set(&mut app);
        assert!(!app.items.iter().any(|it| it.kind == 74), "the coin consumed");
        let pieces: Vec<&ItemDrop> = app
            .items
            .iter()
            .filter(|it| matches!(it.kind, 5655 | 5656 | 5657 | 5658 | 5661))
            .collect();
        assert_eq!(pieces.len(), 5, "the five pieces spawned");
        for (num, p) in pieces.iter().enumerate() {
            assert!(p.shimmered && p.shimmer_wet && p.wet, "the modifier flags");
            assert_eq!(p.shimmer_time, 1.0);
            let vx = num as f32 * ((num % 2 * 2) as f32 - 1.0);
            assert_eq!(p.vel.x, vx, "the ±itemNumber spread (0,+1,-2,+3,-4)");
            assert_eq!(p.vel.y, 0.0);
        }
        assert!(app.audio.played_count() > before, "the RainbowBoulder cue");
    }

    /// The gate row (`WorldItem.cs:602`): a dry coin, a multi-stack, a
    /// shimmer-wet coin, an all-players-delayed coin, or a non-desert player
    /// all refuse the grant (the zero-delay case is covered by
    /// `c2792_zero_grab_delay_does_not_grant`).
    #[test]
    fn w4_g15_the_wish_gate_refuses_the_wrong_states() {
        // Dry coin.
        let mut app = desert_app();
        let mut coin = ItemDrop::new(74, 1, 0, 20.0 * TILE_PX, 18.0 * TILE_PX, 0.0, 0.0, 0.0);
        coin.apply_grab_delay(0);
        app.items.push(coin);
        try_granting_make_a_wish_set(&mut app);
        assert!(app.items.iter().any(|it| it.kind == 74), "dry refuses");
        // Multi-stack.
        let mut app = desert_app();
        let mut coin = ItemDrop::new(74, 2, 0, 20.0 * TILE_PX, 18.0 * TILE_PX, 0.0, 0.0, 0.0);
        coin.wet = true;
        coin.apply_grab_delay(0);
        app.items.push(coin);
        try_granting_make_a_wish_set(&mut app);
        assert!(app.items.iter().any(|it| it.kind == 74), "stack != 1 refuses");
        // Shimmer-wet.
        let mut app = desert_app();
        let mut coin = ItemDrop::new(74, 1, 0, 20.0 * TILE_PX, 18.0 * TILE_PX, 0.0, 0.0, 0.0);
        coin.wet = true;
        coin.shimmer_wet = true;
        coin.apply_grab_delay(0);
        app.items.push(coin);
        try_granting_make_a_wish_set(&mut app);
        assert!(app.items.iter().any(|it| it.kind == 74), "shimmerWet refuses");
        // All-players delay (255).
        let mut app = desert_app();
        let mut coin = ItemDrop::new(74, 1, 0, 20.0 * TILE_PX, 18.0 * TILE_PX, 0.0, 0.0, 0.0);
        coin.wet = true;
        coin.apply_grab_delay(255);
        app.items.push(coin);
        try_granting_make_a_wish_set(&mut app);
        assert!(app.items.iter().any(|it| it.kind == 74), "255 delay refuses");
        // Non-desert.
        let mut app = desert_app();
        app.scene_metrics.zone_desert = false;
        let mut coin = ItemDrop::new(74, 1, 0, 20.0 * TILE_PX, 18.0 * TILE_PX, 0.0, 0.0, 0.0);
        coin.wet = true;
        coin.apply_grab_delay(0);
        app.items.push(coin);
        try_granting_make_a_wish_set(&mut app);
        assert!(app.items.iter().any(|it| it.kind == 74), "non-desert refuses");
    }

    /// A05-0148 — `TryGrantingMakeAWishSet` reads the CLOSEST player's
    /// `ZoneDesert` (`Player.FindClosest(position, width, height)`,
    /// `Player.cs:4939-4967` + `WorldItem.cs:604-605`), not the local
    /// player's metrics: picking is the first active slot, then the
    /// `active && !dead` slot with the smallest Manhattan centre distance
    /// (strict `<`, ties keep the lower slot).
    #[test]
    fn a05_0148_make_a_wish_uses_the_closest_players_desert_zone() {
        let row = |slot, cx, cy, active, dead, zone_desert| MakeAWishPlayer {
            slot,
            cx,
            cy,
            active,
            dead,
            zone_desert,
        };
        let coin = Vec2::new(100.0, 100.0);
        // Local (slot 0) is not in the desert; remote (slot 2) is in the desert
        // and closer to the coin -> grants.
        let rows = vec![
            row(0, 400.0, 400.0, true, false, false),
            row(2, 110.0, 100.0, true, false, true),
        ];
        assert!(closest_make_a_wish_zone_desert(&rows, coin), "closest peer in desert");
        // Local is closer -> its non-desert refuses even though the peer is in the desert.
        let rows = vec![
            row(0, 120.0, 100.0, true, false, false),
            row(2, 500.0, 500.0, true, false, true),
        ];
        assert!(!closest_make_a_wish_zone_desert(&rows, coin), "closest local not in desert");
        // A dead slot is skipped by the distance scan; the live peer wins.
        let rows = vec![
            row(0, 101.0, 100.0, true, true, false),
            row(2, 110.0, 100.0, true, false, true),
        ];
        assert!(closest_make_a_wish_zone_desert(&rows, coin), "dead slot skipped");
        // No active player at all -> the grant is refused.
        let rows = vec![row(0, 100.0, 100.0, false, false, true)];
        assert!(!closest_make_a_wish_zone_desert(&rows, coin), "no active player refuses");
        // The snapshot reads the local player's center and scene flag.
        let app = desert_app();
        let snap = make_a_wish_players(&app);
        assert_eq!(snap.len(), 1);
        assert!(snap[0].active && !snap[0].dead && snap[0].zone_desert);
    }

    /// A 100x100 desert world with a water pool at rows 40-41, columns 30-33;
    /// the player stands far away. Large enough that the 20-tile fluff
    /// `CheckInWorld` gate keeps the coin alive across `update_items`.
    fn wish_update_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = tr_core::world::World::new("desert".into(), 100, 100);
        for x in 30..34 {
            for y in 40..42 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
                w.tiles[i].set_liquid_kind(tr_core::tile::LiquidKind::Water);
            }
        }
        w.compute_column_surface();
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 5.0 * TILE_PX;
        player.y = 10.0 * TILE_PX;
        app.player = Some(player);
        app.scene_metrics.zone_desert = true;
        app
    }

    /// c2792 — `WorldItem.UpdateItem` calls `TryGrantingMakeAWishSet`
    /// (`WorldItem.cs:423-426`) BEFORE `grabDelayTime--` (`WorldItem.cs:450-453`),
    /// so a coin on its LAST delay tick (`grab_delay_time == 1` pre-decrement)
    /// still grants. `update_items` snapshots the pre value around
    /// `drop.update` and defers the decrement to the end of the tick.
    #[test]
    fn c2792_the_expiry_tick_grants_before_the_grab_delay_decrement() {
        let mut app = wish_update_app();
        let mut coin = ItemDrop::new(74, 1, 0, 30.0 * TILE_PX, 40.0 * TILE_PX, 0.0, 0.0, 0.0);
        coin.wet = true;
        coin.apply_grab_delay(0); // a player drop, named-player delay
        coin.grab_delay_time = 1; // the last tick with grabDelayTime > 0
        app.items.push(coin);
        // A dry, delayed control drop (kind 71) for the deferred decrement.
        let mut control = ItemDrop::new(71, 1, 0, 25.0 * TILE_PX, 25.0 * TILE_PX, 0.0, 0.0, 0.0);
        control.apply_grab_delay(0);
        control.grab_delay_time = 5;
        app.items.push(control);
        update_items(&mut app, 1.0 / 60.0);
        assert!(
            !app.items.iter().any(|it| it.kind == 74),
            "pre-decrement grabDelayTime == 1 grants (`WorldItem.cs:602`)"
        );
        let pieces = app
            .items
            .iter()
            .filter(|it| matches!(it.kind, 5655 | 5656 | 5657 | 5658 | 5661))
            .count();
        assert_eq!(pieces, 5, "the five Heroicis pieces spawned");
        let survivor = app
            .items
            .iter()
            .find(|it| it.kind == 71)
            .expect("the dry control survives");
        assert_eq!(
            survivor.grab_delay_time, 4,
            "the deferred WorldItem.cs:450-453 decrement applied once"
        );
    }

    /// c2792 control — the grant gate is `grabDelayTime > 0`
    /// (`WorldItem.cs:602`): a coin whose delay already reached 0 (named-player
    /// flag still set) must NOT grant.
    #[test]
    fn c2792_zero_grab_delay_does_not_grant() {
        let mut app = wish_update_app();
        let mut coin = ItemDrop::new(74, 1, 0, 30.0 * TILE_PX, 40.0 * TILE_PX, 0.0, 0.0, 0.0);
        coin.wet = true;
        coin.apply_grab_delay(0);
        coin.grab_delay_time = 0; // delay already spent; named-player flag stays
        app.items.push(coin);
        update_items(&mut app, 1.0 / 60.0);
        assert!(
            app.items.iter().any(|it| it.kind == 74),
            "grabDelayTime == 0 refuses (`WorldItem.cs:602`)"
        );
        assert!(
            !app.items
                .iter()
                .any(|it| matches!(it.kind, 5655 | 5656 | 5657 | 5658 | 5661)),
            "no pieces spawn"
        );
    }
}

#[cfg(test)]
mod check_in_world_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::ItemDrop;
    use crate::player::Player;

    /// A 100x100 world with the spawn at (50, 50); the player stands far
    /// from the off-world drops so the grab pass never touches them.
    fn wide_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = tr_core::world::World::new("wide".into(), 100, 100);
        w.spawn_x = 50;
        w.spawn_y = 50;
        w.compute_column_surface();
        app.world = w;
        let mut player = Player::spawn(&app.world);
        // Far from every test drop (the grab rectangle is ~52 px) so the
        // grab pass never touches them — CheckInWorld is the only consumer.
        player.x = 50.0 * TILE_PX;
        player.y = 2.0 * TILE_PX;
        app.player = Some(player);
        app
    }

    /// `CheckInWorld` (`WorldItem.cs:582-598`): a rare-0 drop beyond the
    /// 20-tile fluff airs out; a boss bag (RecoverableImportantItem) is
    /// recovered to the spawn cell centre with zero velocity.
    #[test]
    fn w4_g15_off_world_drops_air_out_and_boss_bags_recover() {
        let mut app = wide_app();
        // A dirt drop at tile (5, 50) — inside the 20-tile fluff (x < 20).
        app.items.push(ItemDrop::new(2, 1, 0, 5.0 * TILE_PX, 50.0 * TILE_PX, 3.0, 0.0, 0.0));
        // A boss bag (3318) at tile (95, 50) — beyond width - 20 = 80.
        app.items.push(ItemDrop::new(3318, 1, 0, 95.0 * TILE_PX, 50.0 * TILE_PX, 3.0, 0.0, 0.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(!app.items.iter().any(|it| it.kind == 2), "the dirt aired out");
        let bag = app.items.iter().find(|it| it.kind == 3318).expect("the bag recovered");
        // The spawn cell (50, 50) centre = (50*16+8, 50*16+8); the drop's
        // top-left = centre - SIZE/2.
        let want = Vec2::new(50.0 * TILE_PX + 8.0 - crate::item::SIZE * 0.5, 50.0 * TILE_PX + 8.0 - crate::item::SIZE * 0.5);
        assert!((bag.pos - want).length() < 0.5, "recovered to the spawn, got {:?}", bag.pos);
        assert_eq!(bag.vel, Vec2::ZERO, "the velocity zeroed");
    }

    /// A drop INSIDE the fluff boundary is untouched (the gate is strict).
    #[test]
    fn w4_g15_a_drop_inside_the_fluff_survives() {
        let mut app = wide_app();
        // Tile (25, 50) — inside [20, 80).
        app.items.push(ItemDrop::new(2, 1, 0, 25.0 * TILE_PX, 50.0 * TILE_PX, 0.0, 0.0, 0.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.iter().any(|it| it.kind == 2), "the in-bounds drop survives");
    }
}

#[cfg(test)]
mod fill_bucket_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::ItemDrop;

    /// A surface world (worldSurface 60 > 50) with a wind-allowing wall (0)
    /// at the bucket's centre cell; the rain is on at full intensity.
    fn rain_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = tr_core::world::World::new("rain".into(), 100, 100);
        w.world_surface = 60.0;
        w.compute_column_surface();
        app.world = w;
        app
    }

    /// `TryFillBucket` (`WorldItem.cs:557-580`): the gate refuses when it is
    /// not raining, when there is no world surface (and no remix), when the
    /// drop is below the surface, or when the centre wall blocks wind. The
    /// draws are NOT consumed on a refused gate (the C# returns before them).
    #[test]
    fn w4_g15_the_fill_bucket_gate_refuses_the_wrong_states() {
        // Not raining.
        let mut app = rain_app();
        let mut b = ItemDrop::new(205, 3, 0, 50.0 * TILE_PX, 30.0 * TILE_PX, 0.0, 0.0, 0.0);
        let w = app.world.clone();
        try_fill_bucket(app.rngs.stream(crate::app::RngKey::UpdateItems), &mut b, &w, false, 1.0, true, false, 1);
        assert_eq!(b.kind, 205, "no rain refuses");
        // No world surface, no remix.
        let mut app = rain_app();
        let mut b = ItemDrop::new(205, 3, 0, 50.0 * TILE_PX, 30.0 * TILE_PX, 0.0, 0.0, 0.0);
        let w = app.world.clone();
        try_fill_bucket(app.rngs.stream(crate::app::RngKey::UpdateItems), &mut b, &w, true, 1.0, false, false, 1);
        assert_eq!(b.kind, 205, "no surface refuses");
        // Below the surface (tile y 70 > worldSurface 60).
        let mut app = rain_app();
        let mut b = ItemDrop::new(205, 3, 0, 50.0 * TILE_PX, 70.0 * TILE_PX, 0.0, 0.0, 0.0);
        let w = app.world.clone();
        try_fill_bucket(app.rngs.stream(crate::app::RngKey::UpdateItems), &mut b, &w, true, 1.0, true, false, 1);
        assert_eq!(b.kind, 205, "below surface refuses");
        // A wind-blocking wall (1) at the centre cell.
        let mut app = rain_app();
        let cx = (50.0 * TILE_PX + crate::item::SIZE * 0.5) as i32 / 16;
        let cy = (30.0 * TILE_PX + crate::item::SIZE * 0.5) as i32 / 16;
        let idx = app.world.index(cx, cy);
        app.world.tiles[idx].wall = 1;
        let mut b = ItemDrop::new(205, 3, 0, 50.0 * TILE_PX, 30.0 * TILE_PX, 0.0, 0.0, 0.0);
        let w = app.world.clone();
        try_fill_bucket(app.rngs.stream(crate::app::RngKey::UpdateItems), &mut b, &w, true, 1.0, true, false, 1);
        assert_eq!(b.kind, 205, "a blocking wall refuses");
    }

    /// A passing gate consumes the two draws in order (`Next(num3)` then
    /// `NextFloat`) and fills the bucket to 206 keeping the stack when both
    /// hit. The day-rate divisor scales num3 (600 / dayRate). A refused
    /// gate consumes NO draws (the C# returns before them).
    #[test]
    fn w4_g15_a_passing_gate_fills_the_bucket_and_keeps_the_stack() {
        // Find a seed whose first Next(600) == 0 (the dayRate-1 num3) so the
        // gate fires; maxRaining 1.0 makes the NextFloat arm always pass.
        let mut seed = 0;
        while tr_core::UnifiedRandom::new(seed).next_max(600) != 0 {
            seed += 1;
        }
        let mut app = rain_app();
        app.rngs.reset(seed);
        let mut b = ItemDrop::new(205, 7, 0, 50.0 * TILE_PX, 30.0 * TILE_PX, 0.0, 0.0, 0.0);
        let w = app.world.clone();
        try_fill_bucket(app.rngs.stream(crate::app::RngKey::UpdateItems), &mut b, &w, true, 1.0, true, false, 1);
        assert_eq!(b.kind, 206, "the bucket filled");
        assert_eq!(b.count, 7, "the stack kept (SetDefaults(206) + stack restore)");
        // The two draws ran in order: Next(600) then NextFloat. Replay them
        // on a witness seeded identically and confirm the stream advanced
        // by exactly those two (the next draw matches the witness's third).
        let mut witness = tr_core::UnifiedRandom::new(seed);
        let _ = witness.next_max(600);
        let _ = witness.next_float();
        let want_next = witness.next_max(1000);
        let got_next = app.rngs.stream(crate::app::RngKey::UpdateItems).next_max(1000);
        assert_eq!(got_next, want_next, "exactly two draws consumed, in order");
        // The day-rate divisor: dayRate 2 → num3 = 300. A seed whose first
        // Next(300) == 0 fires; the SAME seed's Next(600) may differ — the
        // divisor is load-bearing.
        let mut seed300 = 0;
        while tr_core::UnifiedRandom::new(seed300).next_max(300) != 0 {
            seed300 += 1;
        }
        let mut app = rain_app();
        app.rngs.reset(seed300);
        let mut b = ItemDrop::new(205, 1, 0, 50.0 * TILE_PX, 30.0 * TILE_PX, 0.0, 0.0, 0.0);
        let w = app.world.clone();
        try_fill_bucket(app.rngs.stream(crate::app::RngKey::UpdateItems), &mut b, &w, true, 1.0, true, false, 2);
        assert_eq!(b.kind, 206, "dayRate 2 → num3 300 fills on the 300-seed");
        // A refused gate (no rain) consumes NO draws.
        let mut app = rain_app();
        app.rngs.reset(seed);
        let mut b = ItemDrop::new(205, 1, 0, 50.0 * TILE_PX, 30.0 * TILE_PX, 0.0, 0.0, 0.0);
        let w = app.world.clone();
        try_fill_bucket(app.rngs.stream(crate::app::RngKey::UpdateItems), &mut b, &w, false, 1.0, true, false, 1);
        assert_eq!(b.kind, 205);
        let mut witness = tr_core::UnifiedRandom::new(seed);
        let want = witness.next_max(1000);
        let got = app.rngs.stream(crate::app::RngKey::UpdateItems).next_max(1000);
        assert_eq!(got, want, "a refused gate draws nothing");
    }
}

#[cfg(test)]
mod wet_seed_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::player::Player;
    use tr_core::tile::{LiquidKind, Tile};
    use tr_core::world::World;

    /// A 100x100 world with a stone floor at row 60 and a water pool at rows
    /// 58-59; the player stands far left so the grab pass never takes the
    /// drop parked at tile (30, 58).
    fn water_world() -> App {
        let mut w = World::new("wet".into(), 100, 100);
        for x in 0..100 {
            let i = w.index(x, 60);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            for y in 58..=59 {
                let j = w.index(x, y);
                w.tiles[j] = Tile::default();
                w.tiles[j].set_liquid_kind(LiquidKind::Water);
                w.tiles[j].liquid = 255;
            }
        }
        w.compute_column_surface();
        w.compute_chunks();
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 9.0 * TILE_PX;
        player.y = 57.0 * TILE_PX;
        app.player = Some(player);
        app.camera = Vec2::new(30.0 * TILE_PX, 58.0 * TILE_PX);
        app.gfx_quality.max_dust_to_draw = 6000;
        app
    }

    /// c2793 — C# `Item.NewItem` (`Item.cs:41929`) seeds
    /// `worldItem.wet = Collision.WetCollision(...)` at spawn, BEFORE the
    /// first `WorldItem.UpdateItem` reads the gravity ladder
    /// (`WorldItem.cs:388-405`). The port's world-less spawn seams
    /// (`spawn_item_drop_px` / `spawn_item_drop_at_with_prefix`) cannot probe
    /// the world and deliberately leave `wet = false`; the top of the first
    /// `update_items` pass re-derives it from the spawn position
    /// (`items.rs:309-328`) before grab/physics — so a drop spawned straight
    /// into water is wet on its first tick: the wet gravity arm applies at
    /// once and there is no phantom entry splash (`WorldItem.cs:891-898`
    /// requires `!wet`), so `wetCount` stays 0 and the `UpdateItems` stream is
    /// untouched (kind 2 is draw-free).
    #[test]
    fn a_worldless_spawn_is_dry_until_the_first_update_probe() {
        let mut app = water_world();
        let mut spawn_rng = tr_core::UnifiedRandom::new(777);
        // Box at tile (30, 58) — inside the 2-row water pool.
        spawn_item_drop_px(
            &mut app.items,
            &mut spawn_rng,
            2,
            1,
            Vec2::new(30.0 * TILE_PX, 58.0 * TILE_PX),
        );
        assert!(!app.items[0].wet, "the world-less spawn leaves wet false");
        *app.rngs.stream(RngKey::UpdateItems) = tr_core::UnifiedRandom::new(4242);
        update_items(&mut app, 1.0 / 60.0);
        assert!(
            app.items[0].wet,
            "the first-update wet seed (`Item.cs:41929`, deferred from the world-less spawn)"
        );
        assert_eq!(app.items[0].wet_count, 0, "no phantom entry splash cooldown");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateItems),
            tr_core::UnifiedRandom::new(4242),
            "no entry splash draw on the first tick"
        );
    }
}

#[cfg(test)]
mod copper_slime_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::ItemDrop;
    use crate::npc::{Npc, NpcKind};

    /// A world with a Blue Slime (the convertible kind 1) at (50, 50); the
    /// player stands far away so the grab pass never touches the drop.
    fn slime_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = tr_core::world::World::new("slime".into(), 100, 100);
        w.compute_column_surface();
        app.world = w;
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 2.0 * TILE_PX;
        player.y = 2.0 * TILE_PX;
        app.player = Some(player);
        let mut n = Npc::new(NpcKind::Slime, 50.0 * TILE_PX, 50.0 * TILE_PX, 1, 0.0);
        n.hp = n.max_hp;
        app.npcs.push(n);
        app
    }

    /// `GetPickedUpByMonsters_Special` (`WorldItem.cs:1098-1128`) +
    /// `NPC.TransformCopperSlime` (`NPC.cs:19208-19230`): a Copper Helmet (89)
    /// or Copper Shortsword (3507) — `ItemID.cs:1722` / `:8558` —
    /// overlapping the Blue Slime is consumed, the unlock flag rises and
    /// the first matching NPC becomes TownSlimeCopper (684) with the
    /// `TownSlimeTransform` particle (`UniqueInfoPiece = 1`). A
    /// non-convertible NPC (a Zombie, kind 3) refuses.
    #[test]
    fn w4_g15_a_copper_helmet_or_shortsword_on_a_blue_slime_raises_the_unlock() {
        let mut app = slime_app();
        // The drop's box overlaps the slime's (both at tile 50).
        let d = ItemDrop::new(89, 1, 0, 50.0 * TILE_PX, 50.0 * TILE_PX, 0.0, 0.0, 0.0);
        assert!(!app.world.unlocked_slime_copper_spawn);
        assert_eq!(
            copper_slime_pickup(&app.npcs, &d),
            Some(0),
            "the first convertible slime"
        );
        // The full tick consumes the drop, raises the flag and runs
        // `Transform(684)` (`NPC.cs:19221`) + the copper particle
        // (`NPC.cs:19222-19227`, `UniqueInfoPiece = 1`).
        app.gfx_quality.max_dust_to_draw = 6000;
        app.camera = Vec2::new(50.0 * TILE_PX, 50.0 * TILE_PX);
        app.items.push(d);
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the drop was consumed (`TurnToAirAndSync`)");
        assert!(app.world.unlocked_slime_copper_spawn, "the flag raised");
        assert_eq!(app.npcs.len(), 1, "no NPC added");
        assert_eq!(
            app.npcs[0].kind,
            NpcKind::TownSlimeCopper,
            "`Transform(684)` (`NPC.cs:19221`)"
        );
        assert!(
            app.dust.slots().iter().any(|d| d.active && d.dust_type == 43),
            "the TownSlimeTransform copper particle (UniqueInfoPiece = 1)"
        );
        // A second drop does NOT re-grant (the flag gates).
        app.items.push(ItemDrop::new(
            3507,
            1,
            0,
            50.0 * TILE_PX,
            50.0 * TILE_PX,
            0.0,
            0.0,
            0.0,
        ));
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "no second grant once unlocked");
        // The Copper Shortsword (3507) is the other kind; a non-convertible
        // NPC (a Zombie, kind 3) refuses.
        let mut app = slime_app();
        app.npcs[0].kind = NpcKind::Zombie;
        let d = ItemDrop::new(3507, 1, 0, 50.0 * TILE_PX, 50.0 * TILE_PX, 0.0, 0.0, 0.0);
        assert_eq!(
            copper_slime_pickup(&app.npcs, &d),
            None,
            "a zombie is not convertible"
        );
        assert!(!app.world.unlocked_slime_copper_spawn);
        // A drop far from the slime refuses (no hitbox overlap).
        let app = slime_app();
        let d = ItemDrop::new(89, 1, 0, 80.0 * TILE_PX, 50.0 * TILE_PX, 0.0, 0.0, 0.0);
        assert_eq!(
            copper_slime_pickup(&app.npcs, &d),
            None,
            "no overlap refuses"
        );
    }

    /// `WorldItem.cs:1103`: `(num == 89 || num == 3507) && !unlockedSlimeCopperSpawn`
    /// — the second kind (3507, the Copper Shortsword) converts a locked
    /// Blue Slime just like 89 (the Copper Helmet).
    #[test]
    fn w4_g15_copper_shortsword_3507_also_converts_a_locked_slime() {
        let mut app = slime_app();
        app.gfx_quality.max_dust_to_draw = 6000;
        app.camera = Vec2::new(50.0 * TILE_PX, 50.0 * TILE_PX);
        assert!(!app.world.unlocked_slime_copper_spawn);
        let d = ItemDrop::new(3507, 1, 0, 50.0 * TILE_PX, 50.0 * TILE_PX, 0.0, 0.0, 0.0);
        assert_eq!(
            copper_slime_pickup(&app.npcs, &d),
            Some(0),
            "3507 matches a locked Blue Slime"
        );
        app.items.push(d);
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the drop was consumed (`TurnToAirAndSync`)");
        assert!(app.world.unlocked_slime_copper_spawn, "the flag raised");
        assert_eq!(
            app.npcs[0].kind,
            NpcKind::TownSlimeCopper,
            "`Transform(684)` (`NPC.cs:19221`)"
        );
    }

    /// W4-g15 lane 5 — the `enemyGrabDelayTime` clock (`WorldItem.cs:28`,
    /// `:458-461`): the named-player ownership arm sets it to 100
    /// (`Item.cs:41949-41952`: `ReserveForLocalPlayer` ||
    /// `GrabDelayForLocalPlayer`), it decrements per update, and the monster
    /// grab gate (`WorldItem.cs:414`) refuses while it is positive. The all-players 255
    /// arm does NOT set it (its gate is ownership, not `GrabDelayForAllPlayers`).
    #[test]
    fn w4_g15_the_enemy_grab_delay_clock_gates_the_monster_pickup() {
        // Drive the spawn ownership path (`spawn_player_drop`,
        // `items.rs:2816-2820`): the named-player arm sets the clock, the
        // 255 all-players arm does not.
        let w = tr_core::world::World::new("t".into(), 32, 32);
        let mut rng = tr_core::UnifiedRandom::new(1);
        let mut named = Vec::new();
        spawn_player_drop(
            &mut named,
            &w,
            &mut rng,
            89,
            1,
            0,
            Vec2::new(16.0, 16.0),
            Vec2::ZERO,
            0,
        );
        assert_eq!(
            named[0].enemy_grab_delay_time, 100,
            "the named-player ownership arm sets 100"
        );
        let mut all_players = Vec::new();
        spawn_player_drop(
            &mut all_players,
            &w,
            &mut rng,
            89,
            1,
            0,
            Vec2::new(16.0, 16.0),
            Vec2::ZERO,
            crate::item::GRAB_DELAY_ALL,
        );
        assert_eq!(all_players[0].grab_delay_player, 255, "the all-players arm");
        assert_eq!(
            all_players[0].enemy_grab_delay_time, 0,
            "the 255 arm does not arm the monster clock"
        );
        let mut d255 = ItemDrop::new(89, 1, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
        d255.apply_grab_delay(255);
        assert_eq!(
            d255.enemy_grab_delay_time, 0,
            "apply_grab_delay(255) leaves enemy_grab_delay_time 0"
        );
        // The decrement: one update ticks the named-arm clock down.
        let mut d = named.remove(0);
        d.update(&w, 1.0 / 60.0);
        assert_eq!(d.enemy_grab_delay_time, 99, "the clock decrements");
        // The gate: a positive clock refuses the monster pickup even with
        // an overlapping convertible slime — the gate is the update_items
        // `WorldItem.cs:414` row (the scan helper itself does not read the clock).
        let mut app = slime_app();
        let mut coin = ItemDrop::new(89, 1, 0, 50.0 * TILE_PX, 50.0 * TILE_PX, 0.0, 0.0, 0.0);
        coin.enemy_grab_delay_time = 50;
        app.items.push(coin);
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "the positive clock refused the monster grab");
        assert!(!app.world.unlocked_slime_copper_spawn, "no unlock while delayed");
        // A zero clock allows the pickup (the scan fires, the flag lands
        // post-tick).
        app.items[0].enemy_grab_delay_time = 0;
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the zero clock allowed the monster grab");
        assert!(app.world.unlocked_slime_copper_spawn, "the unlock landed post-tick");
    }
}

#[cfg(test)]
mod pickup_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::{ItemDrop, EMPTY_SLOT};
    use crate::player::Player;
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::world::World;

    /// A grounded 100x100 world; the stone floor starts at row 60 and the
    /// player stands mid-world just above it. The world is deep/wide enough
    /// for `CheckInWorld`'s 20-tile fluff (`WorldGen.InWorld(pos, 20)`,
    /// `WorldItem.cs:582-598`) on BOTH axes — a 40x40 fixture put the player
    /// (x = 10, y = 18) and every drop at x/y inside the fluff bands, so the
    /// items pass aired them out before the assertions could see them.
    fn pickup_world() -> App {
        let mut w = World::new("pickup".into(), 100, 100);
        for x in 0..100 {
            for y in 60..100 {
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
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 50.0 * TILE_PX;
        player.y = 58.0 * TILE_PX;
        app.player = Some(player);
        app.inventory = std::array::from_fn(|_| EMPTY_SLOT);
        app
    }

    fn collectable_drop(kind: u16, count: u32, x: f32, y: f32) -> ItemDrop {
        let mut d = ItemDrop::new(kind, count, 0, x, y, 0.0, 0.0, 0.0);
        d.age = 1.0;
        d
    }

    #[test]
    fn pickup_transfers_the_stack_once() {
        // `S1-C-9`: the drop must add `remaining` (S1-C-9) exactly once to
        // the slot (`Player.cs:39875-39914`, GetItem_FillIntoOccupiedSlot).
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(3, 5, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the drop was consumed");
        let slot = app
            .inventory
            .iter()
            .find(|s| s.kind == 3)
            .expect("stone landed in inventory");
        assert_eq!(slot.count, 5, "the stack transferred once");
        assert_eq!(app.inventory.iter().filter(|s| s.kind == 3).count(), 1);
    }

    /// S13 (c2791) — `GetItemSettings.PickupItemFromWorld` has `NoText: false`
    /// (`GetItemSettings.cs:13`), so `Player.GetItem`'s fill arms call
    /// `PopupText.NewText(RegularItemPickup, newItem, Center, moved,
    /// noStack: false, LongText: false)` (`Player.cs:39671`/`:39685`/`:39704`
    /// ammo, `:39889`/`:39904`/`:39955` grid) under `Main.showItemText`
    /// (`PopupText.cs:196-199`). The pick-up settings row carries no
    /// `MakeNewAndShiny` (`GetItemSettings.cs:47-50` is only
    /// `ReturnItemShowAsNew`), so `new_and_shiny` stays clear.
    #[test]
    fn s13_item_pickup_spawns_the_popup_text() {
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(3, 5, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        let active: Vec<_> = app.popup_texts.texts.iter().filter(|t| t.active).collect();
        assert_eq!(active.len(), 1, "one popup for the accepted slot");
        let t = active[0];
        assert_eq!(t.name, crate::lang::item_name(3), "Item.AffixName()/Name");
        assert_eq!(t.display_text, format!("{} (5)", crate::lang::item_name(3)));
        assert_eq!(t.stack, 5);
        assert_eq!(t.context, crate::popup_text::Context::RegularItemPickup);
        assert_eq!(t.life_time, crate::popup_text::LIFE_TICKS, "longText false");
        let w = crate::ui::text::ui_font_width(&app.lookups, &t.display_text, 1.0)
            .unwrap_or(t.display_text.chars().count() as f32 * 8.0);
        let h = crate::ui::text::ui_font_height(&app.lookups, 1.0).unwrap_or(8.0);
        assert_eq!(
            t.position,
            [pc.0 - w * 0.5, pc.1 - h * 0.5],
            "centred on Player.Center (`PopupText.cs:321-322`)"
        );
        assert!(
            app.new_and_shiny.iter().all(|&s| !s),
            "GetItemSettings.PickupItemFromWorld has no MakeNewAndShiny"
        );
        // `Main.showItemText == false` (`settings.pickup_text`) suppresses it.
        let mut app = pickup_world();
        app.settings.pickup_text = false;
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(3, 5, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the pickup itself still happens");
        assert!(
            app.popup_texts.texts.iter().all(|t| !t.active),
            "showItemText off (`PopupText.cs:196-199`)"
        );
    }

    /// S13 (c2791) — the coin deposit calls
    /// `PopupText.NewText(RegularItemPickup, ...)` on each accepted fill
    /// (`Player.cs:39889`/`:39955`) and the pool builds the coin text
    /// (`PopupText.cs:334-388`): `coinText` set, `name` = `ValueToName`, the
    /// stack collapsed to 1 (`:355`).
    #[test]
    fn s13_coin_pickup_spawns_the_coin_popup_text() {
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(71, 30, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        let active: Vec<_> = app.popup_texts.texts.iter().filter(|t| t.active).collect();
        assert_eq!(active.len(), 1, "one coin popup");
        let t = active[0];
        assert!(t.coin_text, "coinText (`PopupText.cs:333`)");
        assert_eq!(t.coin_value, 30, "30 copper in the coin popup");
        assert_eq!(t.context, crate::popup_text::Context::RegularItemPickup);
        assert_eq!(t.stack, 1, "coin text collapses the stack (`:355`)");
    }

    /// S13 (c2791) — `GetItem_FillIntoOccupiedSlot_VoidBag` /
    /// `GetItem_FillEmptyInventorySlot_VoidBag` pass
    /// `PopupTextContext.ItemPickupToVoidContainer` (`Player.cs:39842`/
    /// `:39854`); the vault is `GetItem`'s LAST resort (`:39784`).
    #[test]
    fn s13_void_vault_pickup_uses_the_void_container_context() {
        let mut app = pickup_world();
        let mut player = app.player.take().unwrap();
        player.void_vault_enabled = true;
        let max_stack = crate::registry::max_stack(3);
        for slot in player.banks[3].iter_mut() {
            *slot = crate::item::ItemSlot {
                kind: 2,
                name: crate::registry::name(2),
                count: max_stack,
                prefix: 0,
            };
        }
        player.banks[3][0] = crate::item::ItemSlot {
            kind: 3,
            name: crate::registry::name(3),
            count: max_stack.saturating_sub(3),
            prefix: 0,
        };
        app.player = Some(player);
        for s in app.inventory.iter_mut() {
            *s = crate::item::ItemSlot {
                kind: 2,
                name: crate::registry::name(2),
                count: crate::registry::max_stack(2),
                prefix: 0,
            };
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(3, 5, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        let active: Vec<_> = app.popup_texts.texts.iter().filter(|t| t.active).collect();
        assert_eq!(active.len(), 1, "the merged void-bag popup");
        let t = active[0];
        assert_eq!(
            t.context,
            crate::popup_text::Context::ItemPickupToVoidContainer,
            "the void container context (`Player.cs:39842`)"
        );
        assert_eq!(t.name, crate::lang::item_name(3));
        assert_eq!(t.stack, 3, "the 3-stack the vault took");
        assert_eq!(t.display_text, format!("{} (3)", crate::lang::item_name(3)));
    }

    #[test]
    fn pickup_sends_only_the_overflow_to_the_vault_remainder_stays_in_world() {
        // `Player.cs:39784` / `GetItem_VoidVault` (`:39791`, S1-P-i47): the vault
        // is GetItem's LAST resort — the inventory passes run first. The
        // grid is full here, so the vault takes what fits (3) and the
        // leftover 2 stays in the WORLD drop (`PickupItem`'s `ReplaceWith`,
        // `Player.cs:35440`), never an over-full slot.
        let mut app = pickup_world();
        let mut player = app.player.take().unwrap();
        player.void_vault_enabled = true;
        let max_stack = crate::registry::max_stack(3);
        for slot in player.banks[3].iter_mut() {
            *slot = crate::item::ItemSlot {
                kind: 2,
                name: crate::registry::name(2),
                count: max_stack,
                prefix: 0,
            };
        }
        player.banks[3][0] = crate::item::ItemSlot {
            kind: 3,
            name: crate::registry::name(3),
            count: max_stack.saturating_sub(3),
            prefix: 0,
        };
        app.player = Some(player);
        // The grid is full of dirt — no inventory pass accepts the stone.
        for s in app.inventory.iter_mut() {
            *s = crate::item::ItemSlot {
                kind: 2,
                name: crate::registry::name(2),
                count: crate::registry::max_stack(2),
                prefix: 0,
            };
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(3, 5, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        let in_vault: u32 = app.player.as_ref().unwrap().banks[3]
            .iter()
            .filter(|s| s.kind == 3)
            .map(|s| s.count)
            .sum();
        let in_inv: u32 = app
            .inventory
            .iter()
            .filter(|s| s.kind == 3)
            .map(|s| s.count)
            .sum();
        assert_eq!(in_vault, max_stack, "the vault took exactly 3");
        assert_eq!(in_inv, 0, "the full grid took nothing");
        assert_eq!(app.items.len(), 1, "the surplus stays in the world");
        assert_eq!(app.items[0].count, 2, "5 - 3 = 2 left on the ground");
    }

    /// S1-P-i47 — `GrabItems`' pull half (`Player.cs:35256-35306`): a drop
    /// inside the grab rectangle but outside the hitbox is PULLED, not
    /// teleported — `PullItem_Common`'s 0.45/tick acceleration, the
    /// `being_grabbed` raw-velocity tick (`WorldItem.cs:434-444`), then the
    /// direct-hitbox pickup a few ticks later.
    #[test]
    fn the_grab_rectangle_pulls_before_the_hitbox_collects() {
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        // 30 px to the right of the player's centre: inside the 42 px
        // expanded rectangle, outside the 20x42 body.
        let mut d = ItemDrop::new(3, 5, 0, pc.0 + 30.0, pc.1, 0.0, 0.0, 0.0);
        d.vel = Vec2::ZERO;
        app.items.push(d);
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "not collected on the pull tick");
        // The pull: X accelerates -0.45 toward the player (left), the
        // grabbed tick applies it raw.
        let d = &app.items[0];
        assert!(d.vel.x < 0.0, "pulled left, vel {:?}", d.vel);
        assert!((d.vel.x + 0.45).abs() < 1e-5, "one 0.45 step, got {}", d.vel.x);
        // A few dozen ticks later the drop reaches the body and lands in
        // the inventory (the fall to the floor keeps it in the rectangle).
        for _ in 0..120 {
            update_items(&mut app, 1.0 / 60.0);
        }
        assert!(app.items.is_empty(), "the pull ended in a pickup");
        assert_eq!(
            app.inventory.iter().filter(|s| s.kind == 3).map(|s| s.count).sum::<u32>(),
            5
        );
    }

    /// S1-P-i47 — the grab delay (`WorldItem.cs:306-313`,
    /// `Player.cs:35243`): a `GrabDelayForLocalPlayer` drop refuses the
    /// grabber for 100 ticks, then collects normally.
    #[test]
    fn the_grab_delay_locks_the_drop_for_100_ticks() {
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        let mut d = ItemDrop::new(3, 5, 0, pc.0 - 4.0, pc.1 - 4.0, 0.0, 0.0, 0.0);
        d.apply_grab_delay(app.local_id as u8);
        app.items.push(d);
        for tick in 0..99 {
            update_items(&mut app, 1.0 / 60.0);
            assert_eq!(app.items.len(), 1, "still locked at tick {}", tick);
        }
        // Tick 100: the delay hit 0 on the 100th update — the NEXT grab
        // pass collects (the decrement runs after the grab gate).
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.items[0].grab_delay_time, 0);
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the lock expired");
        assert_eq!(
            app.inventory.iter().filter(|s| s.kind == 3).map(|s| s.count).sum::<u32>(),
            5
        );
    }

    /// S1-P-i47 — `ItemSpace` gates the PULL (`Player.cs:35262-35266`): a
    /// full inventory (and no vault) leaves the drop lying — no pull, no
    /// velocity.
    #[test]
    fn a_full_inventory_refuses_the_pull() {
        let mut app = pickup_world();
        for s in app.inventory.iter_mut() {
            *s = crate::item::ItemSlot {
                kind: 2,
                name: crate::registry::name(2),
                count: crate::registry::max_stack(2),
                prefix: 0,
            };
        }
        let pc = app.player.as_ref().unwrap().center();
        let mut d = ItemDrop::new(3, 5, 0, pc.0 + 30.0, pc.1, 0.0, 0.0, 0.0);
        d.vel = Vec2::ZERO;
        app.items.push(d);
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1);
        assert!(!app.items[0].being_grabbed, "no pull without room");
        assert_eq!(app.items[0].vel.x, 0.0, "the velocity stayed untouched");
    }

    /// S1-P-i47 — `Player.cs:27612-27615`: a dead player grabs nothing.
    #[test]
    fn a_dead_player_grabs_nothing() {
        let mut app = pickup_world();
        app.player.as_mut().unwrap().dead = true;
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(3, 5, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "the death drop lies until respawn");
        assert!(app.inventory.iter().all(|s| s.count == 0));
    }

    /// S1-P-i47 — the world stack merge (`WorldItem.TryCombiningIntoNearbyItems`
    /// `:157-186`) inside the items pass: two wood drops within 30 px
    /// combine into one, away from the player.
    #[test]
    fn nearby_world_drops_merge_in_the_items_pass() {
        let mut app = pickup_world();
        // Park the player far away (x = 50 tiles); the drops at x = 30.
        let mut a = ItemDrop::new(9, 10, 0, 30.0 * TILE_PX, 59.0 * TILE_PX, 0.0, 0.0, 0.0);
        a.vel = Vec2::ZERO;
        let mut b = ItemDrop::new(9, 7, 0, 30.0 * TILE_PX + 10.0, 59.0 * TILE_PX, 0.0, 0.0, 0.0);
        b.vel = Vec2::ZERO;
        app.items.push(a);
        app.items.push(b);
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "the source drained into the survivor");
        assert_eq!(app.items[0].count, 17);
        assert_eq!(app.items[0].kind, 9);
    }

    /// S1-P-i47 — the ammo routing end-to-end: an arrow drop lands in the
    /// ammo rows (`FillAmmo`, `Player.cs:39653-39717`), not the grid.
    #[test]
    fn an_arrow_drop_lands_in_the_ammo_rows() {
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(40, 12, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty());
        assert_eq!(app.equip.ammo[0].kind, 40);
        assert_eq!(app.equip.ammo[0].count, 12);
        assert!(app.inventory.iter().all(|s| s.count == 0), "the grid stayed out");
    }

    // --- S1-P-i50: the coin pickup routing + DoCoins ----------------------

    /// `Player.GetItem`'s isACoin arm (`Player.cs:39721-39733`): a coin
    /// drop fills the coin rows 50-53, NOT the hotbar/grid — the occupied
    /// merge first, then the empty fill DESCENDING (row 53 first).
    #[test]
    fn s1_p_i50_a_coin_drop_fills_the_coin_rows_not_the_grid() {
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(71, 30, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the coin was collected");
        // Empty coin rows fill descending: row 53 (index 3) takes it.
        assert_eq!(app.equip.coins[3].kind, 71);
        assert_eq!(app.equip.coins[3].count, 30);
        assert!(
            app.inventory.iter().all(|s| s.kind != 71),
            "no coin landed in the grid/hotbar"
        );
        // The purse mirror credits the copper value.
        assert_eq!(app.coins, 30, "30 copper into the purse mirror");
    }

    /// The occupied coin-row merge (`num2 = -4`, ascending): a partial row
    /// 50 soaks the drop before any empty row is touched.
    #[test]
    fn s1_p_i50_a_coin_drop_merges_into_a_partial_coin_row_first() {
        let mut app = pickup_world();
        app.equip.coins[0] = crate::item::ItemSlot {
            kind: 71,
            name: crate::registry::name(71),
            count: 40,
            prefix: 0,
        };
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(71, 30, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.equip.coins[0].count, 70, "40 + 30 into row 50");
        assert_eq!(app.equip.coins[3].count, 0, "no empty row touched");
    }

    /// `DoCoins` on pickup (`Player.cs:39893`/`:39909`, `:39635-39651`): a drop that fills a
    /// coin row to exactly 100 converts it to one of the next denomination.
    #[test]
    fn s1_p_i50_pickup_converts_a_full_coin_row_via_do_coins() {
        let mut app = pickup_world();
        app.equip.coins[0] = crate::item::ItemSlot {
            kind: 71,
            name: crate::registry::name(71),
            count: 95,
            prefix: 0,
        };
        // The mirror starts where the pre-seeded stacks' value stands (the
        // retry fix: the pickup credits only what the DROP carries — the
        // pre-existing 95 copper are already the mirror's, the C# has no
        // separate purse at all).
        app.coins = 95;
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(71, 5, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        // 95 + 5 = 100 copper → 1 silver in row 50.
        assert_eq!(app.equip.coins[0].kind, 72, "the row converted to silver");
        assert_eq!(app.equip.coins[0].count, 1);
        // The mirror credits the drop's 5 copper on top of the seeded 95.
        assert_eq!(app.coins, 100, "the mirror is value-based, not stack-based");
    }

    /// The 100:1 chain across denominations: 100 silver → 1 gold, and a
    /// platinum row never converts (`DoCoins`' guard excludes 74).
    #[test]
    fn s1_p_i50_the_conversion_chain_and_the_platinum_floor() {
        let mut app = pickup_world();
        app.equip.coins[1] = crate::item::ItemSlot {
            kind: 72,
            name: crate::registry::name(72),
            count: 99,
            prefix: 0,
        };
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(72, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.equip.coins[1].kind, 73, "100 silver → gold");
        assert_eq!(app.equip.coins[1].count, 1);
        // Platinum: a full 9999 row stays platinum (no type 75).
        let mut app = pickup_world();
        app.equip.coins[2] = crate::item::ItemSlot {
            kind: 74,
            name: crate::registry::name(74),
            count: 9998,
            prefix: 0,
        };
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(74, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.equip.coins[2].kind, 74, "platinum never converts");
        assert_eq!(app.equip.coins[2].count, 9999);
        // Platinum at exactly 100 reaches the type guard (`DoCoins`,
        // `Player.cs:39635-39651`: `type != 71 && != 72 && != 73` excludes
        // 74) instead of short-circuiting on the 9999 stack ceiling.
        let mut app = pickup_world();
        app.equip.coins[2] = crate::item::ItemSlot {
            kind: 74,
            name: crate::registry::name(74),
            count: 99,
            prefix: 0,
        };
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(74, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.equip.coins[2].kind, 74,
            "platinum at 100 stays platinum (DoCoins excludes 74)"
        );
        assert_eq!(app.equip.coins[2].count, 100);
    }

    /// S1-P-i50 (retry) — the immediate per-fill `DoCoins` ordering
    /// (`Player.cs:39893`/`:39909` fire INSIDE the occupied pass, before the
    /// empty pass `:39776-39782`): a 55-copper drop onto row 50 = 95 copper
    /// + row 51 = 99 silver (rows 52/53 occupied by platinum) fills row 50
    /// to 100 → converts to 1 silver → MERGES into row 51 (99 + 1 = 100
    /// silver → 1 gold), airing row 50 — and the 50-copper remainder then
    /// refills the AIRED row 50 in the descending empty pass (53/52/51 all
    /// occupied, 50 the first air). A deferred post-sweep would park the
    /// remainder in the GRID instead (row 50 still full at empty-pass time)
    /// — the placement differs, so the conversion must run per fill,
    /// exactly the C#.
    #[test]
    fn s1_p_i50_the_immediate_do_coins_lets_the_empty_pass_refill_the_aired_row() {
        let mut app = pickup_world();
        app.equip.coins[0] = crate::item::ItemSlot {
            kind: 71,
            name: crate::registry::name(71),
            count: 95,
            prefix: 0,
        };
        app.equip.coins[1] = crate::item::ItemSlot {
            kind: 72,
            name: crate::registry::name(72),
            count: 99,
            prefix: 0,
        };
        // Rows 52/53 occupied (platinum never merges with copper) so the
        // descending empty pass reaches the aired row 50 first.
        for k in [2usize, 3] {
            app.equip.coins[k] = crate::item::ItemSlot {
                kind: 74,
                name: crate::registry::name(74),
                count: 1,
                prefix: 0,
            };
        }
        // The mirror starts at the pre-seeded stacks' value: 95 + 99*100 +
        // 2*1_000_000 = 2,009,995 copper (the sibling test pins the same
        // invariant for its 95-copper row; the pickup credits only the drop).
        app.coins = 2_009_995;
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(71, 55, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the whole 55-stack was placed");
        // Row 51: 99 silver + the converted 1 → 100 silver → 1 gold.
        assert_eq!(app.equip.coins[1].kind, 73, "the chain reached gold");
        assert_eq!(app.equip.coins[1].count, 1);
        // Row 50: aired by the merge, then REFILLED by the empty pass with
        // the 50-copper remainder (the descending scan's first air).
        assert_eq!(app.equip.coins[0].kind, 71, "the remainder refilled row 50");
        assert_eq!(app.equip.coins[0].count, 50);
        assert!(
            app.inventory.iter().all(|s| s.kind != 71),
            "the deferred sweep would have parked it in the grid"
        );
        // The purse mirror: the pre-seeded 2,009,995 + the drop's 55.
        assert_eq!(app.coins, 2_010_050);
    }

    /// The Gold Ring's grab range on the world pickup (`GetItemGrabRange`,
    /// `Player.cs:35467-35473`): a coin 200 px out is collected with the ring,
    /// ignored without it. The drop sits in free air (above the floor) so
    /// the pull is not fought by ground friction.
    #[test]
    fn s1_p_i50_the_gold_ring_collects_a_far_coin_in_the_world() {
        // With the ring: the coin 200 px away is pulled and (over ticks)
        // collected.
        let mut app = pickup_world();
        app.player.as_mut().unwrap().gold_ring = true;
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(71, 5, pc.0 + 200.0, pc.1 - 60.0));
        for _ in 0..240 {
            update_items(&mut app, 1.0 / 60.0);
            if app.items.is_empty() {
                break;
            }
        }
        assert!(app.items.is_empty(), "the ring pulled the far coin in");
        assert!(
            app.equip.coins.iter().any(|s| s.kind == 71 && s.count == 5),
            "the coin landed in the coin rows"
        );
        // Without the ring: 200 px is beyond the base 42 — never collected.
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(71, 5, pc.0 + 200.0, pc.1 - 60.0));
        for _ in 0..240 {
            update_items(&mut app, 1.0 / 60.0);
        }
        assert_eq!(app.items.len(), 1, "the base magnet never reaches it");
    }
    // ---- S1-P-i52 — the heart/star pickup arms (written, NOT run) ----

    /// `Player.PickupItem`'s heart arm (`Player.cs:35392-35397`) + `Heal`
    /// (`:35449-35460`): the drop heals 20 capped at `statLifeMax2`, the
    /// HealLife text carries the RAW 20 (`HealEffect` runs BEFORE the cap),
    /// the drop airs out and NEVER enters the inventory (`IsAPickup`,
    /// `ItemID.cs:252` — the `:35392` arm precedes the `GetItem` walk).
    /// All three heart kinds (58/1734/1867) ride the same arm.
    #[test]
    fn s1_p_i52_the_heart_heals_twenty_capped_and_never_enters_inventory() {
        for kind in crate::item::HEART_KINDS {
            let mut app = pickup_world();
            {
                let p = app.player.as_mut().unwrap();
                p.max_hp = 100;
                p.hp = 95; // the cap eats 15 of the 20
            }
            let pc = app.player.as_ref().unwrap().center();
            app.items.push(collectable_drop(kind, 1, pc.0 - 4.0, pc.1 - 4.0));
            update_items(&mut app, 1.0 / 60.0);
            assert!(app.items.is_empty(), "kind {kind}: the heart aired out");
            assert_eq!(app.player.as_ref().unwrap().hp, 100, "kind {kind}: capped");
            assert!(
                app.inventory.iter().all(|s| s.count == 0),
                "kind {kind}: nothing entered the inventory"
            );
            // The HealLife text: RAW 20, the (100, 255, 100) colour.
            let t = app
                .combat_texts
                .iter()
                .find(|t| t.active)
                .expect("the heal text spawned");
            assert_eq!(t.text, "20");
            assert_eq!(t.color, crate::combat_text::HEAL_LIFE);
        }
    }

    /// The full-life heart is STILL consumed (`ItemSpace`'s `IsAPickup`
    /// short-circuit, `Player.cs:39542-39547` — no `statLife` gate exists in
    /// the grab chain): the heal caps at the max, the text still prints 20,
    /// the drop vanishes. This pins the census verdict — the vanilla does
    /// NOT leave a heart on the ground at full life.
    #[test]
    fn s1_p_i52_the_full_life_heart_is_consumed_not_refused() {
        let mut app = pickup_world();
        {
            let p = app.player.as_mut().unwrap();
            p.max_hp = 100;
            p.hp = 100;
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(58, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the heart is consumed at full life");
        assert_eq!(app.player.as_ref().unwrap().hp, 100);
        assert_eq!(
            app.combat_texts.iter().find(|t| t.active).unwrap().text,
            "20",
            "the RAW amount prints even when the cap eats all of it"
        );
    }

    /// `Player.PickupItem`'s star arm (`Player.cs:35398-35414`): +100 mana
    /// capped at `statManaMax2`, `TryApplyManaHeat(0.2f, 2f)` writes the
    /// latest pair (0.2, 120) and adds buff 396 for 120 ticks
    /// (`:52666-52674`), the HealMana text carries the RAW 100 (the cap
    /// comes after, `:35409-35412`). All three star kinds ride the arm.
    #[test]
    fn s1_p_i52_the_star_restores_hundred_mana_and_arms_mana_heat() {
        for kind in crate::item::STAR_KINDS {
            let mut app = pickup_world();
            {
                let p = app.player.as_mut().unwrap();
                p.mana_max = 200;
                p.mana = 150; // the cap eats 50 of the 100
            }
            let pc = app.player.as_ref().unwrap().center();
            app.items.push(collectable_drop(kind, 1, pc.0 - 4.0, pc.1 - 4.0));
            update_items(&mut app, 1.0 / 60.0);
            assert!(app.items.is_empty(), "kind {kind}: the star aired out");
            let p = app.player.as_ref().unwrap();
            assert_eq!(p.mana, 200, "kind {kind}: capped at statManaMax2");
            assert_eq!(p.latest_mana_potion_damage_bonus, 0.2);
            assert!(
                (p.latest_mana_potion_duration - 120.0).abs() < 1e-3,
                "kind {kind}: 2 s = 120 ticks"
            );
            let i = p.buffs.find_buff_index(396).expect("ManaHeat added");
            assert_eq!(
                p.buffs.buff_time[i], 120,
                "kind {kind}: (int)(2f * 60f) = 120 (the exact C# f32 product)"
            );
            assert!(
                app.inventory.iter().all(|s| s.count == 0),
                "kind {kind}: nothing entered the inventory"
            );
            let t = app
                .combat_texts
                .iter()
                .find(|t| t.active)
                .expect("the mana text spawned");
            assert_eq!(t.text, "100", "the RAW 100 prints before the cap");
            assert_eq!(t.color, crate::combat_text::HEAL_MANA);
        }
    }

    /// The full-mana star touched directly is consumed (`:35249-35254`'s
    /// intersects arm has no full-mana gate; only the PULL at `:35279`
    /// does): mana stays capped, buff 396 still refreshes.
    #[test]
    fn s1_p_i52_the_full_mana_star_is_consumed_on_touch() {
        let mut app = pickup_world();
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 200;
            p.mana = 200;
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(184, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the star is consumed at full mana");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 200);
        assert!(p.buffs.find_buff_index(396).is_some());
    }

    /// W4-d79 — the Mana Cloak star 4143 (`Player.cs:35415-35435`): the
    /// star arm's 50-mana twin — +50 capped, the same ManaHeat (0.2, 2 s)
    /// pair + buff 396, the RAW-50 HealMana text, the drop airs out and
    /// never enters the inventory. The full-mana touch still consumes
    /// (the `:35279` pull gate's flag2 list excludes 4143 entirely).
    #[test]
    fn w4_d79_the_mana_cloak_star_restores_fifty_and_arms_mana_heat() {
        let mut app = pickup_world();
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 200;
            p.mana = 180; // the cap eats 30 of the 50
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(4143, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the Mana Cloak star aired out");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 200, "capped at statManaMax2");
        assert_eq!(p.latest_mana_potion_damage_bonus, 0.2);
        assert!(
            (p.latest_mana_potion_duration - 120.0).abs() < 1e-3,
            "2 s = 120 ticks"
        );
        assert!(p.buffs.find_buff_index(396).is_some(), "ManaHeat added");
        assert!(
            app.inventory.iter().all(|s| s.count == 0),
            "nothing entered the inventory"
        );
        let t = app
            .combat_texts
            .iter()
            .find(|t| t.active)
            .expect("the mana text spawned");
        assert_eq!(t.text, "50", "the RAW 50 prints before the cap");
        assert_eq!(t.color, crate::combat_text::HEAL_MANA);
        // The full-mana touch: consumed, capped, heat refreshed.
        let mut app = pickup_world();
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 200;
            p.mana = 200;
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(4143, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "consumed at full mana");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 200);
        assert!(p.buffs.find_buff_index(396).is_some());
    }

    /// W4-d79 — the 4143 arm's RNG order: the case-7 pitch draw FIRST
    /// (`:35417`), then the ManaEffect text's two placement draws — the
    /// same three-draw contract as the heart/star witnesses above.
    #[test]
    fn w4_d79_the_mana_cloak_star_draws_ride_update_players_in_order() {
        use tr_core::unified_random::UnifiedRandom;
        let mut app = pickup_world();
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 200;
            p.mana = 100;
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(4143, 1, pc.0 - 4.0, pc.1 - 4.0));
        let seed = 0x4143_5152i32;
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        let mut witness = UnifiedRandom::new(seed);
        let _pitch = witness.next_range(-10, 11); // case 7 (`:725`)
        let _dx = witness.next_range(-10, 11); // width 20
        let _dy = witness.next_range(-21, 22); // height 42
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            witness.peek(),
            "exactly the chime + two placement draws, in the C# order"
        );
    }

    // W4-d79's `w4_d79_the_nebula_pickup_levels_the_matching_buff_family`
    // twin FOLDED into f49's set at batch-L (the S1 receipt: ONE set per
    // behaviour — `w4_f49_the_nebula_pickups_grant_their_family_buff_and_vanish`
    // below carries the same tier/sweep/independence assertions plus the
    // Player-field pins). The one-pitch RNG-order twin below is UNIQUE
    // (stream-exact) and stays.

    /// W4-d79 — the Nebula pickup's RNG order: the POSITIONED case-7 Grab
    /// draws ONE `Next(-10, 11)` pitch (`LegacySoundPlayer.cs:725`) on
    /// `UpdatePlayers` after the attenuation gate; `NebulaLevelup` draws
    /// nothing (the buff grant is RNG-free). Unlike the heart/star arms there
    /// is NO combat-text placement draw — the nebula arm spawns no text.
    #[test]
    fn w4_d79_the_nebula_pickup_draws_one_pitch_and_no_text() {
        use tr_core::unified_random::UnifiedRandom;
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(3455, 1, pc.0 - 4.0, pc.1 - 4.0));
        let seed = 0x0EB0_5152i32;
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        let mut witness = UnifiedRandom::new(seed);
        let _pitch = witness.next_range(-10, 11); // case 7 (`:725`)
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            witness.peek(),
            "exactly the one pitch draw — no text, no buff-grant draws"
        );
        assert!(app.combat_texts.iter().all(|t| !t.active), "no combat text");
    }

    /// The RNG order inside the heart pickup arm: the case-7 pitch draw
    /// (`LegacySoundPlayer.cs:725`, ONE `Next(-10, 11)`) comes FIRST (the
    /// `PlaySound(7)` at `:35394` precedes `Heal`), then the HealLife
    /// text's TWO placement draws (`CombatText.cs:88-89`). All ride
    /// `UpdatePlayers` (the `GrabItems` caller, the `Main.cs:17754` swap).
    /// The peek-twin witness: a same-seeded stream consumes exactly those
    /// three draws, in that order.
    #[test]
    fn s1_p_i52_the_heart_pickup_draws_ride_update_players_in_order() {
        use tr_core::unified_random::UnifiedRandom;
        let mut app = pickup_world();
        {
            let p = app.player.as_mut().unwrap();
            p.max_hp = 100;
            p.hp = 50;
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(58, 1, pc.0 - 4.0, pc.1 - 4.0));
        // Re-seed the named stream so the twin starts from the same state.
        let seed = 0x5152_5354i32;
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        let mut witness = UnifiedRandom::new(seed);
        let _pitch = witness.next_range(-10, 11); // case 7 (`:725`)
        // The text placement (`CombatText.cs:88-89`) at the player's box:
        // width 20 → Next(-10, 11); height 42 → Next(-21, 22).
        let _dx = witness.next_range(-10, 11);
        let _dy = witness.next_range(-21, 22);
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            witness.peek(),
            "exactly the chime + two placement draws, in the C# order"
        );
    }

    /// W4-f49 lane 12 — `PickupItem`'s Nebula arm (`Player.cs:35378-35391`):
    /// each of the trio consumes on touch, grants its family's tier-1 buff
    /// for 480 ticks via `NebulaLevelup` (the buffType rows
    /// `Item.cs:26200-26212`: 3453→179, 3454→173, 3455→176) and NEVER enters
    /// the inventory. The tier climbs on a second pickup of the same
    /// family. The d79 twin's Player-field + family-independence assertions
    /// folded in at batch-L (the S1 keep-one set). WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_f49_the_nebula_pickups_grant_their_family_buff_and_vanish() {
        for (kind, buff) in [(3453u16, 179i32), (3454, 173), (3455, 176)] {
            let mut app = pickup_world();
            let pc = app.player.as_ref().unwrap().center();
            app.items.push(collectable_drop(kind, 1, pc.0 - 4.0, pc.1 - 4.0));
            update_items(&mut app, 1.0 / 60.0);
            assert!(app.items.is_empty(), "kind {kind}: consumed on touch");
            let p = app.player.as_ref().unwrap();
            let i = p.buffs.find_buff_index(buff).expect("the tier-1 family buff");
            assert_eq!(p.buffs.buff_time[i], 480, "kind {kind}: the 480 window");
            // The Player-field grant (the d79 twin's pin — the same-tick
            // hint the regen bridge re-derives).
            let tier = match buff {
                179 => p.nebula_level_damage,
                173 => p.nebula_level_life,
                _ => p.nebula_level_mana,
            };
            assert_eq!(tier, 1, "kind {kind}: the Player-field tier");
            assert!(
                app.inventory.iter().all(|s| s.count == 0),
                "kind {kind}: nothing entered the inventory"
            );
            // A second pickup of the same family steps to tier 2.
            app.items.push(collectable_drop(kind, 1, pc.0 - 4.0, pc.1 - 4.0));
            update_items(&mut app, 1.0 / 60.0);
            let p = app.player.as_ref().unwrap();
            assert!(p.buffs.find_buff_index(buff).is_none(), "the tier-1 id aired");
            assert!(
                p.buffs.find_buff_index(buff + 1).is_some(),
                "kind {kind}: tier 2 granted"
            );
        }
        // The families are independent (the d79 twin's cross-family pin).
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(3453, 1, pc.0 - 4.0, pc.1 - 4.0));
        app.items.push(collectable_drop(3454, 1, pc.0 - 4.0, pc.1 - 4.0));
        app.items.push(collectable_drop(3455, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.nebula_level_damage, 1);
        assert_eq!(p.nebula_level_life, 1);
        assert_eq!(p.nebula_level_mana, 1);
    }

    /// W4-f49 lane 12 — the nebula PULL arm (`Player.cs:35285-35288`): a
    /// nebula drop inside the grab rectangle (the +100 range row,
    /// `:35494-35497`) but outside the hitbox rides `PullItem_Pickup(12f,
    /// 5)` — the same 12/5 blend as the mana-magnet star, NOT the common
    /// 0.75 pull. A resting drop 100 px right blends `(0*4 + (-12))/5` =
    /// -2.4 on the first grabbed tick. WRITTEN NOT RUN.
    #[test]
    fn w4_f49_the_nebula_pull_rides_the_twelve_five_blend() {
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        // 100 px right of the player centre - inside the 42+100 grab range,
        // outside the touch box. pos = centre - 8 (the 16x16 drop box,
        // WorldItem.cs:138 / item.rs SIZE = 16.0).
        let x0 = pc.0 + 92.0;
        app.items.push(collectable_drop(3455, 1, x0, pc.1 - 8.0));
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "pulled, not teleported");
        let d = &app.items[0];
        // The grabbed tick applies the blend raw (`WorldItem.cs:434-444`)
        // and clears the flag — the -2.4 velocity moved the drop 2.4 px.
        assert!(
            (d.vel.x - -2.4).abs() < 1e-3,
            "the 12/5 blend from rest: {}",
            d.vel.x
        );
        assert!(
            (d.pos.x - (x0 - 2.4)).abs() < 1e-3,
            "the raw-velocity tick: {}",
            d.pos.x
        );
        assert!(
            d.vel.y.abs() < 1e-6,
            "a horizontally aligned pull has no y velocity: {}",
            d.vel.y
        );
    }

    /// W4-f49 residuals - the manaMagnet chain END TO END (the 2221
    /// stale-note census): equipping the Celestial Cuffs 2221 arms
    /// `manaMagnet` through the real tick (`ApplyEquipFunctional`
    /// `Player.cs:15019-15042`, `ResetEffects` clear `:18592`), the grab
    /// pass feeds it into `GrabFlags`, the +300 star range row
    /// (`:35474-35477`) reaches a star 100 px out, and the 12/5 pull
    /// (`:35275-35278`) blends -2.4 from rest - NOT the common 0.75 pull.
    /// At FULL mana without a magic held item the star is not pulled at
    /// all (`:35279`); without the magnet the base 42 never reaches.
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_f49_the_cuffs_arm_the_star_magnet_end_to_end() {
        let mut app = pickup_world();
        {
            let mut p = app.player.take().unwrap();
            p.equipped[3] = 2221; // the Celestial Cuffs
            let w = app.world.clone();
            for _ in 0..2 {
                p.update(&w, crate::player::PlayerInput::default());
            }
            assert!(p.mana_magnet, "the equip pass armed the flag");
            assert!(p.magic_cuffs, "the cuffs' other half rides along");
            // The bar AFTER the ticks (Update rebases mana_max to the base
            // each tick); the magnet arm (:35275) wins over the :35279
            // full-mana gate regardless, so the exact bar does not gate
            // this pull - set it short for the census shape.
            p.mana_max = 200;
            p.mana = 150;
            app.player = Some(p);
        }
        let pc = app.player.as_ref().unwrap().center();
        let x0 = pc.0 + 92.0; // centre +100 (16x16 box) - inside 42+300, outside touch
        app.items.push(collectable_drop(184, 1, x0, pc.1 - 8.0));
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "pulled, not teleported");
        assert!(
            (app.items[0].vel.x - -2.4).abs() < 1e-3,
            "the 12/5 star blend: {}",
            app.items[0].vel.x
        );
        // Full mana, empty hand: the :35279 gate refuses the star pull.
        let mut app = pickup_world();
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 200;
            p.mana = 200;
        }
        let pc = app.player.as_ref().unwrap().center();
        let x0 = pc.0 + 92.0;
        app.items.push(collectable_drop(184, 1, x0, pc.1 - 8.0));
        update_items(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1);
        assert_eq!(
            app.items[0].vel.x, 0.0,
            "no magnet: no reach at 100 (gravity owns y alone)"
        );
        // With the magnet the full-mana gate does NOT apply (:35275 wins).
        {
            let p = app.player.as_mut().unwrap();
            p.mana_magnet = true;
        }
        update_items(&mut app, 1.0 / 60.0);
        assert!(
            app.items[0].vel.x < 0.0,
            "the magnet pulls at full mana: {}",
            app.items[0].vel.x
        );
    }

    /// W4-f49 residuals — the star pickup's mana-restock CUE census
    /// (`Player.PickupItem` `Player.cs:35400`): `PlaySound(7)` — the Grab
    /// chime, legacy id 7 (`SoundID.Grab`, `SoundID.cs`), UNPOSITIONED
    /// (no attenuation), ONE `Next(-10, 11) * 0.01` pitch draw
    /// (`LegacySoundPlayer.cs:725`) on the `UpdatePlayers` stream (the
    /// `GrabItems` swap, `Main.cs:17754`). NOT legacy Item style 23/25 —
    /// those are `sound_id 2` use cues; the pickup is the id-7 family.
    /// `ManaEffect` (`:4520-4527`) is TEXT-ONLY (no second cue). The heart
    /// (`:35394`) and the Mana Cloak star 4143 (`:35417`) ride the same
    /// unpositioned play; only the nebula trio is POSITIONED (`:35380`).
    /// The i52 arms call `audio.play_pickup_sound(false, UpdatePlayers)`
    /// verbatim — this witness pins the play fires (count +1) and the
    /// silent listener refuses it with NO draw spent. WRITTEN NOT RUN.
    #[test]
    fn w4_f49_the_star_pickup_plays_the_unpositioned_grab_chime() {
        let mut app = pickup_world();
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 200;
            p.mana = 0;
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(184, 1, pc.0 - 4.0, pc.1 - 4.0));
        let before = app.audio.played_count();
        let stream_before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek();
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the star was consumed");
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "ONE cue: the id-7 Grab play (ManaEffect adds no sound)"
        );
        assert_ne!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            stream_before,
            "the case-7 pitch draw spent on UpdatePlayers"
        );
        // The silent listener (`soundVolume == 0`, the case-7 refusal at
        // `LegacySoundPlayer.cs:369`): the star still restores, but NO cue
        // and NO draw (the gate precedes the pitch roll).
        let mut app = pickup_world();
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 200;
            p.mana = 0;
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(184, 1, pc.0 - 4.0, pc.1 - 4.0));
        let before = app.audio.played_count();
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the restore is not sound-gated");
        assert_eq!(app.player.as_ref().unwrap().mana, 100);
        assert_eq!(app.audio.played_count(), before, "the silent gate refused");
        // (The ManaEffect TEXT jitter still draws — CombatText.NewText's
        // two Next rolls, `CombatText.cs:88-89`, are not sound-gated; the
        // refused play spends NO pitch draw of its own.)
    }

    /// `Item.NewItem`'s seasonal remap (`Item.cs:41860-41906`): the branch
    /// order and the draw counts. Classic flags: no draw, no remap.
    /// Halloween alone: 58→1734, 184→1735, draw-free. Christmas alone:
    /// 58→1867, 184→1868, draw-free. Both: ONE `Next(2)` per remap.
    /// Anniversary: ONE `Next(3)` per remap, and it wins over the seasons.
    #[test]
    fn s1_p_i52_the_seasonal_remap_branches_and_draw_counts() {
        use tr_core::unified_random::UnifiedRandom;
        // Classic: identity, zero draws.
        let mut rng = UnifiedRandom::new(9);
        let peek = rng.peek();
        assert_eq!(seasonal_pickup_kind(58, false, false, false, &mut rng), 58);
        assert_eq!(seasonal_pickup_kind(184, false, false, false, &mut rng), 184);
        assert_eq!(seasonal_pickup_kind(12, false, true, true, &mut rng), 12);
        assert_eq!(rng.peek(), peek, "the classic + non-pickup arms draw nothing");
        // Halloween alone: deterministic, zero draws.
        let peek = rng.peek();
        assert_eq!(seasonal_pickup_kind(58, false, true, false, &mut rng), 1734);
        assert_eq!(seasonal_pickup_kind(184, false, true, false, &mut rng), 1735);
        assert_eq!(rng.peek(), peek);
        // Christmas alone: deterministic, zero draws.
        assert_eq!(seasonal_pickup_kind(58, false, false, true, &mut rng), 1867);
        assert_eq!(seasonal_pickup_kind(184, false, false, true, &mut rng), 1868);
        assert_eq!(rng.peek(), peek);
        // Both seasons: one Next(2) each, list order {1734, 1867}/{1735, 1868}.
        let mut rng = UnifiedRandom::new(9);
        let mut twin = UnifiedRandom::new(9);
        let h = seasonal_pickup_kind(58, false, true, true, &mut rng);
        assert_eq!(h, [1734u16, 1867][twin.next_max(2) as usize]);
        let s = seasonal_pickup_kind(184, false, true, true, &mut rng);
        assert_eq!(s, [1735u16, 1868][twin.next_max(2) as usize]);
        assert_eq!(rng.peek(), twin.peek(), "exactly two draws");
        // Anniversary wins over both seasons: one Next(3), the C# list
        // order {1734, 1867, 58}/{1735, 1868, 184} (`:41864`/`:41868`).
        let mut rng = UnifiedRandom::new(9);
        let mut twin = UnifiedRandom::new(9);
        let h = seasonal_pickup_kind(58, true, true, true, &mut rng);
        assert_eq!(h, [1734u16, 1867, 58][twin.next_max(3) as usize]);
        let s = seasonal_pickup_kind(184, true, false, false, &mut rng);
        assert_eq!(s, [1735u16, 1868, 184][twin.next_max(3) as usize]);
        assert_eq!(rng.peek(), twin.peek(), "the anniversary arm draws once per kind");
    }

    /// Audit 4 c25212-c25216 — the shared `Item.NewItem` spawn funnel runs
    /// the seasonal remap BEFORE the prefix/scatter draws, reading the
    /// installed world season flags (`install_season_flags`): a Halloween
    /// heart 58 spawns as 1734 with no remap draw; the tenth-anniversary
    /// `Next(3)` list can return 58 itself and must draw only ONCE.
    #[test]
    fn c25212_the_spawn_funnel_remaps_hearts_and_stars_once() {
        use tr_core::unified_random::UnifiedRandom;
        let mut w = tr_core::world::World::new("season".into(), 100, 100);
        w.halloween = true;
        w.xmas = false;
        install_season_flags(&w);
        let items = &mut Vec::new();
        let mut rng = UnifiedRandom::new(5);
        let mut twin = UnifiedRandom::new(5);
        spawn_item_drop_centre(items, &mut rng, 58, 1, Vec2::new(160.0, 160.0));
        assert_eq!(items[0].kind, 1734, "Halloween heart remaps before Prefix");
        let _ = twin.next_range(-30, 31);
        let _ = twin.next_range(-40, -15);
        assert_eq!(rng.peek(), twin.peek(), "deterministic remap draws nothing");
        let mut w = tr_core::world::World::new("tenth".into(), 100, 100);
        w.seeds.insert(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        install_season_flags(&w);
        let items = &mut Vec::new();
        let mut rng = UnifiedRandom::new(9);
        let mut twin = UnifiedRandom::new(9);
        spawn_item_drop_centre(items, &mut rng, 58, 1, Vec2::new(160.0, 160.0));
        let want = [1734u16, 1867, 58][twin.next_max(3) as usize];
        assert_eq!(items[0].kind, want, "anniversary heart list order");
        let _ = twin.next_range(-30, 31);
        let _ = twin.next_range(-40, -15);
        assert_eq!(
            rng.peek(),
            twin.peek(),
            "exactly one remap draw + one scatter pair (no double remap)"
        );
        // Restore the thread-local for any later test on this thread.
        install_season_flags(&tr_core::world::World::new("classic".into(), 100, 100));
    }

    /// A05-0009 — the asking client's half of `PickupItem`'s consume-on-touch
    /// arms (`Player.cs:35378-35435`): hearts / stars / the 4143 star apply
    /// to the local player (heal / mana + ManaHeat / combat text) and NEVER
    /// enter the inventory; the nebula trio is consumed without a `GetItem`
    /// fill (its tier bump rides the `102` relay on netMode 1); a regular
    /// drop still takes the `GetItem` fill path. `grant_client_pickup` is the
    /// client branch's per-drop call (`update_items`), so a 0 return is what
    /// makes the caller send `151` and hide the drop.
    #[test]
    fn a05_0009_client_pickup_consumables_apply_locally_and_never_enter_inventory() {
        // Heart 58: `Heal(20)` capped at max, RAW 20 text, not stored.
        let mut app = pickup_world();
        {
            let p = app.player.as_mut().unwrap();
            p.max_hp = 100;
            p.hp = 95; // the cap eats 15 of the 20
        }
        let drop = collectable_drop(58, 1, 0.0, 0.0);
        assert_eq!(grant_client_pickup(&mut app, &drop), 0, "heart is consumed");
        assert_eq!(app.player.as_ref().unwrap().hp, 100, "heal(20) capped");
        assert!(
            app.inventory.iter().all(|s| s.count == 0),
            "the heart never enters the inventory"
        );
        let t = app
            .combat_texts
            .iter()
            .find(|t| t.active)
            .expect("the HealLife text spawned");
        assert_eq!(t.text, "20");
        assert_eq!(t.color, crate::combat_text::HEAL_LIFE);

        // Star 184: `statMana += 100` capped, ManaHeat (0.2, 120) + buff
        // 396, RAW 100 HealMana text, not stored.
        let mut app = pickup_world();
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 200;
            p.mana = 150; // the cap eats 50 of the 100
        }
        let drop = collectable_drop(184, 1, 0.0, 0.0);
        assert_eq!(grant_client_pickup(&mut app, &drop), 0, "star is consumed");
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!(p.mana, 200, "capped at statManaMax2");
            assert_eq!(p.latest_mana_potion_damage_bonus, 0.2);
            assert!((p.latest_mana_potion_duration - 120.0).abs() < 1e-3);
            assert!(p.buffs.find_buff_index(396).is_some(), "ManaHeat added");
        }
        assert!(
            app.inventory.iter().all(|s| s.count == 0),
            "the star never enters the inventory"
        );
        let t = app
            .combat_texts
            .iter()
            .find(|t| t.active)
            .expect("the HealMana text spawned");
        assert_eq!(t.text, "100");
        assert_eq!(t.color, crate::combat_text::HEAL_MANA);

        // Mana Cloak star 4143: +50 mana, same ManaHeat, RAW 50 text.
        let mut app = pickup_world();
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 200;
            p.mana = 100;
        }
        let drop = collectable_drop(4143, 1, 0.0, 0.0);
        assert_eq!(grant_client_pickup(&mut app, &drop), 0, "4143 is consumed");
        {
            let p = app.player.as_ref().unwrap();
            assert_eq!(p.mana, 150, "+50 mana");
            assert!(p.buffs.find_buff_index(396).is_some(), "ManaHeat added");
        }
        assert!(app.inventory.iter().all(|s| s.count == 0));
        let t = app
            .combat_texts
            .iter()
            .find(|t| t.active)
            .expect("the HealMana text spawned");
        assert_eq!(t.text, "50");
        assert_eq!(t.color, crate::combat_text::HEAL_MANA);

        // Nebula trio 3453/3454/3455: consumed, never stored (the local
        // NebulaLevelup is the `102` relay's job on a client).
        for kind in [3453u16, 3454, 3455] {
            let mut app = pickup_world();
            let drop = collectable_drop(kind, 1, 0.0, 0.0);
            assert_eq!(
                grant_client_pickup(&mut app, &drop),
                0,
                "kind {kind}: nebula booster is consumed"
            );
            assert!(
                app.inventory.iter().all(|s| s.count == 0),
                "kind {kind}: never enters the inventory"
            );
            assert_eq!(app.player.as_ref().unwrap().nebula_level_life, 0);
        }

        // A regular drop still takes the GetItem fill path.
        let mut app = pickup_world();
        let drop = collectable_drop(3, 5, 0.0, 0.0);
        assert_eq!(grant_client_pickup(&mut app, &drop), 0, "dirt fits");
        assert!(
            app.inventory.iter().any(|s| s.kind == 3 && s.count == 5),
            "the regular GetItem path still fills the inventory"
        );
    }

    /// A09-0035 — the client's `Player.GrabItems` pull half (`Player.cs:35256-35306`):
    /// a drop inside the expanded grab rectangle (but outside the hitbox) is
    /// pulled locally (`being_grabbed` + `PullItem_Common`, then the grabbed
    /// arm moves the drop raw by the velocity) and the moved state is mirrored
    /// into the slot store `net_items` so `net_rebuild_lists` keeps it.
    #[test]
    fn a09_0035_client_pull_moves_drop_in_grab_rect_and_mirrors_net_items() {
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        // 30 px right of the player centre: inside the 42 px expanded grab
        // rectangle, outside the body hitbox.
        let drop = collectable_drop(3, 5, pc.0 + 30.0, pc.1 - crate::item::SIZE * 0.5);
        let start_x = drop.pos.x;
        app.items.push(drop.clone());
        app.net_items.insert(7, drop);
        client_pull_items(&mut app);
        let d = &app.items[0];
        assert!(
            (d.vel.x + 0.45).abs() < 1e-5,
            "one 0.45 PullItem_Common step toward the player, got {}",
            d.vel.x
        );
        assert!(!d.being_grabbed, "the grabbed arm consumed the flag");
        assert!(
            (d.pos.x - (start_x - 0.45)).abs() < 1e-4,
            "the grabbed arm moved the drop raw by its velocity: {}",
            d.pos.x
        );
        let nd = app.net_items.get(&7).expect("the slot entry");
        assert_eq!(nd.pos, d.pos, "the pull is mirrored into net_items.pos");
        assert_eq!(nd.vel, d.vel, "the pull is mirrored into net_items.vel");

        // Later ticks pull the drop into the body hitbox; direct overlap is
        // the caller's pickup arm, so `client_pull_items` stops moving it.
        let (ppx, ppy, pw, ph) = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y, p.width, p.height)
        };
        let mut ticks = 0;
        let overlaps = |it: &ItemDrop| {
            crate::item::rects_intersect(
                ppx,
                ppy,
                pw,
                ph,
                it.pos.x,
                it.pos.y,
                crate::item::SIZE,
                crate::item::SIZE,
            )
        };
        while !overlaps(&app.items[0]) {
            client_pull_items(&mut app);
            ticks += 1;
            assert!(ticks < 120, "the pull never reached the hitbox");
        }
        assert!(app.items[0].pos.x < start_x, "pulled toward the player");
        let at_hitbox = app.items[0].pos;
        client_pull_items(&mut app);
        assert_eq!(
            app.items[0].pos, at_hitbox,
            "a hitbox-overlapping drop is the pickup arm's, not the pull's"
        );

        // Outside the 42 px grab rectangle: no pull, no movement.
        let mut app = pickup_world();
        let pc = app.player.as_ref().unwrap().center();
        let far = collectable_drop(3, 5, pc.0 + 80.0, pc.1 - 8.0);
        let far_pos = far.pos;
        app.items.push(far.clone());
        app.net_items.insert(3, far);
        client_pull_items(&mut app);
        assert_eq!(app.items[0].pos, far_pos, "outside the grab rect: untouched");
        assert_eq!(app.items[0].vel, Vec2::ZERO);

        // The Gold Ring widens the coin grab range (+350) and switches on the
        // `PullItem_Pickup(12f, 5)` arm (`:35293-35296`).
        let mut app = pickup_world();
        app.player.as_mut().unwrap().gold_ring = true;
        let pc = app.player.as_ref().unwrap().center();
        let coin = collectable_drop(71, 1, pc.0 + 80.0, pc.1 - 8.0);
        app.items.push(coin.clone());
        app.net_items.insert(0, coin);
        client_pull_items(&mut app);
        let d = &app.items[0];
        // `(v * 4 + pull) / 5` with pull = 12 px/tick toward the player.
        assert!(
            (d.vel.x + 2.4).abs() < 1e-4,
            "gold-ring coin pull, got {}",
            d.vel.x
        );

        // A full inventory refuses the pull (`ItemSpace`, `:35262-35266`).
        let mut app = pickup_world();
        for s in app.inventory.iter_mut() {
            *s = crate::item::ItemSlot {
                kind: 2,
                name: crate::registry::name(2),
                count: crate::registry::max_stack(2),
                prefix: 0,
            };
        }
        let pc = app.player.as_ref().unwrap().center();
        let blocked = collectable_drop(3, 5, pc.0 + 30.0, pc.1 - 8.0);
        let blocked_pos = blocked.pos;
        app.items.push(blocked.clone());
        app.net_items.insert(0, blocked);
        client_pull_items(&mut app);
        assert_eq!(app.items[0].pos, blocked_pos, "no room: no pull");
        assert_eq!(app.items[0].vel, Vec2::ZERO);

        // Source pin: the client branch of `update_items` calls the pull.
        let src = include_str!("items.rs").replace("\r\n", "\n");
        let start = src
            .find("pub(crate) fn update_items(app: &mut App, dt: f32) {")
            .expect("update_items");
        let end = src[start..]
            .find("let splash_ctx = app.spawn_ctx();")
            .expect("client branch end")
            + start;
        let client_branch = &src[start..end];
        assert!(client_branch.contains("if app.is_client() {"));
        assert!(
            client_branch.contains("client_pull_items(app);"),
            "the client early-return branch runs the GrabItems pull half"
        );
    }

    /// A09-0198 — Host & Play's local heart/star pickup is the C#
    /// `netMode == 1` client half (`Player.cs:4511-4527`, `:35392-35414`):
    /// the floating HealLife/HealMana text spawns on the host's own screen
    /// (`CombatText.NewText` is not suppressed by the dispatch role 2) and
    /// the `35 PlayerHeal` / `43 ManaEffect` sends queue in the player outbox
    /// (drained by `drain_player_outbox_host` as S2c broadcasts for slot 0).
    #[test]
    fn a09_0198_host_heart_and_star_spawn_text_and_queue_35_43() {
        use crate::app::net_player_sync::PlayerSend;
        // Heart 58: +20, HealLife text, 35 PlayerHeal.
        let mut app = pickup_world();
        app.net = NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        let me = app.local_id as u8;
        app.net_reserved.insert(0, (me, 15));
        {
            let p = app.player.as_mut().unwrap();
            p.max_hp = 100;
            p.hp = 50;
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(58, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "heart consumed");
        assert_eq!(app.player.as_ref().unwrap().hp, 70);
        assert!(
            app.net_player_outbox
                .iter()
                .any(|s| matches!(s, PlayerSend::Heal { amount: 20 })),
            "host queues the 35 PlayerHeal for the other clients"
        );
        let t = app
            .combat_texts
            .iter()
            .find(|t| t.active)
            .expect("host shows the HealLife text");
        assert_eq!(
            (t.text.as_str(), t.color),
            ("20", crate::combat_text::HEAL_LIFE)
        );

        // Star 184: +100, HealMana text, 43 ManaEffect.
        let mut app = pickup_world();
        app.net = NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        let me = app.local_id as u8;
        app.net_reserved.insert(0, (me, 15));
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 200;
            p.mana = 100;
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(184, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "star consumed");
        assert_eq!(app.player.as_ref().unwrap().mana, 200);
        assert!(
            app.net_player_outbox
                .iter()
                .any(|s| matches!(s, PlayerSend::ManaEffect { amount: 100 })),
            "host queues the 43 ManaEffect for the other clients"
        );
        let t = app
            .combat_texts
            .iter()
            .find(|t| t.active)
            .expect("host shows the HealMana text");
        assert_eq!(
            (t.text.as_str(), t.color),
            ("100", crate::combat_text::HEAL_MANA)
        );

        // Mana Cloak star 4143: +50, HealMana text, 43 ManaEffect(50).
        let mut app = pickup_world();
        app.net = NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        let me = app.local_id as u8;
        app.net_reserved.insert(0, (me, 15));
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max = 200;
            p.mana = 100;
        }
        let pc = app.player.as_ref().unwrap().center();
        app.items.push(collectable_drop(4143, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "4143 consumed");
        assert_eq!(app.player.as_ref().unwrap().mana, 150);
        assert!(
            app.net_player_outbox
                .iter()
                .any(|s| matches!(s, PlayerSend::ManaEffect { amount: 50 })),
            "host queues the 43 ManaEffect(50) for the other clients"
        );
        let t = app
            .combat_texts
            .iter()
            .find(|t| t.active)
            .expect("host shows the 50 HealMana text");
        assert_eq!(
            (t.text.as_str(), t.color),
            ("50", crate::combat_text::HEAL_MANA)
        );
    }

    /// A09-0199 — Host & Play's local nebula booster pickup replays the C#
    /// `netMode == 1` path (`Player.cs:35378-35390` → `102 NebulaLevelupRequest`,
    /// `MessageBuffer.cs:3747-3802`): the host relays `102` and runs the
    /// receive fan for its own client, so the local player levels up AND the
    /// team/700 px teammate gets the spiral dust trail (on the bare
    /// `Main.rand` global stream). Before the fix the host arm only called
    /// `NebulaLevelup` locally: no dust, no global draw, nothing for peers.
    #[test]
    fn a09_0199_host_nebula_pickup_runs_the_102_fan_for_team_mate() {
        let mut app = pickup_world();
        app.net = NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        app.gfx_quality.max_dust_to_draw = 6000;
        let me = app.local_id as u8;
        app.net_reserved.insert(0, (me, 15));
        let pc = app.player.as_ref().unwrap().center();
        app.camera = Vec2::new(pc.0, pc.1);
        // A same-team active peer 100 px away: in the 700 px fan, so the
        // spiral trail spawns dust and draws the global stream.
        let peer = app.local_id + 1;
        app.remote_players.insert(
            peer,
            crate::net::PlayerNet {
                id: peer,
                x: pc.0 + 100.0 - crate::player::WIDTH * 0.5,
                y: pc.1 - crate::player::HEIGHT * 0.5,
                hp: 100,
                max_hp: 100,
                team: 0,
                ..Default::default()
            },
        );
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        let global_before = app.rngs.global().clone();
        app.items.push(collectable_drop(3453, 1, pc.0 - 4.0, pc.1 - 4.0));
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "booster consumed");
        assert_eq!(
            app.player.as_ref().unwrap().nebula_level_damage, 1,
            "host's local player levels from the relayed 102"
        );
        let dust_after = app.dust.slots().iter().filter(|d| d.active).count();
        assert!(dust_after > dust_before, "teammate spiral trail spawned");
        assert_ne!(*app.rngs.global(), global_before, "trail draws on Main.rand");
    }

    /// A09-0388 — Host & Play's local coin-suck ping (`WorldItem.cs:1204-1211`
    /// + the client `92` arm `MessageBuffer.cs:3543-3546`): the host broadcasts
    /// the running total AND runs the listen-host `moneyPing` locally — the
    /// positioned coin cue + 20-dust burst keyed on the OLD `extraValue`, on
    /// the bare `Main.rand` global stream (not `UpdateItems`).
    #[test]
    fn a09_0388_host_coin_suck_pings_locally_with_old_extra_value() {
        use crate::npc::{Npc, NpcKind};
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = crate::test_world_helpers::ground();
        w.compute_column_surface();
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.buffs.expert_mode = true;
        app.player = Some(player);
        app.net = NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        app.gfx_quality.max_dust_to_draw = 6000;
        let me = app.local_id as u8;
        app.net_reserved.insert(0, (me, 15));
        let (px, py) = app.player.as_ref().unwrap().center();
        app.camera = Vec2::new(px + 200.0, py);
        let mut drop = ItemDrop::new(
            71,
            10,
            0,
            px + 200.0 - crate::item::SIZE * 0.5,
            py - crate::item::SIZE * 0.5,
            0.0,
            0.0,
            0.0,
        );
        drop.age = 1.0;
        let mut zombie = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        zombie.hp = zombie.max_hp;
        let (zw, zh) = zombie.size();
        let dc = drop.center();
        zombie.x = dc.x - zw * 0.5;
        zombie.y = dc.y - zh * 0.5;
        app.npcs.push(zombie);
        app.items.push(drop);
        *app.rngs.stream(crate::app::RngKey::UpdateItems) = UnifiedRandom::new(4242);
        let global_before = app.rngs.global().clone();
        update_items(&mut app, 1.0 / 60.0);
        let sucked = app.npcs[0].extra_value;
        assert!(sucked > 0, "the revenge share ran on the host");
        let dust = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && matches!(d.dust_type, 244..=247))
            .count();
        assert!(dust >= 20, "listen-host moneyPing dust burst spawned: {dust}");
        assert_ne!(
            *app.rngs.global(),
            global_before,
            "moneyPing draws on the bare Main.rand stream"
        );
        // The `UpdateItems` stream carries ONLY the share draws (`Next(50,76)`,
        // copper `Next(51)`) — the ping is not drawn on the tick stream.
        let mut expect = UnifiedRandom::new(4242);
        expect.next_range(50, 76);
        expect.next_max(51);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateItems),
            expect,
            "the host ping does not draw on the UpdateItems stream"
        );
    }
}
#[cfg(test)]
mod drop_witness_tests {
    //! S1-P-i51 — the player drop/throw witnesses (`Player.dropItemCheck`
    //! `Player.cs:5107-5156`, `DropSelectedItem` `:5158-5217`, the
    //! `Item.NewItem` spawn `Item.cs:41846-41964` and the grab-delay model
    //! `WorldItem.cs:306-313`/`:441-443` + `Player.GrabItems` `:35243`).
    //! Written, NOT run (code-only swarm).
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::item::{EMPTY_SLOT, ItemSlot};
    use crate::player::Player;

    /// A grounded app with the player parked at (160, 1900) — the floor is
    /// y = 120 tiles (`test_world_helpers::ground`), so the drop falls free.
    fn drop_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = crate::test_world_helpers::ground();
        w.compute_column_surface();
        app.world = w;
        let mut p = Player::spawn(&app.world);
        p.x = 160.0;
        p.y = 1900.0;
        p.vx = 0.0;
        p.facing = 1;
        // `Player.cs:25428-25435`: the tick TAIL writes
        // `releaseThrow = !controlThrow`, and `dropItemCheck`'s `:5142` gate
        // reads the PREVIOUS tick's latch. `Player::spawn` leaves the C#
        // bool's default (`false` — `Player.cs:1750` declares it with no
        // initializer, and `Spawn` `:37882` does not touch it), so a fixture
        // that presses the throw key without ever ticking must stand in for
        // the tail that ran while the key was RELEASED — exactly the latch
        // state a real first press sees (`controlThrow` false on the tick
        // before the press).
        p.release_throw = true;
        app.player = Some(p);
        app.inventory = std::array::from_fn(|_| EMPTY_SLOT);
        app
    }

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot { kind, name: crate::registry::name(kind), count, prefix: 0 }
    }

    /// The throw key drops the WHOLE selected stack with the facing
    /// velocity `(4*direction + velocity.X, -2)` (`Player.cs:5199`), at
    /// `base.Center`, and the spawn is DRAW-FREE (the explicit velocity
    /// skips `Item.NewItem`'s scatter, `Item.cs:41930-41933`; the carried
    /// prefix rolls nothing, `:511-514`).
    #[test]
    fn the_throw_key_drops_the_stack_at_facing_velocity_draw_free() {
        let mut app = drop_app();
        app.inventory[0] = slot(2, 37); // Dirt Block x37
        app.selected = 0;
        app.control_throw = true;
        let before = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let (cx, cy) = app.player.as_ref().unwrap().center();
        drop_item_check(&mut app, false);
        // The slot aired out, one drop landed.
        assert_eq!(app.inventory[0].count, 0, "the stack left the slot");
        assert_eq!(app.items.len(), 1);
        let d = &app.items[0];
        assert_eq!(d.kind, 2);
        assert_eq!(d.count, 37, "the WHOLE stack drops, not one");
        // The centre spawn: the box top-left is centre - SIZE/2.
        assert_eq!(d.pos.x, cx - crate::item::SIZE * 0.5);
        assert_eq!(d.pos.y, cy - crate::item::SIZE * 0.5);
        // The facing velocity: 4*1 + 0 = 4, y = -2.
        assert_eq!(d.vel.x, 4.0);
        assert_eq!(d.vel.y, -2.0);
        // DRAW-FREE: the stream did not move.
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            before,
            "the explicit-velocity spawn draws nothing"
        );
        // The drop animation armed (`SetItemAnimation(10)`, `:5207`).
        assert!((app.swing - 10.0 / 60.0).abs() < 1e-6);
        assert!(app.player.as_ref().unwrap().just_dropped_an_item);
    }

    /// W4-d11 DOC-SWEEP — the Nebula pickup drop spawn
    /// (`Projectile.cs:13829` → `Item.RequestNewItem` → `Item.NewItem`): the
    /// proc's explicit velocity skips the scatter draws (`Item.cs:41930-41933`),
    /// prefix 0 rolls nothing (`:511-514`), and ownership None arms NO grab
    /// delay in SP (`WorldItem.cs:293-313`) — the drop is immediately grabbable
    /// and the spawn is DRAW-FREE. The box top-left is the victim centre -
    /// SIZE/2 (the `WorldItem.Center` setter convention). WRITTEN NOT RUN.
    #[test]
    fn w4_d11_the_nebula_pickup_spawns_draw_free_with_no_grab_delay() {
        let mut items: Vec<ItemDrop> = Vec::new();
        let center = Vec2::new(320.0, 384.0);
        let velocity = Vec2::new(2.0, -4.0);
        spawn_nebula_pickup(&mut items, 3453, center, velocity);
        assert_eq!(items.len(), 1);
        let d = &items[0];
        assert_eq!(d.kind, 3453);
        assert_eq!(d.count, 1);
        assert_eq!(d.prefix, 0);
        assert_eq!(d.pos.x, center.x - crate::item::SIZE * 0.5);
        assert_eq!(d.pos.y, center.y - crate::item::SIZE * 0.5);
        assert_eq!(d.vel, velocity, "the explicit velocity carries verbatim");
        // No grab delay: immediately grabbable (ownership None, SP).
        assert_eq!(d.grab_delay_time, 0, "no grab delay arms");
        // The three pickup kinds all ride the same spawn.
        for kind in [3454u16, 3455] {
            spawn_nebula_pickup(&mut items, kind, center, velocity);
            assert_eq!(items.last().unwrap().kind, kind);
        }
    }

    /// The facing flips the throw: left-facing drops at `-4 + velocity.X`.
    #[test]
    fn the_throw_velocity_follows_the_facing_and_the_player_velocity() {
        let mut app = drop_app();
        app.inventory[0] = slot(3, 1);
        app.selected = 0;
        app.control_throw = true;
        {
            let p = app.player.as_mut().unwrap();
            p.facing = -1;
            p.vx = 1.5;
        }
        drop_item_check(&mut app, false);
        assert_eq!(app.items[0].vel.x, 4.0 * -1.0 + 1.5);
        assert_eq!(app.items[0].vel.y, -2.0);
    }

    /// The releaseThrow latch: a HELD key drops once (the press edge), not
    /// every tick — the C# reads last tick's `releaseThrow` (`:5142`) and
    /// refreshes it at the tick tail (`:25248-25255`).
    #[test]
    fn the_throw_key_edges_once_per_press() {
        let mut app = drop_app();
        app.inventory[0] = slot(2, 5);
        app.inventory[1] = slot(3, 5);
        app.selected = 0;
        app.control_throw = true;
        // Tick 1: release_throw starts true → the edge fires.
        drop_item_check(&mut app, false);
        assert_eq!(app.items.len(), 1);
        // The tail refresh (the port's update_player does this): held → false.
        app.player.as_mut().unwrap().release_throw = !app.control_throw;
        // Tick 2: still held, latch false → no second drop.
        app.selected = 1;
        app.swing = 0.0; // the drop animation ran out
        drop_item_check(&mut app, false);
        assert_eq!(app.items.len(), 1, "a held key does not spam drops");
        // Release then re-press: the latch re-arms, the edge fires again.
        app.control_throw = false;
        app.player.as_mut().unwrap().release_throw = !app.control_throw;
        app.control_throw = true;
        drop_item_check(&mut app, false);
        assert_eq!(app.items.len(), 2, "the re-press drops the new slot");
    }

    /// A favorited selected slot refuses the throw (`:5142`'s
    /// `!inventory[selectedItem].favorited`).
    #[test]
    fn a_favorited_slot_refuses_the_throw() {
        let mut app = drop_app();
        app.inventory[0] = slot(2, 5);
        app.selected = 0;
        app.favorite_slots.push(0);
        app.control_throw = true;
        drop_item_check(&mut app, false);
        assert!(app.items.is_empty(), "the favorite stays");
        assert_eq!(app.inventory[0].count, 5);
    }

    /// The no-grab-delay model: the drop arms `grabDelayTime = 100` for the
    /// local player (`WorldItem.cs:306-309`), so the dropping player cannot
    /// re-grab it for 100 ticks even standing on it; the timer decrements
    /// one per tick (`:441-443`) and the grab opens on expiry.
    #[test]
    fn the_drop_arms_a_hundred_tick_local_grab_delay() {
        let mut app = drop_app();
        app.inventory[0] = slot(2, 1);
        app.selected = 0;
        app.control_throw = true;
        drop_item_check(&mut app, false);
        let d = &app.items[0];
        assert_eq!(d.grab_delay_time, crate::item::DEFAULT_GRAB_DELAY);
        assert_eq!(d.grab_delay_player, crate::item::GRAB_DELAY_LOCAL);
        // Rest the drop on the ground (floor y = 120 tiles = 1920 px, the
        // 16 px box sits at 1904) with zero velocity, aged past the 0.35 s
        // stand-in, and park the player's centre ON it — so only the
        // grab-delay gates the pickup, not range or age.
        {
            let d = &mut app.items[0];
            d.vel = Vec2::ZERO;
            d.age = 1.0;
            d.pos = Vec2::new(400.0, 1920.0 - crate::item::SIZE);
        }
        let dc = app.items[0].center();
        {
            let p = app.player.as_mut().unwrap();
            p.x = dc.x - crate::player::WIDTH * 0.5;
            p.y = dc.y - crate::player::HEIGHT * 0.5;
        }
        // `DropSelectedItem`'s `SetItemAnimation(10)` (`Player.cs:5207`)
        // arms the 10-tick drop animation — the direct-pickup gate
        // (`:35251`, held-air + swing-live refuses) blocks the grab while
        // it runs. The fixture clears it (the animation ran out long
        // before the 100-tick delay expires; gate V4: the merged i47 grab
        // pass honours the gate the i51 stand-in magnet never had).
        app.swing = 0.0;
        // The grab pass runs BEFORE the physics decrement (the C# order:
        // GrabItems in UpdatePlayers, the delay tick in UpdateItem), so
        // ticks 1..100 all see delay >= 1 and tick 101 is the first grab.
        for _ in 0..100 {
            update_items(&mut app, 1.0 / 60.0);
            assert!(!app.items.is_empty(), "the delayed drop is not grabbed");
        }
        // Tick 101: tick 100's decrement hit 0, the grab opens.
        update_items(&mut app, 1.0 / 60.0);
        assert!(app.items.is_empty(), "the grab opens when the delay expires");
        assert!(app.inventory.iter().any(|s| s.kind == 2 && s.count == 1));
    }

    /// The Guide Voodoo Doll (267) delays EVERY player
    /// (`ItemID.Sets.DropWithGrabDelayForAllPlayers`, `ID/ItemID.cs:179`):
    /// `grabDelayPlayer = 255`.
    #[test]
    fn the_voodoo_doll_delays_all_players() {
        let mut app = drop_app();
        app.inventory[0] = slot(267, 1);
        app.selected = 0;
        app.control_throw = true;
        drop_item_check(&mut app, false);
        assert_eq!(app.items[0].grab_delay_player, crate::item::GRAB_DELAY_ALL);
        assert_eq!(app.items[0].grab_delay_time, crate::item::DEFAULT_GRAB_DELAY);
    }

    /// The cursor stack drops on the throw key too (`DropSelectedItem`
    /// prefers slot 58, `:5160-5163`), and the cursor airs out.
    #[test]
    fn the_cursor_stack_drops_before_the_hotbar() {
        let mut app = drop_app();
        app.inventory_open = true;
        app.inventory[0] = slot(2, 5);
        app.selected = 0;
        app.mouse_item = slot(3, 9); // the cursor carries stone
        app.control_throw = true;
        drop_item_check(&mut app, false);
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].kind, 3, "the CURSOR stack dropped");
        assert_eq!(app.items[0].count, 9);
        assert_eq!(app.mouse_item.count, 0, "the cursor aired out");
        assert_eq!(app.inventory[0].count, 5, "the hotbar kept its stack");
    }

    /// A closed inventory returns the cursor stack to the inventory
    /// (`dropItemCheck` `:5141-5146` → `GetOrDropItem`), NOT a world drop,
    /// when it fits. The fill plays the Grab chime — `ReturnItemFromSlot`
    /// is NOT NoSound (`GetItemSettings.cs:17`), ONE `Next(-10, 11)` pitch
    /// draw (`LegacySoundPlayer.cs:725`) on the `UpdatePlayers` stream.
    #[test]
    fn a_closed_inventory_returns_the_cursor_to_the_inventory() {
        let mut app = drop_app();
        app.inventory_open = false;
        app.mouse_item = slot(3, 9);
        let mut expect = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let _ = expect.next_range(-10, 11); // the Grab chime's one pitch draw
        drop_item_check(&mut app, false);
        assert!(app.items.is_empty(), "no world drop when it fits");
        assert_eq!(app.mouse_item.count, 0);
        assert!(app.inventory.iter().any(|s| s.kind == 3 && s.count == 9));
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "the return draws only the Grab chime's pitch"
        );
    }

    /// A05-0072 — the closed guide-craft return (`Player.cs:5113-5116`:
    /// `GetOrDropItem(Main.guideItem, returnItemFromSlot)` with
    /// `ReturnItemFromSlot` NoSound=false, `GetItemSettings.cs:17`; chime at
    /// `Player.cs:39879`) is not silent: the fill plays the `IsACoin ? 38 : 7`
    /// chime and spends one `Next(-10, 11)` pitch draw on `UpdatePlayers`,
    /// exactly like the cursor return.
    #[test]
    fn a05_0072_guide_slot_return_plays_the_pickup_chime() {
        let mut app = drop_app();
        app.inventory_open = false;
        app.in_guide_craft_menu = false;
        app.guide_item = slot(3, 9);
        let mut expect = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let _ = expect.next_range(-10, 11); // the Grab chime's one pitch draw
        drop_item_check(&mut app, false);
        assert!(app.items.is_empty(), "no world drop when it fits");
        assert_eq!(app.guide_item.count, 0, "the guide slot aired out");
        assert!(app.inventory.iter().any(|s| s.kind == 3 && s.count == 9));
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "the guide return draws the Grab chime's pitch"
        );
    }

    /// The right-click world drop (open inventory, cursor stack, press edge
    /// outside every slot): the cursor stack drops and the hotbar slot keeps
    /// its own item (`:5188-5209`'s swap + swap-back).
    #[test]
    fn the_right_click_drops_the_cursor_and_keeps_the_hotbar() {
        let mut app = drop_app();
        app.inventory_open = true;
        app.inventory[0] = slot(2, 5);
        app.selected = 0;
        app.mouse_item = slot(3, 9);
        drop_item_check(&mut app, true); // right_click_drop
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].kind, 3, "the cursor stack dropped");
        assert_eq!(app.mouse_item.count, 0, "the cursor aired out");
        assert_eq!(app.inventory[0].count, 5, "the hotbar kept its item");
    }

    /// The dead player neither throws nor drops (`KillMe` returns the cursor
    /// first, `Player.cs:39318-39325`; the alive-only `:25214` call site).
    #[test]
    fn a_dead_player_does_not_throw() {
        let mut app = drop_app();
        app.inventory[0] = slot(2, 5);
        app.selected = 0;
        app.control_throw = true;
        app.player.as_mut().unwrap().dead = true;
        drop_item_check(&mut app, false);
        assert!(app.items.is_empty());
        assert_eq!(app.inventory[0].count, 5);
    }

    /// The chat gate: an open chat refuses the throw (`!Main.drawingPlayerChat`,
    /// `:5142`).
    #[test]
    fn an_open_chat_refuses_the_throw() {
        let mut app = drop_app();
        app.inventory[0] = slot(2, 5);
        app.selected = 0;
        app.control_throw = true;
        app.chat.open = true;
        drop_item_check(&mut app, false);
        assert!(app.items.is_empty());
    }

    /// `Item.cs:41949-41952`: the `ReserveForLocalPlayer` overflow drop arms
    /// `enemyGrabDelayTime = DefaultGrabDelay` (also in single-player).
    #[test]
    fn the_inventory_overflow_drop_arms_the_enemy_grab_delay() {
        let mut items = Vec::new();
        let mut rng = UnifiedRandom::new(1);
        spawn_inventory_overflow_drop(&mut items, &mut rng, 3, 5, Vec2::new(100.0, 100.0), 0);
        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0].enemy_grab_delay_time,
            crate::item::DEFAULT_GRAB_DELAY,
            "ReserveForLocalPlayer arms enemyGrabDelayTime"
        );
    }

    /// `Player.cs:5145-5149` + `:5187-5188`: the right-click cursor drop
    /// consumes the click latch and arms `delayUseItem`.
    #[test]
    fn right_click_cursor_drop_consumes_the_click_latch_and_delays_use() {
        let mut app = drop_app();
        app.inventory_open = true;
        app.mouse_item = slot(3, 9);
        app.place_down = true;
        app.place_prev_down = false;
        app.ui_right_release_latch = true;
        app.place_released = true;
        app.drop_right_edge = true;
        drop_item_check(&mut app, true);
        assert_eq!(app.items.len(), 1);
        assert!(!app.ui_right_release_latch, "mouseRightRelease cleared");
        assert!(!app.place_released, "releaseUseTile cleared");
        assert!(!app.drop_right_edge, "the press edge is consumed");
        assert_eq!(app.place_prev_down, app.place_down, "tile use sees no edge");
        assert!(app.delay_use_item, "swap-drop arms delayUseItem");
    }

    /// `Player.cs:5142`: the throw arm checks only `type > 0` (no stack gate);
    /// a type>0/stack=0 slot still runs the drop and airs the slot.
    #[test]
    fn the_throw_arm_checks_type_only() {
        let mut app = drop_app();
        app.inventory[0] = ItemSlot {
            kind: 2,
            name: crate::registry::name(2),
            count: 0,
            prefix: 0,
        };
        app.selected = 0;
        app.control_throw = true;
        drop_item_check(&mut app, false);
        assert!(app.items.is_empty(), "stack 0 spawns nothing");
        assert_eq!(app.inventory[0].kind, 0, "the slot aired out");
    }

    /// A09-0200 — `Player.cs:39879-39882,39947-39950`: the cursor/guide return
    /// (`GetItem` with `ReturnItemFromSlot`, NoSound=false) plays one
    /// `IsACoin ? 38 : 7` chime and spends one `Next(-10, 11)` pitch per
    /// ACCEPTED SLOT: a partial merge into a nearly-full occupied stack (1st
    /// chime) that then fills an empty slot (2nd chime) draws twice on
    /// `UpdatePlayers`, not once per pickup.
    #[test]
    fn a09_0200_cursor_and_guide_returns_chime_per_accepted_slot() {
        let max = crate::registry::max_stack(3);
        // Cursor return: occupied slot takes 2, empty slot takes the 7 left.
        let mut app = drop_app();
        app.inventory_open = false;
        app.inventory[0] = slot(3, max - 2);
        app.mouse_item = slot(3, 9);
        let mut expect = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let _ = expect.next_range(-10, 11); // 1st accepted slot (occupied)
        let _ = expect.next_range(-10, 11); // 2nd accepted slot (empty)
        drop_item_check(&mut app, false);
        assert!(app.items.is_empty(), "everything fit: no overflow drop");
        assert_eq!(app.inventory[0].count, max, "occupied slot filled");
        assert!(
            app.inventory
                .iter()
                .enumerate()
                .any(|(i, s)| i != 0 && s.kind == 3 && s.count == 7),
            "remainder landed in an empty slot"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "two chimes = two pitch draws in the C# fill order"
        );

        // Guide return: the same two-site fill.
        let mut app = drop_app();
        app.inventory_open = false;
        app.in_guide_craft_menu = false;
        app.inventory[0] = slot(3, max - 2);
        app.guide_item = slot(3, 9);
        let mut expect = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let _ = expect.next_range(-10, 11);
        let _ = expect.next_range(-10, 11);
        drop_item_check(&mut app, false);
        assert!(app.items.is_empty(), "everything fit: no overflow drop");
        assert_eq!(app.inventory[0].count, max);
        assert!(
            app.inventory
                .iter()
                .enumerate()
                .any(|(i, s)| i != 0 && s.kind == 3 && s.count == 7),
            "remainder landed in an empty slot"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "the guide return chimes per accepted slot too"
        );
    }

    /// C0568 — `update_items` materializes the slot -> `reserved_for` table
    /// once per tick before the physics loop (no per-drop Vec + n HashMap
    /// lookups); `combine_nearby` reads the cached slice.
    #[test]
    fn a5_c0568_reserved_for_is_built_once_before_the_physics_loop() {
        let src = include_str!("items.rs").replace("\r\n", "\n");
        let start = src
            .find("pub(crate) fn update_items(app: &mut App, dt: f32) {")
            .expect("update_items");
        let end = src[start..]
            .find("app.item_step.cap_backlog();")
            .expect("end")
            + start;
        let body = &src[start..end];
        assert_eq!(
            body.matches("let mut reserved_for: Vec<u8> = Vec::with_capacity(items.len());")
                .count(),
            1,
            "one reservation table per tick"
        );
        let physics = body
            .find("WorldItem.UpdateItem`'s physics half")
            .expect("physics section");
        let build = body[physics..]
            .find("let mut reserved_for: Vec<u8> =")
            .expect("cached table build")
            + physics;
        let loop_at = body[physics..]
            .find("while i < items.len() {")
            .expect("physics loop")
            + physics;
        let combine = body[physics..]
            .find("ItemDrop::combine_nearby(")
            .expect("combine call")
            + physics;
        assert!(build < loop_at, "table is built ahead of the physics loop");
        assert!(loop_at < combine, "combine runs inside the physics loop");
        assert!(
            !body[loop_at..combine].contains("let mut reserved_for"),
            "no per-drop rebuild inside the loop"
        );
        assert!(
            !body[loop_at..combine].contains("net_reserved.get"),
            "no per-drop HashMap lookups inside the loop"
        );
        assert!(
            body[combine..combine + 200].contains("&reserved_for"),
            "combine_nearby reads the cached slice"
        );
    }

    /// C0569 — a favorited cursor stack is first returned to the inventory
    /// (`Player.cs:5168-5179` `GetItem(ReturnItemFromSlot)`), not thrown into
    /// the world: it lands with its favourite bit, the cursor clears, and the
    /// fill plays the Grab chime.
    #[test]
    fn a5_c0569_favorited_cursor_stack_returns_to_inventory() {
        let mut app = drop_app();
        app.inventory_open = true;
        app.mouse_item = slot(3, 9);
        app.mouse_favorited = true;
        let mut expect = app.rngs.stream(RngKey::UpdatePlayers).clone();
        let _ = expect.next_range(-10, 11); // the Grab chime's one pitch draw
        drop_item_check(&mut app, true); // right-click drop with open inventory
        assert!(app.items.is_empty(), "favorited cursor stack is not dropped");
        assert_eq!(app.mouse_item.count, 0, "the cursor aired out");
        assert!(!app.mouse_favorited, "the cursor favourite cleared");
        let dest = app
            .inventory
            .iter()
            .position(|s| s.kind == 3 && s.count == 9)
            .expect("the returned stack landed in the inventory");
        assert!(app.is_favorite(dest), "the favourite bit followed the stack");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "the return plays one Grab chime pitch"
        );
    }

    /// C0569 — when the inventory cannot take the whole favorited cursor
    /// stack, `GetItem` fills what fits and only the leftover falls to the
    /// world; the cursor clears its item and favourite bit.
    #[test]
    fn a5_c0569_favorited_cursor_overflow_drops_only_the_leftover() {
        let mut app = drop_app();
        let max3 = crate::registry::max_stack(3);
        let max2 = crate::registry::max_stack(2);
        for s in app.inventory.iter_mut() {
            *s = slot(2, max2);
        }
        app.inventory[10] = slot(3, max3 - 2);
        app.inventory_open = true;
        app.mouse_item = slot(3, 9);
        app.mouse_favorited = true;
        drop_item_check(&mut app, true);
        assert_eq!(app.inventory[10].count, max3, "the partial stack took what fit");
        assert_eq!(app.items.len(), 1, "only the leftover dropped");
        assert_eq!(app.items[0].kind, 3);
        assert_eq!(app.items[0].count, 7, "9 - 2 that fit");
        assert_eq!(app.mouse_item.count, 0, "the cursor aired out");
        assert!(!app.mouse_favorited, "the cursor favourite cleared");
        assert!(
            !app.is_favorite(10),
            "an occupied merge does not mark the destination favorite"
        );
    }
}

#[cfg(test)]
mod compaction_remap_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::EMPTY_SLOT;
    use crate::player::Player;
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::world::World;

    /// Grounded 100x100 world with the host at the centre (same fixture shape
    /// as `pickup_tests::pickup_world`).
    fn host_pickup_world() -> App {
        let mut w = World::new("c0132".into(), 100, 100);
        for x in 0..100 {
            for y in 60..100 {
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
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 50.0 * TILE_PX;
        player.y = 58.0 * TILE_PX;
        app.player = Some(player);
        app.inventory = std::array::from_fn(|_| EMPTY_SLOT);
        app.net = NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        app
    }

    fn ground_drop(kind: u16, count: u32, x: f32, y: f32) -> ItemDrop {
        let mut d = ItemDrop::new(kind, count, 0, x, y, 0.0, 0.0, 0.0);
        d.age = 1.0;
        d
    }

    /// C0132 — on a host, compaction of `app.items` (slot 0 picked up) must
    /// renumber the slot-keyed `net_reserved`, `net_reserved_age` and
    /// `net_items` tables with the drops: former slot 1 keeps its owner at
    /// key 0, former slot 2 at key 1, and the removed slot's entries vanish.
    #[test]
    fn a5_c0132_host_compaction_remaps_net_slots() {
        let mut app = host_pickup_world();
        let me = app.local_id as u8;
        let pc = app.player.as_ref().unwrap().center();
        // Slot 0: local host pickup (reserved for the host).
        app.items
            .push(ground_drop(3, 1, pc.0 - 4.0, pc.1 - 4.0));
        // Slot 1/2: remote-reserved resting drops far from the host.
        app.items
            .push(ground_drop(3, 1, 30.0 * TILE_PX, 59.0 * TILE_PX));
        app.items
            .push(ground_drop(4, 2, 35.0 * TILE_PX, 59.0 * TILE_PX));
        app.net_reserved.insert(0, (me, 15));
        app.net_reserved.insert(1, (3, 15));
        app.net_reserved.insert(2, (4, 15));
        app.net_reserved_age.insert(0, 11);
        app.net_reserved_age.insert(1, 77);
        app.net_reserved_age.insert(2, 88);
        let n1 = app.items[1].clone();
        let n2 = app.items[2].clone();
        app.net_items.insert(1, n1);
        app.net_items.insert(2, n2);

        update_items(&mut app, 1.0 / 60.0);

        assert_eq!(app.items.len(), 2, "slot 0 compacted away");
        assert_eq!(app.items[0].kind, 3, "former slot 1 moved to slot 0");
        assert_eq!(app.items[0].count, 1);
        assert_eq!(app.items[1].kind, 4, "former slot 2 moved to slot 1");
        assert_eq!(app.items[1].count, 2);
        assert_eq!(
            app.net_reserved.get(&0),
            Some(&(3u8, 15u32)),
            "former slot 1's reservation followed it to slot 0"
        );
        assert_eq!(
            app.net_reserved.get(&1),
            Some(&(4u8, 15u32)),
            "former slot 2's reservation followed it to slot 1"
        );
        assert_eq!(
            app.net_reserved.get(&2),
            None,
            "the picked-up slot's stale reservation was dropped"
        );
        assert_eq!(app.net_reserved.len(), 2, "no remapped key collisions");
        assert_eq!(app.net_reserved_age.get(&0), Some(&77));
        assert_eq!(app.net_reserved_age.get(&1), Some(&88));
        assert_eq!(app.net_reserved_age.get(&2), None);
        let mut keys: Vec<i16> = app.net_items.keys().copied().collect();
        keys.sort_unstable();
        assert_eq!(keys, vec![0, 1], "net_items keys renumbered with the Vec");
    }

    /// C0132 — the `instanced` 54000-tick host tombstone is retained by the
    /// compaction (A10-0038), but plain air before it is removed: the
    /// tombstone and its live drop shift down and their reservation keys must
    /// follow (`WorldItem` keeps `timeItemSlotCannotBeReusedFor` per slot).
    #[test]
    fn a5_c0132_instanced_tombstone_remaps_with_its_hold() {
        let mut app = host_pickup_world();
        let me = app.local_id as u8;
        // Slot 0: plain non-instanced air; slot 1: instanced host placeholder;
        // slot 2: live drop reserved for remote peer 3.
        app.items
            .push(ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0));
        let mut tomb = ItemDrop::new(0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
        tomb.instanced = true;
        app.items.push(tomb);
        app.items
            .push(ground_drop(3, 1, 30.0 * TILE_PX, 59.0 * TILE_PX));
        app.net_reserved.insert(1, (me, 54000));
        app.net_reserved.insert(2, (3, 15));
        app.net_reserved_age.insert(1, 123);
        app.net_reserved_age.insert(2, 456);

        update_items(&mut app, 1.0 / 60.0);

        assert_eq!(app.items.len(), 2, "plain air removed, instanced tombstone kept");
        assert!(app.items[0].instanced, "the instanced placeholder moved to slot 0");
        assert_eq!(app.items[1].kind, 3, "the live drop moved to slot 1");
        assert_eq!(
            app.net_reserved.get(&0),
            Some(&(me, 54000)),
            "the instanced 54000-tick hold follows its tombstone"
        );
        assert_eq!(app.net_reserved.get(&1), Some(&(3u8, 15u32)));
        assert_eq!(app.net_reserved.get(&2), None);
        assert_eq!(app.net_reserved_age.get(&0), Some(&123));
        assert_eq!(app.net_reserved_age.get(&1), Some(&456));
        assert_eq!(app.net_reserved_age.get(&2), None);
    }
}
