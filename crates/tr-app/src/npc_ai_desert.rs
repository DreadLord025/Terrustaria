//! W4-f42 (sandstorm second half) — the desert debris + family AI machines.
//!
//! The `NPC.cs:3949-4018` sandstorm spawn arm picks these kinds; this module
//! ports their `AI()` arms' velocity/state cores (pure — the caller in
//! `npc.rs` integrates, the `update_cave_bat` convention):
//! * **Vulture (61)** — aiStyle 17 (`NPC.cs:24166-24296`): the perched
//!   takeoff + the bounce-flight chase. The live machine is
//!   `npc_ai_style17::ai_style17`; the `vulture_ai` copy below is a dead
//!   legacy duplicate with no production caller.
//! * **Antlion (69)** — aiStyle 19 (`NPC.cs:24552-24687`): the buried
//!   sand-ball spit + the surface emergence. The machine itself is
//!   `npc_ai_style19::ai_style19` (the single 1:1 port); `antlion_ai` below
//!   only adapts its effect queues onto the `Npc` seams.
//! * **FlyingAntlion (581)** — aiStyle 44 (`NPC.cs:31115-31384`, the 581
//!   rows `:31247-31279`): the bounce-flight hover. The live machine is
//!   `npc_ai_style44::style44_step`; the `flying_antlion_ai` copy below is
//!   a dead legacy duplicate with no production caller.
//! * **Tumbleweed (546)** — aiStyle 26: the shared `AI_026_Unicorns` core
//!   rides `npc_ai_unicorn::unicorn_step` (the 315/329 machine) with the 546
//!   branches woven in there; this module owns only the pre-pass inputs.
//!
//! The arms return [`DesertOutcome`] — the per-tick `noGravity`/`noTileCollide`
//! flags the C# AI writes (`NPC.cs:24168`/`:24660-24666`/`:31117`); the caller
//! picks the integration path off them (the style71 `out.no_gravity`
//! convention). The mummies + WalkingAntlion (aiStyle 3) ride the shared
//! `update_zombie` machine — their speed rows live in `npc_ai3_speeds`.
//!
//! RNG (`Main.rand` rides the `UpdateNPCs` stream): the Vulture/FlyingAntlion
//! draw nothing; the Antlion's burrow-dust arm (`NPC.cs:24667-24680`) draws
//! `Next(2)` + the optional `Next(2)` noGravity/scale gate around its
//! `NewDust` (type 32), whose own cull/pressure/default draws ride the same
//! stream.

use crate::npc::{Npc, NpcKind};
use crate::npc_target::{session_candidate_for, target_closest};
use crate::player::Player;
use tr_core::particles::{DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

/// The per-tick gravity/collision flags the C# AI writes — the caller
/// integrates off them (the style71 `out.no_gravity` convention).
#[derive(Clone, Copy, Debug, Default)]
pub struct DesertOutcome {
    pub no_gravity: bool,
    pub no_tile_collide: bool,
}

/// W4-f42 — `AI_017` (`NPC.cs:24166-24296`), the Vulture's perched takeoff +
/// bounce-flight chase. Returns the noGravity flag (false while perched).
pub fn vulture_ai(npc: &mut Npc, world: &World, player: &Player, ticker: u64) -> DesertOutcome {
    let (w, h) = npc.size();
    npc.wet = crate::npc::is_wet(world, npc.x, npc.y, w, h);
    let mut out = DesertOutcome { no_gravity: true, no_tile_collide: false };
    if npc.ai[0] == 0.0 {
        // `:24169-24191` — the perch: noGravity false, TargetClosest, then
        // the takeoff gate (moving, or the player inside the ±100 box, or
        // hurt).
        out.no_gravity = false;
        let c = session_candidate_for(player, npc.kind);
        target_closest(npc, world, &[c], true, 17, ticker);
        if npc.vx != 0.0 || npc.vy < 0.0 || (npc.vy as f64) > 0.3 {
            npc.ai[0] = 1.0;
            npc.net_update = true;
        } else {
            let px = player.x as i32;
            let py = player.y as i32;
            let pw = player.width as i32;
            let ph = player.height as i32;
            let nx = npc.x as i32 - 100;
            let ny = npc.y as i32 - 100;
            let nw = w as i32 + 200;
            let nh = h as i32 + 200;
            let intersects = nx < px + pw && nx + nw > px && ny < py + ph && ny + nh > py;
            if intersects || npc.hp < npc.max_hp {
                npc.ai[0] = 1.0;
                npc.vy -= 6.0;
                npc.net_update = true;
            }
        }
    } else if !player.dead {
        // `:24192-24281` — the flight: the collideX/collideY bounces, the
        // TargetClosest, the ±3 approach, the vertical hover.
        if npc.collide_x {
            npc.vx = npc.old_vx * -0.5;
            if npc.facing == -1 && npc.vx > 0.0 && npc.vx < 2.0 {
                npc.vx = 2.0;
            }
            if npc.facing == 1 && npc.vx < 0.0 && npc.vx > -2.0 {
                npc.vx = -2.0;
            }
        }
        if npc.collide_y {
            npc.vy = npc.old_vy * -0.5;
            if npc.vy > 0.0 && npc.vy < 1.0 {
                npc.vy = 1.0;
            }
            if npc.vy < 0.0 && npc.vy > -1.0 {
                npc.vy = -1.0;
            }
        }
        let c = session_candidate_for(player, npc.kind);
        target_closest(npc, world, &[c], true, 17, ticker);
        if npc.facing == -1 && npc.vx > -3.0 {
            npc.vx -= 0.1;
            if npc.vx > 3.0 {
                npc.vx -= 0.1;
            } else if npc.vx > 0.0 {
                npc.vx -= 0.05;
            }
            if npc.vx < -3.0 {
                npc.vx = -3.0;
            }
        } else if npc.facing == 1 && npc.vx < 3.0 {
            npc.vx += 0.1;
            if npc.vx < -3.0 {
                npc.vx += 0.1;
            } else if npc.vx < 0.0 {
                npc.vx += 0.05;
            }
            if npc.vx > 3.0 {
                npc.vx = 3.0;
            }
        }
        // `:24251-24280` — the hover: num261 the |centre-x| gap, num262 the
        // player's TOP minus half-height (−100 more when the gap > 50).
        let num261 = (npc.x + (w as i32 / 2) as f32
            - (player.x + (player.width as i32 / 2) as f32))
            .abs();
        let mut num262 = player.y - (h as i32 / 2) as f32;
        if num261 > 50.0 {
            num262 -= 100.0;
        }
        if npc.y < num262 {
            npc.vy += 0.05;
            if npc.vy < 0.0 {
                npc.vy += 0.01;
            }
        } else {
            npc.vy -= 0.05;
            if npc.vy > 0.0 {
                npc.vy -= 0.01;
            }
        }
        npc.vy = npc.vy.clamp(-3.0, 3.0);
    }
    // `:24282-24294` — the wet arm.
    if npc.wet {
        if npc.vy > 0.0 {
            npc.vy *= 0.95;
        }
        npc.vy -= 0.5;
        if npc.vy < -4.0 {
            npc.vy = -4.0;
        }
        let c = session_candidate_for(player, npc.kind);
        target_closest(npc, world, &[c], true, 17, ticker);
    }
    out
}

/// W4-f42 — `AI_019` (`NPC.cs:24552-24687`), the Antlion's buried spit +
/// surface emergence. Delegates to `npc_ai_style19::ai_style19` and queues
/// its effects (the sand-ball shot into `wants_hostile_shot_ai`, the Item5
/// cue into `wants_sound`); the emergence flags come back as
/// [`DesertOutcome`]. The burrow-dust arm (`:24667-24680`) spawns the
/// type-32 puff on the caller's stream.
pub fn antlion_ai(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    ticker: u64,
) -> DesertOutcome {
    // ONE aiStyle-19 machine: `npc_ai_style19::ai_style19` is the 1:1
    // `AI_019` port (`NPC.cs:24552-24687`). This wrapper was a second,
    // independently written copy; it now only adapts the machine's effect
    // queues onto the `Npc` seams (`wants_sound` / `wants_hostile_shot_ai`).
    let c = session_candidate_for(player, npc.kind);
    let (outcome, fx) =
        crate::npc_ai_style19::ai_style19(npc, world, &[c], ticker, rng, dust, dust_ctx);
    for (_, x, y) in fx.sounds {
        npc.wants_sound.push(crate::npc::NpcSoundRequest {
            cue: crate::npc::NpcSoundCue::Item5,
            x,
            y,
        });
    }
    npc.wants_hostile_shot_ai.extend(fx.shots);
    // The C# `noGravity`/`noTileCollide` writes are persistent NPC fields
    // (`NPC.cs:24660-24666`); latch the tick's pair so an out-of-world probe
    // (`catch { return; }` `:24683-24686`) reads back the previous values.
    npc.live_no_gravity = outcome.no_gravity;
    npc.live_no_tile_collide = outcome.no_tile_collide;
    DesertOutcome {
        no_gravity: outcome.no_gravity,
        no_tile_collide: outcome.no_tile_collide,
    }
}

/// W4-f42 — `AI_044` (`NPC.cs:31115-31384`), the FlyingAntlion's bounce-flight
/// hover (the 581 rows `:31247-31279`). Always noGravity.
pub fn flying_antlion_ai(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    ticker: u64,
) -> DesertOutcome {
    let (w, h) = npc.size();
    npc.wet = crate::npc::is_wet(world, npc.x, npc.y, w, h);
    // `:31118-31141` — the collideX/collideY direction flips.
    if npc.collide_x {
        npc.facing = if npc.old_vx > 0.0 { -1 } else { 1 };
        npc.vx = npc.facing as f32;
    }
    if npc.collide_y {
        npc.direction_y = if npc.old_vy > 0.0 { -1 } else { 1 };
        npc.vy = npc.direction_y as f32;
    }
    // `:31190-31205` — the target refresh: the 90-tick cooldown while the
    // player is wet/dead/out-of-line, else the decrement.
    let num663 = npc.target;
    let num664 = npc.facing;
    let can_hit = crate::projectile::can_hit(
        world,
        npc.x + w * 0.5,
        npc.y + h * 0.5,
        1.0,
        1.0,
        player.center().0,
        player.center().1,
        1.0,
        1.0,
    );
    let c = session_candidate_for(player, npc.kind);
    if npc.target == 255 || player.wet || player.dead || can_hit {
        npc.ai[0] = 90.0;
        target_closest(npc, world, &[c], true, 44, ticker);
    } else if npc.ai[0] > 0.0 {
        npc.ai[0] -= 1.0;
        target_closest(npc, world, &[c], true, 44, ticker);
    }
    if npc.net_update && num663 == npc.target && num664 == npc.facing {
        npc.net_update = false;
    }
    // `:31247-31256` — the 581 rows: accel 0.06, vertical 0.02, cap 4,
    // vertical cap 2, dead-zone 40, far 150.
    let mut num665 = 0.06f32;
    let mut num666 = 0.02f32;
    let mut num667 = 4.0f32;
    let num668 = 2.0f32;
    let num669 = 40.0f32;
    let num670 = 150.0f32;
    let num671 = (npc.x + (w as i32 / 2) as f32
        - (player.x + (player.width as i32 / 2) as f32))
        .abs();
    let mut num672 = player.center().1 - (h as i32 / 2) as f32;
    // `:31256-31278` — the rotation + the same-type separation (the siblings
    // pre-pass, the Tumbleweed convention).
    npc.rotation = npc.vx * 0.1;
    for &(sx, sy) in &npc.tumbleweed_siblings {
        if (npc.x - sx).abs() + (npc.y - sy).abs() < w {
            if npc.x < sx {
                npc.vx -= 0.05;
            } else {
                npc.vx += 0.05;
            }
            if npc.y < sy {
                npc.vy -= 0.05;
            } else {
                npc.vy += 0.05;
            }
        }
    }
    // `:31295-31308` — the idle drift.
    if npc.ai[0] <= 0.0 {
        num667 *= 0.8;
        num665 *= 0.7;
        num672 = npc.y + h * 0.5 + (npc.direction_y * 1000) as f32;
        if npc.vx < 0.0 {
            npc.facing = -1;
        } else if npc.vx > 0.0 || npc.facing == 0 {
            npc.facing = 1;
        }
    }
    // `:31309-31343` — the horizontal approach.
    if num671 > num669 {
        if npc.facing == -1 && npc.vx > 0.0 - num667 {
            npc.vx -= num665;
            if npc.vx > num667 {
                npc.vx -= num665;
            } else if npc.vx > 0.0 {
                npc.vx -= num665 / 2.0;
            }
            if npc.vx < 0.0 - num667 {
                npc.vx = 0.0 - num667;
            }
        } else if npc.facing == 1 && npc.vx < num667 {
            npc.vx += num665;
            if npc.vx < 0.0 - num667 {
                npc.vx += num665;
            } else if npc.vx < 0.0 {
                npc.vx += num665 / 2.0;
            }
            if npc.vx > num667 {
                npc.vx = num667;
            }
        }
    }
    // `:31344-31371` — the vertical hover.
    if num671 > num670 {
        num672 -= num670 / 2.0;
    }
    if npc.y < num672 {
        npc.vy += num666;
        if npc.vy < 0.0 {
            npc.vy += num666;
        }
    } else {
        npc.vy -= num666;
        if npc.vy > 0.0 {
            npc.vy -= num666;
        }
    }
    npc.vy = npc.vy.clamp(0.0 - num668, num668);
    // `:31372-31383` — the wet arm.
    if npc.wet {
        if npc.vy > 0.0 {
            npc.vy *= 0.95;
        }
        npc.vy -= 0.5;
        if npc.vy < -4.0 {
            npc.vy = -4.0;
        }
    }
    DesertOutcome { no_gravity: true, no_tile_collide: false }
}

/// W4-f42 — the aiStyle-3 desert walkers (the mummies + WalkingAntlion +
/// GiantWalkingAntlion, `NPC.cs:14868-14880`) ride the shared
/// `update_zombie` machine (the C#'s `AI_003_Fighters` is one arm per style;
/// the per-type speed rows live in `npc_ai3_speeds`).
pub fn is_desert_walker(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::Mummy
            | NpcKind::DarkMummy
            | NpcKind::BloodMummy
            | NpcKind::LightMummy
            | NpcKind::WalkingAntlion
            | NpcKind::GiantWalkingAntlion
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    fn ground_air() -> World {
        let mut w = World::new("desert".into(), 200, 200);
        for x in 0..200 {
            for y in 120..200 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 53, ..Default::default() };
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

    /// `NPC.cs:24169-24191` — the perched Vulture takes off when the player
    /// enters the ±100 box, gaining the −6 vy lift.
    #[test]
    fn the_vulture_takes_off_when_the_player_near() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::Vulture, 96.0 * 16.0, 120.0 * 16.0 - 36.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 0.0;
        let out = vulture_ai(&mut n, &w, &p, 0);
        assert_eq!(n.ai[0], 1.0, "the takeoff fired");
        assert!(n.vy < 0.0, "the −6 lift");
        assert!(!out.no_gravity, "the perch tick keeps gravity");
    }

    /// `NPC.cs:24654-24663` — the Antlion emerges (noGravity + noTileCollide,
    /// vy −0.2) when solid sand sits under its feet.
    #[test]
    fn the_antlion_emerges_over_solid_ground() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::Antlion, 96.0 * 16.0, 120.0 * 16.0 - 24.0, 1, 0.0);
        n.hp = n.max_hp;
        n.direction_y = -1;
        n.ai[0] = 0.0;
        let mut rng = UnifiedRandom::new(7);
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        };
        let out = antlion_ai(&mut n, &w, &p, &mut rng, &mut dust, &ctx, 7);
        assert!(out.no_gravity && out.no_tile_collide, "the emergence flags");
        assert_eq!(n.vy, -0.2);
        assert_eq!(n.target_set_frame, 7, "the ticker stamp (NPC.cs:78736)");
    }

    /// `NPC.cs:31256` — the FlyingAntlion's rotation follows vx * 0.1.
    #[test]
    fn the_flying_antlion_rotates_with_velocity() {
        let w = ground_air();
        let p = player_at(100.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::FlyingAntlion, 96.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        n.hp = n.max_hp;
        n.vx = 2.0;
        let out = flying_antlion_ai(&mut n, &w, &p, 0);
        assert!((n.rotation - 0.2).abs() < 1e-6, "rotation = vx * 0.1");
        assert!(out.no_gravity);
    }

    /// F102 c1060 — the Vulture's perched takeoff box reads the LIVE player
    /// hitbox (`Main.player[target].width/height`, `NPC.cs:24182-24183`), not
    /// the stock WIDTH/HEIGHT constants: a mount-widened player outside the
    /// constant box still triggers the ±100 intersect.
    #[test]
    fn c1060_vulture_takeoff_uses_the_live_player_box() {
        let w = ground_air();
        let mut p = player_at(1406.0, 1800.0);
        p.width = 40.0; // mount-shrunk/widened live box
        let mut n = Npc::new(NpcKind::Vulture, 96.0 * 16.0, 120.0 * 16.0 - 36.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 0.0;
        vulture_ai(&mut n, &w, &p, 0);
        assert_eq!(n.ai[0], 1.0, "the live box intersects the ±100 rect");
        assert!(n.vy < 0.0, "the −6 lift");
        // The stock 20-px box (right edge 1426) misses the 1436 left edge.
        let mut narrow = player_at(1406.0, 1800.0);
        narrow.width = 20.0;
        let mut n2 = Npc::new(NpcKind::Vulture, 96.0 * 16.0, 120.0 * 16.0 - 36.0, 1, 0.0);
        n2.hp = n2.max_hp;
        n2.ai[0] = 0.0;
        vulture_ai(&mut n2, &w, &narrow, 0);
        assert_eq!(n2.ai[0], 0.0, "the narrow box stays perched");
    }

    /// F102 c1060 — `session_candidate_for` carries `Player.npcTypeNoAggro
    /// [type]` (`NPC.cs:78703` / `:78694`): a no-aggro player does not turn
    /// the perched Vulture (`faceTarget = false` keeps the old direction).
    #[test]
    fn c1060_vulture_target_respects_npc_type_no_aggro() {
        let w = ground_air();
        let mut p = player_at(1000.0 * 16.0, 116.0 * 16.0);
        let mut n = Npc::new(NpcKind::Vulture, 96.0 * 16.0, 120.0 * 16.0 - 36.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 0.0;
        n.facing = -1;
        n.sprite_dir = -1;
        vulture_ai(&mut n, &w, &p, 0);
        assert_eq!(n.facing, 1, "a normal player turns the vulture toward them");
        let mut calm = player_at(1000.0 * 16.0, 116.0 * 16.0);
        calm.npc_type_no_aggro[NpcKind::Vulture.cs_id() as usize] = true;
        let mut n2 = Npc::new(NpcKind::Vulture, 96.0 * 16.0, 120.0 * 16.0 - 36.0, 1, 0.0);
        n2.hp = n2.max_hp;
        n2.ai[0] = 0.0;
        n2.facing = -1;
        n2.sprite_dir = -1;
        vulture_ai(&mut n2, &w, &calm, 0);
        assert_eq!(n2.facing, -1, "npcTypeNoAggro leaves the direction alone");
    }
}
