//! The Old One's Army's wave machinery (`GameContent/Events/DD2Event.cs`) —
//! the wave counter, the per-wave kill budgets, the enemy rosters and the
//! lane spawn rates. The event's state lives on `World` (`dd2_*`); this
//! module ports the pure tables and the driver's tick arithmetic.
//!
//! Scope: `difficulty 1`'s tables verbatim (`Difficulty_1_*`); the tier-2
//! and tier-3 rosters/budgets ride `ReadyForTier2/3` (the downed-mech and
//! downed-golem gates) — their rows land with the difficulty slice.

/// `DD2Event._timeLeftUntilSpawningBegins` — the spawn hold's ticks; its
/// being non-zero is `EnemySpawningIsOnHold` (`:114`).
///
/// `DD2Event.Ongoing` (`DD2Event.cs:68`) is the Old One's Army's live flag:
/// the port carries it on `World::dd2_event_ongoing` (`StartInvasion` sets
/// it, `StopInvasion` clears it) and every consumer — the sentry-summon
/// paths (`TurretShouldPersist` `Projectile.cs:670-690`, the
/// `UpdateMaxTurrets` sweep and the `IsADD2Turret` lifetime hold
/// `:17197-17200`), the wave machinery and the tick — reads the world's live
/// flag directly (S1-P-i26). No constant-false predicate is exposed.

pub const SPAWN_HOLD_WAVE_BREAK: i32 = 1800;
/// `DD2Event.SetEnemySpawningOnHold(300)` at `StartInvasion` (`:289`).
pub const SPAWN_HOLD_START: i32 = 300;

/// `DD2Event.Difficulty_1_GetEnemiesForWave` (`:955-977`) — the wave's
/// roster and lane spawn rate (`LaneSpawnRate`).
pub fn enemies_for_wave(wave: i32) -> (&'static [u16], i32) {
    match wave {
        1 => (&[552], 90),
        2 => (&[552, 555], 60),
        3 => (&[552, 555, 561], 55),
        4 => (&[552, 555, 561, 558], 50),
        5 => (&[552, 555, 561, 558, 564], 40),
        _ => (&[552], 60),
    }
}

/// `DD2Event.Difficulty_1_GetRequiredWaveKills` (`:979-1011`) — the wave's
/// kill budget with the C#'s `ref` writes: wave 5 caps `currentKillCount` at
/// 139 (`:994-999`, unless the Dark Mage is downed), wave 6 is the win
/// sentinel (`:1000-1007`: `waveNumber = 5`, `currentKillCount = 1`).
/// `StartVictoryScene` (`:1003-1006`, `currentlyInCheckProgress`) is the
/// CheckProgress caller's step (`dd2_report_kill`). Only the `-1` wave
/// returns 0 (`:983-984`); wave 0 takes the `default: return 10` arm
/// (`:1008-1009`).
///
/// A05-0091 / `:991-993`: wave 4 clears the dead-goblin spot list
/// (`_deadGoblinSpots.Clear()`); `dead_goblin_spots` is the world's
/// `dd2_dead_goblin_spots`, so every tier-1 `GetInvasionStatus` read at
/// wave 4 wipes it just like C#.
pub fn required_wave_kills(
    wave: &mut i32,
    current_kills: &mut i32,
    dark_mage_t1: bool,
    dead_goblin_spots: &mut Vec<(f32, f32)>,
) -> i32 {
    match *wave {
        -1 => 0,
        1 => 60,
        2 => 80,
        3 => 100,
        4 => {
            // `:992`: `_deadGoblinSpots.Clear(); return 120;`
            dead_goblin_spots.clear();
            120
        }
        5 => {
            if !dark_mage_t1 && *current_kills > 139 {
                *current_kills = 139;
            }
            140
        }
        6 => {
            // `:1001-1002`: the win sentinel's `ref` writes.
            *wave = 5;
            *current_kills = 1;
            1
        }
        _ => 10,
    }
}

/// The wave-5's `currentKillCount > 139` clamp's value.
pub const WAVE_5_KILL_CAP: i32 = 139;

/// `DD2Event.AnnounceGoblinDeath` (`:695-698`): a dead goblin's `Bottom`
/// joins the Dark Mage's `_deadGoblinSpots` list (`World::dd2_dead_goblin_spots`).
pub fn announce_goblin_death(spots: &mut Vec<(f32, f32)>, bottom: (f32, f32)) {
    spots.push(bottom);
}

/// `DD2Event.CanRaiseGoblinsHere` (`:700-715`): three dead-goblin spots
/// within 800 px (`Vector2.DistanceSquared <= 640000f`, `:705`) of `spot`.
pub fn can_raise_goblins_here(spots: &[(f32, f32)], spot: (f32, f32)) -> bool {
    let mut num = 0;
    for &(sx, sy) in spots {
        let dx = sx - spot.0;
        let dy = sy - spot.1;
        if dx * dx + dy * dy <= 640000.0 {
            num += 1;
            if num >= 3 {
                return true;
            }
        }
    }
    false
}

/// `DD2Event.RaiseGoblins`'s spot selection (`:717-730`): the dead-goblin
/// spots within 850 px (`Vector2.DistanceSquared <= 722500f`, `:722`) of
/// `spot` — the mage's centre. The C# clears every selected spot from
/// `_deadGoblinSpots` before the column scan (`:727-730`), even when the
/// scan finds no ground; the caller removes them from the world list.
pub fn take_raiseable_goblin_spots(
    dead_goblin_spots: &[(f32, f32)],
    spot: (f32, f32),
) -> Vec<(f32, f32)> {
    dead_goblin_spots
        .iter()
        .copied()
        .filter(|&(sx, sy)| {
            let dx = sx - spot.0;
            let dy = sy - spot.1;
            dx * dx + dy * dy <= 722500.0
        })
        .collect()
}

/// `DD2Event.GetRequiredWaveKills`'s clamp and the worth rows' latches —
/// `DD2Event._downedDarkMageT1` / `_downedOgreT2` (`:62-64`): the wave
/// bosses' deaths lift their wave's kill cap (`:995`, `:1183`). The
/// invasion's start clears them (`:269-270`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DownedLatches {
    pub dark_mage_t1: bool,
    pub ogre_t2: bool,
}

/// `(uint)(slainMonsterID - 551) <= 14u || (uint)(slainMonsterID - 568) <= 10u`
/// (`:1119`, T2 `:1212`, T3 `:1521`): the two Old One's Army id ranges the
/// worth rows score.
fn in_worth_band(slain_id: u16) -> bool {
    (551..=565).contains(&slain_id) || (568..=578).contains(&slain_id)
}

/// `DD2Event.GetMonsterPointsWorth` (`:547-555`) — the kill's worth in a
/// classic world (`!Main.expertMode`, `:1125-1128`). The expert-aware entry
/// point is [`monster_points_worth_expert`].
pub fn monster_points_worth(
    tier: i32,
    wave: i32,
    wave_kills: f32,
    slain_id: u16,
    latches: &mut DownedLatches,
) -> i32 {
    monster_points_worth_expert(tier, wave, wave_kills, slain_id, latches, false)
}

/// `DD2Event.GetMonsterPointsWorth` (`:547-555`) — the kill's worth: the
/// tier bodies at `:1108-1132` (T1), `:1201-1225` (T2), `:1511-1530` (T3).
///
/// `expert` is `Main.expertMode` — `matches!(game_mode, 1 | 2)`, Expert or
/// Master: the band's `!expertMode ? 1 : 2` scores 2 in an expert world. The
/// bosses' exact-equality rows (`waveKills == 138` T1 `:1121`, `== 218` T2
/// `:1214`) sit inside the band and keep scoring 1, so an expert run cannot
/// overshoot its budget; T3 has no such row (`:1521-1528`).
pub fn monster_points_worth_expert(
    tier: i32,
    wave: i32,
    wave_kills: f32,
    slain_id: u16,
    latches: &mut DownedLatches,
    expert: bool,
) -> i32 {
    match tier {
        3 => {
            // `:1513-1520`: wave 7 scores Betsy (551) alone.
            if wave == 7 {
                return i32::from(slain_id == 551);
            }
            if in_worth_band(slain_id) {
                if !expert {
                    return 1;
                }
                return 2;
            }
            0
        }
        2 => {
            // `:1203-1211`: wave 7's 219+ gate waits for the Ogres.
            if wave == 7 && wave_kills >= 219.0 {
                if slain_id == 576 || slain_id == 577 {
                    latches.ogre_t2 = true;
                    return 1;
                }
                return 0;
            }
            if in_worth_band(slain_id) {
                // `:1214-1217`: the 218 row caps an expert run's overshoot.
                if wave == 7 && wave_kills == 218.0 {
                    return 1;
                }
                if !expert {
                    return 1;
                }
                return 2;
            }
            0
        }
        _ => {
            // `:1110-1118`: wave 5's 139+ gate waits for the Dark Mages.
            if wave == 5 && wave_kills >= 139.0 {
                if slain_id == 564 || slain_id == 565 {
                    latches.dark_mage_t1 = true;
                    return 1;
                }
                return 0;
            }
            if in_worth_band(slain_id) {
                // `:1121-1124`: the 138 row caps an expert run's overshoot.
                if wave == 5 && wave_kills == 138.0 {
                    return 1;
                }
                if !expert {
                    return 1;
                }
                return 2;
            }
            0
        }
    }
}

/// The result of a wave completion in [`check_progress`] — C#'s
/// `CheckProgress` (`:363-480`): after `NPC.waveNumber++` (`:380`) the second
/// `GetInvasionStatus(..., currentlyInCheckProgress: true)` (`:382`) reads
/// the started wave and kill count, rewriting them on the win-sentinel arm
/// (`:1001-1006`: wave 6 → 5, kills 1) and calling `StartVictoryScene`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgressStarted {
    /// The started wave the second `GetInvasionStatus` returns (the sentinel
    /// rewrites 6 → 5 for tier 1).
    pub wave: i32,
    /// The second `GetInvasionStatus`'s `currentKillCount` (1 on the sentinel).
    pub current_kills: i32,
    /// `currentlyInCheckProgress` hit the win sentinel: the caller runs
    /// `StartVictoryScene` (`:1003-1006`, `:383` `WonThisRun`).
    pub start_victory_scene: bool,
}

/// `NPC.waveKills` / `totalInvasionPoints`' advance (`:363-480`) — the
/// wave's check runs while the event is on, no wave break is active and
/// nothing is decided yet (tier-1 `Difficulty_1_GetRequiredWaveKills`;
/// the live driver `dd2_report_kill` in `world_sim/npcs.rs` carries the
/// tier dispatch). Returns the started wave / kill count of the second
/// `GetInvasionStatus` (`:382`) when a wave completed on this kill — the
/// win sentinel rewrites them to 5 / 1 with `start_victory_scene` set
/// (`:1000-1007`). The live counter writes ride the caller: the driver
/// accumulates `NPC.totalInvasionPoints += num` (`:373`) and the second
/// status runs against the `waveNumber++` wave (`:380`).
pub fn check_progress(
    ongoing: bool,
    lost: bool,
    won: bool,
    spawn_hold: i32,
    wave: i32,
    wave_kills: f32,
    points: f32,
    worth: f32,
    dark_mage_t1: bool,
) -> Option<ProgressStarted> {
    if !ongoing || lost || won || spawn_hold != 0 {
        return None;
    }
    // `GetInvasionStatus` (`:369`, `:518-535`) reads `(int)NPC.waveKills`
    // BEFORE `CheckProgress` adds the worth (`:370-374`), so the wave-5 cap
    // clamps the PRE-kill count (`:995-998`).
    let mut current_kills = wave_kills as i32;
    let mut current_wave = wave;
    // A05-0091: `GetInvasionStatus`'s tier-1 wave-4
    // `_deadGoblinSpots.Clear()` (`:991-993`) is a world write; this pure
    // helper models the wave/kill arithmetic only (the live driver
    // `dd2_report_kill` owns `World::dd2_dead_goblin_spots`).
    let mut no_spots = Vec::new();
    let required = required_wave_kills(
        &mut current_wave,
        &mut current_kills,
        dark_mage_t1,
        &mut no_spots,
    );
    if wave_kills + worth >= required as f32 && required != 0 {
        // `NPC.totalInvasionPoints += num` (`:373`) is the driver's write
        // (`dd2_report_kill`): this helper owns neither live counter.
        let _ = points;
        // `:379-382`: `NPC.waveKills = 0f; NPC.waveNumber++;` then the
        // second `GetInvasionStatus(..., currentlyInCheckProgress: true)`.
        let completed_wave = wave;
        let mut started_wave = completed_wave + 1;
        let mut started_kills = 0;
        let _ =
            required_wave_kills(&mut started_wave, &mut started_kills, dark_mage_t1, &mut no_spots);
        // `:383-396`: the sentinel arm rewrote `currentWave` (6 → 5) and
        // latched `WonThisRun` via `StartVictoryScene`; the wave-complete
        // report is skipped and the rewritten pair is what the caller sees.
        let start_victory_scene = started_wave != completed_wave + 1;
        Some(ProgressStarted {
            wave: started_wave,
            current_kills: started_kills,
            start_victory_scene,
        })
    } else {
        None
    }
}

/// `DD2Event.FindArenaHitbox` (`DD2Event.cs:754-797`): the Old One's Army
/// arena rectangle — the bounding box of the active Eternia Crystal (548) /
/// lane portal (549) NPCs (`NPC.TopLeft` / `NPC.BottomRight`), widened by
/// `new Vector2(16f, 16f) * 50f` (`:789-791`) on every side. `boxes` yields
/// each candidate's `(x, y, width, height)` top-left position + box size;
/// the caller filters to the live 548/549 kinds (`NPC.active` = `hp > 0`).
///
/// The C# caches the rect behind a 60-call cooldown
/// (`_arenaHitboxingCooldown`, `:756-761`); the port recomputes it per call:
/// the two gate NPCs are stationary, so the cached and fresh rects agree
/// outside the spawn tick. An empty roster returns the zero rect, which
/// contains nothing (C#'s `float.MaxValue` corner is an empty rect too).
pub fn find_arena_hitbox(
    boxes: impl Iterator<Item = (f32, f32, f32, f32)>,
) -> (i32, i32, i32, i32) {
    let mut top_left = (f32::MAX, f32::MAX);
    let mut bottom_right = (0.0f32, 0.0f32);
    let mut any = false;
    for (x, y, w, h) in boxes {
        any = true;
        if top_left.0 > x {
            top_left.0 = x;
        }
        if top_left.1 > y {
            top_left.1 = y;
        }
        if bottom_right.0 < x + w {
            bottom_right.0 = x + w;
        }
        if bottom_right.1 < y + h {
            bottom_right.1 = y + h;
        }
    }
    if !any {
        return (0, 0, 0, 0);
    }
    let pad = 16.0 * 50.0; // `new Vector2(16f, 16f) * 50f` `:789`
    let left = top_left.0 - pad;
    let top = top_left.1 - pad;
    let right = bottom_right.0 + pad;
    let bottom = bottom_right.1 + pad;
    // `ArenaHitbox.X/Y = (int)vector.X/Y; Width/Height = (int)vector4.X/Y`
    // (`:792-796`): the `(int)` casts truncate toward zero.
    (
        left as i32,
        top as i32,
        (right - left) as i32,
        (bottom - top) as i32,
    )
}

/// `DD2Event.ShouldBlockBuilding` (`DD2Event.cs:799-802`):
/// `ArenaHitbox.Contains(worldPosition.ToPoint())` — the `(int)` truncation
/// of the position, then XNA `Rectangle.Contains` (left/top inclusive,
/// right/bottom exclusive).
pub fn should_block_building(hitbox: (i32, i32, i32, i32), world_position: (f32, f32)) -> bool {
    let (x, y, w, h) = hitbox;
    let (px, py) = (world_position.0 as i32, world_position.1 as i32);
    px >= x && px < x.saturating_add(w) && py >= y && py < y.saturating_add(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wave_budgets_climb() {
        // `Difficulty_1_GetRequiredWaveKills` (`:979-1011`) — the tiers
        // 60/80/100/120/140 with the wave-6 win sentinel.
        let mut kills = 0;
        let mut spots = Vec::new();
        for (wave, budget) in [(1, 60), (2, 80), (3, 100), (4, 120), (5, 140)] {
            let mut w = wave;
            assert_eq!(
                required_wave_kills(&mut w, &mut kills, false, &mut spots),
                budget
            );
        }
        let mut kills = 139;
        let mut w = 5;
        assert_eq!(
            required_wave_kills(&mut w, &mut kills, false, &mut spots),
            140
        );
        assert_eq!(kills, WAVE_5_KILL_CAP);
        // `:1000-1007`: wave 6 is the win sentinel — the `ref` writes
        // `waveNumber = 5`, `currentKillCount = 1`, budget 1.
        let (mut w, mut kills) = (6, 42);
        assert_eq!(
            required_wave_kills(&mut w, &mut kills, false, &mut spots),
            1
        );
        assert_eq!((w, kills), (5, 1), "the sentinel's ref rewrites");
    }

    #[test]
    fn a05_0091_wave4_status_clears_dead_goblin_spots() {
        // A05-0091 / `DD2Event.cs:991-993`: the tier-1 wave-4
        // `GetRequiredWaveKills` arm runs `_deadGoblinSpots.Clear()` before
        // returning 120; every other wave leaves the list alone.
        let mut spots = vec![(100.0, 200.0), (300.0, 400.0)];
        let (mut w, mut kills) = (4, 0);
        assert_eq!(
            required_wave_kills(&mut w, &mut kills, false, &mut spots),
            120
        );
        assert!(spots.is_empty(), "wave-4 status read clears the spot list");
        for wave in [1, 2, 3, 5, 6, 0, -1] {
            let mut spots = vec![(100.0, 200.0)];
            let mut w = wave;
            let mut kills = 0;
            let _ = required_wave_kills(&mut w, &mut kills, false, &mut spots);
            assert_eq!(
                spots,
                vec![(100.0, 200.0)],
                "wave {wave} keeps the dead-goblin spots"
            );
        }
    }

    #[test]
    fn the_wave_rosters_grow() {
        // `Difficulty_1_GetEnemiesForWave` (`:955-977`): the roster grows
        // with each wave, the lane spawn rate tightens.
        assert_eq!(enemies_for_wave(1), (&[552][..], 90));
        assert_eq!(enemies_for_wave(2), (&[552, 555][..], 60));
        assert_eq!(enemies_for_wave(3), (&[552, 555, 561][..], 55));
        assert_eq!(enemies_for_wave(4), (&[552, 555, 561, 558][..], 50));
        assert_eq!(enemies_for_wave(5), (&[552, 555, 561, 558, 564][..], 40));
        assert_eq!(enemies_for_wave(6), (&[552][..], 60));
    }

    #[test]
    fn the_kill_progress_advances_the_wave() {
        // `CheckProgress` (`:363-480`): the kills that pass the wave's
        // budget advance it; the hold/lost/won gates refuse.
        let started = check_progress(true, false, false, 0, 1, 59.0, 59.0, 1.0, false);
        assert_eq!(
            started,
            Some(ProgressStarted {
                wave: 2,
                current_kills: 0,
                start_victory_scene: false,
            }),
            "wave 1 completes and wave 2 starts"
        );
        assert!(check_progress(true, false, false, 0, 1, 59.0, 59.0, 0.5, false).is_none());
        // The spawn hold's refusal.
        assert!(check_progress(true, false, false, 100, 1, 59.0, 59.0, 1.0, false).is_none());
        // The lost/won refusals.
        assert!(check_progress(true, true, false, 0, 1, 59.0, 59.0, 1.0, false).is_none());
        assert!(check_progress(true, false, true, 0, 1, 59.0, 59.0, 1.0, false).is_none());
        // Not ongoing.
        assert!(check_progress(false, false, false, 0, 1, 59.0, 59.0, 1.0, false).is_none());
        // `:1000-1006`: completing wave 5 enters the wave-6 win sentinel —
        // the second `GetInvasionStatus` rewrites the started wave to 5 and
        // the kill count to 1 and fires `StartVictoryScene`.
        let sentinel = check_progress(true, false, false, 0, 5, 139.0, 139.0, 1.0, false);
        assert_eq!(
            sentinel,
            Some(ProgressStarted {
                wave: 5,
                current_kills: 1,
                start_victory_scene: true,
            }),
            "the wave-5 completion enters the wave-6 win sentinel"
        );
    }

    #[test]
    fn the_dead_goblin_spots_gate_and_consume_at_the_c_sharp_radii() {
        // `AnnounceGoblinDeath` / `CanRaiseGoblinsHere` / `RaiseGoblins`
        // (`DD2Event.cs:695-752`).
        let mut spots = Vec::new();
        announce_goblin_death(&mut spots, (100.0, 100.0));
        announce_goblin_death(&mut spots, (300.0, 100.0));
        assert!(
            !can_raise_goblins_here(&spots, (150.0, 150.0)),
            "two spots < 3"
        );
        announce_goblin_death(&mut spots, (100.0, 300.0));
        assert!(can_raise_goblins_here(&spots, (150.0, 150.0)));
        // The 850-px `RaiseGoblins` filter (`722500f`) takes every spot
        // within it; the C# removes every selected spot from the list
        // (`:727-730`). The helper is the pure filter (the Dark Mage's
        // `update_dark_mage` only sees `&World`), and the caller applies
        // the removal (`dd2_consumed_goblin_spots` → the world list).
        let taken = take_raiseable_goblin_spots(&spots, (150.0, 150.0));
        assert_eq!(taken.len(), 3);
        spots.retain(|s| !taken.contains(s));
        assert!(spots.is_empty(), "the consumed spots leave the list");
        // 850 px exactly (`722500f`) is inside; 850.5 px is outside.
        let mut edge = vec![(100.0, 100.0), (100.0, 950.5)];
        let taken = take_raiseable_goblin_spots(&edge, (100.0, 100.0));
        assert_eq!(taken, vec![(100.0, 100.0)]);
        edge.retain(|s| !taken.contains(s));
        assert_eq!(edge, vec![(100.0, 950.5)], "the out-of-range spot stays");
    }

    #[test]
    fn the_arena_hitbox_wraps_the_gate_npcs_with_a_50_tile_pad() {
        // `FindArenaHitbox` (`DD2Event.cs:754-797`): a 548 crystal at
        // (1000, 600) 44x40 and a 549 portal at (1200, 620) 30x60 →
        // top-left (1000, 600), bottom-right (1230, 680), pad 800 on every
        // side → X 200, Y -200, W 1830, H 1680.
        let hitbox = find_arena_hitbox(
            [(1000.0, 600.0, 44.0, 40.0), (1200.0, 620.0, 30.0, 60.0)].into_iter(),
        );
        assert_eq!(hitbox, (200, -200, 1830, 1680));
        // `ShouldBlockBuilding` (`:799-802`): point truncation + the
        // left/top-inclusive, right/bottom-exclusive Rectangle.Contains.
        assert!(should_block_building(hitbox, (1000.0, 600.0)));
        assert!(should_block_building(hitbox, (200.0, 0.0)), "left edge is inside");
        assert!(!should_block_building(hitbox, (199.0, 0.0)));
        assert!(
            !should_block_building(hitbox, (2030.0, 0.0)),
            "the right edge is outside"
        );
        // An empty roster blocks no cell.
        assert!(!should_block_building(
            find_arena_hitbox(std::iter::empty()),
            (0.0, 0.0)
        ));
    }
}

/// `DD2Event.Difficulty_2_GetEnemiesForWave` (`DD2Event.cs:1134-1162`) —
/// the tier-2 rosters (`ReadyForTier2`'s hardmode mech boss gate).
pub fn enemies_for_wave_t2(wave: i32) -> (&'static [u16], i32) {
    match wave {
        1 => (&[553, 562], 90),
        2 => (&[553, 562, 572], 70),
        3 => (&[553, 556, 562, 559, 572], 60),
        4 => (&[553, 559, 570, 572, 562], 55),
        5 => (&[553, 556, 559, 572, 574, 570], 50),
        6 => (&[553, 556, 562, 559, 568, 570, 572, 574], 45),
        7 => (&[553, 556, 572, 559, 568, 574, 570, 576], 42),
        _ => (&[553], 60),
    }
}

/// `DD2Event.Difficulty_3_GetEnemiesForWave` (`DD2Event.cs:1439-1468`) —
/// the tier-3 rosters (`ReadyForTier3`'s hardmode golem gate).
pub fn enemies_for_wave_t3(wave: i32) -> (&'static [u16], i32) {
    match wave {
        1 => (&[554, 557, 563], 85),
        2 => (&[554, 557, 563, 573, 578], 75),
        3 => (&[554, 563, 560, 573, 571], 60),
        4 => (&[554, 560, 571, 573, 563, 575, 565], 60),
        5 => (&[554, 557, 573, 575, 571, 569, 577], 55),
        6 => (&[554, 557, 563, 578, 569, 571, 577, 565], 60),
        7 => (&[554, 557, 563, 569, 571, 551], 90),
        _ => (&[554], 60),
    }
}

/// `DD2Event.Difficulty_2_GetRequiredWaveKills` (`:1164-1199`) — the
/// tier-2 budgets: 60/80/100/120/140/180/220 (the wave-7's 219 cap unless
/// the Ogre is downed, `:1183-1186`), the wave-8 win sentinel (`:1188-1195`:
/// `waveNumber = 7`, `currentKillCount = 1`). The `-1` wave is the only 0
/// (`:1168-1169`); wave 0 is the `default` 10.
pub fn required_wave_kills_t2(wave: &mut i32, current_kills: &mut i32, ogre_t2: bool) -> i32 {
    match *wave {
        -1 => 0,
        1 => 60,
        2 => 80,
        3 => 100,
        4 => 120,
        5 => 140,
        6 => 180,
        7 => {
            if !ogre_t2 && *current_kills > 219 {
                *current_kills = 219;
            }
            220
        }
        8 => {
            // `:1189-1190`: the win sentinel's `ref` writes.
            *wave = 7;
            *current_kills = 1;
            1
        }
        _ => 10,
    }
}

/// `DD2Event.Difficulty_3_GetRequiredWaveKills` (`:1470-1509`) — the
/// tier-3 budgets: 60/80/100/120/140/180 then the wave-7 Betsy HP bucket
/// (`100 - ceil(life/max*100)`, `:1495`), the wave-8 win sentinel
/// (`:1498-1505`: `waveNumber = 7`, `currentKillCount = 1`). `betsy` is the
/// Betsy's live life ratio (`NPC.FindFirstNPC(551)`, `:1490-1493`):
/// `None` — no Betsy on the field — takes the C#'s `return 1` arm. The
/// `-1` wave is the only 0 (`:1474-1475`); wave 0 is the `default` 10.
pub fn required_wave_kills_t3(wave: &mut i32, current_kills: &mut i32, betsy: Option<f32>) -> i32 {
    match *wave {
        -1 => 0,
        1 => 60,
        2 => 80,
        3 => 100,
        4 => 120,
        5 => 140,
        6 => 180,
        7 => {
            let Some(ratio) = betsy else {
                // `NPC.FindFirstNPC(551) == -1` → the wave's budget is 1.
                return 1;
            };
            // `:1495`: `100 - (int)Math.Ceiling(ratio * 100f)` — the
            // percentage is ROUNDED UP first, then the subtraction (a 40.7 %
            // Betsy reads 59, never 60).
            *current_kills = 100 - (ratio * 100.0).ceil() as i32;
            100
        }
        8 => {
            // `:1499-1500`: the win sentinel's `ref` writes.
            *wave = 7;
            *current_kills = 1;
            1
        }
        _ => 10,
    }
}

/// `DD2Event.FindProperDifficulty` (`:350-361`): the tier from the
/// `ReadyForTier2/3` gates (hardmode mech any / golem downed).
pub fn find_tier(hard_mode: bool, downed_mech_any: bool, downed_golem: bool) -> i32 {
    if hard_mode && downed_golem {
        3
    } else if hard_mode && downed_mech_any {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tier_tests {
    use super::*;

    #[test]
    fn the_tier2_rosters_and_budgets_climb() {
        // `Difficulty_2_*` (`:1134-1199`): the rosters grow, the budgets
        // climb 60→220 with the wave-7 cap.
        assert_eq!(enemies_for_wave_t2(1), (&[553, 562][..], 90));
        assert_eq!(enemies_for_wave_t2(7).0.len(), 8);
        let mut kills = 260;
        let mut w = 1;
        assert_eq!(required_wave_kills_t2(&mut w, &mut kills, false), 60);
        // The wave-7 cap reads the over-219 count down.
        let mut w = 7;
        assert_eq!(required_wave_kills_t2(&mut w, &mut kills, false), 220);
        assert_eq!(kills, 219);
        // `:1188-1195`: wave 8 is the win sentinel — wave 7, kills 1.
        let (mut w, mut kills) = (8, 5);
        assert_eq!(required_wave_kills_t2(&mut w, &mut kills, false), 1);
        assert_eq!((w, kills), (7, 1), "the sentinel's ref rewrites");
    }

    #[test]
    fn the_tier3_rosters_peak_at_betsy() {
        // `Difficulty_3_*` (`:1439-1509`): the last wave rosters Betsy
        // (551) and the budget's the HP ratio.
        assert_eq!(enemies_for_wave_t3(7).0.last(), Some(&551));
        let mut kills = 0;
        let mut w = 6;
        assert_eq!(required_wave_kills_t3(&mut w, &mut kills, Some(0.4)), 180);
        let mut kills = 0;
        let mut w = 7;
        assert_eq!(required_wave_kills_t3(&mut w, &mut kills, Some(0.4)), 100);
        assert_eq!(kills, 60, "Betsy's HP bucket");
        // `NPC.FindFirstNPC(551) == -1` → the wave's budget is 1
        // (`:1490-1493`).
        let mut kills = 0;
        let mut w = 7;
        assert_eq!(required_wave_kills_t3(&mut w, &mut kills, None), 1);
        // `:1498-1505`: wave 8 is the win sentinel — wave 7, kills 1.
        let (mut w, mut kills) = (8, 5);
        assert_eq!(required_wave_kills_t3(&mut w, &mut kills, None), 1);
        assert_eq!((w, kills), (7, 1), "the sentinel's ref rewrites");
    }

    #[test]
    fn the_tier_gates_pick_the_difficulty() {
        // `FindProperDifficulty` (`:350-361`): hardmode alone → tier 1,
        // the mech boss → 2, the golem → 3.
        assert_eq!(find_tier(false, true, true), 1);
        assert_eq!(find_tier(true, false, false), 1);
        assert_eq!(find_tier(true, true, false), 2);
        assert_eq!(find_tier(true, true, true), 3);
    }

    #[test]
    fn lane_spawn_draws_interleave_the_new_npc_spawn_sites() {
        // c25595/c25597 — `NPC.NewNPC`'s For-the-Worthy `Main.rand.Next(3)`
        // (`NPC.cs:81731`) fires AT the spawn site, between the branch rolls:
        // D1 wave 5 spawns the Dark Mage 564 before the chain's `Next(10)`
        // (`DD2Event.cs:1080-1084`); D3 wave 6 spawns the first chain's body
        // before the second chain's `Next(7)` (`:1694-1710`).
        let empty = |_t: u16| 0i32;
        let log = std::cell::RefCell::new(Vec::<&'static str>::new());
        let pick = lane_spawn_roll_d1_with_spawn(
            5,
            &empty,
            31,
            60,
            false,
            || {
                log.borrow_mut().push("roll");
                0.01
            },
            |id| {
                log.borrow_mut().push(if id == 564 { "spawn564" } else { "spawn-other" })
            },
            1,
        );
        assert_eq!((pick.first, pick.second), (Some(564), Some(558)));
        assert_eq!(
            &log.borrow()[..],
            &["spawn564", "roll", "spawn-other"][..],
            "the 564 NewNPC draw sits between the boss gate and the chain roll"
        );
        let log3 = std::cell::RefCell::new(Vec::<&'static str>::new());
        let pick = lane_spawn_roll_d3_with_spawn(
            6,
            &empty,
            || {
                log3.borrow_mut().push("roll");
                0.01
            },
            |id| {
                log3.borrow_mut().push(if id == 577 { "spawn577" } else { "spawn-other" })
            },
            1,
        );
        assert_eq!((pick.first, pick.second), (Some(577), Some(578)));
        assert_eq!(
            &log3.borrow()[..3],
            &["roll", "spawn577", "roll"][..],
            "the first chain's NewNPC draw precedes the second chain's roll"
        );
    }
}
/// `DD2Event.LaneSpawnRate` (`:1813`, 60) — the gate's spawn interval in
/// frames; the per-wave rates come from `enemies_for_wave`'s second
/// element.
pub const LANE_SPAWN_RATE: i32 = 60;

/// `SpawnMonsterFromGate`'s pick. The C# hands out up to two bodies from a
/// single pass — the `num7`/`num8` (D2) or `num8`/`num9` (D3) pair, where the
/// trailing squire branch spawns the second body alongside the first
/// (`DD2Event.cs:1311-1312`, `:1355-1356`, `:1688-1689`) — and up to THREE
/// in D3 wave 6, whose two independent `if` chains (`:1692-1707`,
/// `:1708-1727`) each spawn, the second chain's squire arm adding its
/// always-spawned `num9` beside the rolled `num8` (B-6e).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaneSpawn {
    /// The first body — `num7`/`num8`; `None` when the pass picks nothing.
    pub first: Option<u16>,
    /// The second body — `num8`/`num9`, when the branch spawns a pair.
    pub second: Option<u16>,
    /// The third body — only D3 wave 6's second-chain squire arm fills it
    /// (the always-spawned `num9` 554, `DD2Event.cs:1726`); `None` elsewhere.
    pub third: Option<u16>,
}

impl LaneSpawn {
    /// A pass that spawns a single body.
    pub fn one(kind: u16) -> Self {
        LaneSpawn {
            first: Some(kind),
            second: None,
            third: None,
        }
    }

    /// A pass that spawns nothing (the C#'s untouched `Main.maxNPCs`).
    pub fn none() -> Self {
        LaneSpawn {
            first: None,
            second: None,
            third: None,
        }
    }

    /// The squire pair (`DD2Event.cs:1309-1313`): the rolled second body
    /// (the bomber 556/557) spawns FIRST when it hits (`num7`), the squire
    /// (553/554) always spawns SECOND (`num8`) — the C# text order is
    /// `if (Next(N) == 0) num7 = 556; num8 = 553;`.
    pub fn pair(squire: u16, second: Option<u16>) -> Self {
        LaneSpawn {
            first: second,
            second: Some(squire),
            third: None,
        }
    }
}

/// `DD2Event.Difficulty_1_SpawnMonsterFromGate` (`DD2Event.cs:1013-1106`)
/// — the wave's spawn pick: the per-wave `switch (waveNumber)` with its
/// concurrent-live caps and the `Main.rand.Next(N)` rolls.
///
/// `count(type)` stands for `NPC.CountNPCS(type)`, `kill`/`required` for
/// `GetInvasionStatus`'s pair, `rng01` for `Main.rand.NextDouble` as f64
/// (A03-0115: the port's rolls read `< 1/N` where the C# reads
/// `Next(N) == 0`; in f64 the two are identical). The
/// `ActivePlayersCount` loop (`:1032-1037`) scales the caps by 1.3 per
/// extra active player (`active_players` = 1 + remote peers).
pub fn lane_spawn_roll_d1(
    wave: i32,
    count: &dyn Fn(u16) -> i32,
    kill: i32,
    required: i32,
    left_gate: bool,
    rng01: impl Fn() -> f64,
    active_players: i32,
) -> LaneSpawn {
    lane_spawn_roll_d1_with_spawn(
        wave,
        count,
        kill,
        required,
        left_gate,
        rng01,
        |_| {},
        active_players,
    )
}

/// [`lane_spawn_roll_d1`] with a per-`NPC.NewNPC` callback: C# `NewNPC`
/// spends its For-the-Worthy `Main.rand.Next(3)` (`NPC.cs:81731-81741`)
/// INLINE at each spawn site, interleaved with the branch rolls. `spawn(id)`
/// fires exactly where the C# calls `NPC.NewNPC(..., id)` (c25595/c25597).
pub fn lane_spawn_roll_d1_with_spawn(
    wave: i32,
    count: &dyn Fn(u16) -> i32,
    kill: i32,
    required: i32,
    left_gate: bool,
    rng01: impl Fn() -> f64,
    spawn: impl Fn(u16),
    active_players: i32,
) -> LaneSpawn {
    let mut goblin_cap = 50;
    let mut jav_cap = if wave > 4 {
        12
    } else if wave > 3 {
        8
    } else {
        6
    };
    let mut wyv_cap = if wave > 4 { 8 } else { 6 };
    // `DD2Event.cs:1032-1037`: `(int)((double)num * 1.3)` per extra player.
    for _ in 1..active_players {
        goblin_cap = (goblin_cap as f64 * 1.3) as i32;
        jav_cap = (jav_cap as f64 * 1.3) as i32;
        wyv_cap = (wyv_cap as f64 * 1.3) as i32;
    }
    let alive_goblins = count(552) + count(555);
    match wave {
        1 => {
            if alive_goblins < goblin_cap {
                spawn(552);
                LaneSpawn::one(552)
            } else {
                LaneSpawn::none()
            }
        }
        2 => {
            // `:1047-1052`: the goblin cap gates the branch, and only the
            // survivor's `Next(7)` consumes a roll.
            if alive_goblins < goblin_cap {
                let id = if rng01() * 7.0 >= 1.0 { 552 } else { 555 };
                spawn(id);
                LaneSpawn::one(id)
            } else {
                LaneSpawn::none()
            }
        }
        3 => {
            if rng01() * 6.0 < 1.0 && count(561) < jav_cap {
                spawn(561);
                LaneSpawn::one(561)
            } else if alive_goblins < goblin_cap {
                let id = if rng01() * 5.0 >= 1.0 { 552 } else { 555 };
                spawn(id);
                LaneSpawn::one(id)
            } else {
                LaneSpawn::none()
            }
        }
        4 => {
            if rng01() * 12.0 < 1.0 && count(558) < wyv_cap {
                spawn(558);
                LaneSpawn::one(558)
            } else if rng01() * 5.0 < 1.0 && count(561) < jav_cap {
                spawn(561);
                LaneSpawn::one(561)
            } else if alive_goblins < goblin_cap {
                let id = if rng01() * 5.0 >= 1.0 { 552 } else { 555 };
                spawn(id);
                LaneSpawn::one(id)
            } else {
                LaneSpawn::none()
            }
        }
        5 => {
            let boss = if (!left_gate || rng01() * 2.0 < 1.0)
                && kill > (required as f32 * 0.5) as i32
                && count(564) == 0
            {
                // `DD2Event.cs:1080-1083`: the Dark Mage's `NewNPC` runs
                // BEFORE the chain's `Next(10)/Next(4)` rolls (c25595/c25597).
                spawn(564);
                Some(564)
            } else {
                None
            };
            let chain = if rng01() * 10.0 < 1.0 && count(558) < wyv_cap {
                spawn(558);
                Some(558)
            } else if rng01() * 4.0 < 1.0 && count(561) < jav_cap {
                spawn(561);
                Some(561)
            } else if alive_goblins < goblin_cap {
                let id = if rng01() * 4.0 >= 1.0 { 552 } else { 555 };
                spawn(id);
                Some(id)
            } else {
                None
            };
            // `:1080-1095`: the Dark Mage's `if` is its own statement and
            // its `NewNPC` RUNS; the chain after it re-assigns `num4` (the
            // net-sync handle) but spawns its body TOO — both NPCs spawn.
            // B-6d: the old `chain.or(boss)` dropped the mage whenever the
            // chain fired.
            LaneSpawn {
                first: boss,
                second: chain,
                third: None,
            }
        }
        _ => {
            spawn(552);
            LaneSpawn::one(552)
        }
    }
}

/// `DD2Event.Difficulty_2_SpawnMonsterFromGate` (`DD2Event.cs:1227-1437`).
///
/// `num`/`num2`…`num6` (`:1231-1260`) are the squire, tier-3, archer,
/// wither, flyer and ogre caps; the tier-2 mystic (`571`) reads `num6`.
/// The `ActivePlayersCount` loop (`:1261-1267`) scales `num`/`num2` by 1.3
/// and recomputes `num5`/`num6` from the already-scaled `num` (vanilla
/// quirk: the wave-derived flyer/ogre bases are overwritten).
pub fn lane_spawn_roll_d2(
    wave: i32,
    count: &dyn Fn(u16) -> i32,
    kill: i32,
    required: i32,
    left_gate: bool,
    rng01: impl Fn() -> f64,
    active_players: i32,
) -> LaneSpawn {
    lane_spawn_roll_d2_with_spawn(
        wave,
        count,
        kill,
        required,
        left_gate,
        rng01,
        |_| {},
        active_players,
    )
}

/// [`lane_spawn_roll_d2`] with the inline per-`NPC.NewNPC` callback
/// (c25595/c25597 — see [`lane_spawn_roll_d1_with_spawn`]).
pub fn lane_spawn_roll_d2_with_spawn(
    wave: i32,
    count: &dyn Fn(u16) -> i32,
    kill: i32,
    required: i32,
    left_gate: bool,
    rng01: impl Fn() -> f64,
    spawn: impl Fn(u16),
    active_players: i32,
) -> LaneSpawn {
    let mut cap_squire = 50;
    let mut cap_t3 = if wave > 5 {
        12
    } else if wave > 3 {
        10
    } else if wave > 1 {
        8
    } else {
        5
    };
    let cap_archer = if wave > 4 { 7 } else { 5 };
    let cap_wither = 2;
    let mut cap_flyer = if wave > 3 { 12 } else { 8 };
    let mut cap_ogre = if wave > 5 { 5 } else { 3 };
    // `DD2Event.cs:1261-1267`: num/num2 scale, num5/num6 derive from num.
    for _ in 1..active_players {
        cap_squire = (cap_squire as f64 * 1.3) as i32;
        cap_t3 = (cap_t3 as f64 * 1.3) as i32;
        cap_flyer = (cap_squire as f64 * 1.3) as i32;
        cap_ogre = (cap_squire as f64 * 1.35) as i32;
    }
    match wave {
        1 => {
            if rng01() * 20.0 < 1.0 && count(562) < cap_t3 {
                spawn(562);
                LaneSpawn::one(562)
            } else if count(553) < cap_squire {
                spawn(553);
                LaneSpawn::one(553)
            } else {
                LaneSpawn::none()
            }
        }
        2 => {
            if rng01() * 3.0 < 1.0 && count(572) < cap_flyer {
                spawn(572);
                LaneSpawn::one(572)
            } else if rng01() * 8.0 < 1.0 && count(562) < cap_t3 {
                spawn(562);
                LaneSpawn::one(562)
            } else if count(553) < cap_squire {
                spawn(553);
                LaneSpawn::one(553)
            } else {
                LaneSpawn::none()
            }
        }
        3 => {
            if rng01() * 7.0 < 1.0 && count(572) < cap_flyer {
                spawn(572);
                LaneSpawn::one(572)
            } else if rng01() * 10.0 < 1.0 && count(559) < cap_archer {
                spawn(559);
                LaneSpawn::one(559)
            } else if rng01() * 8.0 < 1.0 && count(562) < cap_t3 {
                spawn(562);
                LaneSpawn::one(562)
            } else if count(553) + count(556) < cap_squire {
                // `:1309-1316`: `Next(4) == 0` drops the 556 beside the 553.
                let second = roll_second(&rng01, 4.0, 556);
                if let Some(id) = second {
                    spawn(id);
                }
                spawn(553);
                LaneSpawn::pair(553, second)
            } else {
                LaneSpawn::none()
            }
        }
        4 => {
            if rng01() * 10.0 < 1.0 && count(570) < cap_ogre {
                spawn(570);
                LaneSpawn::one(570)
            } else if rng01() * 12.0 < 1.0 && count(559) < cap_archer {
                spawn(559);
                LaneSpawn::one(559)
            } else if rng01() * 6.0 < 1.0 && count(562) < cap_t3 {
                spawn(562);
                LaneSpawn::one(562)
            } else if rng01() * 3.0 < 1.0 && count(572) < cap_flyer {
                spawn(572);
                LaneSpawn::one(572)
            } else if count(553) < cap_squire {
                spawn(553);
                LaneSpawn::one(553)
            } else {
                LaneSpawn::none()
            }
        }
        5 => {
            if rng01() * 7.0 < 1.0 && count(570) < cap_ogre {
                spawn(570);
                LaneSpawn::one(570)
            } else if rng01() * 10.0 < 1.0 && count(559) < cap_archer {
                spawn(559);
                LaneSpawn::one(559)
            } else if rng01() * 4.0 < 1.0 && count(572) + count(574) < cap_flyer {
                // `:1349-1351`: `Next(2) != 0` picks the hound's 574.
                let id = if rng01() * 2.0 >= 1.0 { 574 } else { 572 };
                spawn(id);
                LaneSpawn::one(id)
            } else if count(553) + count(556) < cap_squire {
                // `:1353-1360`: `Next(3) == 0` drops the 556 beside the 553.
                let second = roll_second(&rng01, 3.0, 556);
                if let Some(id) = second {
                    spawn(id);
                }
                spawn(553);
                LaneSpawn::pair(553, second)
            } else {
                LaneSpawn::none()
            }
        }
        6 => {
            if rng01() * 7.0 < 1.0 && count(570) < cap_ogre {
                spawn(570);
                LaneSpawn::one(570)
            } else if rng01() * 17.0 < 1.0 && count(568) < cap_wither {
                spawn(568);
                LaneSpawn::one(568)
            } else if rng01() * 5.0 < 1.0 && count(572) + count(574) < cap_flyer {
                // `:1371-1373`: `Next(2) == 0` picks the hound's 574.
                let id = if rng01() * 2.0 < 1.0 { 574 } else { 572 };
                spawn(id);
                LaneSpawn::one(id)
            } else if rng01() * 9.0 < 1.0 && count(559) < cap_archer {
                spawn(559);
                LaneSpawn::one(559)
            } else if rng01() * 3.0 < 1.0 && count(562) < cap_t3 {
                spawn(562);
                LaneSpawn::one(562)
            } else if count(553) + count(556) < cap_squire {
                // `:1383-1389`: `Next(3) != 0` drops the 556 beside the 553.
                let second = roll_second_not(&rng01, 3.0, 556);
                if let Some(id) = second {
                    spawn(id);
                }
                spawn(553);
                LaneSpawn::pair(553, second)
            } else {
                LaneSpawn::none()
            }
        }
        7 => {
            // `:1394-1398`: the Ogre rides the chain's head, not a separate
            // `if` — its `!leftGate || Next(2) == 0` and the 10% kill gate.
            if (!left_gate || rng01() * 2.0 < 1.0)
                && kill > (required as f32 * 0.1) as i32
                && count(576) == 0
            {
                spawn(576);
                LaneSpawn::one(576)
            } else if rng01() * 7.0 < 1.0 && count(570) < cap_ogre {
                spawn(570);
                LaneSpawn::one(570)
            } else if rng01() * 17.0 < 1.0 && count(568) < cap_wither {
                spawn(568);
                LaneSpawn::one(568)
            } else if rng01() * 7.0 < 1.0 && count(572) + count(574) < cap_flyer {
                // `:1407-1409`: `Next(3) == 0` picks the hound's 574.
                let id = if rng01() * 3.0 < 1.0 { 574 } else { 572 };
                spawn(id);
                LaneSpawn::one(id)
            } else if rng01() * 11.0 < 1.0 && count(559) < cap_archer {
                spawn(559);
                LaneSpawn::one(559)
            } else if count(553) + count(556) < cap_squire {
                // `:1415-1421`: `Next(2) == 0` drops the 556 beside the 553.
                let second = roll_second(&rng01, 2.0, 556);
                if let Some(id) = second {
                    spawn(id);
                }
                spawn(553);
                LaneSpawn::pair(553, second)
            } else {
                LaneSpawn::none()
            }
        }
        _ => {
            spawn(553);
            LaneSpawn::one(553)
        }
    }
}

/// `DD2Event.Difficulty_3_SpawnMonsterFromGate` (`DD2Event.cs:1532-1765`).
///
/// `num`/`num2`…`num7` (`:1536-1570`) are the squire, tier-3, archer, drake,
/// mystic, tier-2 mystic and kobold-glider caps.
/// The `ActivePlayersCount` loop (`:1571-1578`) scales `num`/`num2`/`num7`
/// by 1.3 and recomputes `num5`/`num6` from the already-scaled `num`
/// (vanilla quirk: the wave-derived mystic bases are overwritten).
pub fn lane_spawn_roll_d3(
    wave: i32,
    count: &dyn Fn(u16) -> i32,
    rng01: impl Fn() -> f64,
    active_players: i32,
) -> LaneSpawn {
    lane_spawn_roll_d3_with_spawn(wave, count, rng01, |_| {}, active_players)
}

/// [`lane_spawn_roll_d3`] with the inline per-`NPC.NewNPC` callback
/// (c25595/c25597 — see [`lane_spawn_roll_d1_with_spawn`]).
pub fn lane_spawn_roll_d3_with_spawn(
    wave: i32,
    count: &dyn Fn(u16) -> i32,
    rng01: impl Fn() -> f64,
    spawn: impl Fn(u16),
    active_players: i32,
) -> LaneSpawn {
    let mut cap_squire = 60;
    let mut cap_t3 = if wave > 5 {
        15
    } else if wave > 3 {
        12
    } else if wave > 1 {
        9
    } else {
        7
    };
    let cap_archer = if wave > 4 { 10 } else { 7 };
    let cap_drake = if wave > 5 { 3 } else { 2 };
    let mut cap_mystic = if wave > 3 { 18 } else { 12 };
    let mut cap_mystic_t2 = if wave > 5 { 6 } else { 4 };
    let mut cap_bomb = 4;
    // `DD2Event.cs:1571-1578`: num/num2/num7 scale, num5/num6 derive from num.
    for _ in 1..active_players {
        cap_squire = (cap_squire as f64 * 1.3) as i32;
        cap_t3 = (cap_t3 as f64 * 1.3) as i32;
        cap_mystic = (cap_squire as f64 * 1.3) as i32;
        cap_mystic_t2 = (cap_squire as f64 * 1.35) as i32;
        cap_bomb = (cap_bomb as f64 * 1.3) as i32;
    }
    match wave {
        1 => {
            if rng01() * 18.0 < 1.0 && count(563) < cap_t3 {
                spawn(563);
                LaneSpawn::one(563)
            } else if count(554) < cap_squire {
                // `:1588-1595`: `Next(7) == 0` drops the 557 beside the 554.
                let second = roll_second(&rng01, 7.0, 557);
                if let Some(id) = second {
                    spawn(id);
                }
                spawn(554);
                LaneSpawn::pair(554, second)
            } else {
                LaneSpawn::none()
            }
        }
        2 => {
            if rng01() * 3.0 < 1.0 && count(578) < cap_bomb {
                spawn(578);
                LaneSpawn::one(578)
            } else if rng01() * 7.0 < 1.0 && count(563) < cap_t3 {
                spawn(563);
                LaneSpawn::one(563)
            } else if rng01() * 3.0 < 1.0 && count(573) < cap_mystic {
                spawn(573);
                LaneSpawn::one(573)
            } else if count(554) < cap_squire {
                // `:1610-1617`: `Next(4) == 0` drops the 557 beside the 554.
                let second = roll_second(&rng01, 4.0, 557);
                if let Some(id) = second {
                    spawn(id);
                }
                spawn(554);
                LaneSpawn::pair(554, second)
            } else {
                LaneSpawn::none()
            }
        }
        3 => {
            if rng01() * 13.0 < 1.0 && count(571) < cap_mystic_t2 {
                spawn(571);
                LaneSpawn::one(571)
            } else if rng01() * 7.0 < 1.0 && count(573) < cap_mystic {
                spawn(573);
                LaneSpawn::one(573)
            } else if rng01() * 10.0 < 1.0 && count(560) < cap_archer {
                spawn(560);
                LaneSpawn::one(560)
            } else if rng01() * 8.0 < 1.0 && count(563) < cap_t3 {
                spawn(563);
                LaneSpawn::one(563)
            } else if count(554) + count(557) < cap_squire {
                // `:1636-1639`: `NPC.CountNPCS(554) + NPC.CountNPCS(557) < num`.
                spawn(554);
                LaneSpawn::one(554)
            } else {
                LaneSpawn::none()
            }
        }
        4 => {
            if rng01() * 24.0 < 1.0 && count(565) == 0 {
                spawn(565);
                LaneSpawn::one(565)
            } else if rng01() * 12.0 < 1.0 && count(571) < cap_mystic_t2 {
                spawn(571);
                LaneSpawn::one(571)
            } else if rng01() * 15.0 < 1.0 && count(560) < cap_archer {
                spawn(560);
                LaneSpawn::one(560)
            } else if rng01() * 7.0 < 1.0 && count(563) < cap_t3 {
                spawn(563);
                LaneSpawn::one(563)
            } else if rng01() * 5.0 < 1.0 && count(573) + count(575) < cap_mystic {
                // `:1658-1661`: `Next(3) == 0` picks the frost mage's 575.
                let id = if rng01() * 3.0 < 1.0 { 575 } else { 573 };
                spawn(id);
                LaneSpawn::one(id)
            } else if count(554) < cap_squire {
                spawn(554);
                LaneSpawn::one(554)
            } else {
                LaneSpawn::none()
            }
        }
        5 => {
            if rng01() * 20.0 < 1.0 && count(577) == 0 {
                spawn(577);
                LaneSpawn::one(577)
            } else if rng01() * 17.0 < 1.0 && count(569) < cap_drake {
                spawn(569);
                LaneSpawn::one(569)
            } else if rng01() * 8.0 < 1.0 && count(571) < cap_mystic_t2 {
                spawn(571);
                LaneSpawn::one(571)
            } else if rng01() * 7.0 < 1.0 && count(573) + count(575) < cap_mystic {
                // `:1680-1683`: `Next(4) == 0` picks the frost mage's 575.
                let id = if rng01() * 4.0 < 1.0 { 575 } else { 573 };
                spawn(id);
                LaneSpawn::one(id)
            } else if count(554) + count(557) < cap_squire {
                // `:1684-1691`: `Next(3) == 0` drops the 557 beside the 554.
                let second = roll_second(&rng01, 3.0, 557);
                if let Some(id) = second {
                    spawn(id);
                }
                spawn(554);
                LaneSpawn::pair(554, second)
            } else {
                LaneSpawn::none()
            }
        }
        6 => {
            // `:1693-1730`: TWO INDEPENDENT `if` chains — the first
            // (`:1694-1709`, the bosses/drake) runs its `NewNPC`, then the
            // second (`:1710-1729`) runs its OWN; re-assigning `num8` is
            // only the net-sync handle (`:1757-1764`), it does not un-spawn
            // the first chain's body. B-6e: the old `second.first.or(first)`
            // dropped the first chain's body whenever the second fired.
            let first = if rng01() * 20.0 < 1.0 && count(577) == 0 {
                Some(577)
            } else if rng01() * 20.0 < 1.0 && count(565) == 0 {
                Some(565)
            } else if rng01() * 12.0 < 1.0 && count(571) < cap_mystic_t2 {
                Some(571)
            } else if rng01() * 25.0 < 1.0 && count(569) < cap_drake {
                Some(569)
            } else {
                None
            };
            // `DD2Event.cs:1696-1709`: the first chain's `NewNPC` (its
            // For-the-Worthy `Next(3)`, `NPC.cs:81731`) runs BEFORE the
            // second chain's `Next(7)/Next(7)/Next(5)` rolls (c25597).
            if let Some(id) = first {
                spawn(id);
            }
            // The second chain: its single-body arms fill `first` (the
            // `num8` slot); its squire arm rolls the 557 into `num8` and
            // ALWAYS spawns the 554 into `num9` (`:1722-1729`) — carried in
            // `third` so the final pick keeps all three bodies in order.
            let second = if rng01() * 7.0 < 1.0 && count(578) < cap_bomb {
                spawn(578);
                LaneSpawn::one(578)
            } else if rng01() * 7.0 < 1.0 && count(573) + count(575) < cap_mystic {
                // `:1714`: `Next(3) == 0` picks the frost mage's 575.
                let id = if rng01() * 3.0 < 1.0 { 575 } else { 573 };
                spawn(id);
                LaneSpawn::one(id)
            } else if rng01() * 5.0 < 1.0 && count(563) < cap_t3 {
                spawn(563);
                LaneSpawn::one(563)
            } else if count(554) + count(557) < cap_squire {
                // `:1722-1729`: the `Next(3)` 557 spawns FIRST when it hits,
                // then the 554 squire spawns unconditionally (`num9`).
                let rolled = roll_second(&rng01, 3.0, 557);
                if let Some(id) = rolled {
                    spawn(id);
                }
                spawn(554);
                LaneSpawn {
                    first: rolled,
                    second: None,
                    third: Some(554),
                }
            } else {
                LaneSpawn::none()
            };
            LaneSpawn {
                first,
                second: second.first,
                third: second.third,
            }
        }
        7 => {
            if rng01() * 20.0 < 1.0 && count(571) < cap_mystic_t2 {
                spawn(571);
                LaneSpawn::one(571)
            } else if rng01() * 17.0 < 1.0 && count(569) < cap_drake {
                spawn(569);
                LaneSpawn::one(569)
            } else if rng01() * 10.0 < 1.0 && count(563) < cap_t3 {
                spawn(563);
                LaneSpawn::one(563)
            } else if count(554) + count(557) < cap_squire {
                // `:1744-1751`: `Next(5) == 0` drops the 557 beside the 554.
                let second = roll_second(&rng01, 5.0, 557);
                if let Some(id) = second {
                    spawn(id);
                }
                spawn(554);
                LaneSpawn::pair(554, second)
            } else {
                LaneSpawn::none()
            }
        }
        _ => {
            spawn(554);
            LaneSpawn::one(554)
        }
    }
}

/// `num9`'s `if (Main.rand.Next(N) == 0)` companion body: the roll the C#'s
/// squire pair spends before it always spawns the squire. A03-0115: the
/// closure yields `NextDouble()` as f64 so `< 1.0` matches C#'s
/// `(int)(Sample() * N) == 0`.
fn roll_second(rng01: &impl Fn() -> f64, n: f64, kind: u16) -> Option<u16> {
    if rng01() * n < 1.0 {
        Some(kind)
    } else {
        None
    }
}

/// The `!= 0` sibling of [`roll_second`]: the tier-2 wave-6 pair's roll
/// (`:1383`, `if (Main.rand.Next(3) != 0)`) drops the bomber 556 on the
/// two-in-three branch instead of the one-in-three.
fn roll_second_not(rng01: &impl Fn() -> f64, n: f64, kind: u16) -> Option<u16> {
    if rng01() * n >= 1.0 {
        Some(kind)
    } else {
        None
    }
}

/// `DD2Event.ReportLoss`'s `SetEnemySpawningOnHold(30)` (`DD2Event.cs:515`)
/// — the loss's short spawn hold; its expiry broadcasts the loss message
/// (`UpdateTime`, `:220-237`).
pub const SPAWN_HOLD_LOSS: i32 = 30;

/// `DD2Event.INFO_FAILURE_INVASION_COLOR` (`DD2Event.cs:46`) —
/// `new Color(255, 0, 0)`: the loss broadcast's red.
pub const INFO_FAILURE_INVASION_COLOR: [u8; 3] = [255, 0, 0];

/// `DD2Event.INFO_START_INVASION_COLOR` (`DD2Event.cs:44`) —
/// `ChatColors.World` = `new Color(50, 255, 130)` (`ChatColors.cs:9`):
/// the win broadcast's green (`WinInvasionInternal`, `:342`).
pub const INFO_START_INVASION_COLOR: [u8; 3] = [50, 255, 130];

/// `DD2Event.INFO_NEW_WAVE_COLOR` (`DD2Event.cs:42`) —
/// `new Color(175, 55, 255)`: the wave-complete broadcast's violet
/// (`CheckProgress`, `:404`).
pub const INFO_NEW_WAVE_COLOR: [u8; 3] = [175, 55, 255];

/// `DD2Event.DropMedals`'s item id (`DD2Event.cs:811`) — the Defender
/// Medal (3817), one `numberOfMedals` stack per live Eternia Crystal.
pub const MEDAL_ITEM: u16 = 3817;

/// `DD2Event.ClearAllDD2EnergyCrystalsInChests`'s item id (`:683`) — the
/// Elder Crystal (3822) the wipe turns to air in the open chests.
pub const ENERGY_CRYSTAL_ITEM: u16 = 3822;

/// `NPCID.Sets.BelongsToInvasionOldOnesArmy` (`NPCID.cs:4773`) — the 30
/// ids `ClearAllDD2HostilesInGame` wipes (`DD2Event.cs:652-665`): the
/// crystal (548) and the portals (549) plus the contiguous 551-578 monster
/// band. The bartender (550) is NOT in the set.
pub fn belongs_to_ooa(id: u16) -> bool {
    id == 548 || id == 549 || (551..=578).contains(&id)
}

/// `ProjectileID.Sets.IsADD2Turret` (`ProjectileID.cs:395`) — the 12
/// sentry projectile ids `ClearAllTowersInGame` kills (`DD2Event.cs:641-650`).
pub fn is_dd2_turret(id: u16) -> bool {
    matches!(
        id,
        663 | 665 | 667 | 677 | 678 | 679 | 688 | 689 | 690 | 691 | 692 | 693
    )
}

/// `DD2Event.ReportLoss` (`DD2Event.cs:508-516`) — the crystal's loss
/// scene entry (`NPC.cs:41333`): `LostThisRun = true` and the 30-tick
/// spawn hold. The `_damageTracker.Stop(won: false)` half (`:510-512`)
/// is unported (the port carries no damage tracker — ANALYSIS).
pub fn report_loss(lost: &mut bool, spawn_hold: &mut i32) {
    *lost = true;
    *spawn_hold = SPAWN_HOLD_LOSS;
}

/// `NPC.checkDead`'s crystal intercept (`NPC.cs:79043-79051`):
/// `type == 548 && ai[1] != 1` — the crystal's death does NOT kill it; it
/// flips into the loss scene (`ai[1] = 1`, `ai[0] = 0`, `life = lifeMax`,
/// `dontTakeDamageFromHostiles = true`) and `checkDead` returns. Once the
/// scene runs (`ai[1] == 1`) the guard no longer fires — the 600-tick end
/// (`NPC.cs:41407-41420`) kills it for real.
pub fn crystal_death_starts_loss_scene(ai1: f32) -> bool {
    ai1 != 1.0
}

/// `DD2Event.StopInvasion(win: false)` (`DD2Event.cs:294-313`) — the loss
/// form: only an ongoing event stops; `waveKills = 0` and `waveNumber = 0`
/// clear here (`:307-308`). `NPC.totalInvasionPoints = 0f` (`:306`) is the
/// caller's write beside this call: the world owns the field and both call
/// sites zero it (`world_sim/npcs.rs` `update_dd2_event` / the scene-end
/// stop — c2817 / a11-055), as does `WipeEntities` (`:309`). Returns whether
/// the stop happened (the caller runs the wipe). The `win` arm
/// (`WinInvasionInternal`, `:315-343` — the downed-tier flags + medals)
/// is the victory slice's scope.
pub fn stop_invasion_loss(ongoing: &mut bool, wave: &mut i32, wave_kills: &mut f32) -> bool {
    if !*ongoing {
        return false;
    }
    *ongoing = false;
    *wave_kills = 0.0;
    *wave = 0;
    true
}

#[cfg(test)]
mod worth_tests {
    use super::*;

    #[test]
    fn the_worth_band_is_the_two_family_ranges() {
        // `(uint)(id - 551) <= 14u || (uint)(id - 568) <= 10u` (`:1117`) —
        // 551-565 and 568-578; the skeletons (566/567) sit between them.
        for id in [551, 565, 568, 578] {
            assert!(in_worth_band(id), "{id}");
        }
        for id in [0, 550, 566, 567, 579, 650] {
            assert!(!in_worth_band(id), "{id}");
        }
    }

    #[test]
    fn tier1_scores_the_band_and_latches_the_dark_mage() {
        // `Difficulty_1_GetMonsterPointsWorth` (`:1106-1130`).
        let mut latches = DownedLatches::default();
        assert_eq!(monster_points_worth(1, 1, 0.0, 552, &mut latches), 1);
        assert_eq!(
            monster_points_worth(1, 1, 0.0, 566, &mut latches),
            0,
            "the skeletons are out of band"
        );
        assert_eq!(
            monster_points_worth(1, 4, 200.0, 552, &mut latches),
            1,
            "only wave 5 reads the count"
        );
        assert_eq!(monster_points_worth(1, 5, 137.0, 552, &mut latches), 1);
        assert_eq!(
            monster_points_worth(1, 5, 138.0, 552, &mut latches),
            1,
            "the 138 special case refuses the overshoot"
        );
        assert_eq!(
            monster_points_worth(1, 5, 139.0, 552, &mut latches),
            0,
            "the wave waits for the Dark Mage"
        );
        assert!(!latches.dark_mage_t1);
        assert_eq!(monster_points_worth(1, 5, 139.0, 558, &mut latches), 0);
        assert_eq!(monster_points_worth(1, 5, 139.0, 564, &mut latches), 1);
        assert!(latches.dark_mage_t1, "the Dark Mage's death latches");
        // 565 is the tier-3 Dark Mage; it latches too (`:1110`).
        let mut latches = DownedLatches::default();
        assert_eq!(monster_points_worth(1, 5, 139.0, 565, &mut latches), 1);
        assert!(latches.dark_mage_t1);
    }

    #[test]
    fn tier2_scores_the_band_and_latches_the_ogre() {
        // `Difficulty_2_GetMonsterPointsWorth` (`:1199-1223`).
        let mut latches = DownedLatches::default();
        assert_eq!(monster_points_worth(2, 7, 218.0, 553, &mut latches), 1);
        assert_eq!(
            monster_points_worth(2, 7, 219.0, 553, &mut latches),
            0,
            "the wave waits for the Ogre"
        );
        assert!(!latches.ogre_t2 && !latches.dark_mage_t1);
        assert_eq!(monster_points_worth(2, 7, 219.0, 576, &mut latches), 1);
        assert!(latches.ogre_t2, "the Ogre's death latches");
        let mut latches = DownedLatches::default();
        assert_eq!(monster_points_worth(2, 7, 219.0, 577, &mut latches), 1);
        assert!(latches.ogre_t2);
    }

    #[test]
    fn tier3_pins_the_seventh_wave_to_betsy() {
        // `Difficulty_3_GetMonsterPointsWorth` (`:1509-1528`): at wave 7 only
        // Betsy (551) scores; earlier waves read the shared band.
        let mut latches = DownedLatches::default();
        assert_eq!(monster_points_worth(3, 7, 0.0, 551, &mut latches), 1);
        assert_eq!(monster_points_worth(3, 7, 0.0, 552, &mut latches), 0);
        assert_eq!(monster_points_worth(3, 6, 219.0, 552, &mut latches), 1);
        assert_eq!(monster_points_worth(3, 6, 0.0, 566, &mut latches), 0);
        assert!(
            !latches.ogre_t2 && !latches.dark_mage_t1,
            "tier 3 latches nothing"
        );
    }

    #[test]
    fn expert_bands_score_two_but_the_boss_rows_score_one() {
        // `:1123-1127` / `:1216-1220` / `:1521-1525`: the band scores 2 in an
        // expert world. The exact-equality rows (`:1119`, `:1212`) sit inside
        // the band and keep scoring 1; tier 3 has no such row.
        let mut latches = DownedLatches::default();
        assert_eq!(monster_points_worth_expert(1, 4, 0.0, 552, &mut latches, true), 2);
        assert_eq!(
            monster_points_worth_expert(1, 5, 138.0, 552, &mut latches, true),
            1,
            "the T1 138 row caps the expert overshoot"
        );
        assert_eq!(
            monster_points_worth_expert(1, 4, 0.0, 566, &mut latches, true),
            0,
            "the skeletons stay out of band"
        );
        assert_eq!(
            monster_points_worth_expert(2, 7, 218.0, 553, &mut latches, true),
            1,
            "the T2 218 row caps the expert overshoot"
        );
        assert_eq!(monster_points_worth_expert(2, 7, 217.0, 553, &mut latches, true), 2);
        assert_eq!(
            monster_points_worth_expert(3, 6, 218.0, 552, &mut latches, true),
            2,
            "tier 3 has no exact-equality row"
        );
        // The classic path stays 1 on every band row.
        assert_eq!(monster_points_worth_expert(1, 4, 0.0, 552, &mut latches, false), 1);
    }

    #[test]
    fn the_boss_latches_lift_the_caps() {
        // `:993` / `:1181`: the wave-5/-7 clamps read the latches.
        let mut spots = Vec::new();
        let mut kills = 200;
        let mut w = 5;
        assert_eq!(
            required_wave_kills(&mut w, &mut kills, false, &mut spots),
            140
        );
        assert_eq!(kills, 139);
        let mut kills = 200;
        let mut w = 5;
        assert_eq!(
            required_wave_kills(&mut w, &mut kills, true, &mut spots),
            140
        );
        assert_eq!(kills, 200, "the latch lifts the cap");
        let mut kills = 260;
        let mut w = 7;
        assert_eq!(required_wave_kills_t2(&mut w, &mut kills, false), 220);
        assert_eq!(kills, 219);
        let mut kills = 260;
        let mut w = 7;
        assert_eq!(required_wave_kills_t2(&mut w, &mut kills, true), 220);
        assert_eq!(kills, 260);
    }
}

#[cfg(test)]
mod loss_tests {
    use super::*;

    #[test]
    fn report_loss_latches_and_holds_the_spawns_30() {
        // `ReportLoss` (`DD2Event.cs:508-516`): LostThisRun = true,
        // SetEnemySpawningOnHold(30).
        let (mut lost, mut hold) = (false, 1800);
        report_loss(&mut lost, &mut hold);
        assert!(lost);
        assert_eq!(hold, SPAWN_HOLD_LOSS);
        assert_eq!(hold, 30);
    }

    #[test]
    fn the_crystal_death_flips_into_the_loss_scene_once() {
        // `NPC.checkDead`'s intercept (`NPC.cs:79043-79051`): ai[1] != 1
        // → the loss scene; ai[1] == 1 (the scene already running) → the
        // real death passes.
        assert!(crystal_death_starts_loss_scene(0.0));
        assert!(crystal_death_starts_loss_scene(2.0));
        assert!(!crystal_death_starts_loss_scene(1.0));
    }

    #[test]
    fn the_loss_stop_clears_the_counters_only_while_ongoing() {
        // `StopInvasion(win: false)` (`DD2Event.cs:294-313`): the
        // `waveKills`/`waveNumber` half (`:307-308`) is owned here;
        // `totalInvasionPoints = 0` (`:306`) is the caller's write at both
        // call sites (c2972 — moving it into this helper needs the
        // `world_sim/npcs.rs` call-site edit, cross-file).
        let (mut ongoing, mut wave, mut kills) = (true, 3, 45.0);
        assert!(stop_invasion_loss(&mut ongoing, &mut wave, &mut kills));
        assert!(!ongoing);
        assert_eq!(wave, 0);
        assert_eq!(kills, 0.0);
        // The second call refuses — `if (DD2Event.Ongoing)` (`:295`).
        let (mut wave, mut kills) = (7, 12.0);
        assert!(!stop_invasion_loss(&mut ongoing, &mut wave, &mut kills));
        assert_eq!(wave, 7, "a stopped event's counters stay");
        assert_eq!(kills, 12.0);
    }

    #[test]
    fn the_wipe_sets_match_the_vanilla_factories() {
        // `NPCID.Sets.BelongsToInvasionOldOnesArmy` (`NPCID.cs:4773`):
        // 548/549 + 551-578 — the bartender 550 is out.
        for id in [548, 549, 551, 564, 566, 567, 578] {
            assert!(belongs_to_ooa(id), "{id}");
        }
        for id in [0, 547, 550, 579, 650] {
            assert!(!belongs_to_ooa(id), "{id}");
        }
        // `ProjectileID.Sets.IsADD2Turret` (`ProjectileID.cs:395`).
        for id in [663, 665, 667, 677, 678, 679, 688, 689, 690, 691, 692, 693] {
            assert!(is_dd2_turret(id), "{id}");
        }
        for id in [662, 664, 666, 668, 672, 676, 680, 687, 694, 713] {
            assert!(!is_dd2_turret(id), "{id}");
        }
        // `ClearAllDD2EnergyCrystalsInChests`'s item (`:683`).
        assert_eq!(ENERGY_CRYSTAL_ITEM, 3822);
        // `INFO_FAILURE_INVASION_COLOR` (`:46`) — pure red.
        assert_eq!(INFO_FAILURE_INVASION_COLOR, [255, 0, 0]);
    }

    #[test]
    fn the_lost_flag_refuses_the_kill_progress() {
        // `CheckProgress`'s gate (`DD2Event.cs:365`): LostThisRun refuses
        // the whole kill — no worth, no wave advance during the loss scene.
        assert!(check_progress(true, true, false, 0, 1, 59.0, 59.0, 1.0, false).is_none());
    }
}

#[cfg(test)]
mod lane_d3_tests {
    use super::*;

    /// `DD2Event.Difficulty_3_SpawnMonsterFromGate` case 3
    /// (`DD2Event.cs:1636-1639`): the squire arm's cap is
    /// `NPC.CountNPCS(554) + NPC.CountNPCS(557) < num` (num = 60, `:1536`) —
    /// the live bombers (557) count against the squires' cap. All four roll
    /// gates miss at `rng01 = 0.9` (`Next(13)`/`Next(7)`/`Next(10)`/`Next(8)`).
    #[test]
    fn d3_wave3_squire_arm_counts_both_554_and_557() {
        let miss = || 0.9f64;
        // 59 squires, no bombers: under the cap, the squire spawns.
        let only_squire = |t: u16| if t == 554 { 59 } else { 0 };
        assert_eq!(
            lane_spawn_roll_d3(3, &only_squire, miss, 1),
            LaneSpawn::one(554)
        );
        // 59 squires + 1 bomber = 60: the arm is capped.
        let capped = |t: u16| match t {
            554 => 59,
            557 => 1,
            _ => 0,
        };
        assert_eq!(
            lane_spawn_roll_d3(3, &capped, miss, 1),
            LaneSpawn::none(),
            "the live 557 counts against the 60 cap"
        );
        // 60 bombers with no squires: still capped.
        let bombers = |t: u16| if t == 557 { 60 } else { 0 };
        assert_eq!(
            lane_spawn_roll_d3(3, &bombers, miss, 1),
            LaneSpawn::none(),
            "the bomber count alone fills the cap"
        );
    }

    /// `Main.CurrentFrameFlags.ActivePlayersCount` scaling
    /// (`DD2Event.cs:1032-1037`, `:1261-1267`, `:1571-1578`): each extra
    /// player multiplies the caps by 1.3 (1.35 for the `num`-derived D2/D3
    /// tier-2 caps) with `(int)` truncation; the D2 flyer and D3 mystic caps
    /// derive from the already-scaled squire cap (vanilla quirk).
    #[test]
    fn extra_active_players_scale_the_lane_caps() {
        // D1 wave 1: goblin cap 50 -> 65 with 2 players.
        for (n, want) in [(64, LaneSpawn::one(552)), (65, LaneSpawn::none())] {
            let c = |t: u16| if t == 552 { n } else { 0 };
            assert_eq!(lane_spawn_roll_d1(1, &c, 0, 60, false, || 0.9, 2), want);
        }
        // D2 wave 1: squire cap 50 -> 65.
        for (n, want) in [(64, LaneSpawn::one(553)), (65, LaneSpawn::none())] {
            let c = |t: u16| if t == 553 { n } else { 0 };
            assert_eq!(lane_spawn_roll_d2(1, &c, 0, 60, false, || 0.9, 2), want);
        }
        // D2 wave 2 flyer: num5 = (int)(65 * 1.3) = 84 (overwrites base 8).
        for (n, want) in [(83, LaneSpawn::one(572)), (84, LaneSpawn::one(553))] {
            let c = |t: u16| match t {
                572 => n,
                562 => 10,
                _ => 0,
            };
            assert_eq!(
                lane_spawn_roll_d2(2, &c, 0, 60, false, || 0.01, 2),
                want
            );
        }
        // D3 wave 1: squire cap 60 -> 78.
        for (n, want) in [
            (77, LaneSpawn::pair(554, None)),
            (78, LaneSpawn::none()),
        ] {
            let c = |t: u16| if t == 554 { n } else { 0 };
            assert_eq!(lane_spawn_roll_d3(1, &c, || 0.9, 2), want);
        }
        // D3 wave 2 bomb: cap_bomb 4 -> 5.
        for (n, want) in [(4, LaneSpawn::one(578)), (5, LaneSpawn::one(563))] {
            let c = |t: u16| if t == 578 { n } else { 0 };
            assert_eq!(lane_spawn_roll_d3(2, &c, || 0.01, 2), want);
        }
    }

    /// A03-0115 / `DD2Event.cs:1050`: C# `Main.rand.Next(7) != 0` is
    /// `(int)(NextDouble() * 7) != 0`, compared in f64. Just below 1/7 the
    /// f32 round-trip crosses 1.0 (`0.142857142f32 * 7.0f32 == 1.0`), where
    /// the old `next_float()` closure picked 552 instead of 555.
    #[test]
    fn a03_0115_lane_spawn_rolls_compare_in_f64() {
        let empty = |_t: u16| 0i32;
        let s = 0.142857142f64;
        assert!(s * 7.0 < 1.0, "f64: Next(7) == 0");
        assert!((s as f32) * 7.0f32 >= 1.0, "f32: Next(7) != 0");
        assert_eq!(
            lane_spawn_roll_d1(2, &empty, 0, 60, false, || s, 1),
            LaneSpawn::one(555),
            "the boundary roll picks the bomber 555 as C# Next(7) == 0 does"
        );
        assert_eq!(
            lane_spawn_roll_d1(2, &empty, 0, 60, false, || 0.9, 1),
            LaneSpawn::one(552),
            "the != 0 arm still picks the squire 552"
        );
        // `roll_second`'s `Next(7) == 0` companion roll uses the same f64 gate.
        assert_eq!(
            lane_spawn_roll_d3(1, &empty, || s, 1),
            LaneSpawn::pair(554, Some(557)),
            "the squire pair drops the 557 bomber on the f64 boundary roll"
        );
    }
}
