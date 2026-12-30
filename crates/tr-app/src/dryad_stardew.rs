//! The Dryad's Stardew Valley bit (W4-f30, progression 46
//! INTERDIMENSIONAL_RECYCLING).
//!
//! `Main.CanDryadPlayStardewAnimation` (`Main.cs:41529-41537`), the
//! `StardewValleyBit` interaction (`NPCInteractions.cs:79-103`, registered
//! `:518` — LIVE code, not the dead `DryadText_WorldPurityOrStardewValleyBit`
//! wrapper), `Main.DryadText_Do_StardewValleyBit` (`Main.cs:41350-41365`),
//! `NPC.HaveDryadDoStardewAnimation` (`NPC.cs:19232-19278`) and the chat
//! panel's text override (`NPCChatPanel.OverrideChatTextWithShenanigans`,
//! `NPCChatPanel.cs:197-215`).
//!
//! The gift: holding the Joja Cola (5275) while talking to the Dryad (20,
//! not already in the animation state 24) shows the "Give Cola" button
//! (`StardewTalk.GiveColaButtonText`, `NPCInteractions.cs:92-95`); the
//! click consumes one cola (`Player.ConsumeItem(5275, reverseOrder: true)`,
//! `Player.cs:9338-9377`), sets the Dryad to the animation state 24, spawns
//! the Junimo (projectile 995, aiStyle 192) and fires progression 46.
//!
//! Remaining deferred half (cited, docs/ANALYSIS.md "The Dryad Joja bit (W4-f30)"):
//! the `NetMessage.SendData(144)` client relay (the port's host path runs
//! `HaveDryadDoStardewAnimation` directly). The `DryadPurification`
//! world-status button (`NPCInteractions.cs:105-130`, registered `:519`) is
//! wired end to end: `ui/npc_chat.rs` (`live_interactions` / label `inter[49]`)
//! and `app/clicks.rs` (portrait hop, sound 12,
//! `lang::dryad_world_status_dialog`, special event 27 when entirely pure).
//!
//! The Junimo's AI_192 fall/opacity animation is ported and live:
//! `AI_192_GetJuminoFall` / `AI_192_JuminoAnimation` (`Projectile.cs:42196-42340`)
//! → `projectile_ai_misc::jumino_fall` / `ai_jumino`, dispatched by
//! `projectile.rs` aiStyle 192, with the completion gift drained in
//! `world_sim/projectiles.rs`.

use crate::app::App;
use crate::npc::{Npc, NpcKind};

/// `Main.CanDryadPlayStardewAnimation` (`Main.cs:41529-41537`): the held
/// item is the Joja Cola (5275), the talk NPC is the Dryad (20) and she is
/// not already in the animation state 24.
///
/// Kind-only form (no `IsAir`/stack information — tests and the slot-aware
/// wrapper): the C# gate is `!heldItem.IsAir && heldItem.type == 5275`
/// (`Item.cs:379-389` — `IsAir` is true when `stack <= 0`), so production
/// callers use `can_dryad_play_stardew_animation_slot` (pub(crate)); the UI
/// gates in `app/clicks.rs` / `app/frame/draw.rs` pass the selected slot.
pub fn can_dryad_play_stardew_animation(held_kind: u16, talk_npc: Option<&Npc>) -> bool {
    match talk_npc {
        Some(n) => n.kind == NpcKind::Dryad && n.ai[0] != 24.0 && held_kind == 5275,
        None => false,
    }
}

/// Slot-aware `Main.CanDryadPlayStardewAnimation` (`Main.cs:41529-41537`):
/// `!heldItem.IsAir && heldItem.type == 5275` (`Item.cs:379-389`) plus the
/// Dryad / animation-state gates. `pub(crate)`: the single slot-aware entry
/// for the UI gates (`app/clicks.rs`, `app/frame/draw.rs`) and the gift.
pub(crate) fn can_dryad_play_stardew_animation_slot(
    held: Option<&crate::item::ItemSlot>,
    talk_npc: Option<&Npc>,
) -> bool {
    matches!(held, Some(s) if !s.is_air() && s.kind == 5275)
        && can_dryad_play_stardew_animation(5275, talk_npc)
}

/// `Player.ConsumeItem(5275, reverseOrder: true)` (`Player.cs:9338-9377`):
/// one cola off the LAST matching cell of the 58 carry slots in the C#
/// reverse order `i = 57 .. 0` — ammo `57..54`, coins `53..50`, grid `49..0`
/// (`Player.inventory[58]`, `Player.cs:1560`). A drained cell turns to air
/// (`SetDefaults(0)`), which also clears its favorite flag (`Item.cs:41237`);
/// the port stores favorites positionally in `App.favorite_slots` using the
/// same vanilla index space (`inv::coin_slot_index` 50..54,
/// `inv::ammo_slot_index` 54..58), so the emptied cell's key is pruned.
/// Returns whether one was consumed. The void-bag arm (`includeVoidBag`) is
/// false here — the C# call passes only `reverseOrder`.
fn take_cola_slot(
    slot: &mut crate::item::ItemSlot,
    fav_idx: usize,
    favorite_slots: &mut Vec<usize>,
) -> bool {
    if slot.count > 0 && slot.kind == 5275 {
        slot.count -= 1;
        if slot.count == 0 {
            *slot = crate::item::EMPTY_SLOT;
            favorite_slots.retain(|&f| f != fav_idx);
        }
        return true;
    }
    false
}

fn consume_one_cola(
    inventory: &mut [crate::item::ItemSlot],
    coins: &mut [crate::item::ItemSlot],
    ammo: &mut [crate::item::ItemSlot],
    favorite_slots: &mut Vec<usize>,
) -> bool {
    for (k, slot) in ammo.iter_mut().enumerate().rev() {
        if take_cola_slot(slot, crate::inv::ammo_slot_index(k), favorite_slots) {
            return true;
        }
    }
    for (k, slot) in coins.iter_mut().enumerate().rev() {
        if take_cola_slot(slot, crate::inv::coin_slot_index(k), favorite_slots) {
            return true;
        }
    }
    for (i, slot) in inventory.iter_mut().enumerate().rev() {
        if take_cola_slot(slot, i, favorite_slots) {
            return true;
        }
    }
    false
}

/// `Main.DryadText_Do_StardewValleyBit` (`Main.cs:41350-41365`) + the
/// `StardewValleyBit.Interact` head (`NPCInteractions.cs:97-102`: the
/// portrait hop `Main.DoNPCPortraitHop` `Main.cs:41755-41758` + sound 12;
/// the sound stays at the click arm, the hop reset is folded here). Consumes
/// the cola, sets the Dryad's animation state, spawns the Junimo, prints the
/// thank-you line and fires 46. Returns whether the gift ran.
pub fn dryad_do_stardew_valley_bit(app: &mut App) -> bool {
    // The condition re-check (the button only shows while it holds, but the
    // held item / talk NPC may have changed since the draw).
    let ok = {
        let held = app.inventory.get(app.selected);
        can_dryad_play_stardew_animation_slot(
            held,
            app.talk_npc.and_then(|i| app.npcs.get(i)),
        )
    };
    if !ok {
        return false;
    }
    // `NPCInteractions.cs:99` — `Main.DoNPCPortraitHop` (`Main.cs:41755-41758`).
    crate::ui::npc_chat::do_npc_portrait_hop(app);
    // `:41352-41353` — the static latches.
    app.prevent_joja_cola_dialog = true;
    app.reroll_dryad_text = 2;
    // `:41354` — `Main.LocalPlayer.ConsumeItem(5275, reverseOrder: true)`.
    consume_one_cola(
        &mut app.inventory,
        &mut app.equip.coins,
        &mut app.equip.ammo,
        &mut app.favorite_slots,
    );
    // `:41355-41362` — `if (netMode == 1) NetMessage.SendData(144); else
    // NPC.HaveDryadDoStardewAnimation();` — the client asks the host, the
    // host / single-player runs the animation directly.
    if let crate::app::NetRole::Client(client) = &app.net {
        client.send(&crate::net::C2s::RequestQuestEffect);
    } else {
        have_dryad_do_stardew_animation(app);
    }
    // `:41363` — the thank-you line.
    app.npc_chat_text = crate::lang::text("StardewTalk.PlayerGivesCola");
    // `:41364` — progression 46 (INTERDIMENSIONAL_RECYCLING).
    let _ = app.notify_progression_net(46);
    true
}

/// `NPC.HaveDryadDoStardewAnimation` (`NPC.cs:19232-19278`): the FIRST live
/// Dryad enters the animation state 24 (480 ticks), faces right, and the
/// Junimo (projectile 995) spawns above the ground 100 px to her right.
pub fn have_dryad_do_stardew_animation(app: &mut App) {
    // `:19234-19240` — the first active Dryad (the port's `hp > 0` liveness).
    let Some(idx) = app.npcs.iter().position(|n| n.hp > 0 && n.kind == NpcKind::Dryad) else {
        return;
    };
    let (nx, ny, nw, nh) = {
        let n = &mut app.npcs[idx];
        // `:19241-19248` — the state writes.
        n.local_ai[2] = 480.0;
        n.ai[0] = 24.0;
        n.ai[1] = 480.0;
        n.ai[2] = 0.0;
        n.local_ai[3] = 0.0;
        n.net_update = true;
        n.facing = 1;
        n.sprite_dir = 1;
        let (w, h) = n.size();
        (n.x, n.y, w, h)
    };
    // `:19249-19250` — the scan anchor: `Bottom + (100, 0)` in tiles.
    let bottom_x = nx + nw * 0.5;
    let bottom_y = ny + nh;
    let anchor_x = bottom_x + 100.0;
    let px = (anchor_x / 16.0) as i32;
    let py = (bottom_y / 16.0) as i32;
    // `:19251` — `p.Y = Clamp(p.Y - 10, 10, maxTilesY - 10)`.
    // Saturating max: tiny test worlds (< 20 rows) would otherwise give
    // max < min and panic; production worlds keep the exact bound.
    let max_y = app.world.height.saturating_sub(10).max(10);
    let mut py = (py - 10).clamp(10, max_y);
    let start_y = py;
    let end_y = py + 15;
    // `:19252-19268` — the 15-row ground scan; the first solid row stops it
    // (`flag` true only when that row is the START row).
    let mut flag = false;
    for j in start_y..end_y {
        py = j;
        let solid = app
            .world
            .tile(px, j)
            .is_some_and(|t| t.active() && tr_core::tiledata::TILE_SOLID.has(t.kind));
        if solid {
            if j == start_y {
                flag = true;
            }
            break;
        }
    }
    // `:19269-19274` — the spawn point: `p.ToWorldCoordinates(8, 0) + (0, -52)`,
    // or the anchor itself when the ground was the start row.
    let spawn = if flag {
        glam::Vec2::new(anchor_x, bottom_y)
    } else {
        glam::Vec2::new(px as f32 * 16.0 + 8.0, py as f32 * 16.0)
    };
    let spawn = spawn + glam::Vec2::new(0.0, -52.0);
    // `:19275` — `Projectile.NewProjectile(..., 995, 0, 0f, Main.myPlayer)`.
    // The Junimo's 240x104 box centres on the spawn point (the C# X/Y
    // overload, `Projectile.cs:10943-10944`'s `X - width/2, Y - height/2`).
    let owner = app.local_id as u8;
    if let Some(slot) = app.projectiles.spawn_with_data_ai_owned(
        995, owner, spawn.x - 120.0, spawn.y - 52.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0,
    ) {
        // `:9500-9511` — the Junimo row: friendly, penetrate -1,
        // tileCollide false, ignoreWater, timeLeft *= 5.
        let p = &mut app.projectiles.slots_mut()[slot];
        p.friendly = true;
        p.tile_collide = false;
        p.ignore_water = true;
    }
}

/// `NPCChatPanel.OverrideChatTextWithShenanigans` (`NPCChatPanel.cs:197-215`):
/// the Dryad's cola text override + the reroll state machine. Runs per draw
/// while the panel is up. Returns the text to show (the caller writes it back
/// to `Main.npcChatText` on the reroll arm).
///
/// `talk_npc` is the talk index; `held_kind` the selected item; the Dryad's
/// `ai[0]` is read off the NPC list. The `GetChat()` reroll (the `:208` arm)
/// needs the full chat context — the caller supplies the re-rolled line.
pub fn override_dryad_chat_text(
    app: &mut App,
    held_kind: u16,
) -> Option<String> {
    let talk = app.talk_npc?;
    let npc = app.npcs.get(talk)?;
    let can = held_kind == 5275
        && can_dryad_play_stardew_animation_slot(app.inventory.get(app.selected), Some(npc));
    let ai0 = npc.ai[0];
    let is_dryad = npc.kind == NpcKind::Dryad;
    let active = npc.hp > 0;
    // `:201-204` — the Dryad entered the animation state: 2 → 1.
    if ai0 == 24.0 && app.reroll_dryad_text == 2 {
        app.reroll_dryad_text = 1;
    }
    // `:205-210` — she left it while the reroll is armed: re-roll to GetChat.
    if can
        && app.reroll_dryad_text == 1
        && ai0 != 24.0
        && active
        && is_dryad
    {
        app.reroll_dryad_text = 0;
        app.prevent_joja_cola_dialog = true;
        // The caller re-rolls `GetChat()` (the full context lives there).
        return Some(String::new()); // the sentinel: "re-roll needed"
    }
    // `:211-214` — the holding-cola reminder.
    if can && !app.prevent_joja_cola_dialog {
        return Some(crate::lang::text("StardewTalk.PlayerHasColaAndIsHoldingIt"));
    }
    None
}

/// The `StardewValleyBit` button's label (`NPCInteractions.cs:92-95`).
pub fn give_cola_button_text() -> String {
    crate::lang::text("StardewTalk.GiveColaButtonText")
}

/// `NPC.GetChat` head (`NPC.cs:95052-95059`, after the `nextDialogue` early
/// return): the static Joja latches clear on every fresh chat line. The
/// only call site is that GetChat head (`world_sim/npcs.rs`); the chat
/// close (`Main.CloseNPCChatOrSign`, `Main.cs:41760-41772`) does NOT touch
/// them, matching C#.
pub fn reset_joja_latches(app: &mut App) {
    app.prevent_joja_cola_dialog = false;
    app.reroll_dryad_text = 0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// A rig with a live Dryad as the talk NPC and a cola in the hotbar.
    fn rig() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        let mut dryad = Npc::new(NpcKind::Dryad, 100.0, 100.0, 1, 0.0);
        dryad.hp = dryad.max_hp;
        app.npcs.push(dryad);
        app.talk_npc = Some(0);
        app.inventory[0] = crate::item::ItemSlot {
            kind: 5275, name: crate::registry::name(5275), count: 3, prefix: 0,
        };
        app.selected = 0;
        app
    }

    /// `Main.CanDryadPlayStardewAnimation` (`Main.cs:41529-41537`): the cola
    /// held + the Dryad talk NPC + not already animating.
    #[test]
    fn f30_the_stardew_condition_reads_the_cola_and_the_dryad() {
        let app = rig();
        let dryad = app.npcs.get(0);
        assert!(can_dryad_play_stardew_animation(5275, dryad));
        // No cola: no bit.
        assert!(!can_dryad_play_stardew_animation(0, dryad));
        // Already animating (state 24): no bit.
        let mut animating = app.npcs[0].clone();
        animating.ai[0] = 24.0;
        assert!(!can_dryad_play_stardew_animation(5275, Some(&animating)));
        // A non-Dryad: no bit.
        let guide = Npc::new(NpcKind::Guide, 0.0, 0.0, 1, 0.0);
        assert!(!can_dryad_play_stardew_animation(5275, Some(&guide)));
        // No talk NPC: no bit.
        assert!(!can_dryad_play_stardew_animation(5275, None));
        // `Item.IsAir` (`Item.cs:379-389`): type 5275 with stack <= 0 is
        // air — `!heldItem.IsAir && heldItem.type == 5275` (`Main.cs:41532`)
        // rejects a zero-stack slot.
        let aired = crate::item::ItemSlot { kind: 5275, name: "", count: 0, prefix: 0 };
        assert!(aired.is_air());
        assert!(!can_dryad_play_stardew_animation_slot(Some(&aired), dryad));
        let held = crate::item::ItemSlot { kind: 5275, name: "", count: 1, prefix: 0 };
        assert!(can_dryad_play_stardew_animation_slot(Some(&held), dryad));
        assert!(!can_dryad_play_stardew_animation_slot(None, dryad));
    }

    /// `Main.DryadText_Do_StardewValleyBit` (`Main.cs:41350-41365`) + the
    /// `StardewValleyBit.Interact` head (`NPCInteractions.cs:97-102`: the
    /// `Main.DoNPCPortraitHop` reset, `Main.cs:41755-41758`): the gift
    /// consumes one cola, sets the Dryad to state 24, spawns the Junimo (995),
    /// prints the thank-you line and fires 46 (INTERDIMENSIONAL_RECYCLING).
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn f30_the_gift_consumes_the_cola_and_fires_46() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig();
        // `NPCInteractions.cs:99` — the Interact head hops the portrait.
        app.npc_chat_portrait_frame_counter = 37;
        assert!(dryad_do_stardew_valley_bit(&mut app));
        assert_eq!(
            app.npc_chat_portrait_frame_counter, 0,
            "Main.DoNPCPortraitHop (`NPCInteractions.cs:99`)"
        );
        // One cola consumed (3 → 2).
        assert_eq!(app.inventory[0].count, 2, "ConsumeItem(5275)");
        // The Dryad entered the animation state 24 (`NPC.cs:19242`).
        assert_eq!(app.npcs[0].ai[0], 24.0);
        assert_eq!(app.npcs[0].ai[1], 480.0);
        assert_eq!(app.npcs[0].local_ai[2], 480.0);
        assert_eq!(app.npcs[0].facing, 1);
        // The Junimo spawned (projectile 995).
        assert!(
            app.projectiles.slots().iter().any(|p| p.active && p.kind == 995),
            "the Junimo spawned"
        );
        // The thank-you line + the latches.
        assert_eq!(app.npc_chat_text, crate::lang::text("StardewTalk.PlayerGivesCola"));
        assert!(app.prevent_joja_cola_dialog);
        assert_eq!(app.reroll_dryad_text, 2);
        // Progression 46 fired.
        let row = app.achievements.list.iter().find(|a| a.name == "INTERDIMENSIONAL_RECYCLING").unwrap();
        assert!(row.completed, "INTERDIMENSIONAL_RECYCLING (46) fired");
        // A second gift refuses (the Dryad is animating now).
        assert!(!dryad_do_stardew_valley_bit(&mut app));
    }

    /// `Player.ConsumeItem(5275, reverseOrder: true)` (`Player.cs:9338-9377`):
    /// the LAST matching cell drains first; a drained cell turns to air.
    #[test]
    fn f30_the_cola_consumes_from_the_last_cell() {
        let mut inv = vec![crate::item::EMPTY_SLOT; 50];
        let mut coins = [crate::item::EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [crate::item::EMPTY_SLOT; crate::inv::AMMO];
        let mut favs = Vec::new();
        inv[2] = crate::item::ItemSlot { kind: 5275, name: "", count: 1, prefix: 0 };
        inv[40] = crate::item::ItemSlot { kind: 5275, name: "", count: 2, prefix: 0 };
        assert!(consume_one_cola(&mut inv, &mut coins, &mut ammo, &mut favs));
        assert_eq!(inv[40].count, 1, "the last cell drains first");
        assert_eq!(inv[2].count, 1, "the earlier cell untouched");
        assert!(consume_one_cola(&mut inv, &mut coins, &mut ammo, &mut favs));
        assert_eq!(inv[40].count, 0, "the last cell aired");
        assert_eq!(inv[40].kind, 0, "SetDefaults(0)");
        assert!(consume_one_cola(&mut inv, &mut coins, &mut ammo, &mut favs));
        assert_eq!(inv[2].count, 0, "then the earlier cell");
        assert!(!consume_one_cola(&mut inv, &mut coins, &mut ammo, &mut favs), "no cola left");
    }

    /// A5 C0237 — `Player.ConsumeItem(5275, reverseOrder: true)`
    /// (`Player.cs:9343-9359`) walks `i = 57 .. 0` over the full carry
    /// inventory: ammo[3..0] (57..54), coins[3..0] (53..50), then grid[49..0];
    /// a drained cell's `SetDefaults(0)` clears its favorite (`Item.cs:41237`),
    /// so the emptied slot's `App.favorite_slots` key (vanilla numbering) goes
    /// too, while a remaining stack keeps its star.
    #[test]
    fn a5_c0237_cola_consumes_from_ammo_coins_then_grid_and_clears_favorite() {
        let mut inv = vec![crate::item::EMPTY_SLOT; 50];
        let mut coins = [crate::item::EMPTY_SLOT; crate::inv::COINS];
        let mut ammo = [crate::item::EMPTY_SLOT; crate::inv::AMMO];
        let cola = |count| crate::item::ItemSlot { kind: 5275, name: "", count, prefix: 0 };
        inv[49] = cola(1);
        inv[0] = cola(2);
        coins[2] = cola(1);
        ammo[1] = cola(1);
        // Favorites in the vanilla key space: grid 0/49, coin 52, ammo 55.
        let mut favs = vec![0usize, 49, crate::inv::coin_slot_index(2), crate::inv::ammo_slot_index(1)];
        // 57..54: ammo[1] (55) is the highest cola cell.
        assert!(consume_one_cola(&mut inv, &mut coins, &mut ammo, &mut favs));
        assert_eq!(ammo[1].kind, 0, "ammo[1] (inventory[55]) drained first");
        assert!(!favs.contains(&crate::inv::ammo_slot_index(1)), "favorite cleared with SetDefaults(0)");
        assert_eq!(inv[49].count, 1, "grid untouched while ammo has a cola");
        // 53..50: coins[2] (52) next.
        assert!(consume_one_cola(&mut inv, &mut coins, &mut ammo, &mut favs));
        assert_eq!(coins[2].kind, 0, "coins[2] (inventory[52]) second");
        assert!(!favs.contains(&crate::inv::coin_slot_index(2)));
        // 49..0: grid[49] (count 1) drains and clears its favorite.
        assert!(consume_one_cola(&mut inv, &mut coins, &mut ammo, &mut favs));
        assert_eq!(inv[49].kind, 0);
        assert!(!favs.contains(&49), "grid favorite cleared");
        // grid[0] still has a stack: decrement keeps the star.
        assert!(consume_one_cola(&mut inv, &mut coins, &mut ammo, &mut favs));
        assert_eq!(inv[0].count, 1);
        assert!(favs.contains(&0), "a partial stack keeps its favorite");
        assert!(consume_one_cola(&mut inv, &mut coins, &mut ammo, &mut favs));
        assert_eq!(inv[0].kind, 0);
        assert!(!favs.contains(&0), "the emptied stack's favorite is cleared");
        assert!(!consume_one_cola(&mut inv, &mut coins, &mut ammo, &mut favs));
    }

    /// `NPCChatPanel.OverrideChatTextWithShenanigans` (`NPCChatPanel.cs:197-215`):
    /// the holding-cola reminder prints while the bit is available; the
    /// post-gift reroll state machine walks 2 → 1 → 0.
    #[test]
    fn f30_the_chat_override_and_the_reroll_machine() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig();
        // The reminder prints while the cola is held + the bit available.
        let text = override_dryad_chat_text(&mut app, 5275);
        assert_eq!(text, Some(crate::lang::text("StardewTalk.PlayerHasColaAndIsHoldingIt")));
        // The gift latches prevent + reroll 2.
        dryad_do_stardew_valley_bit(&mut app);
        // The Dryad is animating (24): the reroll walks 2 → 1.
        let _ = override_dryad_chat_text(&mut app, 5275);
        assert_eq!(app.reroll_dryad_text, 1);
        // She leaves the state (ai[0] back to 0): the reroll fires (the
        // sentinel) and walks 1 → 0, prevent latches.
        app.npcs[0].ai[0] = 0.0;
        let text = override_dryad_chat_text(&mut app, 5275);
        assert_eq!(text, Some(String::new()), "the reroll sentinel");
        assert_eq!(app.reroll_dryad_text, 0);
        assert!(app.prevent_joja_cola_dialog);
        // The `NPC.GetChat` head reset (`NPC.cs:95052-95059`): C#
        // `Main.CloseNPCChatOrSign` (`Main.cs:41760-41772`) leaves them.
        reset_joja_latches(&mut app);
        assert!(!app.prevent_joja_cola_dialog);
        assert_eq!(app.reroll_dryad_text, 0);
    }

    /// `Main.CanDryadPlayStardewAnimation` (`Main.cs:41531-41535`):
    /// `!heldItem.IsAir && heldItem.type == 5275`; `Item.IsAir` is true when
    /// `stack <= 0` (`Item.cs:379-389`). A zero-stack 5275 slot is air — no
    /// gift, no latches, no animation, no Junimo, no hop, and the chat
    /// override prints no reminder.
    #[test]
    fn f30_the_gift_and_chat_override_refuse_an_aired_cola_slot() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig();
        app.inventory[0].count = 0; // kind stays 5275, stack 0 => IsAir
        assert!(app.inventory[0].is_air(), "the slot is air");
        let counted = can_dryad_play_stardew_animation_slot(
            app.inventory.get(app.selected),
            app.talk_npc.and_then(|i| app.npcs.get(i)),
        );
        assert!(!counted, "an aired 5275 slot is not a held cola");
        assert_eq!(
            override_dryad_chat_text(&mut app, 5275),
            None,
            "no cola reminder for an aired slot"
        );
        app.npc_chat_portrait_frame_counter = 33;
        assert!(!dryad_do_stardew_valley_bit(&mut app));
        assert!(!app.prevent_joja_cola_dialog, "no latch");
        assert_eq!(app.reroll_dryad_text, 0, "no reroll arm");
        assert_eq!(app.npcs[0].ai[0], 0.0, "the Dryad stays idle");
        assert!(
            !app.projectiles.slots().iter().any(|p| p.active && p.kind == 995),
            "no Junimo"
        );
        assert_eq!(app.npc_chat_portrait_frame_counter, 33, "no hop on the refused gift");
    }
}
