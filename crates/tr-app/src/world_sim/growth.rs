//! The world-growth pass (`WorldGen.UpdateWorld`, see `tr_core::growth` for
//! the source map): the 60 Hz fixed step over the rate loops — the herb
//! growth rides the overground picks. The vines/moss and the biome spread
//! are M7-GROWTH-2.
//!
//! The draws ride the `UpdateWorldGen` named stream (`Main.SwapRandom`'s
//! stage key: under the C# swap `WorldGen.genRand` == `Main.rand`,
//! `Main.cs:18082` + `WorldGen.cs:4349`). The stream is continuous across
//! frames exactly like `Main.rand` — the old per-frame
//! `growth_rng`-copy + `next_seed_in_place` reseed ritual is gone with the
//! bridge field.

use crate::app::{App, RngKey};
use glam::Vec2;
use tr_core::UnifiedRandom;
use tr_core::World;

/// `WorldGen.SpawnStormLightning()` (`WorldGen.cs:72666-72726`), called
/// from `WorldGen.UpdateWorld` (`WorldGen.cs:72263`) at `:72303` BEFORE
/// `GetWorldUpdateRate`'s
/// early return. The damaging bolt (1091, 500 damage) was fully ported in
/// `storm_lightning.rs` but had no production caller; this binds it to the
/// growth tick on the `UpdateWorldGen` stream (the C# `Main.rand` swap,
/// `Main.cs:18082`).
fn spawn_storm_lightning_tick(app: &mut App) {
    // `:72668-72676`: the seed/weather gates are cheap and run BEFORE the
    // expensive `AnyDanger` NPC scan, player roster and 1000-slot bolt scan
    // (AUDIT-5 C0566).
    let no_lightning = app
        .world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::NO_LIGHTNING);
    let more_lightning = app
        .world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::MORE_LIGHTNING);
    if no_lightning && !more_lightning {
        return;
    }
    let flag = more_lightning && !no_lightning;
    let storming = app.wind.storming;
    let raining = app.rain.is_it_raining();
    if !storming && (!flag || !raining) {
        return;
    }
    let inputs = crate::storm_lightning::StormInputs {
        no_lightning,
        more_lightning,
        storming,
        raining,
        cloud_alpha: app.rain.cloud_alpha(),
        // `NPC.AnyDanger()` (`NPC.cs:81218-81262`, the default
        // `quickBossNPCCheck: false` walk): the countdown/invasion/moon/DD2
        // flags, then `npc.boss || NPCID.Sets.DangerThatPreventsOtherDangers`
        // over every live slot. The shared `world_sim::npcs::any_danger` is
        // that same fold — the old inline 8-kind `revenge::BOSS_KINDS` scan
        // missed the 13 boss rows, the 4 towers and the EoW segments/Martian
        // probe set (so `SpawnStormLightning`'s interval stayed 150 instead
        // of 225, `WorldGen.cs:72677-72679`).
        any_danger: crate::world_sim::npcs::any_danger(app),
        wind_speed_current: app.wind.speed_current,
    };
    // A05-0066 — `Main.player[0..255]`: the local seat plus the synced remote
    // peers, in ascending slot order (`WorldGen.cs:72693-72725`).
    let players = storm_strike_players(app);
    let bolts: Vec<Vec2> = app
        .projectiles
        .slots()
        .iter()
        .filter(|p| p.active && p.kind == crate::storm_lightning::STORM_LIGHTNING)
        .map(|p| Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5))
        .collect();
    let spawned = crate::storm_lightning::spawn_storm_lightning(
        &app.world,
        inputs,
        &players,
        &bolts,
        app.rngs.stream(RngKey::UpdateWorldGen),
    );
    let owner = app.local_id as u8;
    for s in spawned {
        // `NewProjectile` centres the 16×16 box (`Projectile.cs:10943-10944`), so
        // the pool seam takes the top-left; `ai0 = -1` (no lock), `ai1 = 0`,
        // and `ai2` is the `Next(MaxFloatInt+1)` shape seed. The C# bolts
        // spawn with owner `Main.myPlayer` (`WorldGen.cs:72820`).
        if let Some(slot) = app.projectiles.spawn_with_data_ai_owned(
            crate::storm_lightning::STORM_LIGHTNING,
            owner,
            s.center.x - 8.0,
            s.center.y - 8.0,
            0.0,
            0.0,
            500,
            0.0,
            -1.0,
            0.0,
        ) {
            app.projectiles.slots_mut()[slot].ai[2] = s.seed as f32;
        }
    }
}

/// A05-0066 — the `Main.player[0..255]` roster for `WorldGen.SpawnStormLightning`
/// (`WorldGen.cs:72693-72725`): the local seat (`app.local_id`, zones and afk
/// from the scene scan and live player) plus the synced peers (`app.remote_players`),
/// sorted by ascending slot like the C# `for (i = 0; i < 255; i++)` loops (the
/// strike roll `Main.rand.Next(num4)` runs in slot order). Remote fields come
/// from `PlayerNet`: `center`/`vx`/`dead` from `13 PlayerState`, `ZoneRain`
/// (`zone3[6]`, `Player.cs:3678-3688`) and `ZoneSnow` (`zone1[5]`, `:3474-3484`)
/// from `36 SyncPlayerZone` (`MessageBuffer.cs:2262-2267`), `sleeping` from
/// `bitsByte29[0]` (`NetMessage.cs:487`), the held fishing pole from the synced
/// `5` inventory at `selected`. `afkCounter` is not on the wire (only
/// `Player.Update` ticks it, `Player.cs:25678-25687`); the unsimulated peer
/// reads 0 (the conservative non-AFK value).
fn storm_strike_players(app: &App) -> Vec<crate::storm_lightning::StrikePlayer> {
    let mut slots: Vec<(u32, crate::storm_lightning::StrikePlayer)> = Vec::new();
    if let Some(p) = app.player.as_ref() {
        slots.push((
            app.local_id,
            crate::storm_lightning::StrikePlayer {
                active: true,
                dead: p.dead,
                center: Vec2::new(p.x + p.width * 0.5, p.y + p.height * 0.5),
                vx: p.vx,
                zone_rain: app.scene_metrics.zone_rain,
                zone_snow: app.scene_metrics.zone_snow,
                afk_counter: p.afk_counter,
                sleeping: p.sleeping,
                holding_fishing_pole: crate::registry::get(p.held_item_kind)
                    .is_some_and(|d| d.fishing_pole > 0),
            },
        ));
    }
    for (&id, peer) in &app.remote_players {
        if id == app.local_id || id >= 255 {
            continue;
        }
        let (_, _, w, h) = peer.hitbox();
        let held_slot = (peer.selected as u8).min(58);
        let held = peer
            .inventory
            .get(&(held_slot as i16))
            .filter(|it| it.kind > 0 && it.stack > 0)
            .map_or(0, |it| it.kind);
        slots.push((
            id,
            crate::storm_lightning::StrikePlayer {
                active: true,
                dead: peer.dead,
                center: Vec2::new(peer.x + w as f32 * 0.5, peer.y + h as f32 * 0.5),
                vx: peer.vx,
                zone_rain: peer.zone.zone3.get(6),
                zone_snow: peer.zone.zone1.get(5),
                afk_counter: 0,
                sleeping: peer.control_flags_d.get(0),
                holding_fishing_pole: crate::registry::get(held as u16)
                    .is_some_and(|d| d.fishing_pole > 0),
            },
        ));
    }
    slots.sort_unstable_by_key(|(slot, _)| *slot);
    slots.into_iter().map(|(_, p)| p).collect()
}

/// `WorldGen.StartHardmode`'s runner half (`WorldGen.cs:31879`,
/// `initializeHardMode`): the
/// hardmode switch runs `initializeHardMode` — usually the caller's active
/// stream. The production WoF-death call (`NPC.cs:80442`) runs inside
/// `Main.SwapRandom("UpdateNPCs")` (`Main.cs:18047`), so `start_hardmode`
/// draws `UpdateNpcs` (AUDIT-5 C0565); the growth-phase forced/env path
/// (`update_growth`) draws `UpdateWorldGen`. W4-g69 retire sweep: the evil flavour is
/// `world.crimson` read inside `initialize_hard_mode` (the C# `GERunner`
/// reads the `WorldGen.crimson` static, `WorldGen.cs:77308`) — the old
/// seed-high-bit `corruption` re-derivation (the `roll_crimson` stand-in)
/// ignored the UI evil pick and the drunk dawn flip.
pub(crate) fn run_hardmode_init(world: &mut World, rng: &mut UnifiedRandom) {
    tr_core::spread::initialize_hard_mode(world, rng);
}

/// `WorldGen.StartHardmode(bool force = false)` (`WorldGen.cs:32011-32029`) —
/// the whole entry, not just the runner half: the `netMode == 1 ||
/// (hardMode && !force)` early-return (`:32013-32016`, so a repeat call is a
/// no-op), the switch (`:32017`), `initializeHardMode`'s strip walk
/// (`:31879-32009`), then the follow-up broadcast — `Lang.misc[15]` ("The
/// ancient spirits of light and dark have been released.", `:32021`),
/// progression event 9 (`:32022`) and the host section reset
/// (`Netplay.ResetSections`, `:32023-32026`). Returns whether it actually ran.
///
/// Deviation: the C# runs the transform on a background thread
/// (`TransformWorldOnBackgroundThread`, `:32031-32052`) with the chat/achievement
/// follow-up queued to the main thread; the port transforms inline, so the
/// follow-up lands in the same call. `TryProtectingSpawnedItems`/`UndoSpawnedItemProtection`
/// (`:32018`/`:32027`) have no ported consumer (no item-protection state).
pub(crate) fn start_hardmode(app: &mut App) -> bool {
    start_hardmode_force(app, false)
}

/// [`start_hardmode`] with the explicit C# `force` argument (`:32011`).
pub(crate) fn start_hardmode_force(app: &mut App, force: bool) -> bool {
    // `WorldGen.cs:32013`: `if (Main.netMode == 1 || (Main.hardMode && !force)) return;`
    if app.is_client() || (app.world.hard_mode && !force) {
        return false;
    }
    app.world.hard_mode = true;
    // A05-C0565: `NPC.cs:80442` runs inside `SwapRandom("UpdateNPCs")`
    // (`Main.cs:18047`), so C# `Main.rand`/`genRand` is the UpdateNPCs stream.
    run_hardmode_init(&mut app.world, app.rngs.stream(RngKey::UpdateNpcs));
    // A09-0204 / `WorldGen.cs:32021`: `ChatHelper.BroadcastChatMessage(
    // NetworkText.FromKey(Lang.misc[15].Key), ChatColors.World)` — keyed
    // host fan-out.
    crate::world_sim::npcs::announce_world_net(
        app,
        crate::world_sim::npcs::misc_wire(15),
        crate::chat::COLOR_WORLD,
    );
    let _ = app.notify_progression_net(9);
    // `WorldGen.cs:32023-32026`: `if (Main.netMode == 2) Netplay.ResetSections();`
    if let crate::app::NetRole::Host(server) = &app.net {
        server.reset_sections();
    }
    true
}

/// The App-side [`tr_core::growth::GrowthSink`] (audit c25114-c25118):
/// resolves each growth-pass `KillTile` record (`resolve_growth_edit_kills`)
/// and each accepted `TrySpawningTownNPC` request (`spawn_town_npc_inline`)
/// AT the C# inline call point inside the tile loops
/// (`WorldGen.cs:72862`/`:73303`/`:74062`/`:74376`/`:74628`), on the
/// `UpdateWorldGen` stream. The walker runs against a detached `world` +
/// `rng`; [`GrowthInlineSink::with_live`] swaps them back into `app` for the
/// duration of the resolve and out again so tr-core continues with the
/// advanced stream/world state.
struct GrowthInlineSink<'a> {
    app: &'a mut App,
}

impl GrowthInlineSink<'_> {
    fn with_live<R>(
        &mut self,
        world: &mut World,
        rng: &mut UnifiedRandom,
        f: impl FnOnce(&mut App) -> R,
    ) -> R {
        std::mem::swap(&mut self.app.world, world);
        let key = RngKey::UpdateWorldGen;
        *self.app.rngs.stream(key) = rng.clone();
        let out = f(&mut *self.app);
        *rng = self.app.rngs.stream(key).clone();
        std::mem::swap(&mut self.app.world, world);
        out
    }
}

impl tr_core::growth::GrowthSink for GrowthInlineSink<'_> {
    fn kill(
        &mut self,
        world: &mut World,
        rng: &mut UnifiedRandom,
        kill: tr_core::edit::TileKill,
    ) {
        self.with_live(world, rng, |app| {
            crate::world_sim::editing::resolve_growth_edit_kills(app, vec![kill]);
        });
    }

    fn town_spawn(
        &mut self,
        world: &mut World,
        rng: &mut UnifiedRandom,
        x: i32,
        y: i32,
    ) -> bool {
        self.with_live(world, rng, |app| {
            crate::town_spawn::spawn_town_npc_inline(app, x, y);
        });
        true
    }

    /// `TreeGrowFXCheck(x, y)` on a runtime sapling grow (`WorldGen.cs:73661-
    /// 73664`, `:29672-29682`): `netMode == 0` plays `TreeGrowFX` locally and
    /// `netMode == 2` broadcasts `SendData(112)` kind 1 (`effect 1, x, y,
    /// treeHeight, passStyle`) to the clients. Runs on the live world +
    /// `UpdateWorldGen` stream (the FX + the height scan read the grown tiles).
    fn tree_grow_fx(
        &mut self,
        world: &mut World,
        rng: &mut UnifiedRandom,
        x: i32,
        y: i32,
    ) {
        let net_mode = crate::bug_net::app_net_mode(self.app);
        self.with_live(world, rng, |app| {
            let Some((height, pass_style)) =
                tr_core::tree::tree_grow_fx_check(&app.world, x, y)
            else {
                return;
            };
            if net_mode == 2 {
                if let crate::app::NetRole::Host(server) = &app.net {
                    server.broadcast(&crate::net::S2c::SpecialFx(crate::net::SpecialFx {
                        effect: 1,
                        x,
                        y,
                        b4: height as u8,
                        s5: pass_style as i16,
                        b6: 0,
                    }));
                }
                // A09-0197 / `MessageBuffer.cs:3927-3931`: the Host&Play
                // client is the host's own loopback peer (slot 0) and runs
                // `WorldGen.TreeGrowFX` on the bare `Main.rand` stream when
                // the 112 lands. A headless host (no local player) only
                // relays, as the C# server process does.
                if app.player.is_some() && matches!(app.net, crate::app::NetRole::Host(_)) {
                    // The host client half is `Main.netMode == 1`
                    // (`Gore.cs:1362-1365`), where `Gore.NewGore` spawns; the
                    // App mirrors the server netMode 2 onto the pool, so lend
                    // it the client mode for the burst and restore it after.
                    let saved_gore_net_mode = app.gore.net_mode;
                    app.gore.net_mode = 1;
                    app.tree_grow_fx(x, y, height, pass_style, false);
                    app.gore.net_mode = saved_gore_net_mode;
                }
                return;
            }
            if net_mode == 0 {
                let ctx = app.spawn_ctx();
                crate::world_gore_a::tree_grow_fx(
                    x,
                    y,
                    height,
                    pass_style,
                    false,
                    &mut app.gore,
                    &mut app.dust,
                    &ctx,
                    app.rngs.stream(RngKey::UpdateWorldGen),
                    &app.world,
                );
            }
        });
    }

    /// `NetMessage.SendTileSquare(-1, x, y, w, h)` on a runtime tree grow
    /// (`WorldGen.cs:30551-30554` / `:31145-31148` / `:27479`): the host
    /// relays the `20` through the wiring echo; SP/client are no-ops. Runs on
    /// the live world + `UpdateWorldGen` stream (the square body reads the
    /// tiles back out).
    fn tile_square(
        &mut self,
        world: &mut World,
        rng: &mut UnifiedRandom,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) {
        self.with_live(world, rng, |app| {
            app.send_tile_square_echo(x, y, w, h);
        });
    }
}

/// A09-0013 — the growth tick's `WorldGen.UpdateWorld` census step
/// (`WorldGen.cs:72280-72293`). `World::count_tiles_tick` owns `CountTiles`
/// (A06-0004); after it runs, the App's copies of `WorldGen.tGood/tEvil/
/// tBlood` (`world_evil_*`, the g49 HUD seam / client store) follow the
/// World fields it published (`WorldGen.cs:71924-71938`), so both stay in
/// step on SP/host as well as on a client receiving `57`.
fn count_tiles_tick(app: &mut App) {
    let net_mode = crate::bug_net::app_net_mode(app);
    app.world.count_tiles_tick(net_mode);
    app.world_evil_good = app.world.t_good;
    app.world_evil_evil = app.world.t_evil;
    app.world_evil_blood = app.world.t_blood;
}

pub(crate) fn update_growth(app: &mut App, dt: f32) {
    // The hardmode switch (`WorldGen.StartHardmode`, `WorldGen.cs:31701-
    // 31719`): the dev trigger `TR_HARDMODE=1` runs the runner half only —
    // `start_hardmode`'s chat/achievement follow-up stays off so a benched
    // run does not paint the chat log.
    if !app.world.hard_mode && crate::env::hardmode_forced() {
        app.world.hard_mode = true;
        run_hardmode_init(&mut app.world, app.rngs.stream(RngKey::UpdateWorldGen));
    }
    // A03-A1-4: two distinct C# flags — `Main.raining` (the rain event toggle,
    // `WorldGen.cs:72344`'s Don't-Starve fill) and `Main.IsItRaining`
    // (`cloudAlpha > 0`, `Main.cs:2796`, the `:72330` ×1.5 pick budget). One
    // bool cannot serve both; `update_world_ts_split` carries them apart.
    let raining = app.rain.is_raining();
    let is_it_raining = app.rain.is_it_raining();
    let day_time = app.world.day_time;
    // W4-d119 — the mid-game relocation driver rides `WorldGen.UpdateWorld`'s
    // head (`WorldGen.cs:71550-71551`), AFTER the liquid pass and BEFORE the
    // growth loops, on the same `UpdateWorldGen` stream. Each relocated NPC
    // fires NO_HOBO (8) once the borrow releases (`SpawnTownNPC:5460`).
    let mut relocated = 0u32;
    // The stepper is swapped out so the tick closure can borrow `app` whole:
    // `resolve_growth_edit_kills` needs `&mut App`, and a `&mut app.growth_step`
    // receiver cannot coexist with the closure's unique access. The live
    // stepper (with its accumulator) is put back right after the tick.
    let mut growth_step = std::mem::replace(
        &mut app.growth_step,
        super::step::FixedStepper::new(1.0 / 60.0, 8),
    );
    growth_step.tick(dt.min(0.25), |_| {
        // A06-0004 / `WorldGen.UpdateWorld` (`WorldGen.cs:72280-72293`):
        // `totalD++` every UpdateWorld tick on the `Main.netMode != 1` arm
        // (SP/host) and, every 30th tick, the next `CountTiles(totalX)`
        // column. Runs before the rate gate, like the C# (`:72280-72308`:
        // the census sits ahead of `GetWorldUpdateRate`'s zero return).
        count_tiles_tick(app);
        // `WorldGen.UpdateWorld`'s `SpawnStormLightning()` (`:71535`) —
        // before the update-rate early return, on the UpdateWorldGen stream.
        spawn_storm_lightning_tick(app);
        // The RNG stream is re-borrowed from inside the closure: the old
        // outer `let rng = app.rngs.stream(..)` made the closure capture
        // `app` while `app.rngs` was already borrowed.
        let rng = app.rngs.stream(RngKey::UpdateWorldGen);
        // W4-c24c — `GetWorldUpdateRate` (`WorldGen.cs:72824-72832`):
        // `min(desiredWorldTilesUpdateRate, 24)`, 0 while FreezeTime is on.
        // `UpdateTimeRate` (`Main.cs:6484-6488`, `:6490-6504`) sets TWO
        // fields: the dial fast-forward gives `dayRate = 60` but keeps
        // `desiredWorldTilesUpdateRate = 1`; otherwise both are the
        // ModifyTimeRate target ×5 while every player sleeps, 0 frozen.
        // The port's `World::day_rate` carries the 60/5/1 shape: the tile
        // rate maps the 60 arm to 1, while `Main.dayRate` (the starfall
        // loop's count, `WorldGen.cs:72625`) keeps 60.
        let freeze = app.creative_powers.toggle(crate::creative::PowerId::FreezeTime);
        let target = app.creative_powers.slider(crate::creative::PowerId::TimeRate) as i32;
        let base_day_rate = app.world.base_day_rate();
        let world_day_rate = match base_day_rate {
            60 => 1, // the dial arm (`Main.cs:6485-6487`)
            5 => target * 5, // the all-asleep ×5 (`Main.cs:6493-6494`)
            _ => target,
        };
        let day_rate = match base_day_rate {
            60 => 60, // `Main.dayRate` under the dial (`Main.cs:6486`)
            5 => target * 5, // `Main.cs:6493-6494`
            _ => target,
        };
        let world_update_rate = tr_core::growth::world_update_rate(world_day_rate, freeze);
        // `WorldGen.cs:71536-71540`: rate 0 returns BEFORE the town head and
        // every growth loop — with FreezeTime on vanilla never runs
        // `UpdatePrioritizedTownNPC`/`CheckForHousesNearAPlayer` (nor their
        // 300 `NextFromRectangle` draws) and never decays the homeless timer.
        if world_update_rate == 0 {
            return;
        }
        // `WorldGen.cs:71545-71549`: the decay and the period re-arm run
        // unconditionally after the rate gate, on `20 * worldUpdateRate`
        // (480 at the ×24 slider).
        if app.town_spawn.homeless_spawn_timeout > 0 {
            app.town_spawn.homeless_spawn_timeout -= 1;
        }
        app.town_spawn.npc_spawn_period = 20 * world_update_rate;
        // `WorldGen.UpdatePrioritizedTownNPC` (`:71627-71641`): the first
        // homeless town NPC with an expired timer becomes the prioritized type.
        crate::town_rehome::update_prioritized_town_npc(&app.npcs, &mut app.town_arrival);
        // `WorldGen.CheckForHousesNearAPlayer` (`:71643-71674`): 300 house-wall
        // picks around the player; the first runs the relocation-only
        // `SpawnTownNPC(x, y, canSpawnNewTownNPC: false)`.
        let player_center = app.player.as_ref().map(|p| p.center());
        if crate::town_rehome::check_for_houses_near_a_player(
            &app.world,
            &mut app.npcs,
            &mut app.town_rooms,
            &mut app.town_arrival,
            &mut app.town_spawn,
            player_center,
            app.world.unlocked_truffle_spawn,
            rng,
        )
        .is_some()
        {
            relocated += 1;
        }
        // The walker's world flags are read before the `&mut World` borrow.
        let invasion_type = app.world.invasion_type;
        let eclipse = app.world.eclipse;
        // `NPC.AnyNPCs(262)` (`WorldGen.cs:72860`/`:74060`): the 655 kill gate
        // (tile 655 = `TileID.PlanteraThorns`, NPC 262 = `NPCID.Plantera`) —
        // the tr-core walker takes the presence predicate (A03-GR3-4).
        let plantera_alive = app
            .npcs
            .iter()
            .any(|n| n.hp > 0 && n.kind == crate::npc::NpcKind::Plantera);
        // Audit c25114-c25118: the growth walkers' `KillTile` drops and
        // `TrySpawningTownNPC` → `SpawnTownNPC` requests are resolved INLINE
        // at the C# call points inside the tile loops (`WorldGen.cs:72862`,
        // `:73303`, `:74062`, `:74376`, `:74628`) by [`GrowthInlineSink`].
        // The world and the `UpdateWorldGen` stream are detached for the
        // pass so the sink can borrow `&mut App` and swap them back in for
        // each resolve.
        let allowed_to_spread = app.creative_powers.allowed_to_spread_infections();
        let max_raining = app.rain.max_raining();
        let wind_speed = app.wind.speed_current;
        let npc_spawn_period = app.town_spawn.npc_spawn_period;
        // `Main.player[i]` roster for `WorldGen.PlayerLOS` (`WorldGen.cs:70199-
        // 70214`): the local seat plus the synced peers, `(active, x, y, w, h)`
        // (`tree::player_los` reads the 1.2× NPC.sWidth/sHeight box).
        let mut los_players: Vec<(bool, f32, f32, f32, f32)> = Vec::new();
        if let Some(p) = app.player.as_ref() {
            los_players.push((true, p.x, p.y, p.width, p.height));
        }
        for p in app.remote_players.values() {
            los_players.push((true, p.x, p.y, crate::player::WIDTH, crate::player::HEIGHT));
        }
        // `Main.netMode` (`0` SP, `1` client, `2` host): the sapling arms'
        // `netMode == 1` refusal (`WorldGen.cs:73619-73622`).
        let net_mode = crate::bug_net::app_net_mode(app);
        let mut world = std::mem::replace(&mut app.world, World::new(String::new(), 1, 1));
        world.difficulty_override = app.game_mode_difficulty_override;
        // `Tile.checkingLiquid` for `WorldGen.PlaceTile`'s flower gate
        // (`WorldGen.cs:60051`): snapshot the liquid system's transient
        // checking bits (the liquid pass does not tick during this walk).
        if app.liquids.active_len() == 0 && app.liquids.buffered_len() == 0 {
            world.checking_liquid.clear();
        } else {
            world.checking_liquid = app.liquids.checking_snapshot();
        }
        // c27578 — the Journey spawn-rate slider state for the tombstone 85
        // ghost roll (`WorldGen.cs:44156-44171`).
        world.journey_spawn_rate = (world.game_mode == 3).then(|| {
            let idx = app.local_id as usize;
            (
                app.creative_powers.spawn_rate_disabled_for(idx),
                app.creative_powers.spawn_rate_multiplier_for(idx),
            )
        });
        let mut stream = std::mem::replace(
            app.rngs.stream(RngKey::UpdateWorldGen),
            UnifiedRandom::new(0),
        );
        let mut spawn_delay = app.town_spawn.npc_spawn_delay;
        let mut spawn_requests = std::mem::take(&mut app.town_spawn_requests);
        {
            let mut sink = GrowthInlineSink { app: &mut *app };
            // W4-d119 escalation 1 — the `TrySpawningTownNPC` walker seam
            // (`WorldGen.cs:73303`/`:74628`): the gate + its ONE conditional
            // Next(4) ride this `UpdateWorldGen` stream inline with the picks;
            // an accepted `(x, y)` goes straight to `sink.town_spawn`.
            let mut walker = tr_core::growth::TownSpawnWalker {
                invasion_type,
                eclipse,
                npc_spawn_delay: &mut spawn_delay,
                npc_spawn_period,
                requests: &mut spawn_requests,
            };
            let sink_ref: &mut dyn tr_core::growth::GrowthSink = &mut sink;
            // The shell-pile arm's weather inputs: the live rain intensity and
            // the wind speed (`Main.maxRaining`/`Main.windSpeedCurrent`).
            // A03-A1-4: the split entry — `raining` gates the Don't-Starve fill
            // (`:72344`) while `is_it_raining` scales the overground budget
            // (`:72330`). `plantera_alive` is the `NPC.AnyNPCs(262)` predicate
            // the 655 Plantera-thorns kill gate reads (`:72860`, A03-GR3-4).
            tr_core::growth::update_world_ts_split_players(
                &mut world,
                world_day_rate,
                raining,
                is_it_raining,
                freeze,
                allowed_to_spread,
                day_time,
                max_raining,
                wind_speed,
                plantera_alive,
                &mut stream,
                Some(&mut walker),
                Some(sink_ref),
                &los_players,
                net_mode,
            );
        }
        app.town_spawn.npc_spawn_delay = spawn_delay;
        app.town_spawn_requests = spawn_requests;
        app.world = world;
        *app.rngs.stream(RngKey::UpdateWorldGen) = stream;
        // W4-d15 — `WorldGen.SpawnFallingObjects` (`WorldGen.cs:72395`), the
        // LAST call of `UpdateWorld`: the storm boulder rain (`:72454-72501`),
        // the Don't-Starve spinning star (`:72502-72525`), the meteor shower
        // (`:72526-72570`), the coin rain (`:72571-72620`) and the natural
        // starfall's 720 spawner loop (`:72625-72657`). `:72467` fires
        // progression event 34 when the boulder rain ends.
        let raining_now = app.rain.is_raining();
        let storming = app.wind.storming;
        let wind_speed_now = app.wind.speed_current;
        let expert_mode = app.expert_mode();
        let master_mode = app.master_mode();
        let time_hourly = app.anim_time % 3600.0;
        let world = &mut app.world;
        let rng = app.rngs.stream(RngKey::UpdateWorldGen);
        let notify_boulder_achievement = spawn_falling_objects(
            world,
            &mut app.projectiles,
            &mut app.items,
            app.player.as_ref(),
            app.local_id as u8,
            day_rate,
            raining_now,
            storming,
            wind_speed_now,
            expert_mode,
            master_mode,
            time_hourly,
            rng,
        );
        if notify_boulder_achievement {
            let _ = app.notify_progression_net(34);
        }
    });
    app.growth_step = growth_step;
    app.growth_step.cap_backlog();
    // The relocation NO_HOBO notifications after the mutable pass (the borrow
    // seam — `notify_progression_net` needs `&mut App`; one per move-in,
    // `WorldGen.cs:5460`).
    for _ in 0..relocated {
        let _ = app.notify_progression_net(8);
    }
}

/// `WorldGen.SpawnFallingObjects` (`WorldGen.cs:72447-72659`) — the last call
/// of `WorldGen.UpdateWorld` (`:72395`): the storm boulder rain
/// (`:72454-72501`), the Don't-Starve spinning hazard (`:72502-72525`), the
/// meteor shower (`:72526-72570`), the coin rain (`:72571-72620`) and then
/// the natural-starfall loop ([`spawn_natural_starfall`], `:72625-72658`).
/// Every arm rides the `UpdateWorldGen` stream in the C# order (audit
/// c25120-c25122). Returns whether `AchievementsHelper.NotifyProgressionEvent(34)`
/// fires (`:72467` — the boulder rain ended).
#[allow(clippy::too_many_arguments)]
fn spawn_falling_objects(
    world: &mut World,
    projectiles: &mut crate::projectile::ProjectilePool,
    items: &mut Vec<crate::item::ItemDrop>,
    player: Option<&crate::player::Player>,
    local_id: u8,
    day_rate: i32,
    raining: bool,
    storming: bool,
    wind_speed: f32,
    expert_mode: bool,
    master_mode: bool,
    time_hourly: f32,
    rng: &mut UnifiedRandom,
) -> bool {
    use tr_core::seeds::SeedFlags;
    // `:72449-72452` — the surface gate (the whole SpawnFallingObjects,
    // `Main.cs:2998`'s `worldSurface > 50.0`).
    if world.world_surface <= 50.0 {
        return false;
    }
    let drunk = world.seeds.contains(SeedFlags::DRUNK);
    let good = world.seeds.contains(SeedFlags::FOR_THE_WORTHY);
    let remix = world.seeds.contains(SeedFlags::REMIX);
    let dont_starve = world.seeds.contains(SeedFlags::DONT_STARVE);
    let mut notify_boulder_achievement = false;
    // `:72454-72501` — the storm boulder rain: `drunkWorld && getGoodWorld &&
    // !remixWorld && IsItStorming`, then the hourly 45/35 window. `num` is
    // the wide gate that latches `_isRainingBoulders`; `flag` also requires
    // the hourly window to allow spawning.
    let num = drunk && good && !remix && storming;
    let mut flag = num;
    if flag && (time_hourly as i32) % 80 < 45 {
        flag = false;
    }
    if !num && world.is_raining_boulders {
        notify_boulder_achievement = true;
    }
    world.is_raining_boulders = num;
    if flag {
        let max_value = if dont_starve { 5 } else { 3 };
        if rng.next_max(max_value) == 0 {
            let x = (rng.next_max(world.width - 50) + 100) * 16;
            let y = rng.next_max((world.height as f64 * 0.05) as i32) * 16;
            let pos = Vec2::new(x as f32, y as f32);
            if !crate::projectile::solid_collision(world, pos, 32.0, 32.0) {
                let speed_x = (wind_speed * 16.0).clamp(-16.0, 16.0);
                let speed_y = 8.0;
                let kind = if rng.next_max(50) == 0 {
                    crate::projectile::BOUNCY_BOULDER
                } else {
                    crate::projectile::BOULDER
                };
                // `Projectile.NewProjectile` centres the 31×31 box
                // (`Projectile.cs:10943-10944`). `NewProjectileModifiers.
                // RainHazard` (`:72491-72498`, `NewProjectileModifiers.cs:
                // 10-13`) sets `netImportant = true` (AUDIT-5 C0567).
                if let Some(slot) = projectiles.spawn_with_data_ai_owned(
                    kind,
                    local_id,
                    pos.x - 15.5,
                    pos.y - 15.5,
                    speed_x,
                    speed_y,
                    70,
                    10.0,
                    0.0,
                    -1.0,
                ) {
                    projectiles.slots_mut()[slot].net_important = true;
                }
            }
        }
    }
    // `:72502-72525` — the Don't-Starve/FTW spinning hazard (1049).
    if dont_starve && good && !remix && storming {
        let max_value = if drunk { 2 } else { 3 };
        if rng.next_max(max_value) != 0 {
            let x = (rng.next_max(world.width - 50) + 100) * 16;
            let y = rng.next_max((world.height as f32 * 0.05) as i32) * 16;
            let pos = Vec2::new(x as f32, y as f32);
            if !crate::projectile::solid_collision(world, pos, 32.0, 32.0) {
                let spin = Vec2::new((wind_speed * 16.0).clamp(-16.0, 16.0), 8.0);
                // `RotatedByRandom(0.13089969754219055)` (`Utils.cs:1777-1780`):
                // `NextDouble() * max - NextDouble() * max`, then `RotatedBy`.
                let max_rad = 0.13089969754219055f64;
                let angle = rng.next_double() * max_rad - rng.next_double() * max_rad;
                let (sin, cos) = angle.sin_cos();
                let (sin, cos) = (sin as f32, cos as f32);
                let vx = spin.x * cos - spin.y * sin;
                let vy = spin.x * sin + spin.y * cos;
                // 1049 is 19×19 (`Projectile.cs` box). `RainHazard`
                // (`:72519-72522`) sets `netImportant = true` (AUDIT-5 C0567).
                if let Some(slot) = projectiles.spawn_with_data_ai_owned(
                    crate::projectile::METEOR_STORM_METEOR,
                    local_id,
                    pos.x - 9.5,
                    pos.y - 9.5,
                    vx,
                    vy,
                    70,
                    10.0,
                    0.0,
                    -1.0,
                ) {
                    projectiles.slots_mut()[slot].net_important = true;
                }
            }
        }
    }
    // `:72526-72570` — the meteor shower (projectile 1078).
    if world.meteor_shower_count > 0 {
        if world.fast_forward_to_dawn || world.fast_forward_to_dusk {
            world.meteor_shower_count = 0;
        }
        if rng.next_max(4) == 0 {
            let mut x = (rng.next_max(world.width - 50) + 100) * 16;
            let y = rng.next_max((world.height as f64 * 0.05) as i32) * 16;
            // `Player.FindClosest(pos, 12, 12)` — the port's one player: a
            // present player is the closest; the inactive default slot
            // (`None`) fails the `active` gate without drawing `Next(2)`.
            if let Some(p) = player {
                if !p.dead && rng.next_max(2) == 0 {
                    x = (p.center().0 as i32) + rng.next_range(-2400, 2400);
                    x = x.clamp(800, (world.width - 50) * 16);
                }
            }
            let pos = Vec2::new(x as f32, y as f32);
            if !crate::projectile::solid_collision(world, pos, 16.0, 16.0) {
                world.meteor_shower_count -= 1;
                let num15 = rng.next_range(-100, 101) as f32;
                let num16 = (rng.next_max(200) + 100) as f32;
                let num17 = 12.0 / (num15 * num15 + num16 * num16).sqrt();
                let damage = if master_mode {
                    35
                } else if expert_mode {
                    40
                } else {
                    50
                };
                // 1078 is 14×14, kb 5, owner `Main.myPlayer`.
                let _ = projectiles.spawn_with_data_ai_owned(
                    crate::projectile::METEOR_ORE,
                    local_id,
                    pos.x - 7.0,
                    pos.y - 7.0,
                    num15 * num17,
                    num16 * num17,
                    damage,
                    5.0,
                    0.0,
                    0.0,
                );
            }
        }
    }
    // `:72571-72620` — the coin rain (items 71/72/73).
    if world.coin_rain > 0 {
        if !raining || storming {
            world.coin_rain = 0;
        } else if rng.next_max(30) == 0 {
            let mut x = rng.next_range(50, world.width - 50) * 16;
            let y = rng.next_max((world.height as f64 * 0.05) as i32) * 16;
            if let Some(p) = player {
                if !p.dead && rng.next_max(2) == 0 {
                    x = (p.center().0 as i32) + rng.next_range(-2400, 2400);
                    x = x.clamp(800, (world.width - 50) * 16);
                }
            }
            let pos = Vec2::new(x as f32, y as f32);
            if !crate::projectile::solid_collision(world, pos, 32.0, 32.0) {
                let mut kind: u16 = 71;
                let mut count = rng.next_range(50, 100);
                let mut deduct = count;
                if rng.next_max(3) == 0 {
                    kind = 72;
                    count = rng.next_range(25, 100);
                    deduct = count * 100;
                }
                if rng.next_max(9) == 0 {
                    kind = 73;
                    count = 1;
                    deduct = 100 * 100;
                }
                // `Item.NewItem(..., x, y, 16, 16, type, count)`: the rect
                // overload centres at `(x + 8, y + 8)` (`Item.cs:49649-49652`).
                // `num23 > 390` folds to the pre-push pool index (the 400-slot
                // pool returns the push slot while it is not full).
                let slot = items.len() as i32;
                crate::world_sim::items::spawn_item_drop_centre(
                    items,
                    rng,
                    kind,
                    count as u32,
                    Vec2::new(x as f32 + 8.0, y as f32 + 8.0),
                );
                world.coin_rain -= deduct;
                if slot > 390 {
                    world.coin_rain = 0;
                }
                if world.coin_rain < 0 {
                    world.coin_rain = 0;
                }
            }
        }
    }
    let _ = spawn_natural_starfall(&*world, projectiles, player, local_id, day_rate, rng);
    notify_boulder_achievement
}

/// `WorldGen.SpawnFallingObjects`'s natural-starfall loop
/// (`WorldGen.cs:72625-72657`): at night (or on remix) the
/// `Main.dayRate` loop — the FOLDED rate (`UpdateTimeRate`'s
/// `ModifyTimeRate` target, `Main.cs:6490-6504`, or 60 under the dial
/// fast-forward, `Main.cs:6484-6488`) passed in by `update_growth`, NOT the
/// tile-update rate (`desiredWorldTilesUpdateRate` stays 1 at fast-forward)
/// and NOT `World::day_rate`'s pinned 60/5/1 base.
///
/// land-MD merge note: W4-g70 lane 8 also carried a simpler `spawn_starfall`
/// roll (the live `Star.cs` pool's `starfall_boost` snapshot); it is
/// SUPERSEDED here by W4-d15's fuller `spawn_natural_starfall` (the surface
/// + AFK gates, the owned spawn with `local_id`, and its witnesses). One
/// roll only — keeping both call sites would double the `UpdateWorldGen`
/// stream draws.
/// rolls `Next(8000) < 10 * (maxTilesX / 4200 * starfallBoost)`; a hit
/// picks a sky point, rolls the closest player's luck (the remix world
/// rolls BAD luck) for the player-targeted branch, refuses a solid
/// spawn box and spawns the 720 spawner (damage 0, kb 0, owner
/// `Main.myPlayer`, ai1 = the targeted player index or −1). The 148 arm
/// (`AI_148_StarSpawner`, `Projectile.cs:53094-53128`) ages it to the
/// FallingStar 12.
///
/// Folds (recorded, docs/ANALYSIS.md "The W4-d15 DD2 slice"):
/// - `Star.starfallBoost` (`Star.cs:35`): LANDED (final phase) —
///   `World.starfall_boost`, re-rolled every dusk by
///   `roll_starfall_night_setup` (`Star.NightSetup`, `Main.cs:65223`,
///   the clock's StartNight arm ahead of the blood-moon roll). The
///   meteor-shower interplay: the C# shower arm (`:72526-72570`) does
///   NOT touch `starfallBoost` — the shower spawns 1078 MeteorOre and
///   decrements `meteorShowerCount`; the boost's writers are ONLY
///   `NightSetup` + the static ctor (`Star.cs:322`). The shower arm now
///   lives in [`spawn_falling_objects`] ahead of this loop (audit
///   c25120-c25122; `Main.masterMode`/`expertMode` damage tiers 35/40/50,
///   the `FindClosest` dead-gate and the clamp included).
/// - `Player.FindClosest` (`Player.cs:4942-4967`) folds to the port's one
///   player: a live player is index 0, no player reads the inactive
///   slot's default box (position (0,0), luck 0, `afkCounter` 0 — the
///   `ai_star_spawner` inactive-slot fold). A DEAD player keeps its
///   position/luck (the first-active fallback) — the `:72641` gate has
///   no dead term.
/// - `afkCounter < AFKTimeNeededForNoLuckyStars` (`:72641`, 10800 —
///   `Player.cs:57103`): LANDED (final phase) — `Player.afk_counter`
///   (the `:25497-25506` standing-still counter + the `Select` reset),
///   the inactive slot folds 0. The other readers (`NPC.cs:411`'s
///   `noGroundWorms >= 300`, `WorldGen.cs:72709`'s storm-lightning
///   gate) stay their lanes' folds; `afkCounterForKiting` + the
///   spectating clamp (`:17086`) are unported (no kite/spectate state).
/// - `Main.isThereAWorldSurface` (`Main.cs:2998`: `worldSurface > 50`)
///   gates the WHOLE `SpawnFallingObjects` (`:72449-72452`) — the
///   skyblock/no-surface worlds skip the starfall too.
fn spawn_natural_starfall(
    world: &World,
    projectiles: &mut crate::projectile::ProjectilePool,
    player: Option<&crate::player::Player>,
    local_id: u8,
    day_rate: i32,
    rng: &mut UnifiedRandom,
) {
    // `:72449-72452` — the surface gate (the whole SpawnFallingObjects).
    if world.world_surface <= 50.0 {
        return;
    }
    // `:72621-72624` — daylight kills the loop (the remix world keeps it).
    let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    if world.day_time && !remix {
        return;
    }
    // The closest player's snapshot (`Player.FindClosest` — the one
    // player): position + luck + afkCounter. No player reads the
    // inactive slot (position (0,0), luck 0, afk 0). A DEAD player keeps
    // its position/luck — `FindClosest`'s first-active fallback
    // (`Player.cs:4944-4952`) returns it and the `:72641` gate carries
    // NO dead term (the meteor-shower arm's `!dead` at `:72542` is a
    // different branch).
    let (player_x, player_y, player_luck, player_afk) = player
        .map(|p| (p.x, p.y, p.luck(), p.afk_counter))
        .unwrap_or((0.0, 0.0, 0.0, 0));
    // `:72625` — `for (int i = 0; i < Main.dayRate; i++)`, the folded rate
    // the caller threads through (the Journey time slider included, and 60
    // under the dial fast-forward, `Main.cs:6486`).
    for _ in 0..day_rate {
        // `:72627-72629` — the boost-scaled gate roll. `starfallBoost`
        // is the dusk-rolled `World.starfall_boost` (the NightSetup
        // chain — the fold above, LANDED).
        let num16 = world.width as f64 / 4200.0 * world.starfall_boost as f64;
        if !((rng.next_max(8000) as f64) < 10.0 * num16) {
            continue;
        }
        // `:72632-72635` — the sky point: X in `(Next(maxTilesX - 50) + 100) *
        // 16`, Y in `Next(maxTilesY * 0.05) * 16`.
        let mut pos = Vec2::new(
            (rng.next_max(world.width - 50) + 100) as f32 * 16.0,
            rng.next_max((world.height as f64 * 0.05) as i32) as f32 * 16.0,
        );
        // `:72637-72646` — the luck roll for the player-targeted branch:
        // `RollLuck(15)` (the remix world `RollBadLuck(15)`), the surface
        // gate and the afk gate. `num18` stays −1 unless all three pass.
        let mut num18 = -1i32;
        let luck_roll = if remix {
            tr_core::loot::roll_bad_luck(rng, player_luck, 15)
        } else {
            tr_core::loot::roll_luck(rng, player_luck, 15)
        };
        if luck_roll == 0
            && (player_y as f64) < world.world_surface * 16.0
            && player_afk < crate::player::AFK_TIME_NEEDED_FOR_NO_LUCKY_STARS
        {
            // `:72643-72645` — the lateral offset roll: `Next(1, 640)`
            // then `Next(-num20, num20 + 1)`.
            let num20 = rng.next_range(1, 640);
            pos.x = player_x + rng.next_range(-num20, num20 + 1) as f32;
            num18 = 0; // `Player.FindClosest` — the port's one player
        }
        // `:72647-72656` — the solid-box refusal, then the velocity
        // rolls (`Next(-100, 101)`, `Next(200) + 100`) normalized to the
        // FallingStar's speed 12, and the 720 spawn (damage 0, kb 0,
        // ai0 0, ai1 = num18).
        if crate::projectile::solid_collision(world, pos, 16.0, 16.0) {
            continue;
        }
        let num21 = rng.next_range(-100, 101) as f32;
        let num22 = (rng.next_max(200) + 100) as f32;
        let num23 = 12.0 / (num21 * num21 + num22 * num22).sqrt();
        // `NewProjectile` centres the box (`Projectile.cs:10943-10944`);
        // the pool seam takes the top-left — the 720 row is 16×16.
        let _ = projectiles.spawn_with_data_ai_owned(
            crate::projectile::FALLING_STAR_SPAWNER,
            local_id,
            pos.x - 8.0,
            pos.y - 8.0,
            num21 * num23,
            num22 * num23,
            0,
            0.0,
            0.0,
            num18 as f32,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{run_hardmode_init, update_growth};
    use crate::app::RngKey;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::{UnifiedRandom, World};

    /// A growth-sized world: `WorldGen.UpdateWorld`'s pick counts
    /// (`maxX·maxY·3e-5·rate`) are 0 on `flow_app`'s 8×8 and the
    /// `Next(10, maxTilesX - 10)` bands need the production minimums.
    fn big_world() -> World {
        World::new("growth".into(), 400, 300)
    }

    pub(super) fn fresh_app() -> crate::app::App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = big_world();
        // The swap path re-seeds the named streams from the world it loads
        // (`swap_world` builds `NamedRngs::new(world.seed)`); the fixture must
        // do the same or the "pristine" baseline only matches because
        // `World::new` hard-codes seed 0.
        app.rngs.reset(app.world.seed as i32);
        app
    }

    /// A09-0013 / `WorldGen.UpdateWorld` census (`WorldGen.cs:72280-72293`) +
    /// `CountTiles` publish (`:71916-71947`): 30 ticks recount one column; the
    /// wrap call publishes the sweep's percentages into the World fields the
    /// Dryad report reads (`world.t_good/t_evil/t_blood`) and into the App's
    /// `world_evil_*` copies.
    #[test]
    fn a09_0013_census_tick_syncs_world_evil_copies() {
        let mut app = fresh_app();
        let mut world = World::new("census".into(), 1, 200);
        world.world_surface = 100.0; // 40..101 weighs 5, 101..160 weighs 1
        let put = |w: &mut World, y: i32, kind: u16| {
            let idx = w.index(0, y);
            w.tiles[idx] = tr_core::tile::Tile {
                kind,
                flags: tr_core::tile::FLAG_ACTIVE,
                ..Default::default()
            };
        };
        put(&mut world, 50, 2); // dirt above the surface: 5 solid
        put(&mut world, 120, 23); // corrupt: 1 evil
        put(&mut world, 130, 109); // hallow: 1 good
        app.world = world;
        app.world_evil_good = 0;
        app.world_evil_evil = 0;
        app.world_evil_blood = 0;
        for _ in 0..30 {
            super::count_tiles_tick(&mut app);
        }
        assert_eq!(
            (app.world.t_good, app.world.t_evil, app.world.t_blood),
            (0, 0, 0),
            "the first X==0 publish has empty totals"
        );
        for _ in 0..30 {
            super::count_tiles_tick(&mut app);
        }
        // solid = 5 + 1 + 1 = 7; 1/7*100 = 14.28 -> 14 for good and evil.
        assert_eq!(
            (app.world.t_good, app.world.t_evil, app.world.t_blood),
            (14, 14, 0),
            "the sweep publish lands in the World fields"
        );
        assert_eq!(
            (app.world_evil_good, app.world_evil_evil, app.world_evil_blood),
            (14, 14, 0),
            "the App world_evil_* copies follow the publish"
        );
    }

    /// The full tile grid + the metadata the growth pass reads or writes.
    fn assert_worlds_equal(a: &World, b: &World) {
        assert_eq!(a.tiles, b.tiles, "tile grids diverged");
        assert_eq!((a.width, a.height), (b.width, b.height));
        assert_eq!((a.world_surface, a.rock_layer), (b.world_surface, b.rock_layer));
        assert_eq!(a.hard_mode, b.hard_mode);
    }

    /// DW-1.1: the growth phase draws the `UpdateWorldGen` stream — the
    /// stream advanced past its pristine seed state, and the phase touched
    /// no other stage's stream.
    #[test]
    fn test_dw_1_1_growth_phase_draws_the_update_worldgen_stream() {
        let mut app = fresh_app();
        let pristine = UnifiedRandom::new(app.world.seed as i32);
        update_growth(&mut app, 1.0 / 60.0);
        assert_ne!(
            *app.rngs.stream(RngKey::UpdateWorldGen),
            pristine,
            "the growth group drew from the UpdateWorldGen stream"
        );
        // `UpdateTime` is NOT in this set: the phase's town-spawn drain names
        // arrivals off `RngKey::UpdateTime` (`town_spawn.rs:742`, the
        // `NPC.NewNPC` naming seam) — the fixture never reaches it (all-air
        // world → Blocked), so pinning it would be a false general invariant.
        for key in [
            RngKey::UpdatePlayers,
            RngKey::UpdateNpcs,
            RngKey::UpdateItems,
        ] {
            assert_eq!(
                *app.rngs.stream(key),
                pristine,
                "{:?} must be untouched by the growth phase",
                key
            );
        }
    }

    /// DW-1.1 / A05-C0565: the production hardmode entry — `start_hardmode`
    /// (the WoF-death path inside `SwapRandom("UpdateNPCs")`,
    /// `WorldGen.cs:31701-31719`, `NPC.cs:80442`, `Main.cs:18047`) — consumes
    /// exactly the `UpdateNpcs` stream: the flag flips first, the transform
    /// draws that stream (UpdateWorldGen stays untouched), and the repeat call
    /// is the C# early return (`:31703`) drawing nothing.
    #[test]
    fn test_dw_1_1_hardmode_init_draws_the_update_npcs_stream() {
        let mut app = fresh_app();
        // The evil flavour rides `world.crimson` (the ctor default false = the
        // corruption world) and the flag starts down (a pre-WoF world), so the
        // test no longer sets it itself.
        assert!(!app.world.hard_mode, "a pre-WoF world");
        let pristine = UnifiedRandom::new(app.world.seed as i32);
        assert!(super::start_hardmode(&mut app), "the first call transforms");
        assert!(app.world.hard_mode, "the init ran and flipped the flag");
        // The `:31703` early return: a repeat call is a no-op and draws none.
        let after_first = app.rngs.stream(RngKey::UpdateNpcs).clone();
        assert!(!super::start_hardmode(&mut app), "the repeat call is a no-op");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateNpcs),
            after_first,
            "the early return draws nothing"
        );
        // Twin: a fresh seed-seeded stream through the runner half leaves the
        // identical state — the transform consumed exactly this stream and
        // nothing else drew from it.
        let mut twin = UnifiedRandom::new(app.world.seed as i32);
        let mut twin_world = big_world();
        tr_core::spread::initialize_hard_mode(&mut twin_world, &mut twin);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateNpcs),
            twin,
            "hardmode init = exactly the UpdateNpcs stream's prefix"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateWorldGen),
            pristine,
            "the WoF-death hardmode init does not draw UpdateWorldGen"
        );
        assert_eq!(app.world.tiles, twin_world.tiles, "same ore seeded");
    }

    /// A05-C0565 — `start_hardmode_force` (the WoF-death entry) draws the
    /// active `UpdateNpcs` stream only; the growth-phase forced/env path in
    /// `update_growth` stays on `UpdateWorldGen`.
    #[test]
    fn a5_c0565_start_hardmode_draws_update_npcs_stream() {
        let mut app = fresh_app();
        let worldgen_before = app.rngs.stream(RngKey::UpdateWorldGen).clone();
        let npcs_before = app.rngs.stream(RngKey::UpdateNpcs).clone();
        assert!(super::start_hardmode_force(&mut app, false));
        assert_ne!(
            *app.rngs.stream(RngKey::UpdateNpcs),
            npcs_before,
            "initializeHardMode draws from UpdateNpcs"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateWorldGen),
            worldgen_before,
            "UpdateWorldGen is untouched by the WoF path"
        );
    }

    /// DW-1.4 (determinism pair): two fresh same-seed runs of the growth
    /// phase produce identical worlds.
    #[test]
    fn test_dw_1_4_growth_group_is_deterministic_per_seed() {
        let mut a = fresh_app();
        let mut b = fresh_app();
        for _ in 0..10 {
            update_growth(&mut a, 1.0 / 60.0);
            update_growth(&mut b, 1.0 / 60.0);
        }
        assert_worlds_equal(&a.world, &b.world);
    }

    /// DW-1.4 (draw-count pin): one growth step consumes EXACTLY the group's
    /// draws — the pre-loop house check (`CheckForHousesNearAPlayer`,
    /// `WorldGen.cs:72319` → `:72414-72445`), the `update_world_ts_split`
    /// picks (`hard_update_world` runs per cell inside them, like the C#,
    /// `:72320-72394`) plus the starfall's last-of-`UpdateWorld` loop
    /// (`SpawnFallingObjects`, `:72447-72659`, called at `:72395`) — from the
    /// `UpdateWorldGen` stream and nothing else. The twin drives a fresh
    /// seed-seeded stream by hand, in the C# call order; equal `UnifiedRandom`
    /// state proves the draw counts match (no more, no fewer) and equal tile
    /// grids prove the same values landed.
    ///
    /// A live player is installed on purpose so the house check is
    /// OBSERVABLE: on the all-wall-0 grid it draws its 300
    /// `NextFromRectangle` pairs (`:72432-72434`), which pins it BEFORE the
    /// pick loops (a swap of the two consumes a different prefix). The other
    /// arms stay zero-draw on this fixture: the storm tick (`no storm` → 0
    /// draws, and it draws on `app.rngs` rather than the hand stream) and the
    /// walker drain (Blocked in the all-air world, and its naming rides
    /// `UpdateTime`). The starfall is included because it shares the stream:
    /// `day_time` is on, so it returns after the surface gate without
    /// drawing — a future draw there fails the pin.
    #[test]
    fn test_dw_1_4_growth_consumes_exactly_its_stream_prefix() {
        let mut app = fresh_app();
        app.player = Some(crate::player::Player::spawn(&app.world));
        update_growth(&mut app, 1.0 / 60.0);

        let mut twin = fresh_app();
        twin.player = Some(crate::player::Player::spawn(&twin.world));
        let raining = twin.rain.is_raining();
        let is_it_raining = twin.rain.is_it_raining();
        let day_time = twin.world.day_time;
        let allowed = twin.creative_powers.allowed_to_spread_infections();
        let plantera_alive = twin
            .npcs
            .iter()
            .any(|n| n.hp > 0 && n.kind == crate::npc::NpcKind::Plantera);
        let mut stream = UnifiedRandom::new(twin.world.seed as i32);
        // The house check FIRST (`WorldGen.cs:72319`, before the
        // `:72320-72394` loops; production runs it at the head of the phase):
        // 300 house-wall picks (`:72432-72434`), 600 draws here.
        let player_center = twin.player.as_ref().map(|p| p.center());
        let relocated = crate::town_rehome::check_for_houses_near_a_player(
            &twin.world,
            &mut twin.npcs,
            &mut twin.town_rooms,
            &mut twin.town_arrival,
            &mut twin.town_spawn,
            player_center,
            twin.world.unlocked_truffle_spawn,
            &mut stream,
        );
        assert!(relocated.is_none(), "all-wall-0 → no house pick relocates");
        tr_core::growth::update_world_ts_split(
            &mut twin.world,
            1,
            raining,
            is_it_raining,
            false,
            allowed,
            day_time,
            twin.rain.max_raining(),
            twin.wind.speed_current,
            plantera_alive,
            &mut stream,
            None,
            None,
        );
        // The last call of `UpdateWorld` (`WorldGen.cs:72395`), on the same
        // stream — the folded day rate the phase passes is 1 here.
        super::spawn_natural_starfall(
            &twin.world,
            &mut twin.projectiles,
            twin.player.as_ref(),
            0,
            1,
            &mut stream,
        );

        assert_eq!(
            *app.rngs.stream(RngKey::UpdateWorldGen),
            stream,
            "the growth group consumed exactly this prefix of the stream"
        );
        assert_worlds_equal(&app.world, &twin.world);
    }

    /// W4-c24c — `GetWorldUpdateRate` (`WorldGen.cs:72824-72832`): FreezeTime
    /// zeroes the rate, and `UpdateWorld`'s `:72304-72308` early return skips
    /// the town head and EVERY growth loop — the growth loops draw nothing
    /// from the stream. `SpawnStormLightning()` runs BEFORE that gate
    /// (`:72303`) and can still spend `Main.rand`; this fixture has no storm,
    /// so the storm arm folds 0 draws. The unfrozen twin at the same seed
    /// draws the normal prefix.
    #[test]
    fn w4_c24c_freeze_time_stops_the_growth_loops() {
        let mut frozen = fresh_app();
        frozen.creative_powers.set(
            crate::creative::PowerId::FreezeTime,
            crate::creative::PowerState::Toggle(true),
        );
        let pristine = UnifiedRandom::new(frozen.world.seed as i32);
        update_growth(&mut frozen, 1.0 / 60.0);
        assert_eq!(
            *frozen.rngs.stream(RngKey::UpdateWorldGen),
            pristine,
            "rate 0 returns before the town/growth loops (:72305-72308); no storm → SpawnStormLightning (:72303) draws nothing"
        );
        // A storm + a player in the rain zone still draws BEFORE the gate
        // (`:72709-72720`, `Main.rand.Next(num4)`): SpawnStormLightning runs
        // ahead of the rate-0 return, while the growth loops stay frozen.
        let mut storm = fresh_app();
        storm.creative_powers.set(
            crate::creative::PowerId::FreezeTime,
            crate::creative::PowerState::Toggle(true),
        );
        storm.player = Some(crate::player::Player::spawn(&storm.world));
        storm.scene_metrics.zone_rain = true;
        storm.wind.storming = true;
        let storm_pristine = UnifiedRandom::new(storm.world.seed as i32);
        update_growth(&mut storm, 1.0 / 60.0);
        assert_ne!(
            *storm.rngs.stream(RngKey::UpdateWorldGen),
            storm_pristine,
            "SpawnStormLightning (:72303) draws before the rate-0 gate"
        );
        assert_worlds_equal(&storm.world, &fresh_app().world);
        // The ModifyTimeRate slider scales the loops (`Main.cs:6491` sets
        // `targetTimeRate`, `:6502` is `dayRate = num`): the x24 phase must
        // out-draw the x1 twin on the same seed (the pick counts scale), so a
        // regression that dropped the `_ => target` fold and always ran 1
        // fails here.
        let mut fast = fresh_app();
        fast.creative_powers.set(
            crate::creative::PowerId::TimeRate,
            crate::creative::PowerState::Slider(24.0),
        );
        let before = fast.rngs.stream(RngKey::UpdateWorldGen).clone();
        update_growth(&mut fast, 1.0 / 60.0);
        assert_ne!(
            *fast.rngs.stream(RngKey::UpdateWorldGen),
            before,
            "the unfrozen x24 loops draw"
        );
        let mut slow = fresh_app();
        slow.creative_powers.set(
            crate::creative::PowerId::TimeRate,
            crate::creative::PowerState::Slider(1.0),
        );
        update_growth(&mut slow, 1.0 / 60.0);
        assert_ne!(
            *fast.rngs.stream(RngKey::UpdateWorldGen),
            *slow.rngs.stream(RngKey::UpdateWorldGen),
            "x24 draws a longer prefix than the x1 twin on the same seed"
        );
        // The frozen world's tiles never moved.
        let untouched = fresh_app();
        assert_worlds_equal(&frozen.world, &untouched.world);
    }

    /// W4-d119 escalation 1 — the walker seam rides the phase's
    /// `UpdateWorldGen` stream: the phase re-arms `npcSpawnPeriod = 20 *
    /// worldUpdateRate` at `:72317` itself, so the fixture only sets
    /// `npcSpawnDelay = 16` — 4 short of the re-armed 20, and FreezeTime is
    /// OFF (a frozen phase would return at the rate-0 gate at `:72305-72308`
    /// before any pick and nothing would fire). The 4th overground pick then
    /// hits the `TrySpawningTownNPC` gate (`:75703-75705`; the wall-0 cells
    /// fire with no draw), resets the counter and queues one request; the
    /// drain runs the full `SpawnTownNPC` per request. The twin drives the
    /// same prefix by hand through `update_world_ts_split` + the gate, proving
    /// the draw counts match.
    ///
    /// Scope note (audit a03-A2-02): this all-air, wall-less fixture cannot
    /// reach the drain's `spawn_town_npc` naming seam — it returns Blocked at
    /// the house-wall/canSpawn gate (`town_spawn.rs:555-561`) before any
    /// naming — so the assertions pin the QUEUE (empty after the drain) and
    /// the counter, not an arrival.
    #[test]
    fn the_walker_seam_queues_and_drains_on_the_phase_stream() {
        // The C# re-arms `npcSpawnPeriod = 20 * worldUpdateRate` at `:72317`,
        // so a fixture-set period is overwritten by the 4 overground + 2
        // underground picks this 400x300 world produces. Start the delay 4
        // short of 20 so the 4th overground pick fires (`:75703-75705`),
        // resets the counter and queues one request for the drain.
        let arm = |app: &mut crate::app::App| {
            app.town_spawn.npc_spawn_delay = 16;
        };
        let mut app = fresh_app();
        arm(&mut app);
        update_growth(&mut app, 1.0 / 60.0);
        // The gate fired on the inactive picks: the queue drained (empty now)
        // and the counter reset per fire.
        assert!(app.town_spawn_requests.is_empty(), "the drain emptied the queue");
        // `WorldGen.UpdateWorld` runs BOTH the overground `:72336` loop
        // (`ceil(400·300·3e-5) = 4` picks) and the underground `:72388` loop
        // (`ceil(400·300·1.5e-5) = 2` picks), six `TrySpawningTownNPC`
        // increments (`:75703`). The `++` hits the period-20 gate on the 4th
        // (reset 0), then the 2 underground picks leave 2.
        assert_eq!(app.town_spawn.npc_spawn_delay, 2);

        // The twin: the same picks through the seam, counting the pushes.
        let mut twin = fresh_app();
        arm(&mut twin);
        let raining = twin.rain.is_raining();
        let is_it_raining = twin.rain.is_it_raining();
        let day_time = twin.world.day_time;
        let allowed = twin.creative_powers.allowed_to_spread_infections();
        let plantera_alive = twin
            .npcs
            .iter()
            .any(|n| n.hp > 0 && n.kind == crate::npc::NpcKind::Plantera);
        let mut stream = UnifiedRandom::new(twin.world.seed as i32);
        let mut delay = 16;
        let mut requests: Vec<(i32, i32)> = Vec::new();
        {
            let mut walker = tr_core::growth::TownSpawnWalker {
                invasion_type: twin.world.invasion_type,
                eclipse: twin.world.eclipse,
                npc_spawn_delay: &mut delay,
                npc_spawn_period: 20,
                requests: &mut requests,
            };
            tr_core::growth::update_world_ts_split(
                &mut twin.world,
                1,
                raining,
                is_it_raining,
                false,
                allowed,
                day_time,
                twin.rain.max_raining(),
                twin.wind.speed_current,
                plantera_alive,
                &mut stream,
                Some(&mut walker),
                None,
            );
        }
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateWorldGen),
            stream,
            "the walker seam consumed exactly this prefix of the stream"
        );
        assert_worlds_equal(&app.world, &twin.world);
    }

    /// W4-g69 retire sweep — the hardmode V's evil flavour reads the LIVE
    /// `World.crimson` (the C# `GERunner` reads the `WorldGen.crimson` static
    /// at `WorldGen.cs:77308`), NOT the seed's high bit: a UI-picked crimson
    /// world on a corruption-rolled seed carves the crimson V, and the drunk
    /// dawn flip (`Main.cs:67244-67247`) flips the NEXT hardmode init's
    /// flavour with it. The old `(seed >> 56) & 1` stand-in ignored both.
    #[test]
    fn w4_g69_the_hardmode_v_reads_the_live_world_evil() {
        use tr_core::tile::{FLAG_ACTIVE, Tile};
        // The point is the V reads the LIVE `World.crimson` (the C#
        // `GERunner` static), not a seed-derived roll — `roll_crimson` is the
        // Random menu choice (now the C# Reset stream, A5-2/A10-3) and is
        // irrelevant once the flavour is on the world.
        let seed: u64 = 0x00AB_CDEF_0123_4567;
        let grass_world = |crimson: bool| {
            let mut w = World::new("evil".into(), 400, 300);
            w.seed = seed;
            w.crimson = crimson;
            for x in 0..400 {
                for y in 100..300 {
                    let i = w.index(x, y);
                    w.tiles[i] = Tile {
                        kind: if y == 100 { 2 } else { 1 },
                        ..Default::default()
                    };
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            w
        };
        let count = |w: &World, kinds: &[u16]| {
            w.tiles
                .iter()
                .filter(|t| t.active() && kinds.contains(&t.kind))
                .count()
        };
        // The UI-picked crimson world: the evil V is crimson (199/203),
        // even though the seed's high bit says corruption.
        let mut w = grass_world(true);
        let mut rng = UnifiedRandom::new(seed as i32);
        run_hardmode_init(&mut w, &mut rng);
        assert!(count(&w, &[199, 203]) > 200, "the crimson V");
        assert_eq!(count(&w, &[23, 25]), 0, "no corrupt tiles");
        // The corruption default: the mirror image on the SAME seed.
        let mut w2 = grass_world(false);
        let mut rng2 = UnifiedRandom::new(seed as i32);
        run_hardmode_init(&mut w2, &mut rng2);
        assert!(count(&w2, &[23, 25]) > 200, "the corrupt V");
        assert_eq!(count(&w2, &[199, 203]), 0, "no crimson tiles");
        // The RNG draw order is flavour-independent (the C# reads the static
        // INSIDE the convert arm, after the wobble roll) — both runs consume
        // the identical stream prefix.
        assert_eq!(rng, rng2, "the flavour changes no draw");
    }

    /// A05-C0566 — the cheap `noLightning`/`moreLightning`/storming/raining
    /// gates run before the expensive `AnyDanger` scan, player roster and
    /// 1000-slot bolt scan inside `spawn_storm_lightning_tick`.
    #[test]
    fn a5_c0566_storm_lightning_gates_precede_expensive_prep() {
        let src = include_str!("growth.rs");
        let start = src.find("fn spawn_storm_lightning_tick").expect("function");
        let rest = &src[start..];
        let body = &rest[..rest.find("\n/// A05-0066").expect("next item")];
        let gate = body.find("if no_lightning && !more_lightning").expect("seed gate");
        let weather = body.find("if !storming && (!flag || !raining)").expect("weather gate");
        let danger = body.find("any_danger:").expect("AnyDanger scan");
        let roster = body.find("storm_strike_players(app)").expect("player roster");
        assert!(gate < danger && gate < roster, "seed gate runs before prep");
        assert!(weather < danger && weather < roster, "weather gate runs before prep");
    }

    /// A05-C0567 — the boulder (99/1013) and spinning-hazard (1049) spawns
    /// carry `NewProjectileModifiers.RainHazard`'s `netImportant = true`
    /// (`WorldGen.cs:72491-72498,72519-72522`).
    #[test]
    fn a5_c0567_falling_hazard_projectiles_are_net_important() {
        use super::spawn_falling_objects;
        use tr_core::seeds::SeedFlags;
        // Boulder rain: Drunk + FTW + storm, hourly window open (`% 80 >= 45`).
        let mut found_boulder = false;
        for seed in 0..10_000i32 {
            let mut world = big_world();
            world.world_surface = 100.0;
            world.day_time = true;
            world.seeds = SeedFlags::from(SeedFlags::DRUNK | SeedFlags::FOR_THE_WORTHY);
            let mut pool = crate::projectile::ProjectilePool::default();
            let mut items = Vec::new();
            let mut rng = UnifiedRandom::new(seed);
            spawn_falling_objects(
                &mut world,
                &mut pool,
                &mut items,
                None,
                0,
                1,
                false,
                true,
                0.0,
                false,
                false,
                50.0,
                &mut rng,
            );
            if let Some(p) = pool
                .slots()
                .iter()
                .find(|p| p.active && (p.kind == crate::projectile::BOULDER || p.kind == crate::projectile::BOUNCY_BOULDER))
            {
                assert!(p.net_important, "boulder kind {} RainHazard netImportant", p.kind);
                found_boulder = true;
                break;
            }
        }
        assert!(found_boulder, "a seed spawns a boulder");
        // Spinning hazard 1049: Don't Starve + FTW + storm.
        let mut found_hazard = false;
        for seed in 0..10_000i32 {
            let mut world = big_world();
            world.world_surface = 100.0;
            world.day_time = true;
            world.seeds = SeedFlags::from(SeedFlags::DONT_STARVE | SeedFlags::FOR_THE_WORTHY);
            let mut pool = crate::projectile::ProjectilePool::default();
            let mut items = Vec::new();
            let mut rng = UnifiedRandom::new(seed);
            spawn_falling_objects(
                &mut world,
                &mut pool,
                &mut items,
                None,
                0,
                1,
                false,
                true,
                0.0,
                false,
                false,
                50.0,
                &mut rng,
            );
            if let Some(p) = pool
                .slots()
                .iter()
                .find(|p| p.active && p.kind == crate::projectile::METEOR_STORM_METEOR)
            {
                assert!(p.net_important, "spinning hazard 1049 RainHazard netImportant");
                found_hazard = true;
                break;
            }
        }
        assert!(found_hazard, "a seed spawns the 1049 hazard");
    }
}

/// W4-d15 seam witnesses — the natural starfall's 720 spawn loop
/// (`WorldGen.SpawnFallingObjects`, `WorldGen.cs:72447-72659`), the
/// aiStyle-148 spawner's ONLY spawn site (no item shoots 720). WRITTEN
/// NOT RUN (code-only round).
#[cfg(test)]
mod w4_d15_starfall_tests {
    use super::tests::fresh_app;
    use super::{spawn_natural_starfall, update_growth};
    use crate::app::RngKey;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::{UnifiedRandom, World};

    /// A starfall-sized world: the sky band needs `maxTilesX - 50 > 0`
    /// and the surface gate needs `worldSurface > 50`.
    fn starfall_app() -> crate::app::App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = World::new("starfall".into(), 400, 300);
        w.world_surface = 75.0;
        w.day_time = false;
        app.world = w;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app
    }

    /// The daylight gate (`:72621-72624`): a classic day draws NOTHING
    /// and spawns nothing — the loop returns before the first roll.
    #[test]
    fn the_daylight_gate_draws_nothing() {
        let mut app = starfall_app();
        app.world.day_time = true;
        let pristine = UnifiedRandom::new(app.world.seed as i32);
        let player = app.player.clone();
        let rng = app.rngs.stream(RngKey::UpdateWorldGen);
        spawn_natural_starfall(&app.world, &mut app.projectiles, player.as_ref(), 0, 1, rng);
        assert_eq!(*app.rngs.stream(RngKey::UpdateWorldGen), pristine, "no draws");
        assert!(app.projectiles.slots().iter().all(|p| !p.active), "no spawn");
    }

    /// The surface gate (`:72449-72452`, `Main.cs:2998`): a no-surface
    /// world (`worldSurface <= 50`) skips the whole SpawnFallingObjects.
    #[test]
    fn the_no_surface_world_skips_the_starfall() {
        let mut app = starfall_app();
        app.world.world_surface = 50.0;
        let pristine = UnifiedRandom::new(app.world.seed as i32);
        let player = app.player.clone();
        let rng = app.rngs.stream(RngKey::UpdateWorldGen);
        spawn_natural_starfall(&app.world, &mut app.projectiles, player.as_ref(), 0, 1, rng);
        assert_eq!(*app.rngs.stream(RngKey::UpdateWorldGen), pristine, "no draws");
    }

    /// The night loop's draw census (`WorldGen.cs:72625-72657`): the gate roll
    /// `Next(8000)` runs once per dayRate iteration. Seed 0 misses (its roll
    /// 5809 is not < 10 * 400/4200 ≈ 0.952), so it spends exactly that one
    /// draw and spawns nothing. A gate-hit seed (the only integer roll under
    /// that threshold is 0) runs the whole hit branch — sky point, luck roll,
    /// optional player offset, solid-box refusal, velocity — checked against
    /// INDEPENDENTLY recomputed expected values from the C# draw order, with
    /// the player snapshot taken from the tested `app`.
    #[test]
    fn the_night_loop_consumes_the_gate_rolls_in_order() {
        // Miss seed (0): one gate draw, nothing spawned.
        let mut miss = starfall_app();
        let player = miss.player.clone();
        let rng = miss.rngs.stream(RngKey::UpdateWorldGen);
        spawn_natural_starfall(&miss.world, &mut miss.projectiles, player.as_ref(), 0, 1, rng);
        let mut miss_twin = UnifiedRandom::new(miss.world.seed as i32);
        assert_ne!(miss_twin.next_max(8000), 0, "seed 0 misses the ≈0.95 threshold");
        assert_eq!(
            *miss.rngs.stream(RngKey::UpdateWorldGen),
            miss_twin,
            "a gate miss spends exactly one draw"
        );
        assert!(
            miss.projectiles.slots().iter().all(|p| !p.active),
            "a gate miss spawns nothing"
        );

        // Gate-hit seed: first Next(8000) == 0 → the hit branch runs.
        let seed = (0..100_000i32)
            .find(|&s| UnifiedRandom::new(s).next_max(8000) == 0)
            .expect("a gate-hit seed exists");
        let mut app = starfall_app();
        app.world.seed = seed as u64;
        app.rngs.reset(seed);
        let player = app.player.clone();
        let rng = app.rngs.stream(RngKey::UpdateWorldGen);
        spawn_natural_starfall(&app.world, &mut app.projectiles, player.as_ref(), 0, 1, rng);

        // Independent expected draws (`:72629-72654` order), player from `app`.
        let p = app.player.as_ref().expect("the fixture has a player");
        let (px, py, luck, afk) = (p.x, p.y, p.luck(), p.afk_counter);
        let world = &app.world;
        let mut exp = UnifiedRandom::new(seed);
        assert_eq!(exp.next_max(8000), 0, "the scanned seed hits the gate");
        let sky_x = (exp.next_max(world.width - 50) + 100) as f32 * 16.0;
        let sky_y = exp.next_max((world.height as f64 * 0.05) as i32) as f32 * 16.0;
        let roll = tr_core::loot::roll_luck(&mut exp, luck, 15);
        let mut x = sky_x;
        let mut ai1 = -1.0f32;
        if roll == 0
            && (py as f64) < world.world_surface * 16.0
            && afk < crate::player::AFK_TIME_NEEDED_FOR_NO_LUCKY_STARS
        {
            let num20 = exp.next_range(1, 640);
            x = px + exp.next_range(-num20, num20 + 1) as f32;
            ai1 = 0.0;
        }
        assert!(
            !crate::projectile::solid_collision(world, glam::Vec2::new(x, sky_y), 16.0, 16.0),
            "the all-air hit point passes the solid refusal"
        );
        let num21 = exp.next_range(-100, 101) as f32;
        let num22 = (exp.next_max(200) + 100) as f32;
        let scale = 12.0 / (num21 * num21 + num22 * num22).sqrt();
        let (vx, vy) = (num21 * scale, num22 * scale);

        let fired: Vec<_> = app.projectiles.slots().iter().filter(|p| p.active).collect();
        assert_eq!(fired.len(), 1, "the gate hit spawns exactly one 720");
        let star = fired[0];
        assert_eq!(star.kind, 720, ":72655 — the FallingStarSpawner");
        assert!(
            (star.pos.x + 8.0 - x).abs() < 0.001 && (star.pos.y + 8.0 - sky_y).abs() < 0.001,
            ":72632-72635/:72644 — the spawn point"
        );
        assert!(
            (star.vel.x - vx).abs() < 0.001 && (star.vel.y - vy).abs() < 0.001,
            ":72649-72654 — the velocity (Next(200)+100 payload)"
        );
        assert_eq!(star.ai[1], ai1, ":72645 — ai1 = the targeted player index or -1");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateWorldGen),
            exp,
            "the hit branch consumed exactly the independently replayed prefix"
        );
    }

    /// The remix world keeps the starfall loop in daylight (`WorldGen.cs:72621`)
    /// and rolls `RollBadLuck(15)` instead of `RollLuck(15)` (`:72640`). A
    /// gate-hit seed spawns even with `dayTime` on and matches the bad-luck
    /// draw order.
    #[test]
    fn the_remix_loop_runs_by_day_with_bad_luck() {
        let seed = (0..100_000i32)
            .find(|&s| UnifiedRandom::new(s).next_max(8000) == 0)
            .expect("a gate-hit seed exists");
        let mut app = starfall_app();
        app.world.day_time = true;
        app.world.seeds |= tr_core::seeds::SeedFlags::REMIX;
        app.world.seed = seed as u64;
        app.rngs.reset(seed);
        let player = app.player.clone();
        let rng = app.rngs.stream(RngKey::UpdateWorldGen);
        spawn_natural_starfall(&app.world, &mut app.projectiles, player.as_ref(), 0, 1, rng);
        let fired: Vec<_> = app.projectiles.slots().iter().filter(|p| p.active).collect();
        assert_eq!(fired.len(), 1, "remix keeps the loop in daylight");
        assert_eq!(fired[0].kind, 720);
        let p = app.player.as_ref().expect("the fixture has a player");
        let (px, py, luck, afk) = (p.x, p.y, p.luck(), p.afk_counter);
        let mut exp = UnifiedRandom::new(seed);
        let _gate = exp.next_max(8000);
        let sky_x = (exp.next_max(app.world.width - 50) + 100) as f32 * 16.0;
        let _sky_y = exp.next_max((app.world.height as f64 * 0.05) as i32);
        let roll = tr_core::loot::roll_bad_luck(&mut exp, luck, 15);
        let mut x = sky_x;
        let mut ai1 = -1.0f32;
        if roll == 0
            && (py as f64) < app.world.world_surface * 16.0
            && afk < crate::player::AFK_TIME_NEEDED_FOR_NO_LUCKY_STARS
        {
            let n = exp.next_range(1, 640);
            x = px + exp.next_range(-n, n + 1) as f32;
            ai1 = 0.0;
        }
        let _ = exp.next_range(-100, 101);
        let _ = exp.next_max(200);
        assert!((fired[0].pos.x + 8.0 - x).abs() < 0.001);
        assert_eq!(fired[0].ai[1], ai1);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateWorldGen),
            exp,
            "remix: RollBadLuck(15) then the same velocity draws"
        );
    }

    /// F221 c2788 — the dial fast-forward splits the two `UpdateTimeRate`
    /// fields: `desiredWorldTilesUpdateRate = 1` (`Main.cs:6487`) keeps the
    /// growth picks at rate 1 while `Main.dayRate = 60` (`Main.cs:6486`)
    /// drives the starfall loop's 60 iterations (`WorldGen.cs:72625`). The
    /// twin replays the C# order on the same stream: picks at rate 1, then
    /// the starfall with `day_rate = 60`.
    #[test]
    fn f221_c2788_fast_forward_runs_the_starfall_loop_60_times() {
        let night_world = || {
            let mut w = World::new("starfall".into(), 400, 300);
            w.world_surface = 75.0;
            w.day_time = false;
            w.fast_forward_to_dawn = true;
            w
        };
        let mut ff = flow_app(None, vec![], vec![]);
        ff.world = night_world();
        ff.rngs.reset(ff.world.seed as i32);
        update_growth(&mut ff, 1.0 / 60.0);

        // The hand-driven twin in the C# call order.
        let mut twin = flow_app(None, vec![], vec![]);
        let mut twin_world = night_world();
        let mut stream = UnifiedRandom::new(twin_world.seed as i32);
        let raining = twin.rain.is_raining();
        let is_it_raining = twin.rain.is_it_raining();
        let allowed = twin.creative_powers.allowed_to_spread_infections();
        let plantera_alive = twin
            .npcs
            .iter()
            .any(|n| n.hp > 0 && n.kind == crate::npc::NpcKind::Plantera);
        tr_core::growth::update_world_ts_split(
            &mut twin_world,
            1,
            raining,
            is_it_raining,
            false,
            allowed,
            false,
            twin.rain.max_raining(),
            twin.wind.speed_current,
            plantera_alive,
            &mut stream,
            None,
            None,
        );
        spawn_natural_starfall(
            &twin_world,
            &mut twin.projectiles,
            None,
            0,
            60,
            &mut stream,
        );
        assert_eq!(
            *ff.rngs.stream(RngKey::UpdateWorldGen),
            stream,
            "fast-forward: tile rate 1 (Main.cs:6487), starfall dayRate 60 (Main.cs:6486)"
        );
    }

    /// A forced gate hit spawns the 720 spawner with the C#'s payload:
    /// damage 0, kb 0, ai0 0, ai1 the targeted-player index (−1 when the
    /// luck roll misses), velocity normalized to 12. The seed search
    /// finds a stream whose first gate roll hits (the 400-wide world's
    /// threshold ≈ 0.95 → a roll of 0).
    #[test]
    fn a_gate_hit_spawns_the_720_with_the_census_payload() {
        // Find a seed whose first Next(8000) is 0 (a guaranteed hit).
        let seed = (0..100_000)
            .find(|&s| UnifiedRandom::new(s).next_max(8000) == 0)
            .expect("a gate-hit seed exists");
        let mut app = starfall_app();
        app.world.seed = seed as u64;
        app.rngs.reset(seed);
        let player = app.player.clone();
        let rng = app.rngs.stream(RngKey::UpdateWorldGen);
        spawn_natural_starfall(&app.world, &mut app.projectiles, player.as_ref(), 0, 1, rng);
        let fired: Vec<_> = app.projectiles.slots().iter().filter(|p| p.active).collect();
        assert!(!fired.is_empty(), "the gate hit spawns");
        let p = fired[0];
        assert_eq!(p.kind, 720, ":72655 — the FallingStarSpawner");
        assert_eq!(p.damage, 0, ":72655 — damage 0");
        assert_eq!(p.knock_back, 0.0, ":72655 — kb 0");
        assert_eq!(p.ai[0], 0.0, ":72655 — ai0 0");
        // `Player.Spawn_SetPosition` (`Player.cs:38342`:
        // `position.Y = floorY * 16 - height`) puts the feet ON the spawn row
        // and the head above it: `y = 75*16 - 42 = 1158 < worldSurface*16 =
        // 1200`, so the position term of the `:72641` targeted-branch chain is
        // TRUE. What refuses the target here is the luck roll: this test's
        // seed scan pins only `Next(8000) == 0`, and seed 7749's `RollLuck(15)`
        // is 7, so `num28` stays -1 (`WorldGen.cs:72637`). The ai1 = 0 branch
        // is pinned by `the_afk_ceiling_refuses_the_targeted_branch`'s fresh
        // twin.
        let py = app.player.as_ref().expect("the fixture has a player").y;
        assert!(
            (py as f64) < app.world.world_surface * 16.0,
            "the fixture's spawn stands above the surface line"
        );
        assert_eq!(
            p.ai[1], -1.0,
            ":72641/:72645 — the non-zero luck roll keeps num28 = -1"
        );
        assert!(
            (p.vel.length() - 12.0).abs() < 0.01,
            ":72652 — the speed-12 normalization"
        );
    }

    /// The growth phase runs the starfall AFTER the growth picks (the C#
    /// `UpdateWorld` order: the overground/underground loops at
    /// `:72320-72394`, `SpawnFallingObjects` LAST at `:72395`). The pin is a
    /// hand-driven twin on the phase's exact stream — `update_world`'s picks,
    /// then the starfall's gate loop — so equal `UnifiedRandom` state means
    /// the same draws in the same order: a starfall-first (or a
    /// picks-skipping) wiring consumes a different prefix.
    ///
    /// The fixture has NO player on purpose: `CheckForHousesNearAPlayer`
    /// returns at its `player_center?` (`town_rehome.rs:161`) without
    /// drawing, so the phase's stream is exactly these two arms (the storm
    /// tick folds 0 draws without a storm; the all-air drain is Blocked).
    #[test]
    fn the_growth_phase_runs_the_starfall_after_the_picks() {
        let night_world = || {
            let mut w = World::new("starfall".into(), 400, 300);
            w.world_surface = 75.0;
            w.day_time = false;
            w
        };
        let mut night = flow_app(None, vec![], vec![]);
        night.world = night_world();
        night.rngs.reset(night.world.seed as i32);
        update_growth(&mut night, 1.0 / 60.0);

        // The hand-driven twin, in the C# call order.
        let mut twin = flow_app(None, vec![], vec![]);
        let mut twin_world = night_world();
        let mut stream = UnifiedRandom::new(twin_world.seed as i32);
        let raining = twin.rain.is_raining();
        let is_it_raining = twin.rain.is_it_raining();
        let allowed = twin.creative_powers.allowed_to_spread_infections();
        let plantera_alive = twin
            .npcs
            .iter()
            .any(|n| n.hp > 0 && n.kind == crate::npc::NpcKind::Plantera);
        tr_core::growth::update_world_ts_split(
            &mut twin_world,
            1,
            raining,
            is_it_raining,
            false,
            allowed,
            false,
            twin.rain.max_raining(),
            twin.wind.speed_current,
            plantera_alive,
            &mut stream,
            None,
            None,
        );
        spawn_natural_starfall(&twin_world, &mut twin.projectiles, None, 0, 1, &mut stream);
        assert_eq!(
            *night.rngs.stream(RngKey::UpdateWorldGen),
            stream,
            "the phase = the growth picks then the starfall gate (C# order)"
        );
    }

    /// W4-d15 final phase: the gate threshold reads `starfall_boost`
    /// (`WorldGen.cs:72627-72629` — the NightSetup-rolled field, no longer
    /// pinned 1). A boosted world's threshold widens: a seed whose
    /// gate roll misses at boost 1 but hits at boost 5 spawns ONLY on
    /// the boosted twin. WRITTEN NOT RUN (code-only round).
    #[test]
    fn the_gate_threshold_scales_with_the_night_setup_boost() {
        // The 400-wide world: threshold = 10 * 400/4200 * boost ≈
        // 0.952 * boost. A first Next(8000) of 1..4 misses at boost 1
        // (needs 0) and hits at boost 5 (threshold ≈ 4.76).
        let seed = (0..100_000i32)
            .find(|&s| (1..5).contains(&UnifiedRandom::new(s).next_max(8000)))
            .expect("a band seed");
        let mut plain = starfall_app();
        plain.world.seed = seed as u64;
        plain.rngs.reset(seed);
        let mut boosted = starfall_app();
        boosted.world.seed = seed as u64;
        boosted.world.starfall_boost = 5.0;
        boosted.rngs.reset(seed);
        let p1 = plain.player.clone();
        let rng = plain.rngs.stream(RngKey::UpdateWorldGen);
        spawn_natural_starfall(&plain.world, &mut plain.projectiles, p1.as_ref(), 0, 1, rng);
        let p2 = boosted.player.clone();
        let rng = boosted.rngs.stream(RngKey::UpdateWorldGen);
        spawn_natural_starfall(&boosted.world, &mut boosted.projectiles, p2.as_ref(), 0, 1, rng);
        assert!(
            plain.projectiles.slots().iter().all(|p| !p.active),
            "boost 1: the roll misses the ≈0.95 threshold"
        );
        assert!(
            boosted.projectiles.slots().iter().any(|p| p.active),
            "boost 5: the roll hits the ≈4.76 threshold"
        );
    }

    /// W4-d15 final phase: the afk gate (`WorldGen.cs:72641`,
    /// `afkCounter < 10800`) — a player at the ceiling keeps the luck
    /// roll spent but the targeted branch REFUSED (ai1 stays −1, no
    /// offset draws); the fresh twin targets (ai1 = 0). The seed forces
    /// the gate hit AND the luck-roll 0 (the zero-luck `Next(15)`).
    /// WRITTEN NOT RUN (code-only round).
    #[test]
    fn the_afk_ceiling_refuses_the_targeted_branch() {
        // Gate hit (Next(8000) == 0), sky point (2 draws), luck roll
        // Next(15) == 0 — scan the 4-draw prefix. The joint probability
        // is ~1/120000 per seed, so the scan runs wide (1e6 → <0.03%
        // miss chance).
        let seed = (0..1_000_000i32)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                if r.next_max(8000) != 0 {
                    return false;
                }
                let _x = r.next_max(350);
                let _y = r.next_max(15);
                r.next_max(15) == 0
            })
            .expect("a gate+luck hit seed");
        let mut afk = starfall_app();
        afk.world.seed = seed as u64;
        afk.rngs.reset(seed);
        // Both twins put the player above the surface gate
        // (`player_y < world_surface*16` = 1200; the stock spawn's feet
        // already sit at `floorY*16 - height` = 1158, `Player.cs:38342`, but
        // the lift is explicit so the fixture does not ride on that) so the
        // afk term is the ONLY difference between the twins.
        afk.player.as_mut().unwrap().y = 100.0;
        afk.player.as_mut().unwrap().afk_counter =
            crate::player::AFK_TIME_NEEDED_FOR_NO_LUCKY_STARS;
        let mut fresh = starfall_app();
        fresh.world.seed = seed as u64;
        fresh.rngs.reset(seed);
        fresh.player.as_mut().unwrap().y = 100.0;
        let p1 = afk.player.clone();
        let rng = afk.rngs.stream(RngKey::UpdateWorldGen);
        spawn_natural_starfall(&afk.world, &mut afk.projectiles, p1.as_ref(), 0, 1, rng);
        let p2 = fresh.player.clone();
        let rng = fresh.rngs.stream(RngKey::UpdateWorldGen);
        spawn_natural_starfall(&fresh.world, &mut fresh.projectiles, p2.as_ref(), 0, 1, rng);
        let a = afk.projectiles.slots().iter().find(|p| p.active).expect("the afk spawn");
        let f = fresh.projectiles.slots().iter().find(|p| p.active).expect("the fresh spawn");
        assert_eq!(a.ai[1], -1.0, ":72641 — the afk gate refuses the target");
        assert_eq!(f.ai[1], 0.0, "the fresh player targets (FindClosest = 0)");
        // The afk arm skipped the two offset draws: its first-spawn X
        // stays the sky roll, the fresh twin's rides the player offset.
        let mut twin = UnifiedRandom::new(seed);
        let _gate = twin.next_max(8000);
        let sky_x = (twin.next_max(350) + 100) as f32 * 16.0;
        let _y = twin.next_max(15);
        let _luck = twin.next_max(15);
        assert_eq!(a.pos.x + 8.0, sky_x, "the afk spawn keeps the sky X");
        let n = twin.next_range(1, 640);
        let off = twin.next_range(-n, n + 1);
        let px = fresh.player.as_ref().unwrap().x;
        assert_eq!(f.pos.x + 8.0, px + off as f32, "the fresh spawn rides the offset");
    }

    /// A05-0066 — `WorldGen.SpawnStormLightning` (`WorldGen.cs:72693-72725`)
    /// walks `Main.player[0..255]`: the host's synced peers join the local seat
    /// in ascending slot order, with their zones (`36 SyncPlayerZone`), sleeping
    /// bit and held fishing pole read from `PlayerNet`.
    #[test]
    fn a05_0066_storm_lightning_roster_includes_remote_players_by_slot() {
        use super::storm_strike_players;
        use crate::net::{NetItem, PlayerNet};
        let mut app = fresh_app();
        app.player = Some(crate::player::Player::spawn(&app.world));
        let local = app.player.as_mut().unwrap();
        local.x = 100.0;
        local.y = 200.0;
        local.vx = 1.5;
        local.dead = false;
        let local_box = (local.width, local.height);
        app.scene_metrics.zone_rain = true;

        let mut peer5 = PlayerNet::default();
        peer5.id = 5;
        peer5.x = 640.0;
        peer5.y = 320.0;
        peer5.vx = -2.0;
        // bitsByte29[0] = sleeping (`NetMessage.cs:487`).
        peer5.control_flags_d.set(0, true);
        // zone3[6] = ZoneRain, zone1[5] = ZoneSnow (`Player.cs:3678,3474`).
        peer5.zone.zone3.set(6, true);
        peer5.zone.zone1.set(5, true);
        // Selected slot 0 = Wood Fishing Pole (2289, fishingPole 5).
        peer5.selected = 0;
        peer5.inventory.insert(
            0,
            NetItem { kind: 2289, stack: 1, ..Default::default() },
        );
        let mut peer2 = PlayerNet::default();
        peer2.id = 2;
        peer2.x = 320.0;
        peer2.y = 160.0;
        peer2.dead = true;
        app.remote_players.insert(5, peer5);
        app.remote_players.insert(2, peer2);
        // A peer entry keyed by the local slot is not a second player.
        let local_id = app.local_id;
        app.remote_players.insert(local_id, PlayerNet::default());

        let roster = storm_strike_players(&app);
        assert_eq!(roster.len(), 3, "local seat + peers 2 and 5, one per slot");
        assert_eq!(
            roster[0].center,
            glam::Vec2::new(100.0 + local_box.0 * 0.5, 200.0 + local_box.1 * 0.5),
            "slot local_id comes first"
        );
        assert!(roster[0].zone_rain && !roster[0].zone_snow);
        assert!(roster[1].dead, "peer 2 is dead");
        assert_eq!(
            roster[1].center,
            glam::Vec2::new(320.0 + crate::player::WIDTH * 0.5, 160.0 + crate::player::HEIGHT * 0.5)
        );
        assert_eq!(
            roster[2].center,
            glam::Vec2::new(640.0 + crate::player::WIDTH * 0.5, 320.0 + crate::player::HEIGHT * 0.5)
        );
        assert_eq!(roster[2].vx, -2.0);
        assert!(roster[2].zone_rain, "zone3[6] -> ZoneRain");
        assert!(roster[2].zone_snow, "zone1[5] -> ZoneSnow");
        assert!(roster[2].sleeping, "bitsByte29[0] -> sleeping");
        assert!(roster[2].holding_fishing_pole, "selected 2289 is a pole");
        assert_eq!(roster[2].afk_counter, 0, "afkCounter is not on the wire");
    }

    /// A05-0066 — a host peer in the rain zone is rolled by
    /// `SpawnStormLightning` like the C# `Main.player[j]` loop, with its
    /// sleeping (`num4 *= 2`) and held fishing pole (`num4 *= 2`) multipliers
    /// (`WorldGen.cs:72706-72724`). The seed's first `Next(150)` hits but
    /// `Next(600)` misses: a port that dropped the ×4 would spend the roll and
    /// the 400-attempt scan's 800 draws, a port that skipped the peer spends
    /// none, and the C# path spends exactly the one `Next(600)` miss.
    #[test]
    fn a05_0066_remote_rain_player_rolls_with_sleeping_and_fishing_multipliers() {
        use super::spawn_storm_lightning_tick;
        use crate::net::{NetItem, PlayerNet};
        // A seed where the base 150 roll hits (a port that dropped the
        // sleeping/fishing x4 would spend the roll AND the 400-attempt scan)
        // while the real 600 roll misses (exactly one draw, no scan).
        let seed = (0..100_000i32)
            .find(|&s| UnifiedRandom::new(s).next_max(150) == 0 && UnifiedRandom::new(s).next_max(600) != 0)
            .expect("a seed where 150 hits and 600 misses");
        let mut app = fresh_app();
        app.world.seed = seed as u64;
        app.rngs.reset(seed);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.wind.storming = true;
        app.scene_metrics.zone_rain = false; // local is out of the rain: no roll
        let mut peer = PlayerNet::default();
        peer.id = 4;
        peer.x = 3200.0;
        peer.y = 3200.0;
        peer.zone.zone3.set(6, true); // ZoneRain
        peer.control_flags_d.set(0, true); // sleeping
        peer.selected = 0;
        peer.inventory.insert(
            0,
            NetItem { kind: 2289, stack: 1, ..Default::default() },
        );
        app.remote_players.insert(4, peer);
        let pristine = UnifiedRandom::new(seed);
        let mut one_draw = pristine.clone();
        assert_ne!(one_draw.next_max(600), 0, "the x4 roll misses Next(600)");
        let mut base_150 = UnifiedRandom::new(seed);
        assert_eq!(base_150.next_max(150), 0, "a dropped x4 would hit Next(150) and scan");
        spawn_storm_lightning_tick(&mut app);
        let after = app.rngs.stream(RngKey::UpdateWorldGen).clone();
        assert_ne!(after, pristine, "the remote peer's roll is spent on the stream");
        assert_eq!(
            after, one_draw,
            "exactly one Next(600) roll: sleeping x2 and fishing x2 applied, no base-150 scan"
        );
        assert!(
            app.projectiles.slots().iter().all(|p| !p.active),
            "the all-air world has no lightning attractor, so no bolt spawns"
        );
    }

    /// A09-0197 / `MessageBuffer.cs:3927-3931`, `NPC.cs:49160-49169` +
    /// `:3937-3939`: the Host&Play client is the host's own loopback peer at
    /// slot 0 and runs `WorldGen.TreeGrowFX` (`:29902-29939`) on the bare
    /// `Main.rand` stream when the host's 112 kind 1 lands. The port folds that
    /// client into `NetRole::Host`, so the host's `TreeGrowFXCheck` arm must
    /// also draw the burst locally when a local player is present (35 gores
    /// for the height-5 / style-910 fixture, like single player); a headless
    /// host only relays the broadcast and spends no bare-stream draws.
    #[test]
    fn a09_0197_host_tree_grow_fx_loops_back_to_local_player() {
        let tree_world = || {
            let mut w = World::new("fx".into(), 64, 64);
            for x in 8..14 {
                let i = w.index(x, 20);
                w.tiles[i] = tr_core::tile::Tile {
                    kind: 2,
                    flags: tr_core::tile::FLAG_ACTIVE,
                    ..Default::default()
                };
            }
            for dy in 0..5 {
                let i = w.index(10, 19 - dy);
                let (fx, fy) = if dy == 4 { (22, 198) } else { (0, 0) };
                w.tiles[i] = tr_core::tile::Tile {
                    kind: 5,
                    frame_x: fx,
                    frame_y: fy,
                    flags: tr_core::tile::FLAG_ACTIVE,
                    ..Default::default()
                };
            }
            w
        };
        let run = |host: bool, with_player: bool| -> (i32, bool, u8) {
            let mut app = fresh_app();
            if host {
                app.net = crate::app::NetRole::Host(
                    crate::net::Server::start(0, String::new()).expect("ephemeral bind"),
                );
                // `in_world_pause_gates` mirrors the role netMode onto the
                // pool; a Host pool is at 2 during the growth pass.
                app.gore.net_mode = 2;
            }
            if with_player {
                app.player = Some(crate::player::Player::spawn(&app.world));
            }
            let mut world = tree_world();
            let mut rng = UnifiedRandom::new(world.seed as i32);
            assert_eq!(
                tr_core::tree::tree_grow_fx_check(&world, 10, 19),
                Some((5, 910)),
                "fixture is a height-5 forest tree"
            );
            let gore_before = app.gore.slots().iter().filter(|g| g.active).count() as i32;
            let global_before = app.rngs.global().clone();
            {
                use tr_core::growth::GrowthSink;
                let mut sink = super::GrowthInlineSink { app: &mut app };
                sink.tree_grow_fx(&mut world, &mut rng, 10, 19);
            }
            let gore_after = app.gore.slots().iter().filter(|g| g.active).count() as i32;
            (
                gore_after - gore_before,
                *app.rngs.global() != global_before,
                app.gore.net_mode,
            )
        };
        let (sp_gore, sp_global_drew, _) = run(false, true);
        assert_eq!(sp_gore, 35, "netMode 0: TreeGrowFX spawns 15 trunk + 20 crown gores");
        assert!(
            !sp_global_drew,
            "netMode 0 draws on the UpdateWorldGen stream, not the bare Main.rand"
        );
        let (host_gore, host_drew, host_mode_after) = run(true, true);
        assert_eq!(host_gore, 35, "Host&Play loopback draws the same 35 gores");
        assert!(host_drew, "the loopback FX rides the bare Main.rand stream");
        assert_eq!(host_mode_after, 2, "the pool's server netMode is restored");
        let (bare_gore, bare_drew, _) = run(true, false);
        assert_eq!(bare_gore, 0, "headless host only relays the 112 broadcast");
        assert!(!bare_drew, "headless host spends no bare Main.rand draws");
    }
}
