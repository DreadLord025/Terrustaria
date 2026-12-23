//! W4-d38 — the catchable critters' `AI_007_TownEntities` walk subset
//! (`NPC.cs:53578-56198`) for the Squirrel (299), the Mouse (300), the
//! BunnySlimed (303) and the BunnyXmas (337). All four are
//! `NPCID.Sets.TownCritter` (`NPCID.cs:4827`); the Squirrel is also
//! `CritterThatCanTurnOnPlayers` (`:4781`). The full town machine (housing,
//! doors, talking, sitting, the danger scan) is the town NPCs' system; the
//! critters ride its wander/hop core, ported here as the documented subset
//! (the `update_guide` walk-subset precedent, extended with the C#'s actual
//! idle/walk state machine + the TownCritter hop boost).
//!
//! The state axis (`ai[0]`): 0 idle (the X deadband decay, the `ai[1]`
//! countdown → the walk start), 1 walk (the per-type cap/accel ladder, the
//! ledge hop, the stuck-flip). The C#'s `ai[1]` idle/walk durations draw
//! `Main.rand` — the caller's `UpdateNPCs` stream (`Main.cs:18047`):
//! * idle → walk (`:54344-54377`): `Next(300)` for the 200+ walk duration,
//!   then (TownCritter) `Next(200, 400)` added. `GetWalkPrediction` returns
//!   `avoidFalling = false` for every TownCritter (`:56338-56345`), so the
//!   `else` flip idle (60+`Next(120)`) is unreachable and never draws.
//! * the stuck-flip (`:54852-54868`): `Next(300)` + (TownCritter)
//!   `Next(200, 400)`, the direction + velocity flip.
//! * walk → idle (`:54440-54455`): `Next(300)`, then the TownCritter
//!   `-Next(100)` (the `:54447` subtraction), `localAI[3] = 60`.
//! * the state-8 exit (`:54915-54922`): `Next(60)` for the 60+ idle,
//!   `Next(60)` for the 30+ `localAI[3]`.
//!
//! The per-type walk rows (`:54488-54529`): the Squirrel cap 1.5 / accel
//! 0.07 (`:54495-54498`); the Mouse (flag8, `:54064`) cap 2 / accel 1
//! (`:54525-54529`); the bunnies the default cap 1 / accel 0.07. The ledge
//! hop is `velocity.Y = -6f` (`:54717`), boosted ×1.2 on the takeoff tick for
//! any wet critter (`:54813-54816`) and again for the TownCritter
//! (`:54817-54820`, the Mouse excluded by `!flag8`; a wet TownCritter takes
//! both).
//!
//! I6-9: the danger scan (`flag16`/`flag17`, `:54092-54168`) IS wired —
//! the sim's slot pre-pass stamps [`crate::npc::Npc::critter_danger`] with
//! the nearer hostile side (the per-NPC `&mut self` step cannot see its
//! siblings), and [`critter_ai`] runs the `flag17`-and-not-talking arm
//! (`:54165-54236`): a scan hit sets the 120+Next(120) walk state and faces
//! AWAY from the nearer threat; a walking critter re-faces the same way.
//! `PrettySafe` is -1 for every ported critter, so the `:54190` override
//! never fires.
//!
//! a04-s145-2: the same pre-pass gate ([`is_critter_kind`]) covers the
//! aiStyle-7 town critters too (361/362/364/366/367, `NPC.cs:54092-54142`),
//! and the response arm is the shared [`danger_flee`] (extracted from
//! [`critter_ai`] with an unchanged draw count).
//! `npc_ai_town_critter::town_critter_step` now runs the identical code off
//! the same stamped field (its `flag17 = false` fold is retired).
//!
//! Deliberate stand-ins (recorded in ANALYSIS): the housing/teleport-home,
//! door-bash, talk and sit states are the town system (not the critters'
//! wander); the shared `npc_ai_town::get_walk_prediction` is called with the
//! critter's inputs and its `avoidFalling = false` exemption
//! (`:56338-56345`) is honoured at both gates — no local ledge probe; the
//! blocked-hop tiers' `flag27`/`flag28` tail (`:54729-54737`/`:54746-54754`/
//! `:54763-54771`/`:54789-54802`) is ported in the hop ladder: `flag17`
//! (`critter_danger != 0`) arms `flag28` (the state-8 standoff, `:54791-54795`,
//! the `:54893-54922` arm and the `:54177-54186` 8→1 re-face) PLUS `flag27`
//! (`direction *= -1; velocity.X *= -1`, `:54799-54801`), while the non-flag8
//! no-danger tier arms `flag27` alone (`!flag25` is always true for critters:
//! `isLikeATownNPC` is `townNPC`, `NPC.cs:6887-6897`); the Mouse `flag8`
//! blocked-hop turn (`:54720-54728`) is ported in the hop ladder
//! (a04-s010-10); the `avoidFalling3` / `flag15` tier tails stay folded; the
//! `CritterThatCanTurnOnPlayers` transform (`:54005-54027`, the Squirrel's
//! 1/3000 `RollOnlyBadLuckExtreme` + the dynamic `aiStyle = 3`) is not
//! modelled (the port's AI style is kind-static — it needs a runtime style
//! field, a04-s010-7 BLOCKED); `wet` reads the carried Entity flag.
//!
//! a04-s010-4/5 additions: the walk timer freezes while a (non-water)
//! critter drowns and drains 5× faster beyond the ±35-tile home band
//! walking outward (`:54424-54438`); the idle arm's drown gate
//! (`:54344-54359`) forces the 200+Next(300)(+Next(200, 400)) walk. Both
//! add draws only on their own gates (`drown_collision` draws nothing).
//! The state-8 exit spends `Next(60)` ×2 (`:54918`/`:54920`), the 8→1
//! re-entry one `Next(300)` (`:54182`).

use crate::npc::{Npc, NpcKind, GRAVITY, MAX_FALL};
use crate::player::Player;
use tr_core::{UnifiedRandom, World, TILE_PX};

/// The per-type walk row: (cap `num21`, accel `num22`, the TownCritter hop
/// boost applies). Citations are the C# per-type writes (`:54488-54529`).
fn row(kind: NpcKind) -> (f32, f32, bool) {
    match kind {
        // `:54495-54498` — the Squirrel cap 1.5, accel 0.07 (the default).
        NpcKind::Squirrel => (1.5, 0.07, true),
        // `:54525-54529` - flag8 (the Mouse): cap 2, accel 1; NO hop boost.
        // W4-c9 merge: the GoldMouse 447 joins flag8 (`:54064`).
        NpcKind::Mouse | NpcKind::GoldMouse => (2.0, 1.0, false),
        // The bunnies: the default cap 1 / accel 0.07, the TownCritter boost.
        // W4-c9 merge: the GoldBunny 443 + the GoldFrog 445 (flag10's land
        // row is the default pair, `:54488-54489`). The GoldBunny row stays
        // spelled out (the c9 canonical arm) — same mechanics as the sibling
        // bunnies, no second implementation.
        NpcKind::GoldBunny => (1.0, 0.07, true),
        NpcKind::BunnySlimed | NpcKind::BunnyXmas | NpcKind::GoldFrog => (1.0, 0.07, true),
        _ => unreachable!("the catchable critters only"),
    }
}

/// The `NPCID.Sets.TownCritter` kinds whose `AI_007_TownEntities` danger
/// scan reads the sibling pool — the gate `world_sim/npcs.rs`'s slot
/// pre-pass filters on before stamping [`Npc::critter_danger`].
///
/// This is the SCAN gate, not the [`critter_ai`] route: the seven
/// `row`-table kinds ride this module's wander arm, while the aiStyle-7
/// town critters (the Frog 361, the Ducks 362/364, the scorpions 366/367)
/// ride `npc_ai_town_critter::town_critter_step` (`npc.rs`'s
/// `is_town_critter_kind`). Their scan is the same C# loop
/// (`NPC.cs:54092-54142`, `!flag9 && Main.netMode != 1` — flag9 is false
/// for all five), and a04-s145-2 widened this predicate so their
/// `critter_danger` is stamped too; their step
/// (`npc_ai_town_critter::town_critter_step`) runs [`danger_flee`] off the
/// same stamp.
pub(crate) fn is_critter_kind(kind: NpcKind) -> bool {
    matches!(
        kind,
        // The wander/hop subset this module ports (`row` below).
        NpcKind::Squirrel
            | NpcKind::Mouse
            | NpcKind::GoldMouse
            | NpcKind::GoldBunny
            | NpcKind::BunnySlimed
            | NpcKind::BunnyXmas
            | NpcKind::GoldFrog
            // a04-s145-2 — the aiStyle-7 town critters (`row` never sees
            // them: `npc_ai_town_critter` owns their machine).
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
/// 54236`), split out of [`critter_ai`] so every `TownCritter` runs the SAME
/// arm from the SAME pre-stamped [`Npc::critter_danger`]. The aiStyle-7
/// town critters (`npc_ai_town_critter::town_critter_step` — the Frog 361,
/// the Ducks 362/364, the scorpions 366/367) cannot see the sibling pool
/// either, so they read the same stamp the slot pre-pass writes.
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
    } else if npc.ai[0] != 1.0 {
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
        npc.facing = away;
        npc.sprite_dir = away;
        npc.net_update = true;
    }
}

/// One fixed step of the critter wander/hop core. The caller's `rng` is the
/// `UpdateNPCs` stream; the idle/walk durations draw from it (module docs).
pub fn critter_ai(npc: &mut Npc, world: &World, player: &Player, rng: &mut UnifiedRandom) {
    let (cap, accel, hop_boost) = row(npc.kind);
    let (w, h) = npc.size();
    // `:53595-53611` — flag, the go-home weather gate: rain, night,
    // eclipse, slime rain or a storm above the surface (`Main.IsItStorming`,
    // the sim pre-stamps it as [`Npc::town_storming`]).
    let flag = world.raining
        || !world.day_time
        || world.eclipse
        || world.slime_rain
        || (npc.town_storming && npc.y / 16.0 < world.world_surface as f32);
    // `:53904-53907` — the TownCritter home stamp on the head tick:
    // `UpdateHomeTileState(homeless, center/16, homeTileY)` with the
    // default `homeTileY == -1`.
    if npc.home.is_none() {
        npc.home = Some(((npc.x + w / 2.0) as i32 / 16, -1));
    }
    // `:53913-53916` — the tile probes + the resting spot. `:53904-53907` +
    // `:53409-53414`: a critter's home stamp passes the field-default
    // `homeTileY == -1` (never a real row), and `AI_007_FindGoodRestingSpot`
    // early-returns `(homeTileX, homeTileY)` when either component is -1 — so
    // the ideal resting row stays the sentinel -1 for life and
    // `IsInAGoodRestingSpot` (`:53391-53395`) can never match at
    // night/rain/eclipse/slime rain.
    let num6 = (npc.x + w / 2.0) as i32 / 16;
    let num7 = (npc.y + h + 1.0) as i32 / 16;
    let (floor_x, floor_y) = npc.home.unwrap_or((-1, -1));
    // `:54005-54027` — `NPCID.Sets.CritterThatCanTurnOnPlayers` (the Squirrel
    // 299 among the port's kinds; a04-s010-7). `Main.netMode != 1` folds to
    // the single-player step; `Player.FindClosest` is the port's one-player
    // slice; `Collision.CanHit(this, player)` is the shared rect walk. The
    // roll is the ONLY-bad-luck sibling (`Luck.cs:53-60`), so it draws only
    // for a negative-luck player; `IsThisCenx` reads the sim-stamped
    // `player_is_cenx`. The turned squirrel keeps `ai[3] = 2` and re-stats
    // once (`lifeMax == 5`), then the dispatch rides the runtime
    // `ai_style_override = 3` (`NPC.cs:54025`).
    if npc.kind == NpcKind::Squirrel {
        if crate::projectile::can_hit(
            world,
            npc.x,
            npc.y,
            w,
            h,
            player.x,
            player.y,
            player.width,
            player.height,
        ) && (crate::npc_ai_style24::roll_only_bad_luck_extreme(player.luck(), 3000, rng) == 0
            || npc.player_is_cenx)
        {
            npc.ai[3] = 2.0;
            npc.net_update = true;
        }
        if npc.ai[3] != 0.0 {
            if npc.max_hp == 5 {
                let defense = npc.base_defense() + 6;
                npc.max_hp = 25;
                npc.hp = 25;
                npc.defense_override = Some(defense);
                npc.damage_override = Some(20);
            }
            npc.ai_style_override = Some(3);
        }
    }
    // `:54064-54070` — flag12 = flag9|flag10 (the water critters): the port's
    // only member is the GoldFrog 445. `currentlyDrowning = wet && !flag12`
    // (`:54198`/`:54342`).
    let can_breath_under_water = npc.kind == NpcKind::GoldFrog;
    let currently_drowning = npc.wet && !can_breath_under_water;
    // I6-9 — `:54165-54236`: `flag17 && !flag5`. A scan hit escalates a
    // non-walking critter to the 120+Next(120) walk facing AWAY from the
    // nearer threat; a walking one re-faces the same way. a04-s145-2: the
    // arm is the shared [`danger_flee`] so the aiStyle-7 town critters run
    // the identical code off the same pre-stamped field.
    danger_flee(
        npc,
        world,
        num6,
        floor_x,
        can_breath_under_water,
        currently_drowning,
        rng,
    );
    if npc.ai[0] == 0.0 {
        // `:54248-54251` — the idle arm ticks `localAI[3]` down at its head,
        // before the flag10-wet branch (the `:54335-54338` decrement is
        // `ai[1]`); the walk arm keeps the hop-X latch / drowning cooldown
        // role (`:54644-54664`).
        if npc.local_ai[3] > 0.0 {
            npc.local_ai[3] -= 1.0;
        }
        // `:54257-54264` — flag10 (the GoldFrog; 361/687 unported) WET in
        // the idle arm queues the walk immediately: 200 + Next(500,700).
        if npc.kind == NpcKind::GoldFrog && npc.wet {
            npc.ai[0] = 1.0;
            npc.ai[1] = 200.0 + rng.next_range(500, 700) as f32;
            npc.ai[2] = 0.0;
            npc.local_ai[3] = 0.0;
            npc.net_update = true;
        } else {
        // `:54313-54316` - flag8 (the Mouse / GoldMouse) halves the idle X
        // first (W4-c9 merge).
        if matches!(npc.kind, NpcKind::Mouse | NpcKind::GoldMouse) {
            npc.vx *= 0.5;
        }
        // `:54313-54328` - the idle X deadband decay (±0.1 → 0).
        if npc.vx > 0.1 {
            npc.vx -= 0.1;
        } else if npc.vx < -0.1 {
            npc.vx += 0.1;
        } else {
            npc.vx = 0.0;
        }
        // `:54335-54338` — the idle countdown.
        if npc.ai[1] > 0.0 {
            npc.ai[1] -= 1.0;
        }
        // a04-s010-5 (a) — `:54344-54359`: a wet critter that will drown
        // (not a water kind) is kicked into the walk with the 200+Next(300)
        // (+ the TownCritter Next(200, 400)) duration. It runs AFTER the
        // idle countdown and BEFORE the walk-start roll, so the arm below
        // sees ai[1] > 0 and draws nothing.
        if currently_drowning
            && crate::npc_ai_town::drown_collision(world, npc.x, npc.y, w, h, true)
        {
            npc.ai[0] = 1.0;
            npc.ai[1] = 200.0 + rng.next_max(300) as f32;
            npc.ai[1] += rng.next_range(200, 400) as f32;
            npc.ai[2] = 0.0;
            npc.local_ai[3] = 0.0;
            npc.net_update = true;
        }
        // `:54344-54377` — idle → walk. The `:54339` `flag21` is initialised
        // true, and the `:54343` `GetWalkPrediction` returns
        // `avoidFalling = false` for EVERY TownCritter (`:56338-56345`), so
        // `:54366`'s `flag21 && !avoidFalling2` is always true: the walk start
        // is the only reachable arm and the `else` flip idle (`:54380-54382`)
        // is dead (it must not draw the 60+Next(120)).
        if npc.ai[1] <= 0.0 {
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
                // `:54366-54374` — the walk start: 200 + Next(300), then
                // (TownCritter) + Next(200, 400).
                npc.ai[0] = 1.0;
                npc.ai[1] = 200.0 + rng.next_max(300) as f32;
                npc.ai[1] += rng.next_range(200, 400) as f32;
                npc.ai[2] = 0.0;
                npc.local_ai[3] = 0.0;
                npc.net_update = true;
            }
        }
        }
        // `:54387-54411` — the wander bounds, OUTSIDE the dry/wet chain and
        // behind the vanilla weather gate: at night/rain/eclipse/slime rain
        // the block runs only when the critter rests on its home tile
        // (`is_in_a_good_resting_spot`). The `Next(80)` roll lives inside
        // the ±25-tile home window, exactly as `:54405-54407` (drawn before
        // the `localAI[3]` test — the flag gates only the flip).
        if !flag
            || crate::npc_ai_town::is_in_a_good_resting_spot(
                npc.kind.net_id(),
                npc.ai[0],
                npc.wet,
                world.day_time,
                num6,
                num7,
                floor_x,
                floor_y,
            )
        {
            if num6 < floor_x - 25 || num6 > floor_x + 25 {
                if npc.local_ai[3] == 0.0 {
                    if num6 < floor_x - 50 && npc.facing == -1 {
                        npc.facing = 1;
                        npc.net_update = true;
                    } else if num6 > floor_x + 50 && npc.facing == 1 {
                        npc.facing = -1;
                        npc.net_update = true;
                    }
                }
            } else if rng.next_max(80) == 0 && npc.local_ai[3] == 0.0 {
                npc.local_ai[3] = 200.0;
                npc.facing *= -1;
                npc.net_update = true;
            }
        }
    } else if npc.ai[0] == 1.0 {
        // a04-s010-5 (b) — `:54424-54438`: a drowning critter freezes the
        // walk timer; a dry one beyond the ±35-tile home band walking
        // OUTWARD drains it 5× faster before the plain decrement.
        let drowning_flag22 = currently_drowning
            && crate::npc_ai_town::drown_collision(world, npc.x, npc.y, w, h, true);
        if !drowning_flag22 {
            // `!homeless` rides `home.is_some()`; the field default is
            // false and critters never set it, so the guard is live for
            // every ported critter. The `tileDungeon` term (the tile under
            // the feet) has no dungeon critter in the port — folded open.
            if npc.home.is_some() && (num6 < floor_x - 35 || num6 > floor_x + 35) {
                if npc.x < (floor_x * 16) as f32 && npc.facing == -1 {
                    npc.ai[1] -= 5.0;
                } else if npc.x > (floor_x * 16) as f32 && npc.facing == 1 {
                    npc.ai[1] -= 5.0;
                }
            }
            npc.ai[1] -= 1.0;
        }
        // `:54440-54455` - walk -> idle: 300 + Next(300), then
        // (TownCritter) - Next(100); localAI[3] = 60 (the c9 faithful
        // draw order - the `:54447` subtraction; the d38 module's old
        // `60+Next(60)` cite was the sit/talk-state exit, a DIFFERENT AI_007 arm).
        if npc.ai[1] <= 0.0 {
            npc.ai[0] = 0.0;
            npc.ai[1] = 300.0 + rng.next_max(300) as f32;
            npc.ai[1] -= rng.next_max(100) as f32;
            npc.ai[2] = 0.0;
            npc.local_ai[3] = 60.0;
            npc.net_update = true;
        }
        // W4-c10 - `:54542-54551`: flag10 (the frogs 361/445/687) wet REPLACES
        // the walk ladder: still (|vx| < 0.05 && |vy| < 0.05) kicks
        // `vx += cap * 10 * direction`, else brakes ×0.9.
        if npc.kind == NpcKind::GoldFrog && npc.wet {
            if npc.vx.abs() < 0.05 && npc.vy.abs() < 0.05 {
                npc.vx += cap * 10.0 * npc.facing as f32;
            } else {
                npc.vx *= 0.9;
            }
        }
        // `:54553-54566` - the walk ladder: over-cap the grounded brake
        // (×0.8 both axes), under-cap accelerate toward direction, clamped.
        else if npc.vx < -cap || npc.vx > cap {
            if npc.vy == 0.0 {
                npc.vx *= 0.8;
                npc.vy *= 0.8;
            }
        } else if npc.vx < cap && npc.facing == 1 {
            npc.vx += accel;
            if npc.vx > cap {
                npc.vx = cap;
            }
        } else if npc.vx > -cap && npc.facing == -1 {
            npc.vx -= accel;
            // `:54563-54566` - the C#'s clamp is `if (velocity.X > num21)`,
            // the positive-side typo, so it never fires in this decrement
            // path; the over-cap `×0.8` brake above catches the overshoot.
            if npc.vx > cap {
                npc.vx = cap;
            }
        }
        npc.sprite_dir = npc.facing;
        // `:54709-54719` — the probe hop (tileSafely5/4/3 → -6f/-5f/-4.4f,
        // the flag15/avoidFalling3 tails stay folded; the flag8 turn and the
        // flag27/flag28 blocked tail are ported in the ladder). The two
        // ×1.2 boosts (`:54813-54820`) run only on the TAKEOFF tick, inside
        // the grounded gate — not on every rising tick: the wet boost first
        // (`:54813-54816`, any wet critter), then the TownCritter boost
        // (`:54817-54820`, the Mouse excluded by `!flag8`; a wet TownCritter
        // takes both, ×1.44 total).
        // a04-s010-11 — `:54644-54664`: the one-tick "did not move after the
        // hop" flip. `localAI[3]` is the X latched on the previous rising
        // tick (`:54808-54811`); a grounded tick at that same X means the hop
        // went straight up into a wall, so the critter flips and re-arms the
        // 180-tick hold (`num26`). The C# then clears the field: a drowning
        // critter clamps it to `num26` and counts it down (`:54650-54659`),
        // every other grounded tick resets it to -1 (`:54661-54663`) — the
        // 180 just written is therefore a one-tick latch value, not a
        // countdown (the port's idle arm no longer counts the field down,
        // `:345-349`). The latch itself is written at the end of the hop
        // ladder below.
        if npc.vy == 0.0 {
            if npc.local_ai[3] == npc.x {
                npc.facing *= -1;
                npc.net_update = true;
                npc.local_ai[3] = 180.0;
            }
            if drowning_flag22 {
                if npc.local_ai[3] > 180.0 {
                    npc.local_ai[3] = 180.0;
                }
                if npc.local_ai[3] > 0.0 {
                    npc.local_ai[3] -= 1.0;
                }
            } else {
                npc.local_ai[3] = -1.0;
            }
        }
        // The C# gates the whole ladder on the velocity pointing in the
        // facing direction (`:54709`), so a just-reversed critter does not
        // hop backwards on its first grounded tick (a04-s010-9).
        if npc.vy == 0.0
            && ((npc.vx < 0.0 && npc.facing == -1) || (npc.vx > 0.0 && npc.facing == 1))
        {
            if let Some(takeoff) = hop_velocity(world, npc, w, h) {
                npc.vy = takeoff;
                // `:54808-54811` — the takeoff tick latches the pre-move X, so
                // the next grounded tick can tell whether the hop actually
                // changed the column (`position.X == localAI[3]` above). The
                // source runs this inside the grounded block, i.e. only on the
                // tick the ladder sets `velocity.Y < 0` — not on every later
                // rising tick.
                if npc.vy < 0.0 {
                    npc.local_ai[3] = npc.x;
                }
                if npc.vy < 0.0 && npc.wet {
                    npc.vy *= 1.2;
                }
                if npc.vy < 0.0 && hop_boost {
                    npc.vy *= 1.2;
                }
                npc.net_update = true;
            }
        }
        // `:54852-54868` — the stuck-flip: `oldPosition == position &&
        // oldVelocity == velocity + gravity && !flag17 && localAI[2]++ >= 30`.
        // `flag17` folds to `critter_danger != 0`. The counter has NO reset in
        // the C# (it advances only on frozen ticks and is cleared only when
        // the flip fires); the compare is post-increment, so the flip lands on
        // the 31st frozen tick.
        let frozen = npc.old_x == npc.x
            && npc.old_y == npc.y
            && npc.old_vx == npc.vx
            && npc.old_vy == npc.vy + GRAVITY
            && npc.critter_danger == 0;
        if frozen {
            let reached = npc.local_ai[2] >= 30.0;
            npc.local_ai[2] += 1.0;
            if reached {
                npc.local_ai[2] = 0.0;
                npc.ai[0] = 1.0;
                npc.ai[1] = 200.0 + rng.next_max(300) as f32;
                npc.ai[1] += rng.next_range(200, 400) as f32;
                npc.ai[2] = 0.0;
                npc.facing *= -1;
                npc.vx *= -1.0;
                npc.net_update = true;
            }
        }
        // W4-c9 merge: the old tail countdown dropped - the faithful
        // `:54440-54455` countdown + exit moved to the block head
        // above (the C#'s own order).
    } else if npc.ai[0] == 8.0 {
        // a04-s010-6 — `:54893-54922`: the shared multi-state arm's state-8
        // row (the blocked-threat standoff the hop ladder's `flag28` enters):
        // the ×0.8 brake, the 60-tick re-arm while a threat is still flagged,
        // and the exit to idle with `60 + Next(60)` and
        // `localAI[3] = 30 + Next(60)`.
        npc.vx *= 0.8;
        npc.ai[1] -= 1.0;
        if npc.ai[1] < 60.0 && npc.critter_danger != 0 {
            npc.ai[1] = 180.0;
            npc.net_update = true;
        }
        if npc.ai[1] <= 0.0 {
            npc.ai[0] = 0.0;
            npc.ai[1] = 60.0 + rng.next_max(60) as f32;
            npc.ai[2] = 0.0;
            npc.local_ai[3] = 30.0 + rng.next_max(60) as f32;
            npc.net_update = true;
        }
    }
    // W4-c10 — `:55792-55830`: flag13 (the turtles + the frogs) wet tail —
    // the GoldFrog 445 is the port's only member. The ai[1] = 50 pin, the
    // wall/world-edge bounce (×−0.25), the waterline hover (−0.8 with the
    // −4 cap + the line-crossing clamp; above the line the vy min-clamp)
    // and the no-water −0.2 drift.
    if npc.kind == NpcKind::GoldFrog && npc.wet {
        npc.ai[1] = 50.0; // `:55796` — flag10's pin.
        let (cx, cy) = npc.center();
        let col = (cx / 16.0) as i32;
        // `:55800-55805` — collideX or the 5-tile world margins.
        if npc.collide_x
            || (col < 5 && npc.facing == -1)
            || (col > world.width - 5 && npc.facing == 1)
        {
            npc.facing *= -1;
            npc.vx *= -0.25;
            npc.net_update = true;
        }
        // `:55806-55824` — GetWaterLine at the truncated centre tile
        // (`Center.ToTileCoordinates()`, the >>4 floor — the port's
        // positive-coordinate world folds it onto the /16 truncation).
        if let Some(line) = crate::collision::get_water_line(world, col, (cy as i32) >> 4) {
            let num90 = cy + 1.0;
            if cy > line {
                npc.vy -= 0.8;
                if npc.vy < -4.0 {
                    npc.vy = -4.0;
                }
                if num90 + npc.vy < line {
                    npc.vy = line - num90;
                }
            } else {
                npc.vy = npc.vy.min(line - num90);
            }
        } else {
            npc.vy -= 0.2;
        }
    }
    // The generic gravity + tile-collision integration (`NPC.UpdateNPC`'s
    // tail, `:91614` -> `:91704-91711`, `:93820-93827` — the critters have
    // `noTileCollide = noGravity = false`). `UpdateNPC_UpdateGravity`
    // (`:92134-92212`) is depth-scaled (`num2` 0.25..1) and wet-aware
    // (water 0.2/cap 7, honey 0.1/cap 4, shimmer 0.15/cap 5.5), with the
    // aiStyle-7 `ai[0] == 25` zero; `apply_depth_gravity` is the port.
    npc.apply_depth_gravity(world);
    // `NPC.cs:92605`/`:93820-93827` — the pre-move oldVelocity/oldPosition
    // stamps the next tick's stuck-flip test reads (the critter path owns
    // its own integration, so it must latch them here), and the collide
    // flags reset before the move.
    npc.old_vx = npc.vx;
    npc.old_vy = npc.vy;
    npc.old_x = npc.x;
    npc.old_y = npc.y;
    npc.collide_x = false;
    npc.collide_y = false;
    let nx = npc.x + npc.vx;
    if !crate::player::collides_rect(world, nx, npc.y, w, h) {
        npc.x = nx;
    } else {
        npc.vx = 0.0;
    }
    let ny = npc.y + npc.vy;
    if !crate::player::collides_rect(world, npc.x, ny, w, h) {
        npc.y = ny;
        npc.on_ground = false;
    } else if npc.vy > 0.0 {
        let ty = ((ny + h) / TILE_PX).floor() as i32;
        npc.y = ty as f32 * TILE_PX - h;
        npc.vy = 0.0;
        npc.on_ground = true;
    } else {
        npc.vy = 0.0;
    }
    // `NPC.cs:93880-93887` — `Collision_MoveWhileDry` latches `collideX` /
    // `collideY` when the tile collision changed that axis' velocity (the
    // GoldFrog wet wall bounce `:55800-55805` reads `collideX` next tick).
    npc.collide_x = npc.old_vx != npc.vx;
    npc.collide_y = npc.old_vy != npc.vy;
}

/// The `:54709-54788` probe-hop ladder: `tileSafely5` (two rows above the
/// feet, plus `tileSafely4` for a short body, `:54668`/`:54713`) → -6f,
/// `tileSafely4` → -5f, the sunken `tileSafely3` → -4.4f. Each tier also
/// requires the `SolidTilesVersatile`/`SolidTiles` clearance pair. On a
/// blocked tier the C# arms `flag27` (turn around: `direction *= -1;
/// velocity.X *= -1f`, `:54797-54802`) and, on the `flag17` threat arm,
/// `flag28` (the state-8 standoff, `:54789-54796`); both are applied after
/// the ladder by [`apply_hop_flags`]. The `flag8` turn (`:54720-54728`) is
/// ported inline; the `flag15`/`avoidFalling3` tier tails stay folded; the
/// takeoff tiers are the reachable movement. a04-s010-8: the clearance pair
/// calls the shared `npc_ai_town::solid_tiles_versatile` (the C#
/// `num24 - direction*2, num24 - direction` bounds are passed unreversed, so
/// the versatile swap is the correct wrapper) instead of a third copy of
/// `Collision.SolidTiles`.
fn hop_velocity(world: &World, npc: &mut Npc, w: f32, h: f32) -> Option<f32> {
    let dir = npc.facing;
    let col = ((npc.x + w * 0.5 + 15.0 * dir as f32) / 16.0) as i32;
    let row = ((npc.y + h - 16.0) / 16.0) as i32;
    let solid = |c: i32, r: i32| {
        world.tile(c, r).is_some_and(|t| {
            t.active()
                && !t.inactive()
                && tr_core::tiledata::TILE_SOLID.has(t.kind)
                && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
        })
    };
    // `WorldGen.SolidTile(int, int)` (`:54722`): the same `Tile.nactive` test
    // but `Main.tileSolid` ONLY — a solid-top tile (platform) counts. This is
    // deliberately NOT the `Collision.SolidTiles` predicate above, which
    // excludes `tileSolidTop` (`Collision.cs:3455-3488`).
    let worldgen_solid = |c: i32, r: i32| {
        world.tile(c, r).is_some_and(|t| {
            t.active()
                && !t.inactive()
                && (tr_core::tiledata::TILE_SOLID.has(t.kind)
                    || tr_core::tiledata::TILE_SOLID_TOP.has(t.kind))
        })
    };
    // `:54668` — flag26: a short body (height/16 < 3) also needs tileSafely4.
    let short_body = (h as i32) / 16 < 3;
    // `:54064` — flag8 (the Mouse / GoldMouse): their blocked tier takes the
    // `:54720-54728` turn (now ported below) instead of the state-8 standoff.
    // The probe is `WorldGen.SolidTile`, so a platform ahead counts.
    let flag8 = matches!(npc.kind, NpcKind::Mouse | NpcKind::GoldMouse);
    // `:54711-54712` — the two blocked-tier flags the tail applies
    // (`:54789-54802`). `flag25` is false for critters (`isLikeATownNPC` is
    // `townNPC`, `NPC.cs:6887-6897`), so `!flag25` always holds.
    let mut flag27 = false;
    let mut flag28 = false;
    if solid(col, row - 2) && (!short_body || solid(col, row - 1)) {
        // `:54715` — the clearance pair.
        if !crate::npc_ai_town::solid_tiles_versatile(world, col - dir * 2, col - dir, row - 5, row - 1)
            && !crate::npc_ai_town::solid_tiles_versatile(world, col, col, row - 5, row - 3)
        {
            return Some(-6.0);
        }
        // a04-s010-6/a04-s010-10 — `:54720-54737`: the blocked first tier.
        // The Mouse/GoldMouse (flag8) turns and stops only when the cell
        // ahead of its CENTRE is solid (`:54720-54728`); the other critters
        // arm `flag28` + `flag27` on the `flag17` threat arm (`:54729-54733`)
        // or `flag27` alone (`:54734-54737`, `!flag25` always true).
        if flag8 {
            let center_col = ((npc.x + w * 0.5) / 16.0) as i32;
            let center_row = ((npc.y + h * 0.5) / 16.0) as i32;
            if worldgen_solid(center_col + dir, center_row) {
                npc.facing *= -1;
                npc.vx = 0.0;
                npc.net_update = true;
            }
        } else if npc.critter_danger != 0 {
            flag28 = true;
            flag27 = true;
        } else {
            flag27 = true;
        }
        apply_hop_flags(npc, flag27, flag28);
        return None;
    } else if solid(col, row - 1) {
        // `:54743` — the one-shorter wall: -5f.
        if !crate::npc_ai_town::solid_tiles_versatile(world, col - dir * 2, col - dir, row - 4, row - 1)
            && !crate::npc_ai_town::solid_tiles_versatile(world, col, col, row - 4, row - 2)
        {
            return Some(-5.0);
        }
        // `:54746-54754` — the second tier's blocked arm (no flag8 special
        // case in the C#): danger -> flag28 + flag27, else flag27.
        if npc.critter_danger != 0 {
            flag28 = true;
            flag27 = true;
        } else {
            flag27 = true;
        }
        apply_hop_flags(npc, flag27, flag28);
        return None;
    } else if npc.y + h - row as f32 * 16.0 > 20.0
        && worldgen_solid(col, row)
        && !world
            .tile(col, row)
            .is_some_and(|t| matches!(t.slope(), 1 | 2))
    {
        // `:54756` — the sunken-floor hop: -4.4f. `Main.tileSolid[...]` is the
        // `worldgen_solid` predicate (a platform / solid-top tile counts; the
        // C# only excludes `topSlope()` tiles, not `tileSolidTop`).
        if !crate::npc_ai_town::solid_tiles_versatile(world, col - dir * 2, col, row - 3, row - 1) {
            return Some(-4.4);
        }
        // `:54763-54771` — the third tier's blocked arm, same shape.
        if npc.critter_danger != 0 {
            flag28 = true;
            flag27 = true;
        } else {
            flag27 = true;
        }
        apply_hop_flags(npc, flag27, flag28);
        return None;
    }
    None
}

/// `NPC.cs:54789-54802` — the hop ladder's blocked tail. `flag28` stops the
/// critter and enters the state-8 standoff (`keepwalking3 = false`,
/// `velocity.X = 0f`, `ai[0] = 8f`, `ai[1] = 240f`, `netUpdate = true`), then
/// `flag27` flips `direction`, negates `velocity.X` and re-arms `netUpdate`.
/// The `flag17` arms set BOTH flags (`:54729-54733`/`:54746-54750`/
/// `:54763-54767`), so a blocked threatened critter enters state 8 AND turns
/// (from `vx = 0` the negation stays 0); a plain turn sets only `flag27`.
fn apply_hop_flags(npc: &mut Npc, flag27: bool, flag28: bool) {
    if flag28 {
        enter_state8(npc);
    }
    if flag27 {
        npc.facing *= -1;
        npc.vx *= -1.0;
        npc.net_update = true;
    }
}

/// `NPC.cs:54789-54796` — the blocked-threat stop-and-turn entry (`flag28`):
/// stop, switch `ai[0]` to the state-8 standoff and arm its 240-tick timer.
/// The paired `flag27` direction/velocity flip is [`apply_hop_flags`].
fn enter_state8(npc: &mut Npc) {
    npc.vx = 0.0;
    npc.ai[0] = 8.0;
    npc.ai[1] = 240.0;
    npc.net_update = true;
}

#[cfg(test)]
mod tests {
    //! W4-d38 — tests-as-code, WRITTEN NOT RUN (code-only mode). Every
    //! constant pins to its C# literal (`NPC.cs:54488-54868`).                 
    use super::*;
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
