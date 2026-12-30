//! The aiStyle-8 caster family — `NPC.AI()`'s `if (this.aiStyle == 8)` block
//! (`NPC.cs:20887-21471`). Despite the task slug ("bat/flyer family"), the C#'s
//! aiStyle 8 is the **teleporting caster** machine — the bats (49/51/60) ride
//! aiStyle 14 (`NPC.cs:22980`, the port's `update_cave_bat`); the style axis is
//! the C#'s dispatch key, so this module owns style 8:
//!
//! * type 24 Fire Imp (`SetDefaults` `NPC.cs:9118-9132`),
//! * type 29 Goblin Sorcerer (`:15726-15738`),
//! * type 32 Dark Caster (`:9161-9174`),
//! * type 45 Tim (`:9362-9375`),
//! * type 172 Rune Wizard (`:11194-11207`, W4-g5),
//! * type 533 Desert Djinn (`:15014-15027`),
//! * type 693 Librarian Skeleton (`:17767-17780`, W4-g5),
//! * types 281-286 the hardmode dungeon casters (`:12680-12763`) — the
//!   d38 branch's claim (pushed, unmerged).
//!
//! The seam (S1-D-3, code-only mode): `Npc::update_caster` (`npc.rs`, the
//! kind-dispatched arm — it also carries the Poltergeist aiStyle-22 stand-in)
//! folds the port's `caster_counter`/`cast_windup` mirrors into `ai[0]`/`ai[1]`,
//! runs `ai_style_8_step`, folds them back out and drains the shoot intent into
//! `wants_sphere`. Every other dispatch arm stays byte-identical.
//!
//! RNG order is by construction — W4-g5 DRAW-PARITY (the W4-d128 census's
//! coordinated parity commit, policy A: every ARM-LEVEL `Main.rand` draw is
//! consumed at its exact C# position; the `Dust.NewDust` INTERNAL draws stay
//! the dust task's documented skip, S1-E-1). Per tick, in C# order:
//!
//! 1. The teleport-arrival bursts (`:20933-21000` departure + `:21010-21077`
//!    arrival, W4-d52 wiring both through the live `DustPool`): types 29/45
//!    pass `Next(1, 3)` as the scale ARGUMENT 50× per burst — the draw
//!    happens even when `NewDust` culls — two bursts = exactly 100 draws on
//!    the arrival tick; every other ported type's bursts draw 0.
//! 2. The teleport search (`:19000-19001`): 2 draws per attempt (X then Y),
//!    ≤100 attempts; the >2000-px Manhattan bail draws NOTHING. The radius
//!    is the C# DEFAULT 20 for EVERY type (`:18985`/`:21183` — `num91` is
//!    only the post-teleport windup, the W4-d128 L1 fix). The 693's book
//!    search (`:19057-19133`, W4-g5) runs FIRST: one `Next(2)` direction
//!    seed + ≤100 X-then-Y pairs (`Next(target ± 30)`), the >125-tile
//!    Euclidean bail draws NOTHING.
//! 3. The Djinn volley search (`:21223-21246`, W4-f42's shared
//!    `npc_ai_caster::djinn_curse_search`): on the `% 30 == 0 && / 30 < 5`
//!    windup ticks (ai[1] = 120/90/60/30/0 AFTER the decrement), 2 draws per
//!    iteration (X then Y), ≤50 iterations, early-exit on the first accepted
//!    tile; the >2000-px length gate draws NOTHING.
//! 4. The shoot ticks (W4-g5): the 172's shadow beam (`:21351-21365`) draws
//!    two `Next(-10, 11)` aim jitters (X then Y); the 693's book shot
//!    (`:21335-21349`) draws `Next(bookCount)` on a found book OR two
//!    `NextFloat` (the NextVector2Circular angle + radius) on the fallback.
//! 5. The ambient tail gates (`:21371-21470`, W4-d52): 29/45 `Next(5)` every
//!    tick, 32 `Next(3)` every tick, the else group (24) `Next(6)` every
//!    tick, the 281-286 arms `Next(2)` every tick (`:21424`/`:21433`/
//!    `:21444`), 533 draws NOTHING (light only), the 693 draws NOTHING (the
//!    ai[0]-scaled light, `:21393-21400`), the 172 draws `Next(255)` per
//!    alpha-dust iteration (1, or 2 at alpha 255, `:21402-21420`).
//!
//! Every ported kind's arm is wired (the dust arms own their draws). This is
//! the deliberate ONE-TIME stream shift the W4-d128 plan mandates — the
//! golden outputs re-bless at the verification gate (ANALYSIS "The caster
//! aiStyle-8 draw-parity (W4-g5)").

use crate::npc::{Npc, NpcKind};
use crate::npc_target::{session_candidate_for, target_closest};
use crate::player::Player;
use tr_core::UnifiedRandom;
use tr_core::World;
use tr_core::TILE_PX;

/// The one live player slot as the teleport search's telefrag gate sees it
/// (`NPC.cs:19030-19045` loops `Main.player`; the port has one session
/// player). Carries the velocity for the C#'s ±20-tick prediction rect
/// (`:18991`/`:19036`).
#[derive(Clone, Copy, Debug)]
pub struct TelefragPlayer {
    /// `player.Hitbox` — `(int)position.X/Y`, 20×42 (`Player.cs`'s box).
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
    /// `player.velocity` — the `num4 = 20f` extrapolation (`:18991`).
    pub vx: f32,
    pub vy: f32,
    /// `player.active && !player.dead` (`:19033`) — a dead player does
    /// not block the spot.
    pub dead: bool,
}

impl TelefragPlayer {
    /// The session player's box + velocity (the port's stock 20×42 hitbox).
    pub fn from_player(p: &Player) -> Self {
        Self {
            x: p.x,
            y: p.y,
            // `player.Hitbox` = live `width`/`height` (`Entity.cs:171-183`'s
            // Rectangle), not the stock 20x42 constants — mounts and
            // transformations resize the live fields.
            width: p.width as i32,
            height: p.height as i32,
            vx: p.vx,
            vy: p.vy,
            dead: p.dead,
        }
    }
}

/// `Main.wallDungeon` (`Main.cs:10882-10892`): walls 7/8/9/94-99.
const WALL_DUNGEON: [u16; 9] = [7, 8, 9, 94, 95, 96, 97, 98, 99];

/// The C#'s type-32 / 281-286 / 693 group (`NPC.cs:19008`) — the teleport
/// spot must sit in front of a dungeon wall unless Skeletron is alive.
/// W4-g5 RETIRE: the 693 joins (the phases-4-6 draft landed the kind but
/// left it out of this match — the fallback search teleported anywhere;
/// d43 batch-12's row carried the gate, keep-one merges onto THIS arm).
/// The 281-286 arms are the d38 branch's claim (its tip extends this
/// match with the six hardmode kinds — the merger unions the lists).
fn dungeon_wall_gated(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::DarkCaster
            // W4-d38 — the hardmode dungeon casters join the type-32/281-286/
            // 693 group (`NPC.cs:19008`): the teleport spot must sit in front
            // of a dungeon wall unless Skeletron is alive.
            | NpcKind::RaggedCaster
            | NpcKind::RaggedCasterOpenCoat
            | NpcKind::Necromancer
            | NpcKind::NecromancerArmored
            | NpcKind::DiabolistRed
            | NpcKind::DiabolistWhite
            // W4-g5 — the LibrarianSkeleton (693) joins the dungeon-wall group
            // (`NPC.cs:19008`; the keep-one absorbed its d43 gate).
            | NpcKind::LibrarianSkeleton
    )
}

/// `Collision.SolidTiles(startX, endX, startY, endY)`
/// (`Collision.cs:3468-3501`): out of bounds = solid; a tile counts when
/// `active() && !inActive() && tileSolid[type] && !tileSolidTop[type]`.
fn solid_tiles(world: &World, start_x: i32, end_x: i32, start_y: i32, end_y: i32) -> bool {
    if start_x < 0 || end_x >= world.width || start_y < 0 || end_y >= world.height - 40 {
        return true;
    }
    for i in start_x..=end_x {
        for j in start_y..=end_y {
            if let Some(t) = world.tile(i, j) {
                if t.active()
                    && t.flags & tr_core::tile::FLAG_INACTIVE == 0
                    && tr_core::tiledata::TILE_SOLID.has(t.kind)
                    && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
                {
                    return true;
                }
            }
        }
    }
    false
}

/// `NPC.AI_AttemptToFindTeleportSpot` (`NPC.cs:18985-19055`), the aiStyle-8
/// call shape (`:21183` passes ONLY `(destination, num89, num90)` —
/// `rangeFromTargetTile` takes its DEFAULT **20** for EVERY type (W4-g5,
/// the W4-d128 L1 fix: `num91` is only the post-teleport windup,
/// `:21187`); the other parameters at their defaults — telefrag 5 tiles,
/// fluff 1, not centered, not in air).
///
/// Per attempt: one X draw then one Y draw (`Main.rand.Next` at
/// `:19000`/`:19001` — the ONLY two draws this machine makes), the column
/// scanned downward from the drawn Y. Every rejection before the telefrag
/// test `continue`s the scan (`:19005`, `:19021`, `:19026`); only the
/// telefrag check ends the attempt — chosen or not (the `break` at
/// `:19051` sits outside the `flag2` test).
///
/// `skeletron_alive` is `NPC.AnyNPCs(35)` (`:19010`) — the port passes the
/// sim's live-head mirror (`world.skeletron_head_present`, false with no
/// live head). B-1 fix: the old `skeletron_red_hat` stand-in read the
/// hands count out of `ai[3]` (a live head with one hand read alive but a
/// two-hand head did not); the count now rides its own World mirror and
/// this gate reads presence directly.
pub fn attempt_find_teleport_spot(
    world: &World,
    rng: &mut UnifiedRandom,
    kind: NpcKind,
    self_center: (f32, f32),
    target_tile: (i32, i32),
    radius: i32,
    player: &TelefragPlayer,
    skeletron_alive: bool,
) -> Option<(i32, i32)> {
    // `:18987-18988` — `(int)base.Center.X / 16` (truncate, then divide).
    let num = self_center.0 as i32 / 16;
    let num2 = self_center.1 as i32 / 16;
    // `:18992-18996` — beyond 2000 Manhattan px the attempt counter starts
    // at 100: the while condition fails immediately, no draws at all.
    let mut attempts = 0;
    if (num * 16 - target_tile.0 * 16).abs() + (num2 * 16 - target_tile.1 * 16).abs() > 2000 {
        attempts = 100;
    }
    while attempts < 100 {
        attempts += 1;
        // The two `Main.rand.Next` draws, X first then Y (`:19000-19001`).
        let x = rng.next_range(target_tile.0 - radius, target_tile.0 + radius + 1);
        let y_start = rng.next_range(target_tile.1 - radius, target_tile.1 + radius + 1);
        let mut i = y_start;
        while i < target_tile.1 + radius {
            // `:19003-19006` — the self box / the inactive skip continue.
            // `nactive()` (`Tile.cs:240-247`) is active-and-not-actuated.
            if (i >= num2 - 1 && i <= num2 + 1 && x >= num - 1 && x <= num + 1)
                || !world
                    .tile(x, i)
                    .is_some_and(|t| t.active() && !t.inactive())
            {
                i += 1;
                continue;
            }
            let mut ok = true;
            // `:19008-19018` — the dungeon-wall gate for 32/281-286/693
            // (else the lava check on the tile ABOVE the floor: C#'s
            // `Tile.lava()` tests ONLY the liquid-kind bits
            // `(bTileHeader & 0x60) == 32` (`Tile.cs:345-348`), never the
            // liquid amount — a drained lava tile still reads true).
            if dungeon_wall_gated(kind)
                && !world
                    .tile(x, i - 1)
                    .is_some_and(|t| WALL_DUNGEON.contains(&t.wall))
            {
                if !skeletron_alive {
                    ok = false;
                }
            } else if world
                .tile(x, i - 1)
                .is_some_and(|t| t.liquid_kind() == tr_core::tile::LiquidKind::Lava)
            {
                ok = false;
            }
            // `:19019-19022` — the gate/solid rejection CONTINUES the scan
            // (the C#'s `continue` at `:19021`), the floor itself must be
            // tileSolid.
            if !ok
                || !world
                    .tile(x, i)
                    .is_some_and(|t| tr_core::tiledata::TILE_SOLID.has(t.kind))
            {
                i += 1;
                continue;
            }
            // `:19023-19027` — the body space: `SolidTiles(x-1, x+1, i-4,
            // i-1)` must be false (fluff 1, not centered); blocked CONTINUES.
            if solid_tiles(world, x - 1, x + 1, i - 4, i - 1) {
                i += 1;
                continue;
            }
            // `:19028-19045` — the telefrag rect: the floor tile's 16×16
            // box inflated by 5 tiles (80 px), tested against the player's
            // hitbox UNION its ±(int)(velocity * 20) displaced copy
            // (`Modified` + `Rectangle.Union`, `Utils.cs:1667-1670`).
            // A dead player is skipped (`:19033`).
            let rect = (x * 16 - 80, i * 16 - 80, 176, 176);
            let mut blocked = false;
            if !player.dead {
                let hx = player.x as i32;
                let hy = player.y as i32;
                let dx = (player.vx * 20.0) as i32;
                let dy = (player.vy * 20.0) as i32;
                let ux = hx.min(hx + dx);
                let uy = hy.min(hy + dy);
                let uw = player.width + dx.abs();
                let uh = player.height + dy.abs();
                blocked = ux < rect.0 + rect.2
                    && rect.0 < ux + uw
                    && uy < rect.1 + rect.3
                    && rect.1 < uy + uh;
            }
            if !blocked {
                // `:19046-19050` — chosen.
                return Some((x, i));
            }
            // `:19051` — the telefrag reject ends the attempt either way.
            break;
        }
    }
    None
}

/// The aiStyle-8 step's outcome: the sphere/imp spawn intent the caller
/// drains into `wants_sphere` (kind, bottom-centre X, bottom-centre Y, the
/// Water Sphere's `ai[3]` red-hat payload).
#[derive(Clone, Copy, Debug)]
pub struct CasterShot {
    pub kind: NpcKind,
    pub x: f32,
    pub y: f32,
    pub ai3: f32,
}

/// The teleport-arrival dust bursts' ARM-LEVEL draws (`NPC.cs:20933-21000`
/// departure, `:21010-21077` arrival, W4-g5 draw-parity): types 29/45 pass
/// `Main.rand.Next(1, 3)` as the scale argument 50× per burst — the draw
/// happens even when `NewDust` culls. Every other ported type's burst arms
/// use constant scales (0 draws). The `NewDust` internals stay the dust
/// task's documented skip (policy A, ANALYSIS "The caster aiStyle-8
/// draw-parity (W4-g5)").
/// Compatibility seam for the pre-dust draw-parity witnesses: runs the
/// 6-argument live step with a throwaway empty pool (the argument draws are
/// unchanged, so the RNG stream the witnesses replay is the same one).
fn ai_style_8_step_draws(npc: &mut Npc, world: &World, player: &Player, rng: &mut UnifiedRandom) {
    let mut dust = tr_core::particles::DustPool::new();
    let ctx = tr_core::particles::SpawnCtx {
        game_menu: false,
        game_paused: false,
        generating: false,
        screen_position: glam::Vec2::ZERO,
        screen_size: glam::Vec2::new(world.width as f32 * TILE_PX, world.height as f32 * TILE_PX),
        max_dust_to_draw: 6000,
    };
    ai_style_8_step(npc, world, player, rng, &mut dust, &ctx);
}

fn teleport_burst_draws(rng: &mut UnifiedRandom, kind: NpcKind) {
    if matches!(kind, NpcKind::GoblinSorcerer | NpcKind::Tim) {
        for _ in 0..50 {
            let _ = rng.next_range(1, 3); // `:20937` / `:21014`
        }
    }
}

/// `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`): `(int)v >> 4` —
/// truncate toward zero FIRST, then arithmetic-shift (negative coords
/// floor, unlike the plain `/16`). The Djinn volley's tile points
/// (`NPC.cs:21210-21211`) ride it, NOT the teleport call's `/16`.
fn to_tile(v: f32) -> i32 {
    (v as i32) >> 4
}

/// `NPC.AI_AttemptToFindTeleportSpotNearBooks_SearchWall`
/// (`NPC.cs:19135-19182`): the vertical book scan. Steps `y` by ±1 until
/// a solid tile stops it; a `TileID.Books` (50) tile whose 16×16 box
/// inflated 80 misses every live player's telefrag union is the chosen
/// book. Returns `(book tile, out_of_bounds)`.
fn book_search_wall(
    world: &World,
    x: i32,
    y: i32,
    downwards: bool,
    player: &TelefragPlayer,
) -> (Option<(i32, i32)>, bool) {
    let step = if downwards { 1 } else { -1 };
    let mut y = y;
    loop {
        y += step;
        if y < 0 || y >= world.height {
            return (None, true); // out of bounds
        }
        let tile = world.tile(x, y);
        // `:19151-19155` — a non-book tile continues the scan.
        if !tile.is_some_and(|t| t.active() && t.kind == 50) {
            // `:19180` — the while condition: a solid tile stops the scan.
            if tile.is_some_and(|t| t.active() && tr_core::tiledata::TILE_SOLID.has(t.kind)) {
                return (None, false);
            }
            continue;
        }
        // `:19156-19172` — the telefrag union (the shared attempt's shape).
        let rect = (x * 16 - 80, y * 16 - 80, 176, 176);
        let mut blocked = false;
        if !player.dead {
            let hx = player.x as i32;
            let hy = player.y as i32;
            let dx = (player.vx * 20.0) as i32;
            let dy = (player.vy * 20.0) as i32;
            let ux = hx.min(hx + dx);
            let uy = hy.min(hy + dy);
            let uw = player.width + dx.abs();
            let uh = player.height + dy.abs();
            blocked = ux < rect.0 + rect.2
                && rect.0 < ux + uw
                && uy < rect.1 + rect.3
                && rect.1 < uy + uh;
        }
        if blocked {
            return (None, false); // `:19173-19175` — the break
        }
        return (Some((x, y)), false); // `:19177-19178` — the chosen book
    }
}

/// `NPC.AI_AttemptToFindTeleportSpotNearBooks` (`NPC.cs:19057-19133`):
/// the 693's book teleport. The >125-tile Euclidean bail draws NOTHING;
/// otherwise one `Next(2)` seeds the scan direction, then ≤100 attempts
/// of an X-then-Y pair (`Next(target ± maxRange)`). Each attempt scans
/// horizontally for a solid tile, then vertically (down, then up) for a
/// book; the chosen destination is `(bookX - direction, bookY + 1)`.
fn attempt_find_teleport_spot_near_books(
    world: &World,
    rng: &mut UnifiedRandom,
    self_center: (f32, f32),
    target_tile: (i32, i32),
    max_range: i32,
    player: &TelefragPlayer,
) -> Option<(i32, i32)> {
    // `:19060-19061` — `(int)Center.X / 16` (truncate, then int /16).
    let num = self_center.0 as i32 / 16;
    let num2 = self_center.1 as i32 / 16;
    // `:19062-19067` — the >125-tile Euclidean bail draws NOTHING.
    let dx = (num - target_tile.0) as f32;
    let dy = (num2 - target_tile.1) as f32;
    if (dx * dx + dy * dy).sqrt() > 125.0 {
        return None;
    }
    // `:19068` — one Next(2) seeds the direction (±1).
    let mut direction = rng.next_max(2) * 2 - 1;
    for _ in 0..100 {
        // `:19071-19072` — X first, then Y.
        let mut x = rng.next_range(target_tile.0 - max_range, target_tile.0 + max_range + 1);
        let y = rng.next_range(target_tile.1 - max_range, target_tile.1 + max_range + 1);
        // `:19073-19076` — out of world: the whole attempt returns false.
        if x < 0 || x >= world.width || y < 0 || y >= world.height {
            return None;
        }
        // `:19077-19081` — the tile must be in front of a dungeon wall
        // and not active.
        let tile = world.tile(x, y);
        if !tile.is_some_and(|t| WALL_DUNGEON.contains(&t.wall))
            || tile.is_some_and(|t| t.active())
        {
            continue;
        }
        direction *= -1; // `:19082`
        // `:19083-19101` — the horizontal scan for a solid tile.
        let x_min = (target_tile.0 - max_range).max(0);
        let x_max = (target_tile.0 + max_range).min(world.width - 1);
        let mut out_of_bounds = false;
        loop {
            x += direction;
            if x < x_min || x > x_max {
                out_of_bounds = true;
                break;
            }
            if world.tile(x, y).is_some_and(|t| {
                t.active() && tr_core::tiledata::TILE_SOLID.has(t.kind)
            }) {
                break;
            }
        }
        if out_of_bounds {
            continue;
        }
        x -= direction; // `:19102`
        // `:19103-19118` — the downward book scan. The while loops while
        // SearchWall returns a book; the self-box skip re-scans from the
        // book's y. The scan's out-of-bounds continues the outer for.
        let mut scan_y = y;
        let mut down_oob = false;
        loop {
            let (book, oob) = book_search_wall(world, x, scan_y, true, player);
            match book {
                Some((bx, by)) => {
                    // `:19106-19110` — the self-box skip continues the scan.
                    if (bx as f32 - num as f32).abs() <= 1.0
                        && (by as f32 - num2 as f32).abs() <= 1.0
                    {
                        scan_y = by;
                        continue;
                    }
                    // `:19111-19113` — the destination is (bookX - dir, bookY + 1).
                    return Some((bx - direction, by + 1));
                }
                None => {
                    down_oob = oob;
                    break; // the scan ended (no book / blocked / oob)
                }
            }
        }
        if down_oob {
            continue; // `:19115-19118`
        }
        // `:19119-19130` — the upward book scan (the same shape).
        scan_y = y;
        loop {
            let (book, _oob) = book_search_wall(world, x, scan_y, false, player);
            match book {
                Some((bx, by)) => {
                    if (bx as f32 - num as f32).abs() <= 1.0
                        && (by as f32 - num2 as f32).abs() <= 1.0
                    {
                        scan_y = by;
                        continue;
                    }
                    return Some((bx - direction, by + 1));
                }
                None => break,
            }
        }
    }
    None
}

/// `NPC.AI_FindNearbyBook` (`NPC.cs:63054-63110`): the 693's book shot
/// search. Collects `TileID.Books` (50) tiles in the
/// `searchPosition + (searchWidth, searchHeight)` box (row-major) into
/// the C#'s fixed `Point[20]` (`NPC.cs:6615`/`:63058`), then picks one
/// via `Next(count)`. Returns the chosen book tile.
///
/// A02-0051: deliberate deviation from the C# fault. The C# 20-book cap
/// breaks only the INNER x-loop (`:63089-63092`), so the outer y-loop keeps
/// scanning and a 21st book writes `nearbyBooks[20]` (IndexOutOfRange /
/// Rust panic). The port ends the whole scan at 20 books instead: the
/// candidate set is still the first 20 books in row-major order, so
/// `Next(count)` and the RNG draws match C# for every non-faulting world.
fn find_nearby_book(
    world: &World,
    search: (i32, i32),
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
) -> Option<(i32, i32)> {
    // `:63060-63063` — the clamped search box.
    let x0 = search.0.max(0);
    let x1 = (search.0 + width).min(world.width);
    let y0 = search.1.max(0);
    let y1 = (search.1 + height).min(world.height);
    // `:63057-63059` — `Point[20]` + its `num2` cursor (`_nearbyBooks`).
    let mut books = [(0i32, 0i32); 20];
    let mut count = 0usize;
    // `:63067-63094` — the row-major collection capped at 20 books
    // (A02-0051: the cap ends both loops instead of the C# `break` of the
    // inner loop only, which would fault on a 21st book).
    'scan: for y in y0..y1 {
        for x in x0..x1 {
            if world.tile(x, y).is_some_and(|t| t.active() && t.kind == 50) {
                // `:63088` — `nearbyBooks[num2++] = new Point(j, i)`.
                let Some(slot) = books.get_mut(count) else {
                    break 'scan;
                };
                *slot = (x, y);
                count += 1;
                if count >= 20 {
                    break 'scan; // `:63089-63092` — the cap
                }
            }
        }
    }
    // `:63104-63108` — the pick: Next(count).
    if count == 0 {
        return None;
    }
    let idx = rng.next_max(count as i32) as usize;
    Some(books[idx])
}

/// The whole `if (this.aiStyle == 8)` block (`NPC.cs:20887-21471`) for the
/// ported kinds. State rides `npc.ai[0]` (the cycle counter), `npc.ai[1]`
/// (the windup countdown), `npc.ai[2]`/`ai[3]` (the pending teleport tile —
/// consumed on the NEXT tick, `:20925-21078`). The caller folds its
/// `caster_counter`/`cast_windup` mirrors into `ai[0]`/`ai[1]` around this.
///
/// Order is vanilla: the red-hat latch (`:20889-20898`), `TargetClosest`
/// (`:20899` — the shared `npc_target` helper), the 0.93 stand decay
/// (`:20901-20905`), the 500 init (`:20906-20913`), the pending-teleport
/// placement (`:20925-21078`, dust wired), `ai[0]++` (`:21079`), the
/// firing-distance gate (`:21092`), the per-type triggers (`:21097-21168`),
/// the 650 wrap + teleport attempt (`:21169-21198`), the windup countdown +
/// the shoot (`:21199-21370`). The generic gravity + `UpdateCollision`
/// (`:91704-91732`) runs AFTER the AI returns in `NPC.UpdateNPC`; the port
/// applies it here at the tail (the documented ordering deviation, ANALYSIS).
pub fn ai_style_8_step(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) -> Option<CasterShot> {
    // `Main.netMode` (`NpcBuffs::net_mode`, the App mirror stamped by the
    // sim): C# gates the teleport attempt and every spawn/RNG block below on
    // `Main.netMode != 1` (C0306). Sounds stay outside the gates.
    let is_client = npc.buffs.net_mode == 1;
    // `:20889` — `flag4 = RedHatSkeletronAdjustmentsEnabled()`.
    let mut flag4 = npc.red_hat_skeletron_adjustments_enabled();
    // `:20890-20898` — the Dark Caster latches `localAI[3] = 1` while the
    // first Skeletron head's `ai[3] == 1` (`FindFirstNPC(35)`); the port's
    // sim write-through mirror stands for it. No reset arm exists.
    if npc.kind == NpcKind::DarkCaster && world.skeletron_red_hat {
        npc.local_ai[3] = 1.0;
        flag4 = true;
    }
    // `:20899` — `TargetClosest()` (the default `faceTarget: true`): the
    // shared session candidate carries the live `aggro` (`:78641`),
    // `npcTypeNoAggro[type]` (`:78642`) and `itemAnimation > 0` (`:78703`);
    // the ticker is not plumbed (0 — the stamp's only reader is the
    // unported fade).
    let cand = session_candidate_for(player, npc.kind);
    target_closest(npc, world, &[cand], true, 8, 0);
    // `:20901-20905` — the stand decay with the ±0.1 snap.
    npc.vx *= 0.93;
    if npc.vx > -0.1 && npc.vx < 0.1 {
        npc.vx = 0.0;
    }
    // `:20906-20913` — the cycle init; the 693's localAI[1] = 150 book-
    // teleport cooldown seeds here (W4-g5).
    if npc.ai[0] == 0.0 {
        npc.ai[0] = 500.0;
        if npc.kind == NpcKind::LibrarianSkeleton {
            npc.local_ai[1] = 150.0; // `:20911`
        }
    }
    // `:20914-20924` — the type-172 alpha ramp (W4-g5): alpha++ toward
    // 255 (the fade-out), a strike resets it to 0 (the justHit reappear).
    if npc.kind == NpcKind::RuneWizard {
        if npc.alpha < 255 {
            npc.alpha += 1;
        }
        if npc.just_hit {
            npc.alpha = 0;
        }
    }
    // `:20925-21078` — the pending teleport: place the body on the tile,
    // zero the velocity, clear ai[2]/ai[3]. W4-g5 draw-parity: the two
    // 50-dust bursts' ARM-LEVEL draws are consumed (29/45's `Next(1, 3)`
    // scale arguments, `:20937`/`:21014` — 100 draws on the arrival tick;
    // the `NewDust` internals stay the dust task's skip); S1-E-21g wires
    // BOTH Item8 plays (`:20932` the departure at the OLD position BEFORE
    // the move, `:21009` the arrival AFTER it) — the queue keeps the C#'s
    // order around the placement. W4-d52 wires the two 50-dust bursts
    // (sites 20937/20947/20954-20999 departure, 21014/21024/21031-21076
    // arrival) through the live pool: 29/45 draw Next(1,3) as the scale
    // ARGUMENT 50× per burst (the draw happens even when NewDust culls);
    // the other kinds use constant scales.
    if npc.ai[2] != 0.0 && npc.ai[3] != 0.0 {
        let (w, h) = npc.size();
        // `:20928-20931` — the 172 vanishes on the teleport tick (W4-g5).
        if npc.kind == NpcKind::RuneWizard {
            npc.alpha = 255;
        }
        // `:20932` — the departure puff at the pre-teleport position.
        npc.wants_sound.push(crate::npc::NpcSoundRequest {
            cue: crate::npc::NpcSoundCue::Item8,
            x: npc.x,
            y: npc.y,
        });
        // `:20933-21000` — the departure burst (the netOffset pair
        // `:20927`/`:21469` nets to zero single-player).
        caster_teleport_burst(npc, rng, dust, dust_ctx, world);
        // `:21002-21003` — `(float)(base.width / 2)` is INTEGER division.
        npc.x = npc.ai[2] * 16.0 - (w as i32 / 2) as f32 + 8.0;
        npc.y = npc.ai[3] * 16.0 - h;
        npc.vx = 0.0;
        npc.vy = 0.0;
        npc.ai[2] = 0.0;
        npc.ai[3] = 0.0;
        // `:21009` — the arrival puff at the placed position.
        npc.wants_sound.push(crate::npc::NpcSoundRequest {
            cue: crate::npc::NpcSoundCue::Item8,
            x: npc.x,
            y: npc.y,
        });
        // `:21010-21077` — the arrival burst at the NEW position.
        caster_teleport_burst(npc, rng, dust, dust_ctx, world);
    }
    // `:21079` — the counter tick.
    npc.ai[0] += 1.0;
    // `:21080-21091` — the 693 localAI clock (W4-g5): localAI[0] counts
    // up, localAI[2] (the hit-stun) counts down, localAI[3] latches the
    // facing once the counter passes 1.
    if npc.kind == NpcKind::LibrarianSkeleton {
        npc.local_ai[0] += 1.0;
        if npc.local_ai[2] > 0.0 {
            npc.local_ai[2] -= 1.0;
        }
        if npc.local_ai[3] == 0.0 && npc.local_ai[0] > 1.0 {
            npc.local_ai[3] = npc.facing as f32;
        }
    }
    // `:21092-21096` — `flag5 = AI_GlobalFiringDistanceCheck(Center,
    // player.Center)`; the Goblin Sorcerer (29) is always in range.
    let mut flag5 = global_firing_distance_check(npc.center(), player.center());
    if npc.kind == NpcKind::GoblinSorcerer {
        flag5 = true;
    }
    // `:21097-21160` — the 283/284, 172, 533, 281/282, else trigger arms, in
    // the C#'s if-else order. W4-d38 ports the dungeon-caster arms (281-286);
    // the Rune Wizard (172), 533 and the else group are ported (W4-g5).
    if npc.kind == NpcKind::Necromancer || npc.kind == NpcKind::NecromancerArmored {
        // `:21097-21108` — the five 50-spaced triggers wind the 30-tick
        // windup; the 450 counter jumps to 700 (the teleport feeds 650).
        if flag5
            && (npc.ai[0] == 100.0
                || npc.ai[0] == 150.0
                || npc.ai[0] == 200.0
                || npc.ai[0] == 250.0
                || npc.ai[0] == 300.0)
        {
            npc.ai[1] = 30.0;
            npc.net_update = true;
        }
        if npc.ai[0] >= 450.0 {
            npc.ai[0] = 700.0;
        }
    } else if npc.kind == NpcKind::RuneWizard {
        // `:21097-21160` — the 283/284, 172, 533, 281/282, else trigger arms, in
        // the C#'s if-else order. The Rune Wizard (172) six triggers are ported
        // here (W4-g5); the dungeon casters (281-286) and 533 ride their own
        // arms below.
        // `:21109-21116` — the six 75-spaced triggers wind the 30-tick
        // windup (W4-g5).
        if flag5
            && (npc.ai[0] == 75.0
                || npc.ai[0] == 150.0
                || npc.ai[0] == 225.0
                || npc.ai[0] == 300.0
                || npc.ai[0] == 375.0
                || npc.ai[0] == 450.0)
        {
            npc.ai[1] = 30.0;
            npc.net_update = true;
        }
    } else if npc.kind == NpcKind::DesertDjinn {
        // `:21117-21124` — the single 180 trigger winds the 181-tick volley.
        if flag5 && npc.ai[0] == 180.0 {
            npc.ai[1] = 181.0;
            npc.net_update = true;
        }
    } else if npc.kind == NpcKind::RaggedCaster || npc.kind == NpcKind::RaggedCasterOpenCoat {
        // `:21125-21136` — the nine triggers (three triplets) wind the
        // 30-tick windup; the 540 counter jumps to 700.
        if flag5
            && (npc.ai[0] == 100.0
                || npc.ai[0] == 120.0
                || npc.ai[0] == 140.0
                || npc.ai[0] == 200.0
                || npc.ai[0] == 220.0
                || npc.ai[0] == 240.0
                || npc.ai[0] == 300.0
                || npc.ai[0] == 320.0
                || npc.ai[0] == 340.0)
        {
            npc.ai[1] = 30.0;
            npc.net_update = true;
        }
        if npc.ai[0] >= 540.0 {
            npc.ai[0] = 700.0;
        }
    } else {
        // `:21137-21160` — the else group. `:21139-21146`'s getGoodWorld
        // Fire-Imp-vs-WoF stall needs `NPC.AnyNPCs(113)`; the port's WoF
        // presence mirror (`world.wof_present`) stands for it.
        if npc.kind == NpcKind::FireImp
            && world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
            && world.wof_present
        {
            npc.ai[0] += 1.0;
            if npc.ai[0] % 2.0 == 1.0 {
                npc.ai[0] -= 1.0;
            }
        }
        // `:21147-21154` — the red-hat double-step: a second `++` with
        // the odd rollback. An even counter advances +2 per tick (the
        // red-hat casters fire twice as fast); an odd one lands on the
        // next even value (+1).
        if flag4 {
            npc.ai[0] += 1.0;
            if npc.ai[0] % 2.0 == 1.0 {
                npc.ai[0] -= 1.0;
            }
        }
        // `:21155-21159` — the standard 100/200/300 triggers.
        if flag5 && (npc.ai[0] == 100.0 || npc.ai[0] == 200.0 || npc.ai[0] == 300.0) {
            npc.ai[1] = 30.0;
            npc.net_update = true;
        }
    }
    // `:21161-21164` — the 285/286 early wrap (W4-d38): past 400 the
    // counter jumps to 650 (the diabolist teleports sooner).
    if (npc.kind == NpcKind::DiabolistRed || npc.kind == NpcKind::DiabolistWhite)
        && npc.ai[0] > 400.0
    {
        npc.ai[0] = 650.0;
    }
    // `:21165-21168` — the Djinn's 360 wrap feeds the 650 block below.
    if npc.kind == NpcKind::DesertDjinn && npc.ai[0] >= 360.0 {
        npc.ai[0] = 650.0;
    }
    // `:21169-21198` — the teleport attempt (`Main.netMode != 1`).
    if npc.ai[0] >= 650.0 && !is_client {
        npc.ai[0] = 1.0;
        // `:21172-21173` — `(int)player.Center.X / 16` (truncate first).
        let (pcx, pcy) = player.center();
        let target_tile = (pcx as i32 / 16, pcy as i32 / 16);
        // `:21175-21179` — num91 = 20, the Fire Imp 5. It is ONLY the
        // post-teleport windup (`ai[1] = num91`, `:21187`).
        let num88 = if npc.kind == NpcKind::FireImp { 5 } else { 20 };
        // `:21180` — the 693 near-books attempt runs FIRST (W4-g5); the
        // shared attempt is the fallback (`:21181-21184`).
        let mut found = None;
        if npc.kind == NpcKind::LibrarianSkeleton {
            found = attempt_find_teleport_spot_near_books(
                world, rng, npc.center(), target_tile, 30,
                &TelefragPlayer::from_player(player),
            );
        }
        // `:21183` — the shared attempt; `AnyNPCs(35)` rides the sim's
        // live-head presence mirror (B-1: was the red-hat hands-count
        // stand-in). W4-g5 L1: the radius is the C# DEFAULT 20 for EVERY
        // type — the old `num88` misuse shrank the Fire Imp's search to 5.
        if found.is_none() {
            found = attempt_find_teleport_spot(
                world,
                rng,
                npc.kind,
                npc.center(),
                target_tile,
                20,
                &TelefragPlayer::from_player(player),
                world.skeletron_head_present,
            );
        }
        if let Some((tx, ty)) = found {
            // `:21185-21190` — the destination rides ai[2]/ai[3]; the
            // placement happens on the NEXT tick (`:20925`).
            npc.ai[1] = num88 as f32;
            npc.ai[2] = tx as f32;
            npc.ai[3] = ty as f32;
        }
        npc.net_update = true;
        // `:21192-21197` — the 693 localAI reset (W4-g5): the book-
        // teleport cooldown re-arms to 650, the clock and facing reset.
        if npc.kind == NpcKind::LibrarianSkeleton {
            npc.local_ai[0] = 0.0;
            npc.local_ai[1] = 650.0;
            npc.local_ai[3] = 0.0;
        }
    }
    // `:21199-21370` — the windup countdown and the shoot.
    let mut shot = None;
    if npc.ai[1] > 0.0 {
        let num89 = 25.0f32;
        npc.ai[1] -= 1.0;
        if npc.kind == NpcKind::DesertDjinn {
            // `:21203-21249` — the curse volley on the %30 ticks below the
            // 5th (ai[1] = 120/90/60/30/0 AFTER the decrement). W4-g5
            // draw-parity: the wholesale S1-E-5 skip is retired — the
            // window's Item8 plays FIRST (`:21207`, even when the search
            // is gated off), then the ≤50-iteration tile search consumes
            // its X-then-Y pairs (`:21226-21227`) and the accepted tile
            // queues the 596 curse (`:21241`, the sim drains
            // `wants_djinn_curse` — damage 0, knockback 1, ai0 = target).
            // `:21205` — the %30 window below the 5th (ai[1] =
            // 120/90/60/30/0 AFTER the decrement). W4-g5 draw-parity:
            // the search consumes its X-then-Y pairs; the accepted tile
            // queues the 596 curse (`:21241`). The search helper is the
            // one shared copy (`npc_ai_caster`).
            if npc.ai[1] % 30.0 == 0.0 && npc.ai[1] / 30.0 < 5.0 {
                // `:21207` — the Item8 puff plays BEFORE the netMode gate
                // (every qualifying tick, even a client's).
                npc.wants_sound.push(crate::npc::NpcSoundRequest {
                    cue: crate::npc::NpcSoundCue::Item8,
                    x: npc.x,
                    y: npc.y,
                });
                // `:21208` — host/server only (`Main.netMode != 1`).
                if !is_client {
                let (scx, scy) = npc.center();
                let (pcx, pcy) = player.center();
                // `:21219-21222` — the >2000-px gate draws NOTHING.
                let (dx, dy) = (pcx - scx, pcy - scy);
                if (dx * dx + dy * dy).sqrt() <= 2000.0 {
                    // `:21223-21246` — the shared search (one copy, the
                    // faithful re-port's helper).
                    if let Some((x, y)) = crate::npc_ai_caster::djinn_curse_search(
                        world,
                        rng,
                        (scx, scy),
                        (pcx, pcy),
                    ) {
                        // `:21241` — the 596 curse at the tile centre:
                        // damage 0, knockback 1, ai0 = this.target (the
                        // homing tail's player index). The request rides
                        // the ai-payload lane (the drain spawns it with
                        // `spawn_hostile_ai`, the kb-1 override there).
                        npc.wants_hostile_shot_ai.push(crate::npc::HostileShotAi {
                            kind: crate::projectile::DESERT_DJINN_CURSE,
                            x: (x * 16 + 8) as f32,
                            y: (y * 16 + 8) as f32,
                            vx: 0.0,
                            vy: 0.0,
                            damage: 0,
                            ai0: npc.target as f32,
                            ai1: 0.0,
                            scale: None,
                        });
                    }
                }
                }
            }
        } else if npc.kind == NpcKind::FireImp {
            // `:21250-21260` — the imp spawns the Burning Sphere 25 at
            // ai[1] == 10, at `(int)pos.X + width/2 + direction*8,
            // (int)pos.Y + 20` (the int truncation is the call site's).
            if npc.ai[1] == 10.0 {
                // S1-E-21g — `NPC.cs:21254`: the imp's own cast puff
                // (Item8 BEFORE the spawn, the C#'s order).
                npc.wants_sound.push(crate::npc::NpcSoundRequest {
                    cue: crate::npc::NpcSoundCue::Item8,
                    x: npc.x,
                    y: npc.y,
                });
                // `:21255` — host/server only (`Main.netMode != 1`).
                if !is_client {
                    let (w, _) = npc.size();
                    shot = Some(CasterShot {
                        kind: NpcKind::BurningSphere,
                        x: npc.x as i32 as f32 + (w as i32 / 2) as f32 + npc.facing as f32 * 8.0,
                        y: npc.y as i32 as f32 + 20.0,
                        ai3: 0.0,
                    });
                }
            }
        } else if npc.ai[1] == num89 {
            // `:21261-21370` — the standard shoot tick. W4-d38 ports the
            // 281-286 projectile arm (`:21263-21314`); the 693 book shot
            // (`:21335-21350`) and the 172 shadow beam (`:21351-21366`) are
            // ported below (W4-g5).
            if matches!(
                npc.kind,
                NpcKind::RaggedCaster
                    | NpcKind::RaggedCasterOpenCoat
                    | NpcKind::Necromancer
                    | NpcKind::NecromancerArmored
                    | NpcKind::DiabolistRed
                    | NpcKind::DiabolistWhite
            ) {
                // `:21265` — host/server only (`Main.netMode != 1`).
                if !is_client {
                // `:21263-21314` — the hardmode dungeon skeleton shot. NO
                // Item8 puff (the C#'s 281-286 branch sits before the
                // `type != 172` play). The spawn is the body's top-centre
                // (`position.X + width*0.5, position.Y`, `:21276`).
                let (w, _) = npc.size();
                let sx = npc.x + w * 0.5;
                let sy = npc.y;
                let (pcx, pcy) = player.center();
                let mut ax = pcx - sx;
                let mut ay = pcy - sy;
                // `:21267-21275` — the speed: 6 default, 8 the diabolists,
                // 4 the ragged casters.
                let speed = match npc.kind {
                    NpcKind::DiabolistRed | NpcKind::DiabolistWhite => 8.0,
                    NpcKind::RaggedCaster | NpcKind::RaggedCasterOpenCoat => 4.0,
                    _ => 6.0,
                };
                // `:21279-21285` — the necromancers jitter ±30 and lead the
                // player's velocity ×10 (two Next(-30,31) draws, X then Y).
                if npc.kind == NpcKind::Necromancer || npc.kind == NpcKind::NecromancerArmored {
                    ax += rng.next_range(-30, 31) as f32;
                    ay += rng.next_range(-30, 31) as f32;
                    ax -= player.vx * 10.0;
                    ay -= player.vy * 10.0;
                }
                let inv = speed / (ax * ax + ay * ay).sqrt();
                ax *= inv;
                ay *= inv;
                // `:21290-21301` — the projectile + the NORMAL damage: 290/30
                // default, 291/40 the diabolists, 293/40 the ragged casters.
                let (proj, dmg) = match npc.kind {
                    NpcKind::DiabolistRed | NpcKind::DiabolistWhite => (291u16, 40),
                    NpcKind::RaggedCaster | NpcKind::RaggedCasterOpenCoat => (293u16, 40),
                    _ => (290u16, 30),
                };
                // `:21302` — `GetAttackDamage_ForProjectiles(num104,
                // (float)num104 * 0.8f)` = `(int)Utils.Remap(difficulty,
                // Classic, Expert, normal, normal*0.8)` and `GetLerpValue`
                // clamps at Expert: `npc.difficulty` is the `NPC.difficulty`
                // mirror (`apply_scale_stats` / `ScaleStats`, running the
                // world's game mode + the Journey slider), so Expert/Master
                // take the LOWERED value — 24 for 290, 32 for 291/293;
                // Classic keeps the normal damage.
                let t = (npc.difficulty - 1.0).clamp(0.0, 1.0); // Classic 1 → Expert 2
                let dmg = (dmg as f32 + (dmg as f32 * 0.8 - dmg as f32) * t) as i32;
                // `:21304-21311` — the diabolist's 291 carries the player's
                // centre in ai0/ai1 (the homing target); the others fire
                // plain. Both ride the HardmodeDungeonSkeletonShot modifier.
                if proj == 291 {
                    npc.wants_hostile_shot_ai.push(crate::npc::HostileShotAi {
                        kind: proj,
                        x: sx,
                        y: sy,
                        vx: ax,
                        vy: ay,
                        damage: dmg,
                        ai0: pcx,
                        ai1: pcy,
                        scale: None,
                    });
                } else {
                    npc.wants_hostile_shot.push((proj, sx, sy, ax, ay, dmg));
                }
                // `:21312` — localAI[0] = 0.
                npc.local_ai[0] = 0.0;
                }
            } else {
            // `:21315-21370` — the else arm of the standard shoot tick: the
            // Item8 puff, the 29/45/32 spawns (`:21323-21334`), the 693 book
            // shot (`:21335-21350`) and the 172 shadow beam (`:21351-21366`).
            // S1-E-21g — `NPC.cs:21317-21320`: the cast's Item8 puff
            // (`this.type != 172` — the Rune Wizard is silent).
            if npc.kind != NpcKind::RuneWizard {
                npc.wants_sound.push(crate::npc::NpcSoundRequest {
                    cue: crate::npc::NpcSoundCue::Item8,
                    x: npc.x,
                    y: npc.y,
                });
            }
            // `:21321` — host/server only (`Main.netMode != 1`).
            if !is_client {
            let (w, h) = npc.size();
            // `:21325`/`:21329`/`:21333` — `(int)pos.X + width/2,
            // (int)pos.Y - 8` (NPC.NewNPC's Bottom convention, `:80770`).
            let (sx, sy) = (
                npc.x as i32 as f32 + (w as i32 / 2) as f32,
                npc.y as i32 as f32 - 8.0,
            );
            match npc.kind {
                NpcKind::GoblinSorcerer => {
                    shot = Some(CasterShot { kind: NpcKind::ChaosBall, x: sx, y: sy, ai3: 0.0 });
                }
                NpcKind::Tim => {
                    // `:21329` — `NPC.NewNPC(..., 665)`; the ChaosBallTim
                    // clone keeps its own kind (W4-d43: identical stats,
                    // own bestiary credit — `NPCID.cs:1443-1456`).
                    shot = Some(CasterShot { kind: NpcKind::ChaosBallTim, x: sx, y: sy, ai3: 0.0 });
                }
                NpcKind::DarkCaster => {
                    // `:21333` — the Water Sphere 33 carries
                    // `ai[3] = flag4 ? 1 : 0`.
                    shot = Some(CasterShot {
                        kind: NpcKind::WaterSphere,
                        x: sx,
                        y: sy,
                        ai3: if flag4 { 1.0 } else { 0.0 },
                    });
                }
                NpcKind::RuneWizard => {
                    // `:21351-21366` — the shadow beam (W4-g5): the 129
                    // RuneBlast at speed 10, damage 40, timeLeft 300. The
                    // spawn point is the body CENTRE (`pos + size*0.5`);
                    // the aim jitters ±10 (two Next(-10,11), X then Y).
                    let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
                    let (pcx, pcy) = player.center();
                    let mut ax = pcx - cx + rng.next_range(-10, 11) as f32;
                    let mut ay = pcy - cy + rng.next_range(-10, 11) as f32;
                    let inv = 10.0 / (ax * ax + ay * ay).sqrt();
                    ax *= inv;
                    ay *= inv;
                    // `:21361-21364` — the 129 at damage 40; the timeLeft = 300
                    // post-spawn write rides the drain's override list.
                    npc.wants_hostile_shot.push((129, cx, cy, ax, ay, 40));
                    // `:21365` — localAI[0] = 0.
                    npc.local_ai[0] = 0.0;
                }
                NpcKind::LibrarianSkeleton => {
                    // `:21335-21350` — the book shot (W4-g5): the 1092
                    // LibrarianSkeletonBook at damage 13, ai0 = 0, ai1 =
                    // 45, ai2 = target. The spawn point is a nearby book
                    // (`AI_FindNearbyBook`) or the body centre + a
                    // NextVector2Circular(30, 15) offset.
                    let (cx, cy) = npc.center();
                    let search = (to_tile(cx) - 10, to_tile(cy) - 20);
                    let vec = if let Some((bx, by)) =
                        find_nearby_book(world, search, 20, 30, rng)
                    {
                        // `ToWorldCoordinates` (`Utils.cs:1762-1765`):
                        // tile*16 + 8 (the tile centre).
                        ((bx * 16 + 8) as f32, (by * 16 + 8) as f32)
                    } else {
                        // `NextVector2Circular(30, 15)` (`Utils.cs:1266-
                        // 1269`): NextVector2Unit() * (30,15) * NextFloat()
                        // — two NextFloat draws (the angle, then the radius).
                        let angle = rng.next_float() * std::f32::consts::TAU;
                        let radius = rng.next_float();
                        // C# `Utils.NextVector2Unit` widens the float angle for
                        // `Math.Cos`/`Math.Sin` (double) and casts back to f32.
                        let cos = (angle as f64).cos() as f32;
                        let sin = (angle as f64).sin() as f32;
                        (cx + cos * 30.0 * radius, cy + sin * 15.0 * radius)
                    };
                    // `:21349` — the 1092 at damage 13, ai0 = 0, ai1 = 45,
                    // ai2 = this.target. The port's single player folds
                    // ai2 to 0 (the saucer-missile convention).
                    npc.wants_hostile_shot_ai.push(crate::npc::HostileShotAi {
                        kind: 1092,
                        x: vec.0,
                        y: vec.1,
                        vx: 0.0,
                        vy: 0.0,
                        damage: 13,
                        ai0: 0.0,
                        ai1: 45.0,
                        scale: None,
                    });
                }
                _ => {}
            }
            }
            }
        }
        }
    // `:21371-21469` — the per-type dust/light tail: the lights are the
    // frame pass's feed (`npc_lights.rs::npc_light`, S1-E-5). W4-d52
    // wires the ported kinds' dust arms (the netOffset pair
    // `:21371`/`:21469` nets to zero single-player): 29/45 the Next(5)
    // gate + type-27 (`:21372-21381`, site 21374), 32 the Next(3) gate +
    // type-172 (`:21382-21392`, site 21384), the else group (24) the
    // Next(6) gate + type-6 (`:21461-21468`, site 21463). 533 draws
    // NOTHING (light only, `:21453-21456`); the 693 arm is light only
    // (`:21393-21401`), the 172 alpha dust (`:21402-21421`) and the
    // 281-286 arms (`:21422-21452`) are ported in `caster_ambient_dust`.
    caster_ambient_dust(npc, rng, dust, dust_ctx, world);
    // The generic movement tail — `NPC.UpdateNPC`'s gravity + `UpdateCollision`
    // (`NPC.cs:91704-91732`, `:93805-93985`) runs after `AI()` returns; the
    // port applies it at the end of this step through the shared full tail
    // (depth/wet `UpdateNPC_UpdateGravity` `:92134-92212`, the ±0.005 X
    // dead-band `:91712-91715`, `WalkDownSlopes`, the wet probe, the aiStyle-8
    // `DecideFallThroughPlatforms = false` platform/slope `TileCollision` and
    // `SlopeCollision`; the ordering deviation is recorded in ANALYSIS: the
    // windup countdown sees the pre-gravity position, exactly like the C#'s
    // AI-then-collision split).
    npc.integrate_town_collision(world, true, None);
    shot
}

/// `NPC.AI_GlobalFiringDistanceCheck` (`NPC.cs:56475-56481`): the target's
/// centre point seeds `Utils.CenteredRectangle(center, MaxWorldViewSize)`
/// (1920×1200, `Main.cs:677-681`/`:66714`), deflated by 50 per side, and the
/// shoot position's truncated point must sit inside. Both `.ToPoint()`
/// calls truncate toward zero (`Utils.cs:952-955`'s Point overload).
pub fn global_firing_distance_check(shoot: (f32, f32), target: (f32, f32)) -> bool {
    let rx = target.0 as i32 - 1920 / 2 + 50;
    let ry = target.1 as i32 - 1200 / 2 + 50;
    let (rw, rh) = (1920 - 100, 1200 - 100);
    let sx = shoot.0 as i32;
    let sy = shoot.1 as i32;
    sx >= rx && sx < rx + rw && sy >= ry && sy < ry + rh
}

/// W4-d52 — one 50-dust teleport burst (`NPC.cs:20933-21000` departure /
/// `:21010-21077` arrival — the two loops are per-type identical). Per
/// kind: 29/45 → type 27 with the `Next(1,3)` scale ARGUMENT (drawn even
/// when `NewDust` culls), 32 → type 172 scale 1.5, 693 → type 269 scale
/// 1.5 White through `Dust.NewDustDirect` (`:20952-20956`/`:21029-21033`,
/// the NaN velocity zeroed) plus `noLight`/`noGravity`, 283/284 → type 173
/// (bare `NewDust` args, then ×2 velocity + absolute scale 1.4), 285/286 →
/// type 174 scale 1.5, 281/282 → type 175 scale 1.5, 172 → type 106 scale
/// 2.5, 533 → type 27 scale 2.5, the else group (24) → type 6 scale 2.5.
/// All post-spawn writes land on whatever slot `NewDust` returned (sentinel
/// included).
fn caster_teleport_burst(
    npc: &Npc,
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    ctx: &tr_core::particles::SpawnCtx,
    world: &World,
) {
    use tr_core::particles::Color;
    let (w, h) = npc.size();
    let pos = glam::Vec2::new(npc.x, npc.y);
    let (wi, hi) = (w as i32, h as i32);
    for _ in 0..50 {
        match npc.kind {
            // `:20935-20942` / `:21012-21020` — 29/45, type 27.
            NpcKind::GoblinSorcerer | NpcKind::Tim => {
                // The scale argument draws FIRST (even on a cull).
                let scale_arg = rng.next_range(1, 3) as f32;
                let idx = dust.new_dust(
                    rng, ctx, world, pos, wi, hi, 27, 0.0, 0.0, 100, Color::default(), scale_arg,
                );
                let d = dust.slot_mut(idx);
                d.velocity *= 3.0;
                // `:21017` reads the dust's FINAL scale (post-NewDust).
                if d.scale > 1.0 {
                    d.no_gravity = true;
                }
            }
            // `:20945-20950` / `:21022-21027` — 32, type 172.
            NpcKind::DarkCaster => {
                let idx = dust.new_dust(
                    rng, ctx, world, pos, wi, hi, 172, 0.0, 0.0, 100, Color::default(), 1.5,
                );
                let d = dust.slot_mut(idx);
                d.velocity *= 3.0;
                d.no_gravity = true;
            }
            // `:20952-20956` / `:21029-21033` — 693, type 269 (NewDustDirect,
            // white colour, no `velocity *= 3`; sets `noLight`).
            NpcKind::LibrarianSkeleton => {
                let idx = dust.new_dust_direct(
                    rng, ctx, world, pos, wi, hi, 269, 0.0, 0.0, 100, Color::WHITE, 1.5,
                );
                let d = dust.slot_mut(idx);
                d.no_light = true;
                d.no_gravity = true;
            }
            // `:20958-20963` / `:21042-21047` — 283/284, type 173 with the
            // BARE `NewDust` args (alpha 0, stock scale 1) then
            // `velocity *= 2f`, `scale = 1.4f`.
            NpcKind::Necromancer | NpcKind::NecromancerArmored => {
                let idx = dust.new_dust(
                    rng, ctx, world, pos, wi, hi, 173, 0.0, 0.0, 0, Color::default(), 1.0,
                );
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.scale = 1.4;
            }
            // `:20965-20970` / `:21049-21054` — 285/286, type 174 scale 1.5.
            NpcKind::DiabolistRed | NpcKind::DiabolistWhite => {
                let idx = dust.new_dust(
                    rng, ctx, world, pos, wi, hi, 174, 0.0, 0.0, 100, Color::default(), 1.5,
                );
                let d = dust.slot_mut(idx);
                d.velocity *= 3.0;
                d.no_gravity = true;
            }
            // `:20972-20977` / `:21056-21061` — 281/282, type 175 scale 1.5.
            NpcKind::RaggedCaster | NpcKind::RaggedCasterOpenCoat => {
                let idx = dust.new_dust(
                    rng, ctx, world, pos, wi, hi, 175, 0.0, 0.0, 100, Color::default(), 1.5,
                );
                let d = dust.slot_mut(idx);
                d.velocity *= 3.0;
                d.no_gravity = true;
            }
            // `:20979-20984` / `:21035-21040` — 172, type 106 scale 2.5.
            NpcKind::RuneWizard => {
                let idx = dust.new_dust(
                    rng, ctx, world, pos, wi, hi, 106, 0.0, 0.0, 100, Color::default(), 2.5,
                );
                let d = dust.slot_mut(idx);
                d.velocity *= 3.0;
                d.no_gravity = true;
            }
            // `:20986-20991` / `:21063-21068` — 533, type 27 scale 2.5.
            NpcKind::DesertDjinn => {
                let idx = dust.new_dust(
                    rng, ctx, world, pos, wi, hi, 27, 0.0, 0.0, 100, Color::default(), 2.5,
                );
                let d = dust.slot_mut(idx);
                d.velocity *= 3.0;
                d.no_gravity = true;
            }
            // `:20993-20998` / `:21070-21075` — the else group: only the Fire
            // Imp (24) reaches it among aiStyle-8 types, type 6 scale 2.5.
            NpcKind::FireImp => {
                let idx = dust.new_dust(
                    rng, ctx, world, pos, wi, hi, 6, 0.0, 0.0, 100, Color::default(), 2.5,
                );
                let d = dust.slot_mut(idx);
                d.velocity *= 3.0;
                d.no_gravity = true;
            }
            // No other aiStyle-8 kind exists (`NPC.cs:20887`); keep the
            // fall-through silent rather than silently emitting type 6.
            _ => {}
        }
    }
}

/// W4-d52 — the caster's per-tick ambient dust tail (`NPC.cs:21371-21469`):
/// 29/45 the `Next(5)==0` gate + type 27 (`:21372-21381`), 32 the
/// `Next(3)!=0` gate + type 172 (`:21382-21392`), the else group (24) the
/// `Next(6)==0` gate + type 6 (`:21461-21468`). 533 draws NOTHING (light
/// only, `:21453-21456`). The gate draw runs EVERY tick for the gated kinds.
/// Position is `(x, y + 2)`; 172/693/281-286 have their own arms below.
fn caster_ambient_dust(
    npc: &Npc,
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    ctx: &tr_core::particles::SpawnCtx,
    world: &World,
) {
    use tr_core::particles::Color;
    let (w, h) = npc.size();
    let pos = glam::Vec2::new(npc.x, npc.y + 2.0);
    let (wi, hi) = (w as i32, h as i32);
    match npc.kind {
        NpcKind::GoblinSorcerer | NpcKind::Tim => {
            // `:21374` — Next(5) == 0 gates the dust.
            if rng.next_max(5) != 0 {
                return;
            }
            let idx = dust.new_dust(
                rng, ctx, world, pos, wi, hi, 27, npc.vx * 0.2, npc.vy * 0.2, 100,
                Color::default(), 1.5,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity.x *= 0.5;
            d.velocity.y = -2.0;
        }
        NpcKind::DarkCaster => {
            // `:21384` — Next(3) != 0 gates the dust.
            if rng.next_max(3) == 0 {
                return;
            }
            let idx = dust.new_dust(
                rng, ctx, world, pos, wi, hi, 172, npc.vx * 0.2, npc.vy * 0.2, 100,
                Color::default(), 0.9,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity.x *= 0.3;
            d.velocity.y *= 0.2;
            d.velocity.y -= 1.0;
        }
        NpcKind::DesertDjinn => {
            // `:21453-21456` — light only, no dust, no draw.
        }
        NpcKind::LibrarianSkeleton => {
            // `:21393-21401` — light only (the 693's remap glow), no dust,
            // no draw.
        }
        NpcKind::RuneWizard => {
            // `:21402-21421` — 172's alpha dust: `num117` iterations
            // (1, or 2 while fully faded), each rolling `Next(255) >
            // 255 - alpha`; a pass spawns one type-106 dust + the two
            // Next(30) velocity scales + the Next(6) scale bump.
            let alpha = npc.alpha as i32;
            let iterations = if alpha == 255 { 2 } else { 1 };
            for _ in 0..iterations {
                if rng.next_max(255) as i32 > 255 - alpha {
                    let idx = dust.new_dust(
                        rng, ctx, world, pos, wi, hi, 106, npc.vx * 0.2, npc.vy * 0.2, 100,
                        Color::default(), 1.2,
                    );
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    let kx = 0.1 + rng.next_max(30) as f32 * 0.01;
                    let ky = 0.1 + rng.next_max(30) as f32 * 0.01;
                    d.velocity.x *= kx;
                    d.velocity.y *= ky;
                    d.scale *= 1.0 + rng.next_max(6) as f32 * 0.1;
                }
            }
        }
        // `:21422-21430` — 283/284 (Necromancer): Next(2)==0 gates type 173,
        // box-sized at the NPC's velocity (0/0), then the ×0.5 damp.
        NpcKind::Necromancer | NpcKind::NecromancerArmored => {
            if rng.next_max(2) != 0 {
                return;
            }
            let idx = dust.new_dust(
                rng, ctx, world, pos, wi, hi, 173, 0.0, 0.0, 0, Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.velocity.x *= 0.5;
            d.velocity.y *= 0.5;
        }
        // `:21431-21441` — 285/286 (Diabolist): Next(2)==0 gates type 174,
        // speed ×0.2, alpha 100; then noGravity, ×0.4 and the -0.7 lift.
        NpcKind::DiabolistRed | NpcKind::DiabolistWhite => {
            if rng.next_max(2) != 0 {
                return;
            }
            let idx = dust.new_dust(
                rng, ctx, world, pos, wi, hi, 174, npc.vx * 0.2, npc.vy * 0.2, 100,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 0.4;
            d.velocity.y -= 0.7;
        }
        // `:21442-21452` — 281/282 (Ragged Caster): Next(2)==0 gates type 175,
        // speed ×0.2, alpha 100, scale 0.1; noGravity, ×0.5, fadeIn 1.2.
        NpcKind::RaggedCaster | NpcKind::RaggedCasterOpenCoat => {
            if rng.next_max(2) != 0 {
                return;
            }
            let idx = dust.new_dust(
                rng, ctx, world, pos, wi, hi, 175, npc.vx * 0.2, npc.vy * 0.2, 100,
                Color::default(), 0.1,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 0.5;
            d.fade_in = 1.2;
        }
        _ => {
            // `:21461` — the else group (24), Next(6) == 0 gates the dust.
            if rng.next_max(6) != 0 {
                return;
            }
            let idx = dust.new_dust(
                rng, ctx, world, pos, wi, hi, 6, npc.vx * 0.2, npc.vy * 0.2, 100,
                Color::default(), 1.65,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity.x *= 1.0;
            d.velocity.y *= 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    fn ground_air() -> World {
        let mut w = World::new("t".into(), 200, 200);
        for x in 0..200 {
            for y in 120..200 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w
    }

    fn player_at(x: f32, y: f32) -> Player {
        let w = ground_air();
        let mut p = Player::spawn(&w);
        p.x = x;
        p.y = y;
        p
    }

    /// W4-g5 — a walled corridor for the 693 book teleport: dungeon-wall
    /// (WallID 7) wallpaper on rows 100..141 across columns 90..=110, solid
    /// boundary columns at x = 90/110 (`TILE_SOLID`), and a `TileID.Books`
    /// (50) shelf at (91, 130) and (109, 130). With the target tile (100,
    /// 110) and `max_range` 10 the box is x 90..111 / y 100..121; the
    /// horizontal scan always stops on a boundary, so the book column is
    /// 91 for direction -1 and 109 for +1.
    fn dungeon_book_corridor() -> World {
        let mut w = World::new("t".into(), 200, 200);
        for y in 100..141 {
            for x in 90..=110 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { wall: 7, ..Default::default() };
            }
        }
        for y in 100..141 {
            for x in [90, 110] {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for x in [91, 109] {
            let i = w.index(x, 130);
            w.tiles[i] = Tile { kind: 50, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w
    }

    /// W4-d52 — the solo-test entry: a fresh scratch pool + the permissive
    /// whole-world ctx (the `update_rng` house pattern), so the witnesses
    /// keep their exact call shape while the dust arms draw on the same
    /// stream. The live sim threads the real pool through the 6-arg step.
    fn step_solo(
        n: &mut Npc,
        w: &World,
        p: &Player,
        rng: &mut UnifiedRandom,
    ) -> Option<CasterShot> {
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        ai_style_8_step(n, w, p, rng, &mut dust, &ctx)
    }

    /// `NPC.cs:20906-20913` + `:21079` — the first tick inits ai[0] to 500
    /// and the same tick's increment leaves 501; hand arithmetic:
    /// 0 → 500 → 501, then +1 per tick.
    #[test]
    fn the_counter_inits_at_500_and_ticks() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::Tim, 40.0 * 16.0, 110.0 * 16.0, 1, 0.0);
        n.hp = n.max_hp;
        let mut rng = UnifiedRandom::new(7);
        step_solo(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[0], 501.0, "0 -> 500 init -> 501 (same-tick ++)");
        step_solo(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[0], 502.0);
    }

    /// `NPC.cs:21155-21159` + `:21199-21202` + `:21175` — the trigger at
    /// ai[0] == 100 sets ai[1] = 30, the SAME tick's countdown reads 29;
    /// the shoot fires when the countdown reaches 25 (five ticks later:
    /// 29, 28, 27, 26, 25).
    #[test]
    fn the_standard_trigger_winds_30_and_fires_at_25() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        // Resting on the 120-row floor (y = 1920 - 40): the position is
        // integral, so the C#'s `(int)pos` truncation is exact and the
        // post-step position equals the shoot-tick position.
        let mut n = Npc::new(NpcKind::Tim, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 99.0; // the next tick's ++ lands exactly on 100
        let mut rng = UnifiedRandom::new(7);
        let shot = step_solo(&mut n, &w, &p, &mut rng);
        assert!(shot.is_none());
        assert_eq!(n.ai[0], 100.0);
        assert_eq!(n.ai[1], 29.0, "30 minus the same-tick decrement");
        let mut fired = None;
        for expect in [28.0, 27.0, 26.0, 25.0] {
            let s = step_solo(&mut n, &w, &p, &mut rng);
            assert_eq!(n.ai[1], expect);
            if expect == 25.0 {
                fired = s;
            } else {
                assert!(s.is_none());
            }
        }
        let s = fired.expect("the 25 tick fires");
        // `:21329` — `NPC.NewNPC(..., 665)`; the port's ChaosBallTim kind.
        assert_eq!(s.kind, NpcKind::ChaosBallTim);
        // `:21329` — Bottom = ((int)x + width/2, (int)y - 8).
        assert_eq!(s.x, n.x as i32 as f32 + 9.0);
        assert_eq!(s.y, n.y as i32 as f32 - 8.0);
    }

    /// `NPC.cs:21250-21260` — the Fire Imp fires at ai[1] == 10, twenty
    /// ticks after the 30 windup, at `(int)x + w/2 + direction*8, (int)y+20`.
    #[test]
    fn the_fire_imp_fires_at_10_with_the_direction_offset() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::FireImp, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 99.0;
        let mut rng = UnifiedRandom::new(7);
        let mut fired = None;
        for _ in 0..25 {
            if let Some(s) = step_solo(&mut n, &w, &p, &mut rng) {
                fired = Some(s);
                break;
            }
        }
        let s = fired.expect("the imp fires");
        assert_eq!(s.kind, NpcKind::BurningSphere);
        assert_eq!(n.ai[1], 10.0);
        assert_eq!(s.x, n.x as i32 as f32 + 9.0 + n.facing as f32 * 8.0);
        assert_eq!(s.y, n.y as i32 as f32 + 20.0);
    }

    /// `NPC.cs:21117-21123` + `:21165-21168` — the Djinn's single 180
    /// trigger sets 181 (reads 180 after the same-tick decrement) and the
    /// 360 wrap resets to 1 via the 650 block. W4-f42: the curse volley
    /// fires on the %30 ticks (ai[1] = 120/90/60/30/0) into the
    /// hostile-shot-ai lane — never a sphere return. (The duplicated
    /// merge scaffold of the earlier `fires_curses` copy is removed.)
    #[test]
    fn the_djinn_triggers_at_180_wraps_at_360_and_fires_the_curse_lane() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::DesertDjinn, 96.0 * 16.0, 120.0 * 16.0 - 62.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 179.0;
        let mut rng = UnifiedRandom::new(7);
        let s = step_solo(&mut n, &w, &p, &mut rng);
        assert!(s.is_none());
        assert_eq!(n.ai[0], 180.0);
        assert_eq!(n.ai[1], 180.0, "181 minus the same-tick decrement");
        let mut wrapped = false;
        let mut window_ticks = 0;
        let mut curses = 0;
        for _ in 0..400 {
            let before = n.ai[0];
            let before_windup = n.ai[1];
            let s = step_solo(&mut n, &w, &p, &mut rng);
            assert!(s.is_none(), "the Djinn's volley stays skipped");
            assert!(n.ai[0] < 650.0, "the wrap keeps the counter under 650");
            // The window ticks: ai[1] AFTER the decrement hits a %30
            // multiple below the 5th (`:21119`).
            let mut window_tick = false;
            if before_windup > 0.0 {
                let after = n.ai[1];
                if after % 30.0 == 0.0 && after / 30.0 < 5.0 && before_windup >= after {
                    window_ticks += 1;
                    window_tick = true;
                }
            }
            let mut queued = 0;
            for shot in n.wants_hostile_shot_ai.drain(..) {
                assert_eq!(shot.kind, crate::projectile::DESERT_DJINN_CURSE);
                assert_eq!(shot.damage, 0);
                assert_eq!(shot.ai0, n.target as f32, "ai0 = this.target (:21241)");
                // The tile centre: x*16+8, y*16+8.
                assert_eq!(shot.x % 16.0, 8.0);
                assert_eq!(shot.y % 16.0, 8.0);
                queued += 1;
            }
            if window_tick {
                // C# NPC.cs:21241 issues exactly one 596 projectile per
                // accepted tile (the single wanted lane, no legacy tuple).
                assert_eq!(queued, 1, "each %30 window tick queues one 596 curse");
                curses += queued;
            } else {
                assert_eq!(queued, 0, "the curse rides only the %30 window ticks");
            }
            if before == 359.0 {
                assert_eq!(n.ai[0], 1.0, "360 -> 650 -> 1 in one tick");
                wrapped = true;
            }
        }
        assert!(wrapped, "the Djinn wrapped at 360 within 400 ticks");
        assert!(window_ticks > 0, "the 181 windup crossed %30 window ticks");
        assert_eq!(window_ticks, 5, "all five %30 window ticks (120/90/60/30/0)");
        assert_eq!(curses, 5, "one 596 curse per window tick (got {curses})");
    }

    /// `NPC.cs:21147-21154` — the red-hat double-step: the unconditional
    /// `ai[0]++` (`:21079`) plus flag4's second `++` with the odd rollback.
    /// From an EVEN counter the pair advances +2 and lands even; the
    /// red-hat casters therefore cast twice as fast. Hand arithmetic from
    /// ai[0]=98: `:21079` ++→99, flag4 ++→100 (even, kept) → the 100
    /// trigger winds ai[1]=30, the same-tick `--` reads 29.
    #[test]
    fn the_red_hat_double_step_hits_the_trigger_twice_as_fast() {
        let mut w = ground_air();
        w.skeletron_red_hat = true;
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::DarkCaster, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 98.0;
        let mut rng = UnifiedRandom::new(7);
        let s = step_solo(&mut n, &w, &p, &mut rng);
        assert!(s.is_none(), "the 29 windup has not reached 25");
        assert_eq!(n.ai[0], 100.0, "98 +2 (the flag4 double-step)");
        assert_eq!(n.ai[1], 29.0, "the 100 trigger's 30 minus the same-tick --");
        assert_eq!(n.local_ai[3], 1.0, "the latch (:20895)");
        assert_eq!(n.ai[0] % 2.0, 0.0, "flag4 always lands the counter even");
        // A non-latched caster from 98 advances only +1 → 99, no trigger.
        let mut m = Npc::new(NpcKind::Tim, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        m.hp = m.max_hp;
        m.ai[0] = 98.0;
        let mut rng2 = UnifiedRandom::new(7);
        step_solo(&mut m, &w, &p, &mut rng2);
        assert_eq!(m.ai[0], 99.0, "no flag4: the plain +1");
        assert_eq!(m.ai[1], 0.0, "99 is not a trigger tick");
    }

    /// `NPC.cs:19000-19001` — the search draws exactly two Next calls per
    /// attempt, X first then Y: a stream fork proves the first successful
    /// attempt consumed the same two draws in the same order.
    #[test]
    fn the_teleport_search_draws_x_then_y_per_attempt() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let tp = TelefragPlayer::from_player(&p);
        let mut rng = UnifiedRandom::new(7);
        let spot = attempt_find_teleport_spot(
            &w,
            &mut rng,
            NpcKind::Tim,
            (40.0 * 16.0, 110.0 * 16.0),
            (100, 117),
            20,
            &tp,
            false,
        );
        assert!(spot.is_some(), "the flat ground offers spots");
        let (sx, sy) = spot.unwrap();
        // The chosen spot passes every gate: a solid floor, free body
        // space, and the telefrag rect clear of the resting player.
        assert!(w
            .tile(sx, sy)
            .is_some_and(|t| t.active() && tr_core::tiledata::TILE_SOLID.has(t.kind)));
        assert!(!solid_tiles(&w, sx - 1, sx + 1, sy - 4, sy - 1));
        assert!(
            (sx * 16 + 96 <= 1600 || sx * 16 - 80 >= 1620),
            "the telefrag rect misses the player's 1600..1620 hitbox"
        );
        // The stream proof: the search consumed a whole number of (X, Y)
        // pairs in exactly the C#'s ranges — a probe replaying those pairs
        // from the same seed lands on the search stream's state. Any extra
        // or reordered draw would desynchronize it.
        let mut pairs = 0;
        let mut probe = UnifiedRandom::new(7);
        loop {
            let _x = probe.next_range(80, 121);
            let _y = probe.next_range(97, 138);
            pairs += 1;
            if probe == rng {
                break;
            }
            assert!(pairs <= 100, "at most 100 attempts");
        }
        assert!(pairs >= 1);
    }

    /// `NPC.cs:18992` — beyond 2000 Manhattan px the attempt counter
    /// starts at 100: zero draws, no spot.
    #[test]
    fn the_far_target_burns_no_draws() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let tp = TelefragPlayer::from_player(&p);
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        // Self at tile 10, target at tile 300: |160 - 4800| > 2000.
        let spot = attempt_find_teleport_spot(
            &w,
            &mut rng,
            NpcKind::Tim,
            (10.0 * 16.0, 110.0 * 16.0),
            (300, 117),
            20,
            &tp,
            false,
        );
        assert!(spot.is_none());
        assert_eq!(rng, before, "the >2000 gate consumes no draws");
    }

    /// `NPC.cs:19008-19014` — the Dark Caster's dungeon-wall gate: on a
    /// wall-less world with no Skeletron the search rejects every spot
    /// (but still draws its pairs); a live head opens the gate.
    #[test]
    fn the_dark_caster_needs_a_dungeon_wall_or_a_live_skeletron() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let tp = TelefragPlayer::from_player(&p);
        let mut rng = UnifiedRandom::new(7);
        let spot = attempt_find_teleport_spot(
            &w,
            &mut rng,
            NpcKind::DarkCaster,
            (40.0 * 16.0, 110.0 * 16.0),
            (100, 117),
            20,
            &tp,
            false,
        );
        assert!(spot.is_none(), "no dungeon walls, no head: no spot");
        let mut rng2 = UnifiedRandom::new(7);
        let spot2 = attempt_find_teleport_spot(
            &w,
            &mut rng2,
            NpcKind::DarkCaster,
            (40.0 * 16.0, 110.0 * 16.0),
            (100, 117),
            20,
            &tp,
            true,
        );
        assert!(spot2.is_some(), "AnyNPCs(35) opens the gate");
    }

    /// `NPC.cs:19008-19014` — the 693 rides the SAME dungeon-wall gate as
    /// the 32 (the C#'s `(type == 32 || (type >= 281 && type <= 286) ||
    /// type == 693)` group): on a wall-less world with no Skeletron the
    /// shared fallback search rejects every spot; a live head opens it.
    /// W4-g5 RETIRE fix witness — the phases-4-6 draft omitted the 693
    /// from `dungeon_wall_gated`. WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_g5_the_librarian_skeleton_needs_a_dungeon_wall_or_a_live_skeletron() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let tp = TelefragPlayer::from_player(&p);
        let mut rng = UnifiedRandom::new(7);
        let spot = attempt_find_teleport_spot(
            &w,
            &mut rng,
            NpcKind::LibrarianSkeleton,
            (40.0 * 16.0, 110.0 * 16.0),
            (100, 117),
            20,
            &tp,
            false,
        );
        assert!(spot.is_none(), "no dungeon walls, no head: no spot");
        let mut rng2 = UnifiedRandom::new(7);
        let spot2 = attempt_find_teleport_spot(
            &w,
            &mut rng2,
            NpcKind::LibrarianSkeleton,
            (40.0 * 16.0, 110.0 * 16.0),
            (100, 117),
            20,
            &tp,
            true,
        );
        assert!(spot2.is_some(), "AnyNPCs(35) opens the gate");
    }

    /// `Tile.cs:345-348` — `Tile.lava()` is `(bTileHeader & 0x60) == 32`:
    /// the liquid-kind bits ONLY, never the amount. The teleport-spot gate
    /// (`NPC.cs:19015` `else if (Main.tile[num5, i - 1].lava())`) rejects
    /// a drained lava tile (`liquid = 0`, kind bits kept — the drain paths
    /// `Liquid.cs:165`/`:1255` clear only the amount).
    #[test]
    fn the_teleport_spot_lava_gate_reads_the_kind_bits_only() {
        let mut w = ground_air();
        let p = player_at(10.0 * 16.0, 116.0 * 16.0);
        let tp = TelefragPlayer::from_player(&p);
        // The control: the flat ground at row 120 offers a spot.
        let mut rng = UnifiedRandom::new(7);
        let spot = attempt_find_teleport_spot(
            &w,
            &mut rng,
            NpcKind::Tim,
            (40.0 * 16.0, 110.0 * 16.0),
            (100, 121),
            1,
            &tp,
            false,
        );
        let (_, sy) = spot.expect("flat ground offers a spot");
        assert_eq!(sy, 120);
        // Drained lava across the radius-1 box: `liquid = 0` but the lava
        // kind bits survive, and C#'s `lava()` still fires.
        for x in 98..=102 {
            let t = w.tile_mut(x, 119).expect("in bounds");
            t.liquid = 0;
            t.set_liquid_kind(tr_core::tile::LiquidKind::Lava);
        }
        let mut rng2 = UnifiedRandom::new(7);
        let spot2 = attempt_find_teleport_spot(
            &w,
            &mut rng2,
            NpcKind::Tim,
            (40.0 * 16.0, 110.0 * 16.0),
            (100, 121),
            1,
            &tp,
            false,
        );
        assert!(spot2.is_none(), "drained lava still rejects (Tile.lava())");
    }

    /// `NPC.cs:56475-56481` — the firing rect: the target centre ±(960,600)
    /// deflated 50 → ±(910,550); the boundary points truncate first.
    #[test]
    fn the_firing_rect_is_the_deflated_max_world_view() {
        let target = (1600.0, 1600.0);
        // Inside: 909 px right, 549 px down.
        assert!(global_firing_distance_check((2509.0, 2149.0), target));
        // Outside: 910 px right (the deflated edge is exclusive).
        assert!(!global_firing_distance_check((2510.0, 1600.0), target));
        assert!(!global_firing_distance_check((1600.0, 2150.0), target));
        // The truncation: 2509.9 still reads 2509.
        assert!(global_firing_distance_check((2509.9, 1600.0), target));
    }

    /// `NPC.cs:20925-21008` — the pending teleport places the body on the
    /// NEXT tick: ai[2]/ai[3] hold the tile, the placement zeroes the
    /// velocity and the pair; X centres with INTEGER width/2.
    #[test]
    fn the_pending_teleport_places_on_the_next_tick() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::Tim, 40.0 * 16.0, 110.0 * 16.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[2] = 60.0;
        n.ai[3] = 120.0;
        n.vx = 5.0;
        n.vy = 3.0;
        let mut rng = UnifiedRandom::new(7);
        step_solo(&mut n, &w, &p, &mut rng);
        // 60*16 - 18/2 + 8 = 960 - 9 + 8 = 959; the gravity tail then
        // settles the feet on the 120-row floor (y = 1920 - 40 = 1880).
        assert_eq!(n.x, 959.0);
        assert_eq!(n.y, 120.0 * 16.0 - 40.0);
        assert_eq!(n.ai[2], 0.0);
        assert_eq!(n.ai[3], 0.0);
        assert_eq!(n.vy, 0.0, "the placement zeroes vy before the floor stop");
    }

    // ---- W4-g5 draw-parity witnesses (written, NOT run — code-only) ----

    /// `NPC.cs:20933-21000` + `:21010-21077` + `:21374` — the Tim arrival
    /// tick consumes EXACTLY 701 draws: 2 × 50 × (`Next(1, 3)` scale
    /// argument + 6 `Dust.NewDust` draws), then the ambient `Next(5)`.
    /// A mirror stream replaying that sequence from the same seed must land
    /// on the arm's stream state (the five-probe convention's exact-replay
    /// form).
    #[test]
    fn w4_g5_the_tim_arrival_tick_draws_100_burst_scales_plus_the_ambient() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::Tim, 40.0 * 16.0, 110.0 * 16.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[2] = 60.0;
        n.ai[3] = 120.0;
        let (bw, bh) = n.size();
        let (bw, bh) = (bw as i32, bh as i32);
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        let mut rng = UnifiedRandom::new(52);
        let mut probe = UnifiedRandom::new(52);
        let mut dust = tr_core::particles::DustPool::new();
        ai_style_8_step(&mut n, &w, &p, &mut rng, &mut dust, &ctx);
        // The Tim's two arrival bursts: 50 Next(1, 3) scale arguments +
        // the default block per dust, then one ambient Next(5).
        for _burst in 0..2 {
            for _i in 0..50 {
                probe.next_range(1, 3);
                burst_block(&mut probe, 27, bw, bh);
            }
        }
        if probe.next_max(5) == 0 {
            burst_block(&mut probe, 27, bw, bh);
        }
        assert_eq!(rng.peek(), probe.peek(), "the 701-draw arrival census");
        assert_eq!(n.ai[2], 0.0);
        assert_eq!(n.ai[3], 0.0);
    }

    /// W4-d52 — one `NewDust` default block on an empty pool under the
    /// 50 % band (`Dust.cs:153-199`): the two position rolls, the
    /// velocity pair, the frame `Next(3)`, the scale roll. The per-type
    /// tweak (`Dust.cs:221-226`) adds one `Next(-10,6)` for the listed
    /// kinds (`6`, `269`, ...); 27/172/106 none.
    fn burst_block(r: &mut UnifiedRandom, dust_type: i32, box_w: i32, box_h: i32) {
        r.next_max(box_w.max(5) - 4);
        r.next_max(box_h.max(5) - 4);
        r.next_range(-20, 21);
        r.next_range(-20, 21);
        r.next_max(3);
        r.next_range(-20, 21);
        // `Dust.cs:221-226` — the full type list (mirrors the ported
        // `DustPool::new_dust` tweak chain).
        if matches!(
            dust_type,
            228 | 279 | 269 | 135 | 6 | 242 | 75 | 169 | 29 | 59..=65 | 158
                | 293..=298 | 302 | 307 | 310
        ) {
            r.next_range(-10, 6);
        }
    }

    /// W4-d52 — `NPC.cs:20933-21000` / `:21010-21077`: the 50-dust burst's
    /// draw census per ported kind. 29/45 draw the `Next(1,3)` scale
    /// ARGUMENT before every block (even on a cull); 32/533/24 use
    /// constant scales. The mirror replays one burst per kind from one
    /// seed; the pool drains between kinds so the census stays on the
    /// empty-pool path.
    #[test]
    fn w4_d52_caster_teleport_burst_draws_match_the_oracle() {
        let w = ground_air();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        for kind in [
            NpcKind::GoblinSorcerer,
            NpcKind::Tim,
            NpcKind::DarkCaster,
            NpcKind::FireImp,
            NpcKind::DesertDjinn,
        ] {
            let mut n = Npc::new(kind, 40.0 * 16.0, 110.0 * 16.0, 1, 0.0);
            n.hp = n.max_hp;
            let (bw, bh) = n.size();
            let (bw, bh) = (bw as i32, bh as i32);
            let mut rng = UnifiedRandom::new(52);
            let mut probe = UnifiedRandom::new(52);
            let mut dust = tr_core::particles::DustPool::new();
            caster_teleport_burst(&n, &mut rng, &mut dust, &ctx, &w);
            // The helper runs the WHOLE 50-dust loop per call, so replay
            // all 50 and compare once (a per-dust compare would race the
            // already-finished burst).
            for _ in 0..50 {
                match kind {
                    NpcKind::GoblinSorcerer | NpcKind::Tim => {
                        probe.next_range(1, 3);
                        burst_block(&mut probe, 27, bw, bh);
                    }
                    NpcKind::DarkCaster => burst_block(&mut probe, 172, bw, bh),
                    NpcKind::DesertDjinn => burst_block(&mut probe, 27, bw, bh),
                    _ => burst_block(&mut probe, 6, bw, bh),
                }
            }
            assert_eq!(rng.peek(), probe.peek(), "{kind:?} burst stream");
            // The post-spawn writes: velocity x3, noGravity (29/45 only
            // when the FINAL scale > 1 — the scale-2 argument always
            // clears it, the scale-1 arm keeps gravity). The drain above
            // cleared `active` only — the field values survive.
            let d = dust.slot(0);
            match kind {
                NpcKind::GoblinSorcerer | NpcKind::Tim => {
                    assert_eq!(d.dust_type, 27);
                    assert_eq!(d.no_gravity, d.scale > 1.0, "noGravity iff scale > 1 (:21017)");
                }
                NpcKind::DarkCaster => {
                    assert_eq!(d.dust_type, 172);
                    assert!(d.no_gravity);
                }
                NpcKind::DesertDjinn => {
                    assert_eq!(d.dust_type, 27);
                    assert!(d.no_gravity);
                }
                _ => {
                    assert_eq!(d.dust_type, 6);
                    assert!(d.no_gravity);
                }
            }
        }
    }

    /// W4-d52 — the `burst_block` oracle must match the live `DustPool`'s
    /// default block for every kind the port can pass; `Dust.cs:221-226`
    /// lists type 269 (the 693's teleport dust, `NPC.cs:20954`) alongside
    /// type 6 for the `Next(-10,6)` tweak.
    #[test]
    fn w4_d52_burst_block_matches_new_dust_for_the_tweak_list() {
        let w = ground_air();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        let pos = glam::Vec2::new(40.0 * 16.0, 110.0 * 16.0);
        for (ty, bw, bh) in [
            (27, 30, 40),
            (6, 30, 40),
            (106, 30, 40),
            (172, 30, 40),
            (269, 44, 56),
        ] {
            let mut rng = UnifiedRandom::new(52);
            let mut probe = UnifiedRandom::new(52);
            let mut dust = tr_core::particles::DustPool::new();
            dust.new_dust(
                &mut rng,
                &ctx,
                &w,
                pos,
                bw,
                bh,
                ty,
                0.0,
                0.0,
                100,
                tr_core::particles::Color::default(),
                1.5,
            );
            burst_block(&mut probe, ty, bw, bh);
            assert_eq!(rng, probe, "type {ty} oracle parity");
        }
    }

    /// W4-d52 — the full pending-teleport tick draws BOTH bursts (the
    /// departure at the OLD position, the arrival at the NEW one) on the
    /// caller's stream, around the placement. The mirror replays the
    /// Tim census: 2 x 50 x (the `Next(1,3)` argument + the 27 block).
    /// The teleport search itself draws nothing here (ai[2]/ai[3] are
    /// pre-armed, the `:20925` gate takes the placement directly).
    #[test]
    fn w4_d52_the_teleport_tick_draws_both_bursts() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::Tim, 40.0 * 16.0, 110.0 * 16.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 50.0; // mid-cycle: no trigger, no teleport search
        n.ai[2] = 60.0;
        n.ai[3] = 120.0;
        let mut rng = UnifiedRandom::new(7);
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        let mut mirror = UnifiedRandom::new(7);
        let (bw, bh) = n.size();
        let (bw, bh) = (bw as i32, bh as i32);
        for _ in 0..100 {
            let _ = mirror.next_range(1, 3); // the two bursts' scale ARGUMENTS
            burst_block(&mut mirror, 27, bw, bh); // each NewDust's internals
        }
        if mirror.next_max(5) == 0 {
            // A gate pass (`:21374`) spends the ambient 27 NewDust block.
            burst_block(&mut mirror, 27, bw, bh);
        }
        assert_eq!(rng, mirror, "100 (Next(1,3) + NewDust) + Next(5) (+ ambient 27 block on a pass)");
    }

    /// `NPC.cs:20945-20950` + `:21384` — the Dark Caster's bursts use the
    /// CONSTANT 1.5 scale (zero draws); the pending-teleport tick spends the
    /// ambient `Next(3)` gate plus, on a pass (`!= 0`), one type-172 dust block.
    #[test]
    fn w4_g5_the_dark_caster_arrival_draws_only_the_ambient_next3() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::DarkCaster, 40.0 * 16.0, 110.0 * 16.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 50.0;
        n.ai[2] = 60.0;
        n.ai[3] = 120.0;
        let mut rng = UnifiedRandom::new(7);
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        let (bw, bh) = n.size();
        let (bw, bh) = (bw as i32, bh as i32);
        let mut mirror = UnifiedRandom::new(7);
        for _ in 0..100 {
            burst_block(&mut mirror, 172, bw, bh); // both bursts' internals
        }
        if mirror.next_max(3) != 0 {
            // A gate pass (`:21384`) spends the ambient 172 NewDust block.
            burst_block(&mut mirror, 172, bw, bh);
        }
        assert_eq!(rng, mirror, "100 NewDust + Next(3) (+ ambient 172 block on a pass)");
    }

    /// `NPC.cs:21374`/`:21384`/`:21453-21468` — the plain-tick ambient
    /// census: 29/45 one `Next(5)`, 32 one `Next(3)`, 24 one `Next(6)`,
    /// 533 NOTHING (light only). No windup, no search on these ticks.
    #[test]
    fn w4_g5_the_ambient_gate_census_per_kind() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        for (kind, gate) in [
            (NpcKind::GoblinSorcerer, Some(5)),
            (NpcKind::Tim, Some(5)),
            (NpcKind::DarkCaster, Some(3)),
            (NpcKind::FireImp, Some(6)),
            (NpcKind::DesertDjinn, None),
        ] {
            let mut n = Npc::new(kind, 96.0 * 16.0, 120.0 * 16.0 - 62.0, 1, 0.0);
            n.hp = n.max_hp;
            n.ai[0] = 10.0; // no trigger tick, no 650 search
            let (bw, bh) = n.size();
            let (bw, bh) = (bw as i32, bh as i32);
            let mut rng = UnifiedRandom::new(7);
            ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
            let mut mirror = UnifiedRandom::new(7);
            if let Some(max) = gate {
                // The gate draw runs every tick; a pass is `== 0` for the
                // 29/45/24 arms and `!= 0` for the 32 (`:21374`/`:21384`/
                // `:21461`). A pass then runs the NewDust internals.
                let draw = mirror.next_max(max);
                let pass = if kind == NpcKind::DarkCaster { draw != 0 } else { draw == 0 };
                if pass {
                    let ty = match kind {
                        NpcKind::DarkCaster => 172,
                        NpcKind::FireImp => 6,
                        _ => 27,
                    };
                    burst_block(&mut mirror, ty, bw, bh);
                }
            }
            assert_eq!(rng, mirror, "{kind:?}'s ambient gate");
        }
    }

    /// `NPC.cs:21302` — the dungeon caster shot's damage rides
    /// `GetAttackDamage_ForProjectiles(dmg, dmg * 0.8)`: `NPC.difficulty`
    /// (the `apply_scale_stats` mirror) keeps 40 at Classic and lowers it to
    /// 32 at Expert/Master (the clamped remap). The Diabolist's 291 is the
    /// observable arm (281-286 all route here).
    #[test]
    fn w4_g5_the_dungeon_caster_shot_damage_remaps_by_difficulty() {
        for (difficulty, expected) in [(1.0f32, 40i32), (2.0, 32), (3.0, 32)] {
            let w = ground_air();
            let p = player_at(100.0 * 16.0, 116.0 * 16.0);
            let mut n =
                Npc::new(NpcKind::DiabolistRed, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
            n.hp = n.max_hp;
            n.ai[0] = 10.0;
            n.ai[1] = 26.0; // the -- lands 25 — the shoot tick
            n.difficulty = difficulty;
            let mut rng = UnifiedRandom::new(7);
            ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
            let shot = n
                .wants_hostile_shot_ai
                .first()
                .expect("the 291 shot queued");
            assert_eq!(shot.kind, 291, "the DiabolistBolt");
            assert_eq!(shot.damage, expected, "difficulty {difficulty}");
        }
    }

    /// `NPC.cs:18985`/`:21183`/`:21187` — the W4-d128 L1 fix: the Fire
    /// Imp's teleport search rides the DEFAULT radius 20 (the probe's
    /// bounds are ±20, NOT num88 = 5), while the post-teleport windup
    /// stays `ai[1] = 5`.
    #[test]
    fn w4_g5_the_fire_imp_searches_at_radius_20_and_winds_5() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::FireImp, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 649.0; // the ++ lands 650 → the teleport attempt
        let mut rng = UnifiedRandom::new(7);
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[0], 1.0, "the 650 block resets the counter");
        assert_eq!(n.ai[1], 4.0, "num88 = 5 is the WINDUP only (minus the same-tick --)");
        assert!(n.ai[2] != 0.0 && n.ai[3] != 0.0, "a spot was chosen");
        // The stream proof: whole (X, Y) pairs in the ±20 bounds — the
        // radius-5 bounds would desynchronize this probe. The ambient
        // Next(6) rides AFTER the search: a pass (`== 0`, `:21461`) spends
        // the type-6 `NewDust` block (7 internals, `:21463`) too.
        let (bw, bh) = n.size();
        let (bw, bh) = (bw as i32, bh as i32);
        let mut pairs = 0;
        let mut probe = UnifiedRandom::new(7);
        loop {
            let _x = probe.next_range(80, 121);
            let _y = probe.next_range(97, 138);
            pairs += 1;
            let mut with_ambient = probe.clone();
            if with_ambient.next_max(6) == 0 {
                burst_block(&mut with_ambient, 6, bw, bh);
            }
            if with_ambient == rng {
                break;
            }
            assert!(pairs <= 100, "at most 100 attempts");
        }
        assert!(pairs >= 1);
    }

    /// `NPC.cs:21203-21249` — the volley window tick (ai[1] 121 → 120):
    /// the search consumes whole X-then-Y pairs in the ±6 bounds until
    /// the accepted tile; the queued curse sits at that tile's centre
    /// with `ai0 = target`. The Djinn's ambient draws nothing, so the
    /// window tick's whole spend is the search.
    #[test]
    fn w4_g5_the_volley_window_draws_pairs_and_queues_the_tile_centre() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::DesertDjinn, 80.0 * 16.0, 120.0 * 16.0 - 62.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 10.0;
        n.ai[1] = 121.0; // the decrement lands 120 — a window tick
        let mut rng = UnifiedRandom::new(7);
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[1], 120.0);
        assert_eq!(n.wants_sound.len(), 1, "the window's Item8 (:21207)");
        // The one shared search (`npc_ai_caster::djinn_curse_search`) queues
        // on the host-shot-ai lane (`:21155`), not the legacy tuple lane.
        let shot = n
            .wants_hostile_shot_ai
            .first()
            .expect("a curse queued");
        assert_eq!(shot.kind, crate::projectile::DESERT_DJINN_CURSE);
        assert_eq!(shot.ai0, n.target as f32, "ai0 = this.target (:21241)");
        let (cx, cy) = (shot.x, shot.y);
        // The tile centre: (x*16+8, y*16+8).
        assert_eq!((cx as i32 - 8) % 16, 0);
        assert_eq!((cy as i32 - 8) % 16, 0);
        let tx = (cx as i32 - 8) / 16;
        let ty = (cy as i32 - 8) / 16;
        // The stream proof: replay the ±6 pairs; the LAST pair before
        // the streams match is the accepted tile.
        let mut probe = UnifiedRandom::new(7);
        let mut last = (0, 0);
        let mut iters = 0;
        loop {
            let x = probe.next_range(94, 107);
            let y = probe.next_range(111, 124);
            last = (x, y);
            iters += 1;
            if probe == rng {
                break;
            }
            assert!(iters <= 50, "at most 50 iterations");
        }
        assert_eq!(last, (tx, ty), "the curse rides the LAST drawn pair");
    }

    /// `NPC.cs:21219-21222` — beyond 2000 px the volley's length gate
    /// draws NOTHING (the Item8 still plays); no curse queues.
    #[test]
    fn w4_g5_the_far_volley_window_burns_no_draws() {
        let w = ground_air();
        let p = player_at(199.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::DesertDjinn, 16.0, 120.0 * 16.0 - 62.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 10.0;
        n.ai[1] = 121.0;
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(rng, before, "the >2000 gate consumes no draws");
        assert!(n.wants_hostile_shot_ai.is_empty());
        assert_eq!(n.wants_sound.len(), 1, "the puff plays regardless");
    }

    // ---- W4-g5 — the RuneWizard (172) / LibrarianSkeleton (693) witnesses
    // (written, NOT run — code-only mode). Every constant pins to its C#
    // literal (`NPC.cs:11194-11207`/`:17767-17780` SetDefaults,
    // `:20914-21421` the caster arms). ----

    /// `NPC.cs:20914-20924` — the 172's alpha ramp: alpha++ toward 255
    /// every tick, a strike (justHit) resets it to 0.
    #[test]
    fn w4_g5_the_rune_wizard_alpha_ramps_and_a_strike_resets_it() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::RuneWizard, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 10.0; // mid-cycle: no trigger, no teleport
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(n.alpha, 0, "the SetDefaults default");
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(n.alpha, 1, "alpha++ per tick");
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(n.alpha, 2);
        n.just_hit = true;
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(n.alpha, 0, "the strike resets alpha to 0");
    }

    /// `NPC.cs:21109-21116` — the 172's six 75-spaced triggers wind the
    /// 30-tick windup (the same-tick decrement reads 29).
    #[test]
    fn w4_g5_the_rune_wizard_triggers_every_75_ticks() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::RuneWizard, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        n.hp = n.max_hp;
        let mut rng = UnifiedRandom::new(7);
        for trigger in [75.0, 150.0, 225.0, 300.0, 375.0, 450.0] {
            n.ai[0] = trigger - 1.0; // the ++ lands on the trigger
            n.ai[1] = 0.0;
            ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
            assert_eq!(n.ai[0], trigger);
            assert_eq!(n.ai[1], 29.0, "the {trigger} trigger winds 30 (minus the --)");
        }
        // A non-trigger tick does not wind.
        n.ai[0] = 100.0;
        n.ai[1] = 0.0;
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[1], 0.0, "101 is not a 75-spaced trigger");
    }

    /// `NPC.cs:21351-21366` — the 172's shadow beam: the 129 RuneBlast at
    /// speed 10, damage 40, the two Next(-10,11) aim jitters (X then Y).
    /// The spawn point is the body centre; the Item8 puff is SILENT.
    #[test]
    fn w4_g5_the_rune_wizard_shoot_draws_two_jitters_and_fires_the_129() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::RuneWizard, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 10.0;
        n.ai[1] = 26.0; // the -- lands 25 — the shoot tick
        let mut rng = UnifiedRandom::new(7);
        let mut mirror = UnifiedRandom::new(7);
        let _ = mirror.next_range(-10, 11); // the X jitter
        let _ = mirror.next_range(-10, 11); // the Y jitter
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(n.wants_hostile_shot.len(), 1, "one 129 bolt");
        let (kind, _, _, _, _, dmg) = n.wants_hostile_shot[0];
        assert_eq!(kind, 129, "the RuneBlast");
        assert_eq!(dmg, 40, "the shadow beam damage");
        assert!(n.wants_sound.is_empty(), "the 172 is silent (type != 172 gate)");
        // The two jitter draws ride the caller stream (the ambient
        // Next(255) follows — the alpha is 1 after the ramp, 1 iteration).
        let _ = mirror.next_max(255); // the ambient alpha-dust gate
        assert_eq!(rng, mirror, "the two jitters + the ambient Next(255)");
    }

    /// `NPC.cs:21402-21421` — the 172's ambient alpha dust: 1 Next(255)
    /// iteration below alpha 255, 2 at alpha 255.
    #[test]
    fn w4_g5_the_rune_wizard_ambient_draws_next255_per_iteration() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::RuneWizard, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 10.0;
        n.alpha = 100; // below 255: 1 iteration (the ramp ++ lands 101)
        let (bw, bh) = n.size();
        let (bw, bh) = (bw as i32, bh as i32);
        let mut rng = UnifiedRandom::new(7);
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(n.alpha, 101, "the :20914-20924 ramp");
        let mut mirror = UnifiedRandom::new(7);
        // The single gate iteration at alpha 101: `Next(255) > 154` runs
        // the type-106 NewDust internals + the two Next(30) scales + the
        // Next(6) bump (`NPC.cs:21404-21420`).
        if mirror.next_max(255) as i32 > 255 - 101 {
            burst_block(&mut mirror, 106, bw, bh);
            let _ = mirror.next_max(30);
            let _ = mirror.next_max(30);
            let _ = mirror.next_max(6);
        }
        assert_eq!(rng, mirror, "1 Next(255) below alpha 255");
        // At alpha 255: 2 iterations.
        let mut n2 = Npc::new(NpcKind::RuneWizard, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        n2.hp = n2.max_hp;
        n2.ai[0] = 10.0;
        n2.alpha = 254; // the ramp ++ lands 255: 2 iterations
        let (bw2, bh2) = n2.size();
        let (bw2, bh2) = (bw2 as i32, bh2 as i32);
        let mut rng2 = UnifiedRandom::new(7);
        ai_style_8_step_draws(&mut n2, &w, &p, &mut rng2);
        let mut mirror2 = UnifiedRandom::new(7);
        // Two gate iterations; each pass (`> 255 - 255 == 0`) then runs
        // the type-106 NewDust internals + the two Next(30) scales + the
        // Next(6) bump (`:21402-21421`).
        for _ in 0..2 {
            if mirror2.next_max(255) > 0 {
                burst_block(&mut mirror2, 106, bw2, bh2);
                let _ = mirror2.next_max(30);
                let _ = mirror2.next_max(30);
                let _ = mirror2.next_max(6);
            }
        }
        assert_eq!(rng2, mirror2, "2 gate rolls + the passed dusts at alpha 255");
    }

    /// `NPC.cs:21080-21091` + `:21192-21197` — the 693's localAI clock:
    /// localAI[0]++ per tick, localAI[3] latches the facing past 1, the
    /// teleport resets localAI[0]/[1]/[3].
    #[test]
    fn w4_g5_the_librarian_skeleton_localai_clock() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::LibrarianSkeleton, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 10.0;
        let mut rng = UnifiedRandom::new(7);
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(n.local_ai[0], 1.0, "localAI[0]++");
        assert_eq!(n.local_ai[3], 0.0, "the facing latch waits for > 1");
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(n.local_ai[0], 2.0);
        assert_eq!(n.local_ai[3], 1.0, "the facing latches past 1");
    }

    /// `NPC.cs:21335-21350` — the 693's book shot: the 1092 at damage 13,
    /// ai0 = 0, ai1 = 45. With no books in the world, the fallback draws
    /// two NextFloat (the NextVector2Circular angle + radius).
    #[test]
    fn w4_g5_the_librarian_skeleton_book_shot_fallback_draws_two_floats() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::LibrarianSkeleton, 96.0 * 16.0, 120.0 * 16.0 - 40.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 10.0;
        n.ai[1] = 26.0; // the -- lands 25 — the shoot tick
        let mut rng = UnifiedRandom::new(7);
        let mut mirror = UnifiedRandom::new(7);
        let _ = mirror.next_float(); // the circular angle
        let _ = mirror.next_float(); // the circular radius
        ai_style_8_step_draws(&mut n, &w, &p, &mut rng);
        assert_eq!(n.wants_hostile_shot_ai.len(), 1, "one 1092 book");
        let shot = &n.wants_hostile_shot_ai[0];
        assert_eq!(shot.kind, 1092, "the LibrarianSkeletonBook");
        assert_eq!(shot.damage, 13, "the book damage");
        assert_eq!(shot.ai0, 0.0);
        assert_eq!(shot.ai1, 45.0, "the 45-tick hover");
        assert_eq!(n.wants_sound.len(), 1, "the 693 plays the Item8 puff");
        // The 693's ambient draws NOTHING (light only).
        assert_eq!(rng, mirror, "the two NextFloat + no ambient draw");
    }

    /// `NPC.cs:19057-19133` — the 693's book teleport: the >125-tile
    /// Euclidean bail draws NOTHING; a nearby dungeon-wall book tile is
    /// found via the Next(2) direction seed + the X-then-Y pairs, the
    /// horizontal scan and both wall scans, and the destination is
    /// `(bookX - direction, bookY + 1)` (`:19111-19112`).
    #[test]
    fn w4_g5_the_librarian_skeleton_book_teleport_bail_and_search() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let tp = TelefragPlayer::from_player(&p);
        // The far bail: self at tile 10, target at tile 300 (>125 tiles).
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        let spot = attempt_find_teleport_spot_near_books(
            &w, &mut rng, (10.0 * 16.0, 110.0 * 16.0), (300, 117), 30, &tp,
        );
        assert!(spot.is_none());
        assert_eq!(rng, before, "the >125-tile bail consumes no draws");

        // The success half: the first accepted pair's scan lands on a
        // boundary column (91 or 109), the down scan finds the shelf at
        // row 130, and the destination is (bookX - direction, 131).
        let w2 = dungeon_book_corridor();
        let mut rng2 = UnifiedRandom::new(7);
        let spot2 = attempt_find_teleport_spot_near_books(
            &w2,
            &mut rng2,
            (100.0 * 16.0, 116.0 * 16.0),
            (100, 110),
            10,
            &tp,
        );
        // `:19068` — the Next(2) direction seed; the accepted attempt
        // flips it once (`:19082`) and returns.
        let mut replay = UnifiedRandom::new(7);
        let direction = (replay.next_max(2) * 2 - 1) * -1;
        // `:19071-19072` — the X-then-Y pairs. Only an x in 91..=109 passes
        // the wall gate: 90/110 are the solid boundary columns (active).
        let mut attempts = 0;
        loop {
            let x = replay.next_range(90, 111);
            let _y = replay.next_range(100, 121);
            attempts += 1;
            if matches!(x, 91..=109) {
                break;
            }
            assert!(attempts < 100, "the fixture always lands on a boundary");
        }
        assert_eq!(replay, rng2, "the Next(2) seed + the pair draws");
        let book_x = if direction < 0 { 91 } else { 109 };
        assert_eq!(
            spot2,
            Some((book_x - direction, 131)),
            "the shelf at row 130 -> (bookX - direction, bookY + 1)"
        );
    }

    /// `NPC.cs:19135-19182` — the vertical book scan: a `TileID.Books`
    /// tile is the hit, a solid tile stops the scan, the telefrag union
    /// skips the book (returns false, not out-of-bounds), and leaving the
    /// world reports out-of-bounds.
    #[test]
    fn w4_g5_the_book_search_wall_walks_the_column() {
        let mut w = World::new("t".into(), 200, 200);
        // Column 50: dungeon wallpaper rows 90..=160, a shelf at 120 and a
        // solid floor at 150.
        for y in 90..=160 {
            let i = w.index(50, y);
            w.tiles[i] = Tile { wall: 7, ..Default::default() };
        }
        let i = w.index(50, 120);
        w.tiles[i] = Tile { kind: 50, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let i = w.index(50, 150);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let far = TelefragPlayer {
            x: 10.0,
            y: 10.0,
            width: 20,
            height: 42,
            vx: 0.0,
            vy: 0.0,
            dead: false,
        };
        // Downward from 110 hits the shelf at 120 (`:19152-19178`).
        assert_eq!(
            book_search_wall(&w, 50, 110, true, &far),
            (Some((50, 120)), false)
        );
        // Upward from 140 finds the same shelf (`:19120-19130` shape).
        assert_eq!(
            book_search_wall(&w, 50, 140, false, &far),
            (Some((50, 120)), false)
        );
        // The solid floor stops the downward scan, no book below.
        assert_eq!(book_search_wall(&w, 50, 140, true, &far), (None, false));
        // A telefrag union over the shelf skips it (`:19173-19176`).
        let on_book = TelefragPlayer {
            x: 50.0 * 16.0,
            y: 120.0 * 16.0,
            ..far
        };
        assert_eq!(
            book_search_wall(&w, 50, 110, true, &on_book),
            (None, false)
        );
        // Off the bottom of the world is the out-of-bounds arm (`:19145-19148`).
        assert_eq!(book_search_wall(&w, 50, 199, true, &far), (None, true));
    }

    /// W4-d52 — the caster teleport burst (2 x 50 type-27 dust) ordered
    /// against the C# draw stream; ai[2]/ai[3] zero after the machine.
    #[test]
    fn w4_d52_the_caster_teleport_burst_mirrors_the_pool() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::DarkCaster, 100.0 * 16.0, 110.0 * 16.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[2] = 60.0;
        n.ai[3] = 120.0;
        let (bw, bh) = n.size();
        let (bw, bh) = (bw as i32, bh as i32);
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        let mut rng = UnifiedRandom::new(52);
        let mut probe = UnifiedRandom::new(52);
        let mut dust = tr_core::particles::DustPool::new();
        ai_style_8_step(&mut n, &w, &p, &mut rng, &mut dust, &ctx);
        // The DarkCaster's burst is type 172 with a CONSTANT scale — no
        // Next(1,3) argument (`:20945-20950`): 2 × 50 × NewDust only.
        for _ in 0..100 {
            burst_block(&mut probe, 172, bw, bh);
        }
        // The DarkCaster ambient gate spawns when `Next(3) != 0`; a pass
        // then runs one extra type-172 NewDust (`:21382-21392`).
        let ambient_pass = probe.next_max(3) != 0;
        if ambient_pass {
            burst_block(&mut probe, 172, bw, bh);
        }
        assert_eq!(rng, probe, "both bursts + the ambient arm");
        assert_eq!(
            dust.slots().iter().filter(|s| s.active).count(),
            100 + ambient_pass as usize
        );
        assert_eq!(n.ai[2], 0.0);
        assert_eq!(n.ai[3], 0.0);
    }

    /// W4-d52 — `NPC.cs:21371-21469`: the ambient tail's per-kind gate
    /// census. 29/45 `Next(5)==0`, 32 `Next(3)!=0`, the else group (24)
    /// `Next(6)==0` — the gate draw runs EVERY tick; 533 draws NOTHING.
    /// The mirror replays 200 ticks per kind from one seed, draining the
    /// pool per tick so the census stays on the empty-pool path.
    #[test]
    fn w4_d52_caster_ambient_dust_gates_match_the_oracle() {
        let w = ground_air();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        for kind in [
            NpcKind::GoblinSorcerer,
            NpcKind::Tim,
            NpcKind::DarkCaster,
            NpcKind::FireImp,
            NpcKind::DesertDjinn,
        ] {
            let mut n = Npc::new(kind, 40.0 * 16.0, 110.0 * 16.0, 1, 0.0);
            n.hp = n.max_hp;
            n.vx = 2.0;
            n.vy = -1.0;
            let (bw, bh) = n.size();
            let (bw, bh) = (bw as i32, bh as i32);
            let mut rng = UnifiedRandom::new(52);
            let mut probe = UnifiedRandom::new(52);
            let mut dust = tr_core::particles::DustPool::new();
            let mut passes = 0;
            for tick in 0..200 {
                caster_ambient_dust(&n, &mut rng, &mut dust, &ctx, &w);
                let pass = match kind {
                    NpcKind::GoblinSorcerer | NpcKind::Tim => probe.next_max(5) == 0,
                    NpcKind::DarkCaster => probe.next_max(3) != 0,
                    NpcKind::DesertDjinn => false,
                    _ => probe.next_max(6) == 0,
                };
                if pass {
                    passes += 1;
                    let ty = match kind {
                        NpcKind::GoblinSorcerer | NpcKind::Tim => 27,
                        NpcKind::DarkCaster => 172,
                        _ => 6,
                    };
                    burst_block(&mut probe, ty, bw, bh);
                }
                assert_eq!(rng, probe, "{kind:?} ambient stream @{tick}");
                for s in dust.slots_mut() {
                    s.active = false;
                }
            }
            match kind {
                NpcKind::DesertDjinn => {
                    assert_eq!(passes, 0, "533 is light-only");
                    assert_eq!(rng, UnifiedRandom::new(52), "533 drew nothing");
                }
                NpcKind::DarkCaster => assert!(passes > 100, "the 2-in-3 gate fired {passes}/200"),
                _ => assert!(passes > 5 && passes < 80, "the gate fired {passes}/200"),
            }
        }
    }

    /// W4-d52 — the ambient post-spawn writes per kind: 29/45 noGravity +
    /// velocity.X * 0.5 + velocity.Y = -2 (`:21378-21379`); 32 noGravity +
    /// X * 0.3, Y * 0.2 then -1 (`:21388-21390`); the else group noGravity
    /// + the C#'s literal x1 writes (`:21465-21466`).
    #[test]
    fn w4_d52_caster_ambient_dust_writes_the_post_fields() {
        let w = ground_air();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        for kind in [NpcKind::Tim, NpcKind::DarkCaster, NpcKind::FireImp] {
            let mut n = Npc::new(kind, 40.0 * 16.0, 110.0 * 16.0, 1, 0.0);
            n.hp = n.max_hp;
            n.vx = 2.0;
            n.vy = -1.0;
            let mut rng = UnifiedRandom::new(0);
            let mut dust = tr_core::particles::DustPool::new();
            loop {
                caster_ambient_dust(&n, &mut rng, &mut dust, &ctx, &w);
                if dust.slot(0).active {
                    break;
                }
            }
            let d = dust.slot(0);
            assert!(d.no_gravity, "{kind:?} noGravity");
            match kind {
                NpcKind::Tim => {
                    assert_eq!(d.dust_type, 27);
                    assert_eq!(d.velocity.y, -2.0, "the Y overwrite");
                }
                NpcKind::DarkCaster => {
                    assert_eq!(d.dust_type, 172);
                    // The block's Y roll * 0.2 - 1 stays below -0.6.
                    assert!(d.velocity.y < -0.6, "the Y * 0.2 - 1 lift");
                }
                _ => assert_eq!(d.dust_type, 6),
            }
        }
    }

    /// A02-0051 / `NPC.cs:63087-63093` — 21 books in the 20x30 search box
    /// must not write `books[20]` (the C# `nearbyBooks[20]` fault / Rust
    /// panic): the port caps at the first 20 row-major books and still draws
    /// exactly one `Next(20)`.
    #[test]
    fn a02_0051_find_nearby_book_caps_at_20_without_panicking() {
        let mut w = World::new("t".into(), 200, 200);
        // Row-major first 20: (10..30, 10); the 21st book is (10, 11).
        for x in 10..30 {
            let i = w.index(x, 10);
            w.tiles[i] = Tile { kind: 50, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let i = w.index(10, 11);
        w.tiles[i] = Tile { kind: 50, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        for seed in 0..64i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut mirror = UnifiedRandom::new(seed);
            let book = find_nearby_book(&w, (10, 10), 20, 30, &mut rng);
            let (bx, by) = book.expect("books are found");
            assert_eq!(by, 10, "only the first 20 row-major books are candidates");
            assert!((10..30).contains(&bx), "the chosen book is in row 10");
            let _ = mirror.next_max(20);
            assert_eq!(rng, mirror, "exactly one Next(20) draw");
        }
    }

    /// C0306 / `NPC.cs:21169,21208,21255,21265,21321` — a netMode==1 client
    /// skips the teleport search and every spawn/RNG block while the
    /// unconditional Item8 puffs still play; the host keeps the old path.
    #[test]
    fn a5_c0306_ai_style_8_client_skips_teleport_and_spawns() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 110.0 * 16.0);
        // Teleport attempt: ai[0] 649 -> 650, but the client skips the block.
        let mut client = Npc::new(NpcKind::GoblinSorcerer, 100.0 * 16.0, 110.0 * 16.0, 1, 0.0);
        client.buffs.net_mode = 1;
        client.ai[0] = 649.0;
        let mut rng = UnifiedRandom::new(7);
        let _ = step_solo(&mut client, &w, &p, &mut rng);
        assert_eq!(client.ai[0], 650.0, "client never enters the >=650 teleport wrap");
        assert_eq!(client.ai[2], 0.0);
        let mut host = Npc::new(NpcKind::GoblinSorcerer, 100.0 * 16.0, 110.0 * 16.0, 1, 0.0);
        host.ai[0] = 649.0;
        let mut rng = UnifiedRandom::new(7);
        let _ = step_solo(&mut host, &w, &p, &mut rng);
        assert_eq!(host.ai[0], 1.0, "host wraps the teleport counter");

        // Standard shoot tick (ai[1] 26 -> 25 = num89): sound on both sides,
        // the Chaos Ball spawn only on the host.
        let mut client = Npc::new(NpcKind::GoblinSorcerer, 100.0 * 16.0, 110.0 * 16.0, 2, 0.0);
        client.buffs.net_mode = 1;
        client.ai[0] = 50.0;
        client.ai[1] = 26.0;
        let mut rng = UnifiedRandom::new(9);
        let shot = step_solo(&mut client, &w, &p, &mut rng);
        assert!(shot.is_none(), "client queues no Chaos Ball");
        assert!(client
            .wants_sound
            .iter()
            .any(|s| matches!(s.cue, crate::npc::NpcSoundCue::Item8)));
        let mut host = Npc::new(NpcKind::GoblinSorcerer, 100.0 * 16.0, 110.0 * 16.0, 2, 0.0);
        host.ai[0] = 50.0;
        host.ai[1] = 26.0;
        let mut rng = UnifiedRandom::new(9);
        let shot = step_solo(&mut host, &w, &p, &mut rng);
        assert!(
            matches!(shot, Some(CasterShot { kind: NpcKind::ChaosBall, .. })),
            "host spawns the ball"
        );

        // Fire Imp (ai[1] 11 -> 10): sound on both sides, sphere host-only.
        let mut imp = Npc::new(NpcKind::FireImp, 100.0 * 16.0, 110.0 * 16.0, 1, 0.0);
        imp.buffs.net_mode = 1;
        imp.ai[0] = 50.0;
        imp.ai[1] = 11.0;
        let mut rng = UnifiedRandom::new(11);
        let shot = step_solo(&mut imp, &w, &p, &mut rng);
        assert!(shot.is_none(), "client Fire Imp queues no sphere");
        assert!(imp
            .wants_sound
            .iter()
            .any(|s| matches!(s.cue, crate::npc::NpcSoundCue::Item8)));
        let mut imp_host = Npc::new(NpcKind::FireImp, 100.0 * 16.0, 110.0 * 16.0, 1, 0.0);
        imp_host.ai[0] = 50.0;
        imp_host.ai[1] = 11.0;
        let mut rng = UnifiedRandom::new(11);
        let shot = step_solo(&mut imp_host, &w, &p, &mut rng);
        assert!(
            matches!(shot, Some(CasterShot { kind: NpcKind::BurningSphere, .. })),
            "host Fire Imp spawns the sphere"
        );
    }
}
