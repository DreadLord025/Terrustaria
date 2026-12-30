//! The lunar-apocalypse chain (`WorldGen.TriggerLunarApocalypse`,
//! `WorldGen.UpdateLunarApocalypse` and `WorldGen.StartImpendingDoom`,
//! `WorldGen.cs:88222-88357`): the cultist's death raises the four towers,
//! their deaths open the Moon Lord's countdown, and the countdown spawns
//! the boss on the player nearest the world centre.

use crate::app::App;
use crate::npc::{Npc, NpcKind};
use tr_core::{TILE_PX, UnifiedRandom, World};
use crate::world_sim::npcs;

/// `WorldGen.TriggerLunarApocalypse`'s tower list (`WorldGen.cs:88224`) —
/// the four ids drawn without replacement into the four world slots.
const TOWER_ORDER: [NpcKind; 4] = [
    NpcKind::SolarTower,
    NpcKind::VortexTower,
    NpcKind::NebulaTower,
    NpcKind::StardustTower,
];

/// The countdown's constants (`NPC.cs:6045-6047`).
pub const NATURAL_COUNTDOWN: i32 = 3600;
pub const SIGIL_COUNTDOWN: i32 = 720;

/// `WorldGen.TriggerLunarApocalypse` (`WorldGen.cs:88222-88287`): the four
/// towers at `maxTilesX / 5 * (1 + j)` with the `±100` tile jitter, the
/// 30-try LOS-retry loop and the 40-tiles-above-surface fallback; all four
/// `TowerActive*` flags, `LunarApocalypseIsUp` and the four
/// `ShieldStrengthTower*` (to `ShieldStrengthTowerMax`) raise.
///
/// The remix+for-the-worthy / no-surface arm (`:88240-88257`) is modelled:
/// the pair (or `!isThereAWorldSurface`, i.e. `worldSurface <= 50`,
/// `Main.cs:2998`) takes the single y draw — with the `rockLayer` override
/// draw when there is no surface — and checks only the four `PlayerLOS`
/// probes, never `Collision.SolidTiles`. Deviations: the sound is
/// unmodelled.
/// `players` is the `PlayerLOS` roster snapshot
/// `(active, x, y, width, height)` ([`tr_core::tree::player_los`]) the slot
/// test reads (`WorldGen.cs:88261`'s four `PlayerLOS` probes — I9-10).
/// `world`/`npcs` are the trigger's only App touches (the width/flags and
/// the tower pushes) — the split lets the caller bind the `UpdateNPCs`
/// stream beside them (`checkDead` runs under the `UpdateNPCs` swap,
/// `NPC.cs:80350-80353`, `Main.cs:18047-18050`).
pub fn trigger_lunar_apocalypse(
    world: &mut World,
    npcs: &mut Vec<Npc>,
    players: &[(bool, f32, f32, f32, f32)],
    rng: &mut UnifiedRandom,
    chat: &mut crate::chat::ChatMonitor,
    server: Option<&crate::net::Server>,
    is_client: bool,
) {
    let width = world.width;
    let span = width / 5;
    // `WorldGen.cs:88232`: `int num2 = (int)Main.worldSurface;` — the
    // captured surface the scan and the 30-failure fallback read.
    let num2 = world.world_surface as i32;
    // `NPC.NewNPC`'s 200-slot cap (`NPC.cs:81742-81807`): when
    // `GetAvailableNPCSlot` finds no free/replaceable slot it returns `-1`
    // and `NewNPC` returns `Main.maxNPCs` without creating the NPC
    // (`npc::place_new_npc` carries the `CanBeReplacedByOtherNPCs`
    // fallback, `:81799-81805`).
    let shield_max = npcs::tower_shield_max(world);
    // `NPC.NewNPC`'s For-the-Worthy roll (`NPC.cs:81731-81741`):
    // `if (Main.getGoodWorld && Main.rand.Next(3) != 0)` draws once per
    // spawn. `TriggerLunarApocalypse` runs from `NPC.checkDead` under the
    // `UpdateNPCs` swap, so the caller's `rng` is that stream.
    let get_good_world = world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    // The draw-out (`:88226-88230`): `list[Main.rand.Next(list.Count)]`
    // per slot.
    let mut pool: Vec<NpcKind> = TOWER_ORDER.to_vec();
    let mut picked = [NpcKind::SolarTower; 4];
    for slot in picked.iter_mut() {
        let idx = rng.next_max(pool.len() as i32) as usize;
        *slot = pool.remove(idx);
    }
    for (j, kind) in picked.iter().enumerate() {
        let center = span * (1 + j as i32);
        let mut spot: Option<(i32, i32)> = None;
        // `Main.isThereAWorldSurface` (`Main.cs:2998`: `worldSurface > 50`)
        // and the remix+for-the-worthy pair (`:88240`).
        let no_surface = world.world_surface <= 50.0;
        let remix_worthy = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
            && world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        for _attempt in 0..30 {
            // `Main.rand.Next(-100, 101)` (`WorldGen.cs:88239`).
            let jitter = rng.next_range(-100, 101);
            // The C# passes the RAW `num3 + num4` (no clamp) and refuses an
            // out-of-bounds slot through `Collision.SolidTiles`' bounds test.
            let x = center + jitter;
            // `:88240-88257` — the remix+FTW / no-surface arm: one y draw
            // (plus the `rockLayer` override draw when there is no surface)
            // and only the four `PlayerLOS` probes.
            if remix_worthy || no_surface {
                // `Next((int)worldSurface, maxTilesY - 350)`, then the
                // `!isThereAWorldSurface` override `Next((int)rockLayer, …)`
                // — two draws in the no-surface case, in this order. The
                // `top` clamps only guard degenerate tiny worlds (the C#
                // worlds are always taller than 350 tiles).
                let top = (world.height - 350).max(world.world_surface as i32);
                let mut y = rng.next_range((world.world_surface as i32).min(top), top);
                if no_surface {
                    let top = (world.height - 350).max(world.rock_layer as i32);
                    y = rng.next_range((world.rock_layer as i32).min(top), top);
                }
                if !tr_core::tree::player_los(x - 10, y, players)
                    && !tr_core::tree::player_los(x + 10, y, players)
                    && !tr_core::tree::player_los(x - 10, y - 20, players)
                    && !tr_core::tree::player_los(x + 10, y - 20, players)
                {
                    spot = Some((x, y));
                    break;
                }
                // `continue` in the C#: the surface scan is skipped.
                continue;
            }
            // `:88259`'s downward scan from the world surface.
            let mut y = num2;
            while y > 100 {
                if tower_slot_clear(world, x, y, players) {
                    break;
                }
                y -= 1;
            }
            if y > 100 {
                spot = Some((x, y));
                break;
            }
        }
        // `WorldGen.cs:88279`: the fallback is the RAW `(num2 - 40)` — no
        // lower clamp (a no-surface world with `worldSurface < 42` spawns
        // at negative Y in the C#).
        let (tx, ty) = spot.unwrap_or((center, num2 - 40));
        let (w, h) = kind.size();
        let mut n = Npc::new(*kind, tx as f32 * TILE_PX - w * 0.5, ty as f32 * TILE_PX - h, 1, 0.0);
        n.hp = n.max_hp;
        // A05-0073 — `GetAvailableNPCSlot` (`NPC.cs:81776-81807`): a free
        // slot appends, otherwise the first `CanBeReplacedByOtherNPCs` row is
        // overwritten in place; no slot at all skips the tower (`:81773`).
        crate::npc::place_new_npc(npcs, n);
        // `NPC.cs:81731-81741` — the `NewNPC` For-the-Worthy variant roll, in
        // the C# order right after this tower's placement draws (`Npc::new`
        // and the push are draw-free). The non-zero substitution arm
        // (`Type 46 -> 614`, `62 -> 66`) has no tower/core member.
        if get_good_world {
            let _ = rng.next_max(3);
        }
    }
    // `:88282-88284`'s flag writes.
    world.tower_active_solar = true;
    world.tower_active_vortex = true;
    world.tower_active_nebula = true;
    world.tower_active_stardust = true;
    world.lunar_apocalypse_is_up = true;
    world.tower_shield_solar = shield_max;
    world.tower_shield_vortex = shield_max;
    world.tower_shield_nebula = shield_max;
    world.tower_shield_stardust = shield_max;
    // `WorldGen.cs:88285` — `NetMessage.SendData(101)` right after the four
    // shield strengths (and before `MessageLunarApocalypse`). SP has no
    // server (`None`); the SP `SendData` is a no-op.
    if let Some(server) = server {
        server.broadcast(&crate::net::S2c::TowerShields(crate::net::TowerShields {
            solar: shield_max.max(0) as u16,
            vortex: shield_max.max(0) as u16,
            nebula: shield_max.max(0) as u16,
            stardust: shield_max.max(0) as u16,
        }));
    }
    // `WorldGen.cs:88286` — `MessageLunarApocalypse()` right after the flag
    // writes (I9-8): the "Celestial creatures are invading!" line must not
    // wait for the first tower death.
    message_lunar_apocalypse(world, chat, server, is_client);
}

/// `WorldGen.MessageLunarApocalypse` (`WorldGen.cs:88374-88397`): the
/// inactive-tower count picks the `Lang.misc[43 + num]` line in
/// `ChatColors.BossOrEvent` (175, 75, 255) — 43 "Celestial creatures are
/// invading!", 44 mind-numbing, 45 pain, 46 voices, 47 "The Moon Lord has
/// awoken!". `BroadcastText` is `ChatHelper.BroadcastChatMessage`
/// (`ChatHelper.cs:46-65`): local row + host `NetModule{TEXT}` fan-out
/// (`WorldGen.cs:88419-88422`). A05-0029.
pub fn message_lunar_apocalypse(
    world: &World,
    chat: &mut crate::chat::ChatMonitor,
    server: Option<&crate::net::Server>,
    is_client: bool,
) {
    if !world.lunar_apocalypse_is_up {
        return;
    }
    let mut down = 0;
    for active in [
        world.tower_active_solar,
        world.tower_active_vortex,
        world.tower_active_nebula,
        world.tower_active_stardust,
    ] {
        if !active {
            down += 1;
        }
    }
    crate::chat::broadcast_world_text(
        chat,
        server,
        is_client,
        &crate::lang::misc(43 + down),
        crate::chat::COLOR_BOSS_OR_EVENT,
    );
}

/// App-side [`message_lunar_apocalypse`] carrying the host server / client
/// role for the `NetModule{TEXT}` fan-out (`npcs.rs`'s pillar death arms).
pub fn message_lunar_apocalypse_app(app: &mut App) {
    let is_client = app.is_client();
    let server = match &app.net {
        crate::app::NetRole::Host(server) => Some(server),
        _ => None,
    };
    message_lunar_apocalypse(&app.world, &mut app.chat, server, is_client);
}

/// `WorldGen.UpdateLunarApocalypse` (`WorldGen.cs:88289-88344`): clear the
/// `TowerActive*` flags for the towers that died, and when all four are
/// down (and the boss isn't up) `StartImpendingDoom(3600)`.
pub fn update_lunar_apocalypse(app: &mut App) {
    if !app.world.lunar_apocalypse_is_up {
        return;
    }
    let mut alive = [false; 5];
    for n in app.npcs.iter() {
        // `WorldGen.cs:88302`: `if (Main.npc[i].active)` — the port's pool
        // holds only live NPCs (dead rows are dropped in the death pass), so
        // `hp > 0` is the `active` proxy here.
        if n.hp <= 0 {
            continue;
        }
        // `:88306-88308`'s per-type flags (517 solar / 422 vortex /
        // 507 nebula / 493 stardust). B-6d: the duplicate `NebulaTower`
        // arm left slot 2 (vortex) never set — the vortex flag cleared
        // on the first update after any tower death and the all-four
        // doom check could fire while the Vortex pillar still stood.
        // I9-11: ONLY the core (398) holds the doom flag; the head/hand/
        // free eye do not (WorldGen.cs:88306-88308's single `case 398`).
        let slot = match n.kind {
            NpcKind::SolarTower => 1,
            NpcKind::VortexTower => 2,
            NpcKind::NebulaTower => 3,
            NpcKind::StardustTower => 4,
            NpcKind::MoonLordCore => 0,
            _ => continue,
        };
        alive[slot] = true;
    }
    // `:88324-88339`'s per-flag clears: the C# only EVER clears these flags
    // to `false` here (true is set solely by `TriggerLunarApocalypse`,
    // `:88282`) — never re-raises one.
    if !alive[1] {
        app.world.tower_active_solar = false;
    }
    if !alive[2] {
        app.world.tower_active_vortex = false;
    }
    if !alive[3] {
        app.world.tower_active_nebula = false;
    }
    if !alive[4] {
        app.world.tower_active_stardust = false;
    }
    // `:88340-88343` reads the stored flags (not the fresh alive[] booleans).
    if !app.world.tower_active_solar
        && !app.world.tower_active_vortex
        && !app.world.tower_active_nebula
        && !app.world.tower_active_stardust
        && !alive[0]
    {
        start_impending_doom(app, NATURAL_COUNTDOWN);
    }
}

/// `WorldGen.StartImpendingDoom` (`WorldGen.cs:88346-88357`): the apocalypse
/// ends and the countdown arms; `Lang.misc[52]` ("Impending doom
/// approaches...") broadcasts in `ChatColors.World` (50, 255, 130).
///
/// `WorldGen.GetRidOfCultists` (`WorldGen.cs:88359-88372`): once the
/// countdown arms, the ritual's 437/438/379 cultists are deactivated. The
/// C#'s `active = false` is a silent removal — it fires no `checkDead`, so
/// no death loot, kill credit or death cue — and the port's equivalent is
/// the same-tick pool drop (not `hp = 0`, which enters the death pass).
pub fn start_impending_doom(app: &mut App, countdown: i32) {
    app.world.lunar_apocalypse_is_up = false;
    app.world.moon_lord_countdown = countdown;
    app.world.max_moon_lord_countdown = countdown;
    // `WorldGen.cs:88351` — `NetMessage.SendData(103)` right after the two
    // countdown statics and before the chat line; the host fans the pair to
    // every connected client (the join bundle covers joiners).
    let is_client = app.is_client();
    let host_server = match &app.net {
        crate::app::NetRole::Host(server) => Some(server),
        _ => None,
    };
    if let Some(server) = host_server {
        server.broadcast(&crate::net::S2c::MoonlordCountdown(crate::net::MoonlordCountdown {
            max: app.world.max_moon_lord_countdown,
            countdown: app.world.moon_lord_countdown,
        }));
    }
    // `WorldGen.cs:88352` — `BroadcastText(NetworkText.FromKey(Lang.misc[52].Key),
    // ChatColors.World)` (`ChatHelper.cs:46-65`): local row + host fan-out.
    // A05-0029.
    crate::chat::broadcast_world_text(
        &mut app.chat,
        host_server,
        is_client,
        &crate::lang::misc(52),
        crate::chat::COLOR_WORLD,
    );
    // `WorldGen.cs:88353-88356`: `if (Main.netMode != 1) { GetRidOfCultists(); }`
    // — a client waits for the host's `23` NPC removals and keeps its NPC rows
    // (and slot indices) untouched until then (`GetRidOfCultists` at `:88359`).
    // C0570: gating the pool drop + latch remap on `!is_client` keeps the
    // client's slot-indexed NPC messages aligned with the host.
    if !is_client {
        // `:88365` — `active = false` for type 437/438/379 only. This must be
        // the silent deactivate, not `hp = 0`: a zeroed `hp` is picked up by the
        // death pass (`npcs.rs`'s `hp <= 0` retain) and runs `spawn_no_cycle`,
        // kill credit, loot and the death cue + pitch draw — none of which the
        // C# fires here. The port's silent `active = false` equivalent is the
        // documented `encourage_despawn(0)` mapping (npc.rs) / the same-tick
        // pool drop (the destroyer-family precedent, `npcs.rs`'s `:49971-49977`
        // retain): compacting the row leaves no death path to run.
        let talk_uid = app.talk_npc.and_then(|i| app.npcs.get(i)).map(|n| n.uid);
        let shop_uid = app.shop_npc.and_then(|i| app.npcs.get(i)).map(|n| n.uid);
        let minion_uid = app.minion_target_uid();
        // A02-0013: re-key the aiStyle-113 `ai[1]` pins to the compacted slots.
        let npc_uids: Vec<u32> = app.npcs.iter().map(|n| n.uid).collect();
        app.npcs.retain(|n| {
            !matches!(
                n.kind,
                NpcKind::CultistTablet | NpcKind::CultistDevote | NpcKind::CultistArcherBlue
            )
        });
        app.remap_npc_latches(talk_uid, shop_uid, minion_uid);
        crate::npc_buffs::remap_sticker_pins(&mut app.projectiles, &npc_uids, &app.npcs);
    }
}

/// `Main.UpdateTime`'s Moon-Lord block (`Main.cs:66808-66832`): the
/// countdown ticks down and at zero spawns the boss on the player closest
/// to `(maxTilesX / 2, worldSurface / 2) * 16` via `Player.FindClosest` over
/// the local seat plus `remote_players` (host / single-player only).
pub fn update_moon_lord_countdown(app: &mut App) {
    // S1-G-6: the MoonLordShake filter driver (`Main.cs:66812-66823`) runs
    // BEFORE the decrement, on the pre-decrement value, under `!Main.dedServ`
    // (the port is never a dedicated server). `intensity = clamp(sin((float)
    // countdown / 60f * 0.5f) * 2f, 0f, 1f) * (0.75f - 0.5f * ((float)
    // countdown / (float)max))` — the `Math.Sin` argument is float math and
    // the sine runs in double, cast back (`:66812-66813`). `UseIntensity`
    // persists while the filter is inactive; the activation gate follows the
    // countdown.
    if app.world.moon_lord_countdown > 0 {
        let cd = app.world.moon_lord_countdown as f32;
        let max = app.world.max_moon_lord_countdown as f32;
        let arg = cd / 60.0f32 * 0.5f32;
        let intensity =
            ((arg as f64).sin() as f32 * 2.0f32).clamp(0.0, 1.0) * (0.75f32 - 0.5f32 * (cd / max));
        app.filter_driver.moon_lord_shake_intensity = Some(intensity);
        app.filter_driver.moon_lord_shake_wanted = true;
    } else {
        app.filter_driver.moon_lord_shake_wanted = false;
    }
    if app.world.moon_lord_countdown <= 0 {
        return;
    }
    app.world.moon_lord_countdown -= 1;
    if app.world.moon_lord_countdown > 0 {
        return;
    }
    // c25303 — `Main.cs:66828` 's guard is `netMode != 1` (and
    // `NPC.SpawnOnPlayer` repeats it, `NPC.cs:81453`): a client only
    // decrements the counter — no local core, no For-the-Worthy draw and no
    // `Announcement.HasAwoken`.
    if app.is_client() {
        return;
    }
    // c25305 — `Main.cs:66830` calls `Player.FindClosest(new Vector2(maxTilesX / 2,
    // (float)worldSurface / 2f) * 16f, 0, 0)` (`Player.cs:4937-4962`): every
    // active, non-dead slot (the local seat plus `remote_players`) competes on
    // Manhattan distance to the world-centre target; the first active slot is
    // the fallback when every active player is dead. No player at all keeps
    // the world-centre stand-in.
    let (px, py) = closest_player_center(
        app,
        (app.world.width / 2) as f32 * TILE_PX,
        app.world.world_surface as f32 * 0.5 * TILE_PX,
    )
    .unwrap_or((
        app.world.width as f32 * TILE_PX * 0.5,
        app.world.world_surface as f32 * TILE_PX,
    ));
    // `NPC.SpawnOnPlayer`'s case-398 arm (`NPC.cs:81534`) is wrapped in
    // `if (!AnyNPCs(npcType))`: with a live core the countdown is consumed
    // silently — no second core and no `Announcement.HasAwoken`.
    if app
        .npcs
        .iter()
        .any(|n| n.kind == NpcKind::MoonLordCore && n.hp > 0)
    {
        return;
    }
    // c25304/c25306/c25307 — `NPC.cs:81537`: `NewNPC(..., (int)player2.Center.X,
    // (int)player2.Center.Y - 150, npcType)`; both centre axes truncate to int
    // BEFORE the offsets, and `NewNPC`'s `Bottom = (X, Y)` (`NPC.cs:81749`)
    // places the top-left at `(X - w/2, Y - h)`.
    let (w, h) = NpcKind::MoonLordCore.size();
    let mut core = Npc::new(
        NpcKind::MoonLordCore,
        (px as i32) as f32 - w * 0.5,
        ((py as i32) - 150) as f32 - h,
        1,
        0.0,
    );
    core.hp = core.max_hp;
    // S1-D-3: `SpawnOnPlayer` → `NewNPC` leaves `ai[0] = 0`
    // (`NPC.cs:81756`); the C#'s `localAI[3]` latch (`:41630-41635`) arms
    // `-1` on the FIRST AI tick — AFTER the roar's `Next(200)` draw
    // (`:41626`, the gate excludes only -1/2, so the spawn tick draws).
    // The port pre-armed `-1` + the latch, which skipped that draw and
    // desynced the stream from tick one. Both stay unset: the AI's own
    // latch arms the phase in the C#'s order.
    // `NPC.NewNPC`'s 200-slot cap (`NPC.cs:81742-81807`): `SpawnOnPlayer`
    // still spends the countdown and announces `Announcement.HasAwoken`
    // (`NPC.cs:81538`, outside the NewNPC call), but no core is created
    // when the slot search fails. A05-0073: `GetAvailableNPCSlot`'s
    // `CanBeReplacedByOtherNPCs` fallback (`:81799-81805`) overwrites a
    // replaceable row at the cap instead of skipping the core.
    crate::npc::place_new_npc(&mut app.npcs, core);
    // `NPC.cs:81731-81741` — `NewNPC`'s For-the-Worthy variant roll. The
    // countdown spawn runs inside `Main.UpdateTime` under
    // `Main.SwapRandom("UpdateTime")` (`Main.cs:18075-18078`, `:66825-66832`),
    // so the `Next(3)` rides the UpdateTime stream here, before the
    // announcement tail (draw-free).
    if app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
    {
        let _ = app.rngs.stream(crate::app::RngKey::UpdateTime).next_max(3);
    }
    // `NPC.cs:81538` — `SpawnOnPlayer`'s case-398 arm broadcasts
    // `Announcement.HasAwoken` over `Enemies.MoonLord` in
    // `ChatColors.BossOrEvent` (this is separate from `SpawnBoss`'s switch,
    // where 398 is silent). A09-0204: keyed host fan-out.
    crate::world_sim::npcs::announce_world_net(
        app,
        crate::chat::WireText::key(
            "Announcement.HasAwoken",
            vec![crate::chat::WireText::key("Enemies.MoonLord", Vec::new())],
        ),
        crate::chat::COLOR_BOSS_OR_EVENT,
    );
}

/// The synced peer's `Center` with its LIVE hitbox (`Player.cs:4953`:
/// `position.X + width / 2`), mount `PlayerSize` override / height boost
/// included via [`crate::net::PlayerNet::hitbox`] (AUDIT-5 C1024).
fn peer_center(p: &crate::net::PlayerNet) -> (f32, f32) {
    let (_, _, w, h) = p.hitbox();
    (p.x + w as f32 * 0.5, p.y + h as f32 * 0.5)
}

/// `Player.FindClosest(Position, 0, 0)` (`Player.cs:4937-4962`) over the
/// port's roster: the local seat (`app.player` in slot `app.local_id`) plus
/// the synced peers (`app.remote_players`, keyed by slot), scanned in slot
/// order. Manhattan distance of the player centre to `(tx, ty)`; the first
/// active slot is the fallback when every active player is dead.
fn closest_player_center(app: &App, tx: f32, ty: f32) -> Option<(f32, f32)> {
    let mut first_active: Option<(f32, f32)> = None;
    let mut best: Option<(f32, (f32, f32))> = None;
    for slot in 0..255u32 {
        let (px, py, dead) = if slot == app.local_id {
            match app.player.as_ref() {
                Some(p) => {
                    let (cx, cy) = p.center();
                    (cx, cy, p.dead)
                }
                None => continue,
            }
        } else {
            match app.remote_players.get(&slot) {
                Some(p) => {
                    let (cx, cy) = peer_center(p);
                    (cx, cy, p.dead)
                }
                None => continue,
            }
        };
        if first_active.is_none() {
            first_active = Some((px, py));
        }
        if !dead {
            let d = (px - tx).abs() + (py - ty).abs();
            let closer = match best {
                None => true,
                Some((bd, _)) => d < bd,
            };
            if closer {
                best = Some((d, (px, py)));
            }
        }
    }
    best.map(|(_, c)| c).or(first_active)
}

/// `NPC.AnyoneNearCultists` (`NPC.cs:81265-81288`): the 2500x1500
/// player-rect test around the cultist — the port reads the
/// `AncientCultist`'s live rect against every active player's
/// (`Main.player[i]`, `:81275-81286`): the host slot plus the peers.
pub fn anyone_near_cultists(app: &App) -> bool {
    // `NPC.FindFirstNPC(437)` (`NPC.cs:81267`) — the **Cultist Tablet**, not
    // the Lunatic Cultist boss (439). The port has no `active` flag; a row in
    // `app.npcs` with `hp > 0` is the live (active) tablet.
    let Some(c) = app
        .npcs
        .iter()
        .find(|n| n.kind == NpcKind::CultistTablet && n.hp > 0)
    else {
        return false;
    };
    let (ccx, ccy) = c.center();
    // `NPC.cs:81272-81281` — `Utils.CenteredRectangle(Center, (2500, 1500))`
    // = `Rectangle((int)(ccx - 1250), (int)(ccy - 750), 2500, 1500)`
    // (`Utils.cs:961-964`), the player's rect at `((int)px - 1250,
    // (int)py - 750, 2500, 1500)`, then XNA `Rectangle.Intersects`'s strict
    // integer edge overlap: both origins truncate to int first.
    let rx = (ccx - 1250.0) as i32;
    let ry = (ccy - 750.0) as i32;
    let near = |px: f32, py: f32| {
        let x = px as i32 - 1250;
        let y = py as i32 - 750;
        x < rx + 2500 && rx < x + 2500 && y < ry + 1500 && ry < y + 1500
    };
    let host_near = app.player.as_ref().is_some_and(|p| {
        let (cx, cy) = p.center();
        near(cx, cy)
    });
    host_near
        || app.remote_players.values().any(|p| {
            let (cx, cy) = peer_center(p);
            near(cx, cy)
        })
}

/// `WorldGen.cs:88259-88261`'s slot test: the tower's 20-tile vertical and
/// 10-tile horizontal clearance (`!Collision.SolidTiles(x-10, x+10, y-20,
/// y+15)`) plus the four `PlayerLOS` probes at `(x-10, y)`, `(x+10, y)`,
/// `(x-10, y-20)` and `(x+10, y-20)` (I9-10). `PlayerLOS` is a
/// visibility-from-the-player test, not tile emptiness, so it is a separate
/// gate here.
fn tower_slot_clear(
    world: &tr_core::World,
    tx: i32,
    ty: i32,
    players: &[(bool, f32, f32, f32, f32)],
) -> bool {
    // `WorldGen.cs:88261` — `!Collision.SolidTiles(x-10, x+10, y-20, y+15)`,
    // the faithful twin of `Collision.cs:3468-3501`: the OOB refusal, the
    // `!inActive()` and the `!tileSolidTop[type]` exclusions included.
    if tr_core::tree::solid_tiles(world, tx - 10, tx + 10, ty - 20, ty + 15) {
        return false;
    }
    // `:88261`'s four `PlayerLOS` refusals.
    !tr_core::tree::player_los(tx - 10, ty, players)
        && !tr_core::tree::player_los(tx + 10, ty, players)
        && !tr_core::tree::player_los(tx - 10, ty - 20, players)
        && !tr_core::tree::player_los(tx + 10, ty - 20, players)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    fn tower(kind: NpcKind) -> Npc {
        let mut n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
        n.hp = n.max_hp;
        n
    }

    #[test]
    fn b6d_all_four_towers_count_once_each() {
        // `WorldGen.UpdateLunarApocalypse` (`WorldGen.cs:88304-88323`):
        // each of the four tower types sets its OWN flag. The duplicate
        // `NebulaTower` arm left slot 2 (vortex) never set, so a live
        // Vortex pillar read as dead on every update.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.lunar_apocalypse_is_up = true;
        // The flags are raised by `TriggerLunarApocalypse` (`:88282`); the
        // update only ever clears them.
        app.world.tower_active_solar = true;
        app.world.tower_active_vortex = true;
        app.world.tower_active_nebula = true;
        app.world.tower_active_stardust = true;
        for kind in TOWER_ORDER {
            app.npcs.push(tower(kind));
        }
        update_lunar_apocalypse(&mut app);
        assert!(app.world.tower_active_solar, "517 counts");
        assert!(app.world.tower_active_vortex, "422 counts");
        assert!(app.world.tower_active_nebula, "507 counts");
        assert!(app.world.tower_active_stardust, "493 counts");
        assert!(
            app.world.lunar_apocalypse_is_up,
            "four standing towers never arm the doom"
        );
    }

    #[test]
    fn b6d_the_vortex_death_alone_never_arms_the_doom() {
        // The premature-doom witness: with Solar/Nebula/Stardust alive and
        // only the Vortex dead, `:88342`'s all-four gate must NOT fire.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.lunar_apocalypse_is_up = true;
        app.world.tower_active_solar = true;
        app.world.tower_active_vortex = true;
        app.world.tower_active_nebula = true;
        app.world.tower_active_stardust = true;
        for kind in [
            NpcKind::SolarTower,
            NpcKind::NebulaTower,
            NpcKind::StardustTower,
        ] {
            app.npcs.push(tower(kind));
        }
        update_lunar_apocalypse(&mut app);
        assert!(app.world.tower_active_solar);
        assert!(!app.world.tower_active_vortex, "the dead vortex clears");
        assert!(app.world.tower_active_nebula);
        assert!(app.world.tower_active_stardust);
        assert!(
            app.world.lunar_apocalypse_is_up,
            "three towers stand — no doom"
        );
    }

    #[test]
    fn b6d_all_four_down_arms_the_doom() {
        // `:88340-88342`: no tower and no Moon Lord part alive →
        // `StartImpendingDoom(3600)`.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.lunar_apocalypse_is_up = true;
        update_lunar_apocalypse(&mut app);
        assert!(!app.world.lunar_apocalypse_is_up);
        assert_eq!(app.world.moon_lord_countdown, NATURAL_COUNTDOWN);
    }

    #[test]
    fn b6d_a_living_moon_lord_part_holds_the_doom() {
        // `:88306-88308`/`:88340`: the core (398) alive keeps `flag` set —
        // the countdown must not re-arm while the boss fight runs.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.lunar_apocalypse_is_up = true;
        app.npcs.push(tower(NpcKind::MoonLordCore));
        update_lunar_apocalypse(&mut app);
        assert!(app.world.lunar_apocalypse_is_up, "the core holds the doom");
    }

    /// I9-11 — only the core (398) sets the "Moon Lord holds the doom"
    /// flag (`WorldGen.cs:88306-88308`); a surviving head/hand/free eye must
    /// NOT suppress `StartImpendingDoom`.
    #[test]
    fn i9_11_only_the_core_holds_the_doom_not_the_limbs() {
        for kind in [
            NpcKind::MoonLordHead,
            NpcKind::MoonLordHand,
            NpcKind::MoonLordFreeEye,
        ] {
            let mut app = flow_app(None, vec![], vec![]);
            app.world.lunar_apocalypse_is_up = true;
            app.npcs.push(tower(kind));
            update_lunar_apocalypse(&mut app);
            assert!(
                !app.world.lunar_apocalypse_is_up,
                "{kind:?} must not hold the doom (only case 398 does)"
            );
            assert_eq!(app.world.moon_lord_countdown, NATURAL_COUNTDOWN);
        }
    }

    /// I9-10 — `WorldGen.cs:88261`'s four `PlayerLOS` probes: a slot that is
    /// solid-free but visible to the player is refused.
    #[test]
    fn i9_10_the_slot_test_refuses_the_four_player_los_probes() {
        let w = World::new("t".into(), 200, 200);
        // Far away: no LOS, empty tiles -> clear.
        let far = [(true, 99999.0, 99999.0, 20.0, 42.0)];
        assert!(tower_slot_clear(&w, 100, 100, &far));
        // Player centred on the (x-10, y) probe: `player_los` must refuse.
        let players = [(
            true,
            90.0 * 16.0 + 8.0 - 10.0,
            100.0 * 16.0 + 8.0 - 21.0,
            20.0,
            42.0,
        )];
        assert!(!tower_slot_clear(&w, 100, 100, &players));
        // Player centred on the (x-10, y-20) probe.
        let players = [(
            true,
            90.0 * 16.0 + 8.0 - 10.0,
            80.0 * 16.0 + 8.0 - 21.0,
            20.0,
            42.0,
        )];
        assert!(!tower_slot_clear(&w, 100, 100, &players));
    }

    /// I9-8 — `TriggerLunarApocalypse` ends with `MessageLunarApocalypse()`
    /// (`WorldGen.cs:88286`): the four pillars raise, then the 43 line
    /// ("Celestial creatures are invading!") broadcasts in BossOrEvent.
    #[test]
    fn i9_8_the_trigger_broadcasts_the_first_pillar_message() {
        let mut world = World::new("t".into(), 200, 200);
        let mut npcs = Vec::new();
        let mut rng = UnifiedRandom::new(7);
        let mut chat = crate::chat::ChatMonitor::default();
        trigger_lunar_apocalypse(&mut world, &mut npcs, &[], &mut rng, &mut chat, None, false);
        assert!(world.lunar_apocalypse_is_up);
        assert_eq!(
            chat.messages.last().map(|m| (m.text.clone(), m.color)),
            Some((crate::lang::misc(43), crate::chat::COLOR_BOSS_OR_EVENT)),
            "the four-pillar line is Lang.misc[43] in BossOrEvent"
        );
    }

    /// I9-5 — one down pillar shifts to `Lang.misc[44]`.
    #[test]
    fn i9_5_the_pillar_messages_are_the_localization_rows() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world.lunar_apocalypse_is_up = true;
        app.world.tower_active_solar = true;
        app.world.tower_active_vortex = true;
        app.world.tower_active_nebula = true;
        app.world.tower_active_stardust = false;
        message_lunar_apocalypse(&app.world, &mut app.chat, None, false);
        let last = app.chat.messages.last().expect("a broadcast");
        assert_eq!(last.text, crate::lang::misc(44));
        assert_eq!(last.color, crate::chat::COLOR_BOSS_OR_EVENT);
    }

    /// I9-7 — `StartImpendingDoom` broadcasts `Lang.misc[52]` in
    /// `ChatColors.World` (`WorldGen.cs:88352`), not the invented cold line.
    #[test]
    fn i9_7_impending_doom_uses_misc_52_and_world_colour() {
        let mut app = flow_app(None, vec![], vec![]);
        start_impending_doom(&mut app, NATURAL_COUNTDOWN);
        let last = app.chat.messages.last().expect("a broadcast");
        assert_eq!(last.text, crate::lang::misc(52));
        assert_eq!(last.color, crate::chat::COLOR_WORLD);
        assert_eq!(app.world.moon_lord_countdown, NATURAL_COUNTDOWN);
        assert!(!app.world.lunar_apocalypse_is_up);
    }

    /// C0570 — `WorldGen.StartImpendingDoom` (`WorldGen.cs:88353-88356`):
    /// `if (Main.netMode != 1) GetRidOfCultists();`. A client keeps the
    /// cultist rows (and their slot indices) until the host's `23` removals
    /// arrive; single-player/host still drops them locally.
    #[test]
    fn a5_c0570_start_impending_doom_keeps_cultists_on_client() {
        let mut app = flow_app(None, vec![], vec![]);
        let server = crate::net::Server::start(0, String::new()).expect("ephemeral bind");
        let addr = server.addr().to_string();
        app.net = crate::app::NetRole::Client(
            crate::net::Client::connect(&addr).expect("loopback connect"),
        );
        for kind in [
            NpcKind::CultistTablet,
            NpcKind::CultistDevote,
            NpcKind::CultistArcherBlue,
        ] {
            app.npcs.push(Npc::new(kind, 100.0, 100.0, 1, 0.0));
        }
        start_impending_doom(&mut app, NATURAL_COUNTDOWN);
        assert_eq!(
            app.npcs.len(),
            3,
            "a client leaves GetRidOfCultists to the host's NPC removals"
        );
        // Control: single-player (netMode 0) removes them locally.
        let mut sp = flow_app(None, vec![], vec![]);
        for kind in [NpcKind::CultistTablet, NpcKind::CultistArcherBlue] {
            sp.npcs.push(Npc::new(kind, 100.0, 100.0, 1, 0.0));
        }
        start_impending_doom(&mut sp, NATURAL_COUNTDOWN);
        assert!(sp.npcs.is_empty(), "SP drops the cultists (GetRidOfCultists)");
    }

    /// a20-s15-2 — `Collision.SolidTiles`' bounds refusal
    /// (`Collision.cs:3468-3501`): a clearance box reaching past the world
    /// edge counts as solid, so the slot is refused (the old inline scan
    /// silently skipped the out-of-bounds cells instead).
    #[test]
    fn a20_s15_2_the_slot_test_refuses_an_out_of_bounds_box() {
        let w = World::new("t".into(), 200, 200);
        let far = [(true, 99999.0, 99999.0, 20.0, 42.0)];
        assert!(!tower_slot_clear(&w, 5, 100, &far), "x-10 < 0 refuses");
        assert!(!tower_slot_clear(&w, 195, 100, &far), "x+10 >= width refuses");
    }

    /// a20-s15-4 — `SpawnOnPlayer`'s `if (!AnyNPCs(398))`
    /// (`NPC.cs:81534-81539`): a live core swallows the countdown spawn and
    /// its `Announcement.HasAwoken` line.
    #[test]
    fn a20_s15_4_a_live_core_swallows_the_countdown_spawn() {
        let mut app = flow_app(None, vec![], vec![]);
        app.npcs.push(tower(NpcKind::MoonLordCore));
        let before = app.chat.messages.len();
        app.world.moon_lord_countdown = 1;
        app.world.max_moon_lord_countdown = NATURAL_COUNTDOWN;
        update_moon_lord_countdown(&mut app);
        assert_eq!(
            app.npcs
                .iter()
                .filter(|n| n.kind == NpcKind::MoonLordCore)
                .count(),
            1,
            "no second core"
        );
        assert_eq!(app.chat.messages.len(), before, "no awoken line");
        assert_eq!(app.world.moon_lord_countdown, 0, "the countdown is spent");
    }

    /// c2796 — `NPC.cs:81731-81741`: `NPC.NewNPC` rolls
    /// `Main.getGoodWorld && Main.rand.Next(3)` once per spawn.
    /// `TriggerLunarApocalypse` runs from `NPC.checkDead` under the
    /// `UpdateNPCs` swap, so each of the four tower spawns pays one draw on
    /// the caller's stream, in C# order (after that tower's placement draws).
    #[test]
    fn c2796_ftw_tower_spawns_draw_next_3_in_order() {
        let mut world = World::new("t".into(), 200, 200);
        world
            .seeds
            .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let mut npcs = Vec::new();
        let mut rng = UnifiedRandom::new(7);
        let mut chat = crate::chat::ChatMonitor::default();
        trigger_lunar_apocalypse(&mut world, &mut npcs, &[], &mut rng, &mut chat, None, false);
        assert_eq!(npcs.len(), 4, "four towers");
        // Replay the C# draw order for this 200x200 world: the no-surface arm
        // (worldSurface 50) draws jitter + both y ranges, no players lets the
        // first attempt succeed, then `NewNPC` draws Next(3).
        let mut expected = UnifiedRandom::new(7);
        for pool_len in [4, 3, 2, 1] {
            let _ = expected.next_max(pool_len);
        }
        for _ in 0..4 {
            let _ = expected.next_range(-100, 101);
            let _ = expected.next_range(50, 50);
            let _ = expected.next_range(90, 90);
            let _ = expected.next_max(3);
        }
        assert_eq!(rng, expected, "one Next(3) per tower spawn (NPC.cs:81731)");

        // Control: without FOR_THE_WORTHY no extra Next(3) is drawn.
        let mut world = World::new("t".into(), 200, 200);
        let mut npcs = Vec::new();
        let mut rng = UnifiedRandom::new(7);
        let mut chat = crate::chat::ChatMonitor::default();
        trigger_lunar_apocalypse(&mut world, &mut npcs, &[], &mut rng, &mut chat, None, false);
        assert_eq!(npcs.len(), 4, "four towers");
        let mut expected = UnifiedRandom::new(7);
        for pool_len in [4, 3, 2, 1] {
            let _ = expected.next_max(pool_len);
        }
        for _ in 0..4 {
            let _ = expected.next_range(-100, 101);
            let _ = expected.next_range(50, 50);
            let _ = expected.next_range(90, 90);
        }
        assert_eq!(rng, expected, "no getGoodWorld draw outside FTW");
    }

    /// c2796 — the Moon Lord core spawn (`NPC.SpawnOnPlayer` -> `NewNPC`,
    /// `Main.cs:66825-66832`) pays the For-the-Worthy `Next(3)` on the
    /// `UpdateTime` stream (`Main.UpdateTime` runs under
    /// `Main.SwapRandom("UpdateTime")`, `Main.cs:18075-18078`).
    #[test]
    fn c2796_ftw_core_spawn_draws_next_3_on_update_time() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world
            .seeds
            .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        app.world.moon_lord_countdown = 1;
        app.world.max_moon_lord_countdown = NATURAL_COUNTDOWN;
        let mut expected = app.rngs.stream(crate::app::RngKey::UpdateTime).clone();
        let _ = expected.next_max(3);
        update_moon_lord_countdown(&mut app);
        assert!(
            app.npcs.iter().any(|n| n.kind == NpcKind::MoonLordCore),
            "the core spawned"
        );
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            expected,
            "one Next(3) on UpdateTime (NPC.cs:81731)"
        );

        // Control: a non-FTW world draws nothing on the UpdateTime stream.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.moon_lord_countdown = 1;
        app.world.max_moon_lord_countdown = NATURAL_COUNTDOWN;
        let expected = app.rngs.stream(crate::app::RngKey::UpdateTime).clone();
        update_moon_lord_countdown(&mut app);
        assert!(app.npcs.iter().any(|n| n.kind == NpcKind::MoonLordCore));
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            expected,
            "no getGoodWorld draw outside FOR_THE_WORTHY"
        );
    }

    /// c25297 — `NPC.NewNPC`'s 200-slot cap (`NPC.cs:81742-81807`): the four
    /// tower spawns and the Moon Lord core spawn are skipped when every slot
    /// is occupied, while the post-loop flags/shields/message and the core's
    /// `Announcement.HasAwoken` (`NPC.cs:81538`) still run and the
    /// For-the-Worthy roll (`NPC.cs:81731-81741`, before the slot search)
    /// still draws.
    #[test]
    fn c25297_full_npc_cap_skips_the_lunar_spawns() {
        let mut world = World::new("t".into(), 200, 200);
        world
            .seeds
            .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let mut npcs: Vec<Npc> = (0..200).map(|_| tower(NpcKind::SolarTower)).collect();
        let mut rng = UnifiedRandom::new(7);
        let mut chat = crate::chat::ChatMonitor::default();
        trigger_lunar_apocalypse(&mut world, &mut npcs, &[], &mut rng, &mut chat, None, false);
        assert_eq!(npcs.len(), 200, "the tower spawns observe the 200 cap");
        assert!(world.lunar_apocalypse_is_up);
        assert_eq!(
            chat.messages.last().map(|m| m.text.clone()),
            Some(crate::lang::misc(43)),
            "the post-loop message still fires"
        );
        // The FTW Next(3) happens at the head of NewNPC, before the slot
        // search: four draws still ride the caller's stream.
        let mut expected = UnifiedRandom::new(7);
        for pool_len in [4, 3, 2, 1] {
            let _ = expected.next_max(pool_len);
        }
        for _ in 0..4 {
            let _ = expected.next_range(-100, 101);
            let _ = expected.next_range(50, 50);
            let _ = expected.next_range(90, 90);
            let _ = expected.next_max(3);
        }
        assert_eq!(rng, expected, "the FTW roll still draws when the cap is full");

        let mut app = flow_app(None, vec![], vec![]);
        app.npcs = (0..200).map(|_| tower(NpcKind::SolarTower)).collect();
        app.world.moon_lord_countdown = 1;
        app.world.max_moon_lord_countdown = NATURAL_COUNTDOWN;
        let before = app.chat.messages.len();
        update_moon_lord_countdown(&mut app);
        assert_eq!(app.npcs.len(), 200, "no core past the 200 cap");
        assert_eq!(app.world.moon_lord_countdown, 0, "the countdown is spent");
        assert_eq!(
            app.chat.messages.len(),
            before + 1,
            "the announcement still fires outside NewNPC (NPC.cs:81538)"
        );
    }

    /// A05-0073 — `NPC.NewNPC` -> `GetAvailableNPCSlot` (`NPC.cs:81776-81807`):
    /// a free slot appends first; at the 200-NPC cap the first
    /// `CanBeReplacedByOtherNPCs` row is overwritten in place, and only when
    /// no row is replaceable is the spawn skipped (`:81773`). Covers the four
    /// towers and the 398 core spawn.
    #[test]
    fn a05_0073_full_npc_cap_replaces_a_replaceable_row() {
        // 198 zombies + 1 replaceable bunny = 199 live rows: the first tower
        // appends at the free slot, the second overwrites the bunny, the last
        // two find no slot.
        let mut world = World::new("t".into(), 200, 200);
        let mut npcs: Vec<Npc> = (0..198).map(|_| tower(NpcKind::Zombie)).collect();
        let mut bunny = Npc::new(NpcKind::Bunny, 50.0, 50.0, 1, 0.0);
        bunny.can_be_replaced_by_other_npcs = true;
        npcs.push(bunny);
        let mut rng = UnifiedRandom::new(7);
        let mut chat = crate::chat::ChatMonitor::default();
        trigger_lunar_apocalypse(&mut world, &mut npcs, &[], &mut rng, &mut chat, None, false);
        assert_eq!(npcs.len(), 200, "one append + one in-place overwrite");
        assert!(
            !npcs.iter().any(|n| n.kind == NpcKind::Bunny),
            "the replaceable row is evicted"
        );
        assert_eq!(
            npcs.iter().filter(|n| TOWER_ORDER.contains(&n.kind)).count(),
            2,
            "free slot first, then the replaceable slot"
        );

        // 199 zombies + 1 replaceable bunny = the full 200 rows: the first
        // tower overwrites the bunny, the rest are skipped. Without a
        // replaceable row the cap still skips every tower
        // (`c25297_full_npc_cap_skips_the_lunar_spawns`).
        let mut world = World::new("t".into(), 200, 200);
        let mut npcs: Vec<Npc> = (0..199).map(|_| tower(NpcKind::Zombie)).collect();
        let mut bunny = Npc::new(NpcKind::Bunny, 50.0, 50.0, 1, 0.0);
        bunny.can_be_replaced_by_other_npcs = true;
        npcs.push(bunny);
        let mut rng = UnifiedRandom::new(7);
        let mut chat = crate::chat::ChatMonitor::default();
        trigger_lunar_apocalypse(&mut world, &mut npcs, &[], &mut rng, &mut chat, None, false);
        assert_eq!(npcs.len(), 200);
        assert!(!npcs.iter().any(|n| n.kind == NpcKind::Bunny));
        assert_eq!(
            npcs.iter().filter(|n| TOWER_ORDER.contains(&n.kind)).count(),
            1,
            "the replaceable row is overwritten in place"
        );

        // The 398 core spawn (`update_moon_lord_countdown`): same fallback.
        let mut app = flow_app(None, vec![], vec![]);
        app.npcs = (0..199).map(|_| tower(NpcKind::Zombie)).collect();
        let mut bunny = Npc::new(NpcKind::Bunny, 50.0, 50.0, 1, 0.0);
        bunny.can_be_replaced_by_other_npcs = true;
        app.npcs.push(bunny);
        app.world.moon_lord_countdown = 1;
        app.world.max_moon_lord_countdown = NATURAL_COUNTDOWN;
        update_moon_lord_countdown(&mut app);
        assert_eq!(app.npcs.len(), 200, "the core overwrites the replaceable row");
        assert!(app.npcs.iter().any(|n| n.kind == NpcKind::MoonLordCore));
        assert!(!app.npcs.iter().any(|n| n.kind == NpcKind::Bunny));
    }

    fn with_player(x: f32, y: f32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = x;
        p.y = y;
        app.player = Some(p);
        app
    }

    /// c25303 — `Main.cs:66828` 's `netMode != 1`: a client decrements the
    /// countdown to zero but never spawns a local Moon Lord core, pays no
    /// For-the-Worthy draw and posts no `Announcement.HasAwoken`
    /// (`NPC.SpawnOnPlayer` repeats the guard, `NPC.cs:81453`).
    #[test]
    fn c25303_the_countdown_spawn_tail_is_host_only() {
        let mut app = flow_app(None, vec![], vec![]);
        let server = crate::net::Server::start(0, String::new()).expect("ephemeral bind");
        let addr = server.addr().to_string();
        app.net = crate::app::NetRole::Client(
            crate::net::Client::connect(&addr).expect("loopback connect"),
        );
        app.world
            .seeds
            .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        app.world.moon_lord_countdown = 1;
        app.world.max_moon_lord_countdown = NATURAL_COUNTDOWN;
        let expected = app.rngs.stream(crate::app::RngKey::UpdateTime).clone();
        let before = app.chat.messages.len();
        update_moon_lord_countdown(&mut app);
        assert_eq!(
            app.world.moon_lord_countdown, 0,
            "the client still decrements"
        );
        assert!(
            !app.npcs.iter().any(|n| n.kind == NpcKind::MoonLordCore),
            "a client spawns no local core"
        );
        assert_eq!(
            app.chat.messages.len(),
            before,
            "no awoken line on a client"
        );
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            expected,
            "a client draws no For-the-Worthy Next(3)"
        );
    }

    /// c25304/c25306/c25307 — `NPC.cs:81537`: `(int)player2.Center.X`,
    /// `(int)player2.Center.Y - 150`, then `NewNPC`'s `Bottom = (X, Y)`
    /// (`NPC.cs:81749`) → `(trunc(cx) - w/2, trunc(cy) - 150 - h)`.
    #[test]
    fn c25304_the_core_spawn_truncates_the_player_center() {
        let mut app = with_player(100.25, 200.25);
        let (cx, cy) = app.player.as_ref().expect("player").center();
        let (w, h) = NpcKind::MoonLordCore.size();
        app.world.moon_lord_countdown = 1;
        app.world.max_moon_lord_countdown = NATURAL_COUNTDOWN;
        update_moon_lord_countdown(&mut app);
        let core = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::MoonLordCore)
            .expect("core");
        assert_eq!(core.x, (cx as i32) as f32 - w * 0.5);
        assert_eq!(core.y, ((cy as i32) - 150) as f32 - h);
        assert_ne!(core.x, cx - w * 0.5, "the fractional centre was the bug");
    }

    /// c25305 — `Main.cs:66830` → `Player.FindClosest` (`Player.cs:4937-4962`):
    /// the nearest active, non-dead slot of the whole roster (local seat plus
    /// `remote_players`); a dead peer is skipped.
    #[test]
    fn c25305_find_closest_reads_remote_players() {
        let mut app = with_player(5000.0, 5000.0);
        app.remote_players.insert(
            3,
            crate::net::PlayerNet {
                id: 3,
                x: 40.0,
                y: 60.0,
                ..Default::default()
            },
        );
        app.world.moon_lord_countdown = 1;
        app.world.max_moon_lord_countdown = NATURAL_COUNTDOWN;
        update_moon_lord_countdown(&mut app);
        let core = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::MoonLordCore)
            .expect("core");
        let (w, h) = NpcKind::MoonLordCore.size();
        let px = (40.0 + crate::player::WIDTH * 0.5) as i32;
        let py = (60.0 + crate::player::HEIGHT * 0.5) as i32;
        assert_eq!(core.x, px as f32 - w * 0.5, "the nearer peer is the target");
        assert_eq!(core.y, (py - 150) as f32 - h);

        // A dead peer is skipped (`active && !dead`): the local seat wins.
        let mut app = with_player(100.25, 200.25);
        app.remote_players.insert(
            3,
            crate::net::PlayerNet {
                id: 3,
                x: 40.0,
                y: 60.0,
                dead: true,
                ..Default::default()
            },
        );
        let (cx, cy) = app.player.as_ref().expect("player").center();
        app.world.moon_lord_countdown = 1;
        app.world.max_moon_lord_countdown = NATURAL_COUNTDOWN;
        update_moon_lord_countdown(&mut app);
        let core = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::MoonLordCore)
            .expect("core");
        assert_eq!(core.x, (cx as i32) as f32 - w * 0.5);
        assert_eq!(core.y, ((cy as i32) - 150) as f32 - h);
    }

    /// c25308/c25309/c25310 — `NPC.cs:81272-81281` + `Utils.cs:961-964`: the
    /// tablet rect origin is `(int)(ccx - 1250)` and the player rect
    /// `(int)px - 1250`, then XNA's strict integer `Rectangle.Intersects`.
    /// Centres 1000.5 / 3500.5 give rect.X = -249 (Right = 2251) and
    /// r.X = 2250 → true (the old float `|dx| < 2500.0` said false).
    #[test]
    fn c25308_anyone_near_cultists_uses_the_c_sharp_int_rects() {
        let mut app = flow_app(None, vec![], vec![]);
        let (tw, th) = NpcKind::CultistTablet.size();
        let cultist = Npc::new(
            NpcKind::CultistTablet,
            1000.5 - tw * 0.5,
            1000.5 - th * 0.5,
            1,
            0.0,
        );
        app.npcs.push(cultist);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 3500.5 - crate::player::WIDTH * 0.5;
        p.y = 1000.5 - crate::player::HEIGHT * 0.5;
        app.player = Some(p);
        assert!(
            anyone_near_cultists(&app),
            "the 0.5-fraction boundary intersects in C#"
        );
        // One pixel further right: r.X = 2251 == rect.Right → strict '<' fails.
        if let Some(p) = app.player.as_mut() {
            p.x += 1.0;
        }
        assert!(
            !anyone_near_cultists(&app),
            "px 3501.5 -> r.X 2251, no overlap"
        );
    }

    /// C1024 — player centres in `FindClosest` / `AnyoneNearCultists` use the
    /// live hitbox (`Player.cs:4953` `position.X + width/2`): a peer on the
    /// Bat mount (PlayerSize override 20x18) and a resized local player both
    /// centre on their own width/height instead of the 20x42 constants.
    #[test]
    fn a5_c1024_player_centers_use_live_hitbox() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut flags = crate::net::BitsByte::default();
        flags.set(7, true); // mount.Active
        app.remote_players.insert(
            3,
            crate::net::PlayerNet {
                id: 3,
                x: 100.0,
                y: 100.0,
                mount_type: 56, // Bat: 20x18 PlayerSize delegate
                control_flags_b: flags,
                ..Default::default()
            },
        );
        let (cx, cy) = closest_player_center(&app, 0.0, 0.0).expect("peer centre");
        assert_eq!((cx, cy), (110.0, 109.0), "centre uses live 20x18 hitbox");

        // `AnyoneNearCultists`: tablet centre (1000.5, 1000.5); the vertical
        // rect edge is at 1750. Old constant centre 1735+21=1756 (outside);
        // live Bat centre 1735+9=1744 (inside).
        let mut app = flow_app(None, vec![], vec![]);
        let (tw, th) = NpcKind::CultistTablet.size();
        app.npcs.push(Npc::new(
            NpcKind::CultistTablet,
            1000.5 - tw * 0.5,
            1000.5 - th * 0.5,
            1,
            0.0,
        ));
        app.remote_players.insert(
            3,
            crate::net::PlayerNet {
                id: 3,
                x: 990.0,
                y: 1735.0,
                mount_type: 56,
                control_flags_b: flags,
                ..Default::default()
            },
        );
        assert!(
            anyone_near_cultists(&app),
            "mounted peer centre uses the live 18px height"
        );

        // Local seat: `p.center()` reads the live width/height too.
        let mut app = flow_app(None, vec![], vec![]);
        app.npcs.push(Npc::new(
            NpcKind::CultistTablet,
            1000.5 - tw * 0.5,
            1000.5 - th * 0.5,
            1,
            0.0,
        ));
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 990.0;
        p.y = 1740.0;
        p.width = 8.0;
        p.height = 14.0;
        app.player = Some(p);
        assert!(
            anyone_near_cultists(&app),
            "host centre uses the live 8x14 hitbox"
        );
    }
}
