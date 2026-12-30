//! The tile right-click INTERACT/DOORS family of the editing loop (S1-K-4e):
//! `interact_tile` (the port's `Player.TileInteractionsUse` hook), the door
//! open/close/blocked cue + drop mapping (`interaction_events`), the furniture
//! arms (bank/chest toggle, lever/switch/timer, chair sit, bed spawn/sleep,
//! clock, candle, station filter), the Lihzahrd Altar summon
//! (`Player.cs:33072-33104`, `NPC.cs:81451-81513`), the snap gate
//! (`Player.IsWithinSnappngRangeToTile`), the `Player.CheckSpawn` bed checks
//! and the `Collision.EmptyTile` entity half, moved verbatim out of
//! `world_sim/editing.rs`; `interact_tile` is `pub(super)` and re-imported by
//! `editing`, so the `update_editing` caller seam is unchanged, and
//! `bed_spawn_valid`/`check_bed_spawn` are `pub(crate) use`-re-exported so
//! `player.rs`/`world_sim/player.rs` stay unchanged.

use glam::Vec2;
use tr_core::tiledata as td;
use tr_core::{TILE_PX, edit};

use crate::app::App;
use crate::npc::{Npc, NpcKind};
use crate::player::Player;
use crate::registry;

use super::super::items::{spawn_item_drop_centre, spawn_item_drop_centre_prefix};

/// The right-click interaction hook (the port's `TileInteractionsUse`):
/// dispatches the world interaction at `(tx, ty)` through
/// [`tr_core::edit::interact_at`] and applies its effects — the door cue
/// (`SoundEngine.PlaySound(8/:9)`, `WorldGen.cs:37732/:31906`), the drop
/// spawns of any cleanup kills, the frame-cache invalidation. Returns whether
/// the click was consumed; `false` lets the caller fall through to the place
/// path.
/// `TileInteractionsUse`'s Lihzahrd Altar arm (`Player.cs:33072-33104`):
/// the gates are `!NPC.AnyNPCs(245) && Main.hardMode &&
/// NPC.downedPlantBoss`; the 58-slot inventory scan consumes one Power
/// Cell 1293; the roar is `SoundID.Roar` (15) and the summon is
/// `NPC.SpawnOnPlayer(plr, 245)`. The click is consumed whether or not
/// the gates pass (the C#'s `flag2 = true`).
fn use_golem_altar(app: &mut App) -> bool {
    // B5-17 - `NPC.AnyNPCs(245)` (`NPC.cs:89873-89883`) tests the ACTIVE
    // flag only, not hp. The port keeps no separate `active` field (dead
    // NPCs are `retain`-removed at the end of the death tick), so "present
    // in the roster" is the port's active proxy; the hp gate is dropped.
    let gated = app
        .npcs
        .iter()
        .any(|n| n.kind == NpcKind::Golem)
        || !app.world.hard_mode
        || !app.world.downed_plant_boss;
    if !gated {
        // The inventory scan (`Player.cs:33078-33090`): the C# walks
        // `inventory[0..58]` — the grid + the coin/ammo rows (the trash 58
        // is OUTSIDE this loop, unlike the chest key's `<= 58`). The first
        // 1293 row decrements; a zero stack clears (`SetDefaults(0)`).
        // W4-g43 doc-sweep: the old grid-only scan missed the coin/ammo rows.
        for slot in app
            .inventory
            .iter_mut()
            .chain(app.equip.coins.iter_mut())
            .chain(app.equip.ammo.iter_mut())
        {
            // B5-17 - the C# scan (`Player.cs:33078-33090`) has no stack
            // test before `stack--`; the port's `count > 0` precondition is
            // dropped.
            if slot.kind == 1293 {
                slot.count = slot.count.saturating_sub(1);
                if slot.count == 0 {
                    *slot = crate::item::EMPTY_SLOT;
                }
                // W4-e10 — `Player.cs:33094`: `PlaySound(15,
                // (int)position.X, (int)position.Y, 0)` — case 15 slot 0
                // (the playing guard, no draws), at the player's
                // TOP-LEFT, BEFORE `NPC.SpawnOnPlayer(245)` (`:33097`).
                let (plx, ply) = app
                    .player
                    .as_ref()
                    .map(|p| (p.x, p.y))
                    .unwrap_or((0.0, 0.0));
                app.audio.play_roar(0, plx, ply);
                // `Player.cs:33094-33102` — the roar is local on both roles;
                // the spawn is local off-client (`netMode != 1`) and the
                // `61 SpawnBossInvader` request on a client (`whoAmI, 245`),
                // the host spawning through `NPC.SpawnOnPlayer`.
                if matches!(app.net, crate::app::NetRole::Client(_)) {
                    let player = app.local_id as i16;
                    if let crate::app::NetRole::Client(client) = &app.net {
                        client.send(&crate::net::C2s::SpawnBossEvent(
                            crate::net::SpawnBossEvent { player, event: 245 },
                        ));
                    }
                } else {
                    spawn_golem_on_altar(app);
                }
                break;
            }
        }
    }
    true
}

// B5-12 - the duplicate app-side `UnlockDoor` walk lived here. The live
// `unlock_temple_door` now calls `fire_unlock_door` (the core
// `edit::unlock_door` + the cue/dust/progression tail), so there is one
// implementation.

/// One `WorldGen.UnlockDoor` call + its cue/dust/progression tail
/// (`WorldGen.cs:38030`/:38043). The Unlock play is draw-free (case 22)
/// and 2D-attenuated at the door's middle row — the plain `play_at` path
/// (the `Chest.Unlock` precedent, `chest.rs:1061`).
fn fire_unlock_door(app: &mut App, tx: i32, ty: i32) {
    let Some(top) = edit::unlock_door(&mut app.world, tx, ty) else {
        // `WorldGen.UnlockDoor` is void; its internal early returns
        // (`WorldGen.cs:38018-38029`) do not cancel the client's `52` report
        // (`Player.cs:33123-33126`/`:33142-33145`).
        if let crate::app::NetRole::Client(client) = &app.net {
            client.send(&crate::net::C2s::LockAndUnlock(crate::net::LockAndUnlock {
                action: 2,
                x: tx as i16,
                y: ty as i16,
            }));
        }
        return;
    };
    // AUDIT-4 c3891: case 22 is the single-voice Unlock pool
    // (`LegacySoundPlayer.cs:938-942`, draw-free) — route through it.
    app.audio.play_single_voice(
        "Unlock",
        tx as f32 * TILE_PX,
        (top + 1) as f32 * TILE_PX,
    );
    // B5-16 - `WorldGen.cs:38038-38041`: 4x `Dust.NewDust` type 11 per door
    // cell (12 calls), each drawing `Main.rand` velocity. The dust stream
    // then matches the C#.
    {
        let ctx = app.spawn_ctx();
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        for k in top..=top + 2 {
            for _ in 0..4 {
                app.dust.new_dust(
                    rng,
                    &ctx,
                    &app.world,
                    Vec2::new(tx as f32 * TILE_PX, k as f32 * TILE_PX),
                    16,
                    16,
                    11,
                    0.0,
                    0.0,
                    0,
                    tr_core::particles::Color::default(),
                    1.0,
                );
            }
        }
    }
    let _ = app.notify_progression_net(22); // `:38043`
    // `Player.cs:33123-33126`/`:33142-33145` — after `WorldGen.UnlockDoor`
    // a client (`netMode == 1`) reports the unlock to the host with
    // `NetMessage.SendData(52, -1, -1, null, whoAmI, 2f, myX, myY)`; the
    // host runs `UnlockDoor` + the effects and relays (`MessageBuffer.cs:
    // 2545-2552`). The clicked cell rides `x`/`y` (the walk finds the top).
    if let crate::app::NetRole::Client(client) = &app.net {
        client.send(&crate::net::C2s::LockAndUnlock(crate::net::LockAndUnlock {
            action: 2,
            x: tx as i16,
            y: ty as i16,
        }));
    }
    app.world_key = None;
}

/// `NPC.SpawnOnPlayer`'s case-245 arm (`NPC.cs:81451-81513`): the
/// ±20-tile scan around the player for the altar's origin cell
/// (`type == 237 && frameX == 18 && frameY == 0`), the 50-tile solid
/// scans up and down that column (`WorldGen.SolidTile`'s
/// active/!solidTop/!halfBrick/slope-0/!inActive shape; the null cell reads
/// solid but an out-of-range read throws and the catch answers not-solid,
/// `WorldGen.cs:70876-70892`), then the Golem lands at the
/// column's `(up + up + down) / 3` pixel Y, targeting the player, with the
/// "HasAwoken" announcement (`ChatColors.BossOrEvent`). Returns false when
/// no altar is in range (the C#'s try/catch no-spawn path).
/// W4-g43 doc-sweep fidelity fixes vs the C#:
/// - the scan bounds are EXCLUSIVE-upper (`j < num2 + 20`, `:81470/:81472`
///   — the old `..=` included the +20 row/col);
/// - the `num4 <= 0 || num5 <= 0` refusal (`:81481`) — no altar found keeps
///   the 0/0 init and refuses, and an altar ON row/col 0 refuses too;
/// - `NPC.NewNPC` takes the spawn point as the BOTTOM centre (`:81749`,
///   `nPC.Bottom = (X, Y)` → `position = (X - w/2, Y - h)`): the old
///   top-left write sat the body 140 px too high;
/// - `target = plr` + `targetSetFrame` (`:81505-81506`);
/// - the announcement is `Announcement.HasAwoken` formatted with the NPC
///   name (`:81507`), `ChatColors.BossOrEvent` — not the server-message
///   "The Golem has awoken!" literal;
/// - the `try`/`catch` (`:81464-81513`): the first `Main.tile[j, k]` read
///   outside the world throws and the catch aborts the spawn, so a ±20 box
///   that leaves `[0, width) × [0, height)` refuses up front (the port's
///   `World::tile` returns `None` for OOB instead of throwing).
fn spawn_golem_on_altar(app: &mut App) -> bool {
    let Some(player) = app.player.as_ref() else {
        return false;
    };
    let (pcx, pcy) = player.center();
    let cx_t = (pcx / TILE_PX) as i32;
    let cy_t = (pcy / TILE_PX) as i32;
    // `NPC.cs:81464-81513` — the scan's `Main.tile[j, k]` reads throw on
    // the first out-of-range cell and the enclosing `catch` returns before
    // any spawn (`j` in `cx_t-20..cx_t+20`, `k` in `cy_t-20..cy_t+20`,
    // exclusive upper bounds at `:81470-81472`). Emulate the catch by
    // refusing whenever the box leaves the world.
    let (world_w, world_h) = (app.world.width, app.world.height);
    if cx_t - 20 < 0 || cy_t - 20 < 0 || cx_t + 19 >= world_w || cy_t + 19 >= world_h {
        return false;
    }
    // `:81468-81480` — the last-match scan (the C# keeps overwriting
    // num4/num5, so the LAST matching cell in row-major order wins).
    let mut altar: Option<(i32, i32)> = None;
    for j in (cx_t - 20)..(cx_t + 20) {
        for k in (cy_t - 20)..(cy_t + 20) {
            if app
                .world
                .tile(j, k)
                .is_some_and(|t| t.active() && t.kind == 237 && t.frame_x == 18 && t.frame_y == 0)
            {
                altar = Some((j, k));
            }
        }
    }
    let Some((ax, ay)) = altar else {
        return false;
    };
    // `:81481-81484` — the zero-coordinate refusal.
    if ax <= 0 || ay <= 0 {
        return false;
    }
    // `WorldGen.SolidTile` (`WorldGen.cs:70872-70893`): the null cell reads
    // TRUE (`:70876-70879`), but an out-of-range index throws and the catch
    // returns FALSE (`:70889-70892`). The port has no null tile — `World::tile`
    // returns `None` for OOB — so `None` is the C# catch arm, not the null
    // cell. The active arm also refuses actuated tiles (`!inActive()`).
    let solid = |j: i32, k: i32| -> bool {
        match app.world.tile(j, k) {
            None => false,
            Some(t) => {
                t.active()
                    && tr_core::tiledata::TILE_SOLID.has(t.kind)
                    && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
                    && !t.half_brick()
                    && t.slope() == 0
                    && !t.inactive()
            }
        }
    };
    // `:81485-81502` — both scans start at the altar row; the up-scan's
    // exclusive lower bound is `num5 - 50` (the C# `num8 > num5 - 50`).
    let mut up = ay - 15;
    for k in ((ay - 49).max(0)..=ay).rev() {
        if solid(ax, k) {
            up = k;
            break;
        }
    }
    let mut down = ay - 15;
    for k in ay..(ay + 50) {
        if solid(ax, k) {
            down = k;
            break;
        }
    }
    // `:81503` — NewNPC(X: num4*16+8, Y: (num6+num6+num7)/3*16): the BOTTOM
    // centre (`:81749`), resolved over the seed-adjusted `SetDefaults` box
    // (A03-0002: 245 Golem FTW 0.5x / 70 box, tenth 0.5x).
    let spawn_x = ax as f32 * TILE_PX + 8.0;
    let spawn_y = ((up + up + down) / 3) as f32 * TILE_PX;
    let mut golem = Npc::spawn_seed_adjusted(
        NpcKind::Golem,
        spawn_x,
        spawn_y,
        1,
        0.0,
        crate::npc::SeedAdjust::from_world(&app.world),
    );
    golem.hp = golem.max_hp;
    // `NPC.NewNPC` (`NPC.cs:81751`): `timeLeft = (int)((double)activeTime * 1.25)`
    // = 937 — the Golem 245 is not in `DoesntDespawnToInactivity`, so the altar
    // summon carries the stock despawn window (the `SpawnOnPlayer` Golem arm
    // stamps the same value).
    golem.stamp_new_npc_window();
    // `:81505-81506` — the target latch (the solo player is slot 0; the
    // EverLastingTicker stand-in is the port's frame counter convention).
    golem.target = app.local_id as i32;
    golem.target_set_frame = app.frame_count;
    // A05-0047 / `NPC.cs:81731` — `NPC.NewNPC`'s For-the-Worthy `Next(3)`
    // draw on the `UpdatePlayers` stream (`Player.cs:33097` spawn path;
    // `SpawnOnPlayer` case 245 → `SpawnBoss` → `NewNPC`).
    if app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
    {
        let _ = app
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .next_max(3);
    }
    app.npcs.push(golem);
    // `:81507` — `Announcement.HasAwoken` with the NPC's net name,
    // `ChatColors.BossOrEvent` (the WoF precedent's literal stand-in shape,
    // but the correct colour + the localized template).
    let text = crate::lang::text_args(
        "Announcement.HasAwoken",
        &[crate::lang::npc_name(245)],
    );
    crate::chat::broadcast_death_text(&mut app.chat, &text, crate::chat::COLOR_BOSS_OR_EVENT);
    true
}

/// W4-c36 DOC-SWEEP — the locked Lihzahrd door's key pay + unlock
/// (`Player.cs:33105-33149` + `WorldGen.UnlockDoor` `WorldGen.cs:38015-38044`):
/// the inventory scan (grid + coins + ammo — the C# `for < 58`, no trash
/// slot) pays one Temple Key 1141, then `UnlockDoor` walks up to the door's
/// frameY-594 top cell, plays `SoundID.Unlock` (22) at `(i*16, top*16+16)`,
/// shifts the three locked cells' frameY by +54 (the unlocked frames) and
/// fires progression 22 → TEMPLE_RAIDER. The `!flag9 && useVoidBag()`
/// fallback scans bank4 with the same pay/unlock shape. The dust burst
/// (4× Dust 11 per cell, `WorldGen.cs:38038-38041`) is emitted in
/// `fire_unlock_door` on the UpdatePlayers stream; the MP `52` client send
/// (`:33123-33126`/`:33142-33145`) also rides `fire_unlock_door`.
fn unlock_temple_door(app: &mut App, tx: i32, ty: i32) {
    // `:33112-33129` — the inventory key scan. The pay lands first, the
    // unlock after the slot borrow releases (`unlock_door` takes the app).
    let mut paid = false;
    for slot in app
        .inventory
        .iter_mut()
        .chain(app.equip.coins.iter_mut())
        .chain(app.equip.ammo.iter_mut())
    {
        if slot.kind == 1141 && slot.count > 0 {
            slot.count -= 1;
            if slot.count == 0 {
                *slot = crate::item::EMPTY_SLOT;
            }
            paid = true;
            break;
        }
    }
    if paid {
        fire_unlock_door(app, tx, ty);
        return;
    }
    // `:33130-33149` — the void-bag bank4 fallback.
    if crate::chest::use_void_bag(app) {
        let mut vault_paid = false;
        if let Some(p) = app.player.as_mut() {
            for slot in p.banks[3].iter_mut() {
                if slot.kind == 1141 && slot.count > 0 {
                    slot.count -= 1;
                    if slot.count == 0 {
                        *slot = crate::item::EMPTY_SLOT;
                    }
                    vault_paid = true;
                    break;
                }
            }
        }
        if vault_paid {
            fire_unlock_door(app, tx, ty);
        }
    }
}

// B5-12 - the app-side `UnlockDoor` copy lived here; `fire_unlock_door`
// (the core `edit::unlock_door` + tail) is the single implementation.

/// `Player.UsingOrReusingItem` (`Player.cs:4055-4065`): `itemAnimation > 0 ||
/// reuseDelay > 0 || channel || pendingItemReuse` — the `!UsingOrReusingItem`
/// arm gates on tiles 334/395/698 (`Player.cs:32749`/`:32865`/`:32870`).
fn using_or_reusing_item(app: &App) -> bool {
    app.swing > 0.0
        || app.reuse_delay > 0.0
        || app.pending_item_reuse
        || app.player.as_ref().is_some_and(|p| p.channel)
}

/// `Player.ItemFitsWeaponRack` (`Player.cs:54771-54788`): the old 334
/// weapon-rack fit gate.
fn item_fits_weapon_rack(held: &crate::item::ItemSlot) -> bool {
    let Some(def) = registry::get(held.kind) else {
        return false;
    };
    let flag = def.fishing_pole > 0 || matches!(held.kind, 905 | 1326 | 5335);
    ((def.damage > 0) || flag) && def.use_style != 0 && held.count > 0
}

/// `TEWeaponsRack.FitsWeaponFrame` (`TEWeaponsRack.cs:178-189`).
fn fits_weapon_frame(held: &crate::item::ItemSlot) -> bool {
    if held.is_air() {
        return false;
    }
    let Some(def) = registry::get(held.kind) else {
        return false;
    };
    if def.fishing_pole > 0
        || crate::sortdata::CAN_BE_PLACED_ON_WEAPON_RACKS.get(held.kind)
    {
        return true;
    }
    def.damage > 0 && def.use_style != 0 && held.count > 0
}

/// `TEDisplayDoll`/`TEHatRack` and the item-holding TEs decode the entity
/// anchor from the clicked cell's frame (`TEItemFrame.cs:98-105`,
/// `TEDeadCellsDisplayJar.cs:98-105`, `TEWeaponsRack.cs:165-166`,
/// `TEDisplayDoll.cs:517-521`, `TEHatRack.cs:235-236`).
fn te_anchor_cell(app: &App, kind: u16, click_x: i32, click_y: i32) -> (i32, i32) {
    let (fx, fy) = app
        .world
        .tile(click_x, click_y)
        .map_or((0i32, 0i32), |t| (i32::from(t.frame_x), i32::from(t.frame_y)));
    match kind {
        395 => (
            click_x - i32::from(fx % 36 != 0),
            click_y - i32::from(fy % 36 != 0),
        ),
        698 => (
            click_x - i32::from(fx % 18 != 0),
            click_y - i32::from(fy % 36 != 0),
        ),
        471 => (click_x - (fx % 54 / 18), click_y - (fy % 54 / 18)),
        470 => (click_x - i32::from(fx % 36 != 0), click_y - fy / 18),
        475 => (click_x - (fx % 54 / 18), click_y - fy / 18),
        _ => (click_x, click_y),
    }
}

/// `TEItemFrame.TryPlacing` (`TEItemFrame.cs:69-86`) and the three twins
/// (`TEFoodPlatter.cs:70-87`, `TEWeaponsRack.cs:136-153`,
/// `TEDeadCellsDisplayJar.cs:69-86`) on the local SP/host path: RangeFrame,
/// refund when the entity is missing, old-item `DropItem`, then the new slot
/// write. Returns the entity id when the slot was written (host `86` echo).
fn te_placing_local(
    app: &mut App,
    te_kind: tr_core::tile_entities::TeKind,
    x: i32,
    y: i32,
    item_kind: u16,
    prefix: u8,
    stack: u16,
) -> Option<u32> {
    let (end_x, end_y) = match te_kind {
        tr_core::tile_entities::TeKind::ItemFrame => (x + 2, y + 2),
        tr_core::tile_entities::TeKind::WeaponsRack => (x + 3, y + 3),
        tr_core::tile_entities::TeKind::DeadCellsDisplayJar => (x + 1, y + 2),
        _ => (x + 1, y + 1),
    };
    // `WorldGen.RangeFrame(x, y, x+N, y+N)` (`WorldGen.cs:81909-81922`).
    let _ = tr_core::framing::reframe_rect(
        &mut app.world,
        x - 1,
        y - 1,
        end_x + 1,
        end_y + 1,
        false,
    );
    app.queue_map_range_frame(x, y, end_x, end_y);
    app.world.revision = app.world.revision.wrapping_add(1);
    app.world_key = None;
    let entity_id = app
        .world
        .tile_entities
        .get_at(x as i16, y as i16)
        .filter(|e| e.kind == te_kind)
        .map(|e| e.id);
    let Some(entity_id) = entity_id else {
        // `Item.NewItem(source, x*16, y*16, box, box, type, stack, prefix)`
        // (`TEItemFrame.cs:74` etc.): the 16x16 rect centres at +8, the jar's
        // 32x32 at +16.
        let box_px = if te_kind == tr_core::tile_entities::TeKind::DeadCellsDisplayJar {
            32.0
        } else {
            16.0
        };
        let centre = Vec2::new(
            x as f32 * TILE_PX + box_px * 0.5,
            y as f32 * TILE_PX + box_px * 0.5,
        );
        if stack > 0 && item_kind != 0 {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            spawn_item_drop_centre_prefix(
                &mut app.items,
                rng,
                item_kind,
                u32::from(stack),
                centre,
                u16::from(prefix),
            );
        }
        return None;
    };
    // `if (result.item.stack > 0) result.DropItem()` (`TEItemFrame.cs:77-80`).
    let old = app
        .world
        .tile_entities
        .get_at(x as i16, y as i16)
        .and_then(|e| match &e.data {
            tr_core::tile_entities::TeData::Item(Some(it)) if it.stack > 0 => Some(*it),
            _ => None,
        });
    if let Some(old) = old {
        // `DropItem`'s rect: 32x32 for the frame / rack / jar, 16x16 for the
        // platter (`TEItemFrame.cs:64`, `TEWeaponsRack.cs:131`,
        // `TEDeadCellsDisplayJar.cs:64`, `TEFoodPlatter.cs:65`).
        let box_px = if te_kind == tr_core::tile_entities::TeKind::FoodPlatter {
            16.0
        } else {
            32.0
        };
        let centre = Vec2::new(
            x as f32 * TILE_PX + box_px * 0.5,
            y as f32 * TILE_PX + box_px * 0.5,
        );
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        spawn_item_drop_centre_prefix(&mut app.items, rng, old.kind, 1, centre, u16::from(old.prefix));
    }
    let new_item = tr_core::tile_entities::TeItem {
        kind: item_kind,
        prefix,
        stack,
    };
    app.world.tile_entities.set_item(entity_id, Some(new_item));
    app.world_key = None;
    Some(entity_id)
}

/// `TEItemFrame.PlaceItemInFrame` (`TEItemFrame.cs:122-170`) and the three
/// twins on the right-click path: item-time gate, old-item fail hit, client
/// `89/123/133/149` request or local `TryPlacing`, then one held item spent.
fn te_place_item_in_frame(
    app: &mut App,
    kind: u16,
    te_kind: tr_core::tile_entities::TeKind,
    click_x: i32,
    click_y: i32,
) {
    // `if (!player.ItemTimeIsZero) return;` (`TEItemFrame.cs:124`).
    if app.item_time > 0.0 {
        return;
    }
    let (ax, ay) = te_anchor_cell(app, kind, click_x, click_y);
    let exists = app
        .world
        .tile_entities
        .get_at(ax as i16, ay as i16)
        .is_some_and(|e| e.kind == te_kind);
    if !exists {
        return;
    }
    let stocked = app
        .world
        .tile_entities
        .get_at(ax as i16, ay as i16)
        .is_some_and(|e| {
            matches!(
                &e.data,
                tr_core::tile_entities::TeData::Item(Some(it)) if it.stack > 0
            )
        });
    if stocked {
        // `WorldGen.KillTile(x, y, fail: true)` (`TEItemFrame.cs:142`): the
        // fail tick drops the stored item and keeps the tile.
        super::play_kill_fail_cue(app, ax, ay);
        if app.is_client() {
            app.request_edit(ax, ay, 0, 1);
        }
    }
    let held = app.inventory[app.selected];
    if app.is_client() {
        // `NetMessage.SendData(89/123/133/149, ..., x, y, selectedItem, ...)`:
        // the host runs `TryPlacing` (`world_sim`'s `host_try_placing`).
        let item = crate::net::TryPlacingItem {
            x: ax as i16,
            y: ay as i16,
            kind: held.kind as i16,
            prefix: held.prefix as u8,
            stack: 1,
        };
        if let crate::app::NetRole::Client(client) = &app.net {
            match kind {
                395 => client.send(&crate::net::C2s::ItemFrameTryPlacing(item)),
                698 => client.send(&crate::net::C2s::DeadCellsJarTryPlacing(item)),
                520 => client.send(&crate::net::C2s::FoodPlatterTryPlacing(item)),
                _ => client.send(&crate::net::C2s::WeaponsRackTryPlacing(item)),
            }
        }
    } else if let Some(id) = te_placing_local(
        app,
        te_kind,
        ax,
        ay,
        held.kind,
        held.prefix as u8,
        1,
    ) {
        app.sync_tile_entity_net(id);
    }
    let slot = app.selected;
    if app.inventory[slot].count > 0 {
        app.inventory[slot].count -= 1;
        if app.inventory[slot].count == 0 {
            app.inventory[slot] = crate::item::EMPTY_SLOT;
            app.mouse_item = crate::item::EMPTY_SLOT;
        }
    }
    if slot == 58 {
        app.mouse_item = app.inventory[slot].clone_item();
    }
    app.mine_released = false; // `releaseUseItem = false` (`TEItemFrame.cs:166`)
    // `player.mouseInterface = true` (`TEItemFrame.cs:167`, `TEFoodPlatter.cs:150`):
    // the port's one-tick claim (`mouse_interface_now`), cleared at the next
    // update head (`world.rs`).
    app.fullmap_close_mouse_claim = true;
    // `PlayDroppedItemAnimation(20)` (`TEItemFrame.cs:168`, `TEWeaponsRack.cs:231`,
    // `TEDeadCellsDisplayJar.cs:168`; `Player.cs:5214-5239`): JustDroppedAnItem,
    // SetItemAnimation(20) + SetItemTime(20), and the held-projectile /
    // aiStyle-61/160 interrupt. `TEFoodPlatter.cs:149-151` sets only
    // releaseUseItem + mouseInterface — no drop animation.
    if kind != 520 {
        app.swing = 20.0 / 60.0;
        app.swing_max = 20.0 / 60.0;
        app.swing_style = 0;
        app.item_time = 20.0 / 60.0;
        if let Some(p) = app.player.as_mut() {
            p.just_dropped_an_item = true;
        }
        drop_animation_interrupt_actions(app);
    }
}

/// `Player.DropSelectedItem_InterruptActionsThatUseAnimations`
/// (`Player.cs:5222-5240`): the owned held projectile dies first, then every
/// owned aiStyle-61/160 projectile (fishing bobbers / kites). Twin of the
/// private `items::drop_interrupt_actions` (same C# body).
fn drop_animation_interrupt_actions(app: &mut App) {
    let owner = app.local_id as u8;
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

/// `TEItemFrame.OnPlayerInteraction` (`TEItemFrame.cs:88-115`) /
/// `TEDeadCellsDisplayJar.cs:88-115` / `TEFoodPlatter.cs:89-106` /
/// `TEWeaponsRack.cs:155-176`: place the held item (fit + not favorited) or
/// remove the stored one with a fail hit. The click is consumed either way.
fn te_on_player_interaction(app: &mut App, kind: u16, click_x: i32, click_y: i32) {
    let held = app.inventory[app.selected];
    let favorited = app.is_favorite(app.selected);
    let fits = match kind {
        395 | 698 => held.count > 0,
        520 => held.count > 0 && crate::sortdata::IS_FOOD.get(held.kind),
        471 => fits_weapon_frame(&held),
        _ => false,
    };
    let te_kind = match kind {
        395 => tr_core::tile_entities::TeKind::ItemFrame,
        698 => tr_core::tile_entities::TeKind::DeadCellsDisplayJar,
        520 => tr_core::tile_entities::TeKind::FoodPlatter,
        _ => tr_core::tile_entities::TeKind::WeaponsRack,
    };
    if fits && !favorited {
        if let Some(p) = app.player.as_mut() {
            p.gamepad_enable_grapple_cooldown();
        }
        te_place_item_in_frame(app, kind, te_kind, click_x, click_y);
        return;
    }
    let (ax, ay) = te_anchor_cell(app, kind, click_x, click_y);
    let stocked = app
        .world
        .tile_entities
        .get_at(ax as i16, ay as i16)
        .filter(|e| e.kind == te_kind)
        .is_some_and(|e| {
            matches!(
                &e.data,
                tr_core::tile_entities::TeData::Item(Some(it)) if it.stack > 0
            )
        });
    if stocked {
        if let Some(p) = app.player.as_mut() {
            p.gamepad_enable_grapple_cooldown();
        }
        let (kx, ky) = if kind == 471 {
            (ax, ay)
        } else {
            (click_x, click_y)
        };
        super::play_kill_fail_cue(app, kx, ky);
        if app.is_client() {
            app.request_edit(ax, ay, 0, 1);
        }
    }
}

/// `Player.PlaceWeapon` (`Player.cs:54790-54872`): the old 334 weapon rack
/// stores the held item into the 2-row frame `(frameX = type + 5000/20000 +
/// 100, prefix + 10000/25000)`; the old weapon (if any) returns through the
/// `KillTile(fail: true)` tick.
fn place_weapon_334(app: &mut App, x: i32, y: i32) {
    if !app
        .world
        .tile(x, y)
        .is_some_and(|t| t.active() && t.kind == 334)
    {
        return;
    }
    let mut yy = y;
    let mut frame_y = i32::from(app.world.tile(x, yy).map_or(0, |t| t.frame_y)) / 18;
    while 1 > frame_y {
        yy += 1;
        frame_y = i32::from(app.world.tile(x, yy).map_or(0, |t| t.frame_y)) / 18;
    }
    while 1 < frame_y {
        yy -= 1;
        frame_y = i32::from(app.world.tile(x, yy).map_or(0, |t| t.frame_y)) / 18;
    }
    let mut num2 = i32::from(app.world.tile(x, yy).map_or(0, |t| t.frame_x));
    let mut num3 = 0;
    while num2 >= 5000 {
        num2 -= 5000;
        num3 += 1;
    }
    if num3 != 0 {
        num2 = (num3 - 1) * 18;
    }
    let mut flag = false;
    if num2 >= 54 {
        num2 -= 54;
        flag = true;
    }
    let xx = x - num2 / 18;
    // `int num4 = Main.tile[x, y].frameX; ... while (num4 >= 5000) num4 -= 5000;`
    // is read but never used after the reduction — not carried.
    super::play_kill_fail_cue(app, xx, yy);
    if app.is_client() {
        app.request_edit(xx, yy, 0, 1);
        app.request_edit(xx + 1, yy, 0, 1);
    }
    app.block_mouse = true; // `Main.blockMouse = true` (`:54841`)
    let (num5, num6) = if flag { (20000, 25000) } else { (5000, 10000) };
    let held = app.inventory[app.selected];
    let left_frame = held.kind as i32 + num5 + 100;
    let right_frame = i32::from(held.prefix) + num6;
    if let Some(t) = app.world.tile_mut(xx, yy) {
        t.frame_x = left_frame as i16;
    }
    if let Some(t) = app.world.tile_mut(xx + 1, yy) {
        t.frame_x = right_frame as i16;
    }
    // `SendTileSquare(-1, x, y)` / `SendTileSquare(-1, x+1, y)` (A09-0084):
    // the frameX pair rides the standard C# `20` square, not the removed
    // private `17` kind 24. A05-0131: `request_tile_square` is role-aware
    // (Client -> `C2s::SectionRange`, Host relay, SP no-op).
    app.request_tile_square(xx, yy, 1, 1);
    app.request_tile_square(xx + 1, yy, 1, 1);
    let slot = app.selected;
    if app.inventory[slot].count > 0 {
        app.inventory[slot].count -= 1;
        if app.inventory[slot].count == 0 {
            app.inventory[slot] = crate::item::EMPTY_SLOT;
            app.mouse_item = crate::item::EMPTY_SLOT;
        }
    }
    if slot == 58 {
        app.mouse_item = app.inventory[slot].clone_item();
    }
    app.mine_released = false; // `releaseUseItem = false` (`:54869`)
    app.world_key = None;
}

/// `Player.ConsumeItem` (`Player.cs` — the first 0..58 slot matching `kind`):
/// the port's inventory + coins + ammo arrays in that order.
fn consume_item_anywhere(app: &mut App, kind: u16) -> bool {
    for slot in app
        .inventory
        .iter_mut()
        .chain(app.equip.coins.iter_mut())
        .chain(app.equip.ammo.iter_mut())
    {
        if slot.kind == kind && slot.count > 0 {
            slot.count -= 1;
            if slot.count == 0 {
                *slot = crate::item::EMPTY_SLOT;
            }
            return true;
        }
    }
    false
}

/// `Player.cs:32840-32861`: the gem-lock toggle — `netMode != 1` runs
/// `WorldGen.ToggleGemLock` locally; a client sends `105 GemLockToggle`.
fn gem_lock_activate(app: &mut App, x: i32, y: i32, on: bool) {
    if app.is_client() {
        if let crate::app::NetRole::Client(client) = &app.net {
            client.send(&crate::net::C2s::GemLockToggle(crate::net::GemLockToggle {
                x: x.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                y: y.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                on,
            }));
        }
    } else {
        app.toggle_gem_lock_local(x, y, on);
    }
}

/// A05-0131 — `WorldGen.Switch*` queues its tail `SendTileSquare` in
/// `Wiring::tile_square_echoes` on any netMode != 0 (`WorldGen.cs:51527`,
/// `:51675`, `:51725`); the `update_wiring` drain sends that queue through
/// the Host-only `send_tile_square_echo`. A right-click on an MP client must
/// still reach the server, and a Host must not broadcast twice, so drain the
/// queue here and forward every square through the role-aware
/// `request_tile_square` (Client -> `C2s::SectionRange`, Host relay, SP no-op).
fn forward_tile_square_echoes(app: &mut App) {
    for (x, y, w, h) in app.wiring.take_tile_square_echoes() {
        app.request_tile_square(x, y, w, h);
    }
}

pub(super) fn interact_tile(app: &mut App, tx: i32, ty: i32) -> bool {
    // `Player.cs:32416-32419`: `if (WiresUI.Open ||
    // ownedProjectileCounts[651] > 0) return;` — no tile interaction while
    // the wire radial is open or a Wire Kite is out.
    if app.wires_radial.active
        || app
            .player
            .as_ref()
            .is_some_and(|p| p.owned_projectile_counts[651] > 0)
    {
        return false;
    }
    // `TileInteractionsUse`'s type-212 Snowball Launcher arm
    // (`Player.cs:32426-32469`): the first arm, independent of the release
    // flag. A click on an active launcher (tile 212) while the 7-tick
    // interaction cooldown is spent sets the cooldown, plays the
    // `SoundID.Item11` style façade at the player's top-left, then fires a
    // Snowball 166 (damage 35, knockback 3.5) from the launcher's 3×3
    // frame anchor. `flag2 = true` consumes the click;
    // `originatedFromActivableTile` (`:32468`) has no reader in 1.4.6.2.
    if app
        .world
        .tile(tx, ty)
        .is_some_and(|t| t.active() && t.kind == 212)
        && app
            .player
            .as_ref()
            .is_some_and(|p| p.snow_ball_launcher_interaction_cooldown <= 0)
    {
        let tile = app.world.tile(tx, ty).copied().unwrap_or_default();
        if let Some(p) = app.player.as_mut() {
            p.snow_ball_launcher_interaction_cooldown = 7; // `:32429`
        }
        let (plx, ply) = app
            .player
            .as_ref()
            .map(|p| (p.x, p.y))
            .unwrap_or((0.0, 0.0));
        // `:32430` — `SoundEngine.PlaySound(SoundID.Item11, position)`: the
        // style façade at the player's TOP-LEFT (the GetRandomPitch
        // NextFloat is audio-only; case 2's `Next(-6, 7)` pitch draw rides
        // `UpdatePlayers` after the attenuation gate).
        if let Some(idx) = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.name == "Item11")
        {
            app.audio.play_use_sound(
                idx as u16,
                plx,
                ply,
                0.0,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
        }
        // `:32431-32443` — the 3×3 frame anchor: `num2` is the column
        // (`(frameX/18)/3`) that picks the launch side; `num`/`num3` are the
        // origin cell (`myX - frameX/18 % 3`, `myY - frameY/18 % 3`).
        let fx = tile.frame_x as i32 / 18;
        let mut num = fx;
        let mut num2 = 0;
        while num >= 3 {
            num2 += 1;
            num -= 3;
        }
        let origin_x = tx - num;
        let mut num3 = tile.frame_y as i32 / 18;
        while num3 >= 3 {
            num3 -= 3;
        }
        let origin_y = ty - num3;
        // `:32444-32446` — the three velocity draws, in the C# order:
        // `Next(450)` (speed 12..16.5), `Next(85, 105)`, `Next(-35, 11)`.
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let speed = 12.0f32 + rng.next_max(450) as f32 * 0.01f32;
        let mut num5 = rng.next_range(85, 105) as f32;
        let num6 = rng.next_range(-35, 11) as f32;
        // `:32450-32460` — `(num + 2) * 16 - 8`, `(num3 + 2) * 16 - 8 - 4`;
        // column 0 flips the X speed and pulls X left 14 + 2, the other
        // columns push it right 14.
        let mut cx = ((origin_x + 2) * 16 - 8) as f32;
        let cy = ((origin_y + 2) * 16 - 8 - 4) as f32;
        if num2 == 0 {
            num5 = -num5;
            cx -= 14.0;
            cx -= 2.0;
        } else {
            cx += 14.0;
        }
        // `:32461-32466` — normalise then scale by the speed magnitude.
        let mut vx = num5;
        let mut vy = num6;
        let len = (vx * vx + vy * vy).sqrt();
        let k = speed / len;
        vx *= k;
        vy *= k;
        // `:32467` — `NewProjectile(..., 166, 35, 3.5f, Main.myPlayer,
        // -Main.rand.Next(0, 16))`: the X/Y arguments are the CENTRE
        // (`Projectile.cs:10943-10944` subtracts half the box), so the
        // port's top-left seam subtracts the Snowball half-box; the
        // `Next(0, 16)` ai0 draw runs at the call, after the three draws.
        let ai0 = -(rng.next_range(0, 16) as f32);
        let (hw, hh) = crate::projectile::proj_data(crate::projectile::SNOWBALL)
            .map_or((7.0, 7.0), |d| (d.w * 0.5, d.h * 0.5));
        app.projectiles.spawn_with_data_ai_owned(
            crate::projectile::SNOWBALL,
            app.local_id as u8,
            cx - hw,
            cy - hh,
            vx,
            vy,
            35,
            3.5,
            ai0,
            0.0,
        );
        return true;
    }
    let Some(cur) = app.world.tile(tx, ty).copied() else {
        return false;
    };
    // A05-0061 / `Player.cs:33253-33325`: the cannon (tile 209) right-click
    // arm. Always consumes the click (`flag2 = true`): rotates the 4×3 frame
    // (frameY ±54; frameX ±72 on the side-facing styles 3/4), echoes the 4×3
    // square when it moved, and fires `WorldGen.ShootFromCannon` from the
    // middle column (`num60 == 2`) of styles 3/4 with angle `frameY / 54`,
    // ammo `frameX / 72 + 1`, damage 0, knockback 0, `fromWire: false`.
    if cur.active() && cur.kind == 209 {
        let fx = i32::from(cur.frame_x);
        let fy = i32::from(cur.frame_y);
        let num54 = fx % 72 / 18;
        let num55 = fy % 54 / 18;
        let ax = tx - num54;
        let ay = ty - num55;
        let num58 = fy / 54;
        let num59 = fx / 72;
        let mut num60 = -1;
        if num54 == 1 || num54 == 2 {
            num60 = num55;
        }
        let mut num61 = 0;
        if num54 == 3 || (num54 == 2 && num59 != 3 && num59 != 4) {
            num61 = -54;
        }
        if num54 == 0 || (num54 == 1 && num59 != 3 && num59 != 4) {
            num61 = 54;
        }
        if num58 >= 8 && num61 > 0 {
            num61 = 0;
        }
        if num58 == 0 && num61 < 0 {
            num61 = 0;
        }
        let mut flag10 = false;
        if num61 != 0 {
            for x in ax..ax + 4 {
                for y in ay..ay + 3 {
                    let next = app.world.tile_frame_y(x, y) + num61;
                    app.world.set_tile_frame_y(x, y, next);
                }
            }
            flag10 = true;
        }
        if (num59 == 3 || num59 == 4) && (num60 == 1 || num60 == 0) {
            let step = if num59 == 3 { 72 } else { -72 };
            for x in ax..ax + 4 {
                for y in ay..ay + 3 {
                    let next = app.world.tile_frame_x(x, y) + step;
                    app.world.set_tile_frame_x(x, y, next);
                }
            }
            flag10 = true;
        }
        if flag10 {
            // A05-0131 — `Player.cs:33309-33312`: `NetMessage.SendTileSquare(
            // -1, ax, ay, 4, 3)`; client sends `20`, host relays.
            app.request_tile_square(ax, ay, 4, 3);
        }
        if num60 != -1 && (num59 == 3 || num59 == 4) && num60 == 2 {
            crate::world_sim::wiring::replay_wired_cannon_shot(
                app,
                ax,
                ay,
                num58,
                num59 + 1,
                0,
                0.0,
            );
        }
        app.world_key = None;
        return true;
    }
    // A05-0061 / `Player.cs:33326-33369`: the arrow sign (tiles 510/511)
    // right-click arm flips the 2×2 frameY by ±36 (wrapping the 8 rows),
    // echoes the 2×2 square on a change and consumes the click.
    if cur.active() && (cur.kind == 510 || cur.kind == 511) {
        let fx = i32::from(cur.frame_x);
        let fy = i32::from(cur.frame_y);
        let num66 = fx % 36 / 18;
        let num67 = fy % 36 / 18;
        let ax = tx - num66;
        let ay = ty - num67;
        let row = fy / 36;
        let mut step = 0;
        if num66 == 0 {
            step = -36;
        }
        if num66 == 1 {
            step = 36;
        }
        if row >= 7 && step > 0 {
            step = -252;
        }
        if row == 0 && step < 0 {
            step = 252;
        }
        let mut changed = false;
        if step != 0 {
            for x in ax..ax + 2 {
                for y in ay..ay + 2 {
                    let next = app.world.tile_frame_y(x, y) + step;
                    app.world.set_tile_frame_y(x, y, next);
                }
            }
            changed = true;
        }
        if changed {
            // A05-0131 — `Player.cs:33365-33367`: `NetMessage.SendTileSquare(
            // -1, ax, ay, 2, 2)`; client sends `20`, host relays.
            app.request_tile_square(ax, ay, 2, 2);
        }
        app.world_key = None;
        return true;
    }
    // A05-0061 / `Player.cs:33580-33596`: the minecart track (tile 314)
    // right-click arm (normal gravity only): consumes the click, dismounts any
    // active mount (`flag18 = false` for a cart) and launches the track hook.
    if cur.active()
        && cur.kind == 314
        && app.player.as_ref().is_some_and(|p| p.grav_dir == 1.0)
    {
        let mut flag18 = true;
        if let Some(p) = app.player.as_mut() {
            if p.mount.is_active() {
                if crate::mount::is_cart(p.mount.kind()) {
                    flag18 = false;
                }
                p.try_dismount(&app.world);
            }
        }
        if flag18 {
            // `Player.LaunchMinecartHook` (`Player.cs:33873-33880`).
            let owner = app.local_id as u8;
            app.projectiles.remove_all_grappling_hooks(owner);
            let (cx, cy) = (tx as f32 * 16.0 + 8.0, ty as f32 * 16.0 + 8.0);
            if let Some(d) = crate::projectile::proj_data(crate::projectile::TRACK_HOOK) {
                app.projectiles.spawn_with_data_ai_owned(
                    crate::projectile::TRACK_HOOK,
                    owner,
                    cx - d.w * 0.5,
                    cy - d.h * 0.5,
                    0.0,
                    0.0,
                    0,
                    0.0,
                    0.0,
                    0.0,
                );
            }
            if let Some(p) = app.player.as_mut() {
                p.release_hook = false;
            }
        }
        app.world_key = None;
        return true;
    }
    // `Player.TileInteractionsUse`'s Eternia Crystal Stand arm
    // (`Player.cs:32702-32748`): a click on tile 466 always consumes the
    // press (`flag2 = true`) and arms the quick-grapple lock (`:32705`);
    // while the Old One's Army runs it asks to skip the wave break
    // (`DD2Event.RequestToSkipWaitTime` — I9-21), otherwise the no-wave
    // summon arm consumes a 3828 and calls `DD2Event.SummonCrystal`
    // (`use_etherian_crystal_at`). This tile interaction is the C# arm's
    // only entry point — the item has no `ItemCheck` use of its own.
    if app
        .world
        .tile(tx, ty)
        .is_some_and(|t| t.active() && t.kind == 466)
    {
        // `Player.cs:32704-32705` — `flag2 = true` is the arm's return, and
        // `GamepadEnableGrappleCooldown()` runs before either sub-arm.
        if let Some(p) = app.player.as_mut() {
            p.gamepad_enable_grapple_cooldown();
        }
        if app.world.dd2_event_ongoing {
            // `DD2Event.IsStandActive(x, y)` (`DD2Event.cs:1767-1779`): the
            // FIRST active 548's Bottom within 36 px of the clicked tile's
            // centre (life ignored).
            if let Some(crystal) = app.npcs.iter().find(|n| {
                n.kind == crate::npc::NpcKind::DD2EterniaCrystal
            }) {
                let (cx, cy) = crystal.center();
                let (_, h) = crystal.size();
                let bottom = (cx, cy + h * 0.5);
                if app.world.dd2_spawn_hold > 60
                    && tr_core::dd2_victory::is_stand_active(bottom, (tx, ty))
                {
                    // `DD2Event.RequestToSkipWaitTime` (`DD2Event.cs:1781-1795`):
                    // the `> 60` gate (strict), the NPCDeath7 cue, then the
                    // netMode split: single-player (`0`) runs
                    // `AttemptToSkipWaitTime` (`SetEnemySpawningOnHold(60)`), a
                    // client (`1`) sends `143` and leaves its local hold
                    // untouched, the server (`2`) writes nothing (`netglue.rs`'s
                    // `143` handler applies the hold + broadcasts `116`).
                    // `DD2Event.cs:1785` — `PlaySound(SoundID.NPCDeath7,
                    // x * 16 + 8, y * 16 + 8)`: the LegacySoundStyle(4,7)
                    // style façade, not a raw cue — the audio-only
                    // GetRandomPitch NextFloat plus case 4's ONE
                    // `Next(-10, 11)` pitch draw on `UpdatePlayers`.
                    app.audio.play_npc_death_style(
                        7,
                        tx as f32 * 16.0 + 8.0,
                        ty as f32 * 16.0 + 8.0,
                        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                    );
                    match &app.net {
                        crate::app::NetRole::Off => {
                            if let Some(hold) = tr_core::dd2_victory::attempt_skip_wait_time(
                                app.world.dd2_spawn_hold,
                            ) {
                                app.world.dd2_spawn_hold = hold;
                            }
                        }
                        crate::app::NetRole::Client(client) => {
                            client.send(&crate::net::C2s::CrystalInvasionSkip);
                        }
                        crate::app::NetRole::Host(server) => {
                            // Host & Play: the host client's `143` reaches the
                            // in-process server, which applies the skip and
                            // broadcasts `116` (`DD2Event.cs:946-950`).
                            if let Some(hold) = tr_core::dd2_victory::attempt_skip_wait_time(
                                app.world.dd2_spawn_hold,
                            ) {
                                app.world.dd2_spawn_hold = hold;
                                server.broadcast(&crate::net::S2c::CrystalInvasionWait(
                                    crate::net::CrystalInvasionWait { time_left: hold },
                                ));
                            }
                        }
                    }
                }
            }
        } else {
            // `Player.cs:32726-32748` — `flag6 = !Ongoing && !AnyNPCs(548) &&
            // !pumpkinMoon && !snowMoon`, then the 3828 anywhere inventory /
            // open void bag, `WouldFailSpawningHere`, the reverse-order
            // consume and `DD2Event.SummonCrystal(myX, num28, whoAmI)`.
            crate::world_sim::editing::use_etherian_crystal_at(app, tx, ty);
        }
        return true;
    }
    // S1-P-i55 — the golf tee's right-click arm (`TileInteractionsUse`'s
    // `type == 494` branch, `Player.cs:32643-32655`): EVERY owned golf ball
    // dies (the C# loop tests type+owner only — no `active` gate), then the
    // preferred ball spawns on THIS tee with `ai1 = -1` (the sentinel).
    // The arm consumes the click (`flag2 = true`) whether or not a ball
    // spawned — the C# has no reach check here (the click's own tile-range
    // gate ran upstream).
    if app
        .world
        .tile(tx, ty)
        .is_some_and(|t| t.active() && t.kind == crate::projectile_ai_golf::TILE_GOLF_TEE)
    {
        let owner = app.local_id as u8;
        for q in app.projectiles.slots_mut() {
            if tr_core::golf_state::is_a_golf_ball(q.kind as i32) && q.owner == owner {
                q.active = false;
                q.time_left = 0;
            }
        }
        let equipped = app.player.as_ref().map(|p| p.equipped).unwrap_or([0; 20]);
        let armor_usable: [bool; 20] = app.player.as_ref().map_or([true; 20], |p| {
            std::array::from_fn(|i| p.is_item_slot_unlocked_and_usable(i))
        });
        let preferred = crate::projectile_ai_golf::preferred_golf_ball_from_inventory(
            app.selected,
            &app.inventory,
            &equipped,
            &armor_usable,
        );
        // `:32654` — the spawn at `(x*16 + 8.5, y*16 + 6)` CENTRE, zero
        // velocity, damage 0, ai0 0 / ai1 -1. The port's seam takes the
        // top-left, so the row's half-box comes off.
        let row = crate::projectile::proj_data(preferred);
        let (hw, hh) = row.map_or((3.5, 3.5), |d| (d.w * 0.5, d.h * 0.5));
        app.projectiles.spawn_with_data_ai_owned(
            preferred,
            owner,
            tx as f32 * 16.0 + 8.5 - hw,
            (ty * 16) as f32 + 6.0 - hh,
            0.0,
            0.0,
            0,
            0.0,
            0.0,
            -1.0,
        );
        crate::projectile_ai_golf::cull_extra_golf_balls(&mut app.projectiles, owner, preferred, 0);
        return true;
    }
    // W4-d8 DOC-SWEEP (5) — the firework fountain's right-click arm
    // (`TileInteractionsUse`'s `type == 338` branch, `Player.cs:32656-
    // 32678`): the anchor shifts UP one when the clicked cell's frameY is
    // 18 (the fountain's bottom row), the pool dedupe (an active aiStyle-73
    // shot anchored at the same tile skips the spawn), then ONE fountain
    // of `419 + Next(4)` at `(x*16 + 8, y*16 + 2)`, zero velocity, damage
    // 0, ai0/ai1 = the anchor tile. The `originatedFromActivableTile` flag
    // (`:32676`) has no consumer in the 1.4.5.8 decompile (the field is
    // written at 5 sites, read nowhere) — the port drops it (the census
    // note). The click is consumed (`flag2 = true`) whether or not the
    // dedupe passed. The wiring twin (`Wiring.cs:1522-1546`) already lives
    // in tr-core's `firework_fountain` + the world_sim dedupe (decision
    // D1); this is the proj-spawn side's own arm.
    if app
        .world
        .tile(tx, ty)
        .is_some_and(|t| t.active() && t.kind == 338)
    {
        // `:32659-32663` — the anchor: the clicked cell, up one on the
        // bottom row.
        let mut anchor_y = ty;
        if app.world.tile(tx, anchor_y).is_some_and(|t| t.frame_y == 18) {
            anchor_y -= 1;
        }
        // `:32664-32672` — the dedupe scan: an active aiStyle-73 fountain
        // anchored at (tx, anchor_y) blocks the spawn.
        let already = app.projectiles.slots().iter().any(|p| {
            p.active
                && crate::projectile::FIREWORK_FOUNTAINS.contains(&p.kind)
                && p.ai[0] == tx as f32
                && p.ai[1] == anchor_y as f32
        });
        if !already {
            // `:32675` — `419 + Main.rand.Next(4)` on the UpdatePlayers
            // stream (the TileInteractionsUse ride, `Main.cs:17754`).
            let kind = 419
                + app
                    .rngs
                    .stream(crate::app::RngKey::UpdatePlayers)
                    .next_range(0, 4) as u16;
            // The C# passes the CENTRE; the port's seam takes the top-left
            // — the fountain row's 4×4 half-box comes off (the golf-tee
            // precedent above).
            let (hw, hh) = crate::projectile::proj_data(kind)
                .map_or((2.0, 2.0), |d| (d.w * 0.5, d.h * 0.5));
            app.projectiles.spawn_with_data_ai_owned(
                kind,
                app.local_id as u8,
                tx as f32 * 16.0 + 8.0 - hw,
                anchor_y as f32 * 16.0 + 2.0 - hh,
                0.0,
                0.0,
                0,
                0.0,
                tx as f32,
                anchor_y as f32,
            );
        }
        return true;
    }
    // The Lihzahrd Altar arm (`TileInteractionsUse`'s `type == 237`
    // branch, `Player.cs:33072-33104`): the right-click on the altar
    // consumes the click and, with a Power Cell 1293 in the INVENTORY
    // (the vanilla scans the inventory, not the held item), no living
    // Golem, hardmode and Plantera down, summons the boss. The arm runs
    // before the furniture dispatch — the altar has no `interact_at`
    // interaction of its own.
    if app
        .world
        .tile(tx, ty)
        .is_some_and(|t| t.active() && t.kind == 237)
    {
        return use_golem_altar(app);
    }
    // W4-e10 gap census — the sign arm (`TileInteractionsUse`'s
    // `Main.tileSign[type]` branch, `Player.cs:33003-33034`): a re-click
    // on the OPEN sign closes it WITH the cue (`CloseSign()` `:33009`,
    // the `:33848` site); otherwise single-player opens locally
    // (`OpenSign(Sign.ReadSign)` `:33016` — create-if-missing, the
    // `:33862` Menu_Open) and the MP client asks the host with `46`
    // (`:33030`, the origin decode `:33020-33028` is `signs::origin`'s
    // frame probe). The arm consumes the click either way (`flag2`).
    // Sign kinds are disjoint from the furniture dispatch below, so the
    // branch sits ahead of `interact_at` like the altar's. The C# gates
    // on the CLICKED tile's kind (`Main.tileSign[type]` `:33003`) — the
    // origin probe alone could decode a non-sign cell onto a sign.
    let clicked_sign = app
        .world
        .tile(tx, ty)
        .is_some_and(|t| t.active() && matches!(t.kind, 55 | 85 | 425 | 573));
    if clicked_sign {
        if let Some((sx, sy)) = crate::signs::origin(&app.world, tx, ty) {
            let current = app.player.as_ref().map_or(-1, |p| p.sign);
            let same = tr_core::wld::sections::signs::find_slot(&app.world.signs, sx, sy)
                .is_some_and(|i| i as i32 == current);
            if same {
                crate::signs::close_sign(app, false); // `:33009`
            } else if let crate::app::NetRole::Client(client) = &app.net {
                client.send(&crate::net::C2s::SignRequest(crate::net::SignRequest {
                    x: sx as i16,
                    y: sy as i16,
                })); // `:33030` — the host answers `47`, the client arm opens
            } else if let Some(idx) = crate::signs::find_or_create(&mut app.world.signs, sx, sy) {
                crate::signs::open_sign(app, idx as i32); // `:33016`
            }
        }
        return true;
    }
    // B5-11 - the duplicated sign arm that lived here (`:543-552` in the
    // pre-fix tree) was unreachable: the live arm above returns `true` on the
    // exact same predicate. Deleted.
    // W4-c36 DOC-SWEEP — the locked Lihzahrd door arm (`TileInteractionsUse`'s
    // `type == 10` branch, `Player.cs:33105-33166`): `WorldGen.IsLockedDoor`
    // (`:69942-69951`, tile 10, frameY 594-646, frameX < 54) + a Temple Key
    // 1141 in the 58-slot inventory scan (`:33112-33129`) — the key pays,
    // `WorldGen.UnlockDoor` (`:38015-38044`) shifts the three locked cells
    // down 54 frameY and fires progression 22 (TEMPLE_RAIDER). The void-bag
    // fallback (`:33130-33149`) scans bank4 with the same shape. The C#'s
    // `flag2 = true` consumes the click either way; the port's dispatcher
    // would answer `DoorBlocked` (open_door refuses the locked frames), so
    // the arm runs BEFORE `interact_at` and consumes on a locked door.
    if app
        .world
        .tile(tx, ty)
        .is_some_and(|t| t.active() && t.kind == 10 && (594..=646).contains(&t.frame_y) && t.frame_x < 54)
    {
        unlock_temple_door(app, tx, ty);
        return true;
    }
    // The pylon arm (`TileInteractionsUse`'s `type == 597` branch,
    // `Player.cs:32479-32514`): the right-click opens the fullscreen map
    // centred on the pylon network and selects the clicked pylon for the
    // network-line draw (`Main.MapPylonTile`). The anchor decodes the 3x4
    // body (`x - frameX/18%3, y - frameY/18%4`); the view fits every
    // revealed pylon (`pylon_view_fit`). The arm runs before the furniture
    // dispatch — the pylon has no `interact_at` interaction of its own.
    if app
        .world
        .tile(tx, ty)
        .is_some_and(|t| t.active() && t.kind == 597)
    {
        // `Player.cs:32481` — `flag2 = true` consumes the click. Only
        // `TryOpeningFullscreenMap` (`Player.cs:29346-29362`) is gated on
        // `Main.mapEnabled` (`:29348`); `Main.MapPylonTile` and the fit
        // writes (`:32483-32513`) run unconditionally in the C#.
        let tile = app.world.tile(tx, ty).copied().unwrap_or_default();
        let anchor = (
            tx - (tile.frame_x as i32 / 18 % 3),
            ty - (tile.frame_y as i32 / 18 % 4),
        );
        let map_enabled = app.settings.map_enabled;
        if map_enabled {
            // `TryOpeningFullscreenMap` (`Player.cs:29346-29362`):
            // `Main.playerInventory = false; CloseSign(quiet: true);
            // SetTalkNPC(-1); Main.npcChatCornerItem = 0;
            // SoundEngine.PlaySound(10); Main.mapFullscreenScale = 2.5f;
            // Main.MapPylonTile = new Point16(-1, -1); Main.mapFullscreen =
            // true; Main.resetMapFull = true; ...`. It never writes
            // `Main.npcChatText`, so the dialog text stays (the helper at
            // `loop.rs:3197-3216` records the same); `CloseSign(quiet)` has
            // no port counterpart (the sign editor is unported). The pylon
            // fit below then overrides the recentre.
            app.try_open_fullscreen_map();
            app.inventory_open = false;
            app.talk_npc = None;
            app.close_shop();
        }
        // `Player.cs:32488-32513` — `Main.MapPylonTile`, the revealed-pylon
        // rect, `PanTargetMapFullscreen = false; resetMapFull = false;
        // mapFullscreenPos = rect.Center.X/Y` and the scale clamp all run
        // outside the `mapEnabled` gate in the C#. `set_open(true)` (the
        // `mapFullscreen = true` + 2.5 scale + `MapPylonTile = (-1,-1)`
        // writes) only happened through the gated helper above.
        let team_seed = app
            .world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS);
        let pylons = tr_core::pylons::scan_pylons(&app.world);
        let revealed: Vec<(i32, i32)> = pylons
            .iter()
            .filter(|p| {
                !team_seed
                    || app
                        .map
                        .as_ref()
                        .is_some_and(|m| m.tile_revealed(&app.world, p.x as i32, p.y as i32))
            })
            .map(|p| (p.x as i32, p.y as i32))
            .collect();
        let (sw, sh) = app.screen_size();
        let screen = glam::Vec2::new(sw, sh);
        if let Some(m) = app.map.as_mut() {
            if map_enabled {
                m.set_open(true);
            }
            m.pylon_tile = anchor;
            let (pos, scale) =
                crate::map::pylon_view_fit(anchor, &revealed, screen, m.scale);
            // `Player.cs:32500-32503` — `PanTargetMapFullscreen = false;
            // resetMapFull = false; mapFullscreenPos = rect.Center`: the
            // `recentre` seam clears the pan target AND disarms the open's
            // `reset_pos` (`map.rs:1430-1434`) before the fit writes the
            // centre, so the next `prepare` cannot recentre over the fit.
            m.recentre(pos);
            m.scale = scale;
        }
        return true;
    }
    // B5-12 - the duplicate locked-door arm that ran here was unreachable:
    // the earlier `unlock_temple_door` arm uses the exact same predicate
    // (`edit::is_locked_door`) and returns `true`. Deleted with its
    // `unlock_golden_door` twin; the live `unlock_temple_door` + core
    // `edit::unlock_door` are the single implementation.
    // `Player.cs:32515-32528`: using a 441/468 signal / gem-lock button plays
    // the type-2 temporary animation at the 2x2 anchor, relays msg 77, then
    // trips `Wiring.HitSwitch(myX, myY)` and sends `59 HitSwitch`.
    if let Some(t) = app.world.tile(tx, ty).filter(|t| t.active()) {
        if t.kind == 441 || t.kind == 468 {
            let (kind, frame_x, frame_y) = (t.kind, t.frame_x, t.frame_y);
            let mut num15 = frame_x as i32 / 18;
            while num15 > 1 {
                num15 -= 2;
            }
            let ax = tx - num15;
            let ay = ty - frame_y as i32 / 18;
            app.new_temporary_animation(2, kind, ax, ay);
            app.send_temporary_animation(2, kind, ax, ay);
            crate::world_sim::wiring::stamp_wiring_entity_boxes(app);
            app.wiring.hit_switch(&mut app.world, tx, ty);
            for (px, py) in app.wiring.take_switch_clicks() {
                app.audio.play_switch_click(
                    px as f32,
                    py as f32,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            for (open, px, py) in app.wiring.take_door_cues() {
                app.audio.play_door_sound(
                    open,
                    px as f32,
                    py as f32,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            for (n, x, y, d) in app.wiring.take_door_echoes() {
                app.send_door_toggle(n as u8, x, y, d);
            }
            app.send_hit_switch(tx, ty);
            app.world_key = None;
            return true;
        }
    }
    // `Player.cs:32692-32701`: a right-click on a torch (`TileID.Sets.Torches`
    // — the 4 set — or the 50 frameX==90 variant) runs `WorldGen.KillTile(myX,
    // myY)`, consumes the click (`flag2 = true`) and arms the quick-grapple
    // lock.
    let torch = app
        .world
        .tile(tx, ty)
        .filter(|t| t.active())
        .is_some_and(|t| td::SET_TORCHES.has(t.kind) || (t.kind == 50 && t.frame_x == 90));
    if torch {
        super::break_tile(app, tx, ty);
        if let Some(p) = app.player.as_mut() {
            p.gamepad_enable_grapple_cooldown(); // `:32700`
        }
        app.world_key = None;
        return true;
    }
    // `Player.cs:32586-32590`: the fireworks rocket (tile 216) runs
    // `WorldGen.LaunchRocket(myX, myY, fromWiring: false)` (`WorldGen.cs:
    // 62757-62779`): the variant from `frameY / 40`, the anchor up one on a
    // `frameY % 40 == 18`, projectile `167 + num2` straight up (150 damage,
    // knockback 7) and both fixture cells deactivated.
    let clicked = app
        .world
        .tile(tx, ty)
        .filter(|t| t.active())
        .map(|t| (t.kind, t.frame_x, t.frame_y));
    if let Some((216, _frame_x, frame_y)) = clicked {
        let mut num = i32::from(frame_y);
        let mut num2 = 0i32;
        while num >= 40 {
            num -= 40;
            num2 += 1;
        }
        let mut y = ty;
        if num == 18 {
            y -= 1;
        }
        let kind = 167 + num2 as u16;
        let (hw, hh) =
            crate::projectile::proj_data(kind).map_or((7.0, 7.0), |d| (d.w * 0.5, d.h * 0.5));
        app.projectiles.spawn_with_data_ai_owned(
            kind,
            app.local_id as u8,
            tx as f32 * 16.0 + 8.0 - hw,
            y as f32 * 16.0 + 4.0 + 2.0 - hh,
            0.0,
            -8.0,
            150,
            7.0,
            0.0,
            0.0,
        );
        for cy in [y, y + 1] {
            if let Some(mt) = app.world.tile_mut(tx, cy) {
                mt.flags &= !tr_core::tile::FLAG_ACTIVE;
            }
        }
        // A05-0060 / `WorldGen.cs:62778`: `NetMessage.SendTileSquare(-1, x, y, 1, 2)`
        // (A05-0131: role-aware — client sends `20`, host relays).
        app.request_tile_square(tx, y, 1, 2);
        app.world_key = None;
        return true;
    }
    // `Player.cs:32632-32636`: the fireworks box (tile 335) runs
    // `WorldGen.LaunchRocketSmall(myX, myY, fromWiring: false)`
    // (`WorldGen.cs:62781-62797`): the anchor shifts left/up on its own 18
    // frame, then `415 + Main.rand.Next(4)` straight up (the draw is on the
    // `UpdatePlayers` stream — the tile use runs inside `Player.ItemCheck`).
    if let Some((335, frame_x, frame_y)) = clicked {
        let mut x = tx;
        let mut y = ty;
        if frame_x == 18 {
            x -= 1;
        }
        if frame_y == 18 {
            y -= 1;
        }
        let kind = 415
            + app
                .rngs
                .stream(crate::app::RngKey::UpdatePlayers)
                .next_range(0, 4) as u16;
        let (hw, hh) =
            crate::projectile::proj_data(kind).map_or((2.0, 2.0), |d| (d.w * 0.5, d.h * 0.5));
        app.projectiles.spawn_with_data_ai_owned(
            kind,
            app.local_id as u8,
            x as f32 * 16.0 + 16.0 - hw,
            y as f32 * 16.0 + 2.0 - hh,
            0.0,
            -8.0,
            0,
            0.0,
            0.0,
            0.0,
        );
        app.world_key = None;
        return true;
    }
    let direction = app.player.as_ref().map(|p| p.facing).unwrap_or(1);
    // W4-g24 — the trapdoor/tall-gate arms (`TileInteractionsUse`'s
    // 386/387 branch `Player.cs:32591-32604` and the 388/389 branch
    // `:32605-32613`): both consume the click (`flag2 = true`) before the
    // shift attempt. The trapdoor tries the player's side first, then the
    // mirror on a refuse (`:32595-32599`); the tall gate's `closing` is the
    // OPEN kind (389 → close, `:32608`). The cues ride the UpdatePlayers stream (the
    // tile use runs in `Player.ItemCheck`, `Main.cs:17754`); the pitched
    // case-8/9 draws happen only after the attenuation gate.
    let door_kind = app.world.tile(tx, ty).filter(|t| t.active()).map(|t| t.kind);
    if matches!(door_kind, Some(386 | 387)) {
        let center_y = app.player.as_ref().map(|p| p.center().1);
        let tile_top = ty as f32 * TILE_PX;
        let above = center_y.is_some_and(|cy| tile_top > cy);
        // W5-10 (F2) — `Player.cs:32602`: the `19` direction byte is
        // `num24 * Math.Sign((myY * 16) - base.Center.Y)`, i.e. the sign of
        // the tile top relative to the player centre (0 on an exact hit),
        // negated when only the mirrored retry shifted (`num24 = -1`, `:32598`).
        let side_sign = match center_y {
            Some(cy) if tile_top > cy => 1,
            Some(cy) if tile_top < cy => -1,
            _ => 0,
        };
        // Each `ShiftTrapdoor` call runs with its own entity-closure borrows so
        // the first call's drops and refuse cue can be resolved before the retry.
        let shift = |app: &mut App, player_above: bool| {
            let (player, npcs, peers) = (&app.player, &app.npcs, &app.remote_players);
            let blocked = |x: i32, y: i32| {
                cell_blocked_by_entity_peers(player.as_ref(), peers, npcs, x, y)
            };
            edit::shift_trapdoor(
                &mut app.world,
                tx,
                ty,
                player_above,
                -1,
                &blocked,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            )
        };
        let play_shift_cue =
            |app: &mut App, cue: Option<(i32, i32)>, refuse: Option<(i32, i32)>| {
                let (open, pos) = match (cue, refuse) {
                    (Some(p), _) => (true, p),
                    (None, Some(p)) => (false, p),
                    (None, None) => return,
                };
                app.audio.play_door_sound(
                    open,
                    pos.0 as f32,
                    pos.1 as f32,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            };
        let mut cell_kills: Vec<edit::CellKillEvent> = Vec::new();
        // A06-0032 — the trailing `TileFrame` loop's remaining `TileKill`
        // channels (`events`, `liquid_wakes`, `hit_cells`, ...): kept from
        // both attempts, drained through the edit-kill resolver below.
        let mut tails: Vec<edit::TileKill> = Vec::new();
        // `Player.cs:32595-32599`: the first call runs in full before the mirror
        // retry — its validate-square cleanup kills drop first (`Item.NewItem`
        // velocity/prefix RNG), then its fall-through `PlaySound(9)` pitch
        // (`WorldGen.cs:52125-52126`) is spent, and only then the retry runs.
        let (mut res1, cue1) = shift(app, above);
        spawn_shift_drops(app, &res1.object_drops);
        play_shift_cue(app, cue1, res1.refuse_cue);
        cell_kills.append(&mut res1.cell_kills);
        if !res1.tail.is_blank() {
            tails.push(std::mem::take(&mut res1.tail));
        }
        let attempt = if res1.shifted {
            1i32
        } else {
            // `:32595-32599` — the mirror attempt with the flipped side.
            // The C# passes `myX, myY` (the ORIGINAL click) to both calls;
            // each `GetTopLeftAndStyles` re-snaps from there. The second call's
            // drops spawn before its own Sound(8)/Sound(9) pitch, like the
            // tall-gate arm.
            let (mut res2, cue2) = shift(app, !above);
            spawn_shift_drops(app, &res2.object_drops);
            play_shift_cue(app, cue2, res2.refuse_cue);
            cell_kills.append(&mut res2.cell_kills);
            if !res2.tail.is_blank() {
                tails.push(std::mem::take(&mut res2.tail));
            }
            if res2.shifted {
                -1
            } else {
                0
            }
        };
        // W5-10 (F2) — `Player.cs:32600-32602`: the record uses `num24 != 0` (an
        // attempt shifted) and action `2 + (!flag3)` — 3 for the closed 386,
        // 2 for the open 387 — with the sign byte above.
        if attempt != 0 {
            let action = if door_kind == Some(387) { 2 } else { 3 };
            app.send_door_toggle(action, tx, ty, attempt * side_sign);
        }
        // c27867 — the closing row's cut/drip kills' `KillTile_DropItems`
        // (`WorldGen.cs:52094-52100`) resolve through `cell_drops` on the
        // same UpdatePlayers stream.
        super::spawn_cell_kills(app, &cell_kills, Some(crate::app::RngKey::UpdatePlayers));
        // A06-0032 — the trailing `TileFrame` loop's nested `Check*` →
        // `KillTile` channels beyond drops/cells (check-level events,
        // `liquid_wakes`, hit-cell cues) on the same UpdatePlayers stream.
        super::resolve_edit_kills_on_stream(
            app,
            tails,
            Some(crate::app::RngKey::UpdatePlayers),
        );
        app.world_key = None;
        return true;
    }
    if matches!(door_kind, Some(388 | 389)) {
        let closing = door_kind == Some(389); // `:32608` — flag4
        let (player, npcs, peers) = (&app.player, &app.npcs, &app.remote_players);
        let blocked =
            |x: i32, y: i32| cell_blocked_by_entity_peers(player.as_ref(), peers, npcs, x, y);
        let (mut res, cue) = edit::shift_tall_gate(
            &mut app.world,
            tx,
            ty,
            closing,
            false,
            &blocked,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
        );
        // A05-0062 / `WorldGen.cs:52275-52293`: the validation drops spawn
        // before `PlaySound(8)`'s pitch draw.
        spawn_shift_drops(app, &res.object_drops);
        if let Some((cx, cy)) = cue {
            // `:51762` — the pitched 8 (both directions play the OPEN cue,
            // the C# has one play site).
            app.audio.play_door_sound(
                true,
                cx as f32,
                cy as f32,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
        }
        // A06-0032 — the trailing `TileFrame` loop (after `PlaySound(8)` in
        // C#, `:52293` → `:52299-52305`) nested `KillTile` channels: per-cell
        // `cell_kills` plus the remaining record (`events`, `liquid_wakes`,
        // hit-cell cues) on the UpdatePlayers stream.
        super::spawn_cell_kills(app, &res.cell_kills, Some(crate::app::RngKey::UpdatePlayers));
        if !res.tail.is_blank() {
            let tail = std::mem::take(&mut res.tail);
            super::resolve_edit_kills_on_stream(
                app,
                vec![tail],
                Some(crate::app::RngKey::UpdatePlayers),
            );
        }
        // W5-10 (F2) — `Player.cs:32609-32611`: `if (WorldGen.ShiftTallGate(...))`
        // sends action `4 + flag4` — 4 for the open 388, 5 for the closed
        // 389 — and the message carries no direction byte.
        if res.shifted {
            let action = if closing { 5 } else { 4 };
            app.send_door_toggle(action, tx, ty, 0);
        }
        app.world_key = None;
        return true;
    }
    // B5-10 - capture the pre-attempt kind: the C# sends `19` on the
    // `Main.tile[myX,myY].type != 10` condition after `OpenDoor`, not on the
    // open's success (`Player.cs:33153-33165`).
    let door_pre_kind = app.world.tile(tx, ty).map(|t| t.kind);
    // W5-10 (F2) — the C# sends `OpenDoor(direction)` first and only retries
    // with `-direction` while the cell is still a closed door
    // (`Player.cs:33153-33164`). The read-only twin of `open_door`'s
    // pre-write gates tells us whether the first attempt changed the cell —
    // opened OR its validate-kill removed it (`:33154`) — needed to tell the
    // first-attempt byte from the mirrored one below; `CleanupOnly` also
    // counts (a18-e4-2).
    let first_open_ok = door_pre_kind == Some(10)
        && edit::open_door_would_succeed(&app.world, tx, ty, direction)
            != edit::DoorPrediction::Refused;
    // The entity half of `Collision.EmptyTile` (`Collision.cs:1359`): the
    // closing column must be free of the player, the remote peers and the
    // NPCs (c24961). Disjoint field borrows - the world write happens inside
    // `interact_at`.
    let (player, npcs, peers) = (&app.player, &app.npcs, &app.remote_players);
    let cell_blocked =
        |x: i32, y: i32| cell_blocked_by_entity_peers(player.as_ref(), peers, npcs, x, y);
    // W4-g83: the door ops' cleanup kills' framing dispatch rides the
    // UpdatePlayers stream (the active genRand of the player tick).
    let is_client = app.is_client(); // A06-0026 — `Main.netMode == 1`
    let edit_rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    let result = edit::interact_at_with_net(
        &mut app.world,
        tx,
        ty,
        direction,
        &cell_blocked,
        edit_rng,
        is_client,
    );
    // The furniture interactions that touch the player/world state ahead of
    // the cue/drop mapping.
    if let edit::TileInteraction::BankOpen { bank } = result {
        // The bank tiles ride the same shared open block the world chests
        // use (`Player.cs:33548-33570` via `chest::toggle_open`, the
        // M3-CHEST-INT unify): the re-click closes (`chest = -1`, sound 11),
        // a fresh open plays 10, a switch plays 12. `OpenChest` rides inside
        // — `chest`/`chestX`/`chestY` (the C# origin decode,
        // `chest::bank_open_origin`) and `Main.playerInventory = true`
        // (`:33557-33565`); the close keeps the inventory open (the C#
        // never touches it here — the STORE-1 pair-close deviation is
        // gone). c24932 — the shared click prologue (`:33401-33415`) runs
        // for every container tile BEFORE the bank `num74` switch
        // (`:33437-33453`): `CloseSign()` (`:33401`, quiet=false), the
        // talk/chat clears (`:33402-33404`) and the rename-editor flush
        // (`:33405-33415`), the same sequence the world route
        // (`chest::try_open_chest_at_cursor`) runs.
        crate::signs::close_sign(app, false);
        app.close_shop();
        app.set_talk_npc(None); // `:33402` — `SetTalkNPC(-1)`
        app.npc_chat_text.clear(); // `:33404` — `Main.npcChatText = ""`
        if app.chest_editing() {
            // `:33405-33410` — sound 12, `editChest = false`, chat cleared.
            crate::chest::play_menu_sound(app, 12);
            app.front = None;
        }
        // `:33411-33415` — the pending rename flush (`33` send, S1-P-i43).
        crate::chest::flush_edited_chest_name(app);
        let (ox, oy) = crate::chest::bank_open_origin(&app.world, tx, ty);
        let sound = crate::chest::toggle_open(app, ox, oy, bank);
        crate::chest::play_menu_sound(app, sound);
        app.world_key = None;
        return true;
    }
    match &result {
        edit::TileInteraction::HitSwitch { x, y } => {
            // `Player.cs:32473-32477`: the used tile is a lever (132), a
            // switch (136) or a timer (144) — `Wiring.HitSwitch` fires and
            // the click is consumed. The §8.1 stamp first.
            crate::world_sim::wiring::stamp_wiring_entity_boxes(app);
            app.wiring.hit_switch(&mut app.world, *x, *y);
            // S1-E-21i — the Mech-28 click (`Wiring.cs:285`/`:310`/`:375`):
            // the pitch draw rides the `UpdatePlayers` stream — the tile
            // use runs in `Player.ItemCheck` (`Main.cs:17754`).
            for (px, py) in app.wiring.take_switch_clicks() {
                app.audio.play_switch_click(
                    px as f32,
                    py as f32,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // W4-c42 — the wired door cues ride the same UpdatePlayers
            // stream (the C# plays inside the trip's WorldGen body).
            for (open, px, py) in app.wiring.take_door_cues() {
                app.audio.play_door_sound(
                    open,
                    px as f32,
                    py as f32,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // The §8.2 echoes: SP discards (the netMode-0 return).
            for (n, x, y, d) in app.wiring.take_door_echoes() {
                app.send_door_toggle(n as u8, x, y, d);
            }
            app.send_hit_switch(*x, *y); // `:32477`/`:32527`/`:32641`
            app.world_key = None;
            return true;
        }
        // W4-f41 — the party monolith right-click dispatch was once the
        // `edit::TileInteraction::PartyMonolithToggle` arm; the c42 nine-kind
        // gate folds it into `MonolithToggle { x, y }` below (the Mech-28 cue
        // and the THROW_A_PARTY up-edge are unchanged).
        edit::TileInteraction::MonolithToggle { x, y } => {
            // `Player.cs:32572-32578` (W4-c42 final — the g78 research/76
            // contested-seam request): `flag2 = true` + `PlaySound(28,
            // myX*16, myY*16, 0)` + `GamepadEnableGrappleCooldown()` +
            // `WorldGen.SwitchMonolith(myX, myY)`. The Mech-28 pitch draw
            // rides the UpdatePlayers stream (the tile-use precedent);
            // the flip runs the kept wired body with `running == false`
            // (the use path's SkipWire tail is inert).
            app.audio.play_switch_click(
                *x as f32 * TILE_PX,
                *y as f32 * TILE_PX,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
            if let Some(p) = app.player.as_mut() {
                p.gamepad_enable_grapple_cooldown(); // `:32576`
            }
            app.wiring.use_switch_monolith(&mut app.world, *x, *y);
            // c24940 / A05-0131 — `WorldGen.SwitchMonolith`'s tail
            // `NetMessage.SendTileSquare(-1, num3, num4, num, num2)`
            // (`WorldGen.cs:51675`): the core already queued the 2×3 anchor
            // (3×3 for tile 733) in `Wiring::tile_square_echoes`; forward it
            // through the role-aware `request_tile_square` (Client sends `20`,
            // Host relays) so MP clients sync and the Host broadcasts once.
            forward_tile_square_echoes(app);
            app.world_key = None;
            return true;
        }
        edit::TileInteraction::ChairSit {
            seat_x,
            seat_y,
            direction,
            seat_offset,
        } => {
            // `Player.cs:32614-32631`: the 40-px snap gate
            // (`IsWithinSnappngRangeToTile`) wraps the `sitting.SitDown`
            // call. `flag2 = true` and `GamepadEnableGrappleCooldown` are
            // INSIDE the gate: an out-of-range click leaves the press
            // unconsumed, so it falls through to the place path.
            // W4-f32 — the `IsAToilet` extra info
            // (`PlayerSittingHelper.cs:166-180`): tile 497 always, chair 15
            // on the frameY/40 == 1/20 styles; `TryToPoop`'s gate reads it.
            let is_toilet = app.world.tile(tx, ty).is_some_and(|t| {
                t.kind == 497 || (t.kind == 15 && matches!(t.frame_y / 40, 1 | 20))
            });
            let snapped = app
                .player
                .as_ref()
                .is_some_and(|p| within_snapping_range(p, tx, ty, 40.0));
            if !snapped {
                // `Player.cs:32616`/`:32625`: `flag2` stays false — the click
                // is not consumed and the held-item place path may run.
                return false;
            }
            if let Some(p) = app.player.as_mut() {
                // B5-18 - `Player.cs:32619`/`:32628`: `GamepadEnableGrapple-
                // Cooldown()` runs before `SitDown` (`:32620`/`:32629`).
                p.gamepad_enable_grapple_cooldown();
                p.sit_down(&app.world, *seat_x, *seat_y, *direction, *seat_offset);
                // `sit_down` toggles off at the same seat — the flag
                // follows the live sitting state.
                p.sitting_on_toilet = p.sitting && is_toilet;
            }
            app.world_key = None;
            return true;
        }
        edit::TileInteraction::BedInteract {
            set_spawn,
            spawn_x,
            spawn_y,
        } => {
            if *set_spawn {
                // `Player.cs:32955-33001`: the same cell toggles the spawn
                // off (`:32991-32995`, `RemoveSpawn` `:55334-55337`); the
                // top-half sleep gate is `:32979-32987`, the bottom-half
                // spawn arm `:32988-33000`, and `CheckSpawn`
                // (`:55256-55313`) gates the change with its messages
                // (`:32996-32999`).
                if app.world.bed_spawn == Some((*spawn_x, *spawn_y)) {
                    app.world.bed_spawn = None;
                    // c24935 — `RemoveSpawn` (`Player.cs:55334-55337`) only
                    // clears `SpawnX/SpawnY`; the next `Player.Spawn` resolves
                    // the world spawn through `Spawn_SetPositionAtWorldSpawn`
                    // (`:38154-38164`): `Spawn_GetPositionAtWorldSpawn`
                    // (`:38066-38069` → `Spawn_GetPositionAtSpawn`
                    // `:38071-38152`, which may move the floor cell),
                    // `Spawn_SetPosition` (`:38339-38343`) with the LIVE
                    // `width`/`height`, then `Spawn_ForceClearArea`
                    // (`:38266-38287`) when the pick moved while the area is
                    // still invalid (`:38160-38163`).
                    let (fx, fy, moved) = crate::recall_teleport::spawn_get_position_at_spawn(
                        &app.world,
                        app.world.spawn_x,
                        app.world.spawn_y,
                    );
                    let clear = moved
                        && !crate::recall_teleport::spawn_is_area_valid_spawn(&app.world, fx, fy);
                    if let Some(p) = app.player.as_mut() {
                        let (px, py) =
                            crate::recall_teleport::spawn_set_position(fx, fy, p.width, p.height);
                        p.spawn_x = px;
                        p.spawn_y = py;
                        if clear {
                            p.queue_force_clear((fx, fy));
                        }
                    }
                    // `:32994` — `Language.GetTextValue("Game.SpawnPointRemoved")`.
                    app.chat.new_text(
                        crate::lang::text("Game.SpawnPointRemoved"),
                        crate::chat::COLOR_SERVER_MESSAGE,
                    );
                } else if check_bed_spawn(&app.world, *spawn_x, *spawn_y, &mut app.chat) {
                    app.world.bed_spawn = Some((*spawn_x, *spawn_y));
                    // `ChangeSpawn` (`Player.cs:55358-55394`): the stored tile
                    // is resolved by `Spawn_SetPosition` (`:38339-38343`) with
                    // the live `width`/`height`.
                    if let Some(p) = app.player.as_mut() {
                        p.spawn_x = *spawn_x as f32 * tr_core::TILE_PX + 8.0 - p.width * 0.5;
                        p.spawn_y = *spawn_y as f32 * tr_core::TILE_PX - p.height;
                    }
                    // `:32999` — `Language.GetTextValue("Game.SpawnPointSet")`.
                    app.chat.new_text(
                        crate::lang::text("Game.SpawnPointSet"),
                        crate::chat::COLOR_SERVER_MESSAGE,
                    );
                }
            }
            // The sleep half arrives as `BedSleep` below — this arm is the
            // spawn toggle (and the consumed-but-inert decode fallback).
            app.world_key = None;
            return true;
        }
        edit::TileInteraction::BedSleep {
            anchor_x,
            anchor_y,
            direction,
            bed_style,
        } => {
            // `Player.cs:32979-32986`: the 96-px snap gate wraps
            // `sleeping.StartSleeping`; a refused snap still consumes the
            // click. Inside the gate the C# runs `flag2 = true;
            // GamepadEnableGrappleCooldown(); sleeping.StartSleeping(this,
            // myX, myY);` (`:32981-32985`).
            let slept = if let Some(p) = app.player.as_mut() {
                if within_snapping_range(p, tx, ty, 96.0) {
                    p.gamepad_enable_grapple_cooldown(); // `:32984`
                    p.sleep_down(&app.world, *anchor_x, *anchor_y, *direction, *bed_style);
                    p.sleeping
                } else {
                    false
                }
            } else {
                false
            };
            // S1-P-i35 — `PlayerSleepingHelper.StartSleeping`'s
            // `RemoveAllFishingBobbers` (`PlayerSleepingHelper.cs:174`): the
            // sleep teardown kills the owner's bobbers (a reeled catch still
            // rides home through the kill hook).
            if slept {
                let owner = app.local_id as u8;
                let level = app.player.as_ref().map_or(0, |p| {
                    p.fishing_conditions(
                        &app.inventory,
                        &app.equip.coins,
                        &app.equip.ammo,
                        app.selected,
                        &app.world,
                        app.rain.is_raining(),
                        app.rain.cloud_bg(),
                    )
                    .4
                });
                let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                app.projectiles.remove_all_fishing_bobbers(owner, level, rng);
            }
            app.world_key = None;
            return true;
        }
        edit::TileInteraction::ClockRead { text } => {
            app.chat.new_text(text, crate::chat::COLOR_SERVER_MESSAGE);
            return true;
        }
        edit::TileInteraction::StationBuff {
            kind,
            buff_type,
            buff_time,
        } => {
            // W4-e10 + W4-f41 — the seven station-buff arms
            // (`Player.cs:32895-32936`): `AddBuff(id, time)` THEN the
            // `SoundID.ItemNN` style façade at `base.position` (the
            // player's TOP-LEFT, not the tile). The style is the soundid
            // row's own: the façade consumes the audio-only
            // `GetRandomPitch` NextFloat, then case 2's ONE
            // `Next(-6, 7) * 0.01` pitch draw on `UpdatePlayers` after the
            // attenuation gate (`LegacySoundPlayer.cs:632`), its static
            // tweaks (37 ×0.5, 179's `WithVolume(0.6)`) folding into the
            // gain. The click is consumed (`flag2 = true`).
            let style_name = match *buff_type {
                192 => "Item2",     // the Slice of Cake — Sugar Rush (:32904)
                366 => "Item179",   // Dead Cells Potion Station (:32916)
                159 => "Item37",    // Sharpening Station (:32922)
                93 => "Item149",    // Ammo Box (:32934)
                _ => "Item4",       // 29 / 348 / 150 (:32898/:32910/:32928)
            };
            let (plx, ply) = app
                .player
                .as_ref()
                .map(|p| (p.x, p.y))
                .unwrap_or((0.0, 0.0));
            if let Some(p) = app.player.as_mut() {
                p.buffs.add_buff(*buff_type, *buff_time);
            }
            if let Some(idx) = crate::soundid::SOUND_STYLES
                .iter()
                .position(|s| s.name == style_name)
            {
                app.audio.play_use_sound(
                    idx as u16,
                    plx,
                    ply,
                    0.0,
                    app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                );
            }
            // The C# arm does NOT stop at the grant: `TileInteractionsUse` is
            // ONE if/else-if chain followed by the UNCONDITIONAL
            // `GetCraftingFilterForTile` tail (`Player.cs:33597-33603`), so a
            // buff station that is also a recipe station (125/464/354/699 —
            // `TileUsedInRecipes`) grants the buff AND opens/filters the
            // crafting UI (a18-e2-1).
            let _ = crafting_filter_tail(app, *kind, tx, ty);
            app.world_key = None;
            return true;
        }
        edit::TileInteraction::CandleToggled => {
            // `Player.cs:32679-32691`: the frameX flip runs in the core
            // dispatch; the arm sends `NetMessage.SendTileSquare(-1, myX,
            // myY)` (`:32688`), sets `flag2` and arms the quick-grapple
            // lock (`:32689-32690`). A05-0131 — the 1×1 square rides the
            // role-aware `request_tile_square` (client sends `20`, host relays).
            app.request_tile_square(tx, ty, 1, 1);
            if let Some(p) = app.player.as_mut() {
                p.gamepad_enable_grapple_cooldown(); // `:32690`
            }
            app.world_key = None;
            return true;
        }
        edit::TileInteraction::RightClickToggle {
            x,
            y,
            kind,
            object_drops,
        } => {
            // W4-e10 — the five right-click toggle arms
            // (`Player.cs:32529-32585`): ALL play `PlaySound(28,
            // myX * 16, myY * 16, 0)` at the CLICKED cell's top-left
            // BEFORE the toggle — the Mech-28 seam (case 28,
            // `LegacySoundPlayer.cs:995-1009`: the slot-0 playing guard,
            // then ONE `Next(-10, 11) * 0.01` pitch draw on
            // `UpdatePlayers` — the tile use runs in `Player.ItemCheck`,
            // `Main.cs:17754`).
            app.audio.play_switch_click(
                *x as f32 * TILE_PX,
                *y as f32 * TILE_PX,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
            let frame = app
                .world
                .tile(*x, *y)
                .map(|t| (t.frame_x, t.frame_y))
                .unwrap_or((0, 0));
            match kind {
                // `:32532-32533`: `WorldGen.SwitchMB` — the 2×2 frameX flip.
                139 => {
                    app.wiring.switch_mb(&mut app.world, *x, *y, frame.0, frame.1);
                    // c24940 / A05-0131 — `SwitchMB`'s tail `SendTileSquare(-1,
                    // num, num2, 2, 2)` (`WorldGen.cs:51527`) at the 2×2 anchor
                    // is queued by the core; drain and forward role-aware.
                    forward_tile_square_echoes(app);
                }
                // `:32570`: `WorldGen.SwitchFountain` — the 2×4 frameY flip.
                207 => {
                    app.wiring
                        .switch_fountain(&mut app.world, *x, *y, frame.0, frame.1);
                    // c24940 / A05-0131 — `SwitchFountain`'s tail
                    // `SendTileSquare(-1, num, num2, 2, 4)` (`WorldGen.cs:51725`)
                    // is queued by the core; drain and forward role-aware.
                    forward_tile_square_echoes(app);
                }
                // `:32577`: `WorldGen.SwitchMonolith` — and `:32576`'s
                // `GamepadEnableGrappleCooldown` (`_quickGrappleCooldown = 3`,
                // `Player.cs:24157-24160`) arms the quick-grapple lock.
                410 | 480 | 509 | 657 | 658 | 720 | 721 | 725 | 733 => {
                    if let Some(p) = app.player.as_mut() {
                        p.gamepad_enable_grapple_cooldown();
                    }
                    app.wiring
                        .switch_monolith(&mut app.world, *x, *y, *kind, frame.0, frame.1);
                    // c24940 / A05-0131 — `SwitchMonolith`'s tail
                    // `SendTileSquare(-1, num3, num4, num, num2)`
                    // (`WorldGen.cs:51675`): queued by the core (2×3, 3×3 for
                    // 733); drain and forward role-aware.
                    forward_tile_square_echoes(app);
                }
                // `:32584`: `BirthdayParty.ToggleManualParty`
                // (`BirthdayParty.cs:145-164`): c24941/c24942 — an MP client
                // only sends `111 ToggleParty`; SP/host flip, the host
                // re-pushes `7` on a `PartyIsUp` edge and a raised party
                // credits THROW_A_PARTY (25). The `:32583`
                // `GamepadEnableGrappleCooldown` rides it too.
                455 => {
                    if let Some(p) = app.player.as_mut() {
                        p.gamepad_enable_grapple_cooldown();
                    }
                    app.toggle_manual_party();
                }
                // The campfire's frameY flip already ran in the core
                // dispatch (`edit::interact_at`'s inline arm).
                _ => {
                    // c24940 — `Player.cs:32545-32563`: only an intact 3×2
                    // flips and runs `NetMessage.SendTileSquare(-1, num21,
                    // num22, 3, 2)` (`:32563`); a mismatching square was
                    // killed by the validate (the drops below, no square).
                    if app
                        .world
                        .tile(*x, *y)
                        .is_some_and(|t| t.active() && t.kind == *kind)
                    {
                        let ax = *x - i32::from(frame.0 % 54 / 18);
                        let ay = *y - i32::from(frame.1 % 36 / 18);
                        // A05-0131 — role-aware `20`: client sends, host relays.
                        app.request_tile_square(ax, ay, 3, 2);
                    }
                }
            }
            // a18-e2-2 — the campfire's `ValidateTileSquareIsActiveAndOfType`
            // cleanup killed every matching cell of a mismatching 3×2
            // (`WorldGen.cs:38294-38330`, `Player.cs:32545`); the C#
            // `KillTile_DropItems` side effect spawns each at the rect CENTRE
            // (ED-06, the g78 convention). The tile use runs in
            // `Player.ItemCheck` — the `UpdatePlayers` stream (`Main.cs:17754`).
            for d in object_drops {
                if let Some(id) = crate::registry::object_drop(d.tile_kind, d.style) {
                    let (px, py) = d.spawn_center_px();
                    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    // c24943-c24949 — `spawn_center_px` is the C#
                    // `Item.NewItem(X, Y, W, H)` rect CENTRE
                    // (`Item.cs:41841-41844`), so it goes through the centre
                    // seam (`centre - SIZE/2`, no +1 px bias) like
                    // `spawn_shift_drops`; the old px call landed +9/+8 px off.
                    spawn_item_drop_centre(&mut app.items, rng, id, 1, Vec2::new(px, py));
                }
            }
            app.world_key = None;
            return true;
        }
        // W4-c39 exec (research/114 §1h): the CakeEat app arm DROPPED —
        // f34's shared `StationBuff` arm is the survivor (the same unpitched
        // Item_2 stand-in; f41's pitched seam stays research/70 §1f's
        // recorded follow-up). f41c `f1f95be4` is canonical.
        // A06-0002 / `Player.cs:32749-32802`: the old weapon rack (334).
        // The C# arm is gated on `!UsingOrReusingItem`: while a swing runs
        // the chain falls through to the station tail and does NOT consume.
        edit::TileInteraction::WeaponRackUse { x, y } => {
            if using_or_reusing_item(app) {
                return false;
            }
            let held = app.inventory[app.selected];
            if item_fits_weapon_rack(&held) {
                if let Some(p) = app.player.as_mut() {
                    p.gamepad_enable_grapple_cooldown(); // `:32754`
                }
                place_weapon_334(app, *x, *y);
            } else {
                // `:32759-32800`: decode the rack anchor from the clicked
                // cell; only a stocked rack (`frameX >= 5000`) gets the fail
                // hit (`KillTile(myX, num30, fail: true)`).
                let tile = app.world.tile(*x, *y).copied().unwrap_or_default();
                let mut num30 = *y;
                if tile.frame_y == 0 {
                    num30 += 1;
                }
                if tile.frame_y == 36 {
                    num30 -= 1;
                }
                let cell_fx = app
                    .world
                    .tile(*x, num30)
                    .map_or(0, |t| i32::from(t.frame_x));
                let mut num31 = cell_fx;
                let mut num32 = 0;
                while num31 >= 5000 {
                    num31 -= 5000;
                    num32 += 1;
                }
                if num32 != 0 {
                    num31 = (num32 - 1) * 18;
                }
                num31 %= 54;
                let mut frame_x = cell_fx;
                if num31 == 18 {
                    frame_x = app
                        .world
                        .tile(*x - 1, num30)
                        .map_or(0, |t| i32::from(t.frame_x));
                }
                if num31 == 36 {
                    frame_x = app
                        .world
                        .tile(*x - 2, num30)
                        .map_or(0, |t| i32::from(t.frame_x));
                }
                if frame_x >= 5000 {
                    if let Some(p) = app.player.as_mut() {
                        p.gamepad_enable_grapple_cooldown(); // `:32794`
                    }
                    super::play_kill_fail_cue(app, *x, num30);
                    if app.is_client() {
                        // `:32796-32799` — SendData(17, ..., (myX, num30, 1f)).
                        app.request_edit(*x, num30, 0, 1);
                    }
                }
            }
            app.world_key = None;
            return true;
        }
        // A06-0002 / `Player.cs:32803-32864`: the gem lock (440). The arm
        // always consumes the click; the on row needs the matching gem in
        // the 58-slot inventory (`HasItem`) and `selectedItem != 58`.
        edit::TileInteraction::GemLockUse { x, y, row, gem } => {
            if let Some(gem) = *gem {
                if *row == 0 {
                    let has = app
                        .inventory
                        .iter()
                        .chain(app.equip.coins.iter())
                        .chain(app.equip.ammo.iter())
                        .any(|s| s.kind == gem && s.count > 0);
                    if has && app.selected != 58 {
                        if let Some(p) = app.player.as_mut() {
                            p.gamepad_enable_grapple_cooldown(); // `:32839`
                        }
                        consume_item_anywhere(app, gem); // `:32842`/`:32847`
                        gem_lock_activate(app, *x, *y, true);
                    }
                } else if *row == 1 {
                    if let Some(p) = app.player.as_mut() {
                        p.gamepad_enable_grapple_cooldown(); // `:32853`
                    }
                    gem_lock_activate(app, *x, *y, false);
                }
            }
            app.world_key = None;
            return true;
        }
        // A06-0002 / `Player.cs:32865-32894`: the six tile-entity arms.
        // 395/698 keep the `!UsingOrReusingItem` gate (a swing falls through
        // unconsumed); 520/471/470/475 consume unconditionally. The doll and
        // hat rack only open the `TileEntity.BasicOpenCloseInteraction`
        // anchor UI, which the port has not ported: the click is consumed
        // with the grapple-cooldown arm (`TileEntity.cs:256-258`), no UI.
        edit::TileInteraction::TileEntityUse { x, y, kind } => {
            match kind {
                395 | 698 => {
                    if using_or_reusing_item(app) {
                        return false;
                    }
                    te_on_player_interaction(app, *kind, *x, *y);
                }
                520 | 471 => te_on_player_interaction(app, *kind, *x, *y),
                470 | 475 => {
                    if let Some(p) = app.player.as_mut() {
                        p.gamepad_enable_grapple_cooldown();
                    }
                }
                _ => {}
            }
            app.world_key = None;
            return true;
        }
        edit::TileInteraction::StationInteract { kind } => {
            // `Player.cs:33597-33603` (the `TileInteractionsUse` tail — the
            // 1.4.5.8 `:33279-33284`): the clicked tile's filter lands in
            // `CraftingUI._lastFilter` via `OpenCloseFilter` ONLY when
            // `GetCraftingFilterForTile` returns a non-null filter (`if
            // (craftingFilterForTile != null) { flag2 = true; AdjTiles();
            // InteractWithCraftingStation(...); }`). A tile that resolves no
            // filter (neither a station nor a water source) leaves the
            // panel/filter alone and the click unconsumed, so the place path
            // takes over.
            let consumed = crafting_filter_tail(app, *kind, tx, ty);
            app.world_key = None;
            return consumed;
        }
        _ => {}
    }
    // A06-0026 / `Main.cs:6454-6460`/`:6469-6475`: on a `Main.netMode == 1`
    // client the dial branch (`DialStarted`) does not arm the local
    // fast-forward/cooldown (the core leaves the world untouched when
    // `is_mp_client`); `Main.Sundialing`/`Moondialing` send `51 MiscDataSync`
    // kind 3 (sundial) / 6 (moondial) behind their own `cooldown == 0` gate.
    // The cue (`SoundID.Item4`) still plays below (`Player.cs:32943`/`:32952`).
    if let edit::TileInteraction::DialStarted { sundial } = &result {
        if app.is_client() {
            let cooling = if *sundial {
                app.world.sundial_cooldown != 0
            } else {
                app.world.moondial_cooldown != 0
            };
            if !cooling {
                if let crate::app::NetRole::Client(client) = &app.net {
                    client.send(&crate::net::C2s::MiscDataSync(crate::net::MiscDataSync {
                        player_id: app.local_id as u8,
                        kind: if *sundial { 3 } else { 6 },
                    }));
                }
            }
        }
    }
    let door_closed = matches!(result, edit::TileInteraction::DoorClosed { .. });
    let Some((cue, drops)) = interaction_events(result) else {
        return false;
    };
    // B5-10 - the C# sends `19` on the tile KIND condition after the open
    // attempt (`Player.cs:33154-33165`: `type != 10` after `OpenDoor`, even
    // when the open failed/cleanup-killed), and on `CloseDoor`'s success
    // (`:33171-33174`). The `19` id parks until d90's `DOOR_TOGGLE` codec merges;
    // the decision is recorded here.
    let door_post_kind = app.world.tile(tx, ty).map(|t| t.kind);
    if door_pre_kind == Some(10) && door_post_kind != Some(10) {
        // W5-10 (F2) / c24953 — `Player.cs:33154-33164`: the byte is
        // `base.direction` when the FIRST `OpenDoor` changed the cell
        // (opened, or its validate-kill removed it) and `-base.direction` when
        // the first attempt was refused (the cell stayed kind 10) and only
        // the mirrored retry changed it (the retry may cleanup-kill the
        // mismatching square and still leave `DoorBlocked`, so the gate is
        // `!first_open_ok`, not `door_opened`).
        let retried = !first_open_ok;
        app.send_door_toggle(0, tx, ty, if retried { -direction } else { direction });
    } else if door_closed {
        // c24954 — `Player.cs:33171-33174`: the close packet rides
        // `WorldGen.CloseDoor`'s success (`TileInteraction::DoorClosed`), not
        // the clicked cell's post kind: CloseDoor turns only the hinge column
        // to kind 10 and merely deactivates the non-hinge leaf (its kind
        // stays 11), so a click on that leaf still sends action 1.
        app.send_door_toggle(1, tx, ty, direction);
    }
    // c24955/c24956 — C# runs the cleanup kills' `KillTile_DropItems` /
    // `Item.NewItem` draws (prefix + velocity) inside `OpenDoor`
    // (`WorldGen.cs:38125-38131`) / `CloseDoor`'s validate (`:32178`) BEFORE
    // `SoundEngine.PlaySound(8/9)` (`:38143`/`:32218`), whose pitched case-8/9
    // play draws `Next(-20, 21)` from the same `UpdatePlayers` stream. Spawn
    // the drops first so the RNG draw order matches the C#.
    for (id, px, py) in drops {
        // The tile-interaction drops ride the `UpdatePlayers` stream (the
        // interaction runs in `Player.ItemCheck`, `Main.cs:17754`). The
        // positions are PIXELS — the C# `Item.NewItem` rect centre (the g78
        // FIX-ONCE, `ObjectDrop::spawn_center_px`) — so they go through the
        // centre seam (`spawn_item_drop_centre`, c24943-c24949), not the
        // top-left +1 px `spawn_item_drop_px`.
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        spawn_item_drop_centre(&mut app.items, rng, id, 1, Vec2::new(px, py));
    }
    if let Some(cue) = cue {
        // S1-E-21i — the door open/close plays upgrade to the faithful
        // case-8/9 pitched path (`WorldGen.OpenDoor` `WorldGen.cs:37727` /
        // `CloseDoor` `:31908`; `LegacySoundPlayer.cs:728-749`'s one
        // `Next(-20, 21) * 0.01` draw). The interaction runs in
        // `Player.ItemCheck` — the `UpdatePlayers` stream (`Main.cs:17754`).
        // The other cues (the dial's Item_4) keep the plain play.
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        match cue {
            "Door_Opened" => {
                app.audio
                    .play_door_sound(true, tx as f32 * TILE_PX, ty as f32 * TILE_PX, rng);
            }
            "Door_Closed" => {
                app.audio
                    .play_door_sound(false, tx as f32 * TILE_PX, ty as f32 * TILE_PX, rng);
            }
            // W4-e10 — the dials' `SoundID.Item4` (`Player.cs:32943`/
            // `:32952`) is a STYLE play at `base.position` (the player's
            // TOP-LEFT, not the tile): the wave-A façade — the
            // `GetRandomPitch` NextFloat audio-only, then case 2's one
            // `Next(-6, 7) * 0.01` pitch draw on `UpdatePlayers` after
            // the gate. The tile-corner `play_at` stand-in is retired.
            "Item_4" => {
                let (plx, ply) = app
                    .player
                    .as_ref()
                    .map(|p| (p.x, p.y))
                    .unwrap_or((0.0, 0.0));
                if let Some(idx) = crate::soundid::SOUND_STYLES
                    .iter()
                    .position(|s| s.name == "Item4")
                {
                    app.audio.play_use_sound(idx as u16, plx, ply, 0.0, rng);
                }
            }
            _ => {
                // c24957 — the unreachable duplicated `cue == "Item_4"` arm
                // was deleted: the literal arm above always matches first.
                app.audio
                    .play_at(cue, tx as f32 * TILE_PX, ty as f32 * TILE_PX, 1.0);
            }
        }
    }
    app.world_key = None;
    true
}

/// The shift arms' cleanup drops (`validate_tile_square`'s refusal kills,
/// the closing row's cut/drip kills) — the `interaction_events` shape: the
/// registry tile_drop at the record's `Item.NewItem` rect centre
/// (`Item.cs:41841-41844` → `ObjectDrop::spawn_center_px` + the centre seam,
/// `spawn_item_drop_centre`), the UpdatePlayers stream.
fn spawn_shift_drops(app: &mut App, drops: &[edit::ObjectDrop]) {
    for d in drops {
        if let Some(item) = registry::object_drop(d.tile_kind, d.style) {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            let (px, py) = d.spawn_center_px();
            spawn_item_drop_centre(&mut app.items, rng, item, 1, Vec2::new(px, py));
        }
    }
}

/// `Player.IsWithinSnappngRangeToTile` (`Player.cs:17466-17473`): the tile
/// centre to `(Center.X, Bottom.Y - 16)` distance — `Center.X` is the live
/// `position.X + width / 2f` (`Entity.cs:50-54`) and `Bottom.Y` is
/// `position.Y + height` (`Entity.cs:122-126`), not the base `WIDTH`
/// constant — the sit (40 px) and sleep (96 px) snap gates.
fn within_snapping_range(p: &crate::player::Player, tx: i32, ty: i32, distance: f32) -> bool {
    let cx = tx as f32 * TILE_PX + 8.0;
    let cy = ty as f32 * TILE_PX + 8.0;
    let dx = cx - (p.x + p.width * 0.5);
    let dy = cy - (p.y + p.height - 16.0);
    (dx * dx + dy * dy).sqrt() <= distance
}

/// `Player.cs:33597-33603` (the unconditional `TileInteractionsUse` tail) →
/// `InteractWithCraftingStation` (`:33611-33616`) → `NewCraftingUI.
/// OpenCloseFilter` (`NewCraftingUI.cs:932-958`): a station click on a hidden
/// panel OPENS it (`Open(filter)`, sound 10, playerInventory=true,
/// `_openedWithoutFilter=false`); a different station re-filters (12); if the
/// state was entered without a filter the same station clears the filter
/// (`SetFilter(null)`, `:949-953`, 12); otherwise the same station closes it
/// (`Close(returnToInventory: true)`, 11). Returns true when a filter
/// resolved — the C#'s `flag2 = true` under the non-null check; a tile that
/// resolves no filter (neither station nor water source) leaves the UI state
/// alone. Both the `StationInteract` probe and the `StationBuff`
/// grant-fall-through call it (a18-e2-1).
fn crafting_filter_tail(app: &mut App, kind: u16, tx: i32, ty: i32) -> bool {
    // `Player.cs:33633`/`:33639`: `MapHelper.GetTileBaseOption(x, y, type,
    // Main.tile[x, y], ref baseOption)` — the clicked tile's `tileStyle`.
    let style = app.world.tile(tx, ty).map_or(0, |t| {
        tr_core::map::get_tile_base_option(tx, ty, kind, t, &app.world)
    });
    let Some(filter) = crate::craft::get_crafting_filter_for_tile(kind, style) else {
        return false;
    };
    if !app.crafting_open {
        // `NewCraftingUI.Open` (`NewCraftingUI.cs:887-890`): opening while the
        // inventory is closed or without an open chest AND outside the guide
        // crafting menu runs `IngameUIWindows.CloseAll(quiet: true)` first (the
        // port's live-window teardown, `signs::close_all_windows_quiet`).
        // `Main.PipsCurrentPage = Recipes` is the only page in the port
        // (`ui/crafting.rs:1923`).
        if !app.inventory_open
            || (app.player.as_ref().map_or(true, |p| p.chest == -1)
                && !app.in_guide_craft_menu)
        {
            crate::signs::close_all_windows_quiet(app);
        }
        app.craft_filter = Some(filter);
        app.craft_opened_without_filter = false; // `Open(filter)` → `:903`
        app.crafting_open = true;
        // `NewCraftingUI.Open` (`:893`): the opening click locks crafting
        // (`_preventCraftingBecauseClickWasUsedToChangeFocusedRecipe = true`).
        app.prevent_craft_click = true;
        app.inventory_open = true; // `Open`: `Main.playerInventory = true` (`:885`)
        let _ = app.audio.play_menu("Menu_Open"); // `SoundEngine.PlaySound(10)` (`:902`)
    } else if app.craft_filter != Some(filter) {
        // `NewCraftingUI.cs:946-951`: a filter switch while the guide crafting
        // menu is open closes the guide menu (`SetTalkNPC(-1)`,
        // `InGuideCraftMenu = false`, `dropItemCheck` returns `guideItem`).
        if app.in_guide_craft_menu {
            app.set_talk_npc(None);
            app.in_guide_craft_menu = false;
            crate::world_sim::items::drop_item_check(app, false);
        }
        app.craft_filter = Some(filter);
        app.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:952`)
    } else if app.craft_opened_without_filter {
        // `:949-953`: `_openedWithoutFilter` → `SetFilter(null)` + 12.
        app.craft_filter = None;
        app.audio.play_menu("Menu_Tick");
    } else {
        app.crafting_open = false;
        app.audio.play_menu("Menu_Close"); // `Close`: sound 11 (`:872`)
    }
    true
}

/// The App-free half of [`interact_tile`]: maps the dispatcher result to the
/// door/dial cue and the drop spawns. `None` = no interaction (fall-through
/// to the place path); a blocked door or a refused dial yields no cue
/// (vanilla plays `PlaySound(8/:9)`/`SoundID.Item4` only on the fired paths),
/// while the click still counts as consumed. The drop positions are PIXELS
/// — the C# `Item.NewItem` rect centre (`ObjectDrop::spawn_center_px`, the
/// g78 FIX-ONCE).
fn interaction_events(
    result: edit::TileInteraction,
) -> Option<(Option<&'static str>, Vec<(u16, f32, f32)>)> {
    let (cue, object_drops) = match result {
        edit::TileInteraction::None => return None,
        edit::TileInteraction::DoorOpened { object_drops } => (Some("Door_Opened"), object_drops),
        edit::TileInteraction::DoorClosed { object_drops } => (Some("Door_Closed"), object_drops),
        edit::TileInteraction::DoorBlocked { object_drops } => (None, object_drops),
        // `SoundID.Item4` on both dial arms (`Player.cs:32943`/:32952); the
        // key is the vanilla asset name (see `audio::SFX_CUES`). The dials
        // kill no tiles, so there are never drops.
        edit::TileInteraction::DialStarted { .. } => (Some("Item_4"), Vec::new()),
        // The refused gate (`Player.cs:32940`/`:32949`): still consumed
        // (`flag2 = true`, `:32939`/`:32948`) — no cue, no drops, no state change.
        edit::TileInteraction::DialRefused => (None, Vec::new()),
        // The furniture interactions are consumed in `interact_tile` ahead of
        // this mapping; the arms only keep the match exhaustive.
        edit::TileInteraction::CandleToggled => (None, Vec::new()),
        // A06-0002: weapon-rack / gem-lock / tile-entity interactions are
        // handled in `interact_tile` ahead of this mapping (their own cues
        // play there) — no door/dial cue, no drops here.
        edit::TileInteraction::WeaponRackUse { .. } => (None, Vec::new()),
        edit::TileInteraction::GemLockUse { .. } => (None, Vec::new()),
        edit::TileInteraction::TileEntityUse { .. } => (None, Vec::new()),
        // The right-click toggle family (the Mech-28 click + the wiring
        // halves) is consumed in `interact_tile` ahead of this mapping.
        edit::TileInteraction::RightClickToggle { .. } => (None, Vec::new()),
        // The switch trip is consumed in `interact_tile` ahead of this
        // mapping — no cue, no drops.
        edit::TileInteraction::HitSwitch { .. } => (None, Vec::new()),
        // The monolith toggle is consumed in `interact_tile` ahead of this
        // mapping (its Mech-28 plays there) — no cue, no drops.
        edit::TileInteraction::MonolithToggle { .. } => (None, Vec::new()),
        edit::TileInteraction::ChairSit { .. } => (None, Vec::new()),
        edit::TileInteraction::BedInteract { .. } => (None, Vec::new()),
        edit::TileInteraction::BedSleep { .. } => (None, Vec::new()),
        edit::TileInteraction::ClockRead { .. } => (None, Vec::new()),
        // W4-e28: the station-buff grant is consumed in `interact_tile`
        // ahead of this mapping — its cue plays at the PLAYER's position
        // (`base.position`), not the tile's, so it never rides this table.
        edit::TileInteraction::StationBuff { .. } => (None, Vec::new()),
        // The bank open is consumed in `interact_tile` ahead of this
        // mapping (the SoundID 10/11/12 keys are absent from the cue set).
        edit::TileInteraction::BankOpen { .. } => (None, Vec::new()),
        // The station probe is consumed in `interact_tile` ahead of this
        // mapping — no cue, no drops (the C# plays the craft-open sound 10
        // inside `OpenCloseFilter`'s non-quiet path, `NewCraftingUI.cs:894`).
        edit::TileInteraction::StationInteract { .. } => (None, Vec::new()),
        // M7-EXTRACT-1: the extractinator is NOT a click-edge interaction in
        // vanilla — `PlaceThing_ItemInExtractinator` runs inside the held-item
        // swing (`Player.cs:39591`, `:41665`), so the press edge falls through
        // to the place/swing block, whose `world_sim/extract.rs` arm owns the
        // extraction (the held-item gate, the roll, the drop, the consumption).
        // Returning `None` here keeps `interact_tile`'s "not consumed" answer
        // and the chest/shop/door seam untouched.
        edit::TileInteraction::Extractinator => return None,
    };
    let events = object_drops
        .iter()
        .filter_map(|d| {
            registry::object_drop(d.tile_kind, d.style).map(|id| {
                let (px, py) = d.spawn_center_px();
                (id, px, py)
            })
        })
        .collect();
    Some((cue, events))
}

/// `Player.CheckSpawn` (`Player.cs:55256-55313`) without the messages — the
/// checks the revive path and the load rebuild share (the C# runs the same
/// `CheckSpawn` inside `Player.Spawn`, `:37571-37575`). `Err` carries the
/// failure reason the chat wrapper prints.
pub(crate) fn bed_spawn_valid(
    world: &tr_core::World,
    x: i32,
    y: i32,
) -> Result<(), BedSpawnFailure> {
    if x < 10 || x > world.width as i32 - 10 || y < 10 || y > world.width as i32 - 10 {
        return Err(BedSpawnFailure::Bounds);
    }
    if !world
        .tile(x, y - 1)
        .is_some_and(|t| t.active() && t.kind == 79)
    {
        return Err(BedSpawnFailure::Gone);
    }
    for i in x - 1..=x + 1 {
        for j in y - 3..y {
            if let Some(t) = world.tile(i, j) {
                // `CheckSpawn`'s `tileSolid[379]` window (`Player.cs:54535`,
                // the frame toggle `Main.cs:9468`/`:17753`/`:17799`): the
                // candelabra is solid for the whole check — the generated
                // `TILE_SOLID` already carries that base state.
                if tr_core::tileobject::nactive(&t)
                    && td::TILE_SOLID.has(t.kind)
                    && !td::TILE_SOLID_TOP.has(t.kind)
                {
                    return Err(BedSpawnFailure::Obstructed);
                }
            }
        }
    }
    match tr_core::housing::check_room(world, x, y - 1) {
        Ok(_) => Ok(()),
        Err(reason) => Err(BedSpawnFailure::Room(reason)),
    }
}

/// The `CheckSpawn` failure kinds — the chat wrapper maps them to the
/// `Game.Bed*` texts (`Player.cs:55289`/`:55297-55309`).
pub(crate) enum BedSpawnFailure {
    Bounds,
    Gone,
    Obstructed,
    Room(tr_core::housing::RoomFailure),
}

/// `Player.CheckSpawn` (`Player.cs:55256-55313`): the bounds (the C# checks
/// `y` against `maxTilesX` — mirrored), the bed tile above the spawn cell,
/// the 3x3 area above free of solid non-solid-top tiles, and the room check.
/// The failure messages ride the chat like `Main.NewText`.
pub(crate) fn check_bed_spawn(
    world: &tr_core::World,
    x: i32,
    y: i32,
    chat: &mut crate::chat::ChatMonitor,
) -> bool {
    match bed_spawn_valid(world, x, y) {
        Ok(()) => true,
        Err(BedSpawnFailure::Obstructed) => {
            // `Player.cs:55289` — `Main.NewText(Language.GetTextValue(
            // "Game.BedObstructed"), ChatColors.ServerMessage)`.
            chat.new_text(
                crate::lang::text("Game.BedObstructed"),
                crate::chat::COLOR_SERVER_MESSAGE,
            );
            false
        }
        Err(BedSpawnFailure::Room(reason)) => {
            // `Player.cs:55297-55309` — the failure-reason key ladder, then
            // the non-empty `Language.GetTextValue` print.
            let key = match reason {
                tr_core::housing::RoomFailure::TooCloseToWorldEdge => {
                    "Game.BedTooCloseToWorldEdge"
                }
                tr_core::housing::RoomFailure::RoomIsTooBig => "Game.BedRoomIsTooBig",
                tr_core::housing::RoomFailure::RoomIsTooSmall => "Game.BedRoomIsTooSmall",
                tr_core::housing::RoomFailure::HoleInWallIsTooBig => {
                    "Game.BedRoomHasHolesInWall"
                }
                tr_core::housing::RoomFailure::TooManyUnsafeWalls => {
                    "Game.BedRoomHasUnsafeWalls"
                }
                _ => "Game.BedRoomIsNotValid",
            };
            let text = crate::lang::text(key);
            if !text.is_empty() {
                chat.new_text(text, crate::chat::COLOR_SERVER_MESSAGE);
            }
            false
        }
        Err(_) => false,
    }
}

/// The entity half of `Collision.EmptyTile(i, j, ignoreTiles: true)`
/// (`Collision.cs:1361-1383`): the 16×16 cell rectangle must not intersect
/// any live player or active NPC rectangle (XNA `Rectangle.Intersects`
/// semantics — int-truncated `(int)position`, the live width/height, strict
/// overlap, touching edges are free). The player loop walks ALL 255
/// `Main.player` slots (`:1368-1374`) — the local player plus the remote
/// peers (`App::remote_players`, c24961) — and skips `dead`/`ghost`; the NPC
/// loop skips `!active` (`:1377`), the port's `hp <= 0` (dead NPCs are
/// retain-removed at the end of the death tick, so the retained roster
/// carries `hp <= 0` as inactive) and reads the live `size()` box
/// (`NPC.width`/`height`, incl. `size_override`/slime scale).
/// Free of `App` so the gate is unit-testable without the app harness.
fn cell_blocked_by_entity_peers(
    player: Option<&Player>,
    peers: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    npcs: &[Npc],
    x: i32,
    y: i32,
) -> bool {
    let (x0, y0) = (x * TILE_PX as i32, y * TILE_PX as i32);
    let (x1, y1) = (x0 + TILE_PX as i32, y0 + TILE_PX as i32);
    let intersects = |rx: i32, ry: i32, rw: i32, rh: i32| {
        x0 < rx + rw && x1 > rx && y0 < ry + rh && y1 > ry
    };
    if let Some(p) = player {
        // `Collision.cs:1370`: `active && !dead && !ghost` — the local
        // player's Option is the active slot; the dead/ghost boxes are
        // skipped. The rectangle is the `(int)` cast of `position` with the
        // live `width`/`height` (mount size delegates shrink the box).
        if !p.dead
            && !p.ghost
            && intersects(
                p.x as i32,
                p.y as i32,
                p.width as i32,
                p.height as i32,
            )
        {
            return true;
        }
    }
    for peer in peers.values() {
        // c24961 — `Collision.cs:1368-1374` loops every `Main.player` slot,
        // so a live remote peer in the cell blocks it too. The C# gate is
        // `active && !dead && !ghost` (`:1370`): `PlayerNet.control_flags_b`
        // bit 6 is the synced ghost flag (`MessageBuffer.cs:1039`), and the
        // box is the live `PlayerNet::hitbox()` (mount `PlayerSize` override
        // included, same as `wiring::collect_entity_boxes`). C1017/C1018.
        if !peer.dead && !peer.control_flags_b.get(6) {
            let (px, py, pw, ph) = peer.hitbox();
            if intersects(px, py, pw, ph) {
                return true;
            }
        }
    }
    npcs.iter().any(|n| {
        if n.hp <= 0 {
            return false;
        }
        let (w, h) = n.size();
        intersects(n.x as i32, n.y as i32, w as i32, h as i32)
    })
}

/// Test-only local-only view of [`cell_blocked_by_entity_peers`] (no remote
/// peers) — the existing unit tests' entry point.
#[cfg(test)]
fn cell_blocked_by_entity(player: Option<&Player>, npcs: &[Npc], x: i32, y: i32) -> bool {
    cell_blocked_by_entity_peers(player, &std::collections::HashMap::new(), npcs, x, y)
}

/// The shared entity gate for the NPC-side callers (the zombie bash's tall
/// gate, W4-g24) — the same `Collision.EmptyTile` half the interaction path
/// uses, re-exported so `world_sim/npcs.rs` need not duplicate the rect math.
pub(crate) fn cell_blocked_by_entity_pub(
    player: Option<&Player>,
    peers: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    npcs: &[Npc],
    x: i32,
    y: i32,
) -> bool {
    cell_blocked_by_entity_peers(player, peers, npcs, x, y)
}

/// c24961 — the peer half of the entity gate: a live remote peer inside the
/// cell refuses it, a dead peer does not (`Collision.cs:1368-1374`).
#[cfg(test)]
mod entity_gate_peer_tests {
    use super::*;

    #[test]
    fn c24961_remote_peer_in_cell_blocks_the_entity_gate() {
        let mut peers = std::collections::HashMap::new();
        peers.insert(
            3u32,
            crate::net::PlayerNet {
                id: 3,
                x: 10.0 * TILE_PX,
                y: 19.0 * TILE_PX,
                ..Default::default()
            },
        );
        assert!(
            cell_blocked_by_entity_peers(None, &peers, &[], 10, 19),
            "a live remote peer inside the cell blocks it"
        );
        // A player box is `WIDTH`×`HEIGHT` = 20×42 (`Player.cs:1812-1813`), so
        // `x = 160` spans 160..180 and still overlaps the neighbouring 16-px
        // cell column 11; the next column (12, 192..208) is free.
        assert!(
            !cell_blocked_by_entity_peers(None, &peers, &[], 12, 19),
            "a non-overlapping cell is free"
        );
        peers.get_mut(&3).unwrap().dead = true;
        assert!(
            !cell_blocked_by_entity_peers(None, &peers, &[], 10, 19),
            "a dead remote peer does not block"
        );
    }

    /// C1017 — `Collision.EmptyTile` (`Collision.cs:1370`) skips a ghost
    /// remote peer (`control_flags_b` bit 6, `MessageBuffer.cs:1039`).
    #[test]
    fn a5_c1017_ghost_remote_peer_does_not_block_entity_gate() {
        let mut peers = std::collections::HashMap::new();
        let mut ghost = crate::net::PlayerNet {
            id: 4,
            x: 10.0 * TILE_PX,
            y: 19.0 * TILE_PX,
            ..Default::default()
        };
        ghost.control_flags_b.set(6, true);
        peers.insert(4, ghost);
        assert!(
            !cell_blocked_by_entity_peers(None, &peers, &[], 10, 19),
            "a ghost remote peer is ignored by the entity gate"
        );
        peers.get_mut(&4).unwrap().control_flags_b.set(6, false);
        assert!(
            cell_blocked_by_entity_peers(None, &peers, &[], 10, 19),
            "clearing the ghost bit makes the same peer block"
        );
    }

    /// C1018 — the peer rectangle must be `PlayerNet::hitbox()` (live mount
    /// size), not the fixed 20×42 constants: the Pixie mount (61, 8×14) box
    /// stops blocking the neighbouring column/row the base box reaches.
    #[test]
    fn a5_c1018_peer_entity_gate_uses_mount_aware_hitbox() {
        let mut peers = std::collections::HashMap::new();
        let mut mounted = crate::net::PlayerNet {
            id: 5,
            x: 10.0 * TILE_PX,
            y: 19.0 * TILE_PX,
            mount_type: 61,
            ..Default::default()
        };
        mounted.control_flags_b.set(7, true);
        peers.insert(5, mounted);
        assert!(
            cell_blocked_by_entity_peers(None, &peers, &[], 10, 19),
            "the mounted peer still blocks its own cell"
        );
        assert!(
            !cell_blocked_by_entity_peers(None, &peers, &[], 11, 19),
            "the 8px mount width does not reach column 11 (base 20px would)"
        );
        assert!(
            !cell_blocked_by_entity_peers(None, &peers, &[], 10, 21),
            "the 14px mount height does not reach row 21 (base 42px would)"
        );
    }
}

/// The post-arm apply pass for the town aiStyle-7 door attempts (I6-4 /
/// I8-3). `PredictedTownDoors` (in `npc_ai_town`) decided each attempt's
/// success inline off the read-only `tr_core::edit::*_would_succeed` twins
/// (the arm only holds `&World`); this runs the real
/// `WorldGen.{OpenDoor,CloseDoor,ShiftTallGate}` bodies, plays the
/// pitched 8/9 cues on the caller's `UpdateNPCs` stream — the zombie
/// door-bash drain's sanctioned post-tick placement. Returns the
/// `NetMessage.SendData(19, -1, -1, null, action, x, y, direction)` payloads
/// (`action` 0 open / 1 close / 4 tall gate open / 5 tall gate close,
/// `NPC.cs:54464`/`:54476`/`:54678`/`:54687`/`:54696`) for the live owner to
/// broadcast; non-empty means a world mutation landed.
pub(crate) fn apply_town_door_ops(
    app: &mut App,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    ops: &[crate::npc_ai_town::TownDoorAttempt],
) -> Vec<(u8, i32, i32, i32)> {
    use crate::npc_ai_town::TownDoorAttempt;
    let mut toggles = Vec::new();
    for op in ops {
        match *op {
            TownDoorAttempt::Open { x, y, direction } => {
                let mut local = Vec::new();
                let opened = edit::open_door(
                    &mut app.world,
                    x,
                    y,
                    direction,
                    &mut local,
                    None,
                    app.rngs.stream(crate::app::RngKey::UpdateNpcs),
                );
                // A05-0062 / `WorldGen.cs:38130-38143`: the cleanup `KillTile`
                // drops (`Item.NewItem` rolls) spawn BEFORE `PlaySound(8)`'s
                // pitch draw.
                spawn_town_door_drops(app, &local);
                if opened {
                    app.audio.play_door_sound(
                        true,
                        x as f32 * TILE_PX,
                        y as f32 * TILE_PX,
                        app.rngs.stream(crate::app::RngKey::UpdateNpcs),
                    );
                    toggles.push((0, x, y, direction));
                }
            }
            TownDoorAttempt::Close { x, y, direction } => {
                let mut local = Vec::new();
                let closed = edit::close_door(
                    &mut app.world,
                    x,
                    y,
                    false,
                    cell_blocked,
                    &mut local,
                    None,
                    app.rngs.stream(crate::app::RngKey::UpdateNpcs),
                );
                // A05-0062 / `WorldGen.cs:32178-32218`: the validate-kill drops
                // spawn before `PlaySound(9)`'s pitch draw.
                spawn_town_door_drops(app, &local);
                if closed {
                    app.audio.play_door_sound(
                        false,
                        x as f32 * TILE_PX,
                        y as f32 * TILE_PX,
                        app.rngs.stream(crate::app::RngKey::UpdateNpcs),
                    );
                    toggles.push((1, x, y, direction));
                }
            }
            TownDoorAttempt::Shift { x, y, closing } => {
                let (res, cue) = edit::shift_tall_gate(
                    &mut app.world,
                    x,
                    y,
                    closing,
                    false,
                    cell_blocked,
                    app.rngs.stream(crate::app::RngKey::UpdateNpcs),
                );
                // A05-0062 / `WorldGen.cs:52275-52293`: the validation drops
                // spawn before `PlaySound(8)`.
                spawn_town_door_drops(app, &res.object_drops);
                if let Some((cx, cy)) = cue {
                    // `:52293` — both directions play the OPEN cue.
                    app.audio.play_door_sound(
                        true,
                        cx as f32,
                        cy as f32,
                        app.rngs.stream(crate::app::RngKey::UpdateNpcs),
                    );
                }
                if res.shifted {
                    toggles.push((if closing { 5 } else { 4 }, x, y, 0));
                }
            }
        }
    }
    toggles
}

/// The REAL `TownDoorOps` (W4-g24 doc-sweep — the W4-b3 phase-2 seam): the
/// aiStyle-7 arm's inline door attempts (`npc_ai_town::town_npc_ai`,
/// `NPC.cs:54047-54073`/`:53838-53854`) mutate the world through
/// `tr_core::edit::{open_door, close_door, shift_tall_gate}` and play the
/// success cues — b3's phase-1 `NoOpTownDoors` (every attempt false) is
/// replaced by this adapter when the town lane adopts it. The cues ride
/// the `UpdateNpcs` stream: the C# plays them inside `NPC.UpdateNPC` under
/// `Main.cs:18047-18050` `SwapRandom("UpdateNPCs")` block (the zombie
/// bash drain's convention, `world_sim/npcs.rs`). The cleanup drops spawn
/// on the same stream (the bash drain's shape).
// The production consumer is the b3 phase-2 town wiring (the aiStyle-7
// dispatch still routes through `update_guide` on this branch); the test
// module exercises the adapter in every build. The allow keeps the default
// build warning-clean until the town lane adopts it.
#[allow(dead_code)]
pub(crate) struct AppTownDoors<'a> {
    pub app: &'a mut App,
}

impl crate::npc_ai_town::TownDoorOps for AppTownDoors<'_> {
    /// `WorldGen.OpenDoor` (`WorldGen.cs:38046-38202`): the pitched 8 at
    /// `(i*16, j*16)` (`:38143`) on success only; the refusal is silent.
    /// The `NetMessage.SendData(19, ..., 0, x, y, direction)` rides the same
    /// success (`NPC.cs:54678`/`:54687`).
    fn open_door(&mut self, x: i32, y: i32, direction: i32) -> bool {
        let mut drops = Vec::new();
        let opened = edit::open_door(&mut self.app.world, x, y, direction, &mut drops, None, self.app.rngs.stream(crate::app::RngKey::UpdateNpcs));
        // Audit 4 p02188 c25769 — `WorldGen.OpenDoor` runs its cleanup
        // `KillTile`s (and their drop rolls) BEFORE `PlaySound(8)`
        // (`WorldGen.cs:38130-38143`): spawn the drops before the door cue.
        spawn_town_door_drops(self.app, &drops);
        if opened {
            self.app.audio.play_door_sound(
                true,
                x as f32 * TILE_PX,
                y as f32 * TILE_PX,
                self.app.rngs.stream(crate::app::RngKey::UpdateNpcs),
            );
            self.app.send_door_toggle(0, x, y, direction);
            self.app.world_key = None;
        }
        opened
    }

    /// `WorldGen.CloseDoor` (`WorldGen.cs:32115-32220`): the pitched 9 at
    /// `(i*16, j*16)` (`:32218`) on success only. `forced = false` — the
    /// town arm calls the plain overload (`NPC.cs:53838`). The
    /// `NetMessage.SendData(19, ..., 1, x, y, direction)` rides the success
    /// (`NPC.cs:54464`).
    fn close_door(&mut self, x: i32, y: i32, direction: i32) -> bool {
        let mut drops = Vec::new();
        let (player, npcs, peers) = (&self.app.player, &self.app.npcs, &self.app.remote_players);
        let blocked =
            |bx: i32, by: i32| cell_blocked_by_entity_peers(player.as_ref(), peers, npcs, bx, by);
        let closed =
            edit::close_door(&mut self.app.world, x, y, false, &blocked, &mut drops, None, self.app.rngs.stream(crate::app::RngKey::UpdateNpcs));
        // A05-0062 / `WorldGen.cs:32178-32218`: the validate-kill drops spawn
        // before `PlaySound(9)`'s pitch draw.
        spawn_town_door_drops(self.app, &drops);
        if closed {
            self.app.audio.play_door_sound(
                false,
                x as f32 * TILE_PX,
                y as f32 * TILE_PX,
                self.app.rngs.stream(crate::app::RngKey::UpdateNpcs),
            );
            self.app.send_door_toggle(1, x, y, direction);
            self.app.world_key = None;
        }
        closed
    }

    /// `WorldGen.ShiftTallGate` (`WorldGen.cs:52254-52307`, PORTED —
    /// W4-g24 batch 2): the pitched 8 at the returned cue position
    /// (`:52293`, both directions play the OPEN cue — one play site).
    /// `forced = false` — the town arm calls the plain overload
    /// (`NPC.cs:53850`/`:54065`). The `NetMessage.SendData(19, ..., 5|4, x, y)`
    /// rides the success (`NPC.cs:54476`/`:54696`).
    fn shift_tall_gate(&mut self, x: i32, y: i32, closing: bool) -> bool {
        let (player, npcs, peers) = (&self.app.player, &self.app.npcs, &self.app.remote_players);
        let blocked =
            |bx: i32, by: i32| cell_blocked_by_entity_peers(player.as_ref(), peers, npcs, bx, by);
        let (res, cue) = edit::shift_tall_gate(
            &mut self.app.world,
            x,
            y,
            closing,
            false,
            &blocked,
            self.app.rngs.stream(crate::app::RngKey::UpdateNpcs),
        );
        // A05-0062 / `WorldGen.cs:52275-52293`: the validation drops spawn
        // before `PlaySound(8)`'s pitch draw.
        spawn_town_door_drops(self.app, &res.object_drops);
        if let Some((cx, cy)) = cue {
            self.app.audio.play_door_sound(
                true,
                cx as f32,
                cy as f32,
                self.app.rngs.stream(crate::app::RngKey::UpdateNpcs),
            );
            self.app.world_key = None;
        }
        if res.shifted {
            self.app
                .send_door_toggle(if closing { 5 } else { 4 }, x, y, 0);
        }
        res.shifted
    }
}

/// The town door attempts' cleanup drops — the bash drain's shape
/// (`world_sim/npcs.rs`): the registry tile_drop at the record's
/// `Item.NewItem` rect centre (`Item.cs:41841-41844` →
/// `ObjectDrop::spawn_center_px` + the centre seam, `spawn_item_drop_centre`),
/// the `UpdateNpcs` stream.
fn spawn_town_door_drops(app: &mut App, drops: &[edit::ObjectDrop]) {
    for d in drops {
        if let Some(item) = registry::object_drop(d.tile_kind, d.style) {
            let rng = app.rngs.stream(crate::app::RngKey::UpdateNpcs);
            let (px, py) = d.spawn_center_px();
            spawn_item_drop_centre(&mut app.items, rng, item, 1, Vec2::new(px, py));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::ItemSlot;
    use glam::Vec2;
    use tr_core::tile::{FLAG_ACTIVE, Tile};
    use tr_core::World;

    use super::super::tests::{object_world, set_tile, slot};

    /// W4-e28/f34 — the station rig: one active station tile at (10, 19) on
    /// the object world, the player at spawn (in earshot of the tile).
    fn station_app(kind: u16) -> App {
        let mut w = object_world();
        set_tile(&mut w, 10, 19, kind);
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let player = Player::spawn(&app.world);
        app.player = Some(player);
        app
    }

    /// The bed rig: a floor row at y 60 with a style-0 bed placed at
    /// (40, 59) — columns 39-42, rows 58-59 (`place_item_tile`'s y is the
    /// bottom row) — and the player parked near the sleep anchor.
    fn bed_app() -> App {
        let mut w = World::new("t".into(), 80, 200);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        for x in 0..80 {
            let i = w.index(x, 60);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        assert!(edit::place_item_tile(&mut w, 40, 59, 79, 0, -1));
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        // The sleep anchor for the clicked top-half cell (41, 58)
        // (`GetSleepingTargetInfo`): column `41 - 36/18 + 1 = 40`, row `59`
        // → `(648, 960)` — the player's bottom starts 17.9 px from the tile
        // centre, inside the 96-px gate.
        player.x = 638.0;
        player.y = 918.0;
        app.player = Some(player);
        app
    }

    /// W4-e10 — the golem altar's roar rides the case-15 slot-0 seam
    /// (`Player.cs:33094`: `PlaySound(15, (int)position.X, (int)position.Y,
    /// 0)`): one play, NO `UpdatePlayers` draw, before the spawn.
    #[test]
    fn w4_e10_the_golem_altar_roar_draws_nothing() {
        // c2767 — the 40x40 `object_world` put the player near the left
        // edge, so `NPC.SpawnOnPlayer`'s ±20 scan (`NPC.cs:81470-81472`)
        // would read `Main.tile[-10, ..]` and throw out of the C# catch
        // (`:81510-81513`) before the Golem; use a 64x200 world with the
        // player 20+ tiles inside so the scan is in bounds.
        let mut w = World::new("t".into(), 64, 200);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        // The altar's origin cell (frameX 18 / frameY 0, `Player.cs:33072-33104`, scan `:33078`).
        set_tile(&mut w, 12, 19, 237);
        let i = w.index(12, 19);
        w.tiles[i].frame_x = 18;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.world.hard_mode = true;
        app.world.downed_plant_boss = true;
        let mut player = Player::spawn(&app.world);
        player.x = 25.0 * TILE_PX;
        player.y = 25.0 * TILE_PX;
        app.player = Some(player);
        app.inventory[0] = ItemSlot {
            kind: 1293,
            name: "Lihzahrd Power Cell".into(),
            count: 1,
            prefix: 0,
        };
        let before = app.audio.played_count();
        let rng_before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        assert!(use_golem_altar(&mut app));
        assert_eq!(app.audio.played_count(), before + 1, "the altar's roar");
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            rng_before,
            "case 15 draws nothing"
        );
        assert!(
            app.npcs.iter().any(|n| n.kind == NpcKind::Golem && n.hp > 0),
            "the Golem spawned"
        );
    }

    /// c2767 — `NPC.cs:81464-81513`: `SpawnOnPlayer`'s case-245 scan wraps
    /// the `Main.tile[j, k]` reads in `try`/`catch`; the first cell outside
    /// the world throws `IndexOutOfRangeException` and the catch returns
    /// without a spawn. `World::tile` returns `None` for OOB instead of
    /// throwing, so the port refuses up front when the ±20 box
    /// (`j` in `cx_t-20..cx_t+20`, `k` in `cy_t-20..cy_t+20`, `:81470-81472`)
    /// leaves the world.
    #[test]
    fn c2767_the_golem_altar_scan_refuses_a_box_outside_the_world() {
        fn altar_app(w: World, px: f32, py: f32) -> App {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = w;
            app.world.hard_mode = true;
            app.world.downed_plant_boss = true;
            let mut player = Player::spawn(&app.world);
            player.x = px;
            player.y = py;
            app.player = Some(player);
            app
        }
        // 40x40 `object_world`, the player at tile (10, 17) (center tile
        // (10, 18)): j starts at 10 - 20 = -10 and k at 18 - 20 = -2, both
        // outside the world — the C# throws on the first read and aborts.
        let mut w = object_world();
        set_tile(&mut w, 12, 19, 237);
        w.tile_mut(12, 19).unwrap().frame_x = 18;
        let mut app = altar_app(w, 10.0 * TILE_PX, 17.0 * TILE_PX);
        assert!(
            !spawn_golem_on_altar(&mut app),
            "the OOB Main.tile read aborts the spawn (catch)"
        );
        assert!(
            app.npcs.iter().all(|n| n.kind != NpcKind::Golem),
            "no Golem on an out-of-bounds scan"
        );
        // 40x200 world, the player at tile (30, 25) (center tile (30, 26)):
        // j ends at 30 + 19 = 49 >= 40 (right edge OOB), rows stay in.
        let mut w = World::new("t".into(), 40, 200);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        set_tile(&mut w, 30, 27, 237);
        w.tile_mut(30, 27).unwrap().frame_x = 18;
        let mut app = altar_app(w, 30.0 * TILE_PX, 25.0 * TILE_PX);
        assert!(
            !spawn_golem_on_altar(&mut app),
            "the right-edge OOB cell aborts the spawn"
        );
        assert!(
            app.npcs.iter().all(|n| n.kind != NpcKind::Golem),
            "no Golem on the right-edge overrun"
        );
        // Positive control: 64x200, the player at (25, 25) — the box
        // j 5..44, k 6..45 is fully inside and the altar at (12, 19) is in
        // range, so the Golem spawns.
        let mut w = World::new("t".into(), 64, 200);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        set_tile(&mut w, 12, 19, 237);
        w.tile_mut(12, 19).unwrap().frame_x = 18;
        let mut app = altar_app(w, 25.0 * TILE_PX, 25.0 * TILE_PX);
        assert!(
            spawn_golem_on_altar(&mut app),
            "the in-bounds scan spawns the Golem"
        );
        assert!(
            app.npcs.iter().any(|n| n.kind == NpcKind::Golem),
            "the Golem is in the roster"
        );
    }

    /// W4-e10 — the dial cue is the `SoundID.Item4` style façade at the
    /// player's top-left (`Player.cs:32943`/`:32952`: the 356/663 arms'
    /// `SoundID.Item4`): exactly ONE case-2
    /// `Next(-6, 7)` pitch draw on `UpdatePlayers` after the gate (the
    /// façade's `GetRandomPitch` NextFloat is audio-only).
    #[test]
    fn w4_e10_the_dial_cue_spends_one_case2_pitch_draw() {
        let mut w = object_world();
        set_tile(&mut w, 10, 19, 356); // the Enchanted Sundial
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 9.0 * TILE_PX;
        player.y = 17.0 * TILE_PX;
        app.player = Some(player);
        let mut mirror = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        let _ = mirror.next_range(-6, 7);
        let before = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 19), "the sundial fires");
        assert_eq!(app.audio.played_count(), before + 1, "the Item4 chime");
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            mirror,
            "the one case-2 pitch draw, nothing else"
        );
    }

    /// A06-0026 — `Player.cs:32937-32954` + `Main.cs:6454-6460`/`:6469-6475`:
    /// a `netMode == 1` client dial click sends `51 MiscDataSync` (kind 3 for
    /// the SunDial / 6 for the MoonDial, subject = the local player) and never
    /// arms the local fast-forward/cooldown; the `SoundID.Item4` cue still
    /// plays. With the client's own cooldown running the outer `netMode == 1`
    /// disjunct still lets the cue through, while `Main.Sundialing`'s inner
    /// `cooldown == 0` suppresses the send.
    #[test]
    fn a06_0026_client_dial_sends_51_and_keeps_world_state() {
        let mut w = object_world();
        set_tile(&mut w, 10, 19, 356);
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 9.0 * TILE_PX;
        player.y = 17.0 * TILE_PX;
        app.player = Some(player);
        let rx = client_frame_capture(&mut app);
        app.local_id = 3;

        // Sundial, cooldown 0: fired, 51 kind 3, no local arm.
        let before = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 19), "the sundial click is consumed");
        assert_eq!(app.audio.played_count(), before + 1, "the Item4 cue still plays");
        assert!(!app.world.fast_forward_to_dawn, "client never arms the local FF");
        assert_eq!(app.world.sundial_cooldown, 0, "client never starts the cooldown");
        let msg = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the client sent 51 kind 3");
        assert!(
            matches!(&msg, crate::net::C2s::MiscDataSync(d) if d.player_id == 3 && d.kind == 3),
            "51 MiscDataSync kind 3 for the sundial"
        );

        // Running client cooldown: the cue plays, the send is suppressed.
        let rx = client_frame_capture(&mut app);
        app.world.sundial_cooldown = 3;
        let before = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 19), "the cooling click is consumed");
        assert_eq!(app.audio.played_count(), before + 1, "the cue still plays");
        assert!(
            rx.recv_timeout(std::time::Duration::from_millis(150)).is_err(),
            "no 51 while the client cooldown runs"
        );
        assert_eq!(app.world.sundial_cooldown, 3, "the client cooldown is untouched");

        // Moondial, cooldown 0: 51 kind 6, no local arm.
        set_tile(&mut app.world, 12, 19, 663);
        let rx = client_frame_capture(&mut app);
        let before = app.audio.played_count();
        assert!(interact_tile(&mut app, 12, 19), "the moondial click is consumed");
        assert_eq!(app.audio.played_count(), before + 1, "the Item4 cue still plays");
        assert!(!app.world.fast_forward_to_dusk, "client never arms the local FF");
        assert_eq!(app.world.moondial_cooldown, 0, "client never starts the cooldown");
        let msg = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the client sent 51 kind 6");
        assert!(
            matches!(&msg, crate::net::C2s::MiscDataSync(d) if d.player_id == 3 && d.kind == 6),
            "51 MiscDataSync kind 6 for the moondial"
        );
    }

    /// W4-e10 — the right-click toggle family's Mech-28 click
    /// (`Player.cs:32532`/`:32538`/`:32569`/`:32575`/`:32582`:
    /// `PlaySound(28, myX * 16, myY * 16, 0)`): ONE case-28
    /// `Next(-10, 11)` pitch draw on `UpdatePlayers` after the gate, at
    /// the CLICKED cell — and the toggle runs (the fountain's frameY
    /// flip; the party centre's flag + the THROW_A_PARTY up-edge).
    #[test]
    fn w4_e10_the_right_click_toggles_play_one_mech_draw_each() {
        // The fountain: a full 2×4 at (10..12, 16..20), frameY (y-16)*18.
        let mut w = object_world();
        for x in 10..12 {
            for y in 16..20 {
                set_tile(&mut w, x, y, 207);
                let i = w.index(x, y);
                w.tiles[i].frame_x = ((x - 10) * 18) as i16;
                w.tiles[i].frame_y = ((y - 16) * 18) as i16;
            }
        }
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 10.0 * TILE_PX;
        player.y = 18.0 * TILE_PX;
        app.player = Some(player);
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (10.0 * TILE_PX, 18.0 * TILE_PX),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        let mut mirror = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        let _ = mirror.next_range(-10, 11); // the one case-28 pitch draw
        let before = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 18), "the fountain fires");
        assert_eq!(app.audio.played_count(), before + 1, "the Mech-28 click");
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            mirror,
            "one case-28 draw, nothing else"
        );
        assert_eq!(app.world.tile_frame_y(10, 16), 72, "SwitchFountain flipped");
        // The party centre: the click flips the manual flag and the
        // up-edge credits THROW_A_PARTY — one more Mech draw.
        set_tile(&mut app.world, 12, 19, 455);
        let _ = mirror.next_range(-10, 11);
        let before = app.audio.played_count();
        assert!(!app.world_events.manual_party);
        assert!(interact_tile(&mut app, 12, 19), "the party centre fires");
        assert!(app.world_events.manual_party, "ToggleManualParty");
        assert_eq!(app.audio.played_count(), before + 1);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            mirror
        );
        assert!(
            app.achievements.take_completed_events().contains(&"THROW_A_PARTY"),
            "the up-edge credits the party achievement"
        );
        // The silent twin: the gate refuses before the draw — the toggle
        // still runs (the C# plays no sound at volume 0, the state moves).
        let mut app2 = flow_app(None, vec![], vec![]);
        let mut w2 = object_world();
        set_tile(&mut w2, 12, 19, 455);
        app2.world = w2;
        app2.player = Some(Player::spawn(&app2.world));
        app2.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        let rng_before = app2.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        let before2 = app2.audio.played_count();
        assert!(interact_tile(&mut app2, 12, 19));
        assert!(app2.world_events.manual_party, "the toggle is not audio-gated");
        assert_eq!(app2.audio.played_count(), before2, "silent: no play");
        assert_eq!(
            *app2.rngs.stream(crate::app::RngKey::UpdatePlayers),
            rng_before,
            "the muted Mech click is draw-free"
        );
    }

    /// W4-g24 — the locked Lihzahrd/temple door unlock arm
    /// (`Player.cs:33105-33166`: `:33108` `IsLockedDoor`, `:33110` key 1141,
    /// `:33122` `UnlockDoor`): a locked door with a Temple Key 1141
    /// (`ItemID.cs:3826` `TempleKey = 1141`; the Golden Key is 327,
    /// `ItemID.cs:2198`) consumes ONE key, shifts the three rows +54 and
    /// plays the Unlock cue; the click is consumed (`flag2 = true`) even
    /// with no key. The cue is draw-free (case 22).
    #[test]
    fn w4_g24_the_temple_key_unlocks_the_door_and_burns_one_key() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        // The locked Lihzahrd door at column 10, rows 17-19.
        for (row, fy) in [(17, 594i16), (18, 612), (19, 630)] {
            let i = app.world.index(10, row);
            app.world.tiles[i] = Tile {
                kind: 10,
                frame_x: 0,
                frame_y: fy,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        app.world.frame_important[10] = true;
        app.player = Some(Player::spawn(&app.world));
        app.inventory[0] = slot(1141, 2);
        let before = app.audio.played_count();
        // The click on the bottom row: consumed, one key burned, the frames
        // shifted, one Unlock play.
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(app.inventory[0].count, 1, "one key consumed");
        assert_eq!(app.world.tile(10, 17).unwrap().frame_y, 648);
        assert_eq!(app.world.tile(10, 19).unwrap().frame_y, 684);
        assert_eq!(app.audio.played_count(), before + 1, "the Unlock cue");
        // The unlocked door now opens through the normal door arm (the
        // unlock arm no longer claims it).
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(app.world.tile(10, 19).unwrap().kind, 11, "the door opened");
    }

    /// W4-g24 — no key: the locked-door click is still consumed
    /// (`Player.cs:33107`'s `flag2 = true` before the `IsLockedDoor` scan), nothing shifts
    /// and no cue plays.
    #[test]
    fn w4_g24_the_locked_door_without_a_key_consumes_silently() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        for (row, fy) in [(17, 594i16), (18, 612), (19, 630)] {
            let i = app.world.index(10, row);
            app.world.tiles[i] = Tile {
                kind: 10,
                frame_x: 0,
                frame_y: fy,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        app.world.frame_important[10] = true;
        app.player = Some(Player::spawn(&app.world));
        let before = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 19), "the click is consumed");
        assert_eq!(app.world.tile(10, 17).unwrap().frame_y, 594, "no shift");
        assert_eq!(app.audio.played_count(), before, "no cue");
    }

    /// W4-g24 — the trapdoor interact arm (`Player.cs:32591-32604`): the
    /// click on the open 2x2 closes it (the pitched 8 plays), the click is
    /// consumed; the mirror re-click re-opens it. The tall gate (388/389)
    /// flips through its own arm (`:32605-32613`).
    #[test]
    fn w4_g24_the_trapdoor_and_tall_gate_interact_arms() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.player = Some(Player::spawn(&app.world));
        // The open trapdoor 2x2 at (10, 18)-(11, 19), style 0.
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let i = app.world.index(10 + dx, 18 + dy);
            app.world.tiles[i] = Tile {
                kind: 386,
                frame_x: (dx * 18) as i16,
                frame_y: (dy * 18) as i16,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        app.world.frame_important[386] = true;
        app.world.frame_important[387] = true;
        // `CheckTrapDoor`'s side `SolidTile` anchors for the open 387
        // (`WorldGen.cs:52144`): the trailing `TileFrame` tears an anchorless
        // trapdoor down.
        set_tile(&mut app.world, 9, 19, 1);
        set_tile(&mut app.world, 12, 19, 1);
        // Park the player well clear (left of the door, same height) so the
        // entity gate passes; `player_above` reads false (centre below the
        // clicked row); the X==0 arm ignores `playerAbove` and writes 387 at
        // y+1 (`WorldGen.cs:52000-52023`, `:52011`).
        let p = app.player.as_mut().unwrap();
        p.x = 4.0 * 16.0;
        p.y = 18.0 * 16.0;
        let before = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 18), "the click is consumed");
        // The door closed (one of the rows became 387).
        let closed = (0..2).any(|dx| {
            app.world.tile(10 + dx, 18).is_some_and(|t| t.kind == 387)
                || app.world.tile(10 + dx, 19).is_some_and(|t| t.kind == 387)
        });
        assert!(closed, "the trapdoor shifted");
        assert!(app.audio.played_count() > before, "the pitched cue played");
        // The tall gate: a closed 388 column at (15, 14-18), the registry
        // `CoordinateHeights {18,16,16,16,18}` + 2 px padding frame grid, with
        // the top/bottom `SolidTile` anchors `CheckTallGate` requires
        // (`WorldGen.cs:52221-52242`).
        let fys = [0i16, 20, 38, 56, 74];
        for (row, fy) in fys.iter().enumerate() {
            let i = app.world.index(15, 14 + row as i32);
            app.world.tiles[i] = Tile {
                kind: 388,
                frame_x: 0,
                frame_y: *fy,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        set_tile(&mut app.world, 15, 13, 1);
        set_tile(&mut app.world, 15, 19, 1);
        app.world.frame_important[388] = true;
        app.world.frame_important[389] = true;
        let before = app.audio.played_count();
        assert!(interact_tile(&mut app, 15, 16), "the gate click consumed");
        assert_eq!(app.world.tile(15, 14).unwrap().kind, 389, "the gate opened");
        assert!(app.audio.played_count() > before, "the gate cue played");
    }

    /// W4-g24 doc-sweep — the REAL `TownDoorOps` (`AppTownDoors`, the
    /// W4-b3 phase-2 seam): the open/close/gate attempts mutate the world
    /// AND play the pitched cues on the `UpdateNpcs` stream (the C# plays
    /// inside `NPC.UpdateNPC`, `Main.cs:18047-18050`'s
    /// `SwapRandom("UpdateNPCs")` block). Each success draws exactly
    /// ONE `Next(-20, 21)` pitch (`LegacySoundPlayer.cs:736`/:747); the
    /// wrong-kind refusal is silent and draw-free.
    #[test]
    fn w4_g24_the_town_door_adapter_plays_the_real_cues() {
        use crate::npc_ai_town::TownDoorOps;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        // A closed door (tile 10) at column 10, rows 17-19.
        for (row, fy) in [(17, 0i16), (18, 18), (19, 36)] {
            let i = app.world.index(10, row);
            app.world.tiles[i] = Tile {
                kind: 10,
                frame_x: 0,
                frame_y: fy,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        app.world.frame_important[10] = true;
        app.world.frame_important[11] = true;
        let mut player = Player::spawn(&app.world);
        player.x = 4.0 * 16.0;
        player.y = 18.0 * 16.0;
        app.player = Some(player);
        // Open: ONE pitch draw on UpdateNpcs, the door turns to 11. The
        // witness is the caller's OWN pristine stream advanced by the single
        // C# draw — `SoundEngine.PlaySound(8, i*16, j*16)` (`WorldGen.cs:
        // 38143`) → `LegacySoundPlayer` case 8's
        // `Main.rand.Next(-20, 21) * 0.01f` (`Audio/LegacySoundPlayer.cs:736`,
        // the close twin `:747`), reached only after the attenuation gate
        // (`:369-436`), under `Main.cs:18047`'s `SwapRandom("UpdateNPCs")`
        // (`Main.cs:18047-18050`). Cloning the live stream (instead of a
        // hard-coded `new(0)`) keeps the pin about the draw COUNT/SEQUENCE:
        // the registry's seeding is `app/rng.rs`'s concern (`Main.cs:3424`'s
        // `_sessionRngSeed ^ key.GetHashCode()` vs the port's documented
        // world-seed deviation), not the door adapter's.
        let mut witness = app
            .rngs
            .stream(crate::app::RngKey::UpdateNpcs)
            .clone();
        let _ = witness.next_range(-20, 21);
        let before = app.audio.played_count();
        assert!(AppTownDoors { app: &mut app }.open_door(10, 18, 1));
        assert_eq!(app.world.tile(10, 18).unwrap().kind, 11, "the door opened");
        assert_eq!(app.audio.played_count(), before + 1, "the pitched 8");
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateNpcs),
            witness,
            "exactly one door-pitch draw on UpdateNpcs"
        );
        // Close: the pitched 9, the hinge turns back to 10.
        let before = app.audio.played_count();
        assert!(AppTownDoors { app: &mut app }.close_door(10, 18, 1));
        assert_eq!(app.audio.played_count(), before + 1, "the pitched 9");
        assert_eq!(app.world.tile(10, 18).unwrap().kind, 10, "the door closed");
        // The tall gate: a closed 388 column at (15, 14-18) opens through
        // the adapter (the core port, the pitched-8 cue at the gate centre).
        // Frame grid `0,20,38,56,74` + the top/bottom `SolidTile` anchors
        // (`WorldGen.cs:52221-52242`) so the trailing `TileFrame` keeps it.
        let fys = [0i16, 20, 38, 56, 74];
        for (row, fy) in fys.iter().enumerate() {
            let i = app.world.index(15, 14 + row as i32);
            app.world.tiles[i] = Tile {
                kind: 388,
                frame_x: 0,
                frame_y: *fy,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        set_tile(&mut app.world, 15, 13, 1);
        set_tile(&mut app.world, 15, 19, 1);
        app.world.frame_important[388] = true;
        app.world.frame_important[389] = true;
        let before = app.audio.played_count();
        assert!(AppTownDoors { app: &mut app }.shift_tall_gate(15, 16, false));
        assert_eq!(app.world.tile(15, 14).unwrap().kind, 389, "the gate opened");
        assert_eq!(app.audio.played_count(), before + 1, "the gate cue");
        // The wrong-kind refusal: silent, draw-free.
        let snap = app
            .rngs
            .stream(crate::app::RngKey::UpdateNpcs)
            .clone();
        let before = app.audio.played_count();
        assert!(!AppTownDoors { app: &mut app }.open_door(20, 18, 1));
        assert_eq!(app.audio.played_count(), before, "no cue on refusal");
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateNpcs),
            snap,
            "the refusal draws nothing"
        );
    }

    /// c24962 — the post-tick apply pass returns the `NetMessage.SendData(19)`
    /// payloads for every successful mutation in op order: action 0 open /
    /// 1 close / 4 tall-gate open / 5 tall-gate close, keeping the original
    /// direction (incl. the mirrored `-direction` open, `NPC.cs:54678`/`:54687`).
    #[test]
    fn c24962_town_door_ops_return_the_message_19_toggles() {
        use crate::npc_ai_town::TownDoorAttempt;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        // Closed doors at columns 10 and 25, rows 17-19.
        for col in [10, 25] {
            for (row, fy) in [(17, 0i16), (18, 18), (19, 36)] {
                let i = app.world.index(col, row);
                app.world.tiles[i] = Tile {
                    kind: 10,
                    frame_x: 0,
                    frame_y: fy,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        // An open door pair at columns 20-21 (close target at the hinge).
        for dx in 0..2 {
            for (row, fy) in [(17, 0i16), (18, 18), (19, 36)] {
                let i = app.world.index(20 + dx, row);
                app.world.tiles[i] = Tile {
                    kind: 11,
                    frame_x: dx as i16 * 18,
                    frame_y: fy,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        app.world.frame_important[10] = true;
        app.world.frame_important[11] = true;
        // A closed 388 column at (15, 14-18) and an open 389 column at (18, 14-18).
        let fys = [0i16, 18, 34, 50, 66];
        for (col, kind) in [(15u16, 388u16), (18, 389)] {
            for (row, fy) in fys.iter().enumerate() {
                let i = app.world.index(col as i32, 14 + row as i32);
                app.world.tiles[i] = Tile {
                    kind,
                    frame_x: 0,
                    frame_y: *fy,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        app.world.frame_important[388] = true;
        app.world.frame_important[389] = true;
        app.player = Some(Player::spawn(&app.world));
        let ops = [
            TownDoorAttempt::Open { x: 10, y: 18, direction: 1 },
            TownDoorAttempt::Open { x: 25, y: 18, direction: -1 },
            TownDoorAttempt::Close { x: 20, y: 18, direction: -1 },
            TownDoorAttempt::Shift { x: 15, y: 16, closing: false },
            TownDoorAttempt::Shift { x: 18, y: 16, closing: true },
        ];
        let toggles = apply_town_door_ops(&mut app, &|_, _| false, &ops);
        assert_eq!(
            toggles,
            vec![
                (0, 10, 18, 1),
                (0, 25, 18, -1),
                (1, 20, 18, -1),
                (4, 15, 16, 0),
                (5, 18, 16, 0),
            ],
            "one msg-19 payload per success, op order, direction kept"
        );
        // A refused op (no door at the cell) returns no toggle.
        let refused = apply_town_door_ops(
            &mut app,
            &|_, _| false,
            &[TownDoorAttempt::Open { x: 30, y: 30, direction: 1 }],
        );
        assert!(refused.is_empty(), "the refusal sends nothing");
    }

    /// W4-g24 FINAL — the b3 co-lane adoption contract: the b3 phase-1
    /// wiring (`origin/task/W4-b3-npc-ai-town-wire` @ `96a5d88f`,
    /// `npc.rs::ai_007_town_family`) passes `NoOpTownDoors` into
    /// `town_npc_ai`; adopting `AppTownDoors` is a ONE-LINE swap
    /// (`let mut doors = NoOpTownDoors;` → `let mut doors = AppTownDoors
    /// { app };` — the arm's `world`/`player` borrows must move into the
    /// adapter's `&mut App` first, the b3 phase-2 caller re-shape). This
    /// witness pins the CONTRACT the swap relies on: the adapter satisfies
    /// the SAME `&mut dyn TownDoorOps` object-safety the arm's signature
    /// demands (`npc_ai_town.rs:1520`), and one dyn-dispatched open/close
    /// pair plays exactly one cue each on `UpdateNpcs` — the same stream
    /// the b3 caller passes (`world_sim/npcs.rs`'s `RngKey::UpdateNpcs`).
    #[test]
    fn w4_g24_the_b3_adoption_contract_is_dyn_compatible() {
        use crate::npc_ai_town::TownDoorOps;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        for (row, fy) in [(17, 0i16), (18, 18), (19, 36)] {
            let i = app.world.index(10, row);
            app.world.tiles[i] = Tile {
                kind: 10,
                frame_x: 0,
                frame_y: fy,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        app.world.frame_important[10] = true;
        app.world.frame_important[11] = true;
        let mut player = Player::spawn(&app.world);
        player.x = 4.0 * 16.0;
        player.y = 18.0 * 16.0;
        app.player = Some(player);
        // The dyn coercion the town arm's `doors: &mut dyn TownDoorOps`
        // parameter takes — NoOpTownDoors and AppTownDoors are drop-in
        // interchangeable at that seam (b3 phase 2 swaps the binding).
        let before = app.audio.played_count();
        {
            let mut adapter = AppTownDoors { app: &mut app };
            let doors: &mut dyn TownDoorOps = &mut adapter;
            assert!(doors.open_door(10, 18, 1), "the dyn open lands");
            assert!(doors.close_door(10, 18, 1), "the dyn close lands");
        }
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "one pitched cue per success through the dyn seam"
        );
    }

    #[test]
    fn the_bed_sleep_half_snaps_within_96_px_and_toggles_off() {
        // DW-1.3/DW-1.6 — `Player.cs:32955-32986`: `flag2 = true` at `:32957`;
        // the 96-px gate (`:32981-32986`) wraps `sleeping.StartSleeping`; the
        // same-anchor re-click wakes (`PlayerSleepingHelper.cs:167-171`); the
        // pose rotation arms (`:73-74`). The gate also calls
        // `GamepadEnableGrappleCooldown()` (`:32984`) before `StartSleeping`.
        let mut app = bed_app();
        assert!(interact_tile(&mut app, 41, 58));
        let p = app.player.as_ref().unwrap();
        assert!(p.sleeping);
        assert_eq!(p.facing, -1);
        assert_eq!(p.sleeping_style, 0);
        assert_eq!(
            p.quick_grapple_cooldown, 3,
            "GamepadEnableGrappleCooldown (`Player.cs:32984`)"
        );
        assert!((p.full_rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        // The spawn cell stayed untouched (the sleep half is not the spawn
        // half, `IsHoveringOverABottomSideOfABed`).
        assert_eq!(app.world.bed_spawn, None);
        // The same anchor re-click wakes.
        assert!(interact_tile(&mut app, 41, 58));
        assert!(!app.player.as_ref().unwrap().sleeping);
    }

    #[test]
    fn the_bed_sleep_refuses_beyond_96_px_but_consumes_the_click() {
        // The gate at `Player.cs:32981-32986`: an out-of-range click still
        // sets `flag2 = true` (`:32957`, consumed, no fall-through to the
        // place path) but neither `GamepadEnableGrappleCooldown` nor
        // `StartSleeping` runs.
        let mut app = bed_app();
        let p = app.player.as_mut().unwrap();
        // `IsWithinSnappngRangeToTile` (`Player.cs:17466-17473`) measures the
        // bed-cell anchor `(41*16+8, 58*16+8) = (664, 936)` against
        // `(Center.X, Bottom.Y-16) = (808, 944)`: sqrt(144^2 + 8^2) ≈ 144.2 px.
        p.x = 638.0 + 10.0 * 16.0;
        assert!(interact_tile(&mut app, 41, 58));
        let p = app.player.as_ref().unwrap();
        assert!(!p.sleeping);
        assert_eq!(
            p.quick_grapple_cooldown, 0,
            "the grapple cooldown stays inside the 96-px gate"
        );
    }

    #[test]
    fn the_spawn_scan_counts_the_candelabra_solid() {
        // DW-1.4 — `CheckSpawn`'s `tileSolid[379]` window (`Player.cs:55256-55262`,
        // the frame toggle `Main.cs:9754`/`:18033`/`:18079`): the candelabra
        // is solid for the whole check — one hovering inside the 3x3 box
        // above the spawn cell obstructs it (the generated `TILE_SOLID`
        // already carries that base state).
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = bed_app();
        // The spawn cell for the bottom-half click (40, 59): column
        // `39 + 2 = 41`, row `60`. The open-air room check fails on its own,
        // so the scan is isolated by its message.
        let mut chat = crate::chat::ChatMonitor::default();
        let _ = check_bed_spawn(&app.world, 41, 60, &mut chat);
        let open_air = chat.messages.last().unwrap().text.clone();
        // No side walls -> `HoleInWallIsTooBig` -> `Game.BedRoomHasHolesInWall`
        // (`Player.cs:55302`; en-US `"Your bedroom is missing a wall!"`).
        assert_eq!(open_air, "Your bedroom is missing a wall!");
        // The candelabra at (40, 57) — inside the scan box (40..=42,
        // 57..=59), above the bed's top row.
        let i = app.world.index(40, 57);
        app.world.tiles[i] = Tile {
            kind: 379,
            ..Default::default()
        };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        let mut chat = crate::chat::ChatMonitor::default();
        assert!(!check_bed_spawn(&app.world, 41, 60, &mut chat));
        // `Player.cs:55289` — `Language.GetTextValue("Game.BedObstructed")`
        // (en-US `"Your bed is obstructed."`, en-US.json:810).
        assert_eq!(chat.messages.last().unwrap().text, "Your bed is obstructed.");
        assert_ne!(open_air, "Your bed is obstructed.");
    }

    // ---- Phase 4 (DW-4.1/DW-4.3): the interaction hook ---------------------

    #[test]
    fn test_DW_4_1_interaction_events_map_results_to_cues_and_drops() {
        use edit::TileInteraction;
        // `None` = no interaction: the caller falls through to the place path
        // with no cue and no drops.
        assert!(interaction_events(TileInteraction::None).is_none());

        let (cue, events) = interaction_events(TileInteraction::DoorOpened {
            object_drops: vec![edit::ObjectDrop { prefix: None,
                style: 0, tile_kind: 10,
                x: 10,
                y: 18,
                ..Default::default()
            }],
        })
        .unwrap();
        assert_eq!(cue, Some("Door_Opened")); // PlaySound(8), WorldGen.cs:38143
        // GetDoorItem(0) = 25; the 16x16 door rect centre (10*16+8, 18*16+8)
        // — the g78 FIX-ONCE (`ObjectDrop::spawn_center_px`).
        assert_eq!(events, vec![(25, 168.0, 296.0)]);

        let (cue, events) = interaction_events(TileInteraction::DoorClosed {
            object_drops: vec![],
        })
        .unwrap();
        assert_eq!(cue, Some("Door_Closed")); // PlaySound(9), WorldGen.cs:32218
        assert!(events.is_empty());

        // The blocked path carries cleanup drops with no cue — `PlaySound`
        // sits behind every failure return in the C# bodies.
        let (cue, events) = interaction_events(TileInteraction::DoorBlocked {
            object_drops: vec![edit::ObjectDrop { prefix: None,
                style: 0, tile_kind: 14,
                x: 10,
                y: 17,
                ..Default::default()
            }],
        })
        .unwrap();
        assert_eq!(cue, None);
        // The cleanup table drop: the 32x32 rect centre (10*16+16, 17*16+16).
        assert_eq!(events, vec![(32, 176.0, 288.0)]);
    }

    // ---- W4-e28: the Crystal Ball / Ammo Box station buffs -----------------


    #[test]
    fn w4_e28_the_crystal_ball_grants_clairvoyance_and_plays_item4() {
        // `Player.cs:32895-32900`: the click on tile 125 grants buff 29 for
        // 108000 ticks (30 min) and plays `SoundID.Item4` at the PLAYER's
        // position. The click is consumed; the cell keeps its kind.
        let mut app = station_app(125);
        let played0 = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 19), "the click is consumed");
        let p = app.player.as_ref().unwrap();
        let slot = p.buffs.find_buff_index(29).expect("Clairvoyance granted");
        assert_eq!(p.buffs.buff_time[slot], 108000);
        // The arm's Item4 (`:32899`) PLUS the unconditional
        // `GetCraftingFilterForTile` tail (`:33597-33603`): the crystal ball is
        // a `TileUsedInRecipes` station (27 recipes require 125), so the panel
        // opens with `SoundEngine.PlaySound(10)` (`NewCraftingUI.cs:902`).
        assert_eq!(app.audio.played_count(), played0 + 2, "Item4 + Menu_Open");
        assert_eq!(
            app.craft_filter,
            Some(crate::craft::CraftingFilter::Station { tile: 125, style: 0 }),
            "the fall-through station tail"
        );
        assert_eq!(app.world.tile(10, 19).unwrap().kind, 125, "no world write");
    }

    /// K2-8 review: the crafting-station click is the modern panel's reversible
    /// open path (`NewCraftingUI.OpenCloseFilter`, `NewCraftingUI.cs:938-964`).
    /// Open → same station closes (returnToInventory) → same station reopens.
    #[test]
    fn the_crafting_station_click_reopens_the_closed_panel() {
        let mut app = station_app(17); // a workbench
        app.crafting_open = false;
        app.inventory_open = false;
        // Closed → `Open(filter)`: Visible=true, playerInventory=true.
        assert!(interact_tile(&mut app, 10, 19));
        assert!(app.crafting_open, "the station click opens the panel");
        assert!(app.inventory_open, "Open sets Main.playerInventory (`:891`)");
        assert_eq!(
            app.craft_filter,
            Some(crate::craft::CraftingFilter::Station { tile: 17, style: 0 })
        );
        // Same station → `Close(returnToInventory: true)`.
        assert!(interact_tile(&mut app, 10, 19));
        assert!(!app.crafting_open, "the second click closes it");
        assert!(app.inventory_open, "returnToInventory keeps the inventory");
        // Closed → the next click reopens (the toggle is reversible).
        assert!(interact_tile(&mut app, 10, 19));
        assert!(app.crafting_open, "the same station reopens it");
    }

    /// K2 review P3: `NewCraftingUI._openedWithoutFilter` (`:955-959`). When
    /// the state was entered with no filter (the pips toggle's `Open(null)`),
    /// a same-station click installs the filter and the next one CLEARS it
    /// (`SetFilter(null)` + sound 12) instead of closing the panel.
    #[test]
    fn the_crafting_filterless_open_cycles_the_station_filter() {
        let mut app = station_app(17); // a workbench
        app.crafting_open = true;
        app.inventory_open = true;
        app.craft_opened_without_filter = true;
        let played0 = app.audio.played_count();
        // `_filter == null` → `SetFilter(filter)` + 12 (`:944-953`).
        assert!(interact_tile(&mut app, 10, 19));
        assert!(app.crafting_open, "the first click keeps it open");
        assert_eq!(
            app.craft_filter,
            Some(crate::craft::CraftingFilter::Station { tile: 17, style: 0 })
        );
        assert_eq!(app.audio.played_count(), played0 + 1, "sound 12");
        // `_openedWithoutFilter` → `SetFilter(null)` + 12 (`:955-959`).
        assert!(interact_tile(&mut app, 10, 19));
        assert!(app.crafting_open, "it does not close in this state");
        assert_eq!(app.craft_filter, None, "the filter cleared");
        assert_eq!(app.audio.played_count(), played0 + 2, "sound 12 again");
    }

    /// c2773 — `Player.cs:33597-33603`: the `TileInteractionsUse` tail only
    /// acts when `GetCraftingFilterForTile` returns a non-null filter (`if
    /// (craftingFilterForTile != null) { flag2 = true; ... }`). A plain tile
    /// (null filter) leaves the open panel/filter alone and the click is not
    /// consumed (the place path still runs).
    #[test]
    fn c2773_a_plain_tile_leaves_the_crafting_filter_alone() {
        let mut app = station_app(1); // stone: GetCraftingFilterForTile -> null
        app.crafting_open = true;
        app.inventory_open = true;
        app.craft_opened_without_filter = false;
        app.craft_filter = Some(crate::craft::CraftingFilter::Station { tile: 17, style: 0 });
        let played0 = app.audio.played_count();
        assert!(
            !interact_tile(&mut app, 10, 19),
            "the null filter leaves the click unconsumed"
        );
        assert_eq!(
            app.craft_filter,
            Some(crate::craft::CraftingFilter::Station { tile: 17, style: 0 }),
            "the existing filter survives the null tail"
        );
        assert!(app.crafting_open, "the panel stays open");
        assert_eq!(app.audio.played_count(), played0, "no cue");
    }

    #[test]
    fn w4_e28_the_ammo_box_grants_buff_93_and_plays_item149() {
        // `Player.cs:32931-32936`: tile 287 grants buff 93 for 108000 ticks
        // and plays `SoundID.Item149`. The buff's effect arm
        // (`:10153-10155`) sets `ammoBox` — the 1/5 not-consume roll's flag.
        let mut app = station_app(287);
        let played0 = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 19));
        let p = app.player.as_ref().unwrap();
        let slot = p.buffs.find_buff_index(93).expect("Ammo Box granted");
        assert_eq!(p.buffs.buff_time[slot], 108000);
        assert_eq!(app.audio.played_count(), played0 + 1);
        // The effect lands through the sim's buff-flag seam
        // (`grant_ammo_mastery`, the `:10155` arm — the buff loop's flag
        // the 1/5 not-consume roll reads).
        let mut p = app.player.take().unwrap();
        crate::world_sim::player::grant_ammo_mastery(
            &mut p,
            &app.equip.armor,
            &app.equip.misc_equips,
        );
        assert!(p.ammo_box, "the 1/5 not-consume flag");
        app.player = Some(p);
    }

    #[test]
    fn w4_e28_the_station_grants_draw_no_rng() {
        // The C# arms call `AddBuff` then the `SoundID.Item4` style façade
        // (`Player.cs:32898-32899`): the `GetRandomPitch` NextFloat rides
        // the audio-only stream, case 2's ONE `Next(-6, 7) * 0.01` pitch
        // draw rides `UpdatePlayers` (`LegacySoundPlayer.cs:632`) per
        // audible click. The global stream never moves.
        let mut app = station_app(125);
        let mut mirror = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        let _ = mirror.next_range(-6, 7); // click 1's case-2 pitch
        let global0 = app.rngs.global().clone();
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            mirror,
            "the one case-2 pitch draw, nothing else"
        );
        assert_eq!(*app.rngs.global(), global0, "global untouched");
        // The re-click refreshes the time in place (`Player.cs:5397-5421`)
        // and draws its own pitch roll.
        let _ = mirror.next_range(-6, 7); // click 2's case-2 pitch
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            mirror
        );
        let p = app.player.as_ref().unwrap();
        let slot = p.buffs.find_buff_index(29).unwrap();
        assert_eq!(p.buffs.buff_time[slot], 108000, "refreshed, not stacked");
    }

    // ---- W4-f34: the five neighbour station buffs -------------------------

    #[test]
    fn w4_f34_the_cake_war_table_and_dead_cells_station_grant_their_buffs() {
        // `Player.cs:32901-32918`: tile 621 grants buff 192 (Sugar Rush) for
        // 7200 ticks + Item2; tile 464 grants 348 (War Table) for 108000 +
        // Item4; tile 699 grants 366 for 108000 + Item179. Each consumes the
        // click, plays its Item cue at the player position and writes no world.
        // 699 is ALSO a `TileUsedInRecipes` station (through `TileCountsAs`
        // 699→13), so `:33597-33603` adds the panel's `PlaySound(10)`.
        for (kind, buff, time) in [(621u16, 192, 7_200), (464, 348, 108_000), (699, 366, 108_000)]
        {
            let mut app = station_app(kind);
            let played0 = app.audio.played_count();
            assert!(interact_tile(&mut app, 10, 19), "tile {kind} consumed");
            let p = app.player.as_ref().unwrap();
            let slot = p.buffs.find_buff_index(buff).expect("the grant");
            assert_eq!(p.buffs.buff_time[slot], time, "tile {kind}'s duration");
            let cues = if kind == 699 { 2 } else { 1 };
            assert_eq!(
                app.audio.played_count(),
                played0 + cues,
                "tile {kind}'s Item cue + the 699 station tail"
            );
            assert_eq!(app.world.tile(10, 19).unwrap().kind, kind, "no world write");
        }
    }

    #[test]
    fn w4_f34_the_sharpening_and_bewitching_tables_grant_their_buffs() {
        // `Player.cs:32919-32930`: tile 377 grants buff 159 (Sharpened) for
        // 108000 ticks + Item37 (the case-2 ×0.5 volume rides the arm);
        // tile 354 grants 150 (Bewitched) for 108000 + Item4.
        for (kind, buff) in [(377u16, 159), (354u16, 150)] {
            let mut app = station_app(kind);
            let played0 = app.audio.played_count();
            assert!(interact_tile(&mut app, 10, 19), "tile {kind} consumed");
            let p = app.player.as_ref().unwrap();
            let slot = p.buffs.find_buff_index(buff).expect("the grant");
            assert_eq!(p.buffs.buff_time[slot], 108000);
            assert_eq!(app.audio.played_count(), played0 + 1, "one cue");
        }
    }

    #[test]
    fn w4_f34_the_neighbour_grants_draw_one_pitch_roll_and_refresh_not_stack() {
        // The C# arms call `AddBuff` + the `SoundID.ItemNN` style façade
        // (`Player.cs:32931-32936`, `LegacySoundPlayer.cs:632`): one case-2
        // `Next(-6, 7)` pitch roll per audible click on `UpdatePlayers`.
        // The re-click refreshes in place (`AddBuff_TryUpdatingExistingBuffTime`,
        // `Player.cs:5397-5421`), never stacks; the cake's 7200 stays 7200.
        for (kind, buff, time) in [(621u16, 192, 7_200), (699u16, 366, 108_000)] {
            let mut app = station_app(kind);
            let mut mirror = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
            let _ = mirror.next_range(-6, 7); // click 1
            let global0 = app.rngs.global().clone();
            assert!(interact_tile(&mut app, 10, 19));
            let _ = mirror.next_range(-6, 7); // the re-click's own roll
            assert!(interact_tile(&mut app, 10, 19), "the re-click");
            assert_eq!(
                *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                mirror,
                "tile {kind}: one case-2 pitch draw per click"
            );
            assert_eq!(*app.rngs.global(), global0, "tile {kind}: global untouched");
            let p = app.player.as_ref().unwrap();
            let slot = p.buffs.find_buff_index(buff).unwrap();
            assert_eq!(p.buffs.buff_time[slot], time, "refreshed, not stacked");
        }
    }

    #[test]
    fn dw_2_1_interaction_events_map_dial_results_to_cue() {
        use edit::TileInteraction;
        // The fired dial plays `SoundID.Item4` and spawns no drops — the
        // dial arms kill no tiles (`Player.cs:32943`/:32952).
        let (cue, events) =
            interaction_events(TileInteraction::DialStarted { sundial: true }).unwrap();
        assert_eq!(cue, Some("Item_4"));
        assert!(events.is_empty());
        let (cue, events) =
            interaction_events(TileInteraction::DialStarted { sundial: false }).unwrap();
        assert_eq!(cue, Some("Item_4"));
        assert!(events.is_empty());
        // The refused gate stays consumed-but-silent (`flag2 = true`,
        // `Player.cs:32939`/`:32948`; no `PlaySound` behind the `:32940`/:32949`
        // gate).
        let (cue, events) = interaction_events(TileInteraction::DialRefused).unwrap();
        assert_eq!(cue, None);
        assert!(events.is_empty());
    }

    #[test]
    fn test_DW_4_3_cell_blocked_by_entity() {
        // The entity half of `Collision.EmptyTile(ignoreTiles: true)`
        // (`Collision.cs:1361-1383`): `Rectangle.Intersects` against the
        // player (`active && !dead && !ghost`) and active NPCs, with the
        // int-truncated `(int)position` box.
        let w = object_world();
        let mut player = Player::spawn(&w);
        player.x = 160.0;
        player.y = 304.0; // the 20x42 hitbox covers cell (10, 19)
        assert!(cell_blocked_by_entity(Some(&player), &[], 10, 19));
        assert!(!cell_blocked_by_entity(Some(&player), &[], 15, 19));
        assert!(!cell_blocked_by_entity(None, &[], 10, 19));

        // `Collision.cs:1370`: dead and ghost players are skipped.
        player.dead = true;
        assert!(
            !cell_blocked_by_entity(Some(&player), &[], 10, 19),
            "the dead player box is skipped"
        );
        player.dead = false;
        player.ghost = true;
        assert!(
            !cell_blocked_by_entity(Some(&player), &[], 10, 19),
            "the ghost player box is skipped"
        );
        player.ghost = false;
        // `(int)position.X` truncation (`:1370`): x 140.5 -> 140, so the
        // [140, 160) box only TOUCHES the cell [160, 176) edge -> free.
        player.x = 140.5;
        assert!(
            !cell_blocked_by_entity(Some(&player), &[], 10, 19),
            "touching edge is free after the int cast"
        );
        player.x = 160.0;
        assert!(cell_blocked_by_entity(Some(&player), &[], 10, 19));

        // A slime spawned on the surface covers the cells its 30x24 body
        // intersects.
        let slime = Npc::spawn_slime(&w, 20).unwrap();
        assert!(cell_blocked_by_entity(
            None,
            std::slice::from_ref(&slime),
            20,
            19
        ));
        assert!(!cell_blocked_by_entity(
            None,
            std::slice::from_ref(&slime),
            5,
            19
        ));

        // `Collision.cs:1377`: `npc.active` — the port's `hp > 0` on the
        // retained roster; a dead entry no longer blocks the cell.
        let mut dead_slime = Npc::spawn_slime(&w, 20).unwrap();
        dead_slime.hp = 0;
        assert!(
            !cell_blocked_by_entity(None, std::slice::from_ref(&dead_slime), 20, 19),
            "the hp <= 0 NPC is skipped"
        );

        // The NPC box is int-truncated too: right edge lands on 320 -> the
        // [320, 350) box only touches the cell [320, 336) edge.
        let mut edge = Npc::spawn_slime(&w, 20).unwrap();
        let (sw, _) = edge.size();
        edge.x = (20 * 16 - sw as i32) as f32 + 0.5;
        edge.y = 304.0;
        assert!(
            !cell_blocked_by_entity(None, std::slice::from_ref(&edge), 20, 19),
            "touching NPC edge is free after the int cast"
        );
    }

    /// The switch family (`Player.cs:32473-32477`): using a lever (132), a
    /// switch (136) or a timer (144) trips the wiring.
    #[test]
    fn using_a_switch_trips_the_wiring() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 136; // the switch tile
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        assert!(interact_tile(&mut app, 10, 19), "the click is consumed");
        // `Wiring.HitSwitch`'s switch arm (`:279-288`) flips the tile's
        // frame between 0 and 18.
        assert_eq!(app.world.tile_frame_y(10, 19), 18, "the switch flipped");
    }

    /// The lever (132) and the timer (144) take the same arm.
    #[test]
    fn the_lever_and_the_timer_take_the_same_arm() {
        for kind in [132u16, 144] {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = object_world();
            let i = app.world.index(10, 19);
            app.world.tiles[i].kind = kind;
            app.world.tiles[i].flags |= FLAG_ACTIVE;
            assert!(interact_tile(&mut app, 10, 19), "kind {kind}");
        }
    }

    // ---- M3-STORE-1: the bank open toggle + the void-vault pickup -------

    #[test]
    fn test_store_1_the_piggy_right_click_toggles_the_bank() {
        // `Player.cs:33122-33138` + the shared open block (:33230-33252, the
        // M3-CHEST-INT unify routes it through `chest::toggle_open`): the
        // right-click opens chest -2 (the piggy), the re-click closes to -1;
        // the inventory opens with the bank (`OpenChest`'s
        // `Main.playerInventory = true`, `:33517`) and STAYS open on the
        // chest close — the C# close arm never touches `playerInventory`
        // (the world-chest panel's close behaves the same; the STORE-1
        // pair-close deviation is gone). The furniture interact tests
        // drive `interact_tile` directly (the route's press edge is latched
        // at `update_editing`'s head).
        let mut w = object_world();
        // The piggy rides ON a table: the table row at 20, the piggy at 19.
        set_tile(&mut w, 10, 20, 14);
        set_tile(&mut w, 11, 20, 14);
        set_tile(&mut w, 12, 20, 14);
        set_tile(&mut w, 10, 19, 29);
        set_tile(&mut w, 11, 19, 29);
        w.frame_important[29] = true;
        if let Some(t) = w.tile_mut(10, 19) {
            t.frame_x = 0;
        }
        if let Some(t) = w.tile_mut(11, 19) {
            t.frame_x = 18;
        }
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        // The first click opens chest -2.
        assert!(interact_tile(&mut app, 10, 19));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.chest, -2, "the piggy opens chest -2");
        assert!(app.inventory_open, "the bank opens the inventory");
        assert_eq!(
            (p.chest_x, p.chest_y),
            (10, 19),
            "OpenChest sets the origin for the banks too (:33524-33525)"
        );
        // The re-click closes; the inventory stays open (C# 1:1).
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "the re-click closes"
        );
        assert!(app.inventory_open, "the close keeps the inventory open");
        assert_eq!(
            (
                app.player.as_ref().unwrap().chest_x,
                app.player.as_ref().unwrap().chest_y
            ),
            (10, 19),
            "the close keeps chestX/Y (:33236)"
        );
    }

    /// A container tile with its sheet frame set (the 2×2 chest shape's
    /// corners — `chest.rs`'s `place_chest` test fixture).
    fn set_container_tile(w: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].frame_x = fx;
        w.tiles[i].frame_y = fy;
    }

    /// The world-position of tile `(x, y)`'s centre (the
    /// `chest::try_open_chest_at_cursor` route's `(px / TILE_PX).floor()`).
    fn world_click(x: i32, y: i32) -> Vec2 {
        Vec2::new(x as f32 * TILE_PX + 8.0, y as f32 * TILE_PX + 8.0)
    }

    /// DW-1.1 — opening a bank closes an open world chest (`Player.chest`,
    /// `Player.cs:2876`, the M3-CHEST-INT unify): the world chest opened by
    /// the right-click route (`chest::try_open_chest_at_cursor`, store index
    /// 0) is replaced when the bank tile's click runs the shared open block
    /// — the cross-close is free with one field and one open path.
    #[test]
    fn test_DW_1_1_opening_a_bank_closes_the_world_chest() {
        let mut w = object_world();
        // A world chest 2×2 at (30, 15) — the frame corners 0/18.
        set_container_tile(&mut w, 30, 15, 21, 0, 0);
        set_container_tile(&mut w, 31, 15, 21, 18, 0);
        set_container_tile(&mut w, 30, 16, 21, 0, 18);
        set_container_tile(&mut w, 31, 16, 21, 18, 18);
        // The piggy on its table row (the store-1 fixture shape).
        set_tile(&mut w, 10, 20, 14);
        set_tile(&mut w, 11, 20, 14);
        set_tile(&mut w, 12, 20, 14);
        set_container_tile(&mut w, 10, 19, 29, 0, 0);
        set_container_tile(&mut w, 11, 19, 29, 18, 0);
        w.frame_important[29] = true;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        // F029 — `LookForTileInteractions` gates the chest arm on
        // `IsInTileInteractionRange(Simple)` (`Player.cs:32257-32265`; the
        // chest.rs `try_open_chest_at_cursor` reach gate). The spawned player
        // sits at the world spawn, out of reach of the chest at (30, 15) —
        // stand on the clicked tile (the chest.rs `stand_at` fixture).
        {
            let p = app.player.as_mut().unwrap();
            p.x = 30.0 * TILE_PX;
            p.y = 15.0 * TILE_PX;
        }

        // The world chest opens (store index 0 — the placement-time entry:
        // `Chest.AfterPlacement_Hook` → `Chest.CreateChest`; the right-click
        // path only looks it up, `Player.cs:33541-33548`, c4679/c4680).
        crate::chest::create_chest(&mut app.world_chests, 30, 15);
        assert!(crate::chest::try_open_chest_at_cursor(
            &mut app,
            world_click(30, 15)
        ));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.chest, 0, "the world chest is open");
        assert_eq!((p.chest_x, p.chest_y), (30, 15));

        // The piggy's click runs the shared block through the bank arm: the
        // world chest is replaced by the bank — one field, no second open
        // container.
        assert!(interact_tile(&mut app, 10, 19));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.chest, -2, "the bank replaced the world chest");
        assert_eq!((p.chest_x, p.chest_y), (10, 19), "the origin moved too");
        assert!(app.inventory_open, "the bank opened with the inventory");
    }

    /// DW-1.1 — the reverse: opening a world chest closes an open bank.
    #[test]
    fn test_DW_1_1_opening_a_world_chest_closes_the_bank() {
        let mut w = object_world();
        set_container_tile(&mut w, 30, 15, 21, 0, 0);
        set_container_tile(&mut w, 31, 15, 21, 18, 0);
        set_container_tile(&mut w, 30, 16, 21, 0, 18);
        set_container_tile(&mut w, 31, 16, 21, 18, 18);
        set_tile(&mut w, 10, 20, 14);
        set_tile(&mut w, 11, 20, 14);
        set_tile(&mut w, 12, 20, 14);
        set_container_tile(&mut w, 10, 19, 29, 0, 0);
        set_container_tile(&mut w, 11, 19, 29, 18, 0);
        w.frame_important[29] = true;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        // F029 — stand within `IsInTileInteractionRange(Simple)`
        // (`Player.cs:32257-32265`) of the world chest before the
        // `try_open_chest_at_cursor` reach gate (see the bank→chest test).
        {
            let p = app.player.as_mut().unwrap();
            p.x = 30.0 * TILE_PX;
            p.y = 15.0 * TILE_PX;
        }

        // The chest's placement-time store entry (`Chest.AfterPlacement_Hook`
        // → `Chest.CreateChest`; the right-click path only looks it up,
        // `Player.cs:33541-33548`).
        crate::chest::create_chest(&mut app.world_chests, 30, 15);
        // The bank opens first.
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(app.player.as_ref().unwrap().chest, -2);
        // The world chest's right-column click: the origin decodes to
        // (30, 15), the bank closes (the shared block's `num76 != chest`
        // switch arm).
        assert!(crate::chest::try_open_chest_at_cursor(
            &mut app,
            world_click(31, 15)
        ));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.chest, 0, "the world chest replaced the bank");
        assert_eq!((p.chest_x, p.chest_y), (30, 15));
    }

    /// DW-1.3 — the bank open/close/re-click path goes through
    /// `chest::toggle_open` (`Player.cs:33230-33252`, the shared block): the
    /// fresh open sets `chest`/`chestX`/`chestY` — the C# origin decode lands
    /// on the piggy's left column even when the RIGHT tile is clicked
    /// (`Player.cs:33060-33079`) — and the inventory opens with it; the
    /// re-click closes (the inventory stays open — the C# close arm never
    /// touches `playerInventory`); a second bank's click switches (the
    /// sound-12 arm). The sound ids themselves are pinned by
    /// `chest::tests::test_DW_1_3_toggle_open_returns_the_shared_block_sound_ids`
    /// (`toggle_open`'s return contract; this arm plays them through
    /// `play_menu_sound`).
    #[test]
    fn test_DW_1_3_bank_clicks_route_through_toggle_open() {
        let mut w = object_world();
        // The piggy on its table row.
        set_tile(&mut w, 10, 20, 14);
        set_tile(&mut w, 11, 20, 14);
        set_tile(&mut w, 12, 20, 14);
        set_container_tile(&mut w, 10, 19, 29, 0, 0);
        set_container_tile(&mut w, 11, 19, 29, 18, 0);
        w.frame_important[29] = true;
        // A safe (97) 2×2 elsewhere — the switch target.
        set_container_tile(&mut w, 20, 17, 97, 0, 0);
        set_container_tile(&mut w, 21, 17, 97, 18, 0);
        set_container_tile(&mut w, 20, 18, 97, 0, 18);
        set_container_tile(&mut w, 21, 18, 97, 18, 18);
        w.frame_important[97] = true;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));

        // The RIGHT piggy tile's click: the origin decodes to (10, 19).
        assert!(interact_tile(&mut app, 11, 19));
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.chest, -2, "the piggy opens chest -2");
        assert_eq!(
            (p.chest_x, p.chest_y),
            (10, 19),
            "the C# origin decode (:33060-33079)"
        );
        assert!(
            app.inventory_open,
            "OpenChest's playerInventory = true (:33517)"
        );
        // The re-click closes; the inventory stays open.
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -1,
            "the re-click closes"
        );
        assert!(app.inventory_open, "the close keeps the inventory open");
        // A fresh piggy open, then the safe's click switches.
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(app.player.as_ref().unwrap().chest, -2);
        assert!(interact_tile(&mut app, 20, 17));
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            -3,
            "the switch opens the safe"
        );
    }

    /// W4-f41 — the party monolith's right-click (`Player.cs:32579-32585`):
    /// the click is consumed, the mech cue plays (`PlaySound(28)`), and
    /// `BirthdayParty.ToggleManualParty` flips the manual party — the
    /// up-edge credits THROW_A_PARTY (25), the down-edge credits nothing
    /// (`BirthdayParty.cs:202-217` + `:167-173`, the wiring drain's body).
    #[test]
    fn w4_f41_the_party_monolith_click_toggles_the_party() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 455;
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        let cues0 = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 19), "the click is consumed");
        assert!(app.world_events.manual_party, "the toggle raised the party");
        assert!(
            app.audio.played_count() > cues0,
            "the mech cue played (:32582)"
        );
        // The up-edge credit (the wiring lane's progression probe shape).
        assert!(
            app.achievements
                .list
                .iter()
                .flat_map(|a| a.conditions.iter())
                .any(|c| c.name == "PROGRESSION_EVENT_25" && c.completed),
            "a party coming up credits THROW_A_PARTY"
        );
        // The mirror: a party already up, the re-click takes it down and
        // the achievement stays as it was (no second credit row needed —
        // the down edge runs no `CheckForAchievement` credit).
        assert!(interact_tile(&mut app, 10, 19));
        assert!(!app.world_events.manual_party, "the toggle lowered it");
        // A genuine party up: the manual toggle still flips the manual
        // flag, but `PartyIsUp` never falls, so no state edge fires.
        app.world_events.genuine_party = true;
        assert!(interact_tile(&mut app, 10, 19));
        assert!(app.world_events.manual_party);
        assert!(crate::world_events::party_is_up(&app.world_events));
    }

    // ---- W4-e28 + W4-f34: the station-buff app arms ------------------------


    #[test]
    fn w4_e28_the_ammo_box_grants_buff_93_and_plays_item149_union_b() {
        // `Player.cs:32931-32936`: tile 287 grants buff 93 for 108000 ticks
        // and plays `SoundID.Item149`. The buff's effect arm
        // (`:10153-10155`) sets `ammoBox` — the 1/5 not-consume roll's flag.
        let mut app = station_app(287);
        let played0 = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 19));
        let p = app.player.as_ref().unwrap();
        let slot = p.buffs.find_buff_index(93).expect("Ammo Box granted");
        assert_eq!(p.buffs.buff_time[slot], 108000);
        assert_eq!(app.audio.played_count(), played0 + 1);
    }

    #[test]
    fn w4_e28_the_station_grants_draw_no_rng_union_b() {
        // The C# station arms end with the `SoundID.Item4` style façade
        // (`Player.cs:32898-32899`): ONE case-2 `Next(-6, 7)` pitch roll per
        // audible click on `UpdatePlayers` (`LegacySoundPlayer.cs:632`); the
        // global stream never moves.
        let mut app = station_app(125);
        let mut mirror = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        let _ = mirror.next_range(-6, 7); // click 1
        let global0 = app.rngs.global().clone();
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            mirror,
            "the one case-2 pitch draw"
        );
        assert_eq!(*app.rngs.global(), global0, "global untouched");
        // The re-click refreshes the time in place (`Player.cs:5397-5421`)
        // and draws its own pitch roll.
        let _ = mirror.next_range(-6, 7); // click 2
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            mirror
        );
        let p = app.player.as_ref().unwrap();
        let slot = p.buffs.find_buff_index(29).unwrap();
        assert_eq!(p.buffs.buff_time[slot], 108000, "refreshed, not stacked");
    }



    /// W4-f34's neighbour witness, RE-DERIVED for the pitched-cue follow-up:
    /// every station's faithful case-2 play draws ONE pitch roll per audible
    /// click (`LegacySoundPlayer.cs:632`), the re-click refreshes in place
    /// (never stacks) while drawing again.
    #[test]
    fn w4_f34_the_neighbour_grants_draw_no_rng_and_refresh_not_stack_union_b() {
        for (kind, buff, time) in [(699u16, 366, 108_000), (464, 348, 108_000)] {
            let mut app = station_app(kind);
            let mut mirror = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
            let _ = mirror.next_range(-6, 7); // click 1
            let global0 = app.rngs.global().clone();
            assert!(interact_tile(&mut app, 10, 19));
            let _ = mirror.next_range(-6, 7); // the re-click's own roll
            assert!(interact_tile(&mut app, 10, 19), "the re-click");
            assert_eq!(
                *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                mirror,
                "tile {kind}: one case-2 pitch draw per click"
            );
            assert_eq!(*app.rngs.global(), global0, "tile {kind}: global untouched");
            let p = app.player.as_ref().unwrap();
            let slot = p.buffs.find_buff_index(buff).unwrap();
            assert_eq!(p.buffs.buff_time[slot], time, "refreshed, not stacked");
        }
    }

    /// W4-f41 final sweep (research/70 §1f follow-up): the cake's faithful
    /// pitched case-2 play — ONE `Next(-6, 7) * 0.01` draw on the
    /// `UpdatePlayers` stream per audible click (`LegacySoundPlayer.cs:632`
    /// via `play_npc_item_cue(2, …)`), the global stream untouched, and the
    /// re-click refreshes 7200 in place (never stacks) while drawing again.
    #[test]
    fn w4_f41_the_cake_click_draws_the_pitched_case2_roll() {
        let mut app = station_app(621);
        let mut witness = app
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .clone();
        let _ = witness.next_range(-6, 7); // the ONE case-2 pitch draw
        let global0 = app.rngs.global().clone();
        let played0 = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            witness,
            "exactly one UpdatePlayers draw — the pitched case-2 roll"
        );
        assert_eq!(*app.rngs.global(), global0, "global untouched");
        assert_eq!(app.audio.played_count(), played0 + 1, "the Item_2 cue");
        // The re-click refreshes in place (`Player.cs:5397-5421`) and draws
        // the pitch roll again — the faithful path is not draw-free.
        let _ = witness.next_range(-6, 7);
        assert!(interact_tile(&mut app, 10, 19), "the re-click");
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            witness
        );
        let p = app.player.as_ref().unwrap();
        let slot = p.buffs.find_buff_index(192).unwrap();
        assert_eq!(p.buffs.buff_time[slot], 7_200, "refreshed, not stacked");
    }

    #[test]
    fn the_golem_altar_consumes_a_cell_and_summons() {
        // `TileInteractionsUse`'s altar arm (`Player.cs:33072-33104`) +
        // `NPC.SpawnOnPlayer`'s case-245 column scan (`NPC.cs:81451-81513`):
        // the Power Cell 1293 in the inventory with hardmode and Plantera
        // down pays one cell and puts the Golem at the altar column's
        // `(up + up + down) / 3`; a missing gate refuses free.
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = tr_core::World::new("t".into(), 64, 200);
        for x in 0..64 {
            for y in 120..200 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        // The altar's origin cell (237, frame 18/0) with a ceiling 10
        // above and a floor 6 below for the solid scans.
        for &(ax, ay, kind, fx, fy) in &[
            (30, 30, 237u16, 18i16, 0i16),
            (30, 20, 1, 0, 0),
            (30, 36, 1, 0, 0),
        ] {
            let i = w.index(ax, ay);
            w.tiles[i] = tr_core::Tile {
                kind,
                frame_x: fx,
                frame_y: fy,
                ..Default::default()
            };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        w.compute_column_surface();
        app.world = w;
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 30.0 * 16.0;
        player.y = 30.0 * 16.0;
        app.player = Some(player);
        app.world.hard_mode = true;
        app.world.downed_plant_boss = true;
        // No cell: the click is consumed but nothing spawns.
        assert!(
            interact_tile(&mut app, 30, 30),
            "the altar consumes the click"
        );
        assert!(
            app.npcs.iter().all(|n| n.kind != NpcKind::Golem),
            "the missing cell refuses"
        );
        // The cell: one paid, the Golem at the (20 + 20 + 36)/3 row.
        app.inventory[app.selected] = ItemSlot {
            kind: 1293,
            name: "Lihzahrd Power Cell".into(),
            count: 2,
            prefix: 0,
        };
        assert!(interact_tile(&mut app, 30, 30));
        assert_eq!(app.inventory[app.selected].count, 1, "one cell paid");
        let golem = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::Golem)
            .expect("the Golem spawns");
        // W4-g43 doc-sweep: NewNPC's BOTTOM-centre anchor (`NPC.cs:80770`) —
        // the body's top-left is (X - 140/2, Y - 140): the altar column's
        // centre 488 minus 70, the (20+20+36)/3 row's 400 minus 140.
        assert_eq!(golem.x, 30.0 * 16.0 + 8.0 - 70.0, "the altar column, bottom-centre");
        assert_eq!(golem.y, 25.0 * 16.0 - 140.0, "the (20+20+36)/3 row, bottom-centre");
        assert_eq!(golem.target, 0, "the summon targets the player (:80528)");
        // A living Golem refuses the re-summon (the `!NPC.AnyNPCs(245)` gate,
        // `Player.cs:33076`).
        interact_tile(&mut app, 30, 30);
        assert_eq!(app.inventory[app.selected].count, 1, "the living-boss gate");
        // The Golem dies (the roster's retain-remove at the death tick,
        // `npc_ai_town`/`npcs.rs`) while hardmode and Plantera stay down: the
        // AnyNPCs(245) release alone frees the altar and a second spawn pays.
        app.npcs.retain(|n| n.kind != NpcKind::Golem);
        app.inventory[app.selected].count = 2;
        interact_tile(&mut app, 30, 30);
        assert_eq!(
            app.inventory[app.selected].count, 1,
            "the dead-Golem release pays one cell"
        );
        assert!(
            app.npcs.iter().any(|n| n.kind == NpcKind::Golem && n.hp > 0),
            "a second Golem spawns once the first is gone"
        );
        // Separately, with no Golem alive, hardmode off refuses free
        // (`Player.cs:33076`'s `Main.hardMode`).
        app.npcs.retain(|n| n.kind != NpcKind::Golem);
        app.world.hard_mode = false;
        app.inventory[app.selected].count = 2;
        interact_tile(&mut app, 30, 30);
        assert_eq!(
            app.inventory[app.selected].count, 2,
            "the hardmode gate refuses free"
        );
        assert!(
            app.npcs.iter().all(|n| n.kind != NpcKind::Golem),
            "the hardmode gate spawns nothing"
        );
    }

    /// W4-e10 — the buff-station family (`Player.cs:32895-32936`): each of the
    /// seven right-click buff tiles grants its buff for the fixed duration,
    /// THEN plays its `SoundID.ItemNN` style at the player's TOP-LEFT — ONE
    /// case-2 `Next(-6, 7)` pitch draw on `UpdatePlayers` after the gate (the
    /// façade's `GetRandomPitch` NextFloat is audio-only). The buff→style pair
    /// is the C# chain's own; the click is consumed whether or not the player
    /// is present (`flag2 = true`).
    #[test]
    fn w4_e10_the_buff_stations_grant_and_play_one_case2_draw_each() {
        // (tile kind, buff id, buff duration, style name) — the C# chain order.
        let stations: [(u16, i32, i32, &str); 7] = [
            (125, 29, 108000, "Item4"),    // Crystal Ball — Clairvoyance
            (621, 192, 7200, "Item2"),     // Slice of Cake — Sugar Rush
            (464, 348, 108000, "Item4"),   // War Table
            (699, 366, 108000, "Item179"), // Dead Cells Potion Station
            (377, 159, 108000, "Item37"),  // Sharpening Station
            (354, 150, 108000, "Item4"),   // Bewitching Table
            (287, 93, 108000, "Item149"),  // Ammo Box
        ];
        for (kind, buff, time, _style) in stations {
            let mut w = object_world();
            set_tile(&mut w, 10, 19, kind);
            let mut app = flow_app(None, vec![], vec![]);
            app.world = w;
            let mut player = Player::spawn(&app.world);
            player.x = 9.0 * TILE_PX;
            player.y = 17.0 * TILE_PX;
            app.player = Some(player);
            app.audio.set_listener(crate::sound::Listener {
                camera_center: (9.0 * TILE_PX, 17.0 * TILE_PX),
                sound_volume: 1.0,
                ambient_volume: 1.0,
                quiet_ambient_sounds: false,
                game_menu: false,
                generating_or_loading: false,
                server: false,
            });
            let mut mirror = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
            let _ = mirror.next_range(-6, 7); // the one case-2 pitch draw
            let before = app.audio.played_count();
            assert!(interact_tile(&mut app, 10, 19), "tile {kind} fires");
            // `Player.cs:32895-32936` is ONE if/else-if chain followed by the
            // UNCONDITIONAL `GetCraftingFilterForTile` tail (`:33597-33603`),
            // so a buff station that is also a recipe station (`TileUsedInRecipes`
            // — of these seven only 125 and 699, the latter through the
            // `TileCountsAs` 699→13 link) plays the Item chime AND the
            // panel's `SoundEngine.PlaySound(10)` (`NewCraftingUI.cs:902`).
            let recipe_station = matches!(kind, 125 | 699);
            let cues = if recipe_station { 2 } else { 1 };
            assert_eq!(
                app.audio.played_count(),
                before + cues,
                "tile {kind}'s chime + the crafting-station tail"
            );
            assert_eq!(
                *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                mirror,
                "tile {kind}: the one case-2 pitch draw, nothing else"
            );
            assert_eq!(
                app.craft_filter,
                recipe_station.then_some(crate::craft::CraftingFilter::Station { tile: kind, style: 0 }),
                "tile {kind}: the fall-through station filter (`:33597-33603`)"
            );
            let p = app.player.as_ref().unwrap();
            let slot = p.buffs.find_buff_index(buff).expect("the buff granted");
            assert_eq!(p.buffs.buff_time[slot], time, "tile {kind}'s duration");
        }
        // 699 also counts as a Bone Welder (`TileCountsAs` 699→13), so once
        // the buff arm consumes the click the chain STILL falls through to the
        // unconditional `GetCraftingFilterForTile` tail (`Player.cs:33597-33603`
        // — `AdjTiles()` + `InteractWithCraftingStation`) and opens the station
        // filter. The grant and the filter are both live.
        let mut w = object_world();
        set_tile(&mut w, 10, 19, 699);
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        assert!(interact_tile(&mut app, 10, 19));
        assert_eq!(
            app.craft_filter,
            Some(crate::craft::CraftingFilter::Station { tile: 699, style: 0 }),
            "the unconditional station tail runs after the buff arm"
        );
        assert!(app.crafting_open, "the station tail opened the panel");
        // The silent twin: volume 0 refuses BOTH cues, but the buff still lands
        // (the C# `AddBuff` runs before the play, `:32898` < `:32899`).
        let mut w = object_world();
        set_tile(&mut w, 10, 19, 125);
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 0.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        let rng_before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        let before = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 19));
        // `LegacySoundPlayer.cs:369-372`: `Main.soundVolume == 0f && (type < 30
        // || type > 35)` returns null BEFORE the position walk, so both the
        // positioned `SoundID.Item4` (type 2, `:32899`) and the 2D
        // `SoundEngine.PlaySound(10)` (type 10, `NewCraftingUI.cs:902`) are
        // refused: zero audible cues and no play counted (the played seam
        // increments only after the gate); the buff and the RNG stream are the
        // observables.
        assert_eq!(
            app.audio.played_count(),
            before,
            "volume 0 refuses both Menu_Open (type 10) and Item4 (type 2)"
        );
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            rng_before,
            "the gate refuses before the draw"
        );
        assert!(
            app.player.as_ref().unwrap().buffs.find_buff_index(29).is_some(),
            "the buff still lands at volume 0"
        );
    }

    /// W4-e10 gap census — the sign arm (`Player.cs:33003-33034`): the
    /// right-click on a sign tile opens it single-player (`OpenSign(
    /// Sign.ReadSign)` `:33016` — create-if-missing, ONE Menu_Open
    /// `Player.cs:33867`, the record's text into the chat line); a re-click on
    /// the OPEN sign closes it with ONE Menu_Close (`:33007-33011` →
    /// `Player.cs:33857`).
    /// Both consume the click; neither draws gameplay RNG.
    #[test]
    fn w4_e10_the_sign_arm_opens_then_closes_with_one_menu_cue_each() {
        let mut w = object_world();
        // A 2-wide sign at (10, 18)/(11, 18).
        for x in [10, 11] {
            set_tile(&mut w, x, 18, 55);
            let i = w.index(x, 18);
            w.tiles[i].frame_x = if x == 10 { 0 } else { 18 };
        }
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 10.0 * TILE_PX;
        player.y = 18.0 * TILE_PX;
        app.player = Some(player);
        let rng_before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        let before = app.audio.played_count();
        // The right half's click decodes the same origin (`signs::origin`).
        assert!(interact_tile(&mut app, 11, 18), "the sign consumes the click");
        assert_eq!(app.audio.played_count(), before + 1, "`:33867` Menu_Open");
        assert_eq!(app.player.as_ref().unwrap().sign, 0, "the latch");
        assert_eq!(app.world.signs.len(), 1, "ReadSign create-if-missing");
        assert!(app.npc_chat_text.is_empty(), "the fresh record's text");
        // The re-click closes (the same-sign probe), ONE Menu_Close.
        let mid = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 18));
        assert_eq!(app.audio.played_count(), mid + 1, "`:33857` Menu_Close");
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "`:33009`");
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            rng_before,
            "the menu cues draw no gameplay RNG"
        );
    }
    /// W4-d8 DOC-SWEEP (5) — the firework fountain's right-click arm
    /// (`Player.cs:32656-32678`, WRITTEN NOT RUN): the anchor shifts up on
    /// the bottom row (frameY 18), the dedupe blocks a second fountain on
    /// the same anchor, the spawn rolls `419 + Next(4)` with ai0/ai1 = the
    /// anchor tile, damage 0, zero velocity.
    #[test]
    fn w4_d8_the_fountain_right_click_spawns_and_dedupes() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = World::new("t".into(), 64, 200);
        // A 2×2 fountain at (30, 30)-(31, 31): the top row frameY 0, the
        // bottom row frameY 18 (the C# `frameY == 18` anchor shift).
        for &(fx, fy) in &[(0i16, 0i16), (18, 0), (0, 18), (18, 18)] {
            let x = 30 + (fx / 18) as i32;
            let y = 30 + (fy / 18) as i32;
            let i = w.index(x, y);
            w.tiles[i] = Tile { kind: 338, frame_x: fx, frame_y: fy, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 30.0 * 16.0;
        player.y = 32.0 * 16.0;
        app.player = Some(player);
        // The click on the BOTTOM row (30, 31): the anchor shifts to 30.
        assert!(interact_tile(&mut app, 30, 31), "the fountain consumes the click");
        let shots: Vec<_> = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active)
            .collect();
        assert_eq!(shots.len(), 1, "one fountain");
        let f = shots[0];
        assert!(
            crate::projectile::FIREWORK_FOUNTAINS.contains(&f.kind),
            "419 + Next(4), kind {}",
            f.kind
        );
        assert_eq!((f.ai[0], f.ai[1]), (30.0, 30.0), "the shifted anchor");
        assert_eq!(f.damage, 0, "the tile-interaction spawn passes Damage 0");
        assert_eq!(f.vel, Vec2::ZERO, "the fountain sits still");
        assert_eq!(f.time_left, 600, "the NewProjectile seed (`:11033-11048`)");
        // The dedupe: a second click on the SAME anchor spawns nothing.
        assert!(interact_tile(&mut app, 30, 30));
        assert_eq!(
            app.projectiles.slots().iter().filter(|p| p.active).count(),
            1,
            "the anchor dedupe (`:32664-32672`)"
        );
        // A click on the TOP-RIGHT cell (31, 30): the C# anchor normalises
        // Y only (`num25 = myY`, decremented on frameY 18, `:32659-32663`);
        // `myX` stays the clicked column, so (31, 30) is a DIFFERENT anchor
        // and spawns its own fountain (`:32667`'s ai0 == myX).
        assert!(interact_tile(&mut app, 31, 30));
        assert_eq!(
            app.projectiles.slots().iter().filter(|p| p.active).count(),
            2,
            "the clicked column is the anchor X (`:32667`)"
        );
        // Kill the fountain: the next click spawns a fresh one.
        for p in app.projectiles.slots_mut() {
            if p.active {
                p.active = false;
                p.time_left = 0;
            }
        }
        assert!(interact_tile(&mut app, 30, 31));
        assert_eq!(
            app.projectiles.slots().iter().filter(|p| p.active).count(),
            1,
            "the dead anchor frees the spawn"
        );
    }
    /// W4-c42 FINAL (the g78 research/76 contested-seam request): the
    /// Echo Monolith 657's RIGHT-CLICK use arm (`Player.cs:32572-32578`) —
    /// `PlaySound(28)` + `GamepadEnableGrappleCooldown` (3 ticks) +
    /// `SwitchMonolith`: the 2×3 body flips frameY ±54 (the e21 nine-kind
    /// gate's kept body), the click is consumed, the frames toggle back on
    /// the second use. The SceneMetrics lit-row gate (frameY ≥ 54) is the
    /// g78 consumer — this pins the flip that feeds it. WRITTEN NOT RUN.
    #[test]
    fn c42_the_monolith_right_click_flips_the_body_and_arms_the_grapple_cooldown() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = World::new("t".into(), 64, 64);
        // The unlit 2×3 Echo Monolith body at columns 10/11, rows 18-20
        // (the g78 placement witness's grid: frameX 0/18, frameY 0/18/36).
        for row in 0..3i32 {
            for col in 0..2i32 {
                let i = w.index(10 + col, 18 + row);
                w.tiles[i] = Tile {
                    kind: 657,
                    frame_x: (col * 18) as i16,
                    frame_y: (row * 18) as i16,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        // A non-anchor cell click (the C# decodes the anchor from frames).
        assert!(interact_tile(&mut app, 11, 19), "the click is consumed");
        for row in 0..3i32 {
            for col in 0..2i32 {
                assert_eq!(
                    app.world.tile(10 + col, 18 + row).unwrap().frame_y,
                    (row * 18 + 54) as i16,
                    "the lit row (the SceneMetrics frameY>=54 gate feeds)"
                );
            }
        }
        assert_eq!(
            app.player.as_ref().unwrap().quick_grapple_cooldown,
            3,
            "GamepadEnableGrappleCooldown armed 3"
        );
        // The second use flips back (frameY >= 54 → −54).
        assert!(interact_tile(&mut app, 10, 18));
        for row in 0..3i32 {
            assert_eq!(app.world.tile(10, 18 + row).unwrap().frame_y, (row * 18) as i16);
        }
        // No wiring flood ran: the skip set is untouched (the use path's
        // `Wiring.running` tail is inert, `WorldGen.cs:51137`).
        assert!(app.wiring.take_door_cues().is_empty());
    }
    /// W4-c36 DOC-SWEEP — the locked Lihzahrd door (`Player.cs:33105-33150`
    /// + `WorldGen.UnlockDoor` `WorldGen.cs:38015-38044`): a Temple Key pays, the three
    /// locked cells shift +54 frameY, TEMPLE_RAIDER completes; no key keeps
    /// the door locked and consumes the click; the void-bag bank4 fallback
    /// pays from the vault. WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_c36_the_temple_key_unlocks_the_lihzahrd_door() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = World::new("t".into(), 80, 200);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        // The locked door column at x 40: frameY 594/612/630 (the C#
        // `IsLockedDoor` band), frameX 0.
        for (dy, fy) in [(0, 594i16), (1, 612), (2, 630)] {
            let i = w.index(40, 30 + dy);
            w.tiles[i] = Tile { kind: 10, frame_x: 0, frame_y: fy, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.frame_important[10] = true;
        w.compute_column_surface();
        app.world = w;
        let mut p = Player::spawn(&app.world);
        p.x = 40.0 * 16.0;
        p.y = 31.0 * 16.0;
        app.player = Some(p);
        // No key: the click is consumed, the door stays locked, no credit.
        assert!(interact_tile(&mut app, 40, 31));
        assert_eq!(app.world.tile(40, 30).unwrap().frame_y, 594);
        assert!(
            !app.achievements.list.iter().any(|a| a.name == "TEMPLE_RAIDER" && a.completed),
            "no key, no unlock"
        );
        // The key in the grid pays one and unlocks all three cells.
        app.inventory[3] = ItemSlot { kind: 1141, name: "Temple Key", count: 2, prefix: 0 };
        assert!(interact_tile(&mut app, 40, 31));
        assert_eq!(app.inventory[3].count, 1, "one key paid");
        for (dy, fy) in [(0, 648i16), (1, 666), (2, 684)] {
            assert_eq!(app.world.tile(40, 30 + dy).unwrap().frame_y, fy, "+54 shift");
        }
        assert!(
            app.achievements.list.iter().any(|a| a.name == "TEMPLE_RAIDER" && a.completed),
            "progression 22 completes the row"
        );
        // The unlocked door no longer matches IsLockedDoor — the key arm
        // does not run again (the normal open_door dispatcher owns it now).
        // The row is already completed, so a hypothetical re-fire would be
        // invisible — the key count is the observable.
        let _ = interact_tile(&mut app, 40, 31);
        assert_eq!(app.inventory[3].count, 1, "no second pay on the unlocked door");
        // The void-bag fallback: a fresh locked column, no inventory key,
        // the bag + a bank4 key pay from the vault.
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = World::new("t".into(), 80, 200);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        for (dy, fy) in [(0, 594i16), (1, 612), (2, 630)] {
            let i = w.index(40, 30 + dy);
            w.tiles[i] = Tile { kind: 10, frame_x: 0, frame_y: fy, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.frame_important[10] = true;
        w.compute_column_surface();
        app.world = w;
        let mut p = Player::spawn(&app.world);
        p.x = 40.0 * 16.0;
        p.y = 31.0 * 16.0;
        p.banks[3][0] = ItemSlot { kind: 1141, name: "Temple Key", count: 1, prefix: 0 };
        app.player = Some(p);
        app.inventory[0] = ItemSlot { kind: 4131, name: "Void Bag", count: 1, prefix: 0 };
        assert!(interact_tile(&mut app, 40, 31));
        assert_eq!(app.player.as_ref().unwrap().banks[3][0].count, 0, "the vault key paid");
        assert_eq!(app.world.tile(40, 30).unwrap().frame_y, 648);
        assert!(
            app.achievements.list.iter().any(|a| a.name == "TEMPLE_RAIDER" && a.completed),
            "the fallback fires the same progression"
        );
    }
    /// W4-c28: the door right-click fires the `19 ToggleDoorState` send
    /// decision (`Player.cs:33153-33174`: `NetMessage.SendData(19, -1, -1,
    /// null, 0|1, myX, myY, direction)` after `WorldGen.OpenDoor`/`CloseDoor`).
    /// A `NetRole::Client` app reaches the send arm and puts the `C2s::
    /// DoorToggle` on the wire (action 0 on open, 1 on close at the clicked
    /// cell); the interaction still opens/closes the door locally. A closed
    /// door (tile 10) at (10, 18), floor row 20, the stone ceiling row 16
    /// (`CanPlace`'s upper `SolidTile` anchor — the core `doorway_world`
    /// fixture shape), the player parked clear of the opening column.
    #[test]
    fn the_door_click_fires_the_19_send_decision_on_open_and_close() {
        let mut w = object_world();
        set_tile(&mut w, 10, 16, 1);
        assert!(edit::place_item_tile(&mut w, 10, 18, 10, 0, 1));
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        // Park left of the door so the +1 opening column (11) is clear and
        // the close occupancy gate passes.
        player.x = 8.0 * 16.0;
        player.y = 17.0 * 16.0;
        player.facing = 1;
        app.player = Some(player);
        // The open: tile 10 → 11, the DoorOpened cue → the action-0 send.
        let rx = client_frame_capture(&mut app);
        assert!(interact_tile(&mut app, 10, 18), "the open consumed the click");
        assert_eq!(app.world.tile(10, 18).map(|t| t.kind), Some(11), "the door opened");
        let msg = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the client sent 19 on open");
        assert!(
            matches!(
                &msg,
                crate::net::C2s::DoorToggle(d)
                    if d.action == 0 && d.x == 10 && d.y == 18 && d.direction == 1
            ),
            "19 action 0 at the clicked cell"
        );
        // The close: tile 11 → 10, the DoorClosed cue → the action-1 send.
        let rx = client_frame_capture(&mut app);
        assert!(interact_tile(&mut app, 10, 18), "the close consumed the click");
        assert_eq!(app.world.tile(10, 18).map(|t| t.kind), Some(10), "the door closed");
        let msg = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the client sent 19 on close");
        assert!(
            matches!(
                &msg,
                crate::net::C2s::DoorToggle(d)
                    if d.action == 1 && d.x == 10 && d.y == 18 && d.direction == 1
            ),
            "19 action 1 at the clicked cell"
        );
    }

    /// I9-21 — `Player.cs:32702-32748` + `DD2Event.cs:1765-1801`: a
    /// right-click on the Eternia Crystal Stand (466) consumes the press and,
    /// during the Old One's Army, a live 548 whose Bottom is within 36 px of
    /// the clicked tile shortens the wave break (`TimeLeftBetweenWaves > 60`
    /// → 60).
    #[test]
    fn i9_21_the_eternia_stand_click_skips_the_wave_break() {
        let mut app = flow_app(None, vec![], vec![]);
        {
            let t = app.world.tile_mut(5, 5).unwrap();
            t.kind = 466;
            t.flags |= FLAG_ACTIVE;
        }
        let (w, h) = crate::npc::NpcKind::DD2EterniaCrystal.size();
        let target = (5.0 * 16.0 + 8.0, 5.0 * 16.0 + 8.0);
        let mut crystal = crate::npc::Npc::new(
            crate::npc::NpcKind::DD2EterniaCrystal,
            target.0 - w * 0.5,
            target.1 - h,
            1,
            0.0,
        );
        crystal.hp = crystal.max_hp;
        app.npcs.push(crystal);
        app.world.dd2_event_ongoing = true;
        app.world.dd2_spawn_hold = 500;
        // `DD2Event.cs:1785` — the NPCDeath7 style cue: case 4's ONE
        // `Next(-10, 11)` pitch draw rides `UpdatePlayers` after the
        // attenuation gate (the old raw `play_at` was draw-free).
        let mut witness = app
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .clone();
        let _ = witness.next_range(-10, 11);
        let played0 = app.audio.played_count();
        assert!(interact_tile(&mut app, 5, 5), "the stand consumes the press");
        assert_eq!(app.world.dd2_spawn_hold, 60, "the break was shortened");
        assert_eq!(app.audio.played_count(), played0 + 1, "the NPCDeath7 cue");
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            witness.peek(),
            "exactly one case-4 pitch draw on UpdatePlayers"
        );
        // The strict `> 60` gate refuses at exactly 60.
        app.world.dd2_spawn_hold = 60;
        assert!(interact_tile(&mut app, 5, 5));
        assert_eq!(app.world.dd2_spawn_hold, 60, "60 is not > 60");
        // Without the event the click still consumes but never skips.
        app.world.dd2_event_ongoing = false;
        app.world.dd2_spawn_hold = 500;
        assert!(interact_tile(&mut app, 5, 5));
        assert_eq!(app.world.dd2_spawn_hold, 500);
    }

    /// A raw loopback host that accepts the first framed `C2s` packet a
    /// `NetRole::Client` app sends and hands back its decoded message (10 s
    /// read timeout). Used by the MP-client witnesses below so the wire
    /// request itself is observed, not just the local side effects.
    fn client_frame_capture(app: &mut App) -> std::sync::mpsc::Receiver<crate::net::C2s> {
        use std::io::Read;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("ephemeral bind");
        let addr = listener.local_addr().expect("listener addr").to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(10)));
            let mut header = [0u8; 2];
            if stream.read_exact(&mut header).is_err() {
                return;
            }
            let len = u16::from_le_bytes(header) as usize;
            if len < crate::net::MIN_PACKET {
                return;
            }
            let mut body = vec![0u8; len - 2];
            if stream.read_exact(&mut body).is_err() {
                return;
            }
            if let Some(msg) =
                crate::net::C2s::decode(body[0], &mut crate::net::NetReader::new(&body[1..]))
            {
                let _ = tx.send(msg);
            }
        });
        app.net = crate::app::NetRole::Client(
            crate::net::Client::connect(&addr).expect("loopback connect"),
        );
        rx
    }

    /// c2766 — `Player.cs:33094-33102`: the Lihzahrd Altar arm on a
    /// `netMode == 1` client plays the roar, consumes the Power Cell and
    /// sends `61 SpawnBossInvader` (`whoAmI, 245`) instead of spawning a
    /// local Golem (the host runs `NPC.SpawnOnPlayer`).
    #[test]
    fn c2766_the_golem_altar_client_sends_61_instead_of_spawning_locally() {
        let mut w = object_world();
        set_tile(&mut w, 12, 19, 237);
        w.tile_mut(12, 19).unwrap().frame_x = 18;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.world.hard_mode = true;
        app.world.downed_plant_boss = true;
        let mut player = Player::spawn(&app.world);
        player.x = 10.0 * TILE_PX;
        player.y = 17.0 * TILE_PX;
        app.player = Some(player);
        app.inventory[0] = ItemSlot {
            kind: 1293,
            name: "Lihzahrd Power Cell".into(),
            count: 1,
            prefix: 0,
        };
        let rx = client_frame_capture(&mut app);
        app.local_id = 3;
        let before = app.audio.played_count();
        assert!(use_golem_altar(&mut app), "the altar consumes the click");
        assert_eq!(app.inventory[0].count, 0, "the cell was paid");
        assert!(
            app.npcs.iter().all(|n| n.kind != NpcKind::Golem),
            "a client never spawns the Golem locally"
        );
        assert_eq!(app.audio.played_count(), before + 1, "the roar still plays");
        let msg = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the client sent 61");
        assert!(
            matches!(
                &msg,
                crate::net::C2s::SpawnBossEvent(e) if e.player == 3 && e.event == 245
            ),
            "61 carries whoAmI and the Golem type 245"
        );
    }

    /// c2768 — `Player.cs:33123-33126`/`:33142-33145`: after
    /// `WorldGen.UnlockDoor` the netMode-1 client reports
    /// `52 LockAndUnlock` action 2 at the CLICKED cell (`myX, myY`); the
    /// local unlock still runs first.
    #[test]
    fn c2768_the_temple_unlock_client_sends_52_action_2() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = World::new("t".into(), 80, 200);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        for (dy, fy) in [(0, 594i16), (1, 612), (2, 630)] {
            let i = w.index(40, 30 + dy);
            w.tiles[i] = Tile { kind: 10, frame_x: 0, frame_y: fy, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.frame_important[10] = true;
        w.compute_column_surface();
        app.world = w;
        let mut p = Player::spawn(&app.world);
        p.x = 40.0 * 16.0;
        p.y = 31.0 * 16.0;
        app.player = Some(p);
        app.inventory[3] = ItemSlot { kind: 1141, name: "Temple Key", count: 1, prefix: 0 };
        let rx = client_frame_capture(&mut app);
        assert!(interact_tile(&mut app, 40, 31), "the locked door consumes the click");
        assert_eq!(app.inventory[3].count, 0, "the key was paid locally");
        assert_eq!(
            app.world.tile(40, 30).unwrap().frame_y,
            648,
            "the client unlocked locally (`WorldGen.UnlockDoor` first)"
        );
        let msg = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the client sent 52");
        assert!(
            matches!(
                &msg,
                crate::net::C2s::LockAndUnlock(e) if e.action == 2 && e.x == 40 && e.y == 31
            ),
            "52 action 2 carries the clicked cell (`myX, myY`)"
        );
    }

    /// c24924/c24925/c24926 — `DD2Event.RequestToSkipWaitTime`
    /// (`DD2Event.cs:1781-1795`): a `netMode == 1` client sends bodyless `143`
    /// and leaves its local `dd2_spawn_hold` untouched.
    #[test]
    fn c24925_the_eternia_stand_client_sends_143_and_keeps_its_local_hold() {
        let mut app = flow_app(None, vec![], vec![]);
        {
            let t = app.world.tile_mut(5, 5).unwrap();
            t.kind = 466;
            t.flags |= FLAG_ACTIVE;
        }
        let (w, h) = crate::npc::NpcKind::DD2EterniaCrystal.size();
        let target = (5.0 * 16.0 + 8.0, 5.0 * 16.0 + 8.0);
        let mut crystal = crate::npc::Npc::new(
            crate::npc::NpcKind::DD2EterniaCrystal,
            target.0 - w * 0.5,
            target.1 - h,
            1,
            0.0,
        );
        crystal.hp = crystal.max_hp;
        app.npcs.push(crystal);
        let rx = client_frame_capture(&mut app);
        app.world.dd2_event_ongoing = true;
        app.world.dd2_spawn_hold = 500;
        assert!(interact_tile(&mut app, 5, 5), "the stand consumes the press");
        assert_eq!(
            app.world.dd2_spawn_hold, 500,
            "a client never writes the hold locally"
        );
        let msg = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the client sent 143");
        assert!(
            matches!(msg, crate::net::C2s::CrystalInvasionSkip),
            "143 CrystalInvasionSkip is bodyless"
        );
    }

    /// c2768 — `Player.cs:32426-32469`: the type-212 Snowball Launcher
    /// arm — cooldown 7, `SoundID.Item11` style cue at the player top-left
    /// (case-2 `Next(-6, 7)` on `UpdatePlayers`), then the three velocity
    /// draws and the Snowball 166 spawn (`ai0 = -Next(0, 16)`), with the
    /// centre->top-left half-box fold and the 3×3 frame anchor decode.
    #[test]
    fn c2768_the_snowball_launcher_arm_fires_a_snowball_and_sets_cooldown() {
        let mut w = object_world();
        // A launcher at (12, 18) with frameX 18 (col 0, anchor x 11) and
        // frameY 36 (row offset 2, anchor y 16).
        set_tile(&mut w, 12, 18, 212);
        {
            let i = w.index(12, 18);
            w.tiles[i].frame_x = 18;
            w.tiles[i].frame_y = 36;
        }
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        app.local_id = 2;
        let mut witness = app
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .clone();
        let _ = witness.next_range(-6, 7); // `:32430` Item11 case-2 pitch draw
        let speed = 12.0f32 + witness.next_max(450) as f32 * 0.01f32;
        let num5 = witness.next_range(85, 105) as f32;
        let num6 = witness.next_range(-35, 11) as f32;
        let ai0_draw = witness.next_range(0, 16);
        let played0 = app.audio.played_count();
        assert!(interact_tile(&mut app, 12, 18), "the launcher consumes the click");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.snow_ball_launcher_interaction_cooldown, 7, "`:32429`");
        assert_eq!(app.audio.played_count(), played0 + 1, "the Item11 cue");
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            witness.peek(),
            "the pitch + three velocity draws + the ai0 draw"
        );
        let ball = app
            .projectiles
            .slots()
            .iter()
            .find(|q| q.active && q.kind == crate::projectile::SNOWBALL)
            .expect("a Snowball 166 spawned");
        // col 0: `num5 *= -1; x -= 14; x -= 2`; anchor (11, 16):
        // centre = ((11+2)*16 - 8 - 16, (16+2)*16 - 8 - 4) = (184, 276);
        // the port seam takes the top-left = centre - half-box (7, 7).
        let mut vx = -num5;
        let vy = num6;
        let k = speed / (vx * vx + vy * vy).sqrt();
        vx *= k;
        let vy = vy * k;
        assert_eq!(ball.owner, 2, "Main.myPlayer");
        assert_eq!(ball.damage, 35);
        assert!((ball.knock_back - 3.5).abs() < 1e-6);
        assert!((ball.pos.x - (184.0 - 7.0)).abs() < 1e-4, "x {:?}", ball.pos);
        assert!((ball.pos.y - (276.0 - 7.0)).abs() < 1e-4, "y {:?}", ball.pos);
        assert!((ball.vel.x - vx).abs() < 1e-5, "vx {:?} vs {vx}", ball.vel);
        assert!((ball.vel.y - vy).abs() < 1e-5, "vy {:?} vs {vy}", ball.vel);
        assert_eq!(ball.ai[0], -(ai0_draw as f32), "ai0 = -Next(0, 16)");
        // The cooldown gate: an immediate re-click is not consumed (falls
        // through to the place path) and spawns nothing.
        let snowballs = |app: &App| {
            app.projectiles
                .slots()
                .iter()
                .filter(|q| q.active && q.kind == crate::projectile::SNOWBALL)
                .count()
        };
        let count = snowballs(&app);
        assert!(!interact_tile(&mut app, 12, 18), "the 7-tick cooldown gate");
        assert_eq!(snowballs(&app), count, "no second snowball");
    }

    /// c2771 — `Player.cs:32500-32503`: the type-597 pylon arm calls
    /// `TryOpeningFullscreenMap` (which arms `reset_pos`/`pan_target`) and
    /// then clears the pan and the recentre (`PanTargetMapFullscreen =
    /// false; resetMapFull = false`) before writing `rect.Center`; the
    /// `recentre` seam does both (`map.rs`'s w4_f46 test pins the flag
    /// disarm), so the next `prepare` keeps the fit.
    #[test]
    fn c2771_the_pylon_arm_disarms_the_recentre_and_centres_the_fit() {
        let mut w = object_world();
        set_tile(&mut w, 12, 18, 597);
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let map = crate::map::WorldMap::new(&app.world);
        app.map = Some(map);
        app.player = Some(Player::spawn(&app.world));
        if let Some(m) = app.map.as_mut() {
            m.set_open(true);
            m.pan_target = Some([99.0, 99.0]);
            m.pos = [1.0, 1.0];
        }
        assert!(interact_tile(&mut app, 12, 18), "the pylon consumes the click");
        let m = app.map.as_ref().expect("map present");
        assert!(m.open, "the map opened");
        assert_eq!(m.pylon_tile, (12, 18), "`Main.MapPylonTile` = the anchor");
        // No revealed pylons in `tile_entities` -> the inflated rect is the
        // anchor ±20, centre (12, 18); the default screen keeps scale 2.5.
        assert_eq!(m.pos, [12.0, 18.0], "`rect.Center`");
        assert_eq!(m.scale, crate::map::MAP_FULLSCREEN_SCALE_DEFAULT);
        assert_eq!(m.pan_target, None, "`PanTargetMapFullscreen = false`");
    }

    /// c2770 — `Player.cs:32479-32514` + `TryOpeningFullscreenMap`
    /// (`:29346-29362`): the type-597 pylon arm never writes
    /// `Main.npcChatText` (`SetTalkNPC(-1)` only clears the talk latch; the
    /// dialog text stays), and only the map-open helper is gated on
    /// `Main.mapEnabled` — `Main.MapPylonTile` and the fit
    /// (`mapFullscreenPos = rect.Center`, the scale clamp) still land when
    /// the map is disabled.
    #[test]
    fn c2770_the_pylon_arm_keeps_the_dialog_text_and_fits_with_the_map_disabled() {
        // Map enabled: the dialog text survives the click.
        let mut w = object_world();
        set_tile(&mut w, 12, 18, 597);
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.player = Some(Player::spawn(&app.world));
        app.npc_chat_text = "Keep me".into();
        assert!(interact_tile(&mut app, 12, 18));
        assert_eq!(
            app.npc_chat_text, "Keep me",
            "`TryOpeningFullscreenMap` leaves `Main.npcChatText` alone"
        );
        assert!(app.map.as_ref().unwrap().open, "the helper opened the map");

        // Map disabled: the helper is skipped (`:29348`) but the
        // `MapPylonTile`/fit/scale writes (`:32488-32513`) still run; the
        // fullscreen flag stays closed.
        let mut w = object_world();
        set_tile(&mut w, 12, 18, 597);
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.settings.map_enabled = false;
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.player = Some(Player::spawn(&app.world));
        app.npc_chat_text = "Keep me".into();
        assert!(interact_tile(&mut app, 12, 18), "the click is consumed");
        let m = app.map.as_ref().expect("map present");
        assert!(!m.open, "the gated helper did not open the map");
        assert_eq!(m.pylon_tile, (12, 18), "`Main.MapPylonTile` still written");
        assert_eq!(m.pos, [12.0, 18.0], "`mapFullscreenPos = rect.Center`");
        // `TryOpeningFullscreenMap` (the 2.5 scale reset) is skipped when
        // `mapEnabled` is off, so a fresh session keeps the `Main.cs:928`
        // initial `4f`; the pylon fit only clamps downward
        // (`Player.cs:32504-32513`) and the 64x64 rect fits this screen.
        assert_eq!(m.scale, crate::map::MAP_FULLSCREEN_SCALE_INITIAL);
        assert_eq!(app.npc_chat_text, "Keep me", "the dialog text survives");
    }

    /// c2774 — `Player.cs:17466-17473` reads `Center.X` = live
    /// `position.X + width / 2f` (`Entity.cs:50-54`), not the base
    /// `player::WIDTH` constant.
    #[test]
    fn c2774_within_snapping_range_uses_the_live_player_width() {
        let w = object_world();
        let mut p = Player::spawn(&w);
        p.height = 42.0;
        p.x = 143.0;
        p.y = 286.0; // Bottom.Y - 16 = 312 = tile (10, 19) centre Y
        p.width = 20.0;
        assert!(
            !within_snapping_range(&p, 10, 19, 10.0),
            "constant WIDTH/2 puts Center.X at 153 -> 15 px away"
        );
        p.width = 40.0;
        assert!(
            within_snapping_range(&p, 10, 19, 10.0),
            "live width/2 puts Center.X at 163 -> 5 px away"
        );
    }

    /// c2774 — `Item.cs:41841-41844`: the obsolete
    /// `Item.NewItem(source, X, Y, Width, Height, type)` overload centres the
    /// drop at `(X + Width/2, Y + Height/2)`; the shift/town cleanup paths
    /// must spawn on that rect centre (`ObjectDrop::spawn_center_px` + the
    /// centre seam), not at the tile top-left.
    #[test]
    fn c2774_the_cleanup_drops_land_on_the_item_new_item_rect_centre() {
        use edit::ObjectDrop;
        let drop = ObjectDrop { prefix: None,
            tile_kind: 10, // door: 16x16 rect -> centre +8/+8
            style: 0,
            x: 10,
            y: 18,
            ..Default::default()
        };
        let (cx, cy) = drop.spawn_center_px();
        assert_eq!((cx, cy), (168.0, 296.0));

        let mut app = flow_app(None, vec![], vec![]);
        spawn_shift_drops(&mut app, std::slice::from_ref(&drop));
        assert_eq!(app.items.len(), 1);
        assert_eq!(
            app.items[0].center(),
            Vec2::new(cx, cy),
            "shift cleanup drop centred on the Item.NewItem rect"
        );

        let mut app = flow_app(None, vec![], vec![]);
        spawn_town_door_drops(&mut app, std::slice::from_ref(&drop));
        assert_eq!(app.items.len(), 1);
        assert_eq!(
            app.items[0].center(),
            Vec2::new(cx, cy),
            "town door cleanup drop centred on the Item.NewItem rect"
        );
    }

    /// A06-0002 — `Player.cs:32749-32894`: right-clicking a gem lock, an old
    /// 334 weapon rack, an item frame or a tile-entity tile is consumed and
    /// runs the arm instead of falling into `StationInteract`.
    #[test]
    fn a06_0002_interact_tile_gem_lock_weapon_rack_and_te_interactions() {
        // --- 440 gem lock: on row + matching gem consumes the gem and flips
        // the 3x3 frameY to the on row (54). A full 3x3 at (10..12, 19..21),
        // anchor (10, 19) with style frames (dx*18, dy*18), column 0 = gem 1526.
        let gem_lock_world = || {
            let mut w = object_world();
            for dx in 0..3i32 {
                for dy in 0..3i32 {
                    let (x, y) = (10 + dx, 19 + dy);
                    set_tile(&mut w, x, y, 440);
                    let i = w.index(x, y);
                    w.tiles[i].frame_x = (dx * 18) as i16;
                    w.tiles[i].frame_y = (dy * 18) as i16;
                    // `Check3x3Wall` requires a wall-backed 3x3 (`tile2.wall > 0`,
                    // `WorldGen.cs:44768`): `ToggleGemLock` ends with
                    // `SquareTileFrame(i, j)`, and a wall-less gem lock would be
                    // killed there (frame_y = -1) instead of flipping to row 54.
                    w.tiles[i].wall = 2;
                }
            }
            w.frame_important[440] = true;
            w
        };
        let mut app = flow_app(None, vec![], vec![]);
        app.world = gem_lock_world();
        app.player = Some(Player::spawn(&app.world));
        app.selected = 0;
        app.inventory[0] = slot(1526, 1);
        assert!(interact_tile(&mut app, 10, 19), "gem lock click consumed");
        assert!(app.inventory[0].is_air(), "the gem was consumed");
        assert_eq!(app.world.tile(10, 19).unwrap().frame_y, 54, "lock turned on");
        // Re-click on the on row: the off branch consumes the click, flips
        // the frame back to 0 and drops the lock's gem (no gem needed).
        assert!(interact_tile(&mut app, 10, 19), "gem lock off click consumed");
        assert_eq!(app.world.tile(10, 19).unwrap().frame_y, 0, "lock turned off");
        assert!(
            app.items.iter().any(|it| it.kind == 1526),
            "the gem dropped on the off toggle"
        );
        // Off row without the matching gem: still consumed, no world change.
        let mut app2 = flow_app(None, vec![], vec![]);
        app2.world = gem_lock_world();
        app2.player = Some(Player::spawn(&app2.world));
        assert!(interact_tile(&mut app2, 10, 19), "empty gem lock consumed");
        assert_eq!(app2.world.tile(10, 19).unwrap().frame_y, 0);

        // --- 334 weapon rack: the held sword goes onto the rack, then an
        // empty hand removes it through the fail-hit decode.
        let mut w = object_world();
        // The old weapon rack 334 is a `Place3x3Wall` object (3x3 cells, frame
        // columns/rows 0/18/36); an incomplete fixture is killed by the
        // post-placement `SquareTileFrame` instead of keeping the sword.
        for dx in 0..3i32 {
            for dy in 0..3i32 {
                let (x, y) = (10 + dx, 19 + dy);
                set_tile(&mut w, x, y, 334);
                let i = w.index(x, y);
                w.tiles[i].frame_x = (dx * 18) as i16;
                w.tiles[i].frame_y = (dy * 18) as i16;
                w.tiles[i].wall = 2;
            }
        }
        w.frame_important[334] = true;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        app.selected = 0;
        app.inventory[0] = slot(24, 1); // Wooden Sword: damage 7, useStyle 1
        app.item_time = 0.0;
        assert!(interact_tile(&mut app, 10, 19), "rack click consumed");
        assert!(app.inventory[0].is_air(), "the weapon left the hand");
        assert_eq!(
            app.world.tile(10, 20).unwrap().frame_x,
            24 + 5000 + 100,
            "type + 5100 on the left cell"
        );
        assert_eq!(
            app.world.tile(11, 20).unwrap().frame_x,
            10000,
            "prefix 0 + 10000 on the right cell"
        );
        // Empty hand on the stocked rack: fail-hit decode drops the sword and
        // resets the two frames.
        assert!(interact_tile(&mut app, 10, 19), "removal click consumed");
        assert_eq!(app.world.tile(10, 20).unwrap().frame_x, 0, "rack freed");
        assert_eq!(app.world.tile(11, 20).unwrap().frame_x, 18, "rack freed");
        assert!(
            app.items.iter().any(|it| it.kind == 24),
            "the stored sword returned as a drop"
        );

        // --- 395 item frame: held stone goes into the frame entity, then an
        // empty hand removes it.
        let mut w = object_world();
        for (x, y, fx, fy) in [
            (10, 19, 0i16, 0i16),
            (11, 19, 18, 0),
            (10, 20, 0, 18),
            (11, 20, 18, 18),
        ] {
            set_tile(&mut w, x, y, 395);
            let i = w.index(x, y);
            w.tiles[i].frame_x = fx;
            w.tiles[i].frame_y = fy;
        }
        w.frame_important[395] = true;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        app.world
            .tile_entities
            .place_unchecked(tr_core::tile_entities::TeKind::ItemFrame, 10, 19);
        app.selected = 0;
        app.inventory[0] = slot(3, 2); // Stone Block x2
        app.item_time = 0.0;
        assert!(interact_tile(&mut app, 10, 19), "frame click consumed");
        {
            let e = app.world.tile_entities.get_at(10, 19).expect("frame TE");
            match &e.data {
                tr_core::tile_entities::TeData::Item(Some(it)) => {
                    assert_eq!((it.kind, it.stack), (3, 1), "one stone stored");
                }
                other => panic!("expected stored item, got {other:?}"),
            }
        }
        assert_eq!(app.inventory[0].count, 1, "one stone spent");
        app.inventory[0] = ItemSlot {
            kind: 0,
            name: "",
            count: 0,
            prefix: 0,
        };
        // Wait out the 20-tick `PlayDroppedItemAnimation` (`TEItemFrame.cs:168`):
        // `UsingOrReusingItem` / `ItemTimeIsZero` gate the next click.
        app.swing = 0.0;
        app.swing_max = 0.0;
        app.item_time = 0.0;
        assert!(interact_tile(&mut app, 10, 19), "removal click consumed");
        {
            let e = app.world.tile_entities.get_at(10, 19).expect("frame TE");
            assert!(matches!(
                &e.data,
                tr_core::tile_entities::TeData::Item(None)
            ));
        }
        assert!(
            app.items.iter().any(|it| it.kind == 3),
            "the stored stone dropped"
        );

        // --- 470 display doll / 475 hat rack consume the click even though
        // the anchor UI is unported.
        for kind in [470u16, 475] {
            let mut w = object_world();
            set_tile(&mut w, 10, 19, kind);
            w.frame_important[kind as usize] = true;
            let mut app = flow_app(None, vec![], vec![]);
            app.world = w;
            app.player = Some(Player::spawn(&app.world));
            assert!(interact_tile(&mut app, 10, 19), "kind {kind} consumed");
        }
    }

    /// A05-0060 — `WorldGen.LaunchRocket` (`WorldGen.cs:62776-62778`): the
    /// firework rocket (tile 216) clears both fixture cells and follows them
    /// with `NetMessage.SendTileSquare(-1, x, y, 1, 2)`. SP drops the echo, so
    /// the broadcast is pinned by source-scan on the production text.
    #[test]
    fn a05_0060_rocket_launch_deactivates_both_cells_and_echoes_the_square() {
        let mut w = object_world();
        set_tile(&mut w, 10, 19, 216);
        set_tile(&mut w, 10, 20, 216);
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        assert!(interact_tile(&mut app, 10, 19), "rocket click consumed");
        assert!(!app.world.tile(10, 19).unwrap().active(), "top cell cleared");
        assert!(!app.world.tile(10, 20).unwrap().active(), "bottom cell cleared");
        assert!(
            app.projectiles
                .slots()
                .iter()
                .any(|p| p.active && p.kind == 167),
            "rocket projectile 167 spawned"
        );
        let src = include_str!("doors.rs").replace("\r\n", "\n");
        let prod = src
            .split("\n#[cfg(test)]\nmod tests {")
            .next()
            .expect("production part");
        let echo = prod
            .find("app.request_tile_square(tx, y, 1, 2);")
            .expect("rocket 1x2 square");
        let deact = prod
            .find("mt.flags &= !tr_core::tile::FLAG_ACTIVE;")
            .expect("rocket cell deactivation");
        assert!(
            deact < echo,
            "the 1x2 SendTileSquare follows the two-cell deactivation"
        );
    }

    /// A05-0061 — the remaining `TileInteractionsUse` literal arms
    /// (`Player.cs:33253-33325` cannon 209, `:33326-33369` arrow sign
    /// 510/511, `:33580-33596` minecart track 314) consume the click and run
    /// their frame/launch/hook bodies.
    #[test]
    fn a05_0061_interact_tile_cannon_arrow_sign_and_minecart_arms() {
        // --- 209 cannon, front style (col 0, row 0): clicking the middle
        // column rotates the 4x3 frameY by +54 (`num61 = 54`), no shot.
        let mut w = object_world();
        for dx in 0..4i32 {
            for dy in 0..3i32 {
                let (x, y) = (10 + dx, 18 + dy);
                set_tile(&mut w, x, y, 209);
                let i = w.index(x, y);
                w.tiles[i].frame_x = (dx * 18) as i16;
                w.tiles[i].frame_y = (dy * 18) as i16;
            }
        }
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        assert!(interact_tile(&mut app, 11, 18), "cannon click consumed");
        assert_eq!(app.world.tile(10, 18).unwrap().frame_y, 54, "top-left +54");
        assert_eq!(app.world.tile(13, 20).unwrap().frame_y, 90, "bottom-right +54");
        assert_eq!(app.world.tile(10, 18).unwrap().frame_x, 0, "frameX kept");

        // Side style col 3: clicking the middle column's bottom row
        // (`num59 = 3`, `num60 = 2`) fires ShootFromCannon(ammo 4) -> 601
        // without rotating (`num54 = 2` on style 3 keeps num61 = 0).
        let mut w = object_world();
        for dx in 0..4i32 {
            for dy in 0..3i32 {
                let (x, y) = (10 + dx, 18 + dy);
                set_tile(&mut w, x, y, 209);
                let i = w.index(x, y);
                w.tiles[i].frame_x = (3 * 72 + dx * 18) as i16;
                w.tiles[i].frame_y = (dy * 18) as i16;
            }
        }
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        assert!(interact_tile(&mut app, 12, 20), "side cannon click consumed");
        assert_eq!(
            app.world.tile(10, 18).unwrap().frame_y,
            0,
            "the firing column does not rotate"
        );
        assert!(
            app.projectiles
                .slots()
                .iter()
                .any(|p| p.active && p.kind == 601),
            "ShootFromCannon ammo 4 spawned projectile 601"
        );

        // --- 510/511 arrow sign: frameX col 0 flips frameY by -36 wrapped to
        // +252 from row 0; col 1 flips back from row 7.
        for kind in [510u16, 511] {
            let mut w = object_world();
            for dx in 0..2i32 {
                for dy in 0..2i32 {
                    let (x, y) = (10 + dx, 19 + dy);
                    set_tile(&mut w, x, y, kind);
                    let i = w.index(x, y);
                    w.tiles[i].frame_x = (dx * 18) as i16;
                    w.tiles[i].frame_y = (dy * 18) as i16;
                }
            }
            let mut app = flow_app(None, vec![], vec![]);
            app.world = w;
            app.player = Some(Player::spawn(&app.world));
            assert!(interact_tile(&mut app, 10, 19), "kind {kind} click consumed");
            assert_eq!(
                app.world.tile(10, 19).unwrap().frame_y,
                252,
                "kind {kind}: col 0 wraps row 0 to row 7"
            );
            assert_eq!(app.world.tile(11, 20).unwrap().frame_y, 18 + 252);
            assert!(interact_tile(&mut app, 11, 19), "kind {kind} re-click consumed");
            assert_eq!(
                app.world.tile(10, 19).unwrap().frame_y,
                0,
                "kind {kind}: col 1 wraps row 7 back to row 0"
            );
            assert_eq!(app.world.tile(11, 20).unwrap().frame_y, 18);
        }

        // --- 314 minecart track: with normal gravity the click is consumed
        // and LaunchMinecartHook spawns the track hook 403 at the tile centre.
        let mut w = object_world();
        set_tile(&mut w, 10, 19, 314);
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        assert!(interact_tile(&mut app, 10, 19), "track click consumed");
        assert!(
            app.projectiles
                .slots()
                .iter()
                .any(|p| p.active && p.kind == crate::projectile::TRACK_HOOK),
            "LaunchMinecartHook spawned 403"
        );

        // Riding a cart dismounts without hooking (`flag18 = false`).
        let mut w = object_world();
        set_tile(&mut w, 10, 19, 314);
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.mount_cart();
        app.player = Some(player);
        assert!(interact_tile(&mut app, 10, 19), "cart track click consumed");
        assert!(
            !app.projectiles
                .slots()
                .iter()
                .any(|p| p.active && p.kind == crate::projectile::TRACK_HOOK),
            "a cart rider dismounts instead of launching the hook"
        );
    }

    /// A05-0062 — the cleanup-kill drops of the town/auto door bodies spawn
    /// BEFORE the pitched door cue draws `Next(-20, 21)`: the RNG order of
    /// `WorldGen.OpenDoor` (`:38130-38143`), `CloseDoor` (`:32178-32218`) and
    /// `ShiftTallGate` (`:52275-52293`). Source-scan on the production text
    /// (the ordering is pure call order in four files' functions).
    #[test]
    fn a05_0062_door_cleanup_drops_spawn_before_the_pitched_cue() {
        let doors = include_str!("doors.rs").replace("\r\n", "\n");
        let prod = doors
            .split("\n#[cfg(test)]\nmod tests {")
            .next()
            .expect("doors production part");
        let method_body = |src: &str, sig: &str| -> String {
            let start = src.find(sig).expect("signature present") + sig.len();
            let rest = &src[start..];
            let cut = ["\n    fn ", "\nfn ", "\n/// ", "\n}\n"]
                .iter()
                .filter_map(|m| rest.find(m))
                .min()
                .unwrap_or(rest.len());
            rest[..cut].to_string()
        };
        let starts = |src: &str, sig: &str| -> String {
            let start = src.find(sig).expect("signature present") + sig.len();
            let rest = &src[start..];
            let cut = ["\nfn ", "\n/// ", "\n}\n"]
                .iter()
                .filter_map(|m| rest.find(m))
                .min()
                .unwrap_or(rest.len());
            rest[..cut].to_string()
        };
        // apply_town_door_ops: each of the three arms spawns its drops before
        // the cue.
        let apply = starts(prod, "pub(crate) fn apply_town_door_ops(");
        let arms: Vec<&str> = apply.split("TownDoorAttempt::").skip(1).collect();
        assert_eq!(arms.len(), 3, "open / close / shift arms");
        for arm in arms {
            let spawn = arm
                .find("spawn_town_door_drops(")
                .expect("arm spawns its cleanup drops");
            let sound = arm.find("play_door_sound(").expect("arm plays its cue");
            assert!(
                spawn < sound,
                "apply_town_door_ops: cleanup drops spawn before the pitched cue"
            );
        }
        // AppTownDoors adapter: all three ops on the live app.
        let impl_start = prod
            .find("impl crate::npc_ai_town::TownDoorOps for AppTownDoors<'_>")
            .expect("AppTownDoors impl");
        let impl_src = &prod[impl_start..];
        for sig in ["fn open_door(", "fn close_door(", "fn shift_tall_gate("] {
            let body = method_body(impl_src, sig);
            let spawn = body
                .find("spawn_town_door_drops(")
                .expect("adapter spawns its cleanup drops");
            let sound = body.find("play_door_sound(").expect("adapter plays its cue");
            assert!(
                spawn < sound,
                "AppTownDoors::{sig}: cleanup drops spawn before the pitched cue"
            );
        }
        // The inline 388/389 tall-gate arm in interact_tile.
        let arm_start = prod
            .find("if matches!(door_kind, Some(388 | 389))")
            .expect("388/389 arm");
        let arm = &prod[arm_start..];
        let spawn = arm
            .find("spawn_shift_drops(")
            .expect("tall-gate arm spawns its drops");
        let sound = arm
            .find("play_door_sound(")
            .expect("tall-gate arm plays its cue");
        assert!(
            spawn < sound,
            "interact_tile 388/389: cleanup drops spawn before the pitched cue"
        );
        // The auto-door helper bodies.
        let helper = include_str!("../door_helper.rs").replace("\r\n", "\n");
        let hprod = helper
            .split("\n#[cfg(test)]\nmod tests {")
            .next()
            .expect("door_helper production part");
        for sig in ["fn open_door_at(", "fn close_door_at(", "fn shift_tall_gate_at("] {
            let body = starts(hprod, sig);
            let spawn = body
                .find("spawn_door_drops(")
                .expect("helper spawns its cleanup drops");
            let sound = body.find("play_door_sound(").expect("helper plays its cue");
            assert!(
                spawn < sound,
                "door_helper {sig}: cleanup drops spawn before the pitched cue"
            );
        }
    }

    /// A05-0131 — every right-click / wiring `SendTileSquare(-1, ...)` in
    /// doors.rs rides the role-aware `request_tile_square` (Client ->
    /// `C2s::SectionRange`, Host relay), never the Host-only
    /// `send_tile_square_echo` (which was a no-op on MP clients and, for the
    /// `WorldGen.Switch*` arms, duplicated the `20` the Host's
    /// `update_wiring` drain already broadcast). Source-scan on the
    /// production text: the calls are pure send-half glue.
    #[test]
    fn a5_c0131_interact_tile_squares_are_role_aware() {
        let src = include_str!("doors.rs").replace("\r\n", "\n");
        let prod = src
            .split("\n#[cfg(test)]\nmod tests {")
            .next()
            .expect("doors production part");
        assert!(
            !prod.contains(".send_tile_square_echo("),
            "no Host-only tile-square echo may remain in doors.rs (A05-0131)"
        );
        for call in [
            // cannon 209 / arrow sign 510,511 / rocket 216 / candle /
            // campfire 3x2 / held-item frame pair / switch drains
            "app.request_tile_square(ax, ay, 4, 3);",     // Player.cs:33309-33312
            "app.request_tile_square(ax, ay, 2, 2);",     // Player.cs:33365-33367
            "app.request_tile_square(tx, y, 1, 2);",      // WorldGen.cs:62778
            "app.request_tile_square(tx, ty, 1, 1);",     // Player.cs:32688
            "app.request_tile_square(ax, ay, 3, 2);",     // Player.cs:32563
            "app.request_tile_square(xx, yy, 1, 1);",     // A09-0084 pair
            "app.request_tile_square(xx + 1, yy, 1, 1);", // A09-0084 pair
            "app.request_tile_square(x, y, w, h);",       // drain helper
        ] {
            assert!(prod.contains(call), "missing role-aware square: {call}");
        }
        assert_eq!(
            prod.matches("forward_tile_square_echoes(app);").count(),
            4,
            "monolith toggle + MB + fountain + monolith switch arms drain the core echo"
        );
        let helper = prod
            .find("fn forward_tile_square_echoes(app: &mut App)")
            .expect("drain helper present");
        let helper_src = &prod[helper..];
        assert!(
            helper_src.contains("app.wiring.take_tile_square_echoes()"),
            "the helper drains the core queue so update_wiring does not re-broadcast"
        );
        assert!(
            helper_src.contains("app.request_tile_square(x, y, w, h);"),
            "the drained core echo goes through the role-aware sender"
        );
    }

    /// A05-0131 — with the `Wiring::net_mode` mirror live (MP Host/Client),
    /// `WorldGen.SwitchMB` / `SwitchFountain` / `SwitchMonolith` queue their
    /// `20` tail in `Wiring::tile_square_echoes`. The right-click arms drain
    /// that queue in place (forwarding through `request_tile_square`), so the
    /// later `update_wiring` drain finds nothing and the Host sends ONE
    /// broadcast; the frames still flip on the local world.
    #[test]
    fn a5_c0131_switch_right_click_drains_core_tile_square_echo() {
        let switch_app = |kind: u16, w: i32, h: i32, top: i32, net_mode: i32| {
            let mut world = object_world();
            for dx in 0..w {
                for dy in 0..h {
                    let (x, y) = (10 + dx, top + dy);
                    set_tile(&mut world, x, y, kind);
                    let i = world.index(x, y);
                    world.tiles[i].frame_x = (dx * 18) as i16;
                    world.tiles[i].frame_y = (dy * 18) as i16;
                }
            }
            let mut app = flow_app(None, vec![], vec![]);
            app.world = world;
            let mut player = Player::spawn(&app.world);
            player.x = 10.0 * TILE_PX;
            player.y = top as f32 * TILE_PX;
            app.player = Some(player);
            // `update_wiring` mirrors `Main.netMode` into `Wiring::net_mode`
            // (`Wiring.cs:77-88`); a client is 1, a host 2.
            app.wiring.set_net_mode(net_mode);
            app
        };
        // MB switch 139 (2x2, frameX flip ±36), Host mirror.
        let mut app = switch_app(139, 2, 2, 18, 2);
        assert!(interact_tile(&mut app, 10, 18), "MB click consumed");
        assert_eq!(app.world.tile_frame_x(10, 18), 36, "SwitchMB flipped");
        assert!(
            app.wiring.take_tile_square_echoes().is_empty(),
            "Host MB right-click must not leave a duplicate 20 for update_wiring"
        );
        // Fountain 207 (2x4, frameY flip ±72), Client mirror.
        let mut app = switch_app(207, 2, 4, 16, 1);
        assert!(interact_tile(&mut app, 10, 18), "fountain click consumed");
        assert_eq!(app.world.tile_frame_y(10, 16), 72, "SwitchFountain flipped");
        assert!(
            app.wiring.take_tile_square_echoes().is_empty(),
            "Client fountain right-click must not leave a dropped echo queued"
        );
        // Monolith 657 (2x3, frameY flip ±54), Client mirror — the
        // `MonolithToggle` arm (`use_switch_monolith`).
        let mut app = switch_app(657, 2, 3, 18, 1);
        assert!(interact_tile(&mut app, 11, 19), "monolith click consumed");
        assert_eq!(app.world.tile_frame_y(10, 18), 54, "SwitchMonolith flipped");
        assert!(
            app.wiring.take_tile_square_echoes().is_empty(),
            "Client monolith right-click echo drained in place"
        );
        // SP mirror: the core queues nothing and the arm stays silent.
        let mut app = switch_app(139, 2, 2, 18, 0);
        assert!(interact_tile(&mut app, 10, 18));
        assert_eq!(app.world.tile_frame_x(10, 18), 36, "SP SwitchMB flipped");
        assert!(app.wiring.take_tile_square_echoes().is_empty());
    }

    /// C0561 — `Player.cs:32595-32599` + `WorldGen.cs:52125-52126`: the first
    /// `ShiftTrapdoor` call runs in full before the mirrored retry — its
    /// validate-square cleanup drops (`Item.NewItem` RNG) and its fall-through
    /// `PlaySound(9)` pitch are spent BEFORE the second call, not after it.
    #[test]
    fn a5_c0561_trapdoor_refuse_drops_and_cue_precede_the_retry() {
        // 386 2x2 at (10,18)-(11,19), but (11,19) is missing: the first call's
        // validate kills the three remaining 386 cells and returns false (no
        // cue); the retry starts on air and takes the `:52125` fall-through
        // PlaySound(9) (Door_Closed).
        let mut w = object_world();
        for (x, y, fx, fy) in [
            (10, 18, 0i16, 0i16),
            (11, 18, 18, 0),
            (10, 19, 0, 18),
        ] {
            set_tile(&mut w, x, y, 386);
            let i = w.index(x, y);
            w.tiles[i].frame_x = fx;
            w.tiles[i].frame_y = fy;
        }
        w.frame_important[386] = true;
        w.frame_important[387] = true;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 4.0 * 16.0;
        player.y = 18.0 * 16.0;
        app.player = Some(player);
        let before = app.audio.played_count();
        assert!(interact_tile(&mut app, 10, 18), "the click is consumed");
        assert!(
            !app.world.tile(10, 18).is_some_and(|t| t.active() && t.kind == 386),
            "the first call's validate cleanup killed the matching cells"
        );
        assert!(
            !app.world.tile(10, 19).is_some_and(|t| t.active())
                && !app.world.tile(11, 18).is_some_and(|t| t.active()),
            "the first call refused instead of opening a trapdoor"
        );
        // `play_door_sound` has no cue-name witness (only its played counter);
        // the first call early-returned with no cue, so the single delta is the
        // retry's fall-through 9.
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the retry's fall-through 9 played"
        );
        // Source-scan the production arm: call1 -> its drops -> its cue -> retry
        // -> its drops -> its cue (`Player.cs:32595-32599`).
        let src = include_str!("doors.rs").replace("\r\n", "\n");
        let prod = src
            .split("\n#[cfg(test)]\nmod tests {")
            .next()
            .expect("doors production part");
        let arm_start = prod
            .find("if matches!(door_kind, Some(386 | 387))")
            .expect("386/387 arm present");
        let arm_end = prod[arm_start..]
            .find("if matches!(door_kind, Some(388 | 389))")
            .expect("388/389 arm present")
            + arm_start;
        let arm = &prod[arm_start..arm_end];
        let call1 = arm
            .find("let (mut res1, cue1) = shift(app, above);")
            .expect("first ShiftTrapdoor call");
        let drops1 = arm
            .find("spawn_shift_drops(app, &res1.object_drops);")
            .expect("first call's drops");
        let cue1 = arm
            .find("play_shift_cue(app, cue1, res1.refuse_cue);")
            .expect("first call's cue");
        let call2 = arm
            .find("let (mut res2, cue2) = shift(app, !above);")
            .expect("retry ShiftTrapdoor call");
        let drops2 = arm
            .find("spawn_shift_drops(app, &res2.object_drops);")
            .expect("retry's drops");
        let cue2 = arm
            .find("play_shift_cue(app, cue2, res2.refuse_cue);")
            .expect("retry's cue");
        assert!(
            call1 < drops1 && drops1 < cue1 && cue1 < call2,
            "the first call's drops and refuse cue are spent before the retry"
        );
        assert!(
            call2 < drops2 && drops2 < cue2,
            "the retry's drops spawn before its own cue pitch"
        );
    }

    /// C0563 — `NPC.NewNPC` (`NPC.cs:81751`): the altar-summoned Golem 245 gets
    /// `timeLeft = (int)(activeTime * 1.25)` = 937 (`Npc::NEW_NPC_TIME_LEFT`),
    /// like the `SpawnOnPlayer` Golem arm; the Golem is not in
    /// `DoesntDespawnToInactivity`, so without the stamp it never despawned.
    #[test]
    fn a5_c0563_golem_altar_stamps_new_npc_despawn_window() {
        let mut w = World::new("t".into(), 64, 200);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        set_tile(&mut w, 12, 19, 237);
        w.tile_mut(12, 19).unwrap().frame_x = 18;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.world.hard_mode = true;
        app.world.downed_plant_boss = true;
        let mut player = Player::spawn(&app.world);
        player.x = 25.0 * TILE_PX;
        player.y = 25.0 * TILE_PX;
        app.player = Some(player);
        assert!(spawn_golem_on_altar(&mut app), "the altar summon spawns the Golem");
        let golem = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::Golem)
            .expect("the Golem is in the roster");
        assert_eq!(
            golem.despawn_timer,
            Npc::NEW_NPC_TIME_LEFT,
            "NewNPC timeLeft = (int)(activeTime * 1.25) = 937 (:81751)"
        );
        assert!(
            !golem.doesnt_despawn_to_inactivity(false, false),
            "the Golem rides the stock inactivity despawn clock"
        );
    }

    /// C0564 — `TEItemFrame.PlaceItemInFrame` (`TEItemFrame.cs:166-169`):
    /// `releaseUseItem = false; mouseInterface = true;
    /// PlayDroppedItemAnimation(20)` (`Player.cs:5214-5239`: JustDroppedAnItem,
    /// itemAnimation/itemTime 20, heldProj + aiStyle-61/160 interrupt).
    /// `TEFoodPlatter.cs:149-151` sets only releaseUseItem + mouseInterface.
    #[test]
    fn a5_c0564_item_frame_place_plays_dropped_item_animation() {
        let mut w = object_world();
        for (x, y, fx, fy) in [
            (10, 19, 0i16, 0i16),
            (11, 19, 18, 0),
            (10, 20, 0, 18),
            (11, 20, 18, 18),
        ] {
            set_tile(&mut w, x, y, 395);
            let i = w.index(x, y);
            w.tiles[i].frame_x = fx;
            w.tiles[i].frame_y = fy;
        }
        w.frame_important[395] = true;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.local_id = 0;
        let mut player = Player::spawn(&app.world);
        let held = app
            .projectiles
            .spawn(7, 0, Vec2::ZERO, Vec2::ZERO, 0, 0.0, false)
            .expect("held projectile slot");
        let bobber_kind = (0..=2000u16)
            .find(|&k| {
                crate::projectile::proj_data(k).is_some_and(|d| d.ai_style == 61)
            })
            .expect("an aiStyle-61 projectile kind");
        let bobber = app
            .projectiles
            .spawn(bobber_kind, 0, Vec2::ZERO, Vec2::ZERO, 0, 0.0, false)
            .expect("bobber slot");
        let foreign = app
            .projectiles
            .spawn(bobber_kind, 7, Vec2::ZERO, Vec2::ZERO, 0, 0.0, false)
            .expect("foreign slot");
        player.held_proj = held as i32;
        app.player = Some(player);
        app.world
            .tile_entities
            .place_unchecked(tr_core::tile_entities::TeKind::ItemFrame, 10, 19);
        app.selected = 0;
        app.inventory[0] = slot(3, 2);
        app.item_time = 0.0;
        assert!(interact_tile(&mut app, 10, 19), "frame click consumed");
        assert_eq!(app.inventory[0].count, 1, "one stone spent");
        assert_eq!(app.swing, 20.0 / 60.0, "SetItemAnimation(20)");
        assert_eq!(app.swing_max, 20.0 / 60.0, "itemAnimationMax = 20");
        assert_eq!(app.item_time, 20.0 / 60.0, "SetItemTime(20)");
        assert!(
            app.player.as_ref().unwrap().just_dropped_an_item,
            "JustDroppedAnItem"
        );
        assert!(app.mouse_interface_now(), "player.mouseInterface = true");
        assert!(!app.projectiles.slots()[held].active, "heldProj killed");
        assert!(
            !app.projectiles.slots()[bobber].active,
            "owned aiStyle-61 projectile killed"
        );
        assert!(
            app.projectiles.slots()[foreign].active,
            "a foreign player's bobber survives"
        );
        // The 20-tick swing locks the frame interaction (`UsingOrReusingItem`
        // gate at `Player.cs:32865` / the `ItemTimeIsZero` head of
        // `PlaceItemInFrame`): no second placement can run inside the animation.
        assert!(
            !interact_tile(&mut app, 10, 19),
            "the 20-tick swing refuses the immediate repeat click"
        );
        assert_eq!(app.inventory[0].count, 1, "no second stone spent");
        // `TEFoodPlatter`: mouseInterface only, no drop animation.
        let mut w = object_world();
        set_tile(&mut w, 10, 19, 520);
        w.frame_important[520] = true;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        app.world
            .tile_entities
            .place_unchecked(tr_core::tile_entities::TeKind::FoodPlatter, 10, 19);
        app.selected = 0;
        app.inventory[0] = slot(353, 2); // food
        app.item_time = 0.0;
        assert!(interact_tile(&mut app, 10, 19), "platter click consumed");
        assert_eq!(app.inventory[0].count, 1, "one food spent");
        assert_eq!(app.swing, 0.0, "the platter plays no drop animation");
        assert_eq!(app.item_time, 0.0, "the platter sets no itemTime");
        assert!(app.mouse_interface_now(), "the platter sets mouseInterface");
    }
}
