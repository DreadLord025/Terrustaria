//! The world clock (plan stage A4): `Main.time`'s day/night wrap, the `TR_DAY`
//! freeze pin and the `Main.Disco*` colour cycle.

use tr_core::{UnifiedRandom, World};

use crate::app::App;

/// The app-side inputs `UpdateTime_StartNight`'s natural EoC/mech rolls read
/// (`Main.cs:67092-67197`): a 200-life/10-defence player exists, the town
/// NPC count (the `>= 4` gate) and any active boss (`flag2`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NightBossCtx {
    pub eoc_ready: bool,
    pub town_npc_count: i32,
    pub any_boss_alive: bool,
}

/// The broadcasts `UpdateTime_StartNight`'s natural rolls owe (returned so
/// the app layer emits them in the C# order: EoC `misc[9]`, mech
/// `misc[28..30]`/`misc[108]`, then the blood moon `misc[8]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct NightBossEvents {
    pub eye_spawned: bool,
    /// 0 = none, 1 Destroyer, 2 Twins, 3 Skeletron Prime.
    pub hard_boss: i32,
    /// The Mechdusa arm (`WorldGen.spawnHardBoss = Next(3)+1` under the
    /// remix+FTW pair): `Lang.misc[108]` instead of `misc[27 + hard_boss]`.
    pub mechdusa: bool,
}

/// `Main.CanStartInvasion` / `Main.StartInvasion`'s 200-life census
/// (`Main.cs:66244-66251`, `:66265-66271`) — the dawn roll arms a
/// `StartInvasion` only when a live player qualifies. The C# walks all 255
/// slots (`player[i].active && player[i].statLifeMax >= 200`): the host's own
/// slot is `app.player`, the connected peers are the `remote_players`
/// snapshots (presence = active, `max_hp` = the synced `statLifeMax`).
pub(crate) fn can_start_invasion(app: &App) -> bool {
    app.player.as_ref().is_some_and(|p| p.max_hp >= 200)
        || app.remote_players.values().any(|p| p.max_hp >= 200)
}

/// The `UpdateTime_StartNight` roll inputs from the live App.
pub(crate) fn night_boss_ctx(app: &App) -> NightBossCtx {
    NightBossCtx {
        // `Main.cs:67099`: `active && statLifeMax >= 200 && statDefense > 10`
        // over all 255 slots. `statDefense` is never synced for a remote slot
        // (`MessageBuffer.cs:1004-1111`'s 13 `PlayerState` carries the life
        // pair but no defence; the host's peer copy keeps the int default 0),
        // so the C# loop's remote slots can never pass `statDefense > 10` and
        // the gate reduces to the local slot (c2653).
        eoc_ready: app
            .player
            .as_ref()
            .is_some_and(|p| p.max_hp >= 200 && p.stat_defense > 10),
        // `:67113-67119`: every active `townNPC` counts — the pets, the Old
        // Man (37) and the Tax Collector (441) included. `Main.cs:67115`
        // reads the flag itself, so the Skeleton Merchant (453), whose
        // `isLikeATownNPC` row never sets `townNPC`, is NOT counted (I9-15b).
        town_npc_count: app
            .npcs
            .iter()
            .filter(|n| n.hp > 0 && n.kind.is_town_npc_flag())
            .count() as i32,
        // `:67130-67136`: any active `NPC.boss`.
        any_boss_alive: app.npcs.iter().any(|n| n.hp > 0 && n.boss),
    }
}

/// The blood-moon `statLifeMax > 120` census (`Main.cs:67179-67187`): the C#
/// loops all 255 slots (`player[m].active && player[m].statLifeMax > 120`).
/// `local_over_120` is the caller's own-slot reading (`app/frame/world.rs`);
/// every connected peer in `remote_players` counts by its synced `max_hp`
/// (`statLifeMax`; presence = active) (c2653).
fn any_life_over_120_with_remotes(app: &App, local_over_120: bool) -> bool {
    local_over_120 || app.remote_players.values().any(|p| p.max_hp > 120)
}

/// `Main.ShouldNormalEventsBeAbleToStart` (`Main.cs:67042-67050`): the three
/// "event already running" states fall through to `true` (the roll gates then
/// suppress on `stopEvents == true`); otherwise the answer is
/// `LanternNight.LanternsUp`.
pub(crate) fn should_normal_events_be_able_to_start(app: &App) -> bool {
    if !app.world.lunar_apocalypse_is_up
        && !app
            .npcs
            .iter()
            .any(|n| n.hp > 0 && n.kind == crate::npc::NpcKind::MoonLordCore)
        && app.world.moon_lord_countdown <= 0
    {
        crate::world_events::lanterns_up(&app.world_events)
    } else {
        true
    }
}

/// `Main.time`: a 15-minute day (`0..54000`) and a 9-minute night (`0..32400`) at 60
/// ticks per second, times the dial fast-forward rate. Returns the `(blood moon,
/// eclipse)` starts so the host broadcasts them (`ChatColors.World`); `rng` is
/// the `_rngs["UpdateTime"]` stream (`Main.cs:17795`), `any_player_life_over_120`
/// the `statLifeMax > 120` gate (`Main.cs:67179-67187`);
/// [`advance_time_with_events`] folds the connected peers' `max_hp` into it
/// (c2653).
///
/// W4-f39: `date` is the caller-pinned wall-clock `(month, day)` the dawn
/// season checks read (`Main.checkXMas`/`checkHalloween`, `Main.cs:67231-67232`)
/// — the `FixtureClock` seam: the runtime passes `season::now_month_day()`,
/// a witness pins any date. The season re-derivation is draw-free.
///
/// `can_start_invasion` is `Main.CanStartInvasion`'s 200-life census
/// (`Main.cs:66244-66251`): a goblin/pirate `StartInvasion()` hit arms the
/// pending march ONLY when it passes, while the roll itself always draws
/// (`roll_morning_invasion`); with no qualifying player the pirate
/// `Next(30/60)` still runs because the C# `invasionType` stays 0.
pub(crate) fn advance_time(
    world: &mut World,
    dt: f32,
    rng: &mut UnifiedRandom,
    any_player_life_over_120: bool,
    can_start_invasion: bool,
    date: (u32, u32),
) -> (bool, bool) {
    let ((blood, eclipse), _) = advance_time_with_bosses(
        world,
        dt,
        rng,
        any_player_life_over_120,
        can_start_invasion,
        date,
        NightBossCtx::default(),
        false,
    );
    (blood, eclipse)
}

/// [`advance_time`] with the `UpdateTime_StartNight` natural boss-roll
/// inputs (`Main.cs:67092-67197`). The wrapper above keeps the test seam
/// draw-neutral on a world whose EoC/mech gates miss; the app path passes
/// the live [`NightBossCtx`] and emits the returned broadcasts.
pub(crate) fn advance_time_with_bosses(
    world: &mut World,
    dt: f32,
    rng: &mut UnifiedRandom,
    any_player_life_over_120: bool,
    can_start_invasion: bool,
    date: (u32, u32),
    boss: NightBossCtx,
    stop_events: bool,
) -> ((bool, bool), NightBossEvents) {
    // The bare-World seam (unit tests, the net tick) has no App pre-roll: the
    // dusk/dawn app preludes are the caller's [`advance_time_with_events`] /
    // [`skip_to_time`] work, so both flags stay false here.
    advance_time_with_bosses_inner(
        world,
        dt,
        rng,
        any_player_life_over_120,
        can_start_invasion,
        date,
        boss,
        stop_events,
        false,
        false,
        // The bare-World seam has no net role; the natural EoC/mech/blood
        // rolls run exactly as the single-player C# (`netMode != 1`).
        false,
    )
}

/// [`advance_time_with_bosses`] with the app prelude flags: `dusk_prelude_done`
/// says [`start_night_prelude`] already ran the C# `:67063-67078` block (so
/// [`start_night`] must not re-roll `Star.NightSetup`), and `dawn_prelude_done`
/// says [`start_day_angler_swap`] already ran `AnglerQuestSwap` and the app
/// caller will run the `CheckMorning` pair + the eclipse/invasion cluster after
/// the body (so [`start_day`] must not re-arm the angler request or roll).
#[allow(clippy::too_many_arguments)]
fn advance_time_with_bosses_inner(
    world: &mut World,
    dt: f32,
    rng: &mut UnifiedRandom,
    any_player_life_over_120: bool,
    can_start_invasion: bool,
    date: (u32, u32),
    boss: NightBossCtx,
    stop_events: bool,
    dusk_prelude_done: bool,
    dawn_prelude_done: bool,
    is_client: bool,
) -> ((bool, bool), NightBossEvents) {
    let mut blood_moon_started = false;
    let mut eclipse_started = false;
    let mut boss_events = NightBossEvents::default();
    // `Main.cs:64962-64965`: `UpdateTimeRate()` picks the rate, then the
    // per-tick `time += dayRate` add lands before the boundary checks read the
    // post-add value. The seam's `dt` is in seconds, so quantize it to whole
    // 60 Hz ticks: the C# adds the INTEGER `dayRate` once per tick, never the
    // f32 `0.1 s`-widened `(double)(float)0.1 * 60 * 60 = 360.0000054`.
    // The seam's 0.1 s frame clamp (`frame.rs`) caps a batched call at 6 ticks
    // x dayRate 60 = 360; the runtime caller is the 60 Hz `FixedStepper`
    // (`app/frame/world.rs`, `step.rs`), so a real call advances one tick
    // (at most 60 at the dial's 60x rate). Either way this is far below the
    // 32400 night length, so one call crosses at most one boundary (a20-s07-3).
    let mut t = post_add_time(world, dt);
    if world.day_time {
        // `Main.cs:66988-66990` (the `UpdateTime` day branch, beside the
        // blood-moon clear): `stopMoonEvent` runs before the dusk check — the
        // port carried the blood moon's clear to the dawn boundary
        // (`advance_time_with_events`), so the day branch stops the moon
        // event alone. No-op unless a flag is up during the day.
        // `Main.stopMoonEvent` (`Main.cs:11256-11280`): a client clears the
        // flags but keeps the point/wave counters (`netMode != 1`).
        stop_moon_event(world, is_client);
        // `Main.cs:66986-66988` - the day branch clears the pending natural
        // boss spawns too (`spawnHardBoss = 0; spawnEye = false;`).
        world.spawn_hard_boss = 0;
        world.spawn_eye = false;
        // `Main.cs:66988`: `Main.bloodMoon = false;` runs on EVERY day tick.
        // The dawn boundary already cleared it (`:67228`), so this is the
        // redundant-but-faithful C# line (B8).
        world.blood_moon = false;
        // `Main.cs:66990`: `if (Main.time > 54000.0)` — STRICT, so a clock
        // resting exactly on 54000.0 is still the day.
        if t > 54000.0 {
            (blood_moon_started, boss_events) = start_night(
                world,
                rng,
                any_player_life_over_120,
                boss,
                stop_events,
                dusk_prelude_done,
                is_client,
            );
            t = 0.0;
        }
    // `Main.cs:66978`: `if (Main.time > 32400.0)` — STRICT the other way too.
    } else {
        // `Main.cs:66905`: `eclipse = false;` runs on EVERY night tick.
        world.eclipse = false;
        if t > 32400.0 {
            eclipse_started = start_day(
                world,
                rng,
                date,
                can_start_invasion,
                stop_events,
                dawn_prelude_done,
                is_client,
            );
            t = 0.0;
        }
    }
    world.time = t;
    ((blood_moon_started, eclipse_started), boss_events)
}

/// `Main.UpdateTime_StartNight` (`Main.cs:67051-67204`) — the world-level
/// half: the dial/cooldowns, the daily latches, `Star.NightSetup`'s boost
/// roll, the blood-moon roll and the clock reset. Shared by the natural
/// dusk wrap ([`advance_time`]) and `Main.SkipToTime`
/// (`Main.cs:67019-67040`, the Journey set-night buttons), which loops the
/// same `UpdateTime_Start*` calls.
fn start_night(
    world: &mut World,
    rng: &mut UnifiedRandom,
    any_player_life_over_120: bool,
    boss: NightBossCtx,
    stop_events: bool,
    prelude_done: bool,
    is_client: bool,
) -> (bool, NightBossEvents) {
    // `Main.cs:67053-67061`: the moondial's flag clears and its cooldown
    // ticks down before the clock reset.
    world.fast_forward_to_dusk = false;
    world.moondial_cooldown = world.moondial_cooldown.saturating_sub(1);
    // `NPC.ResetBadgerHatTime()` (`Main.cs:67062` → `NPC.cs:79896-79899`):
    // the daily EoC/WoF death latches clear at dusk (the Badger's Hat needs
    // both in ONE day).
    world.eoc_killed_today = false;
    world.wof_killed_today = false;
    // `Star.NightSetup` (`Main.cs:67064` → `Star.cs:41-60`): the
    // starfall-boost roll runs BEFORE the blood-moon roll in the C#
    // StartNight (W4-d15 final — the growth pass's starfall gate consumes
    // `world.starfall_boost`). 1-3 `UpdateTime` draws per dusk (the gate +
    // the taken band's range roll). The app path rolls this in
    // [`start_night_prelude`] at the C# position ahead of the party/lantern
    // pair (B4), so `prelude_done` skips the duplicate draw here.
    if !prelude_done {
        let tenth = world
            .seeds
            .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        world.roll_starfall_night_setup(tenth, rng);
    }
    // `Main.cs:67087`: `eclipse = false;` on every StartNight (the App tail
    // keeps the pre-clear snapshot for the progression-3 credit).
    world.eclipse = false;
    // `UpdateTime_StartNight`'s natural EoC/mech rolls (`Main.cs:67092-
    // 67197`) run between `Star.NightSetup` and the blood-moon roll. Each
    // draw is the C#'s short-circuit order:
    let mut events = NightBossEvents::default();
    let bosses_keep_spawning = world.seeds.bosses_keep_spawning();
    // `Main.cs:67092`: `if (!Main.IsFastForwardingTime() && !stopEvents)`
    // gates the whole natural cluster (EoC / mech / blood moon). I9-17.
    let mut blood_moon_started = false;
    if !world.is_fast_forwarding() && !stop_events {
        // `netMode != 1` gates the natural EoC/mech spawn rolls
        // (`Main.cs:67094` `… && netMode != 1`, `:67127` `netMode != 1 && …`):
        // a multiplayer client never draws or arms them. The blood-moon roll
        // below still consumes its sample on a client (the C#
        // `rand.Next(maxValue2)` precedes the `netMode` operand at `:67179`);
        // only its state write is host-only.
        if !is_client {
        // `:67096-67125` — the Eye of Cthulhu arm. The `flag && Next(max)` reads
        // left-to-right: the draw only happens when the 200-life/10-defence
        // player exists.
        // `WorldGen.Skyblock.noAltars` (`WorldGen.cs:3104-3122`): the cached
        // census, seeded by `scan_skyblock_low_tiles` (`ScanTiles`
        // `:3191-3218` + `Calculate`), cleared only by EoC's altar drop
        // (`NPC.cs:80574`) — never re-derived from live tiles at dusk.
        if !world.downed_eoc || bosses_keep_spawning || world.skyblock_no_altars {
        let max_value = if world.skyblock_low_tiles { 10 } else { 3 };
        if boss.eoc_ready && rng.next_max(max_value) == 0 && boss.town_npc_count >= 4 {
            world.spawn_eye = true;
            events.eye_spawned = true;
        }
    }
    // `:67127-67173` — the mechanical-boss arm.
    if !world.pumpkin_moon
        && !world.dd2_event_ongoing
        && !world.snow_moon
        && (world.altars_smashed > 0 || world.skyblock_low_tiles)
        && world.hard_mode
        && !world.spawn_eye
        && rng.next_max(10) == 0
    {
        if !boss.any_boss_alive
            && (!world.downed_mech_boss1
                || !world.downed_mech_boss2
                || !world.downed_mech_boss3
                || bosses_keep_spawning)
        {
            if world.seeds.mechdusa() {
                // `:67139-67146`: remix + FTW.
                if rng.next_max(2) == 0 {
                    events.hard_boss = rng.next_max(3) + 1;
                    world.spawn_hard_boss = events.hard_boss;
                    events.mechdusa = true;
                }
            } else {
                // `:67149-67170`: up to 1000 `Next(3)+1` picks; the first
                // undefeated (or keep-spawning) mech wins.
                for _ in 0..1000 {
                    let n = rng.next_max(3) + 1;
                    let allowed = match n {
                        1 => !world.downed_mech_boss1 || bosses_keep_spawning,
                        2 => !world.downed_mech_boss2 || bosses_keep_spawning,
                        _ => !world.downed_mech_boss3 || bosses_keep_spawning,
                    };
                    if allowed {
                        events.hard_boss = n;
                        world.spawn_hard_boss = n;
                        break;
                    }
                }
            }
        }
    }
        } // `!is_client`: the natural EoC/mech spawn rolls (`Main.cs:67094`/`:67127`)
    // `UpdateTime_StartNight`'s blood-moon roll (`Main.cs:67174-67196`):
    // one `Main.rand` draw at the boundary (`Next(maxValue)` in the C#; the
    // port's uniform-threshold form), through the named `UpdateTime` stream
    // the stage runs under. `:67179` gates the DRAW on
    // `!WorldGen.spawnEye && Main.moonPhase != 4` — an armed EoC or a new
    // moon does not consume a `UpdateTime` sample (and cannot stack with a
    // blood moon). W4-g70 lane 8: the tenth-anniversary flag
    // (`:67175-67178`) is live now — 1-in-6 on the seed.
    let anniversary = world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
    blood_moon_started = if !world.spawn_eye && world.moon_phase != 4 {
        let roll = rng.next_double();
        // `Main.cs:67179`: the draw precedes the `netMode != 1` operand, so a
        // client still consumes the sample; only the host raises the flag.
        if !is_client {
            world.roll_blood_moon(roll, anniversary, any_player_life_over_120, world.spawn_eye)
        } else {
            false
        }
    } else {
        false
    };
    } // `:67092`'s `!IsFastForwardingTime() && !stopEvents`
    // `Main.cs:67198-67199`: `Main.time = 0.0; Main.dayTime = false;` — the
    // overshoot past the boundary is discarded, not wrapped.
    world.time = 0.0;
    world.day_time = false;
    (blood_moon_started, events)
}

/// `Main.stopMoonEvent` (`Main.cs:11256-11280`): both event flags clear
/// unconditionally; the `NPC.totalInvasionPoints`/`waveKills`/`waveNumber`
/// resets sit inside `if (netMode != 1)`, so a multiplayer client keeps the
/// server's counters (c2655). [`World::stop_moon_event`] is the single-player
/// arm.
fn stop_moon_event(world: &mut World, is_client: bool) {
    if !is_client {
        world.stop_moon_event();
        return;
    }
    if world.pumpkin_moon || world.snow_moon {
        world.pumpkin_moon = false;
        world.snow_moon = false;
    }
}

/// `Main.UpdateTime_StartDay` (`Main.cs:67206-67308`) — the world-level half:
/// the dial/cooldowns, the season trio, `stopMoonEvent`, the clock reset, the
/// moon-phase bump, the drunk flip, the angler request and the
/// eclipse/invasion rolls. Shared by the natural dawn wrap and `SkipToTime`.
fn start_day(
    world: &mut World,
    rng: &mut UnifiedRandom,
    date: (u32, u32),
    can_start_invasion: bool,
    stop_events: bool,
    prelude_done: bool,
    is_client: bool,
) -> bool {
    // `Main.cs:67208`: `WorldGen.ResetTreeShakes()` (the port re-rolls shakes
    // through the random pass; no world field).
    // `Main.cs:67209-67213`/`:67235-67238`: the sundial's flag clears and its
    // cooldown ticks down.
    world.fast_forward_to_dawn = false;
    world.sundial_cooldown = world.sundial_cooldown.saturating_sub(1);
    // `Main.cs:67217-67220`: `invasionDelay--` at dawn (the post-invasion
    // cooldown).
    world.invasion_delay = world.invasion_delay.saturating_sub(1);
    // W4-f39: `UpdateTime_StartDay`'s season trio (`Main.cs:67230-67232`)
    // — `CheckForMoonEventsStartingTemporarySeasons()` + `checkXMas()` +
    // `checkHalloween()`, BEFORE `stopMoonEvent` (`:67233`) clears the moon
    // state the temporary-season check reads. Draw-free; the date is the
    // caller-pinned seam.
    //
    // `Main.cs:11206`: the temporary-season re-derivation sits inside the
    // C#'s `if (netMode != 1)` — a multiplayer client skips that whole block
    // (its `force*ForToday` pair keeps the values the server sent) and runs
    // only the two unguarded date checks (`:67231-67232`). `is_client` is
    // the call site's `Main.netMode == 1` ([`App::is_client`]).
    world.refresh_seasons_with_client(date.0, date.1, is_client);
    // `Main.cs:67223`/`:67234`: `Main.time = 0.0; Main.dayTime = true;`.
    // `Main.cs:67228`: `Main.bloodMoon = false;` — the dawn boundary clears
    // the blood moon inside the world-level StartDay (the App snapshot
    // `blood_moon_was_up` supplies the progression-5 credit).
    world.blood_moon = false;
    // `UpdateTime_StartDay`'s `Main.stopMoonEvent()` (`Main.cs:67233`): the
    // moon event ends at dawn — the flag clears are unconditional, the
    // point/wave resets are `netMode != 1` (c2655).
    stop_moon_event(world, is_client);
    world.time = 0.0;
    world.day_time = true;
    // `Main.cs:67239-67242`: `moonPhase++` with the wrap at 8 (`:19982`
    // reads it; the port's u8 range is 0..=7).
    world.moon_phase = if world.moon_phase >= 7 {
        0
    } else {
        world.moon_phase + 1
    };
    // `Main.cs:67244-67247`: `if (drunkWorld && netMode != 1)
    // WorldGen.crimson = !WorldGen.crimson;` — the drunk world flips the evil
    // flavour at every dawn on the host/single-player; a multiplayer client
    // keeps the synced flavour (c2654). No RNG draw.
    if world.seeds.contains(tr_core::seeds::SeedFlags::DRUNK) && !is_client {
        world.crimson = !world.crimson;
    }
    // `UpdateTime_StartDay`'s `Main.AnglerQuestSwap()` (`Main.cs:67214`) —
    // the day's quest re-roll is the FIRST call in the C#'s StartDay; the
    // bare-World seam arms the request and the app pass rolls it. The app
    // path ([`start_day_angler_swap`]) already ran the swap at the C#
    // position, so `prelude_done` must not re-arm the deferred request (it
    // would roll a second time in the next NPC pass) (B3).
    // `Main.AnglerQuestSwap` (`Main.cs:3969-3972`): `if (netMode == 1)
    // return;` — a client never arms (or draws) the swap (c2655).
    if !prelude_done && !is_client {
        world.angler_swap_pending = true;
    }
    // `UpdateTime_StartDay`'s dawn event cluster (`Main.cs:67261-67307`):
    // `if (netMode == 1) return;` at `:67252-67255` precedes
    // `NotifyProgressionEvent(1)` (`:67256`) and the cluster; `if (stopEvents)
    // return;` follows at `:67257-67260`. I9-17, c2655.
    if is_client {
        return false;
    }
    if stop_events {
        return false;
    }
    if prelude_done {
        // The app caller rolls the eclipse/invasion cluster after this body
        // (the C# position, after the moon-phase/drunk writes); return false.
        return false;
    }
    // The C# `if/else` - on hardmode-with-a-mech the eclipse roll is one
    // `Next(20)` and a hit ends the block; a miss (or a classic/no-mech world)
    // runs the invasion rolls. `roll_dawn_events` owns that exact draw order
    // (b3/I9-14).
    world.roll_dawn_events(rng, can_start_invasion)
}

/// [`advance_time`] plus the two phase-boundary achievement hooks the C#
/// runs inside `UpdateTime_StartNight`/`UpdateTime_StartDay`:
///
/// * dusk (`:67083-67087`): KILL_THE_SUN (progression 3) when the ending day
///   was an eclipse, then `Main.eclipse = false;` — both host-only (c2656);
/// * dawn (`:67224-67228`, `:67256`): BLOODBATH (progression 5) when the
///   ending night was a blood moon, then `Main.bloodMoon = false`, then
///   YOU_CAN_DO_IT (progression 1) on every dawn.
///
/// The C# clears `Main.eclipse` on every `StartNight` and `Main.bloodMoon`
/// on every `StartDay` (`stopMoonEvent` does **not** touch the blood moon),
/// so the clears ride the same boundary branches here.
pub(crate) fn advance_time_with_events(
    app: &mut App,
    dt: f32,
    any_player_life_over_120: bool,
) -> (bool, bool, NightBossEvents) {
    // `Main.cs:67181-67187`: the blood-moon 120-HP census walks all 255
    // slots, so a connected peer with `statLifeMax > 120` qualifies too
    // (c2653). The caller supplies the local-player reading.
    let any_player_life_over_120 =
        any_life_over_120_with_remotes(app, any_player_life_over_120);
    let eclipse_was_up = app.world.eclipse;
    let blood_moon_was_up = app.world.blood_moon;
    // `Main.CheckForMoonEventsScoreDisplay` (`Main.cs:11242-11254`) reads the
    // live moon event before `UpdateTime_StartDay`'s `stopMoonEvent` clears
    // it; the port snapshots the pair here because `start_day` stops the event
    // before the app-level tail.
    let moon_score = (
        app.world.pumpkin_moon,
        app.world.snow_moon,
        app.world.total_invasion_points,
    );
    let was_day = app.world.day_time;
    // I9-20: snapshot the `force*ForToday` pair BEFORE `start_day`'s
    // `refresh_seasons_with_client` (the C#
    // `CheckForMoonEventsStartingTemporarySeasons` captures the old values,
    // then broadcasts the flip).
    let force_seasons_before = (
        app.world.force_halloween_for_today,
        app.world.force_xmas_for_today,
    );
    // W4-f39: the runtime wall-clock date for the dawn season checks — read
    // ONCE per call (the C# reads `DateTime.Now` inside each check; the port
    // snapshots it at the boundary, the `FixtureClock` seam's runtime arm).
    let date = tr_core::season::now_month_day();
    // `Main.CanStartInvasion`'s 200-life gate (`Main.cs:66244-66251`): the
    // dawn roll arms a `StartInvasion` only when a live player qualifies,
    // but the roll DRAWS either way (the C# `invasionType` stays 0 with no
    // qualifying player, so the pirate roll still runs).
    let can_start_invasion = can_start_invasion(app);
    // `UpdateTime_StartNight`'s natural boss rolls (`Main.cs:67092-67197`)
    // read the live player/town-census/boss flags.
    let boss = night_boss_ctx(app);
    // `Main.cs:66902`: `stopEvents = ShouldNormalEventsBeAbleToStart()` at the
    // top of `UpdateTime`, BEFORE either boundary half; `StartNight` then ORs
    // `LanternNight.LanternsUp` after its `CheckNight` (`:67079-67082`).
    let mut stop_events = should_normal_events_be_able_to_start(app);
    // `Main.cs:67063-67078`: on a dusk cross the whole StartNight pre-roll runs
    // before the natural cluster — freeCake (`:67063`), `Star.NightSetup`
    // (`:67064`), `NPC.setFireFlyChance` (`:67065`), the BirthdayParty/
    // LanternNight `CheckNight` pair (`:67066-67067`) and the meteor
    // `Next(50)` (`:67071-67078`). `start_night` then skips its duplicate
    // Star roll (`dusk_prelude_done`).
    let dusk_prelude_done = crosses_dusk(&app.world, dt);
    // `Main.netMode == 1` (the port's [`App::is_client`]): the natural
    // EoC/mech spawn rolls are host-only (`Main.cs:67094`/`:67127`).
    let is_client = app.is_client();
    if dusk_prelude_done {
        start_night_prelude(app, is_client);
        if crate::world_events::lanterns_up(&app.world_events) {
            stop_events = true;
        }
    }
    // `Main.cs:66906-66958`: the pending EoC/mech spawn block runs on
    // `!Main.dayTime` (the post-add clock) BEFORE `UpdateTime_StartDay`, so it
    // still fires on the exact dawn-crossing tick. The post-advance caller
    // (`app/frame/world.rs`) skips that tick because `day_time` has already
    // flipped; run the C# position here as well (the external call is then a
    // no-op — the flags are cleared / `day_time` is true).
    //
    // `Main.cs:67214`: on the same dawn cross, `AnglerQuestSwap` draws BEFORE
    // the `BirthdayParty.CheckMorning` pair and the eclipse/invasion cluster —
    // the C# order (B3). The angler prelude runs after the pending spawns
    // (C# `:66908-66958` precede `:67214`).
    let dawn_prelude_done = crosses_dawn(&app.world, dt);
    if dawn_prelude_done {
        // `Main.cs:66908`/`:66920`: both pending spawn arms gate on
        // `netMode != 1`; a multiplayer client never spawns them locally.
        if !is_client {
            spawn_pending_night_bosses(app);
        }
        // `Main.cs:67214` → `Main.AnglerQuestSwap` (`Main.cs:3969-3972`):
        // `if (netMode == 1) return;` — the client draws nothing and leaves
        // the quest to the server (c2655).
        if !is_client {
            start_day_angler_swap(app);
        }
    }
    let ((blood_moon_started, mut eclipse_started), boss_events) = {
        let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
        advance_time_with_bosses_inner(
            &mut app.world,
            dt,
            rng,
            any_player_life_over_120,
            can_start_invasion,
            date,
            boss,
            stop_events,
            dusk_prelude_done,
            dawn_prelude_done,
            is_client,
        )
    };
    if was_day && !app.world.day_time {
        apply_start_night(app, eclipse_was_up, blood_moon_started, is_client);
        // `UpdateTime_StartNight` (`Main.cs:67123`/`:67144`/`:67155`/`:67161`/
        // `:67167`/`:67194`): the natural-roll chat rows ride BEFORE
        // `time = 0; dayTime = false;` and the `SendData(7)` (`:67200-67203`).
        broadcast_night_boss_events(app, boss_events);
        if blood_moon_started {
            announce_world(
                app,
                &crate::lang::text("LegacyMisc.8"),
                crate::chat::COLOR_WORLD,
            );
        }
        app.net_world_repush();
    } else if !was_day && app.world.day_time {
        // `Main.cs:67215-67256`: the party draw, the moon-score/season rows
        // and progression 1 run before the eclipse/invasion cluster (B3); a
        // client (`netMode == 1`) returns at `:67252-67255` before progression
        // 1 and the cluster; the cluster is the LAST statement in `StartDay`
        // (`:67261-67307`), so roll it after this tail when the dawn prelude
        // ran. `stopEvents` keeps it draw-free.
        apply_start_day(
            app,
            blood_moon_was_up,
            false,
            force_seasons_before,
            moon_score,
            is_client,
        );
        // `Main.cs:67248-67251`: the first `SendData(7)` (eclipse still false)
        // rides after `dayTime = true; moonPhase++` and BEFORE the eclipse
        // roll; a second follows the eclipse chat (`:67280`).
        app.net_world_repush();
        if dawn_prelude_done && !stop_events && !is_client {
            let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
            eclipse_started = app.world.roll_dawn_events(rng, can_start_invasion);
            if eclipse_started {
                let _ = app.notify_progression_net(2);
                // `Main.cs:67271`/`:67275`: the eclipse broadcast, then the
                // second `SendData(7)` (`:67278-67281`).
                broadcast_eclipse_start(app);
                app.net_world_repush();
            }
        }
    }
    // W4-g52 audit — the boundary `SendData(7)` re-pushes
    // (`UpdateTime_StartNight` `Main.cs:67200-67203`, `UpdateTime_StartDay`
    // `:67248-67251`/`:67278-67281`, `netMode == 2` only): the header carries
    // the new day flag + the cleared event flags to every client. Each send
    // rides AFTER the eclipse/blood-moon chat rows and clears above — the C#
    // `stopMoonEvent` (`:66989`/`:67233`) runs before its `SendData(7)`, so a
    // stale event flag must never ride the boundary header (the dusk witness
    // pins it).
    (blood_moon_started, eclipse_started, boss_events)
}

/// `ChatHelper.BroadcastChatMessage` (`ChatHelper.cs:51-64`) for a system
/// line: the local host `ChatMonitor` row plus, when hosting (`netMode == 2`
/// / `Main.dedServ`), the `NetModule{TEXT}` fan-out to every client
/// (`NetTextModule.SerializeServerMessage`, author 255).
fn announce_world(app: &mut App, text: &str, color: [u8; 3]) {
    app.chat.new_text(text, color);
    if let crate::app::NetRole::Host(server) = &app.net {
        use crate::app::netmodules::ModuleBody;
        let sm = crate::app::netmodules::ServerMessage {
            author: 255,
            text: text.to_string(),
            color: crate::net::Rgb(color[0], color[1], color[2]),
        };
        server.broadcast(&crate::net::S2c::NetModule {
            module: crate::app::netmodules::module_id::TEXT,
            body: sm.encode(),
        });
    }
}

/// [`announce_world`] for a keyed `NetworkText`
/// (`ChatHelper.BroadcastChatMessage(NetworkText, ...)`, `ChatHelper.cs:46-65`):
/// the local row shows the wire text resolved in this culture and the fan-out
/// keeps its `LocalizationKey` mode so each client resolves it in its own
/// culture (A08-0074).
fn announce_world_net(app: &mut App, text: &crate::chat::WireText, color: [u8; 3]) {
    app.chat.new_text_net(text.clone(), color);
    if let crate::app::NetRole::Host(server) = &app.net {
        server.broadcast(&crate::net::S2c::NetModule {
            module: crate::app::netmodules::module_id::TEXT,
            body: crate::app::netmodules::ServerMessage::net_text_body(
                255,
                text,
                crate::net::Rgb(color[0], color[1], color[2]),
            ),
        });
    }
}

/// The app-level `UpdateTime_StartNight` tail: the achievement fan-out and
/// the eclipse clear (`Main.cs:67083-67087`/`:67189-67194`). Split out so
/// `Main.SkipToTime` (`Main.cs:67019-67040`) — the Journey set-night buttons
/// — replays exactly the same boundary as the natural dusk wrap. The
/// pre-roll block (the `freeCake` clear and the `CheckNight` pair) lives in
/// [`start_night_prelude`], which must run BEFORE the rolls — I9-17b.
fn apply_start_night(
    app: &mut App,
    eclipse_was_up: bool,
    blood_moon_started: bool,
    is_client: bool,
) {
    // The eclipse/blood-moon farewell rows ride before the scheduler block:
    // the RNG borrow below (`UpdateTime`'s stream) is exclusive, so the
    // achievement fan-out (which needs `&mut App`) resolves first.
    // `Main.cs:67083-67087`: `if (eclipse && netMode != 1)
    // NotifyProgressionEvent(3);` then the unconditional `eclipse = false;`
    // — a client credits no KILL_THE_SUN (c2656).
    if eclipse_was_up && !is_client {
        let _ = app.notify_progression_net(3);
    }
    app.world.eclipse = false;
    // `Main.cs:67088-67091`: `if (netMode != 1)
    // NotifyProgressionEvent(0);` on every StartNight — the host/single-
    // player tail; a client emits neither row (c2656).
    if !is_client {
        let _ = app.notify_progression_net(0);
    }
    // W4-c36 — `UpdateTime_StartNight`'s natural blood-moon start fires
    // progression 4 beside the flag set (`Main.cs:67189-67194`: the
    // NotifyProgressionEvent + the Lang.misc[8] broadcast the caller rides).
    // No shipped row listens on id 4 (`AchievementInitializer` never calls
    // `Create(4)`) — the wire is the faithful no-op, like the C#'s.
    if blood_moon_started {
        let _ = app.notify_progression_net(4);
    }
    // StartNight: `eclipse = false` lives above (C# `:67087`, between the
    // progression-3 credit and the progression-0 one). The
    // `NPC.freeCake` clear, the town-spawn reset and the
    // BirthdayParty/LanternNight `CheckNight()` pair are NOT here: they run
    // in [`start_night_prelude`] BEFORE the natural EoC/mech/blood rolls
    // (`Main.cs:67063-67067` precede `:67092+`) - I9-17b.
}

/// `UpdateTime_StartNight`'s app-side pre-roll block (`Main.cs:67062-67079`):
/// the `NPC.freeCake` clear, `Star.NightSetup`, `NPC.setFireFlyChance`, the
/// `BirthdayParty.CheckNight()` / `LanternNight.CheckNight()` pair, the daily
/// town-spawn reset and the meteor `Next(50)`. Called BEFORE
/// [`advance_time_with_bosses`]'s natural rolls in the C# order: the pair runs
/// at `:67066-67067` after `Star.NightSetup` (`:67064`) and the firefly picks
/// (`:65224`), before the EoC draw at `:65269`, so the star/firefly/lantern
/// draws precede the roll outcomes on the one `UpdateTime` stream (I9-17b,
/// S1-F-14, B2/B4). The meteor roll at `:67071` follows the pair (B1).
fn start_night_prelude(app: &mut App, is_client: bool) {
    // `Main.cs:67063` - `NPC.freeCake = false` on EVERY dusk (W4-d120): the
    // cake gift only lives for the party day it was earned on; the
    // FreeCakeDialogue's talk arm (`world_sim/npcs.rs`) consumes it before
    // then, else the latch dies here.
    app.world_events.free_cake = false;
    // `Main.cs:67064` - `Star.NightSetup()` runs FIRST under the `UpdateTime`
    // swap, ahead of setFireFlyChance/the party pair (B4).
    let tenth = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
    {
        let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
        app.world.roll_starfall_night_setup(tenth, rng);
    }
    // `Main.cs:67065` — `NPC.setFireFlyChance()` (B2): its
    // `WorldGen.genRand` gates and `Main.rand` picks share this one
    // `UpdateTime` stream (c2658).
    {
        let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
        set_firefly_chances(&mut app.world, rng);
    }
    // `Main.cs:67066-67067`: `BirthdayParty.CheckNight()` then
    // `LanternNight.CheckNight()` — S1-F-14. The party half clears the
    // genuine/manual party and broadcasts the keyed `Lang.misc[99]` farewell;
    // the lantern half's `NaturalAttempt` is `if (Main.netMode != 1 &&
    // LanternsCanStart())` (`LanternNight.cs:80-104`), so a client draws
    // nothing and leaves the cooldown/flag writes to the server (c2657).
    let party_server = match &app.net {
        crate::app::NetRole::Host(server) => Some(server),
        _ => None,
    };
    crate::world_events::check_night_party(
        &mut app.world_events,
        &mut app.chat,
        party_server,
        is_client,
    );
    if !is_client {
        let gates = crate::world_events::LanternGates::from_world(&app.world, &app.npcs);
        let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
        crate::world_events::check_night_lanterns(
            &mut app.world_events,
            &gates,
            app.world.downed_moon_lord,
            &mut |lo, hi| rng.next_range(lo, hi),
        );
    }
    // `Main.cs:67068` — `WorldGen.mysticLogsEvent.StartNight()` (netMode != 1):
    // arms the night's fairy spawns and rescans the overworld for 488 logs
    // (`MysticLogFairiesEvent.cs:34-42`).
    if !is_client {
        crate::world_events::start_night_mystic_log(&app.world, &mut app.world_events);
    }
    // `WorldGen.prioritizedTownNPCType = 0` / `Main.checkForSpawns = 0`
    // (`Main.cs:67069-67070`): the daily town-spawn scheduler restarts.
    app.town_arrival.prioritized = None;
    app.town_arrival.check_for_spawns = 0;
    // `Main.cs:67071-67078` - the nightly meteor roll. It sits AFTER the
    // party/lantern pair and BEFORE the natural EoC/mech/blood cluster, and
    // draws on EVERY dusk (`Main.rand.Next(50)` is the leftmost operand), even
    // when `spawnMeteor` is already up or the dial is fast-forwarding (B1).
    // The gate lives in `weather::meteor_night_bookend` (the cited fix site);
    // it delegates to [`meteor_night_roll`].
    crate::world_sim::weather::meteor_night_bookend(app);
}

/// `Main.cs:67214` - the `UpdateTime_StartDay` angler half:
/// `Main.AnglerQuestSwap()`. It draws on the `UpdateTime` stream BEFORE the
/// `BirthdayParty.CheckMorning` pair and the eclipse/invasion cluster, the C#
/// order (B3). Split out of [`apply_start_day`] so the app path can run it
/// before [`start_day`]'s body.
fn start_day_angler_swap(app: &mut App) {
    // The port's resolver is request-driven (`world.angler_swap_pending`), so
    // arm it for this call; the resolver clears the flag after the roll, and
    // `start_day`'s `prelude_done` arm must not re-arm it for the next NPC
    // pass.
    app.world.angler_swap_pending = true;
    crate::world_sim::npcs::resolve_angler_swap(app);
}

/// `Star.NightSetup`'s `WorldGen.genRand` siblings — `NPC.setFireFlyChance`
/// (`NPC.cs:94635-94682`, called at `Main.cs:67065`): the per-dusk firefly /
/// butterfly / stinkbug chances. `WorldGen.genRand` is `Main.rand`
/// (`WorldGen.cs:4349`) and UpdateTime runs under `SwapRandom("UpdateTime")`
/// (`Main.cs:18075-18078`), so the `genRand` gates and the `Main.rand` picks
/// are one stream, interleaved in C# source order (c2658): the `Next(9)` gate
/// → 3 picks, or 0 when the `Next(3)` gate hits, or 3 picks; then the
/// `Next(3)` butterfly gate → the pick and the `Next(5)` gate.
/// `fireFlyChance`/`fireFlyFriendly`/`fireFlyMultiple`/`stinkBugChance`
/// persist on `World::firefly_chance` / `World::firefly_friendly` /
/// `World::firefly_multiple` / `World::stink_bug_chance` (the night firefly
/// arm and the Lavafly extras read the first and third).
pub(crate) fn set_firefly_chances(world: &mut World, rng: &mut UnifiedRandom) {
    if rng.next_max(9) == 0 {
        world.firefly_chance = rng.next_range(5, 10);
        world.firefly_friendly = rng.next_range(1, 4);
        world.firefly_multiple = rng.next_range(3, 8);
    } else if rng.next_max(3) == 0 {
        // All three chances 999999: no `Main.rand` draws in this arm.
        world.firefly_chance = 999999;
        world.firefly_friendly = 999999;
        world.firefly_multiple = 999999;
    } else {
        world.firefly_chance = rng.next_range(10, 60);
        world.firefly_friendly = rng.next_range(2, 15);
        world.firefly_multiple = rng.next_range(6, 30);
    }
    if rng.next_max(3) == 0 {
        // `NPC.cs:94661-94665`: the if-arm forces `butterflyChance = 999999`
        // before the stink-bug draws — the stale value kept the butterflies
        // ambience alive (`a13-clock-02-1`/`a20-s04-2`).
        world.butterfly_chance = 999999;
        world.stink_bug_chance = rng.next_range(1, 14);
        // `NPC.cs:94663-94666`: `genRand.Next(5) == 0` forces stinkBugChance =
        // 999999.
        if rng.next_max(5) == 0 {
            world.stink_bug_chance = 999999;
        }
    } else {
        world.stink_bug_chance = 999999;
        world.butterfly_chance = rng.next_range(1, 21);
        if rng.next_max(5) == 0 {
            world.butterfly_chance = 999999;
        }
    }
    // `NPC.cs:94677-94681`: the tenth-anniversary halving of fireFlyChance
    // (and the butterfly chance); fireFlyMultiple is not halved.
    if world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY)
    {
        world.firefly_chance = (world.firefly_chance / 2).max(1);
        world.butterfly_chance = (world.butterfly_chance / 2).max(1);
    }
}

/// `Main.cs:67071-67078` - `UpdateTime_StartNight`'s nightly meteor roll:
/// `Main.rand.Next(50) == 0 && netMode != 1 && NPC.downedBoss2` raises
/// `WorldGen.spawnMeteor`, then `!isThereAWorldSurface` cancels it. The draw is
/// unconditional (`Next(50)` is the leftmost operand), so it runs on every dusk
/// whether or not the flag is already up or the dial is fast-forwarding.
pub(crate) fn meteor_night_roll(world: &mut World, rng: &mut UnifiedRandom, is_client: bool) {
    let rolled = tr_core::worldgen::meteor::night_roll(rng, world.downed_eow);
    if rolled && !is_client {
        world.spawn_meteor = true;
    }
    // `Main.cs:2788` `isThereAWorldSurface = worldSurface > 50.0`.
    if world.world_surface <= 50.0 {
        world.spawn_meteor = false;
    }
}

/// The dusk boundary this call is about to cross: `Main.time`'s `> 54000`
/// test (`Main.cs:66990`) on the same post-add value
/// [`advance_time_with_bosses`] computes ([`post_add_time`]; the 0.1 s clamp
/// lives at the caller, `app/frame.rs`). Used by
/// [`advance_time_with_events`] so [`start_night_prelude`] runs only on a
/// real dusk, before the rolls.
fn crosses_dusk(world: &World, dt: f32) -> bool {
    world.day_time && post_add_time(world, dt) > 54000.0
}

/// The dawn boundary this call is about to cross: `Main.time`'s `> 32400`
/// test (`Main.cs:66978`) on the same post-add value
/// [`advance_time_with_bosses`] computes ([`post_add_time`]). Used by
/// [`advance_time_with_events`] so the pending EoC/mech block runs at the C#
/// position (before `UpdateTime_StartDay`) on the exact crossing tick.
fn crosses_dawn(world: &World, dt: f32) -> bool {
    !world.day_time && post_add_time(world, dt) > 32400.0
}

/// The post-add `Main.time` (`Main.cs:66797-66799`: `UpdateTimeRate(); time
/// += dayRate;`): the seam's `dt` is in seconds, so quantize it to whole
/// 60 Hz ticks and add the INTEGER `dayRate` once per tick — the C# never
/// adds the f32-widened fractional value. Shared by the boundary body and
/// the [`crosses_dusk`]/[`crosses_dawn`] preludes so both read the same
/// post-add clock (c2659).
fn post_add_time(world: &World, dt: f32) -> f64 {
    // The clock path already folds the creative powers into `dt` at the
    // caller (`advance_time_with_events` gets `s * rate`), so read the base
    // 60/5/1 rate here — not the stamped folded `day_rate()`.
    let rate = f64::from(world.base_day_rate());
    let ticks = (dt as f64 * 60.0).round();
    world.time + ticks * rate
}

/// The app-level `UpdateTime_StartDay` tail: the morning party pair, the
/// achievement fan-out and the blood-moon clear (`Main.cs:67215-67256`).
///
/// The dawn row order is the C# one: the `Game.BirthdayParty_{n}` start row
/// (`:67215`, achievement 25) comes FIRST, then the blood-moon `BLOODBATH`
/// (`:67224-67227`, id 5), the moon-score row (`:67229`), the season flips
/// (`:67230`), and `YOU_CAN_DO_IT` (`:67256`, id 1). The caller runs the
/// eclipse/invasion rolls after this tail (they were moved out of
/// [`start_day`] so the party draw precedes them, B3).
/// `is_client` is the call site's `Main.netMode == 1` ([`App::is_client`]):
/// the party roll, the id-5/id-1/id-2 credits are host/single-player only
/// (`BirthdayParty.cs:75-78`, `Main.cs:67224`, `:67252-67256`) (c2655/c2660).
fn apply_start_day(
    app: &mut App,
    blood_moon_was_up: bool,
    eclipse_started: bool,
    force_seasons_before: (bool, bool),
    moon_score: (bool, bool, f32),
    is_client: bool,
) {
    // `UpdateTime_StartDay`'s event pair (`Main.cs:67215-67216`):
    // `BirthdayParty.CheckMorning()` then `LanternNight.CheckMorning()` — the
    // FIRST dawn draws, ahead of the eclipse/invasion cluster the caller runs
    // next. `BirthdayParty.NaturalAttempt` starts `if (Main.netMode == 1 ||
    // !NPC.AnyNPCs(208)) return;` (`BirthdayParty.cs:75-78`): a multiplayer
    // client draws nothing and leaves the party state to the server (c2660).
    let party_up = if is_client {
        false
    } else {
        let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
        let party_girl = app
            .npcs
            .iter()
            .any(|n| n.hp > 0 && n.kind == crate::npc::NpcKind::PartyGirl);
        let partyable: Vec<usize> = app
            .npcs
            .iter()
            .filter(|n| crate::world_events::can_npc_party(n))
            .map(|n| n.uid as usize)
            .collect();
        crate::world_events::check_morning_party(
            &mut app.world_events,
            party_girl,
            &partyable,
            app.world
                .seeds
                .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
            rng,
        )
    };
    // `Main.cs:67215` → `BirthdayParty.cs:127-139`: the start broadcast —
    // `Game.BirthdayParty_{n}` over the celebrants' `GetGivenOrTypeNetName`,
    // in `new Color(255, 0, 160)`; then `:141`'s `CheckForAchievement` credits
    // THROW_A_PARTY (25).
    if party_up {
        let names: Vec<String> = app
            .world_events
            .celebrating_npcs
            .iter()
            .filter_map(|&id| app.npcs.iter().find(|n| n.uid as usize == id))
            .map(crate::npc_names::given_or_type_name)
            .collect();
        if !names.is_empty() {
            let key = format!("Game.BirthdayParty_{}", names.len());
            let text = crate::lang::text_args(&key, &names);
            announce_world(app, &text, [255, 0, 160]);
        }
        let _ = app.notify_progression_net(25);
    }
    crate::world_events::check_morning_lanterns(&mut app.world_events);
    // `Main.cs:67224-67228`: `if (bloodMoon && netMode != 1)
    // AchievementsHelper.NotifyProgressionEvent(5);` then the unconditional
    // `bloodMoon = false;` — a client skips the BLOODBATH credit (c2655).
    if blood_moon_was_up && !is_client {
        let _ = app.notify_progression_net(5);
    }
    app.world.blood_moon = false;
    // `WorldGen.prioritizedTownNPCType = 0` / `Main.checkForSpawns = 0`
    // (`Main.cs:67221-67222`).
    app.town_arrival.prioritized = None;
    app.town_arrival.check_for_spawns = 0;
    // `Main.cs:67229-67230` → `:67252-67256`: the moon-score row and the
    // season-flip rows ride BEFORE progression 1 and the eclipse/invasion
    // cluster (`CheckForMoonEventsScoreDisplay` `Main.cs:11242-11254`,
    // `CheckForMoonEventsStartingTemporarySeasons` `Main.cs:11204-11240`);
    // `if (netMode == 1) return;` precedes all three — a client emits none
    // (c2655).
    if !is_client {
        moon_event_score(app, moon_score.0, moon_score.1, moon_score.2);
        apply_force_season_rows(app, force_seasons_before);
        let _ = app.notify_progression_net(1);
    }
    // W4-c36 — `UpdateTime_StartDay`'s natural eclipse start fires progression
    // 2 right after the flag set (`Main.cs:67261-67266`), before the
    // Lang.misc[20] broadcast. No shipped row listens on id 2 either — the
    // faithful no-op wire.
    if eclipse_started && !is_client {
        let _ = app.notify_progression_net(2);
    }
}

/// `Main.cs:11204-11240` (`CheckForMoonEventsStartingTemporarySeasons`, run at
/// `:67230`): each `force*ForToday` flip broadcasts its keyed
/// `Misc.*Victory*` row in `ChatColors.World`. I9-20. Runs inside
/// [`apply_start_day`] right after [`moon_event_score`] (`:67229`),
/// matching the C# order (party → moon score → season flips → progression 1).
fn apply_force_season_rows(app: &mut App, before: (bool, bool)) {
    if before.0 != app.world.force_halloween_for_today {
        let key = if app.world.force_halloween_for_today {
            "Misc.StartedVictoryHalloween"
        } else {
            "Misc.EndedVictoryHalloween"
        };
        announce_world(app, &crate::lang::text(key), crate::chat::COLOR_WORLD);
    }
    if before.1 != app.world.force_xmas_for_today {
        let key = if app.world.force_xmas_for_today {
            "Misc.StartedVictoryXmas"
        } else {
            "Misc.EndedVictoryXmas"
        };
        announce_world(app, &crate::lang::text(key), crate::chat::COLOR_WORLD);
    }
}

/// The `UpdateTime_StartNight` natural-roll broadcasts (`Main.cs:67123`/
/// `:67144`/`:67155`/`:67161`/`:67167`) in `ChatColors.World`, in the C#
/// order (EoC first, then the mech pick). Called by
/// [`advance_time_with_events`] and [`skip_to_time`] before the blood-moon
/// line and the boundary `SendData(7)` (`:67200-67203`).
pub(crate) fn broadcast_night_boss_events(app: &mut App, events: NightBossEvents) {
    if events.eye_spawned {
        announce_world(app, &crate::lang::misc(9), crate::chat::COLOR_WORLD);
    }
    if events.hard_boss > 0 {
        let index = if events.mechdusa {
            108
        } else {
            27 + events.hard_boss as usize
        };
        announce_world(app, &crate::lang::misc(index), crate::chat::COLOR_WORLD);
    }
}

/// `UpdateTime_StartDay`'s eclipse broadcast (`Main.cs:67269-67276`):
/// `Lang.misc[106]` on a remix world, `Lang.misc[20]` otherwise (B5). Shared by
/// the natural dawn wrap ([`advance_time_with_events`]) and [`skip_to_time`].
pub(crate) fn broadcast_eclipse_start(app: &mut App) {
    let index = if app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::REMIX)
    {
        106
    } else {
        20
    };
    announce_world(app, &crate::lang::misc(index), crate::chat::COLOR_WORLD);
}

/// `Main.UpdateTime`'s night spawn block (`Main.cs:66902-66958`): once
/// `Main.time > 4860` the pending `WorldGen.spawnEye` / `spawnHardBoss`
/// spawn on a qualifying player.
///
/// The app calls it at the C# position — under `!Main.dayTime`, before the
/// boundary — on the exact dawn-crossing tick ([`advance_time_with_events`],
/// via [`crosses_dawn`]) and again right after the clock advance on the other
/// ticks (`app/frame/world.rs`). The post-advance call is a no-op on the
/// crossing tick because `day_time` has already flipped. The C# day branch
/// that clears the flags (`:66986-66988`) runs on the *next* tick, after this
/// spawn block — it is not the boundary reset.
pub(crate) fn spawn_pending_night_bosses(app: &mut App) {
    // `Main.cs:66908`/`:66920`: both armed night spawns carry `netMode != 1` —
    // a client never spawns the pending bosses locally.
    if app.is_client() {
        return;
    }
    if app.world.day_time || app.world.time <= 4860.0 {
        return;
    }
    // `Main.cs:66906`: the spawn block runs only under
    // `!Main.IsFastForwardingTime() && !stopEvents`, with
    // `stopEvents = Main.ShouldNormalEventsBeAbleToStart()` (`:66902`).
    // I9-17.
    if app.world.is_fast_forwarding() || should_normal_events_be_able_to_start(app) {
        return;
    }
    // `Main.cs:66910-66918`/`:66932-66955`: the C# walks all 255 player
    // slots in order and spawns on the first active, alive, surface candidate
    // that passes `NPC.Spawner.CanSpawnEnemiesNear` — slot 0 is the local
    // `app.player`, the connected peers ride `remote_players` (F5).
    let Some(slot) = night_boss_spawn_slot(app) else {
        // `Main.cs:66920-66957`: the armed spawn is discarded even when no
        // player qualifies — the C# `WorldGen.spawnHardBoss = 0` sits outside
        // the candidate loops (the early return skipped it).
        if app.world.spawn_hard_boss > 0 {
            app.world.spawn_hard_boss = 0;
        }
        return;
    };
    if app.world.spawn_eye {
        // `:65075-65076`: `NPC.SpawnOnPlayer(k, 4); WorldGen.spawnEye =
        // false;` (the HasAwoken broadcast rides `spawn_on_player`).
        crate::world_sim::npcs::spawn_on_player(app, slot, 4, Some(crate::app::RngKey::UpdateTime));
        app.world.spawn_eye = false;
    }
    if app.world.spawn_hard_boss > 0 {
        let any_boss = app.npcs.iter().any(|n| n.hp > 0 && n.boss);
        if !any_boss {
            if app.world.seeds.mechdusa() {
                // `:65097-65100`: `NPC.SpawnMechQueen(m)`.
                crate::world_sim::npcs::spawn_mech_queen(
                    app,
                    slot,
                    Some(crate::app::RngKey::UpdateTime),
                );
            } else {
                match app.world.spawn_hard_boss {
                    1 => crate::world_sim::npcs::spawn_on_player(
                        app,
                        slot,
                        134,
                        Some(crate::app::RngKey::UpdateTime),
                    ),
                    2 => {
                        crate::world_sim::npcs::spawn_on_player(
                            app,
                            slot,
                            125,
                            Some(crate::app::RngKey::UpdateTime),
                        );
                        crate::world_sim::npcs::spawn_on_player(
                            app,
                            slot,
                            126,
                            Some(crate::app::RngKey::UpdateTime),
                        );
                    }
                    _ => crate::world_sim::npcs::spawn_on_player(
                        app,
                        slot,
                        127,
                        Some(crate::app::RngKey::UpdateTime),
                    ),
                }
            }
        }
        app.world.spawn_hard_boss = 0;
    }
}

/// The first player slot that qualifies for the pending night-boss spawn
/// (`Main.cs:66910-66918`/`:66932-66955`): active, not dead, on the right
/// side of the surface and passing `NPC.Spawner.CanSpawnEnemiesNear`. Slot 0
/// is the local `app.player`; the peers ride `remote_players` keyed by slot
/// id (presence = active, like the other UpdateTime censuses).
fn night_boss_spawn_slot(app: &App) -> Option<u8> {
    let surface_ok = |y: f32| {
        y < app.world.world_surface as f32 * 16.0
            || app.world.spawn_y as f64 > app.world.world_surface
    };
    if let Some(p) = app.player.as_ref() {
        if p.hp > 0
            && surface_ok(p.y)
            && crate::world_sim::npcs::can_spawn_enemies_near(app, p)
        {
            return Some(0);
        }
    }
    let mut slots: Vec<u32> = app
        .remote_players
        .keys()
        .copied()
        .filter(|&id| id > 0 && id < 255)
        .collect();
    slots.sort_unstable();
    for id in slots {
        let Some(p) = app.remote_players.get(&id) else {
            continue;
        };
        if p.hp > 0
            && !p.dead
            && surface_ok(p.y)
            && crate::world_sim::npcs::can_spawn_enemies_near_point(
                app,
                p.x + crate::player::WIDTH * 0.5,
                p.y + crate::player::HEIGHT * 0.5,
                p.dead,
                id as usize,
            )
        {
            return Some(id as u8);
        }
    }
    None
}

/// `Main.ReportInvasionProgress` (`Main.cs:49022-49029`): the five HUD
/// fields, `invasionProgressDisplayLeft = 160`.
pub(crate) fn report_invasion_progress(
    app: &mut App,
    progress: i32,
    progress_max: i32,
    icon: i32,
    wave: i32,
) {
    app.invasion_progress = progress;
    app.invasion_progress_max = progress_max;
    app.invasion_progress_icon = icon;
    app.invasion_progress_wave = wave;
    app.invasion_progress_display_left = 160;
}

/// `Main.startPumpkinMoon` (`Main.cs:11282-11299`) at the app layer: the
/// medallion's `Main.NewText(Lang.misc[31], ChatColors.World)` line
/// (`Player.cs:44409`) runs FIRST, then the flags/HUD reset, and - on the
/// host/single-player only — the point/wave reset and the wave-1 broadcast in
/// `ChatColors.BossOrEvent` (`:11293-11296`).
pub(crate) fn begin_pumpkin_moon(app: &mut App) {
    // `Player.cs:44407-44415`: a `netMode == 1` client only sends the `61`
    // request (`whoAmI, -4`) — no local `NewText(misc[31])`, no local
    // `startPumpkinMoon`; the host (`MessageBuffer.cs:2837-2846`) broadcasts
    // and starts the moon.
    if app.is_client() {
        let player = app.local_id as i16;
        if let crate::app::NetRole::Client(client) = &app.net {
            client.send(&crate::net::C2s::SpawnBossEvent(crate::net::SpawnBossEvent {
                player,
                event: -4,
            }));
        }
        return;
    }
    // `Player.cs:44409`: the medallion's `Main.NewText(Lang.misc[31],
    // ChatColors.World)` is a LOCAL row only (never a `BroadcastChatMessage`);
    // the single client-request fan-out lives in the `61` arm
    // (`MessageBuffer.cs:2841`, netglue -4 handler). A05-0125.
    app.chat.new_text(crate::lang::misc(31), crate::chat::COLOR_WORLD);
    let is_client = app.is_client();
    start_moon(app, true, &[305], is_client);
}

/// `Main.startSnowMoon` (`Main.cs:11301-11318`) — the snow twin: `misc[34]`
/// then the wave-1 line over ids 338/342.
pub(crate) fn begin_snow_moon(app: &mut App) {
    // `Player.cs:44474-44482`: the client twin sends `61` (`whoAmI, -5`).
    if app.is_client() {
        let player = app.local_id as i16;
        if let crate::app::NetRole::Client(client) = &app.net {
            client.send(&crate::net::C2s::SpawnBossEvent(crate::net::SpawnBossEvent {
                player,
                event: -5,
            }));
        }
        return;
    }
    // `Player.cs:44476`: the twin `Main.NewText(Lang.misc[34], ChatColors.World)`
    // is local only (`MessageBuffer.cs:2851` owns the `61` broadcast). A05-0125.
    app.chat.new_text(crate::lang::misc(34), crate::chat::COLOR_WORLD);
    let is_client = app.is_client();
    start_moon(app, false, &[338, 342], is_client);
}

/// The shared `startPumpkinMoon`/`startSnowMoon` body (`Main.cs:11282-11318`):
/// the flags + HUD reset land unconditionally, while the
/// `totalInvasionPoints`/`waveKills`/`waveNumber = 1` reset and the wave-1
/// `BroadcastChatMessage` ride `if (netMode != 1)` — a client leaves both to
/// the server (c2661).
fn start_moon(app: &mut App, pumpkin: bool, wave_ids: &[u16], is_client: bool) {
    app.invasion_progress = -1;
    app.invasion_progress_display_left = 0;
    app.invasion_progress_alpha = 0.0;
    app.invasion_progress_icon = 0;
    if is_client {
        // `Main.cs:11284-11290`/`:11303-11309`: the flag/HUD half only.
        app.world.pumpkin_moon = pumpkin;
        app.world.snow_moon = !pumpkin;
        app.world.blood_moon = false;
        return;
    }
    // `Main.cs:11293-11297`/`:11312-11316`: the `netMode != 1` block.
    if pumpkin {
        app.world.start_pumpkin_moon();
    } else {
        app.world.start_snow_moon();
    }
    announce_world_net(
        app,
        &crate::lang::invasion_wave_text_net(1, wave_ids),
        crate::chat::COLOR_BOSS_OR_EVENT,
    );
    // `Main.cs:11297`/`:11316` — `NPCDamageTracker.Start(new
    // InvasionDamageTracker(pumpkin ? -2 : -1))` (audit 4 c25349).
    app.npc_damage_trackers
        .start_invasion(if pumpkin { -2 } else { -1 });
}

/// `Main.CheckForMoonEventsScoreDisplay` (`Main.cs:11242-11254`): the dawn
/// farewell line for a running Pumpkin/Frost Moon, in `ChatColors
/// .BossOrEvent`. The event was already stopped by the world half, so the
/// caller passes the pre-boundary snapshot.
fn moon_event_score(app: &mut App, pumpkin_moon: bool, snow_moon: bool, points: f32) {
    let key = if snow_moon {
        "Misc.FrostMoonScore"
    } else if pumpkin_moon {
        "Misc.PumpkinMoonScore"
    } else {
        return;
    };
    // `Main.cs:11252` -> `NetworkText.FromKey(key, NPC.totalInvasionPoints)`:
    // `NetworkText.cs:37` boxes the `float` and calls `float.ToString()` on the
    // active culture (A05-0126).
    let text = crate::lang::text_args(
        key,
        &[tr_core::localization::format_net_single(points)],
    );
    announce_world(app, &text, crate::chat::COLOR_BOSS_OR_EVENT);
}

/// `Main.SkipToTime` (`Main.cs:67019-67040`) — the Journey Set-Dawn/Noon/
/// Dusk/Midnight buttons (`CreativePowers.cs:769-860`): `while (setIsDayTime !=
/// Main.dayTime) UpdateTime_StartNight/StartDay`, then `Main.time = timeToSet`.
/// The port reuses the natural boundary halves so every side effect lands —
/// the moon-phase bump / blood-moon and eclipse rolls, the angler request, the
/// party/lantern pair and the dawn season trio.
pub(crate) fn skip_to_time(app: &mut App, day: bool, time: f64) {
    // `Main.cs:67023` - the loop crosses at most one boundary (each Start*
    // flips the flag), but the guard keeps a hostile state from spinning.
    let mut guard = 0;
    while day != app.world.day_time && guard < 2 {
        let date = tr_core::season::now_month_day();
        let any_over_120 = any_life_over_120_with_remotes(
            app,
            app.player.as_ref().is_some_and(|p| p.max_hp > 120),
        );
        let can_start_invasion = can_start_invasion(app);
        let boss = night_boss_ctx(app);
        // `Main.netMode == 1`: the natural EoC/mech rolls are host-only
        // (`Main.cs:67094`/`:67127`); the SkipToTime StartNight half is a host
        // creative action, but keep the role gate for symmetry.
        let is_client = app.is_client();
        let eclipse_was_up = app.world.eclipse;
        let blood_moon_was_up = app.world.blood_moon;
        let force_seasons_before = (
            app.world.force_halloween_for_today,
            app.world.force_xmas_for_today,
        );
        // `Main.cs:67025`: `bool stopEvents = ShouldNormalEventsBeAbleToStart();`
        // per loop; StartNight then ORs `LanternsUp` after `CheckNight`
        // (`:67079-67082`). I9-17/I9-20.
        let mut stop_events = should_normal_events_be_able_to_start(app);
        let moon_score = (
            app.world.pumpkin_moon,
            app.world.snow_moon,
            app.world.total_invasion_points,
        );
        if app.world.day_time {
            // `Main.cs:67062-67079`: the full StartNight pre-roll (freeCake,
            // Star, setFireFlyChance, the CheckNight pair, the meteor roll)
            // runs before `start_night`'s natural cluster; `prelude_done`
            // suppresses the duplicate Star roll inside `start_night`.
            start_night_prelude(app, is_client);
            if crate::world_events::lanterns_up(&app.world_events) {
                stop_events = true;
            }
            let (blood_moon_started, boss_events) = {
                let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
                start_night(
                    &mut app.world,
                    rng,
                    any_over_120,
                    boss,
                    stop_events,
                    true,
                    is_client,
                )
            };
            apply_start_night(app, eclipse_was_up, blood_moon_started, is_client);
            // `UpdateTime_StartNight`'s natural EoC/mech broadcasts, then the
            // blood-moon line (`Main.cs:67123`/`:67144`/`:67155`/`:67161`/
            // `:67167`, `:67194`), BEFORE the boundary `SendData(7)`
            // (`:67200-67203`).
            broadcast_night_boss_events(app, boss_events);
            // `UpdateTime_StartNight`'s blood-moon broadcast
            // (`Main.cs:67194`, `Lang.misc[8]` / `LegacyMisc.8`).
            if blood_moon_started {
                announce_world(
                    app,
                    &crate::lang::text("LegacyMisc.8"),
                    crate::chat::COLOR_WORLD,
                );
            }
            app.net_world_repush();
        } else {
            // `Main.cs:67214` → `Main.AnglerQuestSwap` (`Main.cs:3969-3972`):
            // `if (netMode == 1) return;` — a client draws nothing and leaves
            // the quest to the server (c2655).
            if !is_client {
                start_day_angler_swap(app);
            }
            let _ = {
                let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
                start_day(
                    &mut app.world,
                    rng,
                    date,
                    can_start_invasion,
                    stop_events,
                    true,
                    is_client,
                )
            };
            // `Main.cs:67215-67256`: the party draw and the fan-out run before
            // the eclipse/invasion cluster.
            apply_start_day(
                app,
                blood_moon_was_up,
                false,
                force_seasons_before,
                moon_score,
                is_client,
            );
            // `Main.cs:67248-67251`: the first `SendData(7)` (eclipse false)
            // rides before the eclipse roll.
            app.net_world_repush();
            // `Main.cs:67261-67307`: the eclipse/invasion cluster is the LAST
            // statement in StartDay; `stopEvents` keeps it draw-free and a
            // client (`netMode == 1`, `:67252-67255`) never reaches it (c2655).
            let eclipse_started = if stop_events || is_client {
                false
            } else {
                let rng = app.rngs.stream(crate::app::RngKey::UpdateTime);
                let eclipse = app.world.roll_dawn_events(rng, can_start_invasion);
                if eclipse {
                    let _ = app.notify_progression_net(2);
                }
                eclipse
            };
            // `UpdateTime_StartDay`'s eclipse broadcast (`Main.cs:67269-67276`)
            // then the second `SendData(7)` (`:67278-67281`).
            if eclipse_started {
                broadcast_eclipse_start(app);
                app.net_world_repush();
            }
        }
        guard += 1;
    }
    // `Main.cs:65192`: `Main.time = timeToSet` — the target endpoint.
    app.world.time = time;
    // `Main.cs:65194-65197`: the host re-pushes the header (`netMode == 2`).
    if matches!(app.net, crate::app::NetRole::Host(_)) {
        app.net_world_repush();
    }
}

/// `Main.cs:66833-66841` (1.4.6.2)'s tax pump: while a Tax Collector is alive
/// the player's `taxTimer` counts the dayRate iterations and every
/// `Player.taxRate` (3600) ticks collects the taxes:
///
/// ```csharp
/// if (NPC.taxCollector && netMode != 2 && !gameMenu)
/// {
///     Main.player[myPlayer].taxTimer += dayRate;
///     if (Main.player[myPlayer].taxTimer >= Player.taxRate)
///     {
///         Main.player[myPlayer].taxTimer -= Player.taxRate;
///         Main.player[myPlayer].CollectTaxes();
///     }
/// }
/// ```
///
/// A multiplayer host (`netMode == 2`) and the game menu never run the pump;
/// single-player (`netMode == 0`) and clients (`netMode == 1`) do. `is_host`
/// is `netMode == 2`, `game_menu` is `Main.gameMenu`.
pub(crate) fn update_taxes_for(
    world: &mut tr_core::World,
    day_rate: i32,
    is_host: bool,
    game_menu: bool,
) {
    if is_host || game_menu || !world.tax_collector {
        return;
    }
    world.tax_timer += day_rate;
    if world.tax_timer < crate::world_sim::npcs::TAX_RATE {
        return;
    }
    world.tax_timer -= crate::world_sim::npcs::TAX_RATE;
    collect_taxes(world);
}

/// The pre-gate call shape (`world.tax_collector` only) kept for the existing
/// callers (`world_sim/npcs.rs` tests): `is_host = false`, `game_menu = false`.
/// The live site (`app/frame/world.rs::time_phase`) calls
/// [`update_taxes_for`] with `is_host = matches!(self.net, NetRole::Host(_))`
/// (c1853/c1854).
pub(crate) fn update_taxes(world: &mut tr_core::World, day_rate: i32) {
    update_taxes_for(world, day_rate, false, false);
}

/// `Player.CollectTaxes` (`Player.cs:24305-24331`): 50 copper per housed,
/// living, non-pet town NPC per collection, capped at 25 gold
/// (`Item.buyPrice(0, 25)`). On the tenth-anniversary world BOTH the
/// per-payer rate and the cap double (`:24305-24309`:
/// `num2 *= 2; num *= 2;` under `Main.tenthAnniversaryWorld` — the port's
/// `SeedFlags::TENTH_ANNIVERSARY`, the `world_sim/editing.rs:756` feed).
/// The `>= cap` early return (`:24138`) reads the DOUBLED cap, and the
/// post-add clamp (`:24151-24153`) is the strict `>` compare.
pub(crate) fn collect_taxes(world: &mut tr_core::World) {
    // `:24131-24137` — the rate/cap pair, doubled on the anniversary seed.
    let (mut rate, mut cap) = (50, crate::world_sim::npcs::TAX_CAP);
    if world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY)
    {
        cap *= 2;
        rate *= 2;
    }
    if !world.tax_collector || world.tax_money >= cap {
        return;
    }
    world.tax_money += rate * world.tax_payers;
    if world.tax_money > cap {
        world.tax_money = cap;
    }
}

/// `Main.DoUpdate_AnimateDiscoRGB`: step the shared disco-ball colour cycle.
///
/// The original runs its six `if`s sequentially, so a style that completes on
/// this tick also advances the next style in the same tick; that cascade is kept.
pub(crate) fn advance_disco(app: &mut App) {
    const NUM: i32 = 7;
    if app.disco_style == 0 {
        app.disco[1] = (app.disco[1] as i32 + NUM).min(255) as u8;
        if app.disco[1] >= 255 {
            app.disco[1] = 255;
            app.disco_style += 1;
        }
    }
    if app.disco_style == 1 {
        app.disco[0] = (app.disco[0] as i32 - NUM).max(0) as u8;
        if app.disco[0] <= 0 {
            app.disco[0] = 0;
            app.disco_style += 1;
        }
    }
    if app.disco_style == 2 {
        app.disco[2] = (app.disco[2] as i32 + NUM).min(255) as u8;
        if app.disco[2] >= 255 {
            app.disco[2] = 255;
            app.disco_style += 1;
        }
    }
    if app.disco_style == 3 {
        app.disco[1] = (app.disco[1] as i32 - NUM).max(0) as u8;
        if app.disco[1] <= 0 {
            app.disco[1] = 0;
            app.disco_style += 1;
        }
    }
    if app.disco_style == 4 {
        app.disco[0] = (app.disco[0] as i32 + NUM).min(255) as u8;
        if app.disco[0] >= 255 {
            app.disco[0] = 255;
            app.disco_style += 1;
        }
    }
    if app.disco_style == 5 {
        app.disco[2] = (app.disco[2] as i32 - NUM).max(0) as u8;
        if app.disco[2] <= 0 {
            app.disco[2] = 0;
            app.disco_style = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    /// W4-g69 doc-sweep — `Main.cs:67244-67247`: the drunk world flips
    /// `WorldGen.crimson` at every dawn; a classic world never flips.
    #[test]
    fn w4_g69_the_drunk_dawn_flips_the_world_evil() {
        let mut w = World::new("t".into(), 40, 40);
        w.seeds.insert(tr_core::seeds::SeedFlags::DRUNK);
        w.day_time = false;
        w.time = 32399.0;
        w.crimson = false;
        let mut rng = UnifiedRandom::new(1);
        advance_time(&mut w, 5.0, &mut rng, false, true, (6, 1));
        assert!(w.day_time, "the dawn boundary ran");
        assert!(w.crimson, "the drunk dawn flipped corruption -> crimson");
        // The next dawn flips back.
        w.day_time = false;
        w.time = 32399.0;
        advance_time(&mut w, 5.0, &mut rng, false, true, (6, 1));
        assert!(!w.crimson, "the second dawn flips back");
        // A classic world keeps its flavour across the same boundary.
        let mut c = World::new("t".into(), 40, 40);
        c.day_time = false;
        c.time = 32399.0;
        c.crimson = true;
        advance_time(&mut c, 5.0, &mut rng, false, true, (6, 1));
        assert!(c.day_time);
        assert!(c.crimson, "no flip without the drunk seed");
    }

    #[test]
    fn the_dusk_boundary_rolls_and_reports_the_blood_moon() {
        // The StartNight boundary returns the event so the host broadcasts.
        let mut w = World::new("t".into(), 40, 40);
        w.day_time = true;
        w.time = 53999.0;
        w.sundial_cooldown = 4;
        w.moondial_cooldown = 2;
        // The roll in the 1-in-9 window with a 120+ player (past the
        // NightSetup prefix — W4-d15 final).
        let mut rng = stream_with_dusk_roll(|r| r < 1.0 / 9.0);
        let (blood, eclipse) = advance_time(&mut w, 5.0, &mut rng, true, true, (6, 1));
        assert!(blood);
        assert!(!eclipse);
        assert!(w.blood_moon);
        assert!(!w.day_time);
        // The blood moon force-resets both dial cooldowns.
        assert_eq!(w.moondial_cooldown, 0);
        assert_eq!(w.sundial_cooldown, 0);
    }

    /// Review P2 — `Main.cs:65335`: the blood-moon `Next(maxValue)` is NOT
    /// drawn when `WorldGen.spawnEye` is armed by the same StartNight (the
    /// EoC roll wins; no stacked EoC + blood moon, no extra UpdateTime
    /// sample). The stream must match a mirror that stops after the EoC
    /// `Next(3)`.
    #[test]
    fn review_p2_the_blood_moon_skips_the_draw_when_the_eye_is_armed() {
        let seed = (0..20_000i32)
            .find(|s| {
                let mut r = UnifiedRandom::new(*s);
                let mut w = World::new("probe".into(), 8, 8);
                w.roll_starfall_night_setup(false, &mut r);
                r.next_max(3) == 0
            })
            .expect("a post-starfall Next(3)==0 seed");
        let mut w = World::new("t".into(), 40, 40);
        w.day_time = true;
        w.time = 53999.0;
        w.downed_eoc = false;
        let mut rng = UnifiedRandom::new(seed);
        let mut mirror = UnifiedRandom::new(seed);
        {
            let mut probe = World::new("probe".into(), 8, 8);
            probe.roll_starfall_night_setup(false, &mut mirror);
        }
        assert_eq!(mirror.next_max(3), 0, "the EoC roll hits");
        let ((blood, _), events) = advance_time_with_bosses(
            &mut w,
            5.0,
            &mut rng,
            true,
            true,
            (6, 1),
            NightBossCtx {
                eoc_ready: true,
                town_npc_count: 4,
                any_boss_alive: false,
            },
            false,
        );
        assert!(w.spawn_eye && events.eye_spawned);
        assert!(!blood, "no blood moon on an armed EoC");
        assert!(
            !w.blood_moon,
            "spawnEye blocks `roll_blood_moon`'s flag set"
        );
        assert_eq!(
            rng, mirror,
            "the blood-moon draw is skipped when spawnEye is armed"
        );
    }

    #[test]
    fn the_dawn_boundary_rolls_and_reports_the_eclipse() {
        let mut w = World::new("t".into(), 40, 40);
        w.day_time = false;
        w.time = 32399.0;
        w.hard_mode = true;
        // `Main.cs:67261` reads `NPC.downedMechBossAny`, the stored byte the
        // kill arms set (`NPC.cs:80384`/`:80427`/`:80434`); the per-boss flags
        // are separate statics (`NPC.cs:6437-6441`) and do not OR into it.
        w.downed_mech_boss_any = true;
        w.downed_mech_boss1 = true;
        w.sundial_cooldown = 6;
        w.moondial_cooldown = 5;
        // The roll in the 1-in-20 window (`Next(20) == 0`).
        let mut rng = stream_with_first_maxes(&[20], &[0]);
        let (blood, eclipse) = advance_time(&mut w, 5.0, &mut rng, true, true, (6, 1));
        assert!(!blood);
        assert!(eclipse);
        assert!(w.eclipse);
        assert!(w.day_time);
        assert_eq!(w.sundial_cooldown, 0, "the eclipse force-resets it");
        assert_eq!(w.moondial_cooldown, 0, "the eclipse force-resets it");
    }

    use super::*;

    // --- S1-F-13 Phase 1: the moon events stop at both boundaries ---

    /// DW-1.2: the dawn boundary (`UpdateTime_StartDay`'s `stopMoonEvent`,
    /// `Main.cs:67233`) stops the running event and zeroes the points/waves.
    #[test]
    fn the_dawn_boundary_stops_the_moon_event() {
        let mut w = World::new("t".into(), 40, 40);
        w.day_time = false;
        w.time = 32399.0;
        w.start_snow_moon();
        w.report_frost_moon_kill(344);
        w.wave_number = 5;
        let mut rng = UnifiedRandom::new(1);
        advance_time(&mut w, 5.0, &mut rng, false, true, (6, 1));
        assert!(w.day_time, "the dawn transition ran");
        assert!(
            !w.snow_moon && !w.pumpkin_moon,
            "Main.cs:67233 stops the event"
        );
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (0, 0.0, 0.0),
            "the point/wave resets are single-player and both run"
        );
    }

    /// DW-1.2: the dusk side - `Main.cs:66988-66990`'s day-branch
    /// `stopMoonEvent`, which runs beside the blood-moon clear and before the
    /// `time > 54000` boundary that turns night.
    #[test]
    fn the_day_branch_stops_the_moon_event_at_the_dusk_boundary() {
        let mut w = World::new("t".into(), 40, 40);
        w.day_time = true;
        w.time = 53999.0;
        w.start_pumpkin_moon();
        w.wave_kills = 60.0;
        w.total_invasion_points = 210.0;
        w.wave_number = 4;
        let mut rng = UnifiedRandom::new(1);
        advance_time(&mut w, 5.0, &mut rng, false, true, (6, 1));
        assert!(!w.day_time, "dusk ran");
        assert!(
            !w.pumpkin_moon && !w.snow_moon,
            "Main.cs:66988-66990 stops the event at the dusk boundary"
        );
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (0, 0.0, 0.0)
        );
        // The stop is a no-op while no event runs: a night that crosses dawn
        // with no event leaves the world untouched by the machinery.
        let mut w = World::new("t".into(), 40, 40);
        w.day_time = false;
        w.time = 32399.0;
        let mut rng = UnifiedRandom::new(1);
        advance_time(&mut w, 5.0, &mut rng, false, true, (6, 1));
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (0, 0.0, 0.0)
        );
    }

    /// The DUSK twin: the boundary's blood-moon draw sits AFTER the
    /// `Star.NightSetup` prefix (`Main.cs:67064` — 2-3 draws, W4-d15
    /// final). The probe replays NightSetup to find a seed whose
    /// POST-prefix draw satisfies `pred`; the returned stream is FRESH
    /// (`advance_time` replays the prefix itself — the classic gates,
    /// the fixtures carry no tenth-anniversary seed).
    fn stream_with_dusk_roll(pred: impl Fn(f64) -> bool) -> UnifiedRandom {
        for seed in 0..10_000 {
            let mut r = UnifiedRandom::new(seed);
            let mut w = World::new("probe".into(), 8, 8);
            w.roll_starfall_night_setup(false, &mut r);
            if pred(r.next_double()) {
                return UnifiedRandom::new(seed);
            }
        }
        panic!("no seed in 0..10_000 has a post-NightSetup roll matching the predicate");
    }

    #[test]
    fn day_night_clock_wraps() {
        let mut w = World::new("t".into(), 8, 8);
        w.time = 53999.0;
        w.day_time = true;
        advance_time(&mut w, 1.0, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(!w.day_time);
        assert!(w.time < 100.0, "time {}", w.time);
        w.time = 32399.0;
        advance_time(&mut w, 1.0, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(w.day_time);
        assert!(w.time < 100.0, "time {}", w.time);
    }

    #[test]
    fn dw_1_1_ff_to_dawn_crosses_day_boundary() {
        // DW-1.1 (`Main.cs:6484-6489`, `:66978-66981`): armed 359 below the
        // night boundary, the max one-call add (6 ticks x dayRate 60) lands
        // past it, so StartDay runs on this very tick.
        let mut w = World::new("t".into(), 8, 8);
        w.day_time = false;
        w.time = 32041.0;
        w.moon_phase = 3;
        w.fast_forward_to_dawn = true;
        advance_time(&mut w, 0.1, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(w.day_time, "StartDay ran on the crossing tick");
        // `Main.cs:67223`/`:67234`: `Main.time = 0.0; Main.dayTime = true;` -
        // the overshoot is discarded, not wrapped into the new half.
        assert_eq!(w.time, 0.0);
        // `Main.cs:67239-67242`: the moon phase advances on the dawn tick.
        assert_eq!(w.moon_phase, 4);
    }

    #[test]
    fn dw_1_1_ff_to_dusk_crosses_dusk_boundary() {
        // DW-1.1 mirror (`Main.cs:66990-66993` -> `UpdateTime_StartNight`).
        let mut w = World::new("t".into(), 8, 8);
        w.day_time = true;
        w.time = 53641.0;
        w.moon_phase = 2;
        w.fast_forward_to_dusk = true;
        advance_time(&mut w, 0.1, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(!w.day_time, "StartNight ran on the crossing tick");
        // `Main.cs:67198-67199`: `Main.time = 0.0; Main.dayTime = false;`.
        assert_eq!(w.time, 0.0);
        // StartNight does not touch the moon phase (only StartDay does).
        assert_eq!(w.moon_phase, 2);
    }

    #[test]
    fn dw_1_2_flag_clears_at_boundary_and_day_rate_restores() {
        // DW-1.2 (`Main.cs:6482-6489`, `:6492-6502`): dayRate is 60 while the
        // flag is up, back to 1 from the transition tick on — the flag is
        // re-read on every `day_rate()` call.
        let mut w = World::new("t".into(), 8, 8);
        w.day_time = false;
        w.time = 32390.0;
        w.fast_forward_to_dawn = true;
        assert!(w.is_fast_forwarding());
        assert_eq!(w.day_rate(), 60);
        advance_time(&mut w, 0.1, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(
            !w.fast_forward_to_dawn,
            "the flag clears on the transition tick"
        );
        assert!(!w.is_fast_forwarding());
        assert_eq!(w.day_rate(), 1);
        // The next add runs at dayRate 1: a 1 s step advances 60 ticks, not 3600.
        advance_time(&mut w, 1.0, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert_eq!(w.time, 60.0);
    }

    #[test]
    fn the_all_asleep_flag_runs_the_clock_at_five_times() {
        // `Main.UpdateTimeRate` (`Main.cs:6482-6509`): the all-players-fully-
        // asleep flag multiplies dayRate by 5 — but the dial fast-forward
        // returns first (`:6484-6489`), so 60 outranks 5.
        let mut w = World::new("t".into(), 8, 8);
        assert_eq!(w.day_rate(), 1);
        w.all_players_asleep = true;
        assert_eq!(w.day_rate(), 5);
        w.fast_forward_to_dawn = true;
        assert_eq!(w.day_rate(), 60);
        w.fast_forward_to_dawn = false;
        assert_eq!(w.day_rate(), 5);
        w.all_players_asleep = false;
        assert_eq!(w.day_rate(), 1);
    }

    #[test]
    fn dw_1_3_cooldowns_decrement_once_per_transition() {
        // DW-1.3 (`Main.cs:67058-67061`, `:67235-67238`): each transition
        // decrements only its own dial's cooldown, exactly once — here on a
        // plain 1× crossing (no fast-forward armed).
        let mut w = World::new("t".into(), 8, 8);
        w.day_time = false;
        w.time = 32395.0;
        w.sundial_cooldown = 3;
        w.moondial_cooldown = 5;
        advance_time(&mut w, 0.1, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert_eq!(w.sundial_cooldown, 2, "dawn decrements the sundial");
        assert_eq!(w.moondial_cooldown, 5, "StartDay leaves the moondial alone");
        // The following dusk decrements the moondial only.
        w.day_time = true;
        w.time = 53995.0;
        advance_time(&mut w, 0.1, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert_eq!(w.moondial_cooldown, 4, "dusk decrements the moondial");
        assert_eq!(w.sundial_cooldown, 2, "StartNight leaves the sundial alone");
    }

    #[test]
    fn dw_1_3_cooldowns_saturate_at_zero() {
        // DW-1.3: the C# `> 0` guard (`Main.cs:67058-67061`/`:67235-67238`) —
        // a cooldown at 0
        // stays 0 (a bare u8 decrement would wrap to 255).
        let mut w = World::new("t".into(), 8, 8);
        w.day_time = false;
        w.time = 32395.0;
        advance_time(&mut w, 0.1, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert_eq!(w.sundial_cooldown, 0);
        w.day_time = true;
        w.time = 53995.0;
        advance_time(&mut w, 0.1, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert_eq!(w.moondial_cooldown, 0);
    }

    #[test]
    fn boundary_max_add_crosses_at_most_one_boundary() {
        // Test Plan [Boundary]: the clock ticks at 1/60 s, so one real call
        // adds `dayRate` (rate 60 under the dial fast-forward = 60 per tick);
        // the 0.1 s frame clamp (`frame.rs`) lets the seam model six ticks at
        // once, i.e. 6 x 60 = 360 — pinned below the 32400 night length (the
        // fast-forward must be armed to reach it).
        let max_add = 6.0_f64 * 60.0;
        assert!(max_add < 32400.0, "one call cannot cross two boundaries");
        // Exactly `max_add` below the night boundary the STRICT
        // `time > 32400.0` (Main.cs:66978) is still false, so pin one tick
        // inside: 359 below, the max add crosses exactly one boundary and the
        // day flips once (a second flip would return to night).
        let mut w = World::new("t".into(), 8, 8);
        w.day_time = false;
        w.time = 32400.0 - (max_add - 1.0);
        w.fast_forward_to_dawn = true;
        advance_time(&mut w, 0.1, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(w.day_time, "exactly one transition fired");
        assert_eq!(w.time, 0.0);
        // From the fresh day start (rate back to 1) the next step stays inside
        // the day half — no dusk this call.
        advance_time(&mut w, 0.1, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(w.day_time);
        assert!(
            (0.0..54000.0).contains(&w.time),
            "no dusk this call: {}",
            w.time
        );
    }

    /// S1-E-18: the phase-boundary achievements. `UpdateTime_StartNight`
    /// fires KILL_THE_SUN when the ending night overlapped an eclipse and
    /// clears `Main.eclipse` (`Main.cs:67083-67087`); `UpdateTime_StartDay`
    /// fires BLOODBATH on a blood-moon night and YOU_CAN_DO_IT every dawn
    /// (`:67224-67227`, `:67256`).
    #[test]
    fn the_boundary_crossings_fire_the_event_rows_and_clear_the_flags() {
        let done = |app: &crate::app::App, name: &str| {
            app.achievements
                .list
                .iter()
                .any(|a| a.name == name && a.completed)
        };
        // A plain dawn fires the night-survived row alone.
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.day_time = false;
        app.world.time = 32399.0;
        let (blood, eclipse, _) = advance_time_with_events(&mut app, 5.0, false);
        assert!(!blood && !eclipse);
        assert!(done(&app, "YOU_CAN_DO_IT"), "progression 1 at every dawn");
        assert!(!done(&app, "BLOODBATH"));
        assert!(!done(&app, "KILL_THE_SUN"));

        // A blood-moon night ending at dawn fires BLOODBATH and clears the flag.
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.day_time = false;
        app.world.time = 32399.0;
        app.world.blood_moon = true;
        advance_time_with_events(&mut app, 5.0, false);
        assert!(app.world.day_time);
        assert!(done(&app, "BLOODBATH"), "progression 5 at the blood-moon dawn");
        assert!(!app.world.blood_moon, "StartDay clears the flag");

        // A day ending with an eclipse up fires KILL_THE_SUN and clears it.
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.day_time = true;
        app.world.time = 53999.0;
        app.world.eclipse = true;
        advance_time_with_events(&mut app, 5.0, false);
        assert!(!app.world.day_time);
        assert!(done(&app, "KILL_THE_SUN"), "progression 3 at the eclipse dusk");
        assert!(!app.world.eclipse, "StartNight clears the flag");

        // A plain dusk fires neither row.
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.day_time = true;
        app.world.time = 53999.0;
        advance_time_with_events(&mut app, 5.0, false);
        assert!(!done(&app, "KILL_THE_SUN"));
        assert!(!done(&app, "BLOODBATH"));
    }

    /// W4-f41 — `UpdateTime_StartNight`'s `NPC.freeCake = false`
    /// (`Main.cs:67063`): an unclaimed cake gift dies at dusk; a mid-day
    /// tick never touches it.
    #[test]
    fn w4_f41_the_dusk_boundary_clears_the_free_cake_gift() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.day_time = true;
        app.world.time = 10000.0;
        app.world_events.free_cake = true;
        advance_time_with_events(&mut app, 5.0, false);
        assert!(app.world_events.free_cake, "mid-day keeps the gift");
        app.world.time = 53999.0;
        advance_time_with_events(&mut app, 5.0, false);
        assert!(!app.world.day_time, "the dusk crossed");
        assert!(!app.world_events.free_cake, "StartNight clears the gift");
    }

    /// W4-f38 — the party broadcasts: the dawn `Game.BirthdayParty_{n}`
    /// start row over the celebrants' `GetGivenOrTypeNetName`
    /// (`BirthdayParty.cs:127-139`), the dusk `Lang.misc[99]` farewell
    /// (`:56`) and the `NPC.freeCake` dusk clear (`Main.cs:67063`).
    #[test]
    fn the_party_broadcasts_name_the_celebrants_and_clear_the_cake_at_dusk() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        // Five partyable towns: the Party Girl plus a Guide, Merchant, Nurse
        // and Dryad (the `CanNPCParty` gates — townNPC, aiStyle != 0, not
        // 37/453/441).
        let mut kinds = [crate::npc::NpcKind::PartyGirl; 5];
        kinds[1] = crate::npc::NpcKind::Guide;
        kinds[2] = crate::npc::NpcKind::Merchant;
        kinds[3] = crate::npc::NpcKind::Nurse;
        kinds[4] = crate::npc::NpcKind::Dryad;
        for (i, kind) in kinds.into_iter().enumerate() {
            let mut n = crate::npc::Npc::new(kind, 32.0, 32.0, 1, 0.0);
            n.hp = n.max_hp;
            n.home = Some((2 + i as i32, 6));
            n.given_name = format!("Name{i}");
            app.npcs.push(n);
        }
        // The party's draw rides the production dawn tail: pin the
        // `UpdateTime` stream to a seed whose first `Next(10)` is 0 and let
        // `apply_start_day` run `BirthdayParty.CheckMorning` plus the
        // `Game.BirthdayParty_{n}` broadcast. (The old witness called
        // `check_morning_party` itself and re-implemented the broadcast
        // inline, so it stayed green even if production dropped the send.)
        let seed = (0..10_000)
            .find(|&s| UnifiedRandom::new(s).next_max(10) == 0)
            .expect("a seed with a first Next(10) == 0");
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(seed);
        apply_start_day(&mut app, false, false, (false, false), (false, false, 0.0), false);
        assert!(
            app.world_events.free_cake,
            "the fresh party raises NPC.freeCake"
        );
        assert!(
            app.chat.messages.iter().any(|m| m.text.starts_with("Looks like Name")
                && m.text.contains("throwing a party")
                && m.color == [255, 0, 160]),
            "the production Game.BirthdayParty_{{n}} start broadcast"
        );
        // The dusk boundary: the farewell + the freeCake clear.
        app.world.day_time = true;
        app.world.time = 53999.0;
        app.chat.messages.clear();
        advance_time_with_events(&mut app, 5.0, false);
        assert!(!app.world.day_time, "the dusk transition ran");
        assert!(
            !app.world_events.free_cake,
            "Main.cs:67063 clears NPC.freeCake at dusk"
        );
        assert!(
            app.chat
                .messages
                .iter()
                .any(|m| m.text == "Party time's over!" && m.color == [255, 0, 160]),
            "the Lang.misc[99] farewell"
        );
    }

    #[test]
    fn day_cycle_lengths_and_the_strict_boundaries() {
        // `Main.cs:66978`/`:66990`: the two boundary tests are STRICT -
        // `Main.time > 32400.0` starts the day, `Main.time > 54000.0` starts
        // the night — so a clock resting exactly ON the boundary is still the
        // old half (the naive `>=` flips one tick early).
        // The lengths: day `0..54000`, night `0..32400`, both at
        // `Main.dayRate` 1 (`:6482-6509`), i.e. 900 s and 540 s at 60 Hz.
        let mut w = World::new("t".into(), 8, 8);
        assert_eq!(w.time, 0.0);
        assert!(w.day_time, "a world starts at dawn");
        assert_eq!(54000.0 / 60.0, 900.0, "the 15-minute day");
        assert_eq!(32400.0 / 60.0, 540.0, "the 9-minute night");
        // Exactly on the dusk boundary: still day.
        w.time = 54000.0;
        advance_time(&mut w, 0.0, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(w.day_time, "54000.0 exactly is still the day");
        assert_eq!(w.time, 54000.0);
        // One step past it: the night, overshoot discarded (`:67198`/`:67223`).
        advance_time(&mut w, 0.05, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(!w.day_time, "past 54000.0 the night starts");
        assert_eq!(w.time, 0.0);
        // The night boundary is strict in the same way.
        w.time = 32400.0;
        advance_time(&mut w, 0.0, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(!w.day_time, "32400.0 exactly is still the night");
        advance_time(&mut w, 0.05, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(w.day_time, "past 32400.0 the day starts");
        // The mid-half pins: noon 27000 (`:66978`), midnight 16200
        // (`:66990`) — both inside their half, so no flip.
        w.time = 27000.0;
        advance_time(&mut w, 0.0, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(w.day_time, "noon is the middle of the day");
        w.day_time = false;
        w.time = 16200.0;
        advance_time(&mut w, 0.0, &mut UnifiedRandom::new(0), false, true, (6, 1));
        assert!(!w.day_time, "midnight is the middle of the night");
    }

    /// W4-d120 — `Main.cs:67063`: every dusk clears `NPC.freeCake`, so the
    /// Party Girl's cake gift only lives for the party day it was earned on
    /// (`BirthdayParty.cs:106` sets it at dawn). The dawn boundary must NOT
    /// clear it — the morning party sets it on that same tick.
    #[test]
    fn dusk_clears_the_free_cake_latch() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.day_time = true;
        app.world.time = 53999.0;
        app.world_events.free_cake = true;
        advance_time_with_events(&mut app, 5.0, false);
        assert!(!app.world.day_time, "dusk ran");
        assert!(!app.world_events.free_cake, "`Main.cs:67063` clears the latch");
        // The dawn side leaves it alone (the morning party may set it).
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.day_time = false;
        app.world.time = 32399.0;
        app.world_events.free_cake = true;
        advance_time_with_events(&mut app, 5.0, false);
        assert!(app.world.day_time, "dawn ran");
        assert!(app.world_events.free_cake, "StartDay keeps the latch");
    }

    /// W4-f37 doc-sweep — `Player.CollectTaxes`'s anniversary pair
    /// (`Player.cs:24305-24331`): on `Main.tenthAnniversaryWorld` BOTH the
    /// 50-copper rate and the 25-gold cap double (`:24309-24313`,
    /// `num2 *= 2; num *= 2;`). The `>= cap` early return (`:24314`) and the
    /// strict `>` clamp (`:24327-24330`) read the DOUBLED cap.
    #[test]
    fn the_anniversary_world_doubles_the_tax_rate_and_the_cap() {
        // The plain world: 50 per payer, 250000 cap (the standing witness).
        let mut w = World::new("t".into(), 8, 8);
        w.tax_collector = true;
        w.tax_payers = 3;
        collect_taxes(&mut w);
        assert_eq!(w.tax_money, 150, "3 x 50 on the plain world");
        // The anniversary seed: 100 per payer.
        let mut a = World::new("t".into(), 8, 8);
        a.seeds |= tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY;
        a.tax_collector = true;
        a.tax_payers = 3;
        collect_taxes(&mut a);
        assert_eq!(a.tax_money, 300, "3 x 100 on the anniversary world");
        // The doubled cap: a purse at the PLAIN cap still collects (the
        // `>= cap` gate reads 500000), and the clamp lands on 500000.
        a.tax_money = crate::world_sim::npcs::TAX_CAP; // 250000 < 500000
        a.tax_payers = 100;
        collect_taxes(&mut a);
        assert_eq!(a.tax_money, 260000, "the plain cap is not the gate");
        a.tax_money = 500_000 - 10;
        collect_taxes(&mut a);
        assert_eq!(a.tax_money, 500_000, "the doubled 50-gold cap holds");
        let capped = a.tax_money;
        collect_taxes(&mut a);
        assert_eq!(a.tax_money, capped, "no collection past the doubled cap");
        // The plain world's cap is untouched by the sibling's seed.
        w.tax_money = crate::world_sim::npcs::TAX_CAP - 10;
        w.tax_payers = 100;
        collect_taxes(&mut w);
        assert_eq!(w.tax_money, crate::world_sim::npcs::TAX_CAP);
    }

    /// c2662 — `Main.cs:66833-66841` (1.4.6.2): the tax pump is
    /// `if (NPC.taxCollector && netMode != 2 && !gameMenu)`. A host
    /// (`netMode == 2`) and the game menu never accrue or collect;
    /// single-player (`netMode == 0`) and clients (`netMode == 1`) still do.
    #[test]
    fn c2662_the_tax_pump_skips_the_host_and_the_game_menu() {
        // Host (`netMode == 2`): no accrual, no collection.
        let mut host = World::new("t".into(), 8, 8);
        host.tax_collector = true;
        host.tax_payers = 1;
        host.tax_timer = crate::world_sim::npcs::TAX_RATE - 1;
        update_taxes_for(&mut host, 1, true, false);
        assert_eq!(host.tax_timer, crate::world_sim::npcs::TAX_RATE - 1);
        assert_eq!(host.tax_money, 0);
        // `!gameMenu`: the menu skips the pump the same way.
        let mut menu = World::new("t".into(), 8, 8);
        menu.tax_collector = true;
        menu.tax_payers = 1;
        menu.tax_timer = crate::world_sim::npcs::TAX_RATE - 1;
        update_taxes_for(&mut menu, 1, false, true);
        assert_eq!(menu.tax_timer, crate::world_sim::npcs::TAX_RATE - 1);
        assert_eq!(menu.tax_money, 0);
        // Single-player / client: accrues to taxRate, wraps and collects.
        let mut sp = World::new("t".into(), 8, 8);
        sp.tax_collector = true;
        sp.tax_payers = 1;
        sp.tax_timer = crate::world_sim::npcs::TAX_RATE - 1;
        update_taxes_for(&mut sp, 1, false, false);
        assert_eq!(sp.tax_timer, 0);
        assert_eq!(sp.tax_money, 50);
    }


    // ---- W4-f39: the season/date gates at the dawn boundary (pinned dates) ----

    /// A night world one tick below the dawn boundary, ready to cross.
    fn night_at_dawn_edge() -> World {
        let mut w = World::new("t".into(), 40, 40);
        w.day_time = false;
        w.time = 32399.0;
        w
    }

    #[test]
    fn w4_f39_the_dawn_check_opens_the_halloween_window() {
        // `Main.cs:67232` (`checkHalloween`) at the dawn crossing: Oct 10-31
        // + Nov 1 open `Main.halloween`; the edges are inclusive.
        for (date, want) in [
            ((10u32, 9u32), false),
            ((10, 10), true),
            ((10, 31), true),
            ((11, 1), true),
            ((11, 2), false),
            ((6, 15), false),
        ] {
            let mut w = night_at_dawn_edge();
            advance_time(&mut w, 5.0, &mut UnifiedRandom::new(1), false, true, date);
            assert!(w.day_time, "dawn ran for {date:?}");
            assert_eq!(w.halloween, want, "halloween at {date:?}");
            assert!(!w.xmas, "the xmas window stays shut at {date:?}");
        }
    }

    #[test]
    fn w4_f39_the_dawn_check_opens_the_xmas_window() {
        // `Main.cs:67231` (`checkXMas`): Dec 15-31 open `Main.xMas`.
        for (date, want) in [
            ((12u32, 14u32), false),
            ((12, 15), true),
            ((12, 31), true),
            ((1, 1), false),
        ] {
            let mut w = night_at_dawn_edge();
            advance_time(&mut w, 5.0, &mut UnifiedRandom::new(1), false, true, date);
            assert_eq!(w.xmas, want, "xmas at {date:?}");
            assert!(!w.halloween, "the halloween window stays shut at {date:?}");
        }
    }

    #[test]
    fn w4_f39_the_endless_seeds_keep_the_season_on_out_of_window() {
        // `forceHalloweenForever`/`forceXMasForever` (the endless micro seeds,
        // `Main.cs:698-700`) hold the flags up at a mid-summer date.
        let mut w = night_at_dawn_edge();
        w.micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::ENDLESS_HALLOWEEN);
        w.micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::ENDLESS_CHRISTMAS);
        advance_time(&mut w, 5.0, &mut UnifiedRandom::new(1), false, true, (7, 4));
        assert!(w.halloween, "the endless halloween seed");
        assert!(w.xmas, "the endless christmas seed");
        // The forever seed suppresses its own today-flag (`Main.cs:11222-11229`).
        assert!(!w.force_halloween_for_today);
        assert!(!w.force_xmas_for_today);
    }

    #[test]
    fn w4_f39_the_moon_wave_15_raises_the_temporary_season_before_the_stop() {
        // `CheckForMoonEventsStartingTemporarySeasons` (`Main.cs:67230`) reads
        // the RUNNING moon event (wave >= 15) BEFORE `stopMoonEvent` (`:67233`)
        // clears it — a pumpkin moon at wave 15 forces halloween for the day
        // even out of window, and the event itself stops at dawn.
        let mut w = night_at_dawn_edge();
        w.start_pumpkin_moon();
        w.wave_number = 15;
        advance_time(&mut w, 5.0, &mut UnifiedRandom::new(1), false, true, (6, 1));
        assert!(w.force_halloween_for_today, "the wave-15 temporary season");
        assert!(w.halloween, "checkHalloween reads the today-flag");
        assert!(!w.pumpkin_moon, "stopMoonEvent cleared the event at dawn");
        assert_eq!(w.wave_number, 0, "the stop reset the wave");
        // A snow moon at wave 15 forces xmas instead.
        let mut w = night_at_dawn_edge();
        w.start_snow_moon();
        w.wave_number = 20;
        advance_time(&mut w, 5.0, &mut UnifiedRandom::new(1), false, true, (6, 1));
        assert!(w.force_xmas_for_today);
        assert!(w.xmas);
        assert!(!w.snow_moon);
        // Below wave 15: no temporary season.
        let mut w = night_at_dawn_edge();
        w.start_pumpkin_moon();
        w.wave_number = 14;
        advance_time(&mut w, 5.0, &mut UnifiedRandom::new(1), false, true, (6, 1));
        assert!(!w.force_halloween_for_today);
        assert!(!w.halloween);
    }

    #[test]
    fn w4_f39_the_season_checks_are_draw_free() {
        // The whole dawn season trio consumes no `UpdateTime` draw beyond the
        // boundary's own eclipse/invasion roll — a same-seed twin with the
        // season flags forced differs only in state, never in stream position.
        let mut plain = night_at_dawn_edge();
        let mut seeded = night_at_dawn_edge();
        seeded
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::ENDLESS_HALLOWEEN);
        let mut a = UnifiedRandom::new(42);
        let mut b = UnifiedRandom::new(42);
        advance_time(&mut plain, 5.0, &mut a, false, true, (6, 1));
        advance_time(&mut seeded, 5.0, &mut b, false, true, (6, 1));
        assert_eq!(a, b, "the season re-derivation draws nothing");
        assert!(seeded.halloween && !plain.halloween, "only the state differs");
    }

    /// a17-seas-01-3 — `Main.cs:11206`: `CheckForMoonEventsStartingTemporarySeasons`
    /// wraps its whole `force*ForToday` re-derivation in `if (netMode != 1)`, so
    /// a multiplayer client keeps the pair the server sent through the dawn; the
    /// two unguarded date checks (`:67231-67232`) still run. `start_day`'s
    /// `is_client` is the call site's `Main.netMode == 1` flag.
    #[test]
    fn a17_seas_01_3_the_client_dawn_skips_the_temporary_season_refresh() {
        // Client: a running wave-15 pumpkin moon must NOT latch the pair.
        let mut w = World::new("t".into(), 8, 8);
        w.start_pumpkin_moon();
        w.wave_number = 15;
        let mut rng = UnifiedRandom::new(1);
        let _ = start_day(&mut w, &mut rng, (3, 3), true, false, true, true);
        assert!(
            !w.force_halloween_for_today,
            "netMode == 1 skips the re-derivation"
        );
        assert!(!w.halloween, "no kept pair, no halloween");
        // Client: the pair the server pushed survives a non-event dawn.
        let mut w = World::new("t".into(), 8, 8);
        w.force_halloween_for_today = true;
        let mut rng = UnifiedRandom::new(1);
        let _ = start_day(&mut w, &mut rng, (3, 3), true, false, true, true);
        assert!(w.force_halloween_for_today, "the sent pair survives");
        assert!(w.halloween, "checkHalloween still reads the kept pair");
        assert!(!w.xmas, "the xmas window stays shut");
        // Single player (`netMode == 0`): the same dawn re-derives the pair.
        let mut s = World::new("t".into(), 8, 8);
        s.force_halloween_for_today = true;
        let mut rng = UnifiedRandom::new(1);
        let _ = start_day(&mut s, &mut rng, (3, 3), true, false, true, false);
        assert!(
            !s.force_halloween_for_today,
            "the guard passes: the pair is re-derived (no moon event)"
        );
        assert!(!s.halloween);
    }

    /// W4-d15 final phase: the dusk boundary runs `Star.NightSetup`
    /// (`Main.cs:67064`) BEFORE the blood-moon roll (`:67179`) — the twin
    /// replays the NightSetup draws then the boundary's `NextDouble`, and the
    /// stream equality pins the order.
    ///
    /// SEAM SCOPE: `advance_time` runs `UpdateTime_StartNight`'s world-level
    /// tail only. The equality with a NightSetup+NextDouble twin is exactly
    /// the proof that this seam does NOT run `start_night_prelude`'s other
    /// C# draws (setFireFlyChance's 5-8 draws and the meteor `Next(50)`,
    /// `Main.cs:67065`/`:67071`): the app path (`advance_time_with_events`)
    /// runs those first, witnessed by `i9_17b_the_dusk_party_farewell_precedes_the_night_roll`.
    /// A normal `#[test]`.
    #[test]
    fn the_dusk_boundary_rolls_the_starfall_boost_before_the_blood_moon() {
        let mut w = World::new("t".into(), 8, 8);
        w.day_time = true;
        w.time = 53999.0;
        let mut rng = UnifiedRandom::new(42);
        advance_time(&mut w, 1.0, &mut rng, false, true, (6, 1));
        assert!(!w.day_time, "dusk ran");
        // The twin: NightSetup's 2-3 draws, then the blood-moon roll.
        let mut twin = UnifiedRandom::new(42);
        let mut probe = World::new("t".into(), 8, 8);
        probe.roll_starfall_night_setup(false, &mut twin);
        assert_eq!(w.starfall_boost, probe.starfall_boost, "the boost landed");
        let _blood_roll = twin.next_double();
        assert_eq!(rng, twin, "NightSetup precedes the blood-moon draw");
        // A dawn crossing does NOT re-roll the boost (StartDay has no
        // NightSetup — the value persists through the day).
        let boost = w.starfall_boost;
        w.time = 32399.0;
        advance_time(&mut w, 1.0, &mut UnifiedRandom::new(7), false, true, (6, 1));
        assert!(w.day_time);
        assert_eq!(w.starfall_boost, boost, "StartDay leaves the boost");
    }

    // ---- b3 / I9-14: the dawn eclipse/invasion `if/else` (RNG order) ----
    // These are BARE-SEAM witnesses (`advance_time`): they pin the
    // eclipse/invasion sub-cluster's draws only. The full C# `StartDay` draws
    // `AnglerQuestSwap` first (`Main.cs:67214`); the app path runs that in
    // `start_day_angler_swap`, and
    // `i9_17_stop_events_skips_the_dawn_eclipse_and_invasion_draws` covers
    // the full order.

    /// A fresh stream whose successive `next_max(widths[i])` results equal
    /// `wants[i]` — the witness pins the C# `Next(n)` draw shape.
    fn stream_with_first_maxes(widths: &[i32], wants: &[i32]) -> UnifiedRandom {
        assert_eq!(widths.len(), wants.len());
        'seed: for seed in 0..200_000 {
            let mut r = UnifiedRandom::new(seed);
            for (i, &w) in widths.iter().enumerate() {
                if r.next_max(w) != wants[i] {
                    continue 'seed;
                }
            }
            return UnifiedRandom::new(seed);
        }
        panic!("no seed reproduces the shape {widths:?} -> {wants:?}");
    }

    /// The same stream after replaying `widths` worth of `Next(n)` draws.
    fn replayed(stream: &UnifiedRandom, widths: &[i32]) -> UnifiedRandom {
        let mut r = stream.clone();
        for &w in widths {
            let _ = r.next_max(w);
        }
        r
    }

    /// `Main.cs:67261-67282`: a hardmode dawn with a mech down spends ONE
    /// `Next(20)`. On a hit (`== 0`) the eclipse fires and the C# `if/else`
    /// skips the invasion cluster entirely — even with a smashed orb and an
    /// eligible pirate roll, the port must not arm an invasion too.
    #[test]
    fn i9_14_a_hardmode_eclipse_hit_draws_once_and_blocks_the_invasion_rolls() {
        let mut w = night_at_dawn_edge();
        w.hard_mode = true;
        w.downed_mech_boss_any = true; // `Main.cs:67261`: the stored byte
        w.downed_mech_boss1 = true;
        w.shadow_orb_smashed = true;
        w.altars_smashed = 1; // the pirate gate would otherwise pass
        // Seed both dials so the eclipse branch's `Main.cs:67263-67264`
        // force-reset is observable (both default to 0).
        w.sundial_cooldown = 6;
        w.moondial_cooldown = 4;
        let mut rng = stream_with_first_maxes(&[20], &[0]);
        let before = rng.clone();
        let (_, eclipse) = advance_time(&mut w, 5.0, &mut rng, true, true, (6, 1));
        assert!(eclipse && w.eclipse, "the 1/20 hit raises the eclipse");
        assert!(
            !w.invasion_arm_pending,
            "C# cannot start an eclipse and an invasion on one dawn"
        );
        assert_eq!(rng, replayed(&before, &[20]), "one Next(20) only");
        assert_eq!((w.sundial_cooldown, w.moondial_cooldown), (0, 0));
    }

    /// `Main.cs:67261-67307`: a hardmode eclipse MISS falls through to the
    /// C# `else` arm — the goblin `Next(3)` then the pirate `Next(30)`.
    #[test]
    fn i9_14_a_hardmode_eclipse_miss_falls_through_to_the_invasion_rolls() {
        let mut w = night_at_dawn_edge();
        w.hard_mode = true;
        w.downed_mech_boss_any = true; // `Main.cs:67261`: the stored byte
        w.downed_mech_boss1 = true;
        w.shadow_orb_smashed = true;
        w.altars_smashed = 1;
        let mut rng = stream_with_first_maxes(&[20, 3, 30], &[1, 1, 1]);
        let before = rng.clone();
        let (_, eclipse) = advance_time(&mut w, 5.0, &mut rng, true, true, (6, 1));
        assert!(!eclipse && !w.eclipse);
        assert!(!w.invasion_arm_pending, "both rolls missed");
        assert_eq!(
            rng,
            replayed(&before, &[20, 3, 30]),
            "Next(20), then goblin Next(3), then pirate Next(30)"
        );
    }

    /// b3 review honesty note: this is a SHAPE guard (the classic orb dawn
    /// spends exactly one `Next(3)`), not a regression witness — the old
    /// shared `next_double()` also spent exactly one sample here (and the
    /// chosen seed's `next_double() >= 1/3`, so it did not arm either).
    /// The old unconditional dawn draw is caught by
    /// `i9_14_a_classic_dawn_without_an_orb_consumes_no_draws`.
    #[test]
    fn i9_14_a_classic_dawn_draws_only_the_goblin_roll() {
        let mut w = night_at_dawn_edge();
        w.shadow_orb_smashed = true; // classic, no hardmode
        let mut rng = stream_with_first_maxes(&[3], &[1]);
        let before = rng.clone();
        let (_, eclipse) = advance_time(&mut w, 5.0, &mut rng, false, true, (6, 1));
        assert!(!eclipse && !w.eclipse, "classic never eclipses");
        assert!(!w.invasion_arm_pending, "the 1/3 miss");
        assert_eq!(rng, replayed(&before, &[3]), "one Next(3) only");
    }

    /// REGRESSION witness for the old code: every dawn used to spend one
    /// shared `next_double()` even with no orb and on a classic world
    /// (`roll_eclipse(roll, ...)` + `roll_morning_invasion(roll)`). The C#
    /// `else` arm draws nothing when `shadowOrbSmashed` is false, so the
    /// stream must be untouched.
    ///
    /// SEAM SCOPE: this drives the bare `advance_time`, which models the
    /// eclipse/invasion sub-cluster only. The full C# `UpdateTime_StartDay`
    /// starts with `AnglerQuestSwap()` (`Main.cs:67214`), whose draw the app
    /// path performs in `start_day_angler_swap` before this cluster — see
    /// `i9_17_stop_events_skips_the_dawn_eclipse_and_invasion_draws` for the
    /// full-order witness.
    #[test]
    fn i9_14_a_classic_dawn_without_an_orb_consumes_no_draws() {
        let mut w = night_at_dawn_edge(); // classic, no hardmode, no orb
        let mut rng = UnifiedRandom::new(1234);
        let before = rng.clone();
        let (_, eclipse) = advance_time(&mut w, 5.0, &mut rng, false, true, (6, 1));
        assert!(!eclipse);
        assert!(!w.invasion_arm_pending);
        assert_eq!(
            rng, before,
            "no orb -> the seam's eclipse/invasion cluster draws nothing"
        );
    }

    /// The classic 1/3 hit arms a GOBLIN (type 1) — one draw, no pirate.
    #[test]
    fn i9_14_a_classic_goblin_hit_arms_the_goblin_type() {
        let mut w = night_at_dawn_edge();
        w.shadow_orb_smashed = true;
        let mut rng = stream_with_first_maxes(&[3], &[0]);
        let before = rng.clone();
        advance_time(&mut w, 5.0, &mut rng, false, true, (6, 1));
        assert!(w.invasion_arm_pending);
        assert_eq!(w.invasion_arm_pending_type, 1);
        assert_eq!(rng, replayed(&before, &[3]));
    }

    /// `Main.cs:67303-67306`: the pirate roll draws `Next(30)` (classic
    /// bounds) on a hardmode world with a smashed altar when no invasion is
    /// armed, and arms type 3 on a hit.
    #[test]
    fn i9_14_the_hardmode_pirate_roll_draws_and_arms_type_three() {
        let mut w = night_at_dawn_edge();
        w.hard_mode = true; // no mech down -> no eclipse draw
        w.altars_smashed = 1;
        let mut rng = stream_with_first_maxes(&[30], &[0]);
        let before = rng.clone();
        advance_time(&mut w, 5.0, &mut rng, false, true, (6, 1));
        assert!(w.invasion_arm_pending);
        assert_eq!(w.invasion_arm_pending_type, 3, "the pirates");
        assert_eq!(rng, replayed(&before, &[30]));
    }

    /// b3 review P2-2 (`Main.cs:66265-66272` + `:67303`): with no living
    /// 200-life player the goblin `StartInvasion` is a no-op, so the C#
    /// `invasionType` stays 0 and the pirate `Next(30)` STILL draws. The
    /// port gates only the arm, never the draw.
    #[test]
    fn i9_14_the_pirate_roll_still_draws_without_a_qualifying_player() {
        let mut w = night_at_dawn_edge();
        w.hard_mode = true; // no mech down -> no eclipse draw
        w.shadow_orb_smashed = true;
        w.altars_smashed = 1;
        // The goblin `Next(3)` AND the pirate `Next(30)` both hit.
        let mut rng = stream_with_first_maxes(&[3, 30], &[0, 0]);
        let before = rng.clone();
        let (_, eclipse) = advance_time(&mut w, 5.0, &mut rng, false, false, (6, 1));
        assert!(!eclipse);
        assert!(
            !w.invasion_arm_pending,
            "no qualifying player -> StartInvasion arms nothing"
        );
        assert_eq!(w.invasion_type, 0);
        assert_eq!(
            rng,
            replayed(&before, &[3, 30]),
            "the pirate Next(30) draws even though the goblin hit cannot start"
        );
    }

    /// The mirror (`Main.cs:67289-67306`): a goblin hit WITH a qualifying
    /// player sets `invasionType`, so the pirate gate sees a live type and
    /// the pirate draw is skipped. The bare seam defers the successful
    /// `StartInvasion` body (its `Next(2)` side roll rides the `UpdateTime`
    /// stream in the app pass, `resolve_pending_invasion`); replay that body
    /// here so the assertion pins the C# two-sample order
    /// `Next(3)` then `Next(2)` (`Main.cs:66295`).
    #[test]
    fn i9_14_a_goblin_hit_with_a_qualifying_player_suppresses_the_pirate_draw() {
        let mut w = night_at_dawn_edge();
        w.hard_mode = true;
        w.shadow_orb_smashed = true;
        w.altars_smashed = 1;
        let mut rng = stream_with_first_maxes(&[3], &[0]);
        let before = rng.clone();
        advance_time(&mut w, 5.0, &mut rng, false, true, (6, 1));
        assert!(w.invasion_arm_pending);
        assert_eq!(w.invasion_arm_pending_type, 1);
        // The seam left exactly the goblin `Next(3)` consumed.
        assert_eq!(rng, replayed(&before, &[3]), "the seam draws only the goblin roll");
        // The deferred `StartInvasion` body draws its own `Next(2)` next.
        assert!(crate::world_sim::npcs::start_invasion(&mut w, 1, 1, &mut rng));
        assert_eq!(w.invasion_type, 1, "the goblins start");
        assert_eq!(
            rng,
            replayed(&before, &[3, 2]),
            "Next(3) then StartInvasion's Next(2) (the two C# samples)"
        );
    }

    /// `Main.cs:67285-67288`: a running DD2 event refuses the invasion
    /// cluster before any draw (the moon flags are already cleared by
    /// `stopMoonEvent` above, so DD2 is the live gate).
    #[test]
    fn i9_14_an_ongoing_dd2_event_skips_the_invasion_rolls() {
        let mut w = night_at_dawn_edge();
        w.hard_mode = true; // no mech down -> the eclipse roll is skipped too
        w.shadow_orb_smashed = true;
        w.altars_smashed = 1;
        w.dd2_event_ongoing = true;
        let mut rng = UnifiedRandom::new(1234);
        let before = rng.clone();
        advance_time(&mut w, 5.0, &mut rng, false, true, (6, 1));
        assert_eq!(rng, before, "the DD2 gate draws nothing");
        assert!(!w.invasion_arm_pending);
    }
    /// f2 L1-5 — `Main.SkipToTime` (`Main.cs:67019-67040`): the Journey
    /// Set-Dawn button from a night runs the FULL `UpdateTime_StartDay`
    /// (moon-phase bump, angler request, blood-moon clear) and then sets the
    /// requested clock; the old port only wrote `(dayTime, time)`.
    #[test]
    fn f2_l1_5_the_journey_dawn_runs_the_start_day_boundary() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.day_time = false;
        app.world.time = 1000.0;
        app.world.moon_phase = 3;
        app.world.blood_moon = true;
        // Arm the request so the assertion below proves StartDay consumed it
        // (a pre-cleared flag would stay false even if the swap never ran).
        app.world.angler_swap_pending = true;
        skip_to_time(&mut app, true, 27000.0);
        assert!(app.world.day_time, "the day state flips");
        assert_eq!(app.world.time, 27000.0, "the target endpoint");
        assert_eq!(app.world.moon_phase, 4, "StartDay bumps the moon phase");
        assert!(!app.world.blood_moon, "StartDay clears the blood moon");
        // `Main.cs:67214`: the dawn now resolves `AnglerQuestSwap` inside
        // StartDay (`start_day_angler_swap`), so the armed request flag is
        // consumed by the time `skip_to_time` returns (c0382 B3).
        assert!(
            !app.world.angler_swap_pending,
            "StartDay resolves the armed AnglerQuestSwap (`Main.cs:67214`)"
        );
    }

    /// f2 L1-5 — the dusk twin: Set-Night from a day runs `UpdateTime_StartNight`
    /// (the eclipse clear + the starfall-boost roll) before setting `time`.
    #[test]
    fn f2_l1_5_the_journey_dusk_runs_the_start_night_boundary() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.day_time = true;
        app.world.time = 1000.0;
        app.world.eclipse = true;
        let phase = app.world.moon_phase;
        skip_to_time(&mut app, false, 0.0);
        assert!(!app.world.day_time, "the night state flips");
        assert_eq!(app.world.time, 0.0);
        assert!(!app.world.eclipse, "StartNight clears the eclipse");
        assert_eq!(
            app.world.moon_phase, phase,
            "dusk does not bump the moon phase"
        );
    }

    /// f2 L1-5 — `SkipToTime`'s while-loop only runs a boundary when the day
    /// flag differs: Set-Noon during the day just moves the clock (no phase
    /// bump, no angler re-roll).
    #[test]
    fn f2_l1_5_a_same_phase_skip_only_moves_the_clock() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.day_time = true;
        app.world.time = 1000.0;
        app.world.moon_phase = 2;
        // An armed request must survive: no StartDay runs, so nothing resolves it.
        app.world.angler_swap_pending = true;
        skip_to_time(&mut app, true, 27000.0);
        assert_eq!(app.world.time, 27000.0);
        assert_eq!(app.world.moon_phase, 2, "no dawn boundary ran");
        assert!(
            app.world.angler_swap_pending,
            "no StartDay, so the armed AnglerQuestSwap request stays untouched"
        );
    }

    // ---- I9-15/I9-16: the natural EoC / mech night-start rolls ----

    /// A fresh dusk stream whose first post-starfall roll satisfies `pred`
    /// (the bare seam `advance_time` / `advance_time_with_bosses`, which runs
    /// `UpdateTime_StartNight` without the app prelude).
    fn stream_with_night_roll(pred: impl Fn(&mut UnifiedRandom) -> bool) -> UnifiedRandom {
        for seed in 0..20_000 {
            let mut r = UnifiedRandom::new(seed);
            let mut probe = World::new("probe".into(), 8, 8);
            probe.roll_starfall_night_setup(false, &mut r);
            if pred(&mut r) {
                return UnifiedRandom::new(seed);
            }
        }
        panic!("no seed in 0..20_000 matches the night-roll predicate");
    }

    /// A fresh dusk stream whose first roll AFTER the whole app-path prelude
    /// (`start_night_prelude`: Star.NightSetup, `setFireFlyChance`'s gates +
    /// picks and the meteor `Next(50)`) satisfies `pred`. All draws ride the
    /// one `UpdateTime` stream (c2658: `WorldGen.genRand` is `Main.rand`).
    fn stream_with_app_night_roll(pred: impl Fn(&mut UnifiedRandom) -> bool) -> UnifiedRandom {
        for seed in 0..20_000 {
            let mut r = UnifiedRandom::new(seed);
            let mut probe = World::new("probe".into(), 200, 200);
            probe.roll_starfall_night_setup(false, &mut r);
            set_firefly_chances(&mut probe, &mut r);
            // The lantern check draws nothing here (no Moon Lord) and the
            // meteor roll draws unconditionally (`Next(50)` is leftmost).
            let _ = tr_core::worldgen::meteor::night_roll(&mut r, probe.downed_eow);
            if pred(&mut r) {
                return UnifiedRandom::new(seed);
            }
        }
        panic!("no seed in 0..20_000 matches the post-prelude night-roll predicate");
    }

    /// I9-17 — `stopEvents` (`Main.cs:66902`, `:67079-67082`) suppresses the
    /// natural dusk cluster while the lunar apocalypse holds; the lantern
    /// override does the same.
    #[test]
    fn i9_17_stop_events_suppresses_the_dusk_rolls() {
        for set in [0u8, 1] {
            let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
            app.world = World::new("t".into(), 200, 200);
            app.world.day_time = true;
            app.world.time = 53999.0;
            if set == 0 {
                app.world.lunar_apocalypse_is_up = true;
            } else {
                app.world_events.genuine_lanterns = true;
            }
            *app.rngs.stream(crate::app::RngKey::UpdateTime) =
                stream_with_night_roll(|r| r.next_max(3) == 0);
            let (blood, _, events) = advance_time_with_events(&mut app, 5.0, true);
            assert!(!app.world.day_time, "the dusk crossed");
            assert!(!blood && !app.world.blood_moon);
            assert!(!app.world.spawn_eye, "the EoC roll was gated");
            assert_eq!(events, NightBossEvents::default(), "no night-roll events");
        }
    }

    /// I9-17 — the dawn `if (stopEvents) return;` (`Main.cs:67257-67260`)
    /// leaves the eclipse/invasion RNG untouched during the apocalypse;
    /// `AnglerQuestSwap` still draws BEFORE that gate (`Main.cs:67214`,
    /// c0382 B3), so only its ladder advances the stream.
    #[test]
    fn i9_17_stop_events_skips_the_dawn_eclipse_and_invasion_draws() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = World::new("t".into(), 200, 200);
        app.world.day_time = false;
        app.world.time = 32399.0;
        app.world.hard_mode = true;
        app.world.downed_mech_boss1 = true;
        app.world.lunar_apocalypse_is_up = true;
        let before = app
            .rngs
            .stream(crate::app::RngKey::UpdateTime)
            .clone();
        let (_, eclipse, _) = advance_time_with_events(&mut app, 5.0, false);
        assert!(!eclipse);
        // The only intended draw under stopEvents is the AnglerQuestSwap
        // ladder (`resolve_angler_swap` -> `angler_quest_swap`): mirror it on
        // the pre-dawn stream and require exact equality.
        let mut expected = before.clone();
        let gates = crate::angler::QuestGates {
            hard_mode: app.world.hard_mode,
            crimson: app.world.crimson,
            downed_boss1: app.world.downed_eoc,
            downed_boss2: app.world.downed_eow,
            downed_boss3: app.world.downed_skeletron,
            downed_slime_king: app.world.downed_slime_king,
            downed_queen_bee: app.world.downed_queen_bee,
            // `Main.isThereAWorldSurface` (`Main.cs:2998`): `worldSurface > 50`
            // (the production `resolve_angler_swap` reads the same live value).
            has_world_surface: app.world.world_surface > 50.0,
        };
        let _ = crate::angler::angler_quest_swap(&gates, &mut expected);
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            expected,
            "only the AnglerQuestSwap draws under stopEvents"
        );
    }

    /// I9-17 — the pending-night spawn block is gated by
    /// `!IsFastForwardingTime() && !stopEvents` (`Main.cs:66906`).
    #[test]
    fn i9_17_pending_night_bosses_are_gated() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = World::new("t".into(), 200, 200);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 500.0;
        p.y = 100.0;
        app.player = Some(p);
        app.world.day_time = false;
        app.world.time = 5000.0;
        app.world.world_surface = 200.0;
        app.world.spawn_eye = true;
        app.world.lunar_apocalypse_is_up = true;
        spawn_pending_night_bosses(&mut app);
        assert!(app.world.spawn_eye, "the apocalypse stops the spawn");
        app.world.lunar_apocalypse_is_up = false;
        app.world.fast_forward_to_dawn = true;
        spawn_pending_night_bosses(&mut app);
        assert!(app.world.spawn_eye, "the fast-forward stops the spawn");
        // A multiplayer client (`netMode == 1`) never spawns the pending
        // bosses locally and keeps the armed flags (`Main.cs:66908`/`:66920`).
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = std::io::copy(&mut stream, &mut std::io::sink());
            }
        });
        let mut client = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        client.net = crate::app::NetRole::Client(crate::net::Client::connect(&addr).unwrap());
        client.world = World::new("t".into(), 200, 200);
        let mut p = crate::player::Player::spawn(&client.world);
        p.x = 500.0;
        p.y = 100.0;
        client.player = Some(p);
        client.world.day_time = false;
        client.world.time = 5000.0;
        client.world.world_surface = 200.0;
        client.world.spawn_eye = true;
        client.world.spawn_hard_boss = 2;
        spawn_pending_night_bosses(&mut client);
        assert!(client.world.spawn_eye, "a client spawns no pending Eye");
        assert_eq!(client.world.spawn_hard_boss, 2, "a client keeps the armed mech");
        assert!(!client.npcs.iter().any(|n| n.boss), "no local boss spawns on a client");
    }

    /// I9-20 — a `force*ForToday` flip at dawn broadcasts its keyed
    /// `Misc.*Victory*` row in `ChatColors.World` (`Main.cs:11204-11240`).
    #[test]
    fn i9_20_the_victory_season_flips_broadcast() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = World::new("t".into(), 40, 40);
        app.world.day_time = false;
        app.world.time = 32399.0;
        app.world.pumpkin_moon = true;
        app.world.wave_number = 15;
        advance_time_with_events(&mut app, 5.0, false);
        assert!(app.world.force_halloween_for_today);
        assert!(app.chat.messages.iter().any(|m| {
            m.text == crate::lang::text("Misc.StartedVictoryHalloween")
                && m.color == crate::chat::COLOR_WORLD
        }));
        // The next dawn clears the flag and broadcasts the Ended row.
        app.chat.messages.clear();
        app.world.day_time = false;
        app.world.time = 32399.0;
        advance_time_with_events(&mut app, 5.0, false);
        assert!(!app.world.force_halloween_for_today);
        assert!(app.chat.messages.iter().any(|m| {
            m.text == crate::lang::text("Misc.EndedVictoryHalloween")
                && m.color == crate::chat::COLOR_WORLD
        }));
    }

    /// `Main.cs:67094-67126`: with the 200-life/`statDefense > 10` player, no EoC down
    /// and >= 4 town NPCs, `Next(3) == 0` arms `spawnEye` and broadcasts
    /// `Lang.misc[9]` in World colour.
    #[test]
    fn i9_15_the_night_roll_arms_the_eye_of_cthulhu() {
        let mut w = World::new("t".into(), 40, 40);
        w.day_time = true;
        w.time = 53999.0;
        w.downed_eoc = false;
        let mut rng = stream_with_night_roll(|r| r.next_max(3) == 0);
        let ctx = NightBossCtx {
            eoc_ready: true,
            town_npc_count: 4,
            any_boss_alive: false,
        };
        let (_, events) = advance_time_with_bosses(
            &mut w,
            5.0,
            &mut rng,
            true,
            true,
            (6, 1),
            ctx,
            false,
        );
        assert!(w.spawn_eye, "`WorldGen.spawnEye = true`");
        assert!(events.eye_spawned);
        assert!(!w.day_time, "the dusk boundary ran");
        // The `>= 4` town gate: three NPCs refuse the arm — but the C# draws
        // `Next(3)` BEFORE reading `num >= 4` (`Main.cs:67110-67124`), so the
        // stream must still advance by that one sample. Compare against a
        // control stream that replays NightSetup + the EoC `Next(3)`, then the
        // unarmed spawnEye path's blood-moon `NextDouble` draw.
        let mut w2 = World::new("t".into(), 40, 40);
        w2.day_time = true;
        w2.time = 53999.0;
        let mut rng2 = stream_with_night_roll(|r| r.next_max(3) == 0);
        let before2 = rng2.clone();
        let (_, ev2) = advance_time_with_bosses(
            &mut w2,
            5.0,
            &mut rng2,
            true,
            true,
            (6, 1),
            NightBossCtx {
                eoc_ready: true,
                town_npc_count: 3,
                any_boss_alive: false,
            },
            false,
        );
        assert!(!w2.spawn_eye && !ev2.eye_spawned);
        let mut control = before2;
        {
            let mut probe = World::new("probe".into(), 8, 8);
            probe.roll_starfall_night_setup(false, &mut control);
        }
        assert_eq!(control.next_max(3), 0, "the EoC roll hit");
        // The refused arm leaves `spawnEye` false, so the blood-moon roll
        // below still consumes its sample (`Main.cs:67179`).
        let _ = control.next_double();
        assert_eq!(
            rng2, control,
            "the draw happens before the `town_npc_count >= 4` gate refuses the arm"
        );
    }

    /// `Main.cs:67127-67173`: the hardmode mech roll (`Next(10) == 0`) arms
    /// `spawnHardBoss` 1..=3 and its `Lang.misc[28..30]` line.
    #[test]
    fn i9_16_the_night_roll_arms_the_mechanical_boss() {
        let mut w = World::new("t".into(), 40, 40);
        w.day_time = true;
        w.time = 53999.0;
        w.hard_mode = true;
        w.altars_smashed = 1;
        w.downed_eoc = true;
        let mut rng = stream_with_night_roll(|r| r.next_max(10) == 0);
        let (_, events) =
            advance_time_with_bosses(&mut w, 5.0, &mut rng, true, true, (6, 1), NightBossCtx::default(), false);
        assert!((1..=3).contains(&w.spawn_hard_boss), "a mech was picked");
        assert_eq!(events.hard_boss, w.spawn_hard_boss);
        assert!(!events.mechdusa);
    }

    /// `Main.cs:67127-67145`: remix + FTW draws `Next(2)` first, then the
    /// boss pick, and the Mechdusa misc[108] line. The app path runs the full
    /// 1.4.6.2 dusk prelude (`Star.NightSetup` `:67064`, `setFireFlyChance`
    /// `:67065`, meteor `Next(50)` `:67071`) BEFORE the mech gate, so the
    /// stream is seeded with `stream_with_app_night_roll` (c2663).
    #[test]
    fn i9_16_the_mechdusa_arm_draws_the_two_gates_first() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = World::new("t".into(), 200, 200);
        app.world.day_time = true;
        app.world.time = 53999.0;
        app.world.hard_mode = true;
        app.world.altars_smashed = 1;
        app.world.downed_eoc = true;
        app.world.seeds |=
            tr_core::seeds::SeedFlags::REMIX | tr_core::seeds::SeedFlags::FOR_THE_WORTHY;
        *app.rngs.stream(crate::app::RngKey::UpdateTime) =
            stream_with_app_night_roll(|r| r.next_max(10) == 0 && r.next_max(2) == 0);
        let (_, _, events) = advance_time_with_events(&mut app, 5.0, true);
        assert!(events.mechdusa, "the remix+FTW Mechdusa arm fired");
        assert!((1..=3).contains(&app.world.spawn_hard_boss));
        assert_eq!(events.hard_boss, app.world.spawn_hard_boss);
        broadcast_night_boss_events(&mut app, events);
        assert!(
            app.chat.messages.iter().any(|m| {
                m.text == crate::lang::misc(108) && m.color == crate::chat::COLOR_WORLD
            }),
            "the Mechdusa misc[108] line"
        );
    }

    /// A solid floor row for the `SpawnOnPlayer` 500x50 candidate scan
    /// (`NPC.cs:81570`): an all-air test world refuses every candidate, so
    /// the pending night-boss spawns need a ground row in the spawn area.
    fn add_solid_floor(world: &mut World, row: i32) {
        for x in 0..world.width {
            if let Some(t) = world.tile_mut(x, row) {
                t.kind = 1;
                t.flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
    }

    /// `Main.cs:66902-66958`: at `time > 4860` the pending `spawnEye`
    /// spawns the Eye on the qualifying player and clears the flag.
    #[test]
    fn i9_15_the_pending_eye_spawns_after_4860() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("t".into(), 200, 200);
        add_solid_floor(&mut app.world, 40);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 500.0;
        p.y = 100.0;
        app.player = Some(p);
        app.world.day_time = false;
        app.world.time = 5000.0;
        app.world.world_surface = 200.0;
        app.world.spawn_eye = true;
        spawn_pending_night_bosses(&mut app);
        assert!(!app.world.spawn_eye, "the flag clears");
        assert!(
            app.npcs.iter().any(|n| n.kind == crate::npc::NpcKind::EyeOfCthulhu),
            "the Eye spawned on the player"
        );
    }

    /// c23848 — `Main.cs:66910-66918`: the pending candidate scan walks all
    /// player slots, so a qualifying remote peer is spawned on when the
    /// host's own slot is underground.
    #[test]
    fn c23848_the_pending_eye_spawns_on_a_qualifying_remote_slot() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("t".into(), 200, 200);
        add_solid_floor(&mut app.world, 40);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 500.0;
        p.y = 4000.0;
        app.player = Some(p);
        app.world.day_time = false;
        app.world.time = 5000.0;
        app.world.world_surface = 200.0;
        app.world.spawn_eye = true;
        app.remote_players.insert(
            1,
            crate::net::PlayerNet {
                x: 500.0,
                y: 100.0,
                hp: 100,
                max_hp: 100,
                ..Default::default()
            },
        );
        spawn_pending_night_bosses(&mut app);
        assert!(!app.world.spawn_eye, "the flag clears on the remote slot");
        assert!(
            app.npcs.iter().any(|n| n.kind == crate::npc::NpcKind::EyeOfCthulhu),
            "the Eye spawned on the qualifying peer"
        );
    }

    /// `Main.cs:66932-66954`: `spawnHardBoss == 1` spawns the Destroyer.
    #[test]
    fn i9_16_the_pending_mech_spawns_after_4860() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("t".into(), 200, 200);
        add_solid_floor(&mut app.world, 40);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 500.0;
        p.y = 100.0;
        app.player = Some(p);
        app.world.day_time = false;
        app.world.time = 5000.0;
        app.world.world_surface = 200.0;
        app.world.spawn_hard_boss = 1;
        spawn_pending_night_bosses(&mut app);
        assert_eq!(app.world.spawn_hard_boss, 0, "the flag clears");
        assert!(
            app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::TheDestroyer),
            "the Destroyer spawned"
        );
    }

    /// I9-18 — `startPumpkinMoon`/`startSnowMoon` reset the four
    /// `invasionProgress` fields and broadcast the wave-1 line in
    /// BossOrEvent; the item arms add `misc[31]`/`misc[34]` in World colour.
    #[test]
    fn i9_18_the_moon_start_resets_the_hud_and_broadcasts_wave_one() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.invasion_progress = 77;
        app.invasion_progress_display_left = 12;
        app.invasion_progress_alpha = 0.5;
        app.invasion_progress_icon = 3;
        begin_pumpkin_moon(&mut app);
        assert!(app.world.pumpkin_moon && !app.world.snow_moon);
        assert_eq!(app.invasion_progress, -1);
        assert_eq!(app.invasion_progress_display_left, 0);
        assert_eq!(app.invasion_progress_alpha, 0.0);
        assert_eq!(app.invasion_progress_icon, 0);
        assert!(
            app.chat
                .messages
                .iter()
                .any(|m| m.text == crate::lang::misc(31) && m.color == crate::chat::COLOR_WORLD),
            "The Pumpkin Moon is rising..."
        );
        assert!(
            app.chat.messages.iter().any(|m| m.text
                == crate::lang::invasion_wave_text(1, &[305])
                && m.color == crate::chat::COLOR_BOSS_OR_EVENT),
            "the First Wave line"
        );
        // The snow twin.
        app.world.pumpkin_moon = false;
        begin_snow_moon(&mut app);
        assert!(app.world.snow_moon && !app.world.pumpkin_moon);
        assert!(
            app.chat
                .messages
                .iter()
                .any(|m| m.text == crate::lang::misc(34) && m.color == crate::chat::COLOR_WORLD)
        );
        assert!(app.chat.messages.iter().any(|m| m.text
            == crate::lang::invasion_wave_text(1, &[338, 342])));
    }

    // ---- I9-1 / I9-2 / I9-15b / I9-17b: the party/hat/hourly censuses ----

    /// I9-15b — `Main.cs:67113-67120` counts `active && townNPC` only. The
    /// Skeleton Merchant (453) is `isLikeATownNPC`, NOT `townNPC`
    /// (`NPC.cs:6887-6897`), so it must not inflate the `>= 4` EoC gate,
    /// while the Old Man (37), the Tax Collector (441) and the town pets all
    /// hold `townNPC = true` and DO count.
    #[test]
    fn i9_15b_the_eoc_census_counts_the_townnpc_flag_only() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.npcs.clear();
        for kind in [
            crate::npc::NpcKind::Merchant,
            crate::npc::NpcKind::SkeletonMerchant, // isLikeATownNPC, not townNPC
            crate::npc::NpcKind::OldMan,
            crate::npc::NpcKind::TaxCollector,
            crate::npc::NpcKind::TownCat,
        ] {
            let mut n = crate::npc::Npc::new(kind, 0.0, 0.0, 1, 0.0);
            n.hp = n.max_hp;
            app.npcs.push(n);
        }
        assert_eq!(
            night_boss_ctx(&app).town_npc_count,
            4,
            "453 is excluded; 37/441/the pet are townNPC"
        );
    }

    /// I9-2 — `BirthdayParty.cs:127-139` formats the `Game.BirthdayParty_{n}`
    /// start row exactly ONCE. The pre-fix dawn arm re-declared the same
    /// block after `CheckForAchievement`, double-broadcasting the party.
    /// The seed search is deterministic (UnifiedRandom), so no fixed seed.
    #[test]
    fn i9_2_the_party_start_broadcasts_exactly_once() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        for seed in 0..20_000 {
            let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
            for (i, kind) in [
                crate::npc::NpcKind::PartyGirl,
                crate::npc::NpcKind::Guide,
                crate::npc::NpcKind::Merchant,
                crate::npc::NpcKind::Nurse,
                crate::npc::NpcKind::Dryad,
            ]
            .into_iter()
            .enumerate()
            {
                let mut n = crate::npc::Npc::new(kind, 32.0, 32.0, 1, 0.0);
                n.hp = n.max_hp;
                n.given_name = format!("Name{i}");
                app.npcs.push(n);
            }
            // `check_morning_party`'s first draw is `Next(10)`; search a seed
            // that returns 0 so the party comes up.
            *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(seed);
            app.chat.messages.clear();
            apply_start_day(&mut app, false, false, (false, false), (false, false, 0.0), false);
            if !app.world_events.genuine_party {
                continue;
            }
            let count = app
                .chat
                .messages
                .iter()
                .filter(|m| m.text.contains("throwing a party"))
                .count();
            assert_eq!(count, 1, "Game.BirthdayParty_1..3 must broadcast once");
            return;
        }
        panic!("no seed in 0..20_000 armed the party");
    }

    /// I9-17b — `Main.cs:67066` runs `BirthdayParty.CheckNight()` BEFORE the
    /// natural EoC roll (`:67110`+). The pre-fix tail fired the farewell
    /// after the roll; now the dusk farewell lands first in the chat log,
    /// and the lantern draw (zero here: no Moon Lord, no armed night) rides
    /// ahead of the EoC sample.
    #[test]
    fn i9_17b_the_dusk_party_farewell_precedes_the_night_roll() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("t".into(), 200, 200);
        // A 200-life/11-defence player plus four town NPCs: the EoC arm can fire.
        let mut p = crate::player::Player::spawn(&app.world);
        p.max_hp = 200;
        p.stat_defense = 11;
        app.player = Some(p);
        for kind in [
            crate::npc::NpcKind::PartyGirl,
            crate::npc::NpcKind::Guide,
            crate::npc::NpcKind::Merchant,
            crate::npc::NpcKind::Nurse,
        ] {
            let mut n = crate::npc::Npc::new(kind, 32.0, 32.0, 1, 0.0);
            n.hp = n.max_hp;
            app.npcs.push(n);
        }
        // A genuine party up, so `CheckNight` broadcasts the misc[99] farewell.
        app.world_events.genuine_party = true;
        app.world.day_time = true;
        app.world.time = 53999.0;
        app.world.downed_eoc = false;
        // The EoC `Next(maxValue)` is the 9th-13th `UpdateTime` sample of the
        // dusk, not the first: `start_night_prelude` spends Star.NightSetup
        // (2-3), `setFireFlyChance` (5-8) and the meteor `Next(50)` before
        // `UpdateTime_StartNight`'s natural cluster. The helper replays that
        // whole prelude (the old `stream_with_night_roll` replayed NightSetup
        // only — green by luck on a seed with zeroes at both offsets).
        *app.rngs.stream(crate::app::RngKey::UpdateTime) =
            stream_with_app_night_roll(|r| r.next_max(3) == 0);
        let (_, _, events) = advance_time_with_events(&mut app, 5.0, true);
        assert!(events.eye_spawned, "the EoC roll fired");
        // The app layer emits the night-roll broadcasts after the boundary.
        broadcast_night_boss_events(&mut app, events);
        let pos = |needle: &str| app.chat.messages.iter().position(|m| m.text == needle);
        let farewell = pos(&crate::lang::misc(99)).expect("the dusk farewell");
        let eoc = pos(&crate::lang::misc(9)).expect("the EoC misc[9] line");
        assert!(
            farewell > eoc,
            "CheckNight precedes the night roll (I9-17b): {farewell} !> {eoc}"
        );
    }

    // ---- AUDIT 3 F069: the netMode client guards + the setFireFlyChance stream ----

    /// c2658 — `NPC.setFireFlyChance` (`NPC.cs:94635-94682`): `WorldGen.genRand`
    /// is `Main.rand` (`WorldGen.cs:4349`) and UpdateTime runs under
    /// `SwapRandom("UpdateTime")` (`Main.cs:18075-18078`), so the `genRand`
    /// gates and the `Main.rand` picks draw from the ONE `UpdateTime` stream,
    /// interleaved in C# source order. The twin replays that exact order; the
    /// pre-fix code drew the gates from `World::frame_rng`, so its
    /// `UpdateTime` stream state diverged from this mirror.
    #[test]
    fn c2658_the_firefly_gates_and_picks_share_the_update_time_stream() {
        fn csharp_twin(r: &mut UnifiedRandom) -> (i32, i32, i32) {
            let (fch, fmult);
            if r.next_max(9) == 0 {
                fch = r.next_range(5, 10);
                let _ = r.next_range(1, 4);
                fmult = r.next_range(3, 8);
            } else if r.next_max(3) == 0 {
                // fireFly* = 999999: no further draws in this arm.
                fch = 999999;
                fmult = 999999;
            } else {
                fch = r.next_range(10, 60);
                let _ = r.next_range(2, 15);
                fmult = r.next_range(6, 30);
            }
            let mut butterfly;
            if r.next_max(3) == 0 {
                // stinkBugChance = Main.rand.Next(1, 14); genRand.Next(5) == 0
                // forces stinkBugChance = 999999.
                let _ = r.next_range(1, 14);
                let _ = r.next_max(5);
                butterfly = 999999;
            } else {
                butterfly = r.next_range(1, 21);
                if r.next_max(5) == 0 {
                    butterfly = 999999;
                }
            }
            (butterfly, fch, fmult)
        }
        for seed in 0..2000 {
            let mut w = World::new("t".into(), 8, 8);
            let mut got = UnifiedRandom::new(seed);
            set_firefly_chances(&mut w, &mut got);
            let mut twin = UnifiedRandom::new(seed);
            let (butterfly, fch, fmult) = csharp_twin(&mut twin);
            assert_eq!(w.butterfly_chance, butterfly, "seed {seed}");
            assert_eq!(w.firefly_chance, fch, "seed {seed}: fireFlyChance");
            assert_eq!(w.firefly_multiple, fmult, "seed {seed}: fireFlyMultiple");
            assert_eq!(
                got, twin,
                "seed {seed}: the gate and pick draws stay on the one UpdateTime stream"
            );
        }
    }

    /// c2654 — `Main.cs:67244-67247`: `if (drunkWorld && netMode != 1)
    /// WorldGen.crimson = !WorldGen.crimson;` — a client keeps the server's
    /// flavour at dawn; the single-player arm still flips.
    #[test]
    fn c2654_the_drunk_dawn_flip_is_host_only() {
        let mut w = World::new("t".into(), 8, 8);
        w.seeds.insert(tr_core::seeds::SeedFlags::DRUNK);
        w.crimson = false;
        let mut rng = UnifiedRandom::new(1);
        let _ = start_day(&mut w, &mut rng, (6, 1), true, false, true, true);
        assert!(!w.crimson, "netMode == 1 skips the drunk crimson flip");
        let mut s = World::new("t".into(), 8, 8);
        s.seeds.insert(tr_core::seeds::SeedFlags::DRUNK);
        s.crimson = false;
        let mut rng = UnifiedRandom::new(1);
        let _ = start_day(&mut s, &mut rng, (6, 1), true, false, true, false);
        assert!(s.crimson, "the host/single-player arm still flips");
    }

    /// c2657 — `LanternNight.NaturalAttempt` (`LanternNight.cs:80-104`):
    /// `if (Main.netMode != 1 && LanternsCanStart())` — the client draws
    /// nothing and leaves the lantern cooldown/flag writes to the server.
    #[test]
    fn c2657_the_lantern_night_roll_is_host_only() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = World::new("t".into(), 40, 40);
        app.world_events.next_night_is_lantern_night = true;
        start_night_prelude(&mut app, true);
        assert!(
            !app.world_events.genuine_lanterns,
            "netMode == 1 skips the lantern night roll"
        );
        assert!(
            app.world_events.next_night_is_lantern_night,
            "the client leaves the override to the server"
        );
        // Single-player control: the armed override raises the lantern night.
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = World::new("t".into(), 40, 40);
        app.world_events.next_night_is_lantern_night = true;
        start_night_prelude(&mut app, false);
        assert!(app.world_events.genuine_lanterns);
        assert!(!app.world_events.next_night_is_lantern_night);
    }

    /// c2660 — `BirthdayParty.NaturalAttempt` (`BirthdayParty.cs:75-78`):
    /// `if (Main.netMode == 1 || !NPC.AnyNPCs(208)) return;` — a client draws
    /// nothing, raises no party and credits no THROW_A_PARTY (25).
    #[test]
    fn c2660_the_morning_party_roll_is_host_only() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        for (i, kind) in [
            crate::npc::NpcKind::PartyGirl,
            crate::npc::NpcKind::Guide,
            crate::npc::NpcKind::Merchant,
            crate::npc::NpcKind::Nurse,
            crate::npc::NpcKind::Dryad,
        ]
        .into_iter()
        .enumerate()
        {
            let mut n = crate::npc::Npc::new(kind, 32.0, 32.0, 1, 0.0);
            n.hp = n.max_hp;
            n.given_name = format!("Name{i}");
            app.npcs.push(n);
        }
        let seed = (0..10_000)
            .find(|&s| UnifiedRandom::new(s).next_max(10) == 0)
            .expect("a seed with a first Next(10) == 0");
        *app.rngs.stream(crate::app::RngKey::UpdateTime) = UnifiedRandom::new(seed);
        let before = app.rngs.stream(crate::app::RngKey::UpdateTime).clone();
        apply_start_day(&mut app, false, false, (false, false), (false, false, 0.0), true);
        assert!(!app.world_events.genuine_party, "client draws no party");
        assert!(!app.world_events.free_cake, "no cake gift on the client");
        assert!(
            !app.achievements
                .list
                .iter()
                .any(|a| a.name == "THROW_A_PARTY" && a.completed),
            "client credits no THROW_A_PARTY"
        );
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateTime),
            before,
            "the client consumed no UpdateTime draw"
        );
    }

    /// c2655 — `Main.cs:67252-67255`: `if (netMode == 1) return;` — the
    /// client dawn rolls neither the eclipse nor the invasion cluster, arms
    /// no `AnglerQuestSwap`, and the `stopMoonEvent` resets stay behind
    /// `netMode != 1` (`Main.cs:11256-11280`).
    #[test]
    fn c2655_the_client_dawn_skips_the_event_cluster_and_the_moon_resets() {
        let mut w = World::new("t".into(), 8, 8);
        w.hard_mode = true;
        w.downed_mech_boss_any = true;
        w.downed_mech_boss1 = true;
        w.shadow_orb_smashed = true;
        w.altars_smashed = 1;
        w.pumpkin_moon = true;
        w.wave_number = 15;
        w.wave_kills = 60.0;
        w.total_invasion_points = 210.0;
        w.angler_swap_pending = false;
        let mut rng = UnifiedRandom::new(1234);
        let before = rng.clone();
        let eclipse = start_day(&mut w, &mut rng, (6, 1), true, false, false, true);
        assert!(!eclipse && !w.eclipse, "client rolls no eclipse");
        assert!(!w.invasion_arm_pending, "client rolls no invasion");
        assert_eq!(rng, before, "the client dawn consumes no draw");
        assert!(
            !w.angler_swap_pending,
            "AnglerQuestSwap returns on netMode == 1: no request armed"
        );
        assert!(
            !w.pumpkin_moon,
            "stopMoonEvent clears the flag unconditionally"
        );
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (15, 60.0, 210.0),
            "netMode == 1 keeps the point/wave counters"
        );
        // Single-player control: the same dawn rolls and resets.
        let mut s = World::new("t".into(), 8, 8);
        s.hard_mode = true;
        s.downed_mech_boss_any = true;
        s.downed_mech_boss1 = true;
        s.shadow_orb_smashed = true;
        s.altars_smashed = 1;
        s.pumpkin_moon = true;
        s.wave_number = 15;
        s.wave_kills = 60.0;
        s.total_invasion_points = 210.0;
        let mut rng = UnifiedRandom::new(1234);
        let before = rng.clone();
        let _ = start_day(&mut s, &mut rng, (6, 1), true, false, false, false);
        assert_ne!(rng, before, "single-player rolls the eclipse/invasion cluster");
        assert_eq!(
            (s.wave_number, s.wave_kills, s.total_invasion_points),
            (0, 0.0, 0.0),
            "single-player stopMoonEvent resets the counters"
        );
        assert!(s.angler_swap_pending, "single-player bare seam arms the request");
        assert!(!s.pumpkin_moon);
    }

    /// c2655 — `Main.cs:67224-67228`/`:67252-67256`: the client dawn tail
    /// credits neither BLOODBATH (5) nor YOU_CAN_DO_IT (1) and still clears
    /// `bloodMoon` (the clear is unconditional).
    #[test]
    fn c2655_the_client_dawn_tail_credits_no_progression() {
        let done = |app: &crate::app::App, name: &str| {
            app.achievements
                .list
                .iter()
                .any(|a| a.name == name && a.completed)
        };
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.blood_moon = true;
        apply_start_day(&mut app, true, false, (false, false), (false, false, 0.0), true);
        assert!(!app.world.blood_moon, "bloodMoon = false is unconditional");
        assert!(!done(&app, "BLOODBATH"), "client credits no progression 5");
        assert!(!done(&app, "YOU_CAN_DO_IT"), "client credits no progression 1");
        // Single-player control: the same tail credits both rows.
        let mut sp = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        sp.world.blood_moon = true;
        apply_start_day(&mut sp, true, false, (false, false), (false, false, 0.0), false);
        assert!(done(&sp, "BLOODBATH"));
        assert!(done(&sp, "YOU_CAN_DO_IT"));
    }

    // ---- AUDIT 3 F564: the peer-inclusive censuses + boundary guards ----

    /// c2653 — `Main.cs:66244-66251`/`:66265-66271` (`CanStartInvasion`/
    /// `StartInvasion`) and `:67181-67187` (blood moon): the C# census loops
    /// all 255 player slots, so a connected peer (`remote_players`, `max_hp` =
    /// synced `statLifeMax`) qualifies the host's gates. The EoC
    /// `statDefense > 10` arm stays local-only: `statDefense` is never synced
    /// (`MessageBuffer.cs:1004-1111`'s 13 `PlayerState` carries no defence).
    #[test]
    fn c2653_the_player_censuses_include_connected_peers() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = World::new("t".into(), 40, 40);
        let mut p = crate::player::Player::spawn(&app.world);
        p.max_hp = 100;
        p.stat_defense = 5;
        app.player = Some(p);
        assert!(
            !can_start_invasion(&app),
            "a 100-life local player cannot start an invasion"
        );
        assert!(!night_boss_ctx(&app).eoc_ready);
        // A connected peer with 200 max life satisfies StartInvasion's census.
        app.remote_players
            .insert(1, crate::net::PlayerNet { max_hp: 200, ..Default::default() });
        assert!(can_start_invasion(&app), "the peer's 200 life qualifies");
        assert!(
            !night_boss_ctx(&app).eoc_ready,
            "the EoC gate needs the unsynced statDefense > 10: local-only"
        );
        // Blood moon: dusk with the local reading false and the peer > 120.
        app.world.day_time = true;
        app.world.time = 53999.0;
        app.world.moon_phase = 0;
        app.world.spawn_eye = false;
        *app.rngs.stream(crate::app::RngKey::UpdateTime) =
            stream_with_app_night_roll(|r| r.next_double() < 1.0 / 9.0);
        let (blood, _, _) = advance_time_with_events(&mut app, 5.0, false);
        assert!(
            blood && app.world.blood_moon,
            "the peer's >120 life qualifies the blood-moon roll"
        );
    }

    /// c2656 — `Main.cs:67083-67091`: StartNight credits KILL_THE_SUN
    /// (progression 3) only when `eclipse && netMode != 1`, clears `eclipse`
    /// unconditionally, and fires progression 0 only when `netMode != 1`; a
    /// client credits neither row.
    #[test]
    fn c2656_the_client_dusk_skips_the_eclipse_progression() {
        let done = |app: &crate::app::App, name: &str| {
            app.achievements
                .list
                .iter()
                .any(|a| a.name == name && a.completed)
        };
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.eclipse = true;
        apply_start_night(&mut app, true, false, true);
        assert!(!app.world.eclipse, "eclipse = false is unconditional");
        assert!(!done(&app, "KILL_THE_SUN"), "client credits no progression 3");
        // Single-player control: the same tail credits KILL_THE_SUN.
        let mut sp = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        sp.world.eclipse = true;
        apply_start_night(&mut sp, true, false, false);
        assert!(!sp.world.eclipse);
        assert!(done(&sp, "KILL_THE_SUN"), "progression 3 at the eclipse dusk");
    }

    /// c2659 — `Main.cs:66797-66799`: `time += dayRate` adds the INTEGER
    /// `dayRate` once per 60 Hz tick. The seam's fractional `dt` is quantized
    /// with `.round()` in the boundary body AND the `crosses_dusk`/
    /// `crosses_dawn` preludes, so the prelude can no longer disagree with
    /// the body on a half-tick frame.
    #[test]
    fn c2659_the_dusk_and_dawn_preludes_round_the_tick_count_like_the_body() {
        // dt = 0.025 s = 1.5 ticks at 60 Hz -> 2 ticks (+2.0 at rate 1); the
        // raw `dt * 60 * rate` add is +1.50000002 (the pre-fix prelude value).
        let mut w = World::new("t".into(), 8, 8);
        w.day_time = true;
        w.time = 53998.499;
        let rate = f64::from(w.day_rate());
        let raw = w.time + 0.025f32 as f64 * 60.0 * rate;
        assert!(raw <= 54000.0, "the unrounded add stays below the dusk test");
        assert_eq!(post_add_time(&w, 0.025), w.time + 2.0 * rate);
        assert!(crosses_dusk(&w, 0.025), "the rounded add crosses 54000");
        let _ = advance_time_with_bosses(
            &mut w,
            0.025,
            &mut UnifiedRandom::new(1),
            false,
            false,
            (6, 1),
            NightBossCtx::default(),
            true,
        );
        assert!(!w.day_time, "the body crossed on the same rounded add");
        // The dawn twin at `> 32400`.
        let mut d = World::new("t".into(), 8, 8);
        d.day_time = false;
        d.time = 32398.499;
        let raw = d.time + 0.025f32 as f64 * 60.0 * rate;
        assert!(raw <= 32400.0, "the unrounded add stays below the dawn test");
        assert_eq!(post_add_time(&d, 0.025), d.time + 2.0 * rate);
        assert!(crosses_dawn(&d, 0.025), "the rounded add crosses 32400");
        let _ = advance_time_with_bosses(
            &mut d,
            0.025,
            &mut UnifiedRandom::new(1),
            false,
            false,
            (6, 1),
            NightBossCtx::default(),
            true,
        );
        assert!(d.day_time, "the body crossed the dawn on the same rounded add");
    }

    /// c2661 — `Main.cs:11282-11318`: `startPumpkinMoon`/`startSnowMoon` set
    /// the flags + HUD unconditionally, while the point/wave reset and the
    /// wave-1 broadcast ride `if (netMode != 1)` — a client leaves both to
    /// the server.
    #[test]
    fn c2661_the_moon_start_resets_and_broadcasts_only_on_the_host() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world.blood_moon = true;
        app.world.total_invasion_points = 210.0;
        app.world.wave_kills = 60.0;
        app.world.wave_number = 15;
        app.invasion_progress = 77;
        start_moon(&mut app, true, &[305], true);
        assert!(app.world.pumpkin_moon && !app.world.snow_moon && !app.world.blood_moon);
        assert_eq!(app.invasion_progress, -1, "the HUD reset is unconditional");
        assert_eq!(
            app.world.total_invasion_points, 210.0,
            "a client keeps the server's points"
        );
        assert_eq!(app.world.wave_kills, 60.0);
        assert_eq!(app.world.wave_number, 15);
        assert!(
            !app.chat
                .messages
                .iter()
                .any(|m| m.text == crate::lang::invasion_wave_text(1, &[305])),
            "a client emits no wave-1 line"
        );
        // Single-player/host control: counters reset and wave 1 broadcasts.
        let mut sp = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        sp.world.total_invasion_points = 210.0;
        sp.world.wave_kills = 60.0;
        sp.world.wave_number = 15;
        start_moon(&mut sp, false, &[338, 342], false);
        assert!(sp.world.snow_moon && !sp.world.pumpkin_moon);
        assert_eq!(sp.world.total_invasion_points, 0.0);
        assert_eq!(sp.world.wave_kills, 0.0);
        assert_eq!(sp.world.wave_number, 1);
        assert!(
            sp.chat.messages.iter().any(|m| {
                m.text == crate::lang::invasion_wave_text(1, &[338, 342])
                    && m.color == crate::chat::COLOR_BOSS_OR_EVENT
            }),
            "the host broadcasts the wave-1 line"
        );
        // c23883 — the public `begin_*` entry points: a client only sends the
        // packet 61 request (-4/-5) and never prints misc[31]/misc[34] or
        // toggles the moon locally (`Player.cs:44407-44415`/`:44474-44482`).
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = std::io::copy(&mut stream, &mut std::io::sink());
            }
        });
        let mut client = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        client.net = crate::app::NetRole::Client(crate::net::Client::connect(&addr).unwrap());
        client.world.blood_moon = true;
        client.world.total_invasion_points = 210.0;
        client.world.wave_kills = 60.0;
        client.world.wave_number = 15;
        client.invasion_progress = 77;
        begin_pumpkin_moon(&mut client);
        assert!(!client.world.pumpkin_moon, "a client starts no local moon");
        assert!(client.world.blood_moon, "a client clears no local blood moon");
        assert_eq!(client.invasion_progress, 77, "a client resets no local HUD");
        assert_eq!(client.world.total_invasion_points, 210.0);
        assert_eq!(client.world.wave_number, 15);
        assert!(
            !client.chat.messages.iter().any(|m| {
                m.text == crate::lang::misc(31)
                    || m.text == crate::lang::invasion_wave_text(1, &[305])
            }),
            "a client prints neither misc[31] nor the wave-1 line"
        );
        begin_snow_moon(&mut client);
        assert!(!client.world.snow_moon, "a client starts no local snow moon");
        assert_eq!(client.world.total_invasion_points, 210.0);
        assert!(
            !client.chat.messages.iter().any(|m| {
                m.text == crate::lang::misc(34)
                    || m.text == crate::lang::invasion_wave_text(1, &[338, 342])
            }),
            "a client prints neither misc[34] nor the Frost wave-1 line"
        );
        // Host/single-player control through the same public entry points.
        let mut host = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        host.world.total_invasion_points = 210.0;
        host.world.wave_kills = 60.0;
        host.world.wave_number = 15;
        begin_pumpkin_moon(&mut host);
        assert!(host.world.pumpkin_moon, "the host starts the Pumpkin Moon");
        assert_eq!(host.world.total_invasion_points, 0.0);
        assert!(
            host.chat.messages.iter().any(|m| {
                m.text == crate::lang::misc(31) && m.color == crate::chat::COLOR_WORLD
            }),
            "the host prints misc[31]"
        );
        let mut sp = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        begin_snow_moon(&mut sp);
        assert!(sp.world.snow_moon, "single-player starts the Frost Moon");
        assert!(
            sp.chat.messages.iter().any(|m| {
                m.text == crate::lang::misc(34) && m.color == crate::chat::COLOR_WORLD
            }),
            "single-player prints misc[34]"
        );
    }

    /// A05-0125 — `Player.cs:44409`/`:44476` use `Main.NewText` (local only)
    /// for the medallion/present path, while the `61` handler
    /// (`MessageBuffer.cs:2841`/`:2851`) does ONE
    /// `BroadcastChatMessage(misc[31]/misc[34])` plus `start*Moon`'s single
    /// wave-1 broadcast. The entry points add the misc row locally
    /// (`new_text`), and netglue's `-4`/`-5` arms fan misc out before
    /// `begin_*` without repeating the wave-1 line.
    #[test]
    fn a05_0125_moon_start_lines_are_not_fanned_out_twice() {
        let clock = include_str!("clock.rs").replace("\r\n", "\n");
        // Scan the production half only: the needles below must not match
        // their own string literals inside this test.
        let clock = &clock[..clock.find("#[cfg(test)]").expect("#[cfg(test)]")];
        assert!(clock.contains(
            "    app.chat.new_text(crate::lang::misc(31), crate::chat::COLOR_WORLD);"
        ));
        assert!(clock.contains(
            "    app.chat.new_text(crate::lang::misc(34), crate::chat::COLOR_WORLD);"
        ));
        assert!(!clock.contains("announce_world(app, &crate::lang::misc(31)"));
        assert!(!clock.contains("announce_world(app, &crate::lang::misc(34)"));
        let netglue = include_str!("../app/netglue.rs").replace("\r\n", "\n");
        for (event, next, misc, begin) in [
            (
                "                    -4 => {",
                "                    -5 => {",
                "LegacyMisc.31",
                "begin_pumpkin_moon(self)",
            ),
            (
                "                    -5 => {",
                "                    -6 => {",
                "LegacyMisc.34",
                "begin_snow_moon(self)",
            ),
        ] {
            let start = netglue.find(event).expect(event);
            let end = netglue[start..].find(next).map(|i| start + i).expect(next);
            let arm = &netglue[start..end];
            let fan = arm.find(misc).expect("misc fan-out");
            let call = arm.find(begin).expect("clock begin call");
            assert!(fan < call, "{event}: the misc broadcast precedes the clock helper");
            assert_eq!(
                arm.matches("broadcast_moon_wave_one(").count(),
                1,
                "{event}: the keyed wave-1 line is broadcast once by the helper"
            );
            assert!(
                !arm.contains("invasion_wave_text"),
                "{event}: the wave-1 line is broadcast once, by start_moon"
            );
        }
    }

    /// A05-0126 — `Main.cs:11252`: the score substitution is the
    /// `NetworkText.cs:37` `float.ToString()` of `NPC.totalInvasionPoints`
    /// (not Rust's `Display`). Under the default en-US culture `687.5` prints
    /// `687.5`, and `1e9` switches to `1E+09` like .NET Core `Single`.
    #[test]
    fn a05_0126_moon_score_uses_net_single_to_string() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        moon_event_score(&mut app, true, false, 687.5);
        moon_event_score(&mut app, false, true, 1e9);
        let texts: Vec<&str> = app.chat.messages.iter().map(|m| m.text.as_str()).collect();
        assert!(
            texts.iter().any(|t| t.contains("687.5")),
            "the Pumpkin Moon score formats 687.5: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.contains("1E+09")),
            "a large Frost Moon score uses the .NET Core scientific form: {texts:?}"
        );
    }
}
