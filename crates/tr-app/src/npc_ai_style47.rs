//! The aiStyle-47 family arm — `AI_047_GolemFist` (`NPC.cs:19280-19554`),
//! the Golem's two lunging fists (the left 247 / the right 248,
//! `SetDefaults` `NPC.cs:12233-12246`: 40x30, aiStyle 47, dmg 59, def 28,
//! 10000 HP, `noGravity`, `alpha = 255`, kb 0). This module is the
//! UNWIRED reference port of the method: the live aiStyle-47 dispatch
//! (`npc.rs`'s `match self.kind.ai_style()`) reaches
//! `ai_047_golem_fist_family` → `update_golem_rng`'s fist branch, not this
//! file's `ai_047_golem_fist`; the in-file tests drive the live axis
//! (`Npc::update_rng`). The body below is kept faithful to the C# for
//! reference and for the direct-call witnesses in `npc.rs`.
//!
//! Audit v2 a04-s106-3: this is a second, already-stale copy of the machine
//! (the live path is `npc.rs`'s `update_golem_rng` fist branch). Deleting it
//! also retires `npc.rs`'s five direct-call witnesses (`the_golem_family_
//! spawn_fade`, `the_golem_fist_side_gate_and_damage_tiers`,
//! `the_golem_fists_follow_wind_up_and_dash`), the `mod` line in
//! `main.rs` and the `anchors.txt` canary row — a cross-file change left to
//! the aiStyle-47 wiring wave. Until then `ai_047_golem_fist` carries
//! `#[cfg(test)]`, so the duplicate is NOT compiled into the shipping crate
//! (the spec's "#[cfg(test)]-only" option): `update_golem_rng`'s fist branch
//! is the single shipped implementation.
//!
//! The machine: the tether to the body's anchor (the follow, state 0), the
//! 60-contact cadence into the 30-tick wind-up (state 1), the dash
//! (state 2) and the dead state-3 hover. The anchor rides the World's
//! `golem_*` write-through (`world_sim/npcs.rs`'s pre-pass hoist — the
//! body's centre / velocity / life ratio), the one-tick shape recorded
//! in ANALYSIS "The Golem family's display".
//!
//! RNG-free by construction: the C#'s only `Main.rand` draws in this arm
//! are the dust spawns — the wind-up's two `NextVector2Circular`
//! (`:19390`/`:19392`) and the dash's `Next(2)` gate + `NextVector2Circular`
//! (`:19467`/`:19470`). The dust is a documented skip in this reference
//! copy, so the arm draws no random number and needs no stream (the signature
//! carries none).
//!
//! Documented deviations (ANALYSIS "The Golem family's display"):
//! * `GetMyBalance` (`:19282`) is the shared gate
//!   (`npc_ai_golem::enrage_balance`): solo 1, `+3` on `Main.getGoodWorld`
//!   (`:19283-19286`, the FTW seed) and `*2` outside both the temple and
//!   the jungle (or above the world surface) (`:19287-19290`).
//! * The dust arms (`:19386-19402`, `:19467-19472`) and the dash's Item14
//!   sound (`:19463-19466`) / good-world torch break (`:19444-19461`) are
//!   skipped.
//! * The dash releases the fly-through once past the player
//!   (`:19473-19494`), then moves under `UpdateCollision`, so a wall can
//!   set `collideX`/`collideY` and end the dash (`:19495`); the follow
//!   and the wind-up stay `noTileCollide`.
//! * The state-3 hover (`:19501-19553`) is dead in the vanilla AI (nothing
//!   sets `ai[0] = 3` for the fists) and is not carried.

#[cfg(test)]
use crate::npc::{Npc, NpcKind};
#[cfg(test)]
use crate::player::Player;
#[cfg(test)]
use tr_core::World;

/// `AI_047_GolemFist` (`NPC.cs:19280-19554`) for one fist, then the
/// `noTileCollide`/`UpdateCollision` step. `left` is the type-247 arm (the
/// `this.type == 247` folds); the right fist is 248.
///
/// `#[cfg(test)]` (audit v2 a04-s106-3): this second copy is not compiled
/// into the shipping crate — `npc.rs::update_golem_rng`'s fist branch is the
/// single shipped implementation, and this arm is kept only as the
/// direct-call cross-check in `npc.rs`.
#[cfg(test)]
pub(crate) fn ai_047_golem_fist(npc: &mut Npc, world: &World, player: &Player) {
    // `:19291-19295` — `NPC.golemBoss < 0` => `StrikeNPCNoInteraction(9999, 0f, 0)`.
    // Routed through `StrikeNPC_Inner` (`NPC.cs:82220-82232`, `:82352-82369`):
    // the 9999 raw damage is defense-reduced (`9999 - 28 * 0.5 = 9985` for the
    // fists, def 28, `NPC.cs:12240`), so the 10000-HP fist survives tick 1 at
    // 15 HP and dies on tick 2 (the `life -= num` at `:82368` is unclamped).
    // The `return` exits only `AI()`; no AI counter/velocity write runs.
    if !world.golem_present {
        let mut dmg = tr_core::damage::strike_npc_damage(9999, npc.defense(), false);
        if npc.red_hat_skeletron_adjustments_enabled() {
            dmg = (((dmg as f32) * 0.7) as i32).max(1);
        }
        if npc.taken_damage_multiplier > 1.0 {
            dmg = ((dmg as f32) * npc.taken_damage_multiplier) as i32;
        }
        let dmg = dmg.max(1);
        if !npc.immortal {
            npc.hp -= dmg;
        }
        npc.just_hit = true;
        npc.net_update_low = true;
        return;
    }
    // `:19296-19304` — the spawn fade: `alpha -= 10` (clamp 0) holds the
    // cadence counter at 0 while the fist fades in.
    if npc.alpha > 0 {
        npc.alpha = npc.alpha.saturating_sub(10);
        npc.ai[1] = 0.0;
    }
    let (w, h) = npc.size();
    let (cx, cy) = npc.center();
    let (pcx, pcy) = player.center();
    // `:19282-19290` — `num = GetMyBalance()` (solo 1), `+3` on
    // `Main.getGoodWorld`, then `*2` outside BOTH the temple and the jungle
    // or above the world surface. Shared with the live arms
    // (`npc_ai_golem::enrage_balance`); the `(num + 3) / 4` speed factors
    // below read it.
    let num = crate::npc_ai_golem::enrage_balance(
        world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
        3.0,
        player.zones.temple,
        player.zones.jungle,
        pcy,
        (world.world_surface * 16.0) as f32,
    );
    // `this.type == 247` — the left fist (`NPCID.GolemFistLeft`, 247).
    let left = npc.kind == NpcKind::GolemFistLeft;
    // `:19307-19308` — the anchor: `body.Center + body.velocity +
    // (0, -9 * scale)`, then `X += (247 ? -84 : 78) * scale`. The body's
    // centre and FULL velocity (`golem_vx`/`golem_vy`) ride the World
    // hoist (`world_sim/npcs.rs`'s pre-pass writes `golem_vy` every tick,
    // `:7634`/`:11533`; the v1 dropped the Y term).
    let scale = npc.scale;
    let anchor_x = world.golem_x + world.golem_vx + (if left { -84.0 } else { 78.0 }) * scale;
    let anchor_y = world.golem_y + world.golem_vy - 9.0 * scale;
    // `:19309-19310` — `vector2 = anchor - Center`, `num2 = Length()`,
    // computed once at the top of the tick (the state-2 exit reads it).
    let dx = anchor_x - cx;
    let dy = anchor_y - cy;
    let num2 = (dx * dx + dy * dy).sqrt();

    if npc.ai[0] == 0.0 {
        // The follow (`:19311-19379`). `:19313` sets `noTileCollide = true`
        // every follow tick; the flag rides `local_ai[0]` (the live
        // `update_golem_rng` arm's convention: non-zero = fly-through on).
        npc.local_ai[0] = 1.0;
        // `:19314-19331` — the approach speed: base 14, +3/+3 under the
        // own half/quarter life, +8 while the body is damaged, x(num+3)/4,
        // clamped at 32.
        let mut num3 = 14.0f32;
        if npc.hp < npc.max_hp / 2 {
            num3 += 3.0;
        }
        if npc.hp < npc.max_hp / 4 {
            num3 += 3.0;
        }
        if world.golem_hp_ratio < 1.0 {
            num3 += 8.0;
        }
        num3 *= (num + 3.0) / 4.0;
        if num3 > 32.0 {
            num3 = 32.0;
        }
        if num2 < 12.0 + num3 {
            // In contact (`:19335-19367`): the raw delta velocity, the
            // rotation reset, and the cadence accumulates ONLY here.
            npc.rotation = 0.0;
            npc.vx = dx;
            npc.vy = dy;
            // `:19340-19353` — `num5 = num`; +num5, +num5 under half life,
            // +num5 under quarter, +10*num5 while the body is damaged.
            let num5 = num;
            npc.ai[1] += num5;
            if npc.hp < npc.max_hp / 2 {
                npc.ai[1] += num5;
            }
            if npc.hp < npc.max_hp / 4 {
                npc.ai[1] += num5;
            }
            if world.golem_hp_ratio < 1.0 {
                npc.ai[1] += 10.0 * num5;
            }
            if npc.ai[1] >= 60.0 {
                // `:19356` — `TargetClosest()`. The shared selection
                // (`npc_target.rs`, S1-D-3p); the stock aggro/no-aggro/tank
                // values keep the C# metric's plain solo form.
                let cand = crate::npc_target::TargetCandidate {
                    active: true,
                    dead: player.dead,
                    ghost: false,
                    x: player.x,
                    y: player.y,
                    width: crate::player::WIDTH as i32,
                    height: crate::player::HEIGHT as i32,
                    aggro: 0,
                    item_animation: player.frame_inputs.swing_anim as i32,
                    npc_type_no_aggro: false,
                    tank_pet: None,
                };
                crate::npc_target::target_closest(npc, world, &[cand], true, 47, 0);
                // `:19357-19366` — the side gate: the left fist dashes when
                // the player stands left of `Center.X + 100`, the right
                // fist when they stand right of `Center.X - 100`; else the
                // cadence resets and the fist keeps hovering.
                let dashes = if left { cx + 100.0 > pcx } else { cx - 100.0 < pcx };
                npc.ai[1] = 0.0;
                if dashes {
                    npc.ai[0] = 1.0;
                }
            }
        } else {
            // Out of range (`:19368-19379`): move at num3 along the delta.
            let ratio = num3 / num2;
            npc.vx = dx * ratio;
            npc.vy = dy * ratio;
            // `:19373-19377` — the rotation: the default aims AGAINST the
            // velocity (`atan2(-vy, -vx)`); the type-247 (left) arm aims
            // ALONG it (`atan2(vy, vx)`). (The pre-axis arm had these two
            // swapped; the axis port restores the C# order.)
            npc.rotation = if left {
                npc.vy.atan2(npc.vx)
            } else {
                (-npc.vy).atan2(-npc.vx)
            };
        }
    } else if npc.ai[0] == 1.0 {
        // The wind-up (`:19380-19441`): the hard Center snap to the anchor
        // + the 30-tick hold; the launch sets the dash speed tiers.
        npc.ai[1] += 1.0;
        // `:19383` — `base.Center = vector` (the anchor snap).
        npc.x = anchor_x - w * 0.5;
        npc.y = anchor_y - h * 0.5;
        npc.rotation = 0.0;
        npc.vx = 0.0;
        npc.vy = 0.0;
        // `:19386-19402` — the wind-up dust (the two NextVector2Circular
        // draws) is a documented skip.
        if npc.ai[1] >= 30.0 {
            // `:19403-19409` — `noTileCollide = true` (routed through
            // `local_ai[0]`), `collideX/Y = false`. The flags are latched
            // here and re-derived by the dash's tile move below.
            npc.local_ai[0] = 1.0;
            npc.collide_x = false;
            npc.collide_y = false;
            npc.ai[0] = 2.0;
            npc.ai[1] = 0.0;
            // `:19410-19427` — the dash speed: base 12, +4/+4 under the own
            // half/quarter life, +10 while the body is damaged, x(num+3)/4,
            // clamped at 48.
            let mut num6 = 12.0f32;
            if npc.hp < npc.max_hp / 2 {
                num6 += 4.0;
            }
            if npc.hp < npc.max_hp / 4 {
                num6 += 4.0;
            }
            if world.golem_hp_ratio < 1.0 {
                num6 += 10.0;
            }
            num6 *= (num + 3.0) / 4.0;
            if num6 > 48.0 {
                num6 = 48.0;
            }
            // `:19428-19439` — the dash aims from the SNAPPED centre (the
            // anchor, after `:19383`) at the player, normalized to num6.
            let ddx = pcx - anchor_x;
            let ddy = pcy - anchor_y;
            // `:19431-19432` — raw `sqrt`, NO denominator guard: at d == 0
            // the division is +Infinity and the products are NaN (0 * Inf),
            // exactly as the reference (the live arm's `npc.rs` note, W1-6).
            let d = (ddx * ddx + ddy * ddy).sqrt();
            let num9 = num6 / d;
            npc.vx = ddx * num9;
            npc.vy = ddy * num9;
            // `:19435-19439` — the dash rotation: the default aims ALONG
            // the velocity (`atan2(vy, vx)`); the type-247 (left) arm aims
            // AGAINST it (`atan2(-vy, -vx)`) — the mirror of state 0.
            npc.rotation = if left {
                (-npc.vy).atan2(-npc.vx)
            } else {
                npc.vy.atan2(npc.vx)
            };
        }
    } else if npc.ai[0] == 2.0 {
        // The dash (`:19442-19500`). The good-world torch break
        // (`:19444-19461`) is skipped.
        npc.ai[1] += 1.0;
        // `:19463-19466` — the Item14 sound at `ai[1] == 1` is skipped;
        // `:19467-19472` — the `Next(2)`-gated dash dust is skipped (the
        // arm's only RNG draws, hence RNG-free).
        // `:19473-19494` — `noTileCollide = false` once past the player
        // along the dominant velocity axis; the release rides
        // `local_ai[0]` (the live arm's convention).
        if npc.vx.abs() > npc.vy.abs() {
            if npc.vx > 0.0 && cx > pcx {
                npc.local_ai[0] = 0.0;
            }
            if npc.vx < 0.0 && cx < pcx {
                npc.local_ai[0] = 0.0;
            }
        } else {
            if npc.vy > 0.0 && cy > pcy {
                npc.local_ai[0] = 0.0;
            }
            if npc.vy < 0.0 && cy < pcy {
                npc.local_ai[0] = 0.0;
            }
        }
        // `:19495-19499` — the exit: `num2 > 700 || collideX || collideY`.
        // The collide flags come from the previous tick's tile move
        // (`UpdateCollision`, the C# order), so a wall can end the dash.
        if num2 > 700.0 || npc.collide_x || npc.collide_y {
            // `:19497` — `noTileCollide = true`.
            npc.local_ai[0] = 1.0;
            npc.ai[0] = 0.0;
        }
    }
    // `:19501-19553` — the state-3 hover is dead in the vanilla AI (no
    // code sets `ai[0] = 3` for the fists) and is not carried (ANALYSIS).

    // The `noTileCollide`/tile step — the `update_golem` shared tail the
    // fists rode pre-axis. `AI_047_GolemFist` never writes `direction`/
    // `spriteDirection` (the `TargetClosest` calls own `facing`; `sprite_dir`
    // keeps the ctor's `-1`, `NPC.cs:6529`), so the pre-axis velocity-sign
    // facing write is dropped.
    if npc.local_ai[0] != 0.0 {
        // `noTileCollide` — the raw add (`NPC.cs:91729-91742`).
        npc.x += npc.vx;
        npc.y += npc.vy;
    } else {
        // `UpdateCollision` (`NPC.cs:93805-93863`) + `Collision_MoveNormal`
        // (`:94006-94009`): `Collision.TileCollision(cPosition, velocity, w,
        // h, fall, fall)` (`Collision.cs:2299-2460`) clips the velocity to the
        // remaining gap so the box lands flush against the hit tile; the
        // latches come from the velocity delta, the `Collision.up` ceiling
        // clamp sets `velocity.Y = 0.01f` (`:93876-93879`), and the resolved
        // velocity integrates (`:93888-93890`, `:94085-94087`). `type ==
        // 247/248` return `fall = true` (`:94271-94274`, so solid-top
        // platforms do not stop them) and skip the slope/stair pass
        // (`:93855`); the wet/dry split is `Collision_MoveWhileWet`
        // 0.5 / 0.25 / 0.375 (`:94068-94088`, `:93828-93850`).
        if (npc.vx as f64) < 0.005 && (npc.vx as f64) > -0.005 {
            npc.vx = 0.0;
        }
        // `:93808-93819` — the water probe sets `wet` and the honey/shimmer
        // latches (cleared while dry) BEFORE `oldVelocity` is captured.
        let (wet, honey_probe, shimmer_probe) =
            crate::npc_ai_slime::wet_collision(world, npc.x, npc.y, w as i32, h as i32);
        let was_wet = npc.wet;
        npc.wet = wet;
        if wet {
            npc.honey_wet |= honey_probe;
            npc.shimmer_wet |= shimmer_probe;
        } else {
            npc.lava_wet = false;
            npc.honey_wet = false;
            npc.shimmer_wet = false;
            // `:94460-94463` — leaving water halves velocity.X.
            if was_wet {
                npc.vx *= 0.5;
            }
        }
        if npc.wet_count > 0 {
            npc.wet_count -= 1;
        }
        npc.old_vx = npc.vx;
        npc.old_vy = npc.vy;
        let old_vx = npc.vx;
        let old_vy = npc.vy;
        npc.collide_x = false;
        npc.collide_y = false;
        let tc = crate::collision::tile_collision(
            world, [npc.x, npc.y], [npc.vx, npc.vy], w, h, true, true,
        );
        npc.vx = tc.vel[0];
        npc.vy = tc.vel[1];
        let (mut mx, mut my);
        if npc.wet {
            if tc.up {
                npc.vy = 0.01;
            }
            let slow = if npc.shimmer_wet {
                0.375
            } else if npc.honey_wet {
                0.25
            } else {
                0.5
            };
            mx = npc.vx * slow;
            my = npc.vy * slow;
            if npc.vx != old_vx {
                mx = npc.vx;
            }
            if npc.vy != old_vy {
                my = npc.vy;
            }
            npc.collide_x = npc.vx != old_vx;
            npc.collide_y = npc.vy != old_vy;
        } else {
            if tc.up {
                npc.vy = 0.01;
            }
            npc.collide_x = npc.vx != old_vx;
            npc.collide_y = npc.vy != old_vy;
            mx = npc.vx;
            my = npc.vy;
        }
        npc.old_x = npc.x;
        npc.old_y = npc.y;
        npc.old_direction = npc.facing;
        npc.x += mx;
        npc.y += my;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An air world with the Golem anchor hoisted (the fists integrate
    /// raw, so no tiles are needed). The body's centre sits at (1600,1600).
    fn anchor_world() -> World {
        let mut w = World::new("t".into(), 200, 200);
        w.golem_present = true;
        w.golem_x = 100.0 * 16.0;
        w.golem_y = 100.0 * 16.0;
        w.golem_vx = 0.0;
        w.golem_hp_ratio = 1.0;
        w
    }

    fn fist(kind: NpcKind, x: f32, y: f32) -> Npc {
        let mut n = Npc::new(kind, x, y, 1, 0.0);
        n.hp = n.max_hp;
        // F335 c1012: `Npc::new` mirrors `SetDefaults` `alpha = 255`
        // (`NPC.cs:12244`) for the Golem Fists; the movement fixtures start
        // fully faded in (the fade test sets 255 itself).
        n.alpha = 0;
        n
    }

    #[test]
    fn s1_d_3_the_fist_fades_in_over_26_ticks() {
        // `SetDefaults` `alpha = 255` (`NPC.cs:12244`) + the `alpha -= 10` fade
        // (`:19296-19304`): 26 ticks to fully visible. Drives the live
        // `Npc::update_rng` aiStyle-47 axis arm.
        let w = anchor_world();
        let mut player = crate::player::Player::spawn(&w);
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut f = fist(NpcKind::GolemFistLeft, 100.0 * 16.0, 100.0 * 16.0);
        f.alpha = 255;
        for t in 1..=26u16 {
            f.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
            let want = 255u8.saturating_sub((t * 10).min(255) as u8);
            assert_eq!(f.alpha, want, "the fade at tick {t}");
        }
        assert_eq!(f.alpha, 0, "the fade completes at 26 ticks");
    }

    #[test]
    fn s1_d_3_the_fist_dies_without_the_body() {
        // `:19291-19295` — `golemBoss < 0` => `StrikeNPCNoInteraction(9999)`:
        // defense 28 -> 9985 per tick, so the 10000-HP fist has 15 HP after
        // tick 1 and dies on tick 2 (live `Npc::update_rng` axis arm).
        let mut w = anchor_world();
        w.golem_present = false;
        let mut player = crate::player::Player::spawn(&w);
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut f = fist(NpcKind::GolemFistLeft, 100.0 * 16.0, 100.0 * 16.0);
        f.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        assert_eq!(f.hp, 15, "the 9999 strike is defense-reduced (9985)");
        f.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        assert!(f.hp <= 0, "the second tick kills the bodyless fist");
        // The unwired reference copy carries the same unclamped strike.
        let mut r = fist(NpcKind::GolemFistLeft, 100.0 * 16.0, 100.0 * 16.0);
        ai_047_golem_fist(&mut r, &w, &player);
        assert_eq!(r.hp, 15, "the reference guard leaves 15 HP after tick 1");
        ai_047_golem_fist(&mut r, &w, &player);
        assert_eq!(r.hp, -9970, "the reference guard dies on tick 2 (unclamped)");
    }

    #[test]
    fn s1_d_3_the_left_fist_side_gate_blocks_the_right_player() {
        // `:19357-19366` — the left fist only dashes when the player stands
        // left of `Center.X + 100`. A player far to the right keeps the
        // follow state forever (the cadence resets each 60).
        let w = anchor_world();
        let mut player = crate::player::Player::spawn(&w);
        player.x = 130.0 * 16.0;
        player.y = 100.0 * 16.0;
        let mut rng = tr_core::UnifiedRandom::new(0);
        // The left fist's anchor centre is 1600 - 84 = 1516.
        let mut f = fist(NpcKind::GolemFistLeft, 1490.0, 100.0 * 16.0);
        for _ in 0..400 {
            f.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        }
        assert_eq!(f.ai[0], 0.0, "the blocked gate keeps the follow state");
    }

    #[test]
    fn s1_d_3_the_fist_follows_wind_up_and_dash() {
        // `:19280-19554` — the follow to the anchor, the 60-contact into the
        // 30 wind-up, the dash. The dash speed is `num6 = 12` (`NPC.cs:19410`)
        // then `num6 *= (num + 3f) / 4f` (`NPC.cs:19423`); `num` is the
        // `GetMyBalance()` result DOUBLED to 2 because the player stands
        // outside both zones (`NPC.cs:19287-19290`:
        // `(!ZoneLihzhardTemple && !ZoneJungle) || Center.Y < worldSurface*16`
        // — here neither `zones.temple` nor `zones.jungle` is set), so the
        // factor is 5/4 and the lunge is 12 * 1.25 = 15. The player stands
        // LEFT of the left fist's anchor so the side gate lets the transition
        // through.
        let w = anchor_world();
        let mut player = crate::player::Player::spawn(&w);
        player.x = 60.0 * 16.0;
        player.y = 100.0 * 16.0;
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut f = fist(NpcKind::GolemFistLeft, 1490.0, 100.0 * 16.0);
        // The follow pulls toward the anchor (to the right).
        f.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        assert!(f.vx > 0.0, "the follow pulls toward the anchor");
        // 60 contact + 30 wind-up => the dash opens on the 92nd tick.
        for _ in 0..91 {
            f.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        }
        assert_eq!(f.ai[0], 2.0, "the dash state after the wind-up");
        let sp = (f.vx * f.vx + f.vy * f.vy).sqrt();
        // 12 * (2 + 3) / 4 = 15 (`NPC.cs:19410`, `:19423`).
        assert!((sp - 15.0).abs() < 1.0, "the 12*(num+3)/4 lunge ({sp})");
    }

    #[test]
    fn s1_d_3_the_damaged_body_speeds_the_cadence_and_dash() {
        // `NPC.cs:19350-19353` / `:19419-19422` — the damaged body adds
        // `10f * num5` to the cadence and `+10f` to the dash base. With
        // `num = 2` (solo `1`, doubled outside both temple and jungle,
        // `NPC.cs:19287-19290`) `num5 = 2`, so the contact tick adds
        // 2 + 20 = 22 (60/22 -> the third contact tick crosses 60), and the
        // dash is (12 + 10) * (2 + 3) / 4 = 22 * 1.25 = 27.5
        // (`NPC.cs:19410-19423`).
        let mut w = anchor_world();
        w.golem_hp_ratio = 0.5;
        let mut player = crate::player::Player::spawn(&w);
        player.x = 60.0 * 16.0;
        player.y = 100.0 * 16.0;
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut f = fist(NpcKind::GolemFistLeft, 1490.0, 100.0 * 16.0);
        let mut transition_tick = None;
        for t in 0..45 {
            f.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
            if f.ai[0] == 1.0 && transition_tick.is_none() {
                transition_tick = Some(t);
            }
        }
        assert_eq!(f.ai[0], 2.0, "the dash state after the wind-up");
        let sp = (f.vx * f.vx + f.vy * f.vy).sqrt();
        // (12 + 10) * (2 + 3) / 4 = 27.5 (`NPC.cs:19410`, `:19419-19423`).
        assert!((sp - 27.5).abs() < 1.0, "the 12+10 damaged lunge ({sp})");
        assert!(
            transition_tick.expect("the transition fires") < 10,
            "the damaged cadence is fast"
        );
    }

    #[test]
    fn s1_d_3_the_state0_rotation_aims_per_type() {
        // `:19373-19377` — out of range, the left (247) rotation aims ALONG
        // the velocity, the right (248) AGAINST it. The fist starts well
        // below its anchor so the follow is out of the contact band.
        let w = anchor_world();
        let mut player = crate::player::Player::spawn(&w);
        let mut rng = tr_core::UnifiedRandom::new(0);
        // Left anchor centre (1516, 1591); the fist 109 px below it.
        let mut fl = fist(NpcKind::GolemFistLeft, 1516.0 - 20.0, 1700.0 - 15.0);
        fl.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        assert_eq!(fl.ai[0], 0.0);
        assert!(
            (fl.rotation - fl.vy.atan2(fl.vx)).abs() < 1e-4,
            "the left fist aims along the velocity"
        );
        // Right anchor centre (1678, 1591).
        let mut fr = fist(NpcKind::GolemFistRight, 1678.0 - 20.0, 1700.0 - 15.0);
        fr.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        assert!(
            (fr.rotation - (-fr.vy).atan2(-fr.vx)).abs() < 1e-4,
            "the right fist aims against the velocity"
        );
    }

    #[test]
    fn s1_d_3_the_dash_exits_past_700px() {
        // `:19495-19499` — the dash returns to the follow once the anchor
        // distance passes 700 (the collideX/Y terms stay false under the
        // raw integration).
        let w = anchor_world();
        let mut player = crate::player::Player::spawn(&w);
        let mut rng = tr_core::UnifiedRandom::new(0);
        // Park the fist 800 px from its anchor, already dashing.
        let mut f = fist(NpcKind::GolemFistLeft, 1516.0 - 20.0, 1591.0 + 800.0 - 15.0);
        f.ai[0] = 2.0;
        f.ai[1] = 5.0;
        f.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        assert_eq!(f.ai[0], 0.0, "the >700 anchor distance ends the dash");
    }

    #[test]
    fn s1_d_3_the_axis_dispatch_arms_the_fists() {
        // The wiring pin (the S1-D-2 axis shape): `Npc::update_rng`'s
        // `match self.kind.ai_style()` claims style 47 for both fists.
        // The bodyless 9999 strike proves the AXIS arm ran — the live
        // `ai_047_golem_fist_family` / `update_golem_rng` branch, NOT this
        // unwired reference module: tick 1 leaves 15 HP (9999 - 28 * 0.5 =
        // 9985), tick 2 kills (`NPC.cs:19291-19295`).
        assert_eq!(NpcKind::GolemFistLeft.ai_style(), 47);
        assert_eq!(NpcKind::GolemFistRight.ai_style(), 47);
        let mut w = anchor_world();
        w.golem_present = false;
        let mut player = crate::player::Player::spawn(&w);
        let mut rng = tr_core::UnifiedRandom::new(0);
        for kind in [NpcKind::GolemFistLeft, NpcKind::GolemFistRight] {
            let mut f = fist(kind, 100.0 * 16.0, 100.0 * 16.0);
            f.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
            assert_eq!(f.hp, 15, "{kind:?} rides the style-47 axis arm (tick 1)");
            assert!(f.net_update_low, "{kind:?} marks the low-priority net update");
            f.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
            assert!(f.hp <= 0, "{kind:?} dies on the second strike tick");
        }
    }
}
