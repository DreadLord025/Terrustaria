//! `AI_007_TownEntities`'s danger scan + danger response
//! (`NPC.cs:54092-54236`), shared by every `NPCID.Sets.TownCritter` kind
//! the port builds (`NPCID.cs:4827`).
//!
//! `NPC.cs:20884` `AI_007_TownEntities();` is ONE function for every
//! aiStyle-7 kind, and the port runs it in two live machines:
//! `npc_ai_town::town_npc_ai` (the full arm — the Squirrel 299, the Mouse
//! 300, the GoldMouse 447, the BunnySlimed 303, the BunnyXmas 337 and the
//! other `ai_007_town_family` kinds) and
//! `npc_ai_town_critter::town_critter_step` (the focused Frog/Duck/
//! DuckWhite/scorpion/gold-pair subset). Both read the same pre-stamped
//! [`Npc::critter_danger`] field and call the same [`danger_flee`].
//!
//! * [`danger_scan`] (`:54092-54142`) folds the sibling `Main.npc[]` loop
//!   into the sim's slot pre-pass (`world_sim/npcs.rs` filters on
//!   [`is_critter_kind`]): the nearer hostile side (`num14`), the Squirrel
//!   `CritterThatCanTurnOnPlayers` exemption (`:54096`),
//!   `DangerDetectRange` -1 → 200 and the stinky-player fallback
//!   (`:54143-54168`).
//! * [`danger_flee`] (`:54165-54236`) is the `flag17 && !flag5` response:
//!   the state-8 re-entry (`:54177-54186`), the
//!   `ai[0]`-not-in-{10,12,13,14,15} guard (`:54188`), the
//!   `GetWalkPrediction` fresh-walk arm (`:54194-54228`) and the walking
//!   re-face (`:54230-54234`).
//!
//! The module's former wander/hop subset (`critter_ai` / `row` /
//! `hop_velocity`) was retired: it had no production caller (the aiStyle-7
//! arm always routes through `ai_007_town_family` or `ai_007_town_critter`,
//! `npc.rs`'s `is_town_critter_kind`) and the live machines own that
//! behaviour — the critter head (`:53891-53912`, TargetClosest + facing +
//! the first-tick home stamp), the walk ladder / hop boost (`:54488-54868`),
//! the walk-timer ×5 drain with the `Main.tileDungeon` exemption (`:54427`)
//! and the drowning `keepwalking3` `ai[1] = 90` pin (`:54803-54807`). The
//! Squirrel `CritterThatCanTurnOnPlayers` transform (`:54005-54027`) is
//! implemented in the live town machine (`npc_ai_town.rs`: `ai[3] = 2`, the
//! one-time 25 hp / defense+6 / damage 20 re-stat and `ai_style_override =
//! Some(3)`, dispatched by `npc.rs`'s `update_style_axis` / `update_rng`).
//!
//! RNG: [`danger_flee`] draws exactly one `Next(120)` on the fresh-walk arm
//! and one `Next(300)` on the state-8 re-entry. Both arms' companion writes
//! (`:54202-54214`, the state 3/4/16/17 partner hand-off) are the
//! town-NPC-only fold: they need the sibling pool a critter never addresses
//! (critters only hold `ai[0]` 0/1/8).

use crate::npc::{Npc, NpcKind};
use crate::player::Player;
use tr_core::{UnifiedRandom, World, TILE_PX};

/// The `NPCID.Sets.TownCritter` kinds whose danger scan reads the sibling
/// pool — only the seven kinds served by `npc_ai_town_critter::town_critter_step`
/// (matching `is_ported_critter`: Frog 361, Duck 362, DuckWhite 364,
/// ScorpionBlack 366, Scorpion 367, GoldBunny 443, GoldFrog 445). The
/// `ai_007_town_family` critters (Squirrel 299, Mouse 300, GoldMouse 447,
/// BunnySlimed 303, BunnyXmas 337) run their own live danger scan in
/// `npc_ai_town` and never read the pre-stamped `critter_danger`, so they
/// are not gated here.
pub(crate) fn is_critter_kind(kind: NpcKind) -> bool {
    matches!(
        kind,
        // The aiStyle-7 town critters (`npc_ai_town_critter` owns their
        // machine; `NPCID.Sets.TownCritter` 361/362/364/366/367/443/445).
        NpcKind::Frog
            | NpcKind::Duck
            | NpcKind::DuckWhite
            | NpcKind::ScorpionBlack
            | NpcKind::Scorpion
            | NpcKind::GoldBunny
            | NpcKind::GoldFrog
    )
}

/// I6-9 - `AI_007_TownEntities`'s danger scan (`NPC.cs:54092-54168`),
/// folded to a pre-pass because the per-NPC update cannot see its
/// siblings. Returns the nearer hostile side (`-1` left / `+1` right /
/// `0` none) — the C# `num14`, which the flee arm negates.
///
/// `DangerDetectRange` (`NPCID.Sets.DangerDetectRange`, `NPCID.cs:4841`)
/// is -1 for every ported critter → the factory default 200; `flag5`
/// (a player talks to the NPC) is always false for critters, so the
/// `num11 = 250` attack-type boost never applies. `CritterThatCanTurnOn
/// Players` covers the Squirrel 299 and the enraged squirrel/gem set
/// (`critter_turns_on_players`, `NPCID.cs:4781`), and type 690 (Statue Mimic)
/// is excluded explicitly (`NPC.cs:54096`, C0307). The `stinky` NPC term folds
/// false (no ported stinky NPC); the stinky-player fallback (`:54143-54168`)
/// is included.
pub(crate) fn danger_scan(pool: &[Npc], me: usize, world: &World, player: &Player) -> i8 {
    const DANGER: f32 = 200.0;
    let c = &pool[me];
    let (cx, cy) = c.center();
    let mut num12 = -1.0f32; // nearest threat to the LEFT (`:54087`)
    let mut num13 = -1.0f32; // nearest threat to the RIGHT (`:54088`)
    let mut flag17 = false;
    for (j, o) in pool.iter().enumerate() {
        if j == me || o.hp <= 0 {
            continue;
        }
        // `:54096` - `CritterThatCanTurnOnPlayers[type]` (Squirrel 299,
        // SquirrelRed/Gold and the gem critters 639-645) and type 690
        // (Statue Mimic) never count as threats (C0307).
        let id = o.kind.cs_id();
        if id == 690 || crate::npc_ai_town::critter_turns_on_players(id as i32) {
            continue;
        }
        // `(friendly || damage <= 0) && !stinky`; the port has no stinky
        // NPC, so the `!stinky` exception is vacuous.
        let damage = o.damage_override.unwrap_or(o.kind.contact_damage());
        if o.friendly || damage <= 0 {
            continue;
        }
        let (ox, oy) = o.center();
        let dx = ox - cx;
        let dy = oy - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist >= DANGER {
            continue;
        }
        // `!noTileCollide && !Collision.CanHit(...)` — the LIVE flag (a
        // phase-flipping enemy's `noTileCollide`), not the static kind row.
        if !o.live_no_tile_collide
            && !crate::projectile::can_hit(world, cx, cy, 0.0, 0.0, ox, oy, 0.0, 0.0)
        {
            continue;
        }
        flag17 = true;
        if dx < 0.0 && (num12 == -1.0 || dx > num12) {
            num12 = dx;
        }
        if dx > 0.0 && (num13 == -1.0 || dx < num13) {
            num13 = dx;
        }
    }
    // `:54143-54168` — no NPC threat: a stinky player within range counts.
    if !flag17 {
        let (px, py) = player.center();
        let dx = px - cx;
        let dy = py - cy;
        if !player.dead
            && player.buffs.buff_type.contains(&120)
            && (dx * dx + dy * dy).sqrt() < DANGER
        {
            flag17 = true;
            if dx < 0.0 && (num12 == -1.0 || dx > num12) {
                num12 = dx;
            }
            if dx > 0.0 && (num13 == -1.0 || dx < num13) {
                num13 = dx;
            }
        }
    }
    if !flag17 {
        return 0;
    }
    // `:54167` — `num14`: the nearer threat's side (only-left → -1,
    // only-right → +1, both → the closer one).
    if num12 == -1.0 {
        1
    } else if num13 != -1.0 {
        if num13 < -num12 {
            1
        } else {
            -1
        }
    } else {
        -1
    }
}

/// a04-s145-2 — `AI_007_TownEntities`'s danger response (`NPC.cs:54165-
/// 54236`), shared by every `TownCritter`: the live aiStyle-7 machines
/// (`npc_ai_town::town_npc_ai` and
/// `npc_ai_town_critter::town_critter_step`) cannot see the sibling pool,
/// so they read the same [`Npc::critter_danger`] stamp the slot pre-pass
/// (with [`danger_scan`]) writes. `flag17 && !flag5`: the state-8 re-entry
/// (`:54177-54186`), the `:54188` guard that leaves the states
/// 10/12/13/14/15 untouched (no draw, no facing write), the fresh-walk arm
/// (`:54194-54228`) and the walking re-face (`:54230-54234`).
///
/// `num6` / `floor_x` are the head's probe column and the resting-spot
/// floor X; [`crate::npc_ai_town::get_walk_prediction`] takes that pair
/// (`:54199`). `can_breath_under_water` is `flag12`, `currently_drowning`
/// is `wet && !flag12` (`:54198`). `GetWalkPrediction` returns
/// `avoidFalling = false` for EVERY TownCritter (`:56338-56345`), so the
/// `:54200` gate always commits; `PrettySafe` is -1 for every ported
/// critter, so `:54190-54193` never cancels `flag17`.
///
/// RNG: exactly one `Next(120)` on the fresh-walk arm and one `Next(300)`
/// on the state-8 re-entry — the same draws at the same place as before
/// the split (the extraction is behaviour-freezing).
pub(crate) fn danger_flee(
    npc: &mut Npc,
    world: &World,
    num6: i32,
    floor_x: i32,
    can_breath_under_water: bool,
    currently_drowning: bool,
    rng: &mut UnifiedRandom,
) {
    if npc.critter_danger == 0 {
        return;
    }
    let (w, h) = npc.size();
    let away = -(npc.critter_danger as i32);
    if npc.ai[0] == 8.0 {
        // a04-s010-6 — `:54177-54186`: the standoff's re-entry. Already
        // facing AWAY from the threat (`direction == -num14`) drops the
        // state-8 hold and takes the long 300+Next(300) walk.
        if npc.facing == away {
            npc.ai[0] = 1.0;
            npc.ai[1] = 300.0 + rng.next_max(300) as f32;
            npc.ai[2] = 0.0;
            npc.local_ai[3] = 0.0;
            npc.net_update = true;
        }
    } else if !matches!(npc.ai[0] as i32, 10 | 12 | 13 | 14 | 15) {
        // `:54188` — `ai[0] != 10f && != 12f && != 13f && != 14f && != 15f`:
        // the talk/teleport states are left untouched by the flee arm.
        if npc.ai[0] != 1.0 {
            // `:54194-54228` — the fresh-walk arm. `flag2` is only set for
            // `Main.infectedSeed && type == 20` (the Guide, `:53745-53751`),
            // so it folds false for every critter and `direction = -num14`
            // (away) is the only branch; the `:54202-54214` state
            // 3/4/16/17 partner hand-off needs `Main.npc[(int)ai[2]]`
            // (town-NPC-only states a critter never holds).
            let probe_col = ((npc.x + w * 0.5 + 15.0 * npc.facing as f32) / 16.0) as i32;
            let probe_row = ((npc.y + h - 16.0) / 16.0) as i32;
            let (_, avoid_falling) = crate::npc_ai_town::get_walk_prediction(
                world,
                npc,
                &[],
                num6,
                floor_x,
                can_breath_under_water,
                currently_drowning,
                probe_col,
                probe_row,
            );
            if !avoid_falling {
                npc.ai[0] = 1.0;
                npc.ai[1] = 120.0 + rng.next_max(120) as f32;
                npc.ai[2] = 0.0;
                npc.local_ai[3] = 0.0;
                npc.facing = away;
                npc.sprite_dir = away;
                npc.net_update = true;
            }
        } else if npc.facing != away {
            // `:54230-54234` — `!flag2 && ai[0] == 1f && direction != -num14`.
            npc.facing = away;
            npc.sprite_dir = away;
            npc.net_update = true;
        }
    }
}

#[cfg(test)]
mod tests {
    //! Witnesses for the shared `AI_007_TownEntities` danger scan / response
    //! (`NPC.cs:54092-54236`).
    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    fn ground() -> World {
        let mut w = World::new("t".into(), 200, 80);
        for x in 0..200 {
            for y in 40..80 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w
    }

    /// I6-9 - the danger scan's nearer-side pick (`NPC.cs:54101-54162`):
    /// only-left → -1, only-right → +1, no threat → 0; a friendly town
    /// NPC and a damage-0 critter are not threats.
    #[test]
    fn i6_9_the_danger_scan_picks_the_nearer_side() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut squirrel = Npc::new(NpcKind::Squirrel, 100.0 * TILE_PX, 30.0 * TILE_PX, 1, 0.0);
        squirrel.hp = squirrel.max_hp;
        let (cx, cy) = squirrel.center();
        let mut right = Npc::new(NpcKind::Zombie, cx + 50.0, cy, 1, 0.0);
        right.hp = right.max_hp;
        let mut left = Npc::new(NpcKind::Zombie, cx - 40.0, cy, 1, 0.0);
        left.hp = left.max_hp;
        let none = Npc::new(NpcKind::Guide, cx + 20.0, cy, 1, 0.0);
        // Slot 0 is the critter itself.
        let pool = [squirrel.clone(), right.clone()];
        assert_eq!(danger_scan(&pool, 0, &w, &player), 1, "threat on the right");
        let pool = [squirrel.clone(), left.clone()];
        assert_eq!(danger_scan(&pool, 0, &w, &player), -1, "threat on the left");
        let pool = [squirrel.clone(), none];
        assert_eq!(danger_scan(&pool, 0, &w, &player), 0, "a town NPC is no threat");
        // The Squirrel itself is `CritterThatCanTurnOnPlayers`, never a threat.
        let other = Npc::new(NpcKind::Squirrel, cx + 30.0, cy, 1, 0.0);
        let pool = [squirrel, other];
        assert_eq!(danger_scan(&pool, 0, &w, &player), 0, "squirrels ignore squirrels");
    }

    /// a04-s145-2 — the slot pre-pass gate (`world_sim/npcs.rs` filters on
    /// `is_critter_kind` before calling `danger_scan`) must cover the
    /// aiStyle-7 town critters, or their `Npc::critter_danger` is never
    /// stamped and the flee arm can never run. The scan itself is
    /// kind-agnostic: a hostile on the right stamps +1 for a Frog exactly
    /// as for a Squirrel (`NPC.cs:54092-54142`). WRITTEN NOT RUN.
    #[test]
    fn a04_s145_2_the_pre_pass_gate_covers_the_town_critters() {
        for k in [
            NpcKind::Frog,
            NpcKind::Duck,
            NpcKind::DuckWhite,
            NpcKind::ScorpionBlack,
            NpcKind::Scorpion,
        ] {
            assert!(is_critter_kind(k), "the aiStyle-7 critter must be stamped");
        }
        // The paint families run their own scan and never read the stamp;
        // C0813: restrict the gate to the seven `is_ported_critter` kinds.
        assert!(is_critter_kind(NpcKind::GoldBunny));
        assert!(is_critter_kind(NpcKind::GoldFrog));
        for k in [
            NpcKind::Squirrel,
            NpcKind::Mouse,
            NpcKind::GoldMouse,
            NpcKind::BunnySlimed,
            NpcKind::BunnyXmas,
        ] {
            assert!(!is_critter_kind(k), "{k:?} must not pay for a discarded scan");
        }
        assert!(!is_critter_kind(NpcKind::Guide), "a town NPC never scans");

        let w = ground();
        let player = Player::spawn(&w);
        let mut frog = Npc::new(NpcKind::Frog, 100.0 * TILE_PX, 30.0 * TILE_PX, 1, 0.0);
        frog.hp = frog.max_hp;
        let (cx, cy) = frog.center();
        let mut right = Npc::new(NpcKind::Zombie, cx + 50.0, cy, 1, 0.0);
        right.hp = right.max_hp;
        let pool = [frog, right];
        assert_eq!(danger_scan(&pool, 0, &w, &player), 1, "threat on the right");
    }

    /// a04-s145-2 — the shared flee arm (`NPC.cs:54165-54236`) on an
    /// aiStyle-7 critter: an idle Frog with a stamped scan hit takes the
    /// `120 + Next(120)` walk, faces AWAY from the nearer threat, and
    /// draws exactly one `Next(120)`. A `critter_danger == 0` tick draws
    /// nothing. WRITTEN NOT RUN.
    #[test]
    fn a04_s145_2_the_town_critter_flees_the_stamped_threat() {
        let w = ground();
        let mut frog = Npc::new(NpcKind::Frog, 100.0 * TILE_PX, 30.0 * TILE_PX, 1, 0.0);
        frog.ai[0] = 0.0;
        frog.facing = 1;
        // No threat stamped: the arm must be a no-op (no draw).
        let mut none = frog.clone();
        none.critter_danger = 0;
        let mut rng = UnifiedRandom::new(23);
        let witness = rng.clone();
        let (fw, _) = none.size();
        let num6 = (none.x + fw / 2.0) as i32 / 16;
        danger_flee(&mut none, &w, num6, 100, false, false, &mut rng);
        assert_eq!(rng, witness, "no threat: nothing drawn");
        assert_eq!(none.ai[0], 0.0);
        // A threat on the RIGHT: away = -1, the 120+Next(120) walk.
        let mut mirror = rng.clone();
        let d = mirror.next_max(120);
        frog.critter_danger = 1;
        let num6 = (frog.x + fw / 2.0) as i32 / 16;
        danger_flee(&mut frog, &w, num6, 100, false, false, &mut rng);
        assert_eq!(frog.ai[0], 1.0, "the flee walk starts");
        assert_eq!(frog.ai[1], 120.0 + d as f32, "120 + Next(120)");
        assert_eq!(frog.facing, -1, "faces AWAY from the threat");
        assert_eq!(frog.sprite_dir, -1);
        assert_eq!(rng, mirror, "exactly one Next(120)");
    }

    /// c9790 — `NPC.cs:54188`: the flee arm leaves the states 10/12/13/14/15
    /// untouched (no `Next(120)`, no facing write), while the walking state 1
    /// re-faces away as its own `else if` (`:54230-54234`, no draw).
    #[test]
    fn c9790_danger_flee_skips_the_talk_and_teleport_states() {
        let w = ground();
        for state in [10.0f32, 12.0, 13.0, 14.0, 15.0] {
            let mut n = Npc::new(NpcKind::Frog, 100.0 * TILE_PX, 30.0 * TILE_PX, 1, 0.0);
            n.ai[0] = state;
            n.ai[1] = 7.0;
            n.facing = 1;
            n.sprite_dir = 1;
            n.critter_danger = 1; // threat on the right; away = -1
            let mut rng = UnifiedRandom::new(31);
            let witness = rng.clone();
            let (nw, _) = n.size();
            let num6 = (n.x + nw / 2.0) as i32 / 16;
            danger_flee(&mut n, &w, num6, 100, false, false, &mut rng);
            assert_eq!(rng, witness, "ai[0] {state}: no draw");
            assert_eq!(n.ai[0], state, "ai[0] {state}: state untouched");
            assert_eq!(n.ai[1], 7.0, "ai[0] {state}: timer untouched");
            assert_eq!(n.facing, 1, "ai[0] {state}: facing untouched");
        }
        // `:54230-54234` — the walking re-face: state 1 turns away, no draw.
        let mut walk = Npc::new(NpcKind::Frog, 100.0 * TILE_PX, 30.0 * TILE_PX, 1, 0.0);
        walk.ai[0] = 1.0;
        walk.facing = 1;
        walk.critter_danger = 1;
        let mut rng = UnifiedRandom::new(31);
        let witness = rng.clone();
        let (nw, _) = walk.size();
        let num6 = (walk.x + nw / 2.0) as i32 / 16;
        danger_flee(&mut walk, &w, num6, 100, false, false, &mut rng);
        assert_eq!(walk.facing, -1, "the walker re-faces AWAY");
        assert_eq!(walk.sprite_dir, -1);
        assert_eq!(rng, witness, "the re-face draws nothing");
    }

    /// C0307 / `NPC.cs:54096` — the danger scan skips every
    /// `CritterThatCanTurnOnPlayers` kind (SquirrelRed/Gold 538/539, the gem
    /// critters 639-645), type 690 (Statue Mimic) and tests the LIVE
    /// `noTileCollide` flag rather than the static kind row.
    #[test]
    fn a5_c0307_danger_scan_skips_turn_critters_690_and_uses_live_ntc() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut frog = Npc::new(NpcKind::Frog, 100.0 * TILE_PX, 30.0 * TILE_PX, 1, 0.0);
        frog.hp = frog.max_hp;
        let (cx, cy) = frog.center();
        let hostile = |kind: NpcKind| {
            let mut o = Npc::new(kind, cx + 50.0, cy, 1, 0.0);
            o.hp = o.max_hp;
            if o.damage_override.is_none() && o.kind.contact_damage() == 0 {
                o.damage_override = Some(20);
            }
            o
        };
        for kind in [
            NpcKind::SquirrelRed,
            NpcKind::SquirrelGold,
            NpcKind::StatueMimic,
        ] {
            let pool = [frog.clone(), hostile(kind)];
            assert_eq!(
                danger_scan(&pool, 0, &w, &player),
                0,
                "{kind:?} must not be a threat (:54096)"
            );
        }
        // A zombie with the LIVE noTileCollide flag set counts behind a wall.
        // The wall column sits between the frog (tile 100) and the zombie
        // (tile 104), not on the frog's own column.
        let mut wall = ground();
        for y in 20..36 {
            let i = wall.index(102, y);
            wall.tiles[i] = Tile { kind: 1, ..Default::default() };
            wall.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut z = hostile(NpcKind::Zombie);
        let pool = [frog.clone(), z.clone()];
        assert_eq!(danger_scan(&pool, 0, &wall, &player), 0, "wall blocks no-ntc=false");
        z.live_no_tile_collide = true;
        let pool = [frog, z];
        assert_eq!(danger_scan(&pool, 0, &wall, &player), 1, "live flag opens the wall");
    }

    /// C0813 — the pre-pass gate is exactly the seven `is_ported_critter`
    /// kinds (the town-family critters do their own scan).
    #[test]
    fn a5_c0813_critter_gate_matches_the_ported_subset() {
        let ported = [
            NpcKind::Frog,
            NpcKind::Duck,
            NpcKind::DuckWhite,
            NpcKind::ScorpionBlack,
            NpcKind::Scorpion,
            NpcKind::GoldBunny,
            NpcKind::GoldFrog,
        ];
        for k in ported {
            assert!(is_critter_kind(k), "{k:?}");
        }
        for k in [
            NpcKind::Squirrel,
            NpcKind::Mouse,
            NpcKind::GoldMouse,
            NpcKind::BunnySlimed,
            NpcKind::BunnyXmas,
        ] {
            assert!(!is_critter_kind(k), "{k:?}");
        }
    }
}
