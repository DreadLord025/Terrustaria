//! The Journey powers menu's input half (W4-c24) — `CreativeUI`'s toggle
//! (`CreativeUI.cs:146-217`), `UICreativePowersMenu`'s category clicks
//! (`UICreativePowersMenu.cs:265-424`), the sacrifice slot's `ItemSlot.Handle`
//! context 30 (`UIItemSlot.cs:24-31`), the duplication grid's contexts 29/34
//! (`UICreativeItemGrid.cs:18-34`) and the power strips' toggles/buttons
//! (`CreativePowers.cs:160-191,417-445,501-533`).
//!
//! The handler runs inside `in_world_click_cluster` after the chest/crafting
//! handlers and before `handle_inventory_clicks` — the C# `UIElement` click
//! routing consumes the press before `DrawInventory`'s slot arms see it
//! (`Player.mouseInterface`).

use glam::Vec2;

use crate::app::netmodules::module_id;
use crate::app::App;
use crate::creative::{PowerId, PowerState};
use crate::item::{ItemSlot, EMPTY_SLOT};
use crate::ui::journey as j;

/// `Item.OnCreated(new JourneyDuplicationItemCreationContext())`
/// (`Item.cs:41126-41132`): the one creation hook, which turns a created
/// ShellphoneDummy (5437) into the real Shellphone (5358).
fn on_created_duplication(kind: u16) -> u16 {
    if kind == 5437 {
        5358
    } else {
        kind
    }
}

/// `UIElement` target codes for the Journey powers UI's UIState buttons
/// (`UserInterface.HandleClick`'s `InputPointerCache.LastDown`,
/// `UserInterface.cs:238,247-256`): the sacrifice confirm
/// (`UICreativeInfiniteItemsDisplay.cs:283`), the search cancel / magnifier /
/// box (`UIWrappedSearchBar.cs:107,136-137,150`) and the 11 filter tabs
/// (`UICreativeItemsInfiniteFilteringOptions.cs:59`). Their
/// `OnLeftClick`/`OnRightClick` handlers fire on the RELEASE, only when the
/// release pointer is still inside the element the press landed on
/// (`lastDown.ContainsPoint`). AUDIT-5 C0191.
const JOURNEY_EL_CONFIRM: u16 = 0;
const JOURNEY_EL_SEARCH_CANCEL: u16 = 1;
const JOURNEY_EL_SEARCH_BUTTON: u16 = 2;
const JOURNEY_EL_SEARCH_BOX: u16 = 3;
const JOURNEY_EL_FILTER_BASE: u16 = 10;
const JOURNEY_FILTER_TABS: u16 = 11;

std::thread_local! {
    /// `UserInterface.LeftMouse.LastDown` / `RightMouse.LastDown`
    /// (`UserInterface.cs:220-221,236-256`) for the Journey powers UI. The
    /// crafting panel's pointer caches (`ui::crafting`) are a different
    /// UIState with its own handlers, so they cannot share these codes.
    static JOURNEY_LAST_DOWN_LEFT: std::cell::Cell<Option<u16>> =
        const { std::cell::Cell::new(None) };
    static JOURNEY_LAST_DOWN_RIGHT: std::cell::Cell<Option<u16>> =
        const { std::cell::Cell::new(None) };
}

/// `UserInterface.ClearPointers` (`UserInterface.cs:107-111`) for the Journey
/// UIState: both per-button press captures drop (`EscapeElements` /
/// `ResetLasts` on `CreativeUI.ToggleMenu`, `:200`).
fn journey_clear_pointers() {
    JOURNEY_LAST_DOWN_LEFT.with(|c| c.set(None));
    JOURNEY_LAST_DOWN_RIGHT.with(|c| c.set(None));
}

/// The recorded LEFT-press element, consumed — the C# clears `cache.LastDown`
/// on the release (`UserInterface.cs:256`).
fn journey_take_last_down_left() -> Option<u16> {
    JOURNEY_LAST_DOWN_LEFT.with(|c| c.take())
}

/// The recorded RIGHT-press element, consumed (`RightMouse.LastDown`).
fn journey_take_last_down_right() -> Option<u16> {
    JOURNEY_LAST_DOWN_RIGHT.with(|c| c.take())
}

/// `ItemSlot.ShiftInUse` (`ItemSlot.cs:300-310`): the physical Shift keys
/// (`App::keys` tracks the pressed codes, `app/clicks.rs:46-52`; the
/// `ShiftForcedOn` gamepad/test static is out).
fn shift_in_use(app: &App) -> bool {
    app.keys.contains(&winit::keyboard::KeyCode::ShiftLeft)
        || app.keys.contains(&winit::keyboard::KeyCode::ShiftRight)
}

/// `ItemSlot.ControlInUse` (`ItemSlot.cs:340` —
/// `Main.keyState.PressingControl()`): mirrors `app/clicks.rs`.
fn control_in_use(app: &App) -> bool {
    app.keys.contains(&winit::keyboard::KeyCode::ControlLeft)
        || app.keys.contains(&winit::keyboard::KeyCode::ControlRight)
}

/// `NetCreativePowersModule.PreparePacket(PowerId, ...)`
/// (`NetCreativePowersModule.cs:9-14`): every module-6 body starts with the
/// power's `Register` wire id.
fn power_body_head(id: PowerId) -> Vec<u8> {
    crate::creative::wire_id(id).to_le_bytes().to_vec()
}

/// `ASharedTogglePower` frame (`CreativePowers.cs:481-494, 496-501`):
/// `[u16 wire id][bool state]`.
fn shared_toggle_body(id: PowerId, on: bool) -> Vec<u8> {
    let mut body = power_body_head(id);
    body.push(u8::from(on));
    body
}

/// `APerPlayerTogglePower` frame (`CreativePowers.cs:104-115, 122-129`):
/// `[u16 wire id][byte 1][byte player][bool state]`.
fn per_player_toggle_body(id: PowerId, player: u8, on: bool) -> Vec<u8> {
    let mut body = power_body_head(id);
    body.push(1);
    body.push(player);
    body.push(u8::from(on));
    body
}

/// `ASharedSliderPower` frame (`CreativePowers.cs:568-582, 664-675`):
/// `[u16 wire id][f32 raw cache]`.
fn shared_slider_body(id: PowerId, cache: f32) -> Vec<u8> {
    let mut body = power_body_head(id);
    body.extend_from_slice(&cache.to_le_bytes());
    body
}

/// `APerPlayerSliderPower` frame (`CreativePowers.cs:236-254, 343-352`):
/// `[u16 wire id][byte player][f32 raw cache]`.
fn per_player_slider_body(player: u8, cache: f32) -> Vec<u8> {
    let mut body = power_body_head(PowerId::SpawnRate);
    body.push(player);
    body.extend_from_slice(&cache.to_le_bytes());
    body
}

impl App {
    /// `CreativeUI.Draw`'s gate (`CreativeUI.cs:98-102`): the difficulty-3
    /// player, unblocked (including `Blocked`'s `tileEntityAnchor` arm,
    /// `:61`). The port's difficulty stand-in is the session draft
    /// (`active_player_difficulty`, `app/mod.rs`).
    pub(crate) fn journey_available(&self) -> bool {
        self.active_player_difficulty() == 3
            && !j::blocked(
                self.talk_npc.is_some(),
                // `CreativeUI.Blocked` (`CreativeUI.cs:59-63`): only `chest == -1`
                // is unblocked — the port's banks (-2..-5, `bank.rs:16-27`)
                // block like the world chests.
                self.open_container() != crate::bank::CHEST_CLOSED,
                self.crafting_open,
            )
            // `CreativeUI.Blocked`'s `tileEntityAnchor` arm (`:61`): an
            // in-use anchor is this player's `net_te_anchors` entry. The arm
            // is only reached when the crafting UI is NOT visible
            // (`:55-58` returns false first), so a visible crafting panel
            // unblocks even with an in-use anchor.
            && (self.crafting_open
                || !self.net_te_anchors.contains_key(&(self.local_id as u8)))
    }

    /// The Journey search bar's `DrawSelf` gate (`UISearchBar.cs:145-167`):
    /// the bar is mounted only on the duplication page, and `CreativeUI.Draw`
    /// skips the powers UI while blocked — the text input is read only while
    /// the bar is actually drawn. `IsWritingText` itself survives a close and
    /// resumes when the menu reopens.
    pub(crate) fn journey_search_drawn(&self) -> bool {
        self.journey.enabled
            && self.inventory_open
            && self.journey.category == j::CATEGORY_DUPLICATION
            && self.journey_available()
    }

    /// `PlayerInput.IgnoreMouseInterface` (`PlayerInput.cs:406-413`):
    /// `Main.LocalPlayer.UsingOrReusingItem && !UsingGamepad &&
    /// !Main.gamePaused`. The port never reports a gamepad, so only the
    /// item-use summary and the pause gate survive. The summary is the same
    /// one `try_switching_loadout` builds (`app/mod.rs:2800-2803`:
    /// itemAnimation > 0, reuseDelay > 0, `pendingItemReuse`, `Player.channel`).
    pub(crate) fn ignoring_mouse_interface(&self) -> bool {
        let using_or_reusing = self.swing > 0.0
            || self.reuse_delay > 0.0
            || self.pending_item_reuse
            || self.player.as_ref().is_some_and(|p| p.channel);
        using_or_reusing && !self.game_paused
    }

    /// `CreativeUI.ToggleMenu` (`CreativeUI.cs:198-217`): the flip, sound 12,
    /// the open arm closes crafting/chest; the close arm returns the
    /// sacrifice slot's item (`GetOrDropItem`, `:211-216`).
    pub(crate) fn journey_toggle_menu(&mut self) {
        self.journey.enabled = !self.journey.enabled;
        // `_powersUI.EscapeElements()` (`CreativeUI.cs:201` → `ResetLasts` →
        // `ClearPointers`, `UserInterface.cs:107-111,126-134`): the press
        // captures drop on both toggle arms.
        journey_clear_pointers();
        // `_powersUI.EscapeElements()` (`CreativeUI.cs:201` →
        // `UserInterface.cs:136-139`): `ResetLasts` only calls `MouseOut` on the
        // last hovered element, so only the event-driven hover latches clear
        // (`toggle_hovered` stays: the toggle sits outside `_powersUI`).
        // A08-0221 — the DrawSelf-driven latches (`GroupOptionButton.
        // _soundedHover` `hovered_button`, `UIVerticalSlider._alreadyHovered`
        // `slider_hovered`, `UIScrollbar._isHoveringOverHandle`
        // `scroll_hover`) persist while the powers UI is not drawn; resetting
        // them would replay Menu_Tick on reopen over the same control.
        // `UISliderBase.EscapeElements()` (`:202`, `UISliderBase.cs:31-35`)
        // clears the locked slider.
        // `UserInterface.EscapeElements` → `ResetLasts` →
        // `_lastElementHover.MouseOut` (`UserInterface.cs:128-139`): the slider
        // labels and difficulty icons hook `Button_OnMouseOut` with sound 12
        // (`CreativePowers.cs:949-956,1107-1110,1284-1291,1423-1430,1677-1684`),
        // so leaving one while toggling plays the leave-edge tick before the
        // toggle's own tick.
        if self.journey.hovered_slider_label >= 0 || self.journey.hovered_difficulty_icon >= 0 {
            self.audio.play_menu("Menu_Tick");
        }
        self.journey.slider_lock = false;
        self.journey.slider_sounded_usage = false;
        self.journey.hovered_slider_label = -1;
        self.journey.confirm_hovered = false;
        self.journey.hovered_difficulty_icon = -1;
        self.journey.hovered_filter = -1;
        self.journey.search_button_hovered = false;
        self.journey.search_cancel_hovered = false;
        self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:203`)
        if self.journey.enabled {
            // `:204-210`: `NewCraftingUI.Close(quiet, returnToInventory)`,
            // `chest = -1`, `tileEntityAnchor.Clear()`, the link-point change
            // (no port surface).
            self.crafting_open = false;
            if let Some(p) = self.player.as_mut() {
                p.chest = crate::bank::CHEST_CLOSED;
            }
            // `Main.LocalPlayer.tileEntityAnchor.Clear()` (`:208`).
            self.net_te_anchors.remove(&(self.local_id as u8));
        } else {
            // `CreativeUI.ToggleMenu`'s close arm never deactivates the powers
            // UI, so the search bar's `IsWritingText` persists
            // (`UISearchBar.OnDeactivate` is not on this path).
            if self.journey.sacrifice.count > 0 {
                self.return_sacrifice_slot();
                j::stop_animation(&mut self.journey);
            }
        }
    }

    /// `CreativeUI.CloseMenu` (`CreativeUI.cs:183-190`) — the inventory-close
    /// / chest-open rule (`Main.cs:45647,45664`). It only flips `Enabled`
    /// (and stops the animation); it never deactivates the powers UI, so the
    /// search bar's `IsWritingText` survives the close.
    pub(crate) fn journey_close_menu(&mut self) {
        journey_clear_pointers();
        if self.journey.enabled {
            self.journey.enabled = false;
            j::stop_animation(&mut self.journey);
        }
    }

    /// `Player.GetItem`'s pickup cues (`Player.cs:39879-39882,39947-39950`):
    /// one `PlaySound(newItem.IsACoin ? 38 : 7)` for every fill site
    /// (`GetItem_FillIntoOccupiedSlot` / `GetItem_FillEmptyInventorySlot`,
    /// `ReturnItemFromSlot` leaves `NoSound` false, `GetItemSettings.cs:17`).
    /// A08-0056 — drive the cue from the fill sites themselves so the silent
    /// `DoCoins` cascade (`Player.cs:39641-39649`) cannot add extra chimes or
    /// `Main.rand` draws.
    pub(crate) fn fill_pickup_cues(&mut self, kind: u16, prefix: u16, count: u32) -> u32 {
        self.fill_pickup_cues_favorited(kind, prefix, count, false)
    }

    /// [`Self::fill_pickup_cues`] with the incoming item's `favorited` bit
    /// (`inventory[i] = returnItem`, `Player.cs:39951`): A09-0243 — the
    /// reforge slot return (`return_reforge_slot`) keeps the favorite flag
    /// AND plays the Grab/Coin chime (`ReturnItemFromSlot` is NOT NoSound,
    /// `GetItemSettings.cs:17`; `Player.cs:39879-39881`).
    pub(crate) fn fill_pickup_cues_favorited(
        &mut self,
        kind: u16,
        prefix: u16,
        count: u32,
        favorited: bool,
    ) -> u32 {
        let favorite_slots = self.favorite_slots.clone();
        let audio = &mut self.audio;
        let rngs = &mut self.rngs;
        crate::item::fill_pickup_with_sound(
            &mut self.inventory,
            &mut self.equip.coins,
            &mut self.equip.ammo,
            kind,
            prefix,
            count,
            favorited,
            |i| favorite_slots.contains(&i),
            Some(&mut self.favorite_slots),
            |is_coin| {
                audio.play_pickup_sound(is_coin, rngs.global());
            },
        )
    }

    /// `Player.GetOrDropItem(sacrifice, ReturnItemFromSlot)`
    /// (`CreativeUI.cs:213`) — the `return_reforge_slot` shape.
    fn return_sacrifice_slot(&mut self) {
        let slot = self.journey.sacrifice;
        if slot.count == 0 {
            return;
        }
        let pending = self.fill_pickup_cues(slot.kind, slot.prefix, slot.count);
        if pending == 0 {
            self.journey.sacrifice = EMPTY_SLOT;
            return;
        }
        // `Player.GetOrDropItem` (`Player.cs:7180-7187`) →
        // `Item.RequestNewItem(..., Center, ..., ReserveForLocalPlayer)` →
        // `Item.NewItem` (`Item.cs:41928-41952`): the box CENTRE at the
        // player's centre, two integer `Main.rand` velocity draws, the
        // 400-slot pool, `timeSinceItemSpawned` and the grab delay. The old
        // 3-float triplet + phantom phase is superseded
        // (`world_sim/items.rs:1744-1745`).
        let (cx, cy) = self.player.as_ref().map(|p| p.center()).unwrap_or((0.0, 0.0));
        let centre = Vec2::new(cx, cy);
        let before_len = self.items.len();
        let rng = self.rngs.global();
        crate::world_sim::items::spawn_item_drop_centre_prefix(
            &mut self.items,
            rng,
            slot.kind,
            pending,
            centre,
            slot.prefix,
        );
        // `Item.cs:41949-41951`: `ReserveForLocalPlayer` sets
        // `enemyGrabDelayTime = DefaultGrabDelay`.
        let drop_pos = centre - Vec2::splat(crate::item::SIZE * 0.5);
        let idx = if self.items.len() > before_len {
            before_len
        } else {
            self.items
                .iter()
                .rposition(|d| {
                    d.kind == slot.kind
                        && d.count == pending
                        && d.prefix == slot.prefix
                        && d.pos == drop_pos
                })
                .unwrap_or(0)
        };
        if let Some(d) = self.items.get_mut(idx) {
            d.apply_enemy_grab_delay();
        }
        self.journey.sacrifice = EMPTY_SLOT;
    }

    /// `Player.GetItem(sacrifice, ReturnItemFromSlot)` (`CreativeUI.cs:322`) —
    /// the sacrifice path's excess return: fills what fits and leaves the
    /// unplaced remainder **in the sacrifice slot**. Unlike
    /// [`App::return_sacrifice_slot`] it never drops the leftover into the
    /// world; the `GetOrDropItem` shape is the `ToggleMenu` close arm only
    /// (`CreativeUI.cs:211-216`).
    fn return_sacrifice_to_inventory(&mut self) {
        let slot = self.journey.sacrifice;
        if slot.count == 0 {
            return;
        }
        let left = self.fill_pickup_cues(slot.kind, slot.prefix, slot.count);
        self.journey.sacrifice = if left == 0 {
            EMPTY_SLOT
        } else {
            ItemSlot { count: left, ..slot }
        };
    }

    /// `Player.ToggleCreativeMenu` (`Player.cs:5091-5105`) — the `C` key
    /// (`PlayerInput.cs:2087`): alive + Journey; with the inventory open and
    /// unblocked it toggles directly, else it opens the inventory first.
    pub(crate) fn toggle_creative_menu_key(&mut self) {
        let alive = self.player.as_ref().is_some_and(|p| !p.dead);
        if !alive || self.active_player_difficulty() != 3 {
            return;
        }
        // `CreativeMenu.Blocked` (`CreativeUI.cs:47-65`): a visible crafting
        // panel unblocks before the tile-entity-anchor arm, so reuse the same
        // gate as `journey_available()` (A08-0222).
        if self.inventory_open && self.journey_available() {
            self.journey_toggle_menu();
            return;
        }
        // `IngameUIWindows.CloseAll(flag)` (`Player.cs:5095-5096`,
        // `IngameUIWindows.cs:10-70`) + `OpenInventory(!flag)` (`:5097`):
        // `flag = !Main.playerInventory`, so CloseAll is non-quiet (sound 11
        // per closed window) only while the inventory was open;
        // `OpenInventory(quiet = !flag)` plays sound 10 only when it was
        // closed.
        let was_closed = !self.inventory_open; // `flag = !Main.playerInventory`
        let quiet = was_closed; // `CloseAll(flag)`
        let close_cue = |audio: &mut crate::audio::Audio| {
            if !quiet {
                audio.play_menu("Menu_Close"); // `SoundEngine.PlaySound(11)`
            }
        };
        // `Main.mapFullscreen` (`:12-19`).
        if self.map.as_ref().is_some_and(|m| m.open) {
            if let Some(m) = self.map.as_mut() {
                m.set_open(false);
            }
            close_cue(&mut self.audio);
        }
        // `Main.ingameOptionsWindow` (`:24-27`) → `IngameOptions.Close(quiet)`.
        if self.ingame_options.open {
            self.ingame_options.close();
            close_cue(&mut self.audio);
        }
        // `Main.inFancyUI` (`:28-31`) → `IngameFancyUI.Close(quiet)`: closes
        // whichever `InGameUI` state is active (`IngameFancyUI.cs:162-188`) —
        // the bestiary, achievements, the debug commands/loadouts lists or
        // the emote wheel. Each closed state plays one sound 11 when `!quiet`
        // (AUDIT-5 C0193). `Main.playerInventory = true`'s non-emote arm is
        // folded into the `was_closed` reopen below, so the sounds match the
        // C# (close 11 + inventory close 11 when it was open, else 10).
        if self.bestiary_open {
            self.bestiary_ui.search.on_deactivate(); // A08-0165: `Deactivate` → `OnDeactivate`
            self.bestiary_open = false;
            close_cue(&mut self.audio);
        }
        if self.achievements_open {
            // `UIAchievementsMenu` drops with `SetState(null)`
            // (`close_achievements_panel`'s reset, `loop.rs`).
            self.achievements_open = false;
            self.achievements_categories = [true; 4];
            self.achievements_scroll = 0.0;
            self.achievements_scroll_drag = None;
            self.achievements_click_left = None;
            self.achievements_back_sounded = false;
            self.achievements_back_faded = false;
            self.achievements_handle_hover = false;
            close_cue(&mut self.audio);
        }
        if self.debug_commands_open {
            // `UIDebugCommandsList.OnDeactivate` + fresh state on reopen
            // (`close_debug_commands`'s reset, `clicks.rs`).
            self.debug_commands_open = false;
            self.debug_commands_search.clear();
            self.debug_commands_scroll = 0.0;
            self.debug_commands_scroll_drag = None;
            self.debug_commands_back_sounded = false;
            self.debug_commands_back_faded = false;
            self.debug_commands_handle_hover = false;
            self.debug_commands_search_button_hover = false;
            self.debug_commands_cancel_hover = false;
            self.debug_commands_click_left = None;
            self.debug_commands_right_down = false;
            close_cue(&mut self.audio);
        }
        if self.debug_loadouts_open {
            // `UIDebugLoadoutsList.OnDeactivate` (`close_debug_loadouts`'s
            // reset, `clicks.rs`; `_lastSearch` stays static).
            self.debug_loadouts_open = false;
            self.debug_loadouts.clear();
            self.debug_loadouts_search.clear();
            self.debug_loadouts_scroll = 0.0;
            self.debug_loadouts_scroll_drag = None;
            self.debug_loadouts_back_sounded = false;
            self.debug_loadouts_back_faded = false;
            self.debug_loadouts_handle_hover = false;
            self.debug_loadouts_search_button_hover = false;
            self.debug_loadouts_cancel_hover = false;
            self.debug_loadouts_click_left = None;
            self.debug_loadouts_right_down = false;
            close_cue(&mut self.audio);
        }
        if self.emotes.menu_open {
            // `UIEmotesMenu` drops with `SetState(null)` (`emotes.close`);
            // the panel's left-click capture clears too.
            self.emotes.close();
            self.emotes_click_left = None;
            close_cue(&mut self.audio);
        }
        // `Main.LocalPlayer.talkNPC >= 0` (`:33-42`).
        if self.talk_npc.is_some() {
            self.set_talk_npc(None); // `SetTalkNPC(-1)`
            self.npc_chat_text.clear(); // `Main.npcChatText = ""`
            close_cue(&mut self.audio);
        }
        // `Main.LocalPlayer.CloseSign(quiet)` (`:43`) — own sound 11.
        crate::signs::close_sign(self, quiet);
        // `Main.CancelHairWindow(quiet)` (`:44`) — own sound 11; the port has
        // no clothes window.
        crate::hair_window::cancel(self, quiet);
        // `tileEntityAnchor.InUse` → `Clear()` (`:46-49`).
        self.net_te_anchors.remove(&(self.local_id as u8));
        // `Main.LocalPlayer.chest != -1` (`:50-57`).
        if self.player.as_ref().is_some_and(|p| p.chest != crate::bank::CHEST_CLOSED) {
            if let Some(p) = self.player.as_mut() {
                p.chest = crate::bank::CHEST_CLOSED;
            }
            close_cue(&mut self.audio);
        }
        // `Main.playerInventory` (`:58-65`).
        if self.inventory_open {
            self.inventory_open = false;
            close_cue(&mut self.audio);
        }
        // `Main.SetNPCShopIndex(0)` (`:66`).
        if self.shop_npc.is_some() {
            self.close_shop();
        }
        // `Main.CreativeMenu.CloseMenu()` (`:67`): an already-enabled menu is
        // closed first, so ToggleMenu below re-opens it instead of flipping
        // it off.
        self.journey_close_menu();
        // `NewCraftingUI.Close(quiet: true)` (`:68`).
        self.crafting_open = false;
        // `OpenInventory(!flag)` (`:5097`): sound 10 when the inventory was
        // closed, silent otherwise.
        self.inventory_open = true;
        if was_closed {
            self.audio.play_menu("Menu_Open");
        }
        self.journey_toggle_menu();
    }

    /// The per-frame update tail — `CreativeUI.Update` (`:84-90`) →
    /// `UICreativeInfiniteItemsDisplay_OnUpdate` (`:533-557`): the animation
    /// tick while the menu is live, the hover cues, the inventory-close /
    /// chest-open close rule (`Main.cs:45647,45664`).
    pub(crate) fn journey_tick(&mut self) {
        // `Draw`'s difficulty gate (`CreativeUI.cs:98-101`).
        if self.active_player_difficulty() != 3 {
            self.journey.enabled = false;
        }
        // `PlayerInput.IgnoreMouseInterface` (`UserInterface.cs:200-206`):
        // while an item is in use the UI sees `GetElementAt == null` — every
        // hover latch below reads "not hovered" (leave-edge ticks included).
        // A08-0057.
        let ignore_pointer = self.ignoring_mouse_interface();
        // `UISliderBase.CurrentLockedSlider` dies with the physical button or
        // an ignored interface (`UIVerticalSlider.cs:42-45`). Cleared here,
        // ahead of every early return, so a closed menu cannot keep a stale
        // drag lock alive into the next open.
        if !self.mine_down || ignore_pointer {
            self.journey.slider_lock = false;
            self.journey.slider_sounded_usage = false;
        }
        // `DrawInterface_27_Inventory` (`Main.cs:45643-45664`): a chest open
        // (any `chest != -1`, banks -2..-5 included, `Main.cs:46871-46873`) or
        // the inventory closed force-closes the menu.
        if !self.inventory_open || self.open_container() != crate::bank::CHEST_CLOSED {
            self.journey_close_menu();
        }
        let (sw, sh) = self.hud_screen_size();
        let (ts, ps, pis) = j::sheet_sizes(&self.lookups);
        let l = j::layout(Vec2::new(sw, sh), self.journey.enabled, ts, ps, pis);
        // The toggle button's stateful tick (`DoStatefulTickSound`,
        // `CreativeUI.cs:171`): sound 12 on the hover-enter edge. `DrawToggleButton`
        // runs whenever `!Blocked` (`:102-112`), INCLUDING while the menu is
        // closed (`!Enabled`), so the tick must sit before the closed-menu
        // early-return — but only inside `DrawInventory`'s `if (playerInventory)`
        // pass (`Main.cs:46869-46877`), so the inventory gate comes first.
        // W6-UI-CRAFT.
        // `DrawToggleButton` writes the `Main.CreativeMenuMouseOver` latch
        // only on a frame it is drawn (`playerInventory && !Blocked`,
        // `CreativeUI.cs:98-112,152-171`); while blocked or the inventory is
        // closed the static latch keeps its previous value, so it is NOT
        // cleared here (only the `IgnoreMouseInterface` frame writes false,
        // `:152-153`). W6-UI-CRAFT.
        if self.inventory_open && self.journey_available() {
            let hovered = !ignore_pointer
                && crate::ui::in_rect(self.hud_pointer(), l.toggle);
            if hovered && !self.journey.toggle_hovered {
                self.audio.play_menu("Menu_Tick");
            }
            self.journey.toggle_hovered = hovered;
        }
        if !self.journey.enabled || !self.inventory_open {
            // `CreativeUI.Update` stops with `Enabled`/`playerInventory`, but
            // that never deactivates the powers UI: the search bar's
            // `IsWritingText` persists across the close
            // (`UISearchBar.OnDeactivate` is not on this path).
            return;
        }
        let research_page = self.journey.category == j::CATEGORY_RESEARCH;
        // The spark draws + the thunk's bank pick run on the bare-`Main.rand`
        // stand-in, in the C#'s order: sound 63 (its `Next(1, 4)` pick,
        // `LegacySoundPlayer.cs:482`) BEFORE the 15 spark draws
        // (`UICreativeInfiniteItemsDisplay.cs:349-364`).
        {
            let rng = self.rngs.global();
            let audio = &mut self.audio;
            // AUDIT-4 c3891: the research thunk/complete cues are legacy cases
            // 63/64 (`LegacySoundPlayer.cs:480-502`): the single-instance
            // `SoundInstanceResearch[slot]` Stop+re-create pool. The `Next(1, 4)`
            // pick was already drawn inside `tick_animation`, so play the picked
            // slot through the case tail without a second draw.
            let mut play = |cue: &str| match cue {
                "Research_0" => {
                    let _ = audio.play_research_slot(64, 0, -1.0, -1.0);
                }
                "Research_1" => {
                    let _ = audio.play_research_slot(63, 1, -1.0, -1.0);
                }
                "Research_2" => {
                    let _ = audio.play_research_slot(63, 2, -1.0, -1.0);
                }
                "Research_3" => {
                    let _ = audio.play_research_slot(63, 3, -1.0, -1.0);
                }
                _ => {}
            };
            j::tick_animation(&mut self.journey, research_page, rng, &mut play);
        }
        // `descriptionText_OnUpdate`'s forget (`:409-412`): the text lives in
        // `_containerSacrifice`, which is mounted only on the research page
        // (`:520-527`), so the remember clears only there.
        if research_page {
            if self.mouse_item.count > 0 {
                self.journey.remembered = (0, 0, 0);
            } else if self.journey.sacrifice.count > 0 {
                self.journey.remembered = (0, 0, 0);
            }
        }
        // `UITextBox._frameCount++` while the ticker shows (`UITextBox.cs:88-99`):
        // the counter advances only in `DrawSelf` while `ShowInputTicker` is
        // on, i.e. only while the search bar is actually drawn (`UISearchBar.cs:
        // 169-172` + `CreativeUI.cs:102-117` unblocked duplication page).
        if self.journey.search_writing && self.journey_search_drawn() {
            self.journey.caret_frames = self.journey.caret_frames.wrapping_add(1);
        }
        // The search box's outside-click stop (`UIWrappedSearchBar.Update`,
        // `UIWrappedSearchBar.cs:239-246`): while writing, the HELD left/right
        // button outside the bar stops the input (level-triggered, so a
        // drag-out with the button down also stops it). It is `Update`-driven,
        // so it runs while blocked, and the bar exists only on the duplication
        // page.
        if self.journey.category == j::CATEGORY_DUPLICATION
            && self.journey.search_writing
            && (self.mine_down || self.place_down)
            && !crate::ui::in_rect(self.hud_pointer(), j::search_bar_rect(&l))
        {
            self.journey.search_writing = false;
        }
        // `CreativeUI.Draw`'s `!Blocked` gate (`:98-117`) stops only the draw:
        // `_powersUI.Update` still runs while Blocked (`CreativeUI.Update`,
        // `:84-90`), so the element-event hooks (`OnMouseOver`/`OnMouseOut`,
        // dispatched from `UserInterface.Update`) keep ticking, while the
        // DrawSelf-driven cues (`GroupOptionButton`, `UIScrollbar`,
        // `UIVerticalSlider`) only run while the powers UI is drawn.
        let drawn = self.journey_available();
        if drawn {
            // `GroupOptionButton.DrawSelf`'s hover cue (`:212-223`): one latch —
            // the hovered button id changes → sound 12. A08-0057 — while
            // `IgnoreMouseInterface` holds the element's MouseOut clears
            // `_hovered`, DrawSelf resets `_soundedHover`, and no tick plays.
            let button = if ignore_pointer {
                -1
            } else {
                self.journey_button_at(&l, self.hud_pointer())
            };
            if button != self.journey.hovered_button {
                if button >= 0 {
                    self.audio.play_menu("Menu_Tick");
                }
                self.journey.hovered_button = button;
            }
        }
        // The slider labels' `Button_OnMouseOver/Out` edges
        // (`CreativePowers.cs:944-960`): sound 12 on both the enter and the
        // leave edge, so a direct move between two labels ticks twice.
        let label = if ignore_pointer {
            -1
        } else {
            self.journey_slider_label_at(&l)
        };
        if label != self.journey.hovered_slider_label {
            let ticks = i32::from(self.journey.hovered_slider_label >= 0)
                + i32::from(label >= 0);
            for _ in 0..ticks {
                self.audio.play_menu("Menu_Tick");
            }
            self.journey.hovered_slider_label = label;
        }
        // `FadedMouseOver` (`UICreativeInfiniteItemsDisplay.cs:282,297-301`):
        // the research confirm panel ticks sound 12 on the ENTER edge only
        // (`FadedMouseOut` is silent). W6-UI-CRAFT.
        if self.journey.category == j::CATEGORY_RESEARCH {
            let hovered = !ignore_pointer && crate::ui::in_rect(self.hud_pointer(), l.confirm);
            if hovered && !self.journey.confirm_hovered {
                self.audio.play_menu("Menu_Tick");
            }
            self.journey.confirm_hovered = hovered;
        } else {
            self.journey.confirm_hovered = false;
        }
        // `DifficultySliderPower.AddIndication` hooks `Button_OnMouseOver` AND
        // `Button_OnMouseOut` (`CreativePowers.cs:1083-1104`): sound 12 on both
        // edges, so a direct move between icons ticks twice. W6-UI-CRAFT.
        if self.journey.category == j::CATEGORY_DIFFICULTY {
            let rects = j::difficulty_icon_rects(
                j::difficulty_slider_panel(&l),
                j::difficulty_icon_size(&self.lookups),
            );
            let icon = if ignore_pointer {
                -1
            } else {
                rects
                    .iter()
                    .position(|r| crate::ui::in_rect(self.hud_pointer(), *r))
                    .map_or(-1, |i| i as i32)
            };
            if icon != self.journey.hovered_difficulty_icon {
                let ticks = i32::from(self.journey.hovered_difficulty_icon >= 0)
                    + i32::from(icon >= 0);
                for _ in 0..ticks {
                    self.audio.play_menu("Menu_Tick");
                }
                self.journey.hovered_difficulty_icon = icon;
            }
        } else {
            self.journey.hovered_difficulty_icon = -1;
        }
        if self.journey.category != j::CATEGORY_DUPLICATION {
            // Leaving the page destroys the search/filter/scroll elements, so
            // their hover latches restart on re-entry.
            self.journey.hovered_filter = -1;
            self.journey.search_button_hovered = false;
            self.journey.search_cancel_hovered = false;
            self.journey.scroll_hover = false;
        }
        // The duplication grid's hover (`UICreativeItemGrid.cs:22-29`): the
        // hovered cell clears its newly-researched status; the scrollbar
        // drag re-derives the view every held frame (`UIScrollbar.cs:109-112`).
        if self.journey.category == j::CATEGORY_DUPLICATION {
            if drawn {
                let items = j::grid_items_world(
                    &self.research,
                    &self.journey.filters,
                    &self.journey.search,
                    self.player.as_ref(),
                    self.active_player_difficulty(),
                    &self.tooltip_world(),
                );
                let cols = j::grid_cols(l.list);
                let view = l.list[3];
                let max_view = j::grid_height(items.len(), cols).max(view);
                // `UIList.DrawSelf` re-clamps every frame (`UIList.cs:177-184` →
                // `:101-105` → `:130-137` → `UIScrollbar.cs:72-78`): a filter tab
                // or a search edit can shrink the list under a stale wheel/drag
                // scroll, which would cull the whole grid (K7-2).
                self.journey.scroll =
                    j::effective_scroll(items.len(), l.list, self.journey.scroll);
                if let Some(i) = j::grid_hit(l.list, self.journey.scroll, items.len(), self.hud_pointer()) {
                    // `DrawSlot`'s hover arm (`UICreativeItemGrid.cs:22-29`) via
                    // the shared helper: the base `slot_hovering` gate includes
                    // `!PlayerInput.IgnoreMouseInterface` (`UIDynamicItemCollection.cs:52`).
                    let fx = crate::ui::creative_items::hover_effects(
                        !self.ignoring_mouse_interface(),
                    );
                    if fx.clear_newly {
                        self.research.clear_newly_researched(items[i]);
                    }
                }
                if let Some(offset) = self.journey.scroll_drag {
                    if self.mine_down {
                        self.journey.scroll = crate::ui::panel::scrollbar_drag_value(
                            l.scrollbar, view, max_view, offset, self.hud_pointer().y,
                        );
                    } else {
                        self.journey.scroll_drag = None;
                    }
                }
                // `UIScrollbar.DrawSelf`'s handle hover update (`:113-120`): the
                // truncated-pointer handle hit-test + the sound-12 edge.
                let (hover, edge) = crate::ui::panel::scrollbar_hover_tick(
                    l.scrollbar,
                    view,
                    max_view,
                    self.journey.scroll,
                    self.hud_pointer(),
                    self.journey.scroll_hover,
                );
                if edge {
                    self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:119`)
                }
                self.journey.scroll_hover = hover;
            }
            // `button_OnMouseOver` (`UICreativeItemsInfiniteFilteringOptions.cs:
            // 75-78`) and the two `UIImageButton.MouseOver` overrides
            // (`UIImageButton.cs:58-62`): sound 12 on each hover-enter edge.
            let filter = if ignore_pointer {
                -1
            } else {
                j::filter_hit(&l, self.hud_pointer())
                    .map(|i| i as i32)
                    .unwrap_or(-1)
            };
            if filter != self.journey.hovered_filter {
                // The filter tabs only hook `button_OnMouseOver`
                // (`UICreativeItemsInfiniteFilteringOptions.cs:59,75-78`):
                // entering a tab ticks once, leaving it is silent.
                if filter >= 0 {
                    self.audio.play_menu("Menu_Tick");
                }
                self.journey.hovered_filter = filter;
            }
            // `UIImageButton.MouseOver` only (`UIImageButton.cs:58-62`; its
            // `MouseOut` at `:64-67` plays no sound).
            let button = !ignore_pointer
                && crate::ui::in_rect(self.hud_pointer(), j::search_button_rect(&l));
            if button && !self.journey.search_button_hovered {
                self.audio.play_menu("Menu_Tick");
            }
            self.journey.search_button_hovered = button;
            // The cancel button's enter fires twice in C#:
            // `UIImageButton.MouseOver` (`UIImageButton.cs:58-62`) plus the
            // `searchCancelButton_OnMouseOver` hook (`UIWrappedSearchBar.cs:
            // 148,166-169`); leaving is silent.
            let cancel = !ignore_pointer
                && crate::ui::in_rect(self.hud_pointer(), j::search_cancel_rect(&l));
            if cancel && !self.journey.search_cancel_hovered {
                self.audio.play_menu("Menu_Tick");
                self.audio.play_menu("Menu_Tick");
            }
            self.journey.search_cancel_hovered = cancel;
        }
        // The vertical sliders are DrawSelf-driven (`UIVerticalSlider.cs:39-79`),
        // so the `!Blocked` draw gate (`:98-117`) suppresses their hover/drag.
        if drawn {
            // The slider mounted on the current page: the time rate
            // (`time_sub == 1`), wind/rain (`weather_sub` 1|2), spawn rate
            // (`personal_sub == 1`), or the difficulty page (`:432-435`).
            let bar = if self.journey.category == j::CATEGORY_TIME && self.journey.time_sub == 1 {
                Some(j::time_slider_bar(j::time_slider_panel(&l)))
            } else if self.journey.category == j::CATEGORY_WEATHER
                && matches!(self.journey.weather_sub, 1 | 2)
            {
                Some(j::slider_bar(j::weather_slider_panel(&l)))
            } else if self.journey.category == j::CATEGORY_PERSONAL
                && self.journey.personal_sub == 1
            {
                Some(j::slider_bar(j::spawn_slider_panel(&l)))
            } else if self.journey.category == j::CATEGORY_DIFFICULTY {
                Some(j::slider_bar(j::difficulty_slider_panel(&l)))
            } else {
                None
            };
            if let Some(bar) = bar {
                // `UIVerticalSlider.DrawValueBarDynamicWidth`: `flag` = pointer
                // on the bar hit-rect (inflated 4 px) and `!IgnoreMouseInterface`
                // (`:107-109`); `usageLevel == 1` (this slider is the locked one,
                // `UISliderBase.cs:17-29`) forces `flag = true` (`:119-122`).
                // `:123-134`: the `_alreadyHovered` sound-12 edge.
                let on_bar =
                    crate::ui::in_rect(self.hud_pointer(), j::slider_hit_rect(bar));
                let armed = on_bar && !self.ignoring_mouse_interface();
                let was_locked = self.journey.slider_lock;
                let flag = armed || was_locked;
                if flag {
                    if !self.journey.slider_hovered {
                        self.audio.play_menu("Menu_Tick");
                    }
                    self.journey.slider_hovered = true;
                } else {
                    self.journey.slider_hovered = false;
                }
                // `:54-70`: only a slider ALREADY locked at the start of this
                // frame (`CurrentLockedSlider == this` at `:57`) writes; while
                // locked `flag` is forced true, so `sliderValueThatWasSet` is
                // the clamped mouse-Y lerp (`Utils.GetLerpValue(rectangle3.Bottom,
                // rectangle3.Top, Main.mouseY, clamped: true)`, `:135-140`) even
                // off the bar (above => 1.0, below => 0.0, beside => the clamped
                // fraction). `_soundedUsage` (`:60-64`) sounds once per drag; the
                // unlocked arm clears it (`:66-69`).
                if was_locked {
                    let v = j::slider_value_at(bar, self.hud_pointer().y);
                    match self.journey.category {
                        j::CATEGORY_TIME => {
                            if v != self.journey.time_rate_cache {
                                self.journey.time_rate_cache = v;
                                self.journey_cache_slider(PowerId::TimeRate, v);
                            }
                        }
                        j::CATEGORY_WEATHER => {
                            if self.journey.weather_sub == 1 {
                                // `ModifyWindDirectionAndStrength.UpdateInfoFromSliderValueCache`
                                // (`CreativePowers.cs:1207-1210`): `Main.windSpeedCurrent =
                                // Main.windSpeedTarget = Lerp(-0.8, 0.8, cache)`.
                                // A08-0223: `SetValueKeyboard` (`:614-620`) compares the
                                // raw slider cache against `_currentTargetValue` (the last
                                // slider commit), not the live wind target, which the
                                // natural target walk drifts.
                                if v != self.journey.wind_cache {
                                    self.journey.wind_cache = v;
                                    let target = crate::creative::wind_target_from_cache(v);
                                    if self.is_client() {
                                        // A08-0011 / `ASharedSliderPower.AttemptPushingChange`
                                        // (`CreativePowers.cs:664-675`): netMode == 1 sends
                                        // the raw cache; wind moves on the server's
                                        // module-6 broadcast (`:568-582`, `:1207-1210`).
                                        self.journey_send_power(&shared_slider_body(
                                            PowerId::WindStrength,
                                            v,
                                        ));
                                    } else {
                                        self.wind.speed_current = target;
                                        self.wind.speed_target = target;
                                        self.creative_powers
                                            .set(PowerId::WindStrength, PowerState::Slider(target));
                                        self.journey_send_power(&shared_slider_body(
                                            PowerId::WindStrength,
                                            v,
                                        ));
                                    }
                                }
                            } else if v != self.creative_powers.slider(PowerId::RainStrength) {
                                if self.is_client() {
                                    // A08-0011: the client sends the raw cache; the
                                    // rain ladder runs on the server (`:1339-1349`)
                                    // and the client applies the broadcast.
                                    self.journey_send_power(&shared_slider_body(
                                        PowerId::RainStrength,
                                        v,
                                    ));
                                } else {
                                    // The rain slider runs the full StartRain/StopRain
                                    // ladder (`:1339-1349`) on the shared `Main.rand`
                                    // stream (`self.rngs.global()`).
                                    self.creative_powers
                                        .set(PowerId::RainStrength, PowerState::Slider(v));
                                    let luck = self.player.as_ref().map(|p| p.luck()).unwrap_or(0.0);
                                    // `Main.cs:66491`: the `StartRain` coin-rain broadcast
                                    // (`Lang.gen[93]`) sits inside StartRain, so the slider
                                    // path fires it too (same `0 -> >0` edge detector as
                                    // `weather.rs:694`).
                                    let coin_before = self.world.coin_rain;
                                    let rng = self.rngs.global();
                                    self.rain.set_rain_power(
                                        &mut Some(rng),
                                        v,
                                        &mut self.world,
                                        self.wind.remix_world,
                                        luck,
                                    );
                                    if coin_before == 0 && self.world.coin_rain > 0 {
                                        self.chat
                                            .new_text(crate::lang::world_gen(93), [255, 200, 150]);
                                    }
                                    self.journey_send_power(&shared_slider_body(
                                        PowerId::RainStrength,
                                        v,
                                    ));
                                }
                            }
                        }
                        j::CATEGORY_PERSONAL => {
                            if v != self.journey.spawn_rate_cache {
                                self.journey.spawn_rate_cache = v;
                                // A08-0011 / `APerPlayerSliderPower.PushChange`
                                // (`CreativePowers.cs:343-352`).
                                self.journey_spawn_rate_slider(v);
                            }
                        }
                        _ => {
                            // `DifficultySliderPower.UpdateInfoFromSliderValueCache`
                            // (`:1023-1035`).
                            if v != self.journey.difficulty_cache {
                                self.journey.difficulty_cache = v;
                                self.journey_cache_slider(PowerId::Difficulty, v);
                            }
                        }
                    }
                    // `if (!_soundedUsage) SoundEngine.PlaySound(12);`
                    // (`UIVerticalSlider.cs:60-63`) — once per held drag.
                    if !self.journey.slider_sounded_usage {
                        self.audio.play_menu("Menu_Tick");
                    }
                    self.journey.slider_sounded_usage = true;
                } else {
                    self.journey.slider_sounded_usage = false;
                }
                // `:71-74`: `CurrentLockedSlider = CurrentAimedSlider` at the END
                // of the frame whenever this slider is aimed (`flag`), even with
                // the button up: `:42-45` clears it on the next non-press frame,
                // and a press arriving over an already-hovered bar finds
                // `CurrentLockedSlider == this` at `:57` (writes/sounds on the
                // press frame). A fresh press first arms the lock here and
                // writes/sounds from the next held frame.
                if flag {
                    self.journey.slider_lock = true;
                }
            } else {
                self.journey.slider_hovered = false;
                self.journey.slider_sounded_usage = false;
            }
        }
    }

    /// The hovered creative slider label (0/1/2) for the `Button_OnMouseOver`
    /// sound edge (`CreativePowers.cs:953-957`); -1 none. Uses the same
    /// measured-rect fallbacks as the click path.
    fn journey_slider_label_at(&self, l: &j::Layout) -> i32 {
        let (panel, labels): ([f32; 4], [String; 3]) = match (self.journey.category, self.journey.time_sub, self.journey.weather_sub, self.journey.personal_sub) {
            (j::CATEGORY_TIME, 1, _, _) => (
                j::time_slider_panel(l),
                ["x24".into(), "x12".into(), "x1".into()],
            ),
            (j::CATEGORY_WEATHER, _, 1, _) => (
                j::weather_slider_panel(l),
                [
                    crate::lang::text("CreativePowers.WindWest"),
                    crate::lang::text("CreativePowers.WindNone"),
                    crate::lang::text("CreativePowers.WindEast"),
                ],
            ),
            (j::CATEGORY_WEATHER, _, 2, _) => (
                j::weather_slider_panel(l),
                [
                    crate::lang::text("CreativePowers.WeatherMonsoon"),
                    crate::lang::text("CreativePowers.WeatherDrizzle"),
                    crate::lang::text("CreativePowers.WeatherClearSky"),
                ],
            ),
            (j::CATEGORY_PERSONAL, _, _, 1) => (
                j::spawn_slider_panel(l),
                ["x10".into(), "x1".into(), "x0".into()],
            ),
            _ => return -1,
        };
        let sizes: [[f32; 2]; 3] = std::array::from_fn(|k| {
            let w = crate::ui::text::ui_font_width(&self.lookups, &labels[k], 1.0)
                .unwrap_or(8.0 * labels[k].len() as f32);
            let h = crate::ui::text::ui_font_text_height(&self.lookups, &labels[k], 1.0)
                .unwrap_or(8.0);
            [w, h]
        });
        let rects = j::slider_label_rects(panel, sizes);
        (0..3)
            .find(|&k| crate::ui::in_rect(self.hud_pointer(), rects[k]))
            .map(|k| k as i32)
            .unwrap_or(-1)
    }

    /// The hovered strip button's global id: main 0..6, time 10..15,
    /// weather 20..23, personal 30..32; -1 none. (One button can be hovered
    /// at a time — the strips never overlap.)
    fn journey_button_at(&self, l: &j::Layout, mouse: Vec2) -> i32 {
        if !self.journey.enabled || !self.inventory_open {
            return -1;
        }
        for i in 0..j::MAIN_BUTTONS {
            if crate::ui::in_rect(mouse, j::strip_button(l.main_strip, i)) {
                return i as i32;
            }
        }
        let (strip, count, base) = match self.journey.category {
            j::CATEGORY_TIME => (j::time_strip(l), j::TIME_BUTTONS, 10),
            j::CATEGORY_WEATHER => (j::weather_strip(l), j::WEATHER_BUTTONS, 20),
            j::CATEGORY_PERSONAL => (j::personal_strip(l), j::PERSONAL_BUTTONS, 30),
            _ => return -1,
        };
        for i in 0..count {
            if crate::ui::in_rect(mouse, j::strip_button(strip, i)) {
                return base + i as i32;
            }
        }
        -1
    }

    /// The menu's click dispatch. Returns true when the press was consumed
    /// (`Player.mouseInterface` — the inventory handler stands down).
    pub(crate) fn handle_journey_clicks(&mut self) -> bool {
        // `CreativeUI.Update` (`CreativeUI.cs:84-90`) drives the powers UI's
        // click routing while `Enabled && Main.playerInventory`; `Blocked`
        // gates only `Draw` (`:98-117`), so the menu elements keep taking
        // clicks while blocked (`UserInterface.cs:206-222`). The toggle button
        // is draw-hit-tested, so it keeps the `journey_available()` gate.
        if !self.inventory_open {
            journey_clear_pointers();
            return false;
        }
        let left = self.ui_left_press;
        let right = self.ui_right_press || self.place_down;
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let (ts, ps, pis) = j::sheet_sizes(&self.lookups);
        let l = j::layout(screen, self.journey.enabled, ts, ps, pis);
        // The toggle button (`DrawToggleButton`, `CreativeUI.cs:153-170`):
        // the press edge flips the menu, hovered or not enabled — but only
        // while `!Blocked`/difficulty 3 and `!PlayerInput.IgnoreMouseInterface`
        // (the hitbox arm at `:153`, which also owns the `:166` press).
        if self.journey_available()
            && left
            && !self.ignoring_mouse_interface()
            && crate::ui::in_rect(self.hud_pointer(), l.toggle)
        {
            self.journey_toggle_menu();
            self.ui_left_press = false;
            return true;
        }
        // `UserInterface.Update`'s `flag` (`UserInterface.cs:200-206`): while
        // `PlayerInput.IgnoreMouseInterface` holds (an item in use), the whole
        // powers UI sees `uIElement == null` and `mouseLeft & flag` /
        // `mouseRight & flag` are false (`:209-227`) — no hover, click or
        // wheel reaches any element below. The toggle above sits outside
        // `_powersUI` and carries its own check (`CreativeUI.cs:153`).
        if self.ignoring_mouse_interface() {
            journey_clear_pointers();
            return false;
        }
        if !self.journey.enabled || !self.inventory_open {
            journey_clear_pointers();
            return false;
        }
        // The main strip's category buttons (`MainCategoryButtonClick`,
        // `UICreativePowersMenu.cs:265-269`).
        if left {
            for i in 0..j::MAIN_BUTTONS {
                if !crate::ui::in_rect(self.hud_pointer(), j::strip_button(l.main_strip, i)) {
                    continue;
                }
                self.ui_left_press = false;
                journey_clear_pointers();
                self.audio.play_menu("Menu_Tick"); // `GroupOptionButton.LeftMouseDown` (`:255`)
                match i {
                    5 => {
                        // StopBiomeSpread's toggle (`ASharedTogglePower.
                        // button_OnClick`, `CreativePowers.cs:527-533`).
                        let on = !self.creative_powers.stop_biome_spread();
                        self.journey_shared_toggle(PowerId::StopBiomeSpread, on);
                    }
                    6 => {
                        // The difficulty slider's subcategory button
                        // (`CreateMainPowerStrip`, `UICreativePowersMenu.cs:
                        // 205`): the category opens the slider panel.
                        self.journey.category = j::toggle_category(self.journey.category, j::CATEGORY_DIFFICULTY);
                    }
                    _ => {
                        let option = j::MAIN_OPTIONS[i];
                        self.journey.category = j::toggle_category(self.journey.category, option);
                    }
                }
                return true;
            }
        }
        match self.journey.category {
            j::CATEGORY_RESEARCH => self.journey_research_clicks(&l, left, right),
            j::CATEGORY_DUPLICATION => self.journey_duplication_clicks(&l, left, right),
            j::CATEGORY_TIME => self.journey_time_clicks(&l, left),
            j::CATEGORY_WEATHER => self.journey_weather_clicks(&l, left),
            j::CATEGORY_PERSONAL => self.journey_personal_clicks(&l, left),
            j::CATEGORY_DIFFICULTY => self.journey_difficulty_clicks(&l, left),
            _ => false,
        }
    }

    /// The research page: the sacrifice slot (context 30) and the confirm
    /// button (`sacrificeButton_OnClick`, `UICreativeInfiniteItemsDisplay.cs:436-439`).
    fn journey_research_clicks(&mut self, l: &j::Layout, left: bool, right: bool) -> bool {
        // `uIPanel2.OnLeftClick += sacrificeButton_OnClick`
        // (`UICreativeInfiniteItemsDisplay.cs:283`): a UIState click fires on
        // the RELEASE, and only while the pointer is still inside the element
        // the press landed on (`UserInterface.cs:234-259`, `UIElement.cs:
        // 444-449`). Latch the confirm on the press edge; dispatch on the
        // release edge (AUDIT-5 C0191).
        if left {
            let on_confirm = crate::ui::in_rect(self.hud_pointer(), l.confirm);
            JOURNEY_LAST_DOWN_LEFT.with(|c| c.set(on_confirm.then_some(JOURNEY_EL_CONFIRM)));
            if on_confirm {
                self.ui_left_press = false;
                return true;
            }
        }
        if self.ui_left_release
            && !self.ui_left_press
            && journey_take_last_down_left() == Some(JOURNEY_EL_CONFIRM)
            && crate::ui::in_rect(self.hud_pointer(), l.confirm)
        {
            // `SacrificeWhatYouCan` (`:441-458`): the confirm plays no cue
            // of its own — the thunk/chime ride the animation.
            let (excess, report) = j::sacrifice_confirm_report(
                &mut self.journey,
                &mut self.research,
                !self.world.server_side_character,
            );
            if let Some((kind, take)) = report {
                self.send_creative_sacrifice_report(kind, take);
            }
            if excess {
                // `CreativeUI.cs:320-323`: the leftover stack returns through
                // `Player.GetItem(ReturnItemFromSlot)` — what does not fit
                // stays in the sacrifice slot (no world drop).
                self.return_sacrifice_to_inventory();
            }
            return true;
        }
        // The slot element (`UIItemSlot.HandleItemSlotLogic`, `:24-31`):
        // context 30 forces movement action 0 (`ItemSlot.cs:1607-1610`) —
        // the whole-stack swap/merge (`LeftClick` case 0, `:906-990`),
        // sound 7 when either side holds an item. Draw-driven (`DrawSelf`), so
        // it only runs while the powers UI is drawn (`!Blocked`,
        // `CreativeUI.cs:102-116`).
        if self.journey_available()
            && (left || right)
            && j::sacrifice_slot_hit(l, self.hud_pointer())
        {
            // The busy gates: `LeftClick` refuses the press edge while
            // `itemAnimation != 0 || itemTime != 0` (`ItemSlot.cs:894-898`);
            // `RightClick` returns whenever `itemAnimation > 0` (`:1622-1625`).
            // `App::swing` is `player.itemAnimation > 0`, `App::item_time` the
            // `player.itemTime` countdown.
            if left {
                self.ui_left_press = false;
                // `OverrideLeftClick`'s cursor-2 arm (`ItemSlot.cs:709-715`):
                // the Alt+chat share (`canShareAt[30]`, `:405`; cursor 2 lit
                // by `evaluate_cursor_override` for context 30) appends the
                // slot item's tag (`GenerateTag(item)`, stack/prefix kept) and
                // consumes the press before the swap (A08-0058).
                if self.cursor_override == crate::app::clicks::CURSOR_CHAT
                    && self.journey.sacrifice.count > 0
                {
                    let item = self.journey.sacrifice;
                    self.share_item_to_chat(&item);
                    return true;
                }
                if self.swing > 0.0 || self.item_time > 0.0 {
                    return true;
                }
                let mut held = self.mouse_item;
                let mut slot = self.journey.sacrifice;
                std::mem::swap(&mut held, &mut slot);
                // The merge (`:952-971`): same kind + prefix, both under max.
                if crate::bank::can_stack(&held, &slot) {
                    let max = crate::registry::max_stack(slot.kind);
                    if slot.count < max && held.count < max {
                        let total = slot.count + held.count;
                        slot.count = total.min(max);
                        held.count = total.saturating_sub(max);
                    }
                }
                if held.count == 0 {
                    held = EMPTY_SLOT;
                }
                if slot.count == 0 {
                    slot = EMPTY_SLOT;
                }
                if held.count > 0 || slot.count > 0 {
                    // `SoundEngine.PlaySound(7)` (`:982`) — the pitch draw
                    // (`Main.rand.Next(-10, 11)`, `LegacySoundPlayer.cs:725`)
                    // and the single-voice replace ride the helper.
                    self.audio.play_grab_sound(-1.0, -1.0, self.rngs.global());
                }
                self.mouse_item = held;
                self.journey.sacrifice = slot;
            } else {
                if self.swing > 0.0 {
                    // A08-0010 — `RightClick` returns while `itemAnimation > 0`
                    // (`ItemSlot.cs:1622-1625`): consume the press edge so a
                    // stale latch cannot drain the slot once the swing ends
                    // and the button is already up (`Main.cs:64169-64176`).
                    self.ui_right_press = false;
                    return true;
                }
                // `RightClick` context 30: the paced one-per-frame pickup
                // (`ItemSlot.cs:1683-1691` → `PickupItemIntoMouse` `:1695-1716`),
                // no drain on the source? — the sacrifice slot DOES drain
                // (`context != 29`, `:1717-1720`).
                if self.ui_right_press {
                    self.ui_right_press = false;
                }
                self.journey_take_one_from_slot();
            }
            return true;
        }
        // The panel's hover blocks the world through
        // `App::mouse_interface_now`'s Journey-chrome arm
        // (`Hover_OnUpdate`, `UICreativeInfiniteItemsDisplay.cs:131-137`; the
        // strips' `_hovered` latch, `UICreativePowersMenu.cs:247-263`); only a
        // slot/button hit consumes the press here.
        false
    }

    /// `ItemSlot.RightClick`'s `superFastStack + 1` pickup loop
    /// (`ItemSlot.cs:1683-1691`) via `PickupItemIntoMouse` (`:1695-1750`) for
    /// the sacrifice slot (context 30): the slot drains (`:1717-1724`),
    /// sound 12 + the stack-split refresh after each (`:1688-1689`,
    /// `RefreshStackSplitCooldown` `:1752-1762`).
    fn journey_take_one_from_slot(&mut self) {
        if self.stack_split > 1 || self.journey.sacrifice.count == 0 {
            return; // `:1678-1681`
        }
        let transfers = self.super_fast_stack + 1; // `:1682`
        for _ in 0..transfers {
            let slot = self.journey.sacrifice;
            let can = self.mouse_item.count == 0
                || (crate::bank::can_stack(&self.mouse_item, &slot)
                    && self.mouse_item.count < crate::registry::max_stack(slot.kind));
            if !can {
                break; // `:1685`
            }
            if self.mouse_item.count == 0 {
                self.mouse_item = slot;
                self.mouse_item.count = 0;
            }
            self.mouse_item.count += 1;
            self.journey.sacrifice.count -= 1;
            if self.journey.sacrifice.count == 0 {
                self.journey.sacrifice = EMPTY_SLOT;
            }
            self.audio.play_menu("Menu_Tick");
            // `RefreshStackSplitCooldown` (`:1752-1762`).
            self.stack_split = if self.stack_split == 0 { 30 } else { self.stack_delay };
        }
    }

    /// The duplication page: the filter strip, the scrollbar and the grid
    /// cells (contexts 29/34).
    fn journey_duplication_clicks(&mut self, l: &j::Layout, left: bool, right: bool) -> bool {
        let pointer = self.hud_pointer();
        // `UIWrappedSearchBar` / `UICreativeItemsInfiniteFilteringOptions`
        // listeners are `OnLeftClick`/`OnRightClick` UIState events: the C#
        // records the pressed element and dispatches on the RELEASE only while
        // the pointer is still inside it (`UserInterface.cs:234-259`,
        // `UIElement.cs:444-449`). Latch the press target here (AUDIT-5 C0191).
        if left && self.ui_left_press {
            let target = if crate::ui::in_rect(pointer, j::search_cancel_rect(l)) {
                Some(JOURNEY_EL_SEARCH_CANCEL)
            } else if crate::ui::in_rect(pointer, j::search_button_rect(l)) {
                Some(JOURNEY_EL_SEARCH_BUTTON)
            } else if crate::ui::in_rect(pointer, j::search_box_rect(l)) {
                Some(JOURNEY_EL_SEARCH_BOX)
            } else {
                j::filter_hit(l, pointer).map(|i| JOURNEY_EL_FILTER_BASE + i as u16)
            };
            JOURNEY_LAST_DOWN_LEFT.with(|c| c.set(target));
            if target.is_some() {
                self.ui_left_press = false;
                return true;
            }
        }
        if self.ui_right_press {
            let target = crate::ui::in_rect(pointer, j::search_box_rect(l))
                .then_some(JOURNEY_EL_SEARCH_BOX);
            JOURNEY_LAST_DOWN_RIGHT.with(|c| c.set(target));
            if target.is_some() {
                self.ui_right_press = false;
                return true;
            }
        }
        // `UserInterface.HandleClick`'s release branch (`:247-256`):
        // `ClickEvent` -> `OnLeftClick`/`OnRightClick` only when
        // `lastDown.ContainsPoint` holds; the latch clears either way.
        if self.ui_left_release && !self.ui_left_press {
            if let Some(target) = journey_take_last_down_left() {
                let hit = match target {
                    JOURNEY_EL_SEARCH_CANCEL => {
                        crate::ui::in_rect(pointer, j::search_cancel_rect(l))
                    }
                    JOURNEY_EL_SEARCH_BUTTON => {
                        crate::ui::in_rect(pointer, j::search_button_rect(l))
                    }
                    JOURNEY_EL_SEARCH_BOX => crate::ui::in_rect(pointer, j::search_box_rect(l)),
                    t if (JOURNEY_EL_FILTER_BASE
                        ..JOURNEY_EL_FILTER_BASE + JOURNEY_FILTER_TABS)
                        .contains(&t) =>
                    {
                        let i = (t - JOURNEY_EL_FILTER_BASE) as usize;
                        crate::ui::in_rect(
                            pointer,
                            crate::ui::crafting::filter_button_rect(l.filter_strip, i),
                        )
                    }
                    _ => false,
                };
                if hit {
                    match target {
                        JOURNEY_EL_SEARCH_CANCEL => {
                            // `:153-164`: non-empty clears + sound 11, empty is
                            // sound 12.
                            if !self.journey.search.trim().is_empty() {
                                self.journey.search.clear();
                                self.audio.play_menu("Menu_Close"); // sound 11
                            } else {
                                self.audio.play_menu("Menu_Tick"); // sound 12
                            }
                            return true;
                        }
                        JOURNEY_EL_SEARCH_BUTTON | JOURNEY_EL_SEARCH_BOX => {
                            // `Click_SearchArea` (`:222-228`): the toggle. The
                            // cancel button is a child of the box but its own
                            // handler consumed the press above (`evt.Target.
                            // Parent != _searchBoxPanel` gate).
                            self.journey.search_writing = !self.journey.search_writing;
                            // K7-X2: the Journey bar and the crafting bar are
                            // separate `UISearchBar` instances; focusing one
                            // releases the other.
                            if self.journey.search_writing {
                                crate::ui::crafting::set_search_focused(false);
                            }
                            return true;
                        }
                        t if t >= JOURNEY_EL_FILTER_BASE => {
                            let i = (t - JOURNEY_EL_FILTER_BASE) as usize;
                            // `singleFilterButtonClick`
                            // (`UICreativeItemsInfiniteFilteringOptions.cs:80-100`).
                            self.journey.filters.click(i);
                            // `UIList.DrawSelf`'s SetView clamp: the new filter
                            // shrinks the list under a possibly large wheel
                            // scroll (K7-2).
                            self.journey_reclamp_duplication_scroll(l);
                            return true;
                        }
                        _ => {}
                    }
                }
            }
        }
        if self.ui_right_release && !self.ui_right_press {
            if journey_take_last_down_right() == Some(JOURNEY_EL_SEARCH_BOX)
                && crate::ui::in_rect(pointer, j::search_box_rect(l))
            {
                // `SearchBox_OnRightClick` (`UIWrappedSearchBar.cs:231-238`):
                // clear + start writing.
                self.journey.search.clear();
                self.journey.search_writing = true;
                crate::ui::crafting::set_search_focused(false);
                return true;
            }
        }
        // A05-C0192: no button, no work — the grid snapshot is only built
        // below for an actual press/click, not on every idle frame.
        if !left && !right {
            return false;
        }
        let items = j::grid_items_world(
            &self.research,
            &self.journey.filters,
            &self.journey.search,
            self.player.as_ref(),
            self.active_player_difficulty(),
            &self.tooltip_world(),
        );
        let cols = j::grid_cols(l.list);
        let view = l.list[3];
        let max_view = j::grid_height(items.len(), cols).max(view);
        // The scrollbar (`UIScrollbar.LeftMouseDown`, `:127-145`): the handle
        // arms the drag, the track jumps.
        if left && crate::ui::in_rect(self.hud_pointer(), l.scrollbar) {
            self.ui_left_press = false;
            let handle = crate::ui::panel::scrollbar_handle_at(
                l.scrollbar, view, max_view, self.journey.scroll,
            );
            if crate::ui::in_rect(self.hud_pointer(), handle) {
                self.journey.scroll_drag = Some(self.hud_pointer().y - handle[1]);
            } else {
                self.journey.scroll = crate::ui::panel::scrollbar_jump_value(
                    l.scrollbar, view, max_view, handle[3], self.hud_pointer().y,
                );
            }
            return true;
        }
        // The grid cells (`UICreativeItemGrid.DrawSlot` → `ItemSlot.Handle`).
        // Draw-driven, so they are dead while blocked (`CreativeUI.cs:102-116`
        // skips `_powersUI.Draw`).
        if let Some(i) = j::grid_hit(l.list, self.journey.scroll, items.len(), self.hud_pointer()) {
            if !self.journey_available() {
                return false;
            }
            let kind = items[i];
            let ctx = j::grid_context(&self.research, kind);
            // `OverrideLeftClick`'s cursor-2 arm (`ItemSlot.cs:709-715`): the
            // Alt+chat share (cursor 2 lit by `evaluate_cursor_override` for
            // contexts 29/34, `ItemSlot.cs:403-404`) appends the cell's
            // default-stack tag (`_item.SetDefaults(type)`, stack 1,
            // `UICreativeItemGrid.cs:24`) and consumes the press before the
            // cursor-7 / action-5 arms.
            if left && self.ui_left_press && self.cursor_override == crate::app::clicks::CURSOR_CHAT
            {
                self.ui_left_press = false;
                let item = ItemSlot {
                    kind,
                    name: crate::registry::name(kind),
                    count: 1,
                    prefix: 0,
                };
                self.share_item_to_chat(&item);
                return true;
            }
            if left && self.ui_left_press {
                self.ui_left_press = false;
                if ctx == 29 {
                    // Shift-click quick transfer (`GetAlternateClickAction`
                    // `ItemSlot.cs:688-696` → `AlternateClickAction.
                    // TransferToBackpack`, cursor 7; `OverrideLeftClick`
                    // `:749-763`): a fresh stack (OnlyNeedOne ? 1 : maxStack)
                    // passes through `OnCreated` (`Item.cs:41126-41132`) and
                    // `GetItem(QuickTransferFromSlot)` → `fill_pickup_cues`
                    // (the per-slot Grab/Coins cue + pitch draw); the cursor
                    // stays untouched, sound 12 (`:761`). The Control-priority
                    // arm of `GetAlternateClickAction` (`:608-615`) wins over
                    // the Shift arm when quick trash rides Control: context 29
                    // answers null, so the transfer is skipped.
                    let control_trash = self.settings.disable_left_shift_trash
                        && !self.settings.quick_trash
                        && control_in_use(self);
                    if !control_trash
                        && shift_in_use(self)
                        && crate::chest::inventory_has_room_for(self, kind)
                    {
                        let count = if crate::bank::only_need_one_in_inventory(kind) {
                            1
                        } else {
                            crate::registry::max_stack(kind)
                        };
                        let grant = on_created_duplication(kind);
                        let _ = self.fill_pickup_cues(grant, 0, count);
                        self.audio.play_menu("Menu_Tick");
                        return true;
                    }
                    // The busy gates (`ItemSlot.cs:894-898`): after
                    // `OverrideLeftClick`, `LeftClick` refuses the press edge
                    // while `itemAnimation != 0 || itemTime != 0`.
                    if self.swing > 0.0 || self.item_time > 0.0 {
                        return true;
                    }
                    // Action 5 (`ItemSlot.cs:1600-1605`, `:1214-1223`): an
                    // air cursor takes a full stack (or the one-needed 1);
                    // `OnCreated` swaps a ShellphoneDummy (5437) to 5358.
                    if self.mouse_item.count == 0 {
                        let max = if crate::bank::only_need_one_in_inventory(kind) {
                            1
                        } else {
                            crate::registry::max_stack(kind)
                        };
                        let kind = on_created_duplication(kind);
                        self.mouse_item = ItemSlot {
                            kind,
                            name: crate::registry::name(kind),
                            count: max,
                            prefix: 0,
                        };
                        // `SoundEngine.PlaySound(7)` (`:1217`).
                        self.audio.play_grab_sound(-1.0, -1.0, self.rngs.global());
                    }
                }
                // Context 34: action -1 — the partial cell refuses the left
                // click (`PickItemMovementAction`'s default).
                return true;
            }
            if right && ctx == 29 {
                // `RightClick` returns while `itemAnimation > 0`
                // (`ItemSlot.cs:1622-1625`).
                if self.swing > 0.0 {
                    // A08-0010 — consume the press edge on the busy refusal
                    // too; a still-held button keeps `place_down` true.
                    self.ui_right_press = false;
                    return true;
                }
                // The `superFastStack + 1` pickup loop (`ItemSlot.cs:1683-1691`),
                // context 29 does NOT drain the cell (`:1717-1720`).
                if self.ui_right_press {
                    self.ui_right_press = false;
                }
                if self.stack_split <= 1 {
                    let transfers = self.super_fast_stack + 1; // `:1682`
                    for _ in 0..transfers {
                        let can = self.mouse_item.count == 0
                            || (self.mouse_item.kind == kind
                                && self.mouse_item.prefix == 0
                                && self.mouse_item.count < crate::registry::max_stack(kind));
                        if !can {
                            break; // `:1685`
                        }
                        if self.mouse_item.count == 0 {
                            // `PickupItemIntoMouse` context 29 (`ItemSlot.cs:
                            // 1695-1716`): `SetDefaults` + `OnCreated` swaps a
                            // ShellphoneDummy (5437) to 5358, so the next
                            // iteration's `CanStack` against the grid's 5437
                            // stops the `superFastStack + 1` loop after one.
                            let kind = on_created_duplication(kind);
                            self.mouse_item = ItemSlot {
                                kind,
                                name: crate::registry::name(kind),
                                count: 0,
                                prefix: 0,
                            };
                        }
                        self.mouse_item.count += 1;
                        self.audio.play_menu("Menu_Tick");
                        self.stack_split =
                            if self.stack_split == 0 { 30 } else { self.stack_delay };
                    }
                }
                return true;
            }
            if right {
                // A08-0010 — context 34 refuses right clicks
                // (`ItemSlot.cs:1632-1635`); the refusal still consumes the
                // press edge (`Main.cs:64169-64176`), so a released button
                // hovering here cannot fire a phantom pickup on a later
                // context-29 hover.
                self.ui_right_press = false;
                return true;
            }
        }
        false
    }

    /// The module-6 send half of `NetManager.Instance.SendToServerOrLoopback`
    /// (`NetManager.cs:115-129`): a client sends the request to the host; the
    /// port's host owns the server half (`Main.netMode == 2`) and broadcasts
    /// the frame to its clients; single-player (`netMode == 0`) has already
    /// applied the loopback effect locally (`SendToSelf`). A08-0011.
    fn journey_send_power(&self, body: &[u8]) {
        if !matches!(self.net, crate::app::NetRole::Off) {
            self.send_module(module_id::CREATIVE_POWERS, body);
        }
    }

    /// `ASharedTogglePower`'s click path (`button_OnClick` → `RequestUse`,
    /// `CreativePowers.cs:496-501, 529-535`) and the server's set+broadcast
    /// (`DeserializeNetMessage`, `:481-494`). A08-0011.
    fn journey_shared_toggle(&mut self, id: PowerId, on: bool) {
        if !self.is_client() {
            self.creative_powers.set(id, PowerState::Toggle(on));
        }
        self.journey_send_power(&shared_toggle_body(id, on));
    }

    /// `APerPlayerTogglePower`'s click path (`button_OnClick` → `RequestUse`,
    /// `CreativePowers.cs:122-129, 186-192`): a client sends
    /// `[u16][1][myPlayer][state]`; the host/single-player sets its local row
    /// and the host also broadcasts `SetEnabledState` (`:104-115`). A08-0011.
    fn journey_per_player_toggle(&mut self, id: PowerId, on: bool) {
        if !self.is_client() {
            self.creative_powers.set(id, PowerState::Toggle(on));
        }
        self.journey_send_power(&per_player_toggle_body(id, self.local_id as u8, on));
    }

    /// `ASharedSliderPower`'s cache commit (`AttemptPushingChange` →
    /// `PushChange`, `CreativePowers.cs:664-675`; server
    /// `DeserializeNetMessage` `:568-582`): a client only sends the frame; a
    /// host/single-player stores the cache (`UpdateInfoFromSliderValueCache`)
    /// and a host broadcasts it. A08-0011.
    fn journey_cache_slider(&mut self, id: PowerId, cache: f32) {
        if !self.is_client() {
            self.creative_powers.set_slider_from_cache(id, cache);
        }
        self.journey_send_power(&shared_slider_body(id, cache));
    }

    /// `APerPlayerSliderPower.PushChange` (`CreativePowers.cs:343-352`): the
    /// cache is stored locally on every peer (`:346`) and a client sends
    /// `[u16][byte myPlayer][f32 cache]` to the server (`:236-254`), which
    /// keeps the sender's per-player row and does not broadcast. A08-0011.
    fn journey_spawn_rate_slider(&mut self, cache: f32) {
        self.creative_powers
            .set(PowerId::SpawnRate, PowerState::Slider(cache));
        if self.is_client() {
            self.journey_send_power(&per_player_slider_body(self.local_id as u8, cache));
        }
    }

    /// The time strip (`CreateTimePowerStrip`'s buttons +
    /// `TimeCategoryButtonClick`, `UICreativePowersMenu.cs:406-414`).
    fn journey_time_clicks(&mut self, l: &j::Layout, left: bool) -> bool {
        if !left {
            return false;
        }
        let strip = j::time_strip(l);
        for i in 0..j::TIME_BUTTONS {
            if !crate::ui::in_rect(self.hud_pointer(), j::strip_button(strip, i)) {
                continue;
            }
            self.ui_left_press = false;
            self.audio.play_menu("Menu_Tick");
            match i {
                0 => {
                    let on = !self.creative_powers.toggle(PowerId::FreezeTime);
                    // A08-0011 — `ASharedTogglePower.button_OnClick` →
                    // `RequestUse` (`CreativePowers.cs:496-501, 529-535`).
                    self.journey_shared_toggle(PowerId::FreezeTime, on);
                }
                1..=4 => {
                    // The momentary buttons (`ASharedButtonPower.button_OnClick`,
                    // `CreativePowers.cs:439-445`): the clock jump.
                    let id = match i {
                        1 => PowerId::SetDay,
                        2 => PowerId::SetNoon,
                        3 => PowerId::SetNight,
                        _ => PowerId::SetMidnight,
                    };
                    if self.is_client() {
                        // `RequestUse` (`:401-405`): `[u16 wire id]` with no
                        // payload; the host's `UsePower` → `SkipToTime`
                        // (`:776-781`) re-pushes the world header.
                        self.journey_send_power(&power_body_head(id));
                    } else {
                        self.set_time_of_day(id);
                    }
                }
                _ => {
                    self.journey.time_sub = if self.journey.time_sub == 1 { 0 } else { 1 };
                }
            }
            return true;
        }
        // The slider panel: the x24/x12/x1 labels
        // (`topText/middleText/bottomText_OnClick`, `CreativePowers.cs:931-947`)
        // and the bar's press-to-set.
        if self.journey.time_sub == 1 {
            let panel = j::time_slider_panel(l);
            let sizes: [[f32; 2]; 3] = std::array::from_fn(|k| {
                let label = ["x24", "x12", "x1"][k];
                let w = crate::ui::text::ui_font_width(&self.lookups, label, 1.0)
                    .unwrap_or(8.0 * label.len() as f32);
                let h = crate::ui::text::ui_font_text_height(&self.lookups, label, 1.0)
                    .unwrap_or(8.0);
                [w, h]
            });
            let rects = j::time_label_rects(panel, sizes);
            for (k, v) in [(0, 1.0f32), (1, 0.5), (2, 0.0)] {
                if crate::ui::in_rect(self.hud_pointer(), rects[k]) {
                    self.ui_left_press = false;
                    self.audio.play_menu("Menu_Tick");
                    self.journey.time_rate_cache = v;
                    // A08-0011 — `topText_OnClick` → `SetValueKeyboardForced`
                    // (`CreativePowers.cs:931-947` → `:622-629, 664-675`).
                    self.journey_cache_slider(PowerId::TimeRate, v);
                    return true;
                }
            }
            let bar = j::time_slider_bar(panel);
            if self.journey_available()
                && crate::ui::in_rect(self.hud_pointer(), j::slider_hit_rect(bar))
            {
                self.ui_left_press = false;
                // The press only arms `CurrentLockedSlider` (`UIVerticalSlider.cs:
                // 71-74`); `journey_tick` writes the value and plays the usage
                // tick from the next held frame (`:54-65`).
                return true;
            }
        }
        false
    }

    /// The weather strip (`CreateWeatherPowerStrip` +
    /// `WeatherCategoryButtonClick`, `UICreativePowersMenu.cs:384-404`):
    /// the wind/rain subcategory buttons, the two freeze toggles, the
    /// sliders' label clicks and press-to-set.
    fn journey_weather_clicks(&mut self, l: &j::Layout, left: bool) -> bool {
        if !left {
            return false;
        }
        let strip = j::weather_strip(l);
        for i in 0..j::WEATHER_BUTTONS {
            if !crate::ui::in_rect(self.hud_pointer(), j::strip_button(strip, i)) {
                continue;
            }
            self.ui_left_press = false;
            self.audio.play_menu("Menu_Tick");
            match i {
                0 => self.journey.weather_sub = if self.journey.weather_sub == 1 { 0 } else { 1 },
                1 => {
                    // FreezeWindDirectionAndStrength (`ASharedTogglePower.
                    // button_OnClick`, `CreativePowers.cs:527-533`).
                    let on = !self.creative_powers.freeze_wind();
                    self.journey_shared_toggle(PowerId::FreezeWind, on);
                }
                2 => self.journey.weather_sub = if self.journey.weather_sub == 2 { 0 } else { 2 },
                _ => {
                    let on = !self.creative_powers.freeze_rain();
                    self.journey_shared_toggle(PowerId::FreezeRain, on);
                }
            }
            return true;
        }
        // The open slider's labels + bar.
        if self.journey.weather_sub == 1 || self.journey.weather_sub == 2 {
            let panel = j::weather_slider_panel(l);
            let wind = self.journey.weather_sub == 1;
            // The label clicks: wind West/None/East → 1/0.5/0
            // (`topText/middleText/bottomText_OnClick`, `CreativePowers.cs:
            // 1266-1282`); rain Monsoon/Drizzle/ClearSky → 1/0.5/0
            // (`:1405-1421`).
            let labels: [String; 3] = if wind {
                [
                    crate::lang::text("CreativePowers.WindWest"),
                    crate::lang::text("CreativePowers.WindNone"),
                    crate::lang::text("CreativePowers.WindEast"),
                ]
            } else {
                [
                    crate::lang::text("CreativePowers.WeatherMonsoon"),
                    crate::lang::text("CreativePowers.WeatherDrizzle"),
                    crate::lang::text("CreativePowers.WeatherClearSky"),
                ]
            };
            let sizes: [[f32; 2]; 3] = std::array::from_fn(|k| {
                let w = crate::ui::text::ui_font_width(&self.lookups, &labels[k], 1.0)
                    .unwrap_or(8.0 * labels[k].len() as f32);
                let h = crate::ui::text::ui_font_text_height(&self.lookups, &labels[k], 1.0)
                    .unwrap_or(8.0);
                [w, h]
            });
            let rects = j::slider_label_rects(panel, sizes);
            for (k, v) in [(0, 1.0f32), (1, 0.5), (2, 0.0)] {
                if crate::ui::in_rect(self.hud_pointer(), rects[k]) {
                    self.ui_left_press = false;
                    self.audio.play_menu("Menu_Tick");
                    self.journey_set_weather_slider(wind, v);
                    return true;
                }
            }
            let bar = j::slider_bar(panel);
            if self.journey_available()
                && crate::ui::in_rect(self.hud_pointer(), j::slider_hit_rect(bar))
            {
                self.ui_left_press = false;
                // The press only arms `CurrentLockedSlider` (`UIVerticalSlider.cs:
                // 71-74`); `journey_tick` drives the slider from the next frame.
                return true;
            }
        }
        false
    }

    /// The weather sliders' shared set arm — the wind target write
    /// (`CreativePowers.cs:1207-1210`) or the rain power's Start/Stop ladder
    /// (`:1339-1349`). A08-0011: a client only sends the raw cache
    /// (`ASharedSliderPower.AttemptPushingChange`, `:664-675`); the server's
    /// module-6 broadcast applies it (`:568-582`), while the host/single-player
    /// applies locally (a host also broadcasts the raw cache).
    fn journey_set_weather_slider(&mut self, wind: bool, v: f32) {
        if wind {
            // A08-0223: the label clicks call `SetValueKeyboardForced`
            // (`CreativePowers.cs:622-629,1266-1282`), which writes
            // `_currentTargetValue` unconditionally.
            self.journey.wind_cache = v;
            if self.is_client() {
                self.journey_send_power(&shared_slider_body(PowerId::WindStrength, v));
                return;
            }
            let target = crate::creative::wind_target_from_cache(v);
            self.wind.speed_current = target;
            self.wind.speed_target = target;
            self.creative_powers
                .set(PowerId::WindStrength, PowerState::Slider(target));
            self.journey_send_power(&shared_slider_body(PowerId::WindStrength, v));
        } else {
            if self.is_client() {
                self.journey_send_power(&shared_slider_body(PowerId::RainStrength, v));
                return;
            }
            self.creative_powers
                .set(PowerId::RainStrength, PowerState::Slider(v));
            let luck = self.player.as_ref().map(|p| p.luck()).unwrap_or(0.0);
            // `Main.StartRain` draws from the shared `Main.rand` stream
            // (`self.rngs.global()`), not Rain's private splitmix.
            // `Main.cs:66491`: its coin-rain broadcast (`Lang.gen[93]`) fires
            // on the `0 -> >0` transition of `world.coin_rain`.
            let coin_before = self.world.coin_rain;
            let rng = self.rngs.global();
            self.rain
                .set_rain_power(&mut Some(rng), v, &mut self.world, self.wind.remix_world, luck);
            if coin_before == 0 && self.world.coin_rain > 0 {
                self.chat
                    .new_text(crate::lang::world_gen(93), [255, 200, 150]);
            }
            self.journey_send_power(&shared_slider_body(PowerId::RainStrength, v));
        }
    }

    /// The personal strip (`CreatePersonalPowerStrip` +
    /// `PersonalCategoryButtonClick`, `UICreativePowersMenu.cs:416-424`):
    /// the toggles, the spawn-rate subcategory button, the slider's
    /// x10/x1/x0 labels and press-to-set.
    fn journey_personal_clicks(&mut self, l: &j::Layout, left: bool) -> bool {
        if !left {
            return false;
        }
        let strip = j::personal_strip(l);
        for i in 0..j::PERSONAL_BUTTONS {
            if !crate::ui::in_rect(self.hud_pointer(), j::strip_button(strip, i)) {
                continue;
            }
            self.ui_left_press = false;
            self.audio.play_menu("Menu_Tick");
            match i {
                0 => {
                    let on = !self.creative_powers.god_mode();
                    // A08-0011 — `APerPlayerTogglePower.button_OnClick` →
                    // `RequestUse` (`CreativePowers.cs:122-129, 186-192`).
                    self.journey_per_player_toggle(PowerId::Godmode, on);
                }
                1 => {
                    let on = !self.creative_powers.far_placement_range();
                    self.journey_per_player_toggle(PowerId::FarPlacementRange, on);
                }
                _ => {
                    self.journey.personal_sub = if self.journey.personal_sub == 1 { 0 } else { 1 };
                }
            }
            return true;
        }
        // The spawn-rate slider's labels (`topText/middleText/bottomText_
        // OnClick`, `CreativePowers.cs:1695-1711`): x10/x1/x0 → 1/0.5/0.
        if self.journey.personal_sub == 1 {
            let panel = j::spawn_slider_panel(l);
            let sizes: [[f32; 2]; 3] = std::array::from_fn(|k| {
                let label = ["x10", "x1", "x0"][k];
                let w = crate::ui::text::ui_font_width(&self.lookups, label, 1.0)
                    .unwrap_or(8.0 * label.len() as f32);
                let h = crate::ui::text::ui_font_text_height(&self.lookups, label, 1.0)
                    .unwrap_or(8.0);
                [w, h]
            });
            let rects = j::slider_label_rects(panel, sizes);
            for (k, v) in [(0, 1.0f32), (1, 0.5), (2, 0.0)] {
                if crate::ui::in_rect(self.hud_pointer(), rects[k]) {
                    self.ui_left_press = false;
                    self.audio.play_menu("Menu_Tick");
                    self.journey.spawn_rate_cache = v;
                    // A08-0011 — `topText_OnClick` → `SetValueKeyboard`
                    // (`CreativePowers.cs:1695-1711` → `:282-289, 343-352`).
                    self.journey_spawn_rate_slider(v);
                    return true;
                }
            }
            let bar = j::slider_bar(panel);
            if self.journey_available()
                && crate::ui::in_rect(self.hud_pointer(), j::slider_hit_rect(bar))
            {
                self.ui_left_press = false;
                // The press only arms `CurrentLockedSlider` (`UIVerticalSlider.cs:
                // 71-74`); `journey_tick` drives the slider from the next frame.
                return true;
            }
        }
        false
    }

    /// The difficulty slider's clicks (`DifficultySliderPower.ProvideSlider`'s
    /// indication icons, `CreativePowers.cs:1049-1051,1055-1077`, + the bar's
    /// press-to-set): the four icons set the caches 1/0.66/0.33/0, the bar
    /// sets the drag value; both derive the strength.
    fn journey_difficulty_clicks(&mut self, l: &j::Layout, left: bool) -> bool {
        if !left {
            return false;
        }
        let panel = j::difficulty_slider_panel(l);
        let icon_size = self
            .lookups
            .wc_difficulty_icons
            .iter()
            .find_map(|s| s.map(|s| [s.width as f32, s.height as f32]))
            .unwrap_or([32.0, 32.0]);
        let rects = j::difficulty_icon_rects(panel, icon_size);
        for (i, &v) in j::DIFFICULTY_ICON_CACHES.iter().enumerate() {
            if crate::ui::in_rect(self.hud_pointer(), rects[i]) {
                self.ui_left_press = false;
                self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:1052`)
                self.journey_set_difficulty(v);
                return true;
            }
        }
        let bar = j::slider_bar(panel);
        if self.journey_available()
            && crate::ui::in_rect(self.hud_pointer(), j::slider_hit_rect(bar))
        {
            self.ui_left_press = false;
            // The press only arms `CurrentLockedSlider` (`UIVerticalSlider.cs:
            // 71-74`); `journey_tick` writes the value from the next held frame.
            return true;
        }
        false
    }

    /// The difficulty cache + derived strength write
    /// (`UpdateInfoFromSliderValueCache`, `CreativePowers.cs:1023-1035`).
    /// A08-0011 — the icon click is `SetValueKeyboardForced` (`:1055-1077` →
    /// `:622-629, 664-675`): a client sends the raw cache, the host/single-
    /// player applies it (a host also broadcasts it).
    fn journey_set_difficulty(&mut self, v: f32) {
        self.journey.difficulty_cache = v;
        self.journey_cache_slider(PowerId::Difficulty, v);
    }

    /// The per-frame `UIList.DrawSelf` clamp (`UIList.cs:177-184` →
    /// `:101-105` → `:130-137` → `UIScrollbar.cs:72-78`) for the current
    /// duplication contents — the filter-tab arm needs it before the next
    /// tick (K7-2: shrink the list under a worn wheel scroll).
    fn journey_reclamp_duplication_scroll(&mut self, l: &j::Layout) {
        let items = j::grid_items_world(
            &self.research,
            &self.journey.filters,
            &self.journey.search,
            self.player.as_ref(),
            self.active_player_difficulty(),
            &self.tooltip_world(),
        );
        self.journey.scroll =
            j::effective_scroll(items.len(), l.list, self.journey.scroll);
    }

    /// The duplication grid's wheel scroll (`UIList.ScrollWheel`,
    /// `UIList.cs:107-114`: `ViewPosition -= ScrollWheelValue`). Returns
    /// true when the notch was consumed.
    pub(crate) fn journey_wheel(&mut self, notches: i32) -> bool {
        // `CreativeUI.Update` (`CreativeUI.cs:84-90`) is gated only by
        // `Enabled && Main.playerInventory`; `Blocked` gates `Draw` only
        // (`:102`), while `UserInterface.Update` routes the wheel
        // (`UserInterface.cs:223-226`). That wheel arm goes to `uIElement`,
        // which is null while `PlayerInput.IgnoreMouseInterface` (`:200-206`),
        // so an item in use swallows the notch.
        if !self.journey.enabled
            || !self.inventory_open
            || self.ignoring_mouse_interface()
            || self.journey.category != j::CATEGORY_DUPLICATION
        {
            return false;
        }
        let (sw, sh) = self.hud_screen_size();
        let (ts, ps, pis) = j::sheet_sizes(&self.lookups);
        let l = j::layout(Vec2::new(sw, sh), true, ts, ps, pis);
        // `UserInterface.Update` dispatches to `GetElementAt`: only the list
        // (or its grid child) consumes the wheel. The search bar and the
        // scrollbar are panel children, so a wheel over them bubbles past the
        // list (`UserInterface.cs:219-221`, `UIList.cs:107-114`).
        if !crate::ui::in_rect(self.hud_pointer(), l.list) {
            return false;
        }
        let items = j::grid_items_world(
            &self.research,
            &self.journey.filters,
            &self.journey.search,
            self.player.as_ref(),
            self.active_player_difficulty(),
            &self.tooltip_world(),
        );
        let cols = j::grid_cols(l.list);
        let view = l.list[3];
        let max_view = j::grid_height(items.len(), cols).max(view);
        // `ViewPosition -= evt.ScrollWheelValue`: the raw XNA delta, 120 per
        // notch (`PlayerInput` copies `ScrollWheelValue - Old`).
        self.journey.scroll = (self.journey.scroll
            - notches as f32 * crate::ui::char_select::WHEEL_STEP)
            .clamp(0.0, (max_view - view).max(0.0));
        true
    }

    /// The shift-click research route (`GetAlternateClickAction`,
    /// `ItemSlot.cs:659-665`): while the research menu shows, a hovered
    /// non-air non-favorited grid slot lights the transfer cursor (9).
    pub(crate) fn journey_research_shift_active(&self) -> bool {
        self.journey.enabled
            && self.inventory_open
            && self.journey.category == j::CATEGORY_RESEARCH
    }

    /// `OverrideLeftClick`'s cursor-9 research arm (`ItemSlot.cs:785-792`):
    /// `SwapItem` into the sacrifice slot, sound 7, then
    /// `SacrificeItemInSacrificeSlot` — the whole stack sacrifices at once
    /// (the excess returns via `GetItem`, staying in the slot when it does
    /// not fit).
    pub(crate) fn journey_shift_sacrifice(&mut self, slot: usize) {
        std::mem::swap(&mut self.inventory[slot], &mut self.journey.sacrifice);
        // `SoundEngine.PlaySound(7)` (`:790`).
        self.audio.play_grab_sound(-1.0, -1.0, self.rngs.global());
        let (excess, report) = j::sacrifice_confirm_report(
            &mut self.journey,
            &mut self.research,
            !self.world.server_side_character,
        );
        if let Some((kind, take)) = report {
            self.send_creative_sacrifice_report(kind, take);
        }
        if excess {
            self.return_sacrifice_to_inventory();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::ui::char_creation::NewPlayerDraft;

    /// A Journey session with the inventory open and the menu enabled.
    fn journey_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.session_draft = Some(NewPlayerDraft { difficulty: 3, ..Default::default() });
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.inventory_open = true;
        app.journey.enabled = true;
        app
    }

    fn lay(app: &App) -> j::Layout {
        let (sw, sh) = app.hud_screen_size();
        let (ts, ps, pis) = j::sheet_sizes(&app.lookups);
        j::layout(Vec2::new(sw, sh), app.journey.enabled, ts, ps, pis)
    }

    /// K10-6 confirm P1-a: the Journey/Creative layout runs under
    /// `SetZoom_UI` (the `DrawInterface` grid), so at `Main.UIScale > 1` it
    /// must read the logical screen. At the 1280x720 headless frame with
    /// S=1.2 the logical height is 600, taking the `screen.y < 650` compact
    /// branch; the raw physical 720 would take the other one.
    #[test]
    fn the_journey_layout_uses_the_logical_screen_under_ui_scale() {
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.ui_scale = 1.8; // clamps to the headless applied scale
        app.journey.enabled = true;
        app.inventory_open = true;
        let scale = app.hud_ui_scale();
        assert!(scale > 1.0, "the headless applied scale must exceed 1");
        let (pw, ph) = app.screen_size();
        let (lw, lh) = app.hud_screen_size();
        assert!(ph >= 650.0 && lh < 650.0, "720 physical vs 600 logical");
        let (ts, ps, pis) = j::sheet_sizes(&app.lookups);
        let logical = j::layout(Vec2::new(lw, lh), true, ts, ps, pis);
        let physical = j::layout(Vec2::new(pw, ph), true, ts, ps, pis);
        assert!(
            (logical.toggle[0] - (28.0 + 52.0 * j::INVENTORY_SCALE)).abs() < 1e-4,
            "the logical 600 takes the compact branch"
        );
        assert_eq!(physical.toggle[0], 28.0, "physical 720 does not");
        assert_eq!(logical.toggle, lay(&app).toggle, "the hit helper matches");
    }

    fn centre(rect: [f32; 4]) -> Vec2 {
        Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5)
    }

    /// `Player.ToggleCreativeMenu` (`Player.cs:5091-5105`): the C key needs
    /// difficulty 3.
    #[test]
    fn the_c_key_toggles_only_for_journey() {
        let mut app = journey_app();
        app.toggle_creative_menu_key();
        assert!(!app.journey.enabled);
        // A Classic session refuses.
        app.session_draft = Some(NewPlayerDraft { difficulty: 0, ..Default::default() });
        app.journey.enabled = false;
        app.toggle_creative_menu_key();
        assert!(!app.journey.enabled);
    }

    /// `ToggleMenu`'s open arm closes crafting + the chest
    /// (`CreativeUI.cs:204-210`); the close arm returns the sacrifice item.
    #[test]
    fn the_toggle_closes_crafting_and_returns_the_slot() {
        let mut app = journey_app();
        app.journey.enabled = false;
        app.crafting_open = true;
        app.journey_toggle_menu();
        assert!(app.journey.enabled);
        assert!(!app.crafting_open, "NewCraftingUI.Close (:206)");
        // The close arm returns the slot's stack to the inventory.
        app.journey.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 7, prefix: 0 };
        app.journey_toggle_menu();
        assert!(!app.journey.enabled);
        assert_eq!(app.journey.sacrifice.count, 0);
        assert!(app.inventory.iter().any(|s| s.kind == 8 && s.count == 7));
    }

    /// The category buttons open/close exclusively (`ToggleCategory`,
    /// `UICreativePowersMenu.cs:301-312`) and the press is consumed.
    #[test]
    fn the_main_strip_opens_the_research_page() {
        let mut app = journey_app();
        let l = lay(&app);
        app.mouse_pos = centre(j::strip_button(l.main_strip, 1)); // research
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.journey.category, j::CATEGORY_RESEARCH);
        assert!(!app.ui_left_press);
        // Re-click closes.
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.journey.category, j::CATEGORY_NONE);
    }

    /// The confirm button sacrifices what fits (`SacrificeWhatYouCan`,
    /// `UICreativeInfiniteItemsDisplay.cs:441-458`): the counts clamp, the
    /// animation starts, the excess returns to the inventory.
    #[test]
    fn the_confirm_sacrifices_and_returns_the_excess() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_RESEARCH;
        app.research.register_sacrifice(8, 90);
        app.journey.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 25, prefix: 0 };
        let l = lay(&app);
        app.mouse_pos = centre(l.confirm);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks(), "the press is captured");
        assert_eq!(app.research.sacrificed(8), 90, "no action on mouse-down");
        app.ui_left_press = false;
        app.ui_left_release = true;
        assert!(app.handle_journey_clicks(), "the release dispatches OnLeftClick");
        app.ui_left_release = false;
        assert_eq!(app.research.sacrificed(8), 100);
        assert!(app.research.is_fully_researched(8));
        assert_eq!(app.journey.anim_left, 60);
        assert!(app.journey.research_complete);
        // The 15 excess torches returned (`CreativeUI.cs:320-323`).
        assert!(app.inventory.iter().any(|s| s.kind == 8 && s.count == 15));
        assert_eq!(app.journey.sacrifice.count, 0);
    }

    /// The duplication grid's left click fills the cursor with a max stack
    /// (action 5, `ItemSlot.cs:1242-1251`); the partial cell refuses.
    #[test]
    fn the_grid_duplicates_a_full_stack() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.research.register_sacrifice(8, 100); // Torch, fully
        app.research.register_sacrifice(2, 5); // Dirt, partial
        let l = lay(&app);
        let items = j::grid_items(&app.research, &app.journey.filters, "", None, 3);
        // Torch sorts first (fully researched beats partial).
        assert_eq!(items[0], 8);
        app.mouse_pos = centre(j::grid_cell(l.list, 0.0, 0));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.mouse_item.kind, 8);
        assert_eq!(app.mouse_item.count, crate::registry::max_stack(8));
        // The partial dirt cell refuses the left click.
        app.mouse_item = EMPTY_SLOT;
        app.mouse_pos = centre(j::grid_cell(l.list, 0.0, 1));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.mouse_item.count, 0);
    }

    /// c0176 — `ItemSlot.cs:688-696` (Shift → `AlternateClickAction.
    /// TransferToBackpack`, cursor 7) and `:749-763` (`OverrideLeftClick`
    /// context 29): a Shift+click on a fully researched cell duplicates a
    /// fresh stack straight into the backpack through `GetItem(
    /// QuickTransferFromSlot)` (sound 12) and leaves the cursor untouched.
    #[test]
    fn the_shift_click_grid_duplicates_to_the_backpack() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.research.register_sacrifice(8, 100);
        let l = lay(&app);
        app.mouse_pos = centre(j::grid_cell(l.list, 0.0, 0));
        app.keys.insert(winit::keyboard::KeyCode::ShiftLeft);
        let before = app.audio.played_count();
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        let max = crate::registry::max_stack(8);
        assert!(app.inventory.iter().any(|s| s.kind == 8 && s.count == max));
        assert_eq!(app.mouse_item.count, 0, "the cursor stays untouched");
        assert_eq!(
            app.audio.played_count() - before,
            2,
            "Pickup (sound 7) + sound 12"
        );
    }

    /// c1958/c1959 — `ItemSlot.LeftClick` refuses the press edge while
    /// `itemAnimation != 0 || itemTime != 0` (`ItemSlot.cs:894-898`);
    /// `RightClick` refuses while `itemAnimation > 0` (`:1622-1625`), on the
    /// context-29 duplication grid too (`UICreativeItemGrid.cs:27`).
    #[test]
    fn the_duplication_grid_clicks_honour_the_busy_gates() {
        // Left: itemTime alone refuses the action-5 pickup onto the cursor.
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.research.register_sacrifice(8, 100);
        let l = lay(&app);
        app.mouse_pos = centre(j::grid_cell(l.list, 0.0, 0));
        app.item_time = 0.2;
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.mouse_item.count, 0, "busy left click refused");
        // Right: itemTime alone does not gate RightClick (`:1622` reads
        // itemAnimation only), so the pickup still takes one.
        app.ui_right_press = true;
        app.place_down = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.mouse_item.count, 1, "itemTime does not gate RightClick");
        // Right: a swing refuses the pickup.
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.research.register_sacrifice(8, 100);
        let l = lay(&app);
        app.mouse_pos = centre(j::grid_cell(l.list, 0.0, 0));
        app.swing = 0.5;
        app.ui_right_press = true;
        app.place_down = true;
        assert!(!app.handle_journey_clicks(), "IgnoreMouseInterface: swing ignores the click");
        assert_eq!(app.mouse_item.count, 0, "right pickup refused while swinging");
    }

    /// c1960/c1962 — `GetAlternateClickAction` (`ItemSlot.cs:608-616`): the
    /// Control quick-trash arm (`ControlInUse && !DisableQuickTrash` with
    /// `DisableLeftShiftTrashCan = true`) takes priority over the Shift arm;
    /// context 29 returns null there, so Ctrl+Shift falls through to action 5
    /// instead of `TransferToBackpack`.
    #[test]
    fn the_duplication_grid_shift_click_yields_to_control_priority() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.research.register_sacrifice(8, 100);
        let l = lay(&app);
        app.mouse_pos = centre(j::grid_cell(l.list, 0.0, 0));
        app.keys.insert(winit::keyboard::KeyCode::ShiftLeft);
        app.keys.insert(winit::keyboard::KeyCode::ControlLeft);
        let max = crate::registry::max_stack(8);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(
            !app.inventory.iter().any(|s| s.kind == 8 && s.count == max),
            "Ctrl+Shift does not quick-transfer"
        );
        assert_eq!(app.mouse_item.kind, 8, "action 5 takes the stack to the cursor");
        assert_eq!(app.mouse_item.count, max);
        // With quick trash DISABLED (`DisableQuickTrash = true`) the Control
        // arm is skipped, so the else-if Shift transfer runs.
        app.keys.clear();
        app.mouse_item = EMPTY_SLOT;
        app.settings.quick_trash = true;
        app.keys.insert(winit::keyboard::KeyCode::ShiftLeft);
        app.keys.insert(winit::keyboard::KeyCode::ControlLeft);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(
            app.inventory.iter().any(|s| s.kind == 8 && s.count == max),
            "Shift transfer runs when quick trash is off"
        );
        assert_eq!(app.mouse_item.count, 0);
    }

    /// c0176 — `Item.OnCreated(new JourneyDuplicationItemCreationContext())`
    /// (`Item.cs:41126-41132`): a created ShellphoneDummy (5437) becomes the
    /// Shellphone (5358) in the left action 5 (`ItemSlot.cs:1214-1223`), the
    /// shift quick transfer (`:749-763`) and the right-click pickup
    /// (`:1700-1704`), with count 1 (`OnlyNeedOneInInventory`).
    #[test]
    fn the_duplicated_shellphone_dummy_becomes_the_shellphone() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.research.register_sacrifice(5437, 100);
        let l = lay(&app);
        let items = j::grid_items(&app.research, &app.journey.filters, "", None, 3);
        assert_eq!(items, vec![5437], "the dummy is the grid's roster id");
        let cell = centre(j::grid_cell(l.list, 0.0, 0));
        // Left click action 5.
        app.mouse_pos = cell;
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.mouse_item.kind, 5358);
        assert_eq!(app.mouse_item.count, 1);
        // Shift quick transfer.
        app.mouse_item = EMPTY_SLOT;
        app.keys.insert(winit::keyboard::KeyCode::ShiftLeft);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(app.inventory.iter().any(|s| s.kind == 5358 && s.count == 1));
        assert_eq!(app.mouse_item.count, 0);
        app.keys.remove(&winit::keyboard::KeyCode::ShiftLeft);
        // Right click (`PickupItemIntoMouse`).
        app.mouse_item = EMPTY_SLOT;
        app.ui_right_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.mouse_item.kind, 5358);
        assert_eq!(app.mouse_item.count, 1);
    }

    /// The time strip: FreezeTime flips, the clock buttons jump, the rate
    /// labels set the derived 1..24 value (`CreativePowers.cs:877-880`).
    #[test]
    fn the_time_strip_drives_the_powers() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_TIME;
        let l = lay(&app);
        let strip = j::time_strip(&l);
        // FreezeTime.
        app.mouse_pos = centre(j::strip_button(strip, 0));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(app.creative_powers.toggle(PowerId::FreezeTime));
        // Noon (`StartNoonImmediately`, dayTime true, 27000).
        app.mouse_pos = centre(j::strip_button(strip, 2));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(app.world.day_time);
        assert_eq!(app.world.time, 27000.0);
        // The rate subcategory opens.
        app.mouse_pos = centre(j::strip_button(strip, 5));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.journey.time_sub, 1);
        // x12 sets 0.5 → 12 (banker's rounding of 12.5).
        let panel = j::time_slider_panel(&l);
        let w = crate::ui::text::ui_font_width(&app.lookups, "x12", 1.0)
            .unwrap_or(8.0 * 3.0);
        let h = crate::ui::text::ui_font_height(&app.lookups, 1.0).unwrap_or(8.0);
        let rects = j::time_label_rects(panel, [[w, h]; 3]);
        app.mouse_pos = centre(rects[1]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.journey.time_rate_cache, 0.5);
        assert_eq!(app.creative_powers.slider(PowerId::TimeRate), 12.0);
    }

    /// The personal strip's Godmode + Far Placement toggles
    /// (`APerPlayerTogglePower.button_OnClick`, `CreativePowers.cs:185-191`).
    #[test]
    fn the_personal_strip_toggles_the_powers() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_PERSONAL;
        let l = lay(&app);
        let strip = j::personal_strip(&l);
        app.mouse_pos = centre(j::strip_button(strip, 0));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(app.creative_powers.god_mode());
        app.mouse_pos = centre(j::strip_button(strip, 1));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        // K7-X1: a fresh Journey world's FarPlacementRange starts ON
        // (`CreativePowers.cs:736`), so the first click turns it OFF.
        assert!(!app.creative_powers.far_placement_range());
    }

    /// The inventory-close rule force-closes the menu
    /// (`Main.cs:46869-46890` → `CreativeUI.CloseMenu`).
    #[test]
    fn the_closed_inventory_closes_the_menu() {
        let mut app = journey_app();
        app.journey.anim_left = 30;
        app.inventory_open = false;
        app.journey_tick();
        assert!(!app.journey.enabled);
        assert_eq!(app.journey.anim_left, 0, "StopPlayingSacrificeAnimations");
    }

    /// `DrawToggleButton` only exists inside `DrawInventory`, which
    /// `DrawInterface_27_Inventory` calls under `if (playerInventory)`
    /// (`Main.cs:46869-46877`) — with the inventory closed the toggle is
    /// neither drawn (no hover tick) nor clickable (the press passes through).
    #[test]
    fn the_closed_inventory_disables_the_toggle() {
        let mut app = journey_app();
        app.journey.enabled = false;
        app.inventory_open = false;
        app.journey_tick(); // establishes the closed-menu layout
        let l = lay(&app);
        // The hover latch never sees the pointer.
        app.mouse_pos = centre(l.toggle);
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "no hover tick");
        assert!(!app.journey.toggle_hovered);
        // The press is not consumed and the menu does not flip.
        app.ui_left_press = true;
        assert!(!app.handle_journey_clicks());
        assert!(!app.journey.enabled);
        assert!(app.ui_left_press, "the press reaches the inventory handler");
    }

    /// `CreativeUI.SacrificeItem` (`CreativeUI.cs:320-323`): the excess
    /// returns through `Player.GetItem(ReturnItemFromSlot)` — what does not
    /// fit stays in the sacrifice slot. Only the `ToggleMenu` close arm
    /// (`:213`, `GetOrDropItem`) drops the leftover into the world.
    #[test]
    fn the_confirm_keeps_unfittable_excess_in_the_slot() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_RESEARCH;
        app.research.register_sacrifice(8, 90); // needs 10 more torches
        app.journey.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 25, prefix: 0 };
        // No room anywhere: a different, non-stackable kind in every
        // inventory/coin/ammo slot.
        let filler = ItemSlot { kind: 2, name: "Dirt Block", count: 1, prefix: 0 };
        for s in app.inventory.iter_mut() {
            *s = filler;
        }
        for s in app.equip.coins.iter_mut() {
            *s = filler;
        }
        for s in app.equip.ammo.iter_mut() {
            *s = filler;
        }
        let l = lay(&app);
        app.mouse_pos = centre(l.confirm);
        app.ui_left_press = true;
        let drops_before = app.items.len();
        assert!(app.handle_journey_clicks(), "press captured");
        assert_eq!(app.research.sacrificed(8), 90, "no action on mouse-down");
        app.ui_left_press = false;
        app.ui_left_release = true;
        assert!(app.handle_journey_clicks(), "release dispatches");
        app.ui_left_release = false;
        assert_eq!(app.research.sacrificed(8), 100);
        // The 15 excess stays in the slot; nothing is dropped into the world.
        assert_eq!(app.journey.sacrifice.kind, 8);
        assert_eq!(app.journey.sacrifice.count, 15);
        assert_eq!(
            app.items.len(),
            drops_before,
            "GetItem never drops the remainder"
        );
    }

    /// The shift-click research route (`UI/ItemSlot.cs:785-792`): the swap +
    /// the immediate sacrifice, the excess back to the inventory
    /// (`CreativeUI.cs:320-323`).
    #[test]
    fn the_shift_click_sacrifices_the_whole_slot() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_RESEARCH;
        app.inventory[0] = ItemSlot { kind: 8, name: "Torch", count: 120, prefix: 0 };
        app.journey_shift_sacrifice(0);
        assert_eq!(app.research.sacrificed(8), 100);
        assert_eq!(app.journey.sacrifice.count, 0);
        // The 20 excess returned; the source slot swapped to air then refilled.
        assert_eq!(app.inventory[0].count, 20);
    }

    /// The wheel scrolls the duplication list, clamped
    /// (`UIList.ScrollWheel`, `UIList.cs:109-116`).
    #[test]
    fn the_wheel_scrolls_the_duplication_list() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        for k in 0..200u16 {
            // 200 kinds with progress — enough rows to scroll.
            app.research.register_sacrifice(k + 1, 1);
        }
        let l = lay(&app);
        app.mouse_pos = centre(l.list);
        assert!(app.journey_wheel(-3));
        // One notch is the raw XNA `ScrollWheelValue` delta, 120 (`:109-116`).
        assert_eq!(app.journey.scroll, 360.0);
        assert!(app.journey_wheel(10));
        assert_eq!(app.journey.scroll, 0.0, "clamped at the top");
    }

    /// K7-2: a filter tab shrinks the list under a stale wheel/drag scroll.
    /// `UIList.DrawSelf` re-clamps via `SetView` every frame
    /// (`UIList.cs:179-186` → `:103-107` → `:132-139` →
    /// `UIScrollbar.cs:72-78`); the click arm must do it immediately or the
    /// grid culls every cell.
    #[test]
    fn the_filter_click_reclamps_the_duplication_scroll() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        for k in 0..200u16 {
            app.research.register_sacrifice(k + 1, 100);
        }
        let l = lay(&app);
        let total = j::grid_items(&app.research, &app.journey.filters, "", None, 3).len();
        assert!(total > 90, "need a scrollable unfiltered grid, got {total}");
        // A valid tail scroll for the unfiltered list.
        let old_max = j::effective_scroll(total, l.list, 9999.0);
        app.journey.scroll = old_max;
        assert!(old_max > 0.0);
        // The tab that leaves the fewest items (data-driven, so the test does
        // not pin a registry-dependent count).
        let mut best = (0usize, usize::MAX);
        for i in 0..11 {
            let mut fb = app.journey.filters;
            fb.click(i);
            let n = j::grid_items(&app.research, &fb, "", None, 3).len();
            if n < best.1 {
                best = (i, n);
            }
        }
        let (idx, narrowed) = best;
        assert!(narrowed < total, "no filter narrows the seeded list");
        let new_max = j::effective_scroll(narrowed, l.list, 9999.0);
        // The regression is real only when the shrink actually lowers the
        // max: otherwise the old stale scroll would still be valid and the
        // assertion below would pass on the buggy code too.
        assert_ne!(old_max, new_max, "the filter must lower the scroll max");
        app.mouse_pos = centre(crate::ui::crafting::filter_button_rect(
            l.filter_strip,
            idx,
        ));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks(), "the press is captured");
        assert_eq!(app.journey.scroll, old_max, "no filter action on mouse-down");
        app.ui_left_press = false;
        app.ui_left_release = true;
        assert!(app.handle_journey_clicks(), "the release dispatches the tab");
        app.ui_left_release = false;
        assert_eq!(
            app.journey.scroll,
            new_max,
            "the view clamps to the narrowed list's max"
        );
        // The surviving first cell is inside the visible list, not culled.
        if narrowed > 0 {
            let first = j::grid_cell(l.list, app.journey.scroll, 0);
            assert!(first[1] < l.list[1] + l.list[3]);
        }
    }

    // ---- W4-c24 phase 4: the weather / spawn-rate / difficulty sliders ------

    /// The weather strip's freeze toggles latch the powers
    /// (`ASharedTogglePower.button_OnClick`, `CreativePowers.cs:529-535`).
    #[test]
    fn the_weather_freezes_toggle_the_powers() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_WEATHER;
        let l = lay(&app);
        let strip = j::weather_strip(&l);
        // The wind freeze (button 1).
        app.mouse_pos = centre(j::strip_button(strip, 1));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(app.creative_powers.freeze_wind());
        // The rain freeze (button 3).
        app.mouse_pos = centre(j::strip_button(strip, 3));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(app.creative_powers.freeze_rain());
        // Re-click clears.
        app.mouse_pos = centre(j::strip_button(strip, 1));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(!app.creative_powers.freeze_wind());
    }

    /// The wind slider's label clicks set the target
    /// (`ModifyWindDirectionAndStrength`, `CreativePowers.cs:1266-1282`):
    /// West → 1 → +0.8, No Wind → 0.5 → 0, East → 0 → -0.8.
    #[test]
    fn the_wind_slider_labels_set_the_target() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_WEATHER;
        app.journey.weather_sub = 1;
        let l = lay(&app);
        let panel = j::weather_slider_panel(&l);
        let labels = [
            crate::lang::text("CreativePowers.WindWest"),
            crate::lang::text("CreativePowers.WindNone"),
            crate::lang::text("CreativePowers.WindEast"),
        ];
        let sizes: [[f32; 2]; 3] = std::array::from_fn(|k| {
            let w = crate::ui::text::ui_font_width(&app.lookups, &labels[k], 1.0)
                .unwrap_or(8.0 * labels[k].len() as f32);
            let h = crate::ui::text::ui_font_height(&app.lookups, 1.0).unwrap_or(8.0);
            [w, h]
        });
        let rects = j::slider_label_rects(panel, sizes);
        // West → +0.8.
        app.mouse_pos = centre(rects[0]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!((app.wind.speed_target - 0.8).abs() < 1e-6);
        assert!((app.wind.speed_current - 0.8).abs() < 1e-6, "both at once (:1209)");
        // East → -0.8.
        app.mouse_pos = centre(rects[2]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!((app.wind.speed_target + 0.8).abs() < 1e-6);
        // No Wind → 0.
        app.mouse_pos = centre(rects[1]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(app.wind.speed_target.abs() < 1e-6);
    }

    /// A08-0223 — `ASharedSliderPower.SetValueKeyboard` (`CreativePowers.cs:
    /// 614-620`) guards the wind drag on `_currentTargetValue` (the last raw
    /// slider cache the slider committed), not on the live
    /// `Main.windSpeedTarget` that the natural target walk drifts
    /// (`Main.cs:60517-60560`).
    #[test]
    fn a08_0223_wind_drag_guard_tracks_slider_cache_not_live_wind() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_WEATHER;
        app.journey.weather_sub = 1;
        let l = lay(&app);
        let bar = j::slider_bar(j::weather_slider_panel(&l));
        let hit = j::slider_hit_rect(bar);
        let x = hit[0] + hit[2] * 0.5;
        // First drag: the press frame only arms the lock; the first locked
        // frame commits the pointer cache (~0.5). `_currentTargetValue` starts
        // at 0 like the C# field, so the commit happens even though its target
        // (~0) matches the initial `creative_powers.slider(WindStrength)`.
        app.mine_down = true;
        app.mouse_pos = Vec2::new(x, hit[1] + hit[3] * 0.5);
        app.journey_tick();
        assert!(app.journey.slider_lock, "the press arms the lock");
        app.wind.speed_target = 0.3;
        app.wind.speed_current = 0.1;
        app.journey_tick();
        let v = app.journey.wind_cache;
        assert!((v - 0.5).abs() < 0.01, "the pointer cache is tracked: {v}");
        let target = crate::creative::wind_target_from_cache(v);
        assert!((app.wind.speed_target - target).abs() < 1e-6, "commit writes the target");
        assert!((app.wind.speed_current - target).abs() < 1e-6, "both at once (:1209)");
        // Held at the same pointer position while the wind target drifts on
        // its own (Main.cs:60517-60560): C# sees value == _currentTargetValue
        // and does nothing, so the drift must survive untouched.
        app.wind.speed_target = target + 0.2;
        app.wind.speed_current = target + 0.1;
        app.journey_tick();
        assert!((app.wind.speed_target - (target + 0.2)).abs() < 1e-6, "the drift survives");
        assert!((app.wind.speed_current - (target + 0.1)).abs() < 1e-6, "no snap while held");
        // Moving the pointer to a new cache v2 whose lerp equals the live
        // target still commits: C# compares against _currentTargetValue, and
        // UpdateInfoFromSliderValueCache snaps windSpeedCurrent = windSpeedTarget.
        let fill = j::slider_fill_rect(bar);
        app.mouse_pos = Vec2::new(x, fill[1] + fill[3] * (1.0 - 0.25));
        // `Main.mouseY` is integer-valued (`Main.cs:2944`): the slider sees the
        // truncated pointer, so derive the expected cache from that same value.
        let v2 = j::slider_value_at(bar, app.hud_pointer().y);
        let target2 = crate::creative::wind_target_from_cache(v2);
        app.wind.speed_target = target2;
        app.wind.speed_current = target2 - 0.3;
        app.journey_tick();
        assert!((app.journey.wind_cache - v2).abs() < 1e-4, "the new cache is recorded");
        assert!((app.wind.speed_target - target2).abs() < 1e-4);
        assert!((app.wind.speed_current - target2).abs() < 1e-4, "current snaps to the target");
        // A label click (`SetValueKeyboardForced`) writes `_currentTargetValue`
        // unconditionally, even when the value repeats.
        app.journey_set_weather_slider(true, 1.0);
        assert_eq!(app.journey.wind_cache, 1.0);
    }

    /// The rain slider's Monsoon click starts the rain at the override
    /// strength (`ModifyRainPower.UpdateInfoFromSliderValueCache`,
    /// `CreativePowers.cs:1339-1349` → `Main.StartRain(instant, override)`).
    #[test]
    fn the_rain_slider_monsoon_starts_the_rain() {
        let mut app = journey_app();
        app.world.world_surface = 200.0; // isThereAWorldSurface
        app.journey.category = j::CATEGORY_WEATHER;
        app.journey.weather_sub = 2;
        let l = lay(&app);
        let panel = j::weather_slider_panel(&l);
        let labels = [
            crate::lang::text("CreativePowers.WeatherMonsoon"),
            crate::lang::text("CreativePowers.WeatherDrizzle"),
            crate::lang::text("CreativePowers.WeatherClearSky"),
        ];
        let sizes: [[f32; 2]; 3] = std::array::from_fn(|k| {
            let w = crate::ui::text::ui_font_width(&app.lookups, &labels[k], 1.0)
                .unwrap_or(8.0 * labels[k].len() as f32);
            let h = crate::ui::text::ui_font_height(&app.lookups, 1.0).unwrap_or(8.0);
            [w, h]
        });
        let rects = j::slider_label_rects(panel, sizes);
        // Monsoon → cache 1 → StartRain(instant, 1).
        app.mouse_pos = centre(rects[0]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(app.rain.is_raining());
        assert!((app.rain.max_raining() - 1.0).abs() < 1e-6, "the override strength");
        assert!((app.rain.cloud_alpha() - 1.0).abs() < 1e-6, "instant snaps cloudAlpha");
        // Clear Sky → cache 0 → StopRain(instant).
        app.mouse_pos = centre(rects[2]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(!app.rain.is_raining());
        assert_eq!(app.rain.max_raining(), 0.0);
        assert_eq!(app.rain.cloud_alpha(), 0.0, "instant snaps cloudAlpha to 0");
    }

    /// The spawn-rate slider's x0 label disables the spawns
    /// (`SpawnRateSliderPerPlayerPower`, `CreativePowers.cs:1607-1618` →
    /// `GetShouldDisableSpawnsFor`).
    #[test]
    fn the_spawn_slider_x0_disables_the_spawns() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_PERSONAL;
        app.journey.personal_sub = 1;
        let l = lay(&app);
        let panel = j::spawn_slider_panel(&l);
        let sizes: [[f32; 2]; 3] = std::array::from_fn(|k| {
            let label = ["x10", "x1", "x0"][k];
            let w = crate::ui::text::ui_font_width(&app.lookups, label, 1.0)
                .unwrap_or(8.0 * label.len() as f32);
            let h = crate::ui::text::ui_font_height(&app.lookups, 1.0).unwrap_or(8.0);
            [w, h]
        });
        let rects = j::slider_label_rects(panel, sizes);
        // x10 → cache 1 → x10.
        app.mouse_pos = centre(rects[0]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!((app.creative_powers.spawn_rate_multiplier() - 10.0).abs() < 1e-5);
        assert!(!app.creative_powers.spawn_rate_disabled());
        // x0 → cache 0 → disabled.
        app.mouse_pos = centre(rects[2]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(app.creative_powers.spawn_rate_disabled());
        assert_eq!(app.journey.spawn_rate_cache, 0.0);
        // x1 → cache 0.5 → x1, enabled.
        app.mouse_pos = centre(rects[1]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(!app.creative_powers.spawn_rate_disabled());
        assert!((app.creative_powers.spawn_rate_multiplier() - 1.0).abs() < 1e-6);
    }

    /// `OpenMainSubCategory.EnemyStrengthSlider` is the raw discriminant 5
    /// (`ui/journey.rs` has no `CATEGORY_*` constant for it).
    const CATEGORY_DIFFICULTY: u8 = j::CATEGORY_DIFFICULTY;

    /// The difficulty slider's indication icons set the caches
    /// (`DifficultySliderPower.Click_Master/Expert/Normal/Journey`,
    /// `CreativePowers.cs:1055-1077`): 1/0.66/0.33/0 → strengths 3/2/1/0.5.
    #[test]
    fn the_difficulty_icons_set_the_strength() {
        let mut app = journey_app();
        app.journey.category = CATEGORY_DIFFICULTY;
        let l = lay(&app);
        let panel = j::difficulty_slider_panel(&l);
        let rects = j::difficulty_icon_rects(panel, [32.0, 32.0]);
        // Master (top) → cache 1 → strength 3.
        app.mouse_pos = centre(rects[0]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.journey.difficulty_cache, 1.0);
        assert!((app.creative_powers.difficulty_strength() - 3.0).abs() < 1e-6);
        // Expert → cache 0.66 → strength 2.
        app.mouse_pos = centre(rects[1]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!((app.creative_powers.difficulty_strength() - 2.0).abs() < 1e-6);
        // Normal → cache 0.33 → strength 1.
        app.mouse_pos = centre(rects[2]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!((app.creative_powers.difficulty_strength() - 1.0).abs() < 1e-6);
        // Journey (bottom) → cache 0 → strength 0.5.
        app.mouse_pos = centre(rects[3]);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!((app.creative_powers.difficulty_strength() - 0.5).abs() < 1e-6);
        // The override seam answers the strength in a Journey session.
        assert_eq!(
            app.creative_powers.game_mode_difficulty_override(true),
            Some(0.5)
        );
    }

    /// The search box's click toggles the input, the cancel clears
    /// (`UIWrappedSearchBar`, `UIWrappedSearchBar.cs:154-165,223-229`).
    #[test]
    fn the_search_box_toggles_and_clears() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.journey.search = "torch".into();
        let l = lay(&app);
        // The box click toggles the writing flag on release.
        app.mouse_pos = centre(j::search_box_rect(&l));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(!app.journey.search_writing, "no toggle on mouse-down");
        app.ui_left_press = false;
        app.ui_left_release = true;
        assert!(app.handle_journey_clicks());
        app.ui_left_release = false;
        assert!(app.journey.search_writing);
        // The cancel clears the contents (sound 11) on release.
        app.mouse_pos = centre(j::search_cancel_rect(&l));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(!app.journey.search.is_empty(), "no clear on mouse-down");
        app.ui_left_press = false;
        app.ui_left_release = true;
        assert!(app.handle_journey_clicks());
        app.ui_left_release = false;
        assert!(app.journey.search.is_empty());
        // An empty cancel plays sound 12 (the Menu_Tick), keeps the flag.
        app.mouse_pos = centre(j::search_cancel_rect(&l));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        app.ui_left_press = false;
        app.ui_left_release = true;
        assert!(app.handle_journey_clicks());
        app.ui_left_release = false;
        assert!(app.journey.search.is_empty());
    }

    /// The filter tabs only hook `button_OnMouseOver`
    /// (`UICreativeItemsInfiniteFilteringOptions.cs:60,76-79`): entering a
    /// tab ticks once, a tab→tab move is one tick (not enter+leave), and
    /// leaving the strip is silent.
    #[test]
    fn the_filter_tab_enter_ticks_once() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        let l = lay(&app);
        let tab = |i| centre(crate::ui::crafting::filter_button_rect(l.filter_strip, i));
        // Prime the hover latches outside the strip.
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        assert_eq!(j::filter_hit(&l, app.mouse_pos), None);
        let before = app.audio.played_count();
        app.mouse_pos = tab(0);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "tab enter is one tick");
        // Tab→tab: the old tab's leave edge is silent, the new one ticks once.
        let before = app.audio.played_count();
        app.mouse_pos = tab(1);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "tab->tab is one tick");
        // Leaving the strip is silent.
        let before = app.audio.played_count();
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "filter leave is silent");
    }

    /// The slider labels hook both `OnMouseOver` and `OnMouseOut`
    /// (`CreativePowers.cs:904-905,914-915,924-925,1238-1260,1377-1399,
    /// 1649-1671`; handlers `:949-965,1284-1300,1423-1439,1677-1693`):
    /// a hover→leave pair ticks twice.
    #[test]
    fn the_slider_label_enter_and_leave_tick() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_WEATHER;
        app.journey.weather_sub = 1;
        let l = lay(&app);
        let panel = j::weather_slider_panel(&l);
        let labels = [
            crate::lang::text("CreativePowers.WindWest"),
            crate::lang::text("CreativePowers.WindNone"),
            crate::lang::text("CreativePowers.WindEast"),
        ];
        let sizes: [[f32; 2]; 3] = std::array::from_fn(|k| {
            let w = crate::ui::text::ui_font_width(&app.lookups, &labels[k], 1.0)
                .unwrap_or(8.0 * labels[k].len() as f32);
            let h = crate::ui::text::ui_font_height(&app.lookups, 1.0).unwrap_or(8.0);
            [w, h]
        });
        let rects = j::slider_label_rects(panel, sizes);
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        let before = app.audio.played_count();
        app.mouse_pos = centre(rects[0]);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "label enter ticks once");
        let before = app.audio.played_count();
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "label leave ticks once");
    }

    /// W6-UI-CRAFT: `DrawToggleButton` — and its `DoStatefulTickSound`
    /// (`CreativeUI.cs:102-112,171`) — still runs while the menu is CLOSED
    /// (`!Enabled`), so the hover-enter tick must not sit after the
    /// closed-menu early-return.
    #[test]
    fn the_closed_menu_still_ticks_the_toggle_hover() {
        let mut app = journey_app();
        app.journey.enabled = false;
        let l = lay(&app);
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        let before = app.audio.played_count();
        app.mouse_pos = centre(l.toggle);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "toggle enter ticks");
        assert!(app.journey.toggle_hovered);
        // Re-hovering on the next frame is silent.
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0);
    }

    /// W6-UI-CRAFT: the research confirm panel hooks `FadedMouseOver`
    /// (`UICreativeInfiniteItemsDisplay.cs:284,299-303`) — sound 12 on the
    /// ENTER edge only; `FadedMouseOut` is silent.
    #[test]
    fn the_research_confirm_ticks_on_enter_only() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_RESEARCH;
        let l = lay(&app);
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        let before = app.audio.played_count();
        app.mouse_pos = centre(l.confirm);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "confirm enter ticks");
        let before = app.audio.played_count();
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "confirm leave is silent");
    }

    /// W6-UI-CRAFT: the four difficulty-indication icons hook `Button_OnMouseOver`
    /// AND `Button_OnMouseOut` (`CreativePowers.cs:1089-1090,1102-1110`) — sound 12 on
    /// both edges, so a direct move between icons ticks twice.
    #[test]
    fn the_difficulty_icons_tick_on_both_edges() {
        let mut app = journey_app();
        app.journey.category = CATEGORY_DIFFICULTY;
        let l = lay(&app);
        let rects = j::difficulty_icon_rects(
            j::difficulty_slider_panel(&l),
            j::difficulty_icon_size(&app.lookups),
        );
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        let before = app.audio.played_count();
        app.mouse_pos = centre(rects[0]);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "icon enter ticks");
        let before = app.audio.played_count();
        app.mouse_pos = centre(rects[1]);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 2, "leave + enter tick");
        let before = app.audio.played_count();
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "icon leave ticks");
    }

    /// `UIVerticalSlider.DrawSelf` (:42-45, :54-74, :119-122, :135-140): the
    /// press frame only arms `CurrentLockedSlider` (:71-74) after the hover-enter
    /// tick (:123-130); the next held frame writes/ticks (`:54-65`) and keeps
    /// the drag alive after the pointer leaves the bar. The locked frame has
    /// `usageLevel == 1`, which forces `flag = true`, so `sliderValueThatWasSet`
    /// stays the clamped mouse-Y lerp even off the bar (above => 1.0, below =>
    /// 0.0, beside => the fraction).
    #[test]
    fn the_held_slider_keeps_writing_the_clamped_pointer_off_the_bar() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_TIME;
        app.journey.time_sub = 1;
        let l = lay(&app);
        let bar = j::time_slider_bar(j::time_slider_panel(&l));
        let hit = j::slider_hit_rect(bar);
        // Press inside the bar, upper half: the press frame arms the lock and
        // plays the bar hover-enter tick only (no write/sound yet, :54-74).
        app.mine_down = true;
        app.mouse_pos = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.25);
        let before = app.audio.played_count();
        app.journey_tick();
        assert!(app.journey.slider_lock, "the press arms the lock");
        assert_eq!(app.audio.played_count() - before, 1, "hover-enter tick only");
        // First locked frame: the value tracks the pointer and the usage tick
        // sounds once (:57-64).
        let before = app.audio.played_count();
        app.journey_tick();
        let in_bar = app.journey.time_rate_cache;
        assert!(in_bar > 0.5, "the in-bar value tracks the pointer: {in_bar}");
        assert_eq!(app.audio.played_count() - before, 1, "usage tick once");
        // Held but far above the bar: the lock survives and the clamped mouse-Y
        // lerp is the bar's top (1.0), not 0.
        app.mouse_pos = Vec2::new(1.0, 1.0);
        app.journey_tick();
        assert_eq!(app.journey.time_rate_cache, 1.0, "above-bar cache clamps to 1");
        assert_eq!(
            app.creative_powers.slider(PowerId::TimeRate),
            j::time_rate_from_cache(1.0),
            "the power follows the clamped pointer push (:59)"
        );
        // Beside the bar at mid height: the same clamped mouse-Y fraction.
        app.mouse_pos = Vec2::new(1.0, hit[1] + hit[3] * 0.5);
        app.journey_tick();
        assert!((app.journey.time_rate_cache - 0.5).abs() < 0.01, "beside-bar tracks mouseY");
        // Held far below the bar: the mouse-Y lerp clamps to the bottom (0.0).
        app.mouse_pos = Vec2::new(1.0, 5000.0);
        app.journey_tick();
        assert_eq!(app.journey.time_rate_cache, 0.0, "below-bar cache clamps to 0");
        // The button release drops the latch (`:42-44`); the next tick holds.
        app.mine_down = false;
        app.journey_tick();
        assert!(!app.journey.slider_lock, "release clears the lock");
        assert_eq!(app.journey.time_rate_cache, 0.0, "the release writes nothing");
    }

    /// `DrawToggleButton` (`CreativeUI.cs:153`) only sets
    /// `Main.LocalPlayer.creativeInterface` — and only that flag reaches the
    /// `:171` tick and the `:166` press — when
    /// `!PlayerInput.IgnoreMouseInterface` (`PlayerInput.cs:406-413`).
    #[test]
    fn the_toggle_ignores_the_pointer_while_an_item_is_in_use() {
        let mut app = journey_app();
        let l = lay(&app);
        // One off-button tick first, so the animation's own first-frame noise
        // cannot pollute the tick count.
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        app.swing = 1.0; // UsingOrReusingItem
        app.mouse_pos = centre(l.toggle);
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "no hover tick");
        assert!(!app.journey.toggle_hovered, "creativeInterface stays false");
        app.ui_left_press = true;
        assert!(!app.handle_journey_clicks(), "the press is not consumed");
        assert!(app.journey.enabled, "the menu is not flipped");
        // `!Main.gamePaused` is the other half of the gate: paused → the
        // interface is NOT ignored.
        app.game_paused = true;
        app.ui_left_press = true;
        app.journey_tick();
        assert!(app.journey.toggle_hovered, "paused restores the hover");
        assert!(app.handle_journey_clicks());
        assert!(!app.journey.enabled, "paused clicks flip the menu");
    }

    /// c0171 — `CreativeUI.Blocked` tests `chest == -1` (`CreativeUI.cs:59-63`)
    /// and `DrawInterface_27_Inventory` force-closes on `chest != -1`
    /// (`Main.cs:46871-46873`): the banks (`Player.chest` -2..-5,
    /// `bank.rs:16-27`) block and close the Journey menu like world chests.
    #[test]
    fn the_open_bank_blocks_and_closes_the_menu() {
        let mut app = journey_app();
        app.player.as_mut().unwrap().chest = -2; // the piggy bank bank index
        assert!(!app.journey_available(), "a bank (chest -2) blocks the menu");
        assert!(!app.journey_search_drawn());
        app.journey_tick();
        assert!(!app.journey.enabled, "an open bank force-closes the menu");
    }

    /// c0172 — `CreativeUI.ToggleMenu` calls `_powersUI.EscapeElements()` and
    /// `UISliderBase.EscapeElements()` (`CreativeUI.cs:200-202` →
    /// `UserInterface.cs:136-139`, `UISliderBase.cs:31-35`): the slider lock
    /// and the event-driven powers-UI hover latches reset on both arms. The
    /// DrawSelf-driven latches (`GroupOptionButton._soundedHover`,
    /// `UIVerticalSlider._alreadyHovered`) survive — A08-0221.
    #[test]
    fn the_toggle_menu_clears_the_slider_lock_and_hover_latches() {
        let mut app = journey_app();
        app.journey.slider_lock = true;
        app.journey.hovered_button = 3;
        app.journey.slider_hovered = true;
        app.journey.hovered_slider_label = 1;
        app.journey.confirm_hovered = true;
        app.journey.hovered_difficulty_icon = 2;
        app.journey.hovered_filter = 4;
        app.journey.search_button_hovered = true;
        app.journey.search_cancel_hovered = true;
        app.journey.scroll_hover = true;
        app.journey_toggle_menu();
        assert!(!app.journey.enabled);
        assert!(!app.journey.slider_lock, "UISliderBase.EscapeElements");
        assert_eq!(app.journey.hovered_button, 3, "DrawSelf latch survives (A08-0221)");
        assert!(app.journey.slider_hovered, "DrawSelf latch survives (A08-0221)");
        assert!(app.journey.scroll_hover, "UIScrollbar latch survives (A08-0221)");
        assert_eq!(app.journey.hovered_slider_label, -1);
        assert!(!app.journey.confirm_hovered);
        assert_eq!(app.journey.hovered_difficulty_icon, -1);
        assert_eq!(app.journey.hovered_filter, -1);
        assert!(!app.journey.search_button_hovered);
        assert!(!app.journey.search_cancel_hovered);
        // The open arm repeats the reset.
        app.journey.slider_lock = true;
        app.journey.hovered_slider_label = 2;
        app.journey_toggle_menu();
        assert!(app.journey.enabled);
        assert!(!app.journey.slider_lock);
        assert_eq!(app.journey.hovered_button, 3);
        assert!(app.journey.slider_hovered);
        assert!(app.journey.scroll_hover);
        assert_eq!(app.journey.hovered_slider_label, -1);
    }

    /// c0172 — `ToggleMenu`'s open arm clears the tile-entity anchor
    /// (`CreativeUI.cs:208` `Main.LocalPlayer.tileEntityAnchor.Clear()`).
    #[test]
    fn the_toggle_open_arm_clears_the_tile_entity_anchor() {
        let mut app = journey_app();
        app.journey.enabled = false;
        app.net_te_anchors.insert(app.local_id as u8, (7, 10, 20));
        assert!(!app.journey_available(), "the in-use anchor blocks the menu");
        app.journey_toggle_menu();
        assert!(app.journey.enabled);
        assert!(
            !app.net_te_anchors.contains_key(&(app.local_id as u8)),
            "tileEntityAnchor.Clear clears the local anchor entry"
        );
        assert!(app.journey_available(), "the menu is unblocked after the clear");
    }

    /// c0173 — `UITextBox._frameCount++` runs only in `DrawSelf` while
    /// `ShowInputTicker` is on (`UITextBox.cs:88-99`), i.e. only while the
    /// search bar is drawn on the unblocked duplication page
    /// (`UISearchBar.cs:169-172`, `CreativeUI.cs:98-117`).
    #[test]
    fn the_search_caret_advances_only_while_the_bar_is_drawn() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.journey.search_writing = true;
        app.journey_tick();
        assert_eq!(app.journey.caret_frames, 1, "the drawn bar advances");
        // Blocked: the powers UI is not drawn (`CreativeUI.cs:102`).
        app.talk_npc = Some(0);
        app.journey_tick();
        assert_eq!(app.journey.caret_frames, 1, "blocked: the bar is not drawn");
        app.talk_npc = None;
        // Another page does not mount the search bar.
        app.journey.category = j::CATEGORY_TIME;
        app.journey_tick();
        assert_eq!(app.journey.caret_frames, 1, "off-page: the bar is not drawn");
        // Back on the unblocked duplication page the caret advances again.
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.journey_tick();
        assert_eq!(app.journey.caret_frames, 2);
    }

    /// c0174 — `UIVerticalSlider.DrawSelf`: the press frame only plays the bar
    /// hover-enter tick (`:123-130`) and arms `CurrentLockedSlider` at the end
    /// of the frame (`:71-74`); the first locked frame writes and sounds once
    /// (`:57-64`: `if (!_soundedUsage) SoundEngine.PlaySound(12); _soundedUsage
    /// = true;`), the held frames are silent; release clears both latches
    /// (`:42-45`, `:66-69`). A bar already hovered re-arms the lock at frame
    /// end (`flag`, `:71-74`), so the next press finds it locked and slides on
    /// the press frame.
    #[test]
    fn the_slider_drag_start_ticks_once() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_TIME;
        app.journey.time_sub = 1;
        let l = lay(&app);
        let bar = j::time_slider_bar(j::time_slider_panel(&l));
        let hit = j::slider_hit_rect(bar);
        app.mouse_pos = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.25);
        app.mine_down = true;
        let before = app.audio.played_count();
        app.journey_tick();
        assert!(app.journey.slider_lock, "the press arms the lock at frame end");
        assert_eq!(app.audio.played_count() - before, 1, "press frame: hover-enter tick only");
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "first locked frame: usage tick once");
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "the held drag is silent");
        // Release drops the lock + usage latch (`:42-45`, `:66-69`); the bar is
        // still hovered, so the aim latch re-arms `CurrentLockedSlider` at the
        // end of that hover frame (`:71-74`). The next press then already finds
        // the slider locked (`:57`) and sounds the usage tick on the press
        // frame; the following held frame is silent.
        app.mine_down = false;
        app.journey_tick();
        assert!(!app.journey.slider_sounded_usage, "release clears the usage latch");
        assert!(app.journey.slider_lock, "a hovered bar re-arms the lock at frame end (:71-74)");
        app.mine_down = true;
        let before = app.audio.played_count();
        app.journey_tick();
        assert!(app.journey.slider_lock, "the new press keeps the lock");
        assert_eq!(app.audio.played_count() - before, 1, "already-hovered bar: usage tick on the press frame");
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "held frame after the re-armed press is silent");
    }

    /// c0175 — `ItemSlot.LeftClick` returns on the press edge while
    /// `itemAnimation != 0 || itemTime != 0` (`ItemSlot.cs:894-898`);
    /// `RightClick` returns while `itemAnimation > 0` (`:1622-1625`), for the
    /// context-30 sacrifice slot too (`UIItemSlot.cs:24-31`).
    #[test]
    fn the_context_30_slot_clicks_honour_the_busy_gates() {
        for (swing, item_time) in [(0.5_f32, 0.0_f32), (0.0, 0.2)] {
            let mut app = journey_app();
            app.journey.category = j::CATEGORY_RESEARCH;
            app.journey.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 5, prefix: 0 };
            let l = lay(&app);
            app.mouse_pos = centre(l.slot);
            app.swing = swing;
            app.item_time = item_time;
            app.ui_left_press = true;
            let consumed = app.handle_journey_clicks();
            if swing > 0.0 {
                // `IgnoreMouseInterface` (`UserInterface.cs:200-206`): the
                // whole powers UI ignores the press while an item is swinging.
                assert!(!consumed, "swing: the powers UI ignores the press");
                assert!(app.ui_left_press, "the press stays unconsumed");
            } else {
                assert!(consumed, "itemTime alone: the slot busy gate consumes the press");
            }
            assert_eq!(
                app.mouse_item.count, 0,
                "left swap refused: swing={swing} item_time={item_time}"
            );
            assert_eq!(app.journey.sacrifice.count, 5);
        }
        // Right click: itemAnimation (swing) refuses the pickup.
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_RESEARCH;
        app.journey.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 5, prefix: 0 };
        let l = lay(&app);
        app.mouse_pos = centre(l.slot);
        app.swing = 0.5;
        app.ui_right_press = true;
        app.place_down = true;
        assert!(!app.handle_journey_clicks(), "IgnoreMouseInterface: the swing ignores the click");
        assert_eq!(app.mouse_item.count, 0, "right pickup refused while swinging");
        assert_eq!(app.journey.sacrifice.count, 5);
        // itemTime alone does not gate RightClick (`:1622` reads itemAnimation only).
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_RESEARCH;
        app.journey.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 5, prefix: 0 };
        let l = lay(&app);
        app.mouse_pos = centre(l.slot);
        app.item_time = 0.2;
        app.ui_right_press = true;
        app.place_down = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.mouse_item.count, 1, "the right pickup still takes one");
        assert_eq!(app.journey.sacrifice.count, 4);
    }

    /// c0177 — `CreativeUI.Update` (`CreativeUI.cs:84-90`) runs `_powersUI.Update`
    /// while `Enabled && Main.playerInventory` regardless of `Blocked`, which
    /// gates only `Draw` (`:102`): click and wheel routing keep working while
    /// blocked (`UserInterface.cs:206-226`). The toggle button is draw-hit-tested
    /// (`:102-112`), so it still refuses while blocked.
    #[test]
    fn the_menu_keeps_clicking_and_wheeling_while_blocked() {
        let mut app = journey_app();
        app.talk_npc = Some(0); // `Blocked` (`CreativeUI.cs:51-54`)
        assert!(!app.journey_available());
        let l = lay(&app);
        // A main-strip category button click is routed while blocked.
        app.mouse_pos = centre(j::strip_button(l.main_strip, 1)); // research
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.journey.category, j::CATEGORY_RESEARCH);
        assert!(!app.ui_left_press);
        // The toggle button is drawn only while `!Blocked` (`:102-112`).
        app.mouse_pos = centre(l.toggle);
        app.ui_left_press = true;
        assert!(!app.handle_journey_clicks(), "the blocked toggle does not take the press");
        assert!(app.ui_left_press);
        // The duplication list wheel routes while blocked too.
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        for k in 0..200u16 {
            app.research.register_sacrifice(k + 1, 1);
        }
        app.talk_npc = Some(0);
        assert!(!app.journey_available());
        let l = lay(&app);
        app.mouse_pos = centre(l.list);
        assert!(app.journey_wheel(-3));
        assert_eq!(app.journey.scroll, 360.0);
    }

    /// c1938-c1943 — `UserInterface.Update` (`UserInterface.cs:200-206`):
    /// `PlayerInput.IgnoreMouseInterface` nulls `uIElement` and masks the mouse
    /// buttons, so no powers-UI element reacts while an item is in use. The
    /// toggle's own arm is covered by the toggle test.
    #[test]
    fn the_powers_ui_ignores_the_pointer_while_an_item_is_in_use() {
        let mut app = journey_app();
        let l = lay(&app);
        app.swing = 1.0; // UsingOrReusingItem
        app.mouse_pos = centre(j::strip_button(l.main_strip, 1)); // research
        app.ui_left_press = true;
        assert!(!app.handle_journey_clicks(), "the strip press is not consumed");
        assert!(app.ui_left_press);
        assert_eq!(app.journey.category, j::CATEGORY_NONE, "the category did not change");
        // The research confirm is ignored too.
        app.journey.category = j::CATEGORY_RESEARCH;
        app.journey.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 5, prefix: 0 };
        app.mouse_pos = centre(l.confirm);
        app.ui_left_press = true;
        assert!(!app.handle_journey_clicks());
        assert_eq!(app.journey.sacrifice.count, 5, "the confirm did not run");
        // `!Main.gamePaused` is the other half of `IgnoreMouseInterface`:
        // paused restores click routing.
        app.game_paused = true;
        assert!(app.handle_journey_clicks());
    }

    /// c1920-c1923 — `Player.ToggleCreativeMenu` (`Player.cs:5095-5098`) calls
    /// `IngameUIWindows.CloseAll(flag)` before `OpenInventory`/`ToggleMenu`:
    /// blocked with the inventory open, the talk NPC/chat close with sound 11
    /// (two closes: talk + inventory) and the menu ends enabled and unblocked;
    /// blocked with the inventory closed, CloseAll is quiet and OpenInventory
    /// plays sound 10.
    #[test]
    fn the_c_key_closes_blocked_windows_before_toggling() {
        let mut app = journey_app();
        app.talk_npc = Some(0);
        app.npc_chat_text = "hello".into();
        let before = app.audio.played_count();
        app.toggle_creative_menu_key();
        assert_eq!(app.audio.played_count() - before, 3, "11 + 11 + 12");
        assert_eq!(app.talk_npc, None, "SetTalkNPC(-1)");
        assert!(app.npc_chat_text.is_empty(), "npcChatText = \"\"");
        assert!(app.journey.enabled, "CloseMenu then ToggleMenu re-opens");
        assert!(app.journey_available(), "unblocked after CloseAll");
        // Inventory closed: `CloseAll(quiet: true)` is silent, OpenInventory
        // plays sound 10, then ToggleMenu 12.
        let mut app = journey_app();
        app.inventory_open = false;
        let before = app.audio.played_count();
        app.toggle_creative_menu_key();
        assert_eq!(app.audio.played_count() - before, 2, "10 + 12");
        assert!(app.inventory_open);
        assert!(app.journey.enabled);
    }

    /// c1924/c1925 — the `Main.CreativeMenuMouseOver` latch is written only
    /// while `DrawToggleButton` runs (`CreativeUI.cs:98-112,152-171`): blocked
    /// and closed-inventory frames keep it, so returning to the still-hovered
    /// toggle plays no extra `Menu_Tick`.
    #[test]
    fn the_toggle_hover_latch_survives_blocked_and_closed_frames() {
        let mut app = journey_app();
        let l = lay(&app);
        app.mouse_pos = centre(l.toggle);
        app.journey_tick();
        assert!(app.journey.toggle_hovered, "the hovered toggle latches");
        app.talk_npc = Some(0);
        app.journey_tick();
        assert!(app.journey.toggle_hovered, "Blocked keeps the latch");
        let before = app.audio.played_count();
        app.talk_npc = None;
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "no Menu_Tick on unblock");
        app.inventory_open = false;
        app.journey_tick();
        assert!(app.journey.toggle_hovered, "closed inventory keeps the latch");
        app.inventory_open = true;
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "no Menu_Tick on reopen");
    }

    /// A08-0010 — `ItemSlot.RightClick` refuses context 34
    /// (`ItemSlot.cs:1632-1635`) and `Main.mouseRightRelease` is a one-frame
    /// edge (`Main.cs:64169-64176`): right-clicking a partial (context 34)
    /// cell must consume `ui_right_press`, so a later hover over a fully
    /// researched (context 29) cell with the button already up cannot run the
    /// pickup loop.
    #[test]
    fn a08_0010_partial_cell_right_click_consumes_the_press_edge() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.research.register_sacrifice(8, 100); // Torch, fully (context 29)
        app.research.register_sacrifice(2, 5); // Dirt, partial (context 34)
        let l = lay(&app);
        let items = j::grid_items(&app.research, &app.journey.filters, "", None, 3);
        assert_eq!(items, vec![8, 2]);
        // Right-click the partial cell: refused, but the edge is consumed.
        app.mouse_pos = centre(j::grid_cell(l.list, 0.0, 1));
        app.ui_right_press = true;
        app.place_down = true;
        assert!(app.handle_journey_clicks());
        assert!(!app.ui_right_press, "the context-34 refusal consumes the edge");
        // Button released, pointer moves onto the full cell: no phantom pickup.
        app.place_down = false;
        let before = app.audio.played_count();
        app.mouse_pos = centre(j::grid_cell(l.list, 0.0, 0));
        assert!(!app.handle_journey_clicks());
        assert_eq!(app.mouse_item.count, 0, "no phantom pickup on hover");
        assert_eq!(app.stack_split, 0, "no stack_split armed");
        assert_eq!(app.audio.played_count(), before, "no sound 12");
    }

    /// A08-0010 — the paused `itemAnimation > 0` refusals
    /// (`ItemSlot.cs:1622-1625`) on the context-29 grid cell and the
    /// context-30 sacrifice slot consume `ui_right_press` too: once the swing
    /// ends with the button already up, the pickup does not fire.
    #[test]
    fn a08_0010_swing_refusal_consumes_the_press_edge() {
        // Context 29 grid cell.
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.research.register_sacrifice(8, 100);
        let l = lay(&app);
        app.mouse_pos = centre(j::grid_cell(l.list, 0.0, 0));
        app.swing = 0.5;
        app.game_paused = true; // `IgnoreMouseInterface` lifts while paused
        app.ui_right_press = true;
        app.place_down = true;
        assert!(app.handle_journey_clicks());
        assert!(!app.ui_right_press, "the swing refusal consumes the edge");
        assert_eq!(app.mouse_item.count, 0);
        app.swing = 0.0;
        app.place_down = false;
        assert!(!app.handle_journey_clicks());
        assert_eq!(app.mouse_item.count, 0, "no stale pickup after the swing");
        // Context 30 sacrifice slot.
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_RESEARCH;
        app.journey.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 5, prefix: 0 };
        let l = lay(&app);
        app.mouse_pos = centre(l.slot);
        app.swing = 0.5;
        app.game_paused = true;
        app.ui_right_press = true;
        app.place_down = true;
        assert!(app.handle_journey_clicks());
        assert!(!app.ui_right_press, "the slot swing refusal consumes the edge");
        assert_eq!(app.journey.sacrifice.count, 5);
        app.swing = 0.0;
        app.place_down = false;
        assert!(!app.handle_journey_clicks());
        assert_eq!(app.mouse_item.count, 0, "the slot does not drain after the swing");
        assert_eq!(app.journey.sacrifice.count, 5);
    }

    /// A08-0011 — a client's Journey powers UI sends the NetCreativePowers
    /// module-6 request instead of mutating local state
    /// (`SendToServerOrLoopback`, `NetManager.cs:115-120`); the host applies
    /// it (`host_module`) and broadcasts the shared frame back, which lands
    /// on the client through `client_module`.
    #[test]
    fn a08_0011_client_ui_sends_the_creative_powers_module_request() {
        let server = crate::net::Server::start(0, String::new()).expect("server");
        let addr = server.addr().to_string();
        let raw_client = crate::net::Client::connect(&addr).expect("connect");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "client connected");
        let id = server.slot_ids()[0];
        server.set_state(id, crate::net::slot_state::IN_WORLD);
        let mut client_app = journey_app();
        client_app.net = crate::app::NetRole::Client(raw_client);
        client_app.local_id = id;
        client_app.creative_powers.set_my_player(id as u8);
        let mut host = flow_app(None, vec![], vec![]);
        host.remote_players.insert(
            id,
            crate::net::PlayerNet { id, ..Default::default() },
        );
        let next_c2s_power = |server: &crate::net::Server| -> Vec<u8> {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                assert!(!left.is_zero(), "no module-6 frame arrived");
                match server.events.recv_timeout(left) {
                    Ok(crate::net::ServerEvent::Frame {
                        id: from,
                        msg: crate::net::C2s::NetModule { module, body },
                    }) if module == module_id::CREATIVE_POWERS => {
                        assert_eq!(from, id);
                        return body;
                    }
                    Ok(_) => {}
                    Err(_) => panic!("no module-6 frame arrived"),
                }
            }
        };
        let next_s2c_power = |app: &crate::app::App| -> Vec<u8> {
            let crate::app::NetRole::Client(client) = &app.net else {
                panic!("client role");
            };
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                assert!(!left.is_zero(), "no broadcast arrived");
                match client.events.recv_timeout(left) {
                    Ok(crate::net::ClientEvent::Frame(crate::net::S2c::NetModule {
                        module,
                        body,
                    })) if module == module_id::CREATIVE_POWERS => {
                        return body;
                    }
                    Ok(_) => {}
                    Err(_) => panic!("no broadcast arrived"),
                }
            }
        };
        // Shared toggle: the FreezeTime click sends `[0][0][1]`, local state untouched.
        client_app.journey.category = j::CATEGORY_TIME;
        let l = lay(&client_app);
        let strip = j::time_strip(&l);
        client_app.mouse_pos = centre(j::strip_button(strip, 0));
        client_app.ui_left_press = true;
        assert!(client_app.handle_journey_clicks());
        assert!(!client_app.creative_powers.toggle(PowerId::FreezeTime), "client waits for the host");
        let body = next_c2s_power(&server);
        assert_eq!(body, vec![0, 0, 1], "FreezeTime RequestUse `[u16][!Enabled]`");
        host.host_module(&server, id, module_id::CREATIVE_POWERS, &body);
        assert!(host.creative_powers.toggle(PowerId::FreezeTime));
        let body = next_s2c_power(&client_app);
        assert_eq!(body, vec![0, 0, 1]);
        client_app.client_module(module_id::CREATIVE_POWERS, &body);
        assert!(client_app.creative_powers.toggle(PowerId::FreezeTime), "the broadcast lands on the client");
        // Shared slider: the x24 label sends `[8][0][f32 1.0]`; the rate lands on the broadcast.
        client_app.journey.time_sub = 1;
        let panel = j::time_slider_panel(&l);
        let w = crate::ui::text::ui_font_width(&client_app.lookups, "x24", 1.0).unwrap_or(8.0 * 3.0);
        let h = crate::ui::text::ui_font_height(&client_app.lookups, 1.0).unwrap_or(8.0);
        let rects = j::time_label_rects(panel, [[w, h]; 3]);
        client_app.mouse_pos = centre(rects[0]);
        client_app.ui_left_press = true;
        assert!(client_app.handle_journey_clicks());
        assert_eq!(
            client_app.creative_powers.slider(PowerId::TimeRate),
            1.0,
            "client slider unchanged before the echo"
        );
        let body = next_c2s_power(&server);
        let mut want = vec![8u8, 0];
        want.extend_from_slice(&1.0f32.to_le_bytes());
        assert_eq!(body, want, "TimeRate PushChange `[u16][f32 cache]`");
        host.host_module(&server, id, module_id::CREATIVE_POWERS, &body);
        assert_eq!(host.creative_powers.slider(PowerId::TimeRate), 24.0, "host applies the rate");
        let body = next_s2c_power(&client_app);
        assert_eq!(body, want);
        client_app.client_module(module_id::CREATIVE_POWERS, &body);
        assert_eq!(client_app.creative_powers.slider(PowerId::TimeRate), 24.0, "client applies the broadcast");
    }

    /// A08-0056 — `Player.GetItem` plays the pickup chime once per fill site
    /// (`Player.cs:39881`/`:39949`) before the merge; the DoCoins cascade
    /// (`Player.cs:39641-39649`) is silent. A copper stack at 99 merging to
    /// 100 converts into a silver coin that merges into a neighbouring silver
    /// stack: two slots change, one fill site, one chime and one case-38 draw
    /// pair (`Next(5)`, `Next(-40, 41)`).
    #[test]
    fn a08_0056_coin_cascade_plays_one_pickup_chime() {
        let mut app = journey_app();
        app.inventory = [EMPTY_SLOT; crate::item::INV];
        app.equip.coins = [EMPTY_SLOT; crate::inv::COINS];
        app.equip.ammo = [EMPTY_SLOT; crate::inv::AMMO];
        let copper_max = crate::registry::max_stack(71);
        assert_eq!(copper_max, 100, "copper coins stack to 100");
        app.inventory[0] = ItemSlot {
            kind: 71,
            name: crate::registry::name(71),
            count: 99,
            prefix: 0,
        };
        app.inventory[1] = ItemSlot {
            kind: 72,
            name: crate::registry::name(72),
            count: 1,
            prefix: 0,
        };
        let mut witness = app.rngs.global().clone();
        let _ = witness.next_range(0, 5);
        let _ = witness.next_range(-40, 41);
        let before = app.audio.played_count();
        let left = app.fill_pickup_cues(71, 0, 1);
        assert_eq!(left, 0, "the single coin fit");
        assert_eq!(app.audio.played_count() - before, 1, "one fill site, one chime");
        assert_eq!(app.rngs.global().peek(), witness.peek(), "one case-38 draw pair");
        assert_eq!(app.inventory[0].kind, 0, "DoCoins converted then aired the copper slot");
        assert_eq!(app.inventory[1].kind, 72);
        assert_eq!(app.inventory[1].count, 2, "DoCoins merged into the silver stack");
    }

    /// A08-0057 — `UserInterface.Update` (`UserInterface.cs:200-206`) returns
    /// no hovered element while `PlayerInput.IgnoreMouseInterface` holds: the
    /// GroupOptionButton draw latch clears silently, while the event-hook
    /// labels fire one leave-edge tick and then one re-enter tick.
    #[test]
    fn a08_0057_hover_is_suppressed_while_an_item_is_in_use() {
        let mut app = journey_app();
        let l = lay(&app);
        app.mouse_pos = centre(j::strip_button(l.main_strip, 1));
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "strip button enter ticks");
        assert_eq!(app.journey.hovered_button, 1);
        app.swing = 1.0; // UsingOrReusingItem
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "GroupOptionButton MouseOut is silent");
        assert_eq!(app.journey.hovered_button, -1);
        app.swing = 0.0;
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "re-enter ticks after the swing");
        assert_eq!(app.journey.hovered_button, 1);

        // Slider label: Button_OnMouseOut tick on entering Ignore, then re-enter.
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_TIME;
        app.journey.time_sub = 1;
        let l = lay(&app);
        let labels = ["x24", "x12", "x1"];
        let sizes: [[f32; 2]; 3] = std::array::from_fn(|i| {
            [
                crate::ui::text::ui_font_width(&app.lookups, labels[i], 1.0)
                    .unwrap_or(8.0 * labels[i].len() as f32),
                crate::ui::text::ui_font_height(&app.lookups, 1.0).unwrap_or(8.0),
            ]
        });
        let rects = j::time_label_rects(j::time_slider_panel(&l), sizes);
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        let before = app.audio.played_count();
        app.mouse_pos = centre(rects[0]);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "label enter ticks once");
        app.swing = 1.0;
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "leave-edge tick on entering Ignore");
        assert_eq!(app.journey.hovered_slider_label, -1);
        app.swing = 0.0;
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "re-enter tick after the swing");

        // Confirm panel: FadedMouseOut is silent.
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_RESEARCH;
        let l = lay(&app);
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.journey_tick();
        let before = app.audio.played_count();
        app.mouse_pos = centre(l.confirm);
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "confirm enter ticks");
        app.swing = 1.0;
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "confirm leave is silent");
        assert!(!app.journey.confirm_hovered);
    }

    /// A08-0058 — the research sacrifice slot (context 30) is in
    /// `canShareAt` (`ItemSlot.cs:405`): Alt+hover with the chat open lights
    /// cursor 2 (`:583-586`) and the left press appends the stack's tag
    /// (`OverrideLeftClick`, `:709-715`) instead of swapping the slot.
    #[test]
    fn a08_0058_research_sacrifice_slot_shares_to_chat_on_alt_click() {
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_RESEARCH;
        app.journey.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 5, prefix: 0 };
        let l = lay(&app);
        app.mouse_pos = centre(l.slot);
        app.chat.open = true;
        app.chat.text.clear();
        app.keys.insert(winit::keyboard::KeyCode::AltLeft);
        app.handle_chest_clicks();
        assert_eq!(
            app.cursor_override,
            crate::app::clicks::CURSOR_CHAT,
            "context 30 lights the chat-share cursor"
        );
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks(), "the share consumes the press");
        assert!(!app.ui_left_press);
        assert_eq!(app.journey.sacrifice.kind, 8, "slot untouched");
        assert_eq!(app.journey.sacrifice.count, 5);
        assert_eq!(app.mouse_item.count, 0, "nothing swapped onto the cursor");
        assert_eq!(app.chat.text, "[i/s5:8]", "the stack's tag was appended");
    }

    /// A08-0221 — `GroupOptionButton._soundedHover` and
    /// `UIVerticalSlider._alreadyHovered` persist while the powers UI is not
    /// drawn: toggling the menu closed and open over the same control plays no
    /// second hover tick.
    #[test]
    fn a08_0221_toggle_keeps_draw_hover_latches() {
        let mut app = journey_app();
        let l = lay(&app);
        app.mouse_pos = centre(j::strip_button(l.main_strip, 1));
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 1, "strip button enter ticks");
        assert_eq!(app.journey.hovered_button, 1);
        app.journey_toggle_menu();
        assert!(!app.journey.enabled);
        assert_eq!(app.journey.hovered_button, 1, "DrawSelf latch survives the close");
        app.journey_toggle_menu();
        assert!(app.journey.enabled);
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "no Menu_Tick on reopen over the same button");

        let mut app = journey_app();
        app.journey.category = j::CATEGORY_TIME;
        app.journey.time_sub = 1;
        let l = lay(&app);
        let bar = j::time_slider_bar(j::time_slider_panel(&l));
        let hit = j::slider_hit_rect(bar);
        app.mouse_pos = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.5);
        app.journey_tick();
        assert!(app.journey.slider_hovered, "bar enter latches");
        app.journey_toggle_menu();
        assert!(app.journey.slider_hovered, "slider latch survives the close");
        app.journey_toggle_menu();
        let before = app.audio.played_count();
        app.journey_tick();
        assert_eq!(app.audio.played_count() - before, 0, "no hover tick on reopen over the same bar");
    }

    /// A08-0222 — `Player.ToggleCreativeMenu` (`Player.cs:5090-5093`) tests
    /// `!Main.CreativeMenu.Blocked`: a visible crafting panel unblocks before
    /// the tile-entity-anchor arm (`CreativeUI.cs:55-61`), so the C key
    /// toggles directly even with an in-use anchor.
    #[test]
    fn a08_0222_c_key_direct_toggle_with_visible_crafting_and_anchor() {
        let mut app = journey_app();
        app.crafting_open = true;
        app.net_te_anchors.insert(app.local_id as u8, (7, 10, 20));
        assert!(app.journey_available(), "visible crafting unblocks before the anchor arm");
        let before = app.audio.played_count();
        app.toggle_creative_menu_key();
        assert!(!app.journey.enabled, "the direct arm closes the menu");
        assert!(app.crafting_open, "the direct arm does not CloseAll");
        assert_eq!(app.audio.played_count() - before, 1, "only ToggleMenu's sound 12");
        assert!(
            app.net_te_anchors.contains_key(&(app.local_id as u8)),
            "the direct arm leaves the anchor alone"
        );
    }

    /// AUDIT-5 C0191 — the Journey UIState buttons fire on `OnLeftClick` /
    /// `OnRightClick` (release, inside `lastDown`): pressing then dragging off
    /// cancels, and mouse-down alone never dispatches. Covers the sacrifice
    /// confirm, the search box/magnifier/cancel, the box right-click and a
    /// filter tab (`UserInterface.cs:234-259`, `UIElement.cs:444-449`).
    #[test]
    fn a5_c0191_journey_uistate_buttons_dispatch_on_release_only() {
        // Confirm: press, drag off, release outside -> no sacrifice.
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_RESEARCH;
        app.research.register_sacrifice(8, 90);
        app.journey.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 25, prefix: 0 };
        let l = lay(&app);
        app.mouse_pos = centre(l.confirm);
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        app.ui_left_press = false;
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.ui_left_release = true;
        assert!(!app.handle_journey_clicks(), "release outside the element is not a click");
        app.ui_left_release = false;
        assert_eq!(app.research.sacrificed(8), 90, "drag-off cancelled the confirm");

        // Search box left toggle: drag-off cancels.
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        let l = lay(&app);
        app.mouse_pos = centre(j::search_box_rect(&l));
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert!(!app.journey.search_writing, "mouse-down does not toggle");
        app.ui_left_press = false;
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.ui_left_release = true;
        assert!(!app.handle_journey_clicks());
        app.ui_left_release = false;
        assert!(!app.journey.search_writing, "drag-off cancelled the search focus");

        // Search box right click: release dispatches, drag-off cancels.
        app.journey.search = "torch".into();
        app.journey.search_writing = false;
        app.mouse_pos = centre(j::search_box_rect(&l));
        app.ui_right_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.journey.search, "torch", "right click clears on release only");
        app.ui_right_press = false;
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.ui_right_release = true;
        assert!(!app.handle_journey_clicks());
        app.ui_right_release = false;
        assert!(!app.journey.search_writing, "drag-off cancelled SearchBox_OnRightClick");
        app.mouse_pos = centre(j::search_box_rect(&l));
        app.ui_right_press = true;
        assert!(app.handle_journey_clicks());
        app.ui_right_press = false;
        app.mouse_pos = centre(j::search_box_rect(&l));
        app.ui_right_release = true;
        assert!(app.handle_journey_clicks());
        app.ui_right_release = false;
        assert!(app.journey.search.is_empty());
        assert!(app.journey.search_writing);

        // Filter tab: fills on release, not on press; drag-off cancels.
        let mut app = journey_app();
        app.journey.category = j::CATEGORY_DUPLICATION;
        app.research.register_sacrifice(8, 100);
        let l = lay(&app);
        let tab = centre(crate::ui::crafting::filter_button_rect(l.filter_strip, 2));
        let before = app.journey.filters;
        app.mouse_pos = tab;
        app.ui_left_press = true;
        assert!(app.handle_journey_clicks());
        assert_eq!(app.journey.filters, before, "no filter change on mouse-down");
        app.ui_left_press = false;
        app.ui_left_release = true;
        assert!(app.handle_journey_clicks());
        app.ui_left_release = false;
        assert_ne!(app.journey.filters, before, "release clicks the tab");
    }

    /// AUDIT-5 C0192 — the duplication click handler must not build the grid
    /// snapshot on idle frames (no left/right button): the early return sits
    /// before `grid_items_world`.
    #[test]
    fn a5_c0192_duplication_clicks_defers_grid_build_until_a_button() {
        let src = include_str!("journey_clicks.rs");
        let start = src.find("fn journey_duplication_clicks").expect("handler");
        let rest = &src[start..];
        let end = rest[1..]
            .find("\n    fn ")
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        let body = &rest[..end];
        let early = body.find("if !left && !right").expect("idle early return");
        let grid = body.find("grid_items_world").expect("grid build");
        assert!(early < grid, "idle frames return before building the grid");
    }

    /// AUDIT-5 C0193 — `IngameUIWindows.CloseAll` -> `IngameFancyUI.Close`
    /// closes whichever fancy overlay is active (achievements, debug lists,
    /// emote wheel); pressing C must not leave them suppressing the HUD.
    #[test]
    fn a5_c0193_c_key_closes_all_fancy_overlays() {
        // Achievements overlay, inventory closed -> quiet CloseAll (no sound 11),
        // OpenInventory (10), ToggleMenu (12).
        let mut app = journey_app();
        app.inventory_open = false;
        app.achievements_open = true;
        app.achievements_categories = [false; 4];
        app.achievements_scroll = 99.0;
        let before = app.audio.played_count();
        app.toggle_creative_menu_key();
        assert!(!app.achievements_open, "achievements closed");
        assert_eq!(app.achievements_categories, [true; 4], "categories reset");
        assert_eq!(app.achievements_scroll, 0.0);
        assert!(app.inventory_open && app.journey.enabled);
        assert_eq!(app.audio.played_count() - before, 2, "quiet close: 10 + 12");

        // Debug commands overlay.
        let mut app = journey_app();
        app.inventory_open = false;
        app.debug_commands_open = true;
        app.debug_commands_search = "give".into();
        app.toggle_creative_menu_key();
        assert!(!app.debug_commands_open);
        assert!(app.debug_commands_search.is_empty());
        assert!(app.journey.enabled);

        // Debug loadouts overlay.
        let mut app = journey_app();
        app.inventory_open = false;
        app.debug_loadouts_open = true;
        app.debug_loadouts_search = "load".into();
        app.toggle_creative_menu_key();
        assert!(!app.debug_loadouts_open);
        assert!(app.debug_loadouts_search.is_empty());
        assert!(app.journey.enabled);

        // Emote wheel.
        let mut app = journey_app();
        app.inventory_open = false;
        app.emotes.menu_open = true;
        app.emotes_click_left = Some(crate::ui::emotes::WheelClick::Back);
        app.toggle_creative_menu_key();
        assert!(!app.emotes.menu_open, "emote wheel closed");
        assert_eq!(app.emotes_click_left, None);
        assert!(app.journey.enabled);

        // Non-quiet CloseAll (inventory open but blocked by a talk NPC):
        // the overlay close contributes its sound 11.
        let mut app = journey_app();
        app.talk_npc = Some(0);
        app.achievements_open = true;
        app.toggle_creative_menu_key();
        assert!(!app.achievements_open);
        assert!(app.journey.enabled);
    }
}

#[cfg(test)]
mod a08_0165_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::ui::char_creation::NewPlayerDraft;

    /// A08-0165 — `Player.ToggleCreativeMenu`'s else arm
    /// (`Player.cs:5091-5105`) runs `IngameUIWindows.CloseAll` →
    /// `IngameFancyUI.Close` → `SetState(null)` → `Deactivate`:
    /// the bestiary search's writing latch ends and the theme border returns.
    #[test]
    fn a08_0165_creative_menu_close_all_deactivates_the_bestiary_search() {
        let mut app = flow_app(None, vec![], vec![]);
        app.session_draft = Some(NewPlayerDraft { difficulty: 3, ..Default::default() });
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.bestiary_open = true;
        assert!(app.bestiary_ui.search.search_area_click(false));
        assert!(app.bestiary_ui.search.bar.is_writing_text);
        app.toggle_creative_menu_key();
        assert!(!app.bestiary_open, "CloseAll closed the bestiary");
        assert!(
            !app.bestiary_ui.search.bar.is_writing_text,
            "OnDeactivate ended the writing latch"
        );
        assert_eq!(
            app.bestiary_ui.search.border_color,
            crate::ui::search_bar::search_box_color(crate::ui::search_bar::SearchTheme::Blue),
            "OnEndTakingInput restored the theme border"
        );
    }
}
