//! The lunar-apocalypse chain (`WorldGen.TriggerLunarApocalypse`,
//! `WorldGen.UpdateLunarApocalypse` and `WorldGen.StartImpendingDoom`,
//! `WorldGen.cs:86626-86760`): the cultist's death raises the four towers,
//! their deaths open the Moon Lord's countdown, and the countdown spawns
//! the boss on the player nearest the world centre.

use crate::app::App;
use crate::npc::{Npc, NpcKind};
use tr_core::{TILE_PX, UnifiedRandom, World};
use crate::world_sim::npcs;

/// `WorldGen.TriggerLunarApocalypse`'s tower list (`WorldGen.cs:86628`) —
/// the four ids drawn without replacement into the four world slots.
const TOWER_ORDER: [NpcKind; 4] = [
    NpcKind::SolarTower,
    NpcKind::VortexTower,
    NpcKind::NebulaTower,
    NpcKind::StardustTower,
];

/// The countdown's constants (`NPC.cs:6035-6037`).
pub const NATURAL_COUNTDOWN: i32 = 3600;
pub const SIGIL_COUNTDOWN: i32 = 720;

/// `WorldGen.TriggerLunarApocalypse` (`WorldGen.cs:86626-86691`): the four
/// towers at `maxTilesX / 5 * (1 + j)` with the `±100` tile jitter, the
/// 30-try LOS-retry loop and the 40-tiles-above-surface fallback; all four
/// `TowerActive*` flags, `LunarApocalypseIsUp` and the four
/// `ShieldStrengthTower*` (to `ShieldStrengthTowerMax`) raise.
///
/// The remix+for-the-worthy / no-surface arm (`:88239-88252`) is modelled:
/// the pair (or `!isThereAWorldSurface`, i.e. `worldSurface <= 50`,
/// `Main.cs:2788`) takes the single y draw — with the `rockLayer` override
/// draw when there is no surface — and checks only the four `PlayerLOS`
/// probes, never `Collision.SolidTiles`. Deviations: the net-sync and the
/// sound are unmodelled.
/// `players` is the `PlayerLOS` roster snapshot
/// `(active, x, y, width, height)` ([`tr_core::tree::player_los`]) the slot
/// test reads (`WorldGen.cs:86665`'s four `PlayerLOS` probes — I9-10).
/// `world`/`npcs` are the trigger's only App touches (the width/flags and
/// the tower pushes) — the split lets the caller bind the `UpdateNPCs`
/// stream beside them (`checkDead` runs under the `UpdateNPCs` swap,
/// `NPC.cs:79393-79396`, `Main.cs:17767-17769`).
pub fn trigger_lunar_apocalypse(
    world: &mut World,
    npcs: &mut Vec<Npc>,
    players: &[(bool, f32, f32, f32, f32)],
    rng: &mut UnifiedRandom,
    chat: &mut crate::chat::ChatMonitor,
) {
    let width = world.width;
    let span = width / 5;
    let shield_max = npcs::tower_shield_max(world);
    // `NPC.NewNPC`'s For-the-Worthy roll (`NPC.cs:81731-81741`):
    // `if (Main.getGoodWorld && Main.rand.Next(3) != 0)` draws once per
    // spawn. `TriggerLunarApocalypse` runs from `NPC.checkDead` under the
    // `UpdateNPCs` swap, so the caller's `rng` is that stream.
    let get_good_world = world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    // The draw-out (`:86630-86634`): `list[Main.rand.Next(list.Count)]`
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
        // `Main.isThereAWorldSurface` (`Main.cs:2788`: `worldSurface > 50`)
        // and the remix+for-the-worthy pair (`:88240`).
        let no_surface = world.world_surface <= 50.0;
        let remix_worthy = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
            && world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        for _attempt in 0..30 {
            // `Main.rand.Next(-100, 101)` (`WorldGen.cs:86643`).
            let jitter = rng.next_range(-100, 101);
            // The C# passes the RAW `num3 + num4` (no clamp) and refuses an
            // out-of-bounds slot through `Collision.SolidTiles`' bounds test.
            let x = center + jitter;
            // `:88240-88252` — the remix+FTW / no-surface arm: one y draw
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
            // `:86663`'s downward scan from the world surface.
            let mut y = world.world_surface as i32;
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
        let (tx, ty) = spot.unwrap_or((center, (world.world_surface as i32 - 40).max(2)));
        let (w, h) = kind.size();
        let mut n = Npc::new(*kind, tx as f32 * TILE_PX - w * 0.5, ty as f32 * TILE_PX - h, 1, 0.0);
        n.hp = n.max_hp;
        npcs.push(n);
        // `NPC.cs:81731-81741` — the `NewNPC` For-the-Worthy variant roll, in
        // the C# order right after this tower's placement draws (`Npc::new`
        // and the push are draw-free). The non-zero substitution arm
        // (`Type 46 -> 614`, `62 -> 66`) has no tower/core member.
        if get_good_world {
            let _ = rng.next_max(3);
        }
    }
    // `:86686-86688`'s flag writes.
    world.tower_active_solar = true;
    world.tower_active_vortex = true;
    world.tower_active_nebula = true;
    world.tower_active_stardust = true;
    world.lunar_apocalypse_is_up = true;
    world.tower_shield_solar = shield_max;
    world.tower_shield_vortex = shield_max;
    world.tower_shield_nebula = shield_max;
    world.tower_shield_stardust = shield_max;
    // `WorldGen.cs:86690` — `MessageLunarApocalypse()` right after the flag
    // writes (I9-8): the "Celestial creatures are invading!" line must not
    // wait for the first tower death.
    message_lunar_apocalypse(world, chat);
}

/// `WorldGen.MessageLunarApocalypse` (`WorldGen.cs:86778-86801`): the
/// inactive-tower count picks the `Lang.misc[43 + num]` line in
/// `ChatColors.BossOrEvent` (175, 75, 255) — 43 "Celestial creatures are
/// invading!", 44 mind-numbing, 45 pain, 46 voices, 47 "The Moon Lord has
/// awoken!".
pub fn message_lunar_apocalypse(world: &World, chat: &mut crate::chat::ChatMonitor) {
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
    crate::chat::broadcast_death_text(
        chat,
        &crate::lang::misc(43 + down),
        crate::chat::COLOR_BOSS_OR_EVENT,
    );
}

/// `WorldGen.UpdateLunarApocalypse` (`WorldGen.cs:86693-86748`): clear the
/// `TowerActive*` flags for the towers that died, and when all four are
/// down (and the boss isn't up) `StartImpendingDoom(3600)`.
pub fn update_lunar_apocalypse(app: &mut App) {
    if !app.world.lunar_apocalypse_is_up {
        return;
    }
    let mut alive = [false; 5];
    for n in app.npcs.iter() {
        if n.hp <= 0 {
            continue;
        }
        // `:86708-86725`'s per-type flags (517 solar / 422 vortex /
        // 507 nebula / 493 stardust). B-6d: the duplicate `NebulaTower`
        // arm left slot 2 (vortex) never set — the vortex flag cleared
        // on the first update after any tower death and the all-four
        // doom check could fire while the Vortex pillar still stood.
        // I9-11: ONLY the core (398) holds the doom flag; the head/hand/
        // free eye do not (WorldGen.cs:86710-86712's single `case 398`).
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
    // `:86728-86743`'s per-flag clears.
    app.world.tower_active_solar = alive[1];
    app.world.tower_active_vortex = alive[2];
    app.world.tower_active_nebula = alive[3];
    app.world.tower_active_stardust = alive[4];
    if !alive[1] && !alive[2] && !alive[3] && !alive[4] && !alive[0] {
        start_impending_doom(app, NATURAL_COUNTDOWN);
    }
}

/// `WorldGen.StartImpendingDoom` (`WorldGen.cs:86750-86761`): the apocalypse
/// ends and the countdown arms; `Lang.misc[52]` ("Impending doom
/// approaches...") broadcasts in `ChatColors.World` (50, 255, 130).
///
/// `WorldGen.GetRidOfCultists` (`WorldGen.cs:86763-86776`): once the
/// countdown arms, the ritual's 437/438/379 cultists are deactivated. The
/// C#'s `active = false` is a silent removal — it fires no `checkDead`, so
/// no death loot, kill credit or death cue — and the port's equivalent is
/// the same-tick pool drop (not `hp = 0`, which enters the death pass).
/// The StartImpendingDoom net packet 103 is unmodelled.
pub fn start_impending_doom(app: &mut App, countdown: i32) {
    app.world.lunar_apocalypse_is_up = false;
    app.world.moon_lord_countdown = countdown;
    app.world.max_moon_lord_countdown = countdown;
    crate::chat::broadcast_death_text(
        &mut app.chat,
        &crate::lang::misc(52),
        crate::chat::COLOR_WORLD,
    );
    // `:86770` — `active = false` for type 437/438/379 only. This must be
    // the silent deactivate, not `hp = 0`: a zeroed `hp` is picked up by the
    // death pass (`npcs.rs`'s `hp <= 0` retain) and runs `spawn_no_cycle`,
    // kill credit, loot and the death cue + pitch draw — none of which the
    // C# fires here. The port's silent `active = false` equivalent is the
    // documented `encourage_despawn(0)` mapping (npc.rs) / the same-tick
    // pool drop (the destroyer-family precedent, `npcs.rs`'s `:49971-49977`
    // retain): compacting the row leaves no death path to run.
    app.npcs.retain(|n| {
        !matches!(
            n.kind,
            NpcKind::CultistTablet | NpcKind::CultistDevote | NpcKind::CultistArcherBlue
        )
    });
}

/// `Main.UpdateTime`'s Moon-Lord block (`Main.cs:64971-64994`): the
/// countdown ticks down and at zero spawns the boss on the player closest
/// to `(maxTilesX / 2, worldSurface / 2) * 16` — the port's single player
/// stands in for `Player.FindClosest`.
pub fn update_moon_lord_countdown(app: &mut App) {
    // S1-G-6: the MoonLordShake filter driver (`Main.cs:64975-64984`) runs
    // BEFORE the decrement, on the pre-decrement value, under `!Main.dedServ`
    // (the port is never a dedicated server). `intensity = clamp(sin((float)
    // countdown / 60f * 0.5f) * 2f, 0f, 1f) * (0.75f - 0.5f * ((float)
    // countdown / (float)max))` — the `Math.Sin` argument is float math and
    // the sine runs in double, cast back (`:64977-64979`). `UseIntensity`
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
    let (px, py) = app.player.as_ref().map(|p| p.center()).unwrap_or((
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
    let (w, h) = NpcKind::MoonLordCore.size();
    let mut core = Npc::new(NpcKind::MoonLordCore, px - w * 0.5, py - 150.0 - h, 1, 0.0);
    core.hp = core.max_hp;
    // S1-D-3: `SpawnOnPlayer` → `NewNPC` leaves `ai[0] = 0`
    // (`NPC.cs:80777`); the C#'s `localAI[3]` latch (`:41163-41168`) arms
    // `-1` on the FIRST AI tick — AFTER the roar's `Next(200)` draw
    // (`:41159`, the gate excludes only -1/2, so the spawn tick draws).
    // The port pre-armed `-1` + the latch, which skipped that draw and
    // desynced the stream from tick one. Both stay unset: the AI's own
    // latch arms the phase in the C#'s order.
    app.npcs.push(core);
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
    // `:80561` — the `NewNPC` case-398 arm broadcasts `Announcement.HasAwoken`
    // over `Enemies.MoonLord` in `ChatColors.BossOrEvent` (this is separate
    // from `SpawnBoss`'s switch, where 398 is silent). The boss must not
    // appear silently.
    let awoken = crate::lang::text_args(
        "Announcement.HasAwoken",
        &[crate::lang::text("Enemies.MoonLord")],
    );
    crate::chat::broadcast_death_text(
        &mut app.chat,
        &awoken,
        crate::chat::COLOR_BOSS_OR_EVENT,
    );
}

/// `NPC.AnyoneNearCultists` (`NPC.cs:80290-80313`): the 2500×1500
/// player-rect test around the cultist — the port reads the
/// `AncientCultist`'s live rect against every active player's
/// (`Main.player[i]`, `:80300-80310`): the host slot plus the peers.
pub fn anyone_near_cultists(app: &App) -> bool {
    // `NPC.FindFirstNPC(437)` (`NPC.cs:80292`) — the **Cultist Tablet**, not
    // the Lunatic Cultist boss (439).
    let Some(c) = app
        .npcs
        .iter()
        .find(|n| n.kind == NpcKind::CultistTablet && n.hp > 0)
    else {
        return false;
    };
    let (ccx, ccy) = c.center();
    // `Utils.CenteredRectangle(Center, (2500, 1500))` (`:80297`) against the
    // player's equally sized `r` re-centred on `player.Center` (`:80298-80306`):
    // two 2500 × 1500 centred rects intersect iff the centres are within
    // 2500 × 1500 — the full extents, not the 1250 × 750 half-extents.
    let near = |px: f32, py: f32| (px - ccx).abs() < 2500.0 && (py - ccy).abs() < 1500.0;
    let host_near = app
        .player
        .as_ref()
        .is_some_and(|p| near(p.x + crate::player::WIDTH * 0.5, p.y + crate::player::HEIGHT * 0.5));
    host_near
        || app.remote_players.values().any(|p| {
            near(
                p.x + crate::player::WIDTH * 0.5,
                p.y + crate::player::HEIGHT * 0.5,
            )
        })
}

/// `WorldGen.cs:86663-86665`'s slot test: the tower's 20-tile vertical and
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
    // `WorldGen.cs:86665` — `!Collision.SolidTiles(x-10, x+10, y-20, y+15)`,
    // the faithful twin of `Collision.cs:3455-3485`: the OOB refusal, the
    // `!inActive()` and the `!tileSolidTop[type]` exclusions included.
    if tr_core::tree::solid_tiles(world, tx - 10, tx + 10, ty - 20, ty + 15) {
        return false;
    }
    // `:86665`'s four `PlayerLOS` refusals.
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
        // `WorldGen.UpdateLunarApocalypse` (`WorldGen.cs:86708-86725`):
        // each of the four tower types sets its OWN flag. The duplicate
        // `NebulaTower` arm left slot 2 (vortex) never set, so a live
        // Vortex pillar read as dead on every update.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.lunar_apocalypse_is_up = true;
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
        // only the Vortex dead, `:86744`'s all-four gate must NOT fire.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.lunar_apocalypse_is_up = true;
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
        // `:86744-86746`: no tower and no Moon Lord part alive →
        // `StartImpendingDoom(3600)`.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.lunar_apocalypse_is_up = true;
        update_lunar_apocalypse(&mut app);
        assert!(!app.world.lunar_apocalypse_is_up);
        assert_eq!(app.world.moon_lord_countdown, NATURAL_COUNTDOWN);
    }

    #[test]
    fn b6d_a_living_moon_lord_part_holds_the_doom() {
        // `:86710-86712`/`:86744`: the core (398) alive keeps `flag` set —
        // the countdown must not re-arm while the boss fight runs.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.lunar_apocalypse_is_up = true;
        app.npcs.push(tower(NpcKind::MoonLordCore));
        update_lunar_apocalypse(&mut app);
        assert!(app.world.lunar_apocalypse_is_up, "the core holds the doom");
    }

    /// I9-11 — only the core (398) sets the "Moon Lord holds the doom"
    /// flag (`WorldGen.cs:86710-86712`); a surviving head/hand/free eye must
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

    /// I9-10 — `WorldGen.cs:86665`'s four `PlayerLOS` probes: a slot that is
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
    /// (`WorldGen.cs:86690`): the four pillars raise, then the 43 line
    /// ("Celestial creatures are invading!") broadcasts in BossOrEvent.
    #[test]
    fn i9_8_the_trigger_broadcasts_the_first_pillar_message() {
        let mut world = World::new("t".into(), 200, 200);
        let mut npcs = Vec::new();
        let mut rng = UnifiedRandom::new(7);
        let mut chat = crate::chat::ChatMonitor::default();
        trigger_lunar_apocalypse(&mut world, &mut npcs, &[], &mut rng, &mut chat);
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
        message_lunar_apocalypse(&app.world, &mut app.chat);
        let last = app.chat.messages.last().expect("a broadcast");
        assert_eq!(last.text, crate::lang::misc(44));
        assert_eq!(last.color, crate::chat::COLOR_BOSS_OR_EVENT);
    }

    /// I9-7 — `StartImpendingDoom` broadcasts `Lang.misc[52]` in
    /// `ChatColors.World` (`WorldGen.cs:86756`), not the invented cold line.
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

    /// a20-s15-2 — `Collision.SolidTiles`' bounds refusal
    /// (`Collision.cs:3470-3485`): a clearance box reaching past the world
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
        trigger_lunar_apocalypse(&mut world, &mut npcs, &[], &mut rng, &mut chat);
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
        trigger_lunar_apocalypse(&mut world, &mut npcs, &[], &mut rng, &mut chat);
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
}
