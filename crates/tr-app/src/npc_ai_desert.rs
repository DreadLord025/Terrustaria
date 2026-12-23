//! W4-f42 (sandstorm second half) — the desert debris + family AI machines.
//!
//! The `NPC.cs:3949-4018` sandstorm spawn arm picks these kinds:
//! * **Antlion (69)** — aiStyle 19 (`NPC.cs:24552-24687`): the buried
//!   sand-ball spit + the surface emergence. The machine itself is
//!   `npc_ai_style19::ai_style19` (the single 1:1 port); `antlion_ai` below
//!   only adapts its effect queues onto the `Npc` seams.
//! * **Tumbleweed (546)** — aiStyle 26: the shared `AI_026_Unicorns` core
//!   rides `npc_ai_unicorn::unicorn_step` (the 315/329 machine) with the 546
//!   branches woven in there; this module owns only the pre-pass inputs.
//! * **Vulture (61)** — aiStyle 17 (`NPC.cs:24166-24296`) lives in
//!   `npc_ai_style17::ai_style17`.
//! * **FlyingAntlion (581)** — aiStyle 44 (`NPC.cs:31115-31384`, the 581
//!   rows `:31247-31279`) lives in `npc_ai_style44::style44_step`.
//!
//! `antlion_ai` returns [`DesertOutcome`] — the per-tick `noGravity`/`noTileCollide`
//! flags the C# AI writes (`NPC.cs:24660-24666`); the caller
//! picks the integration path off them (the style71 `out.no_gravity`
//! convention). The mummies + WalkingAntlion (aiStyle 3) ride the shared
//! `update_zombie` machine — their speed rows live in `npc_ai3_speeds`.
//!
//! RNG (`Main.rand` rides the `UpdateNPCs` stream): the Antlion's burrow-dust
//! arm (`NPC.cs:24667-24680`) draws
//! `Next(2)` + the optional `Next(2)` noGravity/scale gate around its
//! `NewDust` (type 32), whose own cull/pressure/default draws ride the same
//! stream.

use crate::npc::Npc;
use crate::npc_target::session_candidate_for;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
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
}
