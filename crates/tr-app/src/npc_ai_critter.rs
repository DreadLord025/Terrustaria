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

/// The `NPCID.Sets.TownCritter` kinds whose `AI_007_TownEntities` danger
/// scan reads the sibling pool — the gate `world_sim/npcs.rs`'s slot
/// pre-pass filters on before stamping [`Npc::critter_danger`].
///
/// The scan is the same C# loop for every TownCritter (`NPC.cs:54092-54142`,
/// `!flag9 && Main.netMode != 1` — flag9 is false for all of them), so the
/// gate covers BOTH live aiStyle-7 routes: the `ai_007_town_family` kinds
/// (the Squirrel 299, the Mouse 300, the GoldMouse 447, the BunnySlimed
/// 303, the BunnyXmas 337 …) and the focused
/// `npc_ai_town_critter::town_critter_step` kinds (the Frog 361, the Ducks
/// 362/364, the scorpions 366/367, the gold pair 443/445). Both run
/// [`danger_flee`] off the same stamp.
pub(crate) fn is_critter_kind(kind: NpcKind) -> bool {
    matches!(
        kind,
        // The `ai_007_town_family` critters (Squirrel/Mouse/BunnySlimed/
        // BunnyXmas + the gold pair 443/445/447).
        NpcKind::Squirrel
            | NpcKind::Mouse
            | NpcKind::GoldMouse
            | NpcKind::GoldBunny
            | NpcKind::BunnySlimed
            | NpcKind::BunnyXmas
            | NpcKind::GoldFrog
            // a04-s145-2 — the aiStyle-7 town critters (`npc_ai_town_critter`
            // owns their machine).
            | NpcKind::Frog
            | NpcKind::Duck
            | NpcKind::DuckWhite
            | NpcKind::ScorpionBlack
            | NpcKind::Scorpion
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
/// Players` is the Squirrel (299) among the port's kinds; type 690 is
/// unported. The `stinky` NPC term folds false (no ported stinky NPC);
/// the stinky-player fallback (`:54143-54168`) is included.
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
        // `:54096` - `CritterThatCanTurnOnPlayers[type]` (the Squirrel)
        // and type 690 never count as threats.
        if o.kind == NpcKind::Squirrel {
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
        if !o.kind.no_tile_collide()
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
    use crate::npc::Npc;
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

    /// The per-type walk rows (cap, accel, hop boost).
    #[test]
    fn w4_d38_the_critter_walk_rows() {
        assert_eq!(row(NpcKind::Squirrel), (1.5, 0.07, true));
        assert_eq!(row(NpcKind::Mouse), (2.0, 1.0, false));
        assert_eq!(row(NpcKind::BunnySlimed), (1.0, 0.07, true));
        assert_eq!(row(NpcKind::BunnyXmas), (1.0, 0.07, true));
    }

    /// W4-c10 — the gold critters' rows: the GoldBunny/GoldFrog the default
    /// pair + boost (`NPC.cs:54488-54489`, TownCritter `NPCID.cs:4827`),
    /// the GoldMouse flag8's cap 2 / accel 1 / no boost (`:54064`,
    /// `:54525-54529`, `:54820`). WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_c10_the_gold_critter_walk_rows() {
        assert_eq!(row(NpcKind::GoldBunny), (1.0, 0.07, true));
        assert_eq!(row(NpcKind::GoldFrog), (1.0, 0.07, true));
        assert_eq!(row(NpcKind::GoldMouse), (2.0, 1.0, false));
    }

    /// W4-c10 - the GoldFrog's wet swim (`NPC.cs:54542-54551` +
    /// `:55792-55830`): still kicks vx += cap*10*direction, moving brakes
    /// ×0.9; the tail pins ai[1] = 50, bounces off collideX (×−0.25 + the
    /// facing flip) and drifts −0.2 with no waterline. The walk-duration
    /// draws stay untouched on the swim tick (the countdown decrements).
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_c10_the_gold_frog_swims_when_wet() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::GoldFrog, 100.0 * TILE_PX, 30.0 * TILE_PX, 1, 0.0);
        n.ai[0] = 1.0;
        n.ai[1] = 500.0;
        n.wet = true;
        n.facing = 1;
        n.vx = 0.0;
        n.vy = 0.0;
        let mut rng = UnifiedRandom::new(3);
        let witness = rng.clone();
        critter_ai(&mut n, &w, &player, &mut rng);
        // The still kick: 1.0 * 10 * 1 = 10 (`:54546`), no wet-tail draws.
        assert!(n.vx > 0.0, "the still kick fired: {}", n.vx);
        assert_eq!(n.ai[1], 50.0, "the flag10 pin (:55796)");
        assert_eq!(rng, witness, "the swim tick draws nothing");
        // Moving: the ×0.9 brake (`:54550`).
        let vx0 = n.vx;
        n.vy = 0.0;
        critter_ai(&mut n, &w, &player, &mut rng);
        assert!((n.vx - vx0 * 0.9).abs() < 1e-4, "the wet brake");
        // The wall bounce (`:55800-55805`): collideX flips + ×−0.25.
        n.collide_x = true;
        let (f0, v0) = (n.facing, n.vx);
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(n.facing, -f0, "the bounce flips");
        assert!((n.vx - v0 * 0.9 * -0.25).abs() < 1e-4, "brake then bounce");
        assert!(n.net_update);
    }

    /// The idle → walk start draws Next(300) then Next(200, 400) (the
    /// TownCritter duration), setting ai[0] = 1, and the same tick's
    /// home-window roll adds one Next(80) (`NPC.cs:54366-54374`/`:54405-54407`).
    #[test]
    fn w4_d38_the_critter_walk_start_draws_two() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::BunnySlimed, 100.0 * TILE_PX, 40.0 * TILE_PX - 20.0, 1, 0.0);
        n.on_ground = true;
        n.ai[0] = 0.0;
        n.ai[1] = 0.0;
        let mut rng = UnifiedRandom::new(5);
        let mut witness = UnifiedRandom::new(5);
        let d1 = witness.next_max(300);
        let d2 = witness.next_range(200, 400);
        // The idle tick also draws the home-window `Next(80)` AFTER the
        // walk-start pair (`NPC.cs:54405-54407`): the head tick stamps the home at
        // this position, clear daytime opens the `!flag` gate and `num6` sits
        // in the ±25 window, so the else-if arm still draws.
        let _roll = witness.next_max(80);
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(rng.peek(), witness.peek(), "the two duration draws");
        assert_eq!(n.ai[0], 1.0, "the walk starts");
        assert_eq!(n.ai[1], 200.0 + d1 as f32 + d2 as f32, "the walk duration");
    }

    /// W4-c9 merge (349 s6b keeper): the walk -> idle exit draws
    /// 300 + Next(300) then (TownCritter) - Next(100), `localAI[3] = 60`
    /// (cleared to -1 later in the same tick by the grounded walk clear,
    /// a04-s010-11) (`NPC.cs:54440-54455` - the `:54447` subtraction; the
    /// d38 module's old `60+Next(60)` cite was the sit/talk-state exit, a
    /// DIFFERENT AI_007 arm). The GoldBunny rides the merged module.
    /// WRITTEN, NOT RUN (code-only mode).
    #[test]
    fn w4_c9_the_gold_critter_walk_to_idle_subtracts() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::GoldBunny, 100.0 * TILE_PX, 40.0 * TILE_PX - 20.0, 1, 0.0);
        n.on_ground = true;
        n.ai[0] = 1.0;
        n.ai[1] = 1.0; // decrements to 0 -> the idle transition
        let mut rng = UnifiedRandom::new(9);
        let mut witness = UnifiedRandom::new(9);
        let d1 = witness.next_max(300);
        let d2 = witness.next_max(100);
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(n.ai[0], 0.0, "the idle starts");
        assert_eq!(n.ai[1], 300.0 + d1 as f32 - d2 as f32, "the TownCritter idle");
        // a04-s010-11 — the walk arm's `:54661-54663` clears a dry critter's
        // `localAI[3]` to -1 later in the SAME tick, so the `:54453` `60f`
        // is a one-tick write only (the C# order: transition, then ladder,
        // then the grounded clear). The idle countdown gate stays off until
        // a walk start re-seeds the field (`:54375`).
        assert_eq!(n.local_ai[3], -1.0);
    }

    /// a04-s010-11 — the hop latch (`NPC.cs:54808-54811`) + the same-X
    /// grounded flip (`:54644-54649`): a walker whose `localAI[3]` still
    /// holds its X (no horizontal move since the rising tick) flips its
    /// facing, and the dry `:54661-54663` clear then resets the field to -1.
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn a04_s010_11_the_hop_latch_flips_when_the_hop_did_not_move() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::Mouse, 100.0 * TILE_PX, 40.0 * TILE_PX - 20.0, 1, 0.0);
        n.on_ground = true;
        n.ai[0] = 1.0;
        n.ai[1] = 100.0;
        n.facing = 1;
        n.vx = 0.5;
        n.local_ai[3] = n.x;
        let mut rng = UnifiedRandom::new(29);
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(n.facing, -1, "the X did not move: the critter flips");
        assert!(n.net_update);
        assert_eq!(n.local_ai[3], -1.0, "the dry clear (`:54663`)");
    }

    /// W2-critter (`npc_ai_critter_266`) — the idle `Next(80)` only rides the
    /// vanilla `else if (Main.rand.Next(80) == 0 && localAI[3] == 0f)`
    /// (`NPC.cs:54405`), inside the `!flag || IsInAGoodRestingSpot` weather
    /// gate and the ±25-tile home window (`:54387-54411`). A critter 90
    /// tiles from its home draws nothing in clear daytime, and a night tick
    /// closes the gate.
    #[test]
    fn w2_the_idle_roll_is_gated_off_window_and_at_night() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::BunnySlimed, 100.0 * TILE_PX, 40.0 * TILE_PX - 20.0, 1, 0.0);
        n.home = Some((10, -1)); // 90 tiles from the probe column
        n.on_ground = true;
        n.ai[0] = 0.0;
        n.ai[1] = 100.0;
        n.local_ai[3] = 60.0;
        let mut rng = UnifiedRandom::new(11);
        let witness = rng.clone();
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(rng, witness, "day, outside the ±25 window: no Next(80)");

        let mut night = w.clone();
        night.day_time = false;
        let mut n2 = n.clone();
        n2.ai[1] = 100.0;
        n2.local_ai[3] = 60.0;
        let mut rng2 = UnifiedRandom::new(11);
        let witness2 = rng2.clone();
        critter_ai(&mut n2, &night, &player, &mut rng2);
        assert_eq!(rng2, witness2, "night (flag), away from home: no Next(80)");
    }

    /// a04-s010-6 — the blocked-threat standoff (`NPC.cs:54893-54922`): the
    /// state-8 arm brakes ×0.8, decrements ai[1] and, with no threat left,
    /// exits to idle with `60 + Next(60)` and `localAI[3] = 30 + Next(60)`.
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_d38_the_state_eight_standoff_exits_to_idle() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::Squirrel, 100.0 * TILE_PX, 40.0 * TILE_PX - 20.0, 1, 0.0);
        n.on_ground = true;
        n.ai[0] = 8.0;
        n.ai[1] = 1.0;
        n.vx = 1.0;
        n.critter_danger = 0;
        let mut rng = UnifiedRandom::new(13);
        let mut mirror = rng.clone();
        let d1 = mirror.next_max(60);
        let d2 = mirror.next_max(60);
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(n.ai[0], 0.0, "the standoff exits to idle");
        assert_eq!(n.ai[1], 60.0 + d1 as f32, "60 + Next(60)");
        assert_eq!(n.local_ai[3], 30.0 + d2 as f32, "30 + Next(60)");
        assert_eq!(rng, mirror, "exactly the exit pair");
    }

    /// a04-s010-6 — the standoff's re-entry (`NPC.cs:54177-54186`): while
    /// flagged (`critter_danger`) and already facing AWAY from the threat,
    /// state 8 drops to the long `300 + Next(300)` walk.
    #[test]
    fn w4_d38_the_state_eight_refaces_into_the_long_walk() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::Squirrel, 100.0 * TILE_PX, 40.0 * TILE_PX - 20.0, 1, 0.0);
        n.on_ground = true;
        n.ai[0] = 8.0;
        n.ai[1] = 200.0;
        n.critter_danger = -1; // the threat sits to the LEFT
        n.facing = 1; // already facing away (away = -danger = +1)
        n.sprite_dir = 1;
        let mut rng = UnifiedRandom::new(17);
        let mut mirror = rng.clone();
        let d = mirror.next_max(300);
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(n.ai[0], 1.0, "the standoff drops to the walk state");
        // The walk arm runs on the same tick and spends its own plain
        // decrement (no band drain: the critter sits on its home column).
        assert_eq!(n.ai[1], 300.0 + d as f32 - 1.0, "300 + Next(300), then -1");
        assert_eq!(rng, mirror, "exactly one Next(300)");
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
        // The wander set still rides the gate (no regression).
        assert!(is_critter_kind(NpcKind::Squirrel));
        assert!(is_critter_kind(NpcKind::GoldFrog));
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

    /// Solid wall helper for the hop-ladder tests (`cols` × `rows`).
    fn wall(w: &mut World, cols: std::ops::RangeInclusive<i32>, rows: std::ops::RangeInclusive<i32>) {
        for c in cols {
            for r in rows.clone() {
                let i = w.index(c as i32, r as i32);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
    }

    /// F193 c1055 — the blocked-hop tiers' `flag17` arm
    /// (`NPC.cs:54729-54733`/`:54746-54750`/`:54763-54767` + `:54789-54802`):
    /// a blocked non-flag8 critter with a stamped threat arms BOTH `flag28`
    /// (state-8 standoff: `vx = 0`, `ai[0] = 8`, `ai[1] = 240`) and `flag27`
    /// (`direction *= -1; velocity.X *= -1`).
    #[test]
    fn c1055_blocked_hop_with_danger_enters_state8_and_turns() {
        let mut w = ground();
        let (cw, ch) = NpcKind::Squirrel.size();
        let dir = 1;
        let col = ((100.0 * TILE_PX + cw * 0.5 + 15.0 * dir as f32) / 16.0) as i32;
        let row = ((40.0 * TILE_PX - 16.0) / 16.0) as i32;
        wall(&mut w, col - 2..=col, row - 5..=row - 1);
        let mut n = Npc::new(NpcKind::Squirrel, 100.0 * TILE_PX, 40.0 * TILE_PX - ch, 1, 0.0);
        n.facing = 1;
        n.vx = 0.5;
        n.vy = 0.0;
        n.ai[0] = 1.0;
        n.critter_danger = -1; // threat on the left; away == +1, facing stays 1
        let takeoff = hop_velocity(&w, &mut n, cw, ch);
        assert_eq!(takeoff, None, "the blocked ladder takes no hop");
        assert_eq!(n.ai[0], 8.0, "flag28 enters the state-8 standoff");
        assert_eq!(n.ai[1], 240.0, "flag28 arms the 240-tick timer");
        assert_eq!(n.facing, -1, "flag27 flips direction after flag28");
        assert_eq!(n.vx, 0.0, "velocity.X stays 0 (-1 * 0)");
        assert!(n.net_update);
    }

    /// F193 c1055 — the blocked non-flag8 no-danger arm
    /// (`NPC.cs:54734-54737`/`:54751-54754`/`:54768-54771` + `:54797-54802`):
    /// `flag27` alone flips direction and negates velocity.X; no state-8
    /// standoff is armed.
    #[test]
    fn c1055_blocked_hop_without_danger_turns_around() {
        let mut w = ground();
        let (cw, ch) = NpcKind::Squirrel.size();
        let dir = 1;
        let col = ((100.0 * TILE_PX + cw * 0.5 + 15.0 * dir as f32) / 16.0) as i32;
        let row = ((40.0 * TILE_PX - 16.0) / 16.0) as i32;
        wall(&mut w, col - 2..=col, row - 5..=row - 1);
        let mut n = Npc::new(NpcKind::Squirrel, 100.0 * TILE_PX, 40.0 * TILE_PX - ch, 1, 0.0);
        n.facing = 1;
        n.vx = 0.5;
        n.vy = 0.0;
        n.ai[0] = 1.0;
        n.ai[1] = 100.0;
        n.critter_danger = 0;
        assert_eq!(hop_velocity(&w, &mut n, cw, ch), None);
        assert_eq!(n.facing, -1, "flag27 flips direction");
        assert_eq!(n.vx, -0.5, "flag27 negates velocity.X");
        assert_eq!(n.ai[0], 1.0, "no flag28: the walk state stays");
        assert_ne!(n.ai[1], 240.0, "the standoff timer is not armed");
        assert!(n.net_update);
    }

    /// F193 c1055 — the second/third blocked tiers have NO `flag8` special
    /// case (`NPC.cs:54739-54754`/`:54756-54771`): a blocked Mouse blocked on
    /// `tileSafely4` (tier 1 clear) takes the ordinary `flag27` turn instead
    /// of the tier-1 centre-solid stop (`:54720-54728`).
    #[test]
    fn c1055_blocked_second_tier_mouse_takes_flag27_turn() {
        let mut w = ground();
        let (cw, ch) = NpcKind::Mouse.size();
        let dir = 1;
        let col = ((100.0 * TILE_PX + cw * 0.5 + 15.0 * dir as f32) / 16.0) as i32;
        let row = ((40.0 * TILE_PX - 16.0) / 16.0) as i32;
        // tier 1's tileSafely5 (row-2) stays empty; tier 2's tileSafely4
        // (row-1) is solid and its clearance pair is blocked.
        wall(&mut w, col - 2..=col - 1, row - 4..=row - 1);
        wall(&mut w, col..=col, row - 1..=row - 1);
        let mut n = Npc::new(NpcKind::Mouse, 100.0 * TILE_PX, 40.0 * TILE_PX - ch, 1, 0.0);
        n.facing = 1;
        n.vx = 0.5;
        n.vy = 0.0;
        n.ai[0] = 1.0;
        n.critter_danger = 0;
        assert_eq!(hop_velocity(&w, &mut n, cw, ch), None);
        assert_eq!(n.facing, -1, "flag27 flips direction");
        assert_eq!(n.vx, -0.5, "flag27 negates velocity.X");
        assert_eq!(n.ai[0], 1.0, "no state-8 standoff without flag17");
    }

    /// c1056 — the sunken-floor (tier-3) probe uses `Main.tileSolid`
    /// (`NPC.cs:54756`), which includes solid-top tiles (platforms) and only
    /// rejects `topSlope()` tiles. A platform at the probe cell must pass the
    /// tier-3 gate and take the -4.4f hop; the old `solid(col, row)` predicate
    /// excluded `tileSolidTop` and missed the hop.
    #[test]
    fn c1056_sunken_floor_hop_accepts_a_platform_probe() {
        let mut w = ground();
        let (cw, ch) = NpcKind::Squirrel.size();
        let dir = 1;
        // y + h - row*16 = 24 > 20 opens the sunken-floor arm
        // (row = floor((y + h - 16) / 16) = 40).
        let mut n = Npc::new(
            NpcKind::Squirrel,
            100.0 * TILE_PX,
            40.0 * TILE_PX - ch + 24.0,
            dir,
            0.0,
        );
        n.facing = dir;
        n.vx = 0.5;
        n.vy = 0.0;
        n.ai[0] = 1.0;
        let col = ((n.x + cw * 0.5 + 15.0 * dir as f32) / 16.0) as i32;
        let row = ((n.y + ch - 16.0) / 16.0) as i32;
        assert!(n.y + ch - row as f32 * 16.0 > 20.0, "tier-3 height gate");
        // The probe cell is a platform (tile 19): `Main.tileSolid[19]` is true
        // (`Main.cs:8179`), so the C# tier-3 condition passes even though the
        // `Collision`-solid predicate (which drops `tileSolidTop`) rejects it.
        let i = w.index(col as i32, row as i32);
        w.tiles[i] = Tile {
            kind: 19,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert_eq!(
            hop_velocity(&w, &mut n, cw, ch),
            Some(-4.4),
            "the platform probe takes the sunken-floor hop"
        );
    }

    /// F102 c1053 — the idle arm decrements `localAI[3]` at its head while
    /// positive (`NPC.cs:54248-54251`: `if (localAI[3] > 0f) { localAI[3]--; }`),
    /// before the flag10-wet branch, and stops at zero.
    #[test]
    fn c1053_idle_arm_ticks_local_ai3_down() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::BunnySlimed, 100.0 * TILE_PX, 40.0 * TILE_PX - 20.0, 1, 0.0);
        n.home = Some((10, -1));
        n.on_ground = true;
        n.ai[0] = 0.0;
        n.ai[1] = 100.0;
        n.local_ai[3] = 60.0;
        let mut rng = UnifiedRandom::new(11);
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(n.local_ai[3], 59.0, "localAI[3]-- at the idle head");
        n.local_ai[3] = 0.0;
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(n.local_ai[3], 0.0, "the countdown stops at zero");
    }

    /// F102 c1054 — `flag8` is `type == 300 || type == 447 || type == 610`
    /// (`NPC.cs:54064`): both the Mouse (300) and the GoldMouse (447) halve
    /// the idle X before the ±0.1 deadband decay (`NPC.cs:54313-54328`).
    #[test]
    fn c1054_idle_x_halving_covers_mouse_and_gold_mouse() {
        let w = ground();
        let player = Player::spawn(&w);
        for kind in [NpcKind::Mouse, NpcKind::GoldMouse] {
            let mut n = Npc::new(kind, 100.0 * TILE_PX, 40.0 * TILE_PX - 20.0, 1, 0.0);
            n.home = Some((10, -1));
            n.on_ground = true;
            n.ai[0] = 0.0;
            n.ai[1] = 100.0;
            n.vx = 1.0;
            let mut rng = UnifiedRandom::new(11);
            critter_ai(&mut n, &w, &player, &mut rng);
            assert!((n.vx - 0.4).abs() < 1e-6, "{kind:?}: 1.0 * 0.5 - 0.1 = 0.4");
        }
    }
}
