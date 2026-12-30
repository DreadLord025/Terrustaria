//! The in-world branch of the frame orchestrator — `DoUpdateInWorld`'s
//! port (S1-B-8 phase 2): one fn per world phase, in the C#'s order
//! (`Main.cs:18024-18102`), plus the draw-half pre-snapshot spine. The
//! `phase("…")` trace calls stay at their exact sites so the S1-B-1 and
//! S1-B-3 gate pins keep detecting a reordering.

use glam::Vec2;

use crate::app::App;
use crate::audio;
use crate::player;
use crate::ui;
use tr_core::TILE_PX;
use crate::world_sim::clock::advance_time_with_events;

impl App {
    /// The pre-gate interface cluster (`Main.cs:17433`/`:64177-64188` + the
    /// minimap/bestiary/chest/crafting/inventory handlers and the hotbar
    /// scales): the UI stays live while paused, so it runs before the
    /// pause gate. The statements are the branch's own, in order.
    fn in_world_click_cluster(&mut self) {
    // The emote button's hover tick (`Main.cs:43540`) also runs on the frame
    // its own click closes the inventory (`IngameFancyUI.OpenUIState` inside
    // `DrawEmoteBubblesButton`), so the latch block below reads the frame-ENTRY
    // `playerInventory`, the state the C# draw call saw.
    let inventory_was_open = self.inventory_open;
    // Frame-ENTRY fullscreen-map state: `Main.Draw`'s `if (mapFullscreen)`
    // branch (`Main.cs:63852-63886`) returns before `DrawInterface` — even on
    // the frame the close button clears `mapFullscreen` (`:56033`), so the
    // interface handlers never run on that closing frame (c1817).
    let map_was_open = self.map.as_ref().is_some_and(|m| m.open);
    // `Main.Draw`'s stack-split accelerator (`Main.cs:63466-63511`),
    // ticked before the interface handlers read the state. Above the
    // `!hideUI` block (`:64039`) and the `mapFullscreen` branch, so not gated.
    self.tick_stack_split();
    // `MinimapFrame.Update` runs before the inventory's click handling
    // (`MinimapFrameManager.cs:45`, `Main.cs:41037`'s `ItemSlot.Handle`);
    // it is `DrawInterface_16_MapOrMinimap`, skipped with the fullscreen map
    // (`:63886`) and by `!hideUI` (`:64039`).
    if !self.hide_ui && !map_was_open {
        self.handle_minimap_clicks();
    }
    // `DrawMap` sits inside the `mapFullscreen` branch (`Main.cs:63852`),
    // above the `if (!hideUI)` block (`:64039`), so the ping/close detectors
    // run regardless of `hide_ui`.
    self.handle_fullmap_ping();
    // The fullscreen map's close button (`Main.cs:56024-56033`) — after the
    // ping detector, like the C#'s order inside `DrawMap` (`:55486` < `:56024`).
    self.handle_fullmap_close();
    // `Main.cs:63852-63886`: `if (mapFullscreen) { DrawMap(...); return; }`
    // returns from `Main.Draw` before the whole interface, so the
    // hotbar/inventory handlers never run on a fullscreen-map frame
    // (a13-click-02-1) — including the closing frame (`map_was_open`, the C#
    // branch still returns at `:63886` and consumes the press edge at
    // `:63877-63884`). `Main.cs:64039` (`if (!hideUI)`) skips `DrawInterface`
    // the same way (c1816). Only the update-side tails still run
    // (`Main.Update`: `UpdateUIStates` `:17314`, `ItemSlot.UpdateInterface`
    // `:17321`), never the DrawInterface handlers/hover cues.
    if self.hide_ui || map_was_open {
        // No DrawInterface handler sees the latched press edge.
        self.ui_left_press = false;
        // The Journey menu's update-side tail (`CreativeUI.Update`, `:17497`).
        self.journey_tick();
        // `Main.cs:64177-64188` — the stack-split decay sits after the
        // `if (!hideUI)` block, so only the map branch's return skips it.
        if !map_was_open {
            self.decay_stack_split();
        }
        // `ItemSlot.UpdateInterface` (`:17321`) rides every update.
        self.update_shop_savings_latch();
        return;
    }
    self.handle_bestiary_clicks();
    // The debug commands overlay (`UIDebugCommandsList`, W4-d85) — an
    // `IngameFancyUI` state like the bestiary; its clicks consume the press
    // before the chest/crafting/inventory handlers see it.
    self.handle_debug_commands_clicks();
    self.handle_debug_loadouts_clicks();
    // The debug lists' scrollbar drag frames (`UIScrollbar.DrawSelf`,
    // `UIScrollbar.cs:109-112`): while the thumb is grabbed and the left
    // button is held, the view follows the pointer.
    if self.debug_commands_open && self.mine_down && self.debug_commands_scroll_drag.is_some() {
        self.debug_commands_scrollbar_drag();
    }
    if self.debug_loadouts_open && self.mine_down && self.debug_loadouts_scroll_drag.is_some() {
        self.debug_loadouts_scrollbar_drag();
    }
    // The bestiary info-page scrollbar's drag frame (`UIScrollbar.DrawSelf`,
    // `UIScrollbar.cs:109-112`): while the thumb is grabbed and the left
    // button is held, the view follows the pointer. W4-e23 remainder.
    if self.bestiary_open && self.mine_down && self.bestiary_ui.info_scroll_drag.is_some() {
        let (sw, sh) = self.hud_screen_size();
        self.bestiary_info_scrollbar_drag(Vec2::new(sw, sh), self.hud_pointer().y);
    }
    // The bestiary's hover-sound ticks (W4-e23 remainder 4): the
    // `GroupOptionButton.DrawSelf:212-223` / `UIImageButton.MouseOver:61`
    // per-hover `PlaySound(12)` edges, once per open frame.
    if self.bestiary_open {
        let (sw, sh) = self.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let options = self.bestiary_ui.options;
        let at = self.bestiary_ui.at;
        // The info-page scrollbar handle's `_isHoveringOverHandle` edge
        // (`UIScrollbar.cs:115-120`, K6-20). The handle rect needs the list's
        // content height (the wrapped flavor row), so resolve it here where
        // the renderer is available.
        let content_h = self.bestiary_info_content_height(screen);
        let page = ui::bestiary::info_page_rect(&ui::bestiary::panel_rect(screen));
        let view_h = ui::bestiary::info_page_view_height(page);
        let (view, pos) =
            ui::bestiary::info_page_set_view(view_h, content_h, self.bestiary_ui.info_scroll);
        let bar = ui::bestiary::info_page_scrollbar_rect(page, 20.0);
        let handle = ui::panel::scrollbar_handle_at(bar, view, content_h, pos);
        let hud_mouse = self.hud_pointer();
        let info_handle_hovered = crate::ui::in_rect(hud_mouse, handle);
        // The info-page drop rows' `MouseOver` edge (`UIBestiaryInfoItemLine.
        // cs:32` wires `OnMouseOver += MouseOver` unconditionally; the handler
        // at `:160-163` opens with `PlaySound(12)`). The row rects need the
        // list metrics + the renderer's flavor measurement, so resolve the
        // hovered row here (a11-bhov-01-1).
        let hovered_info_row = self.renderer.as_ref().and_then(|r| {
            ui::bestiary::info_page_hovered_row(
                r,
                &self.lookups,
                screen,
                &self.bestiary,
                self.bestiary_selected,
                self.bestiary_ui.stats_scaling(),
                hud_mouse,
                self.bestiary_ui.info_scroll,
            )
        });
        // The sort/filter toggles' child label `UIText` hit rects
        // (`UIBestiaryTest.cs:273-281`/`:293-301`): their width is the live
        // display name measured with `FontAssets.MouseText` at scale 0.8
        // (`UIText.cs:187-190`).
        let sort_label = self.bestiary_ui.sorter.display_name();
        let filter_label = self.bestiary_ui.filterer.display_name();
        self.bestiary_ui.hover_sounds.sort_label_w =
            ui::text::ui_font_width(&self.lookups, &sort_label, 0.8)
                .unwrap_or(sort_label.chars().count() as f32 * 8.0 * 0.8);
        self.bestiary_ui.hover_sounds.filter_label_w =
            ui::text::ui_font_width(&self.lookups, &filter_label, 0.8)
                .unwrap_or(filter_label.chars().count() as f32 * 8.0 * 0.8);
        let mut fired = crate::ui::bestiary_hover::tick(
            &mut self.bestiary_ui.hover_sounds,
            screen,
            hud_mouse,
            options,
            &self.bestiary,
            &self.bestiary_ui.working,
            at,
            info_handle_hovered,
        );
        if crate::ui::bestiary_hover::tick_info_row(
            &mut self.bestiary_ui.hover_sounds,
            hovered_info_row,
        ) {
            fired = true;
        }
        if fired {
            self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
            if self.bestiary_ui.hover_sounds.search_cancel_extra {
                // `searchCancelButton_OnMouseOver` (`UIWrappedSearchBar.cs:167-170`)
                // raised by `base.MouseOver` before `UIImageButton.MouseOver:61`
                // plays its own: the cancel entry fires sound 12 twice.
                self.audio.play_menu("Menu_Tick");
            }
        }
    } else {
        self.bestiary_ui.hover_sounds.reset();
    }
    // A08-0186 — `UserInterface.Update` (`UserInterface.cs:209-216`): the
    // debug commands / loadouts overlays' hover edges (Back panel
    // `FadedMouseOver`, scrollbar handle, search magnifier/cancel) tick every
    // open frame, not only on `CursorMoved`, so opening the overlay or
    // scrolling under a stationary pointer still plays sound 12.
    if self.debug_commands_open {
        self.debug_commands_hover_tick();
    }
    if self.debug_loadouts_open {
        self.debug_loadouts_hover_tick();
    }
    // `DrawBestiaryIcon`'s `Main.DoStatefulTickSound(ref Main.bestiaryMouseOver,
    // flag)` (`Main.cs:42463`, K6-22): the inventory button's rising-edge cue.
    // The frame-ENTRY `inventory_was_open` (like the emote twin below): the
    // open click above already closed the inventory, and the C# still calls
    // DoStatefulTickSound with the captured `flag = true` (c1821).
    if inventory_was_open {
        // K1-1: the hover follows the chest/shop + `Main.editChest` shift
        // (`Main.cs:42434-42463`), in logical input space.
        let chest_or_shop_ui = ui::inventory::chest_or_shop_ui_visible(
            self.open_container(),
            self.shop_npc.is_some(),
            self.crafting_open,
        );
        // A08-0138 — `Main.cs:43581`: the C# hover `flag` also needs
        // `!IgnoreMouseInterface && !LocalPlayerHasPendingInventoryActions()`.
        let hovered = !self.ignore_mouse_interface()
            && !crate::app::clicks::local_player_has_pending_inventory_actions(self)
            && ui::bestiary::button_hit(self.hud_pointer(), chest_or_shop_ui, self.chest_editing());
        if hovered && !self.bestiary_button_mouse_over {
            self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
        }
        self.bestiary_button_mouse_over = hovered;
    } else {
        self.bestiary_button_mouse_over = false;
    }
    // `DrawEmoteBubblesButton`'s `Main.DoStatefulTickSound(ref
    // Main.emoteMouseOver, flag)` (`Main.cs:43540`, the twin of the bestiary
    // latch above): the emote button plays sound 12 on the hover ENTER edge,
    // in addition to the click's own 12 (`:43536`) — a faithful first-hover
    // frame emits two. The same chest/shop/editChest shift as the bestiary icon.
    if inventory_was_open {
        let chest_or_shop_ui = ui::inventory::chest_or_shop_ui_visible(
            self.open_container(),
            self.shop_npc.is_some(),
            self.crafting_open,
        );
        // A08-0138 — `Main.cs:43526`: the emote twin's hover `flag` needs
        // `!IgnoreMouseInterface && !LocalPlayerHasPendingInventoryActions()`.
        let hovered = !self.ignore_mouse_interface()
            && !crate::app::clicks::local_player_has_pending_inventory_actions(self)
            && ui::bestiary::emote_button_hit(
                self.hud_pointer(),
                chest_or_shop_ui,
                self.chest_editing(),
            );
        if hovered && !self.emotes.emote_button_mouse_over {
            self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
        }
        self.emotes.emote_button_mouse_over = hovered;
    } else {
        self.emotes.emote_button_mouse_over = false;
    }
    // The achievements overlay's clicks (`UIAchievementsMenu` rides
    // `IngameFancyUI`): the scrollbar/Back/toggles consume the press
    // before the chest/crafting/inventory handlers see it (W4-g53).
    self.handle_achievements_clicks();
    // The town-chatter panel's Close button + hover tick
    // (`NPCChatPanel.DrawButtons`, `NPCChatPanel.cs:88-162`) — the press
    // is consumed before the chest/crafting/inventory handlers see it.
    self.handle_npc_chat_clicks();
    // A08-0013 — `Main.DrawInterface_21_HairWindow` (`Main.cs:46952-46958`)
    // → `Main.DrawHairWindow` (`Main.cs:44856-45293`): layer 21 sits after
    // the layer-12 fancy-UI stop and the layer-11 options stop, and before
    // layer 23 (chat) / layer 27 (inventory). The stateful half (gate,
    // arrows/wheel clamp, Buy/Cancel hover latches + click, slider drags,
    // seed/recompose, grid pick); the paint half is
    // `ui::hair_window::draw_hair_window` inside `draw_hud`.
    if self.hair_window && !self.fancy_overlay_open() && !self.ingame_options.open {
        crate::hair_window::frame_tick(self);
    }
    // The world housing banners' right-click kick-out (`DrawNPCHousesInWorld`,
    // `Main.cs:40824-40829`, W4-g21 batch 4 host 53) — the banner hover box
    // consumes the right press before the chest/crafting/inventory handlers.
    self.handle_house_banner_clicks();
    // W4-f30 — the Dryad's Stardew text override (`NPCChatPanel.
    // OverrideChatTextWithShenanigans` -> `PrepareText`, `NPCChatPanel.cs:
    // 190-215`) runs at the panel's draw, after the whole update: it is called
    // from `frame_draw_side_state` (`app/frame.rs`), not here (c1822/c1823).
    // The chest panel's slot dispatch (`ChestUI.DrawSlots`' per-cell
    // `ItemSlot.Handle`, `ChestUI.cs:385`) runs before the crafting
    // and inventory handlers and consumes the press when a chest
    // slot, the shift transfer or a chest tile took it.
    // c0618/c0619 — an open `IngameFancyUI` overlay (bestiary / achievements /
    // emote wheel / debug) also stops the `DrawInterface` layer loop at layer
    // 12 (`IngameFancyUI.cs:190-229`), before the chest/crafting/journey/
    // inventory/hotbar handlers (`Main.cs:46005-46026`). The fullscreen-map /
    // hideUI cases returned above, so no second `map_open` gate is needed
    // (c1819: the old re-test was dead code).
    if !self.fancy_overlay_open()
        && !self.handle_chest_clicks()
        && !self.handle_crafting_clicks()
        && !self.handle_journey_clicks()
    {
        self.handle_inventory_clicks();
    }
    // The Journey menu's per-frame tail (W4-c24): the animation tick, the
    // hover cues and the close rules (`CreativeUI.Update`/`Draw`,
    // `Main.cs:17497`/`:45643-45664`).
    self.journey_tick();
    // `Main.cs:64177-64188` — the stack-split decay, after the
    // interface's MouseUI pass.
    self.decay_stack_split();
    // `Main.DrawInventory`'s shop-close rule (`Main.cs:41784-41787`) — the
    // interface pass closes the shop when the inventory closes.
    self.update_shop_close();
    // W4-c46 final — the hotbar scale lerp lives INSIDE `GUIHotbarDrawInner`
    // (`Main.cs:44747-44757`), which early-returns for the ghost
    // (`:44731-44736`, `playerInventory || LocalPlayer.ghost || spectating >= 0`):
    // the scales freeze while the hardcore ghost flies.
    // `GUIHotbarDrawInner`'s per-slot arm (`Main.cs:44747-44757`): the
    // selected slot grows by 0.05 while `< 1.0` only while it has NO active
    // override (`!HasActiveOverride`); every other slot (an override's
    // replaced slot included) decays by 0.05 only while `> 0.75`. The C#
    // only runs it with the inventory closed (`playerInventory` gate) and
    // while the Ingame Options layer has not aborted `DrawInterface` before
    // Hotbar (`Main.cs:47393-47406`), so both freeze the scales. Shared with
    // the focus-paused draw half (`frame.rs`, c1418).
    self.hotbar_scale_lerp();
    // S1-B-3 — the in-game pause gate (`Main.cs:17469-17476`):
    // `if (CanPauseGame()) { DoUpdate_WhilePaused(); gamePaused = true;
    // return; } gamePaused = false;`. The click cluster above it is the
    // pre-gate interface pass (DW-1.3: the UI stays live while paused).
    }

    /// W4-f30 — `NPCChatPanel.OverrideChatTextWithShenanigans`
    /// (`NPCChatPanel.cs:195-213`): the Dryad's cola reminder + the post-gift
    /// reroll state machine. The C# runs it in the panel's `PrepareText`
    /// from `Main.GUIChatDraw` (draw time, after the whole update); the port
    /// calls it from `frame_draw_side_state` at that draw-time slot
    /// (c1822/c1823). The reroll arm (`:206`) re-rolls `GetChat()` — the
    /// chat context is built from the LIVE state, the same inputs the
    /// `talk_to_npc` open arm feeds (`world_sim/npcs.rs`).
    pub(super) fn update_dryad_chat_override(&mut self) {
        if self.talk_npc.is_none() {
            self.chat_text_override = None;
            return;
        }
        let held = self.inventory.get(self.selected).map_or(0, |s| s.kind);
        match crate::dryad_stardew::override_dryad_chat_text(self, held) {
            Some(text) if text.is_empty() => {
                // a13-world-01-2 — the reroll sentinel is the ONE arm that
                // writes `Main.npcChatText` back (`NPCChatPanel.cs:206`).
                self.chat_text_override = None;
                // The reroll sentinel: re-roll GetChat() for the talk NPC.
                if let Some(i) = self.talk_npc {
                    if let Some(npc) = self.npcs.get(i) {
                        // `Main.rand` draws for the reroll ride the same
                        // stream the open-talk path uses.
                        // `Player.head` (`Player.cs:35765`): the vanity head
                        // slot else the armor head's, -1 for air.
                        let vanity = crate::registry::get(self.equip.armor[10].kind)
                            .map_or(-1, |d| d.head_slot);
                        let (life, life_max, base_life_max, deaths, defense, head) = self
                            .player
                            .as_ref()
                            .map(|p| {
                                let head = if vanity >= 0 {
                                    vanity
                                } else {
                                    crate::registry::get(p.equipped[0]).map_or(-1, |d| d.head_slot)
                                };
                                (
                                    p.hp,
                                    p.stat_life_max2,
                                    p.max_hp,
                                    p.deaths_pve as i32,
                                    p.stat_defense,
                                    head,
                                )
                            })
                            .unwrap_or((0, 0, 0, 0, 0, -1));
                        // `Player.NormalizedLuck` (`Player.cs:4107-4122`).
                        let luck = self
                            .player
                            .as_ref()
                            .map_or(0.0, |p| crate::npc_chat::normalized_luck(p.luck()));
                        // `Player.Male` (`Player.cs:3405-3409`) — the loaded
                        // player's `skin_variant` (`Player::male`); the creation
                        // draft is NOT the source (`session_draft` is `None` for
                        // a loaded character, so its default mis-gendered every
                        // female save).
                        let male = self.player.as_ref().map_or(true, |p| p.male());
                        // `Player.HasItem(5275)` (`Player.cs:55894-55904`): the
                        // inventory slots 0..58 (the grid + coin/ammo rows);
                        // the trash slot is NOT part of `HasItem`.
                        let has_cola = self
                            .inventory
                            .iter()
                            .any(|s| s.kind == 5275 && s.count > 0);
                        let rng = self.rngs.global();
                        let mut draw = |n: i32| rng.next_max(n);
                        let mut ctx = crate::npc_chat::ChatContext {
                            npcs: &self.npcs,
                            rng: &mut draw,
                            day_time: self.world.day_time,
                            time: self.world.time,
                            blood_moon: self.world.blood_moon,
                            eclipse: self.world.eclipse,
                            slime_rain: self.world.slime_rain,
                            hard_mode: self.world.hard_mode,
                            moon_phase: self.world.moon_phase,
                            remix_world: self.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX), // `Main.remixWorld`
                            raining: self.rain.is_raining(), // `Main.raining` — the live latch
                            storming: self.wind.storming, // `Main.IsItStorming`
                            windy_day: self.wind.happy_windy_day, // `Main.IsItAHappyWindyDay`
                            zone_graveyard: self.scene_metrics.zone_graveyard, // `Player.ZoneGraveyard`
                            party_is_up: crate::world_events::party_is_up(&self.world_events),
                            crimson: self.world.crimson, // `WorldGen.crimson` — the live evil type
                            downed_boss1: self.world.downed_eoc, // `NPC.downedBoss1`
                            downed_boss2: self.world.downed_eow, // `NPC.downedBoss2`
                            downed_boss3: self.world.downed_skeletron, // `NPC.downedBoss3`
                            downed_moonlord: self.world.downed_moon_lord, // `NPC.downedMoonlord`
                            dd2_downed_t1: self.world.dd2_downed_t1,
                            dd2_downed_t2: self.world.dd2_downed_t2,
                            dd2_downed_t3: self.world.dd2_downed_t3,
                            dd2_ongoing: self.world.dd2_event_ongoing,
                            lanterns_up: crate::world_events::lanterns_up(&self.world_events),
                            player_life: life,
                            player_life_max: life_max, // `Player.statLifeMax2` — the effective cap
                            player_base_life_max: base_life_max, // `Player.statLifeMax` — the base cap
                            player_defense: defense,        // `Player.statDefense`
                            player_male: male,              // `Player.Male`
                            player_head: head,              // `Player.head`
                            player_deaths_pve: deaths,
                            player_luck: luck, // `Player.NormalizedLuck`
                            player_has_cola: has_cola,
                            angler_quest_finished: self.world.angler_quest_finished,
                            angler_quests_finished: self
                                .player
                                .as_ref()
                                .map_or(0, |p| p.angler_quests_finished),
                            golfer_score: self.player.as_ref().map_or(0, |p| p.golfer_score),
                        };
                        let text = crate::npc_chat::get_chat(npc, &mut ctx);
                        self.npc_chat_text = text;
                    }
                }
            }
            Some(text) => {
                // The holding-cola reminder (`:211`). `PrepareText` keeps it
                // in the LOCAL `chatTextToShow`, so this is a display-only
                // override — the canonical `npc_chat_text` stays untouched
                // (`NPCChatPanel.cs:191-201`, a13-world-01-2).
                self.chat_text_override = Some(text);
            }
            None => {
                self.chat_text_override = None;
            }
        }
    }

    /// `NPCChatPanel.PrepareText`'s `chatTextToShow` (`NPCChatPanel.cs:191-206`):
    /// the Dryad Joja-Cola reminder overlays the canonical `Main.npcChatText`
    /// for DISPLAY only (a13-world-01-2).
    pub(crate) fn chat_display_text(&self) -> &str {
        self.chat_text_override
            .as_deref()
            .unwrap_or(&self.npc_chat_text)
    }

    /// A5-C0015 — `Main.cs:18253` / `:18328` / `:18354`: the `netMode == 2`
    /// early-outs belong only to the dedicated server process. The port's
    /// `NetRole::Host` folds that process together with the Host & Play
    /// player's netMode-1 client (`Netplay.StartTcpClient`, `Main.cs:53415`)
    /// into one `App`, so the host is a server only when it has no local
    /// player (the same discriminator as `frame::listener_is_server`,
    /// A09-0008).
    #[inline]
    fn server_only(&self) -> bool {
        matches!(self.net, crate::app::NetRole::Host(_)) && self.player.is_none()
    }

    /// S1-B-3 — the in-game pause gate (`Main.cs:17469-17476`). Yields the
    /// frame's `game_paused`.
    fn in_world_pause_gates(&mut self) -> bool {
        // `Main.reforgeCooldown--` (`Main.cs:17396-17399`) and
        // `Main.CheckInvasionProgressDisplay()` (`Main.cs:17458`) sit ABOVE
        // the pause gate in C#; `update_world_frame` runs them in that slot.
                let paused = self.can_pause_game();
                if paused {
                    self.do_update_while_paused();
                }
                self.game_paused = paused;
                // `Main.gamePaused` is the `Gore.NewGore` guard the allocator
                // reads (`Gore.cs:1292-1295`); mirror the frame's value onto
                // the pool (J8-6) so every spawn call site keeps its shape.
                self.gore.game_paused = paused;
                // A05-0093 / A5-C0015 — `Main.netMode == 2` (`Gore.cs:1362-1365`):
                // mirror the live role netMode (`bug_net::app_net_mode`) onto the
                // pool so a dedicated server refuses `NewGore`. The Host & Play
                // player is a netMode-1 client (`Main.cs:53415`), so only a
                // headless host (`server_only()`) keeps the `2` pool gate.
                let mut net_mode = crate::bug_net::app_net_mode(self);
                if net_mode == 2 && !self.server_only() {
                    net_mode = 1;
                }
                self.gore.net_mode = net_mode;
        paused
    }

    /// `DoUpdateInWorld`'s gate (`Main.cs:17553`,
    /// `ShouldUpdateEntities() && WorldUpdateStepper.ShouldUpdateWorld()`).
    fn in_world_step_gate(&mut self, paused: bool) -> bool {
        let step_allowed = !paused
            && self.should_update_entities()
            && self
                .stepper
                .should_update_world(self.step_input_down, self.step_input_was);
        step_allowed
    }

    /// The step body's head (`Main.cs:18026-18033` + the crafting
    /// filter's `RecipeFilterHack` gate).
    fn world_step_head(&mut self) {
    self.game_update_count = self.game_update_count.wrapping_add(1);
    // `WorldUpdateStepper.DrawnThisUpdate = false` at the step
    // head (`Main.cs:18027`, right after `_gameUpdateCount++` at `:18026`).
    self.stepper.drawn_this_update = false;
    // `Main.tileSolid[379] = false` (`Main.cs:18033`): the bubble
    // is not solid for the entity half of the tick — the liquid
    // pass re-arms it (`Liquid.cs:451`, S1-L-14). The live slot
    // (`World::tile_solid_379`) mirrors it for entity collision
    // (`A06-0023`).
    self.liquids.clear_bubble_for_entities();
    self.world.tile_solid_379 = false;
    // `CraftingUI.RecipeFilterHack`'s gate (`CraftingUI.cs:112-121`)
    // plus `NewCraftingUI.OnDeactivate`'s clear (`:912-914`): the
    // station filter only lives while the crafting page is up.
    if !self.crafting_open {
        self.craft_filter = None;
    }
    // `Main.UpdateWorld_Players` (`Main.cs:17825-17859`): the player
    // pass. The sleeping counts it exports (`:17844-17859`) gate the
    // clock's rate, so they land right after it.
    // The `Chest.CanDestroyChest` snapshot (`World::stocked_chests`) must be
    // as fresh as this tick's store, and it is read by the phases below
    // (NPCs, projectiles/bombs, wiring, liquids) — long before
    // `update_editing` runs. Rebuilding it at the step head, after this
    // frame's click cluster applied the chest UI edits, closes the one-frame
    // window; `update_editing` keeps its own rebuild for the direct-call
    // test rigs and the net replay.
    crate::world_sim::editing::sync_stocked_chests(self);
    }
    /// `Main.UpdateWorld_Players` (`Main.cs:17825-17859`). The music/audio
    /// ladder moved out to [`App::music_phase`] (`Main.cs:17319`, the update
    /// head); the sleeping-rate export stays here, after the player pass.
    fn players_phase(&mut self, dt: f32, screen: Vec2) {
    self.phase("players");
    // The `dropItemCheck` right-click edge (`Player.cs:5147`'s
    // `Main.mouseRight && !mouseInterface && Main.mouseRightRelease`): the
    // press edge outside every slot hit, captured BEFORE the player pass —
    // `update_editing` refreshes `place_prev_down` only after it. The
    // `mouseInterface` stand-in is [`App::over_ui_hud_slot`] (shared with
    // `do_update_while_paused`, `Main.cs:17643`).
    let over_ui_slot = self.over_ui_hud_slot();
    // The raw press edge without the `mouseInterface` stand-in: the Wire
    // Kite aiStyle-125 and golf-helper right-click kill gates test
    // `Main.mouseRight && Main.mouseRightRelease` with no UI term
    // (`Projectile.cs:36304`/`:53411`); `drop_right_edge` keeps the
    // `!over_ui_slot` filter for `dropItemCheck` (`Player.cs:5147`).
    self.raw_right_press = self.place_down && !self.place_prev_down;
    self.drop_right_edge =
        self.raw_right_press && !over_ui_slot;
    // `Player.Update`'s body up to `ItemCheckWrapped` (`Player.cs:28498`):
    // the frame derivation (`PlayerFrame`, `:28499`) is split out and runs
    // AFTER `update_editing` (the ItemCheck port) below.
    crate::world_sim::player::update_player_body(self, dt);
    // F-01: `Player.ItemCheck` (`Player.cs:28285`) is the TAIL of
    // `Player.Update` — i.e. `UpdateWorld_Players` (`Main.cs:17840`), the
    // first entity phase — NOT a post-world pass. `update_editing` is the
    // ItemCheck port; it now runs right after `update_player` under the same
    // step gate, so a shot/mine/place sees the PRE-update NPC/projectile/item
    // state and the projectiles it spawns are advanced this tick.
    self.phase("editing");
    // `CopiesOwnerAttackCDToLocalImmunityOnSpawn` (`Projectile.cs:11018-11030`):
    // the owner's `meleeNPCHitCooldown` as it stands at `ItemCheck_Shoot`
    // (`Player.cs:43982`), BEFORE this tick's `UpdateMeleeHitCooldowns` /
    // hit inserts (`:44084`/`:44102`) — snapshotted into the pool for the
    // phaseblade spawns this pass makes (the pool has no player borrow at the
    // spawn seam).
    let melee_cd = self
        .player
        .as_ref()
        .map(|p| p.melee_npc_hit_cooldown.clone());
    self.projectiles.set_melee_cd_snapshot(melee_cd);
    self.update_editing(dt, screen);
    // c14012 — `ItemCheck`'s head `itemAnimation--` (`Player.cs:43218-43224`)
    // lands inside `update_editing`; re-snap `frame_inputs`' swing fields so
    // the swing lights (`player_lights_b`), `PlayerFrame` and the draw read
    // the post-ItemCheck value the C# `ApplyUseStyle`/`EmitUseVisuals` read.
    crate::world_sim::player::resync_frame_inputs_swing(self);
    // `ItemCheck`'s per-tick use-visual arms (`Player.cs:44059-44062` —
    // `ItemCheck_EmitUseVisuals`): the melee sparkle, the use-visual gore
    // ladder and the lantern mote run every tick the item is in use, i.e.
    // in the same tick as `ItemCheck` itself (the `update_editing` port).
    crate::world_sim::editing::item_use_visuals_tick(self);
    // `PlayerFrame` (`Player.cs:28499`) follows `ItemCheckWrapped` (`:28498`)
    // — the frame derivation was split out of `update_with_grapple_pooled`
    // (`player.rs`) and runs here, once per tick, after the ItemCheck port.
    crate::world_sim::player::update_player_frames(self);
    // `PlayerFrame`'s walking-effect rolls (`Player.cs:36351-36475`) and the
    // Rudolph trail (`:36486-36556`) run AFTER the whole `ItemCheckWrapped`
    // (`:28498`) -> `PlayerFrame` (`:28499`) order: drain them here, after
    // `update_editing` (the ItemCheck port).
    crate::world_sim::player::drain_player_frame_dust(self);
    // `Main.UpdateWorld_Players`' tail (`Main.cs:18149-18154`): the journey
    // godmode player's pools refill AFTER `Player.Update` (including the
    // ItemCheck/mana-payment port and PlayerFrame), not inside `update_player`.
    if let Some(p) = self.player.as_mut() {
        p.refill_creative_god_mode();
    }
    // `Main.UpdateWorld_Players` (`Main.cs:18112-18137`) + `UpdateTimeRate`
    // (`:6492`): `ActivePlayersCount`/`SleepingPlayersCount` span every
    // active non-ghost slot, and the rate is ×5 only when
    // `SleepingPlayersCount == ActivePlayersCount && > 0`
    // (`PlayerSleepingHelper.FullyFallenAsleep`, 120 ticks).
    let mut active_count = 0u32;
    let mut sleeping_count = 0u32;
    if let Some(p) = self.player.as_ref() {
        if !p.ghost {
            active_count += 1;
            if p.sleeping && p.sleep_time >= 120 {
                sleeping_count += 1;
            }
        }
    }
    for rp in self.remote_players.values() {
        // bitsByte27 bit 6 = `ghost`, bitsByte29 bit 0 = `sleeping`
        // (`MessageBuffer.cs:1039-1042`, stored on `PlayerNet`'s
        // `control_flags_b`/`control_flags_d`). The peer is not simulated, so
        // the synced sleeping flag stands in for `FullyFallenAsleep`.
        if rp.control_flags_b.get(6) {
            continue;
        }
        active_count += 1;
        if rp.control_flags_d.get(0) {
            sleeping_count += 1;
        }
    }
    self.world.all_players_asleep = sleeping_count == active_count && active_count > 0;
    }

    /// `Main.Update()`'s `UpdateAudio()` (`Main.cs:17319`) - the boss scan
    /// (`Main.cs:12224-12430`) plus the `Music.Update` ladder, once per the
    /// frame's update BEFORE the entity phases and before `AnimateBackgrounds`
    /// (`Main.cs:17327`). The C# calls `UpdateAudio` in the update head, so the
    /// ladder's `Main.rand.Next(2)` alternates draw BEFORE every player/NPC
    /// `Main.rand` draw of the frame (the old players-phase slot inverted that
    /// order, shifting the shared stream by a whole phase).
    pub(super) fn music_phase(&mut self, screen: Vec2) {
    // `Main.UpdateAudio_DecideOnNewMusic` reads the scene centre
    // (`SceneMetrics.Center` = `LocalPlayer.Center`, `Main.cs:64243-64252`;
    // only spectate/drone/golf rebind it), not the view-centre `camera`:
    // underground once the scene centre passes the world surface
    // (`Main.cs:13080`). The port stores the same centre in
    // `scene_metrics.center` (`scene_scan.rs`); `camera.y` is kept only for
    // the screen-space formulas (the `num5` space band, `moon_tail_band`,
    // `atmo`).
    // The boss scan (`Main.cs:12506-12711`): NPC slots in order; the FIRST
    // active NPC with a slot whose 5000-px box intersects the screen latches
    // the C# flag and the loop `break`s right there (`:12709`), so only ONE
    // flag can be set per frame and the slot order — not a priority chain —
    // decides multi-boss frames. The per-kind `switch (npc.type)` slot pick
    // and the `flag -> newMusic` chain reduce to the pure
    // [`audio::boss_music_track`] map (AUDIT-19 `a19-audio-music-ladder-11`).
    //
    // The state-carrying arms are 438 (`ai[1] == 1`) and 379 (`ai[3] >= 0`)
    // (`Main.cs:12569-12580`): slot 20 -> flag20 -> track 94 (TOW num2=2 ->
    // 80) with a 1600-px box instead of the default 5000. The invasion-group
    // re-slots (`Main.cs:12601-12618`) are scanned below into
    // `invasion_music` (35/37/39/41/13; TOW all → 82).
    let (sw, sh) = self.screen_size();
    let screen_rect = [self.camera.x - sw * 0.5, self.camera.y - sh * 0.5, sw, sh];
    // `if (remixWorld && getGoodWorld && (type == 127 || 134 || 125 || 126))
    // num3 = 17;` (`Main.cs:12623-12626`) — slot 17 -> flag17 -> 25.
    let remix_good = self.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
        && self
            .world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    let mut boss_music: Option<u32> = None;
    let mut tow_boss_music: Option<u32> = None;
    let mut invasion_music: Option<u32> = None;
    let mut normal_done = false;
    let mut tow_done = false;
    for n in &self.npcs {
        if n.hp <= 0 {
            continue;
        }
        // A02-0082 — the C# `npc.type` of the scan's `switch`es: `cs_id()`
        // folds the Destroyer body/tail (135/136) onto the head 134 and the
        // EoW segments (14/15) onto 13, so the segments would match the head's
        // TOW slot 2 (`Main.cs:11982-11985`) and the remix/good override
        // (`:12057-12060`, `:12623-12626`). `seed_type` keeps the real type.
        let vanilla_id = crate::npc::Npc::seed_type(n.kind) as i32;
        // `case 438: if (npc[j].ai[1] == 1f) { num2 = 1600; num3 = 20; }` /
        // `case 379: if (npc[j].ai[3] >= 0f) { num2 = 1600; num3 = 20; }`
        // (`Main.cs:12569-12580`): slot 20 -> flag20 -> track 94 (TOW
        // num2 = 2 -> 80), box half-size 1600 instead of 5000.
        let state_slot20 = (vanilla_id == 438 && n.ai[1] == 1.0)
            || (vanilla_id == 379 && n.ai[3] >= 0.0);
        let radius = if state_slot20 { 1600.0 } else { 5000.0 };
        // `switch (NPC.GetNPCInvasionGroup(npc[j].type))` (`Main.cs:12601-12618`,
        // TOW `:12039-12056`): the group re-slot OVERWRITES the type slot —
        // 2→3→flag4→13, 1→11→flag12→39, 3→8→flag9→35, 4→9→flag10→37,
        // -3→12→flag13→41 (the -1/-2 moon events have no case and keep the
        // type slot, which is 0 for their non-boss NPCs).
        let invasion = match crate::npc_scaling::get_npc_invasion_group(vanilla_id) {
            2 => Some(13),
            1 => Some(39),
            3 => Some(35),
            4 => Some(37),
            -3 => Some(41),
            _ => None,
        };
        // `switch (npc[j].type)` -> slot -> flag -> track; an unnamed boss
        // kind takes slot 1 (`Main.cs:12619-12622`) -> `newMusic = 5`.
        let track = if invasion.is_some() {
            invasion
        } else if state_slot20 {
            Some(94)
        } else {
            let mut track = audio::boss_music_track(vanilla_id)
                .or_else(|| n.boss.then_some(audio::GENERIC_BOSS_MUSIC));
            if remix_good && matches!(vanilla_id, 125 | 126 | 127 | 134) {
                track = Some(25);
            }
            track
        };
        // `if (num3 == 0) continue;` (`:12627-12630`) — before the rect test.
        let Some(track) = track else { continue };
        // The TOW scan's own `num2` slot (`Main.cs:11967-12068`): limbs
        // 128-131 / 135-136 and any non-boss with no TOW case are skipped
        // (`:12065-12068`), and an invasion group re-slots to flag9/10/12/13
        // -> 82 (`:12039-12056`, `:12158-12217`).
        let tow_track = if invasion.is_some() {
            Some(82)
        } else {
            audio::tow_boss_slot(vanilla_id, n.boss, state_slot20, remix_good)
                .map(audio::tow_boss_track)
        };
        let (cx, cy) = n.center();
        let near = cx + radius >= screen_rect[0]
            && cx - radius <= screen_rect[0] + screen_rect[2]
            && cy + radius >= screen_rect[1]
            && cy - radius <= screen_rect[1] + screen_rect[3];
        if near {
            // `break` per scan (`:12709`, `:12126`): each ladder latches its
            // own first near NPC (a skipped TOW limb does not stop the normal
            // latch and vice versa).
            if !normal_done {
                normal_done = true;
                if invasion.is_some() {
                    invasion_music = Some(track);
                } else {
                    boss_music = Some(track);
                }
            }
            if !tow_done && tow_track.is_some() {
                tow_done = true;
                tow_boss_music = tow_track;
            }
            if normal_done && tow_done {
                break;
            }
        }
    }
    let underworld_px = (self.world.height - 200) as f32 * TILE_PX;
    // `Main.rand` stand-in threaded into the music pick (the 1/18 and 4/31
    // alternates draw `Main.rand.Next(2)`, `Main.cs:13109`/`:13216`).
    let music_rand = self.rngs.global();
    // `Main.ShouldPlayRainbowBoulderMusic` (`:3229`) and
    // `_finishedRainbowBoulderStart` (`:2717`): the 102/103 state lives in the
    // music system (the draw counter `:33516`/`:63530` and the 102 callback).
    let rainbow_boulder_music = self.music.should_play_rainbow_boulder_music();
    let rainbow_boulder_finished = self.music.rainbow_boulder_started();
    // `SceneMetrics.Center` (`Main.cs:64243-64252`): the player-centred scan
    // centre, the C# depth/biome ladder input (NOT the view-centre camera).
    let scene_center_x = self.scene_metrics.center[0];
    let scene_center_y = self.scene_metrics.center[1];
    // `Main.cs:11793-11811`: the live `NPC.MoonLordCountdown` /
    // `NPC.MaxMoonLordCountdown` statics feed UpdateAudio's attenuation block
    // every frame (AUDIT-4 c3979; the setter had no production caller).
    self.music.set_moon_lord_countdown(
        self.world.moon_lord_countdown,
        self.world.max_moon_lord_countdown,
    );
    // A07-0223 / `Main.cs:64901-64917`: the music env's `atmo` is the
    // `Main.atmo` static — `tr_core::sky::atmosphere_transparency` plus the
    // `if (gameMenu || netMode == 2) atmo = 1f;` override. `netMode == 2` is
    // the dedicated server, which the port does not run (Host & Play is the
    // C# `netMode == 1` client, A09-0068; cf. `draw.rs`'s `menu_or_server`);
    // the in-world virtual keyboard (`Main.InGameUI`) is not `gameMenu`.
    let in_world_keyboard = matches!(
        self.front.as_ref(),
        Some(crate::app::flow::FrontScreen::Keyboard(s))
            if matches!(
                s.tail,
                crate::app::flow::KeyboardTail::ChestRename
                    | crate::app::flow::KeyboardTail::SignEdit
                    | crate::app::flow::KeyboardTail::DebugCommandSearch
                    | crate::app::flow::KeyboardTail::DebugLoadoutSearch
            )
    );
    let game_menu = self.menu.is_some() || (self.front.is_some() && !in_world_keyboard);
    let atmo = if game_menu {
        1.0
    } else {
        tr_core::sky::atmosphere_transparency(
            self.camera.y,
            self.world.world_surface,
            self.world.width,
        )
    };
    self.music.update(audio::MusicEnv {
        music_volume: self.settings.music_volume,
        day: self.world.day_time,
        underground: scene_center_y
            >= self.world.world_surface as f32 * TILE_PX + screen.y * 0.5,
        // The strict `>` twin (`Main.cs:12971`/`:13060`, the evil/snow/TOW arms).
        underground_strict: scene_center_y
            > self.world.world_surface as f32 * TILE_PX + screen.y * 0.5,
        // g67b IsItRaining fix: the music rain branches read
        // `Main.cloudAlpha > 0` (`Main.cs:12859/:12880/:12932/:12973`),
        // NOT the `Main.raining` event flag — the post-StopRain cloud ramp
        // keeps the rain track until the clouds clear.
        rain: self.rain.is_it_raining(),
        boss_music,
        tow_boss_music,
        invasion_music,
        rainbow_boulder_music,
        rainbow_boulder_finished,
        clock: self.world.time,
        // AUDIT-19 `a19-audio-music-env-10`: emit the RAW `Main.eclipse`; the
        // two depth arms (`!remixWorld` surface / remix below rock) gate in
        // `decide_world_music`, matching `Main.cs:12911`/`:12915`.
        eclipse: self.world.eclipse,
        // W4-f33 — the Torch God minigame track (`Main.cs:12807`).
        in_torch_god_minigame: self.scene_metrics.in_torch_god_minigame,
        // `CreditsRollEvent.IsEventOngoing` (`CreditsRollEvent.cs:12`) - the
        // world ladder's FIRST arm (`Main.cs:12803-12806`, TOW `:12142-12145`):
        // track 89, above the Torch God and every boss/event arm.
        credits_roll: self.world.credits_roll_ongoing(),
        // `flag24` (`Main.cs:12200`): the Slime Rain event track 48
        // (`:12919`) — the raw flag; the ladder arm applies the
        // graveyard/blood-moon/surface gates (W4-f39 co-lane compose).
        slime_rain: self.world.slime_rain,
        shimmer: self.scene_metrics.zone_shimmer,
        town_npcs: self.scene_metrics.town_npc_count,
        // — the M1.4-BG-20 ambience-track inputs (`Main.cs:11830-11903`) —
        // The RAW `Main.cloudAlpha` (`:11847`'s `num11` reads the unclamped
        // static; the sky-tint `visual_alpha` clamp was a deviation —
        // observable above 1 under a heavy storm / TR_RAIN pin, W4-d130).
        cloud_alpha: self.rain.cloud_alpha(),
        zone_rain: self.scene_metrics.zone_rain,
        zone_snow: self.scene_metrics.zone_snow,
        surface_atmospherics: self.scene_metrics.surface_atmospherics,
        wind_speed: self.wind.speed_current,
        shimmer_alpha: self.scene_state.shimmer_alpha,
        atmo,
        ambient_volume: self.settings.ambient_volume,
        // A09-0042: `SceneMetrics.ZoneShadowCandle` (`SceneMetrics.cs:715`,
        // raised by the held Shadow Candle 5322 in `AddPlayerEffects`,
        // `:765-768`), not the tile count alone — `flag23` `Main.cs:12482`.
        shadow_candle: self.scene_metrics.zone_shadow_candle,
        // `Main.cs:12678-12681` / `SceneMetrics.cs:699`: the sandstorm track
        // reads `ZoneSandstorm` (`ZoneDesert && SurfaceAtmospherics &&
        // Sandstorm.Happening`), not the raw event flag.
        sandstorm: self.scene_metrics.zone_sandstorm,
        underworld: scene_center_y > underworld_px,
        blood_moon: self.world.blood_moon,
        windy_music: self.wind.happy_windy_day,
        // - the W4-f39 closeout inputs (`Main.cs:12200`/`:12919`/
        // `:13247-13254`) -
        pumpkin_moon: self.world.pumpkin_moon,
        snow_moon: self.world.snow_moon,
        remix_world: self.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
        // `Main.cs:11055`: the Otherworld swap gate's first and third terms.
        drunk: self.world.seeds.contains(tr_core::seeds::SeedFlags::DRUNK),
        get_good: self
            .world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
        // `screenPosition.Y / 16 < worldSurface + 10`: the camera is the
        // view centre, the C# screenPosition the top-left (`camera.rs`).
        moon_tail_band: (self.camera.y - screen.y * 0.5) / TILE_PX
            < self.world.world_surface as f32 + 10.0,
        // The biome chain (`:12951-13139`): the space band with
        // `num4 = maxTilesX / 4200`, the temple wall behind the scene
        // centre, the metrics zones, the mushroom bg style and the
        // storm flag.
        space_band: {
            let num4 = self.world.width as f32 / 4200.0;
            let center_tile_y = self.camera.y / 16.0;
            (center_tile_y - (65.0 + 10.0 * num4 * num4))
                / (self.world.world_surface as f32 / 5.0)
                < 1.0
        },
        temple_wall: self
            .world
            .tile((scene_center_x / 16.0) as i32, (scene_center_y / 16.0) as i32)
            .is_some_and(|t| t.wall == 87),
        dungeon: self.scene_metrics.zone_dungeon,
        // `Main.cs:12963`: `(bgStyle == 9 && surface band) ||
        // undergroundBackground == 2` — `ug_back.style` is the live
        // `Main.undergroundBackground` (2 = glowing mushroom). The shared
        // helper keeps the expression and its unit witness in one place.
        mushroom_bg: audio::mushroom_background(
            self.bg_style,
            scene_center_y,
            self.world.world_surface as f32 * TILE_PX + screen.y * 0.5,
            self.ug_back.style,
        ),
        corrupt: self.scene_metrics.zone_corrupt,
        crimson: self.scene_metrics.zone_crimson,
        blood_leads_evil: self.scene_metrics.blood_tile_count
            > self.scene_metrics.evil_tile_count,
        meteor: self.scene_metrics.zone_meteor,
        graveyard: self.scene_metrics.zone_graveyard,
        // `Main.cs:13008` - the UG-desert 61 arm ahead of the desert
        // 21 (W4-c33: the S1-L-1 wall zone was never fed into the ladder).
        underground_desert: self.scene_metrics.zone_underground_desert,
        desert: self.scene_metrics.zone_desert,
        jungle: self.scene_metrics.zone_jungle,
        snow: self.scene_metrics.zone_snow,
        hallow: self.scene_metrics.zone_hallow,
        storm: self.wind.storming,
        // A09-0043: `WorldGen.oceanDepths` at the SCREEN centre
        // (`screenPosition + screen/2` == `camera`, `Main.cs:13169`; the
        // underground `!oceanDepths` gate `:13080` and TOW `:12343`/`:12403`
        // read the same call), not the player-centred `ZoneBeach`.
        ocean: tr_core::scene::ocean_depths(
            self.world.world_surface,
            self.world.rock_layer,
            (self.camera.x / 16.0) as i32,
            self.world.width,
            (self.camera.y / 16.0) as i32,
        ),
        center_y: scene_center_y,
        // `SceneMetrics.Center.X` and `Main.maxTilesX` — the remix
        // blood-moon centre-X band (`Main.cs:12927`/`:12230`).
        center_x: scene_center_x,
        // `Main.maxTilesY` (tiles) — the remix underground mood override's
        // depth cap (`Main.cs:13122`: `Center.Y/16 < maxTilesY - 350`).
        max_tiles_y: self.world.height as f32,
        max_tiles_x: self.world.width as f32,
        surface_band_px: self.world.world_surface as f32 * TILE_PX + screen.y * 0.5,
        rock_band_px: self.world.rock_layer as f32 * TILE_PX + screen.y * 0.5,
        rock_layer_px: self.world.rock_layer as f32 * TILE_PX,
        jungle_deep_band_px: (self.world.rock_layer as f32 - 50.0) * TILE_PX
            + screen.y * 0.5,
        // g67b IsItRaining fix: the town quiet-sky gate reads
        // `Main.cloudAlpha == 0` (`Main.cs:12935/:12939`), not the event flag.
        quiet_sky: !self.rain.is_it_raining() && !self.wind.happy_windy_day,
        menu: false,
        menu_flags: Default::default(),
        menu_micro_flags: Default::default(),
        menu_credits: false,
        // The menu-only tail inputs (`Main.cs:12758-12789`); the world ladder
        // does not read them.
        title_music_style: audio::TitleMusicStyle::Current,
        title_music_style_random: audio::TitleMusicStyle::Current,
        play_old_tile: false,
        async_load_complete: true,
        music_box: self.scene_metrics.active_music_box,
        music_box_silence: self.scene_metrics.music_box_silence,
    }, music_rand);
    }

    /// `Main.UpdateWorld_SpawnNPCs` (`Main.cs:17878`) + `UpdateWorld_NPCs`
    /// (`:17898`) - the port runs spawn and update in one pass.
    ///
    /// a13-world-04-1: C# gates ONLY the spawn wrapper on the client
    /// (`UpdateWorld_SpawnNPCs` returns on `netMode == 1`,
    /// `Main.cs:18160-18163`); `UpdateWorld_NPCs` (`:18178-18249`) always
    /// runs (its only client arms are the Bestiary scan and the
    /// getfixedboi doom party). So the phase runs unconditionally and the
    /// client gate lives inside `update_npcs`'s spawn call.
    fn npcs_phase(&mut self, dt: f32) {
        self.phase("npcs");
        self.update_npcs(dt);
    }

    /// `Main._ambientWindSys.Update()` (`Main.cs:18091`) — the graveyard
    /// wind-gore spawner (`AmbientWindSystem.cs:15-36`), one fixed step. The
    /// C# gates the whole call on `!gameMenu || netMode == 2` (the enclosing
    /// `DoUpdateInWorld_Inner` arm), so the in-world frame always runs it.
    /// The call sits inside the outer `SwapRandom("DoUpdateInWorld")` block
    /// (`Main.cs:18012-18015`), so its `Main.rand` draws consume the
    /// `DoUpdateInWorld` keyed stream, not the bare global one.
    fn ambient_wind_phase(&mut self) {
        self.phase("ambient_wind");
        let Some(p) = self.player.as_ref() else { return };
        let (cx, cy) = p.center();
        // `Main.LocalPlayer.Center.ToTileCoordinates()` (`:49`).
        let center = ((cx / 16.0) as i32, (cy / 16.0) as i32);
        let graveyard = self.scene_metrics.zone_graveyard;
        let wind_for_visuals = self.wind.speed_current;
        self.ambient_wind.update(
            &self.world,
            center,
            graveyard,
            wind_for_visuals,
            &mut self.gore,
            self.rngs.stream(crate::app::RngKey::DoUpdateInWorld),
        );
    }

    /// `TilesRenderer.Update()` + `WallsRenderer.Update()` (`Main.cs:18092-
    /// 18093`): the step-gated tail between `_ambientWindSys.Update()`
    /// (`:18091`) and `UpdateCameraPan()` (`:18094`), only reached under
    /// `ShouldUpdateEntities() && WorldUpdateStepper.ShouldUpdateWorld()`
    /// (`:17553`). `TileDrawing.Update` (`TileDrawing.cs:371-391`): the four
    /// sway counters advance once per world step (constant step, no frame-dt
    /// accumulation), then `EnsureWindGridSize`, `_windGrid.Update` and
    /// `ScanPlayers` (`WindGrid.cs:73-101`: netMode 0 local slot; netMode 1
    /// local + remote peers; netMode 2 none). `UpdateLeafFrequency` is
    /// computed live at draw (`tr_core::wind::leaf_frequency`); the
    /// invisible-block sight value is refreshed by the draw/light pass
    /// (`ShouldShowInvisibleBlocksAndWalls`), and `WallDrawing.Update`
    /// (`:41-47`) only caches that same value.
    fn tiles_renderer_phase(&mut self, dt: f32) {
        self.wind.sway_enabled = self.settings.tiles_sway && !crate::env::no_wind();
        let speed = self.wind.speed_current;
        let step = &mut self.sunflower_wind_step;
        let (tree, grass, sunflower, vine) = (
            &mut self.tree_wind_counter,
            &mut self.grass_wind_counter,
            &mut self.sunflower_wind_counter,
            &mut self.vine_wind_counter,
        );
        // A5-C0190: one advance per 60 Hz world step on the shared frame-`dt`
        // accumulator (capped 0.25 s), like every other world phase — not a
        // hardcoded 1/60 per rendered frame.
        step.tick(dt.min(0.25), |_| {
            tr_core::wind::advance_tree_counter(tree, speed);
            tr_core::wind::advance_counter(grass, speed);
            tr_core::wind::advance_sunflower_counter(sunflower, speed);
            tr_core::wind::advance_vine_counter(vine, speed);
        });
        step.cap_backlog();
        // `EnsureWindGridSize` (`TileDrawing.cs:7926-7930`) ->
        // `GetScreenDrawArea(!Main.drawToScreen, ...)` (`:6672-6696`):
        // `Main.drawToScreen = Lighting.UpdateEveryFrame`
        // (`Main.cs:63436-63443`, `Lighting.cs:77-87`) = `!NotRetro` and both
        // zooms at 1 (`Main.cs:2784-2793`).
        let (sw, sh) = self.screen_size();
        let screen = Vec2::new(sw, sh);
        // A07-0173: update-side `RenderZoom` is the last draw's snapped
        // `GameViewMatrix.Zoom` (`Main.cs:63704`); `self.zoom` may already
        // carry this update's zoom-key step, not yet drawn.
        let world_zoom = self.update_render_zoom(screen);
        let draw_to_screen = matches!(
            self.light_mode,
            tr_core::lighting::LightMode::Retro | tr_core::lighting::LightMode::Trippy
        ) && self.last_draw_zoom <= 1.0
            && world_zoom <= 1.0;
        let (vx0, vx1, vy0, vy1) = super::draw::screen_draw_area_tiles(
            self.camera,
            screen,
            world_zoom,
            !draw_to_screen,
            self.world.width,
            self.world.height,
        );
        let wind = &mut self.wind;
        wind.wind_grid.set_size(vx1 - vx0, vy1 - vy0);
        wind.wind_grid.update();
        if wind.sway_enabled {
            // `WindGrid.ScanPlayers` (`WindGrid.cs:73-86`). `WindGrid.cs:91`:
            // the `!player.active || player.dead` head gates (the active half
            // is the `Some(p)` itself).
            let client = matches!(self.net, crate::app::NetRole::Client(_));
            if !matches!(self.net, crate::app::NetRole::Host(_)) {
                if let Some(p) = self.player.as_ref().filter(|p| !p.dead) {
                    wind.scan_player(
                        &self.world,
                        (p.x, p.y),
                        (p.x + crate::player::WIDTH, p.y + p.height),
                        (p.vx, p.vy),
                        (self.camera.x, self.camera.y),
                        (screen.x, screen.y),
                    );
                }
                if client {
                    for rp in self.remote_players.values().filter(|rp| !rp.dead) {
                        wind.scan_player(
                            &self.world,
                            (rp.x, rp.y),
                            (
                                rp.x + crate::player::WIDTH,
                                rp.y + crate::player::HEIGHT,
                            ),
                            (rp.vx, rp.vy),
                            (self.camera.x, self.camera.y),
                            (screen.x, screen.y),
                        );
                    }
                }
            }
        }
    }

    /// `Main.UpdateWorld_Gores` (`Main.cs:17971-17996`, called at
    /// `:17771-17774`): the 600-slot walk, between the NPCs and the
    /// projectiles. Its rolls ride the stage's own named stream
    /// (`Main.SwapRandom("UpdateGores")`).
    fn gores_phase(&mut self) {
        self.phase("gores");
        {
            // The spawn context is owned (`SpawnCtx`), read before the
            // `rngs`/`dust`/`gore` mutable borrows below.
            let ctx = self.spawn_ctx();
            let rng = self.rngs.stream(crate::app::RngKey::UpdateGores);
            let wind_for_visuals = self.wind.speed_current;
            // J8-2: the player-rect probe (`Gore.cs:805-817`, `:865-875`)
            // scans all 255 `Main.player[]` slots for `active && !dead`; the
            // local player plus the `remote_players` peers (membership =
            // `active`, sync `dead`/`hitbox()`) are snapshotted in slot order
            // at the UpdateGores position, before the mutable borrows.
            // C0689: the C# only reads `Main.player[]` inside an active gore's
            // collision probe (`UpdateWorld_Gores` walks the 600-slot pool
            // and `Gore.Update` returns early on `!active`, `Main.cs:18251-18274`,
            // `Gore.cs:805-817`). With no active gore the walk is a no-op, so
            // skip the snapshot's two heap Vecs + slot sort + remote_players
            // walk (pass an empty slice, which no probe can read).
            let players: Vec<crate::gore_seam::GorePlayerRect> = if self
                .gore
                .slots()
                .iter()
                .any(|g| g.active)
            {
                let mut slots: Vec<(u32, crate::gore_seam::GorePlayerRect)> =
                    Vec::with_capacity(1 + self.remote_players.len());
                if let Some(p) = self.player.as_ref().filter(|p| !p.dead) {
                    slots.push((
                        self.local_id,
                        crate::gore_seam::GorePlayerRect {
                            x: p.x,
                            y: p.y,
                            width: p.width,
                            height: p.height,
                            vx: p.vx,
                            vy: p.vy,
                        },
                    ));
                }
                for (&id, peer) in self.remote_players.iter() {
                    if id == self.local_id || peer.dead {
                        continue;
                    }
                    let (x, y, w, h) = peer.hitbox();
                    slots.push((
                        id,
                        crate::gore_seam::GorePlayerRect {
                            x: x as f32,
                            y: y as f32,
                            width: w as f32,
                            height: h as f32,
                            vx: peer.vx,
                            vy: peer.vy,
                        },
                    ));
                }
                slots.sort_by_key(|(id, _)| *id);
                slots.into_iter().map(|(_, r)| r).collect()
            } else {
                Vec::new()
            };
            // W4-d79 PITCH SEAL — the case-39 Drip seam: the pool draws
            // the `Next(2)` style argument and the façade's pitch draw on
            // the SAME `UpdateGores` stream, at the C# statement position
            // (`Gore.cs:953`/`:965` — the `Main.cs:17771` swap wraps both).
            let mut sound = crate::gore_seam::AppGoreSound(&mut self.audio);
            // W4-g68 dust seam: the lava leaf's five-dust puff
            // (`Gore.cs:1119-1122`) spawns into `Main.dust` on the same
            // stage stream — the C# runs both inside
            // `SwapRandom("UpdateGores")` (`Main.cs:17771-17774`).
            let dust = &mut self.dust;
            self.gore.update(
                rng,
                &self.world,
                &crate::gore_seam::AppGoreCollision { players },
                wind_for_visuals,
                &mut sound,
                Some((dust, &ctx)),
            );
        }
    }

    /// `Main.UpdateWorld_Projectiles` (`Main.cs:17976`) — **before** items.
    fn projectiles_phase(&mut self, dt: f32) {
    // `Main.UpdateWorld_Projectiles` (`Main.cs:17976`) runs **before**
    // `UpdateWorld_Items` (`:18004`).
    self.phase("projectiles");
    self.update_projectiles(dt);
    }

    /// `Main.UpdateWorld_Items` (`Main.cs:18004`).
    fn items_phase(&mut self, dt: f32) {
    self.phase("items");
    self.update_items(dt);
    }

    /// `Main.UpdateWorld_Dust` (`Main.cs:18326`) inside its
    /// `SwapRandom("UpdateDust")` block (`Main.cs:18063-18066`): the whole
    /// dust pool rides this per-frame slot — the W4-d50 wiring dispatches the
    /// per-type physics chain (`tr_core::dust_physics::type_chain`) as the
    /// shared loop's hook (`minecart::tick`).
    fn dust_phase(&mut self, dt: f32) {
    // `Main.UpdateWorld_Dust` (`Main.cs:18326`, called at `:18063-18066`):
    // the minecart sparks ride this per-frame slot (the same slot the
    // rain/sand dust get in `world_sim::scene_scan::update_scene`).
    self.phase("dust");
    let (sw, sh) = self.screen_size();
    // `Main.SwapRandom("UpdateDust") { UpdateWorld_Dust(); }`
    // (`Main.cs:18063-18066`): every `Main.rand` draw in the pool pass -
    // the per-type physics rolls and the sand/snow spawns - reads the
    // `UpdateDust` named stream (`app/rng.rs`), matching the C#'s swap.
    // The wheel-spark producer rolls (`world_sim/player.rs`, the
    // `DelegateMethods.Minecart.Sparks` rolls) ride the shared `UpdatePlayers`
    // stream, not this dust-physics stream.
    let max_dust = self.gfx_quality.max_dust_to_draw;
    let show_sand = self.sandstorm.show_sandstorm_visuals(
        self.scene_metrics.zone_sandstorm,
        tr_core::scene::is_desert_bg_style(self.bg_style),
        self.bg_delay,
    );
    // The chain's `Main.player[Main.myPlayer]` snapshot (27/45/76/268/235):
    // velocity, wet and Center; no player reads the default-constructed
    // fallback (`DustPlayerSnap::default`, the dust_physics module docs).
    let player = self.player.as_ref().map_or_else(
        crate::minecart::DustPlayerSnap::default,
        |p| {
            let (cx, cy) = p.center();
            crate::minecart::DustPlayerSnap {
                vx: p.vx,
                vy: p.vy,
                wet: p.wet,
                center: Vec2::new(cx, cy),
                delta: Vec2::new(p.x - p.old_x, p.y - p.old_y),
            }
        },
    );
    // The child-drain `NewDust` ctx (`Dust.cs:77-98` statics).
    let spawn_ctx = self.spawn_ctx();
    // S1-E-5 / a18-dp1-5 — the `Lighting.GetColor` probe inputs for the dust
    // physics chain (type 43's full-dark kill): the light map times
    // `GlobalBrightness`, dropped 1.2 -> 1.0 by the Darkness debuff's `blind`
    // flag (`Lighting.cs:108-116`).
    let mut light_style = tr_core::lighting::LightStyle::for_mode(self.light_mode);
    if self.player.as_ref().is_some_and(|p| p.blind) {
        light_style.brightness = 1.0;
    }
    let light_brightness = light_style.brightness;
    // A5-C0190 — every world phase advances on the SAME frame-`dt` 60 Hz
    // accumulator (`FixedStepper`, capped at 0.25 s like wiring/growth/TE):
    // the earlier c0164 hardcoded 1/60 step ran dust/time/animate_tiles once
    // per rendered frame (30/s at 30 FPS, 144/s at 144 FPS) while the
    // dt-driven phases (players, NPCs, liquids, wiring, growth, TE,
    // waterfalls) caught up to 60/s, desynchronising the world from its own
    // clock/dust. The accumulator moves out so the closure can borrow the
    // rest of `App` (the same `mem::replace` dance `player.rs` uses for
    // `player_step`): the body touches `self.dust` and `self.rngs`.
    // `Dust.cs:2405-2409` — the type-272 `customData is NPC` follower reads
    // `npc.position - npc.oldPosition` at the dust pass (`npcs_phase` already
    // ran): snapshot every `Main.npc` slot's displacement for this tick.
    // C0690: C# reads these snapshots only inside an active dust's follower
    // arm, so build each one only when an active dust actually carries the
    // matching tag (type 272 / 31 for the NPC walk, 86-92/286/240/263/264/325
    // for the projectile walk, `Dust.cs:576-591`, `:597-604`, `:630-648`,
    // `:1352-1371`, `:2400-2409`). An idle pool pays neither the NPC walk nor
    // the ~1000-slot projectile walk with its ~8 KB `Option<Vec2>` buffer.
    let needs_npc_deltas = self.dust.slots().iter().any(|d| {
        d.active
            && d.custom_npc.is_some()
            && matches!(d.dust_type, 31 | 272)
    });
    let npc_deltas: Vec<Vec2> = if needs_npc_deltas {
        self.npcs
            .iter()
            .map(|n| Vec2::new(n.x - n.old_x, n.y - n.old_y))
            .collect()
    } else {
        Vec::new()
    };
    // `Dust.cs:583-590` — the gem-dust 86-92/286 `customData is Projectile`
    // follower reads `projectile.position - projectile.oldPosition` while the
    // projectile is active (the 618 tether tag, `Projectile.cs:35466`); the
    // 325/240/263/264 arms read the same displacement.
    let needs_projectile_deltas = self.dust.slots().iter().any(|d| {
        d.active
            && d.custom_projectile.is_some()
            && matches!(d.dust_type, 86..=92 | 240 | 263 | 264 | 286 | 325)
    });
    let projectile_deltas: Vec<Option<Vec2>> = if needs_projectile_deltas {
        self.projectiles
            .slots()
            .iter()
            .map(|p| p.active.then(|| p.pos - p.old_position))
            .collect()
    } else {
        Vec::new()
    };
    let mut dust_step = std::mem::replace(
        &mut self.dust_step,
        crate::world_sim::step::FixedStepper::new(1.0 / 60.0, 8),
    );
    dust_step.tick(dt.min(0.25), |_| {
        let dust = &mut self.dust;
        let rng = self.rngs.stream(crate::app::RngKey::UpdateDust);
        crate::minecart::tick_lit(
            dust,
            rng,
            max_dust,
            self.camera,
            Vec2::new(sw, sh),
            self.zoom,
            &self.world,
            player,
            show_sand,
            &spawn_ctx,
            &self.light,
            light_brightness,
            &npc_deltas,
            &projectile_deltas,
        );
    });
    dust_step.cap_backlog();
    self.dust_step = dust_step;
    }

    /// `Main.UpdateWorld_Time` (`Main.cs:18363`, called at `:18075-18077`) —
    /// the clock's own named stream carries the dawn/dusk event rolls.
    pub(super) fn time_phase(&mut self, dt: f32) {
    // `Main.UpdateWorld_Time` (`Main.cs:18363`, called at `:18075-18077`) —
    // `Main.UpdateTime` runs after the entity half, never before it.
    self.phase("time");
    // F-06b: `Main.UpdateTime`'s rain/slime/event/travel block — now inside
    // the step-gated time phase (it used to ride the `!paused`-only weather
    // cluster, so a stepper-blocked frame still advanced it).
    // weather_383: `Main.UpdateTime` is one C# tick — it is called from the
    // once-per-game-update `UpdateWorld_Time` (`Main.cs:18075-18077`), never
    // per rendered frame — so the whole `UpdateTime` half (the rain/slime/
    // event block, the credits roll, the time add with its boundary rolls and
    // the post-add Moon-Lord/tax statements) rides a 60 Hz `FixedStepper`
    // instead of the raw frame `dt`.
    // A5-C0190: the phase feeds its 60 Hz `FixedStepper` the SAME frame `dt`
    // the other world phases (player/NPC/liquid/wiring/growth/TE/waterfall)
    // accumulate, capped at 0.25 s — `Main.UpdateWorld_Time` runs once per
    // accepted world tick and the accumulator keeps every phase on the one
    // 60 Hz clock instead of hardcoding a step per rendered frame.
    // `Main.UpdateTimeRate` (`Main.cs:6482`, called from `UpdateTime` at
    // `:66797`) computes `Main.dayRate` at the top of `UpdateTime`, BEFORE the
    // day/night boundary clears a dial's fast-forward flag; the tax pump
    // (`:66833-66841`) runs inside `update_world_time` with that fresh rate.
    // `FixedStepper::tick` borrows `self.time_step` for the call while the
    // tick body needs the whole `App`; move the accumulator out and restore
    // it below — the documented `player_step` pattern
    // (`world_sim/player.rs:1589-1593`).
    let mut step = std::mem::replace(
        &mut self.time_step,
        crate::world_sim::step::FixedStepper::new(1.0 / 60.0, 8),
    );
    step.tick(dt.min(0.25), |s| {
        // A05-0010 — `Main.cs:66984`'s `if (dayTime)` reads the post-add,
        // PRE-boundary day flag: capture it ahead of `advance_time_with_events`
        // (and of `update_world_time`, which does not touch the clock flag),
        // because the advance can run `UpdateTime_StartNight` (flips
        // `day_time`) or `UpdateTime_StartDay` on this tick.
        let was_day = self.world.day_time;
        crate::world_sim::weather::update_world_time(self, s);
        // `CreditsRollEvent.UpdateTime` (called at `Main.cs:66805` →
        // `CreditsRollEvent.cs:35-38`): one decrement per UpdateTime call,
        // independent of the day rate — the C# runs UpdateTime even while
        // the creative freeze holds `Main.time` (dayRate 0), so the tick
        // sits OUTSIDE the port's rate gate (W4-g51 id-140).
        self.world.tick_credits_roll();
        // `NPC.MoonLordCountdown--` and the tax pump now run inside
        // `update_world_time` after the event/mystic block (`Main.cs:66825-
        // 66841`), ahead of the time add and the boundary rolls.
        if !crate::env::day_pinned() {
            // `FreezeTime`/`ModifyTimeRate` (`CreativePowers.cs:861-1000`/
            // `:1441`): the powers' multiplier folds into the clock tick
            // (the freeze stops the advance entirely). `Main.UpdateTimeRate`
            // returns 60 for a dial fast-forward BEFORE it reads the powers
            // (`Main.cs:6484-6488`), so the slider/FreezeTime must not multiply
            // the fast-forward (`60 × rate`, F3): use a neutral 1.0 there.
            let rate = if self.world.is_fast_forwarding() {
                1.0
            } else {
                self.creative_powers.time_rate()
            };
            // `Main.UpdateTime` (`Main.cs:66658`) has no `dayRate == 0` early
            // exit: with FreezeTime (`dayRate = 0`, `:6498-6502`) the add is a
            // no-op (`s * rate == 0` quantizes to 0 ticks in `post_add_time`)
            // but the post-add day/night statements still run every tick
            // (`:66984-66995`: day clears `spawnHardBoss`/`spawnEye`/
            // `bloodMoon` + `stopMoonEvent`; night spawns pending EoC/mechs
            // at `:66903-66958`). Run the block for every rate.
            // The dawn/dusk event rolls ride the clock's own named
            // stream (`Main.SwapRandom("UpdateTime")`, `Main.cs:18075`)
            // inside `advance_time_with_events`, which also fires the
            // phase-boundary achievements and flag clears
            // (`UpdateTime_StartNight` `:67051` / `UpdateTime_StartDay`
            // `:67206`).
            let any_over_120 = self.player.as_ref().is_some_and(|p| p.max_hp > 120);
            let _ = advance_time_with_events(self, s * rate, any_over_120);
            // The boundary chats (night-boss/blood-moon/eclipse rows) now ride
            // inside `advance_time_with_events`, before the boundary
            // `SendData(7)` (`Main.cs:67123-67203`, `:67271-67281`).
            crate::world_sim::clock::spawn_pending_night_bosses(self);
        }
        // A05-0010 — `Main.cs:66984-66995`: the `else` (`dayTime`) branch of
        // `UpdateTime` calls `UpdateTime_SpawnTownNPCs()` AFTER the clock add
        // and after `UpdateTime_StartNight` (dusk crossing) — never in the
        // `npcs` phase. `was_day` is the C# `dayTime` read at `:66984`
        // (post-add, pre-boundary): on a dusk crossing StartNight has already
        // reset `checkForSpawns`/`dayTime`, and the C# still calls the function
        // once on that tick (the counter becomes 1; no check, no draws); a
        // dawn crossing takes the `!dayTime` branch and skips it. This also
        // puts the Old Man FTW `Next(3)` / party `Next(40)` draws after
        // travel/homeless/deerclops on the `UpdateTime` stream.
        crate::world_sim::npcs::update_time_spawn_town_npcs_day_branch(self, was_day);
        // F-07: `Main.UpdateTime`'s Moon-Lord countdown (`:66825-66832`, the
        // boss spawn + shake) and tax pump (`:66833-66841`) run ABOVE the
        // add at their C# slot relative to the boundary functions
        // (a20-s10-3) — neither reads clock state, the pump keeps the
        // pre-boundary `Main.dayRate` snapshot taken at the tick head.
        // F-07/F-08: the dawn `StartInvasion` resolve (`Main.cs:67293`/`:67303`
        // -> `StartInvasion`'s `rand.Next(2)` at `:67295`) runs in the SAME
        // tick and at the SAME stream position as the `UpdateTime` roll that
        // armed it — the old per-frame call after `cap_backlog` let the
        // remaining sub-steps consume the `UpdateTime` stream first.
        crate::world_sim::npcs::resolve_pending_invasion(self);
    });
    step.cap_backlog();
    self.time_step = step;
    }

    /// `WorldGen.UpdateWorld`'s walk (`WorldGen.cs:72263-72299`):
    /// `Wiring.UpdateMech` → `TileEntity.PerformUpdates` →
    /// `Liquid.UpdateLiquid` → the growth loops, in that order.
    fn wiring_phase(&mut self, dt: f32) {
    // `WorldGen.UpdateWorld` (`WorldGen.cs:72263-72299`): the
    // `UpdateWorld_WorldGenAndInvasion` wrapper (`Main.cs:18084`) runs
    // *after* the time pass and walks `Wiring.UpdateMech` (`:72277`) →
    // `TileEntity.PerformUpdates` (`:72278`) → `UpdateLunarApocalypse`
    // (`:72279`) → `Liquid.UpdateLiquid` (`:72299`) → the growth
    // loops, in that order.
    self.phase("wiring");
    self.update_wiring(dt);
    }
    fn tile_entities_phase(&mut self, dt: f32) {
    self.phase("tile_entities");
    self.update_tile_entities(dt);
    }
    fn liquids_phase(&mut self, dt: f32) {
    self.phase("liquids");
    self.update_liquids(dt);
    }
    fn growth_phase(&mut self, dt: f32) {
    self.phase("growth");
    self.update_growth(dt);
    }

    /// `DoUpdate_AnimateWaterfalls` (`Main.cs:19545-19566`): the pre-gate
    /// Animate cluster — it ticks while paused. E6-12: only
    /// `WaterfallManager.UpdateFrame` here; the scan moved to the draw half.
    pub(super) fn waterfalls_phase(&mut self, dt: f32) {
    self.phase("waterfalls");
    self.update_waterfalls(dt);
    }

    /// `Main.AnimateTiles` (`Main.cs:17150`, body `:18516-19304`): the
    /// pre-gate Animate cluster's tile animator, right after
    /// `DoUpdate_AnimateWalls` (`:17149`) — like the waterfalls it ticks
    /// while paused, on the shared 60 Hz accumulator (S1-G-1f wiring).
    /// The two `Main.rand` drift draws (453/456) and the weather-vane bob
    /// roll ride the bare-`Main.rand` stand-in (`NamedRngs::global()`),
    /// the same stream the ambience scheduler draws; the
    /// `WorldGen.isGeneratingOrLoadingWorld` gate is false in the frame
    /// loop (the port's worldgen completes before it starts).
    pub(super) fn animate_tiles_phase(&mut self, dt: f32) {
        self.phase("animate_tiles");
        // `Main.DoUpdate_AnimateWalls` (`Main.cs:17424`, body
        // `:19611-19823`) runs right before `AnimateTiles` (`:17425`) once
        // per accepted 60 Hz update — frozen on the focus-pause return
        // (`:17402-17413`) and the capture gate (`:17161-17165`) because
        // this phase only runs in their `!` branches. The wall pass reads
        // this integer tick count instead of `(anim_time * 60.0) as i32`
        // (c20962/c20963).
        self.scratch.wall_anim_ticks = self.scratch.wall_anim_ticks.wrapping_add(1);
        let wind = self.wind.speed_current;
        let rng = self.rngs.global();
        let step = &mut self.tile_anim_step;
        let animator = &mut self.tile_anim;
        // W4-g34: `AnimateTiles`' trailing `AnimateTiles_CritterCages()`
        // (`Main.cs:19303`) — same 60 Hz tick, same `Main.rand` stream, gated
        // on the `Main.critterCage` proximity flag the tile draw raised last
        // frame (`TileDrawing.cs:474` clears it at the non-solid pass head).
        // W4-f14: the table-driven cage animator (`Main.*CageFrame`) rides the
        // SAME tail call and stream; the draw clears/sets `critter_cage` and
        // reads the tables (`TileDrawing.cs:474`/`:5672-5907`).
        let cages = &mut self.cages;
        // a13-frame-03-1: ONE walk, like the C#. `cages` is the animator the
        // tile draw receives (`frame/draw.rs`, `cage_anim: &mut self.cages`)
        // and the one the G6 key hashes; its `jellyfish_mode` table now also
        // feeds the light scanner, so the second cloned-stream
        // `critter_cage_anim` walk is gone (it could gate on a DIFFERENT
        // proximity bool, `App::critter_cage`).
        // A5-C0190: `Main.AnimateTiles` runs once per `Main.Update` (60 Hz
        // tick, `Main.cs:17425`); feed the accumulator the SAME frame `dt`
        // as every other phase (capped 0.25 s) so this pre-gate animator
        // stays on the shared 60 Hz clock at any frame rate.
        // `Animation.UpdateAll` (`Main.cs:17328`): flush/tick the temporary
        // tile-animation registry on the same 60 Hz step.
        let temporary_animations = &mut self.temporary_animations;
        let world = &self.world;
        step.tick(dt.min(0.25), |_| {
            animator.animate_tiles(wind, rng, false);
            cages.animate_critter_cages(rng);
            temporary_animations.update_all(world);
        });
        step.cap_backlog();
    }

    /// `Main.DoUpdate_AnimateItemIcons` (`Main.cs:17004-17014`, call `:17426`):
    /// right after `AnimateTiles` (`:17425`) in the same pre-gate Animate
    /// cluster. Only the 5644 scrying orb's `DrawAnimationScryingOrb.Update`
    /// draws from `Main.rand` (`rngs.global()`).
    pub(super) fn animate_item_icons_phase(&mut self) {
        self.phase("animate_item_icons");
        crate::ui::slot::update_item_animations(self.rngs.global());
    }

    /// S1-B-3: the post-gate weather cluster (`Main.cs:17222`'s
    /// `Rain.MakeRain`, `:17228-17231`'s dayRate walks) — frozen while the
    /// pause gate holds, live on stepper-blocked frames.
    fn weather_cluster(&mut self, dt: f32, screen: Vec2) {
                    // c0165 (AUDITS3) — `WorldGen.BackgroundsCache.UpdateFlashValues`
                    // (`Main.cs:17493`): the style-change flash decay, ahead
                    // of the `Rain.MakeRain` slot (`:17495`). The C# runs it
                    // once per `DoUpdate` in the `!gamePaused` arm, ABOVE the
                    // `ShouldUpdateEntities() && WorldUpdateStepper.ShouldUpdateWorld()`
                    // gate (`:17553`), so a stepper-blocked frame decays it
                    // too. `weather_cluster` itself only runs under
                    // `!paused`; the fused frame is one `DoUpdate` per
                    // accepted tick (not one per display refresh), so an
                    // unconditional call here is once per update like the C#.
                    self.update_bg_flash_values();
                    // c1479 — `Main.cs:17494`: `LocalGolfState.Update()` runs
                    // right after `WorldGen.BackgroundsCache.UpdateFlashValues()`
                    // (`:17493`) and BEFORE `Rain.MakeRain` (`:17497`),
                    // `updateCloudLayer` (`:17501`) and `UpdateWeather`
                    // (`:17505`), so the golf settle-wait sees the pre-rain
                    // state. `phase("golf")` pins the slot.
                    self.phase("golf");
                    crate::world_sim::player::update_golf_state(
                        &mut self.golf_state,
                        &self.inventory,
                        self.selected,
                        self.selection.cursor_selected,
                        self.mouse_item,
                        &self.projectiles,
                        self.local_id as i32,
                    );
                    self.phase("rain");
                    // F-06a: only the pre-gate weather half (MakeRain /
                    // updateCloudLayer / UpdateWeather / clouds / stars). The
                    // `Main.UpdateTime` half moved to `time_phase` (F-06b).
                    // c1861: the C# order is `Rain.MakeRain` (`Main.cs:17495-
                    // 17498`) BEFORE `updateCloudLayer` (`:17499-17502`) and
                    // the `UpdateWeather` dayRate walk (`:17503-17506`), so
                    // the spawn reads the PRE-update `windSpeedCurrent` /
                    // `cloudAlpha` — run the rain half first.
                    crate::world_sim::weather::update_rain(self, dt, screen);
                    self.phase("weather");
                    crate::world_sim::weather::update_world_weather(self, dt);
                    // S1-B-3 Phase 2 (decision #5): `scene_state` moved out of
                    // this pause-gated block — `Main.SceneState.Update` sits in
                    // `DoUpdateInWorld_Inner`'s step-gated tail (`Main.cs:17816`),
                    // so a stepper-blocked frame freezes it too. It now runs in
                    // the `step_allowed` tail below, after the camera walks.
    }

    /// `Main.UpdateWindyDayState` (`Main.cs:12990-13027`): the sticky
    /// windy-day/storm flags, the pre-gate cluster (`Main.cs:17460`).
    fn windy_day_phase(&mut self) {
    self.phase("windy_day");
    self.wind.update_windy_day_state(
        self.rain.visual_alpha(),
        self.world.time,
        self.world.day_time,
    );
    // S1-B-3: the post-gate tail — `Main.AmbienceServer.Update`'s own
    // `!gamePaused` arm (`Main.cs:17214`). The tile-edit and net
    // passes move under the step gate below (batch review fix 1); the
    // map reveal keeps the pause gate only (see its block).
    }

    /// S1-B-3: the post-gate tail — `Main.AmbienceServer.Update`'s own
    /// `!gamePaused` arm (`Main.cs:17214`) + `SkyManager.Update` (`:17139`).
    fn ambience_phase(&mut self, dt: f32) {
                    self.phase("ambience");
                    // `Main.dayRate` folded with the Journey powers
                    // (`Main.UpdateTimeRate`, `Main.cs:6199-6219`) — the bare
                    // `World::day_rate()` misses the `ModifyTimeRate` slider
                    // and `FreezeTime`, while both the AmbienceServer and the
                    // slime sky walk `max(1, dayRate)` iterations.
                    let day_rate = crate::world_sim::weather::weather_day_rate(self);
                    // `Main.cs:17489`: `if ((dedServ || (netMode != 1 &&
                    // !gameMenu && !gamePaused)) && AmbienceServer != null)
                    // AmbienceServer.Update();` — a client (`netMode == 1`)
                    // never updates the server-side scheduler. The in-world
                    // branch already implies `!gameMenu` and this phase runs
                    // under `!gamePaused`; a dedicated server (`dedServ`) has
                    // no port counterpart. `SkyManager.Instance.Update`
                    // (`:17414`) has no netMode gate, so the slime sky below
                    // stays outside this arm.
                    // c1863: the entity walk (`AmbientSky.Update`, inside
                    // `SkyManager.Update` `Main.cs:17414`, no netMode gate)
                    // runs for EVERY netMode; only the scheduler
                    // (`AmbienceServer.Update`, `:17489`) is the
                    // `netMode != 1` arm, so a client still ticks its
                    // relayed sky entities.
                    let is_client = self.is_client();
    // c0110: the active `Main.player[]` list (local + `remote_players`)
    // `AmbienceServer.FindPlayerThatCanSeeBackgroundAmbience` picks from.
    let players = self.collect_ambience_players();
    // A5-C0160 — `Main.netMode` for the `AmbientSky` activate/deactivate
    // gates (`AmbientSky.cs:1383,1394,1533`): a listen host (2) never
    // activates the Ambience sky.
    let net_mode = crate::bug_net::role_net_mode(&self.net);
    let ambience = &mut self.ambience;
    ambience.set_players(players);
    ambience.set_net_mode(net_mode as i32);
    let ctx = crate::ambience::AmbienceCtx {
        world: &self.world,
        day_time: self.world.day_time,
        eclipse: self.world.eclipse,
        blood_moon: self.world.blood_moon,
        pumpkin_moon: self.world.pumpkin_moon,
        snow_moon: self.world.snow_moon,
        hard_mode: self.world.hard_mode,
        // g67b IsItRaining fix: the scheduler's sunny/calm gates read
        // `Main.IsItRaining` = `cloudAlpha > 0` (`Main.cs:2597`,
        // `AmbienceServer.cs:32/:50`), NOT the event flag.
        is_raining: self.rain.is_it_raining(),
        is_storming: self.wind.storming,
        happy_windy_day: self.wind.happy_windy_day,
        too_windy_for_butterflies: self.wind.too_windy_for_butterflies(),
        butterfly_chance: self.world.butterfly_chance,
        wind: self.wind.speed_current,
        zone_desert: self.scene_metrics.zone_desert,
        zone_hallow: self.scene_metrics.zone_hallow,
        zone_beach: self.scene_metrics.zone_beach,
        zone_corrupt: self.scene_metrics.zone_corrupt,
        zone_crimson: self.scene_metrics.zone_crimson,
        zone_jungle: self.scene_metrics.zone_jungle,
        player_center: self.player.as_ref().map_or(self.camera, |p| {
            Vec2::new(p.x + player::WIDTH * 0.5, p.y + player::HEIGHT * 0.5)
        }),
        // `Main.Camera.Center` — the `SetPositionInWorldBasedOnScreenSpace`
        // anchor (`Graphics/Camera.cs:50`, `AmbientSky.cs:47-48`).
        camera_center: self.camera,
        // `plr.position.Y` is the hitbox TOP (`AmbienceServer.cs:191`).
        player_y: self.player.as_ref().map_or(self.camera.y, |p| p.y),
        // `SkyManager.Update`'s `max(1, dayRate)` loop
        // (`SkyManager.cs:24-46`) rides `Main.dayRate`
        // (`Main.cs:6482-6509`): 60 while a dial fast-forwards, the
        // folded Journey rate otherwise.
        day_rate,
        // The scheduling player's `whoAmI` (`NetAmbienceModule.cs:13`): the
        // host's own slot for the scheduler's `SpawnForPlayer` relay.
        player_id: self.local_id as u8,
        // `AnActiveSkyConflictsWithAmbience` (`AmbientSky.cs:1362-1369`,
        // A09-0039): the `MoonLord` / `MonolithMoonLord` state the previous
        // tick's `SceneState.Update` slot (`party_opacity_phase`) left.
        ambience_conflict: self.event_skies.conflicts_with_ambience(),
    };
    if !is_client {
        // The scheduler only (`AmbienceServer.Update`, `Main.cs:17489-17491`):
        // the entity walk (`AmbientSky.Update`, inside `SkyManager.Update`
        // `Main.cs:17414`) rides the pre-gate `event_skies_phase` slot, BEFORE
        // `windy_day_phase` (`Main.cs:17460`, c0104). The scheduler's draws
        // ride the bare-`Main.rand` stand-in (`Main.cs:17214-17216` runs
        // `AmbienceServer.Update` outside every swap) — the shared
        // `NamedRngs::global()` stream, which chat commands and menu rolls
        // also draw between frames. The queued spawns construct at the end of
        // the world tick (`ambience_spawn_drain`, c0111).
        let ambience_rng = self.rngs.global();
        ambience.update_scheduler_phase(dt, &ctx, ambience_rng);
    }
    // c1864: the SlimeSky walk moved out of this post-pause-gate phase into
    // the pre-pause-gate `event_skies_phase` (`SkyManager.Update`,
    // `Main.cs:17414`, runs before `CanPauseGame` `:17469`), so the
    // pause-entry tick still advances it once.
    }

    /// c0110: the `Main.player[]` snapshot the `AmbienceServer` scheduler
    /// reads — the local player (`self.player`) plus the `remote_players`
    /// snapshots, ordered by slot id like the C# array. Local `Zone*` flags
    /// come from the scene metrics; a peer carries its `36 SyncPlayerZone`
    /// state (`PlayerNet.zone`, a09-0037/a09-0038).
    fn collect_ambience_players(&self) -> Vec<crate::ambience::AmbiencePlayer> {
        let mut players = Vec::with_capacity(1 + self.remote_players.len());
        // A09-0044: on the host (`netMode == 2`) `AmbienceServer` filters on
        // `Main.player[].active` (`AmbienceServer.cs:174`), which rises only
        // in `Player.Spawn` at the first `12 PlayerSpawn` (State 3 -> 10,
        // `MessageBuffer.cs:972` -> `Player.cs:37966`). The peer record
        // itself exists from `4 PlayerInfo` with x/y still 0. Clients mirror
        // `S2c::PlayerActive` membership only.
        let host = match &self.net {
            crate::app::NetRole::Host(server) => Some(server),
            _ => None,
        };
        if let Some(p) = self.player.as_ref() {
            players.push(crate::ambience::AmbiencePlayer {
                id: self.local_id,
                active: true,
                center: Vec2::new(p.x + player::WIDTH * 0.5, p.y + player::HEIGHT * 0.5),
                y: p.y,
                zone_desert: self.scene_metrics.zone_desert,
                zone_hallow: self.scene_metrics.zone_hallow,
                zone_beach: self.scene_metrics.zone_beach,
                zone_corrupt: self.scene_metrics.zone_corrupt,
                zone_crimson: self.scene_metrics.zone_crimson,
                zone_jungle: self.scene_metrics.zone_jungle,
            });
        }
        for (&id, p) in self.remote_players.iter() {
            if id == self.local_id {
                continue;
            }
            players.push(crate::ambience::AmbiencePlayer {
                id,
                active: host.is_none_or(|s| s.state(id) >= crate::net::slot_state::IN_WORLD),
                center: Vec2::new(p.x + player::WIDTH * 0.5, p.y + player::HEIGHT * 0.5),
                y: p.y,
                // `Player.Zone*` bit positions (`Player.cs:3426-3676`):
                // ZoneCorrupt zone1[1], ZoneHallow zone1[2], ZoneJungle
                // zone1[4], ZoneCrimson zone1[6], ZoneDesert zone2[5],
                // ZoneBeach zone3[5] (a09-0037).
                zone_desert: p.zone.zone2.get(5),
                zone_hallow: p.zone.zone1.get(2),
                zone_beach: p.zone.zone3.get(5),
                zone_corrupt: p.zone.zone1.get(1),
                zone_crimson: p.zone.zone1.get(6),
                zone_jungle: p.zone.zone1.get(4),
            });
        }
        players.sort_by_key(|p| p.id);
        players
    }

    /// c0111: `Main.ConsumeAllMainThreadActions` (`Main.cs:17063-17065`) —
    /// the ambience spawns queued by the scheduler (`NetAmbienceModule`'s
    /// `QueueMainThreadAction`, `Main.cs:17016-17019`) construct after
    /// `DoUpdate`, reading the end-of-tick player/wind/time state.
    fn ambience_spawn_drain(&mut self) {
        if !self.ambience.has_pending_spawns() {
            return;
        }
        let players = self.collect_ambience_players();
        let mut amb = std::mem::take(&mut self.ambience);
        amb.set_players(players);
        let ctx = self.ambience_ctx();
        amb.drain_pending_spawns(&ctx);
        self.ambience = amb;
    }

    /// W4-c39 — `SkyManager.Update` (`Main.cs:17414`, `SkyManager.cs:24-46`):
    /// the party sky steps `max(1, dayRate)` times per 60 Hz tick; its
    /// opacity ramps in [`App::party_opacity_phase`] (the step-gated
    /// `SceneState.Update` producer), not here.
    /// The lantern sky is f40's `render/lantern_sky.rs` (dropped from this
    /// half at the merge, research/114 §1b). The activation edges ride the
    /// schedulers' UpdateTime (weather.rs).
    pub(super) fn event_skies_phase(&mut self, dt: f32) {
        self.phase("event_skies");
        let wind = self.wind.speed_current;
        // `SkyManager.Update` (`SkyManager.cs:26`: `int num = Main.dayRate;`)
        // reads the folded `Main.dayRate` (`Main.UpdateTimeRate`,
        // `Main.cs:6199-6219` — the `ModifyTimeRate` slider and `FreezeTime`),
        // not the bare `World::day_rate()`.
        let day_rate = crate::world_sim::weather::weather_day_rate(self);
        let sh = self.screen_size().1;
        // `GenerateBalloons` reads `Main.screenPosition.Y` (`PartySky.cs:103`),
        // which is the UNSCALED view top — `Camera.UnscaledSize` is
        // `(Main.screenWidth, Main.screenHeight)` (`Graphics/Camera.cs:8-10`),
        // i.e. `camera.y - screenHeight/2` with no zoom divide (`Main.cs:62569`).
        // The slime-sky feed below uses the same unscaled shape; the earlier
        // `/ zoom` shifted the spawn band at zoom != 1 (B6).
        let ctx = crate::event_skies::SkyCtx {
            screen_position_y: self.camera.y - sh * 0.5,
            screen_height: sh,
            max_tiles_x: self.world.width,
            max_tiles_y: self.world.height,
            world_surface: self.world.world_surface,
        };
        // The party-opacity `MoveTowards` (`SceneState.cs:106`) moved to
        // [`App::party_opacity_phase`], inside the step-gated body: the C#
        // producer is `SceneState.Update` (one walk per 60 Hz update, not per
        // rendered frame), with `skipTransitions` still the pre-update value
        // there before `update_scene` clears it (`SceneState.cs:61`).
        // `Main.cs:17116`: re-arm `PartySky.MultipleSkyWorkaroundFix` every
        // frame so a `dayRate == 0` tick still advances the sky once
        // (`PartySky.cs:127-131`) instead of freezing it (B8/F6).
        self.event_skies.arm_party_workaround();
        // `FocusHelper.PauseSkies` (`:25,33`) = `!GameplayActive` =
        // `!(IsSelectedApplication && !Main.gamePaused)`: `PartySky.Update`
        // returns early while the window is unfocused or the game is paused
        // (`PartySky.cs:127-135`). `event_skies_phase` runs BEFORE the frame's
        // `in_world_pause_gates` (F-04), so the gate must be explicit here;
        // skipping the accumulator too keeps the pause from banking ticks that
        // would burst on resume.
        // W4-c40: `SkyManager.Update` (`Main.cs:17414`, `SkyManager.cs:24-46`)
        // runs the active skies `max(1, dayRate)` times per update — the
        // SandstormSky tint fade (`SandstormSky.cs:24-47`) rides the same loop
        // the ambience entities use (`AmbienceCtx::day_rate`). The manager's
        // `!IsActive()` removal (`:39-42`) is the sky's own below-zero
        // deactivate. `FocusHelper.PauseSkies` (`SandstormSky.cs:26-29`) returns
        // early while the window is unfocused or the game is paused; the phase
        // itself runs before the frame's pause gate (F-04), so the fold is
        // explicit here. c1860: it rides the same 60 Hz accumulator as the
        // party sky (`event_skies_accumulator`) instead of the raw frame `dt`.
        if self.window_focused && !self.game_paused {
            // The 60 Hz accumulator (the ambience precedent): the sky update is
            // a per-tick walk, not a per-frame one.
            self.event_skies_accumulator += dt;
            const STEP: f32 = 1.0 / 60.0;
            while self.event_skies_accumulator >= STEP {
                self.event_skies_accumulator -= STEP;
                for _ in 0..day_rate.max(1) {
                    self.event_skies.update_party(day_rate, wind, &ctx);
                    // `SkyManager.Update` also ramps the cloud-alpha skies'
                    // `_fadeOpacity` +-0.01 per iteration (`SolarSky.cs:40-48`,
                    // `MoonLordSky.cs:28-41`).
                    self.event_skies.update_cloud_skies();
                    // c1866/c1867/c1869: `SkyManager.Update` walks only
                    // `_activeSkies` (`SkyManager.cs:33-44`) — an unactivated
                    // SandstormSky never ticks, so its opacity stays 0 until
                    // `Activate` and the first storm fades in. `IsActive`
                    // stays true through the leaving fade (removed only once
                    // opacity drops below 0, `:39-42`).
                    if self.sandstorm_sky.is_active() {
                        self.sandstorm_sky.update(STEP);
                    }
                }
            }
            // c1864: `SkyManager.Update` (`Main.cs:17414`) also walks the
            // SlimeSky in this pre-pause-gate slot (before `CanPauseGame`
            // `:17469`), so the pause-entry tick still advances it once while
            // the C# `gamePaused` is the previous frame's false. The event's
            // activation edges ride `World.slime_rain`; `SlimeSky::update`
            // keeps its own 60 Hz accumulator + `max(1, dayRate)` loop, so it
            // takes the frame `dt`. `Main.screenPosition.Y` is the unscaled
            // view top (`camera.y - screenHeight/2`).
            let slime_rain = self.world.slime_rain;
            let slime_ctx = crate::slime_sky::SlimeSkyCtx {
                screen_position_y: self.camera.y - sh * 0.5,
                screen_height: sh,
                max_tiles_x: self.world.width,
                max_tiles_y: self.world.height,
                world_surface: self.world.world_surface,
            };
            self.slime_sky.update(dt, slime_rain, day_rate, &slime_ctx);
        }
    // W4-f40: `SkyManager.Update`'s `LanternSky` iteration (`SkyManager.cs:
    // 24-46`, `max(1, dayRate)` per 60 Hz tick). The sky's private RNG draws
    // on no named stream; the opacity walk + lantern drift ride the same
    // step gate as the ambience. `FocusHelper.PauseSkies`
    // (`LanternSky.cs:115-118`) returns early while the window is unfocused
    // or `Main.gamePaused`; the accumulator is not ticked in that state (the
    // party-sky precedent). The dedicated accumulator keeps the cadence
    // frame-rate independent (the ambience precedent).
    if self.window_focused && !self.game_paused {
        let lanterns_up = crate::world_events::lanterns_up(&self.world_events);
        let wind = self.wind.speed_current;
        let (max_x, surface) = (self.world.width, self.world.world_surface);
        let lantern_iters = day_rate.max(1);
        let sky = &mut self.lantern_sky;
        self.lantern_sky_step.tick(dt, |_| {
            for _ in 0..lantern_iters {
                sky.update(lanterns_up, wind, max_x, surface);
            }
        });
    }
    // c0104: `SkyManager.Update` also walks the Ambience sky
    // (`AmbientSky.Update`, `AmbientSky.cs:1371-1400`, inside the same
    // `max(1, dayRate)` loop) — pre-gate and BEFORE `UpdateWindyDayState`
    // (`Main.cs:17460`), so the entities read the previous tick's
    // storm/happy-windy flags as in C#. `AmbientSky.Update` checks ONLY
    // `Main.gamePaused` (`AmbientSky.cs:1378`), NOT `FocusHelper.PauseSkies`
    // (unlike PartySky/LanternSky/SandstormSky): while unfocused in MP or with
    // `SettingPlayWhenUnfocused` the C# `gamePaused` stays false and the
    // entity walk keeps ticking (A09-0227). The SP focus pause is already
    // `game_paused == true` (`frame_focus_pause`); runs for EVERY netMode
    // (`netMode != 1` gates only the scheduler in `ambience_phase`).
    if !self.game_paused {
        let mut amb = std::mem::take(&mut self.ambience);
        // A5-C0160 — `Main.netMode` for the `AmbientSky` transition gates.
        amb.set_net_mode(crate::bug_net::role_net_mode(&self.net) as i32);
        let ctx = self.ambience_ctx();
        amb.update_entities(dt, &ctx);
        self.ambience = amb;
    }
    }

    /// A10-0069 / `Main.cs:17414`, `:18077` (`UpdateTime` `:18367`/`:20277`),
    /// `:66609`: `StartSlimeRain`/`StopSlimeRain` raise/lower
    /// `World.slime_rain` inside the world step, AFTER this frame's
    /// `event_skies_phase` (`SkyManager.Update`) already ran, and C# calls
    /// `SkyManager.Instance.Activate("Slime")`/`Deactivate("Slime")` right
    /// there. Consume the `World.slime_rain` edge again after the step: the
    /// generated field is active for THIS frame's draw (frame 0, no fall tick
    /// yet) instead of popping in one frame late; the next frame's
    /// `SlimeSky::update` only ticks it (the edge is already consumed).
    fn slime_sky_edge_sync(&mut self) {
        let (_, sh) = self.screen_size();
        let ctx = crate::slime_sky::SlimeSkyCtx {
            screen_position_y: self.camera.y - sh * 0.5,
            screen_height: sh,
            max_tiles_x: self.world.width,
            max_tiles_y: self.world.height,
            world_surface: self.world.world_surface,
        };
        let slime_rain = self.world.slime_rain;
        self.slime_sky.sync_edge(slime_rain, &ctx);
    }

    /// `SceneState.cs:106` -> `MoveTowards` (`:479-491`): the party-sky
    /// opacity walk. The C# producer is `SceneState.Update` — one walk per
    /// `Main.DoUpdate` (60 Hz), not per rendered frame — so the block lives
    /// inside the step-gated body, immediately before `camera_scene_tail`'s
    /// `update_scene`, which clears `skipTransitions` at the end of
    /// `SceneState::update` (`SceneState.cs:61`): the pre-update value read
    /// here is exactly the C# one (F5).
    fn party_opacity_phase(&mut self) {
        // `SceneState.cs:106`: target 1 when `TownNPCCount > 0 ||
        // PartyMonolithCount > 0`. `PartyMonolithCount` is the scene scan's
        // tile-455 count (`SceneMetrics.cs:621`).
        let town_present =
            self.scene_metrics.town_npc_count > 0 || self.scene_metrics.party_monolith_count > 0;
        if self.scene_state.skip_transitions {
            self.event_skies.party_opacity = if town_present { 1.0 } else { 0.0 };
        } else {
            self.event_skies.ramp_party_opacity(town_present);
        }
        // `SceneState.cs:105-115`: `ManageSpecialBiomeVisuals` activates /
        // deactivates the pillar, monolith and `MoonLord` skies (their cloud
        // alpha product is `SkyManager.ProcessCloudAlpha`). The monolith
        // zones also OR the perspective player's worn-monolith shader flags
        // (A05-0019 / `SceneState.cs:111-115`).
        let monolith_shader = self.player.as_ref().map_or([false; 5], |p| {
            [
                p.vortex_monolith_shader,
                p.nebula_monolith_shader,
                p.stardust_monolith_shader,
                p.solar_monolith_shader,
                p.moon_lord_monolith_shader,
            ]
        });
        self.event_skies
            .manage_cloud_skies(&self.scene_metrics, monolith_shader);
    }

    /// `Main.UpdateWorld_FloatingText` (`Main.cs:18073` -> body `:18352-18361`):
    /// the combat
    /// text + popup text walks, between `UpdateWorld_Dust` (`:18065`) and
    /// `UpdateWorld_Time` (`:18077`). F-02: they used to run in the late
    /// editing/net pass after worldgen; now they sit at the C# slot.
    fn floating_text_phase(&mut self, screen: Vec2) {
        self.phase("floating_text");
        // `:18354` — `if (netMode != 2) { CombatText.UpdateCombatText(); PopupText.UpdateItemText(); }`:
        // the dedicated server (netMode 2) never advances the texts; the
        // Host & Play human is a netMode-1 client (`Main.cs:53415`) that
        // owns the local player, so it does (A5-C0015).
        if !self.server_only() {
            crate::combat_text::update_all(&mut self.combat_texts);
        }
        // `:18358` — `PopupText.UpdateItemText()` right after the combat-text
        // walk (W4-g57): the reforge popups' rise/fade clock. Visual only.
        self.update_popup_texts(screen);
    }

    /// S1-B-3: the net sync rides the step gate (a stepper-blocked frame
    /// cannot sync). `update_editing` is now inside `players_phase` (F-01)
    /// and the floating text moved to its own C# slot (F-02).
    fn net_phase(&mut self, dt: f32) {
        self.phase("net");
        self.net_tick(dt);
    }

    /// `WorldGen.UpdateLunarApocalypse` (`WorldGen.cs:72279` call,
    /// `:88289` definition), between
    /// `TileEntity.PerformUpdates` (`:72278`) and the liquid pass (`:72299`).
    /// F-15: the tower-flag resync / all-four-down `StartImpendingDoom` check
    /// now runs every fixed world tick, not only on a tower kill.
    fn lunar_apocalypse_phase(&mut self) {
        self.phase("lunar_apocalypse");
        crate::world_sim::lunar::update_lunar_apocalypse(self);
    }

    /// `PopupText.UpdateItemText` (`Main.cs:18078`, W4-g57): the pool's
    /// per-tick walk beside the combat text. `TargetScale = UIScale /
    /// RenderZoom.X` (`PopupText.cs:88`) — `RenderZoom` is the 1/128-snapped
    /// view zoom the draw half uses (`SpriteViewMatrix.cs:149`), so this
    /// snaps the same `forced_minimum_zoom * zoom` product (`c1870`). The
    /// per-slot sizes are `MeasureString(displayText)` (`:672`), the
    /// renderer-free `text::ui_font_*` twins with the bitmap estimate
    /// fallback. The only RNG is the `ItemCraft` popup's frame-8
    /// `EmitFancyFlashDust` (`PopupText.cs:681-684`) on the
    /// `SwapRandom("UpdateFloatingText")` stream (`Main.cs:18071-18074`,
    /// A08-0014).
    fn update_popup_texts(&mut self, screen: Vec2) {
        // `UpdateItemText` walks all 20 slots and refreshes `numActive` even
        // when none is active (`PopupText.cs:752-764`) — no early return.
        let ui_scale = self.settings.applied_ui_scale(screen.x, screen.y);
        // A07-0173 / `PopupText.cs:88`: `TargetScale = Main.UIScale /
        // Main.GameViewMatrix.RenderZoom.X` — the LAST draw's snapped zoom
        // (`Main.cs:63704`), not this update's not-yet-drawn `self.zoom`
        // (update_view_zoom_keys already ran in `frame_head`).
        let render_zoom = self.update_render_zoom(screen);
        let mut target_scale = if render_zoom > 0.0 { ui_scale / render_zoom } else { 0.0 };
        if target_scale == 0.0 {
            target_scale = 1.0; // `Main.cs:62398-62400`'s zero guard
        }
        let env = crate::popup_text::Env {
            disco: self.disco,
            master_color: self.master_color,
            mouse_text_color: self.mouse_text_color,
            global_time_wrapped_hourly: self.anim_time % 3600.0,
            grav_dir: 1.0, // the port's player gravDir is unported (always 1)
        };
        let mut sizes = [[0.0f32; 2]; crate::popup_text::MAX_POPUPS];
        for (i, slot) in sizes.iter_mut().enumerate() {
            if let Some(t) = self.popup_texts.texts.get(i).filter(|t| t.active) {
                *slot = [
                    crate::ui::text::ui_font_width(&self.lookups, &t.display_text, 1.0)
                        .unwrap_or(t.display_text.chars().count() as f32 * 8.0),
                    crate::ui::text::ui_font_text_height(&self.lookups, &t.display_text, 1.0)
                        .unwrap_or(8.0),
                ];
            }
        }
        let spawn_ctx = self.spawn_ctx();
        let rng = self.rngs.stream(crate::app::RngKey::UpdateFloatingText);
        crate::popup_text::update_all_with_dust(
            &mut self.popup_texts,
            target_scale,
            env,
            &sizes,
            rng,
            &mut self.dust,
            &spawn_ctx,
            &self.world,
        );
    }

    /// `Main.cs:63522-63529`/`:63566` — the map countdown, export and
    /// `MapUpdateQueue.Update` run from `DoDraw`, so they are NOT frozen by
    /// the update pause gate (only the reveal consume arm checks
    /// `!gamePaused`, `:63590`). `frame()` calls this on EVERY drawn frame —
    /// focus-paused, capturing and front/menu frames included (c1472).
    pub(super) fn map_phase(&mut self, dt: f32) {
                    self.phase("map");
                    if let Some(m) = self.map.as_mut() {
    // `Main.mapTimeMax` (`Main.cs:801`) — the gfx-quality
    // budget the countdown re-arms from (`:63522-63529`).
    m.map_time_max = self.gfx_quality.map_time_max;
    // `Main.cs:63526-63529`: `if (gameMenu) mapTime = mapTimeMax;` — a
    // front-end frame re-arms the legacy countdown every drawn frame.
    let in_world_keyboard = matches!(
        self.front.as_ref(),
        Some(crate::app::flow::FrontScreen::Keyboard(s))
            if matches!(
                s.tail,
                crate::app::flow::KeyboardTail::ChestRename
                    | crate::app::flow::KeyboardTail::SignEdit
                    | crate::app::flow::KeyboardTail::DebugCommandSearch
                    | crate::app::flow::KeyboardTail::DebugLoadoutSearch
            )
    );
    if self.light_mode != tr_core::lighting::LightMode::Color {
        // S1-E-19 wave B: the legacy engine exports from its own
        // `ProcessArea` (`LegacyLighting.cs:341-358`, wired in
        // `frame/draw.rs`); the update side only runs the per-frame
        // `Main.mapTime` countdown (`Main.cs:63522-63529`). The modern
        // `ExportToMiniMap` countdown lives inside `WorldMap::update`.
        m.tick_map_time();
    } else {
        // `Main.mapEnabled` — the export's first gate
        // (`LightingEngine.cs:248`).
        m.update_with_scene(
            &self.world,
            self.player.as_ref(),
            &self.light,
            self.settings.map_enabled,
            dt,
            Some(&self.scene_metrics),
        );
    }
    // `Main.cs:63522-63529`: `if (mapTime > 0) mapTime--; if (gameMenu)
    // mapTime = mapTimeMax;` — the decrement runs first, then a front-end
    // frame re-arms the legacy countdown every drawn frame.
    if self.menu.is_some() || (self.front.is_some() && !in_world_keyboard) {
        m.reset_map_time();
    }
    // c0169 (AUDITS3) — `PingMapLayer.Draw`'s expiry (`PingMapLayer.cs:35-46`):
    // the C# registers `Pings` in `MapIcons` (`Main.cs:378-381`), and
    // `MapIcons.Draw` runs from `DrawMap` for the style-2 overlay
    // (`Main.cs:57143`), the style-1 minimap (`:57223`) and the fullscreen
    // map (`:57528`). The 15 s expiry therefore ticks whenever any map style
    // is drawn, not only while the fullscreen map is open. Mirror the
    // draw-side gates (`frame/draw.rs`): `DrawMap`'s own `!mapEnabled ||
    // !mapReady` head (`Main.cs:56783`), `!no_hud()`, and for the minimap the
    // `!hideUI` / bestiary coverage of interface layer 16.
    let map_drawn = self.settings.map_enabled
        && self.menu.is_none()
        && self.front.is_none()
        && !crate::env::no_hud()
        && m.map_ready
        && (m.open
            || self.map_style == 2
            || (self.map_style == 1
                && !self.hide_ui
                && !self.bestiary_open
                // c1873/A07-0175: layer 12 (`IngameFancyUI.Draw` returning
                // false, `Main.cs:47386-47389`) stops the interface layer walk
                // before layer 16 Map/Minimap for every fancy-UI state, so
                // the minimap — and `PingMapLayer`'s expiry inside it —
                // does not run under the achievements/debug overlays or the
                // emote wheel (`inFancyUI`, `Main.cs:43537`) either
                // (the `fancy_ui_open` set the draw gate reads, `draw.rs`).
                && !self.achievements_open
                && !self.debug_commands_open
                && !self.debug_loadouts_open
                && !self.emotes.menu_open));
    if map_drawn {
        m.age_pings();
    }
    // `MapUpdateQueue.Update()` (`Main.cs:63566`): the edit-side
    // refresh drains through `WorldMap.UpdateType`; the changed
    // tiles re-upload (`MapRenderer.QueueChange`'s analog). The drain
    // carries `Main.sectionManager.TileLoaded` (`WorldMap.cs:81-84`).
    let changed = self.map_queue.update_with_sections(
        &self.world,
        m,
        &self.section_manager,
        Some(&self.scene_metrics),
    );
    // `MapUpdateQueue.UpdateTiles`/`UpdateAreas` (`MapUpdateQueue.cs:82`,
    // `:97`): every changed tile queues through `MapRenderer.QueueChange`
    // — the 2048-per-target threshold arms `refreshMap` (`:295-298`).
    for (x, y) in &changed {
        m.queue_change(*x, *y);
    }
    m.push_dirty(changed);
                    }
    }

    /// `Main.cs:63566-63604` — the reveal queue's driver, on the DRAW half
    /// (`DoDraw`, after `MapUpdateQueue.Update()` `:63566` — the call site
    /// is `frame/draw.rs`, W4-f46 salvage per research/84 §3): the sweep
    /// (`:63569`) gates only on `!gameMenu && !generatingWorld`, so it
    /// keeps walking while paused; only the `updateMap` consume arm
    /// (`:63590`) checks `!gamePaused`. The draw site's in-world gate
    /// implies the menu/gen gates; the staged `.map` upload (`load_map`)
    /// rides the `!Main.loadMap` gate (`:63567`). The field-borrow shape:
    /// the draw region's 55-field destructure holds `map`/`world`/
    /// `settings` out of `&mut self` reach, so the call site passes the
    /// parts; `section_manager`/`debug_unlock_map` stay disjoint `self`
    /// fields.
    pub(crate) fn map_reveal_draw(
        map: &mut Option<crate::map::WorldMap>,
        section_manager: &mut crate::map_sections::MapSections,
        debug_unlock_map: &mut i32,
        world: &tr_core::World,
        player_pos: [f32; 2],
        map_enabled: bool,
        paused: bool,
        scene: Option<&tr_core::scene::SceneMetrics>,
        r: &mut tr_render::SpriteRenderer,
        gpu: &tr_render::Gpu,
    ) {
        // `MapRenderer.checkMap` (`MapRenderer.cs:322`, inside
        // `DrawToMap_Section`): the target exists before the first paint —
        // `ensure_map_texture` is idempotent, so it arms ahead of the walk
        // even when `mapEnabled` is off (the C# sweep gates on menu/gen
        // only, `Main.cs:63569`).
        r.ensure_map_texture(gpu, world.width as u32, world.height as u32);
        // c1874: `Main.cs:63431-63435` — `if (loadMap) { refreshMap = false;
        // MapRenderer.DrawToMap(default); }` runs EARLIER in DoDraw, and with
        // `mapEnabled` DrawToMap's tail clears `loadMap` (`MapRenderer.cs:198`)
        // before the `:63567` `!loadMap` gate, so C# sweeps + consumes in the
        // same frame. Mirror it: consume the staged upload first (the port's
        // bulk write IS that `DrawToMap(default)`), then the gate blocks only
        // while the upload stays armed (`mapEnabled == false`).
        if map_enabled {
            if let Some(m) = map.as_mut() {
                if m.load_map {
                    m.refresh_map = false; // `:63433`
                    m.upload_staged_map(r, gpu, world, map_enabled);
                }
            }
        }
        if !Self::map_reveal_load_gate(map) {
            return; // `:63567`'s `!Main.loadMap` — blocks the WHOLE block
        }
        // `Main.cs:63575-63582`: the 5 ms Stopwatch window wraps the WHOLE
        // `GetNextMapDraw` + `DrawToMap_Section` body — the paint is inside the
        // timed loop, so a slow section yields fewer sections per frame (the
        // old separate unbudgeted paint loop billed only the field sweep).
        {
            let mut paint = |m: &mut crate::map::WorldMap, x: i32, y: i32| {
                // `:63581`/`Main.cs:63575`: `MapRenderer.DrawToMap_Section(x,
                // y)` — the section's row-major colour cache blits into the map
                // texture (`MapRenderer.cs:306-355`, W4-f46 salvage).
                m.draw_to_map_section(r, gpu, world, x, y);
            };
            let paint_ref: &mut dyn FnMut(&mut crate::map::WorldMap, i32, i32) = &mut paint;
            let _drawn = Self::map_reveal_sweep_fields(
                map,
                section_manager,
                debug_unlock_map,
                world,
                player_pos,
                5.0, // `:63575`'s 5 ms `Stopwatch`
                scene,
                Some(paint_ref),
            );
        }
        Self::map_reveal_consume_fields(map, section_manager, map_enabled, paused);
    }

    /// `Main.cs:63567`: the driver's `!Main.loadMap` head gate — a staged
    /// `.map` upload blocks the WHOLE block (sweep + consume). Shared by
    /// the live path and the GPU-free witness.
    pub(crate) fn map_reveal_load_gate(map: &Option<crate::map::WorldMap>) -> bool {
        map.as_ref().is_some_and(|m| !m.load_map)
    }

    /// The `updateMap` / `ChangesQueued` consumer (`Main.cs:63590-63603`),
    /// GPU-free — the driver's flag-lifecycle half; the witnesses exercise
    /// it without a renderer (the live path calls the field form directly).
    #[cfg(test)]
    pub(crate) fn map_reveal_consume(&mut self, paused: bool) {
        Self::map_reveal_consume_fields(
            &mut self.map,
            &mut self.section_manager,
            self.settings.map_enabled,
            paused,
        );
    }

    /// The field-borrow form of [`Self::map_reveal_consume`].
    pub(crate) fn map_reveal_consume_fields(
        map: &mut Option<crate::map::WorldMap>,
        section_manager: &mut crate::map_sections::MapSections,
        map_enabled: bool,
        paused: bool,
    ) {
        // `MapRenderer.DrawToMap`'s first gate (`MapRenderer.cs:130-133`):
        // `!Main.mapEnabled` returns before any queue work — the
        // `updateMap` slot still nulls (`Main.cs:63598` runs after the
        // call), but the change lists keep their entries.
        // W4-f46 salvage (research/84 §3): the C# `else if (ChangesQueued)`
        // attaches to the WHOLE `HasValue && !gamePaused` condition — a
        // paused frame with an armed `updateMap` still falls through to the
        // empty-rect draw. The old `if paused { return }` skipped it.
        let consume = map.as_ref().is_some_and(|m| m.update_map.is_some()) && !paused;
        if consume {
            // `:63592-63596`: the `refreshMap` consume rides INSIDE the
            // `updateMap.HasValue && !gamePaused` arm, BEFORE the DrawToMap
            // call — clear the flag, reset the section sweep, then draw.
            // The C# runs these regardless of `mapEnabled` (the gate is
            // inside DrawToMap).
            if map.as_ref().is_some_and(|m| m.refresh_map) {
                if let Some(m) = map.as_mut() {
                    m.refresh_map = false; // `:63594`
                }
                section_manager.clear_map_draw(); // `:63595`
            }
            if let Some(m) = map.as_mut() {
                // `MapRenderer.DrawToMap(updateMap.Value)` (`:63597`):
                // the port's texture sync rides the dirty list in
                // `prepare`; the queue half clears the change lists and
                // completes the staged upload (`MapRenderer.cs:148-160`,
                // `:196-199`).
                if map_enabled {
                    m.draw_to_map_queues();
                }
                m.update_map = None; // `:63598`
            }
        } else if map.as_ref().is_some_and(|m| m.changes_queued()) {
            // `:63600-63603`: `else if (MapRenderer.ChangesQueued)` →
            // `DrawToMap(Rectangle.Empty)` — runs while paused too (the
            // pause blocked the first arm) and whenever no rect is armed;
            // same queue drain, no area walk.
            if map_enabled {
                if let Some(m) = map.as_mut() {
                    m.draw_to_map_queues();
                }
            }
        }
    }

    /// The GPU-free STATE half of the sweep (`Main.cs:63571-63587`): mark
    /// sections drawn, unlock each while `DebugOptions.unlockMap != 0 &&
    /// SectionLoaded`, zero the option on an empty pass without a pending
    /// refresh. Returns the drawn sections for the paint wrapper; the
    /// witnesses exercise this core (no renderer needed — the live path
    /// calls the field form directly). `budget_ms`
    /// stands in for the C# `Stopwatch`'s 5 ms (`:63575`) — the driver
    /// passes 5.0; a test passes a large budget to drain the whole spiral
    /// in one call (W4-f46 salvage, research/84 §3).
    #[cfg(test)]
    pub(crate) fn map_reveal_sweep_core(&mut self, budget_ms: f64) -> Vec<(i32, i32)> {
        let pos = self
            .player
            .as_ref()
            .map(|p| [p.x, p.y])
            .unwrap_or([0.0, 0.0]);
        Self::map_reveal_sweep_fields(
            &mut self.map,
            &mut self.section_manager,
            &mut self.debug_unlock_map,
            &self.world,
            pos,
            budget_ms,
            Some(&self.scene_metrics),
            None,
        )
    }

    /// The field-borrow form of [`Self::map_reveal_sweep_core`] — the draw
    /// region's destructure holds `map`/`world` out of `&mut self` reach.
    /// `paint` is the live driver's `MapRenderer.DrawToMap_Section` body: it
    /// runs INSIDE the 5 ms window (`Main.cs:63575-63582`), the GPU-free
    /// witness passes `None`.
    pub(crate) fn map_reveal_sweep_fields(
        map: &mut Option<crate::map::WorldMap>,
        section_manager: &mut crate::map_sections::MapSections,
        debug_unlock_map: &mut i32,
        world: &tr_core::World,
        player_pos: [f32; 2],
        budget_ms: f64,
        scene: Option<&tr_core::scene::SceneMetrics>,
        mut paint: Option<&mut dyn FnMut(&mut crate::map::WorldMap, i32, i32)>,
    ) -> Vec<(i32, i32)> {
        let start = std::time::Instant::now();
        let mut num3 = 0;
        let mut drawn = Vec::new();
        while start.elapsed().as_secs_f64() * 1000.0 < budget_ms {
            let Some((x, y)) = section_manager.get_next_map_draw(player_pos) else {
                break;
            };
            // `:63577-63580`: `DebugOptions.unlockMap != 0 &&
            // Main.sectionManager.SectionLoaded(x, y)`.
            if *debug_unlock_map != 0 && section_manager.section_loaded(x, y) {
                if let Some(m) = map.as_mut() {
                    // c6395/c6396: `UpdateLighting` -> `CreateMapTile` reads
                    // the live `Main.SceneMetrics` (`MapHelper.cs:2045-2123`)
                    // — thread the frame snapshot, not `scene = None`.
                    m.unlock_section_with_scene(world, x, y, *debug_unlock_map == 2, scene);
                }
            }
            // `:63581`: `MapRenderer.DrawToMap_Section(x, y)` inside the
            // timed body — a slow paint consumes the remaining budget.
            if let Some(paint) = paint.as_deref_mut() {
                if let Some(m) = map.as_mut() {
                    paint(m, x, y);
                }
            }
            drawn.push((x, y));
            num3 += 1;
        }
        // `:63584-63587`: the exhausted sweep disarms the debug option
        // unless a refresh is still pending.
        let refresh = map.as_ref().is_some_and(|m| m.refresh_map);
        if num3 == 0 && !refresh {
            *debug_unlock_map = 0;
        }
        drawn
    }

    /// `Chest.UpdateChestFrames()` (`Main.cs:18090`): the lid animation ticks
    /// after `UpdateWorld_ServerOrClient` (`:18088`) and before
    /// `_ambientWindSys.Update()` (`:18091`) — the C# order. The eat chime
    /// (`Chest.cs:3662-3665`, `PlaySound(7, chest centre)`)
    /// plays for every cue the walk reports — the int overload
    /// consumes one case-7 `Next(-10, 11)` pitch draw on the tick's
    /// `Main.rand` (the `:18090` call site sits inside the outer
    /// `SwapRandom("DoUpdateInWorld")` block, `Main.cs:18012-18015`, so it
    /// is the `DoUpdateInWorld` stream, not the bare global one).
    /// Dormant until the eat timer's producer lands.
    fn chest_frames_phase(&mut self) {
                    // c1881 — `Chest.cs:3632-3648`: `inUseByPlayer` is set for
                    // EVERY active player's open chest (`player.chest` in
                    // `0..8000`), not only the local one. Collect the local
                    // player's `open_container()` plus every remote peer's
                    // synced `PlayerNet.chest` (`SyncPlayerChestIndex`); the
                    // banks (`< 0`) are excluded like the C# gate.
                    let local = self.open_container();
                    let mut open: Vec<i32> = Vec::with_capacity(1 + self.remote_players.len());
                    if local >= 0 {
                        open.push(local);
                    }
                    for (&id, peer) in self.remote_players.iter() {
                        if id == self.local_id {
                            continue;
                        }
                        if let Some(idx) = peer.chest {
                            let idx = idx as i32;
                            if idx >= 0 {
                                open.push(idx);
                            }
                        }
                    }
                    let eat_cues =
                        crate::chest::update_chest_frames(&mut self.world_chests, &open);
                    for j in eat_cues {
                        let (cx, cy) = self.world_chests[j].tile;
                        self.audio.play_chest_eat_sound(
                            cx as f32 * 16.0 + 16.0,
                            cy as f32 * 16.0 + 16.0,
                            self.rngs.stream(crate::app::RngKey::DoUpdateInWorld),
                        );
                    }
    }

    /// The world-branch tail's camera walks (`Main.cs:18094-18095`, S1-B-4)
    /// and `SceneState.Update` (`:18096`) — they freeze with the world step.
    fn camera_scene_tail(&mut self, dt: f32, screen: Vec2) {
                    let mut camera_state = std::mem::take(&mut self.camera_state);
                    crate::world_sim::camera::update_camera_pan(self, &mut camera_state);
                    crate::world_sim::camera::update_camera_lerp(self, &mut camera_state);
                    self.camera_state = camera_state;
                    // S1-B-3 Phase 2 (decision #5): `Main.SceneState.Update` rides
                    // the same gated tail — `DoUpdateInWorld_Inner`'s order is
                    // `UpdateCameraPan`, `UpdateCameraLerp`, `SceneState.Update`
                    // (`Main.cs:18094-18096`), so the fades freeze with the world
                    // step. M1.4-BG-18 phase 3: the fused
                    // `Main.UpdateSceneMetrics` + `Main.SceneState.Update` — the
                    // scan and the `ApplyVisuals` manage/params half; A07-0039:
                    // the `Filters.Scene.Update`/`Overlays.Scene.Update` step
                    // already ran in `frame_head`. The post branch consumes
                    // `filter_driver.output`.
                    self.phase("scene_state");
                    crate::world_sim::scene_scan::update_scene_after_filters_head(
                        self, dt, screen,
                    );
    }

    /// `Main.chatMonitor.Update()` (`Main.cs:17557`): the chat containers'
    /// `_timeLeft` decay — one tick per game update, **outside** the
    /// `DoUpdateInWorld` gate (`:17553` wraps only the world body), so it
    /// runs on stepper-blocked frames too. The `CanPauseGame` early return
    /// (`:17469-17475`) sits before it, so the in-game pause freezes the
    /// timers — the `!paused` arm. The front-end/focus returns
    /// (`:17441-17447`, `:17402-17413`) skip the whole branch already.
    /// The INPUT half (`DoUpdate_HandleChat`, `Main.cs:17434`) is a separate call
    /// in [`Self::update_world_frame`]'s pre-gate cluster (after
    /// `DoUpdate_AnimateItemIcons`, `:17426`), before the pause gates.
    fn chat_phase(&mut self) {
    self.phase("chat");
    // `RemadeChatMonitor.Update`'s width check (`RemadeChatMonitor.cs:116-125`):
    // `Main.ChatLineWidthLimit` = `(int)(screenWidth * (1f / UIScale)) - 320`
    // (`Main.cs:3035`) read with the UNSCALED `screenWidth` at the update tail
    // (`PlayerInput.SetZoom_Unscaled` `:17150` → `chatMonitor.Update`
    // `:17557`). On a change the `-1` containers are invalidated and their
    // `Refresh` re-runs `ParseMessage` on the live `Main.rand` / mouse-text
    // pulse (`ChatMessageContainer.cs:37-43,60-77`, A08-0234); fixed-width
    // containers are not touched.
    let screen = self.frame_screen();
    let ui_scale = self.settings.applied_ui_scale(screen.x, screen.y);
    let width_limit = crate::chat::chat_line_width_limit(screen.x, ui_scale);
    let font = self.lookups.ui_font.as_ref();
    self.chat.refresh_width_limit(
        width_limit,
        self.mouse_text_color,
        font,
        self.rngs.global(),
    );
    // `RemadeChatMonitor.Update` (`:115-129`): every container's
    // `ChatMessageContainer.Update` (`ChatMessageContainer.cs:45-52`) —
    // the 600-tick corner-visibility countdown.
    self.chat.decay();
    }

    /// The gfx-quality budgets (`Main.cs:17329-17388`, S1-B-6).
    fn gfx_quality_apply(&mut self) {
    self.phase("gfx_quality");
    // The gfx-quality budgets (`Main.cs:17329-17388`, S1-B-6): the
    // `qaStyle` overrides, `maxDustToDraw`, `Gore.goreTime`, the
    // liquid pass pair and the legacy render phases.
    let mut gfx = std::mem::take(&mut self.gfx_quality);
    gfx.apply(self);
    self.gfx_quality = gfx;
    // E6-11: `Main.gfxQuality` feeds the waterfall scan/draw budgets
    // (`WaterfallManager.cs:116-117`/`:952`).
    self.waterfall.set_gfx_quality(self.gfx_quality.quality);
    }

    /// `Main.DoUpdate_AnimateBackgrounds` (`Main.cs:17327`): the four
    /// forest-set hill animators, right before the gfx-quality budgets
    /// (`:17329-17332`) — outside the pause gate, like the C#. a13-frame-02-3: the
    /// call sits ABOVE the focus return (`Main.cs:17400-17413`) too, so
    /// `frame()` runs it on a focus-paused frame as well.
    pub(super) fn animate_backgrounds_phase(&mut self) {
    self.phase("animate_backgrounds");
    self.update_animate_backgrounds();
    }

    /// The in-world branch, phase by phase in the C#'s order — the
    /// orchestrator the S1-B-1 order pin walks. Every gate arm is the
    /// branch's own, unchanged.
    pub(super) fn update_world_frame(&mut self, dt: f32, screen: Vec2) {
        // A08-0184: the fullscreen-map close claim (`Main.cs:56893`/`:57560`
        // `mouseInterface = true`) covers the remainder of the closing frame's
        // update and draw only — the next update starts clean, like the C#
        // `DoDraw` head clearing `mouseInterface = false` (`Main.cs:63516`).
        self.fullmap_close_mouse_claim = false;
        // A07-0176: `UpdateCreativeGameModeOverride` (`Main.cs:17122`) and
        // the `BlockInteractionWithProjectiles` decrement (`:17124-17127`)
        // moved up to `frame_head`, ahead of the capture/focus/menu returns.
        // c27578 — the Journey `SpawnRateSliderPerPlayerPower` state the
        // tombstone 85 ghost roll reads (`WorldGen.cs:44156-44171`).
        self.world.journey_spawn_rate = (self.world.game_mode == 3).then(|| {
            let idx = self.local_id as usize;
            (
                self.creative_powers.spawn_rate_disabled_for(idx),
                self.creative_powers.spawn_rate_multiplier_for(idx),
            )
        });
        // F-09a: `Main.Update()`'s `UpdateAudio()` (`Main.cs:17319`) runs in
        // the update head, BEFORE the entity phases and before
        // `AnimateBackgrounds` — the music ladder's `Main.rand` draws keep
        // their C# stream position ahead of every player/NPC draw.
        self.music_phase(screen);
        // F-10: `DoUpdate_AnimateBackgrounds` (`Main.cs:17327`) precedes the
        // gfx-quality budgets (`:17329-17388`), `reforgeCooldown--`
        // (`:17396-17399`) and `AnimateTiles` (`:17425`).
        self.animate_backgrounds_phase();
        // F-09: the gfx-quality budgets (`Main.cs:17329-17388`) are computed
        // long before the entity phase, so this frame's `dust_phase` reads the
        // SAME-frame `maxDustToDraw` instead of the previous frame's.
        self.gfx_quality_apply();
        // `Main.reforgeCooldown--` (`Main.cs:17396-17399`): once per update
        // ABOVE the focus return (`:17402-17413`) and the pause gate.
        self.phase("reforge_cooldown");
        if self.reforge_cooldown > 0 {
            self.reforge_cooldown -= 1;
        }
        // F-04: `SkyManager.Instance.Update` (`Main.cs:17414`) is pre-gate and
        // runs BEFORE `DoUpdate_AnimateWaterfalls` (`:17423`) and `AnimateTiles`
        // (`:17425`) — the C# order.
        self.event_skies_phase(dt);
        // A05-0156 / `Main.cs:17415-17418`: `if (!gamePaused)
        // EmoteBubble.UpdateAll();` is pre-gate, right after
        // `SkyManager.Instance.Update` (`:17414`) and above CanPauseGame
        // (`:17469`) / the world-step gate (`:17553`). `game_paused` still
        // holds the previous frame's `Main.gamePaused` here (the pause gate
        // writes it later), so stepper-blocked frames tick the bubbles too.
        if !self.game_paused {
            self.emotes.update_all();
        }
        self.waterfalls_phase(dt);
        // `Main.AnimateTiles` (`Main.cs:17425`) — the pre-gate Animate
        // cluster, right after `DoUpdate_AnimateWalls` (`:17422`); the
        // waterfall pass above stands in for the walls animator's slot.
        self.animate_tiles_phase(dt);
        // `DoUpdate_AnimateItemIcons` (`Main.cs:17004-17014`, call `:17426`) —
        // the 5644 scrying orb's `DrawAnimationScryingOrb.Update` on
        // `Main.rand`, right after `AnimateTiles` (`:17425`).
        self.animate_item_icons_phase();
        // c1884/c1885 — `DoUpdate_HandleInput` / `DoUpdate_HandleChat`
        // (`Main.cs:17433-17434`) run AFTER `AnimateTiles` (`:17425`) /
        // `DoUpdate_AnimateItemIcons` (`:17426`) and BEFORE
        // `CheckInvasionProgressDisplay` (`:17458`). The scroll poll and the
        // Backspace repeat machine keep ticking under an auto-pause (F8): the
        // chat blinker rides the draw (`DrawPlayerChat`, `Main.cs:42017-42031`),
        // not this update; the container decay stays in `chat_phase`.
        self.chat.input_tick();
        // `RemadeChatMonitor.DrawChat`'s hover/click tail (`:98-107`): the
        // chat snippet under the pointer sets mouseInterface / HoverItem and
        // opens an achievement on a click.
        self.update_chat_interaction();
        // The interface handlers (`Main.Draw`'s `DrawInterface` / `DrawMap`)
        // are DoDraw-side in C# (`Main.cs:63536`-`:64188`), i.e. after the
        // whole `DoUpdate`, so `UpdateAudio`'s `Main.rand` draws (`:17319`)
        // and the pre-gate animate cluster's draws precede the click
        // handlers' `rngs.global()` draws (c1884 — the cluster used to run
        // before `music_phase`, reversing the global stream order).
        self.in_world_click_cluster();
        // `Main.CheckInvasionProgressDisplay()` (`Main.cs:17458`): the
        // near-scan + the report refresh run ABOVE the pause gate and BEFORE
        // `UpdateWindyDayState` (`:17460`).
        crate::world_sim::npcs::check_invasion_progress_display(self);
        // F-03: `Main.UpdateWindyDayState` (`Main.cs:17460`) is pre-gate too.
        self.windy_day_phase();
        // c1892 — `Main.cs:17461-17464`: `if (netMode == 2) { cloudAlpha =
        // maxRaining; }` runs right after `UpdateWindyDayState` (`:17460`)
        // and before `CanPauseGame` (`:17469`): the host (`NetRole::Host` =
        // netMode 2) snaps its visible cloud intensity to the event target
        // every update (the draw-side ramp never runs on a server).
        if matches!(self.net, crate::app::NetRole::Host(_)) {
            self.rain.snap_cloud_alpha_to_max_raining();
        }
        // c1898 — `Main.cs:17465-17468`: `if (netMode == 1)
        // TrySyncingMyPlayer();` runs every update BEFORE `CanPauseGame`
        // (`:17469`) and BEFORE the `ShouldUpdateEntities()` /
        // `WorldUpdateStepper.ShouldUpdateWorld()` gate (`:17553`). Hoist the
        // client's 60 Hz player-state cadence + outbox drain here so paused and
        // stepper-blocked client frames still sync the clone like the C#;
        // `net_tick` skips its own copy for the frame consumed below.
        self.client_player_presync(dt);
        // `Main.CanPauseGame` (`Main.cs:17469`): the pause gate AFTER the
        // sky/windy pre-gate cluster, exactly as the C#.
        let paused = self.in_world_pause_gates();
        let step_allowed = self.in_world_step_gate(paused);
        if !paused {
            // F-05: `AmbienceServer.Update` (`Main.cs:17489`, body `:17491`)
            // runs BEFORE the flash decay / LocalGolfState.Update / MakeRain /
            // updateCloudLayer / UpdateWeather (`:17493-17506`).
            self.ambience_phase(dt);
            // F-06a: `Rain.MakeRain`/`updateCloudLayer`/`UpdateWeather`/clouds
            // are pre-gate and now BEFORE the entity step, so the players/NPCs
            // read the weather state C# has already advanced. The
            // `Main.UpdateTime` half moved to `time_phase` (F-06b).
            self.weather_cluster(dt, screen);
            // c21304 — `Main.snowing()` (`Main.cs:17513`) and
            // `Sandstorm.EmitDust()` (`:17522`): every UNPAUSED update, ABOVE
            // the stepper gate (`:17553`) and BEFORE `DoUpdateInWorld`
            // (`:17555` -> `UpdateWorld_Dust` `:18063-18066` ->
            // `Dust.UpdateDust` `:18335`). They used to ride the step-gated
            // `camera_scene_tail` after `dust_phase` — one sim pass late and
            // missing every stepper-blocked frame.
            self.phase("weather_dust");
            crate::world_sim::scene_scan::emit_weather_dust(self, screen);
        }
        if step_allowed {
            self.world_step_head();
            // F-01: `Player.Update` + `ItemCheck` (the `editing` phase) run in
            // the first entity phase (`Main.cs:17754-17757`/`:17840`).
            self.players_phase(dt, screen);
            // F-08/F-14 run inside `update_npcs`'s head (spawn, then the
            // pressure-plate wake-up) before the AI cycle.
            self.npcs_phase(dt);
            // A5-C0015 — `Main.cs:18253-18256` / `:18328-18331` / `:18354`:
            // the `netMode == 2` early-outs belong to the dedicated server
            // only. `NetRole::Host` also carries the Host & Play human, whose
            // process is a netMode-1 client (`Netplay.StartTcpClient`,
            // `Main.cs:53415`) with the local player, so gate on `server_only()`
            // (Host with no local player) instead of the role alone; only a
            // dedicated server skips the visual pools, while a single player,
            // a client and Host & Play all walk them.
            let server_only = self.server_only();
            if !server_only {
                self.gores_phase();
            }
            self.projectiles_phase(dt);
            self.items_phase(dt);
            if !server_only {
                self.dust_phase(dt);
            }
            // F-02: `UpdateWorld_FloatingText` (`Main.cs:18073`) after Dust,
            // before `UpdateWorld_Time` (`:18077`).
            if !server_only {
                self.floating_text_phase(screen);
            }
            self.time_phase(dt);
            // `Main.cs:18079`: `tileSolid[379] = true` after `UpdateWorld_Time`
            // and BEFORE the `if (!gameMenu || netMode == 2)` WorldGen gate
            // (`:18080`). The bubble re-arm is unconditional, so a client
            // (`netMode == 1`, which skips the WorldGen/liquid half below)
            // still restores it; the old restore lived only in
            // `LiquidSystem::update_world_tick`, which a client never reaches.
            self.liquids.set_bubble_solid(true);
            // `A06-0023`: mirror the re-arm onto the live World slot so the
            // WorldGen half and the entity collision reads agree.
            self.world.tile_solid_379 = true;
            // `UpdateWorld_WorldGenAndInvasion` returns on a client
            // (`Main.cs:18101-18104`): the WorldGen group is local/server
            // only, so a client never runs wiring/tile-entities/lunar/liquid/
            // growth. The `net_phase` sync below still runs on both roles.
            if !self.is_client() {
                self.wiring_phase(dt);
                self.tile_entities_phase(dt);
                // F-15: `WorldGen.UpdateLunarApocalypse` (`WorldGen.cs:72279`).
                self.lunar_apocalypse_phase();
                self.liquids_phase(dt);
                self.growth_phase(dt);
                // Audit 4 c25687 — `UpdateWorld_WorldGenAndInvasion`
                // (`Main.cs:18379-18390`): `UpdateInvasion()` sits right after
                // `WorldGen.UpdateWorld()` and the whole method returns on
                // `netMode == 1`. Moved out of the UpdateNPCs pass.
                crate::world_sim::npcs::update_invasion_state(self);
            }
            // `Main.UpdateWorld_ServerOrClient` (`Main.cs:18086-18089`): the
            // net sync after `WorldGen.UpdateWorld`, on the step gate.
            self.net_phase(dt);
            // `Main.cs:18090`: `Chest.UpdateChestFrames()` runs after the
            // `UpdateServerOrClient` scope and BEFORE `_ambientWindSys.Update()`
            // (`:18091`), so the chest eat chime's pitch draw precedes the
            // wind-gore `Main.rand` draws.
            self.chest_frames_phase();
            // `Main.cs:18091` — `_ambientWindSys.Update()`: after the
            // `UpdateServerOrClient` scope, before the camera walks.
            self.ambient_wind_phase();
            // `Main.cs:18092-18093` — `TilesRenderer.Update()` +
            // `WallsRenderer.Update()`: the step-gated tail between the
            // ambient wind system and the camera walks (`:18094-18096`).
            self.tiles_renderer_phase(dt);
            // `SceneState.cs:106`: the party-sky opacity walk is the
            // `SceneState.Update` producer, so it rides the world tick — ahead
            // of the tail's `update_scene` (which clears `skipTransitions`).
            self.party_opacity_phase();
        }
        // A10-0069: `StartSlimeRain`/`StopSlimeRain` (`UpdateTime`, NPC/item
        // passes) touch `World.slime_rain` inside the world step above, i.e.
        // after this frame's `event_skies_phase`; sync the SlimeSky edge here
        // so the C# `SkyManager.Activate("Slime")` lands on the same frame's
        // draw instead of one frame late.
        self.slime_sky_edge_sync();
        // W4-f46 salvage (research/84 §3): the reveal driver
        // (`Main.cs:63566-63604`) sits in `DoDraw`, after
        // `MapUpdateQueue.Update()` (`:63566`) - the call moved to the
        // draw half (`frame/draw.rs`, ahead of `WorldMap::prepare`).
        if step_allowed {
            self.camera_scene_tail(dt, screen);
        }
        // `Main.chatMonitor.Update()` (`Main.cs:17557`) runs at the tail of
        // `DoUpdate`, right after the gated `DoUpdateInWorld` (`:17553-17555`),
        // under the `!paused` arm — so chat precedes the `DoDraw` map block.
        if !paused {
            self.chat_phase();
        }
        // c0111: `ConsumeAllMainThreadActions` (`Main.cs:17063-17065`) runs
        // after `DoUpdate`: the ambience spawns the scheduler queued
        // (`NetAmbienceModule.QueueMainThreadAction`) construct here from the
        // post-step player/wind/time state.
        // A09-0314 / `AmbienceServer.cs:199-202`, `NetManager.cs:99-104`: the
        // `NetAmbienceModule` broadcast leaves immediately after the entity is
        // constructed (same frame as `ConsumeAllMainThreadActions`), not on
        // the 10 Hz `net_timer`.
        self.ambience_spawn_drain();
        self.flush_ambience_spawns();
        // B2/F4 + c1472: `Main.mapTime--` (`Main.cs:63522-63529`),
        // `MapUpdateQueue.Update()` (`:63566`) and the map export live in
        // `DoDraw`, so they are not part of this update body — `frame()` calls
        // `map_phase` on every drawn frame (focus-paused, capturing and
        // front/menu frames included; `Main.DoDraw` has no update-side gate).
    }

    /// The draw-half pre-snapshot spine (S1-B-8 phase 2): the drawn-flag,
    /// the surface-background cross-fade and the single draw-time camera walk
    /// (the C#'s named steps between the world branch and the draw region,
    /// `Main.cs:63536`). The net receive (`poll_net` / `net_interp_tick`) is
    /// NOT here: `Netplay.UpdateInMainThread` (`Main.cs:17170`) consumes the
    /// packets at the top of the update, so `frame()` owns it. The pure field
    /// snapshots between them stay inline in the orchestrator — they are the
    /// draw region's borrow scaffolding, consumed below; the spine's statements
    /// are state-disjoint from them, so the consolidation is a no-op (the
    /// screenshot pairs prove it).
    pub(super) fn draw_half_pre_snapshots(&mut self, _dt: f32) {
    // `WorldUpdateStepper.DrawnThisUpdate = true` (`Main.cs:64189`) sits at
    // the END of `DoDraw`, AFTER the draw passes — not at the draw-half head.
    // The W4-g13 dust emitters read `FocusHelper.Allow*` (= `!DrawnThisUpdate`)
    // DURING the draw, so the mark must stay clear until the passes finish;
    // `frame()` sets it right after `draw_region` returns (the C# position).
    if self.is_client() && self.frame_count == 90 {
        if let Some((x, y)) = crate::env::net_edit() {
            self.request_edit(x, y, 0, 0);
            log::info!("net edit requested at {x},{y}");
        }
    }
    // `Main.DrawBG`: advance the surface-background cross-fade once per drawn
    // frame, exactly where the original runs it (inside the draw pass).
    // E6-12: sample the C# find flag before DrawBG decrements the counter.
    let waterfall_forced = self.bg_instant == 10;
            // `Main.DoDraw_UpdateCameraPosition` (`Main.cs:62590-62649`, S1-B-4):
            // the camera snaps/lerps/clamps at DRAW time, ahead of every read
            // this frame's render makes of it — the update half above kept the
            // previous frame's position (the C#'s update reads it too).
            // E6-7: the C# calls it ONCE (`Main.cs:63536`); the old duplicate
            // pair doubled the lerp/decay rate.
            let mut camera_state = std::mem::take(&mut self.camera_state);
            crate::world_sim::camera::update_camera_at_draw(self, &mut camera_state);
            self.camera_state = camera_state;
            // c1903/c1904: `Main.DrawBG` (`Main.cs:65697-65770`, called from
            // DoDraw after `DoDraw_UpdateCameraPosition` at `:63536` and
            // `FindWaterfalls` at `:63545`) computes the preferred forest BG
            // style from the UPDATED camera and decrements
            // `instantBGTransitionCounter`; run the cross-fade here, with the
            // `waterfall_forced` sample already taken before the decrement.
            self.update_bg_visibility();
            // `Main.cs:63545`: `FindWaterfalls(instantBGTransitionCounter ==
            // 10)` right after the draw-time camera update (E6-12 — the scan
            // now runs once per drawn frame, not on the 60 Hz accumulator).
            let (sw, sh) = self.screen_size();
            crate::world_sim::liquids::find_waterfalls_at_draw(
                self,
                glam::Vec2::new(sw, sh),
                waterfall_forced,
            );
            // `ChildSafety.Disabled = GoreVisualsAllowed` (`Main.cs:4101`,
            // `:4349`): the gate follows the same live settings copy the cursor
            // tint reads — synced before the chest reads below pin `&mut self`
            // out of reach.
            let menu_blood = self.menu.as_ref().map(|m| m.settings.blood);
            self.sync_child_safety(menu_blood);
    }
}

#[cfg(test)]
mod w4_e18_reveal_driver_tests {
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::App;
    use crate::map::WorldMap;
    use crate::map_sections::MapSections;

    /// A 400x300 world → a 2x2 section grid (`WorldGen.cs:7150`), with the
    /// map live and a player parked in section (0,0).
    fn rig() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("reveal".into(), 400, 300);
        app.section_manager = MapSections::new(400, 300);
        app.map = Some(WorldMap::new(&app.world));
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 50.0 * 16.0;
        p.y = 50.0 * 16.0;
        app.player = Some(p);
        app
    }

    /// W4-e18 first half (written, not run — code-only): the sweep
    /// (`Main.cs:63575-63583`) walks `GetNextMapDraw` and marks each section
    /// drawn; with `DebugOptions.unlockMap != 0` it reveals every loaded
    /// section (`:63577-63580`). The 2x2 grid exhausts in one 5 ms pass —
    /// the option zeroes only on the NEXT pass, where `num3 == 0`
    /// (`:63584-63587`): the frame that draws the last sections keeps it.
    #[test]
    fn w4_e18_the_sweep_walks_and_reveals_every_loaded_section() {
        let mut app = rig();
        app.debug_unlock_map = 1; // the flat-255 mode
        let drawn = app.map_reveal_sweep_core(10_000.0);
        assert_eq!(drawn.len(), 4, "the 2x2 grid drains in one call");
        assert_eq!(drawn[0], (0, 0), "the player's section draws first");
        assert_eq!(app.section_manager.sections_left(), 0);
        // All four sections drawn + revealed.
        for y in 0..2 {
            for x in 0..2 {
                assert!(app.section_manager.map_section_drawn(x, y));
            }
        }
        let m = app.map.as_ref().unwrap();
        assert!(m.tiles.iter().any(|t| t.light > 0), "the unlock arm revealed");
        // The pass that drew the last sections had num3 > 0 — the option
        // stays armed until an empty pass (`:63584`).
        assert_eq!(app.debug_unlock_map, 1);
        assert!(app.map_reveal_sweep_core(10_000.0).is_empty());
        assert_eq!(app.debug_unlock_map, 0, "the empty pass zeroes it");
    }

    /// W4-e18 first half (written, not run — code-only): an EMPTY sweep pass
    /// does NOT zero `DebugOptions.unlockMap` while a refresh is pending
    /// (`:63584`'s `&& !Main.refreshMap`); clearing the refresh lets the
    /// next empty pass zero it.
    #[test]
    fn w4_e18_a_pending_refresh_keeps_the_debug_option_armed() {
        let mut app = rig();
        app.debug_unlock_map = 2;
        app.map_reveal_sweep_core(10_000.0); // exhaust the 2x2 grid
        app.map.as_mut().unwrap().refresh_map = true;
        app.map_reveal_sweep_core(10_000.0); // num3 == 0, but the refresh holds
        assert_eq!(app.debug_unlock_map, 2, "the refresh holds the option");
        app.map.as_mut().unwrap().refresh_map = false;
        app.map_reveal_sweep_core(10_000.0);
        assert_eq!(app.debug_unlock_map, 0, "no refresh → the empty pass zeroes");
    }

    /// W4-e18 first half (written, not run — code-only): the `updateMap`
    /// consume (`Main.cs:63590-63598`) — with `refreshMap` armed it clears
    /// the flag and resets the section sweep (`ClearMapDraw`, `:63594-63595`)
    /// BEFORE the draw, then nulls `updateMap` (`:63598`). The reset refills
    /// the budget so the next sweep re-walks from the player's section.
    #[test]
    fn w4_e18_the_refresh_consume_resets_the_sweep_and_nulls_update_map() {
        let mut app = rig();
        // Exhaust the sweep first so the reset is observable.
        app.map_reveal_sweep_core(10_000.0);
        assert!(app.section_manager.map_section_drawn(0, 0));
        let m = app.map.as_mut().unwrap();
        m.refresh_map = true;
        m.update_map = Some([40, 40, 100, 60]);
        app.map_reveal_consume(false);
        let m = app.map.as_ref().unwrap();
        assert!(!m.refresh_map, "`:63594`");
        assert!(m.update_map.is_none(), "`:63598`");
        // ClearMapDraw refilled the budget + cleared the drawn bits.
        assert!(!app.section_manager.map_section_drawn(0, 0));
        assert_eq!(app.section_manager.sections_left(), 4, "the budget refilled");
    }

    /// W4-e18 first half, EXTENDED by the W4-f46 union (written, not run —
    /// code-only, research/84 §7): while paused the sweep still runs
    /// (`:63569` gates only menu/gen) but the `updateMap` consume is
    /// skipped (`:63590`'s `!Main.gamePaused`) — the slot stays armed and
    /// `refreshMap` is not consumed. The `else if (ChangesQueued)` arm
    /// (`:63600-63603`) attaches to the WHOLE condition: a paused frame
    /// with queued changes STILL drains them (the f46 fall-through).
    #[test]
    fn w4_e18_paused_skips_the_consume_but_not_the_sweep() {
        let mut app = rig();
        let m = app.map.as_mut().unwrap();
        // Queue FIRST: `QueueChange` is a no-op while `refreshMap` is
        // armed (`MapRenderer.cs:290`), so the entry must land before it.
        m.queue_change(50, 50); // a pending change in target (0,0)
        m.refresh_map = true;
        m.update_map = Some([40, 40, 100, 60]);
        app.map_reveal_sweep_core(10_000.0);
        app.map_reveal_consume(true);
        // The sweep walked (sections drawn) ...
        assert!(app.section_manager.map_section_drawn(0, 0));
        // ... but the consume arm did not run.
        let m = app.map.as_ref().unwrap();
        assert!(m.refresh_map, "the paused consume is skipped");
        assert!(m.update_map.is_some(), "the slot stays armed");
        // ... and the ChangesQueued else-arm DID run while paused: the
        // queue drained, the draw tail completed (`MapRenderer.cs:196`).
        assert!(!m.changes_queued(), "the paused else-arm drains the queues");
        assert!(m.map_ready, "the else-arm's DrawToMap tail ran");
    }

    /// W4-e18 first half (written, not run — code-only): the staged `.map`
    /// upload gate (`Main.cs:63567`'s `!Main.loadMap`) blocks the sweep +
    /// consume while `load_map` is still armed. c1874: `Main.cs:63431-63435`
    /// already ran `refreshMap = false; MapRenderer.DrawToMap(default)` BEFORE
    /// the gate, so with `mapEnabled` the driver consumes the staged upload
    /// (`WorldMap::upload_staged_map`, whose tail clears `load_map`,
    /// `MapRenderer.cs:198`) ahead of reading this predicate; the predicate
    /// itself still refuses until the tail lifts `load_map`.
    #[test]
    fn w4_e18_the_load_map_gate_blocks_the_driver() {
        let mut app = rig();
        let m = app.map.as_mut().unwrap();
        m.load_map = true;
        m.update_map = Some([40, 40, 100, 60]);
        // The gate predicate refuses — the driver returns before BOTH
        // halves (the GPU wrapper's first `if` reads this same fn).
        assert!(!App::map_reveal_load_gate(&app.map), "`:63567`'s !Main.loadMap");
        assert!(!app.section_manager.map_section_drawn(0, 0), "no sweep");
        assert!(app.map.as_ref().unwrap().update_map.is_some(), "no consume");
        // The tail's `loadMap = false` (`MapRenderer.cs:198`) lifts it.
        app.map.as_mut().unwrap().draw_to_map_queues();
        assert!(App::map_reveal_load_gate(&app.map), "the draw tail lifts the gate");
    }

    /// W4-e18 first half (written, not run — code-only): `DrawToMap`'s first
    /// gate is `Main.mapEnabled` (`MapRenderer.cs:130-133`). With the map
    /// disabled the `refreshMap` consume still runs (`Main.cs:63592-63596`
    /// sits OUTSIDE DrawToMap) and `updateMap` still nulls (`:63598` runs
    /// after the call), but the change lists keep their entries — the
    /// queue drain is skipped.
    #[test]
    fn w4_e18_map_disabled_skips_the_queue_drain_but_not_the_refresh_consume() {
        let mut app = rig();
        app.settings.map_enabled = false;
        let m = app.map.as_mut().unwrap();
        // Queue before arming the refresh: `QueueChange` is a no-op while
        // `refreshMap` is armed (`MapRenderer.cs:290`).
        m.queue_change(50, 50); // a pending change in target (0,0)
        m.refresh_map = true;
        m.update_map = Some([40, 40, 100, 60]);
        assert!(m.changes_queued());
        app.map_reveal_consume(false);
        let m = app.map.as_ref().unwrap();
        assert!(!m.refresh_map, "the refresh consume runs regardless");
        assert!(m.update_map.is_none(), "`:63598` nulls after the call");
        assert!(m.changes_queued(), "the disabled DrawToMap keeps the lists");
        // Enabling lets the next consume drain them.
        app.settings.map_enabled = true;
        app.map.as_mut().unwrap().update_map = Some([40, 40, 100, 60]);
        app.map_reveal_consume(false);
        assert!(!app.map.as_ref().unwrap().changes_queued());
    }
}

/// F207 (AUDIT 3) witnesses for the `app/frame/world.rs` clusters.
#[cfg(test)]
mod fix_f207_tests {
    use crate::app::flow::front_flow_tests::{flow_app, install_frame_world};
    use crate::creative::{PowerId, PowerState};
    use crate::player::Player;

    fn in_world_app() -> crate::app::App {
        let mut app = flow_app(None, vec![], vec![]);
        install_frame_world(&mut app);
        app.player = Some(Player::spawn(&app.world));
        app
    }

    /// c0160 — `Main.cs:18033` clears `tileSolid[379]` at the tick head and
    /// `:18079` re-arms it unconditionally after `UpdateWorld_Time`, BEFORE
    /// the `!gameMenu || netMode == 2` gate (`:18080`). The port restores it
    /// in `update_world_frame`, so a client (whose WorldGen/liquid half is
    /// skipped, `:18101-18104`) and a full entity half both leave 379 solid.
    #[test]
    fn fix_f207_bubble_379_is_rearmed_before_the_client_gate() {
        let mut app = in_world_app();
        let mut bubble = tr_core::Tile {
            kind: 379,
            ..Default::default()
        };
        bubble.flags |= tr_core::tile::FLAG_ACTIVE;
        assert!(
            app.liquids.tile_is_solid(&bubble),
            "stock tileSolid[379] is true (`Main.cs:9468`)"
        );
        app.world_step_head();
        assert!(
            !app.liquids.tile_is_solid(&bubble),
            "`Main.cs:18033`: the entity half runs with 379 non-solid"
        );
        app.frame();
        assert!(
            app.liquids.tile_is_solid(&bubble),
            "`Main.cs:18079`: 379 is re-armed after UpdateWorld_Time"
        );
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean
        // The restore must sit AFTER `UpdateWorld_Time` and BEFORE the
        // client-gated WorldGen half (`Main.cs:18079` vs `:18080`), which is
        // the arm a client (`netMode == 1`) actually reaches — the runtime
        // frame above cannot observe that separation on a single-player app
        // (its liquid phase re-arms too). The needles are assembled at run
        // time so this test's own source never matches the scan.
        let src = include_str!("world.rs");
        // c1905: scope the pin to the `update_world_frame` body and require a
        // unique needle occurrence (global `str::find` hits the first textual
        // occurrence anywhere in the file, including comments/other fns).
        let u = src
            .find("pub(super) fn update_world_frame")
            .expect("update_world_frame");
        let u_end = src[u..]
            .find("pub(super) fn draw_half_pre_snapshots")
            .expect("draw_half_pre_snapshots")
            + u;
        let body = &src[u..u_end];
        let time_needle = ["self.time_phase", "(dt);"].concat();
        let restore_needle = ["self.liquids.set_bubble_solid", "(true);"].concat();
        let gate_needle = ["self.wiring_phase", "(dt);"].concat();
        let at = |needle: &str| {
            assert_eq!(
                body.matches(needle).count(),
                1,
                "needle must occur exactly once in update_world_frame: {needle}"
            );
            body.find(needle).expect("needle in update_world_frame")
        };
        let time = at(time_needle.as_str());
        let restore = at(restore_needle.as_str());
        let gate = at(gate_needle.as_str());
        assert!(
            time < restore && restore < gate,
            "`Main.cs:18079` tileSolid[379] = true sits after UpdateWorld_Time and before the `:18080` client gate"
        );
    }

    /// c0166 — `Main.cs:17489`: `if ((dedServ || (netMode != 1 && !gameMenu &&
    /// !gamePaused)) && AmbienceServer != null) AmbienceServer.Update();` —
    /// the server-side scheduler is skipped on a client (`netMode == 1`).
    /// c0104/c1863 — `SkyManager.update` (`Main.cs:17414`) has no netMode gate
    /// and runs BEFORE `UpdateWindyDayState` (`Main.cs:17460`), so the entity
    /// walk (`amb.update_entities`) lives in the pre-gate `event_skies_phase`
    /// slot ahead of `windy_day_phase`; the scheduler
    /// (`ambience.update_scheduler_phase`) stays in `ambience_phase` behind
    /// `!is_client`.
    #[test]
    fn fix_f207_ambience_server_update_skips_clients() {
        let src = include_str!("world.rs");
        // c1905: scope calls to the `update_world_frame` body, bodies to their
        // own fn slices, require unique needle matches, and check that the
        // scheduler call sits INSIDE the `if !is_client` block (brace nesting,
        // not a position in the rest of the file).
        let u = src
            .find("pub(super) fn update_world_frame")
            .expect("update_world_frame");
        let u_end = src[u..]
            .find("pub(super) fn draw_half_pre_snapshots")
            .expect("draw_half_pre_snapshots")
            + u;
        let frame_body = &src[u..u_end];
        let skies_needle = ["pub(super) fn event_skies_phase", "(&mut self, dt: f32)"].concat();
        let next_fn_needle = ["fn party_opacity_phase", "(&mut self)"].concat();
        let phase_needle = ["fn ambience_phase", "(&mut self, dt: f32)"].concat();
        let phase_end_needle = ["fn collect_ambience_players", "(&self)"].concat();
        let call_skies_needle = ["self.event_skies_phase", "(dt);"].concat();
        let call_windy_needle = ["self.windy_day_phase", "();"].concat();
        let gate_needle = ["if !is_client", " {"].concat();
        let entities_needle = ["amb.update_entities", "(dt, &ctx);"].concat();
        let update_needle = ["ambience.update_scheduler_phase", "(dt, &ctx, ambience_rng);"].concat();
        let only = |body: &str, needle: &str, what: &str| {
            assert_eq!(
                body.matches(needle).count(),
                1,
                "{what}: needle must occur exactly once: {needle}"
            );
            body.find(needle).expect(what)
        };
        let skies = src.find(skies_needle.as_str()).expect("event_skies_phase");
        let next_fn = src.find(next_fn_needle.as_str()).expect("party_opacity_phase");
        let phase = src.find(phase_needle.as_str()).expect("ambience_phase");
        let phase_end = src[phase..]
            .find(phase_end_needle.as_str())
            .expect("collect_ambience_players")
            + phase;
        let call_skies = only(frame_body, call_skies_needle.as_str(), "event_skies_phase call");
        let call_windy = only(frame_body, call_windy_needle.as_str(), "windy_day_phase call");
        let skies_body = &src[skies..next_fn];
        let entities = only(skies_body, entities_needle.as_str(), "amb.update_entities call");
        let ambience_body = &src[phase..phase_end];
        let gate = only(ambience_body, gate_needle.as_str(), "scheduler branch");
        let update = only(
            ambience_body,
            update_needle.as_str(),
            "ambience.update_scheduler_phase call",
        );
        // Brace-match the `if !is_client {` block and require the scheduler call
        // inside it (nesting, not a global index order).
        let open = gate + ambience_body[gate..].find('{').expect("gate brace");
        let mut depth = 0i32;
        let mut close = open;
        for (i, c) in ambience_body[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = open + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        assert!(
            update > open && update < close,
            "c1905: ambience.update_scheduler_phase must sit INSIDE the `if !is_client` block"
        );
        assert!(
            entities < skies_body.len(),
            "c0104: the entity walk (`amb.update_entities`) sits inside the pre-gate `event_skies_phase` (the `SkyManager.Update` `Main.cs:17414` slot)"
        );
        assert!(
            call_skies < call_windy,
            "c0104: `event_skies_phase` runs BEFORE `windy_day_phase` (`Main.cs:17460`)"
        );
        assert!(
            gate < update,
            "`Main.cs:17489`: only AmbienceServer.Update (ambience.update_scheduler_phase) is gated on !is_client(); the `:17414` entity walk ticks on clients too"
        );
    }

    /// c0167 — `SkyManager.Update` (`SkyManager.cs:26`) reads `Main.dayRate`
    /// (folded by `Main.UpdateTimeRate`, `Main.cs:6199-6219`), not the bare
    /// `World::day_rate()`. With the creative 5x slider, `max(1, dayRate)`
    /// walks the sandstorm sky five times per call.
    #[test]
    fn fix_f207_event_skies_walk_the_folded_main_day_rate() {
        let mut app = in_world_app();
        app.creative_powers
            .set(PowerId::TimeRate, PowerState::Slider(5.0));
        assert_eq!(crate::world_sim::weather::weather_day_rate(&app), 5);
        app.sandstorm_sky.activate();
        // 5 iterations of 0.1: opacity 0 -> 0.5.
        app.event_skies_phase(0.1);
        // Back to 1x; deactivate and fade 0.3 in one iteration: 0.5 - 0.3 =
        // 0.2 stays active. The unfolded World::day_rate() == 1 would have
        // left 0.1 after the first call and deactivated on the fade.
        app.creative_powers
            .set(PowerId::TimeRate, PowerState::Slider(1.0));
        app.sandstorm_sky.deactivate();
        app.event_skies_phase(0.3);
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean
        assert!(
            app.sandstorm_sky.is_active(),
            "SkyManager.Update walks max(1, Main.dayRate) = the folded weather_day_rate"
        );
    }

    /// c1866/c1867/c1869 — `SkyManager.Update` walks only `_activeSkies`
    /// (`SkyManager.cs:33-44`): an unactivated SandstormSky never ticks, so
    /// its opacity stays 0 until `Activate` and the first storm fades in.
    #[test]
    fn c1866_inactive_sandstorm_sky_stays_at_zero_opacity() {
        let mut app = in_world_app();
        for _ in 0..10 {
            app.event_skies_phase(0.1);
        }
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean
        assert_eq!(
            app.sandstorm_sky.opacity(),
            0.0,
            "an unactivated SandstormSky is not in _activeSkies and never ticks"
        );
        app.sandstorm_sky.activate();
        app.event_skies_phase(0.1);
        crate::app::frame::phase_trace::take();
        let o = app.sandstorm_sky.opacity();
        assert!(o > 0.0 && o < 1.0, "the first storm fades in from 0 ({o})");
    }

    /// c1864 — `SkyManager.Update` (`Main.cs:17414`) is pre-pause-gate, so
    /// the SlimeSky walk lives in `event_skies_phase`, not `ambience_phase`.
    #[test]
    fn c1864_slime_sky_ticks_in_the_pre_pause_gate_phase() {
        let src = include_str!("world.rs");
        let needle = ["self.slime_sky.update", "("].concat();
        let ev_start = src
            .find("pub(super) fn event_skies_phase")
            .expect("event_skies_phase");
        let ev_end = src[ev_start..]
            .find("fn party_opacity_phase")
            .expect("party_opacity_phase")
            + ev_start;
        let amb_start = src.find("fn ambience_phase").expect("ambience_phase");
        let amb_end = src[amb_start..]
            .find("fn collect_ambience_players")
            .expect("collect_ambience_players")
            + amb_start;
        assert!(
            src[ev_start..ev_end].contains(needle.as_str()),
            "the SlimeSky walk rides the pre-pause-gate event_skies_phase"
        );
        assert!(
            !src[amb_start..amb_end].contains(needle.as_str()),
            "the SlimeSky walk no longer sits in the post-pause-gate ambience_phase"
        );
    }

    /// c0170 — `Main.cs:18090-18091`: `Chest.UpdateChestFrames()` precedes
    /// `_ambientWindSys.Update()`. Source pin: the call in
    /// `update_world_frame` must sit before the wind phase (the chest block
    /// used to be the head of `camera_scene_tail`, after it).
    #[test]
    fn fix_f207_chest_frames_run_before_ambient_wind() {
        let src = include_str!("world.rs");
        // c1905: scope the pin to the `update_world_frame` body and require
        // unique occurrences.
        let u = src
            .find("pub(super) fn update_world_frame")
            .expect("update_world_frame");
        let body = &src[u..];
        // Assembled at run time so this test's own source never matches.
        let chest_needle = ["self.chest_frames_phase", "();"].concat();
        let wind_needle = ["self.ambient_wind_phase", "();"].concat();
        let at = |needle: &str, what: &str| {
            assert_eq!(
                body.matches(needle).count(),
                1,
                "{what}: needle must occur exactly once in update_world_frame: {needle}"
            );
            body.find(needle).expect(what)
        };
        let chest = at(chest_needle.as_str(), "update_world_frame calls chest_frames_phase");
        let wind = at(wind_needle.as_str(), "update_world_frame calls ambient_wind_phase");
        assert!(
            chest < wind,
            "`Main.cs:18090` Chest.UpdateChestFrames() must run before `:18091` _ambientWindSys.Update()"
        );
    }

    /// c21304 — `Main.cs:17513`/`:17522`: `snowing()` + `Sandstorm.EmitDust()`
    /// run every unpaused update ABOVE the stepper gate (`:17553`), before
    /// `DoUpdateInWorld` (`:17555` -> `UpdateWorld_Dust` `:18063-18066` ->
    /// `Dust.UpdateDust` `:18335`). The port calls `emit_weather_dust` in the
    /// `!paused` cluster after the stepper gate is computed and before
    /// `if step_allowed`; the step-gated `camera_scene_tail` ->
    /// `scene_scan::update_scene` no longer emits.
    #[test]
    fn c21304_weather_dust_emits_before_the_step_gate_and_dust_phase() {
        let src = include_str!("world.rs");
        let emit_needle = ["emit_weather_dust", "(self, screen);"].concat();
        let emit = src.find(emit_needle.as_str()).expect("emit_weather_dust call");
        let gate_needle = ["in_world_step_gate", "(paused);"].concat();
        let gate = src.find(gate_needle.as_str()).expect("step gate");
        let dust_needle = ["self.dust_phase", "(dt);"].concat();
        let dust = src.find(dust_needle.as_str()).expect("dust_phase call");
        assert!(
            gate < emit && emit < dust,
            "`Main.cs:17513`: snowing runs after the stepper gate is computed and before `dust_phase`"
        );
        assert_eq!(
            src.matches(emit_needle.as_str()).count(),
            1,
            "the emitter has exactly one call site (not in camera_scene_tail)"
        );
        let scan = include_str!("../../world_sim/scene_scan.rs");
        let update = scan
            .find("pub(crate) fn update_scene(")
            .expect("update_scene");
        assert!(
            !scan[update..].contains("main_dust::snowing"),
            "update_scene (step-gated tail) no longer emits the snow dust"
        );
    }

    /// A05-0156 — `Main.cs:17415-17418`: `EmoteBubble.UpdateAll()` runs
    /// pre-gate right after `SkyManager.Instance.Update` (`:17414`), above
    /// `CanPauseGame` (`:17469`) and the world-step gate (`:17553`).
    #[test]
    fn a05_0156_emote_update_runs_in_the_pre_gate_cluster() {
        let src = include_str!("world.rs");
        let u = src
            .find("pub(super) fn update_world_frame")
            .expect("update_world_frame");
        let u_end = src[u..]
            .find("pub(super) fn draw_half_pre_snapshots")
            .map_or(src.len(), |off| u + off);
        let body = &src[u..u_end];
        let call_needle = ["self.emotes.update_all", "();"].concat();
        let skies_needle = ["self.event_skies_phase", "(dt);"].concat();
        let pause_needle = ["let paused = self.in_world_pause_gates", "();"].concat();
        let step_needle = ["let step_allowed = self.in_world_step_gate", "(paused);"].concat();
        let at = |needle: &str| {
            assert_eq!(
                body.matches(needle).count(),
                1,
                "needle must occur exactly once in update_world_frame: {needle}"
            );
            body.find(needle).expect("needle in update_world_frame")
        };
        let call = at(call_needle.as_str());
        let skies = at(skies_needle.as_str());
        let pause = at(pause_needle.as_str());
        let step = at(step_needle.as_str());
        assert!(
            skies < call && call < pause && call < step,
            "A05-0156: EmoteBubble.UpdateAll runs pre-gate after SkyManager.Update (`Main.cs:17414-17418`), before the pause and step gates"
        );
        let gate_needle = ["if !self.game_paused", " {"].concat();
        let gate = at(gate_needle.as_str());
        assert!(
            gate < call,
            "the call sits under `if (!gamePaused)` (`Main.cs:17415`)"
        );
    }
}

/// F573 (AUDIT 3) witnesses for the `app/frame/world.rs` clusters.
#[cfg(test)]
mod fix_f573_tests {
    use crate::app::flow::front_flow_tests::{flow_app, install_frame_world};
    use crate::player::Player;
    use glam::Vec2;
    use winit::keyboard::KeyCode;

    fn in_world_app() -> crate::app::App {
        let mut app = flow_app(None, vec![], vec![]);
        install_frame_world(&mut app);
        app.player = Some(Player::spawn(&app.world));
        app
    }

    fn seed_dust(app: &mut crate::app::App) -> Vec2 {
        let camera = app.camera;
        let slot = &mut app.dust.slots_mut()[0];
        *slot = tr_core::particles::Dust {
            dust_index: 0,
            position: camera,
            velocity: Vec2::new(2.0, 0.0),
            no_gravity: true,
            scale: 1.0,
            active: true,
            dust_type: 9999,
            alpha: 255,
            first_frame: false,
            ..Default::default()
        };
        slot.position
    }

    /// A5-C0190 — `DoUpdateInWorld_Inner` (`Main.cs:18024-18077`) runs dust and
    /// time on the same clock as players/NPCs/liquids/wiring/growth/TE. The
    /// earlier c0164 contract fed their inner `FixedStepper` a hardcoded 1/60
    /// per rendered frame, so at FPS != 60 dust/time advanced 30/s or 144/s
    /// while the dt-driven phases caught up to 60/s. Now all phases accumulate
    /// the same frame `dt` (capped 0.25 s): a 0.1 s frame pays 6 steps, and a
    /// sub-step frame banks into the accumulator instead of ticking.
    #[test]
    fn a5_c0190_dust_and_time_phases_follow_the_shared_frame_dt_clock() {
        let mut app = in_world_app();
        let start = seed_dust(&mut app);
        app.dust_phase(0.1);
        let d_large = app.dust.slots()[0].position.x - start.x;
        // One 1/60 step moves the seeded dust 2.0 px before the physics
        // damping; six such steps must match the single 0.1 s frame.
        let mut six = in_world_app();
        let s6 = seed_dust(&mut six);
        for _ in 0..6 {
            six.dust_phase(1.0 / 60.0);
        }
        let d_six = six.dust.slots()[0].position.x - s6.x;
        assert!(
            (d_large - d_six).abs() < 1e-3 && d_six > 2.0,
            "0.1 s frame = 6 dust steps, not 1 (dx {d_large} vs 6x {d_six})"
        );

        let mut small = in_world_app();
        let s0 = seed_dust(&mut small);
        small.dust_phase(0.001);
        assert_eq!(
            small.dust.slots()[0].position.x, s0.x,
            "sub-step dt banks into the accumulator, no tick"
        );
        for _ in 0..31 {
            small.dust_phase(0.001);
        }
        let moved = small.dust.slots()[0].position.x - s0.x;
        assert!(
            (moved - 2.0).abs() < 1e-3,
            "32 x 1 ms frames cross one 1/60 step (dx {moved})"
        );

        let mut t = in_world_app();
        t.world.time = 1000.0;
        t.time_phase(0.1);
        let dt_large = t.world.time - 1000.0;
        let mut t1 = in_world_app();
        t1.world.time = 1000.0;
        t1.time_phase(1.0 / 60.0);
        let dt_one = t1.world.time - 1000.0;
        assert!(dt_one > 0.0, "one 1/60 frame advances the clock ({dt_one})");
        assert!(
            (dt_large - 6.0 * dt_one).abs() < 1e-3,
            "0.1 s frame advances time 6 steps like the other phases ({dt_large} vs 6*{dt_one})"
        );
        let mut t2 = in_world_app();
        t2.world.time = 1000.0;
        t2.time_phase(0.001);
        assert_eq!(t2.world.time, 1000.0, "sub-step dt leaves the clock parked");
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean
    }

    /// c0165 — `WorldGen.BackgroundsCache.UpdateFlashValues` (`Main.cs:17493`)
    /// runs in the `!gamePaused` arm ABOVE the
    /// `ShouldUpdateEntities() && WorldUpdateStepper.ShouldUpdateWorld()` gate
    /// (`Main.cs:17553`), so a stepper-blocked frame still decays the flash.
    #[test]
    fn fix_f573_bg_flash_decays_on_a_stepper_blocked_frame() {
        let mut app = in_world_app();
        app.bg_flash.update_cache(&app.world, false); // first snapshot: no flash
        let mut styles = app.world.forest_bg_styles;
        styles[0] = styles[0].wrapping_add(1);
        app.world.forest_bg_styles = styles;
        app.bg_flash.update_cache(&app.world, false);
        assert_eq!(app.bg_flash.get_flash_power(0), 1.0, "change latches 1.0");

        app.stepper.toggle_paused(app.game_update_count);
        app.keys.insert(KeyCode::End);
        let before = app.game_update_count;
        app.frame();
        assert_eq!(
            app.game_update_count, before,
            "held frame 1 is stepper-blocked (WorldUpdateStepper.cs:17-37)"
        );
        let power = app.bg_flash.get_flash_power(0);
        assert!(
            (power - 0.95).abs() < 1e-6,
            "UpdateFlashValues decays by 0.05 even on a blocked world tick (power {power})"
        );
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean
    }

    /// c0169 — `Pings` is registered in `MapIcons` (`Main.cs:378-381`), whose
    /// `Draw` runs from `DrawMap` for the style-2 overlay (`Main.cs:57143`),
    /// the style-1 minimap (`:57223`) and the fullscreen map (`:57528`);
    /// `PingMapLayer.Draw` (`PingMapLayer.cs:34-45`) ages markers from the
    /// wall-clock birth stamp (`c1872`) and expires them only when drawn, not
    /// only while fullscreen-open. c1873: the fancy-UI states stop layer 12
    /// before the minimap too.
    #[test]
    fn fix_f573_pings_age_when_any_map_style_is_drawn() {
        let mut app = in_world_app();
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.settings.map_enabled = true;
        app.map_style = 1;
        let born = std::time::Instant::now() - std::time::Duration::from_secs(5);
        {
            let m = app.map.as_mut().unwrap();
            m.map_ready = true;
            m.open = false;
            m.add_ping_at([10.0, 10.0], born);
        }
        let age = |app: &crate::app::App| app.map.as_ref().unwrap().pings[0].1;
        // style-1 minimap: the age comes from the wall clock (~5 s), not dt.
        app.map_phase(0.25);
        let a = age(&app);
        assert!((a - 5.0).abs() < 0.5, "style-1 minimap ages pings ({a})");
        // Not drawn: the stamped age is left untouched (frame dt ignored).
        app.map_style = 0;
        app.map_phase(1.0);
        assert_eq!(age(&app), a, "closed map with mapStyle 0 does not age pings");
        app.map_style = 1;
        app.hide_ui = true;
        app.map_phase(1.0);
        assert_eq!(age(&app), a, "F11-hidden minimap does not age pings");
        app.hide_ui = false;
        app.achievements_open = true;
        app.map_phase(1.0);
        assert_eq!(age(&app), a, "achievements overlay does not age pings");
        app.achievements_open = false;
        app.debug_commands_open = true;
        app.map_phase(1.0);
        assert_eq!(age(&app), a, "debug-commands overlay does not age pings");
        app.debug_commands_open = false;
        app.debug_loadouts_open = true;
        app.map_phase(1.0);
        assert_eq!(age(&app), a, "debug-loadouts overlay does not age pings");
        app.debug_loadouts_open = false;
        app.map_style = 2;
        app.map_phase(0.25);
        let a2 = age(&app);
        assert!((a2 - 5.0).abs() < 0.5, "style-2 overlay ages pings ({a2})");
        app.map_style = 0;
        app.map.as_mut().unwrap().open = true;
        app.map_phase(0.25);
        let a3 = age(&app);
        assert!((a3 - 5.0).abs() < 0.5, "fullscreen map ages pings ({a3})");
        // A ping older than 15 s gets its final drawn frame, then drops on the
        // next drawn update (`PingMapLayer.cs:41-45`: draw first, remove after).
        let old = std::time::Instant::now() - std::time::Duration::from_secs(16);
        app.map.as_mut().unwrap().add_ping_at([20.0, 20.0], old);
        app.map_phase(0.25);
        assert_eq!(
            app.map.as_ref().unwrap().pings.len(),
            2,
            "the >15 s marker is still drawn on its final frame"
        );
        app.map_phase(0.25);
        assert_eq!(
            app.map.as_ref().unwrap().pings.len(),
            1,
            "the >15 s marker drops on the next drawn map"
        );
        assert!(
            (app.map.as_ref().unwrap().pings[0].0[0] - 10.0).abs() < 1e-6,
            "the fresh marker survives"
        );
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean
    }

    /// A08-0186 — `UserInterface.Update` (`UserInterface.cs:209-216`) refreshes
    /// the hovered element every frame, so the debug overlays' hover edges
    /// tick per open frame with a stationary pointer (not only on
    /// `CursorMoved`). A08-0187: the cancel entry plays sound 12 twice.
    #[test]
    fn a08_0186_debug_hover_ticks_run_every_frame() {
        let mut app = in_world_app();
        let (sw, sh) = app.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let scale = app.hud_ui_scale();
        let container = crate::ui::debug_commands::container_rect(screen);
        let panel = crate::ui::debug_commands::panel_rect(&container);
        let search = crate::ui::debug_commands::search_rect(&panel);
        let cancel = Vec2::new(search[0] + search[2] - 14.0, search[1] + 12.0);
        app.mouse_pos = cancel * scale;
        app.debug_commands_open = true;
        let before = app.audio.played_count();
        app.in_world_click_cluster();
        assert_eq!(
            app.audio.played_count() - before,
            2,
            "static-pointer frame inside cancel plays two 12s (A08-0187)"
        );
        let before = app.audio.played_count();
        app.in_world_click_cluster();
        assert_eq!(app.audio.played_count() - before, 0, "next static frame silent");
        app.debug_commands_open = false;
        app.debug_commands_cancel_hover = false;
        let container = crate::ui::debug_loadouts::container_rect(screen);
        let panel = crate::ui::debug_loadouts::panel_rect(&container);
        let search = crate::ui::debug_loadouts::search_rect(&panel);
        let cancel = Vec2::new(search[0] + search[2] - 14.0, search[1] + 12.0);
        app.mouse_pos = cancel * scale;
        app.debug_loadouts_open = true;
        let before = app.audio.played_count();
        app.in_world_click_cluster();
        assert_eq!(
            app.audio.played_count() - before,
            2,
            "loadouts overlay ticks on the frame with a stationary pointer"
        );
        let loop_src = include_str!("../loop.rs");
        assert!(
            !loop_src.contains("self.debug_commands_hover_tick();")
                && !loop_src.contains("self.debug_loadouts_hover_tick();"),
            "cursor-move-only calls removed; the per-frame cluster owns the ticks"
        );
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean
    }

    /// c1853/c1854 — `Main.cs:66833`: the tax pump is `netMode != 2`, so the
    /// live `time_phase` call must hand `update_taxes_for` the host flag
    /// (`NetRole::Host(_)` = netMode 2), not the hardcoded `false` wrapper.
    #[test]
    fn p00060_time_phase_passes_the_host_flag_to_the_tax_pump() {
        let src = include_str!("../../world_sim/weather.rs");
        let host = src
            .find("let is_host = matches!(app.net, crate::app::NetRole::Host(_));")
            .expect("host role capture");
        let call = src
            .find("clock::update_taxes_for(")
            .expect("update_taxes_for call");
        assert!(host < call, "is_host captured ahead of the tax pump");
        let tail = &src[call..call + 180];
        assert!(
            tail.contains("&mut app.world,")
                && tail.contains("day_rate,")
                && tail.contains("is_host,")
                && tail.contains("false,"),
            "update_world_time calls update_taxes_for(world, day_rate, is_host, false): {tail}"
        );
    }

    /// c1855/c1856 — `Main.UpdateTime` (`Main.cs:66797-66995`) has no
    /// `dayRate == 0` early exit: under Creative FreezeTime the clock add is
    /// +0, yet the day branch still clears `spawnHardBoss`/`spawnEye` and
    /// `bloodMoon` and calls `stopMoonEvent()` every tick.
    #[test]
    fn p00060_freeze_time_still_runs_update_time_post_add() {
        let mut app = in_world_app();
        app.creative_powers
            .set(crate::creative::PowerId::FreezeTime, crate::creative::PowerState::Toggle(true));
        assert_eq!(app.creative_powers.time_rate(), 0.0);
        app.world.day_time = true;
        app.world.time = 1000.0;
        app.world.blood_moon = true;
        app.world.spawn_hard_boss = 3;
        app.world.spawn_eye = true;
        let time_before = app.world.time;
        app.time_phase(1.0 / 60.0);
        assert_eq!(app.world.spawn_hard_boss, 0, "day branch clears spawnHardBoss");
        assert!(!app.world.spawn_eye, "day branch clears spawnEye");
        assert!(!app.world.blood_moon, "day branch clears bloodMoon");
        assert_eq!(app.world.time, time_before, "dayRate 0 leaves the clock put");
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean
    }

    /// c1861 — `Main.cs:17495-17506`: `Rain.MakeRain` runs BEFORE
    /// `updateCloudLayer` and the `UpdateWeather` dayRate walk, so the rain
    /// phase must precede the weather phase in `weather_cluster`.
    #[test]
    fn p00060_rain_make_rain_runs_before_weather() {
        let src = include_str!("world.rs");
        let rain_call = src
            .find("weather::update_rain(self, dt, screen);")
            .expect("update_rain call");
        let weather_call = src
            .find("weather::update_world_weather(self, dt);")
            .expect("update_world_weather call");
        let rain_phase = src.find("self.phase(\"rain\");").expect("rain phase");
        let weather_phase = src.find("self.phase(\"weather\");").expect("weather phase");
        assert!(
            rain_phase < weather_phase && rain_call < weather_call,
            "`Main.cs:17495`: MakeRain precedes updateCloudLayer/UpdateWeather"
        );
    }

    /// A5-C0190 — `animate_tiles_phase` feeds its 60 Hz stepper the shared
    /// frame `dt` (capped 0.25 s like the sibling phases), not a hardcoded
    /// 1/60 per rendered frame.
    #[test]
    fn a5_c0190_animate_tiles_feeds_the_shared_frame_dt_to_its_stepper() {
        let src = include_str!("world.rs");
        let phase = src
            .find(["pub(super) fn animate_tiles_phase", "(&mut self, dt: f32)"].concat().as_str())
            .expect("animate_tiles_phase");
        let tail = &src[phase..(phase + 4000).min(src.len())];
        assert!(
            tail.contains("step.tick(dt.min(0.25), |_| {"),
            "animate_tiles_phase accumulates the frame dt, not a fixed 1/60"
        );
        for needle in [
            "dust_step.tick(dt.min(0.25), |_| {",
            "step.tick(dt.min(0.25), |s| {",
            "self.tiles_renderer_phase(dt);",
        ] {
            assert!(
                src.contains(needle),
                "every world phase rides the shared frame-dt clock: missing {needle:?}"
            );
        }
        let forbidden = ["step.tick(1.0 / ", "60.0, |_| {"].concat();
        assert!(
            !src.contains(forbidden.as_str()),
            "no world phase hardcodes a 1/60 step per rendered frame"
        );
    }

    /// A05-0010 — `Main.cs:66984-66995`: `Main.UpdateTime_SpawnTownNPCs` is
    /// called in the `else` (`dayTime`) branch of `Main.UpdateTime`, AFTER the
    /// clock add and after `UpdateTime_StartNight` — never in the NPC phase.
    /// `time_phase` runs the town check with the post-add, PRE-boundary day
    /// flag: a normal day check tick parks the Old Man; a dusk-crossing tick
    /// has already been reset by `UpdateTime_StartNight` (`checkForSpawns = 0`,
    /// `Main.cs:67070`), so the same call only bumps the counter to 1 and
    /// draws nothing; `update_npcs` alone never runs the town check.
    #[test]
    fn a05_0010_town_check_runs_in_time_phase_after_boundary() {
        let mut app = in_world_app();
        app.world.dungeon_x = 100;
        app.world.dungeon_y = 119;
        app.world.day_time = true;
        app.world.time = 1000.0;
        app.town_arrival.check_for_spawns = 7199;
        // The NPC phase no longer owns UpdateTime_SpawnTownNPCs.
        crate::world_sim::npcs::update_npcs(&mut app, 1.0 / 60.0);
        assert!(
            !app.npcs.iter().any(|n| n.kind == crate::npc::NpcKind::OldMan),
            "update_npcs must not run the UpdateTime town check (A05-0010)"
        );
        assert_eq!(
            app.town_arrival.check_for_spawns, 7199,
            "the npcs phase leaves checkForSpawns alone"
        );
        // The time phase runs it after the clock add: the 7200 check fires.
        app.time_phase(1.0 / 60.0);
        assert!(
            app.npcs.iter().any(|n| n.kind == crate::npc::NpcKind::OldMan),
            "time_phase runs UpdateTime_SpawnTownNPCs on the day branch"
        );
        assert_eq!(
            app.town_arrival.check_for_spawns, 0,
            "the 7200 check reset the counter"
        );
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean

        // Dusk-crossing tick: `UpdateTime_StartNight` runs first (resets
        // checkForSpawns to 0, flips dayTime), then the C# still calls
        // UpdateTime_SpawnTownNPCs once — no check, no Old Man, counter 1.
        let mut dusk = in_world_app();
        dusk.world.dungeon_x = 100;
        dusk.world.dungeon_y = 119;
        dusk.world.day_time = true;
        dusk.world.time = 54000.5;
        dusk.town_arrival.check_for_spawns = 7199;
        dusk.time_phase(1.0 / 60.0);
        assert!(!dusk.world.day_time, "the dusk boundary flipped dayTime");
        assert_eq!(dusk.world.time, 0.0, "UpdateTime_StartNight zeroed time");
        assert_eq!(
            dusk.town_arrival.check_for_spawns, 1,
            "StartNight's reset precedes the town call; the counter becomes 1"
        );
        assert!(
            !dusk.npcs.iter().any(|n| n.kind == crate::npc::NpcKind::OldMan),
            "no 7200 check on the dusk-crossing tick"
        );
        assert_eq!(
            dusk.town_arrival.prioritized, None,
            "the ladder does not run on the dusk-crossing tick"
        );
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean
    }
}

/// A02-0082 — the music scans key on the real `npc.type` (`Npc::seed_type`),
/// never the bestiary-folded `cs_id()`: `cs_id()` maps the Destroyer body/tail
/// (135/136) onto the head 134, which would make a segment match the TOW boss
/// slot 2 (`Main.cs:11982-11985` -> 80) and the remix/FTW head override
/// (`:12623-12626` -> 25).
#[cfg(test)]
mod fix2_m027_tests {
    use crate::app::flow::front_flow_tests::{flow_app, install_frame_world};
    use crate::npc::{Npc, NpcKind};
    use glam::Vec2;
    use tr_core::seeds::SeedFlags;

    fn app_with(seeds: u16, kind: NpcKind) -> crate::app::App {
        let mut app = flow_app(None, vec![], vec![]);
        install_frame_world(&mut app);
        app.world.seeds.insert(seeds);
        app.npcs.push(Npc::new(kind, 0.0, 0.0, 1, 0.0));
        app.camera = Vec2::ZERO;
        app
    }

    /// TOW ladder (Drunk world): a Destroyer body/tail near the screen is
    /// skipped by the TOW scan (`Main.cs:12065-12068`); only the head 134
    /// selects the Otherworld boss track 80.
    #[test]
    fn a02_0082_tow_scan_skips_destroyer_body_and_tail() {
        let screen = Vec2::new(1280.0, 720.0);
        for seg in [NpcKind::TheDestroyerBody, NpcKind::TheDestroyerTail] {
            let mut app = app_with(SeedFlags::DRUNK, seg);
            app.music_phase(screen);
            assert_ne!(
                app.music.cur_music, 80,
                "{seg:?} must not latch the TOW boss track 80"
            );
        }
        let mut app = app_with(SeedFlags::DRUNK, NpcKind::TheDestroyer);
        app.music_phase(screen);
        assert_eq!(
            app.music.cur_music, 80,
            "the Destroyer head 134 still selects the TOW boss track"
        );
    }

    /// Remix + For the Worthy: the slot-17 -> 25 override names only the head
    /// 134 (`Main.cs:12623-12626`); the body/tail keep the Destroyer track 92.
    #[test]
    fn a02_0082_remix_good_override_only_applies_to_the_head() {
        let screen = Vec2::new(1280.0, 720.0);
        let seeds = SeedFlags::REMIX | SeedFlags::FOR_THE_WORTHY;
        for seg in [NpcKind::TheDestroyerBody, NpcKind::TheDestroyerTail] {
            let mut app = app_with(seeds, seg);
            app.music_phase(screen);
            assert_eq!(
                app.music.cur_music, 92,
                "{seg:?} keeps the normal Destroyer track 92"
            );
        }
        let mut app = app_with(seeds, NpcKind::TheDestroyer);
        app.music_phase(screen);
        assert_eq!(app.music.cur_music, 25, "the head 134 re-slots to track 25");
    }

    /// The scan's type source: `seed_type` keeps the vanilla ids while
    /// `cs_id()` folds the Destroyer segments onto 134.
    #[test]
    fn a02_0082_music_scan_type_is_the_vanilla_type() {
        assert_eq!(Npc::seed_type(NpcKind::TheDestroyerBody), 135);
        assert_eq!(Npc::seed_type(NpcKind::TheDestroyerTail), 136);
        assert_eq!(Npc::seed_type(NpcKind::TheDestroyer), 134);
        assert_eq!(Npc::seed_type(NpcKind::EaterOfWorldsBody), 14);
        assert_eq!(Npc::seed_type(NpcKind::EaterOfWorldsTail), 15);
        assert_eq!(Npc::seed_type(NpcKind::EaterOfWorldsHead), 13);
    }
}

#[cfg(test)]
mod a06_0023_tests {
    use crate::app::flow::front_flow_tests::{flow_app, install_frame_world};
    use crate::player::Player;

    /// A06-0023 — `Main.cs:18033` clears `tileSolid[379]` at the step head
    /// (before `UpdateWorld_Players`) and `:18079` re-arms it after
    /// `UpdateWorld_Time`; the live `World::tile_solid_379` slot mirrors that
    /// window for the entity collision reads.
    #[test]
    fn a06_0023_tile_solid_379_window_follows_the_step_seam() {
        let mut app = flow_app(None, vec![], vec![]);
        install_frame_world(&mut app);
        app.player = Some(Player::spawn(&app.world));
        assert!(app.world.tile_solid_379, "`Main.cs:9754` boots 379 solid");
        app.world_step_head();
        assert!(!app.world.tile_solid_379, "`Main.cs:18033` clears 379 at the step head");
        app.frame();
        assert!(app.world.tile_solid_379, "`Main.cs:18079` re-arms 379 after UpdateWorld_Time");
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean
    }
}

#[cfg(test)]
mod a09_medlow_tests {
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;
    use glam::Vec2;

    /// Day-time 800x800 world: worldSurface 300, rockLayer 450 (so
    /// `WorldGen.oceanLevel` = (300+450)/2 + 40 = 415 and `UnderworldLayer`
    /// = 800-200 = 600), camera + scene scan at the mid-world surface.
    fn music_app() -> crate::app::App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("music".into(), 800, 800);
        app.world.day_time = true;
        app.world.time = 27000.0;
        app.world.world_surface = 300.0;
        app.world.rock_layer = 450.0;
        app.player = Some(Player::spawn(&app.world));
        app.scene_metrics.center = [400.0 * 16.0, 300.0 * 16.0];
        app.camera = Vec2::new(400.0 * 16.0, 300.0 * 16.0);
        app
    }

    /// A09-0042 — `MusicEnv.shadow_candle` is `SceneMetrics.ZoneShadowCandle`
    /// (`SceneMetrics.cs:715`, also raised by the held Shadow Candle 5322,
    /// `:765-768`), not the raw tile count: 3 town NPCs + a held Shadow Candle
    /// (`flag23 = TownNPCCount >= 3 && !ZoneShadowCandle`, `Main.cs:12482`)
    /// must cut the town day track 46.
    #[test]
    fn a09_0042_shadow_candle_zone_cuts_town_music() {
        let screen = {
            let (sw, sh) = music_app().screen_size();
            Vec2::new(sw, sh)
        };
        let mut app = music_app();
        app.scene_metrics.town_npc_count = 3;
        app.music_phase(screen);
        assert_eq!(app.music.cur_music, 46, "3 town NPCs play Town Day 46");

        let mut app = music_app();
        app.scene_metrics.town_npc_count = 3;
        app.scene_metrics.shadow_candle_count = 0;
        app.scene_metrics.zone_shadow_candle = true;
        app.music_phase(screen);
        assert_ne!(
            app.music.cur_music, 46,
            "ZoneShadowCandle cuts the town track (`Main.cs:12482`)"
        );
        assert!(
            matches!(app.music.cur_music, 1 | 18),
            "falls through to the surface day tail, got {}",
            app.music.cur_music
        );
    }

    /// A09-0043 — the ocean gate is `WorldGen.oceanDepths` at the SCREEN
    /// centre (`screenPosition + screen/2` == `camera`, `Main.cs:13169`;
    /// underground `!oceanDepths` gate `:13080`), not the player-centred
    /// `ZoneBeach`: the underground scene scan at tile (400, 450) over the
    /// ocean-level line is not in the beach band, while the camera at tile
    /// (100, 350) is (x < 380, y <= 415).
    #[test]
    fn a09_0043_ocean_music_gate_reads_the_screen_centre() {
        let screen = {
            let (sw, sh) = music_app().screen_size();
            Vec2::new(sw, sh)
        };
        let mut app = music_app();
        app.scene_metrics.center = [400.0 * 16.0, 450.0 * 16.0];
        app.camera = Vec2::new(100.0 * 16.0, 350.0 * 16.0);
        app.music_phase(screen);
        assert_eq!(
            app.music.cur_music, 22,
            "the screen-centre oceanDepths arm picks Ocean Day 22 (`Main.cs:13169`)"
        );

        // Same player centre, camera below oceanLevel at x = 400: not ocean,
        // so the underground pair 4/31 plays (`Main.cs:13080`).
        let mut app = music_app();
        app.scene_metrics.center = [400.0 * 16.0, 450.0 * 16.0];
        app.camera = Vec2::new(400.0 * 16.0, 450.0 * 16.0);
        app.music_phase(screen);
        assert!(
            matches!(app.music.cur_music, 4 | 31),
            "underground pair 4/31 when neither centre is ocean, got {}",
            app.music.cur_music
        );
    }

    /// A09-0044 — on the host `AmbienceServer.FindPlayerThatCanSeeBackgroundAmbience`
    /// filters `plr.active` (`AmbienceServer.cs:174`): a peer record that
    /// only exists since `4 PlayerInfo` (State < 10, x/y = 0) is not a
    /// candidate until the first `12 PlayerSpawn` raises State 3 -> 10 and
    /// `Player.active` (`MessageBuffer.cs:972` -> `Player.cs:37966`).
    #[test]
    fn a09_0044_host_ambience_skips_peers_until_spawn() {
        let server = crate::net::Server::start(0, String::new()).expect("server");
        let addr = server.addr().to_string();
        let raw_client = crate::net::Client::connect(&addr).expect("connect");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "client connected");
        let id = server.slot_ids()[0];
        let mut app = flow_app(None, vec![], vec![]);
        app.remote_players.insert(
            id,
            crate::net::PlayerNet {
                id,
                ..Default::default()
            },
        );
        app.net = crate::app::NetRole::Host(server);
        assert!(
            !app.collect_ambience_players()
                .iter()
                .find(|p| p.id == id)
                .expect("peer slot")
                .active,
            "a connected peer before 12 PlayerSpawn is not an ambience candidate"
        );
        let crate::app::NetRole::Host(server) = &app.net else {
            unreachable!()
        };
        server.set_state(id, crate::net::slot_state::IN_WORLD);
        assert!(
            app.collect_ambience_players()
                .iter()
                .find(|p| p.id == id)
                .expect("peer slot")
                .active,
            "an in-world host peer is an ambience candidate"
        );

        // Client role: `remote_players` mirrors `S2c::PlayerActive`
        // membership, so the entries stay active.
        let mut client = flow_app(None, vec![], vec![]);
        client.local_id = 0;
        client.remote_players.insert(
            5,
            crate::net::PlayerNet {
                id: 5,
                ..Default::default()
            },
        );
        client.net = crate::app::NetRole::Client(raw_client);
        assert!(
            client
                .collect_ambience_players()
                .iter()
                .find(|p| p.id == 5)
                .expect("client peer slot")
                .active,
            "client-side active membership is mirrored as-is"
        );
    }

    /// A09-0227 — `AmbientSky.Update` checks only `Main.gamePaused`
    /// (`AmbientSky.cs:1378`), not `FocusHelper.PauseSkies`: an unfocused
    /// frame that is not paused (MP or `SettingPlayWhenUnfocused`) still
    /// walks the ambience entities, while `game_paused` returns early.
    #[test]
    fn a09_0227_ambient_entities_tick_unfocused_unless_paused() {
        use crate::ambience::SkyEntityType;
        let mut app = flow_app(None, vec![], vec![]);
        app.window_focused = false;
        app.game_paused = false;
        let mut amb = std::mem::take(&mut app.ambience);
        {
            let ctx = app.ambience_ctx();
            amb.spawn(&ctx, SkyEntityType::BirdsV, 7);
        }
        app.ambience = amb;
        assert_eq!(
            app.ambience.draw_entities()[0].spawned_at, -1,
            "seeded entity has not been ticked yet"
        );
        app.event_skies_phase(1.0 / 60.0);
        assert_ne!(
            app.ambience.draw_entities()[0].spawned_at, -1,
            "unfocused, not paused: AmbientSky.Update ticks the entity"
        );

        // Paused: the entity walk returns early.
        let mut amb = std::mem::take(&mut app.ambience);
        {
            let ctx = app.ambience_ctx();
            amb.spawn(&ctx, SkyEntityType::BirdsV, 8);
        }
        app.ambience = amb;
        app.game_paused = true;
        app.event_skies_phase(1.0 / 60.0);
        assert!(
            app.ambience.draw_entities().iter().any(|e| e.spawned_at == -1),
            "game_paused skips AmbientSky.Update (AmbientSky.cs:1378)"
        );
    }
}

/// audit-07 MED/LOW fix6 — package M298.
#[cfg(test)]
mod a07_m298_tests {
    use crate::app::flow::front_flow_tests::{flow_app, install_frame_world};
    use crate::app::flow::{FrontScreen, KeyboardSession, KeyboardTail};
    use crate::creative::{PowerId, PowerState};
    use crate::player::Player;

    fn in_world_app() -> crate::app::App {
        let mut app = flow_app(None, vec![], vec![]);
        install_frame_world(&mut app);
        app.player = Some(Player::spawn(&app.world));
        app
    }

    fn keyboard_front(tail: KeyboardTail) -> FrontScreen {
        let request = crate::ui::keyboard::Request {
            label: crate::ui::keyboard::enter_character_name(),
            initial: String::new(),
            allow_empty: true,
            max_length: 20,
            context: crate::ui::keyboard::Context::Text,
        };
        let state = crate::ui::keyboard::KeyboardState::new(&request);
        FrontScreen::Keyboard(Box::new(KeyboardSession {
            request,
            state,
            back: None,
            tail,
            rename_index: None,
            text_tint: [1.0; 4],
        }))
    }

    /// A07-0173 — `PopupText.TargetScale` (`PopupText.cs:88`) and the update-side
    /// `RenderZoom` reads (`tiles_renderer_phase`) use the LAST draw's snapped
    /// `GameViewMatrix.RenderZoom` (`Main.cs:63704`), not this update's
    /// not-yet-drawn `self.zoom` (after `update_view_zoom_keys`).
    #[test]
    fn a07_0173_update_side_render_zoom_uses_last_draw_zoom() {
        let src = include_str!("world.rs");
        let popup = src.find("fn update_popup_texts").expect("update_popup_texts");
        let popup_end = src[popup..].find("pub(super) fn map_phase").expect("map_phase") + popup;
        let popup_body = &src[popup..popup_end];
        assert!(
            popup_body.contains("self.update_render_zoom(screen)"),
            "popup target scale reads the last draw's snapped RenderZoom"
        );
        assert!(
            !popup_body.contains("forced_minimum_zoom"),
            "no current-zoom basis left in update_popup_texts"
        );
        let tiles = src.find("fn tiles_renderer_phase").expect("tiles_renderer_phase");
        let tiles_body = &src[tiles..tiles + 2000];
        assert!(
            tiles_body.contains("self.update_render_zoom(screen)"),
            "wind-grid world_zoom reads the last draw's RenderZoom"
        );
        assert!(
            !tiles_body.contains("snap_view_zoom(App::forced_minimum_zoom"),
            "no current-zoom snap left in tiles_renderer_phase"
        );
        assert!(
            tiles_body.contains("self.last_draw_zoom <= 1.0"),
            "draw_to_screen's zoom gate reads the last draw's zoom"
        );
    }

    /// A07-0174 — the in-world debug-search keyboards are `Main.InGameUI`
    /// overlays, not `Main.gameMenu` (`Main.cs:63526`): `map_phase` must not
    /// re-arm `mapTime` under them.
    #[test]
    fn a07_0174_map_phase_debug_search_keyboard_counts_as_in_world() {
        for tail in [
            KeyboardTail::DebugCommandSearch,
            KeyboardTail::DebugLoadoutSearch,
        ] {
            let mut app = in_world_app();
            app.map = Some(crate::map::WorldMap::new(&app.world));
            app.light_mode = tr_core::lighting::LightMode::Retro;
            app.front = Some(keyboard_front(tail));
            app.map.as_mut().unwrap().reset_map_time();
            let before = app.map.as_ref().unwrap().map_time();
            app.map_phase(1.0 / 60.0);
            assert_eq!(
                app.map.as_ref().unwrap().map_time(),
                before - 1,
                "{tail:?} is in-world (not gameMenu): mapTime decrements"
            );
        }
        // A front-end keyboard is `gameMenu` and re-arms mapTime every frame.
        let mut app = in_world_app();
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.light_mode = tr_core::lighting::LightMode::Retro;
        app.front = Some(keyboard_front(KeyboardTail::Rename));
        app.map.as_mut().unwrap().reset_map_time();
        app.map_phase(1.0 / 60.0);
        let m = app.map.as_ref().unwrap();
        assert_eq!(
            m.map_time(),
            m.map_time_max,
            "front-end keyboard keeps Main.gameMenu and re-arms mapTime"
        );
    }

    /// A07-0175 — the emote wheel opens through `IngameFancyUI.OpenUIState`
    /// (`Main.cs:43537`) -> `Main.inFancyUI`, so layer 12 (`:47386-47389`)
    /// stops the walk before layer 16 Map/Minimap: `PingMapLayer` does not age
    /// pings under the wheel; `draw.rs`'s `fancy_ui_open` carries the same term.
    #[test]
    fn a07_0175_emote_wheel_stops_minimap_ping_aging() {
        let mut app = in_world_app();
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.settings.map_enabled = true;
        app.map_style = 1;
        let born = std::time::Instant::now() - std::time::Duration::from_secs(5);
        {
            let m = app.map.as_mut().unwrap();
            m.map_ready = true;
            m.open = false;
            m.add_ping_at([10.0, 10.0], born);
        }
        let age = |app: &crate::app::App| app.map.as_ref().unwrap().pings[0].1;
        // Draw once without the wheel: the minimap ages the ping (~5 s).
        app.map_phase(0.25);
        let baseline = age(&app);
        assert!(
            (baseline - 5.0).abs() < 0.5,
            "style-1 minimap ages pings ({baseline})"
        );
        app.emotes.menu_open = true;
        app.map_phase(0.25);
        let under_wheel = age(&app);
        assert_eq!(
            under_wheel, baseline,
            "emote wheel stops layer 12 before the minimap: pings keep their age"
        );
        app.emotes.menu_open = false;
        app.map_phase(0.25);
        let after = age(&app);
        assert!(
            after > under_wheel,
            "without the wheel the minimap ages pings ({after} > {under_wheel})"
        );
        let draw = include_str!("draw.rs");
        // A08-0135: the emote wheel draws through `ui::draw_hud` (which
        // early-returns after its bars / DrawMouseOver / cursor), so the
        // layer-12 stop predicate carries the wheel for the layers after 12.
        assert!(
            draw.contains("let in_fancy_ui_stop = fancy_ui_open || self.emotes.menu_open;"),
            "draw.rs layer-12 stop must include the emote wheel"
        );
    }

    /// A07-0176 — `UpdateCreativeGameModeOverride` and the
    /// `BlockInteractionWithProjectiles--` (`Main.cs:17122-17127`) run in the
    /// DoUpdate head on every accepted update, above the capture/focus/menu
    /// returns; they moved from `update_world_frame` into `frame_head`.
    #[test]
    fn a07_0176_creative_override_and_block_decay_run_in_the_update_head() {
        let mut app = in_world_app();
        app.window_focused = false;
        app.settings.play_when_unfocused = false;
        app.world.game_mode = 3;
        app.creative_powers
            .set(PowerId::Difficulty, PowerState::Slider(0.75));
        app.block_interaction_with_projectiles = 1;
        app.place_down = false;
        app.ui_right_release_latch = true;
        app.frame_head(crate::app::frame::TARGET_FRAME_TIME);
        assert_eq!(
            app.game_mode_difficulty_override,
            Some(0.75),
            "Journey override refreshes on a focus-paused frame (!gameMenu)"
        );
        assert_eq!(app.world.difficulty_override, Some(0.75));
        assert_eq!(
            app.block_interaction_with_projectiles, 0,
            "BlockInteractionWithProjectiles decays ahead of the focus/capture gates"
        );

        // A front-end menu frame resets the override (`!gameMenu` fails).
        app.front = Some(FrontScreen::WorldSelect);
        app.frame_head(crate::app::frame::TARGET_FRAME_TIME);
        assert_eq!(
            app.game_mode_difficulty_override, None,
            "gameMenu resets the override"
        );
        assert_eq!(app.world.difficulty_override, None);

        let src = include_str!("../frame.rs");
        let head = src.find("fn frame_head(").expect("frame_head");
        let head_end =
            src[head..].find("fn autosave_elapsed_ms").expect("autosave_elapsed_ms") + head;
        let head_body = &src[head..head_end];
        assert!(head_body.contains("self.block_interaction_with_projectiles -= 1;"));
        assert!(head_body.contains("game_mode_difficulty_override(self.world.game_mode == 3)"));
        let world = include_str!("world.rs");
        let frame_fn = world
            .find("pub(super) fn update_world_frame")
            .expect("update_world_frame");
        let frame_end = world[frame_fn..]
            .find("pub(super) fn draw_half_pre_snapshots")
            .expect("draw_half_pre_snapshots")
            + frame_fn;
        assert!(
            !world[frame_fn..frame_end].contains("block_interaction_with_projectiles -= 1"),
            "the decrement left the step-gated world branch"
        );
    }

    /// A07-0039 — `Filters.Scene.Update`/`Overlays.Scene.Update` (`Main.cs:17316-17317`)
    /// run in the DoUpdate head (`frame_head`), above the focus-pause return
    /// (`:17402`), the gameMenu return (`:17441`) and the stepper gate (`:17553`);
    /// the step-gated `camera_scene_tail` only runs `SceneState.Update` -> the
    /// non-stepping `apply_visuals_tail`.
    #[test]
    fn a07_0039_filters_update_runs_in_the_update_head() {
        let src = include_str!("../frame.rs");
        let head = src.find("fn frame_head(").expect("frame_head");
        let head_end =
            src[head..].find("fn autosave_elapsed_ms").expect("autosave_elapsed_ms") + head;
        let head_body = &src[head..head_end];
        assert!(
            head_body.contains("self.filter_driver.update_filters_head("),
            "frame_head runs the Filters.Scene.Update half"
        );
        let filters_at = src
            .find("self.filter_driver.update_filters_head(")
            .expect("filters head call");
        let focus_at = src
            .find("let focus_paused = self.frame_focus_pause();")
            .expect("focus pause");
        assert!(
            filters_at < focus_at,
            "the filter head tick sits above the focus/menu returns"
        );
        let world = include_str!("world.rs").replace("\r\n", "\n");
        let world = &world[..world
            .find("\n#[cfg(test)]\nmod ")
            .unwrap_or(world.len())];
        assert!(world.contains("update_scene_after_filters_head("));
        assert!(
            !world.contains("scene_scan::update_scene(self, dt, screen);"),
            "the step-gated tail no longer calls the fused update_scene"
        );
        let scan = include_str!("../../world_sim/scene_scan.rs");
        assert!(scan.contains("filter_driver.apply_visuals_tail(&metrics, scene_state, &inputs)"));
        let filters = include_str!("../filters.rs");
        let tail = filters
            .find("pub(crate) fn apply_visuals_tail(")
            .expect("apply_visuals_tail");
        let next = filters[tail..]
            .find("fn base_params(")
            .expect("base_params")
            + tail;
        let tail_body = &filters[tail..next];
        assert!(!tail_body.contains("board.update("));
        assert!(!tail_body.contains("step_rows_and_prune("));
        assert!(!tail_body.contains("water_fx.update("));
        assert!(!tail_body.contains("sandstorm_fx.update_sandstorm_at("));
    }
}

/// audit-10 MED/LOW fix6 — package M603 (A10-0069).
#[cfg(test)]
mod a10_m603_tests {
    use crate::app::flow::front_flow_tests::{flow_app, install_frame_world};
    use crate::player::Player;

    fn in_world_app() -> crate::app::App {
        let mut app = flow_app(None, vec![], vec![]);
        install_frame_world(&mut app);
        app.player = Some(Player::spawn(&app.world));
        app.world.width = 4200;
        app.world.height = 1200;
        app.world.world_surface = 300.0;
        app
    }

    /// A10-0069 / `Main.cs:17414`, `:18367`/`:20277`, `:66609`: on the tick
    /// Slime Rain starts, `StartSlimeRain` runs in `UpdateTime` AFTER
    /// `SkyManager.Update` (`:17414`) and activates the sky immediately, so the
    /// generated field is drawn on that same frame (frame 0, no fall tick).
    /// The post-step edge sync in `update_world_frame` makes the port active at
    /// draw time on the start tick instead of one frame late.
    #[test]
    fn a10_0069_slime_sky_is_active_on_the_start_tick_after_the_world_step() {
        let mut app = in_world_app();
        app.window_focused = true;
        app.game_paused = false;
        app.world.slime_rain = false;
        // This frame's head `event_skies_phase` (`SkyManager.Update`): no rain.
        app.event_skies_phase(1.0 / 60.0);
        assert!(
            !app.slime_sky.is_active(),
            "no rain yet: the sky is inactive"
        );
        // `StartSlimeRain` inside the world step (`UpdateTime`) raises the flag
        // after `event_skies_phase` already ran; the post-step sync is the C#
        // `SkyManager.Instance.Activate("Slime")` on the same frame.
        app.world.slime_rain = true;
        app.slime_sky_edge_sync();
        assert!(
            app.slime_sky.is_active(),
            "A10-0069: the SlimeSky is active on the start tick's draw"
        );
        // The edge is consumed: the next frame's `update` ticks the sky once
        // without regenerating (it stays active).
        app.event_skies_phase(1.0 / 60.0);
        assert!(
            app.slime_sky.is_active(),
            "the next frame ticks the already-generated field"
        );
        crate::app::frame::phase_trace::take(); // keep the thread-local trace clean

        // Source pin: the sync sits in `update_world_frame` after the head
        // `event_skies_phase` and after the step's `time_phase` (where
        // `StartSlimeRain`/`StopSlimeRain` run in `UpdateTime`).
        let src = include_str!("world.rs");
        let u = src
            .find("pub(super) fn update_world_frame")
            .expect("update_world_frame");
        let u_end = src[u..]
            .find("pub(super) fn draw_half_pre_snapshots")
            .expect("draw_half_pre_snapshots")
            + u;
        let body = &src[u..u_end];
        let sync_needle = ["self.slime_sky_edge_sync", "();"].concat();
        assert_eq!(
            body.matches(sync_needle.as_str()).count(),
            1,
            "one post-step slime-sky edge sync in update_world_frame"
        );
        let sync_at = body.find(sync_needle.as_str()).expect("sync call");
        let skies = body
            .find("self.event_skies_phase(dt);")
            .expect("event_skies_phase call");
        let time = body.find("self.time_phase(dt);").expect("time_phase call");
        assert!(
            skies < time && time < sync_at,
            "A10-0069: the edge sync runs after the world step's UpdateTime"
        );
        let draw = body
            .find("self.camera_scene_tail(dt, screen);")
            .expect("camera_scene_tail call");
        assert!(sync_at < draw, "sync before the tail/draw");
    }
}

/// fix7 ch-03 (A5-C0015) — `Main.cs:18253-18256` / `:18328-18331` /
/// `:18354`: the `netMode == 2` early-outs of `UpdateWorld_Gores`,
/// `UpdateWorld_Dust` and `UpdateWorld_FloatingText` belong to the dedicated
/// server process. The Host & Play human runs a netMode-1 client
/// (`Netplay.StartTcpClient`, `Main.cs:53415`) that owns the local player, so
/// `NetRole::Host` must only be treated as a server when `player` is `None`.
#[cfg(test)]
mod a5_c0015_tests {
    use crate::app::flow::front_flow_tests::{flow_app, install_frame_world};
    use crate::app::NetRole;
    use crate::player::Player;
    use glam::Vec2;

    fn in_world_app() -> crate::app::App {
        let mut app = flow_app(None, vec![], vec![]);
        install_frame_world(&mut app);
        app.player = Some(Player::spawn(&app.world));
        app.window_focused = true;
        app
    }

    fn host(port: u16) -> NetRole {
        NetRole::Host(crate::net::Server::start(port, String::new()).expect("server"))
    }

    fn seed_gore(app: &mut crate::app::App) {
        let p = app.player.as_ref().map_or(app.camera, |p| Vec2::new(p.x, p.y));
        *app.gore.slot_mut(0) = tr_core::gore::Gore {
            position: p,
            velocity: Vec2::new(1.0, 0.0),
            gore_type: 1,
            scale: 1.0,
            alpha: 255,
            active: true,
            time_left: 100,
            ..Default::default()
        };
    }

    fn seed_dust(app: &mut crate::app::App) -> f32 {
        let camera = app.camera;
        let slot = &mut app.dust.slots_mut()[0];
        *slot = tr_core::particles::Dust {
            dust_index: 0,
            position: camera,
            velocity: Vec2::new(2.0, 0.0),
            no_gravity: true,
            scale: 1.0,
            active: true,
            dust_type: 9999,
            alpha: 255,
            first_frame: false,
            ..Default::default()
        };
        slot.position.x
    }

    fn seed_combat_text(app: &mut crate::app::App) -> i32 {
        let mut text = crate::combat_text::CombatText::default();
        text.active = true;
        text.lifetime = 10;
        text.alpha = 1.0;
        text.scale = 1.0;
        app.combat_texts = vec![text];
        10
    }

    fn run_world_step(app: &mut crate::app::App) -> Vec<&'static str> {
        crate::app::frame::phase_trace::take();
        let (sw, sh) = app.screen_size();
        app.update_world_frame(1.0 / 60.0, Vec2::new(sw, sh));
        crate::app::frame::phase_trace::take()
    }

    /// Host & Play (`NetRole::Host` + local player) is the netMode-1 client:
    /// the gore pool, dust pool and combat text all tick, and the gore pool
    /// keeps accepting `NewGore` (`gore.net_mode != 2`). A headless host
    /// (`player == None`) stays the dedicated server: no visual pool walk,
    /// `gore.net_mode == 2`.
    #[test]
    fn a5_c0015_host_and_play_ticks_visual_pools_but_dedicated_host_skips_them() {
        // Host & Play: Host role + local player.
        let mut app = in_world_app();
        app.net = host(0);
        assert!(!app.server_only(), "Host with the local player is not server-only");
        seed_gore(&mut app);
        seed_dust(&mut app);
        let dust_x = app.dust.slots()[0].position.x;
        let life = seed_combat_text(&mut app);
        let trace = run_world_step(&mut app);
        assert!(
            trace.contains(&"gores") && trace.contains(&"dust") && trace.contains(&"floating_text"),
            "Host & Play walks UpdateWorld_Gores/Dust/FloatingText: {trace:?}"
        );
        assert!(
            app.gore.slot(0).updated,
            "UpdateWorld_Gores ran on the Host & Play player process"
        );
        assert!(
            app.dust.slots()[0].position.x > dust_x,
            "UpdateWorld_Dust ran on the Host & Play player process"
        );
        assert_eq!(
            app.combat_texts[0].lifetime,
            life - 1,
            "CombatText.UpdateCombatText ran on the Host & Play player process"
        );
        assert_eq!(
            app.gore.net_mode, 1,
            "Host & Play is Main.netMode == 1, so NewGore is not refused (`Gore.cs:1362-1365`)"
        );

        // Dedicated host: Host role with no local player.
        let mut server = in_world_app();
        server.player = None;
        server.net = host(0);
        assert!(server.server_only(), "Host without a local player is the dedicated server");
        seed_gore(&mut server);
        seed_dust(&mut server);
        let dust_x = server.dust.slots()[0].position.x;
        let life = seed_combat_text(&mut server);
        let trace = run_world_step(&mut server);
        assert!(
            !trace.contains(&"gores") && !trace.contains(&"dust") && !trace.contains(&"floating_text"),
            "the dedicated server early-outs UpdateWorld_Gores/Dust/FloatingText: {trace:?}"
        );
        assert!(!server.gore.slot(0).updated, "no gore pool tick on the dedicated server");
        assert_eq!(
            server.dust.slots()[0].position.x, dust_x,
            "no dust pool tick on the dedicated server"
        );
        assert_eq!(
            server.combat_texts[0].lifetime, life,
            "no combat-text tick on the dedicated server"
        );
        assert_eq!(
            server.gore.net_mode, 2,
            "the dedicated server keeps the Main.netMode == 2 NewGore gate"
        );
    }

    /// Source pin: `update_world_frame` gates the three visual pools on
    /// `server_only()` (not the bare Host role), and `floating_text_phase`
    /// uses the same dedicated-server discriminator for CombatText.
    #[test]
    fn a5_c0015_server_only_gate_replaces_the_role_gate() {
        let src = include_str!("world.rs");
        let u = src
            .find("pub(super) fn update_world_frame")
            .expect("update_world_frame");
        let u_end = src[u..]
            .find("pub(super) fn draw_half_pre_snapshots")
            .expect("draw_half_pre_snapshots")
            + u;
        let body = &src[u..u_end];
        assert!(
            body.contains("let server_only = self.server_only();"),
            "update_world_frame uses the dedicated-server discriminator"
        );
        assert!(
            !body.contains("let is_host = matches!(self.net, crate::app::NetRole::Host(_));"),
            "the bare Host role must not skip the visual pools"
        );
        let ft = src
            .find("fn floating_text_phase(&mut self, screen: Vec2)")
            .expect("floating_text_phase");
        let ft_body = &src[ft..ft + 1200.min(src.len() - ft)];
        assert!(
            ft_body.contains("if !self.server_only() {"),
            "floating_text_phase gates CombatText on server_only()"
        );
        assert!(
            !ft_body.contains("role_net_mode(&self.net) != 2"),
            "the bare Host role must not skip CombatText in Host & Play"
        );
        let helper = src
            .find("fn server_only(&self) -> bool")
            .expect("server_only helper");
        let helper_body = &src[helper..helper + 160.min(src.len() - helper)];
        assert!(
            helper_body.contains("NetRole::Host(_)) && self.player.is_none()"),
            "server_only = Host role && no local player"
        );
        let bare_role_gate = ["crate::bug_net::role_net_mode(&self.net)", " != 2"].concat();
        assert!(
            !src.contains(bare_role_gate.as_str()),
            "no bare-role netMode==2 gate remains in world.rs"
        );
    }
}

/// fix7 low-b04 (A5-C0689 / A5-C0690): the gores phase snapshots the
/// player-rect list only when the gore pool has an active slot, and the dust
/// phase builds the NPC / projectile displacement snapshots only when an
/// active dust actually carries the matching `customData` tag.
#[cfg(test)]
mod a5_low_b04_tests {
    use crate::app::flow::front_flow_tests::{flow_app, install_frame_world};
    use crate::npc::{Npc, NpcKind};
    use crate::player::Player;
    use glam::Vec2;

    fn in_world_app() -> crate::app::App {
        let mut app = flow_app(None, vec![], vec![]);
        install_frame_world(&mut app);
        app.player = Some(Player::spawn(&app.world));
        app
    }

    #[test]
    fn a5_c0689_gores_phase_skips_player_snapshot_without_active_gores() {
        let src = include_str!("world.rs");
        let g = src.find("fn gores_phase(&mut self)").expect("gores_phase");
        let g_end = src[g..]
            .find("fn projectiles_phase")
            .expect("projectiles_phase")
            + g;
        let body = &src[g..g_end];
        let gate = body.find(".any(|g| g.active)").expect("active-gore gate");
        let snap = body
            .find("Vec::with_capacity(1 + self.remote_players.len())")
            .expect("player snapshot");
        assert!(
            gate < snap,
            "C0689: the active-gore gate must precede the player-rect snapshot"
        );
        assert!(
            body[..gate].contains(".gore"),
            "the gate reads the live gore pool"
        );

        // Behaviour: an idle pool stays a no-op, an active slot still updates.
        let mut app = in_world_app();
        app.gores_phase();
        assert!(!app.gore.slot(0).updated, "idle gore pool untouched");
        let p = app.player.as_ref().map_or(app.camera, |p| Vec2::new(p.x, p.y));
        *app.gore.slot_mut(0) = tr_core::gore::Gore {
            position: p,
            velocity: Vec2::new(1.0, 0.0),
            gore_type: 1,
            scale: 1.0,
            alpha: 255,
            active: true,
            time_left: 100,
            ..Default::default()
        };
        app.gores_phase();
        assert!(app.gore.slot(0).updated, "active gore still updates");
        crate::app::frame::phase_trace::take();
    }

    #[test]
    fn a5_c0690_dust_phase_builds_deltas_only_for_tagged_active_dust() {
        let src = include_str!("world.rs");
        let d = src
            .find("fn dust_phase(&mut self, dt: f32)")
            .expect("dust_phase");
        let d_end = src[d..]
            .find("pub(super) fn time_phase")
            .expect("time_phase")
            + d;
        let body = &src[d..d_end];
        let npc_gate = body.find("let needs_npc_deltas").expect("npc-delta gate");
        let npc_walk = body.find("self.npcs").expect("npc walk");
        assert!(npc_gate < npc_walk, "C0690: NPC snapshot is gated");
        let proj_gate = body
            .find("let needs_projectile_deltas")
            .expect("projectile-delta gate");
        let proj_walk = body.find("self.projectiles").expect("projectile walk");
        assert!(proj_gate < proj_walk, "C0690: projectile snapshot is gated");

        // Behaviour: an active type-272 tagged dust still follows the NPC's
        // per-tick displacement (`Dust.cs:2405-2409`).
        let run = |npc_x: f32, old_x: f32| -> Vec2 {
            let mut app = in_world_app();
            let mut npc = Npc::new(NpcKind::OldMan, npc_x, 300.0, 1, 0.0);
            npc.old_x = old_x;
            npc.old_y = 300.0;
            app.npcs.push(npc);
            let slot = &mut app.dust.slots_mut()[0];
            *slot = tr_core::particles::Dust {
                dust_index: 0,
                position: Vec2::new(300.0, 300.0),
                velocity: Vec2::new(1.0, 0.0),
                no_gravity: true,
                scale: 1.0,
                active: true,
                dust_type: 272,
                alpha: 255,
                custom_npc: Some(0),
                ..Default::default()
            };
            app.dust_phase(1.0 / 60.0);
            app.dust.slots()[0].position
        };
        let still = run(300.0, 300.0);
        let moved = run(305.0, 300.0);
        assert!(
            (moved.x - still.x - 5.0).abs() < 1e-4,
            "type-272 follower adds the NPC x displacement ({still:?} vs {moved:?})"
        );
        assert!(
            (moved.y - still.y).abs() < 1e-4,
            "y displacement is zero ({still:?} vs {moved:?})"
        );
        crate::app::frame::phase_trace::take();
    }
}
