//! The App's HUD click handling — the slot/hotbar hit tests, the minimap
//! frame's buttons, the inventory stack moves and the legacy-menu action
//! dispatch. (A6: extracted from `main.rs`; the front screens' click tables
//! live in [`crate::app::flow`].)

use winit::event_loop::ActiveEventLoop;
use winit::keyboard::KeyCode;

use crate::achievements;
use crate::app::flow::{FlowClick, FrontScreen, next_flow_state};
use crate::app::{App, NetRole};
use crate::chest;
use crate::craft;
use crate::item::{EMPTY_SLOT, HOTBAR, ItemSlot};
use crate::menu;
use crate::net;
use crate::registry;
use crate::ui;
use glam::Vec2;
use tr_core::TILE_PX;

/// `AlternateClickAction.TransferFromChest`'s cursor id (`ItemSlot.cs:180`) —
/// the shift-click arrow on a hovered chest slot.
const CURSOR_FROM_CHEST: i32 = 8;
/// `AlternateClickAction.TransferToChest`'s cursor id (`ItemSlot.cs:182`) —
/// the shift-click arrow on a hovered inventory slot with an open chest.
const CURSOR_TO_CHEST: i32 = 9;
/// The favorite override's cursor id — `Main.cursorOverride = 3`
/// (`ItemSlot.cs:588-591`).
const CURSOR_FAVORITE: i32 = 3;
/// The chat-share override's cursor id — `Main.cursorOverride = 2`
/// (`ItemSlot.cs:583-586`).
pub(crate) const CURSOR_CHAT: i32 = 2;
/// `AlternateClickAction.Trash`'s cursor id (`ItemSlot.cs:174`): the
/// Shift-click quick-trash (`GetAlternateClickAction`'s `!DisableQuickTrash`
/// arm, `:659-661`).
const CURSOR_TRASH: i32 = 6;
/// `AlternateClickAction.Sell`'s cursor id (`ItemSlot.cs:184`): the
/// Shift-click sell while a shop is open (`GetSellOrTrash`, `:186-197`).
const CURSOR_SELL: i32 = 10;
/// `AlternateClickAction.Unequip`'s cursor id (`ItemSlot.cs:178`): the
/// Shift-click quick-transfer of a worn armour/vanity/dye/misc cell back into
/// the backpack (`OverrideLeftClick`'s cursor-7 arm, `:749-771`). The same id
/// is `AlternateClickAction.TransferToBackpack` (`:176`).
const CURSOR_UNEQUIP: i32 = 7;

/// `ItemSlot.ShiftInUse` (`ItemSlot.cs:300-310`): the physical Shift keys are
/// `Main.keyState.PressingShift()`'s port (`app.keys` tracks the pressed
/// codes, `app/loop.rs:117`/:402). The `ShiftForcedOn` gamepad/test static is
/// out.
fn shift_in_use(app: &App) -> bool {
    app.keys.contains(&KeyCode::ShiftLeft) || app.keys.contains(&KeyCode::ShiftRight)
}

/// `ItemSlot.ControlInUse` (`ItemSlot.cs:312` —
/// `Main.keyState.PressingControl()`): the physical Control keys, read live
/// from the same pressed-codes set as [`shift_in_use`].
fn control_in_use(app: &App) -> bool {
    app.keys.contains(&KeyCode::ControlLeft) || app.keys.contains(&KeyCode::ControlRight)
}

/// `Main.FavoriteKey` (`Main.cs:2245` — `Keys.LeftAlt`; the binding string
/// `cFavoriteKey = "LeftAlt"` sits at `Main.cs:2189`), read live like the
/// C#'s `Main.keyState.IsKeyDown(Main.FavoriteKey)` (`ItemSlot.cs:581`) —
/// the same pressed-codes set `shift_in_use` reads. The live key is the
/// `KeyFavoriteModifier` config string (`settings.favorite_key`,
/// `Main.cs:4382,4616-4619`) parsed to a winit key, falling back to the
/// `Keys.LeftAlt` seed when the name is not a key.
fn favorite_key_held(app: &App) -> bool {
    let key = crate::input_map::parse_key(&app.settings.favorite_key)
        .unwrap_or(KeyCode::AltLeft);
    app.keys.contains(&key)
}

/// The `QuickSpawnItem` → `GetOrDropItem` sink shared by every container open
/// (`open_boss_bag_click` and all arms of `open_container_click`): each grant
/// fills + chimes between the bag's own `Main.rand` rolls
/// (`Player.cs:7174-7178`), never as a post-hoc batch.
struct BagFillSink<'a> {
    app: &'a mut App,
}

impl<'a> crate::boss_bags::GrantSink<tr_core::UnifiedRandom> for BagFillSink<'a> {
    fn grant(&mut self, g: crate::boss_bags::BagGrant, rng: &mut tr_core::UnifiedRandom) {
        self.app.fill_one_grant(g, rng);
    }
}

/// `Main.LocalPlayerHasPendingInventoryActions` (`Main.cs:43731-43738`):
/// `FakeCursorItem.Item.IsAir` is `FakeCursorItem._type == 0` — the getter
/// only adds `Main.mouseItem.stack` to a non-air fixed type
/// (`FakeCursorItem.cs:17-32`) and `Item.IsAir` is always true for type 0
/// (`Item.cs:379-389`) — and the unported `CraftingRequests.HasPendingRequests`
/// is false. A held `Main.mouseItem` therefore sets no pending action; the
/// gate only trips while a banner-claim fake cursor is armed.
pub(crate) fn local_player_has_pending_inventory_actions(app: &App) -> bool {
    app.fake_cursor.item_type() != 0
}

/// `ItemSlot.LeftClick`'s action-0 movement (`ItemSlot.cs:886-990`) — the
/// one copy behind the inventory grid (context 0) and the chest grid
/// (context 3, `PickItemMovementAction` `:1480-1482`'s action 0): take into
/// an empty cursor, place onto an empty slot, swap different kinds, stack
/// into a same-kind partial up to the kind's `maxStack`
/// (`registry::max_stack`, the C#'s `Item.maxStack`). The C#'s
/// swap-then-`CanStack`-merge order (`MouseItemSwap` `:1227-1235` + the merge
/// `:952-971`) produces these same four outcomes at every boundary, equal
/// stacks included. Returns the `SoundEngine.PlaySound(7)` condition
/// (`:976-983` — an item sits on either side after the move).
///
/// `MouseItemSwap`'s favorite half (`:1227-1235`: both sides clear
/// `favorited` unless `retainFavoriteOnMoveAt[context]` — a chest move is a
/// clear, `chest::retain_favorite_on_move_at`). The port tracks favorites
/// positionally (`App.favorite_slots`, app/mod.rs:316), not on the
/// `ItemSlot` (item.rs:130-139), so the clear is an index removal at the
/// ctx-3 swap caller — that positional step is the remaining half recorded
/// in `chest::retain_favorite_on_move_at`'s doc.
fn left_click_movement(held: &mut ItemSlot, target: &mut ItemSlot) -> bool {
    let max = registry::max_stack(target.kind);
    if held.count == 0 {
        *held = *target;
        *target = EMPTY_SLOT;
    } else if target.count == 0 {
        *target = *held;
        *held = EMPTY_SLOT;
    } else if target.kind == held.kind && target.prefix == held.prefix && target.count < max {
        // The merge gate is `Item.CanStack` (`ItemSlot.cs:952`'s case-0
        // merge, `Item.cs:42057-42064`) — same type AND same prefix; a
        // prefixed stack never blends into an unprefixed one.
        let moved = (max - target.count).min(held.count);
        target.count += moved;
        held.count -= moved;
        if held.count == 0 {
            *held = EMPTY_SLOT;
        }
    } else {
        std::mem::swap(held, target);
    }
    held.count > 0 || target.count > 0
}

/// `ItemSlot.LeftClick` case-0's favourite half (`MouseItemSwap`
/// `ItemSlot.cs:1227-1235`, `:952-971`, `:362-366`): `left_click_movement`
/// plus the `retainFavoriteOnMoveAt[context]` rule (`retain` is true for
/// contexts 0/1/2/32, false for 3/4/6). Returns `(moved, slot_fav,
/// cursor_fav)`: the slot's and the cursor item's favourite bit after the
/// move. With `retain` the bits travel with the stacks (a swap exchanges
/// them, a take/place moves the bit onto the cursor/slot, a merge keeps the
/// slot's bit and the cursor's while a remainder stays); without it both
/// sides clear.
fn left_click_movement_fav(
    held: &mut ItemSlot,
    target: &mut ItemSlot,
    cursor_fav: bool,
    slot_fav: bool,
    retain: bool,
) -> (bool, bool, bool) {
    let max = registry::max_stack(target.kind);
    let took = held.count == 0;
    let placed = !took && target.count == 0;
    let merged = !took
        && !placed
        && target.kind == held.kind
        && target.prefix == held.prefix
        && target.count < max;
    let moved = left_click_movement(held, target);
    if !retain {
        return (moved, false, false);
    }
    let (slot_fav, cursor_fav) = if took {
        (false, slot_fav)
    } else if placed {
        (cursor_fav, false)
    } else if merged {
        (slot_fav, cursor_fav && held.count > 0)
    } else {
        (cursor_fav, slot_fav)
    };
    (
        moved,
        slot_fav && target.count > 0,
        cursor_fav && held.count > 0,
    )
}

/// Write one `App.favorite_slots` membership key (`toggle_favorite`'s
/// storage: grid 0..50, coin 50..54, ammo 54..58).
fn set_favorite_slot(favs: &mut Vec<usize>, idx: usize, on: bool) {
    if on {
        if !favs.contains(&idx) {
            favs.push(idx);
        }
    } else {
        favs.retain(|&f| f != idx);
    }
}

/// The favorite key of a ctx-1/ctx-2 cell — the vanilla inventory numbering
/// (`crate::inv::coin_slot_index`/`ammo_slot_index`), so a row favorite and a
/// grid favorite live in one key space (`App::toggle_favorite`).
fn row_favorite_index(context: i32, k: usize) -> usize {
    if context == 1 {
        crate::inv::coin_slot_index(k)
    } else {
        crate::inv::ammo_slot_index(k)
    }
}

/// `ItemID.CopperCoin..PlatinumCoin` — the four kinds the ctx-1 row takes
/// (`ItemSlot.PickItemMovementAction` `:1469`).
fn is_coin_kind(kind: u16) -> bool {
    (71..=74).contains(&kind)
}

/// `DebugMessage`'s arguments slice (`Testing/ChatCommands/DebugMessage.cs:
/// 44-47`): `Arguments = message.Substring(num + 1)` — the raw remainder
/// after the command's first space, never trimmed. The C# guard
/// `num < message.Length - 1` drops a trailing space with no argument, which
/// is exactly the empty remainder `split_once` yields at the end of the
/// string (`"loadout "` → `""`).
fn chat_command_arguments(rest: &str) -> &str {
    rest.split_once(' ').map_or("", |(_, r)| r)
}

/// `EmoteBubble.CheckForNPCsToReactToEmoteBubble` (`EmoteBubble.cs:114-129`)
/// for the local player — the `Main.netMode == 0` arm of
/// `MakeLocalPlayerEmote` (`:227-231`). The net-`120` twin lives in
/// `netglue.rs` (`App::check_npcs_react_to_emote`, module-private); the body
/// is the same 1.4.6.2 200-px / line-of-sight scan setting `ai[0] = 19`,
/// `ai[1] = 220`.
fn check_local_npcs_react_to_emote(app: &mut App) {
    let player_id = app.local_id as f32;
    let (px, py, pw, ph, talkable) = match app.player.as_ref() {
        Some(p) => (
            p.x,
            p.y,
            p.width,
            p.height,
            // `CanBeTalkedTo` = active && !dead && !ShouldNotDraw
            // (`Player.cs:3875-3884`); `ShouldNotDraw` is `invis &&
            // itemAnimation == 0` (`Player.cs:3989-4002`).
            !p.dead && !(p.invis && !p.item_animation_active) && p.stealth == 1.0,
        ),
        None => return,
    };
    // `Entity.Top`/`Entity.Center` (`Entity.cs:86-91`, `:50-55`) over the
    // live hitbox width/height (`Player.ResizeHitbox`, `Player.cs:29450-29465`).
    let player_top = (px + pw * 0.5, py);
    let player_center = (px + pw * 0.5, py + ph * 0.5);
    for npc in app.npcs.iter_mut() {
        if npc.hp <= 0 || npc.kind.ai_style() != 7 || !npc.kind.is_town_npc_flag() {
            continue;
        }
        if npc.ai[0] >= 2.0 {
            continue; // already chatting (`!(nPC.ai[0] >= 2f)`)
        }
        let (nw, nh) = npc.size();
        let npc_center = (npc.x + nw * 0.5, npc.y + nh * 0.5);
        let dx = npc_center.0 - player_center.0;
        let dy = npc_center.1 - player_center.1;
        let near = talkable && (dx * dx + dy * dy).sqrt() < 200.0;
        let no_los = !crate::projectile::can_hit_line(
            &app.world,
            npc.x + nw * 0.5,
            npc.y,
            0.0,
            0.0,
            player_top.0,
            player_top.1,
            0.0,
            0.0,
        );
        if near || no_los {
            let direction = if npc.x < px { 1 } else { -1 };
            npc.ai[0] = 19.0;
            npc.ai[1] = 220.0;
            npc.ai[2] = player_id;
            npc.facing = direction;
            npc.net_update = true;
        }
    }
}

/// `ScenarioTestLoadout.ItemRecord` from one live slot (`Fill` at
/// `ScenarioTestLoadout.cs:170-183`): the const type name, prefix and stack.
fn loadout_item_record(index: usize, slot: &ItemSlot) -> crate::loadout::ItemRecord {
    crate::loadout::ItemRecord {
        index,
        kind_name: crate::itemdata::NAMES
            .get(slot.kind as usize)
            .copied()
            .unwrap_or("None")
            .to_string(),
        prefix: i32::from(slot.prefix),
        stack: i32::try_from(slot.count).unwrap_or(i32::MAX),
    }
}

/// `ScenarioTestLoadout.Prepare(Player)` (`ScenarioTestLoadout.cs:77-92`) over
/// the App's split state: clock, selection, life/mana, the minions
/// (`Fill(Minions)` `:86`/`:114-128` — every active owned projectile whose
/// `minion_spawn_info` is a `MinionSpawnFromInventoryItem`), the hotbar + ammo
/// rows (`Items_Inventory`, inventory indices `0..10` + `54..58`), the full
/// armor and misc-equip arrays, the active buffs.
fn prepare_loadout(app: &App) -> crate::loadout::ScenarioTestLoadout {
    use crate::loadout::{BuffRecord, MinionRecord, ScenarioTestLoadout};
    let mut loadout = ScenarioTestLoadout {
        day_time: app.world.day_time,
        time_of_day: app.world.time as i32,
        selected_item: app.selected,
        ..Default::default()
    };
    let Some(p) = app.player.as_ref() else {
        return loadout;
    };
    loadout.life = p.hp;
    loadout.life_max = p.max_hp;
    loadout.mana = p.mana;
    // `ManaMax = player.statManaMax` (`ScenarioTestLoadout.cs:85`) — the
    // PERMANENT cap (`mana_max_base`), not the effective `mana_max`
    // (`statManaMax2`, rebased from `mana_max_base` each ResetEffects).
    loadout.mana_max = p.mana_max_base;
    // `Fill(Minions)` (`ScenarioTestLoadout.cs:86`, `:114-128`): the active
    // projectiles owned by `Main.myPlayer` whose `MinionSpawnInfo` is the
    // item-use record, in pool order.
    let my_player = app.local_id as u8;
    for q in app.projectiles.slots() {
        if q.active && q.owner == my_player {
            if let Some((item_type, item_prefix)) = q.minion_spawn_info {
                loadout.minions.push(MinionRecord {
                    item_type: i32::from(item_type),
                    item_prefix: i32::from(item_prefix),
                });
            }
        }
    }
    for i in 0..10 {
        if let Some(s) = app.inventory.get(i) {
            loadout.items_inventory.push(loadout_item_record(i, s));
        }
    }
    for (i, s) in app.equip.ammo.iter().enumerate() {
        let index = crate::item::INV + crate::inv::COINS + i;
        loadout
            .items_inventory
            .push(loadout_item_record(index, s));
    }
    for (i, s) in app.equip.armor.iter().enumerate() {
        loadout.items_armor.push(loadout_item_record(i, s));
    }
    for (i, s) in app.equip.misc_equips.iter().enumerate() {
        loadout
            .items_equipment
            .push(loadout_item_record(i, s));
    }
    for i in 0..p.buffs.buff_type.len() {
        let kind = p.buffs.buff_type[i];
        if kind != 0 {
            let name = crate::lang_tables::BUFF_ID
                .iter()
                .find(|&&(id, _)| id == kind)
                .map(|&(_, name)| name.to_string())
                .unwrap_or_default();
            loadout.buffs.push(BuffRecord {
                index: i,
                kind_name: name,
                time: p.buffs.buff_time[i],
            });
        }
    }
    loadout
}

/// `ScenarioTestLoadout.Serialize` (`ScenarioTestLoadout.cs:205-208`) — the
/// Newtonsoft contract with `DefaultValueHandling.Ignore`: PascalCase fields,
/// default scalars/bools omitted. The six list fields are initialised to
/// non-null `new List<...>()` (`ScenarioTestLoadout.cs:56-66`), so
/// `DefaultValueHandling.Ignore` (which omits only `default(T)` = `null` for
/// a reference type) writes every list — empty ones as `[]` — in record order.
fn loadout_to_json(loadout: &crate::loadout::ScenarioTestLoadout) -> serde_json::Value {
    use serde_json::{Map, Value};
    fn items(records: &[crate::loadout::ItemRecord]) -> Value {
        Value::Array(
            records
                .iter()
                .map(|r| {
                    let mut o = Map::new();
                    if r.index != 0 {
                        o.insert("Index".into(), Value::from(r.index as u64));
                    }
                    o.insert("Type".into(), Value::from(r.kind_name.as_str()));
                    if r.prefix != 0 {
                        o.insert("Prefix".into(), Value::from(r.prefix));
                    }
                    if r.stack != 0 {
                        o.insert("Stack".into(), Value::from(r.stack));
                    }
                    Value::Object(o)
                })
                .collect(),
        )
    }
    let mut o = Map::new();
    if loadout.day_time {
        o.insert("DayTime".into(), Value::Bool(true));
    }
    if loadout.time_of_day != 0 {
        o.insert("TimeOfDay".into(), Value::from(loadout.time_of_day));
    }
    if loadout.selected_item != 0 {
        o.insert("SelectedItem".into(), Value::from(loadout.selected_item as u64));
    }
    if loadout.life != 0 {
        o.insert("Life".into(), Value::from(loadout.life));
    }
    if loadout.life_max != 0 {
        o.insert("LifeMax".into(), Value::from(loadout.life_max));
    }
    if loadout.mana != 0 {
        o.insert("Mana".into(), Value::from(loadout.mana));
    }
    if loadout.mana_max != 0 {
        o.insert("ManaMax".into(), Value::from(loadout.mana_max));
    }
    o.insert(
        "Minions".into(),
        Value::Array(
            loadout
                .minions
                .iter()
                .map(|m| {
                    let mut r = Map::new();
                    if m.item_type != 0 {
                        r.insert("ItemType".into(), Value::from(m.item_type));
                    }
                    if m.item_prefix != 0 {
                        r.insert("ItemPrefix".into(), Value::from(m.item_prefix));
                    }
                    Value::Object(r)
                })
                .collect(),
        ),
    );
    o.insert("Items_Inventory".into(), items(&loadout.items_inventory));
    o.insert("Items_Ammo".into(), items(&loadout.items_ammo));
    o.insert("Items_Armor".into(), items(&loadout.items_armor));
    o.insert("Items_Equipment".into(), items(&loadout.items_equipment));
    o.insert(
        "Buffs".into(),
        Value::Array(
            loadout
                .buffs
                .iter()
                .map(|b| {
                    let mut r = Map::new();
                    if b.index != 0 {
                        r.insert("Index".into(), Value::from(b.index as u64));
                    }
                    r.insert("Type".into(), Value::from(b.kind_name.as_str()));
                    if b.time != 0 {
                        r.insert("Time".into(), Value::from(b.time));
                    }
                    Value::Object(r)
                })
                .collect(),
        ),
    );
    Value::Object(o)
}

/// `ScenarioTestLoadout.Set` (`ScenarioTestLoadout.cs:247-251`):
/// `Directory.CreateDirectory(LoadoutsPath)` + `File.WriteAllText(ToFilePath,
/// Serialize(config))`.
fn write_loadout_file(
    dir: &std::path::Path,
    name: &str,
    loadout: &crate::loadout::ScenarioTestLoadout,
) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    // `Formatting.Indented` ends lines with `Environment.NewLine` (`\r\n` on
    // Windows, `ScenarioTestLoadout.cs:205-207`); serde_json emits only `\n`.
    let text = serde_json::to_string_pretty(&loadout_to_json(loadout))
        .map_err(std::io::Error::other)?
        .replace('\n', "\r\n");
    std::fs::write(dir.join(format!("{name}.json")), text)
}

std::thread_local! {
    /// The search-button hover latch for the station-filter layout
    /// (`NewCraftingUI.UpdateText`, `NewCraftingUI.cs:419-428` sets the bar's
    /// width from the active filter's title; `ui::crafting::hover_sound_cues`
    /// builds the unfiltered layout, so only its magnifier bit 0 moves).
    static CRAFT_SEARCH_BUTTON_HOVER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// `ResetRecipes` (`NewCraftingUI.cs:575-587`) from a tab click, a search
    /// change or a station-filter change — consumed once the frame's raw
    /// available list exists to drop a selection whose `_recipeListLookup`
    /// entry is gone (`UpdateContents` `:618-621`).
    static CRAFT_RESET_PENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The last-seen crafting query + station filter, to notice the
    /// `ResetRecipes` triggers written outside this handler (the keyboard
    /// seam's `set_search_text` and the tile-interaction filter).
    static CRAFT_RESET_LATCH: std::cell::RefCell<(String, Option<craft::CraftingFilter>)> =
        const { std::cell::RefCell::new((String::new(), None)) };
}

/// The shop row as the `ItemSlot` the movement/stack gates read — the
/// stock instance's kind/prefix/stack (`ShopEntry`; the fresh
/// `SetDefaults` rows carry prefix 0, stack 1).
fn shop_row_slot(entry: &crate::shop::ShopEntry) -> ItemSlot {
    ItemSlot {
        kind: entry.item,
        name: crate::itemdata::ITEMS[entry.item as usize].name,
        count: entry.stack,
        prefix: entry.prefix,
    }
}

/// `Item.FitsAmmoSlot` (`Item.cs:1364-1371`) over the registry's ammo/bait
/// flags and the port's `not_ammo`/`paint_or_coating` sets:
/// `if ((type != 0 && ammo <= 0 && bait <= 0 && type != 530 && type != 849 &&
/// !PaintOrCoating) || notAmmo) return type == 353; return true;` — the
/// canonical copy lives in `crate::item::fits_ammo_slot`.
fn fits_ammo_slot(kind: u16) -> bool {
    crate::item::fits_ammo_slot(kind)
}

/// `ItemSlot.CanEquipInArmorSlot`'s port lives in `app::equip_swap`
/// (S1-P-i48) — the full gate incl. the `HasSameItemInSlot` duplicate half,
/// the `DualEquipArmor` bypass (`ItemID.cs:336`) and the accessory collision
/// set, all reading the live `Player.armor` arrays.

/// `ItemSlot.PickItemMovementAction` (`ItemSlot.cs:1459-1612`) — the action id
/// the C# assigns to the cursor's `check` item over `slot` of `context`: `-1`
/// refuses the move, `0` is the generic move, `1` an equip, `2` a dye, `3`/`4`
/// the shop arms, `5` the Journey duplicate. `target` is the C#'s `inv[slot]`,
/// read by the ctx 15/29 arms only. `equip` carries the C#'s
/// `Main.LocalPlayer` + `Player.armor` for the ctx 8-11
/// `CanEquipInArmorSlot` gate (S1-P-i48); `None` (the coin/ammo callers, which
/// never reach those arms) refuses them — there is no live player state to
/// check against.
///
/// Each arm applies the C# predicate its data allows; the per-arm comments
/// name the gates whose data the port does not carry yet (the display doll's
/// `AccSlots` for 24). The 5/16/19/20/38 gates (`prefix::can_have_prefixes`,
/// `sortdata::PROJ_HOOK`, `buffs::is_vanity_pet`/`is_light_pet`,
/// `TEDisplayDoll.AcceptedInWeaponSlot`) and the 17/18/39 arms DO carry their
/// data (`Item.mountType` is `ItemDef.mount_type`, `MountID.Sets.Cart` is
/// `mount::is_cart`). `favorited` is the cursor item's `Item.favorited` and the
/// open container is the `equip` player's `Player.chest`
/// (`GetCurrentContainer`, `Player.cs:33812-33823`), read by the ctx 4/32
/// `ChestUI.IsBlockedFromTransferIntoChest` gate.
pub(crate) fn pick_item_movement_action(
    context: i32,
    check: &ItemSlot,
    slot: usize,
    target: &ItemSlot,
    equip: Option<(&crate::player::Player, &[ItemSlot; crate::inv::ARMOR])>,
    favorited: bool,
) -> i32 {
    let air = check.kind == 0;
    let def = registry::get(check.kind);
    let mut result = -1;
    match context {
        // `:1465-1467`
        0 => result = 0,
        // `:1468-1473`
        1 => {
            if air || is_coin_kind(check.kind) {
                result = 0;
            }
        }
        // `:1474-1479`
        2 => {
            if fits_ammo_slot(check.kind) {
                result = 0;
            }
        }
        // `:1480-1482`
        3 => result = 0,
        // `:1483-1492` — `ChestUI.IsBlockedFromTransferIntoChest`
        // (`ChestUI.cs:1283-1294`): a favorited money trough (3213) into the
        // bank (`chest == -2`) or a favorited Void Bag (4131/5325) into the
        // bank4 (`chest == -5`) refuses the transfer.
        4 | 32 => {
            let chest = equip.map_or(crate::bank::CHEST_CLOSED, |(p, _)| p.chest);
            let blocked = favorited
                && ((check.kind == 3213 && chest == -2)
                    || ((check.kind == 4131 || check.kind == 5325) && chest == -5));
            if !blocked {
                result = 0;
            }
        }
        // `:1493-1498` — `CanHavePrefixes` (`GetRollablePrefixes() != null`,
        // `Item.cs:489-490`; `prefix::rollable_prefixes`).
        5 => {
            if air || crate::prefix::can_have_prefixes(check.kind) {
                result = 1;
            }
        }
        // `:1499-1501`
        6 => result = 0,
        // `:1502-1507`
        7 => {
            if def.is_some_and(|d| d.material) || air {
                result = 0;
            }
        }
        // `:1508-1516` — `CanEquipInArmorSlot` over the live player + armour
        // set (S1-P-i48: the duplicate/collision halves and the
        // `DualEquipArmor` bypass are modelled in `equip_swap`).
        8 | 9 | 10 | 11 => {
            if air
                || equip.is_some_and(|(p, armor)| {
                    crate::app::equip_swap::can_equip_in_armor_slot(check, slot, p, armor)
                })
            {
                result = 1;
            }
        }
        // `:1538-1543`
        12 | 25 | 27 | 33 => result = 2,
        // `:1544-1557` — the shop buy/sell ladder.
        15 => {
            let max = registry::max_stack(check.kind);
            if air && target.kind > 0 {
                result = 3;
            } else if check.kind == target.kind
                && check.kind > 0
                && check.count < max
                && target.count > 0
            {
                result = 3;
            } else if target.kind == 0 && check.kind > 0 && !is_coin_kind(check.kind) {
                result = 4;
            }
        }
        // `:1558-1563` — `Main.projHook[shoot]`: the item's `shoot`
        // (`ItemDef.projectile`) is an aiStyle-7 hook projectile.
        16 => {
            if air
                || def.is_some_and(|d| {
                    d.projectile.is_some_and(|p| crate::sortdata::PROJ_HOOK.get(p))
                })
            {
                result = 1;
            }
        }
        // `:1564-1569`, `:1588-1593` — the `checkItem.mountType` gates
        // (`Item.mountType` = `ItemDef.mount_type`, `MountID.Sets.Cart` =
        // `crate::mount::is_cart`).
        17 => {
            let mt = def.map_or(-1, |d| d.mount_type);
            if air || (mt != -1 && !crate::mount::is_cart(mt)) {
                result = 1;
            }
        }
        18 => {
            let mt = def.map_or(-1, |d| d.mount_type);
            if air || (mt != -1 && crate::mount::is_cart(mt)) {
                result = 1;
            }
        }
        39 => {
            if air || def.is_some_and(|d| d.mount_type != -1) {
                result = 1;
            }
        }
        // `:1582-1587`, `:1594-1599` — `Main.vanityPet` / `Main.lightPet`
        // over `checkItem.buffType` (`ItemDef.buff_type`).
        19 => {
            if air
                || def.is_some_and(|d| {
                    d.buff_type > 0
                        && crate::buffs::is_vanity_pet(d.buff_type)
                        && !crate::buffs::is_light_pet(d.buff_type)
                })
            {
                result = 1;
            }
        }
        20 => {
            if air
                || def.is_some_and(|d| {
                    d.buff_type > 0 && crate::buffs::is_light_pet(d.buff_type)
                })
            {
                result = 1;
            }
        }
        // `:1517-1522`
        23 => {
            if air
                || (slot == 0 && def.is_some_and(|d| d.head_slot > 0))
                || (slot == 1 && def.is_some_and(|d| d.body_slot > 0))
                || (slot == 2 && def.is_some_and(|d| d.leg_slot > 0))
            {
                result = 1;
            }
        }
        // `:1529-1537` — `CanEquipAccessoryInSlot` over the display doll's
        // `AccSlots` is not modelled (the port has no display-doll runtime
        // tile entity, c0898); the `accessory` flag is the whole port test.
        24 => {
            if air || def.is_some_and(|d| d.accessory) {
                result = 1;
            }
        }
        // `:1523-1528`
        26 => {
            if air || def.is_some_and(|d| d.head_slot > 0) {
                result = 1;
            }
        }
        // `:1600-1605`
        29 => {
            if air && target.kind > 0 {
                result = 5;
            }
        }
        // `:1607-1610`
        30 => result = 0,
        // `:1576-1581` — `TEDisplayDoll.AcceptedInWeaponSlot`
        // (`TEDisplayDoll.cs:687-694`).
        38 => {
            if air || doll_accepted_in_weapon_slot(check.kind) {
                result = 1;
            }
        }
        _ => {}
    }
    result
}

/// `TEDisplayDoll.AcceptedInWeaponSlot` (`TEDisplayDoll.cs:687-694`): a
/// weaponless/mount item needs a `holdStyle`, everything else is accepted
/// (the same predicate `ui::slot::doll_accepted_in_weapon_slot` applies to
/// the context-38 dim fade / highlight).
fn doll_accepted_in_weapon_slot(kind: u16) -> bool {
    let Some(d) = registry::get(kind) else {
        return false;
    };
    if d.use_style == 0 || d.mount_type != -1 {
        d.hold_style != 0
    } else {
        true
    }
}

/// The accepted-move gate `PickItemMovementAction` gives a context before the
/// shared action-0 move runs: `result != -1`. The coin/ammo callers carry no
/// slot or target, so the slot-only arms (8-11, 23, 26) and the ctx 15/29
/// target arms answer for the empty slot — neither row reaches them.
pub(crate) fn context_accepts(context: i32, kind: u16) -> bool {
    let check = ItemSlot {
        kind,
        name: "",
        count: u32::from(kind != 0),
        prefix: 0,
    };
    pick_item_movement_action(context, &check, 0, &EMPTY_SLOT, None, false) != -1
}

/// `Main.DrawInventory`'s misc-equip context -> `Player.miscEquips` index
/// (`Main.cs:42282-42302`: 19 pet, 20 light, 18 cart, 17 mount, 16 grapple —
/// the same `MISC_CONTEXT` the draw lays out).
fn misc_index(context: i32) -> Option<usize> {
    Some(match context {
        19 => 0,
        20 => 1,
        18 => 2,
        17 => 3,
        16 => 4,
        _ => return None,
    })
}

/// `Item.IsNotTheSameAs` (`Item.cs:42039-42046`): different type, or the same
/// count and a different prefix.
fn is_not_the_same_as(a: &ItemSlot, b: &ItemSlot) -> bool {
    if a.kind == b.kind && a.count == b.count {
        return a.prefix != b.prefix;
    }
    true
}

/// `ItemSlot.LeftClick`'s action-1 body (`ItemSlot.cs:1019-1119`) — the equip
/// rows. The achievement hooks and the display-doll net packets are
/// constants-off (ANALYSIS). Returns whether a cue should play.
fn equip_left_click(held: &mut ItemSlot, target: &mut ItemSlot) -> bool {
    if held.count == 1 && held.kind > 0 && target.kind > 0 && is_not_the_same_as(target, held) {
        // `:1020-1023` — the one-for-one swap with something already worn.
        std::mem::swap(held, target);
        true
    } else if held.count == 0 && target.kind > 0 {
        // `:1044-1058` — taking the worn piece onto an air cursor.
        std::mem::swap(held, target);
        true
    } else if held.kind > 0 && target.count == 0 {
        // `:1060-1084` — placing onto an empty row: one at a time unless the
        // cursor holds a single.
        if held.count == 1 {
            std::mem::swap(held, target);
        } else {
            *target = ItemSlot {
                count: 1,
                ..*held
            };
            held.count -= 1;
        }
        true
    } else {
        false
    }
}

/// `ItemSlot.LeftClick`'s action-2 body (`ItemSlot.cs:1121-1218`) — the dye
/// rows, which additionally demand that a held dye is not the worn kind.
fn dye_left_click(held: &mut ItemSlot, target: &mut ItemSlot, held_dye: bool) -> bool {
    if held.count == 1 && held_dye && target.kind > 0 && target.kind != held.kind {
        // `:1122-1125`
        std::mem::swap(held, target);
        true
    } else if held.count == 0 && target.kind > 0 {
        // `:1148-1162`
        std::mem::swap(held, target);
        true
    } else if held_dye && target.count == 0 {
        // `:1164-1187` — the multi-stack path is `SetDefaults(type)`, which
        // resets the prefix (`Item.cs:49022` sets `stack = 1`).
        if held.count == 1 {
            std::mem::swap(held, target);
        } else {
            held.count -= 1;
            *target = ItemSlot {
                kind: held.kind,
                name: held.name,
                count: 1,
                prefix: 0,
            };
        }
        true
    } else {
        false
    }
}

/// `Main.DrawInventory`'s 10x5 grid cell hit test (`Main.cs:42108-42127`):
/// `for (int i = 0; i < 10; i++) for (int j = 0; j < 5; j++) { int num7 =
/// (int)(20f + (float)(i * 56) * inventoryScale) + num; int num8 = (int)(20f
/// + (float)(j * 56) * inventoryScale) + num2; ... if (mouseX >= num7 &&
/// (float)mouseX <= (float)num7 + Width * inventoryScale && mouseY >= num8 &&
/// (float)mouseY <= (float)num8 + Height * inventoryScale) ... }`. `num =
/// num2 = 0` (`:42090-42091`), `inventoryScale = 0.85` (`:42103`) and the
/// cell origin truncates to an int before the inclusive `cell * scale` span,
/// so each cell's edges sit on the same integral origin as the drawn slot.
/// Returns the vanilla slot index `i + j * 10`.
fn inventory_grid_slot_at(m: Vec2) -> Option<usize> {
    let s = 0.85;
    let cell = 52.0;
    for i in 0..10 {
        let x = (20.0 + i as f32 * 56.0 * s) as i32 as f32; // `num7`, `:42112`
        if m.x < x || m.x > x + cell * s {
            continue;
        }
        for j in 0..5 {
            let y = (20.0 + j as f32 * 56.0 * s) as i32 as f32; // `num8`, `:42113`
            if m.y >= y && m.y <= y + cell * s {
                return Some((i + j * 10) as usize);
            }
        }
    }
    None
}

/// [`App::slot_at_mouse`]'s body over disjoint fields — the draw pass's
/// field destructure holds `renderer`/`lookups` mutably, so a whole-`self`
/// method call there would conflict (the S1-W4-g81 seal); the free form
/// reads only the fields the hit test needs (`ghost` is the live
/// `LocalPlayer.ghost` latch — the closed-hotbar gate).
pub(crate) fn slot_at_mouse_fields(
    m: Vec2,
    inventory_open: bool,
    hotbar_scales: &[f32; HOTBAR],
    ghost: bool,
) -> Option<usize> {
    if inventory_open {
        inventory_grid_slot_at(m)
    } else {
        // `GUIHotbarDrawInner` (`Main.cs:44731-44798`): same per-slot geometry
        // as the draw pass — row `y` `(int)(20 + 22 * (1 - scale))`, x advance
        // `(int)(Width * scale) + 4`, hover size the untruncated `Width * scale`
        // (`ui::slot::closed_hotbar_metrics`).
        // The ghost early-return (`Main.cs:44733-44736`) — the live twin
        // (`App::slot_at_mouse`) carries it; no hotbar hover while the
        // hardcore ghost flies.
        if ghost {
            return None;
        }
        let mut x = 20.0;
        for i in 0..HOTBAR {
            let sc = hotbar_scales[i].clamp(0.75, 1.0);
            let (y, advance, size) = ui::slot::closed_hotbar_metrics(sc);
            if m.x >= x && m.x <= x + size && m.y >= y && m.y <= y + size {
                return Some(i);
            }
            x += advance;
        }
        None
    }
}

/// [`App::coin_ammo_at_mouse`]'s body over disjoint fields (the draw
/// pass's destructure holds `lookups` — the S1-W4-g81 seal's free form).
pub(crate) fn coin_ammo_at_mouse_fields(
    mouse: Vec2,
    inventory_open: bool,
    bestiary_open: bool,
    cell: f32,
) -> Option<(i32, usize)> {
    if !inventory_open || bestiary_open {
        return None;
    }
    ui::inventory::coin_ammo_hit(mouse, cell)
}

impl App {
    /// The slot under the cursor, using the same geometry as `draw_hud`.
    pub(crate) fn slot_at_mouse(&self) -> Option<usize> {
        let m = self.hud_pointer();
        if self.inventory_open {
            inventory_grid_slot_at(m)
        } else {
            // `GUIHotbarDrawInner` (`Main.cs:44731-44798`): same per-slot geometry
            // as the draw pass — row `y` `(int)(20 + 22 * (1 - scale))`, x advance
            // `(int)(Width * scale) + 4`, hover size the untruncated `Width * scale`
            // (`ui::slot::closed_hotbar_metrics`).
            // W4-c46 final — the ghost early-return (`Main.cs:44733-44736`): no hotbar
            // hover/click while the hardcore ghost flies (the whole function
            // returns before the slot loop).
            if self.player.as_ref().is_some_and(|p| p.ghost) {
                return None;
            }
            let mut x = 20.0;
            for i in 0..HOTBAR {
                let sc = self.hotbar_scales[i].clamp(0.75, 1.0);
                let (y, advance, size) = ui::slot::closed_hotbar_metrics(sc);
                if m.x >= x && m.x <= x + size && m.y >= y && m.y <= y + size {
                    return Some(i);
                }
                x += advance;
            }
            None
        }
    }

    /// The shop grid's cell under the cursor — `Main.DrawInventory`'s shop
    /// block (`Main.cs:42895-42916`): 10×4 cells at `(int)(73 + i*56*0.755)`,
    /// `(int)(invBottom + j*56*0.755)` with `Main.invBottom = 258`
    /// (`Main.cs:6893`), the hit rect the `InventoryBack` size × 0.755
    /// (`:42908`, inclusive on all four edges). `None` while no shop draws
    /// (`npcShop > 0 && !PipsUseGrid`, the `:42882` gate).
    pub(crate) fn shop_slot_at_mouse(&self) -> Option<usize> {
        if self.shop_npc.is_none() || !self.inventory_open {
            return None;
        }
        let cell = self.lookups.ui_back.map_or(52.0, |b| b.width as f32);
        ui::inventory::shop_slot_at(self.hud_pointer(), cell)
    }

    /// W4-g56 — `Player.mouseInterface`'s hover surfaces (`Main.cs:61811-
    /// 61812` latches it into `lastMouseInterface` at the update tail; the
    /// void-lens gate reads the LAST frame's value, `Main.cs:37688`). The
    /// port recomputes the same set at the interface-draw tail: the open
    /// inventory's grid/coin/ammo/trash/equipment cells, the shop grid,
    /// the chest panel's rect and the bank panel's cells. The reforge
    /// inline block and the minimap-frame hover ride their own flags
    /// (`minimap_hover`); the crafting panel's `mouseInterface` is the
    /// covering gate the chest draw already reads.
    /// The hovered chat snippet (`ChatManager.cs:220-236`): row anchor
    /// `(88, h - 30 - 28 - i*22)` + the same per-span size the draw/wrap use —
    /// an `[i:...]` item snippet is the 24x24 `UniqueDraw` box
    /// (`ItemTagHandler.cs:41-49`), a glyph 26x26 (`GlyphTagHandler.cs:132`),
    /// text/achievement `MeasureString(text) * scale` (`ChatManager.cs:162`).
    /// `DrawColorCodedString` (`:234`) tests `vec.Between(pos, pos + Size)`
    /// and the last hit wins, across rows too (`RemadeChatMonitor.cs:85-90`).
    /// Only the `CheckForHover` kinds (item/achievement) answer.
    fn chat_hovered_span(&self) -> Option<crate::chat::ChatSpan> {
        if self.front.is_some() || self.menu.is_some() {
            return None;
        }
        let p = self.hud_pointer();
        let (_, sh) = self.hud_screen_size();
        let font = self.lookups.ui_font.as_ref();
        let mut hovered = None;
        // `Main.DrawPlayerChat`'s input line (`Main.cs:42073-42081`): the live
        // input snippet list (`chat_input_spans`, `:42060-42071`) is hit-tested
        // at `(88, screenHeight - 30)` with the same per-span sizes as the log
        // rows, and the hovered snippet runs its `OnHover`/`OnClick` under the
        // `IgnoreMouseInterface` gate (`:42074-42080`).
        if self.chat.open {
            let y = sh - 30.0;
            let mut x = 88.0;
            let input = crate::ui::chat_input_spans(
                &self.chat.text,
                &self.chat.ime_composition,
                self.text_blinker.on,
            );
            for span in &input {
                let (w, h) = match span.kind {
                    crate::chat::ChatSnippetKind::Item => (24.0, 24.0),
                    crate::chat::ChatSnippetKind::Glyph { .. } => (26.0, 26.0),
                    _ => crate::ui::text_wrap::measure_string(font, &span.text),
                };
                if matches!(
                    span.kind,
                    crate::chat::ChatSnippetKind::Item
                        | crate::chat::ChatSnippetKind::Achievement
                ) && p.x >= x
                    && p.x <= x + w
                    && p.y >= y
                    && p.y <= y + h
                {
                    hovered = Some(span.clone());
                }
                x += w;
            }
        }
        for (row, line) in self.chat.visible_lines(self.chat.open).enumerate() {
            let y = sh - 30.0 - 28.0 - row as f32 * 22.0;
            let mut x = 88.0;
            for span in &line.spans {
                let (w, h) = match span.kind {
                    crate::chat::ChatSnippetKind::Item => (24.0, 24.0),
                    crate::chat::ChatSnippetKind::Glyph { .. } => (26.0, 26.0),
                    _ => crate::ui::text_wrap::measure_string(font, &span.text),
                };
                if matches!(
                    span.kind,
                    crate::chat::ChatSnippetKind::Item
                        | crate::chat::ChatSnippetKind::Achievement
                ) && p.x >= x
                    && p.x <= x + w
                    && p.y >= y
                    && p.y <= y + h
                {
                    hovered = Some(span.clone());
                }
                x += w;
            }
        }
        hovered
    }

    /// `RemadeChatMonitor.cs:98-107`: the hovered snippet sets
    /// `LocalPlayer.mouseInterface`; an item snippet lights `Main.HoverItem`
    /// (`ItemTagHandler.cs:29-33`), an achievement snippet opens the screen
    /// on a click (`AchievementTagHandler.cs:21-25`). The whole hover/click
    /// tail is gated on `!PlayerInput.IgnoreMouseInterface` (`:99`).
    pub(crate) fn update_chat_interaction(&mut self) {
        if self.ignore_mouse_interface() {
            // `RemadeChatMonitor.cs:99`: no `OnHover` / `mouseInterface = true`
            // / `OnClick` while an item is in use.
            self.chat_mouse_interface = false;
            self.chat.hover_item = None;
            return;
        }
        let hovered = self.chat_hovered_span();
        self.chat_mouse_interface = hovered.is_some();
        self.chat.hover_item = match &hovered {
            Some(span) if matches!(span.kind, crate::chat::ChatSnippetKind::Item) => {
                crate::chat::item_from_tag(&span.text_original)
            }
            _ => None,
        };
        if let Some(span) = hovered {
            if matches!(span.kind, crate::chat::ChatSnippetKind::Achievement)
                && self.ui_left_press
            {
                if let Some(name) = crate::chat::achievement_from_tag(&span.text_original) {
                    self.open_achievements_and_goto(name);
                    // The click belongs to the chat link (the C# draw's
                    // hovered-snippet `OnClick`, `RemadeChatMonitor.cs:105`).
                    self.ui_left_press = false;
                }
            }
        }
    }

    /// `PlayerInput.IgnoreMouseInterface` (`PlayerInput.cs:406-421`):
    /// `Main.LocalPlayer.UsingOrReusingItem && !UsingGamepad &&
    /// !Main.gamePaused`. `UsingOrReusingItem` is `itemAnimation > 0 ||
    /// reuseDelay > 0 || channel || pendingItemReuse` (`Player.cs:4055-4065`);
    /// the port never reports a gamepad. Same composite as
    /// `journey_clicks.rs:77-83` and the minimap gate (`clicks.rs:1939-1943`).
    /// `ignore_mouse_interface` is `PlayerInput.IgnoreMouseInterface`.
    pub(crate) fn ignore_mouse_interface(&self) -> bool {
        let using_or_reusing = self.swing > 0.0
            || self.reuse_delay > 0.0
            || self.pending_item_reuse
            || self.player.as_ref().is_some_and(|p| p.channel);
        using_or_reusing && !self.game_paused
    }

    /// `GUIHotbarDrawInner`'s hover gates (`Main.cs:44762-44764`): the locked
    /// hotbar (`Player.hbLocked`), `PlayerInput.IgnoreMouseInterface`, the
    /// torch auto-select hold (`Player.controlTorch`) and an active channel
    /// all suppress the closed hotbar's mouse claim AND its select arm.
    /// Shared by [`Self::mouse_interface_now`] and the closed-hotbar click path
    /// so the two cannot drift.
    pub(crate) fn hotbar_claim_suppressed(&self) -> bool {
        let hb_locked = self.player.as_ref().is_some_and(|p| p.hb_locked);
        let control_torch = self.player.as_ref().is_some_and(|p| p.control_torch);
        let channel = self.player.as_ref().is_some_and(|p| p.channel);
        hb_locked || self.ignore_mouse_interface() || control_torch || channel
    }

    pub(crate) fn mouse_interface_now(&self) -> bool {
        // `PlayerInput.IgnoreMouseInterface` (`PlayerInput.cs:406-421`): every
        // `mouseInterface` claim below is gated on
        // `!PlayerInput.IgnoreMouseInterface` in C# (`Main.cs:42104`,
        // `:42116`, `:42173`, `:42177`, `:43624`, `:44474`, `:44762`,
        // `ChestUI.cs:360`, `RemadeChatMonitor.cs:99`). The one exception is
        // `ChestUI.Draw`'s `FloatIntersect` rect (`ChestUI.cs:84-87`), which
        // has no such term — keep it outside the gate.
        if self.ignore_mouse_interface() {
            // `ChestUI.Draw` (`ChestUI.cs:81-87`): the `FloatIntersect` panel
            // rect has no `IgnoreMouseInterface` term and covers every
            // `chest != -1` — world chests and the banks `-2..-5`.
            if !self.crafting_open && self.open_container() != crate::bank::CHEST_CLOSED {
                let pointer = self.hud_pointer();
                return pointer.x >= 73.0
                    && pointer.x <= 73.0 + 560.0 * 0.755
                    && pointer.y >= 258.0
                    && pointer.y <= 258.0 + 224.0 * 0.755;
            }
            return false;
        }
        // The minimap hover only exists while `MinimapFrame.Update` runs
        // (`Main.cs:55546`'s `DrawTo` gate); `handle_minimap_clicks` clears the
        // latch on a not-live frame, so this claim and the world-use
        // standdowns (`world_sim/editing.rs`, `.../projectiles.rs`) agree.
        if self.minimap_hover.is_some() || self.chat_mouse_interface {
            return true;
        }
        // `InGamePopups.cs:124`: a hovered in-game notification toast sets
        // `Main.player[Main.myPlayer].mouseInterface = true` (recorded by
        // `ui::notifications::draw`); the `IgnoreMouseInterface` early return
        // above already suppresses the claim while an item is in use.
        if self.notifications.hovered {
            return true;
        }
        if !self.inventory_open {
            // `Main.cs:44325-44328`/`:44474-44490`: `DrawInterface_Resources_Buffs`
            // runs while `!playerInventory`, and a hovered HUD buff icon
            // (`buff_hud_slot_at`, the draw's own geometry) sets
            // `player.mouseInterface`.
            if let Some(p) = self.player.as_ref() {
                if ui::resources::buff_hud_slot_at(
                    self.hud_pointer(),
                    p,
                    &self.lookups,
                    self.ignore_mouse_interface(),
                )
                .is_some()
                {
                    return true;
                }
            }
            // `Main.cs:44762-44764` (`GUIHotbarDrawInner`): the hotbar only
            // claims the mouse while the locked hotbar / the torch
            // auto-select hold / an active channel leave it free — exactly
            // the gates the click arm applies (`clicks.rs:4625-4630`).
            if self.hotbar_claim_suppressed() {
                return false;
            }
            return self.slot_at_mouse().is_some();
        }
        // `Main.DrawInventory` (`Main.cs:41018-41020`): the whole grid
        // bounding rect — not only the individual cells — sets
        // `Main.player[Main.myPlayer].mouseInterface`. Every cell hit test
        // still runs below (the per-cell `:41030-41037` arm).
        let (sw, sh) = self.hud_screen_size();
        // `:42104`: `mouseX > 20 && mouseX < (int)(20f + 560f * 0.85) &&
        // mouseY > 20 && mouseY < (int)(20f + 280f * 0.85)` — STRICT on all
        // four sides over the int-truncated pointer (`in_rect` is inclusive
        // on the left/top edges).
        let grid_rect: [f32; 4] = [20.0, 20.0, 560.0 * 0.85, 280.0 * 0.85];
        let pointer = self.hud_pointer();
        let (px, py) = (pointer.x.trunc() as i32, pointer.y.trunc() as i32);
        let (gx, gy) = (grid_rect[0].trunc() as i32, grid_rect[1].trunc() as i32);
        let (gw, gh) = (grid_rect[2].trunc() as i32, grid_rect[3].trunc() as i32);
        if px > gx && px < gx + gw && py > gy && py < gy + gh {
            return true;
        }
        // `Main.DrawHotbarLockIcon` (`Main.cs:43624-43627`, called from
        // `DrawInventory` `:42132`): a hovered hotbar-lock icon sets
        // `player.mouseInterface`. The icon sits left of the grid origin
        // (`hotbar_lock_hit` is the click arm's geometry, `clicks.rs:5821-5829`).
        let push_up = ui::chrome::builder_accs_count_to_show(
            self.player.as_ref().is_some_and(|p| p.info_acc_mech_show_wires),
            self.player.as_ref().is_some_and(|p| p.ruler_line),
            self.player.as_ref().is_some_and(|p| p.ruler_grid),
            self.player.as_ref().is_some_and(|p| p.auto_actuator),
            self.player.as_ref().is_some_and(|p| p.auto_paint),
            self.player.as_ref().is_some_and(|p| p.unlocked_biome_torches),
        ) >= 10;
        if ui::chrome::hotbar_lock_hit(
            &self.lookups,
            push_up,
            pointer,
            self.ignore_mouse_interface(),
        ) {
            return true;
        }
        // `Main.cs:42930-42956` (Quick Stack All at `(498, 244)`) and
        // `:42967-42988` (Sort Inventory at `(534, 244)`): both buttons sit
        // right of the grid rect above and set `player.mouseInterface = true`
        // on hover while `chest == -1 && npcShop == 0` and no pending
        // inventory action (`:42939`/`:42976`). The boxes are the click arm's
        // helpers (`ui::inventory::quick_stack_button_hit`/`sort_button_hit`).
        if self.open_container() == -1
            && self.shop_npc.is_none()
            && !local_player_has_pending_inventory_actions(self)
        {
            let stack_size = self
                .lookups
                .chest_stack
                .first()
                .and_then(|s| s.as_ref())
                .map(|s| (s.width as f32, s.height as f32))
                .unwrap_or((30.0, 30.0));
            let pointer = self.hud_pointer();
            if ui::inventory::quick_stack_button_hit(pointer, stack_size)
                || ui::inventory::sort_button_hit(pointer)
            {
                return true;
            }
        }
        // `Main.cs:42142-42177`: while `mapEnabled`, the four 32x30
        // map-style icons (`screenWidth - 440 + k * 32, 40`, or the stacked
        // `(screenWidth - 40, -200 + k * 32)` under 940 px) set
        // `player.mouseInterface = true` on hover (gated
        // `!PlayerInput.IgnoreMouseInterface`, `:42173`); the click arm reads the
        // same `ui::chrome::map_icon_rect`/`MAP_ICON_HIT` geometry.
        if self.settings.map_enabled && !self.ignore_mouse_interface() {
            let screen = Vec2::new(sw, sh);
            let pointer = self.hud_pointer();
            let (mx, my) = (pointer.x as i32, pointer.y as i32);
            for k in 0..4usize {
                let [x, y] = ui::chrome::map_icon_rect(k, screen);
                let (x, y) = (x as i32, y as i32);
                if mx >= x
                    && mx <= x + ui::chrome::MAP_ICON_HIT[0] as i32
                    && my >= y
                    && my <= y + ui::chrome::MAP_ICON_HIT[1] as i32
                {
                    return true;
                }
            }
        }
        // `Main.DrawBuilderAccToggles` (`Main.cs:48718` et al.): every hovered
        // toggle sets `player.mouseInterface`, and the column sits at x≈3..17
        // from y≈77 — LEFT of the grid rect above. Without this claim the world
        // use/mine fires through the toggle (a13-draw-06-1 / a13-draw-07-2).
        if let Some(p) = self.player.as_ref() {
            if crate::ui::builder_toggles::builder_toggle_hit(
                p,
                self.hud_pointer(),
                self.ignore_mouse_interface(),
            ) {
                return true;
            }
        }
        // `Main.DrawNPCHousesInUI` (`Main.cs:43093-43148`): the housing page
        // (`EquipPage == 1`) claims a one-`56*inventoryScale`-wide band at the
        // right edge from `inventoryTop` down `448*scale`, and the per-cell
        // loop (`:43148-43155`) claims every drawn head cell — including the
        // wrapped columns (`num3 -= 48`) the `ui::housing::layout` geometry
        // lays out and the click arm probes (`clicks.rs:4866-4873`).
        if self.equip_page == 1 {
            let inventory_top = ui::inventory::equip_page_base_y(
                sh,
                self.main_m_h(),
                ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()),
            );
            if px > sw as i32 - 92
                && px < (sw - 92.0 + 56.0 * 0.85) as i32
                && py > inventory_top as i32
                && py < (inventory_top + 448.0 * 0.85) as i32
            {
                return true;
            }
            let cells = ui::housing::layout(
                &ui::housing::heads_for(&self.npcs),
                [sw, sh],
                inventory_top,
                0.85,
            );
            if ui::housing::hover(&cells, [pointer.x, pointer.y], 0.85).is_some() {
                return true;
            }
        }
        // `Main.cs:42463-42466` (`EquipPage == 0` else branch): the same
        // armour-column band applies on the equipment page, plus the
        // vanity/dye column bands (`:42557-42560`, `:42590-42593`) and the
        // accessory hide ticks (`:42525-42527`, gated on `mouseItem.IsAir`).
        if self.equip_page == 0 {
            let show = ui::inventory::ExtraAccessoryShow::of(self.player.as_ref());
            let inventory_top = ui::inventory::equip_page_base_y(sh, self.main_m_h(), show);
            if px > sw as i32 - 92
                && px < (sw - 92.0 + 56.0 * 0.85) as i32
                && py > inventory_top as i32
                && py < (inventory_top + 448.0 * 0.85) as i32
            {
                return true;
            }
            if px > (sw - 64.0 - 28.0 - 47.0) as i32
                && px < (sw - 64.0 - 20.0 - 47.0 + 56.0 * 0.85) as i32
                && py > inventory_top as i32
                && py < (inventory_top + 168.0 * 0.85) as i32
            {
                return true;
            }
            if self.mouse_item.kind == 0 || self.mouse_item.count == 0 {
                let tick = self
                    .lookups
                    .ui_tick_on
                    .as_ref()
                    .map(|s| (s.width as f32, s.height as f32))
                    .unwrap_or((16.0, 16.0));
                let ticks = ui::inventory::accessory_tick_rects(
                    Vec2::new(sw, sh),
                    inventory_top,
                    tick,
                    show,
                );
                if ticks.iter().any(|(_, r)| crate::ui::in_rect(pointer, *r)) {
                    return true;
                }
            }
        }
        // `Main.cs:42896-42899` (open shop, `npcShop > 0`): the whole
        // `560x224*0.755` shop panel rect sets `mouseInterface`, not only the
        // 10x4 cells (`shop_slot_at_mouse` below leaves ~3 px gaps).
        if self.shop_npc.is_some() {
            if px > 73
                && px < (73.0 + 560.0 * 0.755) as i32
                && py > 258
                && py < (258.0 + 224.0 * 0.755) as i32
            {
                return true;
            }
        }
        // `ChestUI.Draw` (`ChestUI.cs:81-87`): any open container — world
        // chests and the banks `-2..-5` (`chest != -1`) — claims the whole
        // 10x4 panel rect through `Utils.FloatIntersect` (inclusive bounds);
        // `DrawSlots` (`ChestUI.cs:359-363`) is the same rect. The world
        // chest's transfer buttons (`ChestUI.cs:266-276`) sit right of it.
        if !self.crafting_open && self.open_container() != crate::bank::CHEST_CLOSED {
            if pointer.x >= 73.0
                && pointer.x <= 73.0 + 560.0 * 0.755
                && pointer.y >= 258.0
                && pointer.y <= 258.0 + 224.0 * 0.755
            {
                return true;
            }
            if self.open_container() >= 0
                && ui::chest::chest_button_hit(
                    &self.lookups,
                    pointer,
                    &self.chest_button_scales,
                    &self.chest_button_hovered,
                    self.open_container(),
                    self.chest_editing(),
                )
                .is_some()
            {
                return true;
            }
        }
        if self.slot_at_mouse().is_some()
            || self.coin_ammo_at_mouse().is_some()
            || self.shop_slot_at_mouse().is_some()
        {
            return true;
        }
        // `Main.DrawBuffIcon` (`Main.cs:44474-44490`): a hovered buff on the
        // misc page's grid also sets `player.mouseInterface`. The band sits
        // under the misc/dye columns, outside every rect above, so without
        // this the world use would leak through a buff icon (`:42416-42431`);
        // the grid geometry is `ui::inventory`'s (`misc_buff_slot_at`).
        if self.equip_page == ui::inventory::EQUIP_PAGE_MISC {
            if let Some(p) = self.player.as_ref() {
                let inventory_top = ui::inventory::equip_page_base_y(
                    sh,
                    self.main_m_h(),
                    ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()),
                );
                if ui::inventory::misc_buff_slot_at(
                    &self.lookups,
                    &p.buffs.buff_type,
                    Vec2::new(sw, sh),
                    inventory_top,
                    self.map_style,
                    self.hud_pointer(),
                )
                .is_some()
                {
                    return true;
                }
                // `Main.cs:42312,42320-42322` (pet/light ticks) and
                // `:42351-42355` (the super-cart tick): `r2 = (r.Left + 34,
                // r.Top - 2, 16, 16)` reaches 6 px right of and 2 px above the
                // `misc_hit` cell, so `equip_cell_at` misses it. Reuse the
                // click arm's `misc_tick_click` geometry (`:5537-5574`): the
                // C# gates both ticks on `mouseItem.IsAir` and the super-cart
                // row on `unlockedSuperCart`.
                let tick = self
                    .lookups
                    .ui_tick_on
                    .as_ref()
                    .map(|s| (s.width as f32, s.height as f32))
                    .unwrap_or((16.0, 16.0));
                let air = self.mouse_item.kind == 0 || self.mouse_item.count == 0;
                if ui::inventory::misc_tick_click(
                    sw,
                    inventory_top,
                    self.hud_pointer(),
                    tick,
                    air,
                    p.unlocked_super_cart,
                )
                .is_some()
                {
                    return true;
                }
            }
        }
        // `Main.cs:42395`/`:42450` (the bestiary/emote icon draws set
        // `mouseInterface` themselves) — the icons sit just outside the grid
        // rect this pass already covers, so the panel behind them could open a
        // chest/dresser/sign (B10).
        let chest_or_shop_ui = ui::inventory::chest_or_shop_ui_visible(
            self.open_container(),
            self.shop_npc.is_some(),
            self.crafting_open,
        );
        let edit_chest = self.chest_editing();
        // `Main.cs:43526` (`DrawEmoteBubblesButton`) / `:43581`
        // (`DrawBestiaryIcon`): both hover claims require
        // `!LocalPlayerHasPendingInventoryActions()`.
        if !local_player_has_pending_inventory_actions(self)
            && (ui::bestiary::button_hit(self.hud_pointer(), chest_or_shop_ui, edit_chest)
                || ui::bestiary::emote_button_hit(
                    self.hud_pointer(),
                    chest_or_shop_ui,
                    edit_chest,
                ))
        {
            return true;
        }
        // B1 — the Journey powers chrome blocks world use exactly like the
        // inventory: every drawn panel/strip/slider sets
        // `Main.LocalPlayer.mouseInterface` while hovered
        // (`UICreativeInfiniteItemsDisplay.Hover_OnUpdate` `:131-137`, the
        // strips' `_hovered` latch `UICreativePowersMenu.cs:247-263`, the
        // slider panels' `UpdateUseMouseInterface`
        // `CreativePowersHelper.cs:186-192`).
        // `CreativeUI.Draw` (`CreativeUI.cs:102-116`): `DrawToggleButton` runs
        // whenever `difficulty == 3 && !Blocked`, independent of `Enabled` —
        // `Enabled` only gates `_powersUI.Draw`. Its hitbox claim
        // (`:153-156`) sets `mouseInterface` even while the menu is closed, so
        // the toggle is probed unconditionally; the layout takes
        // `self.journey.enabled` to keep the short-screen X shift
        // (`:108-111`) on the drawn button. The rest of the chrome only exists
        // while the menu is open.
        if self.journey_available() {
            let (ts, ps, pis) = ui::journey::sheet_sizes(&self.lookups);
            let l =
                ui::journey::layout(Vec2::new(sw, sh), self.journey.enabled, ts, ps, pis);
            if crate::ui::in_rect(self.hud_pointer(), l.toggle) {
                return true;
            }
            if self.journey.enabled
                && ui::journey::mouse_over_chrome(&l, &self.journey, self.hud_pointer())
            {
                return true;
            }
        }
        // L5-5 — the equipment columns (`Main.cs:41284-41289`: every
        // armour/vanity/dye/misc cell's `r.Contains` sets `mouseInterface`;
        // the misc rows :41236/:41269 and the column blocks :41434/:41471/
        // :41499 are the per-cell twins) plus the three page tabs
        // (`Main.DrawPageIcons`, `:42827-42829`). `equip_cell_at` is the same
        // geometry the click pass uses, so the two cannot drift. The housing
        // page (`EquipPage == 1`) has no equipment cells.
        let cell = self.lookups.ui_back.map_or(52.0, |b| b.width as f32);
        let show = ui::inventory::ExtraAccessoryShow::of(self.player.as_ref());
        if self.equip_page == 0 {
            // `Main.DrawLoadoutButtons` (`Main.cs:43033-43089`, called at
            // `:42483` on the `EquipPage == 0` branch): every hovered 32x32
            // loadout button (`rectangle2.Contains(MouseScreen.ToPoint())`,
            // `:43063-43067`) sets `player.mouseInterface = true`; the
            // geometry is the click arm's `ui::loadout::button_hit`.
            let base_y = ui::inventory::equip_page_base_y(sh, self.main_m_h(), show);
            let ignore = self.ignoring_mouse_interface();
            if !ignore
                && ui::loadout::button_hit(
                    sw,
                    base_y,
                    ui::loadout::row_count(show.demon_heart, show.master),
                    [self.hud_pointer().x, self.hud_pointer().y],
                    ignore,
                )
                .is_some()
            {
                return true;
            }
        }
        if ui::inventory::equip_cell_at(
            self.hud_pointer(),
            Vec2::new(sw, sh),
            self.main_m_h(),
            self.equip_page,
            cell,
            show,
        )
        .is_some()
        {
            return true;
        }
        // `Main.cs:42231-42240`: `num20 = 174 + mH`, collapsed by
        // `(int)(56 * inventoryScale * (num19 - 9))` while `screenHeight < 950
        // && num19 >= 10` (both extra accessory rows shown) BEFORE
        // `DrawPageIcons(num20 - 32)`. `equip_page_base_y` is that same num20
        // (the cells/loadout already use it), so tabs, hover and cells agree.
        let num20 = ui::inventory::equip_page_base_y(sh, self.main_m_h(), show);
        // `Main.cs:42793`: tab 2's gate is `Main.mouseItem.dye > 0` — the held
        // stack's `Item.dye`, the same bit the draw path passes (`ui/mod.rs`).
        // The old literal `false` refused a held dye, so the tab highlighted
        // and then did nothing (B1).
        let mouse_item_is_dye = crate::itemdata::ITEMS
            .get(self.mouse_item.kind as usize)
            .is_some_and(|d| d.dye > 0);
        if ui::chrome::page_tab_hit(
            Vec2::new(sw, sh),
            num20 - 32.0,
            self.hud_pointer(),
            (self.mouse_item.kind, self.mouse_item.count),
            mouse_item_is_dye,
            ui::chrome::page_tab_sizes(&self.lookups),
            self.ignore_mouse_interface(),
        )
        .is_some()
        {
            return true;
        }
        // `Main.DrawPVPIcons` (`:42678-42682`, `:42724-42729`): the PVP toggle
        // and the six team cells set `mouseInterface` on hover. `pvp_hit`
        // already applies the `ShouldPVPDraw`/`hide` gates (SP has no icons).
        if ui::chrome::pvp_hit(
            Vec2::new(sw, sh),
            self.equip_page,
            self.main_m_h(),
            &self.pvp_icon_state(),
            self.hud_pointer(),
            ui::chrome::pvp_team_cell(&self.lookups),
        )
        .is_some()
        {
            return true;
        }
        // `Main.InReforgeMenu`'s input slot (`:42767-42771`) and the reforge
        // button (`:42735-42752`) both set `mouseInterface` on hover — but the
        // whole button block sits inside `if (reforgeItem.type > 0)`
        // (`Main.cs:42677`), so an EMPTY slot leaves the Apply button inert.
        // `Main.cs:42767` / `:42735`: both hit boxes carry
        // `&& !PlayerInput.IgnoreMouseInterface`.
        if self.in_reforge_menu
            && !self.ignoring_mouse_interface()
            && (ui::inventory::reforge_slot_hit(self.hud_pointer(), cell)
                || (self.reforge_slot.kind != 0
                    && ui::inventory::reforge_button_hit(self.hud_pointer())))
        {
            return true;
        }
        // `NewCraftingUI.Draw` (`NewCraftingUI.cs:395-400`): the whole
        // `NewCraftingUI` state rect sets `Main.LocalPlayer.mouseInterface`
        // while the modern panel is open (`base.IsMouseHovering`).
        if self.crafting_open && self.inventory_open {
            let shift = crate::ui::crafting::journey_toggle_shift(
                self.active_player_difficulty(),
                self.talk_npc.is_some(),
            );
            let l = crate::ui::crafting::layout(
                Vec2::new(sw, sh),
                crate::ui::crafting::title_width_for(&self.lookups, self.craft_filter.as_ref()),
                shift,
            );
            if crate::ui::in_rect(self.hud_pointer(), l.state)
                // The two toggles sit ABOVE the state rect's top (y=285 vs
                // 312) and set `mouseInterface` inside their own draw
                // (`CraftingUI.cs:294`, `:345`).
                || crate::ui::crafting::grid_toggle_hit(
                    Vec2::new(sw, sh),
                    self.hud_pointer(),
                    shift,
                )
                || (!self.in_guide_craft_menu
                    && crate::ui::crafting::nearby_toggle_hit(
                        Vec2::new(sw, sh),
                        self.hud_pointer(),
                        shift,
                    ))
            {
                return true;
            }
        } else if self.closed_craft_toggles_visible()
            // The closed-state pips toggles (`Main.cs:42819-42824`) set
            // `mouseInterface` inside their own draw (`CraftingUI.cs:294`,
            // `:346`), and `Main.DrawInventory` runs them while the panel is
            // closed — the K2-8 open path. The same `:42804` gate that hides
            // the draw also disables their hit/`mouseInterface` arm.
            && (crate::ui::crafting::inventory_grid_toggle_hit_for(
                Vec2::new(sw, sh),
                self.hud_pointer(),
                self.in_guide_craft_menu,
            ) || crate::ui::crafting::inventory_nearby_toggle_hit_for(
                Vec2::new(sw, sh),
                self.hud_pointer(),
                self.in_guide_craft_menu,
            ))
        {
            return true;
        }
        let trash_shifted = ui::inventory::chest_or_shop_ui_visible(
            self.open_container(),
            self.shop_npc.is_some(),
            self.crafting_open,
        );
        if ui::inventory::trash_slot_at(&self.lookups, self.hud_pointer(), trash_shifted) {
            return true;
        }
        if let Some(bi) = crate::bank::bank_for_chest(self.open_container()) {
            let _ = bi;
            // `ChestUI.cs:81` hides the whole surface (and its clicks) while
            // `NewCraftingUI.Visible`; the port's draw gates on
            // `ChestOrShopUIVisible`, so the pointer probes must match
            // (a10-s03-1).
            if !self.crafting_open
                && (ui::inventory::bank_slot_at(&self.lookups, self.hud_pointer()).is_some()
                    || ui::inventory::bank_button_at(
                        &self.lookups,
                        self.hud_pointer(),
                        &self.chest_button_scales,
                        &self.chest_button_hovered,
                    )
                    .is_some())
            {
                return true;
            }
        }
        // `ChestUI.cs:364-367` — the whole 10×4 panel rect sets
        // `mouseInterface` (not only the cells).
        if ui::chest::panel_visible(self.open_container(), self.crafting_open) {
            let r = [73.0, 258.0, (10.0 * 56.0 * 0.755) as f32, (4.0 * 56.0 * 0.755) as f32];
            if crate::ui::in_rect(self.hud_pointer(), r) {
                return true;
            }
        }
        false
    }

    /// The `Main.DrawInventory` closed-crafting-toggle gate
    /// (`Main.cs:42800-42824`, the `else if` at `:42804`): `!InReforgeMenu &&
    /// !tileEntityAnchor.InUse && !flag9`, where `flag9` is the enabled,
    /// unblocked Journey powers menu.
    /// When false `draw_inventory_toggles` draws nothing, so the closed
    /// toggles must not hit-test, set `mouseInterface` or enter-tick either.
    pub(crate) fn closed_craft_toggles_visible(&self) -> bool {
        self.inventory_open
            && !self.in_reforge_menu
            && !self.net_te_anchors.contains_key(&(self.local_id as u8))
            && !(self.journey_available() && self.journey.enabled)
    }

    /// The coin (ctx 1) or ammo (ctx 2) cell under the cursor —
    /// `Main.DrawInventory`'s rows (`Main.cs:41752-41782`) through the shared
    /// `ui::inventory::coin_ammo_hit` geometry. Closed inventory: nothing.
    pub(crate) fn coin_ammo_at_mouse(&self) -> Option<(i32, usize)> {
        coin_ammo_at_mouse_fields(
            self.hud_pointer(),
            self.inventory_open,
            self.bestiary_open,
            self.lookups.ui_back.map_or(52.0, |b| b.width as f32),
        )
    }

    /// The [`chest::Source`] under the cursor for the shift-transfer arms: the
    /// coin/ammo rows resolve through their own cells, everything else through
    /// the grid. `None` when the pointer is over neither.
    fn chest_transfer_source(&self) -> Option<chest::Source> {
        // `GetAlternateClickAction`'s head guard (`ItemSlot.cs:604-607`): air or
        // a favorited slot answers null for every context. Contexts 1/2 are in
        // `canFavoriteAt` (`ItemSlot.cs:359-360`), so the rows carry favorites
        // keyed by `row_favorite_index(context, k)`. `try_placing_from` refuses
        // an empty source.
        if let Some((ctx, k)) = self.coin_ammo_at_mouse() {
            // `:604-607`: a favorited slot answers null in every context, so a
            // favorited coin/ammo cell never lights the transfer cursor.
            if self.is_favorite(row_favorite_index(ctx, k)) {
                return None;
            }
            return Some(if ctx == 1 {
                chest::Source::Coin(k)
            } else {
                chest::Source::Ammo(k)
            });
        }
        let slot = self.slot_at_mouse()?;
        if self.is_favorite(slot) {
            return None;
        }
        Some(chest::Source::Inv(slot))
    }

    /// One coin/ammo cell's press — `ItemSlot.Handle` over the ctx-1/ctx-2
    /// cells: left runs the shared action-0 move behind
    /// `PickItemMovementAction`'s gate, right the `:1700-1772` split, Alt the
    /// favorite toggle on the row's own key (`row_favorite_index`).
    fn coin_ammo_click(&mut self, context: i32, k: usize, left: bool) {
        if k >= crate::inv::COINS {
            return;
        }
        // `ItemSlot.LeftClick`/`RightClick` head (`ItemSlot.cs:888-891`,
        // `:1616-1619`): pending inventory actions refuse the slot click.
        if local_player_has_pending_inventory_actions(self) {
            return;
        }
        // `OverrideLeftClick`'s cursor-2 arm (`ItemSlot.cs:737-743`): the
        // chat share eats the press before the favorite/movement arms.
        if left && self.cursor_override == CURSOR_CHAT {
            let item = if context == 1 {
                self.equip.coins[k].clone()
            } else {
                self.equip.ammo[k].clone()
            };
            self.share_item_to_chat(&item);
            return;
        }
        // `OverrideLeftClick`'s cursor-3 arm (`ItemSlot.cs:745-755`): the
        // favorite toggle eats the press before the movement arms.
        if left && self.cursor_override == CURSOR_FAVORITE {
            let idx = row_favorite_index(context, k);
            if self.toggle_favorite(idx) != 0 {
                self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
            }
            return;
        }
        // `OverrideLeftClick`'s cursor-6/10 arms (`ItemSlot.cs:731-748` /
        // `:823-841`) over a ctx-1/ctx-2 cell: the Shift quick-trash / sell.
        // The rows live outside the grid's `slot_at_mouse` probe, so without
        // this arm the shift-click fell through to the plain stack move.
        if left && (self.cursor_override == CURSOR_TRASH || self.cursor_override == CURSOR_SELL) {
            let target = if context == 1 {
                self.equip.coins[k]
            } else {
                self.equip.ammo[k]
            };
            if target.count > 0 {
                if self.cursor_override == CURSOR_TRASH {
                    // `ItemSlot.cs:731-748`: the Journey research pre-step
                    // (`:733-737`: the clone only-finishes attempt then the
                    // old trash stack, non-short-circuit `|`) runs before the
                    // stack replaces the trash contents (`:739`), the cell
                    // turns to air (`:741`), then
                    // `CoinSlot.ForceSlotState(slot, context, inv[slot])`
                    // (`:746`) resets the cell's coin-slot rank to air
                    // before the arm returns (`:747`); either research success
                    // suppresses the `TrashItem` cue. The vanilla index is
                    // `row_favorite_index` (`coin_slot_index`/`ammo_slot_index`).
                    let researched = self.cursor_trash_research(target);
                    self.equip.trash = target;
                    if context == 1 {
                        self.equip.coins[k] = EMPTY_SLOT;
                    } else {
                        self.equip.ammo[k] = EMPTY_SLOT;
                    }
                    self.coin_slot.force_slot_state(
                        row_favorite_index(context, k) as i32,
                        context,
                        0,
                        0,
                    );
                    if !researched {
                        if let Some(idx) = crate::soundid::SOUND_STYLES
                            .iter()
                            .position(|s| s.name == "TrashItem")
                        {
                            self.audio.play_use_sound(
                                idx as u16,
                                -1.0,
                                -1.0,
                                0.0,
                                self.rngs.global(),
                            );
                        }
                    }
                    self.audio
                        .play_grab_sound(-1.0, -1.0, self.rngs.global());
                } else if !is_coin_kind(target.kind) {
                    // `GetSellOrTrash` (`:186-197`): the coin kinds answer
                    // null; everything else sells into the open shop.
                    // The giveaway branch tests the INSTANCE value
                    // (`ItemSlot.cs:833`/`:1204`), i.e. the same prefix-scaled
                    // figure `sell_item` prices.
                    let value = crate::prefix::prefixed_stats(target.kind, target.prefix)
                        .map(|s| s.value)
                        .unwrap_or(crate::itemdata::ITEMS[target.kind as usize].value);
                    let paid = self.sell_item(&target);
                    if paid > 0 || value == 0 {
                        crate::shop::add_item_to_shop(
                            &mut self.shop_stock,
                            &mut self.shop_sellback,
                            &target,
                        );
                        if context == 1 {
                            self.equip.coins[k] = EMPTY_SLOT;
                        } else {
                            self.equip.ammo[k] = EMPTY_SLOT;
                        }
                        if paid > 0 {
                            self.audio.play_single_voice("Coins", -1.0, -1.0);
                        } else {
                            self.audio
                                .play_grab_sound(-1.0, -1.0, self.rngs.global());
                        }
                    }
                }
            }
            return;
        }
        // `LeftClick`'s busy gate (`ItemSlot.cs:894-898`): a running item
        // animation / use cooldown refuses the cell (the grid and equip arms
        // already apply it); `RightClick` refuses on `itemAnimation > 0`
        // (`:1622-1625`).
        if (left && (self.swing > 0.0 || self.item_time > 0.0))
            || (!left && self.swing > 0.0)
        {
            return;
        }
        let mut held = self.mouse_item;
        let mut target = if context == 1 {
            self.equip.coins[k]
        } else {
            self.equip.ammo[k]
        };
        // The `:1707` pickup gate: an air cursor, or the same kind/prefix with
        // cursor room.
        let can_take = held.count == 0
            || (crate::bank::can_stack(&held, &target)
                && held.count < registry::max_stack(target.kind));
        let vs = if context == 1 {
            crate::inv::coin_slot_index(k)
        } else {
            crate::inv::ammo_slot_index(k)
        } as i32;
        if left {
            // `PickItemMovementAction`: a refused move never runs, and the
            // held stack stays on the cursor (the C# `result == -1` falls to
            // the sound-only tail, `:1004-1011`).
            if !context_accepts(context, held.kind) {
                return;
            }
            let slot_fav = self.is_favorite(vs as usize);
            let cursor_fav = self.mouse_favorited;
            let (moved, slot_fav, cursor_fav) = left_click_movement_fav(
                &mut held,
                &mut target,
                cursor_fav,
                slot_fav,
                true, // `retainFavoriteOnMoveAt[1]/[2]` (`ItemSlot.cs:363-364`)
            );
            if moved {
                // W4-d79 — case-7 Grab: one `Next(-10, 11) * 0.01` pitch draw
                // (`LegacySoundPlayer.cs:725`) + the single-voice Stop/re-create
                // (`:718-722`), on the bare stream (the click handler runs
                // outside every SwapRandom block, `ItemSlot.cs:1010`).
                self.audio
                    .play_grab_sound(-1.0, -1.0, self.rngs.global());
            }
            set_favorite_slot(&mut self.favorite_slots, vs as usize, slot_fav);
            self.mouse_favorited = cursor_fav;
            self.mouse_item = held;
        } else if can_take {
            // `RightClick`'s pickup block (`ItemSlot.cs:1678-1691`): the paced
            // one-per-transfer `PickupItemIntoMouse` split (held-repeat
            // included). `right_click_split` itself returns on `Main.stackSplit
            // > 1 || inv[slot].IsAir` (`:1678-1681`) — there is NO place-one /
            // merge-one branch (the old right-edge carry was an invention,
            // research/20 §5) — and fires `CoinSlot.ForceSlotState` only per
            // performed pickup (`:1725`), never on a refused click.
            target = self.right_click_split(target, context, vs);
        }
        if context == 1 {
            self.equip.coins[k] = target;
        } else {
            self.equip.ammo[k] = target;
        }
        if left {
            // `CoinSlot.ForceSlotState(slot, context, inv[slot])` — the
            // `LeftClick` case-0 tail (`ItemSlot.cs:988`, S1-H-9); the row's
            // vanilla index rides `coin_slot_index`/`ammo_slot_index`. The
            // right-click path reaches ForceSlotState only inside
            // `PickupItemIntoMouse` (`:1725`), which `right_click_split` ran.
            self.coin_slot
                .force_slot_state(vs, context, target.kind, target.count);
        }
    }

    /// The equipment cell `(context, index)`'s item, through the split arrays
    /// (`App::equip`): armour 8/10 and vanity 9/11 both live in
    /// `Player.armor`, 12 in `Player.dye`, 16-20 in `miscEquips`, 33 in
    /// `miscDyes` (`ItemSlot.cs:42-110`'s context ids).
    fn equip_cell(&self, context: i32, idx: usize) -> ItemSlot {
        if let Some(m) = misc_index(context) {
            return self.equip.misc_equips[m];
        }
        match context {
            8 | 9 | 10 | 11 => self.equip.armor.get(idx).copied().unwrap_or(EMPTY_SLOT),
            12 => self.equip.dye.get(idx).copied().unwrap_or(EMPTY_SLOT),
            33 => self.equip.misc_dyes.get(idx).copied().unwrap_or(EMPTY_SLOT),
            _ => EMPTY_SLOT,
        }
    }

    fn set_equip_cell(&mut self, context: i32, idx: usize, v: ItemSlot) {
        if let Some(m) = misc_index(context) {
            self.equip.misc_equips[m] = v;
            return;
        }
        match context {
            8 | 9 | 10 | 11 => {
                if let Some(c) = self.equip.armor.get_mut(idx) {
                    *c = v;
                }
            }
            12 => {
                if let Some(c) = self.equip.dye.get_mut(idx) {
                    *c = v;
                }
            }
            33 => {
                if let Some(c) = self.equip.misc_dyes.get_mut(idx) {
                    *c = v;
                }
            }
            _ => {}
        }
    }

    /// One equipment cell's press — `ItemSlot.Handle` over the armour, vanity,
    /// dye and misc rows (`Main.cs:41288,41450,41491,41519`): left runs
    /// `PickItemMovementAction`'s action 1 (equip) / 2 (dye) body, right the
    /// `RightClick` ladder's vanity swap (`:1678-1684`) or the shared paced
    /// pickup split.
    fn equip_slot_click(&mut self, context: i32, idx: usize, left: bool, right_edge: bool) {
        // `ItemSlot.LeftClick`/`RightClick` head (`ItemSlot.cs:888-891`,
        // `:1616-1619`): pending inventory actions refuse the slot click.
        if local_player_has_pending_inventory_actions(self) {
            return;
        }
        // `OverrideLeftClick`'s cursor-2 arm (`ItemSlot.cs:737-743`) — the
        // chat share — consumes the press before the loadout-share arm.
        if left && self.cursor_override == CURSOR_CHAT {
            let item = self.equip_cell(context, idx).clone();
            self.share_item_to_chat(&item);
            return;
        }
        // `OverrideLeftClick`'s cursor-3 arm (`ItemSlot.cs:745-756`): the
        // equip contexts are `canLoadoutShareAt`, so Alt+click toggles the
        // loadout share (`ToggleLoadoutShare`, `ItemSlot.cs:851-861`) and consumes the
        // press before the movement arms (`LeftClick:894-898` returns on it).
        if left && self.cursor_override == CURSOR_FAVORITE {
            self.toggle_loadout_share(context, idx);
            return;
        }
        // `OverrideLeftClick`'s cursor-7 arm (`ItemSlot.cs:749-771`): the
        // worn cell quick-transfers into the backpack —
        // `inv[slot] = player.GetItem(inv[slot], QuickTransferFromSlot)` —
        // the leftover stays in the cell, and the transfer closes with sound
        // 12. `LeftClick` consults `OverrideLeftClick` before the busy gate
        // (`:923`), so the arm sits above it too. `CoinSlot.ForceSlotState`
        // (`:768`) has no equip-row state to force (the rows are the coin and
        // ammo arrays only).
        if left
            && self.cursor_override == CURSOR_UNEQUIP
            // `ItemSlot.cs:604-607`: a favorited (loadout-shared) equip item
            // never gets cursor 7 — refuse the arm defensively.
            && !(crate::ui::loadout::can_loadout_share_at(context)
                && self.equip_slot_shared(context, idx))
        {
            let mut item = self.equip_cell(context, idx);
            if item.count > 0 {
                // `Player.GetItem`'s walk over the port's split carry storage:
                // the ammo pre-pass, the grid merge and the empty-slot scans
                // (`Player.cs:39330-39394`, the non-coin arm; the void vault
                // `:39395` stays out, the recorded cursor-8 deviation).
                let favs = self.favorite_slots.clone();
                let mut fills = 0u32;
                let left_over = crate::item::deposit_pickup(
                    &mut self.inventory,
                    &mut self.equip.ammo,
                    item.kind,
                    item.prefix,
                    item.count,
                    move |i: usize| favs.contains(&i),
                    &mut |_idx, _moved, _was_empty| fills += 1,
                );
                // The per-fill `SoundEngine.PlaySound(7)` (`Player.cs:39444`).
                for _ in 0..fills {
                    self.audio.play_pickup_sound(false, self.rngs.global());
                }
                // `inv[slot] = GetItem(...)` — the unplaced remainder stays.
                item.count = left_over;
                if left_over == 0 {
                    item = EMPTY_SLOT;
                    // The emptied cell's favorited (loadout-share) bit dies
                    // with the item (`ItemSlot.cs:765` writes air).
                    self.clear_equip_share(context, idx);
                }
                self.set_equip_cell(context, idx, item);
                // `SoundEngine.PlaySound(12)` (`:797`).
                self.audio.play_menu("Menu_Tick");
            }
            return;
        }
        // `LeftClick`'s busy gate (`ItemSlot.cs:894-898`): while an item
        // animation or the use cooldown runs, the press does nothing (the
        // `OverrideLeftClick` half rides the cursor-override arms above).
        // `App::swing` is `player.itemAnimation > 0`, `App::item_time` the
        // `player.itemTime` countdown (S1-P-i48).
        if left && (self.swing > 0.0 || self.item_time > 0.0) {
            return;
        }
        let mut held = self.mouse_item;
        let mut target = self.equip_cell(context, idx);
        let mut equipped = false;
        if left {
            // `:927` — the action table; `:928-931` refuses everything but
            // action 3 off a press edge. The ctx 8-11 gate reads the live
            // player + armour set (`CanEquipInArmorSlot`, S1-P-i48).
            let equip_ctx = self
                .player
                .as_ref()
                .map(|p| (p, &self.equip.armor));
            // `favorited`: the port's `ItemSlot` carries no `Item.favorited`
            // bit (the favorites live positionally in `App.favorite_slots`), so
            // the ctx 4/32 blocked-transfer gate reads false; the open
            // container rides `equip_ctx`'s `Player.chest`.
            match pick_item_movement_action(context, &held, idx, &target, equip_ctx, false) {
                1 => {
                    if equip_left_click(&mut held, &mut target) {
                        // `MouseItemSwap` on the equip contexts clears the
                        // slot's favorited/share flag (`ItemSlot.cs:1230-1242`;
                        // equip contexts are not in `retainFavoriteOnMoveAt`).
                        self.clear_equip_share(context, idx);
                        self.mouse_favorited = false;
                        // W4-d79 — case-7 Grab pitch + pool, bare stream
                        // (`ItemSlot.cs:1023,1057,1075,1083`).
                        self.audio
                            .play_grab_sound(-1.0, -1.0, self.rngs.global());
                        equipped = true;
                    }
                }
                2 => {
                    let held_dye = registry::get(held.kind).is_some_and(|d| d.dye > 0);
                    if dye_left_click(&mut held, &mut target, held_dye) {
                        // Same `MouseItemSwap` share clear as action 1
                        // (`ItemSlot.cs:1125/1161/1179/1186`).
                        self.clear_equip_share(context, idx);
                        self.mouse_favorited = false;
                        // W4-d79 — case-7 Grab pitch + pool, bare stream
                        // (`ItemSlot.cs:1125,1161,1179,1186`).
                        self.audio
                            .play_grab_sound(-1.0, -1.0, self.rngs.global());
                        equipped = true;
                    }
                }
                _ => {}
            }
            self.mouse_item = held;
        } else {
            // `RightClick`'s busy gate (`ItemSlot.cs:1622-1625`):
            // `player.itemAnimation > 0` returns before every arm.
            if self.swing > 0.0 {
                return;
            }
            // `RightClick` (`:1654-1698`): the swap arms need an air cursor or
            // one that cannot stack with the cell.
            let can_stack = crate::bank::can_stack(&held, &target);
            if held.count == 0 || !can_stack {
                // `:1646-1653` — the `HasItemSwap` variant cycle
                // (`ItemID.cs:1385`), on the press edge, for a single item in
                // a `canItemSwapAt` context (0/3/4/32/8/10, `:451-456`).
                // S1-P-i48: the equipment contexts 8/10 join the grid's arm.
                if matches!(context, 8 | 10)
                    && target.count == 1
                    && crate::sortdata::HAS_ITEM_SWAP.get(target.kind)
                {
                    if right_edge {
                        self.try_item_swap_click(context, idx);
                    }
                    return;
                }
                if context == 9 || context == 11 {
                    // `:1678-1684` — `SwapVanityEquip(inv, context, slot,
                    // player)` against the real counterpart `slot - 10`.
                    if right_edge {
                        self.vanity_swap(idx, context);
                    }
                    return;
                }
                // The C#'s `:1667-1675` `SwapEquip` arm covers contexts
                // 0/3/4/32 ONLY — an equip cell (8/10/12/16-20/33) right-
                // clicks straight into the pickup block below (unequip is
                // the SHIFT arm, `GetAlternateClickAction` `:700-715`, and
                // its cursor-7 click arm above).
            }
            // `:1700-1713` — the paced one-per-transfer split.
            let can_take = held.count == 0
                || (can_stack && held.count < registry::max_stack(target.kind));
            if can_take {
                let before_count = target.count;
                target = self.right_click_split(target, context, idx as i32);
                // `PickupItemIntoMouse` (`:1721-1724`): an emptied slot is
                // `new Item()` — its favorited (loadout-share) flag clears.
                if before_count > 0 && target.count == 0 {
                    self.clear_equip_share(context, idx);
                }
            }
            // Otherwise `RightClick` returns on `Main.stackSplit > 1 ||
            // inv[slot].IsAir` (`ItemSlot.cs:1678-1680`) — there is NO
            // "place one onto an empty cell" arm (the pre-fix port carry was
            // an invention; research/20 §5).
        }
        self.set_equip_cell(context, idx, target);
        // `ItemSlot.cs:991-1218`'s `LeftClick` calls
        // `AchievementsHelper.HandleOnEquip(player, inv[slot], context)` ONLY
        // inside the action-1/action-2 success branches, when the cell is
        // non-empty afterwards (`:1003-1011`, `:1064-1074`, `:1105-1115`,
        // `:1167-1177`). `RightClick`'s pickup (`:1678-1691`) never fires it,
        // and a refused left action (`result == -1`) or a take-out (cell left
        // empty) has nothing to report. Contexts 25/27 (the loadout rows) have
        // no port system.
        if equipped
            && target.count > 0
            && matches!(context, 8 | 9 | 10 | 11 | 12 | 16 | 17 | 33)
        {
            crate::app::achievement_hooks::handle_on_equip(self, target, context);
        }
    }

    /// `ItemSlot.TryItemSwap` + `AfterItemSwap` (`ItemSlot.cs:1901-2009`)
    /// applied to an equipment cell (S1-P-i48): the variant cycle, the
    /// 22/7 cue split, `Main.stackSplit = 30` and the consumed press edge
    /// (`Main.mouseRightRelease = false`).
    fn try_item_swap_click(&mut self, context: i32, idx: usize) {
        let mut item = self.equip_cell(context, idx);
        let Some(new_kind) = crate::app::equip_swap::try_item_swap(&mut item) else {
            return;
        };
        self.set_equip_cell(context, idx, item);
        // `:1999-2006` — the fifteen kinds play 22 (Unlock), the rest 7.
        // W4-d79 — case 22 is the draw-free single-voice pool, case 7 Grab
        // one `Next(-10, 11) * 0.01` pitch + pool; both unpositioned, on the
        // bare stream (the click handler runs outside every SwapRandom block).
        match crate::app::equip_swap::after_item_swap_cue(new_kind) {
            "Unlock" => {
                self.audio.play_single_voice("Unlock", -1.0, -1.0);
            }
            _ => {
                self.audio
                    .play_grab_sound(-1.0, -1.0, self.rngs.global());
            }
        }
        self.stack_split = 30; // `:2007`
        self.ui_right_press = false; // `:2008`
    }

    /// Clear one equipment cell's loadout-share bit — the C#
    /// `MouseItemSwap`'s `slot.favorited = false` on the equip contexts
    /// (`ItemSlot.cs:1230-1234`: equip contexts 8-12 are not in
    /// `retainFavoriteOnMoveAt`), mapped onto the port's per-slot share word
    /// (`App::equip_share_flags`, `app/mod.rs:447`).
    fn clear_equip_share(&mut self, context: i32, idx: usize) {
        if !crate::ui::loadout::can_loadout_share_at(context) {
            return;
        }
        let is_dye = context == 12;
        let cap = if is_dye { crate::inv::DYE } else { crate::inv::ARMOR };
        if idx < cap {
            let bit = if is_dye {
                crate::inv::ARMOR + idx
            } else {
                idx
            };
            self.equip_share_flags &= !(1u32 << bit);
        }
    }

    /// `ItemSlot.SwapEquip` (`ItemSlot.cs:3283-3363`) applied to a container
    /// cell: the item is reassigned to its equipment slot and the destination's
    /// previous content lands back in `slot`. The favourites clear on both
    /// sides (`SwapClearFavorite`, `:349/:3635`; `EquipSwap`'s `:3644`), which
    /// for the port means dropping the grid cell's positional favourite — the
    /// equipment arrays are outside the favourite key space.
    fn swap_equip_click(&mut self, ctx0_index: Option<usize>, item: &mut ItemSlot) -> bool {
        if item.count == 0 {
            return false; // `:3286-3289`
        }
        use crate::app::equip_swap::{SwapTarget, swap_equip_target};
        // The unlock gates read the live player (S1-P-i48); no player means
        // no equipment state to swap into.
        let Some(p) = self.player.as_ref() else {
            return false;
        };
        let Some(target) = swap_equip_target(
            item,
            &self.equip.armor,
            &self.equip.dye,
            &mut self.dye_swap_counter,
            p,
        ) else {
            return false;
        };
        match target {
            SwapTarget::Armor(slot) => {
                std::mem::swap(item, &mut self.equip.armor[slot]);
                // `SwapClearFavorite` (`:3660`) clears the worn item's
                // favorited — the slot's share bit dies with the swap.
                self.equip_share_flags &= !(1u32 << slot);
            }
            SwapTarget::Dye(slot) => {
                std::mem::swap(item, &mut self.equip.dye[slot]);
                // `SwapClearFavorite` (`:3587`).
                self.equip_share_flags &= !(1u32 << (crate::inv::ARMOR + slot));
            }
            SwapTarget::Misc(slot) => {
                // `EquipSwap` (`:3640-3650`): the source's favourite clears.
                std::mem::swap(item, &mut self.equip.misc_equips[slot]);
            }
        }
        // W4-c36 — `SwapEquip`'s achievement tails (`ItemSlot.cs:3297/:3307/
        // :3317/:3355`): the dye swap fires ctx 12, the grapple ctx 16, the
        // mount ctx 17, the armour swap the vanity/accessory-derived context.
        // The minecart/light-pet/vanity-pet arms carry NO hook (`:3321-3347`).
        match target {
            SwapTarget::Dye(slot) => {
                let after = self.equip.dye[slot];
                crate::app::achievement_hooks::handle_on_equip(self, after, 12);
            }
            SwapTarget::Misc(4) => {
                let after = self.equip.misc_equips[4];
                crate::app::achievement_hooks::handle_on_equip(self, after, 16);
            }
            SwapTarget::Misc(3) => {
                let after = self.equip.misc_equips[3];
                crate::app::achievement_hooks::handle_on_equip(self, after, 17);
            }
            SwapTarget::Armor(slot) => {
                // `:3350`: `num = accessory ? (vanity ? 11 : 10) : (vanity ? 9 : 8)`.
                let after = self.equip.armor[slot];
                let d = registry::get(after.kind);
                let (accessory, vanity) =
                    d.map_or((false, false), |d| (d.accessory, d.vanity));
                let ctx = if accessory {
                    if vanity { 11 } else { 10 }
                } else if vanity {
                    9
                } else {
                    8
                };
                crate::app::achievement_hooks::handle_on_equip(self, after, ctx);
            }
            SwapTarget::Misc(_) => {}
        }
        if let Some(idx) = ctx0_index {
            self.favorite_slots.retain(|&f| f != idx);
        }
        // `Main.EquipPageSelected = 0/2` (`:3296,3306,3316,3326,3336,3344,3354`):
        // jump to the page the item just landed on.
        self.equip_page_selected = match target {
            SwapTarget::Misc(_) => crate::ui::inventory::EQUIP_PAGE_MISC,
            _ => 0,
        };
        // W4-d79 — case-7 Grab pitch + pool on the bare stream
        // (`SoundEngine.PlaySound(7)` on every swap arm, `ItemSlot.cs`).
        self.audio
            .play_grab_sound(-1.0, -1.0, self.rngs.global());
        true
    }

    /// `ItemSlot.SwapVanityEquip` (`ItemSlot.cs:1867-1899`): swap the vanity
    /// row `slot` with the real row `slot - 10`, both favourites cleared
    /// (`SwapClearFavorite`, `:1878`). `Main.npcShop > 0` stands down (`:1869`).
    fn vanity_swap(&mut self, slot: usize, context: i32) {
        if self.shop_npc.is_some() {
            return; // `:1869-1872`
        }
        let Some(real) = slot.checked_sub(10) else {
            return;
        };
        let (a, b) = (self.equip.armor[slot], self.equip.armor[real]);
        if !crate::app::equip_swap::vanity_swap_allowed(&a, &b, context, slot, &self.equip.armor)
        {
            return; // `:1874-1877`
        }
        self.equip.armor.swap(slot, real);
        // `SwapClearFavorite(ref inv[slot], ref inv[slot - 10])` (`:1856`):
        // both swapped cells lose their favorited/share flag.
        if slot < crate::inv::ARMOR && real < crate::inv::ARMOR {
            self.equip_share_flags &= !((1u32 << slot) | (1u32 << real));
        }
        // `:1879` — `SoundEngine.PlaySound(7)`: the ONE Grab, played below as
        // the case-7 pitch draw + single-voice pool (B7 — the old plain
        // `play("Grab")` duplicated the cue and skipped the pitch draw).
        // `:1880-1897` (W4-c36): the vanity cell's NEW content (post-swap)
        // fires `HandleOnEquip(player, inv[slot], context)` when non-empty.
        let after = self.equip.armor[slot];
        if after.count > 0 {
            crate::app::achievement_hooks::handle_on_equip(self, after, context);
        }
        // W4-d79 — case-7 Grab pitch + pool, bare stream (`ItemSlot.cs:1879`).
        self.audio
            .play_grab_sound(-1.0, -1.0, self.rngs.global());
    }

    /// `MinimapFrameManager.DrawTo`'s draw gate (`Main.cs:55546`, and the
    /// `!mapReady` return at `Main.cs:55283`): the frame — and with it
    /// `MinimapFrame.Update` — exists only while `mapEnabled &&
    /// !mapFullscreen && mapStyle == 1`, plus the port's screenshot `no_hud`
    /// knob that hides the draw too.
    fn minimap_frame_live(&self) -> bool {
        self.settings.map_enabled
            && !crate::env::no_hud()
            && self.map.as_ref().is_some_and(|m| !m.open && m.map_ready)
            && self.map_style == 1
    }

    /// `MinimapFrameManager.DrawTo` -> `MinimapFrame.Update`
    /// (`MinimapFrameManager.cs:45`, `MinimapFrame.cs:138-177`): the hover +
    /// held-click handling of the three zoom buttons, run every frame while the
    /// minimap HUD is live (the same gate as the draw branch). Clicks repeat
    /// every frame while the button is held (`:169-171`); `apply` mutates the
    /// minimap scale (`:107-136`). The resulting hover also feeds the
    /// `draw_foreground` highlight (the source's `IsHighlighted`, `:163`) and
    /// the mine/place suppression (`:164`'s `mouseInterface`).
    ///
    /// `MinimapFrame.cs:165-175` plays `SoundEngine.PlaySound(12)` on hover
    /// changes and click releases; the port's `Menu_Tick` cue (audio id 12) is
    /// loaded, so both edges play it here. K10-21.
    pub(crate) fn handle_minimap_clicks(&mut self) {
        // The buttons exist only while the frame draws (`Main.cs:55546`'s
        // `DrawTo` gate).
        if !self.minimap_frame_live() {
            // `MinimapFrame.Update` is not called while the frame is hidden, so
            // the C# keeps the last `IsHighlighted` flags; the enter-cue
            // comparison survives in `minimap_button_flag`. The live
            // `minimap_hover` suppression must NOT outlive the live frame:
            // three world-input consumers read `minimap_hover.is_some()`
            // (`world_sim/editing.rs:2811` / `:2889`,
            // `world_sim/projectiles.rs:310`), and the C# only sets
            // `mouseInterface` from a running `Update` (`MinimapFrame.cs:164`).
            self.minimap_hover = None;
            return;
        }
        // `MinimapFrame.Update` (`MinimapFrame.cs:154-161`): every update
        // clears the highlight flags first (`:154-156`), then returns when
        // `PlayerInput.IgnoreMouseInterface` or `Main.LocalPlayer.controlTorch`
        // is up — before the `buttonUnderMouse.IsHighlighted`/`mouseInterface`
        // writes (`:163-164`), the hover and click cues (`:165-175`) and
        // `Click()` (`:171`). `minimap_hover` is the port's `mouseInterface`
        // suppression, `minimap_button_flag` the cleared `IsHighlighted` latch.
        let ignore_mouse_interface = (self.swing > 0.0
            || self.reuse_delay > 0.0
            || self.pending_item_reuse
            || self.player.as_ref().is_some_and(|p| p.channel))
            && !self.game_paused; // `PlayerInput.cs:406-413`
        if ignore_mouse_interface
            || self.player.as_ref().is_some_and(|p| p.control_torch)
        {
            self.minimap_hover = None;
            self.minimap_button_flag = None;
            return;
        }
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        // `Main.MapScale` (`Main.cs:67297`, clamp `:4494`) — the same value the
        // draw branch reads (`app/frame.rs`): the panel is laid out in the scaled
        // batch's transform space (`Main.cs:55309-55329`), so the pointer is
        // divided by it here exactly as `Main.cs:55512-55513` does
        // (`mouseX = (int)(mouseX * num16)`, `num16 = 1 / MapScale`).
        let map_scale = self.settings.map_scale;
        // The frame position from the same formula as the draw branch
        // (`Main.cs:55546`'s `DrawTo` position + `_frameOffset`).
        let pos = ui::minimap::draw_to_position(ui::minimap::minimap_origin_raw(screen, map_scale));
        let s = ui::minimap::style_index(&self.settings.minimap_frame);
        let frame_pos = ui::minimap::frame_position(pos, &ui::minimap::FRAME_STYLES[s]);
        let sizes = ui::minimap::button_sizes(&self.lookups, s);
        // `Main.mouseLeft` is the held state (`MinimapFrame.cs:169`).
        let prev_hover = self.minimap_button_flag;
        // `Main.cs:56815-56816` / `57028-57029`: `num16 = 1f / mapScale`,
        // `mouseX = (int)((float)mouseX * num16)` — the scaled pointer is
        // truncated to int before `MinimapFrame`'s strict-< hit test.
        let inv = 1.0 / map_scale;
        let mp = self.hud_pointer() * inv;
        let minimap_mouse = Vec2::new((mp.x as i32) as f32, (mp.y as i32) as f32);
        let action = ui::minimap::update(
            minimap_mouse,
            frame_pos,
            &ui::minimap::FRAME_STYLES[s],
            sizes,
            self.mine_down,
        );
        // `buttonUnderMouse.IsHighlighted = true` (`:163`); a click implies it.
        self.minimap_hover = match action {
            ui::minimap::MinimapAction::None => None,
            ui::minimap::MinimapAction::Hover(b) | ui::minimap::MinimapAction::Click(b) => Some(b),
        };
        // `:154-163` — the per-frame `IsHighlighted` write; it is the latch the
        // NEXT `Update` compares (`:142-156`), and it survives the not-live
        // frames (the draw loop simply does not call `Update`).
        self.minimap_button_flag = self.minimap_hover;
        // `MinimapFrame.cs:165-175`: `SoundEngine.PlaySound(12)` when the
        // hovered button changes onto one, and again on the click edge
        // (`Main.mouseLeftRelease`, the fresh-press latch).
        // K10-21.
        if self.minimap_hover.is_some() && self.minimap_hover != prev_hover {
            self.audio.play_menu("Menu_Tick");
        }
        // The click sound rides the press edge (`Main.mouseLeftRelease` is the
        // fresh-press latch; `self.ui_left_press` is its port) — the zoom
        // action still repeats while held, but the cue fires once.
        if matches!(action, ui::minimap::MinimapAction::Click(_)) && self.ui_left_press {
            self.audio.play_menu("Menu_Tick");
        }
        // `buttonUnderMouse.Click()` -> the zoom handlers (`:171`, `:107-136`);
        // `apply` is a no-op unless the action is a click.
        if let Some(m) = self.map.as_mut() {
            ui::minimap::apply(action, &mut m.minimap_scale);
        }
    }

    /// `Main.DrawMap`'s fullscreen ping (`Main.cs:55486-55495`): a second
    /// press within 0.5 s and 2 px of the previous one pins the tile under the
    /// pointer, converted back through the map's scale/offset
    /// (`Main.cs:55491`: `(MouseScreen - (num - 10*num5, num2 - 10*num5)) / num5`).
    ///
    /// The port's fullscreen branch is the `map.open` draw
    /// (`app/frame.rs`), so this runs only while it is up; the press edge is
    /// the frame's `ui_left_press`.
    pub(crate) fn handle_fullmap_ping(&mut self) {
        if !self.ui_left_press || self.menu.is_some() || self.front.is_some() {
            return;
        }
        let Some((map_pos, map_scale)) = self.map.as_ref().and_then(|m| {
            m.open.then(|| (m.pos, m.scale))
        }) else {
            return;
        };
        if !self.settings.map_enabled {
            return;
        }
        // `(Main.screenPosition + screenWidth/2)/16` is the map origin's tile
        // (`Main.cs:55420-55428`); `num = -pos*scale + screen/2` becomes the
        // `num - 10*scale` inset the ping conversion subtracts.
        let (sw, sh) = self.screen_size();
        let screen = Vec2::new(sw, sh);
        let origin = crate::map::map_origin(map_pos, map_scale, screen);
        let now = self.anim_time as f64;
        let dx = self.mouse_pos.x - self.last_ping_pos.x;
        let dy = self.mouse_pos.y - self.last_ping_pos.y;
        if now - self.last_ping_time < 0.5 && (dx * dx + dy * dy) < 4.0 {
            // `Main.cs:55491`: `(MouseScreen - (num - 10*num5, num2 - 10*num5))
            // / num5` — the inset is `10*scale`, so dividing the
            // un-inset `mouse - origin` recovers `tile + 10`. `PingMapLayer`
            // then draws with `MapOverlayDrawContext.Draw` = `p*scale +
            // (num - 10*scale)` (`MapOverlayDrawContext.cs:45`), i.e.
            // `(p - 10)*scale + origin`; storing the raw tile would render
            // and transmit 10 tiles up/left (L5-1).
            let tile = [
                (self.mouse_pos.x - origin[0]) / map_scale + 10.0,
                (self.mouse_pos.y - origin[1]) / map_scale + 10.0,
            ];
            if let Some(m) = self.map.as_mut() {
                m.trigger_ping(tile);
            }
        }
        self.last_ping_time = now;
        self.last_ping_pos = self.mouse_pos;
    }

    /// The fullscreen pylon marker hover at the press point, without the draw
    /// pass (`TeleportPylonsMapLayer`'s `DrawClamped` hover over the scanned
    /// network at the map's fullscreen offset/scale — `map_layers::
    /// fullscreen_pylon_click_at`). `DrawMap` runs `MapIcons.Draw` before the
    /// close button (`Main.cs:57528` < `57556`), so the update-pass close
    /// handler probes this first.
    fn fullscreen_pylon_hit(&self) -> Option<crate::map_layers::PylonClick> {
        let map = self.map.as_ref()?;
        if !map.open || !self.settings.map_enabled {
            return None;
        }
        let (sw, sh) = self.screen_size();
        let screen = Vec2::new(sw, sh);
        let pylons = tr_core::pylons::scan_pylons(&self.world);
        // `MapIcons.Draw`'s offset — the same pair `WorldMap::draw_full`
        // returns: `map_origin` minus the 10*scale frame inset.
        let origin = crate::map::map_origin(map.pos, map.scale, screen);
        let offset = [origin[0] - 10.0 * map.scale, origin[1] - 10.0 * map.scale];
        let team_based_spawns = self
            .world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS);
        crate::map_layers::fullscreen_pylon_click_at(
            &self.lookups,
            &self.world,
            map,
            &pylons,
            screen,
            self.mouse_pos,
            offset,
            map.scale,
            self.settings.applied_ui_scale(screen.x, screen.y),
            team_based_spawns,
        )
    }

    /// `Main.DrawMap`'s fullscreen close button (`Main.cs:56024-56033`): the
    /// block runs after `PlayerInput.SetZoom_UI()` (`:56013`) under
    /// `Main.UIScaleMatrix`, so the 32x30 box at `(10, screenHeight - 40
    /// [- 15 if showFrameRate])` and the pointer are LOGICAL (`physical /
    /// Main.UIScale`). K10-6r / K10-28. `player.mouseInterface = true` has no
    /// extra effect in the port (the open map already suppresses world use);
    /// a press plays `SoundEngine.PlaySound(10)` and closes the map.
    pub(crate) fn handle_fullmap_close(&mut self) {
        if !self.ui_left_press || self.menu.is_some() || self.front.is_some() {
            return;
        }
        if !self.settings.map_enabled
            || !self.map.as_ref().is_some_and(|m| m.open)
        {
            return;
        }
        // `Main.cs:57528` < `57556`: `MapIcons.Draw` (the pylon markers,
        // `TeleportPylonsMapLayer.cs:91-109`) runs before the close button and
        // consumes the press (`Main.mouseLeftRelease = false`), so a marker
        // under the button teleports/pans instead of closing.
        if let Some(click) = self.fullscreen_pylon_hit() {
            self.handle_pylon_map_click(click);
            return;
        }
        let (sw, sh) = self.screen_size();
        // The fullscreen map's batch is physical (ui_scale forced to 1.0), but
        // this post-map block is the UIScale one: divide both the screen and
        // the pointer by the applied scale rather than reusing `hud_screen_size`
        // (which is physical while the map is open).
        let scale = self.settings.applied_ui_scale(sw, sh).max(1e-6);
        let ui_screen = Vec2::new(sw / scale, sh / scale);
        let ui_mouse = self.mouse_pos / scale;
        let [x, y] = ui::chrome::fullmap_close_button_pos(ui_screen, self.show_frame_rate);
        // `Main.cs:56024`: inclusive on all four edges (32x30 in logical space).
        if ui::chrome::fullmap_close_hover([x, y], ui_mouse) {
            // `SoundEngine.PlaySound(10)` (`:56031`).
            self.audio.play_menu("Menu_Open");
            if let Some(m) = self.map.as_mut() {
                m.set_open(false);
            }
        }
    }

    /// The fullscreen pylon marker click (`TeleportPylonsMapLayer.cs:90-109`):
    /// an onscreen marker closes the map and runs the teleport gate ladder
    /// (`TeleportPylonsSystem.HandleTeleportRequest`, `:100-205`) + sound 11;
    /// an offscreen one pans the map to it (`Main.PanTargetMapFullscreen`).
    /// Both consume the press (`Main.mouseLeftRelease = false`, `:95`/`:103`).
    pub(crate) fn handle_pylon_map_click(&mut self, click: crate::map_layers::PylonClick) {
        use crate::map_layers::PylonClick;
        let info = match click {
            PylonClick::Teleport(i) | PylonClick::PanTo(i) => i,
        };
        // `:95`/`:103`: the click is consumed either way (`Main.mouseLeftRelease
        // = false` — clear the draw-pass snapshot too so the layer's later
        // read of the same press cannot fire twice).
        self.ui_left_press = false;
        self.map_left_press = false;
        match click {
            PylonClick::PanTo(_) => {
                // `:103-107`: pan to the offscreen pylon's tile — the union's
                // Option representation (`Some(end)` = flag armed +
                // destination, research/84 §10.3 step 2).
                if let Some(m) = self.map.as_mut() {
                    m.pan_target = Some([info.x as f32, info.y as f32]);
                }
            }
            PylonClick::Teleport(_) => {
                // `:95-100`: close the map, request the teleport, THEN sound 11
                // (`RequestTeleportation` runs before `PlaySound(11)`).
                if let Some(m) = self.map.as_mut() {
                    m.set_open(false);
                }
                self.request_pylon_teleport(info);
                self.audio.play_menu("Menu_Close"); // `SoundEngine.PlaySound(11)`
            }
        }
    }

    /// `TeleportPylonsSystem.HandleTeleportRequest` (`:100-205`) — the gate
    /// ladder over `tr_core::pylons::handle_teleport_request`, then the
    /// teleport (`Player.Teleport(newPos, 9, pylonType)` + `velocity = 0`,
    /// `:189-194`) or the refusal chat line (`:203`). The destination metrics
    /// scan is `SceneMetrics.Scan(BiomeScanCenterPositionInWorld = pylon)`
    /// (`:134-137`/`:165-168`); the port's `scan_scene_at` is that scan.
    fn request_pylon_teleport(&mut self, info: tr_core::pylons::PylonInfo) {
        let Some(player) = self.player.as_ref() else {
            return;
        };
        // `InTileEntityInteractionRange`'s reach comes from the player BODY
        // (`TileReachCheckSettings.GetTileRegion`, `TileReachCheckSettings.cs:
        // 53-62`), so the ladder gets the live rect, not the centre tile
        // (audit a20-s32-2).
        let player_rect = (player.x, player.y, player.width, player.height);
        // `IsPlayerNearAPylon` (`TeleportPylonsSystem.cs:211`) scans the
        // player's BODY rect, not the centre tile (audit a20-s32-1).
        let near = tr_core::pylons::is_player_near_a_pylon(
            &self.world,
            (player.x, player.y),
            player.width,
            player.height,
        );
        // `DoesPositionHaveEnoughNPCs`'s homes (`:221-238`): the
        // `isLikeATownNPC && !homeless` NPCs' (homeTile, Center/16) pairs.
        let homes: Vec<((i32, i32), (f32, f32))> = self
            .npcs
            .iter()
            .filter(|n| n.hp > 0 && n.kind.is_town_npc_like() && n.home.is_some())
            .map(|n| {
                let (hx, hy) = n.home.unwrap();
                let (ncx, ncy) = n.center();
                ((hx, hy), (ncx / TILE_PX, ncy / TILE_PX))
            })
            .collect();
        let pylons = tr_core::pylons::scan_pylons(&self.world);
        let raining = self.rain.is_raining();
        let sandstorm = self.sandstorm.happening;
        let dest_center = [
            info.x as f32 * TILE_PX + 8.0,
            info.y as f32 * TILE_PX + 8.0,
        ];
        let metrics = crate::world_sim::scene_scan::scan_scene_at(
            &self.world,
            dest_center,
            raining,
            sandstorm,
            false,
        );
        let outcome = tr_core::pylons::handle_teleport_request(
            &self.world,
            &pylons,
            info,
            near,
            player_rect,
            &homes,
            self.world.downed_plant_boss,
            &metrics,
            |(x, y)| {
                crate::world_sim::scene_scan::scan_scene_at(
                    &self.world,
                    [x as f32 * TILE_PX + 8.0, y as f32 * TILE_PX + 8.0],
                    raining,
                    sandstorm,
                    false,
                )
            },
        );
        use tr_core::pylons::TeleportOutcome;
        if outcome == TeleportOutcome::Teleported {
            // `:189-194`: `newPos = PositionInTiles.ToWorldCoordinates() -
            // (0, HeightOffsetBoost)` (`Player.cs:3268-3282`: mount, else
            // portable stool, else 0); `Teleport(newPos, 9, typeOfPylon)`;
            // `velocity = Vector2.Zero`.
            let boost = player.height_offset_boost();
            let new_x = info.x as f32 * TILE_PX + 8.0;
            let new_y = info.y as f32 * TILE_PX + 8.0 - boost as f32;
            if let Some(p) = self.player.as_mut() {
                // `:189-194`: `Teleport(newPos, 9, (int)info.TypeOfPylon)` —
                // the pylon type rides `extraInfo`, so `lastTeleportPylon-
                // StyleUsed` (and the style-9 effect) see it (B11).
                p.teleport_style_with_extra(
                    new_x,
                    new_y,
                    9,
                    info.pylon_type.style() as i32,
                );
                p.vx = 0.0;
                p.vy = 0.0;
            }
        } else {
            // `:203`: the refusal chat line (`ChatColors.ServerMessage`).
            let key = match outcome {
                TeleportOutcome::NotNear => {
                    "Net.CannotTeleportToPylonBecausePlayerIsNotNearAPylon"
                }
                TeleportOutcome::NotEnoughNPCs => {
                    "Net.CannotTeleportToPylonBecauseNotEnoughNPCs"
                }
                TeleportOutcome::Temple => {
                    "Net.CannotTeleportToPylonBecauseAccessingLihzahrdTempleEarly"
                }
                TeleportOutcome::Biome => {
                    "Net.CannotTeleportToPylonBecauseNotMeetingBiomeRequirements"
                }
                TeleportOutcome::NoUsablePylon(1) => {
                    "Net.CannotTeleportToPylonBecauseNotEnoughNPCsAtCurrentPylon"
                }
                TeleportOutcome::NoUsablePylon(2) => {
                    "Net.CannotTeleportToPylonBecauseNotMeetingBiomeRequirements"
                }
                TeleportOutcome::NoUsablePylon(_) => {
                    "Net.CannotTeleportToPylonBecausePlayerIsNotNearAPylon"
                }
                TeleportOutcome::Teleported => unreachable!(),
            };
            self.chat
                .new_text(crate::lang::text(key), crate::chat::COLOR_SERVER_MESSAGE);
        }
    }

    /// `TileBasedRecipeFilter.CanRemainOpen` (`NewCraftingUI.cs:110-113`):
    /// `Main.LocalPlayer.adjTile[tileType]` — an adjacent active tile whose
    /// `TileCountsAs` chain reaches the filtered tile.
    fn crafting_filter_can_remain_open(&self, tile: u16) -> bool {
        let Some(player) = self.player.as_ref() else {
            return true;
        };
        // `Player.cs:13029-13035`: the accessory loop only runs
        // `ApplyEquipFunctional` on `IsItemSlotUnlockedAndUsable` slots
        // (slot 8 needs the Demon Heart + expert, slot 9 master; c1792).
        let range_acc = (3..10).any(|i| {
            player.is_item_slot_unlocked_and_usable(i)
                && matches!(player.equipped[i], 2215 | 3061 | 5126)
        });
        let toolbox = (3..10)
            .any(|i| player.is_item_slot_unlocked_and_usable(i) && player.equipped[i] == 1923);
        let reach = craft::tile_reach(
            range_acc,
            toolbox,
            // `Main.IsJourneyMode` (`Main.cs:2833`): `Player.cs:18918` gates
            // the `FarPlacementRangePower` doubling on `GameMode == 3`.
            self.creative_powers.far_placement_range() && self.world.game_mode == 3,
            player.ate_artisan_bread,
        );
        let adj = craft::scan_adjacent(&self.world, player, reach);
        adj.tiles.iter().any(|&t| {
            let mut cur = t;
            loop {
                if cur == tile {
                    return true;
                }
                match craft::TILE_COUNTS_AS.iter().find(|(a, _)| *a == cur) {
                    Some(&(_, parent)) => cur = parent,
                    None => return false,
                }
            }
        })
    }

    /// `NewCraftingUI.OnActivate` (`:907-915`) / `OnDeactivate` (`:917-924`)
    /// reset payload, run on the SAME frame as the visibility change
    /// (`Open`/`Close` → `_ui.SetState` runs the state callbacks
    /// synchronously, `NewCraftingUI.cs:899`/`UserInterface.cs:296-303`).
    fn crafting_panel_edge_resets(&mut self, just_opened: bool, just_closed: bool) {
        if just_closed {
            self.craft_filter = None;
            // `OnDeactivate` (`:917-924`) clears `_selectedRecipeIndex`.
            self.selected_recipe = None;
            // `NewCraftingUI.OnActivate`'s `ResetRecipes` (`:911`) clears the
            // grid cache on the next open; drop it now too.
            self.craft_grid_entries.clear();
            self.craft_grid_shown.clear();
            CRAFT_RESET_PENDING.with(|c| c.set(false));
            // `OnDeactivate` (`:911-918`) stops the bar's input (`UISearchBar
            // .OnDeactivate:190-196`).
            ui::crafting::set_search_focused(false);
            // The UIState's `InputPointerCache` does not survive the
            // deactivation (`UserInterface.cs`'s per-state cache) — drop any
            // half-recorded press.
            ui::crafting::set_last_down(None);
        }
        if just_opened {
            // K7-X2: `NewCraftingUI.OnActivate` clears only ITS `_searchBar`
            // (`:901-909`); the Journey duplication bar is a separate
            // `UISearchBar` and keeps its own buffer.
            ui::crafting::clear_search();
            ui::crafting::set_search_focused(false);
            self.craft_filters = Default::default();
            CRAFT_RESET_PENDING.with(|c| c.set(false));
            ui::crafting::reset_hover_latches();
            ui::crafting::set_last_down(None);
        }
    }

    /// `ItemSlot.Handle` (context 0) subset: left click takes, places or swaps a whole
    /// stack, right click takes half or places one; on the closed hotbar a left click
    /// selects the slot like the original.
    /// `NewCraftingUI`'s recipe clicks: a click on an available recipe cell
    /// crafts it — `try_craft` consumes the ingredients (the inventory, then
    /// the in-range chests) and the result goes to the inventory via
    /// `slot_for_pickup` (a full inventory drops on the ground in the
    /// original; the drop bridge is not wired yet, so a full inventory stacks
    /// only what fits — see docs/ANALYSIS.md). Consumes the press only when a
    /// recipe was crafted.
    pub(crate) fn handle_crafting_clicks(&mut self) -> bool {
        // `NewCraftingUI.Update` (`NewCraftingUI.cs:655-665`): a station /
        // water-source filter closes the panel the frame its tile leaves the
        // adjacency (`_filter.CanRemainOpen()`; `Close(quiet: false,
        // returnToInventory: true)` -> state null, OnDeactivate, sound 11,
        // `:866-881`).
        if self.crafting_open {
            if let Some(
                craft::CraftingFilter::Station { tile, .. }
                | craft::CraftingFilter::WaterSource { tile, .. },
            ) = self.craft_filter
            {
                if !self.crafting_filter_can_remain_open(tile) {
                    self.crafting_open = false;
                    self.audio.play_menu("Menu_Close");
                }
            }
        }
        // `Main.DrawInterface_26_InterfaceLogic3` (`Main.cs:46902-46909`):
        // whenever `Main.playerInventory` is false (the fullscreen map sets it
        // via `Player.TryOpeningFullscreenMap`, `Player.cs:29350`; death does
        // likewise) the modern panel is closed quietly — `NewCraftingUI.Close(
        // quiet: true)` → `_ui.SetState(null)` → `OnDeactivate`
        // (`NewCraftingUI.cs:866-881`, `:917-924`), no sound. The next `Open`
        // → `OnActivate` (`:907-915`) clears the search bar and active tabs.
        if self.crafting_open && !self.inventory_open {
            self.crafting_open = false;
        }
        // `Main.cs:46905`: with the inventory closed the guide crafting menu
        // clears too (`InGuideCraftMenu = false`).
        if !self.inventory_open {
            self.in_guide_craft_menu = false;
        }
        // `Main.cs:42776-42783`: an open chest/shop, a cleared talkNPC or the
        // reforge menu closes the guide crafting menu: `InGuideCraftMenu = false`,
        // `NewCraftingUI.Close(quiet: true, returnToInventory: true)` and
        // `player.dropItemCheck()` (returns `guideItem`, `Player.cs:5113-5117`).
        if self.in_guide_craft_menu
            && (self.open_container() != crate::bank::CHEST_CLOSED
                || self.shop_npc.is_some()
                || self.talk_npc.is_none()
                || self.in_reforge_menu)
        {
            self.in_guide_craft_menu = false;
            self.crafting_open = false;
            crate::world_sim::items::drop_item_check(self, false);
        }
        // The modern panel only draws inside `Main.DrawInventory`
        // (`Main.cs:42800-42804`), so visibility is `crafting_open &&
        // inventory_open`.
        let panel_visible = self.crafting_open && self.inventory_open;
        // `NewCraftingUI.OnActivate` (`:907-915`): every UI-state re-entry
        // starts with an empty search bar and no active tabs. The latch rides
        // `crafting_open` (the port's `NewCraftingUI.Visible`); a hidden
        // inventory has already closed the panel quietly above, so the next
        // open is a real OnActivate edge.
        // `OnDeactivate` (`:911-918`) drops the station filter (`_filter =
        // null`), so the close edge clears it too — otherwise a close/reopen
        // through the pips toggle would keep the old station's recipe list.
        let (just_opened, just_closed) = ui::crafting::panel_transition(self.crafting_open);
        self.crafting_panel_edge_resets(just_opened, just_closed);
        // `OnSearchContentsChanged` (`:649-653`) and `OnClickingOption`
        // (`:391`) both run `ResetRecipes`: the rebuilt `_recipeListLookup`
        // drops a selection that is no longer in the raw available list
        // (`UpdateContents` `:618-621`). The query and the station filter are
        // written outside this handler (keyboard seam / tile interaction), so
        // watch for their changes here.
        let search_now = ui::crafting::search_text();
        let filter_now = self.craft_filter;
        let reset_now = CRAFT_RESET_LATCH.with(|c| {
            let mut c = c.borrow_mut();
            if c.0 != search_now || c.1 != filter_now {
                c.0 = search_now;
                c.1 = filter_now;
                true
            } else {
                false
            }
        });
        if reset_now && !just_opened && !just_closed {
            CRAFT_RESET_PENDING.with(|c| c.set(true));
        }
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        // `Main.cs:42804`: the closed toggles only draw (and therefore only
        // hit-test/tick) outside the reforge menu, an in-use tile-entity
        // anchor and the enabled Journey powers menu.
        let closed_toggles = self.closed_craft_toggles_visible();
        // `NewCraftingUI.cs:486-489`: a Journey (difficulty 3) player with no
        // NPC talk draws/hit-tests both toggles 40 px to the right.
        let shift = ui::crafting::journey_toggle_shift(
            self.active_player_difficulty(),
            self.talk_npc.is_some(),
        );
        // `PlayerInput.IgnoreMouseInterface` (`PlayerInput.cs:406-421`): the
        // toggles' hover flags (`CraftingUI.cs:274`, `:339`) and the open
        // panel's UIState events (`UserInterface.cs:200-221`: `flag = false`,
        // `uIElement = null`, `mouseLeft & flag = false`) are all off while
        // the local player is using/reusing an item.
        let ignore_mouse_interface = self.ignore_mouse_interface();
        // `Main.DoStatefulTickSound(ref Main.GridToggleMouseOverCrafting, flag)`
        // (`CraftingUI.cs:333`) — the grid toggle's own enter cue. The C# runs it
        // in BOTH states: `NewCraftingUI.DrawChildren` while the panel is open
        // and `Main.DrawInventory` (`Main.cs:42819-42821`) while it is closed,
        // so the latch follows the correct centre (K2-8 review).
        if self.inventory_open
            && (panel_visible || closed_toggles)
            && ui::crafting::grid_toggle_tick_cue(
                screen,
                self.hud_pointer(),
                shift,
                panel_visible,
                ignore_mouse_interface,
                self.in_guide_craft_menu,
            )
        {
            self.audio.play_menu("Menu_Tick");
        }
        if !panel_visible {
            // The filtered-layout search-button hover latch resets with the
            // panel's `reset_hover_latches` (`OnActivate`).
            CRAFT_SEARCH_BUTTON_HOVER.with(|c| c.set(false));
            if !closed_toggles || ignore_mouse_interface {
                return false;
            }
            // `Main.DrawInventory`'s closed-state pips toggle (`Main.cs:42819-42821`):
            // its left press runs `CraftingUI.DrawGridToggle` → `NewCraftingUI.
            // ToggleInInventory` (`CraftingUI.cs:299-317`, `NewCraftingUI.cs:926-936`),
            // i.e. `Open` when the panel is closed. `Open` plays sound 10 (10 →
            // `Menu_Open`, `:900-903`) and `CraftingUI.cs:316` then plays 12 — the
            // K2-8 open half that makes the close reversible.
            if self.inventory_open
                && self.ui_left_press
                && ui::crafting::inventory_grid_toggle_hit_for(
                    screen,
                    self.hud_pointer(),
                    self.in_guide_craft_menu,
                )
            {
                self.crafting_open = true;
                // `NewCraftingUI.Open` (`NewCraftingUI.cs:893`): the click
                // that opened the panel locks crafting until the buttons are
                // released (`_preventCraftingBecauseClickWasUsedToChangeFocusedRecipe`).
                self.prevent_craft_click = true;
                // `Open` → `OnActivate` (`:903`): no filter was passed.
                self.craft_opened_without_filter = true;
                // `Open` → `_ui.SetState(_instance)` (`:899`) runs `OnActivate`
                // synchronously — apply the open-edge resets this frame (the
                // `panel_transition` latch stays for the next frame's
                // `just_opened` selection seed / grid reset; the payload is
                // idempotent).
                self.crafting_panel_edge_resets(true, false);
                self.audio.play_menu("Menu_Open"); // `Open` (`:926`, sound 10)
                self.audio.play_menu("Menu_Tick"); // `CraftingUI.cs:316` (sound 12)
                self.ui_left_press = false;
                return true;
            }
            // The closed nearby-chests toggle is drawn 40 px below the grid
            // toggle (`Main.cs:42821-42824`) and is left-only, on the press
            // edge (`CraftingUI.cs:347` reads `mouseLeft && mouseLeftRelease`).
            if self.ui_left_press
                && self.inventory_open
                && ui::crafting::inventory_nearby_toggle_hit_for(
                    screen,
                    self.hud_pointer(),
                    self.in_guide_craft_menu,
                )
            {
                self.settings.craft_from_nearby_chests =
                    !self.settings.craft_from_nearby_chests;
                self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:351`)
                let _ = self.settings.save(); // `Main.SaveSettings()` (`:352`)
                self.ui_left_press = false;
                return true;
            }
            return false;
        }
        // `Main.HoverOverCraftingItemButton` runs every held frame
        // (`Main.cs:42252-42305`): the click edge selects the recipe, the
        // held frames craft through the stack-split pacing.
        // The hover `MouseOver` cues (`UIImageButton.cs:58-62`,
        // `UIWrappedSearchBar.cs:166-169`, `UICreativeItemsInfiniteFilteringOptions.cs:58-59`):
        // vanilla plays sound 12 on the enter edge, not on the click (K2-10).
        // Bit 0 = magnifier, bit 1 = cancel (fired twice by the C#),
        // bits 2..=12 = filter tabs.
        // `NewCraftingUI.UpdateText` (`NewCraftingUI.cs:419-428`): the search
        // bar's width is inset by the ACTIVE station filter's title, the same
        // `title_width_for(..., self.craft_filter.as_ref())` the draw passes
        // (`:2422`, `frame/draw.rs:5164`). The hit rects and the magnifier
        // hover bit follow that layout; cancel and the filter strip are fixed,
        // so `hover_sound_cues`'s other bits stay valid.
        let craft_l = ui::crafting::layout(
            screen,
            ui::crafting::title_width_for(&self.lookups, self.craft_filter.as_ref()),
            false,
        );
        let pointer = self.hud_pointer();
        let search_button_hit =
            !ignore_mouse_interface && ui::in_rect(pointer, craft_l.search_button);
        let search_box_hit = !ignore_mouse_interface && ui::in_rect(pointer, craft_l.search_box);
        let cancel_hit = !ignore_mouse_interface
            && ui::crafting::search_cancel_hit(screen, &self.lookups, pointer);
        if ignore_mouse_interface {
            // `UserInterface.Update` (`:200-216`): with `flag = false` there is
            // no hovered element (`uIElement = null`): every element gets
            // `MouseOut` (no `MouseOver` cue), and `HandleClick` sees the
            // masked button released, dropping the captured `LastDown`.
            ui::crafting::reset_hover_latches();
            CRAFT_SEARCH_BUTTON_HOVER.with(|c| c.set(false));
            ui::crafting::set_last_down(None);
        } else {
            let mut cues = ui::crafting::hover_sound_cues(screen, &self.lookups, pointer) & !1;
            if CRAFT_SEARCH_BUTTON_HOVER.with(|c| {
                let prev = c.replace(search_button_hit);
                search_button_hit && !prev
            }) {
                cues |= 1;
            }
            if cues != 0 {
                self.audio.play_menu("Menu_Tick"); // SoundEngine.PlaySound(12)
                if cues & (1 << 1) != 0 {
                    self.audio.play_menu("Menu_Tick"); // the cancel button's second handler
                }
            }
        }
        // `UIWrappedSearchBar`'s focus machine (`UIWrappedSearchBar.cs:95-247`):
        // the magnifier and the box panel toggle text input (`Click_SearchArea`
        // `:222-228`), the cancel clears it (`:153-164`), and a press outside
        // the search elements ends the input (`:239-245`). K7-X2: this is the
        // CRAFTING panel's own `UISearchBar` (`NewCraftingUI.cs:206`) — its
        // `crafting::SEARCH_TEXT` store is independent of the Journey
        // duplication bar's `journey.search` (`UICreativeInfiniteItemsDisplay
        // .cs:173-178`); neither mirrors the other.
        let over_search = search_button_hit || search_box_hit || cancel_hit;
        // `Click_SearchArea`/`searchCancelButton_OnClick` are LEFT-only
        // (`UIWrappedSearchBar.cs:135-136`, `:148-149`); the box's right click
        // clears but never stops input (`SearchBox_OnRightClick:222-237`:
        // `if (!IsWritingText) ToggleTakingText()`).
        // The panel is a UIState tree, so its handlers answer `ClickEvent` from
        // `UserInterface.HandleClick` (`UI/UserInterface.cs:234-259`) — on the
        // RELEASE, and only on the element the press landed on while the
        // pointer is still inside it (`lastDown.ContainsPoint`). Record that
        // element on the press edge; the dispatch is on the release edge below.
        let filter_hit = if ignore_mouse_interface {
            None
        } else {
            ui::crafting::filter_hit(screen, pointer)
        };
        if !ignore_mouse_interface && (self.ui_left_press || self.ui_right_press) {
            // `ui::crafting`'s encoded element: left 0 = the magnifier, 102 =
            // the box panel, 1 = cancel, `2 + i` = filter tab `i`; right 100 =
            // the box's right-click arm, 101 = a right press the bar swallows
            // (the magnifier has no right handler). Left and right keep
            // separate `InputPointerCache`s (`UserInterface.cs:220-221`).
            if self.ui_right_press {
                let target = if search_box_hit {
                    Some(100)
                } else if search_button_hit {
                    Some(101)
                } else {
                    None
                };
                if let Some(t) = target {
                    ui::crafting::set_last_down_right(Some(t));
                    // The element's `MouseDownEvent` consumed the press
                    // (`:236-245`): the recipe cells never see it.
                    self.ui_left_press = false;
                    self.ui_right_press = false;
                    return true;
                }
            } else {
                let target = if cancel_hit {
                    Some(1)
                } else if search_box_hit {
                    Some(102)
                } else if search_button_hit {
                    Some(0)
                } else {
                    filter_hit.map(|i| 2 + i as u16)
                };
                if let Some(t) = target {
                    ui::crafting::set_last_down(Some(t));
                    // The element's `MouseDownEvent` consumed the press
                    // (`:236-245`): the recipe cells never see it.
                    self.ui_left_press = false;
                    self.ui_right_press = false;
                    return true;
                }
            }
        }
        // The release half of `HandleClick` (`UI/UserInterface.cs:247-256`):
        // `ClickEvent` → `OnLeftClick`/`RightClick` only while the pointer is
        // still on the element captured on press (`lastDown.ContainsPoint`);
        // `cache.LastDown` clears either way, per button.
        if !ignore_mouse_interface
            && (self.ui_left_release || self.ui_right_release)
            && !self.ui_left_press
            && !self.ui_right_press
        {
            let mut targets: [Option<u16>; 2] = [None, None];
            if self.ui_left_release {
                targets[0] = ui::crafting::take_last_down();
            }
            if self.ui_right_release {
                targets[1] = ui::crafting::take_last_down_right();
            }
            for target in targets.into_iter().flatten() {
                match target {
                    // `SearchBox_OnRightClick` (`:230-237`): forced clear, then
                    // only START input if idle.
                    100 => {
                        if search_box_hit {
                            ui::crafting::clear_search();
                            ui::crafting::set_search_focused(true);
                            // `SetContents(null, forced: true)` always fires
                            // `OnContentsChanged` -> `ResetRecipes` even when
                            // the query was already empty.
                            CRAFT_RESET_PENDING.with(|c| c.set(true));
                            self.journey.search_writing = false;
                            return true;
                        }
                    }
                    101 => return true,
                    // `Click_SearchArea` (`:222-228`): a click on the
                    // magnifier (0) or the box (102) toggles input, but only
                    // while the release is still inside the element pressed
                    // (`lastDown.ContainsPoint`; the 22x22 magnifier and the
                    // box panel are disjoint rects, `:102-117`).
                    0 | 102 => {
                        let still_inside = if target == 0 {
                            ui::in_rect(pointer, craft_l.search_button)
                        } else {
                            ui::in_rect(pointer, craft_l.search_box)
                        };
                        if still_inside {
                            let now = !ui::crafting::search_focused();
                            ui::crafting::set_search_focused(now);
                            // Focus handoff: the Journey bar is a separate
                            // `UISearchBar` (`UICreativeInfiniteItemsDisplay
                            // .cs:173-178`), so taking one focus releases the
                            // other's input latch.
                            if now {
                                self.journey.search_writing = false;
                            }
                            return true;
                        }
                    }
                    // `searchCancelButton_OnClick` (`:155-163`): non-empty
                    // clears + sound 11, empty is sound 12. `SetContents` never
                    // touches `IsWritingText` (`UISearchBar.cs:67-89`), and the
                    // bubbled `Click_SearchArea` skips `ToggleTakingText`
                    // because the cancel button's parent is `_searchBoxPanel`
                    // (`UIWrappedSearchBar.cs:223-229`, `UIElement.cs:444-453`)
                    // — text input stays on (c0051).
                    1 => {
                        if ui::crafting::search_cancel_hit(
                            screen,
                            &self.lookups,
                            pointer,
                        ) {
                            // `HasContents => !string.IsNullOrWhiteSpace(
                            // actualContents)` (`UISearchBar.cs:23`): a
                            // whitespace-only query takes the empty arm —
                            // sound 12, no `SetContents`, so no
                            // `OnContentsChanged` -> `ResetRecipes`.
                            let had = !ui::crafting::search_actual_contents()
                                .trim()
                                .is_empty();
                            if had {
                                ui::crafting::clear_search();
                            }
                            self.audio
                                .play_menu(if had { "Menu_Close" } else { "Menu_Tick" });
                            return true;
                        }
                    }
                    // `singleFilterButtonClick`
                    // (`UICreativeItemsInfiniteFilteringOptions.cs:80-100`):
                    // the release must still be inside the pressed 40x46 tab
                    // rect (`lastDown.ContainsPoint` tests the element's own
                    // `_dimensions`, not the clipped 40 px strip).
                    i if (2..13).contains(&i) => {
                        let tab = (i - 2) as usize;
                        if ui::in_rect(
                            pointer,
                            ui::crafting::filter_button_rect(craft_l.filter_strip, tab),
                        ) {
                            self.craft_filters.click(tab);
                            // `OnClickingOption` -> `ResetRecipes` (`:391`).
                            CRAFT_RESET_PENDING.with(|c| c.set(true));
                            return true;
                        }
                    }
                    _ => {}
                }
            }
        }
        // `UIWrappedSearchBar.Update` (`UIWrappedSearchBar.cs:240-247`): while a
        // button is HELD and no child of the bar is hovered, the box ends text
        // capture — EITHER button (`Main.mouseLeft || Main.mouseRight`), and on
        // every frame, not only on the press edge.
        if ui::crafting::search_focused()
            && (self.mine_down || self.place_down)
            && !over_search
        {
            ui::crafting::set_search_focused(false);
        }
        // `Main.HoverOverCraftingItemButton` runs every held frame
        // (`Main.cs:42252-42305`): the click edge selects the recipe, the
        // held frames craft through the stack-split pacing.
        let held = self.mine_down || self.place_down;
        // `flag = (mouseLeftRelease && mouseLeft) || (mouseRightRelease &&
        // mouseRight)` (`:42254`): either button's press edge selects.
        let press_edge = self.ui_left_press || self.ui_right_press;
        if !press_edge && self.stack_split > 1 && held {
            return true; // the held frame between repeats
        }
        // The filter strip's tabs (`UICreativeItemsInfiniteFilteringOptions.cs:80-100`):
        // a click toggles the tab; `OnClickingOption` → `ResetRecipes`
        // (`NewCraftingUI.cs:391`) is the shown list itself, which re-derives
        // every frame, so nothing is cached here. The click itself is silent in
        // the C# — sound 12 is the `MouseOver` cue handled above (K2-10) — and
        // it answers the RELEASE edge (the UIState dispatch recorded above).
        // The toggles before the grid. `DrawGridToggle` (`CraftingUI.cs:295-317`):
        // a left press on the grid toggle is the second way to close the modern
        // panel (`Main.TryChangePipsPage(Recipes)` is false — the port's only
        // page — so the `else` arm runs `NewCraftingUI.ToggleInInventory`).
        // The right-click classic/modern switch (`:318-331`) needs the
        // unported Classic grid + settings field, so it is skipped.
        if !ignore_mouse_interface
            && self.ui_left_press
            && ui::crafting::grid_toggle_hit(screen, self.hud_pointer(), shift)
        {
            // `NewCraftingUI.ToggleInInventory` → `Close` plays SoundEngine 11
            // (`NewCraftingUI.cs:860-874`, non-quiet), then the draw's own
            // `:316` plays 12.
            self.crafting_open = false;
            // `Close` → `_ui.SetState(null)` (`:866-881`) runs `OnDeactivate`
            // synchronously — apply the close-edge resets this frame (the
            // `panel_transition` latch re-runs the idempotent payload next
            // frame).
            self.crafting_panel_edge_resets(false, true);
            self.audio.play_menu("Menu_Close");
            self.audio.play_menu("Menu_Tick");
            self.ui_left_press = false;
            return true;
        }
        // `DrawCraftFromNearbyChestsToggle` (`CraftingUI.cs:336-356`): the
        // nearby-chests toggle flips the setting, and a consumed press does not
        // reach the recipe cells. It reads `Main.mouseLeft && Main.mouseLeftRelease`
        // (`:347`) — LEFT only, on the press edge, unlike the recipe cells'
        // either-button arms (a held click must not re-flip every frame).
        if !ignore_mouse_interface
            && self.ui_left_press
            && !self.in_guide_craft_menu
            && ui::crafting::nearby_toggle_hit(screen, self.hud_pointer(), shift)
        {
            self.settings.craft_from_nearby_chests = !self.settings.craft_from_nearby_chests;
            // `NewCraftingUI.RefreshGrid()` (`CraftingUI.cs:349-350` →
            // `NewCraftingUI.cs:986-991`): `Visible -> ResetRecipes()`, so the
            // rebuilt lookup can drop a selection the toggle made unavailable.
            // The shown list itself still re-derives every frame in the port.
            CRAFT_RESET_PENDING.with(|c| c.set(true));
            self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:351`)
            let _ = self.settings.save(); // `Main.SaveSettings()` (`:352`)
            self.ui_left_press = false;
            return true;
        }
        let Some(player) = self.player.as_ref() else {
            return false;
        };
        // `Player.tileRangeX/Y` + `TileReachCheckSettings.Simple` (the C#'s
        // reach, `Player.cs:18815-18826`/`:13040-13044`/`:14955-14958`/
        // `:35671`): the Extendo Grip / the Architect's Gizmo Pack / the Hand
        // of Creation, the EQUIPPED Toolbox, the Journey mode's Far
        // Placement Range power and the artisan loaf.
        // `ApplyEquipFunctional` grants the Toolbox's +1/+1 to the EQUIPPED
        // accessory (`currentItem.type == 1923`, `Player.cs:15054-15058`) and
        // 5126 shares `equippedAnyTileRangeAcc` with 2215/3061
        // (`Player.cs:15387-15392`) — the cursor stack is not consulted. This
        // mirrors the draw path (`app/frame/draw.rs:6304-6313`).
        // `Player.cs:13029-13035`: only `IsItemSlotUnlockedAndUsable` slots
        // get `ApplyEquipFunctional` (c1792).
        let range_acc = (3..10).any(|i| {
            player.is_item_slot_unlocked_and_usable(i)
                && matches!(player.equipped[i], 2215 | 3061 | 5126)
        });
        let toolbox = (3..10)
            .any(|i| player.is_item_slot_unlocked_and_usable(i) && player.equipped[i] == 1923);
        let reach = craft::tile_reach(
            range_acc,
            toolbox,
            // `Main.IsJourneyMode` (`Main.cs:2833`): `Player.cs:18918` gates
            // the `FarPlacementRangePower` doubling on `GameMode == 3`.
            self.creative_powers.far_placement_range() && self.world.game_mode == 3,
            player.ate_artisan_bread,
        );
        let adj = craft::scan_adjacent(&self.world, player, reach);
        let zones = craft::Zones {
            snow: self.scene_metrics.zone_snow,
            graveyard: self.scene_metrics.zone_graveyard,
        };
        // `Recipe.CanCraft`'s two gates (`Recipe.cs:349-356`).
        let gates = craft::Gates {
            unlocked_biome_torches: player.unlocked_biome_torches,
            // `SpecialSeedFeatures.Mechdusa` (`SpecialSeedFeatures.cs:119-127`)
            // — `Main.remixWorld && Main.getGoodWorld`, i.e. the Remix option
            // and the "for the worthy" option (`WorldGen.cs:11118-11121`).
            mechdusa: self.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
                && self
                    .world
                    .seeds
                    .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
        };
        // `Recipe.CollectItemsFromChests` (`Recipe.cs:375-401`) /
        // `NearbyChests.GetBanksInRangeOf` (`NearbyChests.cs:33-91`): the
        // live projectile slots feed the container-bank arm (Money Trough /
        // Chester -> -2, Void Lens -> -5), c0585.
        let open_chests = self.open_chest_indices();
        let in_range = craft::chests_in_range_with_projectiles_open(
            &self.world,
            player,
            &self.world_chests,
            self.projectiles.slots(),
            self.settings.craft_from_nearby_chests,
            crate::chest::use_void_bag(self),
            &open_chests,
        );
        // `:42250`'s `Main.availableRecipe[recipeIndex]` indexes the RAW list, so
        // the grid narrows only what is shown (`NewCraftingUI.cs:596-611`).
        // Modern grid (the default): `CraftingUI.RecipeFilterHack` is null
        // (`CraftingUI.cs:112-121`), so `Recipe.UpdateRecipeList` builds the raw
        // `Main.availableRecipe` list UNFILTERED; the station/water `_filter`
        // narrows only `FitsFilter` (`NewCraftingUI.cs:636-647`).
        let raw_available = craft::available_with_gates(
            &self.inventory,
            &self.equip,
            &self.world_chests,
            &player.banks,
            &in_range,
            &adj,
            &zones,
            None,
            // `Recipe.cs:235-241`: a non-air `Main.guideItem` replaces the
            // whole list; `Some(0)` is air and takes the normal scan (c1797).
            Some(self.guide_item.kind),
            &gates,
        );
        // `NewCraftingUI.UpdateContents` (`NewCraftingUI.cs:589-617`): the
        // persistent `_recipes` / `_filteredRecipes` cache. `ResetRecipes`
        // (OnActivate / tab / search / station filter / RefreshGrid) clears it;
        // update_contents stamps `availableIndex` for the raw list and appends
        // newly craftable recipes that pass `FitsFilter` (tab + search +
        // station `_filter.Accepts`, `:636-647`) in first-seen order. Lapsed
        // recipes stay in the grid as unavailable (grey) until the next reset.
        let reset_pending = CRAFT_RESET_PENDING.with(|c| c.replace(false));
        if just_opened || reset_pending {
            self.craft_grid_entries.clear();
            self.craft_grid_shown.clear();
        }
        self.craft_grid_sync(&raw_available);
        let available: Vec<usize> = self.craft_grid_shown.clone();
        if just_opened {
            // `NewCraftingUI.OnActivate` (`NewCraftingUI.cs:910`):
            // `_selectedRecipeIndex = Main.numAvailableRecipes < 0 ? null :
            // Main.availableRecipe[Main.focusRecipe]` — the STALE snapshot left
            // by the last inventory draw (the C# array is zero-filled past
            // `numAvailableRecipes`, hence the 0 fallback). `UpdateContents`
            // clears it afterwards when the fresh lookup has no entry (`:618-621`).
            self.selected_recipe = usize::try_from(self.focus_recipe)
                .ok()
                .map(|p| self.craft_last_available.get(p).copied().unwrap_or(0));
        }
        // `UpdateContents` (`NewCraftingUI.cs:596-629`): `_recipeListLookup` is
        // refilled for EVERY raw available recipe; `FitsFilter` (tab + search +
        // station filter) only decides `_filteredRecipes`, i.e. what is shown.
        // `SelectedEntry == null` (the recipe is gone from the raw list after
        // the `ResetRecipes` that cleared the lookup, or right after
        // `OnActivate`'s `ResetRecipes`) clears the selection; the `_filter !=
        // null && !_filter.Accepts(SelectedEntry.Recipe)` arm clears a station
        // filter rejection even without a rebuild. A tab or search that hides
        // the recipe keeps the selection.
        let filter_rejects = self.craft_filter.as_ref().is_some_and(|f| {
            self.selected_recipe
                .is_some_and(|sel| !f.accepts(&craft::RECIPES[sel]))
        });
        if let Some(sel) = self.selected_recipe {
            let dropped = (reset_pending || just_opened) && !raw_available.contains(&sel);
            if filter_rejects || dropped {
                self.selected_recipe = None;
            }
        }
        // `UpdateContents` (`:626-629`): the raw `Main.focusRecipe` position is
        // re-derived every frame from the SELECTED recipe-table entry while it
        // is still available; the selection itself never moves to another
        // recipe when the list shifts (a13-click-02-3).
        if let Some(sel) = self.selected_recipe {
            let pos = ui::crafting_grid::available_position(&raw_available, sel);
            if pos >= 0 {
                self.focus_recipe = pos;
            }
        }
        // `DrawChildren`'s craft slot (`NewCraftingUI.cs:456-459`): a click inside
        // `DrawRecipeSlot(..., recipe.createItem, 42, vector, ...)`'s 52x52 hit
        // rect runs `HandleCraftSlot(recipeEntry, 42)`. The entry is the selected
        // recipe (`recipeEntry = _hoveredEntry ?? SelectedEntry`, `:448`), so the
        // craft slot crafts the focused row; with no selection it is inert
        // (`:449` skips the whole block).
        let detail_click = ui::crafting::detail_slot_hit(screen, &self.lookups, self.hud_pointer());
        let (idx, available_index) = if detail_click {
            // `NewCraftingUI.cs:511` — the craft slot acts on the SELECTED
            // recipe-table entry (`SelectedEntry`), not on a raw-list
            // position; a raw position can retarget another recipe when the
            // available list shifts (a13-click-02-3). `DrawChildren`
            // (`:451-452`) draws the slot only for `_hoveredEntry ??
            // SelectedEntry`: with no selection the slot is inert — there is
            // no `availableRecipe[focusRecipe]` fallback in the C#
            // (`OnActivate` `:910` seeds the selection once, c0083).
            let Some(idx) = self.selected_recipe else {
                return true;
            };
            let focus_pos = ui::crafting_grid::available_position(&raw_available, idx);
            // `HandleCraftSlot` (`:507-521`): an unavailable selected entry
            // takes its select arm without crafting (Available = raw index >= 0).
            if focus_pos < 0 {
                return true;
            }
            (idx, focus_pos)
        } else {
            let Some(idx) = ui::crafting::hit_test_with_ignore_for(
                screen,
                &self.lookups,
                self.hud_pointer(),
                &available,
                self.craft_scroll,
                self.craft_filter.as_ref(),
                ignore_mouse_interface,
                self.in_guide_craft_menu,
            )
            else {
                // `NewCraftingUI.Draw`'s `mouseInterface` (`:395-400`): a press
                // on the panel that hit no recipe cell is swallowed, never the
                // world's.
                return ui::crafting::panel_hit(screen, &self.lookups, self.hud_pointer());
            };
            // `HandleCraftSlot` (`NewCraftingUI.cs:499-528`): the click on an
            // unfocused cell selects it — `_selectedRecipeIndex = entry.index`
            // (`:507`) and `Main.focusRecipe = entry.availableIndex` (`:510`),
            // the RAW `availableRecipe` position (`UpdateContents` `:610`), NOT
            // the recipe-table index (the W4-f23 index-space fix: with a filter
            // active the shown position and the raw position diverge).
            (idx, ui::crafting_grid::available_position(&raw_available, idx))
        };
        let recipe = &craft::RECIPES[idx];
        // `Main.cs:42256-42262` + `:42295-42299`: the first click on an
        // unfocused row selects it (`stackSplit = 15`, the click-consumed
        // lock, the MenuTick sound); the craft runs only on the focused row.
        // `HandleCraftSlot`'s select arm takes EITHER button
        // (`NewCraftingUI.cs:505`: `(mouseLeft && mouseLeftRelease) ||
        // (mouseRight && mouseRightRelease)`), and so does
        // `HoverOverCraftingItemButton`'s (`:42254`'s `flag`).
        // `HandleCraftSlot` (`NewCraftingUI.cs:506-507`):
        // `bool flag = _selectedRecipeIndex != entry.index || (gamepad &&
        // context == 41)` — the cell is focused only while the SELECTED
        // recipe-table index matches it; raw available positions are not the
        // index space (a list shift can move another recipe onto the old
        // `focusRecipe` position). A null selection compares unequal (`int?`
        // null != int is true), so it takes the select arm like any other
        // unfocused cell — no `availableRecipe[focusRecipe]` fallback (c0083).
        let available_now = ui::crafting_grid::available_position(&raw_available, idx) >= 0;
        let focused = self.selected_recipe == Some(idx);
        // `if (!entry.Available | flag)` (`:508`): an unavailable or
        // unfocused entry takes the select arm — the press selects it only
        // when it was unfocused (`(!HoverOverrideClick & flag)`, `:510`),
        // moves `Main.focusRecipe` only while it is available (`:512-515`),
        // and never crafts.
        if !focused || !available_now {
            if press_edge && !focused {
                if available_now {
                    self.focus_recipe = available_index;
                }
                // `:507` — `_selectedRecipeIndex = entry.index` (table index).
                self.selected_recipe = Some(idx);
                self.stack_split = 15;
                self.prevent_craft_click = true;
                self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
                self.ui_left_press = false;
                self.ui_right_press = false;
            }
            return true;
        }
        // `HoverOverCraftingItemButton`'s tail (`Main.cs:43434-43438`) runs
        // only on the focused+available cell (`HandleCraftSlot`'s else arm);
        // an unfocused/unavailable cell takes the select arm above and never
        // resets the locks (c0574). Off the grid the handler never runs, so
        // an off-grid release keeps the lock (`flag2 = mouseLeft || mouseRight`).
        if !held {
            self.prevent_craft_click = false;
            self.current_recipe_being_crafted = -1;
            return false;
        }
        // `:42266-42290`: the focused row crafts. `flag4` blocks the
        // held-repeat when a DIFFERENT recipe is being crafted or the
        // product is non-stacking. `flag3` (`Main.cs:43399`):
        // `!LocalPlayer.UsingOrReusingItem && !IsLockedFromCrafting() &&
        // !_preventCraftingBecauseClickWasUsedToChangeFocusedRecipe`.
        // `UsingOrReusingItem` (`Player.cs:4055-4065`) is the same summary
        // `ignoring_mouse_interface` builds (`swing`/`reuse_delay`/
        // `pending_item_reuse`/`channel`); `IsLockedFromCrafting` →
        // `IsStackingItems` (`Player.cs:23267-23290`) is `disable_void_bag >= 0`
        // here (`inventoryChestStack` is the unported net slot-lock).
        let using_or_reusing = self.swing > 0.0
            || self.reuse_delay > 0.0
            || self.pending_item_reuse
            || self.player.as_ref().is_some_and(|p| p.channel);
        let locked_from_crafting = self
            .player
            .as_ref()
            .is_some_and(|p| p.disable_void_bag >= 0);
        let flag3 = !using_or_reusing && !locked_from_crafting && !self.prevent_craft_click;
        let flag4 = (self.current_recipe_being_crafted != -1
            && self.current_recipe_being_crafted != idx as i32)
            | (self.current_recipe_being_crafted != -1
                && crate::registry::max_stack(recipe.create.0) == 1);
        let mut num = (self.super_fast_stack + 1).max(1) as u32;
        if shift_in_use(self) {
            num *= 10; // `Main.cs:42272-42274`: the Shift x10
        }
        if self.stack_split > 1 {
            return true; // `:42280`: the held-repeat pacing
        }
        if !flag3 || flag4 {
            return true;
        }
        // `Main.TryAllowingToCraftRecipe` (`Main.cs:43447-43480`, the
        // non-gamepad call so the inventory-move arm is off, c0583): the
        // craft is refused while `Main.mouseItem` is not air, can carry
        // prefixes, cannot stack with `recipe.createItem` (same type and
        // prefix, `Item.CanStack`, `Item.cs:42057-42064`), or its stack +
        // the product would overflow `maxStack`.
        let cursor = self.mouse_item;
        if !cursor.is_air()
            && (crate::prefix::can_have_prefixes(cursor.kind)
                || cursor.kind != recipe.create.0
                || cursor.prefix != 0
                || cursor.count + recipe.create.1 > crate::registry::max_stack(cursor.kind))
        {
            return true;
        }
        // `CraftingRequests.CraftItem`'s per-iteration cursor gate
        // (`CraftingRequests.cs:102`: `i <= 0 || ... CursorHasSpaceToCraftRecipe`):
        // the accumulated cursor (the held stack + the granted results) must
        // still fit the next result (`Main.cs:43461`).
        let num = if cursor.is_air() {
            num
        } else {
            let room = crate::registry::max_stack(cursor.kind).saturating_sub(cursor.count);
            num.min(room / recipe.create.1.max(1))
        };
        if num == 0 {
            return true;
        }
        // `:42282-42285` + `ItemSlot.RefreshStackSplitCooldown`
        // (`ItemSlot.cs:1752-1762`): the first craft pins the held-repeat's
        // recipe and refreshes the split cooldown BEFORE `CraftItem` runs.
        if self.current_recipe_being_crafted == -1 {
            self.current_recipe_being_crafted = idx as i32;
        }
        self.stack_split = if self.stack_split == 0 {
            30
        } else {
            self.stack_delay
        };
        // `try_craft_qty` crafts as many of `num` as the ingredients allow
        // (the request loop's net effect); an empty result = the partial-set
        // row's no-op (`Main.cs:42250` hover only). Each craft grants its own
        // `CreateResult` — its own kind (after `OnCreated`'s swap) and its own
        // rolled prefix (`CraftingRequests.cs:139`).
        let crafted = craft::try_craft_qty(
            &mut self.inventory,
            &mut self.equip,
            &mut self.world_chests,
            &mut self.player.as_mut().unwrap().banks,
            &in_range,
            recipe,
            &adj,
            &zones,
            &gates,
            // c5019/c5020/c5024: C# draws the alchemy discount (`Main.rand.Next(3)`
            // per required unit, `Recipe.cs:214-228`), the crafted item's
            // `Item.Prefix(-1)` roll (`CraftingRequests.cs:104-105,129,139`) and
            // the `OnCraft` pitch draw (`CraftingEffects.cs:51` ->
            // `LegacySoundPlayer.cs:717-727`) from the one bare `Main.rand`
            // stream, in that order; crafting runs in `UpdateInventory` outside
            // every `SwapRandom` block, so the port's stand-in is
            // `NamedRngs::global()` — the same stream the pitch draw below reads.
            // The second argument is the retained, unused compatibility parameter.
            self.rngs.global(),
            &mut tr_core::UnifiedRandom::default(),
            num,
        );
        // `CraftingRequests.CraftItem`'s tail (`CraftingRequests.cs:119`):
        // `CraftingEffects.OnCraft(recipe, quickCraft)` runs AFTER the craft
        // loop, UNCONDITIONALLY — even when the loop crafted nothing (the
        // `i <= 0` first-iteration arm, `:102`, always runs once). `OnCraft`
        // → `SpawnEffects_BeforeGrantingItem` → `SoundEngine.PlaySound(7)`
        // (`CraftingEffects.cs:16-24`, `:49-52`): the craft-attempt cue, NOT
        // a per-item grant sound. The port played it only inside
        // `!crafted.is_empty()` (the grant), dropping the cue on a
        // focused-row attempt the ingredients no longer allow — the
        // g23c-menu-union co-lane census found the gap (W4-f23 closeout 3).
        // The cue is button-agnostic (`:42276`'s `flag2` feeds both arms).
        // W4-d79's case-7 play (ONE `Main.rand.Next(-10, 11) * 0.01` pitch
        // draw + the single Grab voice, `LegacySoundPlayer.cs:717-727`) is the
        // faithful form; `CraftingEffects.OnCraft` runs once per
        // `CraftingRequests.CraftItem` call (`CraftingRequests.cs:119`), so
        // this is the ONLY Grab here; it runs AFTER the grant block to mirror
        // `CraftItem`'s loop-then-`OnCraft` order (`CraftingRequests.cs:102-119`).
        if !crafted.is_empty() {
            // `Main.CraftItem_GrantItem` (`Main.cs:43740-43761`): the result
            // goes onto the cursor — `result.stack += mouseItem.stack;
            // mouseItem = result` (the Assert holds: the gate above ensured
            // the cursor is air or stacks with the product). `quickCraft` is
            // false on this click path (`Main.cs:43423`). Per granted item:
            // `HandleWeirdCrafts` (c0581), `AchievementsHelper.NotifyItemCraft
            // (recipe)` with `recipe.createItem.type`, pre-`OnCreated`
            // (c0584/c0586), and `NotifyItemPickup(player, recipe.createItem)`
            // (`:43757-43760`).
            for made in &crafted {
                self.mouse_item = crate::item::ItemSlot {
                    kind: made.kind,
                    name: crate::registry::name(made.kind),
                    count: made.count + self.mouse_item.count,
                    prefix: made.prefix,
                };
                // The crafted result is a fresh item (`Main.CraftItem_GrantItem`
                // `:43740-43761`): `mouseItem = result` carries no favourited.
                self.mouse_favorited = false;
                // `HandleWeirdCrafts` (`Main.cs:43763-43785`):
                // `KillProjectilesOfTypeForLocalPlayer` over `recipe.createItem.type`.
                let kill_kind = match recipe.create.0 {
                    6148 => Some(1093u16),
                    6149 => Some(1094u16),
                    _ => None,
                };
                if let Some(k) = kill_kind {
                    let my_player = self.local_id as u8;
                    let victims: Vec<usize> = self
                        .projectiles
                        .slots()
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.active && p.owner == my_player && p.kind == k)
                        .map(|(i, _)| i)
                        .collect();
                    for i in victims {
                        self.projectiles.kill(i);
                    }
                }
                // `AchievementsHelper.NotifyItemCraft(Recipe)`
                // (`AchievementsHelper.cs:73-79`): `recipe.createItem.type`,
                // pre-`OnCreated` (e.g. 5437 ShellphoneDummy, not 5358).
                let _ = self.achievements.notify_craft(recipe.create.0);
                // `AchievementsHelper.NotifyItemPickup(player, recipe.createItem)`
                // (`AchievementsHelper.cs:59-63`).
                let _ = self
                    .achievements
                    .notify(crate::achievements::CondKind::ItemPickup(recipe.create.0));
            }
            // `SpawnEffects_AfterGrantingItem` is empty
            // (`CraftingEffects.cs:55-57`) - no second Grab; the OnCraft cue
            // plays once after the gate below.
        }
        // `CraftingEffects.OnCraft` → `SoundEngine.PlaySound(7)`
        // (`CraftingEffects.cs:16-24`, `:51`) — unconditional, AFTER the grant
        // loop (`CraftingRequests.cs:119`).
        self.audio.play_grab_sound(-1.0, -1.0, self.rngs.global()); // `SoundEngine.PlaySound(7)` (`CraftingEffects.cs:51`)
        self.ui_left_press = false;
        // The right press edge is consumed by the craft the same way
        // (`:42254`'s `flag` feeds both arms); the HELD right button keeps
        // crafting through `flag2` (`:42255`) like the held left.
        self.ui_right_press = false;
        true
    }

    /// The full live `TooltipContext` matching `ui::mod.rs`'s `base_tooltip_ctx`
    /// (`ui/mod.rs:1531-1553`) for the crafting search filter
    /// (`ItemFilters.BySearch`, `ItemFilters.cs:34-39`): one context for the
    /// click/wheel shown list and the draw path (c0565).
    pub(crate) fn craft_search_ctx(&self) -> ui::tooltip::TooltipContext<'_> {
        let selected = self.selected.min(self.inventory.len().saturating_sub(1));
        let held_crit = crate::registry::get(self.inventory[selected].kind).map_or(0, |d| {
            crate::prefix::prefixed_stats_of(d, self.inventory[selected].prefix).crit
        });
        let carries = |s: &crate::item::ItemSlot| s.count > 0 && s.kind == 905;
        let has_coin_gun = self.inventory.iter().any(carries)
            || self.equip.coins.iter().any(carries)
            || self.equip.ammo.iter().any(carries);
        let world = ui::tooltip_lines2::TooltipWorld {
            expert_mode: self
                .player
                .as_ref()
                .map_or(false, |p| p.buffs.expert_mode),
            downed_plant_boss: self.world.downed_plant_boss,
            // `Main.cs:21405`: the per-player persistent flag (c1753).
            downed_dd2_any: self
                .player
                .as_ref()
                .is_some_and(|p| p.downed_dd2_any_difficulty),
            tenth_anniversary: self
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
            get_good_world: self
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
            mechdusa: self.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
                && self
                    .world
                    .seeds
                    .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
            npc_shop: self.shop_npc.is_some(),
            master_color: self.master_color,
            disco: self.disco,
        };
        ui::tooltip::TooltipContext {
            player: self.player.as_ref(),
            held_crit,
            world,
            difficulty: self.active_player_difficulty(),
            research: Some(&self.research),
            inventory: Some(&self.inventory[..]),
            has_coin_gun,
            held_kind: self.inventory[selected].kind,
            open_chest: self.player.as_ref().map_or(-1, |p| p.chest),
            show_loadout_share_hint: self.settings.show_loadout_share_hint,
            ..Default::default()
        }
    }

    /// The live world/session gates for the Journey duplication search
    /// (`ItemFilters.BySearch.FitsFilter` → `Main.MouseText_DrawItemTooltip_
    /// GetLinesInfo`, c22664): the same flags as [`Self::craft_search_ctx`].
    pub(crate) fn tooltip_world(&self) -> ui::tooltip_lines2::TooltipWorld {
        ui::tooltip_lines2::TooltipWorld {
            expert_mode: self.player.as_ref().map_or(false, |p| p.buffs.expert_mode),
            downed_plant_boss: self.world.downed_plant_boss,
            downed_dd2_any: self
                .player
                .as_ref()
                .is_some_and(|p| p.downed_dd2_any_difficulty),
            tenth_anniversary: self
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
            get_good_world: self
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
            mechdusa: self.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
                && self
                    .world
                    .seeds
                    .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
            npc_shop: self.shop_npc.is_some(),
            master_color: self.master_color,
            disco: self.disco,
        }
    }

    /// `NewCraftingUI.UpdateContents` (`NewCraftingUI.cs:589-617`): advance
    /// the persistent `_recipes` / `_filteredRecipes` cache against the raw
    /// `availableRecipe` list. Newly seen recipes are appended (first-seen
    /// order) only when FitsFilter (tab + search + station filter) passes at
    /// creation; lapsed recipes stay in the shown list as unavailable.
    pub(crate) fn craft_grid_sync(&mut self, raw: &[usize]) {
        // `NewCraftingUI.GetNumRecipes` (`NewCraftingUI.cs:254-262`): while
        // the guide-craft menu is open with an air `guideItem` the count is 0
        // for display, so `UpdateContents`'s `for (i < numRecipes)` loop
        // (`:600-617`) appends/stamps nothing even though `availableRecipe`
        // holds the normal list (c5048).
        let shown_rows = craft::num_recipes_to_display(
            raw.len(),
            self.in_guide_craft_menu,
            self.guide_item.is_air(),
        );
        let raw = &raw[..shown_rows];
        let unseen: Vec<usize> = raw
            .iter()
            .copied()
            .filter(|r| !self.craft_grid_entries.iter().any(|e| e.index == *r))
            .collect();
        let verdicts: Vec<(usize, bool)> = if unseen.is_empty() {
            Vec::new()
        } else {
            let query = ui::crafting::search_text();
            let ctx = self.craft_search_ctx();
            unseen
                .iter()
                .map(|&r| {
                    let fits = self.craft_filters.fits(craft::RECIPES[r].create.0)
                        && self
                            .craft_filter
                            .is_none_or(|f| f.accepts(&craft::RECIPES[r]))
                        && (query.trim().is_empty()
                            || !ui::crafting::search_shown_with(&[r], &query, &ctx).is_empty());
                    (r, fits)
                })
                .collect()
        };
        ui::crafting_grid::update_contents(
            &mut self.craft_grid_entries,
            &mut self.craft_grid_shown,
            raw,
            &verdicts,
        );
    }

    /// The craft grid's persistent shown list (`_filteredRecipes`), kept by
    /// [`Self::craft_grid_sync`] for the click, wheel and draw paths.
    fn craft_shown_list(&self) -> Vec<usize> {
        self.craft_grid_shown.clone()
    }

    /// `UIList.ScrollWheel` (`UIList.cs:107-114`) for the craft grid:
    /// `UserInterface.Update` hands the notch to the element under the
    /// pointer (`:219-221`) — the list rect or the attached bar — and
    /// zeroes the accumulator whatever the hit (`Main.cs:17453-17456`:
    /// `NewCraftingUI.Visible` sets `flag = false`, so the classic list's
    /// scroll never also runs). Returns whether the panel consumed the
    /// notch (the hotbar arm must not see it).
    pub(crate) fn craft_wheel(&mut self, delta: i32) -> bool {
        if !self.crafting_open {
            return false;
        }
        let (sw, sh) = self.hud_screen_size();
        let l = ui::crafting::layout_with_guide(
            Vec2::new(sw, sh),
            ui::crafting::title_width_for(&self.lookups, self.craft_filter.as_ref()),
            false,
            self.in_guide_craft_menu,
        );
        let n = self.craft_shown_list().len();
        if ui::crafting::wheel_target(&l, n, self.hud_pointer()) {
            self.craft_scroll = ui::crafting::scroll_wheel(self.craft_scroll, delta, &l, n);
        }
        true
    }

    /// `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:126-143`) for the craft
    /// grid's bar: the handle grab latches `_dragYOffset`, a track press
    /// jumps the view. Returns whether the bar took the press — the same
    /// press must not reach the recipe cells (`evt.Target == this`).
    pub(crate) fn craft_scrollbar_press(&mut self) -> bool {
        if !self.crafting_open || !self.ui_left_press {
            return false;
        }
        let (sw, sh) = self.hud_screen_size();
        let l = ui::crafting::layout_with_guide(
            Vec2::new(sw, sh),
            ui::crafting::title_width_for(&self.lookups, self.craft_filter.as_ref()),
            false,
            self.in_guide_craft_menu,
        );
        let n = self.craft_shown_list().len();
        let Some((scroll, drag)) =
            ui::crafting::scrollbar_press(&l, n, self.craft_scroll, self.hud_pointer())
        else {
            return false;
        };
        self.craft_scroll = scroll;
        self.craft_scroll_drag = drag;
        self.ui_left_press = false;
        true
    }

    /// `UIScrollbar.LeftMouseUp` (`UIScrollbar.cs:145-149`): the drag latch
    /// clears on the release.
    pub(crate) fn craft_scrollbar_release(&mut self) {
        self.craft_scroll_drag = None;
    }

    /// The town-chatter panel's clicks (`NPCChatPanel.DrawButtons`,
    /// `NPCChatPanel.cs:88-162`): the hover edge plays sound 12
    /// (`:157-160`) and a button's press (`:150-154`) runs its
    /// `interaction.Interact()`. The port's live interactions: index 0
    /// `CloseChat` → `Main.CloseNPCChatOrSign` (`NPCInteractions.cs:
    /// 283-286`, `Main.cs:40680-40692` — the sign half closes too, W4-f22)
    /// The NPC-chat panel's interaction buttons (`NPCChatPanel.DrawButtons`
    /// / `PrepareInteractions`, `NPCChatPanel.cs:88-175`). The union of the
    /// landed lanes, one owner per vanilla row:
    ///   * the sign's `OpenSign` toggle while a sign is open
    ///     (`NPCInteractions.cs:15-42`: `Main.editSign ? SubmitSignText :
    ///     IngameFancyUI.OpenVirtualKeyboard(1)`, `:31-41`);
    ///   * the Dryad's `StardewValleyBit` "Give Cola" (`NPCInteractions.cs:79-103`, label `StardewTalk.GiveColaButtonText` `:92-95`),
    ///     shown while the cola is held (`CanDryadPlayStardewAnimation`) and
    ///     riding the interaction row BEFORE Close (the `NPCInteractions.All`
    ///     order, `:515-517`) — W4-f30;
    ///   * `ReportHappiness` (`NPCInteractions.cs:291-311`) when its Condition
    ///     holds (`!NPC.CanShowHomelessText(talkNPC)` AND a non-empty
    ///     `HappinessReport`);
    ///   * `CloseChat` (`NPCInteractions.cs:271-287` / `Main.CloseNPCChatOrSign`,
    ///     `Main.cs:40680-40692`): the talk latch clears, `npcChatText` empties,
    ///     sound 11 plays and `NPCChatPanel.Close` resets `_lastHovered`.
    /// The live row is `ui::npc_chat::live_interactions` — every conditioned
    /// `NPCInteractions.All` entry (shops, Nurse, Tax Collector, Dryad
    /// purification, Angler, Pet, Guide, Party Girl, Tinkerer, Stylist, Dye
    /// Trader, Tavernkeep, Happiness, RequestHome, ...).
    pub(crate) fn handle_npc_chat_clicks(&mut self) {
        let sign_open = self.player.as_ref().is_some_and(|p| p.sign >= 0);
        if self.talk_npc.is_none() && !sign_open {
            // `CanHoldConversation` (`NPCChatPanel.cs:276-283`): the panel
            // only draws (and clicks) while talking OR a sign is open.
            // Its false arm calls `Close()` (`:54-57`), which resets
            // `_lastHovered = -1` (`:267-271`) — whatever closed the
            // conversation (c0588-c0590), so the next open's hover edge
            // (`:157-160`) compares against -1, not a stale index.
            self.npc_chat_last_hovered = -1;
            return;
        }
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let talk = self.talk_npc.and_then(|i| self.npcs.get(i));
        // `PrepareInteractions` (`NPCChatPanel.cs:164-175`) over the full
        // `NPCInteractions.All` registry: the ONE live row the draw
        // (`ui::npc_chat::live_interactions`) and these clicks share.
        let ctx = ui::npc_chat::InteractionCtx {
            sign_open,
            edit_sign: self.sign_editing(),
            talk_kind: talk.map(|n| n.kind),
            talk_type: talk.map_or(0, |n| n.kind.cs_id() as i32),
            stardew: crate::dryad_stardew::can_dryad_play_stardew_animation_slot(
                self.inventory.get(self.selected),
                talk,
            ),
            pet: ui::npc_chat::is_town_pet_interaction(&self.npcs, self.talk_npc),
            happiness: !crate::happiness::can_show_homeless_text(talk)
                && !self.shopping_settings.happiness_report.is_empty(),
            can_show_homeless: crate::happiness::can_show_homeless_text(talk),
            angler_quest_finished: self.world.angler_quest_finished,
            hard_mode: self.world.hard_mode,
            is_day: self.world.day_time,
            transformed_zoologist: crate::happiness::should_bestiary_girl_be_lycantrope(
                self.world.blood_moon,
                self.world.day_time,
                self.world.moon_phase,
            ),
        };
        let kinds = ui::npc_chat::live_interactions(&ctx);
        let labels: Vec<String> = kinds
            .iter()
            .map(|k| ui::npc_chat::interaction_label(*k, ctx.edit_sign))
            .collect();
        let rects =
            ui::npc_chat::interaction_rects(&self.lookups, screen, self.chat_display_text(), &labels);
        let hovered = rects
            .iter()
            .position(|r| ui::in_rect(self.hud_pointer(), *r))
            .map_or(-1i32, |i| i as i32);
        // `:145-155` — the button hit test is gated on
        // `!PlayerInput.IgnoreMouseInterface` (`PlayerInput.cs:406-421`:
        // using/reusing an item while not paused, c0596). The hovered index
        // `num2` was already latched above (C# `:128-131`), so the hover tick
        // below stays ungated.
        if hovered >= 0 && self.ui_left_press && !self.ignoring_mouse_interface() {
            let hit = hovered as usize;
            if let Some(&kind) = kinds.get(hit) {
                self.ui_left_press = false; // `:152` — `Main.mouseLeftRelease = false`
                self.mine_released = false; // `:148` — `LocalPlayer.releaseUseItem = false`
                match kind {
            // `OpenShop.Interact` (`NPCInteractions.cs:73-76`) → `Main.OpenShop`.
            ui::npc_chat::NpcChatInteraction::OpenShop(shop) => {
                if let Some(i) = self.talk_npc {
                    crate::world_sim::npcs::open_shop_for_npc(self, i, shop);
                }
            }
            // `TaxCollectorCollectTaxes.Interact` → `Main.NPCChatText_DoTaxCollector`.
            ui::npc_chat::NpcChatInteraction::TaxCollectorCollectTaxes => {
                if let Some(i) = self.talk_npc {
                    crate::world_sim::npcs::tax_collector_payout(self, i);
                }
            }
            // `NurseHeal.Interact` → `Main.NPCChatText_DoNurseHeal(GetNurseHealCost())`.
            ui::npc_chat::NpcChatInteraction::NurseHeal => {
                self.nurse_heal();
                crate::ui::npc_chat::do_npc_portrait_hop(self); // `:40177`
            }
            // `CloseChat.Interact` / `Main.CloseNPCChatOrSign`
            // (`NPCInteractions.cs:283-286`, `Main.cs:40680-40692`).
            ui::npc_chat::NpcChatInteraction::CloseChat => {
                crate::signs::close_sign(self, true); // `:40682`
                self.set_talk_npc(None); // `:40683`
                self.npc_chat_text.clear(); // `:40685`
                crate::chest::play_menu_sound(self, 11); // `:40688`
                self.npc_chat_last_hovered = -1;
            }
            // `OpenSign.Interact` (`NPCInteractions.cs:31-41`).
            ui::npc_chat::NpcChatInteraction::OpenSign => {
                if self.sign_editing() {
                    let text = self.sign_edit_text().to_string();
                    crate::signs::submit_sign_text(self, &text); // `:35`
                } else {
                    crate::signs::open_sign_keyboard(self); // `:39`
                }
            }
            // `StardewValleyBit.Interact` (`NPCInteractions.cs:97-102`).
            ui::npc_chat::NpcChatInteraction::StardewValleyBit => {
                crate::chest::play_menu_sound(self, 12);
                crate::dryad_stardew::dryad_do_stardew_valley_bit(self);
            }
            // `DryadPurification.Interact` (`NPCInteractions.cs:121-130`):
            // hop + sound 12, `Main.npcChatText = Lang.GetDryadWorldStatusDialog`,
            // achievement 27 (`PURIFY_ENTIRE_WORLD`) when entirely pure.
            ui::npc_chat::NpcChatInteraction::DryadPurification => {
                crate::ui::npc_chat::do_npc_portrait_hop(self);
                crate::chest::play_menu_sound(self, 12);
                let (text, pure) = crate::lang::dryad_world_status_dialog(
                    &self.world.name,
                    self.world.t_good,
                    self.world.t_evil,
                    self.world.t_blood,
                );
                self.npc_chat_text = text;
                if pure {
                    let _ = self.achievements.handle_special_event(27);
                }
            }
            // `AnglerQuest.Interact` → `Main.NPCChatText_DoAnglerQuest`.
            ui::npc_chat::NpcChatInteraction::AnglerQuest => {
                if let Some(i) = self.talk_npc {
                    crate::world_sim::npcs::angler_turn_in(self, i);
                }
            }
            // `PetAnimal.Interact` (`NPCInteractions.cs:165-168`):
            // `LocalPlayer.PetAnimal(Main.npc[LocalPlayer.talkNPC].GetPettingInfo(LocalPlayer))`.
            ui::npc_chat::NpcChatInteraction::PetAnimal => {
                if let Some(i) = self.talk_npc {
                    let cx = self.player.as_ref().map_or(0.0, |p| p.center().0);
                    let info = self
                        .npcs
                        .get(i)
                        .map(|n| crate::player_petting::get_petting_info(n, i as i32, cx));
                    if let (Some(info), Some(pl)) = (info, self.player.as_mut()) {
                        let _ = pl.pet_animal(&self.world, &self.npcs, info, None);
                    }
                }
            }
            // `OldManCurse.Interact` (`NPCInteractions.cs:187-198`): the chat
            // text clears; `NPC.SpawnSkeletron` / the 51 relay stay unported
            // (`npc.rs:30200`).
            ui::npc_chat::NpcChatInteraction::OldManCurse => {
                self.npc_chat_text.clear();
            }
            // `GuideTip.Interact` (`NPCInteractions.cs:213-218`): sound 12,
            // `Main.HelpText()` (the tutorial ladder is unported), hop.
            ui::npc_chat::NpcChatInteraction::GuideTip => {
                crate::chest::play_menu_sound(self, 12);
                crate::ui::npc_chat::do_npc_portrait_hop(self);
            }
            // `PartyGirlMusicSwap.Interact` → `Main.NPCChatText_PartyGirlSwapMusic`
            // (`Main.cs:41113-41120`): sound 12, `Main.rand.Next(1, 4)`.
            ui::npc_chat::NpcChatInteraction::PartyGirlMusicSwap => {
                crate::chest::play_menu_sound(self, 12);
                let num = self.rngs.global().next_range(1, 4);
                self.npc_chat_text =
                    crate::lang::text(&format!("PartyGirlSpecialText.Music{num}"));
                self.music.toggle_swap_music();
                crate::ui::npc_chat::do_npc_portrait_hop(self);
            }
            // `GuideReverseCrafting.Interact` (`Main.cs:41099-41111`).
            ui::npc_chat::NpcChatInteraction::GuideReverseCrafting => {
                self.inventory_open = true;
                self.npc_chat_text.clear();
                crate::chest::play_menu_sound(self, 12);
                // `Main.cs:41104`: `InGuideCraftMenu = true`; the modern grid
                // opens the panel quietly (`NewCraftingUI.Open(quiet: true)`).
                self.in_guide_craft_menu = true;
                // `Main.cs:42667`: opening the guide menu while the reforge
                // menu is up closes the reforge menu first (`dropItemCheck`
                // returns its slot item); InReforgeMenu is checked before
                // InGuideCraftMenu in DrawInventory (`:42650` vs `:42776`).
                if self.in_reforge_menu {
                    self.in_reforge_menu = false;
                    self.return_reforge_slot();
                }
                self.crafting_open = true; // `InGuideCraftMenu` + `NewCraftingUI.Open`
                // `NewCraftingUI.Open` (`NewCraftingUI.cs:893`) arms the
                // craft-click lock (`:43399`'s `flag3`).
                self.prevent_craft_click = true;
            }
            // `TinkererReforge.Interact` (`Main.cs:41090-41097`).
            ui::npc_chat::NpcChatInteraction::TinkererReforge => {
                self.inventory_open = true;
                self.npc_chat_text.clear();
                crate::chest::play_menu_sound(self, 12);
                self.in_reforge_menu = true;
            }
            // `StylistHairWindow.Interact` → `Main.OpenHairWindow`.
            ui::npc_chat::NpcChatInteraction::StylistHairWindow => {
                crate::hair_window::open(self);
            }
            // `DyeTraderRarePlant.Interact` → `Main.NPCChatText_DyeTraderRarePlant`.
            ui::npc_chat::NpcChatInteraction::DyeTraderRarePlant => {
                if let Some(i) = self.talk_npc {
                    crate::world_sim::npcs::dye_trader_turn_in(self, i);
                }
            }
            // `TavernkeepAdvice.Interact` (`Main.cs:41062-41068`): sound 12,
            // `HelpText` + `Lang.BartenderHelpText` (unported: the player's
            // `bartenderQuestLog` static has no port field), hop.
            ui::npc_chat::NpcChatInteraction::TavernkeepAdvice => {
                crate::chest::play_menu_sound(self, 12);
                crate::ui::npc_chat::do_npc_portrait_hop(self);
            }
            // `ReportHappiness.Interact` (`NPCInteractions.cs:305-311`):
            // `npcChatCornerItem = 0` (unported) + sound 12 +
            // `npcChatText = currentShoppingSettings.HappinessReport`
            // (the report REPLACES the chat line — the talk latch stays).
            ui::npc_chat::NpcChatInteraction::ReportHappiness => {
                crate::chest::play_menu_sound(self, 12);
                self.npc_chat_text = self.shopping_settings.happiness_report.clone();
                // `Main.DoNPCPortraitHop` (`:310`) — the hop counter resets.
                ui::npc_chat::do_npc_portrait_hop(self);
            }
            // `RequestHome.Interact` (`NPCInteractions.cs:328-369`).
            ui::npc_chat::NpcChatInteraction::RequestHome => {
                crate::chest::play_menu_sound(self, 12);
                ui::npc_chat::do_npc_portrait_hop(self);
                self.npc_chat_text = ui::npc_chat::request_home_text(&ctx);
            }
        }
        }
        }
        // `:157-161` — the hover-change tick runs AFTER the interaction loop
        // (no gamepad in the port, so `!UsingGamepad || num2 != -1` always
        // passes). A Close click resets `_lastHovered = -1` inside `Interact`
        // (`Close()`), so this tail compares -1 with the hovered row and plays
        // sound 12 in the same frame after sound 11 (c0591).
        if self.npc_chat_last_hovered != hovered {
            crate::chest::play_menu_sound(self, 12);
        }
        self.npc_chat_last_hovered = hovered;
    }

    /// `FillInfoForEntry(null)` (`UIBestiaryEntryInfoPage.cs:111-119`) empties
    /// the info list; `UIList.DrawSelf` then runs `Recalculate → UpdateScrollbar
    /// → SetView` every frame (`UIList.cs:177-184`, `:130-137`), and the empty
    /// list clamps `_viewPosition`/drag to 0 (`UIScrollbar.cs:72-78`). Mirror
    /// that clamp at every deselect arm.
    fn deselect_bestiary_entry(&mut self) {
        self.bestiary_selected = None;
        self.bestiary_ui.info_scroll = 0.0;
        self.bestiary_ui.info_scroll_drag = None;
    }

    /// The bestiary screen's left-click target under the pointer — the
    /// `UIElement` `UserInterface.HandleClick` resolves through
    /// `GetElementAt` (`UserInterface.cs:247-256`) and latches as
    /// `LastDown`; the release fires its `OnLeftClick` only while the pointer
    /// is still on it (c0597/c0598).
    fn bestiary_left_element_at(
        &self,
        screen: Vec2,
        mouse: Vec2,
    ) -> Option<ui::bestiary_screen::BestiaryClick> {
        use ui::bestiary_screen::{BestiaryClick, OptionsGrid};
        // Top strip (`uIElement2`, `UIBestiaryTest.cs:88-113`): the wrapped
        // search bar's cancel button is a child of the box panel and wins
        // over it; the magnifier and the box both carry `Click_SearchArea`
        // (`UIWrappedSearchBar.cs:107,136`).
        let bar = ui::bestiary_screen::search_bar_rect(screen);
        let (button, box_rect, cancel) = ui::bestiary_screen::search_pieces(bar);
        if crate::ui::in_rect(mouse, cancel) {
            return Some(BestiaryClick::SearchCancel);
        }
        if crate::ui::in_rect(mouse, box_rect) || crate::ui::in_rect(mouse, button) {
            return Some(BestiaryClick::SearchArea);
        }
        let (sort, filter) = ui::bestiary_screen::sort_filter_buttons_rects(screen);
        if crate::ui::in_rect(mouse, filter) {
            return Some(BestiaryClick::FilterButton);
        }
        if crate::ui::in_rect(mouse, sort) {
            return Some(BestiaryClick::SortButton);
        }
        // `AddBackAndForwardButtons` (`UIBestiaryTest.cs:222-239`): both page
        // buttons carry `MakeButtonGoByOffset`'s `OnLeftClick` (release).
        let (page_back, page_forward) = ui::bestiary_screen::page_buttons_rects(screen);
        if crate::ui::in_rect(mouse, page_back) {
            return Some(BestiaryClick::PageBack);
        }
        if crate::ui::in_rect(mouse, page_forward) {
            return Some(BestiaryClick::PageForward);
        }
        // The attached option grid is appended last to the bestiary space, so
        // it rides on top of the entry grid (`UIBestiaryTest.cs:405-419`).
        let options = self.bestiary_ui.options;
        if options != OptionsGrid::None {
            match options {
                OptionsGrid::Sorting => {
                    if let Some(step) = ui::bestiary_screen::sort_step_at(screen, mouse) {
                        return Some(BestiaryClick::SortOption(step));
                    }
                }
                OptionsGrid::Filtering => {
                    if let Some(i) = ui::bestiary_screen::filter_button_at(screen, mouse) {
                        return Some(if self.bestiary_ui.filter_available(i) {
                            BestiaryClick::FilterOption(i)
                        } else {
                            BestiaryClick::UnavailableFilter
                        });
                    }
                }
                OptionsGrid::None => {}
            }
            // Outside the container the target is the full-space grid panel
            // (`Click_CloseSortingGrid`/`Click_CloseFilteringGrid`,
            // `UIBestiaryTest.cs:422-456`); the container's own padding targets
            // the container, which carries no handler.
            if ui::bestiary_screen::options_panel_hit(screen, mouse, options) {
                return Some(BestiaryClick::CloseOptionsPanel);
            }
            return None;
        }
        // `UIBestiaryEntryGrid.FillBestiarySpaceWithEntries` (`:50-66`): the
        // card under the cursor, mapped through the page start + working set.
        if let Some(slot) = ui::bestiary::grid_slot_at(screen, mouse) {
            if let Some(entry) = self.bestiary_ui.entry_at_slot(slot) {
                return Some(BestiaryClick::Card(entry));
            }
        }
        None
    }

    /// The bestiary screen's right-click target: only the search box panel
    /// carries an `OnRightClick` handler (`SearchBox_OnRightClick`,
    /// `UIWrappedSearchBar.cs:137,231-238`); the inner bar ignores the mouse
    /// and the cancel button has no right handler, so its right click bubbles
    /// to the box panel (`UIElement.cs:492-502`).
    fn bestiary_right_element_at(
        &self,
        screen: Vec2,
        mouse: Vec2,
    ) -> Option<ui::bestiary_screen::BestiaryClick> {
        let bar = ui::bestiary_screen::search_bar_rect(screen);
        let (_button, box_rect, _cancel) = ui::bestiary_screen::search_pieces(bar);
        if crate::ui::in_rect(mouse, box_rect) {
            Some(ui::bestiary_screen::BestiaryClick::SearchBox)
        } else {
            None
        }
    }

    /// One `UserInterface.HandleClick` pass over the open bestiary's controls
    /// (`UserInterface.cs:234-259`, c0597/c0598): the press latches the
    /// element under the pointer (`LastDown` -> `click_left`/`click_right`);
    /// `OnLeftMouseDown` handlers (the Back panel `UIBestiaryTest.cs:380`,
    /// the option buttons' `GroupOptionButton.LeftMouseDown:253-257` sound 12,
    /// the info scrollbar's `UIScrollbar.LeftMouseDown`) run on the press; the
    /// `OnLeftClick`/`OnRightClick` arms run on the RELEASE and only while the
    /// pointer still rides the latched element (`lastDown.ContainsPoint`).
    fn bestiary_buttons_click_pass(&mut self, screen: Vec2, mouse: Vec2, left: bool, right: bool) {
        use ui::bestiary_screen::BestiaryClick;
        // `UserInterface.Update` (`:200-222`): with
        // `PlayerInput.IgnoreMouseInterface` there is no hovered element and
        // HandleClick sees the masked button — the captured LastDown drops.
        if self.ignoring_mouse_interface() {
            self.bestiary_ui.click_left = None;
            self.bestiary_ui.click_right = None;
            return;
        }
        // Press edges (`isDown && !WasDown`, `:236-246`).
        if left {
            if self.bestiary_info_scrollbar_press(screen, mouse) {
                // `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:126-143`): the
                // info-page bar grabs/jumps; no click target.
                self.bestiary_ui.click_left = None;
                self.ui_left_press = false;
            } else if ui::bestiary::back_hit(screen, mouse) {
                // `MakeExitButton`'s `OnLeftMouseDown += Click_GoBack`
                // (`UIBestiaryTest.cs:380,385-396`): sound 11, then
                // `IngameFancyUI.Close(quiet: true)` — the non-quiet state
                // flag (`:169-184`) re-opens the inventory in world.
                self.audio.play_menu("Menu_Close");
                self.bestiary_open = false;
                if self.menu.is_none() && self.front.is_none() {
                    self.inventory_open = true; // `IngameFancyUI.cs:181-184`
                }
                self.bestiary_ui.click_left = None;
                self.ui_left_press = false;
            } else {
                let hit = self.bestiary_left_element_at(screen, mouse);
                self.bestiary_ui.click_left = hit;
                // A hit on the option grid's container padding is still the
                // grid's press (swallowed, no handler) — consume it so the
                // closed-screen arms never see it.
                if hit.is_some()
                    || ui::bestiary_screen::options_container_hit(
                        screen,
                        mouse,
                        self.bestiary_ui.options,
                    )
                {
                    self.ui_left_press = false;
                }
                // `GroupOptionButton.LeftMouseDown` (`:253-257`) plays sound
                // 12 on every option-button press — the unavailable `-2`
                // filters included (c0600/c0601); they carry no `OnLeftClick`.
                if matches!(
                    hit,
                    Some(
                        BestiaryClick::SortOption(_)
                            | BestiaryClick::FilterOption(_)
                            | BestiaryClick::UnavailableFilter
                    )
                ) {
                    self.audio.play_menu("Menu_Tick");
                }
            }
        }
        if right {
            let hit = self.bestiary_right_element_at(screen, mouse);
            self.bestiary_ui.click_right = hit;
            if hit.is_some() {
                self.ui_right_press = false;
            }
        }
        // Release edges (`!isDown && WasDown && LastDown != null`, `:247-257`):
        // `ClickEvent` only while the pointer is still over the latched
        // element (`lastDown.ContainsPoint`); `LastDown` clears either way.
        if self.ui_left_release {
            if let Some(el) = self.bestiary_ui.click_left.take() {
                if self.bestiary_left_element_at(screen, mouse) == Some(el) {
                    self.bestiary_left_click(screen, el);
                }
            }
        }
        if self.ui_right_release {
            if let Some(el) = self.bestiary_ui.click_right.take() {
                if self.bestiary_right_element_at(screen, mouse) == Some(el) {
                    self.bestiary_right_click(screen, el);
                }
            }
        }
    }

    /// The bestiary's `OnLeftClick` arms (released over the latched element).
    fn bestiary_left_click(&mut self, screen: Vec2, el: ui::bestiary_screen::BestiaryClick) {
        use ui::bestiary_screen::BestiaryClick;
        match el {
            // `Click_SearchArea` (`UIWrappedSearchBar.cs:223-229`): the
            // magnifier and the box panel (target parent != the box) toggle
            // text input; no sound.
            BestiaryClick::SearchArea => {
                let _ = self.bestiary_ui.search.search_area_click(false);
            }
            // `searchCancelButton_OnClick` (`:154-165`): contents -> forced
            // clear + sound 11 (+ `OnContentsChanged` rebuild), empty ->
            // sound 12.
            BestiaryClick::SearchCancel => {
                let (elem_rect, text_x) = self.bestiary_search_geom();
                let sound = {
                    let renderer = self.renderer.as_ref();
                    let lookups = &self.lookups;
                    let bar = &mut self.bestiary_ui.search;
                    bar.cancel_click_trimmed(elem_rect, text_x, 0, |t| {
                        Self::bestiary_search_measure(renderer, lookups, t)
                    })
                };
                self.audio.play_menu(if sound == 11 {
                    "Menu_Close"
                } else {
                    "Menu_Tick"
                });
                if sound == 11 {
                    let contents = self.bestiary_ui.search.search_string.clone();
                    self.bestiary_ui
                        .on_search_changed(&contents, &self.bestiary, screen);
                    self.deselect_bestiary_entry();
                }
            }
            // `OpenOrCloseSortingOptions` (`UIBestiaryTest.cs:398-408`): the
            // closing arm runs `UpdateBestiaryContents` -> FillBestiarySpace
            // -> DeselectEntryButton.
            BestiaryClick::SortButton => {
                let closing =
                    self.bestiary_ui.options == ui::bestiary_screen::OptionsGrid::Sorting;
                self.bestiary_ui.toggle_sorting(&self.bestiary, screen);
                if closing {
                    self.deselect_bestiary_entry();
                }
            }
            // `OpenOrCloseFilteringGrid` (`:410-416`), same close arm.
            BestiaryClick::FilterButton => {
                let closing =
                    self.bestiary_ui.options == ui::bestiary_screen::OptionsGrid::Filtering;
                self.bestiary_ui.toggle_filtering(&self.bestiary, screen);
                if closing {
                    self.deselect_bestiary_entry();
                }
            }
            // `OffsetLibraryByPages` -> `OffsetLibrary` -> the GRID's
            // `FillBestiarySpaceWithEntries` (`UIBestiaryEntryGrid.cs:97-116`,
            // `:37-71`): it only rebuilds the card buttons and never calls
            // `DeselectEntryButton` (that lives in
            // `UIBestiaryTest.FillBestiarySpaceWithEntries`, `UIBestiaryTest.cs:338-346`),
            // so a page turn keeps the selected entry and the info-page scroll.
            BestiaryClick::PageBack => {
                self.bestiary_ui.page(-1, screen);
            }
            BestiaryClick::PageForward => {
                self.bestiary_ui.page(1, screen);
            }
            // `Click_CloseSortingGrid`/`Click_CloseFilteringGrid`
            // (`UIBestiaryTest.cs:422-456`): the grid's own panel closes it.
            BestiaryClick::CloseOptionsPanel => {
                self.bestiary_ui
                    .close_options_on_panel_click(&self.bestiary, screen);
                self.deselect_bestiary_entry();
            }
            // `Click_SelectEntryButton`/`SelectEntryButton` (`:477-494`):
            // `DeselectEntryButton` (empty list -> the clamped scroll 0) then
            // the clicked card's info page.
            BestiaryClick::Card(entry) => {
                self.deselect_bestiary_entry();
                self.bestiary_selected = Some(entry);
            }
            // `UIBestiarySortingOptionsGrid.ClickOption` (`:89-115`).
            BestiaryClick::SortOption(step) => {
                self.bestiary_ui
                    .click_sort_option(step as i32, &self.bestiary, screen);
                self.deselect_bestiary_entry();
            }
            // `UIBestiaryFilteringOptionsGrid.ClickOption` (`:226-235`).
            BestiaryClick::FilterOption(i) => {
                self.bestiary_ui
                    .click_filter_option(i, &self.bestiary, screen);
                self.deselect_bestiary_entry();
            }
            // The `-2` cell ticked on the press and carries no `OnLeftClick`
            // (`UIBestiaryFilteringOptionsGrid.cs:119-147`).
            BestiaryClick::UnavailableFilter => {}
            // The box's right-click id never arrives on a left click.
            BestiaryClick::SearchBox => {}
        }
    }

    /// The bestiary's `OnRightClick` arm: `SearchBox_OnRightClick`
    /// (`UIWrappedSearchBar.cs:231-238`) — forced clear then start input if
    /// idle. Returns nothing; the clear re-runs `UpdateBestiaryContents`.
    fn bestiary_right_click(&mut self, screen: Vec2, el: ui::bestiary_screen::BestiaryClick) {
        if el != ui::bestiary_screen::BestiaryClick::SearchBox {
            return;
        }
        let (elem_rect, text_x) = self.bestiary_search_geom();
        let _ = {
            let renderer = self.renderer.as_ref();
            let lookups = &self.lookups;
            let bar = &mut self.bestiary_ui.search;
            bar.right_click_trimmed(elem_rect, text_x, 0, |t| {
                Self::bestiary_search_measure(renderer, lookups, t)
            })
        };
        let contents = self.bestiary_ui.search.search_string.clone();
        self.bestiary_ui
            .on_search_changed(&contents, &self.bestiary, screen);
        self.deselect_bestiary_entry();
    }

    /// Any in-game fancy overlay (`IngameFancyUI`: bestiary, achievements,
    /// emote wheel, debug commands/loadouts) is open. C#
    /// `DrawInterface_12_IngameFancyUI` returns false for every such state
    /// (`IngameFancyUI.cs:190-229`), so the layer loop stops there and the
    /// layers after it (27 Inventory, 29 Settings Button, 30 Hotbar —
    /// `Main.cs:46003-46027`) never run (c0612/c0618).
    pub(crate) fn fancy_overlay_open(&self) -> bool {
        self.bestiary_open
            || self.achievements_open
            || self.emotes.menu_open
            || self.debug_commands_open
            || self.debug_loadouts_open
    }

    /// The bestiary screen's clicks: the inventory button that opens it
    /// (`Main.cs:42455-42462` — `SetTalkNPC(-1)`/`npcChatCornerItem = 0` have
    /// no port counterpart), then the screen's controls while it is open —
    /// the Back panel, the page buttons, the sort/filter toggles + their
    /// option grids, the search bar and the grid cards
    /// (`UIBestiaryTest.cs:381-495`). Consumes the press on every hit.
    pub(crate) fn handle_bestiary_clicks(&mut self) {
        let left = self.ui_left_press;
        let right = self.ui_right_press;
        if self.bestiary_open {
            let (sw, sh) = self.hud_screen_size();
            let screen = Vec2::new(sw, sh);
            let mouse = self.hud_pointer();
            let bar = ui::bestiary_screen::search_bar_rect(screen);
            let (button, box_rect, cancel) = ui::bestiary_screen::search_pieces(bar);
            // `UIWrappedSearchBar.Update` (`:240-247`): while writing, a HELD
            // left/right button with no bar child hovered ends the input latch
            // — `Main.mouseLeft || Main.mouseRight` every frame, not the
            // press edge (c0599).
            let any_child = crate::ui::in_rect(mouse, button)
                || crate::ui::in_rect(mouse, box_rect)
                || crate::ui::in_rect(mouse, cancel);
            self.bestiary_ui
                .search
                .update_outside_click(self.mine_down, self.place_down, any_child);
            // `UserInterface.HandleClick` (`UserInterface.cs:232-258`): the
            // press latches `LastDown`; the release fires the element's
            // `OnLeftClick`/`OnRightClick` only while the pointer is still
            // over it (c0597/c0598). The Back panel's `OnLeftMouseDown`
            // (`UIBestiaryTest.cs:380`) and the scrollbar's `LeftMouseDown`
            // still act on the press.
            self.bestiary_buttons_click_pass(screen, mouse, left, right);
            return;
        }

        if !left {
            // The closed-screen arms below are left-click only. While a fancy
            // overlay is open the right press is still swallowed:
            // `DrawInterface_12_IngameFancyUI` returns false for every
            // `IngameFancyUI` state (`IngameFancyUI.cs:190-229`), so the layer
            // loop never reaches the chest/inventory/hotbar handlers
            // (`Main.cs:46003-46027`; c0618).
            if right && self.fancy_overlay_open() {
                self.ui_right_press = false;
            }
            return; // the closed-screen arms below are left-click only
        }
        // The inventory button (`DrawBestiaryIcon`'s click arm): open the
        // bestiary, close the inventory (`IngameFancyUI.OpenUIState`).
        // K1-1: the hover/click rect follows `Main.ChestOrShopUIVisible` and
        // `Main.editChest` (`Main.cs:42434-42444`), so it moves out of the
        // chest/shop panel's way before this earlier handler runs.
        let chest_or_shop_ui = ui::inventory::chest_or_shop_ui_visible(
            self.open_container(),
            self.shop_npc.is_some(),
            self.crafting_open,
        );
        let edit_chest = self.chest_editing();
        if self.inventory_open
            && ui::bestiary::button_hit(self.hud_pointer(), chest_or_shop_ui, edit_chest)
            && !local_player_has_pending_inventory_actions(self)
        {
            // `SoundEngine.PlaySound(12)` (`Main.cs:42458`), before
            // `IngameFancyUI.OpenUIState` (`:42459`, which clears the chat
            // (`:72` -> `:53-57`), runs `CloseAll` and closes the inventory).
            self.audio.play_menu("Menu_Tick");
            // `IngameFancyUI.OpenUIState` -> `ClearChat` (`IngameFancyUI.cs:53-57`)
            // + `IngameUIWindows.CloseAll(quiet: true)` (`:69-79`), plus the
            // button's `SetTalkNPC(-1)`/`npcChatText = ""`
            // (`Main.cs:42454-42456`) — the port's talk/text state is real.
            self.close_all_ingame_windows();
            self.inventory_open = false;
            self.bestiary_open = true;
            self.deselect_bestiary_entry();
            // `OnOpenPage` (`UIBestiaryTest.cs:63-66`): the open rebuilds
            // the working set.
            let (sw, sh) = self.hud_screen_size();
            // K6-13r: `Main.expertMode` (`Main.cs:2899`) is the difficulty
            // ladder (`:2901-2926`), not the raw `GameMode` — read the shared
            // `App::expert_mode()` so the creative override and the For-the-
            // Worthy bump (`getGoodWorld`) are included.
            self.bestiary_ui.expert = self.expert_mode();
            self.bestiary_ui.difficulty = self.world_difficulty();
            self.bestiary_ui.crimson = self.world.crimson;
            self.sync_bestiary_ui_flags();
            self.bestiary_ui.on_open(&self.bestiary, Vec2::new(sw, sh));
            self.ui_left_press = false;
            return;
        }
        // `Main.DrawSettingButton`'s click arm (`Main.cs:45532-45580`,
        // BUG-11): the Settings button opens (and, while the window is open,
        // closes) the in-game options window — `IngameOptions.Open` /
        // `Close` (`IngameOptions.cs:56`/`:84`).
        if self.ingame_options.open {
            let (sw, sh) = self.hud_screen_size();
            let screen = Vec2::new(sw, sh);
            if ui::ingame_options::click(self, screen, self.hud_pointer()) {
                self.ui_left_press = false;
                // HUD #26 — `IngameOptions.Close` (`IngameOptions.cs:89-101`)
                // sets `Main.playerInventory = true` (`:98`) unconditionally,
                // so closing the panel brings the inventory/equipment UI back.
                // The hand-off rows (`IngameFancyUI.OpenAchievements` →
                // `IngameUIWindows.CloseAll`) end with the inventory closed
                // (`IngameUIWindows.cs:58-60`), so mirror that arm too. Clicks
                // that keep the window open (categories, rows, keybinds) leave
                // `playerInventory` untouched.
                if !self.ingame_options.open {
                    self.inventory_open = !self.achievements_open;
                    // `IngameOptions.Close`'s `Main.SaveSettings()`
                    // (`IngameOptions.cs:109`) runs ONCE per close, inside
                    // `ui::ingame_options::click` (every close arm persists
                    // there, `ui/ingame_options.rs`) — c0611: no second save.
                }
                return;
            }
        } else if (self.inventory_open || self.player.as_ref().is_some_and(|p| p.dead))
            && !self.mouse_interface_now()
            // c0612 — an active `IngameFancyUI` overlay (bestiary already
            // returned above; achievements / emote wheel / debug) makes
            // `DrawInterface_12_IngameFancyUI` return false
            // (`IngameFancyUI.cs:190-229`), so the layer loop never reaches
            // `DrawInterface_29_SettingsButton` (`Main.cs:46013-46017`).
            && !self.fancy_overlay_open()
            && self.ingame_options.button_layout.hit(self.hud_pointer())
        {
            // `IngameOptions.Open` (`IngameOptions.cs:56-82`): close the chat,
            // clear `Main.chatText`, drop `Main.playerInventory`, then
            // `PlaySound(10)` and reset the page/scales/hovers.
            // `:71`'s `Main.editChest = false` has no port statement: the
            // port's editChest is the chest-rename front screen
            // (`App::chest_editing`, `app/mod.rs:4919`), which owns input — it
            // cannot be up while this inventory-button arm runs, so there is
            // no latch to clear (the `:75-92` scale/hover reset is in
            // `IngameOptions::open`).
            self.chat.open = false;
            self.chat.text.clear();
            // `IngameOptions.Open` calls `Main.ClosePlayerChat()` (`:68`):
            // reset the hook/throw release latches too (`Main.cs:18575-18576`).
            if let Some(p) = self.player.as_mut() {
                p.release_hook = false;
                p.release_throw = false;
            }
            self.npc_chat_text.clear();
            self.inventory_open = false;
            self.ingame_options.open();
            // `DrawSettingButton`'s press arm (`Main.cs:46831-46836`): the
            // button's own state restarts shrunken and un-hovered
            // (`scale = 0.8f`, `mouseOver = false`) so the next hover tick
            // replays. The shared `open()` predates the stateful Settings
            // button, so the pair is reset here.
            self.ingame_options.button_scale = ui::ingame_options::BUTTON_SCALE_MIN;
            self.ingame_options.button_mouse_over = false;
            self.audio.play_menu("Menu_Open");
            self.ui_left_press = false;
            return;
        }
        // `DrawEmoteBubblesButton`'s click arm (`Main.cs:42400-42405`):
        // open the emotes wheel.
        if self.inventory_open
            && ui::bestiary::emote_button_hit(self.hud_pointer(), chest_or_shop_ui, edit_chest)
            // `!LocalPlayerHasPendingInventoryActions()` (`Main.cs:43526`,
            // c0613/c0614): an armed banner-claim fake cursor blocks the press.
            && !local_player_has_pending_inventory_actions(self)
        {
            // `SoundEngine.PlaySound(12)` (`Main.cs:42403`), before
            // `IngameFancyUI.OpenUIState(new UIEmotesMenu())` (`:42404`,
            // which clears the chat and closes the inventory). The button arm
            // also runs `SetTalkNPC(-1)`/`npcChatText = ""`
            // (`Main.cs:42399-42401`).
            self.audio.play_menu("Menu_Tick");
            self.close_all_ingame_windows();
            self.inventory_open = false;
            // `UIEmotesMenu.OnActivate` rebuilds the page from the CURRENT
            // downed flags (`InitializePage`'s seven `TryAddingList` calls,
            // `UIEmotesMenu.cs:90-97`), so the wheel opens with its scroll
            // at 0 and the gated Critters/Bosses tails fresh (W4-g54).
            let gates = crate::emotes::EmoteGates::from_world(&self.world);
            self.emotes.open_with(&gates);
            self.ui_left_press = false;
            return;
        }
        // The wheel: a pick fires `MakeLocalPlayerEmote` (`EmoteBubble.cs:278-292`)
        // and closes (`EmoteButton.LeftClick`, `:90-95`); the Back panel just
        // closes (`UIEmotesMenu.GoBackClick`, `:305-309`).
        if self.emotes.menu_open {
            let (sw, sh) = self.hud_screen_size();
            let screen = Vec2::new(sw, sh);
            let panel = ui::emotes::panel_rect(screen, true);
            // The scrollbar first (`UIScrollbar.LeftMouseDown`,
            // `UIScrollbar.cs:126-143`): a press on the handle latches the
            // drag, a press on the track jumps the view to centre the
            // handle under the pointer.
            if ui::emotes::scrollbar_attaches(&self.emotes.groups, &panel) {
                let sb = ui::emotes::scrollbar_rect(&panel);
                let list = ui::emotes::list_rect(&panel, true);
                let content = ui::emotes::list_content_height(&self.emotes.groups);
                let handle = crate::ui::panel::scrollbar_handle_at(
                    sb,
                    list[3],
                    content,
                    self.emotes.scroll,
                );
                let m = self.hud_pointer();
                // XNA `Rectangle.Contains` (`UIScrollbar.cs:130-137` on the
                // `evt.Target == this` hit from `UIElement.ContainsPoint`,
                // `UIElement.cs:360-363`): int-truncated, half-open on the
                // right/bottom edges — the shared `in_rect` (c0615).
                if crate::ui::in_rect(m, sb) {
                    let max = ui::emotes::max_scroll(&self.emotes.groups, &list);
                    if crate::ui::in_rect(m, handle) {
                        // `_dragYOffset = mouseY - handle.Y` (`:131-135`).
                        self.emote_scroll_drag = Some(m.y - handle[1]);
                        // `_isDragging = true` (`:135`): the handle draws at
                        // 1.0 (`:123`) through the synced `EmoteSystem` flag.
                        self.emotes.scroll_dragging = true;
                    } else {
                        let value = crate::ui::panel::scrollbar_jump_value(
                            sb,
                            list[3],
                            content,
                            handle[3],
                            m.y,
                        );
                        self.emotes.scroll_to(value, max);
                    }
                    self.ui_left_press = false;
                    return;
                }
            }
            if let Some(id) =
                ui::emotes::card_at(screen, self.hud_pointer(), &self.emotes.groups, self.emotes.scroll)
            {
                // `MakeLocalPlayerEmote`'s dead gate (`:280`):
                // `Main.netMode == 2 || !Main.LocalPlayer.dead` — the port's
                // single-player arm silences a dead player.
                let dead = self.player.as_ref().is_some_and(|p| p.dead);
                if !dead {
                    // `EmoteBubble.cs:118-121`: a CLIENT sends `120` and
                    // creates NO local bubble (the host relays it back); the
                    // old path spawned a local-only bubble (F3).
                    if self.is_client() {
                        if let NetRole::Client(client) = &self.net {
                            client.send(&crate::net::C2s::Emoji(crate::net::Emoji {
                                player_id: self.local_id as u8,
                                emote_id: id as u8,
                            }));
                        }
                    } else {
                        self.emotes.new_bubble(id);
                        // `CheckForNPCsToReactToEmoteBubble(emoteId,
                        // Main.LocalPlayer)` (`EmoteBubble.cs:229-230`).
                        check_local_npcs_react_to_emote(self);
                    }
                }
                // `IngameFancyUI.Close` (`:162-188`): the emotes arm keeps
                // the inventory closed (`flag` stays false for `UIEmotesMenu`)
                // but still plays sound 11 (`:165-168`).
                self.audio.play_menu("Menu_Close");
                self.emotes.close();
                self.ui_left_press = false;
                return;
            }
            // The wheel's OWN Back (`UIEmotesMenu.cs:78-87`, `Top(-45)`),
            // not the bestiary's panel it used to borrow (`Top(-25)` on a
            // different container) — the same BUG-18 mis-box the draw side
            // fixed and the click side kept.
            if ui::emotes::back_hit(&panel, self.hud_pointer()) {
                self.audio.play_menu("Menu_Close"); // `IngameFancyUI.Close` sound 11
                self.emotes.close();
                self.ui_left_press = false;
            }
            // c0618/c0619 — a press that misses every wheel element is
            // swallowed too: the open `UIEmotesMenu` is an `IngameFancyUI`
            // state whose `DrawInterface_12_IngameFancyUI` returns false
            // (`IngameFancyUI.cs:190-229`), so the layer loop never reaches
            // the inventory/hotbar handlers (`Main.cs:46003-46027`) — the
            // miss must not select the closed hotbar slot under the pointer.
            self.ui_left_press = false;
        }
    }

    /// `UIDebugCommandsList`'s clicks (W4-d85 row 7): the Back panel closes
    /// (`GoBackClick` → `IngameFancyUI.Close`, `UIDebugCommandsList.cs:122-125`),
    /// a row seeds the chat (`UIDebugCommandItem.LeftClick`, `:106-112`), the
    /// search box opens the keyboard (`Click_SearchArea` — the port's
    /// documented stand-in for the inline `UISearchBar` typing). Consumes
    /// the press while the overlay is open.
    pub(crate) fn handle_debug_commands_clicks(&mut self) {
        if !self.debug_commands_open || (!self.ui_left_press && !self.ui_right_press) {
            return;
        }
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        if self.ui_right_press {
            // `SearchBox_OnRightClick` (`UIWrappedSearchBar.cs:231-238`): the
            // box panel's right click clears the query (forced `SetContents`
            // -> list rebuild + view clamp) and starts text input when idle
            // (`ToggleTakingText` — the port's keyboard request). No sound.
            if ui::debug_commands::search_box_hit(screen, self.hud_pointer()) {
                self.debug_commands_search.clear();
                let rows = ui::debug_commands::visible_commands(&self.debug_commands_search);
                self.debug_commands_scroll = ui::debug_commands::clamp_view(
                    self.debug_commands_scroll,
                    rows.len(),
                    screen,
                );
                self.open_keyboard_with_tail(
                    ui::keyboard::Request {
                        label: crate::lang::text("UI.PlayerNameSlot"),
                        initial: String::new(),
                        allow_empty: true,
                        max_length: 50,
                        context: ui::keyboard::Context::Text,
                    },
                    None,
                    crate::app::flow::KeyboardTail::DebugCommandSearch,
                );
            }
            // The open overlay is an `IngameFancyUI` state: its layer stops
            // the interface (`IngameFancyUI.cs:190-229`), so the press never
            // reaches the chest/inventory handlers wherever it landed.
            self.ui_right_press = false;
            return;
        }
        if !self.ui_left_press {
            return;
        }
        let rows = ui::debug_commands::visible_commands(&self.debug_commands_search);
        let click = ui::debug_commands::click_at(
            screen,
            self.hud_pointer(),
            self.debug_commands_scroll,
            &rows,
        );
        match click {
            ui::debug_commands::Click::Back => {
                self.close_debug_commands();
            }
            ui::debug_commands::Click::Search => {
                // `Click_SearchArea` -> `ToggleTakingText` (`UISearchBar.cs:
                // 169-188`) plays no sound; sound 12 is the magnifier's hover
                // edge only (`UIImageButton.MouseOver`, `UIImageButton.cs:58-62`).
                self.open_keyboard_with_tail(
                    ui::keyboard::Request {
                        label: crate::lang::text("UI.PlayerNameSlot"),
                        initial: self.debug_commands_search.clone(),
                        allow_empty: true,
                        max_length: 50,
                        context: ui::keyboard::Context::Text,
                    },
                    None,
                    crate::app::flow::KeyboardTail::DebugCommandSearch,
                );
            }
            ui::debug_commands::Click::SearchCancel => {
                // `searchCancelButton_OnClick` (`:153-164`): contents clear
                // with sound 11, an empty box just ticks 12. `HasContents`
                // (`UISearchBar.cs:23`) is `!IsNullOrWhiteSpace`, so a
                // whitespace-only query counts as empty: `SetContents` is not
                // called and the text stays.
                if self.debug_commands_search.trim().is_empty() {
                    self.audio.play_menu("Menu_Tick");
                } else {
                    self.debug_commands_search.clear();
                    // a13-click-03-3: `UIList.Clear` (`UIList.cs:97-101`) never
                    // touches the scrollbar — keep the view and clamp it to the
                    // new content (`UIScrollbar.SetView`, `:72-78`).
                    let rows = ui::debug_commands::visible_commands(&self.debug_commands_search);
                    self.debug_commands_scroll = ui::debug_commands::clamp_view(
                        self.debug_commands_scroll,
                        rows.len(),
                        screen,
                    );
                    self.audio.play_menu("Menu_Close");
                }
            }
            ui::debug_commands::Click::Scrollbar { pos, drag } => {
                // `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:127-143`): the
                // track press jumps the view; the handle press latches the
                // drag offset (`_dragYOffset = mouseY - handle.Y`, `:134-135`).
                self.debug_commands_scroll = pos;
                self.debug_commands_scroll_drag = drag;
            }
            ui::debug_commands::Click::Row(i) => {
                // `LeftClick` (`UIDebugCommandItem.cs:106-112`): close, open
                // the chat with `"/name "`, and the yellow notice.
                let name = ui::debug_commands::COMMANDS[i].name.to_lowercase();
                self.close_debug_commands();
                self.chat.open = true;
                self.chat.text = ui::debug_items::command_chat_seed(&name);
                self.chat.new_text(
                    format!("Chat has been set to \"{}\"", self.chat.text),
                    [255, 255, 0],
                );
            }
            ui::debug_commands::Click::None => {}
        }
        self.ui_left_press = false;
    }
    /// The bestiary info page's wheel scroll (`UIBestiaryTest.ScrollWheel`,
    /// `UIBestiaryTest.cs:846-850` → `UIBestiaryEntryInfoPage.UpdateScrollbar`,
    /// `:59-65`): `ViewPosition -= scrollWheelValue`, clamped by the
    /// scrollbar's `SetView` (`UIScrollbar.cs:72-78`). `delta` is in notches
    /// (positive = wheel up); one notch is `WHEEL_STEP` px, the shared
    /// `char_select` convention. W4-e23 remainder (the scrollbar thumb).
    pub(crate) fn scroll_bestiary_info(&mut self, delta: f32) {
        if !self.bestiary_open {
            return;
        }
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let content_h = self.bestiary_info_content_height(screen);
        let page = ui::bestiary::info_page_rect(&ui::bestiary::panel_rect(screen));
        let view_h = ui::bestiary::info_page_view_height(page);
        let wheel = delta * ui::char_select::WHEEL_STEP;
        // The page's `_list` is a `UIList` sharing the same `_scrollbar`
        // (`UIBestiaryEntryInfoPage.cs:47-54`): a wheel over the list targets
        // the inner list (`UIInnerList.ContainsPoint => true`, `UIList.cs:16-19`),
        // `UIList.ScrollWheel` subtracts once (`UIList.cs:109-116`) and the
        // bubble reaches `UIBestiaryTest.ScrollWheel` -> `UpdateScrollbar`
        // (`UIBestiaryTest.cs:850-854`), subtracting a second time (240 px per
        // notch). Over the bar/grid/header only the state handler runs.
        let page_bar = ui::bestiary::info_page_scrollbar_rect(page, 20.0);
        let pointer = self.hud_pointer();
        let passes = if crate::ui::in_rect(pointer, page)
            && !crate::ui::in_rect(pointer, page_bar)
        {
            2
        } else {
            1
        };
        let mut pos = self.bestiary_ui.info_scroll;
        for _ in 0..passes {
            let moved = ui::bestiary::info_page_scroll(pos, wheel);
            let (_, clamped) = ui::bestiary::info_page_set_view(view_h, content_h, moved);
            pos = clamped;
        }
        self.bestiary_ui.info_scroll = pos;
    }

    /// `IngameUIWindows.CloseAll(quiet: true)` (`IngameUIWindows.cs:10-70`):
    /// every in-game fancy-UI open (`IngameFancyUI.OpenUIState`) first closes
    /// the live windows behind the overlay — the fullscreen map, building mode
    /// (unmodeled), ingame options, the active fancy UI, CaptureManager, NPC
    /// chat/talk, sign, hair/clothes window (clothes unmodeled), the tile
    /// entity anchor, chest/shop/creative menu/crafting and the inventory.
    fn close_all_ingame_windows(&mut self) {
        self.chat.open = false; // `Main.ClosePlayerChat`
        self.chat.text.clear(); // `Main.chatText = ""`
        // `Main.ClosePlayerChat` (`Main.cs:18575-18576`): release latches.
        if let Some(p) = self.player.as_mut() {
            p.release_hook = false;
            p.release_throw = false;
        }
        // `Main.mapFullscreen = false` (`:12-19`).
        if let Some(m) = self.map.as_mut() {
            if m.open {
                m.set_open(false);
            }
        }
        // `PlayerInput.InBuildingMode` (`:20-23`): no building mode in the port.
        // `Main.ingameOptionsWindow` → `IngameOptions.Close(quiet)` (`:24-27`).
        if self.ingame_options.open {
            self.ingame_options.close();
        }
        // `Main.inFancyUI` → `IngameFancyUI.Close(quiet)` (`:28-31`): the
        // port's fancy overlays.
        if self.bestiary_open {
            self.bestiary_open = false;
        }
        if self.emotes.menu_open {
            self.emotes.close();
        }
        if self.achievements_open {
            self.achievements_open = false;
            self.achievements_scroll_drag = None;
        }
        if self.debug_commands_open {
            self.debug_commands_open = false;
            self.debug_commands_search.clear();
            self.debug_commands_scroll = 0.0;
            self.debug_commands_scroll_drag = None;
            self.debug_commands_back_sounded = false;
            self.debug_commands_back_faded = false;
            self.debug_commands_handle_hover = false;
            self.debug_commands_search_button_hover = false;
            self.debug_commands_cancel_hover = false;
        }
        if self.debug_loadouts_open {
            self.debug_loadouts_open = false;
            self.debug_loadouts.clear();
            self.debug_loadouts_search.clear();
            self.debug_loadouts_scroll = 0.0;
            self.debug_loadouts_scroll_drag = None;
            self.debug_loadouts_back_sounded = false;
            self.debug_loadouts_handle_hover = false;
            self.debug_loadouts_search_button_hover = false;
            self.debug_loadouts_cancel_hover = false;
        }
        // `CaptureManager.Instance.Active = false` (`:32`).
        if let Some(cue) = self.capture.set_active(false) {
            self.audio.play_menu(cue);
        }
        // `talkNPC >= 0` (`:33-42`): `npcChatCornerItem = 0` has no port field.
        self.set_talk_npc(None); // `SetTalkNPC(-1)`
        self.npc_chat_text.clear(); // `Main.npcChatText = ""`
        crate::signs::close_sign(self, true); // `CloseSign(quiet)`
        crate::hair_window::cancel(self, true); // `CancelHairWindow(quiet)`
        // `Main.CancelClothesWindow(quiet)` (`:45`): no clothes window in the port.
        // `tileEntityAnchor.InUse` → `Clear()` (`:46-49`).
        self.net_te_anchors.remove(&(self.local_id as u8));
        if let Some(p) = self.player.as_mut() {
            p.chest = crate::bank::CHEST_CLOSED; // `LocalPlayer.chest = -1`
        }
        self.inventory_open = false; // `Main.playerInventory = false` (`:58-65`)
        self.shop_npc = None; // `SetNPCShopIndex(0)` (`:66`)
        self.journey_close_menu(); // `Main.CreativeMenu.CloseMenu()` (`:67`)
        self.crafting_open = false; // `NewCraftingUI.Close(quiet: true)` (`:68`)
        // `CraftingUI.ClearHacks()` (`:69`): no crafting hacks state in the port.
    }

    /// `IngameFancyUI.Close` for the debug commands overlay: a fresh
    /// `UIDebugCommandsList` builds on the next open, so the search and
    /// scroll reset here (the ctor's `BuildPage`, `:21-24`).
    pub(crate) fn close_debug_commands(&mut self) {
        self.debug_commands_open = false;
        self.debug_commands_search.clear();
        self.debug_commands_scroll = 0.0;
        self.debug_commands_scroll_drag = None;
        self.debug_commands_back_sounded = false;
        self.debug_commands_back_faded = false;
        self.debug_commands_handle_hover = false;
        self.debug_commands_search_button_hover = false;
        self.debug_commands_cancel_hover = false;
        if self.menu.is_none() && self.front.is_none() {
            self.inventory_open = true; // `IngameFancyUI.cs:181-184`
        }
        self.audio.play_menu("Menu_Close"); // `Close`'s sound 11 (`:165-168`)
    }

    /// `UIDebugCommandsList`'s hover edges: `SoundEngine.PlaySound(12)` fires
    /// once when the pointer enters the Back panel (`FadedMouseOver`,
    /// `UIDebugCommandsList.cs:127-131`), the magnifier `UIImageButton`
    /// (`UIImageButton.cs:58-62`), the cancel `UIImageButton`
    /// (`UIWrappedSearchBar.cs:149,167-170`) or the scrollbar handle
    /// (`UIScrollbar.cs:116-121`). The `UISearchBar` text box ignores mouse
    /// interaction (`UIWrappedSearchBar.cs:134`), so it never sounds. The Back
    /// latch also keeps the `FadedMouseOut` `*0.8` background after the first
    /// mouse-out (`UIDebugCommandsList.cs:134-138`).
    pub(crate) fn debug_commands_hover_tick(&mut self) {
        if !self.debug_commands_open || self.front.is_some() || self.menu.is_some() {
            self.debug_commands_back_sounded = false;
            self.debug_commands_back_faded = false;
            self.debug_commands_handle_hover = false;
            self.debug_commands_search_button_hover = false;
            self.debug_commands_cancel_hover = false;
            return;
        }
        let (screen, pointer) = self.interface_space();
        let container = ui::debug_commands::container_rect(screen);
        let panel = ui::debug_commands::panel_rect(&container);
        let back_hover = ui::in_rect(pointer, ui::debug_commands::back_rect(&container));
        // `FadedMouseOut` is persistent: once the panel leaves hover it keeps
        // the `*0.8` restore for the rest of the state's life.
        if self.debug_commands_back_sounded && !back_hover {
            self.debug_commands_back_faded = true;
        }
        if ui::elements::GroupOptionButtonState::hover_sound_tick(
            back_hover,
            &mut self.debug_commands_back_sounded,
        ) {
            self.audio.play_menu("Menu_Tick"); // `UIDebugCommandsList.cs:129`
        }
        let button_hover = ui::in_rect(pointer, ui::debug_commands::search_button_rect(&panel));
        if ui::elements::GroupOptionButtonState::hover_sound_tick(
            button_hover,
            &mut self.debug_commands_search_button_hover,
        ) {
            self.audio.play_menu("Menu_Tick"); // `UIImageButton.cs:61`
        }
        let cancel_hover = ui::in_rect(pointer, ui::debug_commands::search_cancel_rect(&panel));
        if ui::elements::GroupOptionButtonState::hover_sound_tick(
            cancel_hover,
            &mut self.debug_commands_cancel_hover,
        ) {
            self.audio.play_menu("Menu_Tick"); // `UIWrappedSearchBar.cs:169`
        }
        // `UIScrollbar.cs:113-120` — the handle rect at the current view.
        let rows = ui::debug_commands::visible_commands(&self.debug_commands_search);
        let (hover, edge) = ui::panel::scrollbar_hover_tick(
            ui::debug_commands::scrollbar_rect(&panel),
            ui::debug_commands::list_rect(&panel)[3],
            ui::debug_commands::content_height(rows.len()),
            self.debug_commands_scroll,
            pointer,
            self.debug_commands_handle_hover,
        );
        self.debug_commands_handle_hover = hover;
        if edge {
            self.audio.play_menu("Menu_Tick"); // `UIScrollbar.cs:120`
        }
    }

    /// `UIDebugLoadoutsList`'s hover edges — the commands twin
    /// ([`Self::debug_commands_hover_tick`]): `SoundEngine.PlaySound(12)` fires
    /// once on the Back panel enter (`FadedMouseOver`,
    /// `UIDebugLoadoutsList.cs:121-126`), the magnifier `UIImageButton`
    /// (`UIImageButton.cs:58-62`), the cancel `UIImageButton`
    /// (`UIWrappedSearchBar.cs:167-170`) and the scrollbar handle enter edge
    /// (`UIScrollbar.cs:116-121`). The `UISearchBar` text box ignores mouse
    /// interaction (`UIWrappedSearchBar.cs:134`), so it never sounds.
    pub(crate) fn debug_loadouts_hover_tick(&mut self) {
        if !self.debug_loadouts_open || self.front.is_some() || self.menu.is_some() {
            self.debug_loadouts_back_sounded = false;
            self.debug_loadouts_handle_hover = false;
            self.debug_loadouts_search_button_hover = false;
            self.debug_loadouts_cancel_hover = false;
            return;
        }
        let (screen, pointer) = self.interface_space();
        let container = ui::debug_loadouts::container_rect(screen);
        let panel = ui::debug_loadouts::panel_rect(&container);
        let back_hover = ui::in_rect(pointer, ui::debug_loadouts::back_rect(&container));
        if ui::elements::GroupOptionButtonState::hover_sound_tick(
            back_hover,
            &mut self.debug_loadouts_back_sounded,
        ) {
            self.audio.play_menu("Menu_Tick"); // `UIDebugLoadoutsList.cs:123`
        }
        let button_hover = ui::in_rect(pointer, ui::debug_loadouts::search_button_rect(&panel));
        if ui::elements::GroupOptionButtonState::hover_sound_tick(
            button_hover,
            &mut self.debug_loadouts_search_button_hover,
        ) {
            self.audio.play_menu("Menu_Tick"); // `UIImageButton.cs:61`
        }
        let cancel_hover = ui::in_rect(pointer, ui::debug_loadouts::search_cancel_rect(&panel));
        if ui::elements::GroupOptionButtonState::hover_sound_tick(
            cancel_hover,
            &mut self.debug_loadouts_cancel_hover,
        ) {
            self.audio.play_menu("Menu_Tick"); // `UIWrappedSearchBar.cs:169`
        }
        // `UIScrollbar.cs:113-120` — the handle rect at the current view.
        let rows = ui::debug_loadouts::visible_loadouts(
            &self.debug_loadouts,
            &self.debug_loadouts_search,
        );
        let (hover, edge) = ui::panel::scrollbar_hover_tick(
            ui::debug_loadouts::scrollbar_rect(&panel),
            ui::debug_loadouts::list_rect(&panel)[3],
            ui::debug_loadouts::content_height(rows.len()),
            self.debug_loadouts_scroll,
            pointer,
            self.debug_loadouts_handle_hover,
        );
        self.debug_loadouts_handle_hover = hover;
        if edge {
            self.audio.play_menu("Menu_Tick"); // `UIScrollbar.cs:120`
        }
    }

    /// `UIDebugLoadoutsList`'s clicks (W4-d85 row 8) — the commands list's
    /// twin: Back closes, a row applies the loadout
    /// (`UIDebugLoadoutItem.LeftClick`, `:149-154`), the search box opens
    /// the keyboard.
    pub(crate) fn handle_debug_loadouts_clicks(&mut self) {
        if !self.debug_loadouts_open || (!self.ui_left_press && !self.ui_right_press) {
            return;
        }
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        if self.ui_right_press {
            // `SearchBox_OnRightClick` (`UIWrappedSearchBar.cs:231-238`): the
            // box panel's right click clears the query (forced `SetContents`
            // -> `set_debug_loadouts_search` rebuild + view clamp) and starts
            // text input when idle (`ToggleTakingText` — the port's keyboard
            // request). No sound.
            if ui::debug_loadouts::search_box_hit(screen, self.hud_pointer()) {
                self.set_debug_loadouts_search(String::new());
                self.open_keyboard_with_tail(
                    ui::keyboard::Request {
                        label: crate::lang::text("UI.PlayerNameSlot"),
                        initial: String::new(),
                        allow_empty: true,
                        max_length: 50,
                        context: ui::keyboard::Context::Text,
                    },
                    None,
                    crate::app::flow::KeyboardTail::DebugLoadoutSearch,
                );
            }
            // The open overlay is an `IngameFancyUI` state: its layer stops
            // the interface (`IngameFancyUI.cs:190-229`), so the press never
            // reaches the chest/inventory handlers wherever it landed.
            self.ui_right_press = false;
            return;
        }
        if !self.ui_left_press {
            return;
        }
        let rows =
            ui::debug_loadouts::visible_loadouts(&self.debug_loadouts, &self.debug_loadouts_search);
        let click = ui::debug_loadouts::click_at(
            screen,
            self.hud_pointer(),
            self.debug_loadouts_scroll,
            &rows,
        );
        match click {
            ui::debug_loadouts::Click::Back => {
                self.close_debug_loadouts();
            }
            ui::debug_loadouts::Click::Search => {
                // `Click_SearchArea` -> `ToggleTakingText` plays no click
                // sound (the magnifier's 12 is hover-only).
                self.open_keyboard_with_tail(
                    ui::keyboard::Request {
                        label: crate::lang::text("UI.PlayerNameSlot"),
                        initial: self.debug_loadouts_search.clone(),
                        allow_empty: true,
                        max_length: 50,
                        context: ui::keyboard::Context::Text,
                    },
                    None,
                    crate::app::flow::KeyboardTail::DebugLoadoutSearch,
                );
            }
            ui::debug_loadouts::Click::SearchCancel => {
                // `HasContents` is `!IsNullOrWhiteSpace` (`UISearchBar.cs:23`):
                // whitespace-only ticks 12 and leaves the search store (and
                // `_lastSearch`) untouched (`UIWrappedSearchBar.cs:154-164`).
                if self.debug_loadouts_search.trim().is_empty() {
                    self.audio.play_menu("Menu_Tick");
                } else {
                    self.set_debug_loadouts_search(String::new());
                    self.audio.play_menu("Menu_Close");
                }
            }
            ui::debug_loadouts::Click::Scrollbar { pos, drag } => {
                // `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:127-143`): the
                // track press jumps the view; the handle press latches the
                // drag offset (`_dragYOffset = mouseY - handle.Y`, `:134-135`).
                self.debug_loadouts_scroll = pos;
                self.debug_loadouts_scroll_drag = drag;
            }
            ui::debug_loadouts::Click::Row(i) => {
                // `LeftClick` (`UIDebugLoadoutItem.cs:149-154`): close,
                // `Loadout.Apply(Main.LocalPlayer)`, the Command-color
                // notice.
                let entry = self.debug_loadouts[i].clone();
                self.close_debug_loadouts();
                self.apply_loadout(&entry.loadout);
                self.chat.new_text(
                    ui::debug_items::loadout_chat_line(&entry.name),
                    crate::chat::COLOR_COMMAND,
                );
            }
            ui::debug_loadouts::Click::None => {}
        }
        self.ui_left_press = false;
    }

    /// `ScenarioTestLoadout.Apply(Main.LocalPlayer)` through the App's
    /// split state (the player, the inventory/equip arrays, the clock, the
    /// projectile pool and the selection request). The minion respawn's
    /// cursor is the camera — `RestoreMinionsFor` parks the mouse at the
    /// screen centre (`MinionRespawner.cs:36-39`), whose world point IS the
    /// camera; the staff arms' kind picks draw the `UpdatePlayers` stream
    /// (the use-path convention).
    pub(crate) fn apply_loadout(&mut self, loadout: &crate::loadout::ScenarioTestLoadout) {
        let Some(mut player) = self.player.take() else {
            return;
        };
        let selected = self.selected;
        let my_player = self.local_id as u8;
        let is_client = self.is_client();
        let cursor_world = self.camera;
        let plays_cue = crate::loadout::apply(
            loadout,
            &mut player,
            &mut self.inventory,
            &mut self.equip,
            &mut self.world,
            &mut self.projectiles,
            my_player,
            &mut self.selection,
            selected,
            is_client,
            cursor_world,
            self.rngs.stream(crate::app::RngKey::UpdatePlayers),
        );
        self.player = Some(player);
        if plays_cue {
            // `Player.cs:490`: `SoundEngine.PlaySound(12)` on the selection change.
            self.audio.play_menu("Menu_Tick");
        }
    }

    /// `searchbar_OnSearchContentsChanged` (`UIDebugLoadoutsList.cs:88-105`):
    /// the raw contents latch the static `_lastSearch` (`:94`), the list
    /// rebuilds. a13-click-03-3: `UIList.Clear` (`UIList.cs:97-101`) never
    /// touches the scrollbar, so the retained view is clamped to the new
    /// content (`UIScrollbar.SetView`, `:72-78`), never zeroed.
    pub(crate) fn set_debug_loadouts_search(&mut self, contents: String) {
        self.debug_loadouts_last_search = contents.clone();
        self.debug_loadouts_search = contents;
        let rows = ui::debug_loadouts::visible_loadouts(&self.debug_loadouts, &self.debug_loadouts_search);
        let (sw, sh) = self.hud_screen_size();
        self.debug_loadouts_scroll = ui::debug_loadouts::clamp_view(
            self.debug_loadouts_scroll,
            rows.len(),
            Vec2::new(sw, sh),
        );
    }

    /// `IngameFancyUI.Close` for the loadouts overlay. `_lastSearch` is
    /// static in the C# (`:20`) — it survives the close.
    pub(crate) fn close_debug_loadouts(&mut self) {
        self.debug_loadouts_open = false;
        self.debug_loadouts.clear();
        self.debug_loadouts_search.clear();
        self.debug_loadouts_scroll = 0.0;
        self.debug_loadouts_scroll_drag = None;
        self.debug_loadouts_back_sounded = false;
        self.debug_loadouts_handle_hover = false;
        self.debug_loadouts_search_button_hover = false;
        self.debug_loadouts_cancel_hover = false;
        if self.menu.is_none() && self.front.is_none() {
            self.inventory_open = true; // `IngameFancyUI.cs:181-184`
        }
        self.audio.play_menu("Menu_Close");
    }

    /// `IngameFancyUI.OpenUIState(new UIDebugLoadoutsList())`: the ctor
    /// populates from the `Loadouts` dir and re-seeds the search bar with
    /// `_lastSearch` (`BuildPage`'s tail, `:84-85`).
    pub(crate) fn open_debug_loadouts(&mut self) {
        self.debug_loadouts = crate::loadout::loadouts_dir()
            .map(|d| ui::debug_loadouts::populate(&d))
            .unwrap_or_default();
        self.debug_loadouts_open = true;
        self.debug_loadouts_scroll_drag = None;
        self.debug_loadouts_back_sounded = false;
        self.debug_loadouts_handle_hover = false;
        self.debug_loadouts_search_button_hover = false;
        self.debug_loadouts_cancel_hover = false;
        let last = self.debug_loadouts_last_search.clone();
        self.set_debug_loadouts_search(last);
    }

    /// The loadouts list's wheel scroll (`UIList.ScrollWheel`).
    pub(crate) fn scroll_debug_loadouts(&mut self, delta: i32) {
        if !self.debug_loadouts_open {
            return;
        }
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let rows = ui::debug_loadouts::visible_loadouts(
            &self.debug_loadouts,
            &self.debug_loadouts_search,
        )
        .len();
        if !ui::debug_loadouts::wheel_target(screen, self.hud_pointer(), rows) {
            return;
        }
        let container = ui::debug_loadouts::container_rect(screen);
        let panel = ui::debug_loadouts::panel_rect(&container);
        let list = ui::debug_loadouts::list_rect(&panel);
        self.debug_loadouts_scroll = ui::char_select::scroll_wheel(
            self.debug_loadouts_scroll,
            delta,
            list[3],
            ui::debug_loadouts::content_height(rows),
        );
    }

    /// The debug commands list's wheel scroll (`UIList.ScrollWheel`,
    /// `UIList.cs:107-114` — `ViewPosition -= ScrollWheelValue`, clamped by
    /// `SetView`).
    pub(crate) fn scroll_debug_commands(&mut self, delta: i32) {
        if !self.debug_commands_open {
            return;
        }
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        if !ui::debug_commands::wheel_target(screen, self.hud_pointer(), ui::debug_commands::visible_commands(&self.debug_commands_search).len()) {
            return;
        }
        let container = ui::debug_commands::container_rect(screen);
        let panel = ui::debug_commands::panel_rect(&container);
        let list = ui::debug_commands::list_rect(&panel);
        let rows = ui::debug_commands::visible_commands(&self.debug_commands_search).len();
        self.debug_commands_scroll = ui::char_select::scroll_wheel(
            self.debug_commands_scroll,
            delta,
            list[3],
            ui::debug_commands::content_height(rows),
        );
    }

    /// The debug commands list's scrollbar drag frame (`UIScrollbar.DrawSelf`,
    /// `UIScrollbar.cs:109-112`): while the handle is held the view follows
    /// the pointer with the latched grab offset (`_dragYOffset`, `:134-135`).
    pub(crate) fn debug_commands_scrollbar_drag(&mut self) {
        let Some(offset) = self.debug_commands_scroll_drag else {
            return;
        };
        if !self.debug_commands_open {
            return;
        }
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let rows = ui::debug_commands::visible_commands(&self.debug_commands_search).len();
        let container = ui::debug_commands::container_rect(screen);
        let panel = ui::debug_commands::panel_rect(&container);
        let list = ui::debug_commands::list_rect(&panel);
        let bar = ui::debug_commands::scrollbar_rect(&panel);
        self.debug_commands_scroll = ui::panel::scrollbar_drag_value(
            bar,
            list[3],
            ui::debug_commands::content_height(rows),
            offset,
            self.hud_pointer().y,
        );
    }

    /// The debug loadouts list's scrollbar drag frame — the commands twin.
    pub(crate) fn debug_loadouts_scrollbar_drag(&mut self) {
        let Some(offset) = self.debug_loadouts_scroll_drag else {
            return;
        };
        if !self.debug_loadouts_open {
            return;
        }
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let rows =
            ui::debug_loadouts::visible_loadouts(&self.debug_loadouts, &self.debug_loadouts_search)
                .len();
        let container = ui::debug_loadouts::container_rect(screen);
        let panel = ui::debug_loadouts::panel_rect(&container);
        let list = ui::debug_loadouts::list_rect(&panel);
        let bar = ui::debug_loadouts::scrollbar_rect(&panel);
        self.debug_loadouts_scroll = ui::panel::scrollbar_drag_value(
            bar,
            list[3],
            ui::debug_loadouts::content_height(rows),
            offset,
            self.hud_pointer().y,
        );
    }

    /// The `/hh` debug command (`ToolkitDebugCommands.cs:42-47`):
    /// `IngameFancyUI.OpenUIState(new UIDebugCommandsList())`. Returns
    /// whether the text was a handled debug command (the chat send is then
    /// skipped, like `DebugCommands.Process`'s `true` at `Main.cs:18355`).
    /// Gated on `DebugOptions.enableDebugCommands` (`DebugCommandProcessor.
    /// cs:76-79`) — the port's `TR_DEBUG_COMMANDS` pin.
    pub(crate) fn try_debug_command(&mut self, text: &str) -> bool {
        if !crate::env::debug_commands() {
            return false;
        }
        let Some(rest) = text.strip_prefix('/') else {
            return false;
        };
        let name = rest.split(' ').next().unwrap_or("").to_ascii_lowercase();
        match name.as_str() {
            "hh" => {
                // `IngameFancyUI.OpenUIState`'s preamble (`IngameFancyUI.cs:
                // 69-79`): `ClearChat()` + `IngameUIWindows.CloseAll(quiet:
                // true)` — including `Main.playerInventory = false`
                // (`IngameUIWindows.cs:58-65`) — before the state swap.
                self.close_all_ingame_windows();
                self.inventory_open = false;
                self.debug_commands_open = true;
                self.debug_commands_search.clear();
                self.debug_commands_scroll = 0.0;
                self.debug_commands_scroll_drag = None;
                true
            }
            // `LoadoutsCommand` (`ToolkitDebugCommands.cs:884-889`).
            "loadouts" => {
                // The same `IngameFancyUI.OpenUIState` preamble.
                self.close_all_ingame_windows();
                self.inventory_open = false;
                self.open_debug_loadouts();
                true
            }
            // `LoadoutLoadCommand` (`:862-882`): no argument lists the
            // available loadouts; a named one applies it. `DebugMessage.cs:
            // 44-47` stores `Arguments = message.Substring(num + 1)` — the raw
            // remainder, never trimmed (`TryReadFromFriendlyName` uses the
            // name as-is, `ScenarioTestLoadout.cs:210-213`).
            "loadout" => {
                let arg = chat_command_arguments(rest);
                if arg.is_empty() {
                    self.chat.new_text("Available loadouts:", crate::chat::COLOR_COMMAND);
                    if let Some(dir) = crate::loadout::loadouts_dir() {
                        for path in crate::loadout::find_all(&dir) {
                            let name = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("")
                                .replace(".json", "");
                            self.chat
                                .new_text(format!("    {name}"), crate::chat::COLOR_COMMAND);
                        }
                    }
                    // `DebugCommandProcessor.cs:103-107`: the handler's `false`
                    // return makes the processor print the attribute HelpText
                    // (`:862`, `Usage: /loadout (name)`).
                    self.chat
                        .new_text("Usage: /loadout (name)", crate::chat::COLOR_COMMAND);
                    return true;
                }
                // `TryReadFromFriendlyName` + `config?.Apply` (`:879-880`).
                if let Some(loadout) = crate::loadout::loadouts_dir()
                    .map(|d| d.join(format!("{arg}.json")))
                    .and_then(|p| crate::loadout::try_read_from_file_path(&p))
                {
                    self.apply_loadout(&loadout);
                }
                true
            }
            // `LoadoutSaveCommand` (`ToolkitDebugCommands.cs:848-860`):
            // `Prepare(Main.LocalPlayer)` -> `ScenarioTestLoadout.Set(config,
            // message.Arguments)` -> reply `"Loadout saved! " + args`.
            "saveloadout" => {
                let arg = chat_command_arguments(rest);
                if arg.is_empty() {
                    // `:851-854` returns false; `DebugCommandProcessor.cs:103-107`
                    // then replies the attribute HelpText (`:848`) and consumes
                    // the line (`return true` at `:121`).
                    self.chat
                        .new_text("Usage: /saveloadout (name)", crate::chat::COLOR_COMMAND);
                    return true;
                }
                let loadout = prepare_loadout(self);
                let saved = crate::loadout::loadouts_dir()
                    .is_some_and(|dir| write_loadout_file(&dir, arg, &loadout).is_ok());
                if saved {
                    self.chat
                        .new_text(format!("Loadout saved! {arg}"), crate::chat::COLOR_COMMAND);
                }
                true
            }
            // `HideWater` (`ToolkitDebugCommands.cs:627-633`): flips
            // `DebugOptions.hideWater`, which early-returns `DrawWaters`
            // (`Main.cs:57467-57470`) and refuses the behind mask
            // (`TileDrawing.cs:3858`).
            "hidewater" => {
                let hidden = crate::debug_options::toggle_hide_water();
                let reply = if hidden {
                    "Water is hidden"
                } else {
                    "Water is shown"
                };
                self.chat.new_text(reply, crate::chat::COLOR_COMMAND);
                true
            }
            // `NoDamageVarCommand` (`ToolkitDebugCommands.cs:701-707`): flips
            // `DebugOptions.NoDamageVar`; `Main.DamageVar` then returns
            // `(int)dmg` before its first RNG draw (`Main.cs:67961-67964`).
            "nodamagevar" => {
                let on = tr_core::damage::toggle_no_damage_var();
                let reply = if on {
                    "No Damage Vars: On"
                } else {
                    "No Damage Vars: Off"
                };
                self.chat.new_text(reply, crate::chat::COLOR_COMMAND);
                true
            }
            _ => {
                // `DebugCommandProcessor.cs:85-121`: every registered
                // `ToolkitDebugCommands` name is consumed (`return true`), and
                // a handler's `false` makes the processor reply the attribute
                // HelpText (`:103-107`). Unported commands must not leak into
                // `chat.send_with` (Say).
                if let Some(cmd) = ui::debug_commands::COMMANDS
                    .iter()
                    .find(|c| c.name == name.as_str())
                {
                    if !cmd.help_text.is_empty() {
                        self.chat.new_text(cmd.help_text, crate::chat::COLOR_COMMAND);
                    }
                    return true;
                }
                false
            }
        }
    }

    /// The info page's total content height for the current selection —
    /// the scrollbar's `maxViewSize` (`UIList.GetTotalHeight`,
    /// `UIList.cs:63-66`). Needs the renderer's font metrics for the
    /// wrapped flavor row; a headless frame (no renderer yet) reads 0.
    pub(crate) fn bestiary_info_content_height(&self, screen: Vec2) -> f32 {
        let Some(r) = self.renderer.as_ref() else {
            return 0.0;
        };
        ui::bestiary::info_page_content_height(
            r,
            &self.lookups,
            screen,
            &self.bestiary,
            self.bestiary_selected,
            self.bestiary_ui.stats_scaling(),
        )
    }

    /// The info-page scrollbar's press (`UIScrollbar.LeftMouseDown`,
    /// `UIScrollbar.cs:126-143`): a grab on the handle latches the drag
    /// offset, a track press jumps the view. Returns `true` when the press
    /// was the bar's (the caller consumes it). W4-e23 remainder.
    pub(crate) fn bestiary_info_scrollbar_press(&mut self, screen: Vec2, mouse: Vec2) -> bool {
        let content_h = self.bestiary_info_content_height(screen);
        let page = ui::bestiary::info_page_rect(&ui::bestiary::panel_rect(screen));
        let view_h = ui::bestiary::info_page_view_height(page);
        let (view, pos) =
            ui::bestiary::info_page_set_view(view_h, content_h, self.bestiary_ui.info_scroll);
        let bar = ui::bestiary::info_page_scrollbar_rect(page, 20.0);
        let Some((new_pos, drag)) =
            ui::bestiary::info_page_scrollbar_press(bar, view, content_h, pos, mouse)
        else {
            return false;
        };
        self.bestiary_ui.info_scroll = new_pos;
        self.bestiary_ui.info_scroll_drag = drag;
        true
    }

    /// The info-page scrollbar's drag frame (`UIScrollbar.DrawSelf`,
    /// `UIScrollbar.cs:109-112`): while `_isDragging` the position follows
    /// the pointer with the latched offset. Called once per frame while the
    /// bestiary is open and the left button is held.
    pub(crate) fn bestiary_info_scrollbar_drag(&mut self, screen: Vec2, mouse_y: f32) {
        let Some(offset) = self.bestiary_ui.info_scroll_drag else {
            return;
        };
        let content_h = self.bestiary_info_content_height(screen);
        let page = ui::bestiary::info_page_rect(&ui::bestiary::panel_rect(screen));
        let view_h = ui::bestiary::info_page_view_height(page);
        let (view, _) =
            ui::bestiary::info_page_set_view(view_h, content_h, self.bestiary_ui.info_scroll);
        let bar = ui::bestiary::info_page_scrollbar_rect(page, 20.0);
        self.bestiary_ui.info_scroll =
            ui::panel::scrollbar_drag_value(bar, view, content_h, offset, mouse_y);
    }

    /// The achievements menu's clicks (`UIAchievementsMenu`'s
    /// `GoBackClick`/`FilterList` + the attached `UIScrollbar`'s
    /// `LeftMouseDown`): the scrollbar takes a press on its own rect first
    /// (`evt.Target == this`, `UIScrollbar.cs:129`), then the Back panel
    /// closes the overlay, then a category toggle flips the filter (sound
    /// 12, `FilterList` `:165`). Consumes the press on every hit.
    pub(crate) fn handle_achievements_clicks(&mut self) {
        let left = self.ui_left_press;
        if !left {
            return;
        }
        if self.achievements_open {
            let (screen, pointer) = self.interface_space();
            // `OnActivate`'s `Main.gameMenu` arm decides the container's Top.
            let game_menu = (self.menu.is_some() || self.front.is_some());
            let panel = ui::achievements::panel_rect(screen, game_menu);
            // `UIScrollbar.LeftMouseDown` — the handle grab or track jump.
            let rows = ui::achievements::visible_rows_from_order(
                &self.achievements_order,
                &self.achievements,
                &self.achievements_categories,
            );
            if let Some((pos, drag)) = ui::achievements::scrollbar_press(
                &panel,
                rows.len(),
                self.achievements_scroll,
                pointer,
            ) {
                self.achievements_scroll = pos;
                self.achievements_scroll_drag = drag;
                self.ui_left_press = false;
                return;
            }
            // The Back panel closes the state (`GoBackClick` -> `IngameFancyUI.Close()`).
            if ui::achievements::back_hit(&panel, pointer) {
                self.achievements_open = false;
                self.achievements_categories = [true; 4];
                self.achievements_scroll = 0.0;
                self.achievements_scroll_drag = None;
                self.achievements_handle_hover = false;
                // `IngameFancyUI.Close` (`:165-168`): the non-quiet close
                // plays sound 11 and re-opens the inventory (`:181-184`). The
                // Back colour latch also clears so a later open starts on
                // the fresh 0.7 default, not the 0.8 mouse-out restore.
                self.audio.play_menu("Menu_Close");
                self.achievements_back_sounded = false;
                self.achievements_back_faded = false;
                if self.menu.is_none() && self.front.is_none() {
                    self.inventory_open = true; // `IngameFancyUI.cs:181-184`
                }
                self.ui_left_press = false;
                return;
            }
            // `FilterList` — a toggle flips and the list rebuilds (`:163-175`).
            if let Some(j) = ui::achievements::category_at(&panel, pointer) {
                self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:165`)
                self.achievements_categories[j] = !self.achievements_categories[j];
                // `FilterList` does NOT reset the scroll — `Recalculate`'s
                // `SetView` clamp keeps the position in the new range
                // (`UIList.cs:104`, `UIScrollbar.cs:75`).
                // `FilterList` (`UIAchievementsMenu.cs:163-175`): Clear + Add
                // each enabled row -> `UIList.UpdateOrder` re-sorts the
                // retained order at the live completion state (the one place
                // besides `OnActivate` where C# refreshes the order).
                self.achievements_order = ui::achievements::sorted_row_snapshot(&self.achievements);
                let list = ui::achievements::list_rect(&panel);
                let now_rows = ui::achievements::visible_rows_from_order(
                    &self.achievements_order,
                    &self.achievements,
                    &self.achievements_categories,
                );
                self.achievements_scroll = self
                    .achievements_scroll
                    .clamp(0.0, ui::achievements::max_scroll(now_rows.len(), &list));
                self.ui_left_press = false;
                return;
            }
            self.ui_left_press = false;
        }
    }

    /// The achievements scrollbar's drag frame (`UIScrollbar.DrawSelf`'s
    /// `_isDragging` arm, `UIScrollbar.cs:109-112`): while the handle is
    /// held the view follows the pointer with the latched grab offset.
    pub(crate) fn achievements_scrollbar_drag(&mut self) {
        let Some(offset) = self.achievements_scroll_drag else {
            return;
        };
        let (screen, pointer) = self.interface_space();
        let panel = ui::achievements::panel_rect(screen, (self.menu.is_some() || self.front.is_some()));
        let rows = ui::achievements::visible_rows_from_order(
            &self.achievements_order,
            &self.achievements,
            &self.achievements_categories,
        );
        self.achievements_scroll =
            ui::achievements::scrollbar_drag(&panel, rows.len(), offset, pointer.y);
    }

    /// The emote wheel scrollbar's drag frame (`UIScrollbar.DrawSelf`'s
    /// `_isDragging` arm, `UIScrollbar.cs:109-112`): while the handle is held
    /// the view follows the pointer with the latched grab offset — the
    /// in-world twin of the front screens' hold.
    pub(crate) fn emote_scrollbar_drag(&mut self) {
        // `_isDragging` mirror for the handle tint (`UIScrollbar.cs:109`/`:123`).
        self.emotes.scroll_dragging = self.emote_scroll_drag.is_some();
        let Some(offset) = self.emote_scroll_drag else {
            return;
        };
        if !self.emotes.menu_open {
            self.emote_scroll_drag = None;
            self.emotes.scroll_dragging = false;
            return;
        }
        let (sw, sh) = self.hud_screen_size();
        let pointer = self.hud_pointer();
        let panel = crate::ui::emotes::panel_rect(Vec2::new(sw, sh), true);
        let sb = crate::ui::emotes::scrollbar_rect(&panel);
        let list = crate::ui::emotes::list_rect(&panel, true);
        let content = crate::ui::emotes::list_content_height(&self.emotes.groups);
        let max = crate::ui::emotes::max_scroll(&self.emotes.groups, &list);
        let value = crate::ui::panel::scrollbar_drag_value(sb, list[3], content, offset, pointer.y);
        self.emotes.scroll_to(value, max);
    }

    /// `UIScrollbar.LeftMouseUp` (`UIScrollbar.cs:145-149`): the wheel bar's
    /// drag latch clears on release.
    pub(crate) fn emote_scrollbar_release(&mut self) {
        self.emote_scroll_drag = None;
        self.emotes.scroll_dragging = false;
    }

    /// The achievements overlay's hover edge (`FadedMouseOver`,
    /// `UIAchievementsMenu.cs:150-155`): sound 12 fires once when the
    /// pointer enters the Back panel; the latch clears on mouse-out.
    /// The scrollbar handle's own hover update rides the same tick
    /// (`UIScrollbar.DrawSelf`, `UIScrollbar.cs:113-120`): the handle rect
    /// hit-tests the truncated pointer, sound 12 fires on the false→true
    /// edge, and the latch feeds the handle tint (`:122`).
    pub(crate) fn achievements_hover_tick(&mut self) {
        if !self.achievements_open {
            self.achievements_back_sounded = false;
            self.achievements_back_faded = false;
            self.achievements_handle_hover = false;
            return;
        }
        let (screen, pointer) = self.interface_space();
        let panel = ui::achievements::panel_rect(screen, (self.menu.is_some() || self.front.is_some()));
        let hovered = ui::achievements::back_hit(&panel, pointer);
        // `FadedMouseOut` is persistent: once the panel leaves hover it keeps
        // the *0.8 restore for the rest of the state's life.
        if self.achievements_back_sounded && !hovered {
            self.achievements_back_faded = true;
        }
        if ui::elements::GroupOptionButtonState::hover_sound_tick(
            hovered,
            &mut self.achievements_back_sounded,
        ) {
            self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:152`)
        }
        // `UIScrollbar.cs:113-120` — the handle rect at the current view.
        let rows = ui::achievements::visible_rows_from_order(
            &self.achievements_order,
            &self.achievements,
            &self.achievements_categories,
        );
        let (hover, edge) = ui::panel::scrollbar_hover_tick(
            ui::achievements::scrollbar_rect(&panel),
            ui::achievements::list_rect(&panel)[3],
            ui::achievements::list_content_height(rows.len()),
            self.achievements_scroll,
            pointer,
            self.achievements_handle_hover,
        );
        self.achievements_handle_hover = hover;
        if edge {
            self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:119`)
        }
    }

    /// `IngameFancyUI.OpenAchievementsAndGoto` (`UI/IngameFancyUI.cs`):
    /// `OpenAchievements()` (the in-game arm is `IngameFancyUI.OpenUIState`)
    /// then `UIAchievementsMenu.GotoAchievement` — `UIList.Goto` sets
    /// `ViewPosition` to the row's `Top.Pixels`. The port opens the overlay
    /// with every category on (`OnActivate`'s `SetState(true)`) and scrolls
    /// to the row's index in the visible list.
    pub(crate) fn open_achievements_and_goto(&mut self, name: &str) {
        // `AchievementTagHandler.OnClick` (`AchievementTagHandler.cs:21-25`):
        // `IngameOptions.Close()` runs before `IngameFancyUI.OpenAchievementsAndGoto`.
        if self.ingame_options.open {
            self.ingame_options.close();
        }
        // `UserInterface.SetState` (`UserInterface.cs:280-285`): when the state
        // is already `_currentState` it returns before `OnActivate`/
        // `InitializePage` (`UIAchievementsMenu.cs:177-195`), so the category
        // filters, the order snapshot, the scroll and the hover latches stay
        // untouched (and `OpenUIState`'s `CloseAll` is gated on
        // `!Main.inFancyUI`, `IngameFancyUI.cs:73-76`).
        let already_open = self.achievements_open;
        // `OpenAchievements` -> `OpenUIState` (`IngameFancyUI.cs:69-79`):
        // `ClearChat` + `IngameUIWindows.CloseAll(quiet: true)` (the inventory
        // too, `IngameUIWindows.cs:58-65`) — the in-game arm only;
        // `Main.gameMenu` routes through `Main.MenuUI` instead.
        if !already_open {
            if self.menu.is_none() && self.front.is_none() {
                self.close_all_ingame_windows();
                self.inventory_open = false;
            }
            self.achievements_open = true;
            self.achievements_categories = [true; 4];
            // `OnActivate` -> `UpdateOrder` (`UIAchievementsMenu.cs:190`):
            // snapshot the completed-first/id order once at the open.
            self.achievements_order = ui::achievements::sorted_row_snapshot(&self.achievements);
            // `OnActivate` -> `InitializePage` (`UIAchievementsMenu.cs:28-40`):
            // fresh `UIList`/`UIScrollbar`, so `ViewPosition` starts at 0.
            self.achievements_scroll = 0.0;
            self.achievements_scroll_drag = None;
            self.achievements_back_sounded = false;
            self.achievements_back_faded = false;
            self.achievements_handle_hover = false;
        }
        let rows = ui::achievements::visible_rows_from_order(
            &self.achievements_order,
            &self.achievements,
            &self.achievements_categories,
        );
        // `UIAchievementsMenu.GotoAchievement` (`:139-142`) -> `UIList.Goto`
        // (`UIList.cs:70-80`): searches only the current filtered `_items`
        // (a row hidden by a category toggle is not found) and a miss leaves
        // `ViewPosition` unchanged — no fallback to row 0.
        let Some(idx) = rows
            .iter()
            .position(|&i| self.achievements.list[i].name == name)
        else {
            return;
        };
        let (screen, _pointer) = self.interface_space();
        let panel = ui::achievements::panel_rect(screen, (self.menu.is_some() || self.front.is_some()));
        let list = ui::achievements::list_rect(&panel);
        // `Goto`'s `ViewPosition = _items[i].Top.Pixels` — the row's top in
        // the inner list (`row_rect`'s lattice), clamped to the scroll range.
        let top = ui::achievements::row_rect(&list, idx)[1] - list[1];
        let max = ui::achievements::max_scroll(rows.len(), &list);
        self.achievements_scroll = top.clamp(0.0, max);
    }

    /// The achievements list's wheel scroll — `UIList.ScrollWheel`
    /// (`UIList.cs:107-114`): `_scrollbar.ViewPosition -= evt.ScrollWheelValue`,
    /// the raw XNA counter (120 units per detent), clamped by `SetView`
    /// (`UIScrollbar.cs:75`). `notches` is the pointer machine's consumed
    /// `ScrollWheelDeltaForUI` (`UserInterface.cs:219-222`); the former
    /// one-row-per-notch stand-in (`delta * (ROW_H + 5)`) is gone.
    pub(crate) fn scroll_achievements(&mut self, notches: i32) {
        if !self.achievements_open {
            return;
        }
        let (screen, pointer) = self.interface_space();
        let game_menu = self.menu.is_some() || self.front.is_some();
        let panel = ui::achievements::panel_rect(screen, game_menu);
        let list = ui::achievements::list_rect(&panel);
        // `UserInterface.Update` dispatches the wheel to `GetElementAt`
        // (`UserInterface.cs:219-221`): only a point over the inner list
        // reaches `UIList.ScrollWheel` (`UIList.cs:107-114`); a wheel over
        // the panel or the bar bubbles past the list - no scroll.
        if !ui::achievements::wheel_target(&panel, pointer) {
            return;
        }
        let rows = self
            .achievements
            .list
            .iter()
            .filter(|a| ui::achievements::filter_visible(&self.achievements_categories, a.category))
            .count();
        self.achievements_scroll =
            ui::achievements::scroll_wheel(self.achievements_scroll, notches, rows, &list);
    }

    /// `DrawNPCHousesInWorld`'s right-click kick-out (`Main.cs:41907-41911`,
    /// W4-g21 batch 4 host 53): while the housing tab is up, a right press on
    /// a banner's hover box runs `WorldGen.kickOut(num)` (`WorldGen.cs:4776-4786`)
    /// and plays `SoundEngine.PlaySound(12)` (`:41911`). The banner boxes are
    /// rebuilt each draw (`house_banners`); the press is consumed.
    pub(crate) fn handle_house_banner_clicks(&mut self) {
        if !self.ui_right_press || self.equip_page != 1 || self.house_banners.is_empty() {
            return;
        }
        let Some(npc_idx) = crate::house_banners::banner_at(&self.house_banners, self.mouse_pos) else {
            return;
        };
        self.ui_right_press = false; // `Main.mouseRightRelease = false` (`:41909`)
        // `WorldGen.kickOut` (`WorldGen.cs:4776-4786`): the client arm
        // (`Main.netMode == 1`, `:4778-4782`) sends message 60 (`n`, x 0, y 0,
        // status 1) and returns WITHOUT mutating the local NPC/room — the host
        // applies `TownManager.KickOut` and relays the `60`, and the client's
        // own S2c arm (`MessageBuffer.cs:2715-2728`) applies it.
        if self.is_client() {
            if let NetRole::Client(client) = &self.net {
                client.send(&net::C2s::NpcHouse(net::NpcHouse {
                    npc: npc_idx as i16,
                    home_x: 0,
                    home_y: 0,
                    status: 1,
                }));
            }
        } else if let Some(npc) = self.npcs.get_mut(npc_idx) {
            // Host/single-player tail (`:4783-4785`): the NPC goes homeless,
            // the look-for-home timer arms (3600), the registered room drops.
            crate::town::kick_out(&mut self.town_rooms, npc);
        }
        self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:41911`)
    }

    /// `DrawInterface_38_MouseCarriedObject`'s click tail
    /// (`Main.cs:45217-45246`): with a housing head on the cursor, the right
    /// release drops it (sound 12) and the left release runs the query or
    /// the relocation at the clicked world tile. The head suppresses the
    /// slot clicks (`Player.mouseInterface = true`, `:45221`).
    fn handle_carried_housing_head(&mut self, left: bool, right_edge: bool) {
        // `:45205-45211`: a carried NPC that died or changed type falls back
        // to the housing query before the click resolves.
        if self.mouse_npc_index >= 0 {
            let live = self
                .npcs
                .get(self.mouse_npc_index as usize)
                .is_some_and(|n| n.hp > 0 && n.kind.net_id() == self.mouse_npc_type);
            if !live {
                self.mouse_npc_index = -1;
                self.mouse_npc_type = 0;
            }
        }
        // `Main.cs:46383-46386`: `if (PlayerInput.IgnoreMouseInterface) return;`
        // before the right/left clicks (same summary as
        // `journey_clicks::ignoring_mouse_interface`, `PlayerInput.cs:406-413`).
        if (self.swing > 0.0
            || self.reuse_delay > 0.0
            || self.pending_item_reuse
            || self.player.as_ref().is_some_and(|p| p.channel))
            && !self.game_paused
        {
            return;
        }
        // `:45223-45227`: the right release drops the head, sound 12.
        if right_edge {
            self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
            self.mouse_npc_index = -1;
            self.mouse_npc_type = -1;
        }
        // `:45228-45231`: only the left release acts.
        if !left {
            return;
        }
        // `:45232-45236`: the click's world tile — `Main.MouseScreen` through
        // the zoom, plus the screen position, over 16. `PlayerInput.
        // SetZoom_World` (`:45232`): the RAW pointer/screen, not the HUD grid.
        // `Main.cs:46398-46401`: `SetZoom_World`, then
        // `(int)((ReverseGravitySupport(MouseScreen) + screenPosition) / 16f)` —
        // the shared helper reproduces the two C# int truncations.
        let (sw, sh) = self.screen_size();
        let world = crate::ui::world_hover::mouse_world_point(
            self.mouse_pos,
            self.camera,
            self.zoom,
            Vec2::new(sw, sh),
        );
        let x = (world.x / tr_core::TILE_PX) as i32;
        let y = (world.y / tr_core::TILE_PX) as i32;
        // `:45237-45241`: the housing query (`mouseNPCType == 0`).
        if self.mouse_npc_type == 0 {
            let prioritized = self
                .town_arrival
                .prioritized
                .map_or(0, |k| k.net_id());
            crate::town::perform_housing_check(
                &self.world,
                &self.npcs,
                x,
                y,
                prioritized,
                self.world.unlocked_truffle_spawn,
                &mut self.chat,
            );
            return;
        }
        // `:45242-45246`: the relocation of the carried NPC.
        let n = self.mouse_npc_index;
        if n >= 0 {
            // `Main.TryMovingNPC` (`Main.cs:45172-45180`) -> `WorldGen.
            // moveRoom` (`WorldGen.cs:4749-4755`): under `Main.netMode == 1`
            // `MoveTownNPC` still validates (NoRoomCheckFeedback.WithText)
            // locally, then `moveRoom` only sends message 60 (`n`, x, y,
            // status 0) and returns — NO local NPC/room mutation; the host
            // applies `moveRoom` and relays the `60` (client S2c arm,
            // `MessageBuffer.cs:2715-2728`).
            if self.is_client() {
                let out = crate::town::move_town_npc(
                    &self.world,
                    &self.npcs,
                    x,
                    y,
                    Some(n as usize),
                    0,
                    self.world.unlocked_truffle_spawn,
                    true,
                    &mut self.chat,
                );
                if out.ok {
                    if let NetRole::Client(client) = &self.net {
                        client.send(&net::C2s::NpcHouse(net::NpcHouse {
                            npc: n as i16,
                            home_x: x as i16,
                            home_y: y as i16,
                            status: 0,
                        }));
                    }
                    // `Main.TryMovingNPC`: clear the head, sound 12.
                    self.mouse_npc_index = -1;
                    self.mouse_npc_type = -1;
                    self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
                }
                return;
            }
            let mut rooms = std::mem::take(&mut self.town_rooms);
            let moved = crate::town::try_moving_npc(
                &self.world,
                &mut self.npcs,
                &mut rooms,
                x,
                y,
                n as usize,
                self.world.unlocked_truffle_spawn,
                &mut self.chat,
            );
            self.town_rooms = rooms;
            if moved {
                // `Main.TryMovingNPC:45176-45178`: clear the head, sound 12.
                self.mouse_npc_index = -1;
                self.mouse_npc_type = -1;
                self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
                // `SpawnTownNPC`'s relocation arm fires NO_HOBO (progression
                // 8, `WorldGen.cs:5460`).
                let _ = self.notify_progression_net(8);
                // `moveRoom:4850`'s transient prioritized write is consumed
                // and zeroed by the same `SpawnTownNPC` (`:5461`).
                self.town_arrival.prioritized = None;
            }
        }
    }

    /// `ItemSlot.TryOpenContainer` (`UI/ItemSlot.cs:1786-1804`) over a boss
    /// bag (W4-f35): `TryOpenContainer_GrantItems` → `Player.OpenBossBag`
    /// (`Player.cs:7202-7883`, the [`crate::boss_bags`] grant trees), then
    /// the bag stack decrements (`:1795-1799`), sound 7 (`:1800`),
    /// `stackSplit = 30` (`:1801`) and `mouseRightRelease = false` (`:1802`).
    ///
    /// Every grant rides `QuickSpawnItem` → `GetOrDropItem`
    /// (`Player.cs:7170-7199`): the `Player.GetItem` fill (the ammo pre-pass,
    /// the occupied merge, the hotbar-first + reverse empty walks, the coin
    /// rows for coins) with the void vault as the last resort
    /// (`PickupItemFromWorld`'s `CanGoIntoVoidVault`, `GetItemSettings.cs:13`);
    /// the overflow spawns a world drop at the player's centre
    /// (`Item.RequestNewItem`, `:7198`). The whole open is a UI click OUTSIDE
    /// every `SwapRandom` block, so the bag rolls AND the fill chimes ride
    /// the bare-`Main.rand` stand-in (`NamedRngs::global`, the
    /// `quick_transfer_from_slot` precedent).
    fn open_boss_bag_click(&mut self, slot: usize) {
        let bag = self.inventory[slot];
        if bag.kind == 0 || bag.count == 0 {
            return;
        }
        // The `BagEnv` scalars: the player's Demon-Heart slot + the Portal
        // Gun duplicate gate (`HasItem(3384)`, `Player.cs:55894-55904` — the
        // 0..58 scan covers the grid + coin + ammo rows), the world's
        // difficulty/evil/seed flags. `master_mode` reads `Main.masterMode`
        // (`Main.cs:2897-2898`, `App::master_mode` = `Difficulty >= 3.0`); the bag coins read the
        // fresh-`SetDefaults` NPC value through the difficulty money curve
        // (`value_multiplier` below).
        let has_portal_gun = self
            .inventory
            .iter()
            .chain(self.equip.coins.iter())
            .chain(self.equip.ammo.iter())
            .any(|s| s.count > 0 && s.kind == 3384);
        let env = crate::boss_bags::BagEnv {
            master_mode: self.master_mode(),
            crimson: self.world.crimson,
            remix: self.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
            tenth_anniversary: self
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
            extra_accessory: self.player.as_ref().is_some_and(|p| p.extra_accessory),
            has_portal_gun,
            // `Player.OpenBossBag`'s money tail reads a FRESH
            // `new NPC().SetDefaults(num10)` value (`Player.cs:7839-7842`) —
            // `SetDefaults` ends with `ScaleStats(spawnparams...)`
            // (`NPC.cs:17900`), so `ScaleStats_ByDifficulty` multiplies `value`
            // by `GameDifficultyData.EnemyMoneyDropMultiplier`
            // (`NPC.cs:18220`, `GameDifficultyData.cs:71`): 1.0 classic /
            // journey, 2.5 expert/master, 3.5 legendary (FTW +1). The curve
            // samples `Main.Difficulty` (`App::world_difficulty`).
            value_multiplier: crate::npc_scaling::linear_curve_sample(
                &crate::npc_scaling::ENEMY_MONEY_KEYS,
                self.world_difficulty(),
            ),
        };
        let mut rng = std::mem::replace(self.rngs.global(), tr_core::UnifiedRandom::default());
        // `OpenBossBag` calls `QuickSpawnItem` INLINE between its own
        // `Main.rand` rolls (`Player.cs:7197-7212`): `GetOrDropItem` → the
        // `GetItem` deposit and its sound-7 chime (one `Next(-10, 11)` pitch)
        // run right after the grant that produced them, so the vanilla order
        // is roll, prefix, chime, roll, … — not a batch of rolls then a batch
        // of chimes.
        let mut sink = BagFillSink { app: &mut *self };
        crate::boss_bags::open_boss_bag(bag.kind, &env, &mut rng, &mut sink);
        self.finish_container_open(slot, &mut rng);
        *self.rngs.global() = rng;
    }

    /// One grant's `GetOrDropItem` fill. Every container open's per-grant sink
    /// (`BagFillSink`) calls this BETWEEN the bag's own `Main.rand` draws (the
    /// C#'s inline `QuickSpawnItem`, `Player.cs:7174-7199`).
    fn fill_one_grant(
        &mut self,
        g: crate::boss_bags::BagGrant,
        rng: &mut tr_core::UnifiedRandom,
    ) {
        let favs = self.favorite_slots.clone();
        let fav = move |i: usize| favs.contains(&i);
        let App {
            inventory,
            equip,
            audio,
            items,
            player,
            new_and_shiny,
            favorite_slots,
            ..
        } = self;
        let vault_enabled = player.as_ref().is_some_and(|p| p.void_vault_enabled);
        let center = player.as_ref().map(|p| p.center()).unwrap_or((0.0, 0.0));
        {
            let is_coin = registry::is_coin(g.item);
            let mut left = g.stack;
            if is_coin {
                // The coin arm (`Player.GetItem`'s `num2 = -4`,
                // `Player.cs:39340-39364`): the coin rows 50-53 then the
                // grid, occupied first (ascending) then empty (descending),
                // `DoCoins` immediately per fill (S1-P-i50).
                let mut slots = crate::item::carry_slots_mut(inventory, &mut equip.coins, None);
                let n = slots.len();
                for i in (crate::item::INV..n).chain(0..crate::item::INV) {
                    if left == 0 {
                        break;
                    }
                    let s = &mut *slots[i];
                    let max = registry::max_stack(g.item);
                    if s.kind > 0 && s.count < max && s.kind == g.item && s.prefix == g.prefix {
                        audio.play_pickup_sound(true, rng);
                        let moved = left.min(max - s.count);
                        s.count += moved;
                        left -= moved;
                        crate::item::do_coins_fav(&mut slots[..], i, Some(&mut *favorite_slots));
                        if left == 0 {
                            break;
                        }
                    }
                }
                if left > 0 {
                    for i in (0..n).rev() {
                        if slots[i].kind == 0 {
                            audio.play_pickup_sound(true, rng);
                            *slots[i] = ItemSlot {
                                kind: g.item,
                                name: registry::name(g.item),
                                count: left,
                                prefix: g.prefix,
                            };
                            if i < crate::item::INV && !matches!(g.item, 71 | 72 | 73 | 74) {
                                new_and_shiny[i] = true;
                            }
                            left = 0;
                            crate::item::do_coins_fav(&mut slots[..], i, Some(&mut *favorite_slots));
                            break;
                        }
                    }
                }
            } else {
                // The non-coin deposit walk (`deposit_pickup`, S1-P-i47):
                // the ammo pre-pass + the occupied/hotbar/reverse-empty
                // grid fills, one chime per accepted slot.
                left = crate::item::deposit_pickup(
                    inventory,
                    &mut equip.ammo,
                    g.item,
                    g.prefix,
                    left,
                    &fav,
                    &mut |idx, moved, was_empty| {
                        if moved > 0 {
                            audio.play_pickup_sound(false, rng);
                            // `QuickSpawnItem` sets `item.newAndShiny = true`
                            // (`Player.cs:7176`); an empty-slot fill stores
                            // that item itself (`:39951`), so the new slot
                            // carries the glow (`ItemSlot.cs:2138-2140`).
                            if was_empty
                                && idx < crate::item::INV
                                && !matches!(g.item, 71 | 72 | 73 | 74)
                            {
                                new_and_shiny[idx] = true;
                            }
                        }
                    },
                );
            }
            // The void vault last resort (`Player.cs:39395-39398`).
            if left > 0 && vault_enabled {
                if let Some(p) = player.as_mut() {
                    if crate::bank::can_void_vault_accept(g.item) {
                        let mut carry =
                            crate::item::carry_slots_mut(inventory, &mut equip.coins, None);
                        let taken = crate::bank::void_vault_take(
                            &mut p.banks[3],
                            g.item,
                            g.prefix,
                            left,
                            registry::max_stack(g.item),
                            is_coin,
                            Some(&mut carry),
                            audio,
                            rng,
                            Some(&mut *favorite_slots),
                        );
                        left -= taken;
                    }
                }
            }
            // The overflow spawns a world drop at the player's centre
            // (`Player.GetOrDropItem` → `Item.RequestNewItem(..., Center,
            // item2.type, item2.stack, item2.prefix,
            // NewItemOwnership.ReserveForLocalPlayer)`, `Player.cs:7185`,
            // `Item.cs:41925-41952`): the centre-prefix spawn draws the two
            // velocity `Next(...)` integers (`:41934-41943`), seeds
            // `timeSinceItemSpawned = OverflowProtectionTimeOffset` (`:41944`),
            // rides the 400-slot pool (`:41912`) and sets
            // `enemyGrabDelayTime = WorldItem.DefaultGrabDelay` for the
            // ReserveForLocalPlayer ownership (`:41949-41952`).
            if left > 0 {
                crate::world_sim::items::spawn_inventory_overflow_drop(
                    items,
                    rng,
                    g.item,
                    left,
                    Vec2::new(center.0, center.1),
                    g.prefix,
                );
            }
        }
    }

    /// `ItemSlot.TryOpenContainer`'s post-grant tail
    /// (`UI/ItemSlot.cs:1771-1781`): the container stack decrements AFTER the
    /// grants (at 0 → air), then `SoundEngine.PlaySound(7)` draws one
    /// `Next(-10, 11) * 0.01` pitch and replaces the single Grab voice
    /// (`LegacySoundPlayer.cs:717-727`), `stackSplit = 30`,
    /// `mouseRightRelease = false`. The caller passes the global stream and
    /// restores/keeps it after this call.
    fn finish_container_open(&mut self, slot: usize, rng: &mut tr_core::UnifiedRandom) {
        let bag_slot = &mut self.inventory[slot];
        bag_slot.count -= 1;
        if bag_slot.count == 0 {
            *bag_slot = EMPTY_SLOT;
        }
        self.audio.play_grab_sound(-1.0, -1.0, rng); // `SoundEngine.PlaySound(7)` (`:1778`)
        self.stack_split = 30; // `:1779`
        self.ui_right_press = false; // `:1780` — `Main.mouseRightRelease = false`
        // `ItemSlot.cs:1764-1782` (`TryOpenContainer`) has NO
        // `CoinSlot.ForceSlotState` call — the extra rank reset is removed
        // (B9). The open's own fill already ran `DoCoins`.
    }

    /// `ItemSlot.TryOpenContainer_GrantItems` (`UI/ItemSlot.cs:1806-
    /// 1865`) over the NON-boss-bag openable kinds (W4-f35): the
    /// fishing crates → the herb bag → the can of worms → the oyster →
    /// the goodie bag → the chillet egg → the Lock Box (the Golden Key
    /// CONSUME gate) → the Shadow Lockbox (the Shadow Key PRESENCE
    /// gate) → the Present → the legacy presents, in the C# else-if
    /// order. A refused key gate returns WITHOUT the stack decrement /
    /// sound / cooldown (`:1838-1841/:1846-1849` return false).
    fn open_container_click(&mut self, slot: usize) {
        let kind = self.inventory[slot].kind;
        if kind == 0 || self.inventory[slot].count == 0 {
            return;
        }
        let remix = self.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
        let ftw = self
            .world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let mut rng = std::mem::replace(self.rngs.global(), tr_core::UnifiedRandom::default());
        if crate::fishing_crates::is_fishing_crate(kind) {
            // `:1812-1815` — the crate trees read `WorldGen.Skyblock.lowTiles`
            // (`Player.cs:9153-9156`); the world's load-time census
            // (`World::scan_skyblock_low_tiles`) now feeds it (was hard-wired
            // false). The crate open hands each grant to the inline sink
            // (`OpenFishingCrate`'s `QuickSpawnItem` order, `Player.cs:7174-
            // 7178`) so the fill chime's pitch draw sits between the rolls.
            let env = crate::fishing_crates::CrateEnv {
                remix,
                skyblock_low_tiles: self.world.skyblock_low_tiles,
            };
            let mut sink = BagFillSink { app: &mut *self };
            crate::fishing_crates::open_fishing_crate(kind, &env, &mut rng, &mut sink);
        } else if kind == 3093 {
            let mut sink = BagFillSink { app: &mut *self };
            crate::misc_bags::open_herb_bag(&mut rng, &mut sink); // `:1816-1819`
        } else if kind == 4345 {
            let mut sink = BagFillSink { app: &mut *self };
            crate::misc_bags::open_can_of_worms(&mut rng, &mut sink); // `:1820-1823`
        } else if kind == 4410 {
            let mut sink = BagFillSink { app: &mut *self };
            crate::misc_bags::open_oyster(&mut rng, &mut sink); // `:1824-1827`
        } else if kind == crate::presents::GOODIE_BAG {
            let mut sink = BagFillSink { app: &mut *self };
            crate::presents::open_goodie_bag(&mut rng, &mut sink); // `:1828-1831`
        } else if kind == 6142 {
            let mut sink = BagFillSink { app: &mut *self };
            crate::misc_bags::open_chillet_egg(&mut rng, &mut sink); // `:1832-1835`
        } else if kind == 3085 {
            // `:1836-1843` — the Golden Key CONSUME gate
            // (`ConsumeItem(327, reverseOrder: false, includeVoidBag:
            // true)`): the 58-slot scan then the OPEN void bag. A miss
            // refuses the whole open (no decrement, no sound).
            // The open-bag half is the live `useVoidBag()` scan of the
            // carried 4131 (`Player.cs:23171-23180`), not the per-tick
            // `IsVoidVaultEnabled` copy (that one is derived from the
            // same scan one tick earlier, `Player.cs:24552`).
            let vault_open = crate::chest::use_void_bag(self);
            let carry: Vec<ItemSlot> = self
                .inventory
                .iter()
                .chain(self.equip.coins.iter())
                .chain(self.equip.ammo.iter())
                .copied()
                .collect();
            let vault = if vault_open {
                self.player.as_ref().map(|p| &p.banks[3])
            } else {
                None
            };
            match crate::misc_bags::consume_item_loc(327, &carry, vault) {
                None => {
                    *self.rngs.global() = rng;
                    return;
                }
                Some(crate::misc_bags::CarryLoc::Inventory(i)) => {
                    if i < crate::item::INV {
                        self.inventory[i].count -= 1;
                        if self.inventory[i].count == 0 {
                            self.inventory[i] = EMPTY_SLOT;
                        }
                    } else if i < crate::item::INV + 4 {
                        let c = &mut self.equip.coins[i - crate::item::INV];
                        c.count -= 1;
                        if c.count == 0 {
                            *c = EMPTY_SLOT;
                        }
                    } else {
                        let a = &mut self.equip.ammo[i - crate::item::INV - 4];
                        a.count -= 1;
                        if a.count == 0 {
                            *a = EMPTY_SLOT;
                        }
                    }
                }
                Some(crate::misc_bags::CarryLoc::VoidBag(i)) => {
                    if let Some(p) = self.player.as_mut() {
                        p.banks[3][i].count -= 1;
                        if p.banks[3][i].count == 0 {
                            p.banks[3][i] = EMPTY_SLOT; // `TurnToAir` (`:9303`)
                        }
                    }
                }
            }
            let mut sink = BagFillSink { app: &mut *self };
            crate::misc_bags::open_lock_box(remix, ftw, &mut rng, &mut sink);
        } else if kind == 4879 {
            // `:1844-1851` — the Shadow Key PRESENCE gate
            // (`HasItemInInventoryOrOpenVoidBag(329)`, `Player.cs:55918-
            // 55929`): NOT consumed. As with the Golden Key, the open-bag
            // half is the live `useVoidBag()` 4131 scan, not the derived
            // `void_vault_enabled` copy.
            let has_in_inv = self
                .inventory
                .iter()
                .chain(self.equip.coins.iter())
                .chain(self.equip.ammo.iter())
                .any(|s| s.count > 0 && s.kind == 329);
            let has_in_vault = crate::chest::use_void_bag(self)
                && self
                    .player
                    .as_ref()
                    .is_some_and(|p| p.banks[3].iter().any(|s| s.count > 0 && s.kind == 329));
            if !has_in_inv && !has_in_vault {
                *self.rngs.global() = rng;
                return;
            }
            let mut sink = BagFillSink { app: &mut *self };
            crate::misc_bags::open_shadow_lockbox(remix, &mut rng, &mut sink);
        } else if kind == crate::presents::PRESENT {
            let hard_mode = self.world.hard_mode;
            let mut sink = BagFillSink { app: &mut *self };
            crate::presents::open_present(hard_mode, &mut rng, &mut sink);
        // `:1852-1855`
        } else if crate::presents::is_legacy_present(kind) {
            let hard_mode = self.world.hard_mode;
            let mut sink = BagFillSink { app: &mut *self };
            crate::presents::open_legacy_present(hard_mode, &mut rng, &mut sink);
        // `:1856-1863`
        } else {
            *self.rngs.global() = rng;
            return; // `:1858-1861` — not an openable kind
        }
        // Every opener hands each grant to the inline `BagFillSink`
        // (`QuickSpawnItem`'s `GetOrDropItem` fill + chime pitch draw run at
        // the C# call point, between the bag's own `Main.rand` rolls).
        self.finish_container_open(slot, &mut rng);
        *self.rngs.global() = rng;
    }

    /// `DrawInterface_38_MouseCarriedObject`'s click tail (`Main.cs:46347-
    /// 46414`), run AFTER the `DrawInventory` arms: layer 27 (Inventory,
    /// `Main.cs:46003-46007`) precedes layer 38 (Mouse Item / NPC Head,
    /// `:46063-46067`). A non-air carried item drops the housing head silently
    /// (`:46349-46352`); otherwise the head's right-drop / left world click
    /// runs (`:46383-46412`).
    fn finish_carried_housing_head_click(&mut self, left: bool, right_edge: bool) {
        if self.mouse_npc_type <= -1 {
            return;
        }
        if self.mouse_item.count > 0 {
            // `SetMouseNPC(-1, -1)` (`Main.cs:46352`).
            self.mouse_npc_index = -1;
            self.mouse_npc_type = -1;
            return;
        }
        self.handle_carried_housing_head(left, right_edge);
    }

    pub(crate) fn handle_inventory_clicks(&mut self) {
        let left = self.ui_left_press;
        let right_edge = self.ui_right_press;
        // `ItemSlot.RightClick` reads `Main.mouseRight` (`:1654`), not the
        // press edge: the held state drives the paced one-per-transfer pickup
        // (`:1700-1713`). `right_edge` gates only the swap / open / vanity
        // arms that the C# runs on `mouseRightRelease`; there is no
        // place-one / merge-one arm anywhere (`:1678-1691`).
        let right = right_edge || self.place_down;
        self.ui_left_press = false;
        self.ui_right_press = false;
        // `ItemSlot.LeftClick`/`RightClick` refuse every slot interaction while
        // `Main.LocalPlayerHasPendingInventoryActions()` (`ItemSlot.cs:888-891`,
        // `:1616-1619`; `Main.cs:43731-43738` — an armed banner-claim
        // `FakeCursorItem`).
        if local_player_has_pending_inventory_actions(self) {
            return;
        }
        // `PlayerInput.IgnoreMouseInterface` (`PlayerInput.cs:406-421`): every
        // `DrawInventory` slot/widget hit test is gated on it (`Main.cs:42104`,
        // `:42116`, `:42173`, ...) — while the local player is using/reusing/
        // channelling an item and the game is not paused the interface ignores
        // the pointer (and `ItemSlot.Handle` is never reached, so the
        // `newAndShiny` clear below is skipped too).
        if self.ignore_mouse_interface() {
            return;
        }
        // `ItemSlot.LeftClick`/`RightClick` clear `newAndShiny` on every
        // handled slot (`ItemSlot.cs:893`/`:1621`), which only runs while the
        // inventory is open (`ItemSlot.Handle` at `Main.cs:42123` for the
        // hovered grid cell); the closed hotbar only draws (`ItemSlot.Draw`
        // ctx 13, `Main.cs:44783`), so a mere hover there must not consume
        // the glow (a13/a13-146).
        if self.inventory_open {
            if let Some(slot) = self.slot_at_mouse() {
                if slot < crate::item::INV {
                    self.new_and_shiny[slot] = false;
                }
            }
        }
        // `ItemSlot.Handle(shop.item, 15, slot)` runs every frame for the
        // hovered shop cell (`Main.cs:42911`): a held LMB survives the
        // press-edge refusal (`ItemSlot.cs:900`) and reaches the ctx-15
        // `HandleShopSlot` repeat-buy (`:928-931`, `:2020`), so the shop
        // probe below must stay reachable while `mine_down` is held.
        // The closed hotbar (`!inventory_open`) reads the HELD left button
        // below (`GUIHotbarDrawInner`'s `mouseLeft`, `Main.cs:44766`), so a
        // held button keeps the handler alive even without a fresh press edge.
        if !left
            && !right
            && !(self.mine_down
                && (!self.inventory_open || self.shop_slot_at_mouse().is_some()))
        {
            return;
        }
        // `DrawNPCHousesInUI`'s cell click (`Main.cs:42058-42070`): the
        // housing page's heads pick up onto the cursor — the "?" cell arms
        // the housing query, an NPC head arms its relocation. Runs inside
        // `DrawInventory`, i.e. before the carried-head pass below, and
        // consumes the press (`mouseLeftRelease = false`, `:42069`).
        if left
            && self.inventory_open
            && self.equip_page == 1
            && (self.mouse_item.kind == 0 || self.mouse_item.count == 0)
        {
            let (sw, sh) = self.hud_screen_size();
            let screen = Vec2::new(sw, sh);
            let base_y = ui::inventory::equip_page_base_y(
                screen.y,
                self.main_m_h(),
                ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()),
            );
            let cells = ui::housing::layout(
                &ui::housing::heads_for(&self.npcs),
                [screen.x, screen.y],
                base_y,
                0.85,
            );
            if let Some((head, npc)) =
                ui::housing::hover(&cells, [self.hud_pointer().x, self.hud_pointer().y], 0.85)
            {
                self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:42060`)
                if head == ui::housing::HOUSING_QUERY {
                    // `SetMouseNPC_ToHousingQuery()` (`:42063`).
                    self.mouse_npc_index = -1;
                    self.mouse_npc_type = 0;
                } else if let Some(i) = npc {
                    // `SetMouseNPC(num7, Main.npc[num7].type)` (`:42067`).
                    self.mouse_npc_index = i as i32;
                    self.mouse_npc_type = self.npcs[i].kind.net_id();
                }
                return;
            }
        }
        // `DrawInterface_38_MouseCarriedObject` (`Main.cs:46347-46414`) runs
        // AFTER `DrawInventory` (layer 27 `Main.cs:46003-46007` precedes layer
        // 38 `:46063-46067`): the inventory arms below consume the press
        // first, and the carried housing head is resolved by
        // `finish_carried_housing_head_click` at the unconsumed tails.
        // `Main.DrawPVPIcons`'s click handling (`Main.cs:42678-42694`, `:42724-42767`):
        // the PVP toggle and the six team cells. Both sit inside the open
        // inventory (`DrawInventory`'s tail, `:41003`) and consume the press
        // before the slot grid. The gates, in the C# order: the
        // `hostile`/`team` change needs `teamCooldown == 0`; the team change
        // also needs the cell to hold a different team and
        // `Player.TeamChangeAllowed()` (a `return true` stub in 1.4.5.8,
        // `Player.cs:4517-4520`, kept as the gate it is).
        if left && self.inventory_open {
            let (sw, sh) = self.hud_screen_size();
            let screen = Vec2::new(sw, sh);
            // `Main.mH` as `frame()` hands it to the draw (`Main.cs:45771-45783`).
            let m_h = self.main_m_h();
            // `Main.cs:41426-41460`: the accessory "hide the visuals" ticks beside
            // the accessory column. Checked before the slots because the C# tick
            // box sits over the slot's right edge, and gated on
            // `Main.mouseItem.IsAir` exactly like the draw.
            // The ticks live only on the equipment page: the misc page
            // (`EquipPage == 2`) and the housing page (`== 1`) draw no accessory
            // column (`Main.cs:41172`, `:41368`).
            if self.equip_page == 0 {
                let tick = self
                    .lookups
                    .ui_tick_on
                    .as_ref()
                    .map(|s| (s.width as f32, s.height as f32))
                    .unwrap_or((16.0, 16.0));
                let base_y = ui::inventory::equip_page_base_y(
                    screen.y,
                    m_h,
                    ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()),
                );
                let air = self.mouse_item.kind == 0 || self.mouse_item.count == 0;
                if let Some(i) = ui::inventory::accessory_tick_click(
                    screen,
                    base_y,
                    self.hud_pointer(),
                    tick,
                    air,
                    ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()),
                ) {
                    if let Some(p) = self.player.as_mut() {
                        p.hide_visible_accessory[i] = !p.hide_visible_accessory[i];
                    }
                    // `SoundEngine.PlaySound(12)` (`Main.cs:41438`).
                    self.audio.play_menu("Menu_Tick");
                    // `NetMessage.SendData(4, -1, -1, null, myPlayer)` under
                    // `netMode == 1` (`Main.cs:42532-42535`): `4 PlayerInfo`
                    // already carries `hide_visible_accessory`
                    // (`own_player_info`); single-player and host are no-ops,
                    // like the misc-tick sends (`:41250-41253`).
                    self.send_player_info();
                    return;
                }
            }
            let state = self.pvp_icon_state();
            // `Main.cs:43810,43855`: both PVP/team hover tests carry
            // `!PlayerInput.IgnoreMouseInterface`, so an item in use suppresses
            // the icon presses.
            let pvp_hit = if self.ignore_mouse_interface() {
                None
            } else {
                ui::chrome::pvp_hit(
                    screen,
                    self.equip_page,
                    m_h,
                    &state,
                    self.hud_pointer(),
                    ui::chrome::pvp_team_cell(&self.lookups),
                )
            };
            if let Some(hit) = pvp_hit {
                // The gate chain (`:42689-42694`, `:42753-42767`) is
                // `ui::chrome::pvp_click`'s job — this arm is the effect.
                match ui::chrome::pvp_click(&state, &hit) {
                    Some(ui::chrome::PvpClick::ToggleHostile) => {
                        self.team_cooldown = ui::chrome::TEAM_COOLDOWN_LEN;
                        self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
                        let hostile = if let Some(p) = self.player.as_mut() {
                            p.hostile = !p.hostile;
                            p.hostile
                        } else {
                            false
                        };
                        // `NetMessage.SendData(30, -1, -1, null, myPlayer)`
                        // (`Main.cs:42694`) — W4-c28: the send trigger now
                        // rides the flip (the role match is SendData's own
                        // netMode gate; SP drops it). The host apply/relay +
                        // chat are g48's lane.
                        self.send_toggle_pvp(hostile);
                    }
                    Some(ui::chrome::PvpClick::SetTeam(i)) => {
                        self.team_cooldown = ui::chrome::TEAM_COOLDOWN_LEN;
                        self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
                        if let Some(p) = self.player.as_mut() {
                            p.team = i;
                        }
                        // `Main.cs:43897-43904`: `SendData(157)` when
                        // `netMode != 0`, else with the team-based-spawns seed
                        // the single-player `Spawn(TeamSwap)`. `send_team_change`
                        // owns the send decision (`157`); the SP respawn is the
                        // same local Player.Spawn seam the `158 ExtraSpawnLoaded`
                        // arm runs (`spawn_recall`, `Player.cs:37882-38058`:
                        // team-anchor position pick, velocity/fall reset,
                        // `SetTalkNPC(-1)`, immuneTime = 60).
                        self.send_team_change(i as u8);
                        if matches!(self.net, NetRole::Off)
                            && self
                                .world
                                .micro_seeds
                                .contains(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS)
                        {
                            crate::recall_teleport::spawn_recall(self);
                        }
                    }
                    None => {}
                }
                return;
            }
            // `Main.DrawPageIcons`' click handling (`Main.cs:42828-42858`): the
            // three equipment-page tabs. Pressing the selected tab falls back to
            // page 0; pressing another selects it. The effect is scoped to
            // `Main.EquipPageSelected` — `Main.EquipPage` is re-derived every
            // frame in `frame()` (`:42864-42867`).
            // `Main.cs:42231-42240`: `int num20 = 174 + mH;` collapsed by
            // `(int)(56f * inventoryScale * (num19 - 9))` while
            // `screenHeight < 950 && num19 >= 10` (both extra accessory rows
            // shown) BEFORE `DrawPageIcons(num20 - 32)` — the same origin the
            // draw (`ui/mod.rs`) and `mouse_interface_now` use.
            let num20 = ui::inventory::equip_page_base_y(
                screen.y,
                m_h,
                ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()),
            );
            // `Main.cs:42793`: tab 2 accepts a held dye (`Main.mouseItem.dye >
            // 0`) — the click gate must see the same bit as the draw (B1).
            // `ITEMS.get`: an unknown kind reads `dye = 0` like the C# field
            // (no panic on an out-of-range kind).
            let mouse_item_is_dye = crate::itemdata::ITEMS
                .get(self.mouse_item.kind as usize)
                .is_some_and(|d| d.dye > 0);
            if let Some(tab) = ui::chrome::page_tab_hit(
                screen,
                num20 - 32.0,
                self.hud_pointer(),
                (self.mouse_item.kind, self.mouse_item.count),
                mouse_item_is_dye,
                ui::chrome::page_tab_sizes(&self.lookups),
                self.ignore_mouse_interface(),
            ) {
                if tab == 3 {
                    // `Main.DrawPageIcons`' capture-mode arm (`Main.cs:43966-43993`,
                    // F499 c0065): `CaptureModeDisabled` silences it (`flag =
                    // false`, `:43968-43970`); otherwise
                    // `CaptureManager.Instance.Active = true` (the setter runs
                    // `ToggleCamera(true)`, whose activation edge plays 10 —
                    // `CaptureManager.cs:29-42`, `CaptureInterface.cs:1054-1074`),
                    // `blockMouse = true` (`:43979`), then `PlaySound(10)` at
                    // `:43992`. `PlayerInput.UsingGamepad` is always false in
                    // the port (keyboard-only, `docs/ANALYSIS.md`), so the
                    // `QuickScreenshot` arm (`:43972-43975`) is unreachable.
                    if !self.capture.capture_mode_disabled {
                        if let Some(cue) = self.capture.set_active(true) {
                            self.audio.play_menu(cue);
                        }
                        self.block_mouse = true;
                        self.audio.play_menu("Menu_Open"); // `SoundEngine.PlaySound(10)` (`:43992`)
                    }
                } else if let Some(sel) = ui::chrome::page_tab_click(tab, self.equip_page_selected)
                {
                    self.equip_page_selected = sel;
                    // `SoundEngine.PlaySound(10)` (`:42857`) — the port's cue.
                    self.audio.play_menu("Menu_Open");
                }
                return;
            }
        }
        // `Main.cs:41087-41120`: the map-style icon row's clicks — one-shot on
        // the press (`Main.mouseLeft && Main.mouseLeftRelease`), only while the
        // inventory is open (their home is `DrawInventory`, `:41055`) and the
        // map system is enabled (`:41056`'s `Main.mapEnabled` wraps the row).
        // A hit consumes the press and returns before the slot handling.
        // W4-g21: the row's `PlaySound(10)/(12)` (`:41100,41109-41119`) now
        // play — k0 the fullscreen-map open is sound 10 (`Menu_Open`), k1/2/3
        // the style switches are sound 12 (`Menu_Tick`), each AFTER its state
        // write exactly like the C#.
        // `PlaySound(10)/(12)` (`:41100,41109-41119`) — the cues ARE loaded
        // (`audio.rs`'s Menu_Open/Menu_Tick, `SoundID.cs` 10/12).
        if left
            && self.inventory_open
            && self.settings.map_enabled
            && !self.ignore_mouse_interface()
        {
            let (sw, sh) = self.hud_screen_size();
            let screen = Vec2::new(sw, sh);
            // `Main.cs:42173` compares the int `Main.mouseX`/`mouseY` (F4) —
            // the same truncation the draw's hover box uses; the hover is
            // gated `!PlayerInput.IgnoreMouseInterface`.
            let pointer = self.hud_pointer();
            let (mx, my) = (pointer.x as i32, pointer.y as i32);
            for k in 0..4usize {
                let [x, y] = ui::chrome::map_icon_rect(k, screen);
                let (x, y) = (x as i32, y as i32);
                // `Main.cs:42173`: inclusive on all four edges.
                if mx >= x
                    && mx <= x + ui::chrome::MAP_ICON_HIT[0] as i32
                    && my >= y
                    && my <= y + ui::chrome::MAP_ICON_HIT[1] as i32
                {
                    if k == 0 {
                        // `Main.cs:41095-41104`: close the inventory, open the
                        // fullscreen map. `set_open(true)` already resets the
                        // scale to `2.5` and arms the recentre (`Main.cs:41101,
                        // 41104`, `crates/tr-app/src/map.rs:451-457`);
                        // `SetTalkNPC(-1)` (`:41098`) clears the dialog; the
                        // `npcChatCornerItem = 0` write has no port state.
                        self.inventory_open = false;
                        // `Main.cs:41098` — `SetTalkNPC(-1)` resets the shopping
                        // latches too (`shop_mood = 1.0`, `NotInShop`).
                        self.set_talk_npc(None);
                        // `SoundEngine.PlaySound(10)` (`:41100`) — AFTER the
                        // inventory close + `SetTalkNPC(-1)`, BEFORE the
                        // fullscreen-map state writes.
                        self.audio.play_menu("Menu_Open");
                        if let Some(m) = self.map.as_mut() {
                            m.set_open(true);
                        }
                    } else {
                        // `Main.cs:41106-41120`: `k == 1/2/3` ->
                        // `Main.mapStyle = 0/1/2`, each followed by
                        // `SoundEngine.PlaySound(12)` (`:41109/:41114/:41119`).
                        // NOTHING else: the style icons never close the
                        // inventory nor open the fullscreen map (that is the
                        // k == 0 arm only, `:41095-41104`).
                        self.map_style = k as i32 - 1;
                        self.audio.play_menu("Menu_Tick");
                    }
                    return;
                }
            }
        }
        // The reforge menu regions (`Main.cs:41639-41641` button, `:41673`
        // slot): the (50, 270) input slot and the (120, 310) button centre
        // (strict ±15). Neither rides `Main.mH` — the reforge block uses the
        // literal coordinates (`Main.cs:41581-41582`); a hit consumes the
        // press before the slot grid.
        if self.inventory_open && self.in_reforge_menu {
            let cell = self
                .lookups
                .ui_back
                .map(|b| b.width as f32)
                .unwrap_or(52.0);
            let (mx, my) = (self.hud_pointer().x, self.hud_pointer().y);
            let mouse = Vec2::new(mx, my);
            if left
                && !local_player_has_pending_inventory_actions(self)
                && ui::inventory::reforge_slot_hit(mouse, cell)
            {
                if self.cursor_override == CURSOR_CHAT {
                    // `OverrideLeftClick`'s cursor-2 arm (`ItemSlot.cs:709-715`):
                    // the Alt+chat share appends the reforge slot's tag and
                    // consumes the press before the cursor-7 / movement arms.
                    let item = self.reforge_slot;
                    self.share_item_to_chat(&item);
                } else if self.cursor_override == CURSOR_UNEQUIP {
                    // `OverrideLeftClick`'s cursor-7 arm (`ItemSlot.cs:749-771`)
                    // over the ctx-5 reforge slot (`Main.cs:42771`, F499 c0075):
                    // the `GetItem(QuickTransferFromSlot)` transfer + sound 12.
                    let mut item = self.reforge_slot;
                    self.quick_transfer_slot_to_backpack(&mut item);
                    self.reforge_slot = item;
                    if self.reforge_slot.count == 0 {
                        // `inv[slot] = GetItem(...)` (`ItemSlot.cs:765`) turns a
                        // drained slot to air — its favourite clears.
                        self.reforge_favorite = false;
                    }
                } else if self.swing <= 0.0 && self.item_time <= 0.0 {
                    // `ItemSlot.cs:894-898` — a press edge refuses the movement
                    // action while `itemAnimation != 0 || itemTime != 0`; only
                    // the cursor-7 `OverrideLeftClick` arm above runs before it.
                    self.reforge_slot_click();
                }
                return;
            }
            // `ItemSlot.Handle(ref reforgeItem, 5)` (`Main.cs:42771`) also runs
            // `RightClick` (`ItemSlot.cs:564-566`, `:1614-1691`): context 5
            // passes the `:1632` gate and reaches the `:1678-1691` pickup loop
            // (stackSplit <= 1, one `superFastStack + 1` pickup per frame onto
            // the cursor, sound 12, split cooldown refresh).
            if right && ui::inventory::reforge_slot_hit(mouse, cell) {
                // `:1622-1625` — `RightClick` returns while itemAnimation > 0.
                if self.swing <= 0.0
                    && self.stack_split <= 1
                    && self.reforge_slot.kind != 0
                    && self.reforge_slot.count != 0
                {
                    self.reforge_slot = self.right_click_split(self.reforge_slot, 5, 0);
                }
                return;
            }
            if left
                && !self.ignoring_mouse_interface()
                && self.reforge_slot.kind != 0
                && ui::inventory::reforge_button_hit(mouse)
            {
                self.reforge_click();
                return;
            }
        }
        // The shop grid (`Main.cs:41799-41818`): the cells set
        // `mouseInterface` and run `ItemSlot.Handle(shop.item, 15, slot)`
        // for the hovered cell — the press is consumed even when the
        // stack-split gate transfers nothing this frame (the C#'s
        // `mouseInterface` suppresses the world use). The block draws
        // after the reforge inline block and before `ChestUI.Draw`
        // (`:41831`), so it takes the pointer ahead of the bank/trash/
        // equipment arms below (its (73, 258) rect overlaps the bank
        // panel's — the shop wins, exactly like the C#'s draw order).
        if let Some(slot) = self.shop_slot_at_mouse() {
            // `LeftClick`'s `num == 3` buy arm survives the press-edge
            // refusal (`ItemSlot.cs:928-931`), so the held left keeps buying
            // at the `stackSplit` cadence (F5).
            self.shop_slot_click(slot, left, self.mine_down, right);
            return;
        }
        // The transfer buttons (M3-STORE-2, `ChestUI.cs:282-307`'s click
        // dispatch): LootAll/DepositAll/QuickStack/Restock over the open
        // bank. A hit consumes the press before the slot grid. The whole
        // surface (and its clicks) is hidden while `NewCraftingUI.Visible`
        // (`ChestUI.cs:81` — a10-s03-1), so the probe carries the same gate.
        if self.inventory_open && !self.crafting_open {
            let chest_open = self
                .player
                .as_ref()
                .map(|p| p.chest)
                .unwrap_or(crate::bank::CHEST_CLOSED);
            if let Some(bi) = crate::bank::bank_for_chest(chest_open) {
                if let Some(id) = ui::inventory::bank_button_at(
                    &self.lookups,
                    self.hud_pointer(),
                    &self.chest_button_scales,
                    &self.chest_button_hovered,
                ) {
                    if left {
                        let Some(p) = self.player.as_mut() else {
                            return;
                        };
                        let favs = self.favorite_slots.clone();
                        let fav = move |i: usize| favs.contains(&i);
                        // S1-P-i43 — the transfer cues ride the bare-`Main.rand`
                        // stand-in (the click handler runs outside every
                        // SwapRandom block, the `quick_transfer_from_slot`
                        // precedent); snapshot it across the `p` borrow.
                        let mut rng = std::mem::replace(
                            self.rngs.global(),
                            tr_core::UnifiedRandom::default(),
                        );
                        // W4-g56 — the Sort-feedback glow pairs, collected
                        // under the `p` borrow and applied to `slot_glow`
                        // after it ends (the disjoint-field borrow).
                        let mut sort_glow: Vec<(usize, f32)> = Vec::new();
                        match id {
                            // `ChestUI.LootAll`'s bank arm (:417-473) —
                            // `LootAllFromBank` is the default settings
                            // (`GetItemSettings.cs:55`): no vault arm, so
                            // `None` (the overflow stays in the bank).
                            // W4-g56 — the void-vault arm (`:447-460`) skips
                            // the FAVORITED slots (`!player.bank4.item[l]
                            // .favorited`, `:451`); the other banks' items
                            // cannot favorite, so the gate is theirs too
                            // (a no-op).
                            0 => {
                                if chest_open == -5 {
                                    // The favorited stacks park outside the
                                    // drain, then return to their slots.
                                    let mut parked = [crate::item::EMPTY_SLOT; crate::bank::BANK_SLOTS];
                                    for i in 0..crate::bank::BANK_SLOTS {
                                        if p.vault_favorites[i] {
                                            parked[i] = p.banks[bi][i];
                                            p.banks[bi][i] = crate::item::EMPTY_SLOT;
                                        }
                                    }
                                    crate::bank::loot_all_with_favorites(
                                        &mut p.banks[bi],
                                        &mut self.inventory,
                                        &mut self.equip.coins,
                                        &mut self.equip.ammo,
                                        None,
                                        &fav,
                                        &mut self.audio,
                                        &mut rng,
                                        &mut self.favorite_slots,
                                    );
                                    for i in 0..crate::bank::BANK_SLOTS {
                                        if p.vault_favorites[i] {
                                            p.banks[bi][i] = parked[i];
                                        }
                                    }
                                } else {
                                    crate::bank::loot_all_with_favorites(
                                        &mut p.banks[bi],
                                        &mut self.inventory,
                                        &mut self.equip.coins,
                                        &mut self.equip.ammo,
                                        None,
                                        &fav,
                                        &mut self.audio,
                                        &mut rng,
                                        &mut self.favorite_slots,
                                    );
                                }
                            }
                            // `ChestUI.DepositAll` (`:540-659`) — the
                            // MoveCoins pre-pass runs for every container
                            // kind (:543-562).
                            1 => {
                                crate::bank::move_coins(
                                    &mut p.banks[bi],
                                    &mut self.inventory,
                                    &mut self.equip.coins,
                                    &mut self.equip.ammo,
                                    &fav,
                                    &mut self.audio,
                                    &mut rng,
                                );
                                crate::bank::deposit_all(
                                    &mut p.banks[bi],
                                    &mut self.inventory,
                                    &fav,
                                    &mut self.audio,
                                    &mut rng,
                                );
                            }
                            // `ChestUI.QuickStack`'s bank arm (:670-685) —
                            // the MoveCoins pre-pass rides the dispatch
                            // (hoisted out of `quick_stack`, M3-CHEST-INT).
                            2 => {
                                crate::bank::move_coins(
                                    &mut p.banks[bi],
                                    &mut self.inventory,
                                    &mut self.equip.coins,
                                    &mut self.equip.ammo,
                                    &fav,
                                    &mut self.audio,
                                    &mut rng,
                                );
                                crate::bank::quick_stack(
                                    &mut p.banks[bi],
                                    &mut self.inventory,
                                    &mut self.equip.coins,
                                    &fav,
                                    &mut self.audio,
                                    &mut rng,
                                );
                            }
                            // W4-g56 — the bank Sort row (id 4,
                            // `ItemSorting.SortChest`, `ItemSorting.cs:
                            // 1573-1597`): every container kind sorts its
                            // own slots; the damage-ranked layer order reads
                            // the local player's class multipliers (the
                            // world-chest `chest_sort_click` precedent).
                            4 => {
                                let mult = [
                                    p.melee_damage,
                                    p.ranged_damage,
                                    p.magic_damage,
                                    p.minion_damage,
                                ];
                                // The void vault (bi == 3, chest -5) can hold
                                // favorited stacks (`canFavoriteAt[32]`);
                                // C# `ItemSorting.Sort` excludes
                                // `!item.favorited` slots from items_to_sort
                                // and the write-back slots
                                // (`ItemSorting.cs:1449`), leaving the stars
                                // on their slots. The other banks' slots are
                                // never favorited.
                                if bi == 3 {
                                    let vault_fav = p.vault_favorites;
                                    sort_glow = crate::item_sorting::sort_fav(
                                        &mut p.banks[bi],
                                        &[],
                                        true,
                                        mult,
                                        &|i| vault_fav[i],
                                    );
                                } else {
                                    sort_glow =
                                        crate::item_sorting::sort_chest(&mut p.banks[bi], mult);
                                }
                            }
                            _ => {
                                let _ = crate::bank::restock(
                                    &mut p.banks[bi],
                                    &mut self.inventory,
                                    &mut self.equip.ammo,
                                    &fav,
                                    &mut self.audio,
                                    &mut rng,
                                );
                            }
                        }
                        *self.rngs.global() = rng;
                        // W4-g56 — the Sort-feedback glow (`ItemSorting.cs:
                        // 1586`, `chest != -1` true): arm the chest glow pair
                        // per written slot (the `p` borrow has ended).
                        for (slot, hue) in sort_glow {
                            self.slot_glow.set_glow(slot, hue, true);
                        }
                        return;
                    }
                }
            }
        }
        // The bank panel's slots (M3-STORE-1, `ChestUI.Draw`'s context-4
        // grid): the same held/target merge as the grid rows below —
        // `ItemSlot.Handle`'s swap/stack/split semantics. `ChestUI.cs:81`
        // hides the grid while `NewCraftingUI.Visible` (a10-s03-1). The
        // `ItemSlot.LeftClick`/`RightClick` head gate (`ItemSlot.cs:888-891`,
        // `:1616-1619`) refuses the clicks while pending actions are armed.
        if self.inventory_open
            && !self.crafting_open
            && !local_player_has_pending_inventory_actions(self)
        {
            let chest_open = self
                .player
                .as_ref()
                .map(|p| p.chest)
                .unwrap_or(crate::bank::CHEST_CLOSED);
            if let Some(bank_idx) = (crate::bank::bank_for_chest(chest_open)).and_then(|_| {
                ui::inventory::bank_slot_at(&self.lookups, self.hud_pointer())
            }) {
                let bi = crate::bank::bank_for_chest(chest_open).unwrap();
                // `ItemSlot.LeftClick`/`RightClick` return on
                // `Main.LocalPlayerHasPendingInventoryActions()` (an armed
                // banner-claim `FakeCursorItem`, `ItemSlot.cs:888-891`/
                // `:1616-1619`): every bank/vault arm stands down while pending.
                if local_player_has_pending_inventory_actions(self) {
                    return;
                }
                // `OverrideLeftClick`'s cursor-2 arm (`ItemSlot.cs:737-743`).
                // The `canShareAt` gate already ran in `evaluate_cursor_override`
                // (`chest.rs:2230` lists context 4 too), so a ctx-4 bank cell
                // shares exactly like the vault's ctx 32 — no `-5` gate here.
                if left && self.cursor_override == CURSOR_CHAT {
                    if let Some(item) = self.player.as_ref().map(|p| p.banks[bi][bank_idx].clone()) {
                        self.share_item_to_chat(&item);
                    }
                    return;
                }
                // W4-g56 — the void vault's Alt+left favorite toggle
                // (`ItemSlot.cs:581-592`'s cursor-3 arm over context 32 —
                // `canFavoriteAt[32]` is true, `:358-366`): the toggle eats
                // the press before the movement arms, sound 12 on both
                // flips (`ToggleFavorited`, `:873-877`). The favorite bit
                // rides `Player.vault_favorites` (the `.plr` per-slot bools).
                if left
                    && chest_open == -5
                    && self.cursor_override == CURSOR_FAVORITE
                {
                    let toggled = self.player.as_mut().is_some_and(|p| {
                        if p.banks[bi][bank_idx].count == 0 {
                            return false; // `:607-609` — air returns first
                        }
                        p.vault_favorites[bank_idx] = !p.vault_favorites[bank_idx];
                        true
                    });
                    if toggled {
                        self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
                    }
                    return;
                }
                // `OverrideLeftClick`'s cursor-6/10 arms (`ItemSlot.cs:731-748`
                // / `:823-841`) over a ctx-4/32 bank cell: the Shift
                // quick-trash / sell, exactly like the grid arm below.
                // `set_sell_or_trash_cursor` lights them (the vault's
                // favorite gate included, `:607-609`).
                if left
                    && (self.cursor_override == CURSOR_TRASH
                        || self.cursor_override == CURSOR_SELL)
                {
                    let target = self
                        .player
                        .as_ref()
                        .map(|p| p.banks[bi][bank_idx])
                        .unwrap_or(EMPTY_SLOT);
                    if target.count > 0 {
                        if self.cursor_override == CURSOR_TRASH {
                            // `:731-748`: the Journey research pre-step
                            // (`:733-737`: clone only-finishes then the old
                            // trash stack; non-short-circuit `|`) runs before
                            // the stack replaces the trash contents (`:739`),
                            // `TrashItem` then 7, the cell turns to air and
                            // `CoinSlot.ForceSlotState` closes the arm.
                            let researched = self.cursor_trash_research(target);
                            self.equip.trash = target;
                            if let Some(p) = self.player.as_mut() {
                                p.banks[bi][bank_idx] = EMPTY_SLOT;
                                if bi == 3 {
                                    p.vault_favorites[bank_idx] = false;
                                }
                            }
                            if !researched {
                                if let Some(idx) = crate::soundid::SOUND_STYLES
                                    .iter()
                                    .position(|s| s.name == "TrashItem")
                                {
                                    self.audio.play_use_sound(
                                        idx as u16,
                                        -1.0,
                                        -1.0,
                                        0.0,
                                        self.rngs.global(),
                                    );
                                }
                            }
                            self.audio
                                .play_grab_sound(-1.0, -1.0, self.rngs.global());
                            self.coin_slot.force_slot_state(
                                bank_idx as i32,
                                if bi == 3 { 32 } else { 4 },
                                0,
                                0,
                            );
                        } else if !is_coin_kind(target.kind) {
                            // `:823-841`: SellItem pays (sound 18), else the
                            // value-0 giveaway (sound 7, the INSTANCE value);
                            // the cell turns to air.
                            let value = crate::prefix::prefixed_stats(target.kind, target.prefix)
                                .map(|s| s.value)
                                .unwrap_or(crate::itemdata::ITEMS[target.kind as usize].value);
                            let paid = self.sell_item(&target);
                            if paid > 0 || value == 0 {
                                crate::shop::add_item_to_shop(
                                    &mut self.shop_stock,
                                    &mut self.shop_sellback,
                                    &target,
                                );
                                if let Some(p) = self.player.as_mut() {
                                    p.banks[bi][bank_idx] = EMPTY_SLOT;
                                    if bi == 3 {
                                        p.vault_favorites[bank_idx] = false;
                                    }
                                }
                                if paid > 0 {
                                    self.audio.play_single_voice("Coins", -1.0, -1.0);
                                } else {
                                    self.audio
                                        .play_grab_sound(-1.0, -1.0, self.rngs.global());
                                }
                            }
                        }
                    }
                    return;
                }
                // `OverrideLeftClick`'s cursor-8 arm (`ItemSlot.cs:772-784`)
                // over a ctx-4/ctx-32 bank cell: `inv[slot] =
                // player.GetItem(inv[slot], QuickTransferFromSlot)` — the stack
                // moves out of the bank into the player's inventory; banks have
                // no net-32 sync (`chest > -1` gate, `:778`), and the arm closes
                // with `CoinSlot.ForceSlotState(slot, context, inv[slot])`
                // (`:782`).
                if left && self.cursor_override == CURSOR_FROM_CHEST {
                    let before = self
                        .player
                        .as_ref()
                        .map(|p| p.banks[bi][bank_idx])
                        .unwrap_or(EMPTY_SLOT);
                    if before.kind != 0 && before.count > 0 {
                        chest::quick_transfer_from_bank(self, bi, bank_idx);
                        let after = self
                            .player
                            .as_ref()
                            .map(|p| p.banks[bi][bank_idx])
                            .unwrap_or(EMPTY_SLOT);
                        self.coin_slot.force_slot_state(
                            bank_idx as i32,
                            if bi == 3 { 32 } else { 4 },
                            after.kind,
                            after.count,
                        );
                    }
                    return;
                }
                // The busy gates (S1-P-i48): `LeftClick` refuses the press
                // edge while `itemAnimation != 0 || itemTime != 0`
                // (`ItemSlot.cs:894-898`), AFTER `OverrideLeftClick`'s cursor
                // arms above; `RightClick` returns whenever
                // `itemAnimation > 0` (`:1622-1625`) for the bank contexts
                // 4/32 too. `App::swing` is `player.itemAnimation > 0`,
                // `App::item_time` the `player.itemTime` countdown.
                if (left && (self.swing > 0.0 || self.item_time > 0.0))
                    || (!left && self.swing > 0.0)
                {
                    return;
                }
                // Read the cell and the cursor up front so the `&mut self`
                // pickup helper never overlaps the player borrow; the cell is
                // written back once the branch settles.
                let mut target = self
                    .player
                    .as_ref()
                    .map(|p| p.banks[bi][bank_idx])
                    .unwrap_or(crate::item::EMPTY_SLOT);
                let mut held = self.mouse_item;
                // The `:1707` pickup gate: an air cursor, or the same
                // kind/prefix with cursor room.
                let can_take = held.count == 0
                    || (crate::bank::can_stack(&held, &target)
                        && held.count < crate::registry::max_stack(target.kind));
                // W4-g56 — `RightClick`'s ctx-32 swap block
                // (`ItemSlot.cs:1667-1675`): a single wearable / dye jumps
                // to its equipment row on the press edge (the ctx-0/3/4
                // ladder covers 32 too), ahead of the pickup split. The
                // `HasItemSwap` cycle (`:1646-1653`) runs first — the
                // Void Bag 4131 ↔ Closed Void Bag 5325 pair is in the set.
                if !left
                    && (held.count == 0 || !crate::bank::can_stack(&held, &target))
                    && target.count == 1
                    && target.kind > 0
                {
                    if crate::sortdata::HAS_ITEM_SWAP.get(target.kind) {
                        if right_edge {
                            if let Some(new_kind) =
                                crate::app::equip_swap::try_item_swap(&mut target)
                            {
                                if let Some(p) = self.player.as_mut() {
                                    p.banks[bi][bank_idx] = target;
                                }
                                match crate::app::equip_swap::after_item_swap_cue(new_kind) {
                                    "Unlock" => {
                                        self.audio.play_single_voice("Unlock", -1.0, -1.0);
                                    }
                                    _ => {
                                        self.audio
                                            .play_grab_sound(-1.0, -1.0, self.rngs.global());
                                    }
                                }
                                self.stack_split = 30; // `:2007`
                                self.ui_right_press = false; // `:2008`
                            }
                        }
                        return;
                    }
                    if crate::app::equip_swap::can_be_equipped(&target)
                        || registry::get(target.kind).is_some_and(|d| d.dye > 0)
                    {
                        if right_edge {
                            let mut item = target;
                            if self.swap_equip_click(None, &mut item) {
                                if let Some(p) = self.player.as_mut() {
                                    p.banks[bi][bank_idx] = item;
                                    // `EquipSwap`'s `SwapClearFavorite` clears
                                    // the source item's favourited (`:3644`), and
                                    // only the void vault (bank4, bi == 3, ctx 32)
                                    // carries a favourite bit; the ctx-4 banks
                                    // (piggy/safe/forge) have no favourite of
                                    // their own and must never touch the vault's
                                    // positional `vault_favorites[bank_idx]`.
                                    if bi == 3 {
                                        p.vault_favorites[bank_idx] = false;
                                    }
                                }
                            }
                        }
                        return;
                    }
                }
                if left {
                    // `PickItemMovementAction` (`ItemSlot.cs:1483-1492`) for
                    // ctx 4/32: `ChestUI.IsBlockedFromTransferIntoChest`
                    // (`ChestUI.cs:1283-1294`) refuses a favourited Money
                    // Trough (3213) into the piggy bank (`bank.item`, bi 0)
                    // and a favourited Void Bag (4131/5325) into the void
                    // vault (`bank4.item`, bi 3). A refused move (`result ==
                    // -1`) runs no case-0 swap, sound or `ForceSlotState`.
                    let blocked = self.mouse_favorited
                        && ((held.kind == 3213 && bi == 0)
                            || ((held.kind == 4131 || held.kind == 5325) && bi == 3));
                    if blocked {
                        return;
                    }
                    // The action-0 movement shared with the chest/inventory
                    // grids (`left_click_movement`); the C# plays 7 when an
                    // item sits on either side after the move
                    // (`ItemSlot.cs:976-983`), banks included.
                    // `MouseItemSwap` (`ItemSlot.cs:1227-1235`):
                    // `retainFavoriteOnMoveAt[4]` is false (both sides
                    // clear) while `[32]` is true (the vault cell's
                    // `vault_favorites` bit and the cursor's
                    // `mouse_favorited` travel with the stacks).
                    let slot_fav = bi == 3
                        && self
                            .player
                            .as_ref()
                            .is_some_and(|p| p.vault_favorites[bank_idx]);
                    let cursor_fav = self.mouse_favorited;
                    let (moved, slot_fav, cursor_fav) = left_click_movement_fav(
                        &mut held,
                        &mut target,
                        cursor_fav,
                        slot_fav,
                        bi == 3,
                    );
                    if moved {
                        // W4-d79 — case-7 Grab pitch + pool, bare stream
                        // (`ItemSlot.cs:982`).
                        self.audio
                            .play_grab_sound(-1.0, -1.0, self.rngs.global());
                    }
                    if bi == 3 {
                        if let Some(p) = self.player.as_mut() {
                            p.vault_favorites[bank_idx] = slot_fav;
                        }
                    }
                    self.mouse_favorited = cursor_fav;
                    // The positional grid/coin/ammo favourites: a ctx-4 move
                    // clears (`retain[4]` false), and a ctx-32 move carries the
                    // bit onto the vault/cursor item — either way an emptied
                    // inventory cell's index is stale and drops
                    // (`ItemSlot.cs:1230-1234`).
                    {
                        let App {
                            inventory,
                            equip,
                            favorite_slots,
                            ..
                        } = self;
                        favorite_slots.retain(|&f| {
                            if f < crate::item::INV {
                                inventory[f].count > 0
                            } else if f < crate::item::INV + crate::inv::COINS {
                                equip.coins[f - crate::item::INV].count > 0
                            } else if f < crate::item::INV + crate::inv::COINS + crate::inv::AMMO {
                                equip.ammo[f - crate::item::INV - crate::inv::COINS].count > 0
                            } else {
                                true
                            }
                        });
                    }
                    self.mouse_item = held;
                    // `ItemSlot.cs:988` — the case-0 tail's
                    // `CoinSlot.ForceSlotState(slot, context, inv[slot])`; the
                    // bank contexts are 4 (piggy/safe/forge) and 32 (vault)
                    // (`CoinSlot.cs:296-306` routes both to `ChestEntries`).
                    self.coin_slot.force_slot_state(
                        bank_idx as i32,
                        if bi == 3 { 32 } else { 4 },
                        target.kind,
                        target.count,
                    );
                } else if can_take && self.stack_split <= 1 && !target.is_air() {
                    // `RightClick`'s pickup block (`ItemSlot.cs:1678-1691`
                    // `:1700-1713`): the `stackSplit > 1 || inv[slot].IsAir`
                    // gate returns before the paced one-per-transfer
                    // `PickupItemIntoMouse` split; there is no place-one arm.
                    target = self.right_click_split(
                        target,
                        if bi == 3 { 32 } else { 4 },
                        bank_idx as i32,
                    );
                    // `PickupItemIntoMouse`'s tail (`ItemSlot.cs:1725`):
                    // `CoinSlot.ForceSlotState(slot, context, inv[slot])`.
                    // The bank contexts are 4 (-2..-4) and 32 (void vault).
                    self.coin_slot.force_slot_state(
                        bank_idx as i32,
                        if bi == 3 { 32 } else { 4 },
                        target.kind,
                        target.count,
                    );
                }
                if let Some(p) = self.player.as_mut() {
                    p.banks[bi][bank_idx] = target;
                    // W4-g56 — the vault cell emptied: its favorite clears
                    // (the flag rides a non-air stack — the draw gate and
                    // the C#'s `!item.IsAir && item.favorited` arm,
                    // `ItemSlot.cs:2152`; a re-stocked cell starts plain).
                    if bi == 3 && target.count == 0 {
                        p.vault_favorites[bank_idx] = false;
                    }
                }
                return;
            }
        }
        // The quick-stack-all / sort-inventory buttons (`Main.cs:42939-42986`,
        // W4-g21 batch 3 hosts 62/63/64): both ride `chest == -1 && npcShop == 0`
        // (`:42939-42976`) and the `!LocalPlayerHasPendingInventoryActions`
        // hover gate. The quick-stack button's left press runs QuickStackAllChests
        // (sound 12), its right press cycles the mode (sound 10 + SaveSettings);
        // the sort button's left press runs SortInventory (sound 12). A hit
        // consumes the press before the trash/equipment arms.
        if self.inventory_open
            && self.open_container() == -1
            && self.shop_npc.is_none()
            && !self.ignoring_mouse_interface()
            && !local_player_has_pending_inventory_actions(self)
        {
            // `Main.cs:42939`/`:42976` gate on
            // `!LocalPlayerHasPendingInventoryActions()` (`Main.cs:43731-
            // 43738`), NOT on the cursor: `FakeCursorItem` is the
            // banner-claim overlay and `Item.IsAir` stays true for its type 0
            // even with a `Main.mouseItem` held, so the old mouse-item
            // stand-in blocked an action vanilla allows (B6/a13-064); the
            // unported `CraftingRequests.HasPendingRequests` is false.
            let stack_size = self
                .lookups
                .chest_stack
                .first()
                .and_then(|s| s.as_ref())
                .map(|s| (s.width as f32, s.height as f32))
                .unwrap_or((30.0, 30.0));
            if ui::inventory::quick_stack_button_hit(self.hud_pointer(), stack_size) {
                if left {
                    self.quick_stack_all_click();
                    return;
                }
                if right_edge {
                    self.quick_stack_mode_click();
                    return;
                }
            }
            if left && ui::inventory::sort_button_hit(self.hud_pointer()) {
                self.sort_inventory_click();
                return;
            }
        }
        // The trash slot's left click (`ItemSlot.LeftClick`'s context-6 arm,
        // `ItemSlot.cs:909-917` + `:918`): with a NON-AIR cursor vanilla first
        // runs the Journey research pre-step (`:909-916`: the cursor clone
        // only-finishes | the trash cell's current stack, non-short-circuit
        // `|` -> `flag2`), zeroes the trash cell (`inv[slot].SetDefaults(0)`,
        // :916) and only then runs `MouseItemSwap(ref inv[slot], 6)` (:918),
        // so the previous trash contents are destroyed and the cursor ends
        // EMPTY. `:982` plays 7 when an item sits on either side; the separate
        // `TrashItem` cue (`:978-981`) is the post-swap EMPTY-cursor arm and
        // is suppressed when `flag2` is set. Right-click stays unported (the
        // Journey research arm).
        let trash_shifted = ui::inventory::chest_or_shop_ui_visible(
            self.open_container(),
            self.shop_npc.is_some(),
            self.crafting_open,
        );
        if left
            && self.inventory_open
            && !local_player_has_pending_inventory_actions(self)
            && self.cursor_override == CURSOR_CHAT
            && ui::inventory::trash_slot_at(&self.lookups, self.hud_pointer(), trash_shifted)
        {
            // `OverrideLeftClick`'s cursor-2 arm (`ItemSlot.cs:709-715`): the
            // Alt+chat share appends the trash slot's tag and consumes the
            // press before the cursor-7 / swap arms.
            let item = self.equip.trash;
            self.share_item_to_chat(&item);
            return;
        }
        if left
            && self.inventory_open
            && !local_player_has_pending_inventory_actions(self)
            && self.cursor_override == CURSOR_UNEQUIP
            && ui::inventory::trash_slot_at(&self.lookups, self.hud_pointer(), trash_shifted)
        {
            // `OverrideLeftClick`'s cursor-7 arm (`ItemSlot.cs:749-771`) over
            // the ctx-6 trash slot (`Main.cs:43497`, F499 c0075):
            // `inv[slot] = GetItem(inv[slot], QuickTransferFromSlot)` then
            // sound 12; the leftover stays in the trash slot. `ForceSlotState`
            // is a no-op for ctx 6 (`CoinSlot.cs:294-308`).
            let mut item = self.equip.trash;
            self.quick_transfer_slot_to_backpack(&mut item);
            self.equip.trash = item;
            return;
        }
        if left
            && self.inventory_open
            && !local_player_has_pending_inventory_actions(self)
            && ui::inventory::trash_slot_at(&self.lookups, self.hud_pointer(), trash_shifted)
        {
            // `LeftClick`'s busy gate (`ItemSlot.cs:895-897`): after
            // `OverrideLeftClick`'s cursor arms above, a left press is refused
            // while the player is using an item.
            if self.swing > 0.0 || self.item_time > 0.0 {
                return;
            }
            // `:909-917`: the Journey research pre-step runs before the
            // pre-clear - the cursor stack's clone (only when it would finish
            // the research) and the trash cell's current stack, as a
            // non-short-circuit `|`; either success sets `flag2`, which
            // suppresses the `TrashItem` cue (`:978-981`).
            let mut flag2 = false;
            if self.mouse_item.kind != 0 {
                flag2 = self.cursor_trash_research(self.mouse_item);
                self.equip.trash = EMPTY_SLOT;
            }
            self.trash_swap();
            if self.mouse_item.count > 0 || self.equip.trash.count > 0 {
                // `:978-981`: context 6 + an EMPTY cursor after the swap.
                if self.mouse_item.kind == 0 && !flag2 {
                    if let Some(idx) = crate::soundid::SOUND_STYLES
                        .iter()
                        .position(|s| s.name == "TrashItem")
                    {
                        self.audio
                            .play_use_sound(idx as u16, -1.0, -1.0, 0.0, self.rngs.global());
                    }
                }
                // W4-d79 — case-7 Grab pitch + pool, bare stream
                // (`ItemSlot.cs:982`).
                self.audio
                    .play_grab_sound(-1.0, -1.0, self.rngs.global());
            }
            return;
        }
        // The misc-page ticks (`Main.cs:41226-41283`, W4-g21 batch 2 hosts
        // 58/59): the pet/light tick (rows 0/1) and the super-cart tick (row 2)
        // are checked before the misc slot grid — the C# tick box sits over the
        // slot's right edge (`flag3`, `:41284`), gated on `mouseItem.IsAir`.
        // `Main.cs:42320-42343`/`:42353-42368`: `flag3` is set on HOVER over
        // the tick box with an air cursor regardless of which button is held,
        // and `:42370` then skips `ItemSlot.Handle` for the underlying misc
        // cell; only the left press edge (`mouseLeft && mouseLeftRelease`)
        // flips the state. `!PlayerInput.IgnoreMouseInterface` gates the tick
        // like the rest of `DrawInventory`.
        if self.inventory_open
            && self.equip_page == ui::inventory::EQUIP_PAGE_MISC
            && !self.ignore_mouse_interface()
        {
            let (sw, sh) = self.hud_screen_size();
            let base_y = ui::inventory::equip_page_base_y(
                sh,
                self.main_m_h(),
                ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()),
            );
            let tick = self
                .lookups
                .ui_tick_on
                .as_ref()
                .map(|s| (s.width as f32, s.height as f32))
                .unwrap_or((16.0, 16.0));
            let air = self.mouse_item.kind == 0 || self.mouse_item.count == 0;
            let unlocked = self.player.as_ref().is_some_and(|p| p.unlocked_super_cart);
            if let Some((m, super_cart)) = ui::inventory::misc_tick_click(
                sw, base_y, self.hud_pointer(), tick, air, unlocked,
            ) {
                if left {
                    if let Some(p) = self.player.as_mut() {
                        if super_cart {
                            // `Main.cs:41273`: `enabledSuperCart = !enabledSuperCart`.
                            p.enabled_super_cart = !p.enabled_super_cart;
                        } else if m == 0 {
                            p.toggle_pet(self.equip.misc_equips[0].kind); // `:41242`
                        } else {
                            p.toggle_light(self.equip.misc_equips[1].kind); // `:41246`
                        }
                    }
                    // `SoundEngine.PlaySound(12)` (`Main.cs:41249/:41275`).
                    self.audio.play_menu("Menu_Tick");
                    // `NetMessage.SendData(4, -1, -1, null, myPlayer)` in MP
                    // (`Main.cs:41250-41253/:41276-41279`): the port's
                    // `PlayerInfo` already carries `hide_misc` and
                    // `enabled_super_cart` (`net.rs`, `own_player_info`).
                    self.send_player_info();
                }
                // `flag3`: a tick hit (hover or click, any button) suppresses
                // `ItemSlot.Handle` for the underlying misc cell (`:42370`), so
                // the press must not also reach `equip_cell_at`.
                return;
            }
        }
        // `Main.DrawLoadoutButtons`' click arm (`Main.cs:43063`, `:43073-43076`):
        // a left press-edge on a loadout button switches the set while
        // `!PlayerInput.IgnoreMouseInterface`. The buttons draw only on the
        // equipment page (`EquipPage == 0`, `Main.cs:42483`), and sit right of
        // the armour column, so they are probed before the slots.
        if left
            && self.inventory_open
            && self.equip_page == 0
            && !self.ignoring_mouse_interface()
        {
            let (sw, sh) = self.hud_screen_size();
            let show = ui::inventory::ExtraAccessoryShow::of(self.player.as_ref());
            let base_y = ui::inventory::equip_page_base_y(sh, self.main_m_h(), show);
            let ignore = self.ignoring_mouse_interface();
            if let Some(i) = ui::loadout::button_hit(
                sw,
                base_y,
                ui::loadout::row_count(show.demon_heart, show.master),
                [self.hud_pointer().x, self.hud_pointer().y],
                ignore,
            ) {
                // `TrySwitchingLoadout` plays the 12 cue + consumes the press
                // itself (`Player.cs:5671-5673`); the press is already consumed
                // at the head of this handler.
                self.try_switching_loadout(i);
                return;
            }
        }
        // The equipment columns (`Main.cs:41288,41450,41491,41519`): armour,
        // vanity, dye and — on the misc page — the misc-equip/misc-dye pair.
        // `ItemSlot.Handle` runs for every cell `DrawInventory` draws, so the
        // press is resolved through the same `equip_cell_at` geometry the
        // hover uses.
        if self.inventory_open {
            let (sw, sh) = self.hud_screen_size();
            let screen = Vec2::new(sw, sh);
            let m_h = self.main_m_h();
            let cell = self.lookups.ui_back.map_or(52.0, |b| b.width as f32);
            // The housing page owns its own cells — `equip_cell_at` answers
            // `None` there, so it falls through to the grid probe below.
            if let Some((ctx, idx)) = ui::inventory::equip_cell_at(
                self.hud_pointer(),
                screen,
                m_h,
                self.equip_page,
                cell,
                ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()),
            ) {
                // `Main.cs:41450`/`:41491`/`:41519`: `ItemSlot.Handle(...,
                // flag6 || Main.mouseItem.IsAir)` — a shown-but-LOCKED row
                // (a stored item, no unlock) refuses the interact while the
                // cursor holds a stack; an air cursor may still lift it out.
                let show = ui::inventory::ExtraAccessoryShow::of(self.player.as_ref());
                let air = self.mouse_item.kind == 0 || self.mouse_item.count == 0;
                if show.slot_unlocked(idx) || air {
                    self.equip_slot_click(ctx, idx, left, right_edge);
                }
                return;
            }
        }
        // The coin (ctx 1) and ammo (ctx 2) rows: `Main.DrawInventory` handles
        // every cell it draws (`Main.cs:41752-41782`), and the shared grid
        // probe below knows nothing about them (`slot_at_mouse` covers the
        // 10x5 grid and the closed hotbar).
        if let Some((ctx, k)) = self.coin_ammo_at_mouse() {
            self.coin_ammo_click(ctx, k, left);
            return;
        }
        // The hotbar-lock + builder-accessory icon toggles (`Main.cs:43612-43729`,
        // W4-g21 batch 5 hosts 71/72/73): each left press flips its state and
        // plays sound 22 (`SoundID.Unlock`), consuming the press before the slot
        // grid. The hotbar-lock icon draws inside `DrawInventory` (`:42132`);
        // the block-replacement / torch-biome icons ride `DrawBuilderAccToggles`
        // (`:48901-48914`) and gate on `playerInventory`. Every hover box carries
        // `!PlayerInput.IgnoreMouseInterface` (`:43624`, `:43669`, `:43709`).
        if left && self.inventory_open {
            let push_up = ui::chrome::builder_accs_count_to_show(
                self.player.as_ref().is_some_and(|p| p.info_acc_mech_show_wires),
                self.player.as_ref().is_some_and(|p| p.ruler_line),
                self.player.as_ref().is_some_and(|p| p.ruler_grid),
                self.player.as_ref().is_some_and(|p| p.auto_actuator),
                self.player.as_ref().is_some_and(|p| p.auto_paint),
                self.player.as_ref().is_some_and(|p| p.unlocked_biome_torches),
            ) >= 10;
            if ui::chrome::hotbar_lock_hit(
                &self.lookups,
                push_up,
                self.hud_pointer(),
                self.ignore_mouse_interface(),
            ) {
                if let Some(p) = self.player.as_mut() {
                    p.hb_locked = !p.hb_locked; // `:43640`
                }
                // `SoundEngine.PlaySound(22)`: case 22 is the single-voice
                // Stop/re-create pool (`LegacySoundPlayer.cs:772-781`).
                self.audio.play_single_voice("Unlock", -1.0, -1.0); // `:43639`
                return;
            }
            if ui::chrome::block_replace_hit(
                &self.lookups,
                push_up,
                self.hud_pointer(),
                self.ignore_mouse_interface(),
            ) {
                if let Some(p) = self.player.as_mut() {
                    // `:43678`: `builderAccStatus[10] = enabled ? 1 : 0`.
                    let enabled = p.builder_acc_status[10] == 0;
                    p.builder_acc_status[10] = if enabled { 1 } else { 0 };
                }
                self.audio.play_single_voice("Unlock", -1.0, -1.0); // `:43677`
                return;
            }
            if self.player.as_ref().is_some_and(|p| p.unlocked_biome_torches)
                && ui::chrome::torch_biome_hit(
                    &self.lookups,
                    push_up,
                    self.hud_pointer(),
                    self.ignore_mouse_interface(),
                )
            {
                if let Some(p) = self.player.as_mut() {
                    // `:43718`: `builderAccStatus[11] = enabled ? 1 : 0`.
                    let enabled = p.builder_acc_status[11] == 0;
                    p.builder_acc_status[11] = if enabled { 1 } else { 0 };
                }
                self.audio.play_single_voice("Unlock", -1.0, -1.0); // `:43717`
                return;
            }
        }
        let Some(slot) = self.slot_at_mouse() else {
            // No inventory slot under the pointer: the press is unconsumed by
            // layer 27, so `DrawInterface_38`'s carried-head tail runs
            // (`Main.cs:46383-46412`).
            self.finish_carried_housing_head_click(left, right_edge);
            return;
        };
        if !self.inventory_open {
            // `GUIHotbarDrawInner` (`Main.cs:44762-44769`): the hover gate
            // (`!hbLocked && !IgnoreMouseInterface && !controlTorch && ...
            // && !channel`) frames the loop and `if (mouseLeft && !hbLocked &&
            // !blockMouse) changeItem = i` latches the slot on the HELD button
            // every frame, so dragging across the closed hotbar re-selects
            // each hovered slot and `Player.Update` feeds `Select`
            // (`Player.cs:25087-25091`). `App::mine_down` is `Main.mouseLeft`.
            if self.mine_down {
                // S1-P-i54 — the click latches `changeItem`, which
                // `Player.Update` feeds to `Select` — buffered, not immediate.
                // The hover gate refuses the locked hotbar (`hbLocked`, W4-g21
                // batch 5 host 71), the torch auto-select hold and an active
                // channel ([`Self::hotbar_claim_suppressed`]); `Main.blockMouse`
                // (`:43620`) blocks the held button after a mid-use switch.
                if !self.hotbar_claim_suppressed() && !self.block_mouse {
                    // `Player.cs:482`: `player.inventory[item].IsAir` — the
                    // real flag (a12-s34-4). An unreadable carry index is
                    // treated as air, so the refusal still fires.
                    let item_is_air = self.inventory.get(slot).is_some_and(|s| s.is_air());
                    if self.selection.select(self.selected, slot, item_is_air) {
                        self.audio.play_menu("Menu_Tick"); // `Select`, `:506`
                    }
                    // `Select`'s afk resets (`Player.cs:499-500`, W4-d15
                    // final + W4-d16 residual 8) — past the `:482-485` air
                    // refusal, every local selection zeroes both counters.
                    if slot < 10 || !item_is_air {
                        if let Some(p) = self.player.as_mut() {
                            p.afk_counter = 0;
                            p.afk_counter_for_kiting = 0;
                        }
                    }
                }
            }
            return;
        }
        // `OverrideLeftClick`'s cursor-3 arm (`ItemSlot.cs:745-755`): the
        // favorite toggle consumes the left click before the movement arms
        // (`LeftClick` returns on `OverrideLeftClick`'s `true`,
        // `:915-918`). `cursor_override == 3` is the Alt+hover gate
        // `evaluate_cursor_override` set this frame, so Alt held never falls
        // through to the pickup arm.
        // `ItemSlot.LeftClick`/`RightClick` head (`ItemSlot.cs:888-891`,
        // `:1616-1619`): pending inventory actions (an armed banner-claim
        // `FakeCursorItem`) refuse the slot click.
        if local_player_has_pending_inventory_actions(self) {
            return;
        }
        // `OverrideLeftClick`'s cursor-2 arm (`ItemSlot.cs:737-743`): the
        // chat-share consumes the left click before the favorite/movement
        // arms.
        if left && self.cursor_override == CURSOR_CHAT {
            let item = self.inventory[slot].clone();
            self.share_item_to_chat(&item);
            return;
        }
        if left && self.cursor_override == CURSOR_FAVORITE {
            if self.toggle_favorite(slot) != 0 {
                self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
            }
            return;
        }
        if left && self.cursor_override == CURSOR_TRASH {
            // `OverrideLeftClick`'s cursor-6 arm (`ItemSlot.cs:731-748`): the
            // stack moves to the trash (REPLACING its contents) and the slot
            // turns to air. Before that the hovered stack's clone (only if it
            // would finish the research) and the current trash stack each run
            // the Journey research attempt (`TryResearchingItem`, `:733-734`)
            // — a non-short-circuit `|`; either success (its 63/64 cue)
            // suppresses the `TrashItem` cue (`:734-737`). The cues are
            // `TrashItem` (the case-42 trackable — W4-d79 closes the bank
            // gap) then `Grab` (`:738`, the case-7 pitch + pool).
            let researched = self.cursor_trash_research(self.inventory[slot]);
            self.equip.trash = self.inventory[slot].clone();
            self.inventory[slot] = EMPTY_SLOT;
            // `ItemSlot.cs:746` — the arm's tail
            // `CoinSlot.ForceSlotState(slot, context, inv[slot])` (ctx 0, the
            // grid; `CoinSlot.cs:294-308` resets the cell's coin jump/fade
            // state). The other transfer arms already call it (`:984-988`/:1747).
            self.coin_slot.force_slot_state(slot as i32, 0, 0, 0);
            // W4-d79 — `SoundID.TrashItem` (`ItemSlot.cs:736`,
            // `SoundID.cs:1738`'s `CreateTrackable("trash_item", 2)
            // .WithVolume(0.55).WithPitchVariance(0.25)`): the case-42 style
            // façade — the GetRandomPitch NextFloat rides the audio-only
            // stream, the pinned `_0` variation (the D3 pin), no gameplay
            // draw. Closes the recorded TrashItem bank gap (research/32 D7).
            if !researched {
                if let Some(idx) = crate::soundid::SOUND_STYLES
                    .iter()
                    .position(|s| s.name == "TrashItem")
                {
                    self.audio
                        .play_use_sound(idx as u16, -1.0, -1.0, 0.0, self.rngs.global());
                }
            }
            // W4-d79 — case-7 Grab pitch + pool, bare stream
            // (`ItemSlot.cs:738`).
            self.audio
                .play_grab_sound(-1.0, -1.0, self.rngs.global());
            return;
        }
        if left && self.cursor_override == CURSOR_SELL {
            // `OverrideLeftClick`'s cursor-10 arm (`ItemSlot.cs:851-869`):
            // the Shift-click sell into the open shop.
            self.sell_slot_click(slot);
            return;
        }
        let mut held = self.mouse_item;
        let mut target = self.inventory[slot];
        // `ItemSlot.Handle` (`ItemSlot.cs:560-569`) calls `LeftClick` and then
        // `RightClick` independently on the same cell, so a left press-edge
        // coinciding with a held right button runs both (LeftClick first, then
        // RightClick on the post-move state). `LeftClick` refuses while
        // `itemAnimation != 0 || itemTime != 0` (`ItemSlot.cs:894-898`);
        // `RightClick` only on `itemAnimation > 0` (`:1622-1625`).
        // `App::swing` is `player.itemAnimation > 0`, `App::item_time` the
        // `player.itemTime` countdown.
        if self.swing > 0.0 {
            return;
        }
        if left && self.item_time <= 0.0 {
            // The action-0 movement shared with the chest grid
            // (`left_click_movement`); the C# plays 7 when an item sits on
            // either side after the move (`ItemSlot.cs:1004-1011`).
            // `retainFavoriteOnMoveAt[0] = true` (`:362`): the favourite bit
            // travels with the stacked item (`MouseItemSwap` `:1227-1235`).
            let slot_fav = self.is_favorite(slot);
            let cursor_fav = self.mouse_favorited;
            let (moved, slot_fav, cursor_fav) = left_click_movement_fav(
                &mut held,
                &mut target,
                cursor_fav,
                slot_fav,
                true,
            );
            if moved {
                // W4-d79 — case-7 Grab pitch + pool, bare stream
                // (`ItemSlot.cs:1004-1011`).
                self.audio
                    .play_grab_sound(-1.0, -1.0, self.rngs.global());
            }
            set_favorite_slot(&mut self.favorite_slots, slot, slot_fav);
            self.mouse_favorited = cursor_fav;
            self.mouse_item = held;
            self.inventory[slot] = target;
            // `CoinSlot.ForceSlotState(slot, context, inv[slot])` — the
            // case-0 tail (`ItemSlot.cs:1091`, S1-H-9).
            self.coin_slot.force_slot_state(
                slot as i32,
                0,
                self.inventory[slot].kind,
                self.inventory[slot].count,
            );
        }
        // `RightClick` (`ItemSlot.cs:1614-1693`) runs after `LeftClick` and
        // re-reads the cursor/cell (`Main.mouseRight` gates it; the press-edge
        // arms use `right_edge`).
        if right {
            let held = self.mouse_item;
            let target = self.inventory[slot];
            // The `:1707` pickup gate: an air cursor, or the same kind/prefix
            // with cursor room. `RightClick` has no place/merge arm — the
            // source loop (`ItemSlot.cs:1678-1691`) only runs
            // `PickupItemIntoMouse`.
            let can_stack = crate::bank::can_stack(&held, &target);
            let can_take =
                held.count == 0 || (can_stack && held.count < registry::max_stack(target.kind));
            // `RightClick`'s `OpenableBag` arm (`ItemSlot.cs:1660-1667`, W4-f35):
            // an air cursor or one that cannot stack with the cell opens the
            // container on the press edge (`Main.mouseRightRelease`) — BEFORE
            // the `HasItemSwap` cycle (`:1668`). The arm RETURNS on every held
            // frame too (no split pickup while a bag sits under the pointer).
            // The C# set is `ItemID.Sets.OpenableBag` (`ItemID.cs:1384`): the
            // boss bags + the fishing crates + the presents + the misc bags —
            // every kind now has a ported opener (the four family modules).
            if (held.count == 0 || !can_stack)
                && (crate::boss_bags::is_boss_bag(target.kind)
                    || crate::fishing_crates::is_fishing_crate(target.kind)
                    || crate::misc_bags::is_misc_bag(target.kind)
                    || target.kind == crate::presents::GOODIE_BAG
                    || target.kind == crate::presents::PRESENT
                    || crate::presents::is_legacy_present(target.kind))
            {
                if right_edge {
                    if crate::boss_bags::is_boss_bag(target.kind) {
                        self.open_boss_bag_click(slot);
                    } else {
                        self.open_container_click(slot);
                    }
                }
                return;
            }
            // `RightClick`'s `HasItemSwap` arm (`ItemSlot.cs:1646-1653`,
            // S1-P-i48): a single variant-swap kind (`ItemID.cs:1385`) cycles
            // in place on the press edge — BEFORE the `SwapEquip` ladder
            // (`:1667-1675`), so an Ammo Cycler right-click changes its mode
            // instead of equipping.
            if (held.count == 0 || !can_stack)
                && target.count == 1
                && crate::sortdata::HAS_ITEM_SWAP.get(target.kind)
            {
                if right_edge {
                    let mut target = target;
                    if let Some(new_kind) = crate::app::equip_swap::try_item_swap(&mut target) {
                        self.inventory[slot] = target;
                        // `AfterItemSwap` (`:1975-1987`). W4-d79 — case 22 Unlock
                        // draw-free pool, case 7 Grab pitch + pool, bare stream.
                        match crate::app::equip_swap::after_item_swap_cue(new_kind) {
                            "Unlock" => {
                                self.audio.play_single_voice("Unlock", -1.0, -1.0);
                            }
                            _ => {
                                self.audio
                                    .play_grab_sound(-1.0, -1.0, self.rngs.global());
                            }
                        }
                        self.stack_split = 30; // `:2007`
                        self.ui_right_press = false; // `:2008`
                    }
                }
                return;
            }
            // `RightClick`'s swap ladder (`ItemSlot.cs:1663-1675`): an air
            // cursor or one that cannot stack with the cell enters the swap block
            // first, and a single wearable / dye jumps to its equipment row on the
            // press edge (`Main.mouseRightRelease`) instead of being picked up.
            if (held.count == 0 || !can_stack)
                && target.count == 1
                && target.kind > 0
                && (crate::app::equip_swap::can_be_equipped(&target)
                    || registry::get(target.kind).is_some_and(|d| d.dye > 0))
            {
                if right_edge {
                    let mut item = target;
                    if self.swap_equip_click(Some(slot), &mut item) {
                        self.inventory[slot] = item;
                    }
                }
                return;
            }
            if can_take && self.stack_split <= 1 && !target.is_air() {
                // `RightClick`'s pickup block (`ItemSlot.cs:1678-1691`,
                // `:1700-1713`): the `stackSplit > 1 || inv[slot].IsAir` gate
                // returns before the paced one-per-transfer
                // `PickupItemIntoMouse` split (held-repeat included); the
                // `ForceSlotState` tail (`:1725`) runs per actual pickup only.
                self.inventory[slot] = self.right_click_split(target, 0, slot as i32);
                self.coin_slot.force_slot_state(
                    slot as i32,
                    0,
                    self.inventory[slot].kind,
                    self.inventory[slot].count,
                );
            }
        }
        // The slot arm fell through: layer 38 still runs after `DrawInventory`
        // (`Main.cs:46063-46067`) — a non-air cursor drops the carried housing
        // head (`:46349-46352`).
        self.finish_carried_housing_head_click(left, right_edge);
    }

    /// `ItemSlot.HandleShopSlot` (`ItemSlot.cs:2013-2074`) — one shop-cell
    /// press (context 15, `Main.cs:41814`'s `ItemSlot.Handle`): the left
    /// click buys through `PickItemMovementAction`'s action 3
    /// (`:1544-1557` — an air cursor over a stocked row, or a same-kind
    /// cursor with room), the right click buys paced
    /// (`rightClickIsValid`, `:1626-1629`), and a non-air cursor over an
    /// EMPTY cell sells the whole held stack (action 4, `:1553-1556` →
    /// `LeftClick`'s case 4, `:1194-1213`). The chat-share cursor stands the
    /// whole handler down (`:2015-2018`) and the left press appends the row's
    /// tag (`OverrideLeftClick`'s cursor-2 arm, `:709-715`).
    fn shop_slot_click(&mut self, slot: usize, left: bool, left_held: bool, right: bool) {
        // `ItemSlot.LeftClick`/`RightClick` head (`ItemSlot.cs:888-891`,
        // `:1616-1619`): pending inventory actions refuse the slot click.
        if local_player_has_pending_inventory_actions(self) {
            return;
        }
        // The shop chest carries 40 slots (`Chest.DefaultMaxItems`,
        // `Chest.cs:64`); the port's dense Vec ends at the last stocked
        // row, so a cell past the end reads as an AIR row (the sell arm
        // targets exactly those).
        let entry = self.shop_stock.get(slot).copied().unwrap_or(crate::shop::ShopEntry {
            item: 0,
            when: crate::shop::StockWhen::Always,
            shop_custom_price: None,
            shop_special_currency: -1,
            buy_once: false,
            is_a_shop_item: false,
            prefix: 0,
            stack: 0,
            value: None,
        });
        if slot >= 40 {
            return; // past the chest's slot window
        }
        // `OverrideHover`'s chat-share cursor (`ItemSlot.cs:583-586`; context
        // 15 is in `canShareAt`, `:376`): the left press appends the row's
        // tag (`OverrideLeftClick`, `:709-715`) and `HandleShopSlot` refuses
        // every buy/sell while the override is lit (`:2015-2018`).
        if self.cursor_override == CURSOR_CHAT {
            if left {
                self.share_item_to_chat(&shop_row_slot(&entry));
            }
            return;
        }
        let held = self.mouse_item;
        let action = pick_item_movement_action(15, &held, slot, &shop_row_slot(&entry), None, false);
        // `LeftClick` refuses the press edge while `itemAnimation != 0 ||
        // itemTime != 0` (`ItemSlot.cs:894-898`), before case 3/4
        // (`:1191-1193`/`:1194-1213`); `RightClick` returns whenever
        // `itemAnimation > 0` (`:1622-1628`), the ctx-15 right-click buy
        // included. `App::swing` is `player.itemAnimation > 0`,
        // `App::item_time` the `player.itemTime` countdown.
        let left_busy = left && (self.swing > 0.0 || self.item_time > 0.0);
        if !left_busy {
            if (left || left_held) && action == 3 {
                // `ItemSlot.cs:928-931`: the buy repeats while the button is held.
                self.handle_shop_buy(slot);
            } else if left && action == 4 {
                // `LeftClick`'s case 4 (`ItemSlot.cs:1222-1241`): SellItem pays
                // out, AddItemToShop re-stocks the sold units, the cursor turns
                // to air; a value-0 item still enters the shop (sound 7). The
                // giveaway branch is `Main.mouseItem.value == 0` (`:1204`) — the
                // INSTANCE value, prefix scaled.
                // The `stackSplit = 9999` tail (`:1239`) locks the split repeat.
                let item = self.mouse_item;
                let value = crate::prefix::prefixed_stats(item.kind, item.prefix)
                    .map(|s| s.value)
                    .unwrap_or(crate::itemdata::ITEMS[item.kind as usize].value);
                let paid = self.sell_item(&item);
                if paid > 0 || value == 0 {
                    crate::shop::add_item_to_shop(
                        &mut self.shop_stock,
                        &mut self.shop_sellback,
                        &item,
                    );
                    self.mouse_item = EMPTY_SLOT;
                    self.mouse_favorited = false;
                    // `SoundEngine.PlaySound(18)` on the sale, 7 on the giveaway
                    // (`ItemSlot.cs:1229`/:1236). W4-d79 — case 18 Coins is
                    // draw-free (overwrite-no-Stop, `LegacySoundPlayer.cs:866`);
                    // case 7 Grab draws one `Next(-10, 11) * 0.01` pitch + the
                    // single-voice pool (`:718-725`). Bare stream (the click
                    // handler runs outside every SwapRandom block).
                    if paid > 0 {
                        self.audio.play_single_voice("Coins", -1.0, -1.0);
                    } else {
                        self.audio
                            .play_grab_sound(-1.0, -1.0, self.rngs.global());
                    }
                }
                self.stack_split = 9999; // `:1239`
            }
        }
        // `RightClick`'s ctx-15 arm (`ItemSlot.cs:1626-1629` /
        // `HandleShopSlot`'s `(Main.mouseRight & rightClickIsValid)`,
        // `:2020`): the paced buy. Independent of the left path above — the
        // `stackSplit` gate makes the second buy a no-op when LeftClick
        // already bought/sold this frame.
        if right && self.swing <= 0.0 {
            self.handle_shop_buy(slot);
        }
    }

    /// `ItemSlot.HandleShopSlot`'s buy loop (`ItemSlot.cs:2042-2095`): the
    /// `stackSplit <= 1` gate, the cursor stackability gate (`:2043` —
    /// `Item.CanStack` or an air cursor), then `superFastStack + 1` units
    /// (× the bulk amount on a Shift-held buyOnce/isAShopItem row,
    /// `:2047-2051`). Each unit re-prices the row, charges `BuyItem`,
    /// pushes onto the cursor and refreshes the split cooldown
    /// (`:2089`); the first successful unit plays 18 on a valued row,
    /// else 7 (`:2064-2073`).
    fn handle_shop_buy(&mut self, slot: usize) {
        if self.stack_split > 1 {
            return; // `:2043`
        }
        let Some(entry) = self.shop_stock.get(slot).copied() else {
            return;
        };
        if entry.item == 0 || entry.stack == 0 {
            return; // `:2043`'s `inv[slot].type <= 0`
        }
        let held = self.mouse_item;
        // `:2043` — `!Item.CanStack(mouseItem, inv[slot]) && mouseItem.type != 0`.
        if held.count > 0 && !crate::bank::can_stack(&held, &shop_row_slot(&entry)) {
            return;
        }
        let mut num2 = (self.super_fast_stack + 1) as u32; // `:2047`
        if crate::shop::can_bulk_buy(&entry, shift_in_use(self)) {
            num2 *= crate::shop::bulk_buy_amount(&entry); // `:2048-2051`
        }
        for i in 0..num2 {
            // `:2055-2058` — a full cursor skips the unit (the C#
            // `continue`s; the remaining units re-test the same room).
            if self.mouse_item.count > 0
                && self.mouse_item.count >= registry::max_stack(self.mouse_item.kind)
            {
                continue;
            }
            // `ItemSlot.cs:2064-2073` reads the STOCK INSTANCE's
            // `inv[slot].value` (the `104` wire value included), not the
            // kind default (`Item.GetStoreValue`'s input).
            let value = entry
                .value
                .unwrap_or(crate::itemdata::ITEMS[entry.item as usize].value);
            if !self.buy_shop_item(slot) {
                continue; // `:2060-2063` — the purse gate / the depleted row
            }
            if i == 0 {
                // `:2064-2073` — sound 18 on a valued row, else 7. W4-d79 —
                // case 18 Coins draw-free (no-Stop pool), case 7 Grab one
                // pitch draw + pool, bare stream (`ItemSlot.cs:2068`/:2072).
                if value > 0 {
                    self.audio.play_single_voice("Coins", -1.0, -1.0);
                } else {
                    self.audio
                        .play_grab_sound(-1.0, -1.0, self.rngs.global());
                }
            }
            // `RefreshStackSplitCooldown` (`:1774-1784`, `:2089`).
            self.stack_split = if self.stack_split == 0 {
                30
            } else {
                self.stack_delay
            };
        }
    }

    /// `ItemSlot.OverrideLeftClick`'s cursor-10 arm (`ItemSlot.cs:851-869`)
    /// — the Shift-click sell from an inventory slot: `SellItem` pays the
    /// stack out, `Chest.AddItemToShop` re-stocks it, the slot turns to
    /// air (sound 18); a value-0 item still enters the shop (sound 7). The
    /// giveaway test is the INSTANCE value (`ItemSlot.cs:833`'s `item.value ==
    /// 0`), i.e. the prefix-scaled figure `sell_item` prices — not the kind
    /// default.
    fn sell_slot_click(&mut self, slot: usize) {
        let item = self.inventory[slot];
        if item.count == 0 {
            return;
        }
        let value = crate::prefix::prefixed_stats(item.kind, item.prefix)
            .map(|s| s.value)
            .unwrap_or(crate::itemdata::ITEMS[item.kind as usize].value);
        let paid = self.sell_item(&item);
        if paid > 0 || value == 0 {
            crate::shop::add_item_to_shop(&mut self.shop_stock, &mut self.shop_sellback, &item);
            self.inventory[slot] = EMPTY_SLOT;
            // W4-d79 — sound 18 on the sale (Coins, draw-free no-Stop pool),
            // 7 on the giveaway (Grab pitch + pool), bare stream
            // (`ItemSlot.cs:859`/:866).
            if paid > 0 {
                self.audio.play_single_voice("Coins", -1.0, -1.0);
            } else {
                self.audio
                    .play_grab_sound(-1.0, -1.0, self.rngs.global());
            }
        }
    }

    /// The chest panel's slot dispatch (M3-CHEST-UI phase 4) — the ctx-3 half
    /// of `ChestUI.DrawSlots`' per-cell `ItemSlot.Handle` calls (`ChestUI.cs:
    /// 382-385`, every drawn frame for the hovered cell), the shift transfer
    /// into the chest from the inventory grid (`GetAlternateClickAction`'s
    /// ctx-0 arm, `ItemSlot.cs:680-686`), and the open-inventory complement of
    /// the editing.rs chest interception: with the panel up, the C# open
    /// branch (`Player.cs:33056-33260`) still runs on a world right-click that
    /// no UI slot holds, so the re-click toggle (`:33230-33252`) and the
    /// switch-to-another-chest click route here (the batch-review carry).
    /// `true` consumes the press and stops the click chain.
    pub(crate) fn handle_chest_clicks(&mut self) -> bool {
        // `Main.cursorOverride = -1` at the interface's head (`Main.cs:44941`).
        self.cursor_override = -1;
        if !self.inventory_open || self.bestiary_open {
            return false;
        }
        // `OverrideHover` → `GetAlternateClickAction` (`ItemSlot.cs:599-627`,
        // `:629-728`): the favorite and shift arms evaluate for the hovered
        // slot with or without a click.
        if !self.ignore_mouse_interface() {
            self.evaluate_cursor_override();
        }
        let left = self.ui_left_press;
        let right_held = self.place_down; // `Main.mouseRight` (`ItemSlot.cs:1654`)
        let right_edge = self.ui_right_press;
        if !left && !right_held {
            return false;
        }
        // The cursor-9 shift-click — `OverrideLeftClick` (`ItemSlot.cs:785-822`)
        // → `ChestUI.TryPlacingInChest(justCheck: false)` (`:818`). Every arm
        // ends with `CoinSlot.ForceSlotState(slot, context, inv[slot])`
        // (`:820`, F499 c0073). `ItemSlot.LeftClick`'s head gate
        // (`ItemSlot.cs:888-891`) refuses it while pending inventory actions
        // are armed (the chest buttons and world-open below are not ItemSlot
        // clicks and stay ungated).
        if !local_player_has_pending_inventory_actions(self)
            && left
            && self.cursor_override == CURSOR_TO_CHEST
        {
            // The Journey research arm (`ItemSlot.cs:787-792`): swap into
            // the sacrifice slot, sound 7, sacrifice what fits.
            if self.journey_research_shift_active() {
                if let Some(slot) = self.slot_at_mouse() {
                    if slot < crate::item::INV {
                        self.journey_shift_sacrifice(slot);
                        let item = self.inventory[slot];
                        self.coin_slot
                            .force_slot_state(slot as i32, 0, item.kind, item.count);
                    }
                }
                self.ui_left_press = false;
                return true;
            }
            // The reforge menu's cursor-9 arm (`ItemSlot.cs:793-809`): the
            // stack splits one item into the empty reforge slot, a single
            // item swaps (`Utils.Swap`, sound 7).
            if self.in_reforge_menu {
                if let Some(slot) = self.slot_at_mouse() {
                    let item = self.inventory[slot];
                    if item.count > 1 {
                        if self.reforge_slot.count == 0 {
                            self.reforge_slot = ItemSlot {
                                count: 1,
                                ..item
                            };
                            self.inventory[slot].count -= 1;
                            // `ItemSlot.cs:803-804` — `reforgeItem = item.Clone()`
                            // copies `favorited` (c0783).
                            self.reforge_favorite = self.is_favorite(slot);
                            // W4-d79 — case-7 Grab pitch + pool, bare stream
                            // (`SoundEngine.PlaySound(7)`, the reforge place-one).
                            self.audio
                                .play_grab_sound(-1.0, -1.0, self.rngs.global());
                        }
                    } else if item.count == 1 {
                        // `ItemSlot.cs:797` — a bare `Utils.Swap` moves the whole
                        // Item, `favorited` included (c0783).
                        let mut slot_fav = self.is_favorite(slot);
                        std::mem::swap(&mut self.inventory[slot], &mut self.reforge_slot);
                        std::mem::swap(&mut self.reforge_favorite, &mut slot_fav);
                        set_favorite_slot(&mut self.favorite_slots, slot, slot_fav);
                        // W4-d79 — case-7 Grab pitch + pool, bare stream.
                        self.audio
                            .play_grab_sound(-1.0, -1.0, self.rngs.global());
                    }
                    // `ItemSlot.cs:820` — `CoinSlot.ForceSlotState(slot,
                    // context, inv[slot])` over the remaining grid stack.
                    let item = self.inventory[slot];
                    self.coin_slot
                        .force_slot_state(slot as i32, 0, item.kind, item.count);
                }
                self.ui_left_press = false;
                return true;
            }
            // The ctx-1/ctx-2 rows ride the same cursor (`ItemSlot.cs:652-658`
            // covers 0/1/2 via TryPlacingInChest), so the source resolves
            // before the grid probe.
            if let Some(src) = self.chest_transfer_source() {
                chest::try_placing_from(self, src, false);
                // `ItemSlot.cs:820` — `CoinSlot.ForceSlotState(slot, context,
                // inv[slot])` over the drained source cell (ctx 0 grid, 1
                // coin row slot 50+k, 2 ammo row slot 54+k; `Main.cs:42851`,
                // `:42869`).
                let (vs, ctx, item) = match src {
                    chest::Source::Inv(i) => (
                        i as i32,
                        0,
                        self.inventory.get(i).copied().unwrap_or(EMPTY_SLOT),
                    ),
                    chest::Source::Coin(k) => (
                        crate::inv::coin_slot_index(k) as i32,
                        1,
                        self.equip.coins.get(k).copied().unwrap_or(EMPTY_SLOT),
                    ),
                    chest::Source::Ammo(k) => (
                        crate::inv::ammo_slot_index(k) as i32,
                        2,
                        self.equip.ammo.get(k).copied().unwrap_or(EMPTY_SLOT),
                    ),
                };
                self.coin_slot.force_slot_state(vs, ctx, item.kind, item.count);
                self.ui_left_press = false;
                return true;
            }
            let Some(slot) = self.slot_at_mouse() else {
                return false;
            };
            chest::try_placing_in_chest(self, slot, false);
            // `ItemSlot.cs:820` — `CoinSlot.ForceSlotState(slot, context,
            // inv[slot])` (ctx 0 grid).
            let item = self.inventory[slot];
            self.coin_slot
                .force_slot_state(slot as i32, 0, item.kind, item.count);
            self.ui_left_press = false;
            return true;
        }
        // The chest cells own the pointer while the panel draws
        // (`player.mouseInterface = true`, `ChestUI.cs:86`'s visibility gate
        // + `:382-384`); a cell hit consumes both buttons even when the
        // stack-split gate transfers nothing this frame. The dispatch is
        // the world-chest panel's (the ctx-3 grid) — bank values keep the
        // STORE-1 panel and its own handler, so the gate is `>= 0` (the C#'s
        // single `ChestUI.Draw` covers all kinds — the recorded STORE-1
        // panel-fidelity deviation). While a shop is open the shop grid owns
        // the (73, 258) rect (`Main.cs:41799-41818`), so the chest dispatch
        // stands down — the inventory handler's shop arm takes the pointer.
        if self.open_container() >= 0 && !self.crafting_open && self.shop_npc.is_none() {
            // `ChestUI.DrawButton`'s click dispatch (`ChestUI.cs:279-303`) —
            // the C# `DrawButtons` pass runs before `DrawSlots`, so the
            // buttons take the press before the slot grid sees it. IDs 0-3
            // are the M3-STORE-2 transfers, 4 Sort (`ItemSorting.SortChest`,
            // `:304-306`, S1-H-8), 5/6 the rename pair (ID 5 →
            // `RenameChest` :827-838, ID 6 → `RenameChestCancel` :863-869).
            // The port's
            // modal rename keyboard parks the world routes, so the
            // editing-state arms (`Save`/`Cancel` clicks) are the overlay
            // shape's revive point.
            // `ChestUI.DrawButton` gates its hover/click on
            // `!PlayerInput.IgnoreMouseInterface` (`ChestUI.cs:272-278`), and
            // `ChestUI.DrawSlots` gates every ctx-3 cell the same way
            // (`ChestUI.cs:378-382`).
            if left && !self.ignore_mouse_interface() {
                if let Some(id) = ui::chest::chest_button_hit(
                    &self.lookups,
                    self.hud_pointer(),
                    &self.chest_button_scales,
                    &self.chest_button_hovered,
                    self.open_container(),
                    self.chest_editing(),
                ) {
                    match id {
                        0..=3 => self.chest_transfer_click(id),
                        ui::chest::BUTTON_SORT => self.chest_sort_click(),
                        ui::chest::BUTTON_RENAME => chest::rename_button_click(self),
                        ui::chest::BUTTON_RENAME_CANCEL => {
                            chest::rename_cancel(self);
                        }
                        _ => {}
                    }
                    self.ui_left_press = false;
                    return true;
                }
            }
            // `ChestUI.cs:376-377`: the grid bounds on the open chest's own
            // `maxItems`, so the clickable cells are exactly the drawn ones.
            let max_items = chest::chest_max_items(&self.world_chests, self.open_container());
            if let Some(abs) = ui::chest::slot_at_with_max_items(
                self.hud_pointer(),
                self.chest_scroll_row,
                max_items,
            )
            .filter(|_| !self.ignore_mouse_interface())
            {
                self.chest_slot_click(abs, left, right_held);
                self.ui_left_press = false;
                self.ui_right_press = false;
                return true;
            }
        }
        // The open-inventory chest-tile click: only when no UI slot holds the
        // pointer (the C#'s `mouseInterface` rule — the drawn cell rects
        // `ChestUI.cs:382`, the inventory grid's hit test) and on the right
        // press. The left button stays the mine input.
        // `Player.cs:31528` gates the world right-click on `!this.mouseInterface`:
        // every UI surface the interface pass covers (grid, coin/ammo rows,
        // equipment cells, trash, shop, bank, tabs, PVP) blocks the chest/
        // dresser/sign open — not just the 10x5 grid (F4).
        if right_edge && !self.mouse_interface_now() {
            // The world tile is `PlayerInput.SetZoom_World`'s RAW pointer (the
            // interface pass above ran in the scaled space).
            let (sw, sh) = self.screen_size();
            // `PlayerInput.SetZoom_MouseInWorld` (`PlayerInput.cs:2563-2577`):
            // the shared `App::mouse_world` divides by `RenderZoom` =
            // `ForcedMinimumZoom * zoom` and applies the C# `(int)`
            // truncations (B04).
            let world_pos = self.mouse_world(Vec2::new(sw, sh));
            if chest::try_open_chest_at_cursor(self, world_pos) {
                self.ui_right_press = false;
                return true;
            }
            // The dresser top-row storage open (`Player.cs:32864-32925`,
            // S1-P-i43): the same open-inventory right-click route.
            if chest::try_open_dresser_at_cursor(self, world_pos) {
                self.ui_right_press = false;
                return true;
            }
            // The sign read/edit open (`Player.cs:32693-32724`, W4-f22):
            // the same open-inventory right-click route the chests ride.
            if crate::signs::try_open_sign_at_cursor(self, world_pos) {
                self.ui_right_press = false;
                return true;
            }
        }
        false
    }

    /// `ItemSlot.TryResearchingItem` (`ItemSlot.cs:1249-1272`): the Journey
    /// `CreativeUI.SacrificeItem` attempt (`CreativeUI.cs:288-329`) on a
    /// detached item snapshot (`spawnExcessItem: false`). Returns whether the
    /// item was sacrificed; on success plays `SoundID.Research` (63) or
    /// `SoundID.ResearchComplete` (64) — the int overload, no pitch draw.
    fn try_researching_item(&mut self, item: &mut ItemSlot, only_if_finishes: bool) -> bool {
        // `Main.IsJourneyMode` (`Main.cs:2833`): `GameMode == 3`.
        if self.active_player_difficulty() != 3 || item.is_air() {
            return false; // `:1251-1258`
        }
        // `TryGetSacrificeNumbers` (`CreativeUI.cs:293-296`).
        let Some((have, cap)) = self.research.sacrifice_numbers_raw(item.kind) else {
            return false;
        };
        // `Utils.Clamp(amountNeededTotal - amountWeHave, 0, amountNeededTotal)`
        // (`:297`).
        let needed = (cap as i64 - have as i64).clamp(0, cap as i64) as u32;
        if needed == 0 {
            return false; // `:298-301`
        }
        // `Math.Min(num, item.stack)` + `flag = num2 == num` (`:302-303`).
        let take = needed.min(item.count);
        let done = take == needed;
        if only_if_finishes && !done {
            return false; // `:304-307`
        }
        // `:308-313`: the net report is single-player inert; the local
        // register runs (`!Main.ServerSideCharacter`).
        self.research.register_sacrifice(item.kind, take);
        item.count -= take; // `:314`
        if item.count == 0 {
            *item = EMPTY_SLOT; // `TurnToAir` (`:315-318`)
        }
        let cue = if done { 64 } else { 63 }; // `:324-328`
        // `ItemSlot.cs:1265/:1268` — `SoundEngine.PlaySound(64 | 63)`: the
        // int overload draws no `GetRandomPitch`; 63 draws `Main.rand.Next(1, 4)`
        // in `play_research_sound` (`LegacySoundPlayer.cs:482`).
        self.audio.play_research_sound(cue, -1.0, -1.0, self.rngs.global());
        true
    }

    /// `OverrideLeftClick`'s cursor-6 research pre-step (`ItemSlot.cs:731-737`):
    /// `TryResearchingItem(ref item.DeepClone(), onlySacrificeIfItWouldFinishResearch:
    /// true) | TryResearchingItem(ref Main.LocalPlayer.trashItem)`. The C# `|`
    /// is non-short-circuit, so both attempts run (the clone first, then the
    /// current trash stack); either success suppresses the `TrashItem` cue.
    /// The trash stack's mutation is discarded by the arm's following
    /// `trashItem = item.Clone()` (`:739`), so the snapshot is not written back.
    fn cursor_trash_research(&mut self, item: ItemSlot) -> bool {
        let mut probe = item;
        let mut trash = self.equip.trash;
        let from_clone = self.try_researching_item(&mut probe, true);
        let from_trash = self.try_researching_item(&mut trash, false);
        from_clone | from_trash
    }

    /// `OverrideLeftClick`'s cursor-7 arm (`ItemSlot.cs:749-771`) over a
    /// non-29 context (ctx-5 reforge slot, ctx-6 trash slot): the stack
    /// quick-transfers into the backpack — `inv[slot] = GetItem(inv[slot],
    /// QuickTransferFromSlot)` — with the leftover staying in the cell, and
    /// the arm closes with `SoundEngine.PlaySound(12)` (`:769`).
    /// `CoinSlot.ForceSlotState` is a no-op for contexts 5/6
    /// (`CoinSlot.cs:294-308`).
    fn quick_transfer_slot_to_backpack(&mut self, item: &mut ItemSlot) {
        if !item.is_air() {
            // `Player.GetItem`'s per-fill chime (`SoundEngine.PlaySound(newItem.IsACoin
            // ? 38 : 7)`, `Player.cs:39879-39882`/`:39947-39950`): QuickTransferFromSlot
            // leaves `NoSound` false (`GetItemSettings.cs:15`), so each accepted fill
            // plays the cue (and draws the case-7 pitch RNG) before the closing 12.
            let left = self.fill_pickup_cues(item.kind, item.prefix, item.count);
            item.count = left;
            if left == 0 {
                *item = EMPTY_SLOT;
            }
        }
        self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:769`)
    }

    /// `ItemSlot.OverrideHover` (`ItemSlot.cs:602-625`) — the FavoriteKey arm
    /// first: a non-air favoritable slot under Alt lights `cursorOverride = 3`
    /// and the shift arms never evaluate (the C# `return`s inside the key
    /// block; the canShareAt/chat arm `:613-615` and the loadout arm are out —
    /// no chat-draw share, no loadout system). Then
    /// `GetAlternateClickAction`'s shift arms (`ItemSlot.cs:644-726`), over
    /// the two ported surfaces: a hovered chest cell (context 3 → cursor 8
    /// when the inventory can take the stack, `:692-698`) and a hovered
    /// inventory grid slot (context 0 → cursor 9 when the open chest can take
    /// it, `:680-686` via `TryPlacingInChest(justCheck: true)`). The Control
    /// arm (`:637-643`) lights the trash/sell cursor over the grid/coin/ammo
    /// rows, and a hovered equip cell (context 8-12/16-20/33) lights cursor 7
    /// (`:700-715`); the gamepad arms are out.
    /// `ItemSlot.OverrideLeftClick`'s cursor-2 arm (`ItemSlot.cs:737-743`):
    /// append `ItemTagHandler.GenerateTag(item)` to the chat and play 12 when
    /// it fit. The world-item path opens the chat first (`Main.cs:39814-39821`);
    /// the inventory row rides `Main.drawingPlayerChat` (`:611-615`).
    pub(crate) fn share_item_to_chat(&mut self, item: &ItemSlot) {
        if item.count == 0 {
            return;
        }
        if !self.chat.open {
            // `Main.OpenPlayerChat` (`Main.cs:18268-18287`): sound 10 BEFORE
            // the text reset.
            self.audio.play_menu("Menu_Open");
            self.chat.open = true;
            self.chat.text.clear();
        }
        let tag = crate::chat::item_tag(item.kind, item.prefix, item.count);
        let (sw, _sh) = self.hud_screen_size();
        // The in-world HUD is unscaled (K10), so `ChatLineWidthLimit` uses 1.0.
        let width_limit = crate::chat::chat_line_width_limit(sw, 1.0);
        let font = self.lookups.ui_font.as_ref();
        if self.chat.add_chat_text(&tag, width_limit, |t| {
            crate::ui::text_wrap::measure_string(font, t).0
        }) {
            self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
        }
    }

    fn evaluate_cursor_override(&mut self) {
        // `ItemSlot.cs:581-592`: `Main.keyState.IsKeyDown(Main.FavoriteKey)`
        // + `canFavoriteAt[context]` → `Main.cursorOverride = 3`. The port's
        // favoritable click surface is the open inventory's 10x5 grid
        // (context 0; the closed hotbar is context 13 — not in the table).
        if favorite_key_held(self) && self.inventory_open {
            // `ItemSlot.cs:372-376` + `:581-587`: the shop grid (context 15)
            // is in `canShareAt` (not `canFavoriteAt`), so Alt+hover with the
            // chat open over a stocked row lights the chat-share cursor; its
            // left press appends the row's tag (`OverrideLeftClick`,
            // `:709-715`). The shop grid's rect overlaps the bank panel
            // (`shop_slot_at_mouse` wins in `handle_inventory_clicks`), so
            // probe it ahead of the bank cells.
            if let Some(slot) = self.shop_slot_at_mouse() {
                let stocked = self
                    .shop_stock
                    .get(slot)
                    .is_some_and(|e| e.item != 0 && e.stack > 0);
                if stocked && self.chat.open && chest::can_share_at(15) {
                    self.cursor_override = CURSOR_CHAT;
                    return;
                }
            }
            // `:607-609` — air returns before the key block; `:616-619` — the
            // canFavoriteAt gate (contexts 0/1/2, `ItemSlot.cs:358-361`).
            if let Some((ctx, k)) = self.coin_ammo_at_mouse() {
                let item = if ctx == 1 {
                    self.equip.coins[k]
                } else {
                    self.equip.ammo[k]
                };
                if item.count > 0 {
                    if self.chat.open && chest::can_share_at(ctx) {
                        // `ItemSlot.cs:583-586`: the chat-open share arm wins.
                        self.cursor_override = CURSOR_CHAT;
                        return;
                    }
                    if chest::can_favorite_at(ctx) {
                        self.cursor_override = CURSOR_FAVORITE;
                        return;
                    }
                }
            }
            // W4-g56 — the void vault's cells (context 32) favorite too
            // (`canFavoriteAt[32]`, `ItemSlot.cs:358-366`); the other banks
            // (4) are not in the table. The chat-share arm (`:611-615`) is
            // true for both bank contexts (`canShareAt[4]`/`[32]`), so a
            // chat-open Alt+hover shares them as well (B7).
            if !self.crafting_open {
                if let Some(bi) = crate::bank::bank_for_chest(self.open_container()) {
                    if let Some(idx) = ui::inventory::bank_slot_at(&self.lookups, self.hud_pointer()) {
                        let stocked = self
                            .player
                            .as_ref()
                            .is_some_and(|p| p.banks[bi][idx].count > 0);
                        if stocked {
                            let ctx = if bi == 3 { 32 } else { 4 };
                            if self.chat.open && chest::can_share_at(ctx) {
                                self.cursor_override = CURSOR_CHAT;
                                return;
                            }
                            if chest::can_favorite_at(ctx) {
                                self.cursor_override = CURSOR_FAVORITE;
                                return;
                            }
                        }
                    }
                }
            }
            // `ItemSlot.cs:583-586` + `:379-380`: the reforge slot (context 5,
            // `Main.cs:42771`) and the trash slot (context 6, `Main.cs:43497`)
            // are in `canShareAt`, so Alt+hover with the chat open over a
            // non-air stack lights the chat-share cursor; the left press
            // appends the tag (`OverrideLeftClick` `:709-715`).
            {
                let cell = self.lookups.ui_back.map_or(52.0, |b| b.width as f32);
                let mouse = self.hud_pointer();
                if self.in_reforge_menu && ui::inventory::reforge_slot_hit(mouse, cell) {
                    if !self.reforge_slot.is_air()
                        && self.chat.open
                        && chest::can_share_at(5)
                    {
                        self.cursor_override = CURSOR_CHAT;
                        return;
                    }
                }
                let trash_shifted = ui::inventory::chest_or_shop_ui_visible(
                    self.open_container(),
                    self.shop_npc.is_some(),
                    self.crafting_open,
                );
                if ui::inventory::trash_slot_at(&self.lookups, mouse, trash_shifted)
                    && !self.equip.trash.is_air()
                    && self.chat.open
                    && chest::can_share_at(6)
                {
                    self.cursor_override = CURSOR_CHAT;
                    return;
                }
            }
            // `ItemSlot.cs:403-404` + `:583-586`: the Journey duplication
            // grid's contexts 29/34 (`UICreativeItemGrid.cs:21`) are in
            // `canShareAt`; Alt+hover with the chat open lights cursor 2 and
            // the left press appends the cell's default-stack tag
            // (`OverrideLeftClick` `:709-715`; `journey_duplication_clicks`
            // consumes the press).
            if self.journey.enabled
                && self.journey.category == ui::journey::CATEGORY_DUPLICATION
                && self.journey_available()
            {
                let (sw, sh) = self.hud_screen_size();
                let (ts, ps, pis) = ui::journey::sheet_sizes(&self.lookups);
                let l = ui::journey::layout(Vec2::new(sw, sh), self.journey.enabled, ts, ps, pis);
                let items = ui::journey::grid_items_world(
                    &self.research,
                    &self.journey.filters,
                    &self.journey.search,
                    self.player.as_ref(),
                    self.active_player_difficulty(),
                    &self.tooltip_world(),
                );
                if let Some(i) = ui::journey::grid_hit(
                    l.list,
                    self.journey.scroll,
                    items.len(),
                    self.hud_pointer(),
                ) {
                    let ctx = ui::journey::grid_context(&self.research, items[i]);
                    if self.chat.open && chest::can_share_at(ctx) {
                        self.cursor_override = CURSOR_CHAT;
                        return;
                    }
                }
            }
            // The world-chest cell (context 3) also shares to chat on
            // Alt+hover (`canShareAt[3]`, B7) — the same panel geometry the
            // ctx-3 shift arm below uses.
            if self.chat.open
                && chest::can_share_at(3)
                && self.open_container() >= 0
                && !self.crafting_open
                && self.shop_npc.is_none()
            {
                let max_items = chest::chest_max_items(&self.world_chests, self.open_container());
                if let Some(abs) = ui::chest::slot_at_with_max_items(
                    self.hud_pointer(),
                    self.chest_scroll_row,
                    max_items,
                ) {
                    if chest::chest_slot(&self.world_chests, self.open_container() as usize, abs)
                        .is_some_and(|s| s.count > 0)
                    {
                        self.cursor_override = CURSOR_CHAT;
                        return;
                    }
                }
            }
            if let Some(slot) = self.slot_at_mouse() {
                if slot < crate::item::INV && self.inventory[slot].count > 0 {
                    if self.chat.open && chest::can_share_at(0) {
                        self.cursor_override = CURSOR_CHAT;
                        return;
                    }
                    if chest::can_favorite_at(0) {
                        self.cursor_override = CURSOR_FAVORITE;
                        return;
                    }
                }
            }
            // `ItemSlot.cs:588-591` + `:717-729`: the equip contexts
            // (8/9/10/11/12) are `canLoadoutShareAt`, not `canFavoriteAt` —
            // Alt+hover lights the same cursor-3, and the click toggles the
            // loadout share (`ToggleLoadoutShare`) instead of the favourite.
            let (sw, sh) = self.hud_screen_size();
            let screen = Vec2::new(sw, sh);
            let cell = self.lookups.ui_back.map_or(52.0, |b| b.width as f32);
            if let Some((ctx, idx)) = ui::inventory::equip_cell_at(
                self.hud_pointer(),
                screen,
                self.main_m_h(),
                self.equip_page,
                cell,
                ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()),
            ) {
                if self.equip_cell(ctx, idx).count > 0 {
                    if self.chat.open && chest::can_share_at(ctx) {
                        self.cursor_override = CURSOR_CHAT;
                        return;
                    }
                    if ui::loadout::can_loadout_share_at(ctx) {
                        self.cursor_override = CURSOR_FAVORITE;
                        return;
                    }
                }
            }
        }
        let chest = self.open_container();
        // `GetAlternateClickAction`'s Control arm (`ItemSlot.cs:608-615`):
        // `flag = Options.DisableLeftShiftTrashCan && !UsingGamepad`. With the
        // option on (the static default, `:36`) the quick trash/sell rides
        // Control, and the Shift arms below are skipped (`:616`'s `else if`).
        // The contexts `<= 4`, 7 and 32 answer `GetSellOrTrash`; the port's
        // surfaces are the inventory grid (0) and the coin/ammo rows (1/2).
        if self.settings.disable_left_shift_trash
            && !self.settings.quick_trash
            && control_in_use(self)
        {
            self.set_sell_or_trash_cursor();
            return;
        }
        if !shift_in_use(self) {
            return;
        }
        // `GetAlternateClickAction`'s equip Unequip arm (`ItemSlot.cs:672-687`):
        // a worn armour/vanity/dye/misc cell (contexts 8-12/16-20/33) lights
        // cursor 7 — the shared `TransferToBackpack` id (`:214-215`) — when
        // `ItemSpace(inv[slot]).CanTakeItemToPersonalInventory`, i.e. the
        // backpack (grid/ammo/void-vault rows) can take the piece; the head
        // guard's favorite refusal (`:604-607`) is the port's unported flag. The
        // C# dispatch is per hovered slot, so the equip columns answer before
        // the research/reforge/chest arms (their rects are disjoint); the
        // probe retires the pointer so no later arm can also claim a hit.
        {
            let (sw, sh) = self.hud_screen_size();
            let screen = Vec2::new(sw, sh);
            let cell = self.lookups.ui_back.map_or(52.0, |b| b.width as f32);
            if let Some((ctx, idx)) = ui::inventory::equip_cell_at(
                self.hud_pointer(),
                screen,
                self.main_m_h(),
                self.equip_page,
                cell,
                ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()),
            ) {
                let item = self.equip_cell(ctx, idx);
                // `GetAlternateClickAction`'s head (`ItemSlot.cs:604-607`):
                // `if (item.IsAir || item.favorited) return null;` — a
                // loadout-shared equip cell is favorited, so cursor 7 never
                // lights on it.
                let favorited =
                    crate::ui::loadout::can_loadout_share_at(ctx) && self.equip_slot_shared(ctx, idx);
                if matches!(ctx, 8 | 9 | 10 | 11 | 12 | 16 | 17 | 18 | 19 | 20 | 33)
                    && item.count > 0
                    && !favorited
                    // `ItemSpace(inv[slot])` runs on the WORN piece itself —
                    // its prefix included (`Player.cs:39542-39624`'s
                    // `CanTakeItem` merge gate is same-prefix).
                    && chest::inventory_has_room_for_prefixed(self, item.kind, item.prefix)
                {
                    self.cursor_override = CURSOR_UNEQUIP;
                }
                return;
            }
        }
        // `GetAlternateClickAction`'s TransferToBackpack arm (`ItemSlot.cs:688-696`,
        // F499 c0075): a hovered ctx-5 reforge slot (`Main.cs:42771`) or ctx-6
        // trash slot (`Main.cs:43497`) with a non-air stack the backpack can
        // take lights cursor 7 (`AlternateClickAction.TransferToBackpack`,
        // `:176`). The ctx-7 guide slot has no App twin (`Main.guideItem` —
        // `app/mod.rs:7249`); the ctx-29 duplication grid's shift-click runs
        // in `journey_clicks.rs` (`journey_duplication_clicks`).
        {
            let cell = self.lookups.ui_back.map_or(52.0, |b| b.width as f32);
            let mouse = self.hud_pointer();
            if self.in_reforge_menu && ui::inventory::reforge_slot_hit(mouse, cell) {
                let item = self.reforge_slot;
                // `GetAlternateClickAction`'s head (`ItemSlot.cs:604-607`):
                // `if (item.IsAir || item.favorited) return null;` — the ctx-5
                // reforge slot retains the flag (`retainFavoriteOnMoveAt[5] = true`,
                // `:366`), so a favorited reforge item never lights cursor 7.
                // (ctx 6 trashes clear `favorited` in `MouseItemSwap`, `:1230-1234`,
                // so the trash arm keeps no favourite gate.)
                if !item.is_air()
                    && !self.reforge_favorite
                    && chest::inventory_has_room_for_prefixed(self, item.kind, item.prefix)
                {
                    self.cursor_override = CURSOR_UNEQUIP;
                }
                return;
            }
            let trash_shifted = ui::inventory::chest_or_shop_ui_visible(
                self.open_container(),
                self.shop_npc.is_some(),
                self.crafting_open,
            );
            if ui::inventory::trash_slot_at(&self.lookups, mouse, trash_shifted) {
                let item = self.equip.trash;
                if !item.is_air()
                    && chest::inventory_has_room_for_prefixed(self, item.kind, item.prefix)
                {
                    self.cursor_override = CURSOR_UNEQUIP;
                }
                return;
            }
        }
        // The Journey research menu's ctx-0 arm (`ItemSlot.cs:659-665`):
        // while the research page shows, any non-air non-favorited grid slot
        // lights the transfer cursor (9) — before the reforge/chest arms.
        if self.journey_research_shift_active() {
            if let Some(slot) = self.slot_at_mouse() {
                if slot < crate::item::INV
                    && self.inventory[slot].count > 0
                    && !self.is_favorite(slot)
                {
                    self.cursor_override = CURSOR_TO_CHEST;
                }
            }
            return;
        }
        // `Main.InReforgeMenu`'s ctx-0 arm (`ItemSlot.cs:666-672`): a
        // prefixable item lights the transfer-to-reforge cursor (9). The
        // port's reforge click routes through the same cursor id.
        if self.in_reforge_menu {
            if let Some(slot) = self.slot_at_mouse() {
                if slot < crate::item::INV
                    && self.inventory[slot].count > 0
                    && !self.is_favorite(slot)
                    && crate::prefix::can_have_prefixes(self.inventory[slot].kind)
                {
                    self.cursor_override = CURSOR_TO_CHEST;
                }
            }
            return;
        }
        // `GetAlternateClickAction`'s context-29 arm (`ItemSlot.cs:688-696`,
        // F499 c0075): a fully researched duplication-grid cell
        // (`grid_context == 29`, `UICreativeItemGrid.cs:21`) lights cursor 7
        // when the backpack can take a fresh unprefixed stack. The grid is
        // drawn only on the duplication page while unblocked (`CreativeUI.Draw`)
        // and its shift-click itself is `journey_duplication_clicks`
        // (`journey_clicks.rs`).
        if self.journey.enabled
            && self.journey.category == ui::journey::CATEGORY_DUPLICATION
            && self.journey_available()
        {
            let (sw, sh) = self.hud_screen_size();
            let (ts, ps, pis) = ui::journey::sheet_sizes(&self.lookups);
            let l = ui::journey::layout(Vec2::new(sw, sh), self.journey.enabled, ts, ps, pis);
            let items = ui::journey::grid_items_world(
                &self.research,
                &self.journey.filters,
                &self.journey.search,
                self.player.as_ref(),
                self.active_player_difficulty(),
                &self.tooltip_world(),
            );
            if let Some(i) =
                ui::journey::grid_hit(l.list, self.journey.scroll, items.len(), self.hud_pointer())
            {
                let kind = items[i];
                if ui::journey::grid_context(&self.research, kind) == 29
                    && chest::inventory_has_room_for_prefixed(self, kind, 0)
                {
                    self.cursor_override = CURSOR_UNEQUIP;
                }
                return;
            }
        }
        // The ctx-3/ctx-4/ctx-32 shift-take arms (`ItemSlot.cs:664-671`): a
        // hovered world-chest cell (`chest >= 0`) or bank cell
        // (`bank_for_chest`, `GetCurrentContainer` `Player.cs:33812-33823`)
        // lights cursor 8 when `ItemSpace(item).CanTakeItemToPersonalInventory`
        // holds. While a shop is open the shop grid owns the (73, 258) rect, so
        // the cell probe stands down (the panel does not draw).
        if !self.crafting_open && self.shop_npc.is_none() {
            if let Some(bi) = crate::bank::bank_for_chest(chest) {
                if let Some(idx) = ui::inventory::bank_slot_at(&self.lookups, self.hud_pointer()) {
                    let item = self
                        .player
                        .as_ref()
                        .map(|p| p.banks[bi][idx])
                        .unwrap_or(EMPTY_SLOT);
                    let favorited = bi == 3
                        && self
                            .player
                            .as_ref()
                            .is_some_and(|p| p.vault_favorites[idx]);
                    if item.kind != 0
                        && item.count > 0
                        && !favorited
                        && self.chest_cell_has_room(&item)
                    {
                        self.cursor_override = CURSOR_FROM_CHEST;
                    }
                    return;
                }
            }
            if chest >= 0 {
                // `ChestUI.cs:376-377`: the hit test shares the draw's
                // `maxItems` window bound, not the 40-slot default.
                let max_items = chest::chest_max_items(&self.world_chests, chest);
                if let Some(abs) = ui::chest::slot_at_with_max_items(
                    self.hud_pointer(),
                    self.chest_scroll_row,
                    max_items,
                ) {
                    if let Some(s) = chest::chest_slot(&self.world_chests, chest as usize, abs) {
                        if s.kind != 0 && s.count > 0 && self.chest_cell_has_room(&s) {
                            self.cursor_override = CURSOR_FROM_CHEST;
                        }
                    }
                    return;
                }
            }
        }
        // ctx-0/ctx-1/ctx-2 deposit arms (`ItemSlot.cs:652-658`): any open
        // container (`chest != -1`, world chest or bank) takes the hovered
        // stack via `TryPlacingInChest` -> `GetCurrentContainer`; the coin/ammo
        // rows reach the same check. The trash/sell tail below must not fire
        // while a container is open.
        if chest != crate::bank::CHEST_CLOSED {
            if let Some(src) = self.chest_transfer_source() {
                if chest::try_placing_from(self, src, true) {
                    self.cursor_override = CURSOR_TO_CHEST;
                }
            }
            return;
        }
        // The tail arm — `GetAlternateClickAction`'s else-chain close
        // (`ItemSlot.cs:659-662`): Shift held and no crafting/reforge/chest
        // arm matched, so a hovered inventory slot with an item lights the
        // quick-trash cursor — or the SELL cursor while a shop is open
        // (`GetSellOrTrash`, `:186-197`: `npcShop <= 0` → Trash, the coin
        // kinds 71-74 → null, everything else → Sell). The head guard
        // (`:604-607`): air or favorited slots answer null. The ctx-1/ctx-2
        // rows reach the same tail (`:652-658`) (B5).
        //
        // `:659`'s `!Options.DisableQuickTrash && !flag` gate — the Shift
        // tail only exists while quick trash is on and the left-shift trash
        // option is off; with the defaults (`:28-30`) it is dead and the
        // click falls through to the ordinary movement.
        if self.settings.quick_trash || self.settings.disable_left_shift_trash {
            return;
        }
        self.set_sell_or_trash_cursor();
    }

    /// The ctx-3 shift-take cursor (`ItemSlot.cs:664-671`): `ItemSpace(item)`
    /// runs on the HOVERED chest stack itself, its prefix included —
    /// `Item.CanItemSlotAcceptPickup` merges only same-prefix stacks. The
    /// shared `chest::inventory_has_room_for` probes the cursor (prefix 0), so
    /// a prefixed chest stack would light the cursor with no legal merge
    /// target.
    fn chest_cell_has_room(&self, s: &ItemSlot) -> bool {
        if s.kind == 0 {
            return false;
        }
        let vault_enabled = self.player.as_ref().is_some_and(|p| p.void_vault_enabled);
        let vault = self.player.as_ref().map(|p| &p.banks[3]);
        let space = crate::item::item_space(
            &self.inventory,
            &self.equip.ammo,
            s.kind,
            s.prefix,
            |idx| self.is_favorite(idx),
            if vault_enabled { vault } else { None },
            |i| self.player.as_ref().is_some_and(|p| p.vault_favorites[i]),
        );
        // `ItemSpaceStatus.CanTakeItemToPersonalInventory` (`Player.cs:246-256`):
        // `CanTakeItem && !ItemIsGoingToVoidVault` — a vault-only fit is not
        // personal-inventory room (`chest.rs::inventory_has_room_for_prefixed`).
        if space.can_take && !space.to_void_vault {
            return true;
        }
        // The coin half (`Player.cs:39163-39167`): a coin's scan covers the
        // coin rows too (pInv 50-53).
        let max = registry::max_stack(s.kind);
        registry::is_coin(s.kind)
            && self
                .equip
                .coins
                .iter()
                .any(|c| c.count == 0 || (c.kind == s.kind && c.count < max))
    }

    /// The sell/trash cursor probe — `GetAlternateClickAction`'s
    /// `GetSellOrTrash` arm (`ItemSlot.cs:186-197`) over every surface the
    /// Control arm covers (`(uint)context <= 4 || context == 7 ||
    /// context == 32`, `:611`): a hovered coin/ammo cell (ctx 1/2), grid slot
    /// (ctx 0), world-chest cell (ctx 3) or bank cell (ctx 4/32) with a
    /// non-air, non-favorited item lights [`CURSOR_TRASH`], or [`CURSOR_SELL`]
    /// while a shop is open (the coin kinds 71-74 answer null). Shared by the
    /// Control arm (`:609-615`) and the Shift tail (`:659-662`).
    fn set_sell_or_trash_cursor(&mut self) {
        if let Some((ctx, k)) = self.coin_ammo_at_mouse() {
            let item = if ctx == 1 {
                self.equip.coins[k]
            } else {
                self.equip.ammo[k]
            };
            if item.count > 0 && !self.is_favorite(row_favorite_index(ctx, k)) {
                if self.shop_npc.is_none() {
                    self.cursor_override = CURSOR_TRASH;
                } else if !is_coin_kind(item.kind) {
                    self.cursor_override = CURSOR_SELL;
                }
                return;
            }
        }
        // The world-chest cell (context 3 — `ItemSlot.cs:611`'s
        // `(uint)context <= 4u`) lights the same trash/sell cursor over the
        // hovered stack; the ctx-3 cells have no favorite key space.
        let chest = self.open_container();
        if chest >= 0 && !self.crafting_open && self.shop_npc.is_none() {
            let max_items = chest::chest_max_items(&self.world_chests, chest);
            if let Some(abs) = ui::chest::slot_at_with_max_items(
                self.hud_pointer(),
                self.chest_scroll_row,
                max_items,
            ) {
                if let Some(s) = chest::chest_slot(&self.world_chests, chest as usize, abs) {
                    if s.count > 0 {
                        // `GetSellOrTrash` (`:186-197`): `npcShop <= 0` answers
                        // Trash; the chest panel never draws beside the shop,
                        // so the Sell half is unreachable here.
                        self.cursor_override = CURSOR_TRASH;
                    }
                }
                return;
            }
        }
        // The bank cells (contexts 4 `-2..-4` and 32 `-5` — `:611`'s
        // `<= 4u`/`== 32`); only the void vault keeps per-slot favorites.
        // A crafting-open bank surface is not drawn (`ChestUI.cs:81`), so it
        // must not answer the cursor probe either (a10-s03-1).
        if !self.crafting_open {
            if let Some(bi) = crate::bank::bank_for_chest(chest) {
                if let Some(idx) = ui::inventory::bank_slot_at(&self.lookups, self.hud_pointer()) {
                    let item = self
                        .player
                        .as_ref()
                        .map(|p| p.banks[bi][idx])
                        .unwrap_or(EMPTY_SLOT);
                    let favorited = bi == 3
                        && self
                            .player
                            .as_ref()
                            .is_some_and(|p| p.vault_favorites[idx]);
                    if item.count > 0 && !favorited {
                        if self.shop_npc.is_none() {
                            self.cursor_override = CURSOR_TRASH;
                        } else if !is_coin_kind(item.kind) {
                            self.cursor_override = CURSOR_SELL;
                        }
                    }
                    return;
                }
            }
        }
        if let Some(slot) = self.slot_at_mouse() {
            if slot < crate::item::INV
                && self.inventory[slot].count > 0
                && !self.is_favorite(slot)
            {
                if self.shop_npc.is_none() {
                    self.cursor_override = CURSOR_TRASH;
                } else if !is_coin_kind(self.inventory[slot].kind) {
                    self.cursor_override = CURSOR_SELL;
                }
            }
        }
    }

    /// The chest panel's transfer-button dispatch (`ChestUI.cs:279-303`'s
    /// cases 0-3, M3-STORE-2) against the open world chest's slots, with the
    /// C# world/bank deltas: LootAll rides the void vault when enabled, the
    /// DepositAll MoveCoins pre-pass runs for every container kind
    /// (`:543-562`) and QuickStack gets none (the pre-pass arms cover the
    /// bank kinds only, `:670-685`).
    fn chest_transfer_click(&mut self, id: usize) {
        let idx = self.open_container() as usize;
        // The open-container gate in `handle_chest_clicks` guarantees a live
        // store entry (`open_chest` opened it); the `get_mut` keeps the click
        // path panic-free regardless.
        let Some(wc) = self.world_chests.get_mut(idx) else {
            return;
        };
        // W4-c28: the pre-pass snapshot for the `32` diff (`ChestUI.cs:813-819`
        // sends one 32 per changed slot after the bulk transfer).
        let before = wc.slots.clone();
        let favs = self.favorite_slots.clone();
        // `ChestUI.DepositAll`'s processed rows (`ChestUI.cs:559-561`: `num`
        // 49..10 with `stack > 0 && type > 0 && !favorited`): each ends with
        // `CoinSlot.ForceSlotState(num, 0, player.inventory[num])` (`:652`).
        let deposit_rows: Vec<usize> = if id == 1 {
            (10..50)
                .rev()
                .filter(|&num| {
                    let s = self.inventory[num];
                    s.count > 0 && s.kind > 0 && !favs.contains(&num)
                })
                .collect()
        } else {
            Vec::new()
        };
        let fav = move |i: usize| favs.contains(&i);
        let Some(p) = self.player.as_mut() else {
            return;
        };
        // `LootAllFromChest`'s `CanGoIntoVoidVault` (`GetItemSettings.cs:55-56`)
        // + `IsVoidVaultEnabled` (`Player.cs:24550-24553`): the vault is
        // `GetItem`'s per-item last resort (`Player.cs:39395-39398`). Banks
        // ride the default `LootAllFromBank` and never pass a vault.
        let vault = if p.void_vault_enabled {
            Some(&mut p.banks[3])
        } else {
            None
        };
        // S1-P-i43 — the transfer cues ride the bare-`Main.rand` stand-in
        // (the click handler runs outside every SwapRandom block, the
        // `quick_transfer_from_slot` precedent); snapshot it across the
        // `wc`/`p` borrows.
        let mut rng = std::mem::replace(self.rngs.global(), tr_core::UnifiedRandom::default());
        match id {
            // `ChestUI.LootAll` (`:393-473`).
            0 => crate::bank::loot_all_with_favorites(
                &mut wc.slots,
                &mut self.inventory,
                &mut self.equip.coins,
                &mut self.equip.ammo,
                vault,
                &fav,
                &mut self.audio,
                &mut rng,
                &mut self.favorite_slots,
            ),
            // `ChestUI.DepositAll` (`:540-659`) — the MoveCoins pre-pass runs
            // for every container kind (`:543-562`).
            1 => {
                crate::bank::move_coins(
                    &mut wc.slots,
                    &mut self.inventory,
                    &mut self.equip.coins,
                    &mut self.equip.ammo,
                    &fav,
                    &mut self.audio,
                    &mut rng,
                );
                crate::bank::deposit_all(
                    &mut wc.slots,
                    &mut self.inventory,
                    &fav,
                    &mut self.audio,
                    &mut rng,
                );
            }
            // `ChestUI.QuickStack` (`:661-825`) — NO MoveCoins for a world
            // chest (`:670-685`'s arms are the bank kinds only), and the
            // source walk stops at pInv 49 (`num = 50`, `:717-720`), so the
            // coin rows are excluded (a09-B02-2).
            2 => crate::bank::quick_stack_with(
                &mut wc.slots,
                &mut self.inventory,
                &mut self.equip.coins,
                false,
                &fav,
                &mut self.audio,
                &mut rng,
            ),
            // `ChestUI.Restock` (`:871-995`) — the single PlaySound(7) on a
            // moved item (`:991-994`), S1-P-i43's faithful-cue decision.
            _ => {
                let _ = crate::bank::restock(
                    &mut wc.slots,
                    &mut self.inventory,
                    &mut self.equip.ammo,
                    &fav,
                    &mut self.audio,
                    &mut rng,
                );
            }
        }
        *self.rngs.global() = rng;
        // `ChestUI.cs:408` — LootAll's `CoinSlot.ForceSlotState(i, 3,
        // chest.item[i])` for every slot that held an item before the drain
        // (`:398`); `:652` — DepositAll's `ForceSlotState(num, 0,
        // player.inventory[num])` for every processed row.
        if id == 0 {
            for (i, pre) in before.iter().enumerate() {
                if pre.kind > 0 {
                    let after = wc.slots.get(i).copied().unwrap_or(EMPTY_SLOT);
                    self.coin_slot
                        .force_slot_state(i as i32, 3, after.kind, after.count);
                }
            }
        } else if id == 1 {
            for num in deposit_rows {
                let after = self.inventory[num];
                self.coin_slot
                    .force_slot_state(num as i32, 0, after.kind, after.count);
            }
        }
        // W4-c28: the bulk-transfer `32` fan-out. C# `ChestUI.QuickStack`
        // (`:809-815`) sends one `32` for EVERY chest slot (changed or not),
        // and LootAll (`:404-407`) sends one for every slot whose pre-loot
        // `type > 0` even when `GetItem` left it unchanged. Only DepositAll
        // and Restock send per actually-written slot (`:548`/`:945`), where
        // the changed-slot diff is the same slot set.
        if id == 2 {
            self.send_chest_item_all(idx as i32);
        } else if id == 0 {
            for (slot, pre) in before.iter().enumerate() {
                if pre.kind > 0 {
                    self.send_chest_item(idx as i32, slot);
                }
            }
        } else {
            self.send_chest_item_diff(idx as i32, &before);
        }
    }

    /// `ChestUI.cs:299-301` → `ItemSorting.SortChest` (`ItemSorting.cs:1573-1597`)
    /// → `SortInventory(chest, withSync: true, withFeedback: true)` over the open
    /// world chest's slots. The damage-ranked layer order
    /// (`AddSortingPrioritiesBasedOnPlayerDamage`, `:1356-1369`) reads the local
    /// player's `melee/ranged/magic/minionDamage` multipliers; the net-sync half
    /// is a no-op outside multiplayer (`Main.netMode != 1`, `:1613`).
    fn chest_sort_click(&mut self) {
        let idx = self.open_container() as usize;
        // The open-container gate in `handle_chest_clicks` guarantees a live
        // store entry; the `get_mut` keeps the click path panic-free regardless.
        let Some(wc) = self.world_chests.get_mut(idx) else {
            return;
        };
        // W4-c28: the pre-sort snapshot for the `32` stamp diff
        // (`ItemSorting.cs:1604-1623`).
        let before = wc.slots.clone();
        let mult = match self.player.as_ref() {
            Some(p) => [
                p.melee_damage,
                p.ranged_damage,
                p.magic_damage,
                p.minion_damage,
            ],
            None => [1.0; 4],
        };
        let glow = crate::item_sorting::sort_chest(&mut wc.slots, mult);
        // W4-g56 — the Sort-feedback glow (`ItemSorting.cs:1528-1530`, `chest !=
        // -1` true — a world chest is open): arm the chest glow pair.
        for (slot, hue) in glow {
            self.slot_glow.set_glow(slot, hue, true);
        }
        // `ItemSorting.cs:1613-1623` — the withSync `32` per changed slot
        // (netMode 1 + a world chest open; the helper gates both).
        self.send_chest_item_diff(idx as i32, &before);
    }

    /// `Main.cs:42939-42947` — the quick-stack-all button's left press:
    /// `Player.QuickStackAllChests` (`Player.cs:23353-23360`) then
    /// `SoundEngine.PlaySound(12)` (`:42946`). The `HasLockedInventory` gate
    /// (`Player.cs:23258-23265`) is `IsStackingItems() || pending actions`;
    /// the port's `inventoryChestStack`/`disableVoidBag` have no state (the
    /// net slot-lock is unported), and `LocalPlayerHasPendingInventoryActions`
    /// (`Main.cs:43731-43738`) reads `FakeCursorItem` (the GAMEPAD cursor, not
    /// `Main.mouseItem`) and the unported `CraftingRequests.HasPendingRequests`
    /// — so the gate is false in single-player and a held cursor stack does
    /// NOT block the button (a13/a13-064). W4-g21 batch 3, host 62.
    fn quick_stack_all_click(&mut self) {
        // `Player.HasLockedInventory` → `LocalPlayerHasPendingInventoryActions`
        // (`Player.cs:23258-23265`, `Main.cs:43731-43738`): false with only a
        // held mouse item; only an armed `FakeCursorItem` (banner claim) trips
        // it (a13/a13-064).
        if local_player_has_pending_inventory_actions(self) {
            return;
        }
        let smart = self.settings.stack_to_chests_mode == 1;
        // The banks-then-chests entry (`QuickStackToNearbyInventories`,
        // `QuickStacking.cs:232-236`). The bank MoveCoins pre-pass + the item
        // transfer into the in-range banks; the port's banks are always
        // unlocked and the tile-bank range scan is the caller's.
        self.quick_stack_banks();
        // The world-chest transfer (`QuickStackToNearbyChests`, `:251-266`).
        let favs = self.favorite_slots.clone();
        // Void-vault (`Bank4_0 + j` = 700 + j) favourites live in
        // `Player.vault_favorites`, never in `App.favorite_slots` (which is
        // capped at INV_SLOTS = 58); C# `AddQuickStackableItems` (`:397`)
        // skips `item.favorited` on the vault items themselves.
        let vault_favs = self
            .player
            .as_ref()
            .map(|p| p.vault_favorites)
            .unwrap_or([false; crate::bank::BANK_SLOTS]);
        let fav = move |i: usize| {
            if let Some(j) = i.checked_sub(crate::quick_stack::BANK4_0) {
                vault_favs.get(j).copied().unwrap_or(false)
            } else {
                favs.contains(&i)
            }
        };
        let use_void = crate::chest::use_void_bag(self);
        // `Main.netMode == 1` (`QuickStacking.cs:259-263` →
        // `SendQuickStackToNearbyChests`, `:289-299`): lock + send one `5` per
        // packed source slot, then the `85` request, and return before any
        // local chest transfer.
        if matches!(self.net, crate::app::NetRole::Client(_)) {
            let vault_src: Option<&[crate::item::ItemSlot]> = if use_void {
                self.player.as_ref().map(|p| &p.banks[3][..])
            } else {
                None
            };
            let src = crate::quick_stack::pack_quick_stackable_items(
                &self.inventory,
                vault_src,
                &fav,
            );
            let slots: Vec<i16> = src.iter().map(|s| s.slot_id as i16).collect();
            // `NetMessage.cs:205-209`: the `SendData(5)` writer clears an
            // empty live slot via `SetDefaults(0)` before encoding; mirror
            // the side effect on the live store first (AUDIT 4 c6981).
            for &slot in &slots {
                self.canonicalize_empty_wire_slot(slot);
            }
            let sent: Vec<(i16, crate::net::NetItem)> = slots
                .iter()
                .filter_map(|&slot| self.net_item_at_wire_slot(slot).map(|it| (slot, it)))
                .collect();
            let me = self.local_id as u8;
            if let crate::app::NetRole::Client(client) = &self.net {
                for (slot, item) in sent {
                    client.send(&crate::net::C2s::Inventory {
                        player_id: me,
                        slot,
                        item,
                    });
                }
                client.send(&crate::net::C2s::QuickStackRequest(
                    crate::net::QuickStackRequest {
                        slots,
                        smart_stack: smart,
                    },
                ));
            }
            self.audio.play_menu("Menu_Tick");
            return;
        }
        // The in-range chests (`NearbyChests.GetChestsInRangeOf`,
        // `NearbyChests.cs:10-31`): the port's `craft::chests_in_range` scans
        // the tile kinds within 600 px of the player's feet, dropping the
        // locked/in-use ones — but quick-stack KEEPS the locked chests (they
        // block the transfer, `DestinationHelper.locked`), so the scan here
        // includes them. The C# walks `Main.chest[]` instance order; the port
        // walks the store order (the recorded raster-order deviation).
        // `QuickStacking.cs:263` passes `player.position` (the hitbox
        // TOP-LEFT), not the centre (B9/F11).
        let player_pos = self.player.as_ref().map(|p| (p.x, p.y));
        let open_chests = self.open_chest_indices();
        // The range + locked scan first (immutable borrows), then the mutable
        // slot borrows — the two cannot overlap.
        let mut in_range: Vec<(usize, bool, (f32, f32))> = Vec::new();
        if let Some((px, py)) = player_pos {
            for (idx, wc) in self.world_chests.iter().enumerate() {
                if wc.tile == crate::chest::removed_tile() {
                    continue;
                }
                let cx = wc.tile.0 as f32 * 16.0 + 16.0;
                let cy = wc.tile.1 as f32 * 16.0 + 16.0;
                let dx = cx - px;
                let dy = cy - py;
                if dx * dx + dy * dy > crate::craft::CHEST_RANGE_PX * crate::craft::CHEST_RANGE_PX {
                    continue;
                }
                let locked = crate::chest::is_locked_or_in_use_any(
                    &self.world_chests,
                    &self.world,
                    idx,
                    &open_chests,
                );
                in_range.push((idx, locked, (cx, cy)));
            }
        }
        // The per-slot slices come from ONE `iter_mut` walk (the indices are
        // distinct, so the borrows are disjoint); the `in_range` raster order
        // is kept for the transfer itself.
        let wanted: std::collections::HashMap<usize, (bool, (f32, f32))> =
            in_range.into_iter().map(|(i, l, p)| (i, (l, p))).collect();
        let mut chests: Vec<(&mut [crate::item::ItemSlot], bool, (f32, f32), i32)> = Vec::new();
        for (idx, wc) in self.world_chests.iter_mut().enumerate() {
            if let Some(&(locked, pos)) = wanted.get(&idx) {
                // The lazy store's implicit airs: the C# `Chest.item[]` is
                // always `maxItems` long (`DestinationHelper.Reset`,
                // `QuickStacking.cs:53`, sets `itemCount = chest.maxItems`),
                // so pad each destination before `Dest::new` counts it.
                let max = wc.max_items;
                if wc.slots.len() < max {
                    wc.slots.resize(max, crate::item::EMPTY_SLOT);
                }
                chests.push((&mut wc.slots[..], locked, pos, idx as i32));
            }
        }
        // The void vault is a SOURCE (packed + restored), never a destination.
        let vault: Option<&mut [crate::item::ItemSlot]> = if use_void {
            self.player.as_mut().map(|p| &mut p.banks[3][..])
        } else {
            None
        };
        let outcome = crate::quick_stack::quick_stack_to_nearby_chests_full(
            crate::quick_stack::QuickStackInput {
                grid: &mut self.inventory,
                vault,
                fav: &fav,
                chests,
                smart_stack: smart,
            },
        );
        // `RestoreToPlayer`'s `else if (flag) ItemSlot.IndicateBlockedSlot(slot)`
        // (`QuickStacking.cs:360-363`): pulse every blocked source row red
        // (grid ctx 0; void vault rows carry Bank4_0 + j → ctx 32 slot j).
        for &slot_id in &outcome.blocked_slots {
            if slot_id < 50 {
                let is_air = self.inventory[slot_id].is_air();
                self.slot_glow
                    .add_blocked_pulse_with_air(0, slot_id as i32, is_air);
            } else if slot_id >= crate::quick_stack::BANK4_0 {
                let j = slot_id - crate::quick_stack::BANK4_0;
                let is_air = self
                    .player
                    .as_ref()
                    .and_then(|p| p.banks[3].get(j))
                    .map(|s| s.is_air())
                    .unwrap_or(true);
                self.slot_glow
                    .add_blocked_pulse_with_air(32, j as i32, is_air);
            }
        }
        // `IndicateBlockedChests`/`Chest.IndicateBlockedChest` (`:270-287`):
        // the port has no world particle system, so the red blocked-chest
        // particle stays parked (the blocked list is still produced by the
        // engine, not discarded). `Main.netMode == 2` (`:270-280`, `:356-359`):
        // the host broadcasts the changed chest slots (`SyncSlot` → `32`) and
        // every restored source slot (`5`, blocked flag in bit 1).
        if let crate::app::NetRole::Host(server) = &self.net {
            let me = self.local_id as u8;
            for &(chest, slot, item) in &outcome.changed_chests {
                server.broadcast(&crate::net::S2c::ChestItem(crate::net::ChestItem {
                    chest: chest as i16,
                    slot: slot as u8,
                    stack: item.count.min(i16::MAX as u32) as i16,
                    prefix: item.prefix.min(u8::MAX as u16) as u8,
                    kind: item.kind as i16,
                }));
            }
            for s in &outcome.source {
                let favorited = if s.slot_id >= crate::quick_stack::BANK4_0 {
                    self.player.as_ref().is_some_and(|p| {
                        p.vault_favorites
                            .get(s.slot_id - crate::quick_stack::BANK4_0)
                            .copied()
                            .unwrap_or(false)
                    })
                } else {
                    self.favorite_slots.contains(&s.slot_id)
                };
                server.broadcast(&crate::net::S2c::Inventory {
                    player_id: me,
                    slot: s.slot_id as i16,
                    item: crate::net::NetItem {
                        kind: s.item.kind as i16,
                        stack: s.item.count.min(i16::MAX as u32) as i16,
                        prefix: s.item.prefix.min(u8::MAX as u16) as u8,
                        favorited,
                        blocked: s.blocked,
                    },
                });
            }
        }
        // `SoundEngine.PlaySound(12)` (`Main.cs:42946`) — AFTER the transfer.
        self.audio.play_menu("Menu_Tick");
    }

    /// `QuickStacking.QuickStackToNearbyBanks` (`QuickStacking.cs:238-249`):
    /// MoveCoins into each in-range bank, then the item transfer.
    /// `NearbyChests.GetBanksInRangeOf` (`NearbyChests.cs:33-91`) first scans
    /// the container projectiles (`:44-60`: Money Trough/Chester 525/960 → -2,
    /// Void Lens 734 → -5, `Projectile.cs:80567-80581`), then the bank tiles
    /// (`:61-89`: piggy 29 / safe 97 / defender 463 / void 491) with a switch
    /// on the tile type and no `active` check (F499 c0077).
    fn quick_stack_banks(&mut self) {
        let Some(p) = self.player.as_ref() else { return };
        // `NearbyChests.GetBanksInRangeOf` (`NearbyChests.cs:41-43`) roots its
        // scan rect in `player.Center.ToTileCoordinates()` (`:42`,
        // `(int)Coord >> 4` of `Utils.cs:1891-1894`) — unlike the chest scan,
        // which reads `player.position` (`:10`, `:24`; the port's `chest_scan`
        // half keeps that top-left).
        let (cx, cy) = p.center();
        let reach = (crate::craft::CHEST_RANGE_PX / 16.0 + 2.0) as i32;
        let tx = (cx as i32) >> 4;
        let ty = (cy as i32) >> 4;
        // The void vault refuses while a Closed Void Bag 5325 is carried
        // (`ContainerIndexToPlayerBank`, `NearbyChests.cs:118-127`); the C#
        // scan walks `player.inventory[0..58]`, the port's grid/coin/ammo rows.
        let closed_void_bag = self
            .inventory
            .iter()
            .chain(self.equip.coins.iter())
            .chain(self.equip.ammo.iter())
            .any(|s| s.count > 0 && s.kind == 5325);
        // The bank kinds in range, deduped by bank index (`!scratch.Contains(
        // bank)`, `:55`/`:83`). `NearbyChests.cs:44-60`: the container
        // projectiles first, in `Main.projectile[0..1000]` slot order. The
        // projectile `Hitbox.ClosestPointInRect(player.Center)`
        // (`Utils.cs:1645-1665`) `ToTileCoordinates` must fall in the
        // rectangle (`:41-43`), then `ContainerIndexToPlayerBank` applies the
        // -5 Closed Void Bag gate.
        let mut found: Vec<usize> = Vec::new();
        for proj in self.projectiles.slots() {
            if !proj.active {
                continue;
            }
            let bi = match proj.kind {
                525 | 960 => 0, // `TryGetContainerIndex`: bank (-2)
                734 => 3,       // `TryGetContainerIndex`: bank4 (-5)
                _ => continue,
            };
            if bi == 3 && closed_void_bag {
                continue;
            }
            // `Entity.Hitbox` (`Entity.cs:171-176`): integer top-left, int
            // width/height; the two sequential clamps per axis (no
            // `f32::clamp`, `Utils.cs:1645-1665`).
            let left = (proj.pos.x as i32) as f32;
            let top = (proj.pos.y as i32) as f32;
            let right = left + proj.w;
            let bottom = top + proj.h;
            let mut qx = cx;
            if qx < left {
                qx = left;
            }
            if qx > right {
                qx = right;
            }
            let mut qy = cy;
            if qy < top {
                qy = top;
            }
            if qy > bottom {
                qy = bottom;
            }
            let qtx = (qx as i32) >> 4;
            let qty = (qy as i32) >> 4;
            if qtx < tx - reach
                || qtx > tx + reach
                || qty < ty - reach
                || qty > ty + reach
            {
                continue;
            }
            if !found.contains(&bi) {
                found.push(bi);
            }
        }
        // `NearbyChests.cs:61-89`: the bank tiles in raster order
        // (`for j = Left..Right`, `for k = Top..Bottom`), deduped against the
        // projectile entries (`:83`). The switch is on `Main.tile[j, k].type`
        // with NO `active` check (an inactive bank tile still counts); the
        // bounds are `WorldGen.InWorld` (`:65`) = `world.tile`'s `Some`.
        for j in (tx - reach)..=(tx + reach) {
            for k in (ty - reach)..=(ty + reach) {
                let Some(t) = self.world.tile(j, k) else { continue };
                let bi = match t.kind {
                    29 => 0,  // piggy bank → bank (-2)
                    97 => 1,  // safe → bank2 (-3)
                    463 => 2, // defender's forge → bank3 (-4)
                    491 => 3, // void vault → bank4 (-5)
                    _ => continue,
                };
                if bi == 3 && closed_void_bag {
                    continue;
                }
                if !found.contains(&bi) {
                    found.push(bi);
                }
            }
        }
        if found.is_empty() {
            return;
        }
        let favs = self.favorite_slots.clone();
        let fav = move |i: usize| favs.contains(&i);
        // MoveCoins into each bank (the audio/rng pre-pass, `ChestUI.MoveCoins`
        // `:997-1207`), then the item transfer. The banks borrow disjointly.
        let mut rng = std::mem::replace(self.rngs.global(), tr_core::UnifiedRandom::default());
        for &bi in &found {
            let Some(p) = self.player.as_mut() else { break };
            crate::bank::move_coins(
                &mut p.banks[bi],
                &mut self.inventory,
                &mut self.equip.coins,
                &mut self.equip.ammo,
                &fav,
                &mut self.audio,
                &mut rng,
            );
        }
        *self.rngs.global() = rng;
        // The item transfer into the in-range banks (no void vault source).
        let Some(p) = self.player.as_mut() else { return };
        // One `iter_mut` walk yields the four disjoint bank slices; the
        // `found` raster order is kept for the transfer.
        let mut slots: [Option<&mut [crate::item::ItemSlot]>; 4] = [None, None, None, None];
        for (i, b) in p.banks.iter_mut().enumerate() {
            slots[i] = Some(&mut b[..]);
        }
        let banks: Vec<&mut [crate::item::ItemSlot]> =
            found.iter().filter_map(|&bi| slots[bi].take()).collect();
        crate::quick_stack::quick_stack_to_nearby_banks(&mut self.inventory, &fav, banks);
    }

    /// `Main.cs:42948-42954` — the quick-stack button's right press:
    /// `Player.Settings.CycleQuickStackMode` + `SoundEngine.PlaySound(10)`
    /// (`:42952`) + `Main.SaveSettings` (`:42953`). W4-g21 batch 3, host 63.
    fn quick_stack_mode_click(&mut self) {
        self.settings.stack_to_chests_mode =
            crate::quick_stack::cycle_quick_stack_mode(self.settings.stack_to_chests_mode);
        self.audio.play_menu("Menu_Open"); // `PlaySound(10)` (`:42952`)
        let _ = self.settings.save(); // `Main.SaveSettings` (`:42953`)
    }

    /// `Main.cs:42981-42986` — the sort-inventory button's left press:
    /// `ItemSorting.SortInventory` (`ItemSorting.cs:1560-1571`) then
    /// `SoundEngine.PlaySound(12)` (`:42985`). The `HasLockedInventory` gate is
    /// the quick-stack one (`Player.cs:23258-23265`: `IsStackingItems()` ||
    /// pending actions, false in single-player — a held `Main.mouseItem` is
    /// not `FakeCursorItem`, a13/a13-064); the Coin Gun 905 suppresses the
    /// coin consolidation. W4-g21 batch 3, host 64.
    fn sort_inventory_click(&mut self) {
        // `ItemSorting.SortInventory`'s `HasLockedInventory` gate (see
        // `quick_stack_all_click`; a held `Main.mouseItem` does not trip it).
        if local_player_has_pending_inventory_actions(self) {
            return;
        }
        let has_coin_gun = self.inventory.iter().chain(self.equip.coins.iter()).chain(self.equip.ammo.iter())
            .any(|s| s.count > 0 && s.kind == 905);
        let mult = match self.player.as_ref() {
            Some(p) => [p.melee_damage, p.ranged_damage, p.magic_damage, p.minion_damage],
            None => [1.0; 4],
        };
        // The sort closure owns a copy of the favourite list: `sort_inventory`
        // borrows the inventory mutably, and the prune below needs
        // `favorite_slots` back afterwards.
        let fav = {
            let favs = self.favorite_slots.clone();
            move |i: usize| favs.contains(&i)
        };
        let (vault_enabled, center) = self.player.as_ref().map_or((false, (0.0, 0.0)), |p| {
            (p.void_vault_enabled, p.center())
        });
        let show_item_text = self.settings.pickup_text;
        let bottom_world = self.world.height as f32 * tr_core::TILE_PX;
        // The overflow's `GetItem` fills chime on the bare `Main.rand` stand-in
        // (the click handlers run outside every swap), then the vault fills
        // (`void_vault_take`) and the world drops below share the stream.
        let mut rng = std::mem::replace(self.rngs.global(), tr_core::UnifiedRandom::default());
        let mut on_fill = |kind: u16, moved: u32, to_vault: bool| {
            crate::world_sim::items::spawn_pickup_popup(
                &mut self.popup_texts,
                &self.lookups,
                show_item_text,
                bottom_world,
                if to_vault {
                    crate::popup_text::Context::ItemPickupToVoidContainer
                } else {
                    crate::popup_text::Context::RegularItemPickup
                },
                kind,
                0,
                moved,
                [center.0, center.1],
            );
        };
        let bank4 = self.player.as_mut().map(|p| &mut p.banks[3]);
        let (overflow, glow, coin_cleared) = crate::item_sorting::sort_inventory(
            &mut self.inventory,
            &mut self.equip.coins,
            &mut self.equip.ammo,
            &fav,
            has_coin_gun,
            mult,
            bank4,
            vault_enabled,
            &mut self.audio,
            &mut rng,
            Some(&mut self.favorite_slots),
            &mut on_fill,
        );
        // `ItemSorting.cs:1753`: the `TurnToAir` clear also took every cleared
        // coin slot's `favorited` bit (`Item.cs:42080`, `:41237`), so drop
        // ONLY the indexes the clear actually ran on (`coin_cleared`, returned
        // empty on the occupied<needed bail at `:1745-1748` and with the Coin
        // Gun `has_coin_gun` gate, `:1564-1567`) from `App.favorite_slots`
        // (a09-IS04-1).
        self.favorite_slots.retain(|f| !coin_cleared.contains(f));
        // `ItemSorting.cs:1584-1586`: `withFeedback` arms `ItemSlot.SetGlow`
        // per written slot; the inventory sort passes `chest = false` (the
        // chest/bank sorts already do this).
        for (slot, hue) in glow {
            self.slot_glow.set_glow(slot, hue, false);
        }
        // The coin-overflow tail (`SortCoins`, `:1811-1817`): `sort_inventory`
        // already re-deposited what fits and offered the rest to the void
        // vault (`Player.cs:39784-39787`); whatever is left THERE is
        // `GetOrDropItem`'s `RequestNewItem` world drop (`Player.cs:
        // 7180-7186`) — no second pickup attempt (a09-IS04-3).
        if !overflow.is_empty() {
            for (kind, left) in overflow {
                crate::world_sim::items::spawn_item_drop_px(
                    &mut self.items,
                    &mut rng,
                    kind,
                    left,
                    glam::Vec2::new(center.0, center.1),
                );
            }
        }
        *self.rngs.global() = rng;
        self.audio.play_menu("Menu_Tick"); // `PlaySound(12)` (`:42985`)
    }

    /// One ctx-3 cell's click pair (`ItemSlot.Handle`'s `LeftClick` +
    /// `ItemSlot.Handle`'s `LeftClick` + `RightClick` order, `ItemSlot.cs:560-569`): the left press runs the
    /// cursor-8 shift transfer or the action-0 movement, the held right
    /// button runs the stack-split.
    fn chest_slot_click(&mut self, abs: usize, left: bool, right_held: bool) {
        // `ItemSlot.LeftClick`/`RightClick` head (`ItemSlot.cs:888-891`,
        // `:1616-1619`): pending inventory actions (an armed banner-claim
        // `FakeCursorItem`) refuse the slot click.
        if local_player_has_pending_inventory_actions(self) {
            return;
        }
        let chest_idx = self.open_container() as usize;
        // `ItemSlot.Handle` (`ItemSlot.cs:560-568`) always calls `RightClick`
        // after `LeftClick`: an override, a busy refusal or the movement ends
        // only the LEFT pass, so the left arms `break 'left` and the
        // `right_held` block below still runs in the same frame.
        'left: {
        // `OverrideLeftClick`'s cursor-2 arm (`ItemSlot.cs:709-715`): the
        // Alt+chat share appends the cell's tag and consumes the press
        // before the cursor-8/6/10 arms and the movement (`LeftClick`
        // returns on `OverrideLeftClick`'s `true`, `:895-898`).
        if left && self.cursor_override == CURSOR_CHAT {
            let item = chest::chest_slot(&self.world_chests, chest_idx, abs).unwrap_or(EMPTY_SLOT);
            self.share_item_to_chat(&item);
            break 'left;
        }
        if left && self.cursor_override == CURSOR_FROM_CHEST {
            // `OverrideLeftClick`'s cursor-8 arm (`ItemSlot.cs:772-784`):
            // `inv[slot] = player.GetItem(inv[slot], QuickTransferFromSlot)`
            // (`:775`); consumes the click (the action-0 movement does not run).
            chest::quick_transfer_from_slot(self, abs);
            // `:778-781` — the ctx-3 shift-take's `32` (world chests only).
            self.send_chest_item(chest_idx as i32, abs);
            // `:782` — `CoinSlot.ForceSlotState(slot, context, inv[slot])` on
            // the post-transfer cell (also a reset when the take drained it).
            let remaining =
                chest::chest_slot(&self.world_chests, chest_idx, abs).unwrap_or(EMPTY_SLOT);
            self.coin_slot
                .force_slot_state(abs as i32, 3, remaining.kind, remaining.count);
            break 'left;
        }
        // `OverrideLeftClick`'s cursor-6/10 arms (`ItemSlot.cs:731-748` /
        // `:823-841`) over a ctx-3 cell: the Shift quick-trash / sell. The
        // cursor override already encodes the gate — `set_sell_or_trash_cursor`
        // lights it for the hovered chest stack.
        if left && self.cursor_override == CURSOR_TRASH {
            let target =
                chest::chest_slot(&self.world_chests, chest_idx, abs).unwrap_or(EMPTY_SLOT);
            if target.count > 0 {
                // `:731-748`: the Journey research pre-step (`:733-737`: the
                // clone only-finishes attempt then the old trash stack,
                // non-short-circuit `|`) runs before the stack replaces the
                // trash contents (`:739`), `TrashItem` then 7 (`:736`/`:738`),
                // the cell turns to air and the ctx-3 `32` follows (`:742-745`).
                let researched = self.cursor_trash_research(target);
                self.equip.trash = target;
                chest::set_chest_slot(&mut self.world_chests, chest_idx, abs, EMPTY_SLOT);
                if !researched {
                    if let Some(idx) = crate::soundid::SOUND_STYLES
                        .iter()
                        .position(|s| s.name == "TrashItem")
                    {
                        self.audio
                            .play_use_sound(idx as u16, -1.0, -1.0, 0.0, self.rngs.global());
                    }
                }
                self.audio
                    .play_grab_sound(-1.0, -1.0, self.rngs.global());
                self.send_chest_item(chest_idx as i32, abs);
                self.coin_slot.force_slot_state(abs as i32, 3, 0, 0);
            }
            break 'left;
        }
        if left && self.cursor_override == CURSOR_SELL {
            let target =
                chest::chest_slot(&self.world_chests, chest_idx, abs).unwrap_or(EMPTY_SLOT);
            if target.count > 0 && !is_coin_kind(target.kind) {
                // `:823-841`: SellItem pays (sound 18), else the value-0
                // giveaway (sound 7); the cell turns to air either way. The
                // giveaway test is the INSTANCE value, like `sell_item` prices.
                let value = crate::prefix::prefixed_stats(target.kind, target.prefix)
                    .map(|s| s.value)
                    .unwrap_or(crate::itemdata::ITEMS[target.kind as usize].value);
                let paid = self.sell_item(&target);
                if paid > 0 || value == 0 {
                    crate::shop::add_item_to_shop(
                        &mut self.shop_stock,
                        &mut self.shop_sellback,
                        &target,
                    );
                    chest::set_chest_slot(&mut self.world_chests, chest_idx, abs, EMPTY_SLOT);
                    if paid > 0 {
                        self.audio.play_single_voice("Coins", -1.0, -1.0);
                    } else {
                        self.audio
                            .play_grab_sound(-1.0, -1.0, self.rngs.global());
                    }
                }
            }
            break 'left;
        }
        // The left busy gate (`LeftClick` `:895`: `itemAnimation != 0 ||
        // itemTime != 0`) refuses only the left pass; `RightClick` checks
        // only `itemAnimation > 0` (`:1622-1625`) in its own gate below.
        if left && (self.swing > 0.0 || self.item_time > 0.0) {
            break 'left;
        }
        if left {
            let mut held = self.mouse_item;
            // The chest slot IS an `ItemSlot` now (M3-CHEST-INT) — the
            // fabricated view is gone and the slot's prefix rides the whole
            // movement (take / place / CanStack merge / swap).
            let mut target =
                chest::chest_slot(&self.world_chests, chest_idx, abs).unwrap_or(EMPTY_SLOT);
            // `PickItemMovementAction` ctx 3 → action 0 (`ItemSlot.cs:1480-1482`)
            // — the shared movement. Context 3 is not in
            // `retainFavoriteOnMoveAt` (`:362-366`), so both sides lose
            // `favorited` (`MouseItemSwap` `:1227-1235`).
            let (moved, _, _) =
                left_click_movement_fav(&mut held, &mut target, false, false, false);
            if moved {
                // W4-d79 — case-7 Grab pitch + pool, bare stream
                // (`ItemSlot.cs:1010`).
                self.audio
                    .play_grab_sound(-1.0, -1.0, self.rngs.global());
            }
            self.mouse_favorited = false;
            // The positional grid/coin/ammo favourites: a ctx-3 move clears
            // (`retainFavoriteOnMoveAt[3]` false), so an emptied source cell's
            // stale index drops (mirrors the ctx-4/32 prune,
            // `ItemSlot.cs:1230-1234`).
            {
                let App {
                    inventory,
                    equip,
                    favorite_slots,
                    ..
                } = self;
                favorite_slots.retain(|&f| {
                    if f < crate::item::INV {
                        inventory[f].count > 0
                    } else if f < crate::item::INV + crate::inv::COINS {
                        equip.coins[f - crate::item::INV].count > 0
                    } else if f < crate::item::INV + crate::inv::COINS + crate::inv::AMMO {
                        equip.ammo[f - crate::item::INV - crate::inv::COINS].count > 0
                    } else {
                        true
                    }
                });
            }
            // `:976-979` — the emptied slot turns to air (the air-normalizing
            // write; the moved-in item keeps its prefix).
            chest::set_chest_slot(&mut self.world_chests, chest_idx, abs, target);
            self.mouse_item = held;
            // `CoinSlot.ForceSlotState(slot, context, inv[slot])` — the
            // chest transfer's tail (`ItemSlot.cs:984-988`, S1-H-9; ctx 3).
            self.coin_slot
                .force_slot_state(abs as i32, 3, target.kind, target.count);
            // `:984-988` — the ctx-3 left-click's `32` (W4-c28 container cadence).
            self.send_chest_item(chest_idx as i32, abs);
        }
        } // 'left
        // `RightClick`'s `itemAnimation > 0` refusal (`ItemSlot.cs:1622-1625`
        // — `itemTime` gates `LeftClick` only, `:895`).
        if right_held && self.swing <= 0.0 {
            // `RightClick`'s ctx-3 swap block (`ItemSlot.cs:1663-1675`,
            // S1-P-i48): an air cursor or one that cannot stack with the
            // cell enters the `HasItemSwap` cycle then the `SwapEquip`
            // ladder before the paced pickup split.
            let target = chest::chest_slot(&self.world_chests, chest_idx, abs).unwrap_or(EMPTY_SLOT);
            let can_stack = crate::bank::can_stack(&self.mouse_item, &target);
            if self.mouse_item.count == 0 || !can_stack {
                if target.count == 1 && crate::sortdata::HAS_ITEM_SWAP.get(target.kind) {
                    // `:1646-1653` — the variant cycle on the press edge.
                    if self.ui_right_press {
                        let mut item = target;
                        if let Some(new_kind) = crate::app::equip_swap::try_item_swap(&mut item) {
                            chest::set_chest_slot(&mut self.world_chests, chest_idx, abs, item);
                            // `AfterItemSwap` (`:1975-1987`). W4-d79 — case 22
                            // Unlock draw-free pool, case 7 Grab pitch + pool,
                            // bare stream.
                            match crate::app::equip_swap::after_item_swap_cue(new_kind) {
                                "Unlock" => {
                                    self.audio.play_single_voice("Unlock", -1.0, -1.0);
                                }
                                _ => {
                                    self.audio
                                        .play_grab_sound(-1.0, -1.0, self.rngs.global());
                                }
                            }
                            self.stack_split = 30; // `:2007`
                            self.ui_right_press = false; // `:2008`
                            // No ctx-3 `32` here: the HasItemSwap arm returns
                            // before `PickupItemIntoMouse` (`ItemSlot.cs:1646-1653`),
                            // and `TryItemSwap`/`AfterItemSwap` (`:1879-1987`)
                            // send nothing.
                        }
                    }
                    return;
                }
                if target.count == 1
                    && target.kind > 0
                    && (crate::app::equip_swap::can_be_equipped(&target)
                        || registry::get(target.kind).is_some_and(|d| d.dye > 0))
                {
                    // `:1667-1675` — `SwapEquip` on the press edge. The
                    // chest-source favourite clear has no port key space
                    // (the favourites are grid-positional).
                    if self.ui_right_press {
                        let mut item = target;
                        if self.swap_equip_click(None, &mut item) {
                            chest::set_chest_slot(&mut self.world_chests, chest_idx, abs, item);
                        }
                        // `:3380-3383` — SwapEquip's ctx-3 `32` tail (fires
                        // on the attempt, success or not — the C# sends
                        // after the swap ladder unconditionally).
                        self.send_chest_item(chest_idx as i32, abs);
                    }
                    return;
                }
            }
            self.chest_slot_stack_split(abs);
        }
    }

    /// `ItemSlot.PickupItemIntoMouse` (`ItemSlot.cs:1695-1750`): move exactly
    /// one item from `slot` onto the cursor. An air cursor clones the slot at
    /// stack 0 — name and prefix included (`:1721`'s `inv[slot].Clone()`) —
    /// then `mouseItem.stack++` / `slot--` (`:1738-1742`); the emptied slot
    /// turns to air (`:1743-1746`). Returns false when the `:1707` gate
    /// refuses (an air slot, or an alien/full cursor). The `:1706-1713`
    /// favourite carry (a favourited stack of 1 moves its flag onto the
    /// cursor clone, else clears it) runs in `right_click_split` through
    /// `App.mouse_favorited` and the positional `favorite_slots` key.
    fn pickup_one_into_mouse(&mut self, slot: &mut ItemSlot) -> bool {
        if slot.kind == 0 || slot.count == 0 {
            return false;
        }
        let max = registry::max_stack(slot.kind);
        // `:1707` — `(CanStack(mouseItem, inv[slot]) && mouseItem.stack <
        // maxStack) || mouseItem.type == 0` (`Item.CanStack` = same kind AND
        // same prefix, `Item.cs:42057-42064`).
        let can_take = self.mouse_item.count == 0
            || (crate::bank::can_stack(&self.mouse_item, slot) && self.mouse_item.count < max);
        if !can_take {
            return false;
        }
        if self.mouse_item.count == 0 {
            self.mouse_item = ItemSlot { count: 0, ..*slot };
        }
        self.mouse_item.count += 1; // `:1738`
        slot.count -= 1; // `:1741`
        if slot.count == 0 {
            *slot = EMPTY_SLOT; // `:1743-1746`
        }
        true
    }

    /// `ItemSlot.RightClick`'s pickup block (`ItemSlot.cs:1678-1691`,
    /// `PickupItemIntoMouse` `:1695-1750`): the `stackSplit > 1` gate, then
    /// `superFastStack + 1` one-item `PickupItemIntoMouse` transfers, sound 12
    /// (`:1688`) and `RefreshStackSplitCooldown` (`:1752-1762`) after each.
    /// `PickupItemIntoMouse` also runs its two
    /// tails inside EVERY iteration: `CoinSlot.ForceSlotState(slot, context,
    /// inv[slot])` (`:1725`) and — for the ctx-3 world chest — the client
    /// `NetMessage.SendData(32)` (`:1726-1729`), which reads the
    /// already-decremented cell. `context`/`slot_idx` are the C# `context`
    /// and `slot` arguments. Returns the (possibly drained) slot so the caller
    /// can write it back to its container. The ctx-0/3 `SwapEquip` ladder
    /// (`:1663-1676`) and the `HasItemSwap` cycle (`:1646-1653`) run in the
    /// callers BEFORE this split (S1-P-i48); the OpenableBag arm
    /// (`:1638-1645`) opens the container in the callers BEFORE this split
    /// (W4-f35 — every bag kind).
    fn right_click_split(&mut self, mut slot: ItemSlot, context: i32, slot_idx: i32) -> ItemSlot {
        if self.stack_split > 1 || slot.kind == 0 || slot.count == 0 {
            return slot; // `:1678-1681` (`stackSplit > 1 || inv[slot].IsAir`)
        }
        // The ctx-3 slot IS the chest cell in `ItemSlot.Handle` (`inv` =
        // `Main.chest[player.chest].item`), so each pickup's store write must
        // land before its `SendData(32)` reads the cell back (`NetMessage.cs:
        // 864-877`).
        let chest_idx = if context == 3 { self.open_container() } else { -1 };
        // The slot's favourite bit before the pickup (`PickupItemIntoMouse`
        // `:1706-1713`): grid / coin / ammo slots ride the positional
        // `favorite_slots` keys, the void vault (ctx 32) rides
        // `vault_favorites[slot_idx]`; ctx 3/4 items cannot be favourited.
        let slot_fav = match context {
            0 | 1 | 2 => self.is_favorite(slot_idx as usize),
            5 => self.reforge_favorite,
            32 => self.player.as_ref().is_some_and(|p| {
                p.vault_favorites
                    .get(slot_idx as usize)
                    .copied()
                    .unwrap_or(false)
            }),
            _ => false,
        };
        let transfers = self.super_fast_stack + 1; // `:1682`
        for _ in 0..transfers {
            if self.mouse_item.count == 0 {
                // `:1706-1713`: an air cursor clones the slot and copies its
                // `favorited` only when the slot stack is a single item.
                self.mouse_favorited = slot_fav && slot.count == 1;
            }
            if !self.pickup_one_into_mouse(&mut slot) {
                break; // the `:1685` condition refuses (air/alien/full cursor)
            }
            if slot.count == 0 {
                // `:1721-1724`: the drained cell becomes `new Item()` —
                // its favourite clears (`favorited = false`).
                match context {
                    0 | 1 | 2 => {
                        set_favorite_slot(&mut self.favorite_slots, slot_idx as usize, false)
                    }
                    5 => self.reforge_favorite = false,
                    32 => {
                        if let Some(p) = self.player.as_mut() {
                            if let Some(f) = p.vault_favorites.get_mut(slot_idx as usize) {
                                *f = false;
                            }
                        }
                    }
                    _ => {}
                }
            }
            if chest_idx >= 0 {
                chest::set_chest_slot(
                    &mut self.world_chests,
                    chest_idx as usize,
                    slot_idx as usize,
                    slot,
                );
            }
            // `PickupItemIntoMouse` (`:1725`): `CoinSlot.ForceSlotState(slot,
            // context, inv[slot])` after EVERY pickup — on a drained cell this
            // resets the rank to air (0, 0).
            self.coin_slot
                .force_slot_state(slot_idx, context, slot.kind, slot.count);
            if context == 3 && chest_idx >= 0 {
                // `:1726-1729`: the ctx-3 client's `32` per pickup
                // (`NetMessage.SendData(32, ..., player.chest, slot)`).
                self.send_chest_item(chest_idx, slot_idx as usize);
            }
            self.audio.play_menu("Menu_Tick"); // `:1688` — `SoundEngine.PlaySound(12)`
            // `RefreshStackSplitCooldown` (`:1752-1762`).
            self.stack_split = if self.stack_split == 0 {
                30 // `:1756`
            } else {
                self.stack_delay // `:1760`
            };
            if slot.count == 0 {
                break;
            }
        }
        slot
    }

    /// `ItemSlot.RightClick`'s stack-split for context 3 (`ItemSlot.cs:
    /// 1678-1691` + `PickupItemIntoMouse` `:1695-1750`) — the ctx-3 chest
    /// cell rides the shared paced one-per-transfer split (`right_click_split`
    /// writes the cell back and fires `ForceSlotState` + the client `32` per
    /// pickup, `:1725-1729`).
    fn chest_slot_stack_split(&mut self, abs: usize) {
        if self.stack_split > 1 {
            return; // `:1678`
        }
        let chest_idx = self.open_container() as usize;
        let Some(s) = chest::chest_slot(&self.world_chests, chest_idx, abs) else {
            return;
        };
        if s.kind == 0 || s.count == 0 {
            return; // `:1678`'s `inv[slot].IsAir` — no write, no resize
        }
        let _ = self.right_click_split(s, 3, abs as i32);
    }

    /// `menuMode = 12` (`Main.cs:50268-50273`, `:52047-52054`), also the
    /// `UIMultiplayerLobby` Back (`UIMultiplayerLobby.cs:1543-1551`):
    /// `LoadPlayers(); menuMultiplayer = true;
    /// ClearPendingPlayerSelectCallbacks();
    /// _pendingCharacterSelect = OpenMPLobbyUI_SetJoinPage; menuMode = 1`.
    /// `enter_front(CharSelect)` re-lists `Players/` (`Main.LoadPlayers`,
    /// `:4001-4032`) and parks the legacy menu; `pending_mp_join` parks the
    /// pending join-page callback so `CharPlay` opens the multiplayer lobby
    /// Join-page stand-in (`Page::Multiplayer`) instead of the world select
    /// (`SelectPlayer`, `:68058-68063`).
    pub(crate) fn begin_multiplayer(&mut self) {
        self.menu_server = false;
        self.host_pending = false;
        self.host_world = None;
        self.pending_mp_join = true;
        self.enter_front(FrontScreen::CharSelect);
    }

    /// `Main.AutoHost` (`Main.cs:5429-5435`, the Host & Play intent:
    /// `menuMultiplayer = true; menuServer = true;
    /// ClearPendingPlayerSelectCallbacks(); menuMode = 1`): the port's
    /// `Action::HostAndPlay` row is the lobby Join page's `UI.New` host
    /// stand-in (`UIMultiplayerLobby.cs:1524-1534`, see `docs/ANALYSIS.md`).
    /// `enter_front(CharSelect)`
    /// re-lists `Players/` (`Main.LoadPlayers`, `:4001-4032`) and parks the
    /// legacy menu. From there `CharPlay` opens the world select
    /// (`SelectPlayer`'s `menuServer` arm, `Main.cs:68049-68082`, host branch
    /// `:68078-68082`) and `WorldPlay` parks the selected file on `host_world`
    /// and opens `menuMode = 30` (`app/flow.rs`); the password submit
    /// (`Main.HostAndPlay`, `Main.cs:53359-53417`) is the load/enter.
    pub(crate) fn begin_host_and_play(&mut self) {
        // Assigned (not only set): a stale pending flag from a failed load
        // must not turn a later Play into a host.
        self.menu_server = true;
        self.host_pending = false;
        self.host_world = None;
        // The Host & Play row is not a pending join-page callback.
        self.pending_mp_join = false;
        self.enter_front(FrontScreen::CharSelect);
    }

    /// menuMode 0's tree (`Main.cs:50242-50254`): the title screen clears
    /// `menuMultiplayer`/`menuServer` before the Single Player row opens the
    /// character select (`:50260-50266`). The port's `menu_server` is the
    /// only live read of that pair, so it must not leak into this Play.
    pub(crate) fn begin_singleplayer(&mut self) {
        self.menu_server = false;
        self.host_pending = false;
        self.host_world = None;
        // `ClearPendingPlayerSelectCallbacks()` (`Main.cs:50264`).
        self.pending_mp_join = false;
        self.enter_front(FrontScreen::CharSelect);
    }

    /// The front-end `menuMode 111` rows read the same
    /// `ui::ingame_options::DisplayState` as the in-game Video page
    /// (`Main.PendingResolutionWidth/Height`, `PendingBorderlessState`,
    /// `graphics.IsFullScreen`, `Main.cs:2009-2013`, `:4552`, `:51603-51605`).
    /// Seed the menu's snapshot
    /// from the live window on entering `Page::Resolution`
    /// (`sync_display`) and leave it alone between the rows, so a pending
    /// edit survives until Apply; leaving the page (Back, `:51598-51608`)
    /// discards the pending edit back to the live window.
    fn sync_menu_display(&mut self) {
        let Some((page, synced)) = self.menu.as_ref().map(|m| (m.page, m.display_synced)) else {
            return;
        };
        if page == menu::Page::Resolution {
            if !synced {
                crate::ui::ingame_options::sync_display(self);
                self.copy_display_to_menu();
                if let Some(m) = self.menu.as_mut() {
                    m.display_synced = true;
                }
            }
        } else if synced {
            crate::ui::ingame_options::sync_display(self);
            self.copy_display_to_menu();
            if let Some(m) = self.menu.as_mut() {
                m.display_synced = false;
            }
        }
    }

    /// Mirrors `app.ingame_options.display` into the live legacy menu (the
    /// menuMode 111 labels' snapshot).
    fn copy_display_to_menu(&mut self) {
        let display = self.ingame_options.display;
        if let Some(m) = self.menu.as_mut() {
            m.display = display;
        }
    }

    /// `menuMode 111`'s resolution row (`Main.cs:51546-51563`): advance ONLY
    /// the pending pair (`Main.PendingResolutionWidth/Height`, the menu's
    /// `DisplayState` snapshot). Vanilla's row writes the pending fields and
    /// leaves `SetResolution` to the separate Apply row — the immediate apply
    /// belongs to the in-game `IngameOptions` page (`IngameOptions.cs:911-933`),
    /// not this front-end row.
    ///
    /// The C# scans `Main.displayWidth/displayHeight[0..numDisplayModes]` —
    /// `CacheSupportedDisplaySizes`' `CollectDisplayResolutionsFromAdapter`
    /// (`Main.cs:10961-11011`): every adapter's supported modes (the primary
    /// monitor first, then the rest), each monitor's modes ascending,
    /// deduplicated by resolution, inside `minScreenW/H..maxScreenW/H`, with
    /// the `800x600` floor when none survive. The shared
    /// `ui::ingame_options::display_modes`/`max_screen_size` helpers own that
    /// walk and the profile-based ceiling (`Main.cs:11117-11121`), so the
    /// front-end row and the in-game page list the same modes. Without a
    /// window (headless) the static header set stands.
    fn cycle_pending_resolution(&mut self) {
        let modes: Vec<(u32, u32)> = match self.window.as_ref() {
            Some(window) => {
                let max_screen =
                    crate::ui::ingame_options::max_screen_size(self, window);
                crate::ui::ingame_options::display_modes(window, max_screen)
            }
            None => vec![(1280, 720), (1600, 900), (1920, 1080), (2560, 1440)],
        };
        if let Some(m) = self.menu.as_mut() {
            let idx = modes
                .iter()
                .position(|&(w, h)| w == m.display.width && h == m.display.height)
                .unwrap_or(0);
            let next = modes[(idx + 1) % modes.len()];
            m.display.width = next.0;
            m.display.height = next.1;
        }
    }

    /// The `menuMode 111` Apply row's C# guard (`Main.cs:51585-51592`):
    /// `if (graphics.IsFullScreen || PendingBorderlessState != screenBorderless
    /// || PendingResolutionWidth != screenWidth || PendingResolutionHeight !=
    /// screenHeight) { screenBorderless = PendingBorderlessState;
    /// screenBorderlessPendingResizes = (screenBorderless ? 6 : 0);
    /// SetResolution(PendingResolutionWidth, PendingResolutionHeight); }`.
    /// The pending snapshot is the menu's `DisplayState`; the live
    /// `screenWidth/Height` is the App's synced `DisplayState` (refreshed from
    /// the live window on page entry and by each applied `SetDisplayMode`) and
    /// the live `screenBorderless` is the windowed form style
    /// (`FormBorderStyle.None`, `Main.cs:68130`) while a window exists. The
    /// shared `apply_display` persists + applies the pair through
    /// `SetDisplayMode`'s clamps (`Main.cs:68160-68222`).
    fn apply_pending_display(&mut self) {
        let Some(pending) = self.menu.as_ref().map(|m| m.display) else {
            return;
        };
        let live = self.ingame_options.display;
        let screen_borderless = self
            .window
            .as_ref()
            .map_or(live.borderless, |w| !w.is_decorated());
        if live.fullscreen
            || pending.borderless != screen_borderless
            || pending.width != live.width
            || pending.height != live.height
        {
            self.ingame_options.display = pending;
            crate::ui::ingame_options::apply_display(self);
        }
    }

    /// Applies a menu action (start singleplayer, host on a port, join a server).
    pub(crate) fn apply_menu_action(&mut self, action: menu::Action, event_loop: &ActiveEventLoop) {
        use menu::Action;
        // The display rows' pending snapshot is refreshed on page entry (the
        // `Action::None` of the nav click carries no page change of its own).
        self.sync_menu_display();
        match action {
            Action::None => {}
            Action::Quit => {
                // `Main.QuitGame` (`Main.cs:49184-49193`): `SaveSettings()`
                // then the exit — NO world save (vanilla's QuitGame never
                // touches the world; the port's `world_path` may still be set
                // after a Quit-To-Menu, but that is not a save trigger).
                // The open menu owns the live Settings clone (the language pick,
                // volumes, binds), so fold it back before the save or the file
                // gets the stale boot copy and the chosen language reverts (B11).
                self.fold_menu_settings();
                crate::ui::ingame_options::sync_display(self);
                let _ = self.settings.save();
                event_loop.exit();
            }
            // The in-world keybinds screen's Back/Escape
            // (`IngameFancyUI.Close`, `IngameFancyUI.cs:162-188`): the menu
            // closes with the settings sync (`close_menu`) and gameplay
            // resumes — `Main.inFancyUI = false`, no front-end page opens.
            // The close reopens the inventory for every state but the emotes
            // wheel (`:176-184`'s `flag` → `Main.playerInventory = true`).
            Action::ReturnToWorld => {
                self.close_menu();
                self.inventory_open = true;
            }
            // W4-g22 DOC-SWEEP — the connecting overlay's Cancel
            // (`Main.cs:49948-49985`, cancel at `:49961-49980`): the 11
            // (`:49967`) already rode the cue queue; the state change is
            // `cancel_connect`.
            Action::CancelConnect => self.cancel_connect(),
            // W4-g22 DOC-SWEEP — menuMode 200's Load Backup
            // (`Main.cs:50172-50198`): the `.bak` probe decides the cue —
            // restore + 10 + `WorldGen.playWorld` (`:50184-50190`) or
            // 11 + menuMode 0 (`:50194-50196`).
            Action::LoadBackup => self.load_backup(),
            // W4-g22 DOC-SWEEP — 200's Cancel / 201's Back
            // (`Main.cs:50199-50205`, `:50218-50224`): the 11 already rode
            // the cue queue; menuMode 0 / netMode 0.
            Action::CancelLoadFailed => {
                if let Some(m) = self.menu.as_mut() {
                    m.page = menu::Page::Main;
                    m.selected = 0;
                    m.load_failed_path = None;
                }
            }
            // `Main.cs:50242-50266` (menuMode 0): the title screen clears the
            // multiplayer flags (`:50244-50254`), then Single Player opens the
            // character select (`:50260-50266`, `menuMode = 1`).
            Action::Singleplayer => self.begin_singleplayer(),
            // menuMode 0 row 1 (`Main.cs:50268-50273`) → menuMode 12
            // (`:52047-52054`): set menuMultiplayer and park the pending
            // `OpenMPLobbyUI_SetJoinPage` callback, then open the character
            // select. The lobby Back (`UIMultiplayerLobby.cs:1543-1551`) runs
            // the same transition.
            Action::Multiplayer => self.begin_multiplayer(),
            // `menuMode 12` (`Main.cs:52047-52054`): set `menuServer` and
            // open the character select for the Host & Play chain.
            Action::HostAndPlay => self.begin_host_and_play(),
            // menuMode 111 (`Main.cs:51538-51596`): the front-end Resolution
            // rows edit ONLY the menu's pending `DisplayState` snapshot
            // (`PendingResolutionWidth/Height`, `PendingBorderlessState`,
            // `graphics.IsFullScreen`); the Apply row commits it
            // (`:51585-51592`), and Back discards it.
            Action::CycleResolution => {
                self.cycle_pending_resolution();
            }
            Action::ToggleBorderless => {
                // `:51565-51572`: `PendingBorderlessState = !PendingBorderlessState`
                // — the pending flag only; no live window change and no
                // settings write until Apply.
                if let Some(m) = self.menu.as_mut() {
                    m.display.borderless = !m.display.borderless;
                }
            }
            Action::ToggleFullscreen => {
                // `:51575-51579` -> `Main.ToggleFullScreen` (`:68102-68105`) ->
                // `SetFullScreen(!graphics.IsFullScreen)` -> `SetDisplayMode(
                // PendingResolutionWidth, PendingResolutionHeight, fullscreen)`:
                // the pending pair is applied and the clamped result written
                // back (`:68248-68249`); the pending borderless flag and the
                // rest of the snapshot stay for Apply.
                if let Some((w, h)) = self
                    .menu
                    .as_ref()
                    .map(|m| (m.display.width, m.display.height))
                {
                    crate::ui::ingame_options::toggle_fullscreen_pending(self, w, h);
                    let live = self.ingame_options.display;
                    if let Some(m) = self.menu.as_mut() {
                        m.display.width = live.width;
                        m.display.height = live.height;
                        m.display.fullscreen = live.fullscreen;
                    }
                }
            }
            Action::ApplyDisplay => {
                // `Main.cs:51585-51592` (menuMode 111 Apply row): the pending
                // snapshot is committed and `SetResolution` called ONLY when
                // `graphics.IsFullScreen || PendingBorderlessState !=
                // screenBorderless || PendingResolutionWidth != screenWidth ||
                // PendingResolutionHeight != screenHeight`; the click then
                // opens 1111 (the Video page) either way.
                self.apply_pending_display();
                self.copy_display_to_menu();
                if let Some(m) = self.menu.as_mut() {
                    m.page = menu::Page::Video;
                    m.selected = 0;
                    m.display_synced = false;
                    m.hint = None;
                }
            }
            // The confirm pages (`Main.cs:50766-50785` mode 5,
            // `:51039-51057` mode 9, `:50806-50833` mode 40): the resolution
            // runs the erase on Yes, then reopens the screen the confirm came
            // from.
            Action::ConfirmYes | Action::ConfirmNo => {
                let yes = matches!(action, menu::Action::ConfirmYes);
                let (page, index) = self
                    .menu
                    .as_ref()
                    .map_or((None, 0usize), |m| (Some(m.page), m.confirm_index));
                let click = if yes {
                    FlowClick::ConfirmYes
                } else {
                    FlowClick::ConfirmNo
                };
                // Clones: `FrontScreen` is no longer `Copy`, and the erase
                // calls below need `self` whole.
                let (front, backup, _) =
                    next_flow_state(self.front.clone(), self.front_backup.clone(), page, click);
                // Mode 40's Yes drops the parked state (`Main.cs:50822`:
                // `BackupConfirmationState = null`); the flow function returns
                // `None` for it, and No's restore value for the reopen.
                self.front_backup = backup;
                if yes && page == Some(menu::Page::ConfirmDeletePlayer) {
                    // `Main.ErasePlayer` (`Main.cs:5032-5054`; mode-5 Yes `:50775`).
                    self.erase_player_entry(index);
                }
                if yes && page == Some(menu::Page::ConfirmDeleteWorld) {
                    // `Main.EraseWorld` (`Main.cs:5056-5075`; mode-9 Yes `:51048`).
                    self.erase_world_entry(index);
                }
                match (page, front) {
                    // Mode 40's No restores the exact parked screen without
                    // the `OnActivate` re-list (`menuMode = 888` +
                    // `SetState(BackupConfirmationState)`, `:50826-50832`).
                    (Some(menu::Page::ConfirmDiscard), Some(f)) if !yes => {
                        self.menu = None;
                        self.front = Some(f);
                    }
                    // Modes 5/9 (both rows) and 40's Yes re-enter through the
                    // openers, which run the `OnActivate` re-list
                    // (`menuMode = 1/6` -> `OpenCharacterSelectUI` /
                    // `OpenWorldSelectUI`).
                    (_, Some(f)) => self.enter_front(f),
                    // Unreachable from the confirm pages (every branch
                    // navigates); keep the invariant by closing both sides.
                    (_, None) => {
                        self.front = None;
                        self.park_menu();
                    }
                }
            }
            Action::Host { port, password } => self.start_hosting(port, password),
            // `Lang.menu[131]`'s row (`Main.cs:50275-50281`): `menuMode = 888`
            // + `Main.MenuUI.SetState(Main.AchievementsMenu)`. The port keeps
            // the legacy menu live behind the overlay (the vanilla state
            // draws over the menu's world backdrop) and opens
            // `UIAchievementsMenu`'s `OnActivate` state: every category
            // toggle on, the scroll at the top.
            Action::Achievements => {
                self.achievements_open = true;
                // `OnActivate` -> `InitializePage` + `UpdateOrder`
                // (`UIAchievementsMenu.cs:179,190`): snapshot the
                // completed-first/id row order once at the open.
                self.achievements_order =
                    ui::achievements::sorted_row_snapshot(&self.achievements);
                self.achievements_scroll = 0.0;
                self.achievements_categories = [true; 4];
                self.achievements_scroll_drag = None;
                self.achievements_back_sounded = false;
                self.achievements_back_faded = false;
                self.achievements_handle_hover = false;
                // The menu row's `SoundEngine.PlaySound(10)` already fired in
                // `Menu::click`.
            }
            // menuMode 1127 row 2 (`Main.cs:52031-52037`, AUDIT 4 c6732):
            // `Lang.menu[222]` plays 10 (`:52034`, already fired in
            // `Menu::click`) then `menuMode = 888;
            // MenuUI.SetState(ManageControlsMenu)`. The port hosts the ported
            // `UIManageControls` panel in the `ingame_options` window over the
            // Controls page (as the in-game Keybinds row does); the main menu
            // is the `Main.gameMenu` container (`UIManageControls.cs:707-711`),
            // so `on_activate(true)`. Back (`GoBackClick`, `:949-953`) closes
            // the panel and returns to the still-open Controls page (1127).
            Action::ManageControls => {
                self.ingame_options.controls.on_activate(true);
                self.ingame_options.controls.scroll = 0.0;
                self.ingame_options.controls.dash_control =
                    if self.settings.dash_control == 0 {
                        crate::input_profiles::DashPreference::AllowDoubleTap
                    } else {
                        crate::input_profiles::DashPreference::OnlyThroughHotkeys
                    };
                self.ingame_options.controls.glyph_style = self.settings.glyph_style;
                self.ingame_options.controls_open = true;
                self.ingame_options.open = true;
            }
            // menuMode 0 row 3 (`Main.cs:50297-50302`): `OpenResourcePacksMenu(null)`
            // — the pack-selection screen with
            // a null back target (Back returns to menuMode 0). The menu
            // row's `SoundEngine.PlaySound(10)` already fired in `Menu::click`.
            Action::ResourcePacks => {
                self.enter_front(FrontScreen::ResourcePackSelection(Box::new(
                    ui::resource_packs::PackSelectionState::new(),
                )));
            }
            Action::Join { addr, password } => {
                // A live client answers the server's 37 PasswordRequest from
                // menuMode 31 (`OnSubmitServerPasswordFromRequest`,
                // `Main.cs:53331-53335`: `NetMessage.SendData(38); menuMode = 14`):
                // send `38 Password` on the open socket instead of reconnecting.
                if let NetRole::Client(client) = &self.net {
                    client.send(&net::C2s::Password(password));
                    if let Some(m) = self.menu.as_mut() {
                        m.connecting = true;
                        m.error = None;
                    }
                } else {
                    match net::Client::connect(&addr) {
                        Ok(client) => {
                            self.net = NetRole::Client(client);
                            self.join_target = Some((addr, password));
                            self.net_state = net::client_state::NOT_CONNECTED;
                            self.net_last_recv = std::time::Instant::now();
                            self.net_dropped = false;
                            // `OnSubmitServerPort` (`Main.cs:53446-53455`):
                            // `menuMode = 14` — the connecting overlay (status +
                            // Cancel only) is live immediately, before the first
                            // `9 Status` (which also sets it in netglue.rs).
                            if let Some(m) = self.menu.as_mut() {
                                m.connecting = true;
                                m.error = None;
                            }
                        }
                        Err(e) => {
                            if let Some(m) = self.menu.as_mut() {
                                m.connecting = false;
                                m.error = Some(format!("connect failed: {e}"));
                            }
                        }
                    }
                }
            }
            // menuMode 131 Back (`Main.cs:52333-52338`): 11 + `menuMode = 1`
            // (OpenCharacterSelectUI — the character select, not the lobby).
            Action::CharSelect => self.begin_singleplayer(),
            // menuMode 30 Back (`Main.cs:50061-50065` -> `ExitServerPasswordMenu`
            // `Main.cs:53419-53430`): silent; `Netplay.ServerPassword = ""`;
            // menuMode 889 when `SocialAPI.Network != null`, else menuMode 6
            // (GoToWorldSelect). The port has no Steam network -> world select.
            Action::ExitServerPassword => {
                if let Some(m) = self.menu.as_mut() {
                    m.server_password.clear();
                }
                // `ExitServerPasswordMenu` has no hidden pending host flag:
                // drop the Host-&-Play park so the password screen cannot
                // reopen over a later front screen.
                self.host_pending = false;
                self.host_world = None;
                self.enter_front(FrontScreen::WorldSelect);
            }
            // menuMode 889 Back (`Main.cs:50149-50152`): 11 (already queued) +
            // `menuMode = 6` (GoToWorldSelect).
            Action::OpenWorldSelect => self.enter_front(FrontScreen::WorldSelect),
            // `CanceledGivingServerPassword` (`Main.cs:53337-53343`): 11 (cue)
            // + `menuMode = 0` + `Netplay.Disconnect = true` + clear password.
            Action::CancelGivingPassword => {
                self.net = NetRole::Off;
                self.join_target = None;
                self.net_state = net::client_state::NOT_CONNECTED;
                self.net_dropped = false;
                if let Some(m) = self.menu.as_mut() {
                    m.connecting = false;
                    m.join_password.clear();
                    m.page = menu::Page::Main;
                    m.selected = 0;
                    m.hint = None;
                    m.bar_grab = None;
                }
            }
        }
    }

    /// W4-g22 DOC-SWEEP — the connecting overlay's Cancel state change
    /// (`Main.cs:49948-49985`, cancel at `:49961-49980`):
    /// `Netplay.InvalidateAllOngoingIPSetAttempts` + `Disconnect = true` + the
    /// socket close, `PlaySound(11)` (`:49967`), then `OpenMPLobbyUI()`
    /// (`:49968` -> `menuMode = 888` + `_multiplayerLobby`, `:53761-53765`)
    /// and `tServer.Kill()`. The port drops the net role (the socket close and
    /// any in-process host server), clears the join target and returns the
    /// menu to the multiplayer lobby stand-in (`Page::Multiplayer`). The 11
    /// rides the menu's cue queue, not this fn.
    pub(crate) fn cancel_connect(&mut self) {
        self.net = NetRole::Off;
        self.join_target = None;
        self.net_state = net::client_state::NOT_CONNECTED;
        self.net_dropped = false;
        if let Some(m) = self.menu.as_mut() {
            m.connecting = false;
            m.page = menu::Page::Multiplayer;
            m.selected = 0;
            m.hint = None;
            m.bar_grab = None;
        }
    }

    /// W4-g22 DOC-SWEEP — menuMode 200's Load Backup row
    /// (`Main.cs:50172-50198`): when the `.bak` exists, move the corrupt
    /// `.wld` to `.bad` and the `.bak` onto the world path, play 10 and
    /// re-enter the load (`WorldGen.playWorld()` + `menuMode = 10` —
    /// the port parks `play_world` for the frame-boundary swap); without
    /// a backup, play 11 and return to menuMode 0. The probe re-runs here
    /// exactly as the C# re-reads `FileUtilities.Exists` (`:50184`).
    pub(crate) fn load_backup(&mut self) {
        let Some(path) = self.menu.as_ref().and_then(|m| m.load_failed_path.clone()) else {
            return;
        };
        let mut bak = path.as_os_str().to_os_string();
        bak.push(".bak");
        let bak = std::path::PathBuf::from(bak);
        if bak.exists() {
            let mut bad = path.as_os_str().to_os_string();
            bad.push(".bad");
            // `FileUtilities.Move` (`:50186-50187`): the corrupt file
            // parks as `.bad`, the backup takes its place. A failed move
            // keeps the page live (the C# would throw; the port logs).
            match std::fs::rename(&path, std::path::PathBuf::from(&bad))
                .and_then(|()| std::fs::rename(&bak, &path))
            {
                Ok(()) => {
                    self.audio.play_menu("Menu_Open"); // `:50188`
                    // `WorldGen.playWorld()` + `menuMode = 10`
                    // (`:50189-50190`): the load re-runs at the frame
                    // boundary; both front-end sides close.
                    self.play_world = Some(path);
                    self.front = None;
                    self.park_menu();
                }
                Err(e) => log::warn!("backup restore failed: {e}"),
            }
        } else {
            self.audio.play_menu("Menu_Close"); // `:50194`
            if let Some(m) = self.menu.as_mut() {
                m.page = menu::Page::Main; // `:50195-50196`
                m.selected = 0;
                m.load_failed_path = None;
            }
        }
    }

    /// Leaves the menu and applies the settings it edited (`Main.SaveSettings`).
    /// The Host action's body (`Main.cs:50066-50069` -> `Main.HostAndPlay`
    /// `Main.cs:53359-53417`): in 1.4.6.2 the host row spawns
    /// `TerrariaServer.exe` and joins 127.0.0.1:7777 as a TCP client; the
    /// port's in-process `Netplay.StartServer` equivalent starts the server on
    /// the LIVE world and closes the menu. W4-g24 —
    /// `serverLoadWorldCallBack`'s tail (`WorldGen.cs:6867`):
    /// `SoundEngine.PlaySound(10)` after the world load succeeds. The port
    /// hosts on the live world (no load ladder — the retry/backup arms
    /// `:6876-6920` are the load-failure UI, out of scope), so the successful
    /// Host start is the seam. Case 10 draws NOTHING
    /// (`LegacySoundPlayer.cs:750-758`); the failure arm keeps the menu with
    /// its error and plays nothing.
    pub(crate) fn start_hosting(&mut self, port: u16, password: String) {
        // `Main.HostAndPlay` (`Main.cs:53359-53417`): the selected world is
        // loaded HERE, after the password submit — `UIWorldListItem.PlayGame`
        // only opened `menuMode = 30` (`UIWorldListItem.cs:368-375`). Vanilla
        // runs `WorldGen.serverLoadWorld` then joins its external server; the
        // port's synchronous swap stands in for the load ladder, so the
        // server starts on the live world.
        // AUDIT-4 c0876/c0877: bind the server BEFORE the world swap so a bind
        // failure (`Error.ServerStartFailed`, `Main.cs:49981-49984`) keeps the
        // live HostPassword menu, the park and the current world. The old order
        // swapped first; `swap_world` rebuilds the App and `enter_loaded_world`
        // closes the menu, so the `Err` arm's `self.menu` was `None` and the
        // player silently landed in the world single-player.
        let host_path = if self.host_pending {
            self.host_world.clone()
        } else {
            // A stale park from a password Back must not leak into a direct
            // host of the live/boot world.
            self.host_world = None;
            None
        };
        let server = match start_host(port, password) {
            Ok(server) => server,
            Err(e) => {
                log::warn!("host failed: {e}");
                if let Some(m) = self.menu.as_mut() {
                    m.connecting = false;
                    m.error = Some(format!("host failed: {e}"));
                }
                return;
            }
        };
        if self.host_pending {
            if let Some(path) = host_path {
                // The swap must not re-open the password page; the submit is
                // consuming the park (the fresh `App::new` defaults both).
                self.host_pending = false;
                if let Err(e) = self.swap_world(&path) {
                    log::warn!("host world load failed: {e:#}");
                    // Keep the park so a retry loads the same world, and drop
                    // the bound server so its port is released.
                    self.host_pending = true;
                    server.stop();
                    drop(server);
                    if let Some(m) = self.menu.as_mut() {
                        m.connecting = false;
                        m.error = Some(format!("world load failed: {e:#}"));
                    }
                    return;
                }
            } else {
                // The park half is missing (no path) — consume the flag so a
                // later host cannot see a stale password intent.
                self.host_pending = false;
            }
        }
        log::info!("hosting on {}", server.addr());
        self.net = NetRole::Host(server);
        self.audio.play_menu("Menu_Open"); // `WorldGen.cs:6867`
        self.close_menu();
    }

    /// Folds the open menu's live Settings clone back into `App.settings`
    /// without closing it — the quit path's save must write the picked
    /// language/volumes/binds the menu holds, not the stale boot copy (B11).
    pub(crate) fn fold_menu_settings(&mut self) {
        if let Some(m) = self.menu.as_ref() {
            let mut settings = m.settings.clone();
            // The settings screen's bind edits (`Main.cs:4602`'s `KeyStatus`
            // re-seed): the menu owns the rebind UI, `Settings` owns the table.
            settings.keybinds = m.keybinds.clone();
            settings.map_binds = m.map_binds.clone();
            self.settings = settings;
        }
    }

    pub(crate) fn close_menu(&mut self) {
        if let Some(m) = self.menu.take() {
            let mut settings = m.settings;
            // The settings screen's bind edits (`Main.cs:4602`'s `KeyStatus`
            // re-seed): the menu owns the rebind UI, `Settings` owns the table.
            settings.keybinds = m.keybinds;
            settings.map_binds = m.map_binds;
            self.settings = settings;
        }
        self.apply_settings();
    }

    /// Takes the legacy menu into the App without the launch semantics — the
    /// settings sync of [`App::close_menu`] for every hop where a front screen
    /// takes over or the world launches.
    pub(crate) fn park_menu(&mut self) {
        if let Some(m) = self.menu.take() {
            self.settings = m.settings;
            self.settings.keybinds = m.keybinds;
            self.settings.map_binds = m.map_binds;
        }
        self.apply_settings();
    }
}

/// AUDIT-4 c0896 — test-only fault injection for [`App::start_hosting`]'s
/// `Err` arm: the error branch must not depend on the OS refusing a second
/// bind on a live port. Never compiled outside `cfg(test)`.
#[cfg(test)]
std::thread_local! {
    static HOST_START_ERROR: std::cell::RefCell<Option<&'static str>> =
        const { std::cell::RefCell::new(None) };
}

/// AUDIT-4 c0896 — make the next [`App::start_hosting`] call fail with `msg`.
#[cfg(test)]
fn fail_next_host_start(msg: &'static str) {
    HOST_START_ERROR.with(|e| *e.borrow_mut() = Some(msg));
}

/// [`net::Server::start`], with the `cfg(test)` injected failure seam.
fn start_host(port: u16, password: String) -> std::io::Result<net::Server> {
    #[cfg(test)]
    if let Some(msg) = HOST_START_ERROR.with(|e| e.borrow_mut().take()) {
        return Err(std::io::Error::new(std::io::ErrorKind::AddrInUse, msg));
    }
    net::Server::start(port, password)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_wheel_click_spawns_the_drawn_cells_emote() {
        // The break: `card_at` read a different lattice than the draw, so a
        // click on the drawn cell spawned its neighbour's emote. W4-g54: both
        // sides read the grouped `EmotesGroupListItem` lattice — General's
        // cell (row 1, col 3) is roster index 17 = id 91 (`GetEmotesGeneral`,
        // `UIEmotesMenu.cs:108-116`).
        let mut app = inv_app();
        app.inventory_open = false;
        app.emotes.open();
        let screen = Vec2::new(1280.0, 720.0);
        let panel = ui::emotes::panel_rect(screen, true);
        let list = ui::emotes::list_rect(&panel, true);
        let gr = ui::emotes::group_rect(&list, &app.emotes.groups, 0, 0.0);
        let br = ui::emotes::button_rect(&gr, 17);
        let mouse = Vec2::new(br[0] + br[2] * 0.5, br[1] + br[3] * 0.5);
        assert_eq!(
            ui::emotes::card_at(screen, mouse, &app.emotes.groups, 0.0),
            Some(91)
        );
        app.mouse_pos = mouse;
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert_eq!(app.emotes.bubbles.len(), 1, "the pick spawned a bubble");
        assert_eq!(app.emotes.bubbles[0].emote, 91, "the drawn cell's id");
        assert_eq!(app.emotes.bubbles[0].life_time, 360, "the vanilla lifetime");
        assert!(app.emotes.bubbles[0].anchored_to_player);
        // `EmoteButton.LeftClick` closes the wheel (`IngameFancyUI.Close`);
        // the emotes arm keeps the inventory closed (`:176-184`).
        assert!(!app.emotes.menu_open);
        assert!(!app.inventory_open);
        assert!(!app.ui_left_press, "the press was consumed");
    }

    /// c0055 — `EmoteBubble.MakeLocalPlayerEmote`'s netMode 0 arm
    /// (`EmoteBubble.cs:227-231`) runs
    /// `CheckForNPCsToReactToEmoteBubble(emoteId, Main.LocalPlayer)` after
    /// `NewBubble`: a nearby town NPC enters the emote state (`ai[0] = 19`,
    /// `ai[1] = 220`, `ai[2] = whoAmI`, facing the player, `netUpdate`).
    #[test]
    fn a_local_emote_triggers_nearby_town_npc_reaction() {
        let mut app = inv_app();
        app.inventory_open = false;
        app.player.as_mut().unwrap().stealth = 1.0;
        let (px, py) = {
            let p = app.player.as_ref().unwrap();
            (p.x, p.y)
        };
        let mut guide = crate::npc::Npc::new(
            crate::npc::NpcKind::Guide,
            px + 20.0,
            py,
            -1,
            0.0,
        );
        guide.hp = guide.max_hp;
        guide.ai = [0.0; 4];
        app.npcs.push(guide);
        app.emotes.open();
        let screen = Vec2::new(1280.0, 720.0);
        let panel = ui::emotes::panel_rect(screen, true);
        let list = ui::emotes::list_rect(&panel, true);
        let gr = ui::emotes::group_rect(&list, &app.emotes.groups, 0, 0.0);
        let br = ui::emotes::button_rect(&gr, 17);
        app.mouse_pos = Vec2::new(br[0] + br[2] * 0.5, br[1] + br[3] * 0.5);
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert_eq!(app.emotes.bubbles.len(), 1, "the local bubble spawned");
        let npc = &app.npcs[0];
        assert_eq!(npc.ai[0], 19.0, "ai[0] = 19");
        assert_eq!(npc.ai[1], 220.0, "ai[1] = 220");
        assert_eq!(npc.ai[2], app.local_id as f32, "ai[2] = whoAmI");
        assert_eq!(npc.facing, -1, "npc.x > player.x -> direction -1");
        assert!(npc.net_update, "the reaction marks netUpdate");
    }

    #[test]
    fn a_dead_players_pick_spawns_nothing() {
        // `MakeLocalPlayerEmote`'s gate (`EmoteBubble.cs:225`):
        // `Main.netMode == 2 || !Main.LocalPlayer.dead`.
        let mut app = inv_app();
        app.inventory_open = false;
        app.player.as_mut().unwrap().dead = true;
        app.emotes.open();
        let screen = Vec2::new(1280.0, 720.0);
        let panel = ui::emotes::panel_rect(screen, true);
        let list = ui::emotes::list_rect(&panel, true);
        let gr = ui::emotes::group_rect(&list, &app.emotes.groups, 0, 0.0);
        let br = ui::emotes::button_rect(&gr, 0);
        app.mouse_pos = Vec2::new(br[0] + br[2] * 0.5, br[1] + br[3] * 0.5);
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert!(app.emotes.bubbles.is_empty(), "the dead gate silences it");
        assert!(!app.emotes.menu_open, "the wheel still closes");
    }

    #[test]
    fn the_wheel_back_is_its_own_box_not_the_bestiarys() {
        // The click side kept BUG-18's mis-box: it hit-tested the
        // bestiary's Back (`UIBestiaryTest.cs:371`, Top -25 on the 900-wide
        // 180-top container) instead of the wheel's own (`UIEmotesMenu.cs:83`,
        // Top -45 on the 590-wide 120-top container). At 1280x720 the wheel
        // Back spans y 625..675, the bestiary's 605..655 — the 655..675 band
        // is wheel-only, and x < 495 inside the bestiary's box is not the
        // wheel's.
        let mut app = inv_app();
        app.inventory_open = false;
        app.emotes.open();
        app.mouse_pos = Vec2::new(640.0, 665.0);
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert!(!app.emotes.menu_open, "the wheel's own Back closes it");
        // And the bestiary-only strip does NOT close the wheel.
        app.emotes.open();
        app.mouse_pos = Vec2::new(450.0, 630.0);
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert!(app.emotes.menu_open, "the bestiary's box is not the wheel's");
        // c0618/c0619 — the open wheel is an `IngameFancyUI` state: its layer
        // stops the interface, so a press that misses every wheel element is
        // swallowed and never reaches the closed hotbar beneath it.
        assert!(!app.ui_left_press, "the open overlay swallows the press");
    }

    /// W4-g53 witness: the achievements scrollbar is a real `UIScrollbar`
    /// (`UIAchievementsMenu.cs:81-87`) — a press on the handle latches the
    /// grab offset (`UIScrollbar.cs:134-135`), the drag frame follows the
    /// pointer (`:109-112`), and a track press jumps without a latch
    /// (`:137-141`).
    #[test]
    fn g53_the_achievements_scrollbar_grabs_drags_and_jumps() {
        let mut app = inv_app();
        app.achievements_open = true;
        let (sw, sh) = app.screen_size();
        let panel = ui::achievements::panel_rect(Vec2::new(sw, sh), false);
        let bar = ui::achievements::scrollbar_rect(&panel);
        let list = ui::achievements::list_rect(&panel);
        let content = ui::achievements::list_content_height(137);
        let handle = ui::panel::scrollbar_handle_at(bar, list[3], content, 0.0);
        // The handle grab: offset 4 into the handle, no position change.
        app.mouse_pos = Vec2::new(handle[0] + 10.0, handle[1] + 4.0);
        app.ui_left_press = true;
        app.handle_achievements_clicks();
        assert_eq!(app.achievements_scroll_drag, Some(4.0));
        assert_eq!(app.achievements_scroll, 0.0);
        assert!(!app.ui_left_press, "the bar consumed the press");
        // The drag frame moves the view by the pointer's travel.
        app.mouse_pos.y += 120.0;
        app.achievements_scrollbar_drag();
        assert!(app.achievements_scroll > 0.0);
        // The track jump (`UIScrollbar.cs:138-142`): no latch, the handle
        // centres under the pointer — a deterministic value
        // `(mouseY - innerY - (handleH >> 1)) / innerH * maxView`, clamped.
        app.achievements_scroll_drag = None;
        app.achievements_scroll = 0.0;
        let max = ui::achievements::max_scroll(137, &list);
        let handle_h = ui::panel::scrollbar_handle_at(bar, list[3], content, 0.0)[3];
        app.mouse_pos = Vec2::new(bar[0] + 10.0, bar[1] + bar[3] - 8.0);
        app.ui_left_press = true;
        app.handle_achievements_clicks();
        assert_eq!(app.achievements_scroll_drag, None);
        let my = app.hud_pointer().y.trunc();
        let inner_y = bar[1] + 5.0;
        let inner_h = bar[3] - 10.0;
        let expect = ((my - inner_y - ((handle_h as i32) >> 1) as f32) / inner_h * content)
            .clamp(0.0, max);
        assert!(
            (app.achievements_scroll - expect).abs() < 0.01,
            "track jump got {} want {expect}",
            app.achievements_scroll
        );
        assert!(app.achievements_scroll <= max);
        // At max scroll the handle sits at the bottom, so a press at the top
        // of the track clamps the jump to 0.
        app.achievements_scroll = max;
        app.mouse_pos = Vec2::new(bar[0] + 10.0, bar[1] + 2.0);
        app.ui_left_press = true;
        app.handle_achievements_clicks();
        assert_eq!(app.achievements_scroll, 0.0, "the top clamp");
    }

    /// Final-confirm P1 witness: the achievements overlay draws on the
    /// logical `ui_screen` in world, so its clicks/scroll must read the same
    /// grid. At S>1 the logical handle grab lands and the physical point
    /// misses; the wheel over the logical list scrolls and the physical point
    /// is outside it.
    #[test]
    fn the_in_world_achievements_hit_tests_use_the_logical_grid() {
        let mut app = inv_app();
        app.achievements_open = true;
        app.settings.ui_scale = app.settings.ui_scale.max(1.5);
        let scale = app.hud_ui_scale();
        assert!(scale > 1.0);
        let (lw, lh) = app.hud_screen_size();
        let panel = ui::achievements::panel_rect(Vec2::new(lw, lh), false);
        let rows = ui::achievements::visible_rows(&app.achievements, &app.achievements_categories);
        let bar = ui::achievements::scrollbar_rect(&panel);
        let list = ui::achievements::list_rect(&panel);
        let content = ui::achievements::list_content_height(rows.len());
        let handle = ui::panel::scrollbar_handle_at(bar, list[3], content, 0.0);
        let logical = Vec2::new(handle[0] + 10.0, handle[1] + 4.0);
        assert!(
            ui::achievements::scrollbar_press(&panel, rows.len(), 0.0, logical).is_some(),
            "the logical handle grab lands"
        );
        assert!(
            ui::achievements::scrollbar_press(&panel, rows.len(), 0.0, logical * scale).is_none(),
            "the raw physical point misses the bar"
        );
        app.mouse_pos = logical * scale;
        let pointer = app.hud_pointer();
        // `PlayerInput.SetZoom_Scaled` (`PlayerInput.cs:2579-2584`) truncates
        // the reciprocal-scaled pointer to an `int` (`hud_scaled_pointer`),
        // so the physical point maps back to the logical grid within 1 px;
        // the drag offset is measured from the pointer the handler sees.
        let expected_offset = pointer.y - handle[1];
        assert!(
            (expected_offset - 4.0).abs() <= 1.0,
            "the logical handle grab maps back near the 4 px grab offset: {expected_offset}"
        );
        app.ui_left_press = true;
        app.handle_achievements_clicks();
        assert_eq!(app.achievements_scroll_drag, Some(expected_offset));
        assert!(!app.ui_left_press, "the logical bar consumed the press");
        // The wheel surface: list right edge at logical, outside physics.
        let list_point = Vec2::new(list[0] + list[2] - 5.0, list[1] + 40.0);
        assert!(ui::achievements::wheel_target(&panel, list_point));
        assert!(!ui::achievements::wheel_target(&panel, list_point * scale));
        app.mouse_pos = list_point * scale;
        app.achievements_scroll = 0.0;
        app.achievements_scroll_drag = None;
        app.scroll_achievements(-1); // one detent = 120 raw px
        assert_eq!(
            app.achievements_scroll, 120.0,
            "the logical wheel walks 120 px per detent (`UIList.cs:109-115`)"
        );
    }

    /// W4-g53 witness: `FilterList` (`UIAchievementsMenu.cs:163-175`) plays
    /// sound 12, flips the toggle and does NOT reset the scroll — the
    /// `Recalculate`/`SetView` clamp keeps the position inside the new
    /// range (`UIList.cs:104`, `UIScrollbar.cs:75`).
    #[test]
    fn g53_the_filter_toggle_sounds_and_clamps_the_scroll() {
        let mut app = inv_app();
        app.achievements_open = true;
        let (sw, sh) = app.screen_size();
        let panel = ui::achievements::panel_rect(Vec2::new(sw, sh), false);
        let list = ui::achievements::list_rect(&panel);
        // Park the view deep in the all-categories list (past the shorter
        // filtered list's range, inside the full one's).
        app.achievements_scroll = 14000.0;
        let cat = ui::achievements::category_rects(&panel)[0];
        app.mouse_pos = Vec2::new(cat[0] + 16.0, cat[1] + 16.0);
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_achievements_clicks();
        assert!(!app.achievements_categories[0], "the Slayer toggle flipped");
        assert_eq!(app.audio.played_count(), before + 1, "sound 12 (`:165`)");
        // 32 Slayer rows survive (31 registered + the torch row, whose
        // unset C# `_category` defaults to Slayer); the scroll clamps to
        // THEIR range instead of resetting to zero.
        let rows = ui::achievements::visible_rows(&app.achievements, &app.achievements_categories);
        let max = ui::achievements::max_scroll(rows.len(), &list);
        assert_eq!(app.achievements_scroll, max);
        assert!(max < 14000.0, "the shorter list shrank the range");
    }

    /// W4-g53 witness: the wheel is `UIList.ScrollWheel` — 120 raw px per
    /// detent (`UIList.cs:112`, `PlayerInput.cs:898-899`), only while the
    /// pointer rides the list or the bar (`UIInnerList.ContainsPoint`,
    /// `UIList.cs:16-19`).
    #[test]
    fn g53_the_wheel_walks_120_px_per_detent_on_the_list() {
        let mut app = inv_app();
        app.achievements_open = true;
        let (sw, sh) = app.screen_size();
        let panel = ui::achievements::panel_rect(Vec2::new(sw, sh), false);
        let list = ui::achievements::list_rect(&panel);
        app.mouse_pos = Vec2::new(list[0] + 100.0, list[1] + 100.0);
        app.scroll_achievements(-1); // one detent down
        assert_eq!(app.achievements_scroll, 120.0);
        app.scroll_achievements(1); // and back up
        assert_eq!(app.achievements_scroll, 0.0);
        // Off the list AND the bar: the wheel is not the list's.
        app.mouse_pos = Vec2::new(5.0, 5.0);
        app.scroll_achievements(-1);
        assert_eq!(app.achievements_scroll, 0.0);
    }

    /// W4-g53 witness: the Back panel's `FadedMouseOver` sound-12 edge
    /// (`UIAchievementsMenu.cs:150-155`) fires once per hover entry, the
    /// latch holds while hovered and re-arms on mouse-out.
    #[test]
    fn g53_the_back_hover_sounds_once_per_edge() {
        let mut app = inv_app();
        app.achievements_open = true;
        let (sw, sh) = app.screen_size();
        let panel = ui::achievements::panel_rect(Vec2::new(sw, sh), false);
        let back = ui::achievements::back_rect(&panel);
        app.mouse_pos = Vec2::new(back[0] + 10.0, back[1] + 10.0);
        let before = app.audio.played_count();
        app.achievements_hover_tick();
        assert_eq!(app.audio.played_count(), before + 1, "the entry edge");
        app.achievements_hover_tick();
        assert_eq!(app.audio.played_count(), before + 1, "the latch holds");
        // Mouse-out re-arms; re-entry sounds again.
        app.mouse_pos = Vec2::new(5.0, 5.0);
        app.achievements_hover_tick();
        app.mouse_pos = Vec2::new(back[0] + 10.0, back[1] + 10.0);
        app.achievements_hover_tick();
        assert_eq!(app.audio.played_count(), before + 2);
    }

    /// W4-g53 witness: the scrollbar handle's own hover edge
    /// (`UIScrollbar.DrawSelf`, `UIScrollbar.cs:113-120`) sounds 12 once on
    /// entry, latches while hovered, and re-arms on mouse-out — the latch
    /// also feeds the draw's `dragging || hovering` handle tint (`:122`).
    #[test]
    fn g53_the_handle_hover_sounds_once_and_latches() {
        let mut app = inv_app();
        app.achievements_open = true;
        let (sw, sh) = app.screen_size();
        let panel = ui::achievements::panel_rect(Vec2::new(sw, sh), false);
        let bar = ui::achievements::scrollbar_rect(&panel);
        let list = ui::achievements::list_rect(&panel);
        let content = ui::achievements::list_content_height(137);
        let handle = ui::panel::scrollbar_handle_at(bar, list[3], content, 0.0);
        // Off the handle: no hover.
        app.mouse_pos = Vec2::new(5.0, 5.0);
        app.achievements_hover_tick();
        assert!(!app.achievements_handle_hover);
        // Entry: sound 12 once, latch set.
        app.mouse_pos = Vec2::new(handle[0] + 10.0, handle[1] + 10.0);
        let before = app.audio.played_count();
        app.achievements_hover_tick();
        assert!(app.achievements_handle_hover);
        assert_eq!(app.audio.played_count(), before + 1);
        // Still hovering: the latch holds, no second sound.
        app.achievements_hover_tick();
        assert_eq!(app.audio.played_count(), before + 1);
        // Mouse-out re-arms; re-entry sounds again.
        app.mouse_pos = Vec2::new(5.0, 5.0);
        app.achievements_hover_tick();
        assert!(!app.achievements_handle_hover);
        app.mouse_pos = Vec2::new(handle[0] + 10.0, handle[1] + 10.0);
        app.achievements_hover_tick();
        assert_eq!(app.audio.played_count(), before + 2);
    }

    #[test]
    fn g54_the_emote_button_rebuilds_the_page_from_the_world_gates() {
        // `OnActivate` → `InitializePage` (`UIEmotesMenu.cs:30-44`/`:90-97`):
        // the page is rebuilt from the CURRENT downed flags on every open,
        // not the fresh-world page — a downed Eye of Cthulhu adds the Bosses
        // list (id 39, `GetEmotesBosses` `:181-184`) the next time the wheel
        // opens.
        let mut app = inv_app();
        app.world.downed_eoc = true;
        app.mouse_pos = Vec2::new(549.0, 293.0); // inside `EMOTE_BUTTON_RECT`
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert!(app.emotes.menu_open);
        assert!(!app.inventory_open);
        assert_eq!(app.emotes.groups.len(), 7, "the Bosses list joined");
        assert_eq!(app.emotes.groups[6].title_key, "UI.EmoteCategoryBosses");
        assert_eq!(app.emotes.groups[6].emotes, vec![39]);
        assert_eq!(app.emotes.scroll, 0.0, "the fresh scrollbar starts at 0");
        // Closing and reopening after a second kill rebuilds again.
        app.emotes.close();
        app.inventory_open = true;
        app.world.downed_slime_king = true;
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert_eq!(app.emotes.groups[6].emotes, vec![39, 51]);
    }

    #[test]
    fn g54_the_wheel_scrollbar_latches_drags_and_jumps() {
        // `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:126-143`): a press on
        // the handle latches `_dragYOffset = mouseY - handle.Y`; a press on
        // the track jumps the view to centre the handle under the pointer.
        // At 1280x720 the fresh page's bar is (903, 135, 20, 458), the inner
        // track y 140..588 (448 tall), view 428 of content 696 → the handle
        // at scroll 0 is (903, 137, 20, 282) (`GetHandleRectangle` `:93`:
        // trunc(448·428/696) + 7 = 282).
        let mut app = inv_app();
        app.inventory_open = false;
        app.emotes.open();
        let screen = Vec2::new(1280.0, 720.0);
        let panel = ui::emotes::panel_rect(screen, true);
        let sb = ui::emotes::scrollbar_rect(&panel);
        assert_eq!(sb, [903.0, 135.0, 20.0, 458.0]);
        let list = ui::emotes::list_rect(&panel, true);
        let content = ui::emotes::list_content_height(&app.emotes.groups);
        let handle = crate::ui::panel::scrollbar_handle_at(sb, list[3], content, 0.0);
        assert_eq!(handle, [903.0, 137.0, 20.0, 282.0]);
        // A press inside the handle latches the drag, spawns nothing.
        app.mouse_pos = Vec2::new(910.0, 200.0);
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert_eq!(app.emote_scroll_drag, Some(200.0 - 137.0));
        assert_eq!(app.emotes.scroll, 0.0, "the latch alone moves nothing");
        assert!(app.emotes.menu_open);
        assert!(app.emotes.bubbles.is_empty());
        assert!(!app.ui_left_press, "the press was consumed");
        // The drag frame (`DrawSelf` `:109-112`) through the production
        // handler: pointer y 400 with the latched offset 63 →
        // (400 − 140 − 63)/448 × 696 ≈ 306, clamped to 268; pointer
        // y 250 → (250 − 140 − 63)/448 × 696 ≈ 73.02 lands mid-range.
        app.mouse_pos = Vec2::new(910.0, 400.0);
        app.emote_scrollbar_drag();
        assert_eq!(app.emotes.scroll, 268.0, "clamped at maxView − view");
        app.mouse_pos = Vec2::new(910.0, 250.0);
        app.emote_scrollbar_drag();
        let expect = (250.0f32 - 140.0 - 63.0) / 448.0 * 696.0;
        assert!((app.emotes.scroll - expect).abs() < 0.01, "got {}", app.emotes.scroll);
        // The release clears the latch (`LeftMouseUp` `:145-149` — loop.rs).
        app.emote_scrollbar_release();
        assert_eq!(app.emote_scroll_drag, None, "the release drops the latch");
        // A track press off the handle jumps (`:137-141`): at scroll 268 the
        // handle spans y 309..591, so a press ABOVE it (y 160) jumps to
        // (160 − 140 − 141)/448 × 696 < 0 → clamped to 0.
        app.mouse_pos = Vec2::new(910.0, 160.0);
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert_eq!(app.emotes.scroll, 0.0);
        assert_eq!(app.emote_scroll_drag, None, "the track arm never latches");
        assert!(!app.ui_left_press);
        // Back at the top, a track press BELOW the handle (which spans
        // y 137..419 at scroll 0) lands mid-range: pointer y 430 →
        // (430 − 140 − 141)/448 × 696 ≈ 231.48.
        app.emotes.scroll_to(0.0, 268.0);
        app.mouse_pos = Vec2::new(910.0, 430.0);
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        let expect = (430.0f32 - 140.0 - 141.0) / 448.0 * 696.0;
        assert!((app.emotes.scroll - expect).abs() < 0.01, "got {}", app.emotes.scroll);
        assert_eq!(app.emote_scroll_drag, None);
    }

    #[test]
    fn s1_h_9_the_coin_cell_transfer_resets_the_display_rank() {
        // `ItemSlot.cs:1091`'s tail: after the coin row's transfer the
        // `CoinSlot.ForceSlotState(slot, context, inv[slot])` reset makes the
        // cell's display rank follow the moved coin — a gold into a copper
        // cell swaps (the case-0 ladder's `IsNotTheSameAs` arm) and the rank
        // re-derives to the gold; the row rides the vanilla indices
        // (`coin_slot_index` = `Player.inventory[50..53]`).
        let mut app = inv_app();
        app.equip.coins[0] = crate::item::ItemSlot {
            kind: 71,
            name: "Copper Coin",
            count: 99,
            prefix: 0,
        };
        app.mouse_item = crate::item::ItemSlot {
            kind: 73,
            name: "Gold Coin",
            count: 1,
            prefix: 0,
        };
        app.coin_ammo_click(1, 0, true);
        assert_eq!(
            app.equip.coins[0].kind, 73,
            "the case-0 swap moved the gold in"
        );
        assert_eq!(app.mouse_item.kind, 71, "the copper rides the cursor");
        assert_eq!(
            app.coin_slot
                .entry_rank(crate::inv::coin_slot_index(0) as i32, 1),
            (73, 1),
            "the display rank follows the moved coin"
        );
    }

    #[test]
    fn bug20_ctrl_click_moves_the_stack_to_the_trash() {
        // Bug 20: `GetAlternateClickAction`'s Control arm
        // (`ItemSlot.cs:608-615`) + `OverrideLeftClick`'s cursor-6 arm
        // (`:731-748`) — with the default options (`DisableLeftShiftTrashCan =
        // true`, `DisableQuickTrash = false`, `:28-30`) Ctrl-clicking an
        // inventory slot REPLACES the trash with the stack and leaves the slot
        // empty; the cues fire.
        let mut app = inv_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 3,
            name: "Stone Block",
            count: 7,
            prefix: 0,
        };
        app.equip.trash = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 2,
            prefix: 0,
        };
        app.mouse_pos = Vec2::new(20.0 + 28.0, 20.0 + 28.0);
        // Shift alone is the ordinary movement with the default options: the
        // `:659` `!flag` half keeps the Shift tail dead.
        app.keys.insert(KeyCode::ShiftLeft);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1, "Shift no longer lights the trash");
        app.keys.remove(&KeyCode::ShiftLeft);
        // Control lights it (the `:609-615` arm).
        app.keys.insert(KeyCode::ControlLeft);
        app.ui_left_press = true;
        assert!(!app.handle_chest_clicks(), "no chest surface takes it");
        // The click pass evaluates the cursor then runs the arms.
        app.evaluate_cursor_override();
        assert_eq!(app.cursor_override, CURSOR_TRASH, "the trash cursor lights");
        let before = app.audio.played_cues().len();
        let played_before = app.audio.played_count();
        app.handle_inventory_clicks();
        assert_eq!(app.equip.trash.kind, 3, "the trash takes the stack");
        assert_eq!(app.equip.trash.count, 7);
        assert_eq!(app.inventory[0].count, 0, "the slot is emptied");
        // `SoundID.TrashItem` is the case-42 trackable style played through
        // `play_use_sound` (it bumps `played_count` but not the cue journal),
        // then `PlaySound(7)` journals its Grab (`ItemSlot.cs:736`/`:738`).
        assert_eq!(
            app.audio.played_count(),
            played_before + 2,
            "`SoundID.TrashItem` then `PlaySound(7)` (`ItemSlot.cs:736`/`:738`)"
        );
        let cues = app.audio.played_cues();
        let fired: Vec<&str> = cues[before..].iter().map(String::as_str).collect();
        assert_eq!(
            fired,
            ["Grab"],
            "the case-7 Grab follows the unjournaled TrashItem style"
        );

        // With `DisableLeftShiftTrashCan` OFF and `DisableQuickTrash` OFF
        // (quick trash on — `settings.quick_trash` stores the C# *disable*
        // flag, `settings.rs:269-272`), Shift is the trash key again (`:659`'s
        // `!flag`) and Control is not (the `:609` `flag`).
        let mut app = inv_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 3,
            name: "Stone Block",
            count: 7,
            prefix: 0,
        };
        app.settings.disable_left_shift_trash = false;
        app.settings.quick_trash = false;
        app.mouse_pos = Vec2::new(20.0 + 28.0, 20.0 + 28.0);
        app.keys.insert(KeyCode::ShiftLeft);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_TRASH, "the option restores Shift");
        app.keys.remove(&KeyCode::ShiftLeft);
        app.keys.insert(KeyCode::ControlLeft);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1, "no Ctrl trash with the option off");
    }

    /// clicks_1096 — `GetAlternateClickAction`'s Unequip arm
    /// (`ItemSlot.cs:672-687`) + `OverrideLeftClick`'s cursor-7 arm
    /// (`:749-771`): Shift+hover over a worn armour cell lights cursor 7 and
    /// the click quick-transfers the piece into the backpack with sound 12.
    #[test]
    fn shift_click_unequips_into_the_backpack() {
        let mut app = inv_app();
        app.equip_page = 0;
        app.equip.armor[0] = slot(90, 1); // Iron Helmet, worn
        app.mouse_pos = equip_mouse(&app, 0, 8, 0);
        app.keys.insert(KeyCode::ShiftLeft);
        let before = app.audio.played_count();
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_UNEQUIP, "cursor 7 lights");
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[0].count, 0, "the cell aired out");
        assert!(
            app.inventory[..crate::item::INV]
                .iter()
                .any(|s| s.kind == 90 && s.count == 1),
            "the piece landed in the backpack"
        );
        assert!(
            app.audio.played_count() > before,
            "sound 12 + the GetItem fill chime"
        );

        // The `ItemSpace(...).CanTakeItemToPersonalInventory` gate: a full
        // backpack leaves the cursor dark (the click then falls through to the
        // ordinary equip pickup, which is the C# `LeftClick` body).
        let mut app = inv_app();
        app.equip_page = 0;
        app.equip.armor[0] = slot(90, 1);
        let full = registry::max_stack(3);
        for i in 0..crate::item::INV {
            app.inventory[i] = slot(3, full); // full Stone Block stacks: no merge room
        }
        app.mouse_pos = equip_mouse(&app, 0, 8, 0);
        app.keys.insert(KeyCode::ShiftLeft);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1, "no room, no cursor");
    }

    #[test]
    fn bug20_death_clears_the_trash() {
        // `Player.DropItems`'s first line (`Player.cs:55025-55027`
        // `trashItem.TurnToAir()`): the trash is emptied on death.
        let mut app = inv_app();
        app.equip.trash = crate::item::ItemSlot {
            kind: 3,
            name: "Stone Block",
            count: 5,
            prefix: 0,
        };
        crate::death::on_player_death(&mut app, 100.0, 100.0, "text");
        assert_eq!(app.equip.trash.count, 0, "the trash cleared");
    }

    #[test]
    fn bug20_the_trash_shifts_with_the_chest_open() {
        // `Main.DrawTrashItemSlot`'s `ChestOrShopUIVisible` arm
        // (`Main.cs:43482-43500`, arm `:43487-43492`): the slot moves to
        // (453, 426) at 0.755.
        let (rect, scale) = crate::ui::inventory::trash_rect(true);
        assert_eq!(rect[0], 453.0, "the chest-open x");
        assert_eq!(rect[1], 426.0, "the chest-open y");
        assert_eq!(scale, 0.755);
        // The hit test follows the drawn rect.
        let lookups = crate::assets::Lookups::default();
        assert!(crate::ui::inventory::trash_slot_at(
            &lookups,
            Vec2::new(453.0, 426.0),
            true
        ));
        assert!(!crate::ui::inventory::trash_slot_at(
            &lookups,
            Vec2::new(448.0, 258.0),
            true
        ));
    }

    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::chest::{DEFAULT_MAX_ITEMS, WorldChest};
    use tr_core::World;

    #[test]
    fn the_bestiary_page_buttons_keep_the_selection_and_info_scroll() {
        // `UIBestiaryTest.AddBackAndForwardButtons` wires the page buttons to
        // the GRID (`UIBestiaryTest.cs:229`, `:238` `_entryGrid.MakeButtonGoByOffset`)
        // -> `OffsetLibraryByPages` -> `OffsetLibrary` ->
        // `UIBestiaryEntryGrid.FillBestiarySpaceWithEntries`
        // (`UIBestiaryEntryGrid.cs:97-116`, `:37-71`), which only rebuilds the
        // card buttons and never calls `DeselectEntryButton`. That call lives in
        // `UIBestiaryTest.FillBestiarySpaceWithEntries` (`UIBestiaryTest.cs:338-346`,
        // `:342`), reached only from `UpdateBestiaryContents` (`:436-443`) /
        // `Recalculate` (`:353-357`), so a page turn keeps the selected entry
        // and the info-page scroll.
        let mut app = flow_app(None, vec![], vec![]);
        let screen = Vec2::new(1280.0, 720.0); // headless `screen_size()` fallback
        app.bestiary_open = true;
        app.bestiary_ui.on_open(&app.bestiary, screen);
        app.bestiary_ui.info_scroll = 123.0;
        app.bestiary_ui.info_scroll_drag = Some(4.0);
        app.bestiary_selected = Some(0);
        let (_back, forward) = ui::bestiary_screen::page_buttons_rects(screen);
        app.mouse_pos = Vec2::new(forward[0] + 4.0, forward[1] + 4.0);
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        app.ui_left_press = false;
        app.ui_left_release = true;
        app.handle_bestiary_clicks();
        app.ui_left_release = false;
        assert_eq!(
            app.bestiary_selected,
            Some(0),
            "OffsetLibraryByPages keeps the selection"
        );
        assert_eq!(app.bestiary_ui.info_scroll, 123.0, "Forward keeps the info scroll");
        assert_eq!(app.bestiary_ui.info_scroll_drag, Some(4.0));
        // The Back button does the same.
        let (back, _forward) = ui::bestiary_screen::page_buttons_rects(screen);
        app.mouse_pos = Vec2::new(back[0] + 4.0, back[1] + 4.0);
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        app.ui_left_press = false;
        app.ui_left_release = true;
        app.handle_bestiary_clicks();
        app.ui_left_release = false;
        assert_eq!(app.bestiary_selected, Some(0), "Back keeps the selection");
        assert_eq!(app.bestiary_ui.info_scroll, 123.0, "Back keeps the info scroll");
        assert_eq!(app.bestiary_ui.info_scroll_drag, Some(4.0));
        // c0054 — the search-box right-click deselects through
        // `on_search_changed`; `FillInfoForEntry(null)` empties the list and
        // the retained view clamps to 0 (UpdateBestiaryContents path).
        app.bestiary_ui.info_scroll = 55.0;
        app.bestiary_ui.info_scroll_drag = Some(1.0);
        app.bestiary_selected = Some(0);
        let bar = ui::bestiary_screen::search_bar_rect(screen);
        let (_button, box_rect, _cancel) = ui::bestiary_screen::search_pieces(bar);
        app.mouse_pos = Vec2::new(
            box_rect[0] + box_rect[2] * 0.5,
            box_rect[1] + box_rect[3] * 0.5,
        );
        app.ui_right_press = true;
        app.handle_bestiary_clicks();
        assert_eq!(
            app.bestiary_ui.click_right,
            Some(ui::bestiary_screen::BestiaryClick::SearchBox)
        );
        app.ui_right_press = false;
        app.ui_right_release = true;
        app.handle_bestiary_clicks();
        app.ui_right_release = false;
        assert_eq!(app.bestiary_selected, None, "search right-click deselects");
        assert_eq!(app.bestiary_ui.info_scroll, 0.0);
        assert_eq!(app.bestiary_ui.info_scroll_drag, None);
    }

    /// c0597/c0598: the bestiary's `OnLeftClick` controls activate on the
    /// RELEASE while the pointer is still over the latched element; a press
    /// dragged off does not fire. c0600/c0601: a press on any option button
    /// (the unavailable filter cells included) ticks sound 12, mirroring
    /// `GroupOptionButton.LeftMouseDown` (`:253-257`).
    #[test]
    fn bestiary_clicks_fire_on_the_release_over_the_latched_element() {
        use ui::bestiary_screen::{BestiaryClick, OptionsGrid};
        let mut app = flow_app(None, vec![], vec![]);
        let screen = Vec2::new(1280.0, 720.0);
        app.bestiary_open = true;
        app.bestiary_ui.on_open(&app.bestiary, screen);
        let (sort, _filter) = ui::bestiary_screen::sort_filter_buttons_rects(screen);
        let sort_mid = Vec2::new(sort[0] + 8.0, sort[1] + 8.0);
        // The press latches `LastDown`; the grid is still closed.
        app.mouse_pos = sort_mid;
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert_eq!(app.bestiary_ui.click_left, Some(BestiaryClick::SortButton));
        assert_eq!(app.bestiary_ui.options, OptionsGrid::None);
        // Dragging off before the release cancels the click.
        app.ui_left_press = false;
        app.ui_left_release = true;
        app.mouse_pos = Vec2::new(4.0, 4.0);
        app.handle_bestiary_clicks();
        app.ui_left_release = false;
        assert_eq!(app.bestiary_ui.options, OptionsGrid::None);
        // Press + release over the same button opens the sorting grid.
        app.mouse_pos = sort_mid;
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        app.ui_left_press = false;
        app.ui_left_release = true;
        app.handle_bestiary_clicks();
        app.ui_left_release = false;
        assert_eq!(app.bestiary_ui.options, OptionsGrid::Sorting);
        // A press on an unavailable filter cell still plays sound 12 on the
        // press (no `OnLeftClick` handler follows).
        app.bestiary_ui.options = OptionsGrid::Filtering;
        app.bestiary_ui.filter_available = [false; crate::bestiary_filter::FILTER_COUNT];
        app.mouse_pos = Vec2::new(
            ui::bestiary_screen::filter_button_rect(screen, 0)[0] + 8.0,
            ui::bestiary_screen::filter_button_rect(screen, 0)[1] + 8.0,
        );
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert_eq!(
            app.bestiary_ui.click_left,
            Some(BestiaryClick::UnavailableFilter)
        );
        assert_eq!(app.audio.played_count(), before + 1, "sound 12 on the press");
    }

    /// `Main.AutoHost` (`Main.cs:5429-5435`) → `Main.SelectPlayer`
    /// (`Main.cs:68049-68082`): Host & Play sets `menuServer`, clears a stale
    /// `host_pending`, and opens the character select. The title tree's
    /// Single Player row clears the pair first (`Main.cs:50242-50266`).
    #[test]
    fn host_and_play_starts_at_the_character_select_with_the_server_intent() {
        let mut app = flow_app(None, vec![], vec![]);
        app.menu_server = false;
        app.host_pending = true; // a stale failed-load park
        app.begin_host_and_play();
        assert!(app.menu_server, "`Main.menuServer = true` (`:5432`)");
        assert!(!app.host_pending, "the stale park is cleared");
        assert!(
            matches!(app.front, Some(FrontScreen::CharSelect)),
            "`menuMode = 1` (`:5434`)"
        );
        assert!(app.menu.is_none(), "the title menu is parked");

        app.begin_singleplayer();
        assert!(!app.menu_server, "`Main.menuServer = false` (`:50252`)");
        assert!(!app.host_pending);
        assert!(matches!(app.front, Some(FrontScreen::CharSelect)));
    }

    /// menuMode 111 reads the shared in-game `DisplayState`
    /// (`Main.PendingResolution*`/`PendingBorderlessState`, `Main.cs:
    /// 2009-2013`, `:4552`, `:51603-51605`): the page's snapshot is seeded from
    /// `ingame_options.display` on entry and the latch drops when the page
    /// changes (Back discards the pending edit, `:51598-51608`).
    #[test]
    fn the_resolution_page_shares_the_in_game_display_state() {
        let mut app = flow_app(None, vec![], vec![]);
        app.menu = Some(menu::Menu::new(app.settings.clone(), "host".into()));
        if let Some(m) = app.menu.as_mut() {
            m.page = menu::Page::Resolution;
        }
        // Headless `sync_display` mirrors the persisted display settings
        // (`ui/ingame_options.rs`); the menu snapshot must be overwritten by
        // them, proving the copy rather than its own ctor default.
        app.settings.display_width = 1280;
        app.settings.display_height = 720;
        app.settings.window_borderless = false;
        app.settings.fullscreen = false;
        if let Some(m) = app.menu.as_mut() {
            m.display.width = 5;
            m.display.height = 5;
        }
        app.sync_menu_display();
        {
            let m = app.menu.as_ref().unwrap();
            assert!(m.display_synced, "the entry sync latched");
            assert_eq!((m.display.width, m.display.height), (1280, 720));
            assert!(!m.display.borderless);
        }
        if let Some(m) = app.menu.as_mut() {
            m.page = menu::Page::Video;
        }
        app.sync_menu_display();
        assert!(!app.menu.as_ref().unwrap().display_synced, "leaving unlatches");
    }

    /// F452/c0080 — `menuMode 111`'s resolution row cycles the adapter's
    /// `displayWidth/Height` (`Main.cs:51551-51562`); headless (`window ==
    /// None`) keeps the static fallback ladder. An unmatched pending pair
    /// starts the scan at index 0 and advances one (`int num33 = 0;`).
    #[test]
    fn resolution_row_cycles_the_headless_ladder_and_wraps() {
        let mut app = flow_app(None, vec![], vec![]);
        app.menu = Some(menu::Menu::new(app.settings.clone(), "host".into()));
        if let Some(m) = app.menu.as_mut() {
            m.page = menu::Page::Resolution;
            m.display.width = 1280;
            m.display.height = 720;
        }
        app.cycle_pending_resolution();
        let d = app.menu.as_ref().unwrap().display;
        assert_eq!((d.width, d.height), (1600, 900), "the next rung");
        if let Some(m) = app.menu.as_mut() {
            m.display.width = 2560;
            m.display.height = 1440;
        }
        app.cycle_pending_resolution();
        let d = app.menu.as_ref().unwrap().display;
        assert_eq!((d.width, d.height), (1280, 720), "wraps around");
        if let Some(m) = app.menu.as_mut() {
            m.display.width = 1366;
            m.display.height = 768;
        }
        app.cycle_pending_resolution();
        let d = app.menu.as_ref().unwrap().display;
        assert_eq!(
            (d.width, d.height),
            (1600, 900),
            "an unmatched pair scans from 0 then advances (`:51551-51560`)"
        );
    }

    /// c0081 — `Main.cs:51585-51592` (menuMode 111 Apply row): the click calls
    /// `SetResolution(PendingResolutionWidth, PendingResolutionHeight)` only when
    /// `graphics.IsFullScreen || PendingBorderlessState != screenBorderless ||
    /// PendingResolutionWidth != screenWidth || PendingResolutionHeight !=
    /// screenHeight`; otherwise the applied state is left untouched. The clamp
    /// half lives in `ui::ingame_options::apply_display` (`SetDisplayMode`,
    /// `Main.cs:68160-68222`).
    #[test]
    fn c0081_apply_display_guard_skips_an_unchanged_snapshot() {
        let mut app = flow_app(None, vec![], vec![]);
        app.menu = Some(menu::Menu::new(app.settings.clone(), "host".into()));
        if let Some(m) = app.menu.as_mut() {
            m.page = menu::Page::Resolution;
        }
        app.sync_menu_display();
        let live = app.ingame_options.display;
        assert!(!live.fullscreen, "default windowed state");
        // Pending == live: the C# guard is false, so `SetResolution` (the
        // shared `apply_display`, which `write_to`s Settings) must not run.
        // The sentinel proves it.
        app.settings.display_width = 1111;
        app.apply_pending_display();
        assert_eq!(
            app.settings.display_width, 1111,
            "unchanged Apply is a no-op (no SetResolution)"
        );
        app.settings.display_width = live.width as i32;

        // A pending resolution edit satisfies `PendingResolutionWidth !=
        // screenWidth` -> the guard applies and commits the new pair.
        if let Some(m) = app.menu.as_mut() {
            m.display.width = 1920;
            m.display.height = 1080;
        }
        app.apply_pending_display();
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (1920, 1080)
        );
        assert_eq!(
            (app.settings.display_width, app.settings.display_height),
            (1920, 1080),
            "the applied pair is persisted"
        );

        // A pending borderless flip satisfies `PendingBorderlessState !=
        // screenBorderless` (headless the live readback is the App's synced
        // `DisplayState`).
        let live_borderless = app.ingame_options.display.borderless;
        if let Some(m) = app.menu.as_mut() {
            m.display.borderless = !live_borderless;
        }
        app.apply_pending_display();
        assert_eq!(app.ingame_options.display.borderless, !live_borderless);
        assert_eq!(app.settings.window_borderless, !live_borderless);

        // `graphics.IsFullScreen` alone forces the apply even when the pending
        // pair equals the live one.
        let mut pending = app.ingame_options.display;
        pending.fullscreen = true;
        app.ingame_options.display = pending;
        if let Some(m) = app.menu.as_mut() {
            m.display = pending;
        }
        app.settings.display_width = 1111;
        app.apply_pending_display();
        assert!(app.ingame_options.display.fullscreen);
        assert_eq!(
            app.settings.display_width, 1920,
            "fullscreen forces the apply"
        );
        assert!(app.settings.fullscreen);
    }

    /// W4-g24 — `serverLoadWorldCallBack`'s tail (`WorldGen.cs:6867`): the
    /// successful Host start plays the Menu_Open (10) once — the port hosts
    /// on the live world, so the Host action is the load-success seam. The
    /// failed start (injected bind error) keeps the menu and plays nothing.
    #[test]
    fn w4_g24_the_host_start_plays_the_menu_open_once() {
        let mut app = flow_app(None, vec![], vec![]);
        let before = app.audio.played_count();
        // Port 0 asks the OS for a free port (`net::Server::start`) — the one
        // real listener in this test.
        app.start_hosting(0, String::new());
        assert!(matches!(app.net, crate::app::NetRole::Host(_)));
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the host-load cue (:6867)"
        );
        // A failed start is injected (`fail_next_host_start`), not provoked by
        // a second real bind on the same port (c0896): no cue, the error arm.
        let mut app2 = flow_app(None, vec![], vec![]);
        let before2 = app2.audio.played_count();
        fail_next_host_start("address in use");
        app2.start_hosting(0, String::new());
        assert!(matches!(app2.net, crate::app::NetRole::Off));
        assert_eq!(app2.audio.played_count(), before2, "the failure is silent");
        // c0876/c0877: a bind failure with a parked Host-&-Play world keeps
        // the live HostPassword menu, its error and the park (the server binds
        // before the world swap, so the world stays untouched).
        let mut app3 = flow_app(None, vec![], vec![]);
        app3.menu = Some(menu::Menu::new(app3.settings.clone(), "host".into()));
        app3.host_pending = true;
        app3.host_world = Some(std::path::PathBuf::from("missing-host-world.trwld"));
        fail_next_host_start("address in use");
        app3.start_hosting(0, String::new());
        assert!(matches!(app3.net, crate::app::NetRole::Off));
        let m = app3.menu.as_ref().expect("the HostPassword menu stays live");
        assert!(!m.connecting, "the connecting state drops");
        assert!(
            m.error.as_deref().unwrap_or("").starts_with("host failed:"),
            "the bind error is surfaced: {:?}",
            m.error
        );
        assert!(app3.host_pending, "the park survives for a retry");
    }

    /// Inside the chest grid's cell (0, 0) — the drawn 52·0.755 px cell at
    /// (73, 258) (`ui::chest::slot_at`).
    const CHEST_SLOT_0: Vec2 = Vec2::new(90.0, 270.0);
    /// Inside the chest grid's cell (1, 0).
    const CHEST_SLOT_1: Vec2 = Vec2::new(130.0, 270.0);
    /// Inside the inventory grid's cell (5, 0) — the 56·0.85 px pitch from
    /// (20, 20) (`App::slot_at_mouse`).
    const INV_SLOT_5: Vec2 = Vec2::new(280.0, 40.0);

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        }
    }

    /// First item kind whose `ItemDef` matches `f` — the `PickItemMovementAction`
    /// fixtures that need a real mount/pet item (c0897).
    fn kind_where(f: impl Fn(&crate::itemdata::ItemDef) -> bool) -> u16 {
        crate::itemdata::ITEMS
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, d)| f(*d))
            .map(|(i, _)| i as u16)
            .expect("a matching item kind")
    }

    /// A prefixed fixture slot (the M3-PREFIX rolled-prefix shape).
    fn prefixed(kind: u16, count: u32, prefix: u16) -> ItemSlot {
        ItemSlot {
            prefix,
            ..slot(kind, count)
        }
    }

    /// S1-H-6: `context_accepts` must reflect `ItemSlot.PickItemMovementAction`
    /// (`decompiled/Terraria/UI/ItemSlot.cs:1459-1612`) instead of accepting every context past 1/2.
    #[test]
    fn context_accepts_matches_the_pick_item_movement_action_table() {
        // ctx 7 (GuideItem, `:1502-1507`): the material flag (or air) is the
        // whole gate.
        assert!(context_accepts(7, 0), "air is accepted");
        assert!(context_accepts(7, 2), "a material item is accepted");
        assert!(!context_accepts(7, 4), "a non-material item is refused");
        // c0897 — the remaining rows the slot-less gate can express.
        for ctx in [0, 3, 6, 30] {
            assert!(context_accepts(ctx, 4), "ctx {ctx} takes anything");
        }
        assert!(context_accepts(1, 71), "coin row");
        assert!(!context_accepts(1, 4));
        assert!(context_accepts(2, 40), "ammo row");
        assert!(!context_accepts(2, 4));
        assert!(
            context_accepts(4, 4) && context_accepts(32, 4),
            "no blocked container without player state"
        );
        assert!(
            context_accepts(12, 4)
                && context_accepts(25, 4)
                && context_accepts(27, 4)
                && context_accepts(33, 4),
            "the dye rows take anything"
        );
        assert!(context_accepts(15, 4), "shop buy arm (target air)");
        assert!(!context_accepts(15, 0), "air buys into an air slot");
        assert!(context_accepts(26, 89), "hat-rack head item");
        assert!(!context_accepts(26, 80), "hat-rack body item refused");
        assert!(context_accepts(38, 4), "doll weapon slot takes a sword");
        assert!(!context_accepts(38, 15), "doll weapon slot refuses a watch");
        assert!(context_accepts(8, 0), "air passes the slot-only armour arm");
        assert!(!context_accepts(8, 89), "no player state refuses the slot arm");
        assert!(context_accepts(23, 89), "doll head at slot 0");
    }

    /// S1-H-6: the rest of the `PickItemMovementAction` table — the slot- and
    /// target-dependent arms that `context_accepts` cannot express.
    #[test]
    fn pick_item_movement_action_ports_the_context_table() {
        let air = EMPTY_SLOT;
        // Fixtures: 89 Copper Helmet (head), 80 Copper Chainmail (body),
        // 76 Copper Greaves (leg), 15 Copper Watch (accessory),
        // 2 Dirt Block (material), 4 Iron Broadsword (plain), 71 Copper Coin,
        // 40 Wooden Arrow (ammo).
        let head = slot(89, 1);
        let body = slot(80, 1);
        let leg = slot(76, 1);
        let acc = slot(15, 1);
        let mat = slot(2, 1);
        let plain = slot(4, 1);
        // The ctx 8-11 gate reads the live player + armour set (S1-P-i48).
        let p = crate::player::Player::spawn(&tr_core::world::World::new("t".into(), 64, 800));
        let armor = [EMPTY_SLOT; crate::inv::ARMOR];
        let eq = Some((&p, &armor));

        // `:1465-1467`, `:1480-1482`, `:1499-1501`, `:1607-1610`: the
        // unconditional accept contexts (action 0).
        for ctx in [0, 3, 6, 30] {
            assert_eq!(pick_item_movement_action(ctx, &plain, 0, &air, None, false), 0);
        }
        // `:1468-1473`, `:1474-1479`: the coin/ammo rows.
        assert_eq!(pick_item_movement_action(1, &slot(71, 1), 0, &air, None, false), 0);
        assert_eq!(pick_item_movement_action(1, &air, 0, &air, None, false), 0);
        assert_eq!(pick_item_movement_action(1, &plain, 0, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(2, &slot(40, 1), 0, &air, None, false), 0);
        assert_eq!(pick_item_movement_action(2, &plain, 0, &air, None, false), -1);
        // `:1502-1507`.
        assert_eq!(pick_item_movement_action(7, &mat, 0, &air, None, false), 0);
        assert_eq!(pick_item_movement_action(7, &plain, 0, &air, None, false), -1);
        // `:1508-1516`: the armour/vanity/accessory rows by `slot % 10`.
        assert_eq!(pick_item_movement_action(8, &head, 0, &air, eq, false), 1);
        assert_eq!(pick_item_movement_action(8, &body, 0, &air, eq, false), -1);
        assert_eq!(pick_item_movement_action(9, &body, 1, &air, eq, false), 1);
        assert_eq!(pick_item_movement_action(10, &acc, 3, &air, eq, false), 1);
        assert_eq!(pick_item_movement_action(10, &head, 3, &air, eq, false), -1);
        assert_eq!(pick_item_movement_action(11, &leg, 2, &air, eq, false), 1);
        // S1-P-i48 — the duplicate half: the vanity set's helmet blocks the
        // real row (`CanEquipInArmorSlot` `:1455`), and a second same-kind
        // accessory in another slot is refused (`:1471-1475`).
        let mut armor2 = armor;
        armor2[10] = head;
        let eq2 = Some((&p, &armor2));
        assert_eq!(pick_item_movement_action(8, &head, 0, &air, eq2, false), -1);
        let mut armor3 = armor;
        armor3[3] = acc;
        let eq3 = Some((&p, &armor3));
        assert_eq!(pick_item_movement_action(10, &acc, 4, &air, eq3, false), -1);
        assert_eq!(pick_item_movement_action(10, &acc, 3, &air, eq3, false), 1);
        // Air always passes, even with no player state (`:1534`).
        assert_eq!(pick_item_movement_action(10, &air, 3, &air, None, false), 1);
        // `:1538-1543`: the dye rows take anything (action 2).
        assert_eq!(pick_item_movement_action(12, &plain, 0, &air, None, false), 2);
        assert_eq!(pick_item_movement_action(33, &plain, 0, &air, None, false), 2);
        assert_eq!(pick_item_movement_action(25, &plain, 0, &air, None, false), 2);
        assert_eq!(pick_item_movement_action(27, &plain, 0, &air, None, false), 2);
        // c0897 — `:1564-1569`, `:1588-1593`, `:1570-1574`: the mount rows read
        // `Item.mountType` and `MountID.Sets.Cart`.
        let mount = slot(
            kind_where(|d| d.mount_type != -1 && !crate::mount::is_cart(d.mount_type)),
            1,
        );
        let cart = slot(
            kind_where(|d| d.mount_type != -1 && crate::mount::is_cart(d.mount_type)),
            1,
        );
        assert_eq!(pick_item_movement_action(17, &mount, 3, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(17, &cart, 3, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(17, &plain, 3, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(18, &cart, 2, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(18, &mount, 2, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(39, &mount, 2, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(39, &cart, 2, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(39, &plain, 2, &air, None, false), -1);
        // c0897 — `:1582-1587`, `:1594-1599`: the vanity/light pet rows read
        // `buffType` over `Main.vanityPet` / `Main.lightPet`.
        let vanity_pet = slot(
            kind_where(|d| {
                d.buff_type > 0
                    && crate::buffs::is_vanity_pet(d.buff_type)
                    && !crate::buffs::is_light_pet(d.buff_type)
            }),
            1,
        );
        let light_pet = slot(
            kind_where(|d| {
                d.buff_type > 0 && crate::buffs::is_light_pet(d.buff_type)
            }),
            1,
        );
        assert_eq!(pick_item_movement_action(19, &vanity_pet, 0, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(19, &light_pet, 0, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(20, &light_pet, 0, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(20, &vanity_pet, 0, &air, None, false), -1);
        // `:1517-1522`: display-doll armour, strictly `> 0` per slot arm
        // (`headSlot` slot 0, `bodySlot` slot 1, `legSlot` slot 2).
        assert_eq!(pick_item_movement_action(23, &head, 0, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(23, &head, 1, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(23, &body, 0, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(23, &body, 1, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(23, &leg, 1, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(23, &leg, 2, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(23, &acc, 0, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(23, &air, 1, &air, None, false), 1);
        // `:1529-1537`: display-doll accessory. APPROXIMATION (c0898, see
        // docs/ANALYSIS.md "Equipment swaps (S1-H-5)"): the port carries no
        // display-doll `AccSlots` state, so only `Item.accessory` is tested;
        // a duplicate accessory in the doll's slots is not refused.
        assert_eq!(pick_item_movement_action(24, &acc, 0, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(24, &head, 0, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(24, &air, 0, &air, None, false), 1);
        // `:1523-1528`: the hat rack takes a head item.
        assert_eq!(pick_item_movement_action(26, &head, 0, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(26, &body, 0, &air, None, false), -1);
        // `:1600-1605`: the creative arm (air over a filled slot, action 5).
        assert_eq!(pick_item_movement_action(29, &air, 0, &plain, None, false), 5);
        assert_eq!(pick_item_movement_action(29, &air, 0, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(29, &plain, 0, &mat, None, false), -1);
        // `:1544-1557`: the shop sell (3) / buy (4) ladder.
        assert_eq!(pick_item_movement_action(15, &air, 0, &plain, None, false), 3);
        assert_eq!(pick_item_movement_action(15, &plain, 0, &air, None, false), 4);
        assert_eq!(pick_item_movement_action(15, &plain, 0, &mat, None, false), -1);
    }

    /// c0482-c0486: the ctx 5/16/19/20/38 arms gate the held item with the
    /// C# predicates instead of accepting every non-air item.
    #[test]
    fn pick_item_movement_action_gates_reforge_hook_pet_and_doll_slots() {
        let air = EMPTY_SLOT;
        // 4 Iron Broadsword (prefixable, `useStyle 1`), 2 Dirt Block (no
        // prefix, `useStyle 1`), 84 Grappling Hook (`shoot` 13 in
        // `Main.projHook`), 15 Copper Watch (`useStyle 0`, `holdStyle 0`).
        let sword = slot(4, 1);
        let dirt = slot(2, 1);
        let hook = slot(84, 1);
        let watch = slot(15, 1);
        // `:1493-1498` — `CanHavePrefixes() || air`.
        assert_eq!(pick_item_movement_action(5, &sword, 0, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(5, &dirt, 0, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(5, &air, 0, &air, None, false), 1);
        // `:1558-1563` — `Main.projHook[shoot]`.
        assert_eq!(pick_item_movement_action(16, &hook, 0, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(16, &sword, 0, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(16, &air, 0, &air, None, false), 1);
        // `:1582-1599` — `vanityPet`/`lightPet` over `buffType`; a buff-less
        // item is refused in both rows.
        assert_eq!(pick_item_movement_action(19, &dirt, 0, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(19, &air, 0, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(20, &dirt, 0, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(20, &air, 0, &air, None, false), 1);
        // `:1576-1580` — `TEDisplayDoll.AcceptedInWeaponSlot`.
        assert_eq!(pick_item_movement_action(38, &sword, 0, &air, None, false), 1);
        assert_eq!(pick_item_movement_action(38, &watch, 0, &air, None, false), -1);
        assert_eq!(pick_item_movement_action(38, &air, 0, &air, None, false), 1);
    }

    /// c0474-c0481: the ctx 4/32 arm applies `ChestUI.IsBlockedFromTransferIntoChest`
    /// (`ChestUI.cs:1283-1294`): only a favorited money trough (3213) with the
    /// bank open (`chest == -2`) or a favorited Void Bag (4131/5325) with the
    /// bank4 open (`chest == -5`) refuses the move.
    #[test]
    fn pick_item_movement_action_blocks_blocked_container_transfers() {
        let air = EMPTY_SLOT;
        let trough = slot(3213, 1);
        let void_bag = slot(4131, 1);
        let void_vault = slot(5325, 1);
        let plain = slot(4, 1);
        let mut p = crate::player::Player::spawn(&tr_core::world::World::new("t".into(), 64, 800));
        let armor = [EMPTY_SLOT; crate::inv::ARMOR];
        for ctx in [4, 32] {
            // The bank (`Player.chest == -2`) blocks only a favorited 3213.
            p.chest = -2;
            let eq = Some((&p, &armor));
            assert_eq!(pick_item_movement_action(ctx, &trough, 0, &air, eq, true), -1);
            assert_eq!(pick_item_movement_action(ctx, &trough, 0, &air, eq, false), 0);
            assert_eq!(pick_item_movement_action(ctx, &void_bag, 0, &air, eq, true), 0);
            assert_eq!(pick_item_movement_action(ctx, &void_vault, 0, &air, eq, true), 0);
            assert_eq!(pick_item_movement_action(ctx, &plain, 0, &air, eq, true), 0);
            // The bank4 (`Player.chest == -5`) blocks only a favorited 4131/5325.
            p.chest = -5;
            let eq4 = Some((&p, &armor));
            assert_eq!(pick_item_movement_action(ctx, &void_bag, 0, &air, eq4, true), -1);
            assert_eq!(pick_item_movement_action(ctx, &void_vault, 0, &air, eq4, true), -1);
            assert_eq!(pick_item_movement_action(ctx, &void_bag, 0, &air, eq4, false), 0);
            assert_eq!(pick_item_movement_action(ctx, &trough, 0, &air, eq4, true), 0);
            // No player/container: the gate has no container to match.
            assert_eq!(pick_item_movement_action(ctx, &trough, 0, &air, None, true), 0);
        }
    }

    /// A headless app with the inventory open and an open chest (index 0,
    /// tile origin (20, 10)) whose store holds `slots`. The open state is
    /// the player's (`Player.chest`, the M3-CHEST-INT unify).
    fn chest_app(slots: Vec<ItemSlot>) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.world_chests.push(WorldChest {
            tile: (20, 10),
            slots,
            name: String::new(),
            max_items: crate::chest::DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
        app.player = Some(crate::player::Player::spawn(&app.world));
        let p = app.player.as_mut().unwrap();
        p.chest = 0;
        p.chest_x = 20;
        p.chest_y = 10;
        app
    }

    /// A 2×2 chest tile at `(x, y)` in the app's world (the phase-2
    /// `place_chest` shape).
    fn place_tile_chest(app: &mut App, x: i32, y: i32) {
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let i = app.world.index(x + dx, y + dy);
            app.world.tiles[i].kind = 21;
            app.world.tiles[i].frame_x = if dx == 1 { 18 } else { 0 };
            app.world.tiles[i].frame_y = if dy == 1 { 18 } else { 0 };
            app.world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
    }

    /// The screen point whose camera mapping lands on tile `(x, y)`'s centre
    /// (the `update_editing` mapping with the fixture's camera 0/zoom 1 and
    /// the 1280×720 headless screen).
    fn tile_click(x: i32, y: i32) -> Vec2 {
        Vec2::new(x as f32 * 16.0 + 8.0 + 640.0, y as f32 * 16.0 + 8.0 + 360.0)
    }

    /// DW-4.1 — the ctx-3 left-click movements (`PickItemMovementAction`
    /// ctx 3 → action 0, `ItemSlot.cs:1480-1482`) match the inventory grid's
    /// semantics: both drive the shared [`left_click_movement`].
    #[test]
    fn dw_4_1_take_place_swap_stack_on_chest_slots() {
        let mut app = chest_app(vec![slot(9, 6)]);
        // Take: an empty cursor takes the whole stack.
        app.mouse_pos = CHEST_SLOT_0;
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(app.mouse_item.kind, 9);
        assert_eq!(app.mouse_item.count, 6);
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 0), Some(EMPTY_SLOT));
        // Place: the cursor stack lands on an empty chest cell.
        app.mouse_item = slot(9, 3);
        app.mouse_pos = CHEST_SLOT_1;
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 1), Some(slot(9, 3)));
        assert_eq!(app.mouse_item.count, 0);
        // Swap: a different kind exchanges with the cursor.
        app.mouse_item = slot(5, 2);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 1), Some(slot(5, 2)));
        assert_eq!(app.mouse_item.kind, 9);
        assert_eq!(app.mouse_item.count, 3);
        // Stack-merge: the same kind pours into the partial slot.
        app.mouse_item = slot(5, 4);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 1), Some(slot(5, 6)));
        assert_eq!(app.mouse_item.count, 0);
    }

    /// DW-4.1 — the merge caps at the kind's `registry::max_stack` (Wood's
    /// `Item.maxStack` is 9999, itemdata) and a full slot swaps instead of
    /// merging (`ItemSlot.cs:980-998`).
    #[test]
    fn dw_4_1_stack_merge_respects_max_stack_boundary() {
        let mut app = chest_app(vec![slot(9, 9990)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.mouse_item = slot(9, 20);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(
            chest::chest_slot(&app.world_chests, 0, 0),
            Some(slot(9, 9999))
        );
        assert_eq!(app.mouse_item.count, 11);
        // The now-full slot exchanges with the cursor stack.
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(
            chest::chest_slot(&app.world_chests, 0, 0),
            Some(slot(9, 11))
        );
        assert_eq!(app.mouse_item.count, 9999);
    }

    /// DW-4.2 — a full chest refuses the shift-in transfer: the merge pass
    /// finds no room (alien kinds at full stack, or same-kind full stacks)
    /// and the empty pass finds no empty slot, so both the `just_check`
    /// probe and the real pass are no-ops (`ChestUI.cs:1201-1281`).
    #[test]
    fn dw_4_2_shift_transfer_full_chest_is_noop() {
        let full_count = DEFAULT_MAX_ITEMS as usize;
        // Alien kinds at full stack.
        let mut app = chest_app(vec![slot(3, 9999); full_count]);
        app.inventory[3] = slot(9, 10);
        assert!(!chest::try_placing_in_chest(&mut app, 3, true));
        assert!(!chest::try_placing_in_chest(&mut app, 3, false));
        assert_eq!(app.inventory[3].count, 10);
        assert_eq!(app.world_chests[0].slots, vec![slot(3, 9999); full_count]);
        // Same kind, every stack full: the merge skip rule (`:1217`).
        let mut app = chest_app(vec![slot(9, 9999); full_count]);
        app.inventory[3] = slot(9, 10);
        assert!(!chest::try_placing_in_chest(&mut app, 3, false));
        assert_eq!(app.inventory[3].count, 10);
    }

    /// DW-4.2 — `just_check` answers placeability without mutating the
    /// inventory, the store or the audio state (`ChestUI.cs:1226-1230`,
    /// `:1263-1266`).
    #[test]
    fn dw_4_2_just_check_mutates_nothing() {
        let mut app = chest_app(vec![slot(9, 5)]);
        app.inventory[3] = slot(9, 10);
        let store_before = app.world_chests[0].slots.clone();
        let inv_before: Vec<(u16, u32)> = app.inventory.iter().map(|s| (s.kind, s.count)).collect();
        assert!(chest::try_placing_in_chest(&mut app, 3, true));
        assert_eq!(app.world_chests[0].slots, store_before);
        let inv_after: Vec<(u16, u32)> = app.inventory.iter().map(|s| (s.kind, s.count)).collect();
        assert_eq!(inv_after, inv_before);
    }

    /// `TryPlacingInChest`'s happy path (`ChestUI.cs:1201-1281`): the merge
    /// pass pours into every partial same-kind slot in order, then the first
    /// empty slot takes the whole remainder. The C# `flag2` return is only
    /// set by the `justCheck` branches — the real pass always answers false
    /// (its only caller ignores the value, `ItemSlot.cs:846`).
    #[test]
    fn try_placing_in_chest_merges_then_fills_the_first_empty_slot() {
        // Everything merges into the one partial slot.
        let mut app = chest_app(vec![slot(9, 5)]);
        app.inventory[3] = slot(9, 12);
        assert!(!chest::try_placing_in_chest(&mut app, 3, false));
        assert_eq!(app.world_chests[0].slots[0], slot(9, 17));
        assert_eq!(app.inventory[3].count, 0);
        // A remainder overflows into the first empty slot only.
        let mut app = chest_app(vec![slot(9, 9990)]);
        app.inventory[3] = slot(9, 20);
        assert!(!chest::try_placing_in_chest(&mut app, 3, false));
        assert_eq!(app.world_chests[0].slots[0], slot(9, 9999));
        assert_eq!(app.world_chests[0].slots[1], slot(9, 11));
        assert_eq!(app.inventory[3].count, 0);
        // Two partials soak their room in slot order before the empty pass.
        let mut app = chest_app(vec![slot(9, 9995), EMPTY_SLOT, slot(9, 9995)]);
        app.inventory[3] = slot(9, 12);
        assert!(!chest::try_placing_in_chest(&mut app, 3, false));
        assert_eq!(app.world_chests[0].slots[0], slot(9, 9999));
        assert_eq!(app.world_chests[0].slots[1], slot(9, 4));
        assert_eq!(app.world_chests[0].slots[2], slot(9, 9999));
        assert_eq!(app.inventory[3].count, 0);
    }

    /// `TryPlacingInChest` answers false with no chest open
    /// (`GetCurrentContainer`'s world-chest arm, `ChestUI.cs:1213`; the banks
    /// are M3-STORE-1).
    #[test]
    fn try_placing_in_chest_refuses_without_an_open_chest() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.inventory[3] = slot(9, 10);
        assert!(!chest::try_placing_in_chest(&mut app, 3, false));
    }

    /// W4-g22 DOC-SWEEP witness — the connecting-cancel end to end: the
    /// menu queues ONE Menu_Close (`Main.cs:49967`), `cancel_connect`
    /// drops the client role, clears the join target and returns to the
    /// multiplayer lobby (`OpenMPLobbyUI()`, `:49968` → `menuMode = 888` +
    /// `_multiplayerLobby`, `:53761-53765`).
    #[test]
    fn doc_sweep_cancel_connect_drops_the_role_and_returns_lobby() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut m = crate::menu::Menu::new(app.settings.clone(), "T".into());
        m.page = crate::menu::Page::JoinPassword;
        m.connecting = true;
        m.hover = Some(1); // the Cancel row (`selectedMenu == 1`, `Main.cs:49961`)
        app.menu = Some(m);
        app.join_target = Some(("127.0.0.1:7777".into(), String::new()));
        let action = app.menu.as_mut().unwrap().click();
        assert!(matches!(action, menu::Action::CancelConnect));
        let cue = app.menu.as_mut().unwrap().take_cue();
        assert_eq!(cue, Some("Menu_Close"));
        let before = app.audio.played_count();
        app.audio.play(cue.unwrap());
        assert_eq!(app.audio.played_count(), before + 1, "one 11");
        app.cancel_connect();
        assert!(matches!(app.net, NetRole::Off), "the socket closed");
        assert!(app.join_target.is_none());
        let m = app.menu.as_ref().unwrap();
        assert!(!m.connecting);
        assert_eq!(
            m.page,
            crate::menu::Page::Multiplayer,
            "OpenMPLobbyUI -> _multiplayerLobby (`:49968`, `:53761-53765`)"
        );
    }

    /// B11 — the quit save reads `App.settings`, but the live language pick
    /// and bind edits live in the open `Menu`'s Settings clone. Folding it
    /// before `SaveSettings` is what keeps the chosen culture on the next boot.
    /// c0902: this witness covers the fold (`fold_menu_settings`) only; the
    /// `fold -> sync_display -> settings.save -> exit` order lives in
    /// `apply_menu_action`'s `Action::Quit` arm (needs a live event loop).
    #[test]
    fn b11_fold_menu_settings_copies_the_live_menu_edits() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut m = crate::menu::Menu::new(app.settings.clone(), "T".into());
        m.settings.language = "ru-RU".into();
        m.keybinds[crate::input_map::Action::Inventory.index()] = "X".into();
        m.map_binds[crate::input_map::MapAction::Style.index()] = "Y".into();
        app.menu = Some(m);
        app.fold_menu_settings();
        assert_eq!(app.settings.language, "ru-RU", "the picked culture survives");
        assert_eq!(app.settings.keybinds[crate::input_map::Action::Inventory.index()], "X");
        assert_eq!(app.settings.map_binds[crate::input_map::MapAction::Style.index()], "Y");
    }

    /// W4-g22 DOC-SWEEP witness — the Load Backup probe end to end
    /// (`Main.cs:50172-50198`): with a `.bak` the corrupt file parks as
    /// `.bad`, the backup takes the world path, ONE Menu_Open plays and
    /// the load re-parks; without one, ONE Menu_Close plays and the page
    /// returns to Main.
    #[test]
    fn doc_sweep_load_backup_probe_moves_and_plays() {
        let dir = std::env::temp_dir().join(format!("tr-g22-bak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("w.trwld");
        std::fs::write(&path, b"corrupt").unwrap();
        let mut bak = path.as_os_str().to_os_string();
        bak.push(".bak");
        let bak = std::path::PathBuf::from(bak);
        // WITH a backup: 10 + the moves + the re-park.
        std::fs::write(&bak, b"good").unwrap();
        let mut app = flow_app(None, vec![], vec![]);
        app.menu = Some(crate::menu::Menu::open_load_failed(
            app.settings.clone(),
            path.clone(),
            true,
        ));
        let before = app.audio.played_count();
        app.load_backup();
        assert_eq!(app.audio.played_count(), before + 1, "one 10");
        assert_eq!(app.play_world.as_deref(), Some(path.as_path()));
        assert!(app.menu.is_none(), "both sides closed for the load");
        let mut bad = path.as_os_str().to_os_string();
        bad.push(".bad");
        assert_eq!(std::fs::read(std::path::PathBuf::from(&bad)).unwrap(), b"corrupt");
        assert_eq!(std::fs::read(&path).unwrap(), b"good");
        // WITHOUT a backup: 11 + Main.
        std::fs::write(&path, b"corrupt2").unwrap();
        let mut app = flow_app(None, vec![], vec![]);
        app.menu = Some(crate::menu::Menu::open_load_failed(
            app.settings.clone(),
            path.clone(),
            false,
        ));
        let before = app.audio.played_count();
        app.load_backup();
        assert_eq!(app.audio.played_count(), before + 1, "one 11");
        assert!(app.play_world.is_none());
        assert_eq!(app.menu.as_ref().unwrap().page, crate::menu::Page::Main);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// DW-4.3 — the accelerator ladder (`Main.cs:63466-63512`): the first
    /// step consumes 30 frames (delay 7 → 6), the ladder bottoms at 2, and
    /// `superFastStack` starts accumulating on the 11th decay (~2 s in).
    #[test]
    fn dw_4_3_stack_split_timing_constants() {
        let mut app = flow_app(None, vec![], vec![]);
        app.tick_stack_split(); // the idle arm installs stackDelay 7
        app.stack_split = 1;
        for _ in 0..30 {
            app.tick_stack_split();
        }
        assert_eq!(app.stack_delay, 6, "the first step is 30 frames");
        assert_eq!(app.stack_counter, 0);
        for _ in 0..100 {
            app.tick_stack_split();
        }
        // 25+20+15+10 = 70 frames bottom the delay at 2 (steps 2-5, whose
        // superFast the `timesTriedToFastStack < 10` guard keeps resetting),
        // then six 5-frame steps land on the 11th decay — the first one that
        // accumulates.
        assert_eq!(app.stack_delay, 2);
        assert_eq!(app.super_fast_stack, 1);
        for _ in 0..5 {
            app.tick_stack_split();
        }
        assert_eq!(app.super_fast_stack, 2, "one more per 5 frames");
        // The idle reset re-installs the constants (`:63466-63472`).
        app.stack_split = 0;
        app.tick_stack_split();
        assert_eq!(app.stack_delay, 7);
        assert_eq!(app.super_fast_stack, 0);
        assert_eq!(app.times_tried_to_fast_stack, 0);
    }

    /// DW-4.3 — a stack of 1 right-clicks whole into the cursor and arms the
    /// first 30-frame cooldown (`PickupItemIntoMouse` `:1695-1750`).
    #[test]
    fn dw_4_3_right_click_stack_one_takes_one() {
        let mut app = chest_app(vec![slot(9, 1)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.place_down = true;
        app.ui_right_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(app.mouse_item.kind, 9);
        assert_eq!(app.mouse_item.count, 1);
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 0), Some(EMPTY_SLOT));
        assert_eq!(app.stack_split, 30);
    }

    /// DW-4.3 — the held repeat is paced: no transfer while `stackSplit > 1`
    /// (`:1700`), then one per frame and `RefreshStackSplitCooldown` arms
    /// `stackDelay` (`:1774-1784`).
    #[test]
    fn dw_4_3_right_click_repeat_paced_by_stack_split() {
        let mut app = chest_app(vec![slot(9, 5)]);
        // The accelerator's idle arm has installed `stackDelay` 7 by the time
        // any repeat runs (`Main.cs:63466-63472`).
        app.stack_delay = 7;
        app.mouse_pos = CHEST_SLOT_0;
        app.place_down = true;
        app.ui_right_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(app.mouse_item.count, 1);
        assert_eq!(app.stack_split, 30);
        // The gate blocks the next frames while the cooldown runs.
        assert!(app.handle_chest_clicks());
        assert_eq!(app.mouse_item.count, 1);
        for _ in 0..29 {
            app.decay_stack_split();
        }
        assert_eq!(app.stack_split, 1);
        app.ui_right_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(app.mouse_item.count, 2);
        assert_eq!(app.stack_split, 7, "the repeat arms stackDelay");
    }

    /// The split honours the cursor's room and kind: a full same-kind cursor,
    /// an alien cursor or a drained slot transfers nothing
    /// (`ItemSlot.cs:1678-1691`).
    #[test]
    fn right_click_split_respects_the_cursor_room_and_kind() {
        // A full cursor of the same kind cannot take more.
        let mut app = chest_app(vec![slot(9, 5)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.mouse_item = slot(9, 9999);
        app.place_down = true;
        app.handle_chest_clicks();
        assert_eq!(app.mouse_item.count, 9999);
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 0), Some(slot(9, 5)));
        // An alien cursor never splits.
        let mut app = chest_app(vec![slot(9, 5)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.mouse_item = slot(3, 1);
        app.place_down = true;
        app.handle_chest_clicks();
        assert_eq!(app.mouse_item.kind, 3);
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 0), Some(slot(9, 5)));
        // A drained slot (`inv[slot].IsAir` / a zero stack, `:1678`) transfers
        // nothing and arms no cooldown.
        let mut app = chest_app(vec![slot(9, 0)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.place_down = true;
        app.ui_right_press = true;
        app.handle_chest_clicks();
        assert_eq!(app.mouse_item.kind, 0, "a drained slot never splits");
        assert_eq!(app.stack_split, 0, "no cooldown armed");
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 0), Some(slot(9, 0)));
    }

    /// c0079 (`13/a13-022`) — `PickupItemIntoMouse` runs
    /// `CoinSlot.ForceSlotState(slot, context, inv[slot])` (`ItemSlot.cs:
    /// 1725`) and the ctx-3 client `NetMessage.SendData(32)` (`:1726-1729`)
    /// INSIDE every split iteration, so a refused pickup leaves the coin-slot
    /// rank untouched and a successful one resets it to the post-pickup cell.
    #[test]
    fn c0079_chest_stack_split_forces_the_slot_state_per_pickup_only() {
        // A full cursor refuses every iteration: `PickupItemIntoMouse` never
        // runs, so no `ForceSlotState` resets the seeded rank.
        let mut app = chest_app(vec![slot(9, 5)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.mouse_item = slot(9, 9999);
        app.place_down = true;
        app.ui_right_press = true;
        app.coin_slot.force_slot_state(0, 3, 72, 99);
        app.handle_chest_clicks();
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 0), Some(slot(9, 5)));
        assert_eq!(
            app.coin_slot.entry_rank(0, 3),
            (72, 99),
            "a refused split never ForceSlotState'd the cell"
        );
        // A successful split: `superFastStack + 1` = 2 pickups, each forcing
        // the rank; the final rank follows the post-pickup cell (9, 3).
        let mut app = chest_app(vec![slot(9, 5)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.place_down = true;
        app.ui_right_press = true;
        app.super_fast_stack = 1;
        app.coin_slot.force_slot_state(0, 3, 72, 99);
        app.handle_chest_clicks();
        assert_eq!(app.mouse_item, slot(9, 2));
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 0), Some(slot(9, 3)));
        assert_eq!(
            app.coin_slot.entry_rank(0, 3),
            (9, 3),
            "the last pickup's ForceSlotState (`ItemSlot.cs:1725`)"
        );
    }

    /// c0078 (`13/a13-021`) — the cursor-8 shift-take from a chest closes with
    /// `CoinSlot.ForceSlotState(slot, context, inv[slot])` (`ItemSlot.cs:
    /// 772-784`, `:782`); the post-transfer chest cell resets the ctx-3 rank.
    #[test]
    fn c0078_shift_transfer_from_chest_resets_the_coin_slot_state() {
        let mut app = chest_app(vec![slot(9, 5)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.keys.insert(KeyCode::ShiftLeft);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_FROM_CHEST);
        app.coin_slot.force_slot_state(0, 3, 72, 99);
        app.ui_left_press = true;
        app.handle_chest_clicks();
        assert_eq!(
            chest::chest_slot(&app.world_chests, 0, 0),
            Some(EMPTY_SLOT),
            "the shift-take drained the cell into the empty inventory"
        );
        assert_eq!(
            app.coin_slot.entry_rank(0, 3),
            (0, 0),
            "the cursor-8 arm's ForceSlotState tail (`ItemSlot.cs:782`)"
        );
    }

    /// DW-2.1 — the ctx-3 left-click take carries the chest slot's prefix
    /// into the cursor and back (`PickItemMovementAction` ctx 3 → action 0
    /// through the shared movement; the C# moves whole `Item`s, so the
    /// prefix rides every swap).
    #[test]
    fn test_DW_2_1_prefix_survives_the_left_click_take() {
        let mut app = chest_app(vec![prefixed(48, 7, 3)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(app.mouse_item.prefix, 3, "the take carried the prefix");
        assert_eq!(app.mouse_item.kind, 48);
        assert_eq!(app.mouse_item.count, 7);
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 0), Some(EMPTY_SLOT));
        // Placing it back keeps the prefix in the store.
        app.mouse_pos = CHEST_SLOT_1;
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(
            chest::chest_slot(&app.world_chests, 0, 1),
            Some(prefixed(48, 7, 3))
        );
        assert_eq!(app.mouse_item.count, 0);
    }

    /// DW-2.1 (dirty) — the right-click stack-split's cursor clone carries
    /// the chest slot's prefix (`PickupItemIntoMouse`'s `inv[slot].Clone()`,
    /// `ItemSlot.cs:1699`), and the take gate is CanStack — a different
    /// prefix never splits into the cursor's stack (`ItemSlot.cs:1685`).
    #[test]
    fn test_DW_2_1_stack_split_carries_the_prefix_and_refuses_cross_prefix() {
        let mut app = chest_app(vec![prefixed(9, 3, 2)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.place_down = true;
        app.ui_right_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(app.mouse_item.prefix, 2, "the clone carried the prefix");
        assert_eq!(app.mouse_item.count, 1);
        assert_eq!(
            chest::chest_slot(&app.world_chests, 0, 0),
            Some(prefixed(9, 2, 2))
        );
        // An unprefixed cursor never splits a prefixed chest stack.
        let mut app = chest_app(vec![prefixed(9, 3, 2)]);
        app.mouse_item = slot(9, 5);
        app.mouse_pos = CHEST_SLOT_0;
        app.place_down = true;
        app.ui_right_press = true;
        app.handle_chest_clicks();
        assert_eq!(app.mouse_item.count, 5, "the cross-prefix split refused");
        assert_eq!(
            chest::chest_slot(&app.world_chests, 0, 0),
            Some(prefixed(9, 3, 2))
        );
    }

    /// DW-4.5 — the shift hover evaluation (`GetAlternateClickAction`,
    /// `ItemSlot.cs:601-700`): cursor 8 on a chest cell with inventory room,
    /// 9 on an inventory slot with a placeable stack, −1 without Shift and
    /// −1 when nothing has room. (The override texture draw landed W4-e19 —
    /// `ui::cursor::draw_override`; the state is what the click arms consume.)
    #[test]
    fn dw_4_5_cursor_override_eval_per_hover_and_shift() {
        let mut app = chest_app(vec![slot(9, 5)]);
        app.keys.insert(KeyCode::ShiftLeft);
        app.mouse_pos = CHEST_SLOT_0;
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_FROM_CHEST);
        // An inventory grid slot with a placeable stack → 9.
        app.inventory[5] = slot(9, 10);
        app.mouse_pos = INV_SLOT_5;
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_TO_CHEST);
        // Without Shift the evaluation stays off.
        app.keys.remove(&KeyCode::ShiftLeft);
        app.mouse_pos = CHEST_SLOT_0;
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1);
        // No room anywhere in the inventory → no cursor 8.
        app.keys.insert(KeyCode::ShiftRight);
        for s in app.inventory.iter_mut() {
            *s = slot(3, 9999);
        }
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1);
    }

    /// The cursor-9 shift-click moves the stack into the chest
    /// (`OverrideLeftClick` `ItemSlot.cs:813-850` → `TryPlacingInChest(justCheck:
    /// false)` `:846`) and consumes the press.
    #[test]
    fn shift_click_transfers_inventory_into_the_chest() {
        let mut app = chest_app(vec![slot(9, 5)]);
        app.inventory[5] = slot(9, 10);
        app.mouse_pos = INV_SLOT_5;
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(app.world_chests[0].slots[0], slot(9, 15));
        assert_eq!(app.inventory[5].count, 0);
        assert!(!app.ui_left_press, "the press is consumed");
    }

    /// The cursor-8 shift-click drains a chest cell into the inventory
    /// (`OverrideLeftClick` `ItemSlot.cs:800-812` → `GetItem`): the partial
    /// grid stack soaks what it has room for, the remainder lands on the
    /// reverse-scanned empty slot (49 — the hotbar pass finds none with
    /// everything else full), and nothing stays behind.
    #[test]
    fn shift_click_from_chest_slot_transfers_to_the_inventory() {
        let mut app = chest_app(vec![slot(9, 500)]);
        for s in app.inventory.iter_mut() {
            *s = slot(3, 9999);
        }
        app.inventory[0] = slot(9, 9995); // room for 4
        app.inventory[49] = EMPTY_SLOT; // the reverse pass's first hit
        app.mouse_pos = CHEST_SLOT_0;
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(app.inventory[0].count, 9999);
        assert_eq!(app.inventory[49].kind, 9);
        assert_eq!(app.inventory[49].count, 496);
        assert_eq!(
            chest::chest_slot(&app.world_chests, 0, 0),
            Some(EMPTY_SLOT),
            "the whole stack moved"
        );
    }

    /// The batch-review carry — the open-inventory chest-tile click: the same
    /// chest's right-click toggles closed (`Player.cs:33230-33252`) and the
    /// press is consumed.
    #[test]
    fn re_click_on_the_open_chest_tile_closes_it() {
        let mut app = chest_app(vec![slot(9, 1)]);
        app.world = World::new("t".into(), 120, 120);
        place_tile_chest(&mut app, 20, 10);
        // `LookForTileInteractions` gates the chest arm on
        // `IsInTileInteractionRange(Simple)` (`Player.cs:32257-32265`): the
        // spawned player sits at the old flow spawn, so stand it on the
        // clicked chest's anchor.
        {
            let p = app.player.as_mut().unwrap();
            p.x = 20.0 * 16.0;
            p.y = 10.0 * 16.0;
        }
        app.mouse_pos = tile_click(20, 10);
        app.ui_right_press = true;
        app.place_down = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "the re-click closes (:33236)"
        );
        assert!(!app.ui_right_press, "the press is consumed");
    }

    /// The carry's switch half — a right-click on another chest's tile opens
    /// it in place of the open one (`:33248-33251`, the re-open sound 12).
    #[test]
    fn right_click_on_another_chest_switches_while_open() {
        let mut app = chest_app(vec![]);
        app.world = World::new("t".into(), 120, 120);
        place_tile_chest(&mut app, 20, 10);
        place_tile_chest(&mut app, 40, 10);
        app.world_chests.push(WorldChest {
            tile: (40, 10),
            slots: vec![],
            name: String::new(),
            max_items: crate::chest::DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
        app.player.as_mut().unwrap().chest = 0;
        // `LookForTileInteractions`' reach gate (`Player.cs:32257-32265`,
        // `IsInTileInteractionRange(Simple)`): stand the player on the
        // clicked (40, 10) chest so the open arm is in range.
        {
            let p = app.player.as_mut().unwrap();
            p.x = 40.0 * 16.0;
            p.y = 10.0 * 16.0;
        }
        app.mouse_pos = tile_click(40, 10);
        app.ui_right_press = true;
        app.place_down = true;
        assert!(app.handle_chest_clicks());
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.chest, 1, "the store index of the (40, 10) chest");
        assert_eq!((p.chest_x, p.chest_y), (40, 10));
    }

    /// The inventory grid's left click still moves items through the shared
    /// helper — the extraction's characterization pin (DW-4.5's "inventory
    /// clicks still green" half).
    #[test]
    fn inventory_left_clicks_move_through_the_shared_helper() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.inventory[0] = slot(9, 6);
        app.mouse_pos = Vec2::new(30.0, 30.0); // grid (0, 0)
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item.count, 6);
        assert_eq!(app.inventory[0].count, 0);
    }

    // --- Phase 5: the rename button dispatch -----------------------------

    /// `ChestUI.DrawButton`'s click dispatch (`ChestUI.cs:282-308`): the ID-5
    /// click opens the ctx-2 keyboard (`RenameChest` :827-838 →
    /// `IngameFancyUI.OpenVirtualKeyboard(2)`), the ID-6 click (the editor is
    /// live) cancels it (`RenameChestCancel` :863-869).
    #[test]
    fn dw_5_rename_button_click_routes_to_the_keyboard_and_cancel() {
        let mut app = chest_app(vec![]);
        // A real style-0 chest tile at the open origin, so the prefill
        // decodes the tile default (`IngameFancyUI.cs:103-107`).
        place_tile_chest(&mut app, 2, 2);
        let p = app.player.as_mut().unwrap();
        p.chest_x = 2;
        p.chest_y = 2;
        // The rename button's row anchor (506, invBottom + 40 + 5*26) at the
        // idle scale (the static-ctor 0.0 only precedes the first drawn
        // frame), probed a few px in (the headless font estimate).
        app.chest_button_scales = [ui::chest::BUTTON_SCALE_MIN; ui::chest::BUTTON_COUNT];
        app.mouse_pos = Vec2::new(510.0, 428.0);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks(), "the button took the click");
        assert!(
            app.chest_editing(),
            "the rename keyboard opened (the ChestRename tail session)"
        );
        assert!(
            matches!(
                app.front.as_ref(),
                Some(crate::app::flow::FrontScreen::Keyboard(s))
                    if s.tail == crate::app::flow::KeyboardTail::ChestRename
                        && s.request.context == ui::keyboard::Context::Chest
            ),
            "the session is the chest-rename keyboard"
        );
        assert_eq!(app.chest_edit_text(), "Chest", "the tile default prefills");
        // The cancel button's row (ID 6, y = 454) is only live while editing;
        // the click cancels the editor back into gameplay.
        app.mouse_pos = Vec2::new(510.0, 454.0);
        app.ui_left_press = true;
        assert!(
            app.handle_chest_clicks(),
            "the cancel button took the click"
        );
        assert!(!app.chest_editing(), "the editor closed");
        assert_eq!(app.front, None, "back into gameplay");
        assert!(
            app.world_chests.iter().all(|c| c.name.is_empty()),
            "the cancel never wrote"
        );
    }

    /// The editing-state Save arm (`ChestUI.RenameChest`'s else, `:834-837`):
    /// clicking ID 5 while the editor is live submits the live text.
    #[test]
    fn rename_button_click_submits_while_editing() {
        let mut app = chest_app(vec![]);
        place_tile_chest(&mut app, 2, 2);
        let p = app.player.as_mut().unwrap();
        p.chest_x = 2;
        p.chest_y = 2;
        app.chest_button_scales = [ui::chest::BUTTON_SCALE_MIN; ui::chest::BUTTON_COUNT];
        app.mouse_pos = Vec2::new(510.0, 428.0);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert!(app.chest_editing());
        // Type, then click the Save-labelled button again.
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            s.state.text.clear();
            ui::keyboard::write_str(&mut s.state, "Saved");
        }
        app.mouse_pos = Vec2::new(510.0, 428.0);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert!(!app.chest_editing(), "the Save click submitted");
        assert_eq!(chest::chest_name(&app, 0), "Saved");
    }

    // --- Phase 3 (M3-CHEST-INT): the STORE-2 transfer buttons ------------

    /// A headless app with the inventory open and a piggy bank open
    /// (`Player.chest = -2`, bank index 0) — the M3-STORE-1 dispatch
    /// fixture.
    fn bank_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.player.as_mut().unwrap().chest = -2;
        app
    }

    /// `chest_app` with the open chest's slots materialized to the browsed
    /// 40-slot window (`open_chest`'s resize, Phase-2 decision #8) — the
    /// transfers' free-slot walks need the real window shape.
    fn stocked_chest_app(slots: Vec<ItemSlot>) -> App {
        let mut app = chest_app(slots);
        app.world_chests[0]
            .slots
            .resize(DEFAULT_MAX_ITEMS as usize, EMPTY_SLOT);
        app
    }

    /// The button row at the drawn idle state — the dispatch reads the same
    /// scales the draw pass animates (`ChestUI.ButtonScale`, the static
    /// ctor's 0.0 decays to `buttonScaleMinimum` after one frame).
    fn ready_buttons(app: &mut App) {
        app.chest_button_scales = [ui::chest::BUTTON_SCALE_MIN; ui::chest::BUTTON_COUNT];
    }

    /// DW-3.1 — LootAll on a world chest drains it into the player: the
    /// coins ride the coin rows first (`Player.GetItem`'s isACoin arm,
    /// `Player.cs:39719-39789`, `:39729-39733`), the overflow stays in the
    /// chest because the port's `void_vault_enabled` gates `CanGoIntoVault`.
    /// A world chest (`player.chest > -1`) takes
    /// `GetItemSettings.LootAllFromChest` (`CanGoIntoVoidVault = true`,
    /// `GetItemSettings.cs:11`, `ChestUI.cs:392`); `LootAllFromBank` (the
    /// default, `CanGoIntoVoidVault = false`) is only for the banks
    /// (`chest < 0`).
    #[test]
    fn test_DW_3_1_loot_all_drains_a_world_chest_coins_first_and_keeps_overflow() {
        let mut app = stocked_chest_app(vec![slot(9, 5), slot(71, 50), slot(3, 500)]);
        for s in app.inventory.iter_mut() {
            *s = slot(3, 9999); // stone everywhere: the wood/stone overflow
        }
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 300.0); // the Loot All row (id 0)
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks(), "the button took the click");
        assert!(!app.ui_left_press, "the press is consumed");
        assert_eq!(
            app.mouse_item.count, 0,
            "the slot handler never saw the click"
        );
        assert_eq!(
            app.equip.coins[3].count, 50,
            "the coins ride the coin rows first (row 53, the descending empty fill)"
        );
        assert_eq!(
            app.world_chests[0].slots[1].count, 0,
            "the coin slot drained"
        );
        assert_eq!(
            app.world_chests[0].slots[0].count, 5,
            "the wood overflow stayed in the chest"
        );
        assert_eq!(
            app.world_chests[0].slots[2].count, 500,
            "the stone overflow stayed in the chest"
        );
    }

    /// S1-H-8 — the Sort button (id 4) runs `ItemSorting.SortChest`
    /// (`ChestUI.cs:299-301`) over the open world chest: the layer engine
    /// reorders the slots so the `Weapons - Melee` sword sorts before the
    /// `Last - Tiles (Common)` block, compacting into the low slots.
    #[test]
    fn s1_h_8_sort_button_reorders_the_world_chest() {
        let mut app = stocked_chest_app(vec![slot(2, 10), slot(24, 1)]);
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 404.0); // the Sort row (id 4)
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks(), "the Sort button took the click");
        assert!(!app.ui_left_press, "the press is consumed");
        assert_eq!(
            app.world_chests[0].slots[0].kind, 24,
            "the melee weapon sorts before the dirt block"
        );
        assert_eq!(app.world_chests[0].slots[1].kind, 2);
    }

    /// DW-3.1 — with the void vault enabled (`IsVoidVaultEnabled`,
    /// `Player.cs:3887-3896`) the overflow fills the vault first
    /// (`GetItem`'s per-item last resort, `Player.cs:39784-39787`).
    #[test]
    fn test_DW_3_1_loot_all_overflow_fills_the_void_vault_when_enabled() {
        let mut app = stocked_chest_app(vec![slot(9, 5), slot(71, 50), slot(3, 500)]);
        for s in app.inventory.iter_mut() {
            *s = slot(3, 9999);
        }
        {
            let p = app.player.as_mut().unwrap();
            p.void_vault_enabled = true;
        }
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 300.0);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(
            app.equip.coins[3].count, 50,
            "the coins still ride the rows (row 53, the descending empty fill)"
        );
        assert!(
            app.world_chests[0].slots.iter().all(|s| s.count == 0),
            "the vault took the whole overflow"
        );
        let vault = &app.player.as_ref().unwrap().banks[3];
        assert_eq!(vault[0].kind, 9);
        assert_eq!(vault[0].count, 5, "the wood overflowed into the vault");
        assert_eq!(vault[1].kind, 3);
        assert_eq!(vault[1].count, 500, "the stone overflowed into the vault");
    }

    /// DW-3.2 — DepositAll on a world chest = MoveCoins + the rows 49..=10
    /// descending scan, the favorited rows stay, the leftovers park in the
    /// first empty slot (`ChestUI.cs:536-655`). A coin-less chest is the
    /// `:1044-1047` MoveCoins no-op — the coin rows stay put and the grid
    /// stacks park as plain stacks; with a coin in the chest the pre-pass
    /// consolidates into it.
    #[test]
    fn test_DW_3_2_deposit_all_moves_coins_then_pours_rows_descending() {
        let mut app = stocked_chest_app(vec![slot(9, 500)]);
        app.inventory[0] = slot(9, 50); // the hotbar: untouched
        app.inventory[20] = slot(9, 200); // merges 500 -> 700
        app.inventory[22] = slot(71, 100); // a grid coin stack
        app.inventory[25] = slot(3, 100); // favorited: stays
        app.inventory[30] = slot(41, 1); // a non-merge kind: the first empty slot
        app.favorite_slots.push(25);
        app.equip.coins[0] = slot(71, 60); // the coin rows
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 326.0); // the Deposit All row (id 1)
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        let chest = &app.world_chests[0].slots;
        assert_eq!(chest[0].count, 700, "the wood merged");
        assert!(
            !chest.iter().any(|s| s.kind == 72),
            "no consolidation into a coin-less chest (`:1044-1047`)"
        );
        assert!(
            chest.iter().any(|s| s.kind == 71 && s.count == 100),
            "the grid coin stack parked as a plain stack"
        );
        assert!(
            chest.iter().any(|s| s.kind == 41 && s.count == 1),
            "the leftover parked in the first empty slot"
        );
        assert_eq!(app.inventory[25].count, 100, "the favorited row stayed");
        assert_eq!(app.inventory[0].count, 50, "the hotbar untouched");
        assert_eq!(app.inventory[20].count, 0);
        assert_eq!(app.inventory[22].count, 0, "the grid stack deposited");
        assert_eq!(app.inventory[30].count, 0);
        assert_eq!(app.equip.coins[0].count, 60, "the coin rows untouched");
        // The pre-pass with a coin in the chest: 40 + 35 + 5 = 80 copper
        // consolidates into the chest's coin slot (no carry at 80).
        let mut app = stocked_chest_app(vec![slot(71, 40)]);
        app.inventory[20] = slot(71, 35);
        app.inventory[30] = slot(71, 5);
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 326.0);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(
            app.world_chests[0].slots[0].kind, 71,
            "the pre-pass consolidated into the chest's coin slot"
        );
        assert_eq!(app.world_chests[0].slots[0].count, 80);
        assert_eq!(app.inventory[20].count, 0);
        assert_eq!(app.inventory[30].count, 0);
        // The descending order: one free slot — row 40 scans before row 20
        // (`ChestUI.cs:559`'s `for num = 49; num >= 10; num--`).
        let mut slots = vec![slot(3, 9999); DEFAULT_MAX_ITEMS as usize - 1];
        slots.push(EMPTY_SLOT);
        let mut app = stocked_chest_app(slots);
        app.inventory[20] = slot(41, 1); // Flaming Arrow (41): scanned last
        app.inventory[40] = slot(43, 5); // Suspicious Looking Eye (43): scanned first
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 326.0);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(
            app.world_chests[0].slots[DEFAULT_MAX_ITEMS as usize - 1].kind,
            43,
            "row 40 won the free slot"
        );
        assert_eq!(app.inventory[20].count, 1, "row 20 found no free slot");
    }

    /// DW-3.3 — QuickStack on a world chest performs NO MoveCoins and only
    /// merges types the chest already holds (`ChestUI.cs:657-821` — the
    /// MoveCoins arms :666-681 cover the bank kinds only).
    #[test]
    fn test_DW_3_3_quick_stack_world_merges_only_held_types_without_move_coins() {
        let mut app = stocked_chest_app(vec![slot(9, 100)]);
        app.inventory[20] = slot(9, 150); // wood merges (the chest holds wood)
        app.inventory[21] = slot(3, 40); // stone: the chest holds none — stays
        app.inventory[22] = slot(71, 200); // grid coins: no MoveCoins — stay
        app.equip.coins[0] = slot(71, 5);
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 352.0); // the Quick Stack row (id 2)
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        let chest = &app.world_chests[0].slots;
        assert_eq!(chest[0].count, 250, "the wood merged");
        assert_eq!(app.inventory[21].count, 40, "only held types merge");
        assert_eq!(app.inventory[22].count, 200, "no MoveCoins ran");
        assert_eq!(app.equip.coins[0].count, 5, "the coin rows untouched");
        assert!(
            !chest.iter().any(|s| s.kind == 71 || s.kind == 72),
            "no coin consolidation into the chest"
        );
    }

    /// DW-3.3 — the bank regression: the bank QuickStack keeps its MoveCoins
    /// pre-pass (`ChestUI.cs:666-681`) — with a coin in the bank it pulls the
    /// player's coins and consolidates into the bank's coin slot; with a
    /// coin-less bank it is the `:1044-1047` no-op and nothing moves.
    #[test]
    fn test_DW_3_3_quick_stack_bank_keeps_the_move_coins_pre_pass() {
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = slot(9, 100);
        app.player.as_mut().unwrap().banks[0][1] = slot(71, 10); // the seed coin
        app.inventory[20] = slot(9, 150); // merges into the wood target
        app.inventory[22] = slot(71, 85); // MoveCoins pulls the grid coins
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 358.0); // the bank's Quick Stack row (id 2)
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        let bank = &app.player.as_ref().unwrap().banks[0];
        assert_eq!(bank[0].count, 250, "the wood merged");
        assert_eq!(bank[1].kind, 71);
        assert_eq!(
            bank[1].count, 95,
            "the pre-pass consolidated 10 + 85 copper (no carry at 95)"
        );
        assert_eq!(bank[2].count, 0);
        assert_eq!(app.inventory[20].count, 0);
        assert_eq!(app.inventory[22].count, 0, "the grid coins drained");
        // The coin-less bank: the pre-pass is the `:1044-1047` no-op — the
        // player's coins stay put.
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = slot(9, 100);
        app.inventory[20] = slot(9, 150);
        app.inventory[22] = slot(71, 200);
        app.equip.coins[0] = slot(71, 5);
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 358.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        let bank = &app.player.as_ref().unwrap().banks[0];
        assert_eq!(bank[0].count, 250, "the wood merged");
        assert_eq!(bank[1].count, 0, "the bank took no coins");
        assert_eq!(
            app.inventory[22].count, 200,
            "no consolidation into a coin-less bank"
        );
        assert_eq!(app.equip.coins[0].count, 5, "the coin rows untouched");
    }

    /// DW-3.4 — Restock from a world chest fills unprefixed demanded stacks
    /// only (`ChestUI.cs:867-991`); prefixed chest stacks never move
    /// (:917's `prefix != 0` gate).
    #[test]
    fn test_DW_3_4_restock_fills_unprefixed_demanded_stacks_only() {
        let mut app = stocked_chest_app(vec![prefixed(9, 10, 2), slot(9, 30), slot(40, 20)]);
        app.inventory[20] = slot(9, 50); // partial wood: the demand
        app.inventory[21] = slot(40, 10); // partial arrows: the demand
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 378.0); // the Restock row (id 3)
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(
            app.inventory[20].count, 80,
            "the unprefixed supply filled it"
        );
        assert_eq!(app.inventory[21].count, 30);
        assert_eq!(
            app.world_chests[0].slots[0],
            prefixed(9, 10, 2),
            "the prefixed stack never moves"
        );
        assert_eq!(app.world_chests[0].slots[1].count, 0);
        assert_eq!(app.world_chests[0].slots[2].count, 0);
    }

    /// DW-3.5 — the button hit region swallows the click before
    /// `chest_slot_click` sees it (`ChestUI.DrawButtons` runs before
    /// `DrawSlots`): the transfer runs, the press is consumed and the cursor
    /// never picked the slot up.
    #[test]
    fn test_DW_3_5_button_hit_consumes_the_press_before_the_slot_grid() {
        let mut app = stocked_chest_app(vec![slot(40, 20)]);
        app.inventory[21] = slot(40, 10); // partial arrows: the demand
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 378.0); // the Restock row (id 3)
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks(), "the button took the click");
        assert!(!app.ui_left_press, "the press is consumed");
        assert_eq!(app.mouse_item.count, 0, "the slot handler never ran");
        assert_eq!(app.inventory[21].count, 30, "the transfer ran instead");
        assert_eq!(app.world_chests[0].slots[0].count, 0);
    }

    /// DW-3.5 — a bank value never dispatches the chest panel's row (the
    /// two-panel ownership): the click falls through unconsumed and the bank
    /// keeps its contents.
    #[test]
    fn test_DW_3_5_bank_values_dispatch_no_chest_panel_row() {
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = slot(9, 100);
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 300.0); // the chest panel's Loot All row
        app.ui_left_press = true;
        assert!(
            !app.handle_chest_clicks(),
            "the chest panel's dispatch is bank-hidden"
        );
        assert!(
            app.ui_left_press,
            "the press fell through to the bank panel"
        );
        assert_eq!(
            app.player.as_ref().unwrap().banks[0][0].count,
            100,
            "the bank untouched by the chest row"
        );
    }

    /// W4-g21 batch 3 hosts 62/63/64 — the quick-stack-all / sort buttons
    /// (`Main.cs:42939-42986`): the left press runs the engine + sound 12, the
    /// quick-stack right press cycles the mode + sound 10. The buttons ride
    /// `chest == -1 && npcShop == 0`, so the test closes the container first.
    #[test]
    fn w4_g21_quick_stack_and_sort_buttons_fire_their_engines_and_cues() {
        // A closed-container app with one in-range world chest holding wood.
        let mut app = inv_app();
        app.world_chests.push(WorldChest {
            tile: (20, 10),
            slots: vec![slot(9, 9900), EMPTY_SLOT],
            name: String::new(),
            max_items: crate::chest::DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
        // Put the player next to the chest so it is in range.
        if let Some(p) = app.player.as_mut() {
            p.x = 20.0 * 16.0;
            p.y = 10.0 * 16.0;
        }
        // A real world chest sits on a chest tile: `Chest.IsLocked` treats a
        // missing tile as locked (`Chest.cs:301-306`), so the fixture grows
        // the headless 8x8 world and plants the 2x2 chest tile before the
        // quick-stack walk.
        app.world = tr_core::World::new("qsg21".into(), 260, 200);
        place_tile_chest(&mut app, 20, 10);
        app.inventory[10] = slot(9, 50); // storage wood
        // The quick-stack button's left press (498, 244).
        app.mouse_pos = Vec2::new(505.0, 250.0);
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.world_chests[0].slots[0].count, 9950, "the wood quick-stacked");
        assert!(app.inventory[10].count == 0, "the source drained");
        assert_eq!(app.audio.played_count(), before + 1, "`PlaySound(12)` (`:42946`)");
        // The quick-stack button's right press cycles the mode + sound 10.
        app.mouse_pos = Vec2::new(505.0, 250.0);
        let before = app.audio.played_count();
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.settings.stack_to_chests_mode, 1, "the mode cycled");
        assert_eq!(app.audio.played_count(), before + 1, "`PlaySound(10)` (`:42952`)");
        // The sort button's left press (534, 244) runs SortInventory + sound 12.
        // Seed the storage rows in reverse name order: `Last - Tiles (Common),
        // Walls` sorts by item name (`ItemSorting.cs:1078-1095`), so "Dirt
        // Block" (2) must land ahead of "Wood" (9) and both compact into the
        // first storage rows (10, 11).
        app.inventory[11] = slot(9, 20);
        app.inventory[12] = slot(2, 30);
        app.mouse_pos = Vec2::new(540.0, 250.0);
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.audio.played_count(), before + 1, "`PlaySound(12)` (`:42985`)");
        assert_eq!(app.inventory[10].kind, 2, "the Dirt Block sorted first");
        assert_eq!(app.inventory[10].count, 30);
        assert_eq!(app.inventory[11].kind, 9, "the Wood followed it");
        assert_eq!(app.inventory[11].count, 20);
        assert_eq!(app.inventory[12], EMPTY_SLOT, "the old tail slot was cleared");
    }

    /// c0815/c0816/c0817 — Quick Stack All must skip a favourited Void Vault
    /// (`bank4`) stack: C# `AddQuickStackableItems` reads the vault item's own
    /// `favorited` flag (`QuickStacking.cs:397`), which lives in
    /// `Player.vault_favorites`, not `App.favorite_slots`.
    #[test]
    fn quick_stack_all_keeps_favorited_void_vault_stacks() {
        let mut app = inv_app();
        app.world_chests.push(WorldChest {
            tile: (20, 10),
            // A non-empty chest is the quick-stack destination: C#
            // `Transfer` skips an empty chest (`QuickStacking.cs:415`), so
            // seed one partial wood stack for the vault row to merge into.
            slots: vec![slot(9, 5), EMPTY_SLOT],
            name: String::new(),
            max_items: crate::chest::DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
        app.inventory[0] = slot(4131, 1); // Void Bag (uses the vault)
        if let Some(p) = app.player.as_mut() {
            p.x = 20.0 * 16.0;
            p.y = 10.0 * 16.0;
            p.void_vault_enabled = true;
            p.banks[3][0] = slot(9, 40); // starred wood stays
            p.vault_favorites[0] = true;
            p.banks[3][1] = slot(9, 30); // unstarred wood packs
        }
        app.world = tr_core::World::new("qsg21".into(), 260, 200);
        place_tile_chest(&mut app, 20, 10);
        app.mouse_pos = Vec2::new(505.0, 250.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.banks[3][0], slot(9, 40), "the starred vault stack stayed");
        assert_eq!(p.banks[3][1], EMPTY_SLOT, "the unstarred vault stack packed");
        assert_eq!(
            app.world_chests[0].slots[0],
            slot(9, 35),
            "the chest stack took the unstarred vault wood"
        );
    }

    /// F033/a13-064 — `Main.cs:42939`/`:42976` gate the Quick Stack All and
    /// Sort Inventory buttons on `!LocalPlayerHasPendingInventoryActions()`
    /// only; its body (`Main.cs:43731-43738`) reads `FakeCursorItem` (the
    /// GAMEPAD cursor, not `Main.mouseItem`) and `CraftingRequests`, so a
    /// stack held on the mouse cursor must NOT block either button.
    #[test]
    fn holding_a_cursor_item_does_not_block_quick_stack_or_sort() {
        let mut app = inv_app();
        app.world_chests.push(WorldChest {
            tile: (20, 10),
            slots: vec![slot(9, 9900), EMPTY_SLOT],
            name: String::new(),
            max_items: crate::chest::DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
        if let Some(p) = app.player.as_mut() {
            p.x = 20.0 * 16.0;
            p.y = 10.0 * 16.0;
        }
        app.world = tr_core::World::new("qsg21".into(), 260, 200);
        place_tile_chest(&mut app, 20, 10);
        app.inventory[10] = slot(9, 50);
        app.mouse_item = slot(3, 7); // a stack held on the mouse cursor
        // Quick Stack All (498, 244) still runs and plays sound 12.
        app.mouse_pos = Vec2::new(505.0, 250.0);
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.world_chests[0].slots[0].count, 9950,
            "QuickStackAllChests ran with a held cursor item"
        );
        assert_eq!(app.inventory[10].count, 0, "the wood quick-stacked");
        assert_eq!(app.audio.played_count(), before + 1, "the 12 cue fired");
        // Sort Inventory (534, 244) still runs and plays sound 12.
        app.inventory[11] = slot(2, 30);
        app.inventory[12] = slot(9, 20);
        app.mouse_pos = Vec2::new(540.0, 250.0);
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.audio.played_count(), before + 1, "the sort 12 cue fired");
        assert_eq!(app.mouse_item, slot(3, 7), "the cursor stack is untouched");
        // The gate that DOES apply is the pending-action one: an armed
        // `FakeCursorItem` (banner claim) blocks the button and its cue.
        let chest_before = app.world_chests[0].slots[0].count;
        app.fake_cursor.add(99, 1, 0);
        app.mouse_pos = Vec2::new(505.0, 250.0);
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.world_chests[0].slots[0].count, chest_before,
            "the armed fake cursor blocks Quick Stack"
        );
        assert_eq!(app.audio.played_count(), before, "no 12 cue while blocked");
    }

    /// DW-3.6 — the bank DepositAll call site gains the MoveCoins pre-pass
    /// per `ChestUI.cs:541-557` (it runs for every container kind): with a
    /// coin in the bank the scattered coins consolidate into the bank on
    /// deposit; with a coin-less bank the pre-pass is the `:1044-1047`
    /// no-op — the grid stacks park as plain stacks (:559-655) and the coin
    /// rows stay put.
    #[test]
    fn test_DW_3_6_bank_deposit_all_consolidates_coins_into_the_bank() {
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = slot(71, 40); // the seed coin
        app.inventory[20] = slot(71, 35);
        app.inventory[30] = slot(71, 5);
        // The idle button row: the hit width is `MeasureString(text).X * num`
        // at the live `ChestUI.ButtonScale` (`ChestUI.cs:231`), which rests at
        // `buttonScaleMinimum` after the first frame — the same state
        // `ready_buttons` arms for the chest panel.
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 332.0); // the bank's Deposit All row (id 1)
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        let bank = &app.player.as_ref().unwrap().banks[0];
        assert_eq!(bank[0].kind, 71);
        assert_eq!(
            bank[0].count, 80,
            "the pre-pass consolidated 40 + 35 + 5 (no carry at 80)"
        );
        assert_eq!(app.inventory[20].count, 0);
        assert_eq!(app.inventory[30].count, 0);
        // The coin-less bank: no consolidation — the grid stacks park as
        // plain stacks (row 30 scans first, row 20 merges into it) and the
        // coin rows stay untouched.
        let mut app = bank_app();
        app.inventory[20] = slot(71, 35);
        app.inventory[30] = slot(71, 5);
        app.equip.coins[0] = slot(71, 60);
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 332.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        let bank = &app.player.as_ref().unwrap().banks[0];
        assert_eq!(bank[0].kind, 71, "the grid stacks parked as plain stacks");
        assert_eq!(bank[0].count, 40, "5 parked first, then 35 merged in");
        assert_eq!(app.equip.coins[0].count, 60, "the coin rows untouched");
        assert_eq!(app.inventory[20].count, 0);
        assert_eq!(app.inventory[30].count, 0);
    }

    /// Dirty — an empty chest's LootAll is a no-op (the drain loop sees only
    /// air slots).
    #[test]
    fn loot_all_empty_chest_is_a_noop() {
        let mut app = stocked_chest_app(vec![]);
        app.inventory[20] = slot(9, 10);
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 300.0);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert!(
            app.world_chests[0].slots.iter().all(|s| s.count == 0),
            "the empty chest stays empty"
        );
        assert_eq!(app.inventory[20].count, 10, "the inventory untouched");
    }

    /// Dirty — a chest holding only coin types merges nothing on QuickStack
    /// (the coin exclusion rides the target side, `ChestUI.cs:699-710`), and
    /// no MoveCoins runs for a world chest.
    #[test]
    fn quick_stack_with_a_chest_holding_only_coins_merges_nothing() {
        let mut app = stocked_chest_app(vec![slot(71, 30)]);
        app.inventory[20] = slot(9, 50);
        app.equip.coins[0] = slot(71, 5);
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 352.0);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(
            app.world_chests[0].slots[0],
            slot(71, 30),
            "the chest's coin stack is not a target"
        );
        assert_eq!(app.inventory[20].count, 50, "nothing merged");
        assert_eq!(app.equip.coins[0].count, 5, "no MoveCoins ran");
    }

    // ------------------------------------------------------------------
    // M3-CHEST-INT phase 4 — STORE-3: the favorite toggle + the trash swap.
    // ------------------------------------------------------------------

    /// Inside the trash slot's cell — `Main.cs:43482-43486`
    /// (`DrawTrashItemSlot`'s `448 + 0, 258 + 0`) at scale 0.85
    /// (`ui::inventory::trash_slot_at`).
    const TRASH_CELL: Vec2 = Vec2::new(470.0, 280.0);

    /// A plain open-inventory app with no container open (the favorite/trash
    /// surfaces; the player exists so the open-container reads are live).
    fn inv_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app
    }

    /// K10-6 review P1-a: at an applied `Main.UIScale > 1` the HUD pointer
    /// is `physical / scale`, so the hit tests follow the drawn (logical)
    /// grid instead of the raw backbuffer pixels. The headless `screen_size`
    /// fallback is 1280x720 (`world_sim/camera.rs`), so `applied_ui_scale`
    /// clamps the slider to 1.2 (the same clamp `settings::ui_scale_max`
    /// applies at 1920x1080 for S=1.8).
    #[test]
    fn the_hud_hit_tests_follow_the_scaled_pointer() {
        let mut app = inv_app();
        app.settings.ui_scale = app.settings.ui_scale.max(1.5);
        let scale = app.hud_ui_scale();
        assert!(
            scale > 1.0,
            "the headless screen must clamp to an applied scale above 1"
        );
        let logical = Vec2::new(60.0, 30.0);
        app.mouse_pos = logical * scale;
        let mapped = app.hud_pointer();
        // `SetZoom_Scaled` assigns through an `(int)` cast: `MouseX =
        // (int)((float)MouseInfo.X * RawMouseScale.X)` /
        // `MouseY = ...` (`PlayerInput.cs:1426-1427`), then
        // `Main.mouseX = (int)((float)_originalMouseX * scale)` with
        // `scale = 1f / Main.UIScale` (`PlayerInput.cs:2537-2539`, `:2579-2586`)
        // — truncate the scaled cursor first, then multiply by the
        // reciprocal (`trunc * (1 / scale)`, not `mouse / scale`).
        let inv = 1.0 / scale;
        let expect = Vec2::new(
            (app.mouse_pos.x.trunc() * inv) as i32 as f32,
            (app.mouse_pos.y.trunc() * inv) as i32 as f32,
        );
        assert_eq!(
            mapped, expect,
            "hud_pointer must invert the physical pointer ({mapped:?})"
        );
        assert!(mapped.y <= logical.y && mapped.y >= logical.y - 1.0);
        // (60, 30) is the right edge of inventory slot 0; at scale > 1 the raw
        // physical point falls into slot 1, so this witnesses the conversion
        // rather than only the default 1:1 identity.
        assert_eq!(app.slot_at_mouse(), Some(0));
        assert_ne!(
            slot_at_mouse_fields(app.mouse_pos, true, &app.hotbar_scales, false),
            Some(0),
            "the raw physical pointer must not hit slot 0"
        );
        let (pw, ph) = app.screen_size();
        let (sw, sh) = app.hud_screen_size();
        // `SetZoom_Scaled` multiplies by the f32 reciprocal (`1f / UIScale`),
        // not a division (`PlayerInput.cs:2539`, `:2579-2586`).
        assert_eq!(sw, (pw * inv) as i32 as f32);
        assert_eq!(sh, (ph * inv) as i32 as f32);
        // The 1920x1080 @ UIScale 1.2 case where the two formulas diverge by
        // one pixel in f32: C# lands on 1600x900, a division on 1599x899.
        assert_eq!(
            App::hud_scaled_screen(1920.0, 1080.0, 1.2),
            (1600.0, 900.0),
            "1920x1080 at UIScale 1.2 truncates to 1600x900"
        );
    }

    /// Confirm P1 witness: the Settings button's per-frame layout (the same
    /// `refresh_button` the draw/hit read) must use the logical interface
    /// screen. `Main.cs:46717-46748` (`RefreshSettingsButtonStatus`) and
    /// `:46750-46765` (`DrawInterface_29_SettingsButton`) run under
    /// `SetZoom_UI`; at S>1 the
    /// physical layout sits a different place and misses the logical pointer.
    #[test]
    fn the_settings_button_layout_and_hit_use_the_logical_screen() {
        let mut app = inv_app();
        app.settings.ui_scale = app.settings.ui_scale.max(1.5);
        let scale = app.hud_ui_scale();
        assert!(scale > 1.0);
        let (lw, lh) = app.hud_screen_size();
        let (pw, ph) = app.screen_size();
        let measure = (120.0, 34.0, 1.0);
        let logical = crate::ui::ingame_options::button_layout(
            Vec2::new(lw, lh),
            0.0,
            false,
            false,
            0,
            false,
            measure,
        );
        let physical = crate::ui::ingame_options::button_layout(
            Vec2::new(pw, ph),
            0.0,
            false,
            false,
            0,
            false,
            measure,
        );
        assert_ne!(logical.pos, physical.pos);
        app.mouse_pos = Vec2::new(logical.pos[0], logical.pos[1]) * scale;
        assert!(logical.hit(app.hud_pointer()), "the logical layout hits");
        assert!(
            !physical.hit(app.hud_pointer()),
            "the physical layout would miss"
        );
        // Drive the real per-frame refresh `frame.rs` runs (`Main.cs:46717-46765`,
        // hit test `:46821`): it must lay the button out on the logical screen
        // and latch the hover for the logical pointer, while the raw physical
        // pointer misses. The probe sits 5 px above the centre (inside the
        // `posY - h/2 .. posY + h/2 - 10` hit box for any label height > 10,
        // `Main.cs:45589` / `:46821`).
        let on_button = Vec2::new(logical.pos[0], logical.pos[1] - 5.0);
        app.mouse_pos = on_button * scale;
        app.frame_draw_side_state();
        assert_eq!(
            app.ingame_options.button_layout.pos, logical.pos,
            "the frame refresh positions the button on the logical screen"
        );
        assert!(
            app.ingame_options.button_mouse_over,
            "the logical pointer latches the hover through the frame path"
        );
        app.mouse_pos = on_button;
        app.frame_draw_side_state();
        assert!(
            !app.ingame_options.button_mouse_over,
            "the raw physical pointer misses the logical layout"
        );
    }

    /// W4-d85 row 7 — `UIDebugCommandItem.LeftClick` (`:106-112`): the row
    /// click closes the overlay, opens the chat with `"/name "` and appends
    /// the yellow "Chat has been set to" notice.
    #[test]
    fn w4_d85_a_command_row_click_seeds_the_chat() {
        let mut app = inv_app();
        app.debug_commands_open = true;
        // The headless screen is 1280x720: container = (240, 220, 800, 500),
        // panel inner (252, 232, 776, 366), list y 292, row 0 at 292..322.
        app.mouse_pos = Vec2::new(400.0, 300.0);
        app.ui_left_press = true;
        app.handle_debug_commands_clicks();
        assert!(!app.debug_commands_open, "IngameFancyUI.Close ran");
        assert!(app.chat.open, "Main.drawingPlayerChat = true");
        assert_eq!(app.chat.text, "/= ", "the first sorted row is `=`");
        assert_eq!(app.chat.messages[0].text, "Chat has been set to \"/= \"");
        assert_eq!(app.chat.messages[0].color, [255, 255, 0]);
        assert!(!app.ui_left_press, "the press was consumed");
    }

    /// W4-d85 row 8 — `UIDebugLoadoutItem.LeftClick` (`:149-154`): the row
    /// click closes, applies the loadout to the player and appends the
    /// Command-color notice.
    #[test]
    fn w4_d85_a_loadout_row_click_applies_and_notices() {
        let mut app = inv_app();
        let loadout = crate::loadout::deserialize(
            r#"{ "Life": 250, "LifeMax": 400, "Mana": 60, "ManaMax": 100,
                 "Items_Inventory": [ { "Index": 1, "Type": "CopperShortsword", "Stack": 1 } ] }"#,
        )
        .unwrap();
        app.debug_loadouts = vec![ui::debug_loadouts::LoadoutEntry {
            name: "BossTest".into(),
            loadout,
        }];
        app.debug_loadouts_open = true;
        // Row 0 at 1280x720: y 292..362.
        app.mouse_pos = Vec2::new(400.0, 300.0);
        app.ui_left_press = true;
        app.handle_debug_loadouts_clicks();
        assert!(!app.debug_loadouts_open);
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.hp, p.max_hp, p.mana, p.mana_max), (250, 400, 60, 100));
        assert_eq!(app.inventory[1].kind, crate::loadout::item_id_for_name("CopperShortsword").unwrap());
        assert_eq!(app.chat.messages[0].text, "Loadout BossTest set!");
        assert_eq!(app.chat.messages[0].color, crate::chat::COLOR_COMMAND);
    }

    /// W4-d85 row 8 — `_lastSearch` is static (`UIDebugLoadoutsList.cs:20`):
    /// it survives the close and re-seeds the next open (`:85`).
    #[test]
    fn w4_d85_the_loadouts_last_search_survives_the_close() {
        let mut app = inv_app();
        app.debug_loadouts_open = true;
        app.set_debug_loadouts_search("boss".into());
        app.close_debug_loadouts();
        assert!(app.debug_loadouts_search.is_empty(), "the bar clears");
        assert_eq!(app.debug_loadouts_last_search, "boss", "the static survives");
        app.open_debug_loadouts();
        assert_eq!(app.debug_loadouts_search, "boss", "the ctor re-seeds it");
    }

    /// W4-d85 row 7 — the Back panel closes and resets the overlay state
    /// (`GoBackClick` → `IngameFancyUI.Close`; a fresh ctor rebuilds).
    #[test]
    fn w4_d85_the_back_panel_closes_and_resets() {
        let mut app = inv_app();
        app.debug_commands_open = true;
        app.debug_commands_search = "snap".into();
        app.debug_commands_scroll = 100.0;
        // Back at 1280x720: y = 220 + 500 - 45 - 50 = 625..675, x 445..835.
        app.mouse_pos = Vec2::new(640.0, 650.0);
        app.ui_left_press = true;
        app.handle_debug_commands_clicks();
        assert!(!app.debug_commands_open);
        assert!(app.debug_commands_search.is_empty());
        assert_eq!(app.debug_commands_scroll, 0.0);
    }

    /// F452/c0056 — `HasContents` is `!string.IsNullOrWhiteSpace`
    /// (`UISearchBar.cs:23`): the cancel button on a whitespace-only query
    /// plays only sound 12 (`UIWrappedSearchBar.cs:154-164`) and leaves the
    /// text in place (`SetContents` is not called).
    #[test]
    fn search_cancel_treats_whitespace_only_text_as_empty() {
        // Debug commands overlay (`UIDebugCommandsList`).
        let mut app = inv_app();
        app.debug_commands_open = true;
        app.debug_commands_search = "   ".into();
        let (sw, sh) = app.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let ui_scale = app.hud_ui_scale();
        let container = ui::debug_commands::container_rect(screen);
        let panel = ui::debug_commands::panel_rect(&container);
        let search = ui::debug_commands::search_rect(&panel);
        // The 24x24 cancel cross sits at the box's right edge (`right-26..-2`).
        let cancel = Vec2::new(search[0] + search[2] - 14.0, search[1] + 12.0);
        let rows = ui::debug_commands::visible_commands(&app.debug_commands_search);
        assert_eq!(
            ui::debug_commands::click_at(screen, cancel, 0.0, &rows),
            ui::debug_commands::Click::SearchCancel,
            "the probe lands on the cancel cross"
        );
        app.mouse_pos = cancel * ui_scale;
        app.ui_left_press = true;
        let before = app.audio.played_count();
        app.handle_debug_commands_clicks();
        assert_eq!(
            app.debug_commands_search, "   ",
            "whitespace is `HasContents == false`: the text stays"
        );
        assert_eq!(app.audio.played_count(), before + 1, "one sound 12 tick");
        // A real query still clears (`HasContents` true).
        app.debug_commands_search = "snap".into();
        app.ui_left_press = true;
        let before = app.audio.played_count();
        app.handle_debug_commands_clicks();
        assert!(app.debug_commands_search.is_empty(), "real contents clear");
        assert_eq!(app.audio.played_count(), before + 1);

        // Debug loadouts overlay (`UIDebugLoadoutsList`).
        let mut app = inv_app();
        app.debug_loadouts_open = true;
        // Seed through the change event (`UISearchBar.SetContents` ->
        // `OnContentsChanged`, `UIDebugLoadoutsList.cs:88-94`), which latches
        // `_lastSearch = "   "`; a direct field write would pin an unreachable
        // `_lastSearch == ""` state.
        app.set_debug_loadouts_search("   ".into());
        let (sw, sh) = app.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let ui_scale = app.hud_ui_scale();
        let container = ui::debug_loadouts::container_rect(screen);
        let panel = ui::debug_loadouts::panel_rect(&container);
        let search = ui::debug_loadouts::search_rect(&panel);
        let cancel = Vec2::new(search[0] + search[2] - 14.0, search[1] + 12.0);
        app.mouse_pos = cancel * ui_scale;
        app.ui_left_press = true;
        let before = app.audio.played_count();
        app.handle_debug_loadouts_clicks();
        assert_eq!(app.debug_loadouts_search, "   ", "whitespace stays");
        assert_eq!(
            app.debug_loadouts_last_search, "   ",
            "the whitespace query already latched `_lastSearch`; the cancel is a `HasContents == false` no-op"
        );
        assert_eq!(app.audio.played_count(), before + 1, "one sound 12 tick");
    }

    /// F452/c0058 — `DebugMessage` takes `Arguments = message.Substring(num
    /// + 1)` without trimming (`DebugMessage.cs:44-47`): `/loadout  name`
    /// passes `" name"` (the leading space is part of the file name).
    #[test]
    fn chat_command_arguments_keep_whitespace() {
        assert_eq!(chat_command_arguments("loadout  name"), " name");
        assert_eq!(chat_command_arguments("loadout name "), "name ");
        assert_eq!(
            chat_command_arguments("loadout  "),
            " ",
            "two spaces leave one argument char"
        );
        assert_eq!(
            chat_command_arguments("loadout "),
            "",
            "a trailing space alone is no argument (`num < Length - 1`)"
        );
        assert_eq!(chat_command_arguments("loadout"), "");
    }

    /// c0057 — `/saveloadout`'s data half: `ScenarioTestLoadout.Prepare`
    /// (`ScenarioTestLoadout.cs:77-92`) covers the clock, selection,
    /// life/mana, the hotbar + ammo rows in `Items_Inventory` (indices 0..10
    /// and 54..58), the full armor/misc arrays and the active buffs;
    /// `Serialize`/`Set` write PascalCase JSON with defaults omitted
    /// (`:205-208`, `:247-251`) that the reader round-trips.
    #[test]
    fn saveloadout_prepares_serializes_and_writes_the_loadout() {
        let mut app = inv_app();
        app.selected = 2;
        app.world.day_time = true;
        app.world.time = 1234.9;
        app.inventory[0] = slot(9, 30);
        app.equip.ammo[0] = slot(40, 42);
        app.equip.armor[0] = slot(89, 1);
        app.equip.misc_equips[4] = slot(84, 1);
        {
            let p = app.player.as_mut().unwrap();
            p.hp = 250;
            p.max_hp = 400;
            p.mana = 60;
            p.mana_max_base = 100;
            p.mana_max = 140; // effective cap (statManaMax2) — not what Prepare records
            p.buffs.buff_type[0] = 1;
            p.buffs.buff_time[0] = 600;
        }
        // An active owned minion with its item-use spawn source (the Optic
        // Staff 2535's Retanimini 387: `TrackMinionSpawnSource`,
        // `Projectile.cs:11077-11083`).
        let minion_slot = app
            .projectiles
            .spawn_with_data_ai_owned(
                387,
                app.local_id as u8,
                0.0,
                0.0,
                0.0,
                0.0,
                200,
                0.0,
                0.0,
                1.0,
            )
            .expect("the Retanimini row");
        app.projectiles
            .track_minion_spawn_source(minion_slot, 2535, 0);
        let loadout = prepare_loadout(&app);
        assert!(loadout.day_time);
        assert_eq!(loadout.time_of_day, 1234);
        assert_eq!(loadout.selected_item, 2);
        assert_eq!(
            (loadout.life, loadout.life_max, loadout.mana, loadout.mana_max),
            (250, 400, 60, 100)
        );
        assert_eq!(
            loadout.items_inventory[0],
            crate::loadout::ItemRecord {
                index: 0,
                kind_name: "Wood".into(),
                prefix: 0,
                stack: 30,
            }
        );
        assert_eq!(
            loadout.items_inventory[10],
            crate::loadout::ItemRecord {
                index: 54,
                kind_name: "WoodenArrow".into(),
                prefix: 0,
                stack: 42,
            },
            "the ammo row 54..58 rides Items_Inventory"
        );
        assert_eq!(loadout.items_armor.len(), crate::inv::ARMOR);
        assert_eq!(loadout.items_armor[0].kind_name, "CopperHelmet");
        assert_eq!(loadout.items_equipment.len(), crate::inv::MISC);
        assert_eq!(
            loadout.items_equipment[4].kind_name,
            crate::itemdata::NAMES[84]
        );
        assert_eq!(loadout.buffs.len(), 1);
        assert_eq!(loadout.buffs[0].kind_name, "ObsidianSkin");
        assert_eq!(loadout.buffs[0].time, 600);
        assert_eq!(
            loadout.minions,
            vec![crate::loadout::MinionRecord {
                item_type: 2535,
                item_prefix: 0,
            }],
            "Fill(Minions) (`ScenarioTestLoadout.cs:114-128`) captured the active owned minion"
        );
        let text = serde_json::to_string(&loadout_to_json(&loadout)).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        for key in [
            "Minions",
            "Items_Inventory",
            "Items_Ammo",
            "Items_Armor",
            "Items_Equipment",
            "Buffs",
        ] {
            assert!(
                json.get(key).is_some_and(|v| v.is_array()),
                "{key} is always a JSON array (Newtonsoft keeps the non-null Lists)"
            );
        }
        assert_eq!(json["Minions"], serde_json::json!([{ "ItemType": 2535 }]));
        // An empty loadout still writes `Minions: []` / `Items_Ammo: []`
        // (`DefaultValueHandling.Ignore` omits only null, `ScenarioTestLoadout.cs:56-66`).
        let empty_json = loadout_to_json(&prepare_loadout(&inv_app()));
        assert_eq!(empty_json["Minions"], serde_json::json!([]));
        assert_eq!(empty_json["Items_Ammo"], serde_json::json!([]));
        let round = crate::loadout::deserialize(&text).expect("round-trips");
        assert_eq!(round, loadout);
        let dir = std::env::temp_dir().join(format!("tr_f030_loadout_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_loadout_file(&dir, "BossTest", &loadout).unwrap();
        let path = dir.join("BossTest.json");
        assert!(path.exists(), "Set wrote Loadouts/BossTest.json");
        assert_eq!(
            crate::loadout::try_read_from_file_path(&path).unwrap(),
            loadout
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// W4-g55 — a left press-edge on a loadout button switches the set
    /// (`Main.cs:43033` `DrawLoadoutButtons`; the click `:43073-43076` →
    /// `Player.TrySwitchingLoadout`, `Player.cs:5658-5660`).
    /// At the headless 1280x720 the buttons sit at x 1236, y 174/210/246.
    #[test]
    fn w4_g55_a_loadout_button_click_switches_the_set() {
        let mut app = inv_app();
        app.equip_page = 0;
        // The live set (loadout 0) wears an Iron Helmet; loadout 1 stores an
        // Ancient Iron Helmet.
        app.equip.armor[0] = slot(90, 1);
        app.player.as_mut().unwrap().loadouts[1].armor[0] = slot(954, 1);
        // Click button 1 (centre 1252, 226).
        app.mouse_pos = Vec2::new(1252.0, 226.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().current_loadout_index, 1);
        assert_eq!(app.equip.armor[0].kind, 954, "loadout 1's head is live");
        assert_eq!(
            app.player.as_ref().unwrap().loadouts[0].armor[0].kind,
            90,
            "the old head stored in loadout 0"
        );
        // Clicking the active button again is a no-op (same index).
        app.mouse_pos = Vec2::new(1252.0, 226.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().current_loadout_index, 1);
    }

    /// W4-g55 — the loadout buttons draw only on the equipment page; on the
    /// misc page (`EquipPage == 2`) the same coordinates hit no button.
    #[test]
    fn w4_g55_the_loadout_buttons_are_equipment_page_only() {
        let mut app = inv_app();
        app.equip_page = crate::ui::inventory::EQUIP_PAGE_MISC;
        app.equip.armor[0] = slot(90, 1);
        app.player.as_mut().unwrap().loadouts[1].armor[0] = slot(954, 1);
        app.mouse_pos = Vec2::new(1252.0, 226.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.player.as_ref().unwrap().current_loadout_index,
            0,
            "no switch on the misc page"
        );
    }

    /// W4-g55 — `ToggleLoadoutShare` (`ItemSlot.cs:851-861`): the toggle flips
    /// the live share flag, and turning it ON clears the same slot's share in
    /// every stored loadout AND disables the share hint
    /// (`DisableLoadoutShareHint`, `:858` → `Player.cs:390-397`); a non-share
    /// context refuses.
    #[test]
    fn w4_g55_toggle_loadout_share_flips_and_clears_the_stored_sets() {
        let mut app = inv_app();
        app.equip.armor[0] = slot(90, 1);
        // Loadout 1 already shares the head slot.
        app.player.as_mut().unwrap().loadouts[1].set_shared(0, true);
        // The hint starts on (the static-ctor default, `Player.cs:368`).
        assert!(app.settings.show_loadout_share_hint);
        // Toggle ON: the live flag sets, the stored share clears, the hint
        // disables (`ItemSlot.cs:858`).
        assert!(app.toggle_loadout_share(8, 0));
        assert!(app.equip_slot_shared(8, 0));
        assert!(!app.player.as_ref().unwrap().loadouts[1].is_shared(0));
        assert!(!app.settings.show_loadout_share_hint, "the turn-ON arm disabled the hint");
        // Toggle OFF: the live flag clears; the hint stays off (the C# only
        // disables on turn-ON, never re-enables).
        assert!(app.toggle_loadout_share(8, 0));
        assert!(!app.equip_slot_shared(8, 0));
        assert!(!app.settings.show_loadout_share_hint);
        // The dye context (12) maps to bit 20 + idx.
        app.equip.dye[1] = slot(1007, 1);
        assert!(app.toggle_loadout_share(12, 1));
        assert!(app.equip_slot_shared(12, 1));
        // A non-share context (the grid, 0) refuses.
        assert!(!app.toggle_loadout_share(0, 0));
    }

    /// W4-g55 — `UsingOrReusingItem`'s `pendingItemReuse` half
    /// (`Player.cs:4055-4065`, the `:5660` gate): a set latch refuses the
    /// loadout swap even with the swing/reuse/channel timers clear; clearing
    /// it lets the swap run.
    #[test]
    fn w4_g55_pending_item_reuse_blocks_the_loadout_swap() {
        let mut app = inv_app();
        app.equip.armor[0] = slot(90, 1);
        app.player.as_mut().unwrap().loadouts[1].armor[0] = slot(954, 1);
        // The timers are clear, but the pendingItemReuse latch is set.
        app.swing = 0.0;
        app.reuse_delay = 0.0;
        app.pending_item_reuse = true;
        assert!(!app.try_switching_loadout(1), "the latch refuses the swap");
        assert_eq!(app.player.as_ref().unwrap().current_loadout_index, 0);
        // Clearing the latch lets the swap run.
        app.pending_item_reuse = false;
        assert!(app.try_switching_loadout(1));
        assert_eq!(app.player.as_ref().unwrap().current_loadout_index, 1);
    }

    /// M7-UI-2b — the coin (ctx 1) and ammo (ctx 2) rows became click
    /// surfaces. `Main.cs:42842-42877` draws them through `ItemSlot.Handle`
    /// (`:42856` / `:42874`),
    /// so a left click runs the shared action-0 move behind
    /// `PickItemMovementAction`'s gate (`:1468-1473` coins, `:1474-1479` via
    /// `FitsAmmoSlot`) and a right click the `:1682-1691` / `:1695-1750`
    /// `PickupItemIntoMouse` pickup.
    const COIN_SLOT_0: Vec2 = Vec2::new(505.0, 110.0);
    const AMMO_SLOT_0: Vec2 = Vec2::new(540.0, 110.0);

    #[test]
    fn ui_2b_the_coin_row_takes_coins_and_refuses_everything_else() {
        let mut app = inv_app();
        // The vanilla move is two clicks: pick the stack up off the grid, then
        // drop it on the coin cell (the C# has no grid→row shortcut either).
        app.mouse_item = slot(71, 37);
        app.mouse_pos = COIN_SLOT_0;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.coins[0], slot(71, 37), "the stack moved in");
        assert_eq!(app.mouse_item.count, 0, "the cursor drained");
        // And back out: a click on the full cell lifts it.
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.mouse_item,
            slot(71, 37),
            "the cell emptied onto the cursor"
        );
        assert_eq!(app.equip.coins[0].count, 0);
        app.equip.coins[0] = slot(71, 37);
        // `PickItemMovementAction`'s ctx-1 arm: only air and 71..=74 pass, so a
        // held wood stack stays on the cursor and the cell keeps its coins.
        app.mouse_item = slot(9, 5);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(9, 5), "the refused stack stayed held");
        assert_eq!(app.equip.coins[0], slot(71, 37), "the cell was untouched");
    }

    #[test]
    fn ui_2b_the_ammo_row_takes_the_ammo_set() {
        let mut app = inv_app();
        app.mouse_item = slot(40, 120);
        app.mouse_pos = AMMO_SLOT_0;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.ammo[0], slot(40, 120), "the arrows moved in");
        // A wood stack fails `FitsAmmoSlot` (`ammo`/`bait` both 0).
        app.mouse_item = slot(9, 5);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(9, 5), "the wood was refused");
        assert_eq!(app.equip.ammo[0], slot(40, 120));
    }

    /// S1-C-10 — the coin/ammo rows' right click is the `RightClick` pickup
    /// block (`ItemSlot.cs:1678-1691`): one item per paced transfer
    /// (`PickupItemIntoMouse`, `:1695-1750`), not the old half-stack split.
    #[test]
    fn ui_2b_the_rows_take_one_on_right_click() {
        let mut app = inv_app();
        app.equip.coins[1] = slot(72, 11);
        app.mouse_pos = Vec2::new(505.0, 145.0); // coin row 1
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(72, 1), "one coin onto the cursor");
        assert_eq!(app.equip.coins[1], slot(72, 10), "the cell keeps the rest");
        assert!(app.stack_split > 1, "the transfer armed the split cooldown");
    }

    /// c0044 — the coin/ammo rows have NO right-click place-one / merge-one
    /// arm (`ItemSlot.RightClick`, `ItemSlot.cs:1678-1691`): an occupied cursor
    /// over an empty or alien cell returns untouched, and a same-kind cursor
    /// over an occupied cell pulls one UP into the cursor (`PickupItemIntoMouse`).
    #[test]
    fn coin_ammo_right_click_never_places_one() {
        // Empty coin cell: no place-one.
        let mut app = inv_app();
        app.mouse_item = slot(71, 5);
        app.mouse_pos = COIN_SLOT_0;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.coins[0], EMPTY_SLOT, "no place-one into air");
        assert_eq!(app.mouse_item, slot(71, 5), "the cursor keeps its stack");
        assert_eq!(app.stack_split, 0, "no split cooldown on the no-op return");

        // Same kind + prefix: the piped transfer pulls ONE from the cell onto
        // the cursor (never the cursor's stack into the cell).
        let mut app = inv_app();
        app.equip.coins[0] = slot(71, 3);
        app.mouse_item = slot(71, 5);
        app.mouse_pos = COIN_SLOT_0;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.coins[0], slot(71, 2), "one coin left the cell");
        assert_eq!(app.mouse_item, slot(71, 6), "one coin joined the cursor");
        assert!(app.stack_split > 1);

        // Ammo row, same kind: the same pickup direction (one arrow up).
        let mut app = inv_app();
        app.equip.ammo[0] = slot(40, 4);
        app.mouse_item = slot(40, 2);
        app.mouse_pos = AMMO_SLOT_0;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.ammo[0], slot(40, 3), "one arrow left the cell");
        assert_eq!(app.mouse_item, slot(40, 3), "one arrow joined the cursor");
    }

    /// S1-C-10 — the inventory grid's right click takes one item, arms the
    /// `RefreshStackSplitCooldown` pacing (`ItemSlot.cs:1752-1762`) and then
    /// repeats only after the cooldown drains (the held `Main.mouseRight`
    /// dispatch, `:1654`). This is the reported "moves half the stack" bug.
    #[test]
    fn s1_c_10_inventory_right_click_takes_one_and_repeats_when_paced() {
        let mut app = inv_app();
        app.inventory[5] = slot(9, 6);
        app.mouse_pos = INV_SLOT_5;
        // The press edge: exactly one item onto the cursor.
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(9, 1), "one item onto the cursor");
        assert_eq!(app.inventory[5], slot(9, 5), "the slot keeps the rest");
        assert!(app.stack_split > 1, "the transfer armed the cooldown");

        // A held frame inside the cooldown moves nothing.
        app.ui_right_press = false;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item.count, 1, "the cooldown paces the hold");
        assert_eq!(app.inventory[5].count, 5);

        // Once the cooldown drains, the held button takes one more.
        app.stack_split = 1;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item.count, 2, "the held button repeats");
        assert_eq!(app.inventory[5].count, 4);
    }

    /// S1-C-10 — the accelerator half of `RightClick` (`ItemSlot.cs:1682-1689`):
    /// one gated call runs `superFastStack + 1` one-item transfers.
    #[test]
    fn s1_c_10_inventory_right_click_honours_the_accelerator() {
        let mut app = inv_app();
        app.inventory[5] = slot(9, 10);
        app.mouse_pos = INV_SLOT_5;
        app.stack_delay = 7;
        app.super_fast_stack = 2; // `superFastStack + 1` = 3 transfers
        app.stack_split = 1;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item.count, 3, "three one-item transfers");
        assert_eq!(app.inventory[5].count, 7);
    }

    /// F452/c0070 — `RightClick` has no place/merge arm (`ItemSlot.cs:
    /// 1614-1693`): a cursor item that cannot stack does nothing (no drop
    /// into air, no merge across kinds/prefixes), and a same-kind/prefix
    /// cursor picks ONE item UP into itself.
    #[test]
    fn right_click_never_places_or_merges_into_the_grid() {
        // Different-kind cursor over an empty cell: no place-one.
        let mut app = inv_app();
        app.inventory[5] = EMPTY_SLOT;
        app.mouse_item = slot(9, 5);
        app.mouse_pos = INV_SLOT_5;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5], EMPTY_SLOT, "no place-one into air");
        assert_eq!(app.mouse_item, slot(9, 5), "the cursor keeps its stack");

        // Alien cursor over an occupied cell: no place/merge.
        let mut app = inv_app();
        app.inventory[5] = slot(3, 2); // Dirt
        app.mouse_item = slot(9, 5); // Wood
        app.mouse_pos = INV_SLOT_5;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5], slot(3, 2), "no merge across kinds");
        assert_eq!(app.mouse_item, slot(9, 5));

        // Same kind, different prefix: `Item.CanStack` refuses (`Item.cs:
        // 42057-42064` — same type AND prefix).
        let mut app = inv_app();
        app.inventory[5] = prefixed(9, 2, 1);
        app.mouse_item = prefixed(9, 5, 0);
        app.mouse_pos = INV_SLOT_5;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5], prefixed(9, 2, 1), "no cross-prefix merge");
        assert_eq!(app.mouse_item, prefixed(9, 5, 0));

        // Same kind + prefix below the cursor's max: pickup, not place
        // (`PickupItemIntoMouse`, `ItemSlot.cs:1695-1750`).
        let mut app = inv_app();
        app.inventory[5] = slot(9, 2);
        app.mouse_item = slot(9, 5);
        app.mouse_pos = INV_SLOT_5;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(9, 6), "one item UP onto the cursor");
        assert_eq!(app.inventory[5], slot(9, 1), "the cell keeps the rest");
        assert!(app.stack_split > 1, "the pickup armed the split cooldown");
    }

    /// F452/c0070 (a13-190) — `RightClick` returns at `stackSplit > 1 ||
    /// inv[slot].IsAir` (`ItemSlot.cs:1678-1681`) BEFORE
    /// `PickupItemIntoMouse`, so its `CoinSlot.ForceSlotState` tail (`:1725`)
    /// does not run while the split cooldown is armed.
    #[test]
    fn right_click_pickup_skips_force_slot_state_while_split_cools() {
        let mut app = inv_app();
        app.inventory[5] = slot(71, 5); // Copper Coin
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = INV_SLOT_5;
        // Seed the cell's coin rank with a distinct pair.
        app.coin_slot.force_slot_state(5, 0, 72, 99);
        app.stack_split = 30; // the cooldown gate
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5], slot(71, 5), "the gate refuses the pickup");
        assert_eq!(app.mouse_item, EMPTY_SLOT, "nothing moved");
        assert_eq!(
            app.coin_slot.entry_rank(5, 0),
            (72, 99),
            "the refused pickup never ForceSlotState'd the cell"
        );
        // Once the cooldown drains the pickup runs and refreshes the rank.
        app.stack_split = 1;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(71, 1));
        assert_eq!(app.inventory[5], slot(71, 4));
        assert_eq!(app.coin_slot.entry_rank(5, 0), (71, 4));

        // The coin row (ctx 1): `RightClick` returns at `ItemSlot.cs:1678-1681`
        // BEFORE `PickupItemIntoMouse`'s `ForceSlotState` (`:1725`), so a
        // refused split leaves the row's coin-slot rank untouched.
        let mut app = inv_app();
        app.equip.coins[0] = slot(71, 5);
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = COIN_SLOT_0;
        let vs = crate::inv::coin_slot_index(0) as i32;
        app.coin_slot.force_slot_state(vs, 1, 72, 99);
        app.stack_split = 30;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.coins[0], slot(71, 5), "the gate refuses the row pickup");
        assert_eq!(app.mouse_item, EMPTY_SLOT, "nothing moved");
        assert_eq!(
            app.coin_slot.entry_rank(vs, 1),
            (72, 99),
            "the refused row pickup never ForceSlotState'd the coin row"
        );
        app.stack_split = 1;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(71, 1));
        assert_eq!(app.equip.coins[0], slot(71, 4));
        assert_eq!(app.coin_slot.entry_rank(vs, 1), (71, 4));
        // An alien cursor over an occupied coin row cell: `can_take` is false
        // and the row does nothing (no ForceSlotState either, `ItemSlot.cs:1685`).
        let mut app = inv_app();
        app.equip.coins[0] = slot(71, 5);
        app.mouse_item = slot(9, 5);
        app.mouse_pos = COIN_SLOT_0;
        app.coin_slot.force_slot_state(vs, 1, 72, 99);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.coins[0], slot(71, 5));
        assert_eq!(app.coin_slot.entry_rank(vs, 1), (72, 99));
    }

    /// F452/c0047 — `MinimapFrame.Update` (`MinimapFrame.cs:154-161`):
    /// `PlayerInput.IgnoreMouseInterface` or a held `controlTorch` returns
    /// after the highlight flags clear, before the highlight/`mouseInterface`,
    /// the hover/click cues and `Click()`.
    #[test]
    fn minimap_gates_ignore_mouse_interface_and_control_torch() {
        fn minimap_app() -> App {
            let mut app = inv_app();
            let mut map = crate::map::WorldMap::new(&app.world);
            map.map_ready = true;
            app.map = Some(map);
            app.map_style = 1;
            app.settings.map_enabled = true;
            app.settings.map_scale = 1.0;
            app.settings.minimap_frame = "Default".into();
            app
        }
        fn zoom_in_mouse(app: &App) -> Vec2 {
            let (sw, sh) = app.hud_screen_size();
            let screen = Vec2::new(sw, sh);
            let map_scale = app.settings.map_scale;
            let pos =
                ui::minimap::draw_to_position(ui::minimap::minimap_origin_raw(screen, map_scale));
            let s = ui::minimap::style_index(&app.settings.minimap_frame);
            let frame_pos = ui::minimap::frame_position(pos, &ui::minimap::FRAME_STYLES[s]);
            let sizes = ui::minimap::button_sizes(&app.lookups, s);
            let (center, _) = ui::minimap::button_hitbox(
                ui::minimap::FRAME_STYLES[s].zoom_in,
                frame_pos,
                sizes[ui::minimap::BUTTON_ZOOM_IN],
            );
            let ui_scale = app.hud_ui_scale();
            Vec2::new(center[0] * ui_scale * map_scale, center[1] * ui_scale * map_scale)
        }
        // Baseline: hovering ZoomIn sets the hover + highlight latch.
        let mut app = minimap_app();
        assert!(app.minimap_frame_live());
        app.mouse_pos = zoom_in_mouse(&app);
        app.handle_minimap_clicks();
        assert_eq!(app.minimap_hover, Some(ui::minimap::MinimapButton::ZoomIn));
        assert_eq!(
            app.minimap_button_flag,
            Some(ui::minimap::MinimapButton::ZoomIn)
        );
        let baseline_scale = app.map.as_ref().unwrap().minimap_scale;
        assert_eq!(baseline_scale, 1.05);

        // `PlayerInput.IgnoreMouseInterface`: `channel` with the game running
        // (`UsingOrReusingItem && !Main.gamePaused`, `PlayerInput.cs:406-413`).
        let mut app = minimap_app();
        app.player.as_mut().unwrap().channel = true;
        app.mouse_pos = zoom_in_mouse(&app);
        app.mine_down = true;
        app.ui_left_press = true;
        app.minimap_hover = Some(ui::minimap::MinimapButton::ZoomIn);
        app.minimap_button_flag = Some(ui::minimap::MinimapButton::ZoomIn);
        let before = app.audio.played_count();
        app.handle_minimap_clicks();
        assert_eq!(app.minimap_hover, None, "no mouseInterface");
        assert_eq!(app.minimap_button_flag, None, "the highlights cleared");
        assert_eq!(app.audio.played_count(), before, "no hover/click cue");
        assert_eq!(
            app.map.as_ref().unwrap().minimap_scale,
            1.05,
            "no zoom click"
        );

        // `Main.LocalPlayer.controlTorch` (the LeftShift auto-select hold).
        let mut app = minimap_app();
        app.player.as_mut().unwrap().control_torch = true;
        app.mouse_pos = zoom_in_mouse(&app);
        app.mine_down = true;
        let before = app.audio.played_count();
        app.handle_minimap_clicks();
        assert_eq!(app.minimap_hover, None);
        assert_eq!(app.minimap_button_flag, None);
        assert_eq!(app.audio.played_count(), before);
        assert_eq!(app.map.as_ref().unwrap().minimap_scale, 1.05);

        // Ungated, the same held press clicks (zoom * 1.025).
        let mut app = minimap_app();
        app.mouse_pos = zoom_in_mouse(&app);
        app.mine_down = true;
        app.handle_minimap_clicks();
        assert_eq!(app.minimap_hover, Some(ui::minimap::MinimapButton::ZoomIn));
        assert!(
            (app.map.as_ref().unwrap().minimap_scale - 1.05 * 1.025).abs() < 1e-6,
            "the zoom-in click applied"
        );
    }

    /// S1-C-10 — the bank panel's right click takes one item (the same
    /// `RightClick` pickup block, `ItemSlot.cs:1678-1691`) and is paced.
    #[test]
    fn s1_c_10_bank_right_click_takes_one_item() {
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = slot(9, 7);
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = Vec2::new(83.0, 278.0); // bank grid row 0 (ChestUI 73,258)
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(9, 1), "one item onto the cursor");
        assert!(
            app.player.as_ref().unwrap().banks[0][0] == slot(9, 6),
            "the bank cell keeps the rest"
        );
        assert!(app.stack_split > 1, "the transfer armed the split cooldown");
    }

    /// p00033 (c0729-c0738) — C# `RightClick` returns at `stackSplit > 1 ||
    /// inv[slot].IsAir` (`ItemSlot.cs:1678-1681`) before `PickupItemIntoMouse`
    /// (`:1725`) and has no place-one arm into an empty bank cell.
    #[test]
    fn bank_right_click_never_places_and_skips_force_slot_state_while_split_cools() {
        // Non-stackable cursor over an empty bank cell: no place-one.
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = EMPTY_SLOT;
        app.mouse_item = slot(9, 5);
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.player.as_ref().unwrap().banks[0][0],
            EMPTY_SLOT,
            "right click never deposits into an empty bank cell"
        );
        assert_eq!(app.mouse_item, slot(9, 5), "the cursor is unchanged");
        // Held cooldown on a coin cell: the refused pickup never ForceSlotStates ctx 4.
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = slot(71, 5);
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.coin_slot.force_slot_state(0, 4, 72, 99);
        app.stack_split = 30;
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().banks[0][0], slot(71, 5));
        assert_eq!(
            app.coin_slot.entry_rank(0, 4),
            (72, 99),
            "the refused pickup never ForceSlotState'd the bank cell"
        );
    }

    /// c0928 — `RightClick` has no place-one / merge arm for the bank/vault
    /// contexts (`ItemSlot.cs:1678-1691`): an alien cursor over an occupied
    /// cell and a non-stackable cursor over an empty vault cell both leave
    /// the cell, the cursor and `stackSplit` untouched.
    #[test]
    fn bank_right_click_never_merges_or_places_in_the_vault() {
        for vault in [false, true] {
            let bi = if vault { 3 } else { 0 };
            // Alien cursor over an occupied cell: no place/merge.
            let mut app = if vault { vault_app() } else { bank_app() };
            app.player.as_mut().unwrap().banks[bi][0] = slot(3, 2);
            app.mouse_item = slot(9, 5);
            app.mouse_pos = Vec2::new(83.0, 278.0);
            app.ui_right_press = true;
            app.place_down = true;
            app.handle_inventory_clicks();
            assert_eq!(
                app.player.as_ref().unwrap().banks[bi][0],
                slot(3, 2),
                "no merge across kinds (vault={vault})"
            );
            assert_eq!(app.mouse_item, slot(9, 5));
            // Non-stackable cursor over an empty cell: no place-one.
            let mut app = if vault { vault_app() } else { bank_app() };
            app.mouse_item = slot(9, 5);
            app.mouse_pos = Vec2::new(83.0, 278.0);
            app.ui_right_press = true;
            app.place_down = true;
            app.handle_inventory_clicks();
            assert_eq!(
                app.player.as_ref().unwrap().banks[bi][0],
                EMPTY_SLOT,
                "no place-one into air (vault={vault})"
            );
            assert_eq!(app.mouse_item, slot(9, 5), "the cursor keeps its stack");
            assert_eq!(app.stack_split, 0, "no split cooldown on the no-op return");
        }
    }

    /// F033/a13-142 — `LeftClick` refuses the press edge while
    /// `itemAnimation != 0 || itemTime != 0` (`ItemSlot.cs:894-898`) and
    /// `RightClick` returns whenever `itemAnimation > 0` (`:1622-1625`), for
    /// the bank contexts 4/32 too; the cursor-override arms stay above the
    /// gate (`OverrideLeftClick` runs first, `:895`).
    #[test]
    fn the_bank_click_honours_the_busy_gates() {
        for (swing, item_time) in [(0.5_f32, 0.0_f32), (0.0, 0.2)] {
            let mut app = bank_app();
            app.player.as_mut().unwrap().banks[0][0] = slot(9, 5);
            app.mouse_item = EMPTY_SLOT;
            app.swing = swing;
            app.item_time = item_time;
            app.mouse_pos = Vec2::new(83.0, 278.0);
            app.ui_left_press = true;
            app.handle_inventory_clicks();
            assert_eq!(
                app.mouse_item, EMPTY_SLOT,
                "left swap refused: swing={swing} item_time={item_time}"
            );
            assert_eq!(app.player.as_ref().unwrap().banks[0][0], slot(9, 5));
        }
        // Right click: itemAnimation (swing) refuses the pickup.
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = slot(9, 5);
        app.swing = 0.5;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, EMPTY_SLOT, "right pickup refused while swinging");
        assert_eq!(app.player.as_ref().unwrap().banks[0][0], slot(9, 5));
        // itemTime alone does not gate RightClick (`:1622` reads itemAnimation only).
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = slot(9, 5);
        app.item_time = 0.2;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(9, 1), "the right pickup still splits one");
        // `PlayerInput.IgnoreMouseInterface` (swinging, not paused) skips the
        // chest cell's `ItemSlot.Handle` (`ChestUI.cs:378`): OverrideHover
        // never runs, `cursorOverride` stays -1 and no favourite toggle fires.
        let mut app = vault_app();
        app.player.as_mut().unwrap().banks[3][0] = slot(9, 6);
        app.keys.insert(KeyCode::AltLeft);
        app.swing = 0.5;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1, "no override while swinging");
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(
            !app.player.as_ref().unwrap().vault_favorites[0],
            "no favorite toggle while swinging"
        );
        // With the game paused `IgnoreMouseInterface` is false, so the
        // override-before-busy-gate order (`ItemSlot.cs:895`) is reachable.
        app.game_paused = true;
        app.ui_left_press = true;
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_FAVORITE);
        app.handle_inventory_clicks();
        assert!(
            app.player.as_ref().unwrap().vault_favorites[0],
            "the favorite toggle fires while swinging with the game paused"
        );
    }

    /// F033/a13-144 — `LeftClick`'s case 0 plays `SoundEngine.PlaySound(7)`
    /// when an item sits on either side (`ItemSlot.cs:976-983`), the bank
    /// contexts included.
    #[test]
    fn the_bank_left_click_move_plays_sound_7() {
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = slot(9, 5);
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        let before = app.audio.played_count();
        let cues_before = app.audio.played_cues().len();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(9, 5));
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "exactly one sound: SoundEngine.PlaySound(7)"
        );
        assert_eq!(
            app.audio.played_cues()[cues_before..].to_vec(),
            vec!["Grab".to_string()],
            "the bank move chimes the case-7 Grab cue (SoundEngine.PlaySound(7))"
        );
    }

    /// F033/a13-145 — `MouseItemSwap` clears `favorited` on both sides unless
    /// `retainFavoriteOnMoveAt[context]` (`ItemSlot.cs:1230-1234`), and the
    /// table holds only 0/1/2/32/5 (`:362-366`): a ctx-4 (piggy/safe/forge)
    /// move clears, so the cursor item's favorite bit must not survive into
    /// the bank or stay behind as a stale empty-slot flag.
    #[test]
    fn the_ctx4_bank_move_clears_the_stale_favorite() {
        let mut app = bank_app();
        app.inventory[3] = slot(9, 6);
        app.favorite_slots.push(3);
        app.mouse_pos = Vec2::new(186.0, 42.0); // grid slot 3
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(9, 6), "the stack lifted onto the cursor");
        // `MouseItemSwap` with `retainFavoriteOnMoveAt[0]` (`ItemSlot.cs:362`):
        // the favorite bit travels with the lifted stack onto the cursor.
        assert!(app.favorite_slots.is_empty(), "the emptied slot drops its index");
        assert!(app.mouse_favorited, "ctx 0 carries the favorite onto the cursor");
        // Place it into the ctx-4 piggy bank cell: `retainFavoriteOnMoveAt[4]`
        // is false, so the move clears the flag.
        app.mouse_pos = Vec2::new(83.0, 278.0); // bank grid row 0
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().banks[0][0], slot(9, 6));
        assert_eq!(app.mouse_item, EMPTY_SLOT);
        assert!(
            app.favorite_slots.is_empty(),
            "ctx 4 clears the favorite: {:?}",
            app.favorite_slots
        );
        // The next item landing in that inventory slot is not falsely favorited.
        app.inventory[3] = slot(2, 4);
        assert!(!app.is_favorite(3));
    }

    // --- W4-g56: the void vault's context-32 surface ------------------------

    /// K1-18 — with a bank open `ChestOrShopUIVisible` shifts the trash to
    /// `(453,426)` at 0.755; the click pass must use that rect (not the
    /// closed-inventory `(448,258)`).
    #[test]
    fn k1_18_a_bank_open_moves_the_trash_hitbox() {
        let mut app = bank_app();
        app.mouse_item = slot(9, 4);
        app.mouse_pos = Vec2::new(473.0, 446.0); // inside (453,426)..(492,465)
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.trash, slot(9, 4), "the shifted trash took the click");

        // The old closed-inventory rect no longer owns that click.
        let mut app = bank_app();
        app.mouse_item = slot(9, 4);
        app.mouse_pos = Vec2::new(470.0, 280.0); // the old (448,258) cell
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.trash.count, 0, "the unshifted cell is not the trash");
    }

    /// A `bank_app` with the VOID VAULT open (chest −5, bank index 3).
    fn vault_app() -> App {
        let mut app = bank_app();
        app.player.as_mut().unwrap().chest = -5;
        app
    }

    /// W4-g56 — `ChestUI.LootAll`'s bank4 arm (`ChestUI.cs:447-460`): the
    /// favorited slots stay (`!player.bank4.item[l].favorited`, `:451`),
    /// the rest drain into the player.
    #[test]
    fn w4_g56_vault_loot_all_skips_the_favorited_slots() {
        let mut app = vault_app();
        {
            let p = app.player.as_mut().unwrap();
            p.banks[3][0] = slot(9, 5);
            p.banks[3][1] = slot(3, 7);
            p.vault_favorites[1] = true; // the stone is starred
        }
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 305.0); // Loot All button (506, 298)
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.banks[3][0].count, 0, "the unstarred wood drained");
        assert_eq!(p.banks[3][1], slot(3, 7), "the favorited stone stayed (:451)");
        assert!(app.inventory.iter().any(|s| s.kind == 9 && s.count == 5));
        assert!(!app.inventory.iter().any(|s| s.kind == 3 && s.count == 7));
    }

    /// W4-g56 — Alt+left-click on a vault cell toggles its favorite
    /// (`canFavoriteAt[32]`, `ItemSlot.cs:361`; the cursor-3 arm
    /// `:717-728` + `ToggleFavorited` `:845-849`, sound 12). The held item
    /// neither swaps nor merges — the override eats the press.
    #[test]
    fn w4_g56_alt_click_toggles_the_vault_favorite() {
        let mut app = vault_app();
        app.player.as_mut().unwrap().banks[3][0] = slot(9, 6);
        app.keys.insert(KeyCode::AltLeft);
        app.mouse_pos = Vec2::new(83.0, 278.0); // vault grid row 0 (ChestUI 73,258)
        app.mouse_item = slot(3, 1); // held: the override must eat the click
        app.ui_left_press = true;
        // The production chain: the chest handler's hover evaluation lights
        // cursor 3 (the vault cell is a favoritable context-32 surface),
        // then the inventory handler's toggle arm consumes the press.
        assert!(!app.handle_chest_clicks(), "no chest surface takes it");
        assert_eq!(app.cursor_override, CURSOR_FAVORITE, "the vault cell lit cursor 3");
        app.handle_inventory_clicks();
        assert!(app.player.as_ref().unwrap().vault_favorites[0], "the toggle fired");
        assert_eq!(app.mouse_item, slot(3, 1), "the held item stayed");
        assert_eq!(
            app.player.as_ref().unwrap().banks[3][0],
            slot(9, 6),
            "the cell item stayed"
        );
        // The second Alt+click clears it.
        app.ui_left_press = true;
        app.handle_chest_clicks();
        app.handle_inventory_clicks();
        assert!(!app.player.as_ref().unwrap().vault_favorites[0]);
        // An AIR cell never toggles (`:607-609`).
        app.mouse_pos = Vec2::new(125.0, 278.0); // cell 1, empty
        app.ui_left_press = true;
        app.handle_chest_clicks();
        app.handle_inventory_clicks();
        assert!(!app.player.as_ref().unwrap().vault_favorites[1]);
    }

    /// W4-g56 — the bank Sort row (id 4, `ItemSorting.SortChest`,
    /// `ItemSorting.cs:1573-1597`): the vault's slots reorder through the
    /// same layer engine the world chest uses.
    #[test]
    fn w4_g56_the_bank_sort_row_reorders_the_vault() {
        let mut app = vault_app();
        {
            let p = app.player.as_mut().unwrap();
            p.banks[3][0] = slot(2, 10); // dirt
            p.banks[3][1] = slot(24, 1); // the melee sword
        }
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 410.0); // the Sort button (506, 402)
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.banks[3][0].kind, 24, "the sword sorts before the dirt");
        assert_eq!(p.banks[3][1].kind, 2);
    }

    /// c0707/c0709 — the void vault's `Sort` (id 4) keeps favorited slots
    /// fixed (`ItemSorting.cs:1449`'s `!item.favorited` exclusion): the
    /// starred stack is neither merged nor moved, and its
    /// `Player.vault_favorites` bit stays on the same slot.
    #[test]
    fn w4_g56_the_vault_sort_keeps_favorited_slots_fixed() {
        let mut app = vault_app();
        {
            let p = app.player.as_mut().unwrap();
            p.banks[3][0] = slot(2, 10); // dirt, starred
            p.banks[3][1] = slot(2, 5); // plain dirt (must not merge into slot 0)
            p.banks[3][2] = slot(24, 1); // the melee sword
            p.vault_favorites[0] = true;
        }
        ready_buttons(&mut app);
        app.mouse_pos = Vec2::new(510.0, 410.0); // the Sort button (506, 402)
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.banks[3][0], slot(2, 10), "the favorited dirt stayed put");
        assert_eq!(p.banks[3][1].kind, 24, "the sword sorts into slot 1");
        assert_eq!(p.banks[3][2], slot(2, 5), "the plain dirt moved to slot 2");
        assert!(p.vault_favorites[0], "the star stays with its slot");
        assert!(!p.vault_favorites[1] && !p.vault_favorites[2]);
    }

    /// c0710-c0713 — a bank/vault cell click is a no-op while a banner-claim
    /// `FakeCursorItem` is armed (`ItemSlot.LeftClick`/`RightClick` return on
    /// `Main.LocalPlayerHasPendingInventoryActions()`, `ItemSlot.cs:888-891`/
    /// `:1616-1619`).
    #[test]
    fn the_bank_slot_click_stands_down_while_pending_inventory_actions() {
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = slot(9, 5);
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.fake_cursor.add(99, 1, 0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, EMPTY_SLOT, "the pending gate blocks the bank cell");
        assert_eq!(app.player.as_ref().unwrap().banks[0][0], slot(9, 5));
        assert!(app.player.as_ref().unwrap().vault_favorites.iter().all(|&f| !f));
    }

    /// W4-g56 — `RightClick`'s ctx-32 `HasItemSwap` cycle
    /// (`ItemSlot.cs:1646-1653`): a single Void Bag 4131 in the vault
    /// cycles to the Closed Void Bag 5325 on the press edge (the pair is
    /// in `ItemID.Sets.HasItemSwap`), ahead of the pickup split.
    #[test]
    fn w4_g56_the_vault_right_click_cycles_the_void_bag() {
        let mut app = vault_app();
        app.player.as_mut().unwrap().banks[3][0] = slot(4131, 1);
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.player.as_ref().unwrap().banks[3][0].kind,
            5325,
            "the 4131 → 5325 cycle (:1884-1888)"
        );
        assert_eq!(app.mouse_item.count, 0, "the pickup split never ran");
        assert_eq!(app.stack_split, 30, ":1985");
        assert!(!app.ui_right_press, ":1986");
    }

    /// W4-g56 — `RightClick`'s ctx-32 `SwapEquip` ladder
    /// (`ItemSlot.cs:1667-1675`): a single wearable in the vault jumps to
    /// its equipment row on the press edge; the source's favorite clears.
    #[test]
    fn w4_g56_the_vault_right_click_equips_a_single_wearable() {
        let mut app = vault_app();
        // The Hermes Boots (accessory, `Item.cs`'s row) — a wearable.
        app.player.as_mut().unwrap().banks[3][0] = slot(54, 1);
        app.player.as_mut().unwrap().vault_favorites[0] = true;
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.player.as_ref().unwrap().banks[3][0].count,
            0,
            "the boots left the vault"
        );
        assert!(
            app.equip.armor.iter().any(|s| s.kind == 54),
            "the boots landed on an accessory row"
        );
        assert!(
            !app.player.as_ref().unwrap().vault_favorites[0],
            "the source's favourite cleared with the move"
        );
    }

    /// W4-g56 / c0740-c0741: a ctx-32 left pickup (`MouseItemSwap` context 32,
    /// `retainFavoriteOnMoveAt[32] = true`, `ItemSlot.cs:362-366`,
    /// `:1227-1235`): the vault cell empties and its `favorited` bit rides the
    /// cursor (`App.mouse_favorited`); placing the stack back onto the empty
    /// vault cell re-attaches it to `vault_favorites[0]`.
    #[test]
    fn w4_g56_the_vault_favorite_clears_when_the_cell_empties() {
        let mut app = vault_app();
        app.player.as_mut().unwrap().banks[3][0] = slot(9, 1);
        app.player.as_mut().unwrap().vault_favorites[0] = true;
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(9, 1), "the stack onto the cursor");
        assert_eq!(app.player.as_ref().unwrap().banks[3][0].count, 0);
        assert!(
            !app.player.as_ref().unwrap().vault_favorites[0],
            "the emptied cell's favourite cleared"
        );
        assert!(
            app.mouse_favorited,
            "c0740: the favorite rides the cursor (retainFavoriteOnMoveAt[32])"
        );
        // Place the stack back: the cursor's star returns to the vault cell.
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().banks[3][0], slot(9, 1));
        assert!(
            app.player.as_ref().unwrap().vault_favorites[0],
            "c0740: re-placing restores the vault cell's favourite"
        );
        assert!(!app.mouse_favorited, "the empty cursor carries no favorite");
    }

    /// p01198 (c0719-c0721): a ctx-4 right-click `SwapEquip` never touches
    /// the void vault's positional favourite (`Player.vault_favorites` is
    /// bank4 only; C# clears favourited only on the swapped item instances,
    /// `ItemSlot.cs:3644`/`:1237-1242`).
    #[test]
    fn p01198_ctx4_right_click_swap_equip_keeps_the_vault_favorite() {
        let mut app = bank_app();
        app.player.as_mut().unwrap().banks[0][0] = slot(54, 1); // Hermes Boots
        app.player.as_mut().unwrap().vault_favorites[0] = true;
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = Vec2::new(83.0, 278.0); // bank grid row 0
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.player.as_ref().unwrap().banks[0][0].count,
            0,
            "the boots left the piggy bank"
        );
        assert!(
            app.player.as_ref().unwrap().vault_favorites[0],
            "the void vault's slot-0 star stays put"
        );
    }

    /// p01198 (c0723/c0725/c0728): ctx 32 is in `retainFavoriteOnMoveAt`
    /// (`ItemSlot.cs:365`) — lifting a starred vault stack onto the cursor
    /// carries the bit with it and re-placing it restores the star.
    #[test]
    fn p01198_vault_favorite_travels_with_the_stack() {
        let mut app = vault_app();
        app.player.as_mut().unwrap().banks[3][0] = slot(9, 1);
        app.player.as_mut().unwrap().vault_favorites[0] = true;
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(9, 1));
        assert!(app.mouse_favorited, "the cursor item carries the favourite");
        assert!(!app.player.as_ref().unwrap().vault_favorites[0]);
        // Put it back: `MouseItemSwap` ctx 32 retains the cursor's flag.
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().banks[3][0], slot(9, 1));
        assert!(
            app.player.as_ref().unwrap().vault_favorites[0],
            "the star came back"
        );
        assert!(!app.mouse_favorited);
    }

    /// p01198 (c0722/c0724/c0726/c0727): `ChestUI.IsBlockedFromTransferIntoChest`
    /// (`ChestUI.cs:1283-1294`): a favourited Money Trough (3213) cannot be
    /// placed into the piggy bank and a favourited Void Bag (4131) cannot be
    /// placed into the void vault — a refused left click moves nothing.
    #[test]
    fn p01198_blocked_transfer_refuses_the_bank_left_click() {
        let mut app = bank_app();
        app.mouse_item = slot(3213, 1);
        app.mouse_favorited = true;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.mouse_item,
            slot(3213, 1),
            "the favourited trough stayed on the cursor"
        );
        assert_eq!(app.player.as_ref().unwrap().banks[0][0].count, 0);
        // Without the favourite the transfer is allowed.
        app.mouse_favorited = false;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.player.as_ref().unwrap().banks[0][0],
            slot(3213, 1)
        );

        let mut app = vault_app();
        app.mouse_item = slot(4131, 1);
        app.mouse_favorited = true;
        app.mouse_pos = Vec2::new(83.0, 278.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.mouse_item,
            slot(4131, 1),
            "the favourited void bag stayed on the cursor"
        );
        assert_eq!(app.player.as_ref().unwrap().banks[3][0].count, 0);
    }

    /// M7-UI-2c — shift+click on a coin/ammo cell transfers into the open
    /// chest: `GetAlternateClickAction`'s ctx-1/ctx-2 arms (`ItemSlot.cs:652-658`)
    /// reach the same `TryPlacingInChest` check and the cursor-9 click arm
    /// carries the context's array into the merge/empty passes.
    #[test]
    fn ui_2c_shift_click_sends_the_coin_row_to_the_chest() {
        let mut app = chest_app(vec![slot(71, 5)]);
        app.equip.coins[0] = slot(71, 20);
        app.keys.insert(KeyCode::ShiftLeft);
        app.mouse_pos = COIN_SLOT_0;
        app.ui_left_press = true;
        // The chest handler owns the cursor-9 arm (`OverrideLeftClick`
        // `ItemSlot.cs:813-850`) and consumes the press.
        assert!(
            app.handle_chest_clicks(),
            "the cursor-9 arm takes the click"
        );
        assert_eq!(app.cursor_override, CURSOR_TO_CHEST, "the cursor lit");
        assert_eq!(
            crate::chest::chest_slot(&app.world_chests, 0, 0),
            Some(slot(71, 25)),
            "the merge pass poured the coins in"
        );
        assert_eq!(app.equip.coins[0].count, 0, "the cell drained");
    }

    #[test]
    fn ui_2c_shift_click_sends_the_ammo_row_to_the_chest() {
        let mut app = chest_app(vec![]);
        app.equip.ammo[1] = slot(40, 60);
        app.keys.insert(KeyCode::ShiftLeft);
        app.mouse_pos = Vec2::new(540.0, 145.0); // ammo row 1
        app.ui_left_press = true;
        assert!(
            app.handle_chest_clicks(),
            "the cursor-9 arm takes the click"
        );
        assert_eq!(app.cursor_override, CURSOR_TO_CHEST);
        assert_eq!(
            crate::chest::chest_slot(&app.world_chests, 0, 0),
            Some(slot(40, 60)),
            "the empty pass took the whole stack"
        );
        assert_eq!(app.equip.ammo[1].count, 0);
    }

    /// The placer's `Source` keeps the two arrays apart: a coin transfer writes
    /// the coin cell, never the grid slot with the same index.
    #[test]
    fn ui_2c_the_transfer_source_keeps_the_arrays_apart() {
        let mut app = chest_app(vec![]);
        app.inventory[0] = slot(9, 3);
        app.equip.coins[0] = slot(72, 4);
        assert!(crate::chest::try_placing_from(
            &mut app,
            crate::chest::Source::Coin(0),
            true
        ));
        assert!(!crate::chest::try_placing_from(
            &mut app,
            crate::chest::Source::Coin(0),
            false
        ));
        assert_eq!(
            crate::chest::chest_slot(&app.world_chests, 0, 0),
            Some(slot(72, 4))
        );
        assert_eq!(app.equip.coins[0].count, 0, "the coin cell drained");
        assert_eq!(app.inventory[0], slot(9, 3), "the grid slot is untouched");
    }

    /// M7-UI-2d — Alt+left-click favorites a coin/ammo cell in the vanilla key
    /// space (`canFavoriteAt`'s contexts 1/2, `ItemSlot.cs:358-361`: the coins
    /// are `Player.inventory[50..53]`, the ammo `54..57`), and the `.plr`
    /// bitfield carries the row (`Player.cs:54820-54824`'s 58 per-slot bools).
    #[test]
    fn ui_2d_alt_click_favorites_the_rows() {
        let mut app = inv_app();
        app.equip.coins[1] = slot(71, 9);
        app.equip.ammo[0] = slot(40, 5);
        app.keys.insert(KeyCode::AltLeft);
        app.mouse_pos = Vec2::new(505.0, 145.0); // coin row 1
        app.ui_left_press = true;
        assert!(!app.handle_chest_clicks());
        app.handle_inventory_clicks();
        assert!(
            app.is_favorite(crate::inv::coin_slot_index(1)),
            "the coin cell took the favorite"
        );
        assert_eq!(app.equip.coins[1], slot(71, 9), "the stack stayed put");
        // The ammo row shares the key space, at 54..58.
        app.mouse_pos = AMMO_SLOT_0;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(app.is_favorite(crate::inv::ammo_slot_index(0)));
        assert_eq!(app.favorite_bits(), (1 << 51) | (1 << 54));
        // The round-trip reads the same bits back.
        let mut other = inv_app();
        other.hydrate_favorites((1 << 51) | (1 << 54));
        assert!(other.is_favorite(crate::inv::coin_slot_index(1)));
        assert!(other.is_favorite(crate::inv::ammo_slot_index(0)));
        // Alt again clears.
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(!app.is_favorite(crate::inv::ammo_slot_index(0)));
    }

    /// M7-UI-2d — a favorited coin/ammo cell never lights the shift-transfer
    /// cursor (`GetAlternateClickAction`'s head guard, `ItemSlot.cs:604-607`).
    #[test]
    fn ui_2d_the_favorited_rows_refuse_the_shift_transfer() {
        let mut app = chest_app(vec![]);
        app.equip.coins[0] = slot(71, 20);
        app.favorite_slots.push(crate::inv::coin_slot_index(0));
        app.keys.insert(KeyCode::ShiftLeft);
        app.mouse_pos = COIN_SLOT_0;
        app.ui_left_press = true;
        assert!(!app.handle_chest_clicks(), "the guarded arm takes nothing");
        assert_eq!(app.cursor_override, -1, "the cursor stays dark");
        app.handle_inventory_clicks();
        // The press falls through to the plain pickup arm — the row's own
        // left-click — so the stack lands on the cursor, never in the chest.
        assert_eq!(app.mouse_item, slot(71, 20), "the pickup arm took it");
        assert_eq!(
            crate::chest::chest_slot(&app.world_chests, 0, 0),
            Some(crate::item::EMPTY_SLOT)
        );
    }

    #[test]
    fn ui_2b_the_rows_are_dead_while_the_inventory_is_closed() {
        let mut app = inv_app();
        app.inventory_open = false;
        app.equip.coins[0] = slot(71, 9);
        app.mouse_pos = COIN_SLOT_0;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.coins[0], slot(71, 9), "no lane off-screen");
        assert_eq!(app.mouse_item.count, 0);
    }

    /// DW-4.1 — Alt+left-click on an inventory slot toggles the favorite
    /// (`OverrideHover`'s cursor-3 arm `ItemSlot.cs:616-620` +
    /// `OverrideLeftClick`'s `:745-755` → `ToggleFavorited`): the click is
    /// consumed before the movement arms, so a held item neither swaps nor
    /// merges (`ItemSlot.cs:915-918` returns on the override's `true`).
    #[test]
    fn test_DW_4_1_alt_left_click_toggles_the_favorite() {
        let mut app = inv_app();
        app.inventory[5] = slot(9, 6);
        app.keys.insert(KeyCode::AltLeft);
        app.mouse_pos = INV_SLOT_5;
        app.mouse_item = slot(3, 1); // held: the override must eat the click
        app.ui_left_press = true;
        assert!(!app.handle_chest_clicks(), "no chest surface takes it");
        app.handle_inventory_clicks();
        assert!(app.is_favorite(5), "the toggle fired");
        assert_eq!(app.mouse_item, slot(3, 1), "the held item stayed");
        assert_eq!(app.inventory[5], slot(9, 6), "the slot item stayed");
        // The second Alt+click clears it — the toggle is single-click.
        app.ui_left_press = true;
        app.handle_chest_clicks();
        app.handle_inventory_clicks();
        assert!(!app.is_favorite(5), "the second click un-favorited");
    }

    /// DW-4.1 — without Alt the same click picks the stack up (the movement
    /// arm), and a right-click with Alt held runs the half-take ladder and
    /// never toggles (`OverrideLeftClick`'s cursor-3 arm is left-only; the
    /// right path is `RightClick`, a different entry).
    #[test]
    fn test_DW_4_1_without_alt_picks_up_and_right_click_never_toggles() {
        let mut app = inv_app();
        app.inventory[5] = slot(9, 6);
        app.mouse_pos = INV_SLOT_5;
        app.ui_left_press = true;
        app.handle_chest_clicks();
        app.handle_inventory_clicks();
        assert!(app.favorite_slots.is_empty(), "no favorite without Alt");
        assert_eq!(app.mouse_item, slot(9, 6), "the pickup ran");
        assert_eq!(app.inventory[5], EMPTY_SLOT);

        let mut app = inv_app();
        app.inventory[5] = slot(9, 6);
        app.keys.insert(KeyCode::AltLeft);
        app.mouse_pos = INV_SLOT_5;
        app.ui_right_press = true;
        app.handle_chest_clicks();
        app.handle_inventory_clicks();
        assert!(app.favorite_slots.is_empty(), "right-click never toggles");
        assert_eq!(app.mouse_item.count, 1, "one item onto the cursor");
        assert_eq!(app.inventory[5].count, 5);
    }

    /// DW-4.1 (dirty) — Alt+click on an empty slot never toggles: air returns
    /// before the key block (`ItemSlot.cs:607-609`), so the cursor never
    /// lights and the click falls to the movement arm — with an empty cursor
    /// that is a full no-op; with a held item the C# movement still places
    /// (the override never engages on air).
    #[test]
    fn test_DW_4_1_alt_click_on_empty_slot_never_toggles() {
        let mut app = inv_app();
        app.keys.insert(KeyCode::AltLeft);
        app.mouse_pos = INV_SLOT_5; // slot 5 empty
        app.ui_left_press = true;
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1, "air returns before the key block");
        app.handle_inventory_clicks();
        assert!(app.favorite_slots.is_empty());
        assert_eq!(app.mouse_item, EMPTY_SLOT, "nothing moved");

        let mut app = inv_app();
        app.keys.insert(KeyCode::AltLeft);
        app.mouse_pos = INV_SLOT_5;
        app.mouse_item = slot(9, 4);
        app.ui_left_press = true;
        app.handle_chest_clicks();
        app.handle_inventory_clicks();
        assert!(app.favorite_slots.is_empty());
        assert_eq!(
            app.inventory[5],
            slot(9, 4),
            "the C# movement places on air"
        );
        assert_eq!(app.mouse_item, EMPTY_SLOT);
    }

    /// DW-4.2 — the `canFavoriteAt` context table holds (`ItemSlot.cs:358-361`)
    /// and the toggle returns `PlaySound(12)`'s legacy id on every flip
    /// (`ToggleFavorited`, `ItemSlot.cs:873-877` — the `toggle_open` pinning
    /// precedent); the coin-row guard refuses with no sound.
    #[test]
    fn test_DW_4_2_can_favorite_gate_holds_and_toggle_plays_sound_12() {
        assert!(chest::can_favorite_at(0));
        assert!(chest::can_favorite_at(1));
        assert!(chest::can_favorite_at(2));
        assert!(chest::can_favorite_at(32));
        assert!(
            !chest::can_favorite_at(3),
            "chest slots cannot be favorited"
        );
        assert!(!chest::can_favorite_at(5));
        assert!(
            !chest::can_favorite_at(6),
            "the trash slot cannot be favorited"
        );
        assert!(
            !chest::can_favorite_at(13),
            "the closed hotbar cannot either"
        );

        let mut app = inv_app();
        assert_eq!(app.toggle_favorite(7), 12);
        assert!(app.is_favorite(7));
        assert_eq!(app.toggle_favorite(7), 12, "the C# plays 12 on both flips");
        assert!(!app.is_favorite(7));
        // M7-UI-2d moved the guard out to the vanilla array's end: the coin
        // row (50..54) and the ammo row (54..58) are favoritable, slot 58 and
        // beyond are not (`crate::inv::INV_SLOTS`).
        assert_eq!(app.toggle_favorite(crate::item::INV), 12, "coin row 0");
        assert_eq!(
            app.toggle_favorite(crate::inv::INV_SLOTS - 1),
            12,
            "ammo row 3"
        );
        assert_eq!(
            app.toggle_favorite(crate::inv::INV_SLOTS),
            0,
            "past the rows"
        );

        // The hover gate refuses air — the cursor never lights (the click-path
        // half of the gate; the table asserts above are the static half).
        app.keys.insert(KeyCode::AltLeft);
        app.mouse_pos = INV_SLOT_5; // empty
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1);
    }

    /// DW-4.2 — the closed hotbar is context 13, not in `canFavoriteAt`: an
    /// Alt+click selects the slot like the C# and never toggles.
    #[test]
    fn test_DW_4_2_alt_click_closed_hotbar_selects_never_toggles() {
        let mut app = inv_app();
        app.inventory[3] = slot(9, 6);
        app.inventory_open = false;
        app.keys.insert(KeyCode::AltLeft);
        // Inside closed-hotbar slot 3 (slot 0 advances 56, slots 1-2 by 43 at
        // the 0.75 idle scale -> 162..201, y 25..64 —
        // `ui::slot::closed_hotbar_metrics`).
        app.mouse_pos = Vec2::new(175.0, 40.0);
        app.ui_left_press = true;
        app.mine_down = true; // held `Main.mouseLeft` (`Main.cs:44766`)
        app.handle_chest_clicks();
        app.handle_inventory_clicks();
        // S1-P-i54 — the click buffers the request (`Main.cs:43622`
        // `changeItem` -> `Player.cs:25087-25091` `Select`); the live slot
        // changes on the player tick (`selectedItemState.Update`,
        // `:25218`), not on the click.
        assert_eq!(app.selection.buffered, 3, "the select buffered");
        crate::world_sim::player::update_player(&mut app, 1.0 / 60.0);
        assert_eq!(app.selected, 3, "the select ran");
        assert!(app.favorite_slots.is_empty(), "context 13 cannot favorite");
    }

    /// DW-4.3 — a shift-click on a favorited slot is a no-op as the alternate
    /// action: `GetAlternateClickAction`'s head guard (`ItemSlot.cs:604-607`)
    /// keeps cursor 9 dark, so the cursor-9 transfer never fires. The click
    /// then falls through to the C# movement arm (the override returned
    /// false) — a plain pickup whose favorite moves onto the cursor item
    /// (context 0 is in `retainFavoriteOnMoveAt`).
    #[test]
    fn test_DW_4_3_shift_click_on_favorited_slot_is_noop() {
        let mut app = stocked_chest_app(vec![slot(9, 5)]);
        app.inventory[5] = slot(3, 10);
        app.favorite_slots.push(5);
        app.keys.insert(KeyCode::ShiftLeft);
        app.mouse_pos = INV_SLOT_5;
        app.ui_left_press = true;
        assert!(!app.handle_chest_clicks());
        assert_eq!(
            app.cursor_override, -1,
            "the favorited guard keeps cursor 9 dark"
        );
        assert_eq!(
            app.world_chests[0].slots[0],
            slot(9, 5),
            "nothing transferred into the chest"
        );
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(3, 10), "the fall-through pickup ran");
        // `MouseItemSwap` (`ItemSlot.cs:1227-1235`) with context 0's
        // `retainFavoriteOnMoveAt[0]` (`:362`): the favorite bit travels with
        // the picked-up stack onto the cursor.
        assert!(
            app.favorite_slots.is_empty(),
            "the emptied slot drops its index"
        );
        assert!(app.mouse_favorited, "context 0 carries the favorite onto the cursor");
    }

    /// DW-4.3 — direct moves on favorited slots work (the C# has no
    /// immovability rule for direct clicks) and the retain table carries the
    /// favorite with the stack: context 0 is in `retainFavoriteOnMoveAt`, so
    /// `MouseItemSwap` (`ItemSlot.cs:1227-1235`) moves the `favorited` flag
    /// onto the cursor item and back when the stack returns.
    #[test]
    fn test_DW_4_3_direct_moves_work_and_favorite_stays_on_the_slot() {
        let mut app = inv_app();
        app.inventory[5] = slot(9, 6);
        app.favorite_slots.push(5);
        app.mouse_pos = INV_SLOT_5;
        app.ui_left_press = true;
        app.handle_chest_clicks();
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(9, 6), "the direct move worked");
        // `MouseItemSwap` (`ItemSlot.cs:1227-1235`) swaps the stacks whole,
        // so the favorite bit travels with the item onto the cursor; the
        // emptied slot's positional index clears.
        assert!(app.favorite_slots.is_empty(), "the emptied slot drops its index");
        assert!(app.mouse_favorited, "retain[0]: the favorite moved onto the cursor");
        // Putting it back returns the favorite to the slot.
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5], slot(9, 6), "the stack returned to slot 5");
        assert!(!app.mouse_favorited, "the cursor item emptied");
        assert_eq!(app.favorite_slots, vec![5], "the favorite returned with the stack");
    }

    /// DW-4.4 — the trash slot's left click is the `MouseItemSwap`
    /// (`ItemSlot.cs:909-918`): the context-6 pre-clear zeroes a non-empty
    /// trash cell BEFORE the swap, so the previous contents are destroyed.
    #[test]
    fn test_DW_4_4_left_click_trash_swaps_held_and_trash() {
        // held + stocked trash: the pre-clear destroys the old trash and the
        // cursor ends EMPTY (`inv[slot].SetDefaults(0)` then the swap).
        let mut app = inv_app();
        app.mouse_item = slot(9, 4);
        app.equip.trash = slot(3, 2);
        app.mouse_pos = TRASH_CELL;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.trash, slot(9, 4), "the held item was trashed");
        assert_eq!(
            app.mouse_item, EMPTY_SLOT,
            "the old trash was destroyed (no pre-1.4.6 return)"
        );

        // held + empty trash: the item is trashed, the cursor empties.
        let mut app = inv_app();
        app.mouse_item = slot(9, 4);
        app.mouse_pos = TRASH_CELL;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.trash, slot(9, 4));
        assert_eq!(app.mouse_item, EMPTY_SLOT);

        // empty held + trash: the trash returns to the cursor.
        let mut app = inv_app();
        app.equip.trash = slot(3, 2);
        app.mouse_pos = TRASH_CELL;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(3, 2));
        assert_eq!(app.equip.trash, EMPTY_SLOT);

        // empty-on-empty: nothing moves anywhere.
        let mut app = inv_app();
        app.mouse_pos = TRASH_CELL;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, EMPTY_SLOT);
        assert_eq!(app.equip.trash, EMPTY_SLOT);
    }

    /// The trash hit region sits outside the inventory grid's rows — a click
    /// at the trash cell must not also resolve as a grid slot (the dispatch's
    /// trash arm precedes the grid, but the geometry should not overlap).
    #[test]
    fn trash_cell_is_outside_the_inventory_grid() {
        let mut app = inv_app();
        app.mouse_pos = TRASH_CELL;
        assert!(ui::inventory::trash_slot_at(&app.lookups, TRASH_CELL, false));
        assert_eq!(app.slot_at_mouse(), None, "the grid rows end at y 258");
    }

    // ------------------------------------------------------------------
    // The PVP toggle / team select cells (`Main.DrawPVPIcons`).
    // ------------------------------------------------------------------

    /// L5-1 — `Main.cs:57002-57011` stores the ping as `tile + 10`:
    /// `(MouseScreen - (num - 10*scale, num2 - 10*scale)) / scale`. The
    /// stored value is what `PingMapLayer` draws (`MapOverlayDrawContext.Draw`,
    /// `p*scale + (num - 10*scale)`) and sends over the wire, so the raw
    /// `(mouse-origin)/scale` would place (and transmit) the pin 10 tiles
    /// up/left.
    #[test]
    fn l5_1_the_fullmap_ping_stores_the_ten_tile_inset() {
        let mut app = flow_app(None, vec![], vec![]);
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.settings.map_enabled = true;
        app.anim_time = 1.0;
        let (pos, scale) = ([100.0f32, 200.0f32], 4.0f32);
        if let Some(m) = app.map.as_mut() {
            m.open = true;
            m.pos = pos;
            m.scale = scale;
        }
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let origin = crate::map::map_origin(pos, scale, screen);
        let mouse = Vec2::new(400.0, 100.0);
        app.mouse_pos = mouse;
        // The first press arms the 0.5 s window; the second (same point)
        // triggers `TriggerPing`.
        app.ui_left_press = true;
        app.handle_fullmap_ping();
        app.ui_left_press = true;
        app.handle_fullmap_ping();
        let map = app.map.as_ref().unwrap();
        assert_eq!(map.pings.len(), 1, "`TriggerPing` fired once");
        let want = [
            (mouse.x - origin[0]) / scale + 10.0,
            (mouse.y - origin[1]) / scale + 10.0,
        ];
        assert!((map.pings[0].0[0] - want[0]).abs() < 1e-3);
        assert!((map.pings[0].0[1] - want[1]).abs() < 1e-3);
        // The draw convention `(stored - 10)*scale + origin` lands on the
        // click; the under-inset value would be 10 tiles up/left.
        let drawn = [
            (map.pings[0].0[0] - 10.0) * scale + origin[0],
            (map.pings[0].0[1] - 10.0) * scale + origin[1],
        ];
        assert!((drawn[0] - mouse.x).abs() < 1e-3);
        assert!((drawn[1] - mouse.y).abs() < 1e-3);
    }

    /// The screen point of the PVP toggle's hover box and of one team cell, at
    /// the headless test app's 1280x720 fallback frame (`app.screen_size()`,
    /// `world_sim/camera.rs`), with the minimap live (`Main.mH = 256`).
    fn pvp_points(app: &App) -> (Vec2, Vec2) {
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let m_h = app.main_m_h();
        let (x, y) = ui::chrome::pvp_icon_xy(screen.x, app.equip_page, m_h);
        // `num2 = x + 10`, and the box is `num2 - 7 .. num2 + 25` (`:43810`).
        let toggle = Vec2::new(x + 10.0, y + 10.0);
        // The team grid starts at `num2 -= 10; num3 += 60` (`:43842-43843`, `:43852`).
        let team0 = Vec2::new(x + 6.0, y + 66.0);
        (toggle, team0)
    }

    /// A headless app with the PVP icons' draw/click gates forced open (the
    /// `TR_PVP` pin, held in a field so the test does not race the `OnceLock`).
    fn pvp_app() -> App {
        let mut app = inv_app();
        app.pvp_icons_forced = true;
        app
    }

    /// `Main.cs:42518-42540`: a press on an accessory's "hide the visuals" tick
    /// flips `Player.hideVisibleAccessory`, cues `PlaySound(12)` and is consumed
    /// before the slot grid — while a held stack leaves the tick inert.
    #[test]
    fn the_accessory_tick_toggles_the_visibility() {
        let mut app = inv_app();
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let show = ui::inventory::ExtraAccessoryShow::of(app.player.as_ref());
        let base_y = ui::inventory::equip_page_base_y(sh, app.main_m_h(), show);
        let tick = ui::inventory::accessory_tick_rects(screen, base_y, (16.0, 16.0), show);
        let (idx, rect) = tick[0];
        assert_eq!(idx, 3, "the first tick belongs to the first accessory");
        app.mouse_pos = Vec2::new(rect[0] + 2.0, rect[1] + 2.0);
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(
            app.player.as_ref().unwrap().hide_visible_accessory[idx],
            "the tick flipped"
        );
        assert_eq!(app.audio.played_count(), before + 1, "`PlaySound(12)`");
        // Pressing it again shows the accessory.
        app.mouse_pos = Vec2::new(rect[0] + 2.0, rect[1] + 2.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(!app.player.as_ref().unwrap().hide_visible_accessory[idx]);
        // `Main.mouseItem.IsAir` (`:42525`): with a stack on the cursor the tick
        // is dead and the press falls through to the slot behind it.
        app.mouse_item = slot(3, 5);
        app.mouse_pos = Vec2::new(rect[0] + 2.0, rect[1] + 2.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(!app.player.as_ref().unwrap().hide_visible_accessory[idx]);
    }

    /// `Main.cs:42518-42540` only exists on the equipment page: the misc page
    /// (`EquipPage == 2`) draws no accessory column, so no tick fires there.
    #[test]
    fn the_misc_page_has_no_accessory_ticks() {
        // Only the equipment page (`EquipPage == 0`) draws the accessory column:
        // the misc page (2, `Main.cs:41172`) and the housing page (1, `:41368`)
        // both replace it, so neither can flip a hide flag through the tick box.
        for page in [2i32, 1] {
            let mut app = inv_app();
            app.equip_page = page;
            let (sw, sh) = app.screen_size();
            let screen = Vec2::new(sw, sh);
            let show = ui::inventory::ExtraAccessoryShow::of(app.player.as_ref());
            let base_y = ui::inventory::equip_page_base_y(sh, app.main_m_h(), show);
            let (_, rect) =
                ui::inventory::accessory_tick_rects(screen, base_y, (16.0, 16.0), show)[0];
            app.mouse_pos = Vec2::new(rect[0] + 2.0, rect[1] + 2.0);
            app.ui_left_press = true;
            app.handle_inventory_clicks();
            assert!(
                !app.player.as_ref().unwrap().hide_visible_accessory[3],
                "page {page} must not toggle the tick"
            );
        }
    }

    /// W4-g21 batch 2 hosts 58/59 — the misc-page pet/light/super-cart ticks
    /// (`Main.cs:42310-42375`): a press flips the flag, cues `PlaySound(12)`
    /// and is consumed before the misc slot grid; a held stack keeps them inert.
    #[test]
    fn w4_g21_the_misc_ticks_toggle_pet_light_and_super_cart() {
        let mut app = inv_app();
        app.equip_page = ui::inventory::EQUIP_PAGE_MISC;
        let (sw, sh) = app.screen_size();
        let base_y = ui::inventory::equip_page_base_y(
            sh,
            app.main_m_h(),
            ui::inventory::ExtraAccessoryShow::of(app.player.as_ref()),
        );
        let tick = (16.0, 16.0);
        // The pet tick (row 0).
        let pet = ui::inventory::misc_tick_pos(sw, base_y, 0);
        app.mouse_pos = Vec2::new(pet.x + 2.0, pet.y + 2.0);
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(app.player.as_ref().unwrap().hide_misc[0], "the pet hid");
        assert_eq!(app.audio.played_count(), before + 1, "`PlaySound(12)` (`:42335`)");
        // The light tick (row 1).
        let light = ui::inventory::misc_tick_pos(sw, base_y, 1);
        app.mouse_pos = Vec2::new(light.x + 2.0, light.y + 2.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(app.player.as_ref().unwrap().hide_misc[1]);
        // The super-cart tick (row 2) needs `unlockedSuperCart`.
        app.player.as_mut().unwrap().unlocked_super_cart = true;
        let cart = ui::inventory::super_cart_tick_pos(sw, base_y, tick);
        app.mouse_pos = Vec2::new(cart.x + 2.0, cart.y + 2.0);
        let enabled_before = app.player.as_ref().unwrap().enabled_super_cart;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(
            app.player.as_ref().unwrap().enabled_super_cart,
            !enabled_before,
            "the cart flipped (`:42359`)"
        );
        // A held stack keeps every tick inert (`Main.mouseItem.IsAir`, `:42314`).
        app.mouse_item = slot(3, 5);
        app.mouse_pos = Vec2::new(pet.x + 2.0, pet.y + 2.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(app.player.as_ref().unwrap().hide_misc[0], "no flip while holding");
    }

    /// `Main.cs:43920-44002` + `:43996-44000`: a press on a page tab sets
    /// `EquipPageSelected`, the drawn page follows it on the next frame, and the
    /// next frame's `SelectEquipPage` joins in without an item held.
    #[test]
    fn page_tab_click_switches_the_equipment_page() {
        let mut app = inv_app();
        let (sw, _sh) = app.screen_size();
        let screen = Vec2::new(sw, app.screen_size().1);
        let y = 174.0 + app.main_m_h() - 32.0;
        // The test harness loads no atlas, so stand in the native tab sheet
        // (the `UI/DisplaySlots_*` cells are 22x18 in the retail XNB).
        for i in [2usize, 4, 8] {
            app.lookups.page_icons[i] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: 22,
                height: 18,
                plain_frame: (0, 0),
            });
        }
        let sizes = ui::chrome::page_tab_sizes(&app.lookups);
        assert_eq!(sizes[0], (22.0, 18.0));
        // Tab index 0 is `EquipPageSelected = 2` (the misc page).
        let tab2 = Vec2::new(ui::chrome::page_tab_x(screen.x, 0) + 4.0, y + 4.0);
        app.mouse_pos = tab2;
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip_page_selected, 2);
        assert_eq!(app.audio.played_count(), before + 1, "`PlaySound(10)`");
        // The frame tail resolves `EquipPage` from the empty cursor stack.
        app.resolve_equip_page();
        assert_eq!(app.equip_page, 2, "`:43999` falls back to the selection");
        // Pressing the same tab again falls back to page 0 (`:43982-43989`).
        app.mouse_pos = tab2;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip_page_selected, 0);
        app.resolve_equip_page();
        assert_eq!(app.equip_page, 0);
    }

    /// `ItemSlot.SelectEquipPage` (`ItemSlot.cs:4657-4687`): holding a piece of
    /// armour forces page 0 even when the misc page was selected.
    #[test]
    fn held_armour_forces_the_equipment_page() {
        let mut app = inv_app();
        app.equip_page_selected = 2;
        let armour = (0u16..6196)
            .find(|&k| crate::itemdata::ITEMS[k as usize].head_slot != -1)
            .expect("a helmet exists");
        app.mouse_item = slot(armour, 1);
        app.resolve_equip_page();
        assert_eq!(app.equip_page, 0, "`:4682-4685`");
        // Dropping the stack restores the selection.
        app.mouse_item = crate::item::EMPTY_SLOT;
        app.resolve_equip_page();
        assert_eq!(app.equip_page, 2);
    }

    /// `Main.cs:43926`: tab 2's gate is `mouseItem.stack < 1 || mouseItem.dye > 0`
    /// — a held non-dye stack is refused, a held dye is accepted. Tabs 1 and 3
    /// (`:43938`/`:43950`) take `mouseItem.stack < 1` only, so a held dye is
    /// refused there.
    #[test]
    fn a_held_stack_refuses_the_page_tabs() {
        let mut app = inv_app();
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let y = 174.0 + app.main_m_h() - 32.0;
        // The harness loads no atlas: stand in the native 22x18 tab sheets so
        // `page_tab_sizes` is non-zero and the hit boxes are live.
        for i in [2usize, 4, 8] {
            app.lookups.page_icons[i] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: 22,
                height: 18,
                plain_frame: (0, 0),
            });
        }
        let tab2 = Vec2::new(ui::chrome::page_tab_x(screen.x, 0) + 4.0, y + 4.0);
        let tab1 = Vec2::new(ui::chrome::page_tab_x(screen.x, 1) + 4.0, y + 4.0);
        let tab3 = Vec2::new(ui::chrome::page_tab_x(screen.x, 2) + 4.0, y + 4.0);
        // A held non-dye stack (Stone Block, `dye = 0`) is refused on tab 2.
        app.mouse_item = slot(3, 5);
        app.mouse_pos = tab2;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip_page_selected, 0, "the press was refused");
        // A held dye (Red Dye, `dye = 1`) is accepted on tab 2.
        app.mouse_item = slot(1007, 1);
        app.mouse_pos = tab2;
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip_page_selected, 2, "a held dye selects the misc tab");
        assert_eq!(app.audio.played_count(), before + 1, "`PlaySound(10)`");
        // Tabs 1 and 3 refuse the held dye (`stack < 1` only).
        for (tab, at) in [(1, tab1), (3, tab3)] {
            app.equip_page_selected = 0;
            app.mouse_item = slot(1007, 1);
            app.mouse_pos = at;
            app.ui_left_press = true;
            app.handle_inventory_clicks();
            assert_eq!(app.equip_page_selected, 0, "tab {tab} refuses a held dye");
        }
    }

    /// c0693-c0695 (`Main.cs:42231-42240`): with both extra accessory rows on a
    /// short screen `num20` collapses by `(int)(56 * 0.85 * 1) = 47` px before
    /// `DrawPageIcons(num20 - 32)`; the tab hitbox follows
    /// `equip_page_base_y`, not the raw `174 + mH`.
    #[test]
    fn c0693_page_tab_click_follows_the_collapsed_base_y() {
        let mut app = inv_app();
        {
            let p = app.player.as_mut().unwrap();
            p.extra_accessory = true;
            p.buffs.expert_mode = true;
            p.buffs.master_mode = true;
        }
        let show = ui::inventory::ExtraAccessoryShow::of(app.player.as_ref());
        assert_eq!(show.count(), 2, "both extra accessory rows shown");
        let (sw, sh) = app.hud_screen_size();
        assert!(sh < 950.0, "the collapse needs a short screen");
        for i in [2usize, 4, 8] {
            app.lookups.page_icons[i] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: 22,
                height: 18,
                plain_frame: (0, 0),
            });
        }
        let y = ui::inventory::equip_page_base_y(sh, app.main_m_h(), show) - 32.0;
        let uncollapsed = 174.0 + app.main_m_h() - 32.0;
        assert_eq!(y, uncollapsed - 47.0, "`(int)(56 * 0.85 * 1)` = 47");
        // The collapsed bar: tab 2 (index 0) is hit and selected.
        app.mouse_pos = Vec2::new(ui::chrome::page_tab_x(sw, 0) + 4.0, y + 4.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip_page_selected, 2, "tab 2 hit at the collapsed y");
        // The old uncollapsed y no longer hits a tab.
        let mut app = inv_app();
        {
            let p = app.player.as_mut().unwrap();
            p.extra_accessory = true;
            p.buffs.expert_mode = true;
            p.buffs.master_mode = true;
        }
        for i in [2usize, 4, 8] {
            app.lookups.page_icons[i] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: 22,
                height: 18,
                plain_frame: (0, 0),
            });
        }
        app.mouse_pos = Vec2::new(ui::chrome::page_tab_x(sw, 0) + 4.0, uncollapsed + 4.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip_page_selected, 0, "no tab at the old y");
    }

    /// `Main.cs:43810-43828`: a press on the toggle flips `hostile`, arms the
    /// 300-tick cooldown and plays `SoundEngine.PlaySound(12)`. A second press
    /// inside the cooldown does nothing.
    #[test]
    fn pvp_toggle_click_flips_hostile_under_the_cooldown() {
        let mut app = pvp_app();
        let (toggle, _) = pvp_points(&app);
        app.mouse_pos = toggle;
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(app.player.as_ref().unwrap().hostile, "the toggle flipped");
        assert_eq!(app.team_cooldown, ui::chrome::TEAM_COOLDOWN_LEN);
        assert_eq!(app.audio.played_count(), before + 1, "the Menu_Tick cue");
        // Inside the cooldown the gate refuses (`:43822`'s `teamCooldown == 0`).
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(app.player.as_ref().unwrap().hostile, "still flipped once");
    }

    /// `Main.cs:43850-43896`: a press on a team cell sets `team`, and pressing
    /// the player's own team is refused by `player.team != i`.
    #[test]
    fn team_cell_click_sets_the_team_and_refuses_the_same_one() {
        let mut app = pvp_app();
        let (_, team0) = pvp_points(&app);
        // Team 0 is where the player already stands — refused, no cooldown.
        app.mouse_pos = team0;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().team, 0);
        assert_eq!(app.team_cooldown, 0, "nothing happened, no cooldown armed");
        // The next cell along (`i = 1`, +20 px on x) is Red.
        app.mouse_pos = team0 + Vec2::new(20.0, 0.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().team, 1, "joined the Red team");
        assert_eq!(app.team_cooldown, ui::chrome::TEAM_COOLDOWN_LEN);
    }

    /// c0689-c0692 (`Main.cs:43897-43904`): a single-player team-cell click on
    /// a Team-Based Spawns world runs `Player.Spawn(TeamSwap)` (immunity 60,
    /// velocity zeroed, `:38015`/`:37988-37989`); without the seed the click
    /// only writes `team`.
    #[test]
    fn c0689_sp_team_click_runs_the_teamswap_spawn_with_the_seed() {
        let mut app = pvp_app();
        app.world.extra_spawn_points = vec![(100, 120), (40, 100)];
        let (_, team0) = pvp_points(&app);
        app.mouse_pos = team0 + Vec2::new(20.0, 0.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.team, 1, "the team write still lands");
        assert_eq!(p.immune_time, 0, "no seed: no Spawn(TeamSwap)");
        let mut app = pvp_app();
        app.world
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS);
        app.world.extra_spawn_points = vec![(100, 120), (40, 100)];
        {
            let p = app.player.as_mut().unwrap();
            p.immune_time = 0;
            p.vx = 3.0;
            p.vy = 4.0;
        }
        let (_, team0) = pvp_points(&app);
        app.mouse_pos = team0 + Vec2::new(20.0, 0.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.team, 1);
        assert_eq!(p.immune_time, 60, "Player.cs:38015 TeamSwap immunity");
        assert_eq!((p.vx, p.vy), (0.0, 0.0), "velocity zeroed (`:37988-37989`)");
    }

    /// The cooldown decays once per frame (`Main.cs:17323-17326`) and never
    /// below zero.
    #[test]
    fn team_cooldown_decays_per_frame() {
        let mut app = pvp_app();
        // The in-world frame ticks the growth walker (`WorldGen.cs:71619`),
        // whose pick range the 8x8 flow stub inverts; use a real-scale world.
        crate::app::flow::front_flow_tests::install_frame_world(&mut app);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.team_cooldown = 2;
        app.frame();
        assert_eq!(app.team_cooldown, 1);
        app.frame();
        assert_eq!(app.team_cooldown, 0);
        app.frame();
        assert_eq!(app.team_cooldown, 0, "clamped at zero");
    }

    /// The icons are inert while the gates are closed (`Main.netMode != 1`
    /// without the pin, `Main.cs:3121`).
    #[test]
    fn pvp_click_is_inert_without_the_gates() {
        let mut app = inv_app();
        let (toggle, team0) = pvp_points(&app);
        app.mouse_pos = toggle;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(!app.player.as_ref().unwrap().hostile);
        app.mouse_pos = team0 + Vec2::new(20.0, 0.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().team, 0);
    }

    // ------------------------------------------------------------------
    // S1-H-5 — the equipment columns and the right-click equip ladder
    // ------------------------------------------------------------------

    /// Inside the inventory grid's cell (0, 0).
    const INV_SLOT_0: Vec2 = Vec2::new(48.0, 48.0);

    /// The pointer over the cell `(context, index)` of `page`, found through
    /// the same `equip_cell_at` the click dispatch resolves the press with.
    fn equip_mouse(app: &App, page: i32, context: i32, idx: usize) -> Vec2 {
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let m_h = app.main_m_h();
        let cell = app.lookups.ui_back.map_or(52.0, |b| b.width as f32);
        let show = ui::inventory::ExtraAccessoryShow::of(app.player.as_ref());
        for y in 0..sh as i32 {
            for x in sw as i32 - 240..sw as i32 {
                let p = Vec2::new(x as f32, y as f32);
                if ui::inventory::equip_cell_at(p, screen, m_h, page, cell, show)
                    == Some((context, idx))
                {
                    return p;
                }
            }
        }
        panic!("no cell ({context}, {idx}) on equip page {page}");
    }

    /// L5-5 — `mouse_interface_now` must see the equipment columns, the page
    /// tabs, the PVP/team icons and the reforge block. Vanilla sets
    /// `Player.mouseInterface` from those draw-time hover boxes
    /// (`Main.cs:42542-42620`, `:43926-43963`, `:43810-43858`,
    /// `:42650-42772`), which is the only gate `Player.cs:31528` has against
    /// mining/placing through the open inventory.
    #[test]
    fn l5_5_mouse_interface_covers_equipment_pvp_and_reforge() {
        let mut app = inv_app();
        // An equipped-armour cell (ctx 8, index 0).
        app.mouse_pos = equip_mouse(&app, 0, 8, 0);
        assert!(app.mouse_interface_now(), "the armour column blocks world use");
        // A page tab (`Main.DrawPageIcons`). The harness loads no atlas, so
        // seed the native 22x18 tab sheets as `page_tab_click_switches_the_equipment_page`
        // does, otherwise `page_tab_sizes` is all zeros and the hit test can
        // never fire.
        for i in [2usize, 4, 8] {
            app.lookups.page_icons[i] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: 22,
                height: 18,
                plain_frame: (0, 0),
            });
        }
        let (sw, _) = app.screen_size();
        let tab_mouse = Vec2::new(
            ui::chrome::page_tab_x(sw, 1) + 4.0,
            174.0 + app.main_m_h() - 30.0,
        );
        let tab = ui::chrome::page_tab_hit(
            Vec2::new(sw, app.screen_size().1),
            174.0 + app.main_m_h() - 32.0,
            tab_mouse,
            (0, 0),
            false,
            ui::chrome::page_tab_sizes(&app.lookups),
            false,
        );
        assert!(tab.is_some(), "the middle tab hit box is live");
        app.mouse_pos = tab_mouse;
        assert!(app.mouse_interface_now(), "the page tabs block world use");
        // A blank point outside every interface surface.
        app.mouse_pos = Vec2::new(300.0, 500.0);
        assert!(!app.mouse_interface_now(), "empty world space stays free");
        // PVP toggle — only under the `ShouldPVPDraw` gate (`netMode == 1`,
        // or the `TR_PVP` pin the app helper holds open).
        let mut pvp = pvp_app();
        let (toggle, _) = pvp_points(&pvp);
        pvp.mouse_pos = toggle;
        assert!(pvp.mouse_interface_now(), "the PVP icon blocks world use");
        let mut gated = inv_app();
        let (toggle, _) = pvp_points(&gated);
        gated.mouse_pos = toggle;
        assert!(!gated.mouse_interface_now(), "no PVP draw outside a client");
        // The reforge input slot + button (`Main.InReforgeMenu`).
        let mut reforge = inv_app();
        reforge.in_reforge_menu = true;
        let cell = reforge.lookups.ui_back.map_or(52.0, |b| b.width as f32);
        reforge.mouse_pos = Vec2::new(51.0, 271.0);
        assert!(reforge.mouse_interface_now(), "the reforge slot blocks world use");
        assert!(
            ui::inventory::reforge_slot_hit(reforge.mouse_pos, cell),
            "the probe sits in the reforge slot"
        );
        // An EMPTY reforge slot leaves the Apply button inert: the whole
        // button block sits inside `if (reforgeItem.type > 0)`
        // (`Main.cs:42677`), so vanilla neither sets `mouseInterface` nor
        // swallows the click at the bar's centre.
        reforge.mouse_pos = Vec2::new(120.0, 310.0);
        assert!(
            !reforge.mouse_interface_now(),
            "an empty reforge slot leaves the Apply button inert"
        );
        reforge.reforge_slot = slot(1, 1);
        assert!(reforge.mouse_interface_now(), "the reforge button blocks world use");
    }

    /// `ItemSlot.Handle` over `Main.DrawInventory`'s armour column
    /// (`Main.cs:42543`) -> `PickItemMovementAction` action 1 (`:1508-1516`)
    /// -> the `:1032-1056` place-one arm.
    #[test]
    fn s1_h_5_left_click_equips_into_the_armour_column() {
        let mut app = inv_app();
        app.mouse_item = slot(89, 1);
        app.mouse_pos = equip_mouse(&app, 0, 8, 0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[0], slot(89, 1), "the helmet lands in armor[0]");
        assert_eq!(app.mouse_item.count, 0, "the cursor drained");
    }

    /// Action 2 (`:1538-1543` + `:1093-1190`): the dye column takes a dye and
    /// refuses everything else.
    #[test]
    fn s1_h_5_the_dye_column_takes_dye_only() {
        let mut app = inv_app();
        app.mouse_item = slot(4, 1);
        app.mouse_pos = equip_mouse(&app, 0, 12, 0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.dye[0].count, 0, "a sword is no dye");
        assert_eq!(app.mouse_item.kind, 4, "the cursor keeps it");
        app.mouse_item = slot(1007, 1);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.dye[0], slot(1007, 1), "the red dye goes in");
        assert_eq!(app.mouse_item.count, 0);
    }

    /// Right-press the grid's first cell with a single `kind` in it —
    /// `RightClick`'s paced-pickup arm (`:1678-1691`).
    fn right_click_grid0(kind: u16) -> App {
        let mut app = inv_app();
        // Seed a non-zero selection (1 = housing) so `SwapEquip`'s
        // `Main.EquipPageSelected` write (`ItemSlot.cs:3308`, `:3318-3356`,
        // `:3374`) is observable.
        app.equip_page_selected = 1;
        app.inventory[0] = slot(kind, 1);
        app.mouse_pos = INV_SLOT_0;
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        app
    }

    /// `SwapEquip`'s arm ladder (`ItemSlot.cs:3295-3384`) through the grid
    /// right-click, and `Main.EquipPageSelected` following the item.
    #[test]
    fn s1_h_5_right_click_swaps_the_equipment_rows() {
        let a = right_click_grid0(89);
        assert_eq!(a.equip.armor[0], slot(89, 1), "helmet -> armor[0]");
        assert_eq!(a.inventory[0].count, 0, "the grid cell emptied");
        assert_eq!(a.equip_page_selected, 0, "`:3374` ArmorSwap reset the page");

        let a = right_click_grid0(1007);
        assert_eq!(a.equip.dye[0], slot(1007, 1), "dye -> dye[0]");
        assert_eq!(a.dye_swap_counter, 1, "`:3589` advanced");
        assert_eq!(a.equip_page_selected, 0, "`:3308` DyeSwap reset the page");

        let a = right_click_grid0(84);
        assert_eq!(a.equip.misc_equips[4], slot(84, 1), "grapple -> misc[4]");
        assert_eq!(
            a.equip_page_selected,
            crate::ui::inventory::EQUIP_PAGE_MISC,
            "`:3318`"
        );

        let a = right_click_grid0(1914);
        assert_eq!(a.equip.misc_equips[3], slot(1914, 1), "mount -> misc[3]");
        let a = right_click_grid0(2343);
        assert_eq!(a.equip.misc_equips[2], slot(2343, 1), "minecart -> misc[2]");
        let a = right_click_grid0(115);
        assert_eq!(a.equip.misc_equips[1], slot(115, 1), "light pet -> misc[1]");
        let a = right_click_grid0(603);
        assert_eq!(a.equip.misc_equips[0], slot(603, 1), "vanity pet -> misc[0]");

        // A plain sword has no arm: the ladder falls through to the paced
        // pickup (`:1678-1691`) and the sword rides the cursor.
        let a = right_click_grid0(4);
        assert_eq!(a.inventory[0].count, 0, "picked up, not equipped");
        assert_eq!(a.mouse_item, slot(4, 1));
        assert_eq!(a.equip.misc_equips[0].count, 0);
    }

    /// `SwapEquip`'s `SwapClearFavorite` (`ItemSlot.cs:1237-1242`): the port's
    /// positional favourite table drops the cell the item left.
    #[test]
    fn s1_h_5_the_swap_clears_the_grid_favourite() {
        let mut app = inv_app();
        app.inventory[0] = slot(89, 1);
        app.favorite_slots.push(0);
        app.mouse_pos = INV_SLOT_0;
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[0].kind, 89);
        assert!(!app.is_favorite(0), "the favourite cleared with the move");
    }

    /// c0046 — every equip replacement clears the target cell's loadout-share
    /// bit (`SwapClearFavorite` `ItemSlot.cs:1237-1242` on `ArmorSwap` `:3660`
    /// / `DyeSwap` `:3587`; `MouseItemSwap` `:1230-1234` on the LeftClick
    /// equip actions; `SwapVanityEquip` `:1856` both cells).
    #[test]
    fn equip_swaps_clear_the_loadout_share_flags() {
        // Left-click equip swap (action 1, ctx 8 idx 0).
        let mut app = inv_app();
        app.equip.armor[0] = slot(90, 1);
        assert!(app.toggle_loadout_share(8, 0));
        app.equip_share_flags |= 1 << 1; // unrelated slot stays set
        app.mouse_item = slot(91, 1);
        app.mouse_pos = equip_mouse(&app, 0, 8, 0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[0], slot(91, 1), "the swap ran");
        assert!(!app.equip_slot_shared(8, 0), "the target share cleared");
        assert_eq!(app.equip_share_flags & (1 << 1), 1 << 1, "neighbour untouched");

        // Left-click dye swap (action 2, ctx 12 idx 0).
        let mut app = inv_app();
        app.equip.dye[0] = slot(1007, 1);
        assert!(app.toggle_loadout_share(12, 0));
        app.mouse_item = slot(1008, 1);
        app.mouse_pos = equip_mouse(&app, 0, 12, 0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.dye[0], slot(1008, 1));
        assert!(!app.equip_slot_shared(12, 0), "the dye share cleared");

        // Grid right-click SwapEquip into an occupied armor cell (`:3660`).
        let mut app = inv_app();
        app.equip.armor[0] = slot(89, 1);
        app.equip_share_flags |= 1 << 0;
        app.inventory[0] = slot(90, 1);
        app.mouse_pos = INV_SLOT_0;
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[0], slot(90, 1), "the grid item equipped");
        assert!(!app.equip_slot_shared(8, 0), "the worn share cleared");

        // Vanity swap (`:1856`): BOTH cells clear.
        let mut app = inv_app();
        app.equip.armor[0] = slot(89, 1);
        app.equip.armor[10] = slot(237, 1);
        app.equip_share_flags |= (1 << 0) | (1 << 10);
        app.mouse_pos = equip_mouse(&app, 0, 9, 10);
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[0], slot(237, 1));
        assert_eq!(app.equip.armor[10], slot(89, 1));
        assert_eq!(app.equip_share_flags & ((1 << 0) | (1 << 10)), 0, "both cleared");

        // Right-click pickup empties a shared single item (`PickupItemIntoMouse`
        // `:1721-1724` `inv[slot] = new Item()`): the cell's flag clears.
        let mut app = inv_app();
        app.equip.armor[0] = slot(90, 1);
        assert!(app.toggle_loadout_share(8, 0));
        app.mouse_pos = equip_mouse(&app, 0, 8, 0);
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item.kind, 90, "one item picked up");
        assert_eq!(app.equip.armor[0], EMPTY_SLOT, "the cell drained");
        assert!(!app.equip_slot_shared(8, 0), "the emptied cell's share cleared");
    }

    /// `RightClick`'s context 9/11 arm (`ItemSlot.cs:1656-1662`) -> `SwapVanityEquip`
    /// (`:1845-1877`): the vanity row and its real counterpart trade.
    #[test]
    fn s1_h_5_right_click_swaps_a_vanity_row() {
        let mut app = inv_app();
        app.equip.armor[0] = slot(89, 1);
        app.equip.armor[10] = slot(237, 1);
        app.mouse_pos = equip_mouse(&app, 0, 9, 10);
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[0], slot(237, 1), "the real row");
        assert_eq!(app.equip.armor[10], slot(89, 1), "the vanity row");
    }

    // ------------------------------------------------------------------
    // S1-P-i48 — the accessory equip interaction fixes.
    // ------------------------------------------------------------------

    /// `CanEquipInArmorSlot`'s duplicate half (`ItemSlot.cs:1444-1455`)
    /// through the click: a second Copper Watch refuses every OTHER real
    /// accessory slot, but its own occupied slot still takes the one-for-one
    /// swap (`LeftClick` action 1, `:1020-1023`).
    #[test]
    fn s1_p_i48_a_duplicate_accessory_refuses_the_other_slots() {
        let mut app = inv_app();
        app.equip.armor[3] = slot(15, 1);
        app.mouse_item = slot(15, 1);
        // Slot 4 is refused — the collision is at slot 3, not here.
        app.mouse_pos = equip_mouse(&app, 0, 10, 4);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[4].count, 0, "the duplicate refused");
        assert_eq!(app.mouse_item, slot(15, 1), "the cursor keeps it");
        // The collision slot itself accepts the placement
        // (`CanEquipAccessoryInSlot` `:3556-3562` — `slot == collisionSlot`); a
        // DIFFERENT prefix makes `IsNotTheSameAs` true (`Item.cs:42039-42046`)
        // so the one-for-one swap (`:1020-1023`) runs.
        app.mouse_item = prefixed(15, 1, 65);
        app.mouse_pos = equip_mouse(&app, 0, 10, 3);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[3], prefixed(15, 1, 65), "the swap ran");
        assert_eq!(app.mouse_item, slot(15, 1), "the old watch came back");
    }

    /// The vanity column's duplicate half (`ItemSlot.cs:1452-1455`): a
    /// vanity placement refuses when the REAL column already wears the same
    /// kind (`HasSameItemInSlot(check, AccSlots)`). The show+stats pair is
    /// the RIGHT-click `ArmorSwap` path's business (`:3614` checks the
    /// opposite column only), not the left-click gate's.
    #[test]
    fn s1_p_i48_the_vanity_column_refuses_a_worn_real_accessory() {
        let mut app = inv_app();
        app.equip.armor[3] = slot(15, 1);
        app.mouse_item = slot(15, 1);
        app.mouse_pos = equip_mouse(&app, 0, 11, 13);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[13].count, 0, "`:1452-1455` HasSameItemInSlot(AccSlots)");
        assert_eq!(app.mouse_item, slot(15, 1));
    }

    /// `CanEquipBothAccessories`' two-wings arm (`ItemSlot.cs:3482-3489`)
    /// through the right-click ladder: with Demon Wings worn, a right-click
    /// on Angel Wings lands on the WORN wing's slot (the collision target,
    /// `ArmorSwap` `:3634-3639`) — it swaps the wings, never doubles them.
    #[test]
    fn s1_p_i48_the_second_wings_pair_swaps_the_worn_slot() {
        let mut app = inv_app();
        app.equip.armor[3] = slot(492, 1);
        app.inventory[0] = slot(493, 1);
        app.mouse_pos = INV_SLOT_0;
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[3], slot(493, 1), "the wings swapped");
        assert_eq!(app.inventory[0], slot(492, 1), "the old wings came back");
        assert_eq!(app.equip.armor[4].count, 0, "no second pair");
    }

    /// The left-click gate refuses the second wings pair in another slot
    /// (`CanEquipAccessoryInSlot` over the wings collision).
    #[test]
    fn s1_p_i48_the_left_click_refuses_a_second_wings_pair() {
        let mut app = inv_app();
        app.equip.armor[3] = slot(492, 1);
        app.mouse_item = slot(493, 1);
        app.mouse_pos = equip_mouse(&app, 0, 10, 4);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[4].count, 0);
        assert_eq!(app.mouse_item, slot(493, 1));
    }

    /// `TryItemSwap` through the grid right-click (`ItemSlot.cs:1646-1653`):
    /// an Ammo Cycler cycles its mode IN PLACE instead of equipping, plays
    /// the Unlock cue (`AfterItemSwap`, `ItemSlot.cs:1975-1987`: `PlaySound(22)`
    /// at `:1979`), arms `stackSplit = 30` (`:1985`) and consumes the press
    /// edge (`:1986`).
    #[test]
    fn s1_p_i48_right_click_cycles_the_ammo_cycler_in_place() {
        let mut app = inv_app();
        app.inventory[0] = slot(6168, 1);
        app.mouse_pos = INV_SLOT_0;
        let before = app.audio.played_count();
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[0].kind, 6169, "6168 -> 6169 (`:1973-1976`)");
        assert_eq!(app.equip.armor[3].count, 0, "NOT equipped");
        assert_eq!(app.stack_split, 30, "`:1985`");
        assert!(!app.ui_right_press, "`:1986` consumed the edge");
        assert_eq!(app.audio.played_count(), before + 1, "one cue");
        // The full cycle returns to the start.
        for expect in [6193u16, 6194, 6168] {
            app.ui_right_press = true;
            app.handle_inventory_clicks();
            assert_eq!(app.inventory[0].kind, expect);
        }
    }

    /// The same cycle on a WORN cycler (ctx 10, `canItemSwapAt[10]`,
    /// `ItemSlot.cs:427`): the mode changes in the accessory slot.
    #[test]
    fn s1_p_i48_right_click_cycles_a_worn_cycler() {
        let mut app = inv_app();
        app.equip.armor[3] = slot(6168, 1);
        app.mouse_pos = equip_mouse(&app, 0, 10, 3);
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[3].kind, 6169);
        assert_eq!(app.stack_split, 30);
    }

    /// The busy gates (`ItemSlot.cs:894-898` / `:1622-1625`): while the
    /// swing runs (`App::swing` = `itemAnimation > 0`) neither button moves
    /// equipment; the use cooldown (`App::item_time`) blocks the left only.
    #[test]
    fn s1_p_i48_the_swing_blocks_the_equip_clicks() {
        let mut app = inv_app();
        app.mouse_item = slot(89, 1);
        app.mouse_pos = equip_mouse(&app, 0, 8, 0);
        app.swing = 0.2;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[0].count, 0, "the swing refused the left");
        assert_eq!(app.mouse_item, slot(89, 1));
        // The right-click pickup is refused too (`:1622-1625`).
        app.mouse_item = EMPTY_SLOT;
        app.equip.armor[0] = slot(89, 1);
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[0], slot(89, 1), "the swing refused the right");
        assert_eq!(app.mouse_item.count, 0);
        // itemTime alone blocks the LEFT (`:895`'s `itemTime != 0`).
        app.swing = 0.0;
        app.item_time = 0.1;
        app.mouse_item = slot(80, 1);
        app.mouse_pos = equip_mouse(&app, 0, 8, 1);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[1].count, 0, "itemTime refused the left");
        // ... but not the right (`:1622` reads itemAnimation only).
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = equip_mouse(&app, 0, 8, 0);
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(89, 1), "the right still picks up");
    }

    /// The Demon Heart unlock through the ladder (S1-P-i48): with rows 3..=7
    /// full, a new accessory falls back to row 3 while locked
    /// (`IsItemSlotUnlockedAndUsable`, `Player.cs:12656-12681`), and lands on row 8
    /// once `extraAccessory` + expert mode arm — the SAME gate the sim's
    /// grant loop reads (`Player.cs:18387-18393`).
    #[test]
    fn s1_p_i48_the_demon_heart_opens_row_eight_to_the_ladder() {
        let mut app = inv_app();
        // Real accessories (Copper Watch, Silver Watch, Aglet, Demon/Angel Wings).
        for (i, kind) in [15u16, 16, 285, 492, 493].into_iter().enumerate() {
            app.equip.armor[3 + i] = slot(kind, 1);
        }
        app.inventory[0] = slot(212, 1);
        app.mouse_pos = INV_SLOT_0;
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[3], slot(212, 1), "locked: the :3643 fallback");
        assert_eq!(app.inventory[0].kind, 15, "the old row-3 item came back");
        // Unlock and retry with a fresh accessory (Depth Meter 18 — 285 Aglet
        // is still worn in slot 5, so `ArmorSwap`'s `HasSameItemInSlot` guard
        // would collide there instead of scanning on, `ItemSlot.cs:3614`).
        let p = app.player.as_mut().unwrap();
        p.extra_accessory = true;
        p.buffs.expert_mode = true;
        app.inventory[0] = slot(18, 1);
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[8], slot(18, 1), "row 8 joined the scan");
        assert_eq!(app.inventory[0].count, 0);
    }

    /// S1-P-i48 — the ctx-3 chest `RightClick` ladder (`ItemSlot.cs:1663-1675`
    /// with `canItemSwapAt[3]` `:426`): a single wearable in a chest cell
    /// right-clicks into its equipment row on the press edge (the `SwapEquip`
    /// arm, `:3371-3378` -> `ArmorSwap`), NOT onto the cursor.
    #[test]
    fn s1_p_i48_the_chest_cell_right_click_equips_a_wearable() {
        let mut app = chest_app(vec![slot(15, 1)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.place_down = true;
        app.ui_right_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(app.equip.armor[3], slot(15, 1), "the ladder equipped it");
        assert_eq!(chest::chest_slot(&app.world_chests, 0, 0), Some(EMPTY_SLOT));
        assert_eq!(app.mouse_item.count, 0, "not a pickup");
        // The `HasItemSwap` cycle comes FIRST (`:1646-1653`): a chest cycler
        // changes mode in place instead of equipping.
        let mut app = chest_app(vec![slot(6168, 1)]);
        app.mouse_pos = CHEST_SLOT_0;
        app.place_down = true;
        app.ui_right_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(
            chest::chest_slot(&app.world_chests, 0, 0),
            Some(slot(6169, 1)),
            "cycled, not equipped"
        );
        assert_eq!(app.equip.armor[3].count, 0);
        assert_eq!(app.stack_split, 30, "`AfterItemSwap` `:1985`");
    }

    /// S1-P-i53 — the accessory vanity pair swaps through the ctx-11 arm
    /// too (`ItemSlot.cs:1656-1662`): a real accessory in `armor[3]` and a
    /// vanity one in `armor[13]` trade on the vanity cell's right-click —
    /// `CanEquipAccessoryInSlot` (`:3556-3562`) admits the swap while no
    /// OTHER slot carries an incompatible accessory.
    #[test]
    fn s1_p_i53_right_click_swaps_the_accessory_vanity_pair() {
        let mut app = inv_app();
        app.equip.armor[3] = slot(15, 1); // Copper Watch — real accessory
        app.equip.armor[13] = slot(16, 1); // Silver Watch — vanity accessory
        app.mouse_pos = equip_mouse(&app, 0, 11, 13);
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.armor[3], slot(16, 1), "the real row took the Silver Watch");
        assert_eq!(app.equip.armor[13], slot(15, 1), "the vanity row the watch");
    }

    /// S1-P-i53 — the ammo row (ctx 2) has NO `SwapEquip` arm: the C#'s
    /// `:1663-1675` switch covers contexts 0/3/4/32 only (`InventoryAmmo =
    /// 2`, `ItemSlot.cs:41`), so a single ammo stack right-clicks into the
    /// paced pickup — no "quick-equip" jump exists in the source.
    #[test]
    fn s1_p_i53_the_ammo_row_right_click_only_splits() {
        let mut app = inv_app();
        app.equip.ammo[0] = slot(40, 1); // Wooden Arrow
        app.mouse_pos = AMMO_SLOT_0;
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item, slot(40, 1), "one onto the cursor (`:1687`)");
        assert_eq!(app.equip.ammo[0].count, 0, "the cell drained, nothing equipped");
        assert_eq!(app.equip_page_selected, 0, "no equip-page jump");
    }

    /// F452/c0050 — the search hit tests follow the ACTIVE station filter's
    /// title (`NewCraftingUI.UpdateText`, `NewCraftingUI.cs:419-428`): the bar
    /// is right-aligned and inset by the title, so with a filter open the
    /// title strip left of the drawn bar is NOT the search area, while the
    /// drawn magnifier still toggles input and cues.
    #[test]
    fn crafting_search_hits_use_the_active_filter_title_layout() {
        let filter = crate::craft::CraftingFilter::Station { tile: 18, style: 0 };
        let mut app = flow_app(None, vec![], vec![]);
        app.crafting_open = true;
        app.inventory_open = true;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.craft_filter = Some(filter);
        // The station stays adjacent or `CanRemainOpen` closes the panel
        // (`NewCraftingUI.cs:655-660` / `:110-113`).
        let (bx, by) = {
            let p = app.player.as_ref().unwrap();
            ((p.x / 16.0) as i32 + 2, (p.y / 16.0) as i32)
        };
        let ti = app.world.index(bx, by);
        app.world.tiles[ti].kind = 18;
        app.world.tiles[ti].flags |= tr_core::tile::FLAG_ACTIVE;
        let (sw, sh) = app.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let ui_scale = app.hud_ui_scale();
        let unfiltered = ui::crafting::layout(
            screen,
            ui::crafting::title_width_for(&app.lookups, None),
            false,
        );
        let filtered = ui::crafting::layout(
            screen,
            ui::crafting::title_width_for(&app.lookups, Some(&filter)),
            false,
        );
        assert!(
            filtered.search_button[0] > unfiltered.search_button[0] + 22.0,
            "the station title widens, shifting the magnifier past the old button"
        );
        // Prime the panel transition/latches with the pointer off every cell.
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks();
        ui::crafting::set_search_focused(false);
        ui::crafting::set_last_down(None);
        CRAFT_SEARCH_BUTTON_HOVER.with(|c| c.set(false));
        ui::crafting::reset_hover_latches();

        // A press on the title strip (inside the OLD unfiltered magnifier but
        // left of the drawn bar) is not the search area: no `last_down` is
        // recorded (the panel swallow is the only thing a press there does).
        let old_button_center = Vec2::new(
            unfiltered.search_button[0] + 11.0,
            unfiltered.search_button[1] + 11.0,
        );
        app.mouse_pos = old_button_center * ui_scale;
        app.ui_left_press = true;
        let _ = app.handle_crafting_clicks();
        assert!(
            ui::crafting::take_last_down().is_none(),
            "not the search area"
        );
        app.ui_left_press = false;
        assert!(
            !ui::crafting::search_focused(),
            "the title strip never toggles the bar"
        );

        // The drawn magnifier (filtered layout) still toggles input.
        let drawn_button_center = Vec2::new(
            filtered.search_button[0] + 11.0,
            filtered.search_button[1] + 11.0,
        );
        app.mouse_pos = drawn_button_center * ui_scale;
        app.ui_left_press = true;
        assert!(
            app.handle_crafting_clicks(),
            "the drawn magnifier consumed the press"
        );
        app.ui_left_press = false;
        app.ui_left_release = true;
        assert!(app.handle_crafting_clicks(), "the release toggled the bar");
        app.ui_left_release = false;
        assert!(ui::crafting::search_focused(), "the drawn magnifier toggled input on");

        // The magnifier enter cue fires at the DRAWN rect, not the old one.
        CRAFT_SEARCH_BUTTON_HOVER.with(|c| c.set(false));
        ui::crafting::reset_hover_latches();
        ui::crafting::set_last_down(None);
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks();
        let before = app.audio.played_count();
        app.mouse_pos = drawn_button_center * ui_scale;
        app.handle_crafting_clicks();
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "entering the drawn magnifier cues sound 12"
        );
        // And the old (unfiltered) rect is inert.
        CRAFT_SEARCH_BUTTON_HOVER.with(|c| c.set(false));
        ui::crafting::reset_hover_latches();
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.handle_crafting_clicks();
        let before = app.audio.played_count();
        app.mouse_pos = old_button_center * ui_scale;
        app.handle_crafting_clicks();
        assert_eq!(app.audio.played_count(), before, "the title strip never cues");
        ui::crafting::set_search_focused(false);
    }
}

#[cfg(test)]
mod s1_h_7_tests {
    use super::*;
    use crate::craft;

    fn craft_app() -> App {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.crafting_open = true;
        app.inventory_open = true;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app
    }

    /// The mouse over the TORCH recipe's cell (the grid origin + the 44 px
    /// pitch — `ui::crafting::hit_test`'s geometry).
    fn torch_mouse(app: &App) -> Vec2 {
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let adj = craft::scan_adjacent(&app.world, app.player.as_ref().unwrap(), (5, 3));
        let zones = craft::Zones::default();
        let in_range = craft::chests_in_range(
            &app.world,
            app.player.as_ref().unwrap(),
            &app.world_chests,
            false,
            false,
        );
        let available = craft::available(
            &app.inventory,
            &app.equip,
            &app.world_chests,
            &app.player.as_ref().unwrap().banks,
            &in_range,
            &adj,
            &zones,
            None,
            None,
        );
        let pos = available
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 8)
            .expect("the torch recipe is available");
        let l = ui::crafting::layout(screen, 0.0, false);
        let [x, y, _, _] = ui::crafting::recipe_cell(&l, pos, 0.0);
        Vec2::new(x + 22.0, y + 22.0)
    }

    #[test]
    fn the_first_click_focuses_and_the_next_crafts() {
        // `Main.cs:43427-43433`: the unfocused click selects
        // (`focusRecipe`, `stackSplit = 15`, the lock, MenuTick) and the
        // focused click crafts (`:43397-43425`).
        let mut app = craft_app();
        // Torch x3 = 1 gel + 1 wood, by hand (recipes_gen row 0).
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        let mouse = torch_mouse(&app);
        app.mouse_pos = mouse;
        // The torch (row 0) starts UNfocused — `Main.focusRecipe` defaults
        // to 0 and the torch IS row 0, so the test parks the focus on
        // another row to exercise the select step (`Main.cs:43427-43433`).
        app.focus_recipe = 1;
        // The first press: the focus.
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks());
        assert!(app.prevent_craft_click, "the focus click's lock");
        assert_eq!(app.stack_split, 15);
        assert!(
            !app.inventory.iter().any(|s| s.kind == 8),
            "nothing crafted yet"
        );
        // The second press: the release resets the lock, the held frames
        // decay `stackSplit` (`frame.rs`'s per-tick decrement) below the
        // pacing gate.
        app.mine_down = false;
        app.handle_crafting_clicks();
        app.stack_split = 0;
        app.mine_down = true;
        app.ui_left_press = true;
        assert!(app.handle_crafting_clicks());
        // `Main.CraftItem_GrantItem` (`Main.cs:43740-43761`): the result rides
        // the cursor (`Main.mouseItem`), not the inventory grid.
        assert_eq!(app.mouse_item.kind, 8, "the focused click crafted");
        assert_eq!(app.mouse_item.count, 3, "one craft = three torches");
    }

    /// Task 10 — the crafting search is live: the magnifier/box toggles
    /// `UISearchBar.IsWritingText`, the keyboard seam's characters
    /// (`GetInputText`, `UISearchBar.cs:155-165`) narrow the shown grid through
    /// `ItemFilters.BySearch`, and a click on the detail craft slot
    /// (`NewCraftingUI.cs:460-463`) crafts the selected recipe.
    #[test]
    fn the_crafting_search_and_detail_slot_are_live() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        ui::crafting::clear_search();
        ui::crafting::set_search_focused(false);
        app.journey.search.clear();
        app.journey.search_writing = false;
        let (sw, sh) = app.screen_size();
        let l = ui::crafting::layout(
            Vec2::new(sw, sh),
            ui::crafting::title_width_for(&app.lookups, app.craft_filter.as_ref()),
            false,
        );
        // The magnifier button (`UIWrappedSearchBar.cs:102-109`) toggles the
        // input (`Click_SearchArea` `:223-229`), on the UIState RELEASE
        // (`UserInterface.cs:247-256`) of a press that landed on it.
        app.mouse_pos = Vec2::new(l.search_button[0] + 2.0, l.search_button[1] + 2.0);
        app.ui_left_press = true;
        assert!(app.handle_crafting_clicks(), "the magnifier press is consumed");
        assert!(
            !ui::crafting::search_focused(),
            "the press alone does not toggle"
        );
        app.ui_left_press = false;
        app.ui_left_release = true;
        assert!(app.handle_crafting_clicks(), "the release fires the click");
        assert!(ui::crafting::search_focused(), "the magnifier focused the box");
        // K7-X2: the crafting bar has its OWN buffer (`NewCraftingUI.cs:208`)
        // — the keyboard seam writes `crafting::SEARCH_TEXT`, NOT the Journey
        // duplication bar's `journey.search` (`UICreativeInfiniteItemsDisplay
        // .cs:173-178`).
        let torch_name = crate::lang::item_name(8);
        let typed: String = torch_name.chars().take(4).collect();
        ui::crafting::set_search_text(&typed);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks();
        assert_eq!(ui::crafting::search_text(), typed);
        assert!(
            app.journey.search.is_empty(),
            "the Journey search bar is an independent UISearchBar"
        );
        // The query narrows `_filteredRecipes` to the torch.
        let visible = app.craft_shown_list();
        assert!(
            visible.iter().any(|&r| craft::RECIPES[r].create.0 == 8),
            "the torch product survives its own name search"
        );
        // Focus the torch and click the 52x52 craft slot (`:460-463`): the
        // `HandleCraftSlot(recipeEntry, 42)` arm crafts the focused row.
        let adj = craft::scan_adjacent(&app.world, app.player.as_ref().unwrap(), (5, 3));
        let in_range = craft::chests_in_range(
            &app.world,
            app.player.as_ref().unwrap(),
            &app.world_chests,
            false,
            false,
        );
        let raw = craft::available(
            &app.inventory,
            &app.equip,
            &app.world_chests,
            &app.player.as_ref().unwrap().banks,
            &in_range,
            &adj,
            &craft::Zones::default(),
            None,
            None,
        );
        let torch_pos = raw
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 8)
            .unwrap();
        // c0083: the detail craft slot acts on `SelectedEntry`
        // (`NewCraftingUI.cs:451-452`/`:511`), not on a raw-list position
        // fallback. Drive the REAL select path (`HandleCraftSlot`'s grid arm,
        // `NewCraftingUI.cs:506-511`): the grid press sets `selected_recipe`
        // and `focus_recipe`.
        app.mouse_pos = torch_mouse(&app);
        app.stack_split = 0;
        app.prevent_craft_click = false;
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks(), "the grid cell press is consumed");
        assert_eq!(
            app.selected_recipe,
            Some(raw[torch_pos]),
            "the grid click selected the torch"
        );
        app.mouse_pos = Vec2::new(l.detail[0] + 20.0, l.detail[1] + 20.0);
        app.stack_split = 0;
        app.prevent_craft_click = false;
        app.current_recipe_being_crafted = -1;
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks(), "the craft slot click is consumed");
        assert_eq!(
            app.mouse_item.kind, 8,
            "the craft slot crafted the selected torch onto the cursor"
        );
        ui::crafting::clear_search();
        ui::crafting::set_search_focused(false);
        app.journey.search.clear();
        app.journey.search_writing = false;
    }

    /// c0083 (`13/a13-012`) — `NewCraftingUI.DrawChildren` draws the detail
    /// craft slot only for `_hoveredEntry ?? SelectedEntry`
    /// (`NewCraftingUI.cs:451-452`): with no selected recipe the slot is
    /// inert even while `Main.focusRecipe` names an available row. The raw
    /// `availableRecipe[focusRecipe]` fallback was port-only.
    #[test]
    fn the_detail_craft_slot_is_inert_without_a_selected_recipe() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        ui::crafting::clear_search();
        ui::crafting::set_search_focused(false);
        // Settle `OnActivate`, then drop the selection (`OnDeactivate` left
        // `_selectedRecipeIndex` null) while `focusRecipe` still names the row.
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks();
        let raw = raw_available_now(&app);
        let torch_pos = raw
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 8)
            .expect("the torch recipe is available");
        app.focus_recipe = torch_pos as i32;
        app.selected_recipe = None;
        let (sw, sh) = app.screen_size();
        let l = ui::crafting::layout(Vec2::new(sw, sh), 0.0, false);
        app.mouse_pos = Vec2::new(l.detail[0] + 20.0, l.detail[1] + 20.0);
        app.stack_split = 0;
        app.prevent_craft_click = false;
        app.current_recipe_being_crafted = -1;
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks(), "the panel press is consumed");
        assert!(
            !app.inventory.iter().any(|s| s.kind == 8),
            "no selection: the detail slot never crafts through focusRecipe"
        );
        assert_eq!(app.selected_recipe, None);
        ui::crafting::clear_search();
        ui::crafting::set_search_focused(false);
    }

    #[test]
    fn shift_crafts_ten_at_once() {
        // `Main.cs:43404-43407`: `num2 *= 10` behind `ItemSlot.ShiftInUse`.
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 300,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 300,
            prefix: 0,
        };
        let mouse = torch_mouse(&app);
        app.mouse_pos = mouse;
        // The torch (row 0) is pre-focused (`Main.focusRecipe` defaults to
        // 0) - one shift-click crafts the x10
        // (`Main.cs:43404-43407`). c0083: the focused-grid arm reads
        // `_selectedRecipeIndex`, which `OnActivate` seeds from
        // `Main.availableRecipe[Main.focusRecipe]` (`NewCraftingUI.cs:910`);
        // the process-wide panel latch starts visible, so this App (opened
        // directly) never replayed the open edge - seed that selection
        // (recipes_gen.rs row 0 = Torch x3).
        app.selected_recipe = Some(0);
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_left_press = true;
        app.mine_down = true;
        app.handle_crafting_clicks();
        assert_eq!(app.mouse_item.kind, 8, "the x10 craft rides the cursor");
        assert_eq!(app.mouse_item.count, 30, "the shift x10 = 10 crafts of 3");
    }

    #[test]
    fn the_qty_craft_respects_the_ingredients() {
        // The request loop's net effect: a partial ingredient set crafts as
        // many as it can.
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 3,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 300,
            prefix: 0,
        };
        let mouse = torch_mouse(&app);
        app.mouse_pos = mouse;
        // Same OnActivate selection seed as `shift_crafts_ten_at_once`
        // (`NewCraftingUI.cs:910`: `availableRecipe[focusRecipe]` = the
        // Torch row 0), so the focused grid arm crafts the partial set.
        app.selected_recipe = Some(0);
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_left_press = true;
        app.mine_down = true;
        app.handle_crafting_clicks();
        assert_eq!(app.mouse_item.kind, 8, "the partial craft rides the cursor");
        assert_eq!(app.mouse_item.count, 9, "only 3 wood -> 3 crafts of 3");
    }

    /// W4-f23 doc-sweep: the RIGHT button crafts exactly like the left —
    /// `HandleCraftSlot`'s select arm (`NewCraftingUI.cs:506-511`, the right
    /// arm at `:509`) and `HoverOverCraftingItemButton` (`Main.cs:43380-43385`)
    /// OR both buttons. There is no craft-max: the bulk arm is Shift x10 only
    /// (`:43404-43407`).
    #[test]
    fn the_right_button_selects_and_crafts_like_the_left() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        app.mouse_pos = torch_mouse(&app);
        app.focus_recipe = 1; // park the focus off the torch row
        // The right press edge selects (`:509`'s right arm).
        app.ui_right_press = true;
        app.place_down = true;
        assert!(app.handle_crafting_clicks());
        assert_eq!(app.focus_recipe, 0, "the right click focused the torch");
        assert!(app.prevent_craft_click);
        assert_eq!(app.stack_split, 15);
        assert!(!app.ui_right_press, "the edge is consumed");
        assert!(
            !app.inventory.iter().any(|s| s.kind == 8),
            "the select step crafts nothing"
        );
        // Release + re-press: the focused right click crafts ONE recipe
        // (num = superFastStack + 1 = 1 — no craft-max).
        app.place_down = false;
        app.handle_crafting_clicks();
        assert!(!app.prevent_craft_click, "both buttons released reset the lock");
        app.stack_split = 0;
        app.place_down = true;
        app.ui_right_press = true;
        assert!(app.handle_crafting_clicks());
        assert_eq!(app.mouse_item.kind, 8, "the right click crafted");
        assert_eq!(app.mouse_item.count, 3, "one craft = three torches, not the max");
    }

    /// W4-f23 doc-sweep: the HELD right button keeps the held-repeat alive
    /// (`flag2 = mouseLeft || mouseRight`, `Main.cs:43385`) — the lock and
    /// the recipe pin survive while either button is down (`:43434-43438`).
    #[test]
    fn a_held_right_button_keeps_the_craft_locks() {
        let mut app = craft_app();
        // `HoverOverCraftingItemButton` indexes `availableRecipe[recipeIndex]`
        // (`Main.cs:43380-43382`), so a recipe has a cell to hover only while
        // it is AVAILABLE: stock the torch's 1 wood + 1 gel (`Recipe.cs:610-615`)
        // or the empty inventory leaves the grid with no cell at all.
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        app.prevent_craft_click = true;
        app.current_recipe_being_crafted = 5;
        app.place_down = true; // right held, left up
        app.mine_down = false;
        app.stack_split = 0;
        // No press edge and no pacing: the handler walks to the grid and
        // returns without resetting the locks (the `!flag2` arm never runs).
        app.mouse_pos = Vec2::new(-100.0, -100.0); // off every cell
        app.handle_crafting_clicks();
        assert!(app.prevent_craft_click, "the held right keeps the lock");
        assert_eq!(app.current_recipe_being_crafted, 5);
        // Both up, still off every cell: `HoverOverCraftingItemButton` never
        // runs off the grid (`Main.cs:43434-43438`), so the lock survives.
        app.place_down = false;
        app.handle_crafting_clicks();
        assert!(app.prevent_craft_click, "an off-grid release keeps the lock");
        assert_eq!(app.current_recipe_being_crafted, 5);
        // Both up over an UNFOCUSED recipe cell: `HandleCraftSlot`'s select arm
        // (`NewCraftingUI.cs:507-522`) never calls `HoverOverCraftingItemButton`,
        // so the locks survive (c0574).
        app.mouse_pos = torch_mouse(&app);
        app.handle_crafting_clicks();
        assert!(app.prevent_craft_click, "an unfocused cell never resets the lock");
        assert_eq!(app.current_recipe_being_crafted, 5);
        // Both up over the FOCUSED available cell: the reset arm fires.
        app.selected_recipe = Some(0);
        app.handle_crafting_clicks();
        assert!(!app.prevent_craft_click);
        assert_eq!(app.current_recipe_being_crafted, -1);
    }

    /// The mouse over the filter tab `i` — `ui::crafting::filter_button_rect`'s
    /// square (`UICreativeItemsInfiniteFilteringOptions.cs:56-57`).
    fn filter_mouse(app: &App, i: usize) -> Vec2 {
        let (sw, sh) = app.screen_size();
        let l = ui::crafting::layout(Vec2::new(sw, sh), 0.0, false);
        let b = ui::crafting::filter_button_rect(l.filter_strip, i);
        Vec2::new(b[0] + 20.0, b[1] + 20.0)
    }

    /// c0981 — the refocus-on-craft tail (`Recipe.UpdateRecipeList`,
    /// `Recipe.cs:230-259`) is extracted from the draw region into
    /// `App::craft_refocus_tail` (`frame/draw.rs`), which the draw calls
    /// every inventory-open frame: the old recipe is read from the previous
    /// snapshot (`:232-233`), `TryRefocusingRecipe` (`:238`/`:257`, helper
    /// `:477-495`) follows it into the rebuilt list, and the snapshot is
    /// replaced. This drives the REAL helper headlessly instead of scanning
    /// `draw.rs` source text (the old include_str pin, c0084/c0981).
    #[test]
    fn the_draw_rebuild_wires_the_refocus_tail() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        let first = raw_available_now(&app);
        let torch_pos = first
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 8)
            .expect("the torch is available");
        let bench_pos = first
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 36)
            .expect("the Work Bench is available");
        assert!(torch_pos < bench_pos, "the Work Bench is below the torch");
        app.focus_recipe = bench_pos as i32;
        app.craft_last_available = first;
        // Drain the gel: the Torch row leaves the raw list and the Work
        // Bench moves up; the refocus tail follows the Work Bench RECIPE.
        app.inventory[1].count = 0;
        let second = raw_available_now(&app);
        let bench_now = second
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 36)
            .expect("the Work Bench stays craftable");
        assert!(bench_now < bench_pos, "the Work Bench moved up one row");
        app.craft_refocus_tail(&second);
        assert_eq!(
            app.focus_recipe as usize, bench_now,
            "the focus follows the old recipe, not the stale row"
        );
        assert_eq!(app.craft_last_available, second, "the snapshot is replaced");
        // The focused recipe leaves too: a stale focus pins to the last row
        // (`Recipe.cs:487-490`).
        app.inventory[0].count = 5;
        app.inventory[1].count = 30;
        let third = raw_available_now(&app);
        assert!(
            !third.iter().any(|&r| craft::RECIPES[r].create.0 == 36),
            "5 wood: the Work Bench is gone"
        );
        app.craft_refocus_tail(&third);
        assert_eq!(
            app.focus_recipe as usize,
            third.len().saturating_sub(1),
            "the stale row pins to the last row of the rebuilt list"
        );
        assert_eq!(app.craft_last_available, third);
        // Nothing craftable: the focus pins to 0.
        app.inventory[0].count = 0;
        app.inventory[1].count = 0;
        let empty = raw_available_now(&app);
        assert!(empty.is_empty(), "no materials, no recipes");
        app.craft_refocus_tail(&empty);
        assert_eq!(app.focus_recipe, 0, "an emptied list pins the focus to 0");
        assert!(app.craft_last_available.is_empty(), "the snapshot is empty");
        // A closed inventory skips the tail (no refocus, snapshot untouched).
        app.inventory_open = false;
        app.inventory[0].count = 30;
        app.inventory[1].count = 30;
        let reopened = raw_available_now(&app);
        app.craft_refocus_tail(&reopened);
        assert_eq!(app.focus_recipe, 0, "closed inventory does not refocus");
        assert!(app.craft_last_available.is_empty(), "and keeps the snapshot");
    }

    /// The shown grid — the same call `handle_crafting_clicks` makes.
    fn shown(app: &App) -> Vec<usize> {
        let (sw, sh) = app.screen_size();
        let _ = Vec2::new(sw, sh);
        let adj = craft::scan_adjacent(&app.world, app.player.as_ref().unwrap(), (5, 3));
        let in_range = craft::chests_in_range(
            &app.world,
            app.player.as_ref().unwrap(),
            &app.world_chests,
            false,
            false,
        );
        app.craft_filters.shown(craft::available(
            &app.inventory,
            &app.equip,
            &app.world_chests,
            &app.player.as_ref().unwrap().banks,
            &in_range,
            &adj,
            &craft::Zones::default(),
            None,
            None,
        ))
    }

    #[test]
    fn a_filter_tab_click_narrows_the_grid_and_re_click_restores_it() {
        // `singleFilterButtonClick` (`UICreativeItemsInfiniteFilteringOptions.cs:80-100`):
        // the clicked tab becomes the only active one, `OnClickingOption` ->
        // `ResetRecipes` (`NewCraftingUI.cs:391`) re-derives the shown list, and
        // the grid then holds only the rows whose product passes
        // (`:596-611`, `:630-641`).
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        let all = shown(&app);
        assert!(
            all.iter().any(|&r| craft::RECIPES[r].create.0 == 8),
            "the torch recipe starts shown"
        );
        // Tab 0 is `Weapon` (`NewCraftingUI.cs:284`) — a torch deals no damage.
        app.mouse_pos = filter_mouse(&app, 0);
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks(), "the tab press is consumed");
        assert_eq!(app.craft_filters.active, None, "the press does not toggle");
        assert!(!app.ui_left_press, "the press was consumed");
        // `singleFilterButtonClick` is `OnLeftClick` (`:59`/`:80-100`): it
        // answers the UIState release (`UserInterface.cs:247-256`).
        app.ui_left_press = false;
        app.mine_down = false;
        app.ui_left_release = true;
        assert!(app.handle_crafting_clicks(), "the release toggles the tab");
        assert_eq!(app.craft_filters.active, Some(0));
        let weapons = shown(&app);
        assert!(weapons
            .iter()
            .all(|&r| craft::RECIPES[r].create.0 != 8));
        assert!(weapons.len() < all.len() || all.is_empty());
        // Re-clicking the active tab clears it (`:89-93` + `EntryFilterer.ToggleFilter`).
        app.ui_left_release = false;
        app.handle_crafting_clicks();
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks());
        app.ui_left_press = false;
        app.mine_down = false;
        app.ui_left_release = true;
        assert!(app.handle_crafting_clicks());
        assert_eq!(app.craft_filters.active, None);
        assert_eq!(shown(&app).len(), all.len(), "the grid is restored");
    }

    #[test]
    fn a_filter_click_does_not_change_the_focused_recipe() {
        // `Main.focusRecipe` is an `availableRecipe` index (`NewCraftingUI.cs:610`,
        // `:622`), so narrowing the shown grid must leave it alone. The
        // selection (`_selectedRecipeIndex` / `SelectedEntry`) also survives
        // a tab filter that hides the recipe: the lookup is rebuilt for EVERY
        // raw available recipe (`:602-617`), only `_filteredRecipes` narrows,
        // and the clear (`:618-625`) needs `SelectedEntry == null` or the
        // station `_filter` rejecting it (c0983).
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        let raw = raw_available_now(&app);
        let torch_pos = raw
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 8)
            .expect("the torch recipe is available");
        let torch = raw[torch_pos];
        app.selected_recipe = Some(torch);
        app.focus_recipe = torch_pos as i32;
        app.mouse_pos = filter_mouse(&app, 3); // BuildingBlock
        app.ui_left_press = true;
        app.mine_down = true;
        app.handle_crafting_clicks();
        app.ui_left_press = false;
        app.mine_down = false;
        app.ui_left_release = true;
        app.handle_crafting_clicks();
        assert_eq!(app.craft_filters.active, Some(3));
        assert_eq!(
            app.focus_recipe, torch_pos as i32,
            "the focus index space is preserved"
        );
        assert_eq!(
            app.selected_recipe,
            Some(torch),
            "the tab hides the torch but SelectedEntry survives (`:602-625`)"
        );
    }

    /// W4-f23 deviation fix: with a filter active the shown position and
    /// the RAW available position diverge (`NewCraftingUI.cs:596-611`) —
    /// the focus click stores `entry.availableIndex` (`:510`), the raw
    /// position, NOT the recipe-table index nor the grid position.
    #[test]
    fn a_filtered_focus_click_stores_the_raw_available_position() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        // The BuildingBlock tab hides the torch (a Consumable), so the raw
        // and shown lists differ from row 0 on. A work bench beside the
        // player opens the wooden-furniture rows too.
        let p = app.player.as_ref().unwrap();
        let (bx, by) = ((p.x / 16.0) as i32 + 2, (p.y / 16.0) as i32);
        let ti = app.world.index(bx, by);
        app.world.tiles[ti].kind = 18;
        app.world.tiles[ti].flags |= tr_core::tile::FLAG_ACTIVE;
        app.craft_filters.click(3);
        let adj = craft::scan_adjacent(&app.world, app.player.as_ref().unwrap(), (5, 3));
        let raw = craft::available(
            &app.inventory,
            &app.equip,
            &app.world_chests,
            &app.player.as_ref().unwrap().banks,
            &[],
            &adj,
            &craft::Zones::default(),
            None,
            None,
        );
        let grid = shown(&app);
        assert!(!grid.is_empty(), "some blocks are craftable from wood");
        assert!(grid.len() < raw.len(), "the torch rows are filtered out");
        assert_ne!(grid[0], raw[0], "the shown list starts past the torch");
        // Click the FIRST SHOWN cell: the focus must land on its RAW
        // position, not 0 (the grid position) nor the recipe-table index.
        let (sw, sh) = app.screen_size();
        let l = ui::crafting::layout(Vec2::new(sw, sh), 0.0, false);
        let [x, y, _, _] = ui::crafting::recipe_cell(&l, 0, 0.0);
        app.mouse_pos = Vec2::new(x + 22.0, y + 22.0);
        app.focus_recipe = -1; // nothing focused
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks(), "the focus click is consumed");
        let expected = raw.iter().position(|&r| r == grid[0]).unwrap() as i32;
        assert_eq!(app.focus_recipe, expected, "the RAW available position");
        assert_ne!(app.focus_recipe, grid[0] as i32, "not the recipe index");
        assert_eq!(app.stack_split, 15);
        assert!(app.prevent_craft_click);
        // The draw-side derivation agrees: available[focus] is the clicked
        // recipe (`OnActivate` `:904`'s index space).
        assert_eq!(raw[app.focus_recipe as usize], grid[0]);
    }

    /// The mouse over a recipe's cell (the grid origin + the 44 px pitch —
    /// `ui::crafting::hit_test`'s geometry) for the given created item.
    fn recipe_mouse(app: &App, create: u16) -> Vec2 {
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let adj = craft::scan_adjacent(&app.world, app.player.as_ref().unwrap(), (5, 3));
        let zones = craft::Zones::default();
        let in_range = craft::chests_in_range(
            &app.world,
            app.player.as_ref().unwrap(),
            &app.world_chests,
            false,
            false,
        );
        let available = craft::available(
            &app.inventory,
            &app.equip,
            &app.world_chests,
            &app.player.as_ref().unwrap().banks,
            &in_range,
            &adj,
            &zones,
            None,
            None,
        );
        let pos = available
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == create)
            .expect("the recipe is available");
        let l = ui::crafting::layout(screen, 0.0, false);
        let [x, y, _, _] = ui::crafting::recipe_cell(&l, pos, 0.0);
        Vec2::new(x + 22.0, y + 22.0)
    }

    #[test]
    fn s1_l_11d_a_crafted_weapon_keeps_its_rolled_prefix() {
        // `CraftingRequests.CreateResult` (`CraftingRequests.cs:122-131`): the
        // crafted item takes the natural prefix roll (`Item.Prefix(-1)`), and
        // the grant keeps it — two crafted items with different prefixes take
        // two slots (`Item.CanStack`, `Item.cs:42057-42064`).
        let mut app = craft_app();
        let p = app.player.as_ref().unwrap();
        let bx = (p.x / 16.0) as i32 + 2;
        let by = (p.y / 16.0) as i32;
        // The anvil (16) next to the player — the recipe's station.
        let idx = app.world.index(bx, by);
        app.world.tiles[idx].kind = 16;
        app.world.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        // 10 iron bars (22) + 3 wood for the Iron Pickaxe (1).
        app.inventory[0] = crate::item::ItemSlot {
            kind: 22,
            name: "Iron Bar",
            count: 10,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 3,
            prefix: 0,
        };
        // Independent expectation (not recomputed through the port's own
        // `roll_prefix`, c0985): the C# `Item.Prefix(-1)` / `UnifiedRandom`
        // stream (a replica cross-checked against the `dotnet` oracle vectors
        // in `prefix::tests::natural_roll_matches_the_csharp_stream`) gives the
        // first natural roll of the Iron Pickaxe (kind 1) from
        // `UnifiedRandom(11)` as prefix 2. The craft interaction is
        // menu-contexted in the C# (outside every swap), so
        // the roll rides the bare-`Main.rand` stand-in `global()` — the
        // S1-A-11 re-point of the former `App::prefix_rng`.
        // The registry is seeded 11 so the roll is a non-zero prefix (the
        // world seed 0 lands `Prefix`'s 25% no-prefix arm for the pickaxe).
        app.rngs = crate::app::rng::NamedRngs::new(11);
        let expected: u16 = 2;
        let mouse = recipe_mouse(&app, 1);
        app.mouse_pos = mouse;
        app.focus_recipe = 1;
        // The first press focuses, the second crafts.
        app.ui_left_press = true;
        app.mine_down = true;
        app.handle_crafting_clicks();
        app.mine_down = false;
        app.handle_crafting_clicks();
        app.stack_split = 0;
        app.mine_down = true;
        app.ui_left_press = true;
        app.handle_crafting_clicks();
        assert_ne!(expected, 0, "the pinned roll is a prefix");
        assert_eq!(
            app.mouse_item.kind, 1,
            "the crafted pickaxe rides the cursor"
        );
        assert_eq!(
            app.mouse_item.prefix, expected,
            "the crafted item keeps the rolled prefix"
        );
    }

    /// W4-f23 closeout item 4 — the nearby-chests toggle's full click
    /// semantics (`CraftingUI.DrawCraftFromNearbyChestsToggle`,
    /// `CraftingUI.cs:336-356`, press arm `:347-353`): the LEFT press flips
    /// `Player.Settings.CraftFromNearbyChests` (`:349`), refreshes the grid
    /// (`NewCraftingUI.RefreshGrid()`, `:350`), plays sound 12 (`:351`) and
    /// persists (`Main.SaveSettings`, `:352`). The toggle is LEFT-only
    /// (`:347` reads `mouseLeft && mouseLeftRelease`), unlike the recipe
    /// cells' either-button arms.
    #[test]
    fn the_nearby_toggle_flips_the_setting_and_plays_the_tick() {
        let mut app = craft_app();
        app.settings.craft_from_nearby_chests = true;
        let (sw, sh) = app.screen_size();
        let l = ui::crafting::layout(Vec2::new(sw, sh), 0.0, false);
        app.mouse_pos = Vec2::new(l.nearby_toggle[0], l.nearby_toggle[1]);
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks(), "the toggle click is consumed");
        assert!(!app.settings.craft_from_nearby_chests, "the setting flipped");
        assert!(!app.ui_left_press, "the press was consumed");
        assert_eq!(app.audio.played_count(), before + 1, "sound 12 (`:351`)");
        // A second click flips it back.
        app.mine_down = false;
        app.handle_crafting_clicks();
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks());
        assert!(app.settings.craft_from_nearby_chests, "flipped back on");
    }

    /// K2 review P2: both nearby-chests paths read the press EDGE
    /// (`CraftingUI.cs:347` — `mouseLeft && mouseLeftRelease`), not the held
    /// `mine_down`; a held click must not re-flip + `SaveSettings` every
    /// frame. The closed toggle is the `Main.DrawInventory` position
    /// (`Main.cs:42821-42824`).
    #[test]
    fn a_held_left_does_not_repeat_the_closed_nearby_toggle() {
        let mut app = craft_app();
        app.settings.craft_from_nearby_chests = true;
        app.crafting_open = false;
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let p = ui::crafting::inventory_nearby_toggle(screen);
        app.mouse_pos = Vec2::new(p[0], p[1]);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks(); // settle the enter-tick latch
        let before = app.audio.played_count();
        app.mine_down = true; // held, but no press edge
        assert!(!app.handle_crafting_clicks(), "no click is consumed");
        assert!(
            app.settings.craft_from_nearby_chests,
            "the held frame did not flip the setting"
        );
        assert_eq!(app.audio.played_count(), before, "no tick/save spam");
        // The press edge flips once.
        app.ui_left_press = true;
        assert!(app.handle_crafting_clicks(), "the press edge is consumed");
        assert!(!app.settings.craft_from_nearby_chests, "flipped on the edge");
    }

    /// The toggle is LEFT-only: a held RIGHT button over the toggle does
    /// NOT flip the setting (`CraftingUI.cs:347` reads `mouseLeft` only —
    /// the W4-f23 doc-sweep 4b parity must not let a held right flip it).
    #[test]
    fn a_held_right_does_not_flip_the_nearby_toggle() {
        let mut app = craft_app();
        app.settings.craft_from_nearby_chests = true;
        let (sw, sh) = app.screen_size();
        let l = ui::crafting::layout(Vec2::new(sw, sh), 0.0, false);
        app.mouse_pos = Vec2::new(l.nearby_toggle[0], l.nearby_toggle[1]);
        app.place_down = true; // right held, left NOT down
        app.ui_right_press = true;
        app.handle_crafting_clicks();
        assert!(
            app.settings.craft_from_nearby_chests,
            "the right button never flips the LEFT-only toggle"
        );
    }

    /// W4-f23 closeout item 3 — the craft cue is `CraftingEffects.OnCraft`'s
    /// `SoundEngine.PlaySound(7)` (`CraftingEffects.cs:51`), run
    /// UNCONDITIONALLY after `CraftingRequests.CraftItem`'s loop and its
    /// per-item grants (`CraftingRequests.cs:102-119`) — the C# plays it even
    /// when the loop crafted nothing (a stale available list at request time).
    /// The port's click path rebuilds the list live, so an empty `crafted` at
    /// the cue site is unreachable today; the parity is structural — the cue
    /// must sit OUTSIDE (after) the `!crafted.is_empty()` grant gate. The
    /// search is sliced to the `handle_crafting_clicks` body only, never the
    /// test module (c0990/c0991): deleting either site fails the `expect`s
    /// instead of matching the test's own literals, and re-gating the cue
    /// fails the order check.
    #[test]
    fn the_craft_cue_sits_outside_the_grant_gate() {
        let src = include_str!("clicks.rs");
        let start = src
            .find("pub(crate) fn handle_crafting_clicks(&mut self) -> bool {")
            .expect("handle_crafting_clicks exists");
        let end = src[start..]
            .find("pub(crate) fn craft_search_ctx(")
            .expect("craft_search_ctx follows")
            + start;
        let body = &src[start..end];
        let cue = body
            .find("self.audio.play_grab_sound(-1.0, -1.0, self.rngs.global());")
            .expect("the craft-attempt cue site exists");
        let gate = body
            .find("if !crafted.is_empty() {")
            .expect("the grant gate exists");
        let gate_close = gate
            + body[gate..]
                .find("\n        }\n")
                .expect("the grant gate closes");
        assert!(
            cue > gate_close,
            "the OnCraft cue runs AFTER (outside) the grant gate — \
             CraftingRequests.cs:119 is unconditional"
        );
    }

    /// A focused-row craft plays exactly ONE Grab (the attempt cue) — the
    /// closeout moved the cue out of the grant gate without doubling it.
    #[test]
    fn a_focused_craft_plays_exactly_one_grab() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot { kind: 9, name: "Wood", count: 30, prefix: 0 };
        app.inventory[1] = crate::item::ItemSlot { kind: 23, name: "Gel", count: 30, prefix: 0 };
        let mouse = torch_mouse(&app);
        app.mouse_pos = mouse;
        app.focus_recipe = 1;
        // The select click (Menu_Tick), then the release reset.
        app.ui_left_press = true;
        app.mine_down = true;
        app.handle_crafting_clicks();
        app.mine_down = false;
        app.handle_crafting_clicks();
        // The craft click: exactly one cue (the Grab), one craft.
        app.stack_split = 0;
        app.mine_down = true;
        app.ui_left_press = true;
        let before = app.audio.played_count();
        assert!(app.handle_crafting_clicks());
        assert_eq!(app.audio.played_count(), before + 1, "one Grab, not two");
        assert_eq!(app.mouse_item.kind, 8, "the torch crafted onto the cursor");
    }

    /// c0575-c0577: `flag3` (`Main.cs:43399`) refuses the craft while the
    /// player is using/reusing an item (`Player.cs:4055-4065`) or locked from
    /// crafting (`disable_void_bag >= 0`, `Player.cs:23267-23290`).
    #[test]
    fn craft_flag3_blocks_on_item_use_and_locked_void_bag() {
        for (swing, lock) in [(0.5f32, false), (0.0f32, true)] {
            let mut app = craft_app();
            app.inventory[0] = crate::item::ItemSlot { kind: 9, name: "Wood", count: 30, prefix: 0 };
            app.inventory[1] = crate::item::ItemSlot { kind: 23, name: "Gel", count: 30, prefix: 0 };
            app.mouse_pos = torch_mouse(&app);
            app.selected_recipe = Some(0);
            app.swing = swing;
            if lock {
                app.player.as_mut().unwrap().disable_void_bag = 0;
            }
            app.stack_split = 0;
            app.ui_left_press = true;
            app.mine_down = true;
            app.handle_crafting_clicks();
            assert_eq!(app.mouse_item.kind, 0, "flag3 closed: no craft");
            assert_eq!(app.inventory[0].count, 30, "no ingredient consumed");
        }
    }

    /// c0582/c0583: `Main.CraftItem_GrantItem` (`Main.cs:43740-43761`) stacks
    /// the result onto `Main.mouseItem`; `TryAllowingToCraftRecipe`
    /// (`Main.cs:43447-43480`) refuses the craft while the cursor holds an
    /// incompatible item.
    #[test]
    fn craft_result_rides_the_cursor_and_the_cursor_gate_blocks() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot { kind: 9, name: "Wood", count: 30, prefix: 0 };
        app.inventory[1] = crate::item::ItemSlot { kind: 23, name: "Gel", count: 30, prefix: 0 };
        app.mouse_pos = torch_mouse(&app);
        app.selected_recipe = Some(0);
        app.stack_split = 0;
        // Incompatible cursor (Dirt, different kind) blocks.
        app.mouse_item = crate::item::ItemSlot { kind: 2, name: "Dirt Block", count: 5, prefix: 0 };
        app.ui_left_press = true;
        app.mine_down = true;
        app.handle_crafting_clicks();
        assert_eq!(app.mouse_item, crate::item::ItemSlot { kind: 2, name: "Dirt Block", count: 5, prefix: 0 });
        assert_eq!(app.inventory[0].count, 30, "no ingredient consumed");
        // A stackable torch cursor takes the crafted 3 (result.stack += 3).
        app.mouse_item = crate::item::ItemSlot { kind: 8, name: "Torch", count: 5, prefix: 0 };
        app.stack_split = 0;
        app.ui_left_press = true;
        app.mine_down = true;
        app.handle_crafting_clicks();
        assert_eq!(app.mouse_item.kind, 8);
        assert_eq!(app.mouse_item.count, 8, "5 held + 3 crafted");
    }

    /// c0581: `HandleWeirdCrafts` (`Main.cs:43763-43785`) kills the local
    /// player's active 1093 minion projectile when crafting 6148.
    #[test]
    fn crafting_6148_kills_the_1093_minion_projectile() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot { kind: 5663, name: "PalworldShard", count: 1, prefix: 0 };
        app.inventory[1] = crate::item::ItemSlot { kind: 6192, name: "PalworldBadge", count: 1, prefix: 0 };
        let me = app.local_id as u8;
        {
            let slots = app.projectiles.slots_mut();
            slots[0].active = true;
            slots[0].kind = 1093;
            slots[0].owner = me;
            slots[1].active = true;
            slots[1].kind = 1093;
            slots[1].owner = me.wrapping_add(1);
        }
        app.mouse_pos = recipe_mouse(&app, 6148);
        let idx = craft::RECIPES.iter().position(|r| r.create.0 == 6148).unwrap();
        app.selected_recipe = Some(idx);
        app.stack_split = 0;
        app.ui_left_press = true;
        app.mine_down = true;
        app.handle_crafting_clicks();
        assert_eq!(app.mouse_item.kind, 6148, "the crafted item rides the cursor");
        assert!(!app.projectiles.slots()[0].active, "local 1093 killed");
        assert!(app.projectiles.slots()[1].active, "another owner's 1093 kept");
    }

    /// c0588-c0590: `NPCChatPanel.Draw` calls `Close()` when the panel cannot
    /// hold a conversation (`NPCChatPanel.cs:54-57`), resetting `_lastHovered`
    /// (`:267-271`) — the per-frame click handler mirrors it outside the
    /// Close button.
    #[test]
    fn npc_chat_latch_resets_when_the_panel_closes_implicitly() {
        let mut app = craft_app();
        app.set_talk_npc(None);
        app.npc_chat_last_hovered = 2;
        app.handle_npc_chat_clicks();
        assert_eq!(app.npc_chat_last_hovered, -1);
    }

    /// K2-13: `NewCraftingUI.OnActivate` (`:901-909`) clears the search bar and
    /// the active tab set when the UI state re-enters; `OnDeactivate`
    /// (`:911-918`) leaves the store alone.
    #[test]
    fn reopening_the_panel_clears_the_search_and_tabs() {
        let mut app = craft_app();
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        // The first frame after construction is not a reopen (the store is
        // already empty at construction).
        app.handle_crafting_clicks();
        ui::crafting::set_search_text("torch");
        app.craft_filters.click(3);
        // `NewCraftingUI.Close` → `OnDeactivate`: the store survives.
        app.crafting_open = false;
        app.handle_crafting_clicks();
        assert_eq!(
            ui::crafting::search_text(),
            "torch",
            "OnDeactivate leaves the search store"
        );
        // Re-entry (`Open` → `OnActivate`) clears the query and the tabs.
        app.crafting_open = true;
        app.handle_crafting_clicks();
        assert_eq!(ui::crafting::search_text(), "");
        // K7-X2: the Journey bar's buffer is independent and was never set.
        assert!(app.journey.search.is_empty());
        assert_eq!(app.craft_filters.active, None);
    }

    /// `Main.DrawInterface_26_InterfaceLogic3` (`Main.cs:46902-46909`): a hidden
    /// inventory (`!playerInventory` — the fullscreen map sets it in
    /// `Player.TryOpeningFullscreenMap`, `Player.cs:29350`) closes the modern
    /// panel quietly (`NewCraftingUI.Close(quiet: true)` → `OnDeactivate`,
    /// `NewCraftingUI.cs:866-881`, `:917-924`). The search store and tabs
    /// survive `OnDeactivate` and clear on the next `Open` → `OnActivate`
    /// (`:907-915`); reopening the inventory does not reopen the panel
    /// (`Player.OpenInventory`, `Player.cs:5074-5084`).
    #[test]
    fn map_hide_closes_the_panel_and_the_next_open_clears_search_and_tabs() {
        let mut app = craft_app();
        app.craft_filter = Some(craft::CraftingFilter::Station { tile: 17, style: 0 });
        // Keep the station adjacent so `CanRemainOpen` does not close the panel
        // before the hidden-inventory edge (`NewCraftingUI.cs:655-665`).
        let (bx, by) = {
            let p = app.player.as_ref().unwrap();
            ((p.x / 16.0) as i32 + 2, (p.y / 16.0) as i32)
        };
        let ti = app.world.index(bx, by);
        app.world.tiles[ti].kind = 17;
        app.world.tiles[ti].flags |= tr_core::tile::FLAG_ACTIVE;
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks();
        ui::crafting::set_search_text("torch");
        app.craft_filters.click(3);
        // `try_open_fullscreen_map` drops `inventory_open`; the first frame the
        // interface draws again closes the panel quietly (no sound).
        let before = app.audio.played_count();
        app.inventory_open = false;
        app.handle_crafting_clicks();
        assert!(!app.crafting_open, "Close(quiet: true) hides the panel");
        assert!(app.craft_filter.is_none(), "OnDeactivate clears _filter");
        assert!(app.selected_recipe.is_none(), "OnDeactivate clears _selectedRecipeIndex");
        assert_eq!(app.audio.played_count(), before, "Close(quiet: true) is silent");
        assert_eq!(ui::crafting::search_text(), "torch", "OnDeactivate leaves the search store");
        assert_eq!(app.craft_filters.active, Some(3));
        // Reopening the inventory does not reopen the panel; the query and tab
        // survive until the next `Open` → `OnActivate`.
        app.inventory_open = true;
        app.handle_crafting_clicks();
        assert!(!app.crafting_open, "OpenInventory never opens the panel");
        assert_eq!(ui::crafting::search_text(), "torch");
        assert_eq!(app.craft_filters.active, Some(3));
        // The closed pips toggle `Open`s the panel: `OnActivate` clears the
        // query and the tabs, and `Open` plays sound 10 (`:900-903`).
        let screen = Vec2::new(app.screen_size().0, app.screen_size().1);
        let g = ui::crafting::inventory_grid_toggle(screen);
        app.mouse_pos = Vec2::new(g[0], g[1]);
        app.ui_left_press = false;
        app.mine_down = false;
        app.handle_crafting_clicks(); // settle the enter-edge latch at the new centre
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks(), "the closed toggle press is consumed");
        assert!(app.crafting_open, "the pips toggle reopens the panel");
        assert_eq!(app.audio.played_count(), before + 2, "Open (10) + DrawGridToggle's tick (12)");
        // The next frame runs the `just_opened` OnActivate edge.
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.handle_crafting_clicks();
        assert_eq!(ui::crafting::search_text(), "", "OnActivate clears _searchBar");
        assert_eq!(app.craft_filters.active, None, "OnActivate clears ActiveFilters");
    }

    /// K2-8: `DrawGridToggle`'s left press (`CraftingUI.cs:295-317`) closes the
    /// modern panel (`Main.TryChangePipsPage(Recipes)` is false on the only
    /// page, so `NewCraftingUI.ToggleInInventory` runs) and plays BOTH sound 11
    /// (`Close`) and 12 (`:316`).
    #[test]
    fn the_grid_toggle_closes_the_modern_panel() {
        let mut app = craft_app();
        let (sw, sh) = app.screen_size();
        let l = ui::crafting::layout(Vec2::new(sw, sh), 0.0, false);
        app.mouse_pos = Vec2::new(l.grid_toggle[0], l.grid_toggle[1]);
        app.mine_down = false;
        app.ui_left_press = false;
        // Prime the toggle's enter-edge latch one frame before the click.
        app.handle_crafting_clicks();
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks(), "the toggle press is consumed");
        assert!(!app.crafting_open, "NewCraftingUI.ToggleInInventory closed it");
        assert!(!app.ui_left_press);
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "Close (11) + DrawGridToggle's tick (12)"
        );
    }

    /// K2-8 review: the close is reversible. `Main.DrawInventory` draws the
    /// pips CraftToggle at `(94, 450 + (screenHeight - 600) / 2)`
    /// (`Main.cs:42621`, `:42819-42821`) while the panel is hidden; its left
    /// press runs `NewCraftingUI.ToggleInInventory` → `Open`
    /// (`NewCraftingUI.cs:926-935`, sound 10 at `:900-903`) and
    /// `CraftingUI.cs:316` (sound 12). Open → close → open.
    #[test]
    fn the_closed_pips_toggle_reopens_the_modern_panel() {
        let mut app = craft_app();
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let l = ui::crafting::layout(screen, 0.0, false);
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        app.craft_filter = Some(crate::craft::CraftingFilter::Station { tile: 17, style: 0 });
        // Keep the station adjacent so `CanRemainOpen` does not close the
        // panel before the toggle arm (`NewCraftingUI.cs:655-660`).
        let (bx, by) = {
            let p = app.player.as_ref().unwrap();
            ((p.x / 16.0) as i32 + 2, (p.y / 16.0) as i32)
        };
        let ti = app.world.index(bx, by);
        app.world.tiles[ti].kind = 17;
        app.world.tiles[ti].flags |= tr_core::tile::FLAG_ACTIVE;
        app.handle_crafting_clicks();
        // Open → close through the drawn toggle.
        app.mouse_pos = Vec2::new(l.grid_toggle[0], l.grid_toggle[1]);
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks());
        assert!(!app.crafting_open);
        // Close → open through the CLOSED-position toggle.
        let g = ui::crafting::inventory_grid_toggle(screen);
        app.mouse_pos = Vec2::new(g[0], g[1]);
        app.ui_left_press = false;
        app.mine_down = false;
        app.handle_crafting_clicks(); // settle the enter-edge latch at the new centre
        assert!(
            app.craft_filter.is_none(),
            "OnDeactivate clears the station filter (`NewCraftingUI.cs:911-918`)"
        );
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(
            app.handle_crafting_clicks(),
            "the closed toggle press is consumed"
        );
        assert!(app.crafting_open, "Open re-enters NewCraftingUI");
        assert!(app.inventory_open, "returnToInventory-agnostic: still open");
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "Open (10) + DrawGridToggle's tick (12)"
        );
        // Open → close again (the same cycle the reviewer asked for).
        app.mouse_pos = Vec2::new(l.grid_toggle[0], l.grid_toggle[1]);
        app.ui_left_press = false;
        app.mine_down = false;
        app.handle_crafting_clicks();
        app.ui_left_press = true;
        app.mine_down = true;
        assert!(app.handle_crafting_clicks());
        assert!(!app.crafting_open, "the open-state toggle closes it again");
    }

    /// K2-10: the magnifier / cancel / filter tabs play sound 12 on the
    /// `MouseOver` enter edge (`UIImageButton.cs:58-62`,
    /// `UIWrappedSearchBar.cs:166-169`,
    /// `UICreativeItemsInfiniteFilteringOptions.cs:58-59`); the cancel button
    /// fires it twice.
    #[test]
    fn hover_entering_the_search_controls_plays_the_mouseover_tick() {
        let mut app = craft_app();
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        // Settle the OnActivate reset + the empty hover latch.
        app.handle_crafting_clicks();
        // Filter tab 2: one cue.
        app.mouse_pos = filter_mouse(&app, 2);
        let before = app.audio.played_count();
        app.handle_crafting_clicks();
        assert_eq!(app.audio.played_count(), before + 1, "tab MouseOver cue");
        // Held hover is silent.
        let held = app.audio.played_count();
        app.handle_crafting_clicks();
        assert_eq!(app.audio.played_count(), held);
        // Cancel: the UIImageButton cue + the extra OnMouseOver handler = 2.
        let (sw, sh) = app.screen_size();
        let l = ui::crafting::layout(Vec2::new(sw, sh), 0.0, false);
        app.mouse_pos = Vec2::new(l.search_cancel[0] + 12.0, l.search_cancel[1] + 12.0);
        let before = app.audio.played_count();
        app.handle_crafting_clicks();
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "the cancel button's two MouseOver handlers"
        );
    }

    /// The raw `Main.availableRecipe` list for the test App (no station
    /// filter, no guide item) — the same inputs the click handler reads.
    fn raw_available_now(app: &App) -> Vec<usize> {
        let adj = craft::scan_adjacent(&app.world, app.player.as_ref().unwrap(), (5, 3));
        let in_range = craft::chests_in_range(
            &app.world,
            app.player.as_ref().unwrap(),
            &app.world_chests,
            false,
            false,
        );
        craft::available(
            &app.inventory,
            &app.equip,
            &app.world_chests,
            &app.player.as_ref().unwrap().banks,
            &in_range,
            &adj,
            &craft::Zones::default(),
            None,
            None,
        )
    }

    /// Place one active tile two tiles right of the player's tile.
    fn add_adjacent_tile(app: &mut App, kind: u16) -> usize {
        let (bx, by) = {
            let p = app.player.as_ref().unwrap();
            ((p.x / 16.0) as i32 + 2, (p.y / 16.0) as i32)
        };
        let ti = app.world.index(bx, by);
        app.world.tiles[ti].kind = kind;
        app.world.tiles[ti].flags |= tr_core::tile::FLAG_ACTIVE;
        ti
    }

    /// c0051 — `searchCancelButton_OnClick` (`UIWrappedSearchBar.cs:154-165`)
    /// clears the query and plays sound 11/12; `UISearchBar.SetContents`
    /// (`UISearchBar.cs:67-89`) never touches `IsWritingText`, and the bubbled
    /// `Click_SearchArea` skips `ToggleTakingText` because the cancel button's
    /// parent is the search-box panel (`:223-229`, `UIElement.cs:444-453`).
    #[test]
    fn the_search_cancel_button_keeps_text_input_focused() {
        let mut app = craft_app();
        app.mine_down = false;
        app.ui_left_press = false;
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.handle_crafting_clicks();
        ui::crafting::set_search_text("torch");
        ui::crafting::set_search_focused(true);
        let (sw, sh) = app.hud_screen_size();
        let ui_scale = app.hud_ui_scale();
        let l = ui::crafting::layout(
            Vec2::new(sw, sh),
            ui::crafting::title_width_for(&app.lookups, None),
            false,
        );
        app.mouse_pos = Vec2::new(
            (l.search_cancel[0] + l.search_cancel[2] * 0.5) * ui_scale,
            (l.search_cancel[1] + l.search_cancel[3] * 0.5) * ui_scale,
        );
        app.ui_left_press = true;
        assert!(app.handle_crafting_clicks(), "the cancel press is consumed");
        app.ui_left_press = false;
        app.ui_left_release = true;
        let before = app.audio.played_count();
        assert!(app.handle_crafting_clicks(), "the release fires the cancel");
        assert_eq!(ui::crafting::search_text(), "", "SetContents(null) cleared the query");
        assert_eq!(app.audio.played_count(), before + 1, "sound 11");
        assert!(
            ui::crafting::search_focused(),
            "IsWritingText stays on (UISearchBar.cs:67-89)"
        );
        ui::crafting::set_search_focused(false);
    }

    /// c0051 / F452-c0056 residual — `HasContents` is
    /// `!string.IsNullOrWhiteSpace(actualContents)` (`UISearchBar.cs:23`):
    /// a whitespace-only query takes the empty arm of
    /// `searchCancelButton_OnClick` (`UIWrappedSearchBar.cs:154-164`) —
    /// sound 12 only, `SetContents` (and its `OnSearchContentsChanged` ->
    /// `ResetRecipes`) never runs, and input stays focused.
    #[test]
    fn the_search_cancel_with_whitespace_only_keeps_contents() {
        let mut app = craft_app();
        app.mine_down = false;
        app.ui_left_press = false;
        app.ui_left_release = false;
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.handle_crafting_clicks();
        ui::crafting::set_search_text("   ");
        ui::crafting::set_search_focused(true);
        let (sw, sh) = app.hud_screen_size();
        let ui_scale = app.hud_ui_scale();
        let l = ui::crafting::layout(
            Vec2::new(sw, sh),
            ui::crafting::title_width_for(&app.lookups, None),
            false,
        );
        app.mouse_pos = Vec2::new(
            (l.search_cancel[0] + l.search_cancel[2] * 0.5) * ui_scale,
            (l.search_cancel[1] + l.search_cancel[3] * 0.5) * ui_scale,
        );
        app.ui_left_press = true;
        assert!(app.handle_crafting_clicks(), "the cancel press is consumed");
        app.ui_left_press = false;
        app.ui_left_release = true;
        let before = app.audio.played_count();
        assert!(app.handle_crafting_clicks(), "the release fires the cancel");
        assert_eq!(
            ui::crafting::search_text(),
            "   ",
            "HasContents is false: SetContents(null) never runs"
        );
        assert_eq!(app.audio.played_count(), before + 1, "sound 12 only");
        assert!(ui::crafting::search_focused(), "IsWritingText stays on");
        ui::crafting::clear_search();
        ui::crafting::set_search_focused(false);
    }

    /// c0053 / c0996 — `UpdateContents` (`NewCraftingUI.cs:589-617`) keeps the
    /// persistent `_recipes` / `_filteredRecipes` cache until `ResetRecipes`:
    /// after the selected torch leaves `availableRecipe`, its entry stays at
    /// the old grid cell as unavailable (`availableIndex == -1`) and `b` stays
    /// at its own old cell. `HandleCraftSlot` (`:503-523`) sees that stale cell
    /// already selected (`flag == false`) and unavailable: a no-op (no select,
    /// no stackSplit/prevent/sound). `b`'s own cell still selects `b`.
    #[test]
    fn the_craft_slot_focus_test_uses_the_selected_recipe_index() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        add_adjacent_tile(&mut app, 18); // workbench: wood recipes join
        // Settle `OnActivate` (the panel is already open: the just-opened
        // seed must not overwrite the scenario's `selected_recipe`).
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks();
        let raw_before = raw_available_now(&app);
        let torch = raw_before
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 8)
            .expect("the torch recipe is available");
        assert!(raw_before.len() > torch + 1, "a recipe follows the torch");
        let a = raw_before[torch];
        app.selected_recipe = Some(a);
        app.focus_recipe = torch as i32;
        // Drain the gel: the torch leaves raw_available, but no ResetRecipes
        // runs, so the grid cache keeps `a` in its old cell (now unavailable)
        // and `b` in its own old cell.
        app.inventory[1] = EMPTY_SLOT;
        let raw_after = raw_available_now(&app);
        assert!(!raw_after.contains(&a), "torch left raw_available");
        let b = raw_after[torch];
        assert_ne!(b, a);
        let grid_after = app.craft_grid_shown.clone();
        assert_eq!(grid_after[torch], a, "stale cell still holds a");
        let b_grid = grid_after
            .iter()
            .position(|&r| r == b)
            .expect("b stays in the shown grid");
        assert!(b_grid > torch, "b stays at its own old cell");
        let b_kind = craft::RECIPES[b].create.0;
        let before_b: u32 = app
            .inventory
            .iter()
            .filter(|s| s.kind == b_kind)
            .map(|s| s.count)
            .sum();
        let (sw, sh) = app.screen_size();
        let l = ui::crafting::layout(Vec2::new(sw, sh), 0.0, false);
        let [x, y, _, _] = ui::crafting::recipe_cell(&l, torch, 0.0);
        app.mouse_pos = Vec2::new(x + 22.0, y + 22.0);
        app.mine_down = true;
        app.ui_left_press = true;
        app.stack_split = 0;
        app.prevent_craft_click = false;
        assert!(app.handle_crafting_clicks());
        let after_b: u32 = app
            .inventory
            .iter()
            .filter(|s| s.kind == b_kind)
            .map(|s| s.count)
            .sum();
        assert_eq!(after_b, before_b, "the stale cell never crafts");
        assert_eq!(
            app.selected_recipe,
            Some(a),
            "old cell holds the already-selected a: no-op"
        );
        assert_eq!(app.stack_split, 0, "no-op: stackSplit untouched");
        assert!(!app.prevent_craft_click, "no-op: no prevent-craft lock");
        // Release, then press b's own cell (unfocused + available): the
        // select arm stores b and its raw availableIndex.
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks();
        let [bx, by, _, _] = ui::crafting::recipe_cell(&l, b_grid, 0.0);
        app.mouse_pos = Vec2::new(bx + 22.0, by + 22.0);
        app.mine_down = true;
        app.ui_left_press = true;
        app.stack_split = 0;
        app.prevent_craft_click = false;
        assert!(app.handle_crafting_clicks());
        let after_b2: u32 = app
            .inventory
            .iter()
            .filter(|s| s.kind == b_kind)
            .map(|s| s.count)
            .sum();
        assert_eq!(after_b2, before_b, "the press selects b, never crafts it");
        assert_eq!(app.selected_recipe, Some(b), "select arm stored b's index");
        assert_eq!(app.focus_recipe, torch as i32, "b's raw availableIndex");
        assert_eq!(app.stack_split, 15);
        assert!(app.prevent_craft_click);
    }

    /// c0049 — `OnDeactivate` (`NewCraftingUI.cs:917-924`) clears
    /// `_selectedRecipeIndex`; `OnActivate` (`:907-915`) re-seeds it from
    /// `Main.availableRecipe[Main.focusRecipe]`.
    #[test]
    fn on_deactivate_clears_the_selected_recipe_and_reopen_seeds_it() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        let raw = raw_available_now(&app);
        let a = raw[0];
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks();
        app.selected_recipe = Some(a);
        app.focus_recipe = 0;
        app.crafting_open = false;
        app.handle_crafting_clicks();
        assert_eq!(app.selected_recipe, None, "OnDeactivate cleared it");
        app.crafting_open = true;
        app.handle_crafting_clicks();
        assert_eq!(
            app.selected_recipe,
            Some(a),
            "OnActivate seeded availableRecipe[focusRecipe]"
        );
    }

    /// c0049 — `NewCraftingUI.Update` (`NewCraftingUI.cs:655-660`) closes the
    /// panel when the active station filter's tile is no longer adjacent
    /// (`TileBasedRecipeFilter.CanRemainOpen`, `:110-113`): `Close(quiet:
    /// false, returnToInventory: true)` runs `OnDeactivate` (filter + selection
    /// null) and plays sound 11 (`:866-881`).
    #[test]
    fn a_station_filter_closes_when_its_tile_leaves_the_adjacency() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        let ti = add_adjacent_tile(&mut app, 18);
        app.craft_filter = Some(craft::CraftingFilter::Station { tile: 18, style: 0 });
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks();
        assert!(app.crafting_open, "the station is still adjacent");
        let before = app.audio.played_count();
        app.world.tiles[ti].flags &= !tr_core::tile::FLAG_ACTIVE;
        app.handle_crafting_clicks();
        assert!(!app.crafting_open, "NewCraftingUI.Update closed the panel");
        assert!(app.craft_filter.is_none(), "OnDeactivate cleared _filter");
        assert_eq!(app.selected_recipe, None, "OnDeactivate cleared the selection");
        assert_eq!(app.audio.played_count(), before + 1, "Close sound 11");
    }

    /// c0049 — `OnSearchContentsChanged` -> `ResetRecipes`
    /// (`NewCraftingUI.cs:649-653`, `:575-587`), then `UpdateContents`
    /// (`:618-621`) clears `_selectedRecipeIndex` when the rebuilt lookup no
    /// longer has the selected recipe (`SelectedEntry == null`).
    #[test]
    fn a_search_change_resets_a_selection_the_rebuild_dropped() {
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        let raw = raw_available_now(&app);
        let torch = raw
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 8)
            .expect("torch available");
        let a = raw[torch];
        app.selected_recipe = Some(a);
        app.focus_recipe = torch as i32;
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks();
        // Drain the gel: torch leaves raw_available; no ResetRecipes yet, so
        // the selection survives (the list-shift behavior).
        app.inventory[1] = EMPTY_SLOT;
        app.handle_crafting_clicks();
        assert_eq!(app.selected_recipe, Some(a));
        // A search change runs ResetRecipes: the rebuilt lookup has no entry
        // for the unavailable recipe, so SelectedEntry == null clears it.
        ui::crafting::set_search_text("torch");
        app.handle_crafting_clicks();
        assert_eq!(app.selected_recipe, None, "ResetRecipes dropped the stale selection");
        ui::crafting::clear_search();
    }

    /// c0049 / c0997-c1013 — after `ResetRecipes` (`OnSearchContentsChanged`,
    /// `:649-653`) `UpdateContents` fills `_recipeListLookup` for EVERY raw
    /// `availableRecipe[i]` BEFORE `FitsFilter` (`:604-616`), so a selected
    /// recipe still in the raw list keeps `SelectedEntry != null` and
    /// `_selectedRecipeIndex` even when the query hides it from
    /// `_filteredRecipes`; `Main.focusRecipe` is re-pointed at its raw
    /// `availableIndex` (`:626-629`).
    #[test]
    fn a_search_change_clears_a_selection_the_query_filters_out() {
        ui::crafting::clear_search();
        ui::crafting::set_search_focused(false);
        let mut app = craft_app();
        app.inventory[0] = crate::item::ItemSlot {
            kind: 9,
            name: "Wood",
            count: 30,
            prefix: 0,
        };
        app.inventory[1] = crate::item::ItemSlot {
            kind: 23,
            name: "Gel",
            count: 30,
            prefix: 0,
        };
        let raw = raw_available_now(&app);
        let torch = raw
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 8)
            .expect("torch available");
        let a = raw[torch];
        app.selected_recipe = Some(a);
        app.focus_recipe = torch as i32;
        app.mouse_pos = Vec2::new(-100.0, -100.0);
        app.mine_down = false;
        app.ui_left_press = false;
        app.handle_crafting_clicks();
        assert_eq!(app.selected_recipe, Some(a));
        // The torch stays available in the raw list, but the query hides it
        // from the shown grid (_filteredRecipes); the lookup still holds it.
        ui::crafting::set_search_text("zzzz-no-such-recipe");
        app.handle_crafting_clicks();
        assert!(
            app.craft_grid_shown.is_empty(),
            "the query hides every recipe from the grid"
        );
        assert_eq!(
            app.selected_recipe,
            Some(a),
            "search only narrows _filteredRecipes; _selectedRecipeIndex survives"
        );
        assert_eq!(app.focus_recipe, torch as i32, "focusRecipe = availableIndex");
        ui::crafting::clear_search();
    }
}

#[cfg(test)]
mod housing_query_tests {
    use super::*;
    use crate::npc::NpcKind;

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot { kind, name: registry::name(kind), count, prefix: 0 }
    }

    fn inv_app() -> App {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app
    }

    // ------------------------------------------------------------------
    // S1-E-11d — the `Main.mouseNPC` housing query / relocation model.
    // ------------------------------------------------------------------

    /// The housing page's cells at the deterministic 1280x720 screen
    /// (`m_h = 0`): `equip_page_base_y` = 174, the query cell at
    /// `(1280 - 64 - 28, 174)` = `(1188, 174)`, 44.2 px wide (52 * 0.85).
    fn housing_cells(app: &App) -> Vec<ui::housing::Cell> {
        let (sw, sh) = app.screen_size();
        let base_y = ui::inventory::equip_page_base_y(
            sh,
            app.main_m_h(),
            ui::inventory::ExtraAccessoryShow::of(app.player.as_ref()),
        );
        ui::housing::layout(
            &ui::housing::heads_for(&app.npcs),
            [sw, sh],
            base_y,
            0.85,
        )
    }

    /// An open housing page with one housed Guide and two furnished rooms.
    fn housing_app() -> App {
        let mut app = inv_app();
        let mut world = crate::test_world_helpers::ground();
        crate::test_world_helpers::build_furnished_room(&mut world, 60, 100, 12, 9);
        crate::test_world_helpers::build_furnished_room(&mut world, 90, 100, 12, 9);
        app.world = world;
        app.equip_page = 1;
        app.equip_page_selected = 1;
        let mut guide = crate::npc::Npc::new(NpcKind::Guide, 65.0 * 16.0, 106.0 * 16.0, 1, 0.0);
        guide.home = Some((65, 106));
        guide.hp = guide.max_hp;
        app.npcs.push(guide);
        app.town_rooms.set_room(22, 65, 106);
        app
    }

    /// Aim the pointer at a world tile through the camera + zoom
    /// (`Main.cs:45232-45235`'s inverse).
    fn aim_at_tile(app: &mut App, tx: i32, ty: i32) {
        let (sw, sh) = app.screen_size();
        let wx = tx as f32 * 16.0 + 8.0;
        let wy = ty as f32 * 16.0 + 8.0;
        app.mouse_pos = Vec2::new(
            (wx - app.camera.x) * app.zoom + sw * 0.5,
            (wy - app.camera.y) * app.zoom + sh * 0.5,
        );
    }

    /// W4-g21 batch 4 host 53 — `DrawNPCHousesInWorld`'s right-click kick-out
    /// (`Main.cs:41907-41911`): a right press on a banner's hover box runs
    /// `WorldGen.kickOut` (the NPC goes homeless, the room drops) + sound 12.
    #[test]
    fn w4_g21_the_banner_right_click_kicks_the_npc_out() {
        let mut app = housing_app();
        // Park a banner box over the Guide (the draw rebuilds these each frame;
        // the test stands one in directly).
        app.house_banners = vec![crate::house_banners::Banner {
            npc: 0,
            rect: [100.0, 100.0, 30.0, 30.0],
            reserved: 1,
        }];
        app.mouse_pos = Vec2::new(110.0, 110.0);
        let before = app.audio.played_count();
        app.ui_right_press = true;
        app.handle_house_banner_clicks();
        assert!(app.npcs[0].home.is_none(), "the Guide went homeless");
        assert_eq!(
            app.npcs[0].look_for_home_timeout,
            crate::town::KICK_OUT_LOOK_FOR_HOME_TIMEOUT,
            "the 3600-tick timer armed"
        );
        assert!(!app.town_rooms.has_room_quick(22), "the registered room dropped");
        assert_eq!(app.audio.played_count(), before + 1, "`PlaySound(12)` (`:41911`)");
        assert!(!app.ui_right_press, "the press is consumed");
    }

    #[test]
    fn the_housing_query_cell_arms_the_query_and_the_world_click_reports() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = housing_app();
        // Click the "?" cell (`Main.cs:42061-42063`).
        let cells = housing_cells(&app);
        let query = cells.iter().find(|c| c.head == ui::housing::HOUSING_QUERY).unwrap();
        app.mouse_pos = Vec2::new(query.x + 10.0, query.y + 10.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!((app.mouse_npc_index, app.mouse_npc_type), (-1, 0));
        // The world click on the second (empty) furnished room: "This
        // housing is suitable." (`Main.PerformHousingCheck`,
        // `Main.cs:45162-45170`). The Guide's own room is occupied for the
        // query — `MoveTownNPC` passes `n = -1`, so `ScoreRoom(-1, type)`
        // counts his home as an occupant.
        app.camera = Vec2::new(95.0 * 16.0, 105.0 * 16.0);
        aim_at_tile(&mut app, 95, 105);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.chat.messages[0].text, "This housing is suitable.");
        // The query head stays armed (the C# keeps it until right-click).
        assert_eq!((app.mouse_npc_index, app.mouse_npc_type), (-1, 0));
        // The Guide's own room reports the occupancy (`WorldGen.cs:4807-4809`).
        aim_at_tile(&mut app, 65, 105);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.chat.messages[0].text, "This housing is already occupied.");
        // A solid-tile click reports the failure (`WorldGen.cs:4707-4708`).
        aim_at_tile(&mut app, 30, 130);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.chat.messages[0].text, "This is a solid block!");
        // The right release drops the head (`Main.cs:45223-45227`).
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!((app.mouse_npc_index, app.mouse_npc_type), (-1, -1));
    }

    #[test]
    fn the_npc_head_relocates_the_guide_to_the_clicked_room() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = housing_app();
        // Click the Guide's head cell (`Main.cs:42067`).
        let cells = housing_cells(&app);
        let guide_cell = cells.iter().find(|c| c.npc == Some(0)).unwrap();
        app.mouse_pos = Vec2::new(guide_cell.x + 10.0, guide_cell.y + 10.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!((app.mouse_npc_index, app.mouse_npc_type), (0, 22));
        // Click into the second room (`Main.TryMovingNPC`, `:45172-45180`).
        app.camera = Vec2::new(95.0 * 16.0, 105.0 * 16.0);
        aim_at_tile(&mut app, 95, 105);
        app.npcs[0].look_for_home_timeout = 900;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        let (hx, hy) = app.npcs[0].home.expect("rehoused");
        assert!((91..=100).contains(&hx), "the scored spot: {hx}");
        assert!((101..=108).contains(&hy), "hy {hy}");
        assert_eq!(app.npcs[0].look_for_home_timeout, 0);
        assert_eq!(app.town_rooms.has_room(22), Some((hx, hy)));
        // The head cleared on success (`:45176`).
        assert_eq!((app.mouse_npc_index, app.mouse_npc_type), (-1, -1));
    }

    #[test]
    fn the_carried_head_drops_on_a_carried_item_and_a_closed_inventory() {
        let mut app = housing_app();
        app.mouse_npc_index = 0;
        app.mouse_npc_type = 22;
        // A carried item drops the head (`Main.cs:45185-45187`).
        app.mouse_item = slot(71, 5);
        app.refresh_mouse_npc();
        assert_eq!((app.mouse_npc_index, app.mouse_npc_type), (-1, -1));
        // A closed inventory drops it (`Main.cs:45666`).
        app.mouse_item = EMPTY_SLOT;
        app.mouse_npc_index = -1;
        app.mouse_npc_type = 0;
        app.inventory_open = false;
        app.refresh_mouse_npc();
        assert_eq!((app.mouse_npc_index, app.mouse_npc_type), (-1, -1));
        // A dead/changed NPC downgrades to the query (`Main.cs:45205-45211`).
        app.inventory_open = true;
        app.mouse_npc_index = 0;
        app.mouse_npc_type = 17; // the slot holds a Guide, not a Merchant
        app.refresh_mouse_npc();
        assert_eq!((app.mouse_npc_index, app.mouse_npc_type), (-1, 0));
    }
}

/// S1-P-i44 — the shop CLICK witnesses: the ctx-15 grid dispatch
/// (`Main.cs:41811-41814` → `ItemSlot.HandleShopSlot`), the cursor-10
/// Control-sell (`ItemSlot.cs:608-613` + `GetSellOrTrash` `:186-197`) and
/// the shop grid's geometry (`Main.cs:41807-41811`). Written, not run.
#[cfg(test)]
mod s1_p_i44_shop_click_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// Inside the shop grid's cell (0, 0) — the drawn 52·0.755 px cell at
    /// (73, 258) (`Main.cs:41807-41808`, `ui::inventory::shop_slot_pos`).
    const SHOP_SLOT_0: Vec2 = Vec2::new(90.0, 270.0);
    /// Inside the shop grid's cell (1, 0) — x = (int)(73 + 56·0.755) = 115.
    const SHOP_SLOT_1: Vec2 = Vec2::new(130.0, 270.0);

    fn shop_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.shop_npc = Some(0);
        app.shop_stock =
            crate::shop::resolve_stock_entries(1, &crate::shop::ShopFlags::default(), &[]);
        app.shop_mood = 1.0;
        // The transactions read the TALK latch (W4-g58 final,
        // `Player.cs:35382-35388`) — the fixture pins the NotInShop 1.0.
        app.shopping_settings.price_adjustment = 1.0;
        app.coins = 1_000_000;
        app
    }

    #[test]
    fn the_shop_grid_geometry_matches_the_draw() {
        // `Main.cs:41807-41808`: `(int)(73 + i*56*0.755)`,
        // `(int)(258 + j*56*0.755)` — the same truncation the chest panel
        // uses (`ChestUI.cs:379-380`).
        assert_eq!(ui::inventory::shop_slot_pos(0, 0), Vec2::new(73.0, 258.0));
        assert_eq!(ui::inventory::shop_slot_pos(1, 0), Vec2::new(115.0, 258.0));
        assert_eq!(ui::inventory::shop_slot_pos(0, 1), Vec2::new(73.0, 300.0));
        // The hit test is inclusive on all four edges (`:41811`).
        assert_eq!(ui::inventory::shop_slot_at(Vec2::new(73.0, 258.0), 52.0), Some(0));
        assert_eq!(ui::inventory::shop_slot_at(SHOP_SLOT_1, 52.0), Some(1));
        // The last cell (9, 3): x = (int)(73 + 9·42.28) = 453, y = 384.
        assert_eq!(ui::inventory::shop_slot_pos(9, 3), Vec2::new(453.0, 384.0));
        assert_eq!(ui::inventory::shop_slot_at(Vec2::new(460.0, 390.0), 52.0), Some(39));
        // Off-grid: nothing.
        assert_eq!(ui::inventory::shop_slot_at(Vec2::new(60.0, 270.0), 52.0), None);
        assert_eq!(ui::inventory::shop_slot_at(Vec2::new(90.0, 440.0), 52.0), None);
    }

    #[test]
    fn the_left_click_buys_one_unit_onto_the_cursor() {
        // `ItemSlot.HandleShopSlot` (`:2013-2074`): one unit per press at
        // superFastStack 0; the charge is the row's buying value; the
        // stack-split cooldown arms (`RefreshStackSplitCooldown`, `:2067`).
        let mut app = shop_app();
        app.mouse_pos = SHOP_SLOT_0;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!((app.mouse_item.kind, app.mouse_item.count), (88, 1));
        assert_eq!(app.coins, 1_000_000 - 40000);
        assert_eq!(app.stack_split, 30, "the 0 → 30 arm (`:1754-1757`)");
        assert_eq!(app.shop_sellback.get_amount(88, 0), 1);
        // The cooldown gates the next press (`:2021`'s stackSplit <= 1).
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item.count, 1, "the split gate holds the repeat");
        // Once the cooldown decays the buy repeats.
        app.stack_split = 0;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item.count, 2);
        assert_eq!(app.coins, 1_000_000 - 80000);
    }

    #[test]
    fn the_right_click_buys_paced() {
        // `RightClick`'s ctx-15 arm (`ItemSlot.cs:1626-1628`): the held
        // right button buys through the same HandleShopSlot gate.
        let mut app = shop_app();
        app.mouse_pos = SHOP_SLOT_0;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!((app.mouse_item.kind, app.mouse_item.count), (88, 1));
        assert_eq!(app.coins, 1_000_000 - 40000);
    }

    #[test]
    fn the_held_left_click_repeats_the_buy() {
        // `ItemSlot.Handle` runs every frame for the hovered shop cell
        // (`Main.cs:42911`); `LeftClick`'s `num != 3 && !flag` refusal
        // (`ItemSlot.cs:900`) lets a held LMB into `HandleShopSlot`
        // (`:2020`), paced by `stackSplit` (`:2021`).
        let mut app = shop_app();
        app.mouse_pos = SHOP_SLOT_0;
        app.mine_down = true; // LMB held, no fresh press edge
        assert!(!app.ui_left_press);
        app.handle_inventory_clicks();
        assert_eq!((app.mouse_item.kind, app.mouse_item.count), (88, 1));
        assert_eq!(app.coins, 1_000_000 - 40000);
        assert_eq!(app.stack_split, 30);
    }

    #[test]
    fn the_full_cursor_refuses_the_buy() {
        // `:2033-2036`: a cursor at its maxStack skips the unit — the
        // purse and the memo stay untouched.
        let mut app = shop_app();
        app.mouse_item = ItemSlot {
            kind: 88,
            name: crate::registry::name(88),
            count: crate::registry::max_stack(88),
            prefix: 0,
        };
        app.mouse_pos = SHOP_SLOT_0;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.coins, 1_000_000);
        assert_eq!(app.shop_sellback.get_amount(88, 0), 0);
    }

    #[test]
    fn the_alien_cursor_refuses_the_buy() {
        // `:2021`: a non-air cursor that cannot stack with the row refuses
        // (`Item.CanStack`, `Item.cs:42057-42064`).
        let mut app = shop_app();
        app.mouse_item = ItemSlot {
            kind: 9,
            name: crate::registry::name(9),
            count: 3,
            prefix: 0,
        };
        app.mouse_pos = SHOP_SLOT_0;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item.kind, 9, "the cursor keeps its own stack");
        assert_eq!(app.coins, 1_000_000);
    }

    #[test]
    fn the_held_stack_sells_into_an_empty_shop_cell() {
        // `PickItemMovementAction` ctx 15 action 4 (`:1553-1556`) →
        // `LeftClick`'s case 4 (`:1194-1213`): SellItem pays out,
        // AddItemToShop re-stocks, the cursor turns to air, stackSplit
        // locks at 9999 (`:1211`).
        let mut app = shop_app();
        // Cell 39 is past the Merchant's stock — an air cell.
        app.mouse_pos = Vec2::new(460.0, 390.0);
        app.mouse_item = ItemSlot {
            kind: 8, // Torch, value 50 → 10 per unit
            name: crate::registry::name(8),
            count: 5,
            prefix: 0,
        };
        let stock_len = app.shop_stock.len();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.coins, 1_000_000 + 50);
        assert_eq!(app.mouse_item.count, 0, "the cursor turns to air");
        assert_eq!(app.stack_split, 9999);
        assert_eq!(app.shop_stock.len(), stock_len + 1);
        let e = app.shop_stock[stock_len];
        assert!(e.buy_once);
        assert_eq!((e.item, e.stack), (8, 5));
    }

    #[test]
    fn the_value_zero_item_still_enters_the_shop() {
        // `ItemSlot.cs:1204-1210`: a value-0 item pays nothing but still
        // re-stocks (sound 7). Wood 9 is value 0.
        let mut app = shop_app();
        app.mouse_pos = Vec2::new(460.0, 390.0);
        app.mouse_item = ItemSlot {
            kind: 9,
            name: crate::registry::name(9),
            count: 4,
            prefix: 0,
        };
        let stock_len = app.shop_stock.len();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.coins, 1_000_000, "no payout on a value-0 item");
        assert_eq!(app.mouse_item.count, 0);
        assert_eq!(app.shop_stock.len(), stock_len + 1);
        assert_eq!(app.shop_stock[stock_len].stack, 4);
    }

    #[test]
    fn the_ctrl_click_sells_from_the_inventory_grid() {
        // `GetAlternateClickAction`'s Control arm (`ItemSlot.cs:609-615`) +
        // `GetSellOrTrash` (`:186-197`): with a shop open the Ctrl-hover
        // lights cursor 10; the click runs the cursor-10 arm (`:823-841`) —
        // the slot turns to air, the purse grows, the shop re-stocks the
        // sold units. (The default `DisableLeftShiftTrashCan` makes Control
        // the trash/sell key, `:28`.)
        let mut app = shop_app();
        app.inventory[0] = ItemSlot {
            kind: 8,
            name: crate::registry::name(8),
            count: 6,
            prefix: 0,
        };
        app.keys.insert(KeyCode::ControlLeft);
        // Grid slot 0's centre — (20 + 26·0.85, 20 + 26·0.85) ≈ (42, 42).
        app.mouse_pos = Vec2::new(42.0, 42.0);
        // The hover evaluation runs in the chest handler's head
        // (`handle_chest_clicks` → `evaluate_cursor_override`); with no
        // button held it evaluates and stands down.
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_SELL);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[0].count, 0, "the slot turns to air");
        assert_eq!(app.coins, 1_000_000 + 60);
        let last = app.shop_stock.last().unwrap();
        assert!(last.buy_once);
        assert_eq!((last.item, last.stack), (8, 6));
    }

    #[test]
    fn the_coin_kinds_never_light_the_sell_cursor() {
        // `GetSellOrTrash` (`:192-195`): types 71-74 answer null — the
        // coin stacks cannot be sold.
        let mut app = shop_app();
        app.inventory[0] = ItemSlot {
            kind: 71,
            name: crate::registry::name(71),
            count: 50,
            prefix: 0,
        };
        app.keys.insert(KeyCode::ControlLeft);
        app.mouse_pos = Vec2::new(42.0, 42.0);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1, "no sell cursor on coins");
        // Without a shop the same hover lights the quick-trash cursor.
        let mut app = shop_app();
        app.close_shop();
        app.inventory[0] = ItemSlot {
            kind: 8,
            name: crate::registry::name(8),
            count: 6,
            prefix: 0,
        };
        app.keys.insert(KeyCode::ControlLeft);
        app.mouse_pos = Vec2::new(42.0, 42.0);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_TRASH);
    }

    #[test]
    fn the_shift_buy_bulks_a_buy_once_row_ten_at_once() {
        // `HandleShopSlot` (`:2026-2029`): Shift + a buyOnce row buys
        // `GetBulkBuyAmount` = min(10, stack) units in one press.
        let mut app = shop_app();
        // A one-row stock: the buyOnce row sits at cell 0.
        app.shop_stock = vec![crate::shop::ShopEntry {
            item: 8,
            when: crate::shop::StockWhen::Always,
            shop_custom_price: None,
            shop_special_currency: -1,
            buy_once: true,
            is_a_shop_item: false,
            prefix: 0,
            stack: 12,
            value: None,
        }];
        app.mouse_pos = SHOP_SLOT_0;
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item.count, 10, "ten units in one press");
        assert_eq!(app.shop_stock[0].stack, 2);
        // The buy price of a buyOnce torch row: 50/5 = 10 per unit.
        assert_eq!(app.coins, 1_000_000 - 100);
    }

    /// W4-e19 round 3 — the quicksell COIN math end-to-end
    /// (`Player.SellItem`, `Player.cs:35505-35532`): a BOUGHT unit re-sold
    /// while the sellback memo covers it refunds at the BUY price — the
    /// purse nets zero across buy→Control-sell. The C# spawns the payout as
    /// coin stacks through the four denomination loops (74/73/72/71,
    /// slots 53→0, `DoCoins` carrying at 100, the clone-restore refusal
    /// `Player.cs:35658-35665`); the port's aggregate purse folds that half out
    /// (the recorded coin-model deviation) — the COPPER total is the same.
    #[test]
    fn w4_e19_the_bought_unit_quicksells_at_the_buy_price() {
        let mut app = shop_app();
        // Buy one Mining Helmet (88, value 40000 → 40000 copper at mood 1).
        app.mouse_pos = SHOP_SLOT_0;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!((app.mouse_item.kind, app.mouse_item.count), (88, 1));
        assert_eq!(app.coins, 1_000_000 - 40000);
        assert_eq!(app.shop_sellback.get_amount(88, 0), 1);
        // Park the cursor unit into grid slot 0 (the plain place swap).
        app.inventory[0] = app.mouse_item;
        app.mouse_item = EMPTY_SLOT;
        // Ctrl-hover the slot with the shop open → the sell cursor.
        app.keys.insert(KeyCode::ControlLeft);
        app.mouse_pos = Vec2::new(42.0, 42.0);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_SELL);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        // `Player.cs:35528-35532` — num = 8000×1 + (−8000 + 40000)×min(1,1) = 40000:
        // the memo'd unit refunds the WHOLE buy price, the purse nets zero.
        assert_eq!(app.coins, 1_000_000, "the buy→quicksell round trip nets zero");
        assert_eq!(app.inventory[0].count, 0, "the slot aired out");
        // `Chest.AddItemToShop`'s `Remove` eats the memo'd unit first — a
        // full re-sell of bought goods adds NO stock row (`Chest.cs:668-672`).
        assert_eq!(app.shop_sellback.get_amount(88, 0), 0, "the memo consumed");
    }

    /// The un-memo'd quicksell pays the 20 % rate (`calcForSelling / 5`,
    /// min 1, × stack): a torch stack found in the world (no buy memo)
    /// sells 6 × 10 = 60 copper. The coin refusal (`GetSellOrTrash`
    /// `:192-195`) keeps 71-74 out of the sell cursor — pinned above.
    #[test]
    fn w4_e19_the_unmemoed_quicksell_pays_the_fifth() {
        let mut app = shop_app();
        app.inventory[0] = ItemSlot {
            kind: 8, // Torch, value 50 → 50/5 = 10 per unit
            name: crate::registry::name(8),
            count: 6,
            prefix: 0,
        };
        assert_eq!(app.shop_sellback.get_amount(8, 0), 0, "no memo");
        app.keys.insert(KeyCode::ControlLeft);
        app.mouse_pos = Vec2::new(42.0, 42.0);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_SELL);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.coins, 1_000_000 + 60);
        assert_eq!(app.inventory[0].count, 0);
        // The sold units re-stock as a buyOnce row (`Chest.cs:687-701`).
        let last = app.shop_stock.last().unwrap();
        assert!(last.buy_once);
        assert_eq!((last.item, last.stack), (8, 6));
    }

    /// W4-e19 final — the shift-quicksell UI-hint census: the C# mouse path
    /// has NO text tooltip for the sell action — the hint IS the cursor
    /// override (id 10, `ItemSlot.cs:184`'s `AlternateClickAction.Sell`,
    /// drawn white/no-shadow at `Main.cs:45293-45309`). The
    /// `gamepadHintText` (`Lang.misc[75]` "Sell") rides the gamepad-only
    /// `BuildCommand` chain (`ItemSlot.cs:4446`), unported. This witness
    /// pins the hint's full gate ladder: the coin refusal (71-74 → no
    /// cursor), the favourite refusal (`:604`), the no-shop trash fallback
    /// (`GetSellOrTrash` `:186-191`), and the Control release clearing it.
    #[test]
    fn w4_e19_the_quicksell_hint_is_the_cursor_gate_ladder() {
        let mut app = shop_app();
        app.inventory[0] = ItemSlot {
            kind: 8,
            name: crate::registry::name(8),
            count: 6,
            prefix: 0,
        };
        app.keys.insert(KeyCode::ControlLeft);
        app.mouse_pos = Vec2::new(42.0, 42.0);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_SELL, "the sell hint lights");
        // The coin refusal (`:192-195`): a copper stack never sells.
        app.inventory[0].kind = 71;
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1, "coins refuse the sell cursor");
        // The favourite refusal (`:604`): favorited slots answer null.
        app.inventory[0].kind = 8;
        app.favorite_slots.push(0);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1, "favorites refuse");
        app.favorite_slots.clear();
        // No shop → the trash cursor (`GetSellOrTrash` `:186-191`).
        app.shop_npc = None;
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_TRASH, "the trash fallback");
        // Control released → nothing (`ControlInUse`/`ShiftInUse` gates,
        // `:609`/`:616`).
        app.keys.remove(&KeyCode::ControlLeft);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1, "no ctrl, no hint");
    }

    /// F033/a13-187 — context 15 is in `canShareAt` (`ItemSlot.cs:376`), so
    /// Alt+hover with the chat open over a stocked shop row lights cursor 2
    /// (`OverrideHover`, `:581-587`); the left press appends the row's tag
    /// (`OverrideLeftClick`, `:709-715` — ahead of the busy gate in the
    /// `:895` OR-chain) and `HandleShopSlot` refuses every buy/sell while the
    /// override is lit (`:2015-2018`).
    #[test]
    fn the_alt_chat_click_on_a_shop_row_shares_the_tag_instead_of_buying() {
        let mut app = shop_app();
        app.mouse_pos = SHOP_SLOT_0;
        app.chat.open = true;
        app.keys.insert(KeyCode::AltLeft);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_CHAT, "ctx 15 lights chat share");
        // While swinging (unpaused) `PlayerInput.IgnoreMouseInterface` skips
        // `ItemSlot.Handle` (`Main.cs:42908-42912`): no OverrideHover, no
        // cursor override, no chat share and no buy.
        app.swing = 0.5;
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1, "no override while swinging");
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.coins, 1_000_000, "no purchase while swinging");
        assert_eq!(app.mouse_item.count, 0, "nothing bought onto the cursor");
        assert!(app.chat.text.is_empty(), "no tag share while swinging");
        // Paused: `IgnoreMouseInterface` is false, so OverrideLeftClick's
        // cursor-2 arm runs before the busy gate (`ItemSlot.cs:895`).
        app.game_paused = true;
        app.ui_left_press = true;
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_CHAT, "paused: ctx 15 lights chat share");
        app.handle_inventory_clicks();
        assert_eq!(app.coins, 1_000_000, "no purchase on the share click");
        assert_eq!(app.mouse_item.count, 0, "nothing bought onto the cursor");
        assert!(
            app.chat.text.starts_with("[i") && app.chat.text.contains(":88]"),
            "the row's tag was appended: {:?}",
            app.chat.text
        );
        app.game_paused = false;
        // The right-click buy is refused by `HandleShopSlot`'s cursor-2 guard
        // (`:2015-2018`), with no swing active.
        app.swing = 0.0;
        app.place_down = true;
        app.ui_right_press = true;
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_CHAT);
        app.handle_inventory_clicks();
        assert_eq!(app.coins, 1_000_000, "the right-click buy stood down");
        assert_eq!(app.mouse_item.count, 0);
    }

    /// F033/a13-186 + a13-143 — `LeftClick` refuses the press edge while
    /// `itemAnimation != 0 || itemTime != 0` (`ItemSlot.cs:894-898`) before
    /// case 3/4 (`:1191-1193`/:1194-1213); `RightClick` returns whenever
    /// `itemAnimation > 0` (`:1622-1628`), its ctx-15 arm included.
    #[test]
    fn the_shop_click_honours_the_swing_and_item_time_gates() {
        for (swing, item_time) in [(0.5_f32, 0.0_f32), (0.0, 0.2)] {
            // The buy refuses.
            let mut app = shop_app();
            app.swing = swing;
            app.item_time = item_time;
            app.mouse_pos = SHOP_SLOT_0;
            app.ui_left_press = true;
            app.handle_inventory_clicks();
            assert_eq!(
                app.mouse_item.count, 0,
                "buy refused: swing={swing} item_time={item_time}"
            );
            assert_eq!(app.coins, 1_000_000, "no charge");
            // The sale (action 4) refuses too.
            let mut app = shop_app();
            app.swing = swing;
            app.item_time = item_time;
            app.mouse_pos = Vec2::new(460.0, 390.0); // the air cell 39
            app.mouse_item = ItemSlot {
                kind: 8,
                name: registry::name(8),
                count: 5,
                prefix: 0,
            };
            let stock_len = app.shop_stock.len();
            app.ui_left_press = true;
            app.handle_inventory_clicks();
            assert_eq!(app.mouse_item.count, 5, "the sale refused");
            assert_eq!(app.mouse_item.kind, 8);
            assert_eq!(app.coins, 1_000_000);
            assert_eq!(app.shop_stock.len(), stock_len);
        }
        // Right click: itemAnimation (swing) refuses the buy.
        let mut app = shop_app();
        app.swing = 0.5;
        app.mouse_pos = SHOP_SLOT_0;
        app.place_down = true;
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.mouse_item.count, 0, "right buy refused while swinging");
        assert_eq!(app.coins, 1_000_000);
        // itemTime alone does not gate RightClick (`:1622` reads
        // itemAnimation only).
        let mut app = shop_app();
        app.item_time = 0.2;
        app.mouse_pos = SHOP_SLOT_0;
        app.place_down = true;
        app.ui_right_press = true;
        app.handle_inventory_clicks();
        assert_eq!(
            (app.mouse_item.kind, app.mouse_item.count),
            (88, 1),
            "the right-click buy ignores itemTime"
        );
    }
}

#[cfg(test)]
mod w4_f35_boss_bag_open_tests {
    //! W4-f35 — the inventory right-click boss-bag open arm
    //! (`ItemSlot.cs:1638-1645` → `TryOpenContainer` `:1764-1782` →
    //! `Player.OpenBossBag`). The grant trees themselves are pinned in
    //! `boss_bags.rs`; these witnesses pin the WIRING: the arm fires on the
    //! press edge with an air cursor, the grants fill the inventory, the
    //! bag stack decrements AFTER the grants, the overflow spawns a world
    //! drop, and the whole open rides the bare-`Main.rand` stand-in.
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// Grid slot 5's centre — the 56·0.85 px pitch from (20, 20)
    /// (`App::slot_at_mouse`): (20 + 5·47.6 + 23.8, 20 + 23.8) ≈ (282, 44).
    const BAG_CELL: Vec2 = Vec2::new(280.0, 40.0);

    fn bag_app(bag: u16, count: u32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.inventory[5] = ItemSlot {
            kind: bag,
            name: registry::name(bag),
            count,
            prefix: 0,
        };
        app.mouse_pos = BAG_CELL;
        app
    }

    /// The total copper value of the coins in the inventory + coin rows
    /// (the bag money tail's grants).
    fn coin_copper(app: &App) -> u64 {
        app.inventory
            .iter()
            .chain(app.equip.coins.iter())
            .filter(|s| registry::is_coin(s.kind))
            .map(|s| registry::coin_value(s.kind) * s.count as u64)
            .sum()
    }

    #[test]
    fn w4_f35_right_click_opens_the_king_slime_bag_and_decrements_it() {
        // The press edge with an air cursor opens the bag: the grants
        // fill the inventory, the bag stack drops by one, the split
        // cooldown arms 30 and the right-release latch clears.
        let mut app = bag_app(3318, 3);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5].kind, 3318);
        assert_eq!(app.inventory[5].count, 2, "the bag stack decremented");
        assert_eq!(app.stack_split, 30, "`:1779`");
        assert!(!app.ui_right_press, "`:1780` mouseRightRelease = false");
        // The Solidifier 998 and the Royal Gel 3090 always grant — they
        // landed somewhere in the inventory.
        let kinds: Vec<u16> = app.inventory.iter().map(|s| s.kind).collect();
        assert!(kinds.contains(&998), "the Solidifier granted: {kinds:?}");
        assert!(kinds.contains(&3090), "the Royal Gel granted: {kinds:?}");
        // The money tail minted coins (the King Slime's 10000f base).
        assert!(coin_copper(&app) > 0, "the bag money minted coins");
        // The cursor stayed air (the grants go to the inventory, not the
        // cursor — `QuickSpawnItem` → `GetOrDropItem`).
        assert_eq!(app.mouse_item.count, 0);
    }

    #[test]
    fn w4_f35_the_last_bag_turns_to_air() {
        // A stack of 1: the decrement empties the slot (`SetDefaults(0)`).
        let mut app = bag_app(3319, 1);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5], EMPTY_SLOT, "the last bag turned to air");
        // The EoC bag's Shield of Cthulhu 3097 always grants.
        let kinds: Vec<u16> = app.inventory.iter().map(|s| s.kind).collect();
        assert!(kinds.contains(&3097), "the Shield of Cthulhu: {kinds:?}");
    }

    #[test]
    fn w4_f35_a_held_right_button_does_not_reopen_the_bag() {
        // The open fires on the PRESS EDGE only (`Main.mouseRightRelease`);
        // a held frame with the latch already cleared opens nothing.
        let mut app = bag_app(3318, 3);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5].count, 2);
        // The held frame: ui_right_press is false (the open cleared it),
        // place_down still true — the arm returns without opening.
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5].count, 2, "no reopen on the held frame");
    }

    #[test]
    fn w4_f35_a_non_air_cursor_that_cannot_stack_still_opens() {
        // `:1638` — the arm needs an air cursor OR one that cannot stack
        // with the bag. A held wood stack cannot stack with the bag, so
        // the open still fires (and the cursor keeps the wood).
        let mut app = bag_app(3318, 2);
        app.mouse_item = ItemSlot {
            kind: 9,
            name: registry::name(9),
            count: 5,
            prefix: 0,
        };
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5].count, 1, "the bag opened");
        assert_eq!(app.mouse_item.kind, 9, "the cursor kept the wood");
        assert_eq!(app.mouse_item.count, 5);
    }

    #[test]
    fn w4_f35_a_stackable_cursor_blocks_the_open() {
        // A cursor holding the SAME bag kind can stack — the `:1638` gate
        // refuses, so the open arm never runs (the split pickup would).
        let mut app = bag_app(3318, 2);
        app.mouse_item = ItemSlot {
            kind: 3318,
            name: registry::name(3318),
            count: 1,
            prefix: 0,
        };
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        // The bag stack is untouched by an open (the split may move one
        // onto the cursor, but no grants land).
        let kinds: Vec<u16> = app.inventory.iter().map(|s| s.kind).collect();
        assert!(!kinds.contains(&998), "no Solidifier — the open refused");
        assert!(!kinds.contains(&3090), "no Royal Gel — the open refused");
    }

    #[test]
    fn w4_f35_the_open_rides_the_global_stream_and_spares_the_named_streams() {
        // The whole open is a UI click outside every SwapRandom block:
        // the bag rolls + the fill chimes draw `NamedRngs::global`, and
        // every named stage stream stays pristine.
        let mut app = bag_app(3318, 1);
        let pristine: Vec<_> = crate::app::RngKey::ALL
            .iter()
            .map(|k| app.rngs.stream(*k).clone())
            .collect();
        let global_before = app.rngs.global().clone();
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_ne!(
            *app.rngs.global(),
            global_before,
            "the open drew the global stream"
        );
        for (k, want) in crate::app::RngKey::ALL.iter().zip(pristine) {
            assert_eq!(*app.rngs.stream(*k), want, "{} stayed pristine", k.name());
        }
    }

    #[test]
    fn w4_f35_the_overflow_spawns_a_world_drop_at_the_player_centre() {
        // A full inventory: the grants that cannot fit spawn world drops
        // (`Item.RequestNewItem`, `Item.cs:41831`) at the player's centre
        // with the prefix preserved. Fill every grid + coin + ammo slot
        // with an alien full stack so nothing merges.
        let mut app = bag_app(3324, 1); // the WoF bag — several grants
        for s in app.inventory.iter_mut() {
            *s = ItemSlot { kind: 3, name: registry::name(3), count: 9999, prefix: 0 };
        }
        for s in app.equip.coins.iter_mut() {
            *s = ItemSlot { kind: 3, name: registry::name(3), count: 9999, prefix: 0 };
        }
        for s in app.equip.ammo.iter_mut() {
            *s = ItemSlot { kind: 3, name: registry::name(3), count: 9999, prefix: 0 };
        }
        // The bag itself sits at slot 5 — restore it over the stone.
        app.inventory[5] = ItemSlot { kind: 3324, name: registry::name(3324), count: 1, prefix: 0 };
        let (cx, cy) = app.player.as_ref().unwrap().center();
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert!(!app.items.is_empty(), "the overflow spawned world drops");
        for d in &app.items {
            // `Item.NewItem`'s `worldItem.Center = center` (`Entity.cs:56-59`):
            // the drop's box CENTRES on the player — pos = centre - SIZE/2.
            let c = d.center();
            assert!((c.x - cx).abs() < 0.01, "the drop centres on the player");
            assert!((c.y - cy).abs() < 0.01);
        }
        // The Pwnhammer 367 always grants — it is among the overflow.
        assert!(app.items.iter().any(|d| d.kind == 367), "the Pwnhammer overflowed");
    }

    #[test]
    fn w4_f35_the_grantless_ooa_bag_opens_and_mints_nothing() {
        // 3861 (Ogre) has no grant case — the open runs only the money
        // tail (value 0f, no coins), the bag still decrements.
        let mut app = bag_app(3861, 2);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5].count, 1, "the bag decremented");
        assert_eq!(coin_copper(&app), 0, "the Ogre bag mints nothing");
        // No grant items landed (only the bag itself remains).
        let non_bag: Vec<u16> = app
            .inventory
            .iter()
            .filter(|s| s.kind != 0 && s.kind != 3861)
            .map(|s| s.kind)
            .collect();
        assert!(non_bag.is_empty(), "no grants: {non_bag:?}");
    }

    // --- W4-f35 the non-boss container opens (the four family modules) ---

    /// The same-seed replay: two identical Apps open the bag through the
    /// same App click path; the callers compare their inventory and global
    /// stream state (same-path determinism). The direct family-module twin
    /// on a fresh `UnifiedRandom` lives in
    /// `w4_f35_the_fishing_crate_chimes_interleave_its_rolls` below.
    fn open_replay(kind: u16) -> (App, App) {
        let mut a = bag_app(kind, 2);
        let mut b = bag_app(kind, 2);
        a.ui_right_press = true;
        a.place_down = true;
        a.handle_inventory_clicks();
        b.ui_right_press = true;
        b.place_down = true;
        b.handle_inventory_clicks();
        (a, b)
    }

    #[test]
    fn w4_f35_right_click_opens_the_wooden_crate() {
        // The crate arm fires: the stack decrements, the split cooldown
        // arms, and SOME grant landed (the crate always grants at least
        // the coin/bar/potion chains on any seed).
        let mut app = bag_app(2334, 3);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5].kind, 2334);
        assert_eq!(app.inventory[5].count, 2, "the crate decremented");
        assert_eq!(app.stack_split, 30);
        assert!(!app.ui_right_press);
        let grants: Vec<u16> = app
            .inventory
            .iter()
            .filter(|s| s.kind != 0 && s.kind != 2334)
            .map(|s| s.kind)
            .collect();
        assert!(!grants.is_empty(), "the crate granted: {grants:?}");
        // The same-seed replay: two identical Apps open identically.
        let (mut a, mut b) = open_replay(2334);
        assert_eq!(a.inventory, b.inventory);
        assert_eq!(a.items.len(), b.items.len());
        assert_eq!(*a.rngs.global(), *b.rngs.global());
    }

    /// F033/a13-102 — the fishing crate hands each grant to `QuickSpawnItem`
    /// INLINE (`Player.cs:7174-7178`): the fill's chime pitch draw
    /// (`LegacySoundPlayer.cs:725`) sits BETWEEN the crate's own
    /// `Main.rand` rolls, not after them. A direct inline `GrantSink` twin
    /// reproduces the exact stream; a post-hoc drain would not.
    #[test]
    fn w4_f35_the_fishing_crate_chimes_interleave_its_rolls() {
        let seed_rng = tr_core::UnifiedRandom::new(0x5eed);
        let mut app = bag_app(2334, 2);
        *app.rngs.global() = seed_rng.clone();
        let remix = app.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        // The twin: the same open driven straight through the inline sink.
        let mut twin = bag_app(2334, 2);
        *twin.rngs.global() = seed_rng.clone();
        let mut rng = seed_rng;
        let env = crate::fishing_crates::CrateEnv {
            remix,
            skyblock_low_tiles: twin.world.skyblock_low_tiles,
        };
        {
            let mut sink = BagFillSink { app: &mut twin };
            crate::fishing_crates::open_fishing_crate(2334, &env, &mut rng, &mut sink);
        }
        twin.finish_container_open(5, &mut rng);
        *twin.rngs.global() = rng;
        assert_eq!(app.inventory, twin.inventory, "the grants land identically");
        assert_eq!(
            *app.rngs.global(),
            *twin.rngs.global(),
            "the chime pitch draws sit between the crate rolls"
        );
    }

    #[test]
    fn w4_f35_right_click_opens_the_present_and_the_goodie_bag() {
        for kind in [1869u16, 1774, 599, 600, 601] {
            let mut app = bag_app(kind, 2);
            app.ui_right_press = true;
            app.place_down = true;
            app.handle_inventory_clicks();
            assert_eq!(app.inventory[5].count, 1, "kind {kind} decremented");
            let grants: Vec<u16> = app
                .inventory
                .iter()
                .filter(|s| s.kind != 0 && s.kind != kind)
                .map(|s| s.kind)
                .collect();
            assert!(!grants.is_empty(), "kind {kind} granted: {grants:?}");
            let (mut a, mut b) = open_replay(kind);
            assert_eq!(a.inventory, b.inventory, "kind {kind} twin");
            assert_eq!(*a.rngs.global(), *b.rngs.global(), "kind {kind} stream");
        }
    }

    #[test]
    fn w4_f35_right_click_opens_the_herb_bag_and_the_small_bags() {
        for kind in [3093u16, 4345, 4410, 6142] {
            let mut app = bag_app(kind, 2);
            app.ui_right_press = true;
            app.place_down = true;
            app.handle_inventory_clicks();
            assert_eq!(app.inventory[5].count, 1, "kind {kind} decremented");
            let grants: Vec<u16> = app
                .inventory
                .iter()
                .filter(|s| s.kind != 0 && s.kind != kind)
                .map(|s| s.kind)
                .collect();
            assert!(!grants.is_empty(), "kind {kind} granted: {grants:?}");
            let (mut a, mut b) = open_replay(kind);
            assert_eq!(a.inventory, b.inventory, "kind {kind} twin");
            assert_eq!(*a.rngs.global(), *b.rngs.global(), "kind {kind} stream");
        }
        // The herb bag grants 2-5 herbs (the count range + the bump).
        let mut app = bag_app(3093, 1);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        let herbs: u32 = app
            .inventory
            .iter()
            .filter(|s| matches!(s.kind, 307..=318 | 2357 | 2358))
            .map(|s| s.count)
            .sum();
        assert!((4..=40).contains(&herbs), "2-5 herbs x 2-8 each: {herbs}");
    }

    #[test]
    fn w4_f35_the_lock_box_refuses_without_a_golden_key() {
        // No key anywhere: the open refuses — NO decrement, NO sound
        // cooldown, NO grants (`ItemSlot.cs:1814-1820` returns false).
        let mut app = bag_app(3085, 2);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5].count, 2, "the box did NOT open");
        assert_eq!(app.stack_split, 0, "no cooldown armed");
        let grants: Vec<u16> = app
            .inventory
            .iter()
            .filter(|s| s.kind != 0 && s.kind != 3085)
            .map(|s| s.kind)
            .collect();
        assert!(grants.is_empty(), "no grants: {grants:?}");
    }

    #[test]
    fn w4_f35_the_lock_box_consumes_one_golden_key_and_opens() {
        // A key stack at slot 7: the open consumes ONE (the first-match
        // scan) and grants the box's weapons.
        let mut app = bag_app(3085, 2);
        app.inventory[7] = ItemSlot { kind: 327, name: registry::name(327), count: 3, prefix: 0 };
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5].count, 1, "the box opened");
        // The key stack lost exactly one (the grants never grant 327).
        let keys: u32 = app
            .inventory
            .iter()
            .filter(|s| s.kind == 327)
            .map(|s| s.count)
            .sum();
        assert_eq!(keys, 2, "one key consumed");
        // The same-seed twin with the same key layout opens identically;
        // the keyless twin refuses and draws NOTHING.
        let mut twin = bag_app(3085, 2);
        twin.inventory[7] = ItemSlot { kind: 327, name: registry::name(327), count: 3, prefix: 0 };
        twin.ui_right_press = true;
        twin.place_down = true;
        twin.handle_inventory_clicks();
        assert_eq!(app.inventory, twin.inventory, "the keyed twin");
        assert_eq!(*app.rngs.global(), *twin.rngs.global(), "the keyed twin stream");
        let (mut a, mut b) = open_replay(3085);
        assert_eq!(a.inventory[5].count, 2, "the keyless twin refused");
        assert_eq!(*a.rngs.global(), *b.rngs.global(), "the refusal drew nothing");
    }

    #[test]
    fn w4_f35_the_shadow_lockbox_needs_a_shadow_key_but_does_not_consume_it() {
        // No key: refuse.
        let mut app = bag_app(4879, 2);
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5].count, 2, "the box refused");
        // A key at slot 9: the open fires, the key STAYS.
        let mut app2 = bag_app(4879, 2);
        app2.inventory[9] = ItemSlot { kind: 329, name: registry::name(329), count: 1, prefix: 0 };
        app2.ui_right_press = true;
        app2.place_down = true;
        app2.handle_inventory_clicks();
        assert_eq!(app2.inventory[5].count, 1, "the box opened");
        assert_eq!(app2.inventory[9].kind, 329, "the key stays");
        assert_eq!(app2.inventory[9].count, 1, "NOT consumed");
        let (mut a, mut b) = open_replay(4879);
        assert_eq!(a.inventory, b.inventory);
        assert_eq!(*a.rngs.global(), *b.rngs.global());
    }

    #[test]
    fn w4_f35_the_key_gates_read_the_open_void_bag() {
        // The Golden Key in the OPEN void bag: the consume finds it
        // there (`includeVoidBag: true`).
        let mut app = bag_app(3085, 1);
        {
            let p = app.player.as_mut().unwrap();
            p.void_vault_enabled = true;
            p.banks[3][4] = ItemSlot { kind: 327, name: registry::name(327), count: 2, prefix: 0 };
        }
        // The Void Bag 4131 must be CARRIED (`useVoidBag`).
        app.inventory[8] = ItemSlot { kind: 4131, name: registry::name(4131), count: 1, prefix: 0 };
        // `Player.FindItem(type, bank4.item)` matches only while the INVENTORY
        // slot at the same index is non-empty (`Player.cs:56735-56745`:
        // `inventory[i].stack > 0 && type == collection[i].type`), so park a
        // filler opposite the vault key at index 4.
        app.inventory[4] = ItemSlot { kind: 1, name: registry::name(1), count: 1, prefix: 0 };
        app.ui_right_press = true;
        app.place_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.inventory[5].count, 0, "the box opened via the vault key");
        assert_eq!(app.player.as_ref().unwrap().banks[3][4].count, 1, "one vault key consumed");
        // The Shadow Key in the vault: the presence gate passes.
        let mut app2 = bag_app(4879, 1);
        {
            let p = app2.player.as_mut().unwrap();
            p.void_vault_enabled = true;
            p.banks[3][6] = ItemSlot { kind: 329, name: registry::name(329), count: 1, prefix: 0 };
        }
        app2.inventory[8] = ItemSlot { kind: 4131, name: registry::name(4131), count: 1, prefix: 0 };
        app2.ui_right_press = true;
        app2.place_down = true;
        app2.handle_inventory_clicks();
        assert_eq!(app2.inventory[5].count, 0, "the shadow box opened via the vault key");
        assert_eq!(app2.player.as_ref().unwrap().banks[3][6].count, 1, "the shadow key stays");
        // The live `useVoidBag()` scan (`Player.cs:23341-23351`) is what the
        // open reads, not the per-tick `IsVoidVaultEnabled` copy
        // (`Player.cs:24730`): a `void_vault_enabled = false` with a carried
        // 4131 still opens. The 4131 at inventory[8] and the filler at
        // inventory[4] (FindItem's `inventory[i].stack > 0` gate) separate
        // the live scan from the stale flag.
        let mut app3 = bag_app(3085, 1);
        {
            let p = app3.player.as_mut().unwrap();
            p.void_vault_enabled = false;
            p.banks[3][4] = ItemSlot { kind: 327, name: registry::name(327), count: 2, prefix: 0 };
        }
        app3.inventory[8] = ItemSlot { kind: 4131, name: registry::name(4131), count: 1, prefix: 0 };
        app3.inventory[4] = ItemSlot { kind: 1, name: registry::name(1), count: 1, prefix: 0 };
        app3.ui_right_press = true;
        app3.place_down = true;
        app3.handle_inventory_clicks();
        assert_eq!(app3.inventory[5].count, 0, "the live 4131 scan opened the vault");
        assert_eq!(app3.player.as_ref().unwrap().banks[3][4].count, 1, "one vault key consumed");
        // Conversely, the flag alone is not enough: `void_vault_enabled =
        // true` with NO carried 4131 and a Shadow Key in the vault refuses.
        let mut app4 = bag_app(4879, 1);
        {
            let p = app4.player.as_mut().unwrap();
            p.void_vault_enabled = true;
            p.banks[3][6] = ItemSlot { kind: 329, name: registry::name(329), count: 1, prefix: 0 };
        }
        app4.ui_right_press = true;
        app4.place_down = true;
        app4.handle_inventory_clicks();
        assert_eq!(app4.inventory[5].count, 1, "no carried 4131: the vault stayed shut");
        assert_eq!(app4.player.as_ref().unwrap().banks[3][6].count, 1, "the shadow key stays");
    }

    #[test]
    fn w4_f35_the_container_opens_spare_the_named_streams() {
        // Every family's open rides NamedRngs::global only.
        for kind in [2334u16, 3979, 3205, 4877, 1869, 1774, 3093, 4410, 6142] {
            let mut app = bag_app(kind, 1);
            let pristine: Vec<_> = crate::app::RngKey::ALL
                .iter()
                .map(|k| app.rngs.stream(*k).clone())
                .collect();
            app.ui_right_press = true;
            app.place_down = true;
            app.handle_inventory_clicks();
            for (k, want) in crate::app::RngKey::ALL.iter().zip(pristine) {
                assert_eq!(*app.rngs.stream(*k), want, "kind {kind}: {} pristine", k.name());
            }
        }
    }

    /// Fill every carry slot with an alien full stack so a grant cannot land
    /// and overflows to a world drop.
    fn fill_carry(app: &mut App) {
        for s in app.inventory.iter_mut() {
            *s = ItemSlot { kind: 3, name: registry::name(3), count: 9999, prefix: 0 };
        }
        for s in app.equip.coins.iter_mut() {
            *s = ItemSlot { kind: 3, name: registry::name(3), count: 9999, prefix: 0 };
        }
        for s in app.equip.ammo.iter_mut() {
            *s = ItemSlot { kind: 3, name: registry::name(3), count: 9999, prefix: 0 };
        }
    }

    /// c0060 — the bag money tail reads the fresh `NPC.SetDefaults` `value`
    /// (`Player.cs:7839-7841`), whose tail runs `ScaleStats` (`NPC.cs:17900`)
    /// -> `value = (int)(value * EnemyMoneyDropMultiplier.Sample(difficulty))`
    /// (`NPC.cs:18220`, `GameDifficultyData.cs:71`): classic 1.0, expert and
    /// master 2.5, legendary (FTW) 3.5.
    #[test]
    fn the_bag_money_reads_the_difficulty_curve() {
        fn open_money(game_mode: i32, ftw: bool) -> f64 {
            let mut app = bag_app(3318, 3);
            app.world.game_mode = game_mode;
            if ftw {
                app.world
                    .seeds
                    .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
            }
            app.ui_right_press = true;
            app.place_down = true;
            app.handle_inventory_clicks();
            coin_copper(&app) as f64
        }
        let classic = open_money(0, false);
        let expert = open_money(1, false);
        let master = open_money(2, false);
        let legendary = open_money(2, true);
        assert!(classic > 0.0, "the classic bag minted coins");
        let expert_ratio = expert / classic;
        let master_ratio = master / classic;
        let legendary_ratio = legendary / classic;
        assert!(
            (2.2..2.8).contains(&expert_ratio),
            "expert multiplier 2.5, got {expert_ratio}"
        );
        assert!(
            (2.2..2.8).contains(&master_ratio),
            "master multiplier 2.5, got {master_ratio}"
        );
        assert!(
            (3.2..3.8).contains(&legendary_ratio),
            "legendary multiplier 3.5, got {legendary_ratio}"
        );
    }

    /// c0061 — `Item.NewItem`'s no-velocity tail branches on
    /// `ItemID.Sets.ItemNoGravity[type]` (`Item.cs:41934-41943`):
    /// `Y = Next(-30, 31) * 0.1` for a floating item (547), else
    /// `Next(-40, -15) * 0.1`.
    #[test]
    fn the_overflow_drop_honours_item_no_gravity() {
        // 547 is in `ItemID.Sets.ItemNoGravity` (item.rs ITEM_NO_GRAVITY).
        assert!(crate::item::item_no_gravity(547));
        let mut app = bag_app(3318, 3);
        fill_carry(&mut app);
        let mut rng = tr_core::UnifiedRandom::new(0x5eed);
        let mut expect = rng.clone();
        let vx = expect.next_range(-30, 31) as f32 * 0.1;
        let vy = expect.next_range(-30, 31) as f32 * 0.1;
        app.fill_one_grant(
            crate::boss_bags::BagGrant { item: 547, stack: 5, prefix: 0 },
            &mut rng,
        );
        assert_eq!(app.items.len(), 1, "the overflow spawned");
        let d = &app.items[0];
        assert_eq!(d.kind, 547);
        assert!((d.vel.x - vx).abs() < f32::EPSILON);
        assert!(
            (d.vel.y - vy).abs() < f32::EPSILON,
            "ItemNoGravity Y is Next(-30, 31)*0.1"
        );
        assert_eq!(rng, expect, "two draws");

        // Gravity item twin (Dirt 3): Y Next(-40, -15).
        let mut app = bag_app(3318, 3);
        fill_carry(&mut app);
        let mut rng = tr_core::UnifiedRandom::new(0x5eed);
        let mut expect = rng.clone();
        let vx = expect.next_range(-30, 31) as f32 * 0.1;
        let vy = expect.next_range(-40, -15) as f32 * 0.1;
        app.fill_one_grant(
            crate::boss_bags::BagGrant { item: 3, stack: 5, prefix: 0 },
            &mut rng,
        );
        assert_eq!(app.items.len(), 1);
        assert!((app.items[0].vel.x - vx).abs() < f32::EPSILON);
        assert!(
            (app.items[0].vel.y - vy).abs() < f32::EPSILON,
            "the gravity Y stays Next(-40, -15)*0.1"
        );
        assert_eq!(rng, expect, "two draws");
    }

    /// c0062 — `ItemSlot.TryOpenContainer`'s tail (`ItemSlot.cs:1771-1781`)
    /// plays `SoundEngine.PlaySound(7)`: case 7 draws one `Next(-10, 11) * 0.01`
    /// pitch and replaces the single Grab voice
    /// (`LegacySoundPlayer.cs:717-727`), after the stack decrement.
    #[test]
    fn the_container_open_plays_the_case7_grab_pitch_draw() {
        let mut app = bag_app(3318, 2);
        let before = app.audio.played_count();
        let mut rng = tr_core::UnifiedRandom::new(0x77);
        let mut expect = rng.clone();
        let _ = expect.next_range(-10, 11);
        app.finish_container_open(5, &mut rng);
        assert_eq!(app.inventory[5].count, 1, "the stack decremented");
        assert_eq!(app.audio.played_count(), before + 1, "SoundEngine.PlaySound(7)");
        assert_eq!(rng, expect, "one Next(-10, 11) Grab pitch draw");
    }
}

#[cfg(test)]
mod w4_g21_sound_site_tests {
    //! W4-g21 — the Main.cs PlaySound sites 1-90 batch: the map-icon row's
    //! clicks (`Main.cs:42186`/`:42195`/`:42200`/`:42205`), the emotes button
    //! (`:43536`) and the bestiary button (`:43591`). WRITTEN NOT RUN
    //! (the wave's code-only mode).
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    fn inv_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app
    }

    /// `Main.cs:42181-42191`: the k0 icon closes the inventory and opens the
    /// fullscreen map with `SoundEngine.PlaySound(10)` (`:42186`).
    #[test]
    fn the_fullscreen_map_icon_plays_menu_open() {
        let mut app = inv_app();
        app.map = Some(crate::map::WorldMap::new(&app.world));
        let (sw, sh) = app.screen_size();
        let [x, y] = ui::chrome::map_icon_rect(0, Vec2::new(sw, sh));
        app.mouse_pos = Vec2::new(x + 5.0, y + 5.0);
        let before = app.audio.played_count();
        let cues = app.audio.played_cues().len();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(!app.inventory_open, "the inventory closed (`:42183`)");
        assert!(app.map.as_ref().is_some_and(|m| m.open), "the map opened");
        assert_eq!(app.audio.played_count(), before + 1, "one Menu_Open cue");
        let c = app.audio.played_cues();
        let fired: Vec<&str> = c[cues..].iter().map(String::as_str).collect();
        assert_eq!(fired, ["Menu_Open"], "PlaySound(10) is Menu_Open (`:42186`)");
    }

    /// `Main.cs:42192-42206`: the k1/2/3 icons switch `mapStyle` and each
    /// plays `SoundEngine.PlaySound(12)` AFTER the write.
    #[test]
    fn the_map_style_icons_tick_after_the_style_write() {
        for k in 1..4usize {
            let mut app = inv_app();
            // Pre-set a style DIFFERENT from `k - 1` so the write is witnessed
            // (the fixture default 1 would make k == 2 a no-op pass, Main.cs:898).
            app.map_style = if k as i32 - 1 == 1 { 2 } else { 1 };
            let (sw, sh) = app.screen_size();
            let [x, y] = ui::chrome::map_icon_rect(k, Vec2::new(sw, sh));
            app.mouse_pos = Vec2::new(x + 5.0, y + 5.0);
            let before = app.audio.played_count();
            let cues = app.audio.played_cues().len();
            app.ui_left_press = true;
            app.handle_inventory_clicks();
            assert_eq!(app.map_style, k as i32 - 1, "mapStyle = k-1");
            assert_eq!(
                app.audio.played_count(),
                before + 1,
                "one Menu_Tick cue (k={k})"
            );
            let c = app.audio.played_cues();
            let fired: Vec<&str> = c[cues..].iter().map(String::as_str).collect();
            assert_eq!(
                fired,
                ["Menu_Tick"],
                "PlaySound(12) is Menu_Tick (k={k})"
            );
            assert!(app.inventory_open, "the style switch keeps the inventory");
        }
    }

    /// `Main.cs:43536-43537`: the emotes button's click plays sound 12 BEFORE
    /// `IngameFancyUI.OpenUIState` closes the inventory.
    #[test]
    fn the_emotes_button_click_ticks() {
        let mut app = inv_app();
        app.mouse_pos = Vec2::new(539.0, 283.0); // inside the (534,278) 30x30 box
        let before = app.audio.played_count();
        let cues = app.audio.played_cues().len();
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert!(app.emotes.menu_open, "the wheel opened");
        assert!(!app.inventory_open, "the inventory closed");
        assert_eq!(app.audio.played_count(), before + 1, "the `:43536` tick");
        let c = app.audio.played_cues();
        let fired: Vec<&str> = c[cues..].iter().map(String::as_str).collect();
        assert_eq!(fired, ["Menu_Tick"], "PlaySound(12) is Menu_Tick (`:43536`)");
        assert!(!app.ui_left_press, "the press was consumed");
    }

    /// `Main.cs:43591-43592`: the bestiary button's click plays sound 12 BEFORE
    /// `IngameFancyUI.OpenUIState(Main.BestiaryUI)`.
    #[test]
    fn the_bestiary_button_click_ticks() {
        let mut app = inv_app();
        app.mouse_pos = Vec2::new(503.0, 283.0); // inside the (498,278) 30x30 box
        let before = app.audio.played_count();
        let cues = app.audio.played_cues().len();
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
        assert!(app.bestiary_open, "the bestiary opened");
        assert!(!app.inventory_open, "the inventory closed");
        assert_eq!(app.audio.played_count(), before + 1, "the `:43591` tick");
        let c = app.audio.played_cues();
        let fired: Vec<&str> = c[cues..].iter().map(String::as_str).collect();
        assert_eq!(fired, ["Menu_Tick"], "PlaySound(12) is Menu_Tick (`:43591`)");
        assert!(!app.ui_left_press, "the press was consumed");
    }

    /// Press the centre of `LEFT_ROWS[i]` in the open in-game options window
    /// (the same rect `ui::ingame_options::click` hit-tests).
    fn click_options_left_row(app: &mut App, i: usize) {
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let rect = ui::ingame_options::left_row_rect(
            screen,
            &app.lookups,
            i,
            app.ingame_options.left_scale[i],
        );
        app.mouse_pos = Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        app.ui_left_press = true;
        app.handle_bestiary_clicks();
    }

    /// HUD bug #26 — the Settings window's Close row runs
    /// `IngameOptions.Close` (`IngameOptions.cs:99-111`): the window shuts,
    /// sound 11 plays (`:106`) and **`Main.playerInventory = true` (`:108`)**
    /// re-opens the inventory/equipment UI instead of blanking the HUD.
    /// `LEFT_ROWS[6]` is the Close row.
    #[test]
    fn w4_hud26_the_settings_close_row_reopens_the_inventory() {
        let mut app = inv_app();
        app.ingame_options.open = true;
        // Vanilla sets the flag unconditionally, so start from the worst case.
        app.inventory_open = false;
        let before = app.audio.played_count();
        let cues = app.audio.played_cues().len();
        click_options_left_row(&mut app, 6);
        assert!(!app.ingame_options.open, "the Close row shuts the window");
        assert!(app.inventory_open, "`Main.playerInventory = true` (`:108`)");
        assert_eq!(app.audio.played_count(), before + 1, "Close() plays 11 (`:106`)");
        let c = app.audio.played_cues();
        let fired: Vec<&str> = c[cues..].iter().map(String::as_str).collect();
        assert_eq!(fired, ["Menu_Close"], "PlaySound(11) is Menu_Close (`:106`)");
        assert!(!app.ui_left_press, "the press was consumed");
    }

    /// The Achievements row hands off through `IngameFancyUI.OpenUIState` →
    /// `IngameUIWindows.CloseAll`, whose tail closes the inventory again
    /// (`IngameUIWindows.cs:58-60`), so the hand-off must not leave it open
    /// behind the overlay.
    #[test]
    fn w4_hud26_the_settings_achievements_row_leaves_the_inventory_closed() {
        let mut app = inv_app();
        app.ingame_options.open = true;
        assert!(app.inventory_open);
        click_options_left_row(&mut app, 5);
        assert!(app.achievements_open, "the overlay opened");
        assert!(!app.ingame_options.open);
        assert!(
            !app.inventory_open,
            "CloseAll's tail (`IngameUIWindows.cs:58-60`)"
        );
    }

    // ---- W4-g21 batch 5 (hosts 71/72/73) — WRITTEN NOT RUN (code-only) ----

    /// The three icon sheets at synthetic round sizes (the geometry rides
    /// the `Frame` cell math, not the retail pixels): Lock 20x22 → cell
    /// 10x22, BlockReplace 36x26 → cell 12x26, Extra_211 52x28 → cell 13x28.
    fn batch5_icons(app: &mut App) {
        let rect = |w, h| {
            Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: w,
                height: h,
                plain_frame: (0, 0),
            })
        };
        app.lookups.atlas_size = (8192, 8192);
        app.lookups.hb_lock = [rect(20, 22), rect(20, 22)];
        app.lookups.block_replace = rect(36, 26);
        app.lookups.torch_biome = rect(52, 28);
    }

    /// `Main.cs:43637-43641`: the hotbar-lock icon's left press plays sound
    /// 22 (`SoundID.Unlock`, `:43639`) and flips `hbLocked` (`:43640`); the
    /// locked hotbar then refuses the closed-hotbar pointer select
    /// (`:44762`/`:44766`), and a second press unlocks it again.
    #[test]
    fn batch5_hotbar_lock_click_flips_and_gates_the_closed_hotbar() {
        let mut app = inv_app();
        batch5_icons(&mut app);
        // Inside the idle box (0,21)..(9,40.8).
        app.mouse_pos = Vec2::new(4.0, 30.0);
        let before = app.audio.played_count();
        let cues = app.audio.played_cues().len();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(app.player.as_ref().unwrap().hb_locked, "locked (`:43640`)");
        assert_eq!(app.audio.played_count(), before + 1, "one Unlock cue (`:43639`)");
        let c = app.audio.played_cues();
        let fired: Vec<&str> = c[cues..].iter().map(String::as_str).collect();
        assert_eq!(fired, ["Unlock"], "PlaySound(22) is Unlock (`:43639`)");
        // The closed-hotbar hover/click gate (`:44762`/`:44766`) refuses the
        // locked hotbar: no buffered select.
        app.inventory_open = false;
        app.inventory[3] = crate::item::ItemSlot {
            kind: 9,
            name: registry::name(9),
            count: 6,
            prefix: 0,
        };
        app.mouse_pos = Vec2::new(175.0, 40.0); // closed-hotbar slot 3
        app.ui_left_press = true;
        app.mine_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.selection.buffered, -1, "the locked hotbar refuses");
        // Unlock through the icon again, then the select buffers.
        app.inventory_open = true;
        app.mouse_pos = Vec2::new(4.0, 30.0);
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(!app.player.as_ref().unwrap().hb_locked, "unlocked");
        app.inventory_open = false;
        app.mouse_pos = Vec2::new(175.0, 40.0);
        app.ui_left_press = true;
        app.mine_down = true;
        app.handle_inventory_clicks();
        assert_eq!(app.selection.buffered, 3, "the unlocked hotbar selects");
    }

    /// `Main.cs:43675-43679`: the block-replacement icon's left press plays
    /// sound 22 (`:43677`) and flips `builderAccStatus[10]` (`:43678`,
    /// `enabled ? 1 : 0`) — the `TileReplacementEnabled` getter
    /// (`Player.cs:3360`) follows.
    #[test]
    fn batch5_block_replace_click_flips_the_builder_status() {
        let mut app = inv_app();
        batch5_icons(&mut app);
        // Inside the idle box (0,44)..(10.8,67.4).
        app.mouse_pos = Vec2::new(5.0, 50.0);
        assert!(app.player.as_ref().unwrap().tile_replacement_enabled());
        let before = app.audio.played_count();
        let cues = app.audio.played_cues().len();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().builder_acc_status[10], 1);
        assert!(!app.player.as_ref().unwrap().tile_replacement_enabled());
        assert_eq!(app.audio.played_count(), before + 1, "one Unlock cue (`:43677`)");
        let c = app.audio.played_cues();
        let fired: Vec<&str> = c[cues..].iter().map(String::as_str).collect();
        assert_eq!(fired, ["Unlock"], "PlaySound(22) is Unlock (`:43677`)");
        // A second press turns it back on.
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(app.player.as_ref().unwrap().tile_replacement_enabled());
        // The closed inventory never flips (the icons gate on
        // `playerInventory`, `:43653`).
        app.inventory_open = false;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(app.player.as_ref().unwrap().tile_replacement_enabled());
    }

    /// `Main.cs:43691-43729` + `:48906`: the torch-biome icon draws/clicks
    /// only while `unlockedBiomeTorches`; the press plays sound 22 (`:43717`)
    /// and flips `builderAccStatus[11]` (`:43718`) — `UsingBiomeTorches`
    /// (`Player.cs:3937-3951`) gates on BOTH the unlock and the toggle.
    #[test]
    fn batch5_torch_biome_click_needs_the_unlock_and_flips_the_toggle() {
        let mut app = inv_app();
        batch5_icons(&mut app);
        // Inside the idle box (0,68)..(11.7,93.2).
        app.mouse_pos = Vec2::new(5.0, 75.0);
        // Without the unlock the icon never draws (`:48906`) — no flip.
        let before = app.audio.played_count();
        let cues = app.audio.played_cues().len();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().builder_acc_status[11], 0);
        assert_eq!(app.audio.played_count(), before, "no cue without the unlock");
        // Unlocked: the press flips the toggle OFF (`enabled ? 1 : 0`).
        app.player.as_mut().unwrap().unlocked_biome_torches = true;
        assert!(app.player.as_ref().unwrap().using_biome_torches());
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.player.as_ref().unwrap().builder_acc_status[11], 1);
        assert!(!app.player.as_ref().unwrap().using_biome_torches());
        assert_eq!(app.audio.played_count(), before + 1, "one Unlock cue (`:43717`)");
        let c = app.audio.played_cues();
        let fired: Vec<&str> = c[cues..].iter().map(String::as_str).collect();
        assert_eq!(fired, ["Unlock"], "PlaySound(22) is Unlock (`:43717`)");
        // The setter writes ONLY builderAccStatus[11] (`Player.cs:3947-3950`).
        app.player.as_mut().unwrap().set_using_biome_torches(true);
        assert_eq!(app.player.as_ref().unwrap().builder_acc_status[11], 0);
        assert!(app.player.as_ref().unwrap().using_biome_torches());
    }
}

#[cfg(test)]
mod w4_e18_fullmap_close_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::map::WorldMap;

    /// A headless App with a real-sized world and the fullscreen map open.
    fn close_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("close".into(), 260, 200);
        app.map = Some(WorldMap::new(&app.world));
        app.map.as_mut().unwrap().set_open(true);
        app
    }

    /// W4-e18 residual census (+ K10-6r/K10-28): the close button's press
    /// (`Main.cs:57548-57566`) closes the fullscreen map. The box is
    /// `(10, screenHeight - 40 [-15])` 32x30 inclusive in LOGICAL space; the
    /// headless `flow_app` falls back to 1280x720, and the pointer/box are
    /// scaled by `Main.UIScale`.
    #[test]
    fn w4_e18_the_close_button_press_closes_the_map() {
        let mut app = close_app();
        let s = app.settings.applied_ui_scale(1280.0, 720.0).max(1e-6);
        let ui_screen = Vec2::new(1280.0 / s, 720.0 / s);
        let [x, y] = ui::chrome::fullmap_close_button_pos(ui_screen, false);
        app.ui_left_press = true;
        app.mouse_pos = Vec2::new((x + 16.0) * s, (y + 15.0) * s);
        app.handle_fullmap_close();
        assert!(!app.map.as_ref().unwrap().open, "the press closed the map");
    }

    /// W4-e18 (+ K10-6r): a press one pixel outside the box does not close
    /// the map (`Main.cs:57556`'s inclusive edges, logical space).
    #[test]
    fn w4_e18_a_press_outside_the_box_leaves_the_map_open() {
        let mut app = close_app();
        let s = app.settings.applied_ui_scale(1280.0, 720.0).max(1e-6);
        let ui_screen = Vec2::new(1280.0 / s, 720.0 / s);
        let [x, y] = ui::chrome::fullmap_close_button_pos(ui_screen, false);
        app.ui_left_press = true;
        // x = 10 + 32 + 1 is past the right edge.
        app.mouse_pos = Vec2::new((x + 33.0) * s, (y + 15.0) * s);
        app.handle_fullmap_close();
        assert!(app.map.as_ref().unwrap().open, "outside the box: no close");
        // And the corner itself IS inside (inclusive).
        app.mouse_pos = Vec2::new((x + 32.0) * s, (y + 30.0) * s);
        app.handle_fullmap_close();
        assert!(!app.map.as_ref().unwrap().open, "the corner closes the map");
    }

    /// W4-e18 (+ K10-28): with FPS shown the box shifts up 15 logical px.
    #[test]
    fn w4_e18_show_frame_rate_shifts_the_close_button_up() {
        let mut app = close_app();
        app.show_frame_rate = true;
        let s = app.settings.applied_ui_scale(1280.0, 720.0).max(1e-6);
        let ui_screen = Vec2::new(1280.0 / s, 720.0 / s);
        let [x, y] = ui::chrome::fullmap_close_button_pos(ui_screen, true);
        app.ui_left_press = true;
        app.mouse_pos = Vec2::new((x + 16.0) * s, (y + 15.0) * s);
        app.handle_fullmap_close();
        assert!(!app.map.as_ref().unwrap().open, "the shifted box closes");
    }

    /// W4-e18 (written, not run - code-only): with the map shut the handler
    /// is a no-op even on the box (the C# block lives inside the
    /// `Main.mapFullscreen` branch, `Main.cs:57305`; the close box is
    /// `Main.cs:57548-57566`).
    #[test]
    fn w4_e18_the_handler_is_a_no_op_with_the_map_shut() {
        let mut app = close_app();
        app.map.as_mut().unwrap().set_open(false);
        app.ui_left_press = true;
        app.mouse_pos = Vec2::new(26.0, 695.0);
        let played = app.audio.played_count();
        let cues = app.audio.played_cues().len();
        let inventory = app.inventory_open;
        let buffered = app.selection.buffered;
        let block_mouse = app.block_mouse;
        app.handle_fullmap_close();
        assert!(!app.map.as_ref().unwrap().open, "the map stays shut");
        assert_eq!(app.audio.played_count(), played, "no cue with the map shut");
        assert_eq!(app.audio.played_cues().len(), cues, "no cue recorded");
        assert_eq!(app.inventory_open, inventory, "the inventory is untouched");
        assert_eq!(app.selection.buffered, buffered, "the selection is untouched");
        assert_eq!(app.block_mouse, block_mouse, "block_mouse is untouched");
        assert!(app.ui_left_press, "the early return does not consume the press");
        // Contrast: the SAME in-box press with the map open closes it and
        // plays the one Menu_Open cue (`Main.cs:57563-57564`).
        app.map.as_mut().unwrap().set_open(true);
        app.handle_fullmap_close();
        assert!(!app.map.as_ref().unwrap().open, "the open-map in-box press closes");
        assert_eq!(app.audio.played_count(), played + 1, "one Menu_Open cue");
        let c = app.audio.played_cues();
        let fired: Vec<&str> = c[cues..].iter().map(String::as_str).collect();
        assert_eq!(fired, ["Menu_Open"], "PlaySound(10) is Menu_Open (`:57563`)");
    }
}

#[cfg(test)]
mod w4_e18_map_icon_row_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::map::WorldMap;

    /// W4-e18 final sweep (written, not run - code-only): the inventory's
    /// map-icon row (`Main.cs:42142-42212`) — icon 0 opens the fullscreen map
    /// through the shared `TryOpeningFullscreenMap` block (close inventory,
    /// `SetTalkNPC(-1)`, scale 2.5), icons 1/2/3 set `mapStyle` 0/1/2. The
    /// headless `flow_app` has no gpu, so `screen_size` falls back to the
    /// 1280x720 default (`world_sim/camera.rs`) — icon k sits at
    /// `(840 + k*32, 40)` (the `>= 940` horizontal branch); the hit box is
    /// the inclusive 32x30 (`:42173`). (The e18 original pinned the 1600x900
    /// frame — re-derived for the union's actual headless default.)
    #[test]
    fn w4_e18_the_map_icon_row_opens_the_map_and_sets_the_style() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("icons".into(), 260, 200);
        app.map = Some(WorldMap::new(&app.world));
        app.inventory_open = true;
        app.talk_npc = Some(0);
        // Icon 2 (the minimap style, k == 2 -> mapStyle 1, `Main.cs:42197-42201`).
        // Pre-set a non-matching style so the k == 2 write is witnessed (the
        // fixture default map_style == 1, `Main.cs:898`, would make it vacuous).
        app.map_style = 2;
        app.ui_left_press = true;
        app.mouse_pos = Vec2::new(840.0 + 2.0 * 32.0 + 4.0, 44.0);
        let cues = app.audio.played_cues().len();
        app.handle_inventory_clicks();
        assert_eq!(app.map_style, 1, "k == 2 sets mapStyle 1");
        let c = app.audio.played_cues();
        let fired: Vec<&str> = c[cues..].iter().map(String::as_str).collect();
        assert_eq!(fired, ["Menu_Tick"], "PlaySound(12) is Menu_Tick (`:42200`)");
        assert!(app.inventory_open, "a style icon keeps the inventory open");
        // Icon 0 opens the fullscreen map + closes the inventory + clears
        // the dialog (`Main.cs:42181-42191` = `Player.cs:29346-29362`).
        app.ui_left_press = true;
        app.mouse_pos = Vec2::new(844.0, 44.0);
        app.handle_inventory_clicks();
        assert!(app.map.as_ref().unwrap().open, "icon 0 opens the map");
        assert!(!app.inventory_open, "and closes the inventory");
        assert_eq!(app.talk_npc, None, "SetTalkNPC(-1)");
        assert_eq!(
            app.map.as_ref().unwrap().scale,
            crate::map::MAP_FULLSCREEN_SCALE_DEFAULT,
            "scale 2.5 (`:42187`)"
        );
    }
}

#[cfg(test)]
mod f129_fix_tests {
    //! F129 — C# 1.4.6.2 alignment witnesses: `FitsAmmoSlot`'s full formula
    //! (`Item.cs:1364-1371`), the int-truncated grid cell origin
    //! (`Main.cs:42112-42116`), `mouse_interface_now`'s missing hover
    //! surfaces (`Main.cs:42177`, `:42320-42322`, `:42956`, `:43067`), the
    //! shift-trash `CoinSlot.ForceSlotState` (`ItemSlot.cs:746`) and the
    //! `HandleOnEquip` call sites (`ItemSlot.cs:1003-1011`, `:1678-1691`).
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    fn inv_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app
    }

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        }
    }

    fn achievement_done(app: &App, name: &str) -> bool {
        app.achievements.list.iter().any(|a| a.name == name && a.completed)
    }

    #[test]
    fn f129_fits_ammo_slot_matches_the_csharp_formula() {
        // `Item.cs:1366`: `if ((type != 0 && ammo <= 0 && bait <= 0 &&
        // type != 530 && type != 849 && !PaintOrCoating) || notAmmo) return
        // type == 353; return true;`
        assert!(fits_ammo_slot(0), "air fits");
        assert!(fits_ammo_slot(40), "an ammo item fits");
        assert!(fits_ammo_slot(530), "the literal 530 exception");
        assert!(fits_ammo_slot(849), "the literal 849 exception");
        assert!(fits_ammo_slot(353), "notAmmo's type == 353 carve-out");
        assert!(!fits_ammo_slot(9), "no ammo/bait flag");
        assert!(!fits_ammo_slot(27), "the acorn is notAmmo");
        assert!(!fits_ammo_slot(71), "coins are notAmmo");
        let paint = (1u16..6000)
            .find(|&k| crate::item::paint_or_coating(k))
            .expect("a paint/coating kind exists");
        assert!(fits_ammo_slot(paint), "PaintOrCoating fits ammo ({paint})");
    }

    #[test]
    fn f129_inventory_grid_hit_truncates_cell_origins() {
        let scales = [1.0f32; HOTBAR];
        // `num7 = (int)(20f + i * 56 * 0.85)` (`Main.cs:42112`): slot 1's
        // origin is 67 (not 67.6), so x = 67 hits slot 1; x = 66 sits in the
        // gap after slot 0's 20..64.2 box.
        assert_eq!(
            slot_at_mouse_fields(Vec2::new(67.0, 30.0), true, &scales, false),
            Some(1)
        );
        assert_eq!(
            slot_at_mouse_fields(Vec2::new(66.0, 30.0), true, &scales, false),
            None
        );
        assert_eq!(
            slot_at_mouse_fields(Vec2::new(64.0, 30.0), true, &scales, false),
            Some(0)
        );
        // The same truncation on the row origin: j = 1 starts at 67, so
        // y = 67 is slot 10 (the old float origin 67.6 rejected it).
        assert_eq!(
            slot_at_mouse_fields(Vec2::new(30.0, 67.0), true, &scales, false),
            Some(10)
        );
        assert_eq!(
            slot_at_mouse_fields(Vec2::new(30.0, 66.0), true, &scales, false),
            None
        );
        // `App::slot_at_mouse` reads the same helper over the logical pointer.
        let mut app = inv_app();
        app.mouse_pos = Vec2::new(67.0, 30.0);
        assert_eq!(app.slot_at_mouse(), Some(1));
    }

    #[test]
    fn f129_mouse_interface_covers_quick_stack_sort_and_map_icons() {
        let mut app = inv_app();
        // Quick Stack All `(498..528, 244..274)` and Sort Inventory
        // `(534..564, 244..274)` (`Main.cs:42933-42956`, `:42970-42980`).
        app.mouse_pos = Vec2::new(503.0, 250.0);
        assert!(
            app.mouse_interface_now(),
            "the Quick Stack All button claims the mouse"
        );
        app.mouse_pos = Vec2::new(540.0, 250.0);
        assert!(
            app.mouse_interface_now(),
            "the Sort Inventory button claims the mouse"
        );
        // Both buttons only exist while `chest == -1 && npcShop == 0`
        // (`Main.cs:42930`/`:42967`).
        app.player.as_mut().unwrap().chest = 0;
        app.mouse_pos = Vec2::new(503.0, 250.0);
        assert!(!app.mouse_interface_now(), "an open chest hides the buttons");
        app.player.as_mut().unwrap().chest = -1;
        // Map-style icon row (`Main.cs:42142-42177`, `mapEnabled`).
        let (sw, sh) = app.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        app.settings.map_enabled = true;
        for k in 0..4usize {
            let [x, y] = ui::chrome::map_icon_rect(k, screen);
            app.mouse_pos = Vec2::new(x + 4.0, y + 4.0);
            assert!(app.mouse_interface_now(), "map icon {k} claims the mouse");
        }
        let [x, y] = ui::chrome::map_icon_rect(1, screen);
        app.mouse_pos = Vec2::new(x + 4.0, y + 4.0);
        app.settings.map_enabled = false;
        assert!(!app.mouse_interface_now(), "mapEnabled false drops the row");
    }

    #[test]
    fn f129_mouse_interface_covers_loadout_buttons_and_misc_ticks() {
        let mut app = inv_app();
        app.equip_page = 0;
        let (sw, sh) = app.hud_screen_size();
        let show = ui::inventory::ExtraAccessoryShow::of(app.player.as_ref());
        let base_y = ui::inventory::equip_page_base_y(sh, app.main_m_h(), show);
        let rows = ui::loadout::row_count(show.demon_heart, show.master);
        let r = ui::loadout::button_rect(sw, base_y, rows, 0);
        let button = Vec2::new(r[0] + 8.0, r[1] + 8.0);
        app.mouse_pos = button;
        assert!(
            app.mouse_interface_now(),
            "loadout button 0 claims the mouse on page 0 (`Main.cs:43063-43067`)"
        );
        app.equip_page = ui::inventory::EQUIP_PAGE_MISC;
        app.mouse_pos = button;
        assert!(
            !app.mouse_interface_now(),
            "the loadout buttons draw on page 0 only (`Main.cs:42483`)"
        );
        // Pet/light tick (`Main.cs:42312,42320-42322`): r2 = (r.Left + 34,
        // r.Top - 2, 16, 16) reaches outside the 44 px misc cell.
        let tick_pos = ui::inventory::misc_tick_pos(sw, base_y, 0);
        let tick_point = Vec2::new(tick_pos.x + 12.0, tick_pos.y + 12.0);
        app.mouse_pos = tick_point;
        assert!(
            app.mouse_interface_now(),
            "the pet tick claims the mouse outside the cell"
        );
        // The tick hover is gated on `mouseItem.IsAir` (`Main.cs:42314`).
        app.mouse_item = slot(3, 1);
        assert!(!app.mouse_interface_now(), "a held cursor item drops the tick");
        app.mouse_item = EMPTY_SLOT;
        // Super-cart tick row 2 (`Main.cs:42344-42355`) only exists with
        // `unlockedSuperCart`.
        let cart_pos = ui::inventory::misc_tick_pos(sw, base_y, 2);
        let cart_point = Vec2::new(cart_pos.x + 12.0, cart_pos.y + 12.0);
        app.mouse_pos = cart_point;
        assert!(!app.mouse_interface_now(), "locked super-cart tick is inert");
        app.player.as_mut().unwrap().unlocked_super_cart = true;
        assert!(
            app.mouse_interface_now(),
            "the unlocked super-cart tick claims the mouse"
        );
    }

    #[test]
    fn f129_coin_ammo_trash_resets_the_coin_slot_state() {
        let mut app = inv_app();
        app.equip.coins[0] = slot(71, 5);
        app.equip.ammo[1] = slot(40, 7);
        let coin_slot = crate::inv::coin_slot_index(0) as i32;
        let ammo_slot = crate::inv::ammo_slot_index(1) as i32;
        app.coin_slot.force_slot_state(coin_slot, 1, 72, 99);
        app.coin_slot.force_slot_state(ammo_slot, 2, 72, 99);
        // `ItemSlot.cs:741-746`: `item.TurnToAir()` then
        // `CoinSlot.ForceSlotState(slot, context, inv[slot])`.
        app.cursor_override = CURSOR_TRASH;
        app.coin_ammo_click(1, 0, true);
        assert_eq!(app.equip.coins[0], EMPTY_SLOT, "the coin cell turns to air");
        assert_eq!(app.equip.trash, slot(71, 5));
        assert_eq!(
            app.coin_slot.entry_rank(coin_slot, 1),
            (0, 0),
            "ForceSlotState resets ctx 1"
        );
        app.cursor_override = CURSOR_TRASH;
        app.coin_ammo_click(2, 1, true);
        assert_eq!(app.equip.ammo[1], EMPTY_SLOT, "the ammo cell turns to air");
        assert_eq!(app.equip.trash, slot(40, 7));
        assert_eq!(
            app.coin_slot.entry_rank(ammo_slot, 2),
            (0, 0),
            "ForceSlotState resets ctx 2"
        );
    }

    #[test]
    fn f129_handle_on_equip_only_fires_on_a_successful_left_equip() {
        // Right-click pickup never fires `HandleOnEquip` (`ItemSlot.cs:1678-1691`).
        let mut app = inv_app();
        app.equip.misc_equips[4] = slot(84, 2);
        app.equip_slot_click(16, 4, false, false);
        assert_eq!(app.equip.misc_equips[4].count, 1, "the split took one");
        assert!(
            !achievement_done(&app, "HOLD_ON_TIGHT"),
            "right-click pickup fires no hook"
        );

        // A refused left click (`PickItemMovementAction == -1`) fires nothing
        // (`ItemSlot.cs:900-903` skips the early return at a press edge, and
        // `switch (num)` at `:904` has no matching case for -1).
        let mut app = inv_app();
        app.equip.armor[0] = slot(1, 1);
        app.equip.armor[1] = slot(2, 1);
        app.equip.armor[2] = slot(3, 1);
        app.mouse_item = slot(9, 1); // Wood is no armour
        app.equip_slot_click(8, 0, true, false);
        assert!(
            !achievement_done(&app, "MATCHING_ATTIRE"),
            "a refused left click fires no hook"
        );

        // A successful left equip fires it once (`ItemSlot.cs:1064-1074`).
        let mut app = inv_app();
        app.mouse_item = slot(84, 1);
        app.equip_slot_click(16, 4, true, false);
        assert_eq!(app.equip.misc_equips[4], slot(84, 1));
        assert!(
            achievement_done(&app, "HOLD_ON_TIGHT"),
            "the equip hook fired"
        );
    }
}

#[cfg(test)]
mod f499_fix_tests {
    //! F499 — C# 1.4.6.2 alignment witnesses: the `newAndShiny` hover clear
    //! gate (`ItemSlot.cs:893`/`:1621`), the page-tab-3 capture arm
    //! (`Main.cs:43966-43993`), the cursor-6 Journey research pre-step
    //! (`ItemSlot.cs:731-748`), the cursor-9 `ForceSlotState` tail (`:820`),
    //! the cursor-7 TransferToBackpack contexts 5/6/29 (`:688-696`, `:749-771`)
    //! and `NearbyChests.GetBanksInRangeOf`'s projectile half + inactive-tile
    //! scan (`NearbyChests.cs:33-91`).
    use super::*;
    use crate::app::flow::front_flow_tests::{flow_app, install_frame_world};
    use crate::chest::WorldChest;

    fn inv_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app
    }

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        }
    }

    fn chest_app(slots: Vec<ItemSlot>) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.world_chests.push(WorldChest {
            tile: (20, 10),
            slots,
            name: String::new(),
            max_items: crate::chest::DEFAULT_MAX_ITEMS as usize,
            ..Default::default()
        });
        app.player = Some(crate::player::Player::spawn(&app.world));
        let p = app.player.as_mut().unwrap();
        p.chest = 0;
        p.chest_x = 20;
        p.chest_y = 10;
        app
    }

    /// c0064 (`13/a13-146`): `newAndShiny` clears only in `ItemSlot.LeftClick`/
    /// `RightClick` (`ItemSlot.cs:893`/`:1621`) reached from `ItemSlot.Handle`
    /// (`Main.cs:42123`) while the inventory is open; the closed hotbar only
    /// draws (`ItemSlot.Draw` ctx 13, `Main.cs:44783`), so a hover there keeps
    /// the glow.
    #[test]
    fn c0064_new_and_shiny_clears_only_with_the_inventory_open() {
        let mut app = inv_app();
        app.inventory_open = false;
        app.new_and_shiny[3] = true;
        app.mouse_pos = Vec2::new(160.0, 40.0); // closed-hotbar slot 3
        app.handle_inventory_clicks();
        assert!(
            app.new_and_shiny[3],
            "the closed hotbar hover must not clear the glow"
        );
        app.inventory_open = true;
        app.new_and_shiny[0] = true;
        app.mouse_pos = Vec2::new(30.0, 30.0); // inventory grid slot 0
        app.handle_inventory_clicks();
        assert!(!app.new_and_shiny[0], "the open-inventory hover clears");
        assert!(app.new_and_shiny[3], "untouched slots keep the glow");
    }

    /// c0065 (`13/a13-147`): `Main.DrawPageIcons`' tab-3 arm
    /// (`Main.cs:43966-43993`): `CaptureManager.Instance.Active = true`
    /// (`ToggleCamera(true)` plays 10 on the activation edge,
    /// `CaptureManager.cs:29-42`, `CaptureInterface.cs:1054-1074`),
    /// `blockMouse = true` (`:43979`), then `PlaySound(10)` (`:43992`);
    /// `CaptureModeDisabled` silences the press (`:43968-43970`).
    #[test]
    fn c0065_page_tab_three_enters_capture_mode() {
        let mut app = inv_app();
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let y = 174.0 + app.main_m_h() - 32.0;
        for i in [2usize, 4, 8] {
            app.lookups.page_icons[i] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: 22,
                height: 18,
                plain_frame: (0, 0),
            });
        }
        // Tab 3 is index 2 in PAGE_TABS = [2, 1, 3].
        let tab3 = Vec2::new(ui::chrome::page_tab_x(screen.x, 2) + 4.0, y + 4.0);
        app.mouse_pos = tab3;
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(app.capture.interface.active, "capture mode turned on");
        assert!(app.block_mouse, "`blockMouse = true` (`:43979`)");
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "ToggleCamera 10 + DrawPageIcons 10 (`:43992`)"
        );
        // Already active: the setter is a no-op, `PlaySound(10)` still fires.
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.audio.played_count(), before + 1);
        // `CaptureModeDisabled` (`:43968-43970`): inert and silent.
        let mut app = inv_app();
        for i in [2usize, 4, 8] {
            app.lookups.page_icons[i] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: 22,
                height: 18,
                plain_frame: (0, 0),
            });
        }
        app.capture.capture_mode_disabled = true;
        app.mouse_pos = tab3;
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(!app.capture.interface.active);
        assert!(!app.block_mouse);
        assert_eq!(app.audio.played_count(), before, "silent when disabled");
    }

    /// c0069 (`13/a13-189`): `OverrideLeftClick`'s cursor-6 arm
    /// (`ItemSlot.cs:731-748`) runs `TryResearchingItem` on the hovered stack's
    /// clone (only-finishes) and on the old trash stack with a non-short-circuit
    /// `|` (`:733-734`); the clone cannot register a partial sacrifice
    /// (`CreativeUI.cs:304-307`), the trash item's 5 Wood registers, and either success
    /// plays 63/64 and suppresses the `TrashItem` cue (`:734-737`).
    #[test]
    fn c0069_trash_cursor_runs_the_journey_research_attempt() {
        let mut app = inv_app();
        app.session_draft = Some(crate::ui::char_creation::NewPlayerDraft {
            difficulty: 3,
            ..Default::default()
        });
        app.inventory[0] = slot(8, 50); // Torch 50/100: the clone cannot finish
        app.equip.trash = slot(9, 5); // Wood 5/100: the trash stack registers 5
        app.mouse_pos = Vec2::new(30.0, 30.0); // inventory grid slot 0
        app.cursor_override = CURSOR_TRASH;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.research.sacrificed(8), 0, "only-finishes clone refused");
        assert_eq!(app.research.sacrificed(9), 5, "the old trash was researched");
        assert_eq!(
            app.equip.trash,
            slot(8, 50),
            "trash overwritten after the attempts"
        );
        assert_eq!(app.inventory[0], EMPTY_SLOT);

        // A stack that finishes the research on the clone: Torch 100/100.
        let mut app = inv_app();
        app.session_draft = Some(crate::ui::char_creation::NewPlayerDraft {
            difficulty: 3,
            ..Default::default()
        });
        app.inventory[0] = slot(8, 100);
        app.mouse_pos = Vec2::new(30.0, 30.0);
        app.cursor_override = CURSOR_TRASH;
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert!(
            app.research.is_fully_researched(8),
            "the clone finished Torch"
        );
        assert_eq!(app.equip.trash, slot(8, 100));
        assert_eq!(app.inventory[0], EMPTY_SLOT);
    }

    /// c0073 (`13/a13-188`): `OverrideLeftClick`'s cursor-9 arm always ends
    /// with `CoinSlot.ForceSlotState(slot, context, inv[slot])`
    /// (`ItemSlot.cs:820`), after the research/reforge/chest arms; the
    /// coin-row path uses ctx 1 / slot 50+k (`Main.cs:42851`).
    #[test]
    fn c0073_cursor_nine_resets_the_coin_slot_state() {
        let mut app = chest_app(vec![slot(71, 5)]);
        app.equip.coins[0] = slot(71, 20);
        let vs = crate::inv::coin_slot_index(0) as i32;
        app.coin_slot.force_slot_state(vs, 1, 72, 99);
        app.mouse_pos = Vec2::new(505.0, 110.0); // coin row cell (0)
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks(), "the cursor-9 arm takes the click");
        assert_eq!(app.equip.coins[0], EMPTY_SLOT, "the coin row drained");
        assert_eq!(
            app.coin_slot.entry_rank(vs, 1),
            (0, 0),
            "ForceSlotState(slot=50, ctx=1, air)"
        );
        // The grid path (ctx 0): the drained slot 5 resets too.
        let mut app = chest_app(vec![slot(9, 5)]);
        app.inventory[5] = slot(9, 10);
        app.coin_slot.force_slot_state(5, 0, 72, 99);
        app.mouse_pos = Vec2::new(280.0, 40.0); // inventory grid cell 5
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(app.inventory[5], EMPTY_SLOT);
        assert_eq!(app.coin_slot.entry_rank(5, 0), (0, 0), "ctx 0 reset");
        // The research arm (ctx 0): the post-sacrifice grid slot resets.
        let mut app = inv_app();
        app.journey.enabled = true;
        app.journey.category = ui::journey::CATEGORY_RESEARCH;
        app.inventory[5] = slot(8, 100);
        app.coin_slot.force_slot_state(5, 0, 72, 99);
        app.mouse_pos = Vec2::new(280.0, 40.0);
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_left_press = true;
        assert!(app.handle_chest_clicks());
        assert_eq!(app.inventory[5], EMPTY_SLOT, "sacrificed");
        assert_eq!(
            app.coin_slot.entry_rank(5, 0),
            (0, 0),
            "ctx 0 reset after research"
        );
    }

    /// c0075 (`13/a13-066`): `GetAlternateClickAction`'s TransferToBackpack
    /// arm (`ItemSlot.cs:688-696`) lights cursor 7 over the ctx-6 trash slot
    /// and the ctx-5 reforge slot when `ItemSpace(...).CanTakeItemToPersonalInventory`
    /// holds; `OverrideLeftClick`'s cursor-7 arm (`:749-771`) transfers them
    /// into the backpack with sound 12. The ctx-29 duplication grid's hover
    /// cursor is covered too.
    #[test]
    fn c0075_shift_transfers_trash_reforge_and_duplication_to_backpack() {
        // ctx 6 — trash slot: Shift+hover lights cursor 7; Shift+click moves
        // the stack into the backpack with sound 12.
        let mut app = inv_app();
        app.equip.trash = slot(9, 7);
        app.mouse_pos = Vec2::new(470.0, 280.0);
        app.keys.insert(KeyCode::ShiftLeft);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_UNEQUIP, "ctx-6 lights cursor 7");
        let before = app.audio.played_count();
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.equip.trash, EMPTY_SLOT, "the trash drained");
        assert!(
            app.inventory.iter().any(|s| *s == slot(9, 7)),
            "the stack landed in the backpack"
        );
        assert!(app.audio.played_count() > before, "sound 12 (`:769`)");
        // A full backpack leaves the cursor dark (no room).
        let mut app = inv_app();
        app.equip.trash = slot(9, 7);
        let full = registry::max_stack(3);
        for s in app.inventory.iter_mut() {
            *s = slot(3, full);
        }
        app.mouse_pos = Vec2::new(470.0, 280.0);
        app.keys.insert(KeyCode::ShiftLeft);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, -1, "no room, no cursor 7");

        // ctx 5 — the reforge slot: Shift+hover lights cursor 7; Shift+click
        // transfers its stack and empties the slot.
        let mut app = inv_app();
        app.in_reforge_menu = true;
        app.reforge_slot = slot(9, 7);
        app.mouse_pos = Vec2::new(55.0, 275.0);
        app.keys.insert(KeyCode::ShiftLeft);
        // c0783: a favorited reforge item gets no cursor 7 (`ItemSlot.cs:604-607`).
        app.reforge_favorite = true;
        app.handle_chest_clicks();
        assert_eq!(
            app.cursor_override, -1,
            "a favorited reforge item gets no cursor 7 (ItemSlot.cs:604-607)"
        );
        app.reforge_favorite = false;
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_UNEQUIP, "ctx-5 lights cursor 7");
        app.ui_left_press = true;
        app.handle_inventory_clicks();
        assert_eq!(app.reforge_slot, EMPTY_SLOT, "the reforge slot drained");
        assert!(app.inventory.iter().any(|s| *s == slot(9, 7)));

        // ctx 29 — the duplication grid: Shift+hover over a fully researched
        // cell lights cursor 7 (`GetAlternateClickAction` `:688-696`).
        let mut app = inv_app();
        app.session_draft = Some(crate::ui::char_creation::NewPlayerDraft {
            difficulty: 3,
            ..Default::default()
        });
        app.journey.enabled = true;
        app.journey.category = ui::journey::CATEGORY_DUPLICATION;
        app.research.register_sacrifice(8, 100); // Torch fully researched
        let (sw, sh) = app.hud_screen_size();
        let (ts, ps, pis) = ui::journey::sheet_sizes(&app.lookups);
        let l = ui::journey::layout(Vec2::new(sw, sh), app.journey.enabled, ts, ps, pis);
        let cell = ui::journey::grid_cell(l.list, app.journey.scroll, 0);
        app.mouse_pos = Vec2::new(cell[0] + cell[2] * 0.5, cell[1] + cell[3] * 0.5);
        app.keys.insert(KeyCode::ShiftLeft);
        app.handle_chest_clicks();
        assert_eq!(app.cursor_override, CURSOR_UNEQUIP, "ctx-29 lights cursor 7");
    }

    /// c0077 (`13/a13-067`, `13/a13-068`): `NearbyChests.GetBanksInRangeOf`
    /// (`NearbyChests.cs:33-91`) scans the container projectiles first
    /// (`:44-60`; `Projectile.TryGetContainerIndex`, `Projectile.cs:80567-80581`:
    /// 525/960 → -2, 734 → -5) through `Hitbox.ClosestPointInRect(player.Center)`
    /// and then the bank tiles with a switch on the tile type and NO `active`
    /// check (`:61-89`).
    #[test]
    fn c0077_quick_stack_banks_scans_projectiles_and_inactive_tiles() {
        use crate::projectile::Projectile;
        // A Money Trough (525) projectile at the player's centre tile: the
        // Piggy Bank (-2, bank 0) receives the stack.
        let mut app = inv_app();
        install_frame_world(&mut app);
        let (cx, cy) = app.player.as_ref().unwrap().center();
        app.player.as_mut().unwrap().banks[0][0] = slot(9, 100);
        app.inventory[20] = slot(9, 150);
        app.projectiles.slots_mut()[0] = Projectile {
            active: true,
            kind: 525,
            pos: Vec2::new(cx, cy),
            w: 32.0,
            h: 32.0,
            ..Default::default()
        };
        app.quick_stack_banks();
        assert_eq!(
            app.player.as_ref().unwrap().banks[0][0].count,
            250,
            "the Money Trough bank merged"
        );
        // A Void Lens (734) opens the Void Vault (-5, bank 3); the Closed
        // Void Bag 5325 gate hides it (`NearbyChests.cs:118-127`).
        let mut app = inv_app();
        install_frame_world(&mut app);
        let (cx, cy) = app.player.as_ref().unwrap().center();
        app.player.as_mut().unwrap().banks[3][0] = slot(9, 100);
        app.inventory[20] = slot(9, 150);
        app.projectiles.slots_mut()[0] = Projectile {
            active: true,
            kind: 734,
            pos: Vec2::new(cx, cy),
            w: 32.0,
            h: 32.0,
            ..Default::default()
        };
        app.quick_stack_banks();
        assert_eq!(app.player.as_ref().unwrap().banks[3][0].count, 250);
        let mut app = inv_app();
        install_frame_world(&mut app);
        let (cx, cy) = app.player.as_ref().unwrap().center();
        app.player.as_mut().unwrap().banks[3][0] = slot(9, 100);
        app.inventory[20] = slot(9, 150);
        app.inventory[21] = slot(5325, 1); // closed Void Bag
        app.projectiles.slots_mut()[0] = Projectile {
            active: true,
            kind: 734,
            pos: Vec2::new(cx, cy),
            w: 32.0,
            h: 32.0,
            ..Default::default()
        };
        app.quick_stack_banks();
        assert_eq!(
            app.player.as_ref().unwrap().banks[3][0].count,
            100,
            "the closed Void Bag hides the Void Lens bank"
        );
        // An INACTIVE piggy-bank tile still counts: the C# switches on
        // `Main.tile[j, k].type` with no `active` check (`:68`).
        let mut app = inv_app();
        install_frame_world(&mut app);
        let (cx, cy) = app.player.as_ref().unwrap().center();
        let tx = (cx as i32) >> 4;
        let ty = (cy as i32) >> 4;
        app.player.as_mut().unwrap().banks[0][0] = slot(9, 100);
        app.inventory[20] = slot(9, 150);
        let idx = app.world.index(tx, ty);
        app.world.tiles[idx].kind = 29; // piggy bank; FLAG_ACTIVE stays clear
        app.quick_stack_banks();
        assert_eq!(
            app.player.as_ref().unwrap().banks[0][0].count,
            250,
            "the inactive bank tile still counts"
        );
    }
}
