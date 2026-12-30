//! The aiStyle-41 family — `NPC.AI()`'s `else if (this.aiStyle == 41)`
//! block (`NPC.cs:30122-30385`), S1-D-3 (aiStyle-41 round). The jungle
//! hopper family: the Herpling 174 (`SetDefaults` `NPC.cs:11234-11247`:
//! 52x26, damage 65, defense 26, lifeMax 220, kb 0.3, value 450), the
//! Derpling 177 (`:11278-11291`: 58x44, damage 80, defense 26, lifeMax
//! 300, kb 0.5, value 500, NPCHit22/NPCDeath25) and the Chattering Teeth
//! Bomb 378 (`:13865-13878`: 20x26, damage 120, defense 30, lifeMax 200,
//! kb 0.5, value 450). `ID/NPCID.cs:11419`/`:11425`/`:11827`.
//!
//! **Wired:** all three kinds carry `NpcKind` rows and the live dispatch
//! (`npc.rs`'s `41 =>` arm) calls [`style41_step`] — Herpling 174, Derpling
//! 177 (`npc/data.rs`'s kind table) and Chattering Teeth Bomb 378. The step
//! is keyed on the C# type id (`npc_type`), exactly like the arm's
//! `this.type == 177` / `== 378` branches; the wiring passes
//! `kind.cs_id() as i32`.
//!
//! ## RNG order (by construction)
//!
//! W4-e2 wires the four dust sites through the S1-E-1 `DustPool` on the
//! caller's `UpdateNPCs` stream (`rng` + `dust` + `dust_ctx` parameters):
//! 1. the 378 fuse trail gate `Main.rand.Next(3)` (`:30139`) — on 0 the
//!    type-6 `NewDust` body rolls (site 29919; the type-6 tweak adds the
//!    `Next(-10, 6)` vy re-roll, `Dust.cs:221-226`).
//! 2. the `ai[2] > 7` explosion burst (`:30160-30184`): 8 type-31 spawns
//!    (site 29941), then 32 type-6 PAIRS (sites 29945/29948), then 2 gore
//!    iterations of 7 draws each: the argument draws `Next(100)` ×2,
//!    `Next(61, 64)`, the two `NewGore`-internal draws `Next(10, 31)` /
//!    `Next(-20, 21)` (`Gore.cs:1401-1402`), then the caller's velocity
//!    nudges `Next(-10, 11)` ×2 — all in C# order (the gore ENTITY spawn
//!    stays W4-d55's lane).
//! 3. the sounds (`NPC.cs:30187` Item14, `:30309` style 29/124) — queued
//!    on `wants_sound` (`NpcSoundCue::Item14`, `FighterMoan(124)`); the
//!    sim's drain runs `play_npc_item_cue` / `play_fighter_moan` AFTER
//!    this tick's AI draws on the `UpdateNPCs` stream, so case 2's
//!    `Next(3)` (`LegacySoundPlayer.cs:815-821`) and case 29's
//!    `Next(-10, 11)` (`:1048`) stay in the shared stream.
//!
//! The witnesses below replay the cited draws on a cloned stream.
//!
//! ## The AI / integration split
//!
//! The C# arm's three `return`s (`:30197` explosion, `:30207` arming,
//! `:30346` no-target) exit `AI()` only — `UpdateNPC` STILL runs the
//! gravity + collision afterwards (`NPC.cs:91614-91731`). The port folds
//! that integration into the family step (the frost-legion shape,
//! `npc.rs` `update_frost_legion`), so `style41_step` runs `ai_041_body`
//! (which may return early, exactly like `AI()`) and THEN integrates on
//! every path — no tick is parked. The depth-scaled gravity + fall cap
//! (`Npc::apply_depth_gravity` — `UpdateNPC_UpdateGravity`,
//! `NPC.cs:92134-92212`: base 0.3 / maxFallSpeed 10 `:92136-92137`, the
//! depth factor `:92182-92193`, the wet rows 0.2/7 water, 0.1/4 honey,
//! 0.15/5.5 shimmer `:92194-92211`; the wet merge reads the stamped
//! `wet`/`honey_wet`/`shimmer_wet`, but this step stamps only `wet`, so the
//! gravity merge takes the water row — the per-liquid split is the move's,
//! below), the per-liquid wet slowdown
//! (`Collision_MoveWhileWet`, `:94068-94088`: shimmer 0.375 / honey 0.25
//! / lava+water 0.5 — `NPC.cs:6029-6035`), the ±0.005 f64 X deadband
//! (`:91712`). `oldVelocity` is captured before the tile clip (`:93821`)
//! and `collideX`/`collideY` latch on a changed axis (`:93880-93887`/
//! `:94075-94084`) — the next tick's wet bounce reads them. The slope
//! passes are ported (A02-0061): `Collision_WalkDownSlopes` (`:93807`,
//! `:94625-94633`) before the wet probe and the `TileCollision` clip,
//! and `Collision_MoveSlopesAndStairFall` (`:93857`, `:93917-93985`,
//! `fall = false`) after the dry/wet move (`Collision_MoveNormal`
//! `:94006-94009`, `MoveWhileDry` `:93874-93888`, `MoveWhileWet`
//! `:94068-94088`).
//!
//! ## Documented stand-ins
//!
//! * `NPC.wet` is the `Collision_WaterCollision` field (`NPC.cs:93809`,
//!   written at `:94458`/`:94463` from the `Collision.WetCollision` probe
//!   at `:94346`). C# writes it AFTER `AI()` in the same tick, so the AI
//!   (and the gravity pass) read the value stamped at the end of the
//!   PREVIOUS tick's `UpdateCollision`; this step does the same (the
//!   post-AI `npc_ai_slime::wet_collision` probe below stamps it). The
//!   `UpdateCollision` move reads
//!   `npc_ai_slime::wet_collision` (the exact `Collision.WetCollision`
//!   box) for the honey/shimmer slowdown (`:93828-93845`); lava keeps
//!   the water 0.5 (`NPC.cs:6029-6031`).
//! * `Collision_WaterCollision`'s wet-transition block (`:94335-94558`,
//!   reached from `UpdateCollision` `:93809-93819`) is split across the
//!   port: the sim's post-AI (`world_sim/npcs.rs:14339-14383`)
//!   `ambient_sound::water_collision_sounds_with_effects` /
//!   `water_collision_tail` pass (`ambient_sound.rs:1639-2126`) owns the
//!   entry/exit `PlaySound(19)`
//!   cue, the `wetCount` arm/decrement, the per-liquid latches and the
//!   exit `velocity.X *= 0.5f` (one-tick-late residual, a05-S05-108-3);
//!   this step latches `honey_wet`/`shimmer_wet` at the pre-move
//!   `WetCollision` probe (`:94347-94358`, cleared when dry
//!   `:93810-93814`) so `MoveWhileWet` reads the C# slow row. The splash
//!   dust bursts (`:94379-94434` / `:94477-94532`) and their shimmer
//!   `Main.rand.Next(6)` draws run in `water_collision_sounds_with_effects`
//!   on the caller's `DustPool` + `water_style` seam, in C# order before
//!   each `PlaySound`.
//! * `Main.player[this.target]` (`:30202`/`:30262-30263`/`:30351`) —
//!   the C# reads slot 255 (the inactive zero player) before the first
//!   target pick; the port's one session player stands in on every
//!   tick. The airborne `target >= 255` return (`:30344`) is kept
//!   literally.
//! * `life = -1; HitEffect(); active = false` (`NPC.cs:30190-30195`)
//!   rides the port's silent-despawn convention (`despawn_timer = 0` +
//!   `damage_override = Some(0)`, the aiStyle-104 snail shape): no
//!   `checkDead` runs for an `active = false` body in 1.4.6.2, so the
//!   retain drops the slot with no loot / coins / bestiary credit / death
//!   cue; the `HitEffect` gore is the same documented skip.
//! * The gore ENTITY spawn (`:30179`) is W4-d55's lane — only its RNG
//!   intake is consumed here (5 argument/nudge draws plus the 2
//!   `NewGore`-internal draws, 7 per gore); the two sounds are queued on
//!   `wants_sound` (the RNG header); the `netOffset` add/subtract pairs
//!   are kept verbatim around the spawns (zero in single-player).

use crate::npc::{Npc, NpcSoundCue, NpcSoundRequest};
use crate::npc_target::target_closest;
use crate::player::Player;
use glam::Vec2;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

/// `NPC.waterMovementSpeed`/`lavaMovementSpeed` (`NPC.cs:6029-6031`) — the
/// wet integration's water/lava slowdown (`Collision_MoveWhileWet`,
/// `:94068-94088`; lava falls to this else arm).
const WATER_SLOWDOWN: f32 = 0.5;

/// `NPC.honeyMovementSpeed` (`NPC.cs:6033`).
const HONEY_SLOWDOWN: f32 = 0.25;

/// `NPC.shimmerMovementSpeed` (`NPC.cs:6035`).
const SHIMMER_SLOWDOWN: f32 = 0.375;

/// The C# unchecked `(int)` float cast (ECMA-335 `conv.i4`): NaN and any
/// out-of-range value (incl. ±inf) become `int.MinValue` on the x86
/// `cvttss2si` the vanilla runs — NOT Rust's saturating `as i32`. The
/// arm's only cast is `ai[0] += (int)num615` (`NPC.cs:30271`); `num615`
/// is capped at 30 (`:30267-30270`) so the cast is in-range for every
/// finite position, but a NaN delta (a NaN position) keeps the C#
/// `int.MinValue` wrap instead of saturating to 0.
fn csharp_int_cast(x: f32) -> i32 {
    // The in-range window: [-2^31, 2^31). NaN fails `contains`.
    if (-2147483648.0..2147483648.0).contains(&x) {
        x as i32
    } else {
        i32::MIN
    }
}

/// The shared `TargetClosest()` (`NPC.cs:78605-78619`) through
/// `npc_target::target_closest` — the arm calls it at `:30132` (the
/// init latch), `:30219` (the wet floor bounce) and `:30277` (the hop
/// re-aim while `ai[2] == 1`). The candidate is the shared
/// `session_candidate_for` (live `player.width`/`height`, `player.aggro`,
/// `swing_active` and the per-kind `npcTypeNoAggro`); the
/// `EverLastingTicker` stamp passes 0 (same stand-in).
fn pick_target(npc: &mut Npc, world: &World, player: &Player) {
    let cand = crate::npc_target::session_candidate_for(player, npc.kind);
    target_closest(npc, world, &[cand], true, 41, 0);
}

/// One fixed step of the aiStyle-41 family: the `AI()` block
/// (`NPC.cs:30122-30385`, `ai_041_body`) followed by the generic
/// post-AI integration on EVERY path (the module header). `npc_type` is
/// the C# `this.type` (174/177/378); the npc's box rides `npc.size()`
/// (the wiring's kinds carry the `SetDefaults` sizes; the 378 explosion
/// writes `size_override`).
pub fn style41_step(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    npc_type: i32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // `NPC.wet` is NOT probed here: in C# `UpdateNPC_UpdateGravity`
    // (`NPC.cs:91614`) and `AI()` (`:91657`) read the `wet` written by the
    // PREVIOUS tick's `UpdateCollision` -> `Collision_WaterCollision`
    // (`:94458`/`:94463`, after AI), which the post-gravity `wet_collision`
    // stamp at the end of this step mirrors.
    ai_041_body(npc, world, player, npc_type, rng, dust, dust_ctx);

    // The generic post-AI integration (`UpdateNPC`'s `UpdateCollision`,
    // `NPC.cs:91731` / `:93805-93852`, after the pre-AI gravity pass at
    // `:91614` and the post-AI `velocity.Y += gravity` at `:91704-91711`)
    // — runs even on the AI's early-return paths, exactly like the vanilla.
    // Gravity + fall cap (`Npc::apply_depth_gravity` — the depth-scaled
    // 0.3/10 plus the wet 0.2/7 row, computed pre-AI at `:91614` /
    // `:92134-92212`), the ±0.005 f64 X
    // deadband (`:91712-91715`), `ApplyTileCollision`'s velocity clip
    // (`Collision_MoveNormal` → `Collision.TileCollision`, `:94006-94009`)
    // and the dry/wet move (`Collision_MoveWhileDry` `:93874-93888` /
    // `Collision_MoveWhileWet` `:94068-94088` — a clipped axis moves at its
    // full clipped speed, only the free axis is scaled). `WalkDownSlopes`
    // ahead of the wet probe and `MoveSlopesAndStairFall` after the move
    // are ported (A02-0061).
    npc.apply_depth_gravity(world);
    if (npc.vx as f64) < 0.005 && (npc.vx as f64) > -0.005 {
        npc.vx = 0.0;
    }
    // `Collision_WalkDownSlopes` (`NPC.cs:93807`, `:94625-94633`) — the
    // velocity-only slope snap BEFORE the wet probe and the tile clip,
    // gated on the tick's depth-scaled gravity (`Collision.cs:1688`).
    let (w, h) = npc.size();
    let gravity = npc.depth_gravity(world);
    let wd = crate::collision::walk_down_slope(
        world,
        [npc.x, npc.y],
        [npc.vx, npc.vy],
        w,
        h,
        gravity,
    );
    npc.vx = wd[0];
    npc.vy = wd[1];
    // `UpdateCollision`'s wet probe (`NPC.cs:93808-93819`): the exact
    // `Collision.WetCollision` box (`Collision.cs:1575-1655`) runs BEFORE
    // `oldVelocity` is captured (`:93821`), so the per-liquid `Slowdown`
    // (`:93828-93845`: shimmer 0.375 / honey 0.25 / lava and water 0.5 —
    // `NPC.cs:6029-6035`) and the `MoveWhileWet` choice read this tick's
    // probe. `honeyWet`/`shimmerWet` latch while `wet` and clear only when
    // dry (`:94347-94358`, `:93810-93814`). Lava counts as wet in the
    // water pass, so it falls to `lavaMovementSpeed` 0.5 (the else arm).
    //
    // The rest of `Collision_WaterCollision`'s wet-transition block —
    // the entry/exit splash dust bursts (`:94379-94434` / `:94477-94532`,
    // including the shimmer `Main.rand.Next(6)` colour rolls), the
    // `PlaySound(19)` cue, the `wetCount` arm/decrement (`:93816-93819`)
    // and the exit `velocity.X *= 0.5f` (`:94462`) — is owned by the
    // sim's post-AI `ambient_sound::water_collision_sounds_with_effects`
    // / `water_collision_tail` pass (`world_sim/npcs.rs:14339-14383`,
    // `ambient_sound.rs:1639-2126`), which runs for these kinds
    // (`no_tile_collide` is false) and spawns the dust bursts with the
    // `DustPool` + `water_style` seam on the caller's `UpdateNPCs` stream.
    let (wet_now, honey_now, shimmer_now) =
        crate::npc_ai_slime::wet_collision(world, npc.x, npc.y, w as i32, h as i32);
    npc.wet = wet_now;
    if wet_now {
        npc.honey_wet = npc.honey_wet || honey_now;
        npc.shimmer_wet = npc.shimmer_wet || shimmer_now;
    } else {
        npc.honey_wet = false;
        npc.shimmer_wet = false;
    }
    // `Entity.oldVelocity` (`:93821`) — captured before the clip; the wet
    // bounce reads it next tick.
    npc.old_vx = npc.vx;
    npc.old_vy = npc.vy;
    npc.collide_x = false;
    npc.collide_y = false;
    // `Collision_MoveNormal` (`:94006-94009`): the wall-limited velocity at
    // the full probe, `fallThrough`/`fall2` false (the style-41 kinds take
    // the `Collision_DecideFallThroughPlatforms` default).
    let tc = crate::collision::tile_collision(
        world,
        [npc.x, npc.y],
        [npc.vx, npc.vy],
        w,
        h,
        false,
        false,
    );
    npc.vx = tc.vel[0];
    npc.vy = tc.vel[1];
    if wet_now {
        // `MoveWhileWet` (`:94068-94088`).
        if tc.up {
            npc.vy = 0.01;
        }
        let slow = if npc.shimmer_wet {
            SHIMMER_SLOWDOWN
        } else if npc.honey_wet {
            HONEY_SLOWDOWN
        } else {
            WATER_SLOWDOWN
        };
        let mut mx = npc.vx * slow;
        let mut my = npc.vy * slow;
        if npc.vx != npc.old_vx {
            mx = npc.vx;
            npc.collide_x = true;
        }
        if npc.vy != npc.old_vy {
            my = npc.vy;
            npc.collide_y = true;
        }
        // `NPC.cs:94085-94087` — `oldPosition = position; oldDirection =
        // direction; position += vector;`.
        npc.old_x = npc.x;
        npc.old_y = npc.y;
        npc.old_direction = npc.facing;
        npc.x += mx;
        npc.y += my;
    } else {
        // `MoveWhileDry` (`:93874-93888`): the ceiling bump, the collide
        // flags on the clip, the full-speed integration.
        if tc.up {
            npc.vy = 0.01;
        }
        if npc.old_vx != npc.vx {
            npc.collide_x = true;
        }
        if npc.old_vy != npc.vy {
            npc.collide_y = true;
        }
        // `NPC.cs:93888-93890` — `oldPosition = position; oldDirection =
        // direction; position += velocity;`.
        npc.old_x = npc.x;
        npc.old_y = npc.y;
        npc.old_direction = npc.facing;
        npc.x += npc.vx;
        npc.y += npc.vy;
    }
    // `Collision_MoveSlopesAndStairFall` (`NPC.cs:93857`,
    // `:93917-93985`) — `Collision.SlopeCollision` with `fall = false`
    // for aiStyle 41 (`Collision_DecideFallThroughPlatforms`
    // `:94200-94333`).
    let sc = crate::collision::slope_collision(
        world,
        [npc.x, npc.y],
        [npc.vx, npc.vy],
        w,
        h,
        false,
    );
    if sc.stair && (sc.pos[1] - npc.y).abs() > 8.0 {
        npc.gfx_off_y -= sc.pos[1] - npc.y;
        npc.step_speed = 2.0;
    }
    npc.x = sc.pos[0];
    npc.y = sc.pos[1];
    npc.vx = sc.vel[0];
    npc.vy = sc.vel[1];
    npc.on_ground = npc.collide_y && npc.vy >= 0.0;
}

/// The `AI()` aiStyle-41 block (`NPC.cs:30122-30385`). The `return`s
/// mirror the C#'s exactly — they skip the rest of the AI, NOT the
/// caller's integration.
fn ai_041_body(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    npc_type: i32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // `:30124-30127` — the cooldown decrement (stops at 1, never 0).
    if npc.ai[2] > 1.0 {
        npc.ai[2] -= 1.0;
    }
    // `:30128-30134` — the init latch: only the spawn's `ai[2] == 0`
    // reaches it (the decrement above floors at 1).
    if npc.ai[2] == 0.0 {
        npc.ai[0] = -100.0;
        npc.ai[2] = 1.0;
        pick_target(npc, world, player);
        npc.sprite_dir = npc.facing;
    }
    // `:30135-30199` — the Chattering Teeth Bomb's own block.
    if npc_type == 378 {
        // W4-e2 (site 29919) — `:30137-30148`: the fuse trail. vector72 =
        // (-6·spriteDirection, -10); the `ai[1] != 5 && Next(3) == 0`
        // gate (the C# && short-circuits — no draw on the explosion arm).
        let mut vector72 = Vec2::new(-6.0, -10.0);
        vector72.x *= npc.sprite_dir as f32;
        if npc.ai[1] != 5.0 && rng.next_max(3) == 0 {
            npc.x += npc.net_offset.x;
            npc.y += npc.net_offset.y;
            let (cx, cy) = npc.center();
            // `:30142` — NewDust(Center + vector72 − (5, 5), 4, 4, 6):
            // the 8-arg overload (speeds/alpha/color/scale default
            // 0/0/default/1). The type-6 tweak rolls inside the pool.
            let idx = dust.new_dust(
                rng, dust_ctx, world,
                Vec2::new(cx + vector72.x - 5.0, cy + vector72.y - 5.0),
                4, 4, 6, 0.0, 0.0, 0, Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.scale = 1.5; // `:30143`
            d.no_gravity = true; // `:30144`
            // `:30145` — velocity ×0.25 + Normalize(vector72).
            let len = (vector72.x * vector72.x + vector72.y * vector72.y).sqrt();
            let (nx, ny) = if len > 0.0 {
                (vector72.x / len, vector72.y / len)
            } else {
                (0.0, 0.0)
            };
            d.velocity = d.velocity * 0.25 + Vec2::new(nx, ny);
            // `:30146` — RotatedBy(−π/2 · direction), the double cos/sin
            // form (Utils.cs:1744-1753).
            let a = (-(std::f32::consts::PI / 2.0) * npc.facing as f32) as f64;
            let (cos, sin) = (a.cos() as f32, a.sin() as f32);
            let (vx, vy) = (d.velocity.x, d.velocity.y);
            d.velocity = Vec2::new(vx * cos - vy * sin, vx * sin + vy * cos);
            npc.x -= npc.net_offset.x;
            npc.y -= npc.net_offset.y;
        }
        if npc.ai[1] == 5.0 {
            // `:30151-30158` — the explosion: velocity zero, the box
            // swells to 160x160 about the centre. The half-extent adds
            // are INTEGER division (`base.width / 2`, `:30152-30153` —
            // 20/2 = 10, 26/2 = 13), the subtracts read the NEW 160 box
            // (`:30156-30157`, 160/2 = 80): the net shift is (-70, -67).
            npc.vx = 0.0;
            npc.vy = 0.0;
            let (w, h) = npc.size();
            npc.x += (w as i32 / 2) as f32;
            npc.y += (h as i32 / 2) as f32;
            npc.size_override = Some((160.0, 160.0));
            npc.x -= 160.0 / 2.0;
            npc.y -= 160.0 / 2.0;
            npc.dont_take_damage = true;
            npc.x += npc.net_offset.x;
            npc.y += npc.net_offset.y;
            // W4-e2 (sites 29941/29945/29948) — `:30160-30188`: the
            // ai[2] > 7 burst on the 160×160 box at position.
            if npc.ai[2] > 7.0 {
                // `:30162-30165` — 8 type-31 dusts, alpha 100, scale 1.5,
                // NO post-writes.
                for _ in 0..8 {
                    dust.new_dust(
                        rng, dust_ctx, world, Vec2::new(npc.x, npc.y),
                        160, 160, 31, 0.0, 0.0, 100, Color::default(), 1.5,
                    );
                }
                // `:30166-30176` — 32 type-6 pairs: scale 2.5 (noGravity,
                // velocity ×3) then scale 1.5 (velocity ×2, noGravity).
                for _ in 0..32 {
                    let idx = dust.new_dust(
                        rng, dust_ctx, world, Vec2::new(npc.x, npc.y),
                        160, 160, 6, 0.0, 0.0, 100, Color::default(), 2.5,
                    );
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true; // `:30169`
                    d.velocity *= 3.0; // `:30171`
                    let idx = dust.new_dust(
                        rng, dust_ctx, world, Vec2::new(npc.x, npc.y),
                        160, 160, 6, 0.0, 0.0, 100, Color::default(), 1.5,
                    );
                    let d = dust.slot_mut(idx);
                    d.velocity *= 2.0; // `:30174`
                    d.no_gravity = true; // `:30175`
                }
                // `:30177-30183` — the 2 gores: every draw stays here in C#
                // order (the gore ENTITY spawn is d55's lane). Per gore:
                // Next(100) ×2 (the offsets), Next(61, 64) (the type), the
                // two `NewGore`-internal writes Next(10, 31)/Next(-20, 21)
                // (`Gore.cs:1401-1402`), then the Next(-10, 11) ×2 caller
                // velocity nudges (`:30182-30183`) — 7 draws.
                for _ in 0..2 {
                    let _ox = (160 * rng.next_max(100)) as f32 / 100.0;
                    let _oy = (160 * rng.next_max(100)) as f32 / 100.0;
                    let _gore_type = rng.next_range(61, 64);
                    // `Gore.cs:1401-1402` — NewGore applies these to the
                    // freshly spawned gore AFTER the argument draws; they
                    // are stream-only here (no gore slot is taken).
                    let _vy = rng.next_range(10, 31);
                    let _vx = rng.next_range(-20, 21);
                    let _nvx = rng.next_range(-10, 11) as f32 * 0.05;
                    let _nvy = rng.next_range(-10, 11) as f32 * 0.05;
                }
                if npc.ai[2] == 9.0 {
                    // `NPC.cs:30185-30188` — `PlaySound(SoundID.Item14,
                    // position)`: queued for the sim's drain, which runs
                    // case 2's one `Next(3)` pitch
                    // (`LegacySoundPlayer.cs:815-821`) on this tick's
                    // `UpdateNPCs` stream.
                    npc.wants_sound.push(NpcSoundRequest {
                        cue: NpcSoundCue::Item14,
                        x: npc.x,
                        y: npc.y,
                    });
                }
            }
            if npc.ai[2] == 1.0 {
                // `NPC.cs:30190-30195` — `life = -1; HitEffect(); active =
                // false`: a SILENT removal (C# never calls `checkDead` on
                // an `active = false` body, so no loot/coins/bestiary
                // credit/death cue). `HitEffect` (`:83696-83712`) with
                // `life <= 0` spawns 20 type-7 dusts on the 160x160 box at
                // position (the 5-arg `Dust.NewDust` defaults: speed 0/0,
                // alpha 0, default colour, scale 1; `Dust.cs:177-182`).
                for _ in 0..20 {
                    dust.new_dust(
                        rng, dust_ctx, world, Vec2::new(npc.x, npc.y),
                        160, 160, 7, 0.0, 0.0, 0, Color::default(), 1.0,
                    );
                }
                // `life = -1` then `active = false` (the timer-0 retain +
                // the `moon_despawn_kill` dead-slot bypass drop it with no
                // checkDead: no loot/coins/bestiary credit/death cue, and
                // the pre-suppressed HitEffect dust/gore lanes stay silent;
                // the aiStyle-104 snail convention).
                npc.hp = -1;
                npc.despawn_timer = 0;
                npc.damage_override = Some(0);
                npc.moon_despawn_kill = true;
                npc.suppress_death_hit_effect = true;
            }
            npc.x -= npc.net_offset.x;
            npc.y -= npc.net_offset.y;
            // `:30197` — the explosion returns before the arming check
            // and the hop machine (the caller still integrates).
            return;
        }
    }
    // `:30200-30208` — the bomb's arming: wet OR within 64 px of the
    // player's centre (`Vector2.Distance`, float halves —
    // `Entity.cs:50-55`). The early return skips the hop machine.
    if npc_type == 378 && npc.ai[1] != 5.0 {
        let (cx, cy) = npc.center();
        let (pcx, pcy) = player.center();
        let dx = pcx - cx;
        let dy = pcy - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        if npc.wet || dist < 64.0 {
            npc.ai[1] = 5.0;
            npc.ai[2] = 10.0;
            npc.net_update = true;
            return;
        }
    } else if npc.wet && npc_type != 177 {
        // `:30210-30239` — the wet bounce (the Herpling and the bomb;
        // the Derpling is excluded). NOTE the C# `else if`: a 378 with
        // `ai[1] != 5` took the branch above and NEVER runs this one.
        if npc.collide_x {
            // `:30214` — `base.direction *= -base.direction`: the C#
            // quirk is a SET TO -1 (dir * -dir = -dir² = -1 for ±1),
            // not a flip. Kept literally.
            npc.facing *= -npc.facing;
            npc.sprite_dir = npc.facing;
        }
        if npc.collide_y {
            // `:30219-30228` — re-aim, then the floor bounce reads the
            // PRE-resolve velocity (`Entity.oldVelocity`, `:93821`).
            pick_target(npc, world, player);
            if npc.old_vy < 0.0 {
                npc.vy = 5.0;
            } else {
                npc.vy -= 2.0;
            }
            npc.sprite_dir = npc.facing;
        }
        // `:30230-30238` — the buoyancy: damp above 4, lift 0.3, cap -4.
        if npc.vy > 4.0 {
            npc.vy *= 0.95;
        }
        npc.vy -= 0.3;
        if npc.vy < -4.0 {
            npc.vy = -4.0;
        }
    }
    if npc.vy == 0.0 {
        // `:30242-30246` — the stuck detector: the last big hop anchored
        // `ai[3]` at its X; landing on the SAME X flips the direction
        // and arms the 300-tick no-retarget cooldown.
        if npc.ai[3] == npc.x {
            npc.facing *= -1;
            npc.ai[2] = 300.0;
        }
        // `:30247-30252` — clear the anchor, damp the walk, the f64
        // ±0.1 deadband (`(double)base.velocity.X`, `:30249`).
        npc.ai[3] = 0.0;
        npc.vx *= 0.8;
        if (npc.vx as f64) > -0.1 && (npc.vx as f64) < 0.1 {
            npc.vx = 0.0;
        }
        // `:30253-30260` — the per-kind windup rate: the Derpling 2,
        // everyone else 5.
        if npc_type == 177 {
            npc.ai[0] += 2.0;
        } else {
            npc.ai[0] += 5.0;
        }
        // `:30261-30271` — the distance-scaled windup bonus: the player
        // centre delta (FLOAT halves, `:30262-30263`), `400 / dist`
        // FIRST then the per-kind ×10/×5 (`:30266` — the multiply
        // order is kept), the 30 cap, the `(int)` truncation.
        let (w, h) = npc.size();
        let cx = npc.x + w * 0.5;
        let cy = npc.y + h * 0.5;
        let num612 = player.x + player.width * 0.5 - cx;
        let num613 = player.y + player.height * 0.5 - cy;
        let num614 = (num612 * num612 + num613 * num613).sqrt();
        let mut num615 = 400.0 / num614;
        num615 = if npc_type != 177 {
            num615 * 10.0
        } else {
            num615 * 5.0
        };
        if num615 > 30.0 {
            num615 = 30.0;
        }
        npc.ai[0] += csharp_int_cast(num615) as f32;
        if npc.ai[0] >= 0.0 {
            // `:30272-30335` — the hop.
            npc.net_update = true;
            if npc.ai[2] == 1.0 {
                // `:30275-30278` — re-aim only outside the stuck
                // cooldown (the 300 countdown keeps the flipped side).
                pick_target(npc, world, player);
            }
            // The 200 < dist < 350 band bonus (`:30285`/`:30297`/
            // `:30315`/`:30327` — STRICT on both ends, one extra
            // direction step).
            let band = num614 < 350.0 && num614 > 200.0;
            if npc_type == 177 {
                // `:30279-30304` — the Derpling's 3-hop cycle: two
                // -7.5/4 hops then the -11.5/2 big hop.
                if npc.ai[1] == 2.0 {
                    npc.vy = -11.5;
                    npc.vx += 2.0 * npc.facing as f32;
                    if band {
                        npc.vx += npc.facing as f32;
                    }
                    npc.ai[0] = -200.0;
                    npc.ai[1] = 0.0;
                    npc.ai[3] = npc.x;
                } else {
                    npc.vy = -7.5;
                    // `:30296` — `4 * base.direction` is an INT multiply
                    // widened to float; ±4 either way, the value is kept.
                    npc.vx += (4 * npc.facing) as f32;
                    if band {
                        npc.vx += npc.facing as f32;
                    }
                    npc.ai[0] = -120.0;
                    npc.ai[1] += 1.0;
                }
            } else {
                // `:30305-30334` — the Herpling/bomb 4-hop cycle: three
                // -5/5 hops then the -9/3 big hop.
                if npc_type == 378 {
                    // `NPC.cs:30307-30310` — `PlaySound(29, (int)position.X,
                    // (int)position.Y, 124)`: the moan case with style 124 as
                    // the slot (`LegacySoundPlayer.cs:1008-1050`), queued for
                    // the sim's drain — its `Next(-10, 11)` pitch
                    // (`:1048`) lands on this tick's `UpdateNPCs` stream.
                    npc.wants_sound.push(NpcSoundRequest {
                        cue: NpcSoundCue::FighterMoan(124),
                        x: npc.x,
                        y: npc.y,
                    });
                }
                if npc.ai[1] == 3.0 {
                    npc.vy = -9.0;
                    npc.vx += (3 * npc.facing) as f32;
                    if band {
                        npc.vx += npc.facing as f32;
                    }
                    npc.ai[0] = -200.0;
                    npc.ai[1] = 0.0;
                    npc.ai[3] = npc.x;
                } else {
                    npc.vy = -5.0;
                    npc.vx += (5 * npc.facing) as f32;
                    if band {
                        npc.vx += npc.facing as f32;
                    }
                    npc.ai[0] = -120.0;
                    npc.ai[1] += 1.0;
                }
            }
        } else if npc.ai[0] >= -30.0 {
            // `:30336-30339` — the windup frame hint (`FindFrame`'s
            // `aiAction == 1` row, `:67572-67575`). The C# never clears
            // it inside this arm — the quirk is kept.
            npc.ai_action = 1;
        }
        // `:30340` — the grounded sprite lockstep.
        npc.sprite_dir = npc.facing;
    } else {
        // `:30342-30384` — the airborne steer.
        if npc.target >= 255 {
            // `:30344-30346` — no target: the AI returns before the
            // steer (the caller still integrates, like the vanilla).
            return;
        }
        if npc_type == 177 {
            // `:30348-30372` — the Derpling's above-player hover damp.
            let (w, h) = npc.size();
            let mut flag49 = false;
            if npc.y + h < player.y
                && npc.x + w > player.x
                && npc.x < player.x + player.width
            {
                flag49 = true;
                npc.vx *= 0.92;
                if npc.vy < 0.0 {
                    npc.vy *= 0.9;
                    npc.vy += 0.1;
                }
            }
            if !flag49
                && ((npc.facing == 1 && npc.vx < 4.0) || (npc.facing == -1 && npc.vx > -4.0))
            {
                // `:30363` — the f64 inner gate: accelerate while the
                // velocity is behind the facing's +0.1/-0.1 line, damp
                // otherwise (the backwards-moving case).
                if (npc.facing == -1 && (npc.vx as f64) < 0.1)
                    || (npc.facing == 1 && (npc.vx as f64) > -0.1)
                {
                    npc.vx += 0.2 * npc.facing as f32;
                } else {
                    npc.vx *= 0.93;
                }
            }
        } else if (npc.facing == 1 && npc.vx < 3.0) || (npc.facing == -1 && npc.vx > -3.0) {
            // `:30373-30383` — the Herpling/bomb steer: the same shape
            // with the 3 cap.
            if (npc.facing == -1 && (npc.vx as f64) < 0.1)
                || (npc.facing == 1 && (npc.vx as f64) > -0.1)
            {
                npc.vx += 0.2 * npc.facing as f32;
            } else {
                npc.vx *= 0.93;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::UnifiedRandom;

    /// The jungle arena: air above a dirt floor at tile y = 120 (the
    /// npc.rs `ground_air` shape).
    fn arena() -> World {
        let mut w = World::new("t".into(), 400, 200);
        for x in 0..400 {
            for y in 120..200 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w
    }

    fn player_at(w: &World, x: f32, y: f32) -> Player {
        let mut p = Player::spawn(w);
        p.x = x;
        p.y = y;
        p.dead = false;
        p
    }

    /// W4-e2: the permissive dust ctx for the witnesses — the whole world
    /// on-screen, the full 6000 budget (the `npc::permissive_dust_ctx`
    /// shape, local so the module keeps no npc.rs test dependency).
    fn permissive_ctx(w: &World) -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        }
    }

    /// The dry depth-scaled gravity `Npc::apply_depth_gravity` adds at
    /// `y` (`UpdateNPC_UpdateGravity`, `NPC.cs:92136-92193`) — the
    /// arena's rows sit past the depth knee, so this is the flat 0.3.
    fn dry_gravity(w: &World, y: f32) -> f32 {
        crate::npc_ai_golem::body_gravity(y, w.width as i32, w.world_surface)
    }

    /// The wet merge's water row (`NPC.cs:92206-92210`): 0.2, cap 7.
    const WET_GRAVITY: f32 = 0.2;

    /// A stand-in carrier with the kind's `SetDefaults` box — the kinds
    /// have no `NpcKind` yet (the module header); the wiring's kinds
    /// carry these sizes natively. Grounded at the floor: the box's
    /// bottom sits on tile y 120 (px 1920).
    fn hopper(npc_type: i32, x: f32) -> Npc {
        let (w, h) = match npc_type {
            174 => (52.0, 26.0), // `NPC.cs:11237-11238`
            177 => (58.0, 44.0), // `:11281-11282`
            378 => (20.0, 26.0), // `:13868-13869`
            _ => unreachable!(),
        };
        let mut n = Npc::new(NpcKind::Zombie, x, 1920.0 - h, 1, 0.0);
        n.size_override = Some((w, h));
        n
    }

    /// `NPC.cs:30128-30134` — the spawn latch: ai[2] 0 → ai[0] = -100,
    /// ai[2] = 1, the shared TargetClosest picks slot 0, the sprite
    /// rides the facing. The decrement floors at 1 (`:30124-30127`), so
    /// the latch never re-fires (the windup keeps climbing ai[0]).
    #[test]
    fn s1_d_3_s41_the_init_latch_fires_once() {
        let w = arena();
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        let mut n = hopper(174, 80.0 * 16.0);
        assert_eq!(n.target, 255);
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.ai[2], 1.0, "the latch armed the cooldown");
        assert_eq!(n.target, 0, "TargetClosest committed the slot");
        assert_eq!(n.sprite_dir, n.facing);
        // The -100 reset ran, then the grounded windup added to it.
        let ai0 = n.ai[0];
        assert!(ai0 > -100.0 && ai0 < 0.0, "reset to -100 then windup: {ai0}");
        // The next tick: ai[2] stays 1 and ai[0] keeps climbing (no
        // second -100 reset).
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.ai[2], 1.0);
        assert!(n.ai[0] > ai0, "the latch never re-fires");
    }

    /// `NPC.cs:30240-30252` — the stuck detector flips the direction and
    /// arms the 300 cooldown; the anchor clears; the f64 ±0.1 deadband
    /// zeroes the damped walk.
    #[test]
    fn s1_d_3_s41_the_stuck_flip_and_deadband() {
        let w = arena();
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        let mut n = hopper(174, 80.0 * 16.0);
        n.ai[2] = 1.0;
        n.ai[0] = -100000.0;
        n.ai[3] = n.x; // the big hop anchored here
        n.vx = 0.1; // ×0.8 = 0.08 < 0.1 → zeroed
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.facing, -1, "the stuck flip");
        assert_eq!(n.ai[2], 300.0, "the no-retarget cooldown");
        assert_eq!(n.ai[3], 0.0, "the anchor cleared");
        assert_eq!(n.vx, 0.0, "the deadband zeroed the walk");
        // The cooldown counts down 1/tick and never re-fires the latch.
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.ai[2], 299.0);
        // A wide velocity survives the deadband: 1.0 × 0.8 = 0.8.
        let mut m = hopper(174, 80.0 * 16.0);
        m.ai[2] = 1.0;
        m.ai[0] = -100000.0;
        m.vx = 1.0;
        style41_step(&mut m, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(m.vx, 0.8);
    }

    /// `NPC.cs:30261-30271` — the windup bonus: 400/dist FIRST, then
    /// ×10 (Herpling) / ×5 (Derpling), the 30 cap, the int truncation.
    /// At dist 800: 0.5×10 = 5 / 0.5×5 = 2 (the +5/+2 base on top).
    #[test]
    fn s1_d_3_s41_the_distance_scaled_windup() {
        let w = arena();
        // The player's centre exactly 800 px right of the hopper's.
        let mut n = hopper(174, 80.0 * 16.0);
        let (cx, cy) = n.center();
        let player = player_at(
            &w,
            cx + 800.0 - crate::player::WIDTH * 0.5,
            cy - crate::player::HEIGHT * 0.5,
        );
        n.ai[2] = 1.0;
        n.ai[0] = -1000.0;
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.ai[0], -1000.0 + 5.0 + 5.0, "base 5 + (int)(400/800×10)");
        let mut d = hopper(177, 80.0 * 16.0);
        let (dcx, dcy) = d.center();
        let dplayer = player_at(
            &w,
            dcx + 800.0 - crate::player::WIDTH * 0.5,
            dcy - crate::player::HEIGHT * 0.5,
        );
        d.ai[2] = 1.0;
        d.ai[0] = -1000.0;
        style41_step(&mut d, &w, &dplayer, 177, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(d.ai[0], -1000.0 + 2.0 + 2.0, "base 2 + (int)(400/800×5)");
        // Near player: dist 100 → 4×10 = 40 → capped 30.
        let mut near = hopper(174, 80.0 * 16.0);
        let (ncx, ncy) = near.center();
        let nplayer = player_at(
            &w,
            ncx + 100.0 - crate::player::WIDTH * 0.5,
            ncy - crate::player::HEIGHT * 0.5,
        );
        near.ai[2] = 1.0;
        near.ai[0] = -1000.0;
        style41_step(&mut near, &w, &nplayer, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(near.ai[0], -1000.0 + 5.0 + 30.0, "the 30 cap");
    }

    /// `NPC.cs:30305-30334` — the Herpling's 4-hop cycle: three -5/5
    /// small hops (ai[0] = -120, ai[1]++) then the -9/3 big hop
    /// (ai[0] = -200, ai[1] = 0, ai[3] anchored).
    #[test]
    fn s1_d_3_s41_the_herpling_hop_cycle() {
        let w = arena();
        let player = player_at(&w, 200.0 * 16.0, 110.0 * 16.0);
        let mut n = hopper(174, 80.0 * 16.0);
        n.ai[2] = 1.0;
        for hop in 0..4 {
            // Grounded at the floor with the windup ready.
            n.y = 1920.0 - 26.0;
            n.vy = 0.0;
            n.vx = 0.0;
            n.ai[0] = 0.0;
            let x0 = n.x;
            let g = dry_gravity(&w, n.y);
            style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
            if hop < 3 {
                assert_eq!(n.vy, -5.0 + g, "small hop + gravity");
                assert_eq!(n.ai[0], -120.0);
                assert_eq!(n.ai[1], (hop + 1) as f32);
                assert_eq!(n.ai[3], 0.0, "no anchor on the small hops");
            } else {
                assert_eq!(n.vy, -9.0 + g, "big hop + gravity");
                assert_eq!(n.ai[0], -200.0);
                assert_eq!(n.ai[1], 0.0);
                assert_eq!(n.ai[3], x0, "the big hop anchors the X");
            }
            assert!(n.net_update, "the hop arms the net flag (:30274)");
        }
    }

    /// `NPC.cs:30279-30304` — the Derpling's 3-hop cycle: two -7.5/4
    /// hops then the -11.5/2 big hop; the windup base is 2.
    #[test]
    fn s1_d_3_s41_the_derpling_hop_cycle() {
        let w = arena();
        let player = player_at(&w, 200.0 * 16.0, 110.0 * 16.0);
        let mut n = hopper(177, 80.0 * 16.0);
        n.ai[2] = 1.0;
        for hop in 0..3 {
            n.y = 1920.0 - 44.0;
            n.vy = 0.0;
            n.vx = 0.0;
            n.ai[0] = 0.0;
            let g = dry_gravity(&w, n.y);
            style41_step(&mut n, &w, &player, 177, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
            if hop < 2 {
                assert_eq!(n.vy, -7.5 + g);
                assert_eq!(n.ai[0], -120.0);
                assert_eq!(n.ai[1], (hop + 1) as f32);
            } else {
                assert_eq!(n.vy, -11.5 + g);
                assert_eq!(n.ai[0], -200.0);
                assert_eq!(n.ai[1], 0.0);
            }
        }
    }

    /// `NPC.cs:30285`/`:30297`/`:30315`/`:30327` — the band bonus is STRICT
    /// on both ends:
    /// dist 200 and 350 get nothing, 250 gets the extra direction step.
    #[test]
    fn s1_d_3_s41_the_band_bonus_is_strict() {
        let w = arena();
        for (dist, bonus) in [(200.0f32, 0.0f32), (350.0, 0.0), (250.0, 1.0)] {
            let mut n = hopper(174, 80.0 * 16.0);
            let (cx, cy) = n.center();
            let player = player_at(
                &w,
                cx + dist - crate::player::WIDTH * 0.5,
                cy - crate::player::HEIGHT * 0.5,
            );
            n.ai[2] = 1.0;
            n.ai[0] = 0.0;
            n.ai[1] = 3.0; // the big hop: vx += 3*dir (+band)
            style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
            // The hop wrote 3+bonus; the airborne steer is skipped this
            // tick (vy was 0 at the branch) and the integration keeps vx.
            assert_eq!(n.vx, 3.0 + bonus, "dist {dist}");
        }
    }

    /// `NPC.cs:30200-30209` — the bomb arms on wet OR centre distance
    /// < 64: ai[1] = 5, ai[2] = 10, netUpdate, and the early return
    /// skips the hop machine (the caller still integrates — the grounded
    /// bomb stays put).
    #[test]
    fn s1_d_3_s41_the_bomb_arms_and_returns() {
        let w = arena();
        let mut n = hopper(378, 80.0 * 16.0);
        let (cx, cy) = n.center();
        // 63 px away: inside the 64 window.
        let player = player_at(
            &w,
            cx + 63.0 - crate::player::WIDTH * 0.5,
            cy - crate::player::HEIGHT * 0.5,
        );
        n.ai[2] = 1.0;
        // Post-latch state (`NPC.cs:30132` TargetClosest picked slot 0);
        // the port reads the one session player as `Main.player[target]`
        // (the documented stand-in, module header).
        n.target = 0;
        let (x0, y0) = (n.x, n.y);
        style41_step(&mut n, &w, &player, 378, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.ai[1], 5.0);
        assert_eq!(n.ai[2], 10.0);
        assert!(n.net_update);
        assert_eq!((n.x, n.y), (x0, y0), "the grounded arming tick stays put");
        // 65 px away, dry: no arming.
        let mut m = hopper(378, 80.0 * 16.0);
        let (mcx, mcy) = m.center();
        let far = player_at(
            &w,
            mcx + 65.0 - crate::player::WIDTH * 0.5,
            mcy - crate::player::HEIGHT * 0.5,
        );
        m.ai[2] = 1.0;
        m.ai[0] = -100000.0;
        m.target = 0; // post-latch target (see above)
        style41_step(&mut m, &w, &far, 378, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(m.ai[1], 0.0, "outside the window the bomb keeps hopping");
    }

    /// `NPC.cs:30149-30198` — the explosion: the integer-half centring
    /// (net shift -70, -67 for the 20x26 box), the 160x160 swell, the
    /// dontTakeDamage latch, and the 9-tick fuse (ai[2] 10 → 1: the
    /// head decrement runs first, the == 1 death fires on tick 9). The
    /// bomb hangs in the air so the post-return gravity is a clean fall.
    #[test]
    fn s1_d_3_s41_the_bomb_fuse_and_integer_centring() {
        let w = arena();
        let player = player_at(&w, 200.0 * 16.0, 110.0 * 16.0);
        let mut n = hopper(378, 80.0 * 16.0);
        n.y = 1000.0; // well above the floor — the fuse falls freely
        let (x0, y0) = (n.x, n.y);
        n.ai[1] = 5.0;
        n.ai[2] = 10.0;
        n.vx = 7.0;
        n.vy = 3.0;
        style41_step(&mut n, &w, &player, 378, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.ai[2], 9.0, "the head decrement ran first");
        assert_eq!(n.x, x0 + 10.0 - 80.0, "20/2 = 10 in, 160/2 = 80 out");
        // The centring (-67) then the post-return gravity fall (the
        // depth-scaled 0.075 at this y).
        let g1 = dry_gravity(&w, y0 + 13.0 - 80.0);
        assert_eq!(n.y, y0 + 13.0 - 80.0 + g1);
        assert_eq!(n.size_override, Some((160.0, 160.0)));
        assert!(n.dont_take_damage);
        assert!(n.hp > 0, "tick 1 of the fuse: still alive");
        // Ticks 2..8: the 160-box centring nets zero (+80 -80), so X is
        // stable; each tick's velocity reset + the depth-scaled gravity.
        let x1 = n.x;
        for _ in 0..7 {
            style41_step(&mut n, &w, &player, 378, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        }
        assert_eq!(n.ai[2], 2.0);
        assert_eq!(n.x, x1, "the 160-box centring nets zero on X");
        assert!(n.hp > 0);
        // Tick 9: ai[2] 2 → 1, the death fires.
        let mut rng9 = UnifiedRandom::new(0);
        let mut pool9 = DustPool::new();
        style41_step(&mut n, &w, &player, 378, &mut rng9, &mut pool9, &permissive_ctx(&w));
        assert_eq!(n.ai[2], 1.0);
        // `NPC.cs:30190-30195` — `life = -1; HitEffect(); active = false`:
        // the type-378 HitEffect (`NPC.cs:83696-83712`, life <= 0 arm) rolls
        // 20 type-7 `Dust.NewDust(position, width, height, 7)` over the
        // 160x160 box; the timer-0 retain then drops the slot with no death
        // pass (no checkDead for an active = false body).
        assert_eq!(n.hp, -1, "life = -1 before HitEffect");
        let act: Vec<usize> = (0..6000).filter(|&i| pool9.slot(i).active).collect();
        assert_eq!(act.len(), 20, "HitEffect: 20 type-7 dusts");
        assert!(
            act.iter().all(|&i| pool9.slot(i).dust_type == 7),
            "HitEffect dust type 7"
        );
        assert_eq!(n.despawn_timer, 0, "the silent-despawn arm");
    }

    /// `NPC.cs:30210-30239` — the wet bounce: the collideX quirk SETS
    /// the direction to -1 (`dir *= -dir`), the collideY bounce reads
    /// oldVelocity (rising → 5, falling → -2), the buoyancy damps above
    /// 4, lifts 0.3 and caps at -4. The Derpling (177) is excluded.
    /// `npc.wet` is the PREVIOUS tick's `Collision_WaterCollision` stamp
    /// (`NPC.cs:94458`/`:94463`, after `AI()` at `:91657`), so the wet
    /// arms are driven with the flag carried in; the fresh-spawn one-tick
    /// lag is pinned by `s1_d_3_s41_the_fresh_spawn_wet_flag_lags_one_tick`.
    #[test]
    fn s1_d_3_s41_the_wet_bounce_and_buoyancy() {
        let mut w = arena();
        // Flood the arena's air rows with water.
        for x in 0..400 {
            for y in 0..120 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
            }
        }
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        // The collideX quirk with NO collideY re-aim: the player is to
        // the RIGHT, yet `dir *= -dir` sets the facing to -1 (a flip
        // would also give -1 here, but a re-aim would give +1 — the
        // absence of collideY proves the quirk, not a re-aim).
        let mut n = hopper(174, 80.0 * 16.0);
        n.wet = true; // previous tick's Collision_WaterCollision stamp
        n.ai[2] = 1.0;
        n.ai[0] = -100000.0;
        n.facing = 1;
        n.collide_x = true;
        n.collide_y = false;
        n.vy = 0.0;
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.facing, -1, "the dir *= -dir quirk is a SET TO -1");
        // The collideY bounce reads oldVelocity: rising → 5, then the
        // buoyancy (5 > 4 → ×0.95, -0.3) and the post-return gravity.
        // Airborne so the floor never zeroes the bounce.
        let mut m = hopper(174, 80.0 * 16.0);
        m.y -= 100.0;
        m.wet = true; // previous tick's Collision_WaterCollision stamp
        m.ai[2] = 1.0;
        m.ai[0] = -100000.0;
        m.collide_y = true;
        m.old_vy = -3.0; // was rising
        m.vy = 0.0;
        style41_step(&mut m, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(m.vy, 5.0 * 0.95 - 0.3 + WET_GRAVITY);
        // A falling oldVelocity takes the -2 arm instead.
        let mut f = hopper(174, 80.0 * 16.0);
        f.y -= 100.0;
        f.wet = true; // previous tick's Collision_WaterCollision stamp
        f.ai[2] = 1.0;
        f.ai[0] = -100000.0;
        f.collide_y = true;
        f.old_vy = 3.0;
        f.vy = 0.0;
        style41_step(&mut f, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(f.vy, -2.0 - 0.3 + WET_GRAVITY, "the falling bounce -2, lift 0.3");
        // The buoyancy cap: a strong rise floors at -4 before gravity.
        let mut c = hopper(174, 80.0 * 16.0);
        c.y -= 100.0;
        c.wet = true; // previous tick's Collision_WaterCollision stamp
        c.ai[2] = 1.0;
        c.target = 0;
        c.vy = -10.0;
        style41_step(&mut c, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(c.vy, -4.0 + WET_GRAVITY, "the -4 cap");
        // The Derpling never runs the wet block.
        let mut d = hopper(177, 80.0 * 16.0);
        d.y -= 100.0;
        d.wet = true; // previous tick's Collision_WaterCollision stamp
        d.ai[2] = 1.0;
        d.target = 0;
        d.collide_x = true;
        d.facing = 1;
        d.vy = -10.0;
        style41_step(&mut d, &w, &player, 177, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(d.facing, 1, "177 is excluded from the wet bounce");
        assert_eq!(d.vy, -10.0 + WET_GRAVITY, "no buoyancy for the Derpling");
    }

    /// c11030 — `NPC.wet` is written only by `Collision_WaterCollision`
    /// (`NPC.cs:94458`/`:94463`) inside `UpdateCollision` (`:91731`),
    /// which runs AFTER the tick's `AI()` (`:91657`) and gravity
    /// (`:91614`); a fresh spawn is dry (`NPC.SetDefaults` leaves `wet`
    /// false), so tick 1 in water takes the dry grounded path (`:30240`)
    /// and the dry 0.3 gravity row, and the wet bounce arm (`:30210`)
    /// plus the 0.2 water gravity row (`:92206-92210`) start on tick 2.
    /// The stale wet flag also persists for one tick after leaving water.
    #[test]
    fn s1_d_3_s41_the_fresh_spawn_wet_flag_lags_one_tick() {
        let mut w = arena();
        for x in 0..400 {
            for y in 0..120 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
            }
        }
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        let mut n = hopper(174, 80.0 * 16.0);
        assert!(!n.wet, "a fresh NPC spawns dry (NPC.SetDefaults)");
        n.ai[2] = 1.0;
        n.ai[0] = -100000.0;
        n.facing = 1;
        n.collide_x = true;
        n.collide_y = false;
        n.vy = 0.0;
        // Tick 1: AI reads wet == false → no wet arm (the collideX quirk
        // does not fire, the facing stays +1); the post-collision probe
        // stamps wet at the END of the tick.
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.facing, 1, "tick 1 is dry: no wet-bounce dir quirk");
        assert!(n.wet, "the post-collision probe stamped wet at tick end");
        // Tick 2: the carried wet flag now drives the wet arm.
        n.facing = 1;
        n.collide_x = true;
        n.collide_y = false;
        n.vy = 0.0;
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.facing, -1, "tick 2 takes the wet arm (dir *= -dir)");
    }

    /// Audit 3 c1115 — `honeyWet`/`shimmerWet` latch while `wet` and clear
    /// only when dry (`NPC.cs:94347-94358`, `:93810-93814`): a body that
    /// leaves a honey cell but stays wet keeps the honey slow row
    /// (`:93828-93845`); once dry both latches clear.
    #[test]
    fn audit3_c1115_the_honey_and_shimmer_latches_hold_while_wet() {
        use tr_core::tile::LiquidKind;
        let mut w = arena();
        let player = player_at(&w, 150.0 * 16.0, 110.0 * 16.0);
        let mut n = hopper(174, 80.0 * 16.0);
        n.ai[2] = 1.0;
        n.ai[0] = -100000.0;
        n.vy = 0.0;
        n.vx = 0.0;
        // Honey in the cells under the hopper's box.
        for ty in 116..=120 {
            for tx in 77..=83 {
                let i = w.index(tx, ty);
                w.tiles[i].liquid = 255;
                w.tiles[i].set_liquid_kind(LiquidKind::Honey);
            }
        }
        style41_step(
            &mut n, &w, &player, 174,
            &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w),
        );
        assert!(n.wet, "honey makes the body wet");
        assert!(n.honey_wet, "the honey latch set while wet (:94347-94350)");
        assert!(!n.shimmer_wet);
        // Move into shimmer cells (still wet): the honey latch holds and
        // the shimmer latch joins it (both cleared only when dry).
        for ty in 116..=120 {
            for tx in 77..=83 {
                let i = w.index(tx, ty);
                w.tiles[i].set_liquid_kind(LiquidKind::Shimmer);
            }
        }
        style41_step(
            &mut n, &w, &player, 174,
            &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w),
        );
        assert!(n.wet, "shimmer keeps the body wet");
        assert!(n.honey_wet, "honey_wet latches across a wet tick (:93810-93814)");
        assert!(n.shimmer_wet, "shimmer_wet latches while wet (:94351-94353)");
        // Dry: both latches clear (`:93810-93814`).
        for ty in 110..=125 {
            for tx in 70..=90 {
                let i = w.index(tx, ty);
                w.tiles[i].liquid = 0;
                w.tiles[i].clear_liquid_kind();
            }
        }
        style41_step(
            &mut n, &w, &player, 174,
            &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w),
        );
        assert!(!n.wet, "dry after the liquid is removed");
        assert!(!n.honey_wet, "honey_wet cleared when dry");
        assert!(!n.shimmer_wet, "shimmer_wet cleared when dry");
    }

    /// `NPC.cs:30342-30384` — the airborne steer: the 3 cap (Herpling)
    /// vs the 4 cap (Derpling), the 0.2 accel / 0.93 damp split on the
    /// f64 inner gate, and the target >= 255 early return (no steer, but
    /// the caller still integrates).
    #[test]
    fn s1_d_3_s41_the_airborne_steer_caps_and_gates() {
        let w = arena();
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        // Airborne (vy != 0), facing right, slow: accelerate 0.2.
        let mut n = hopper(174, 80.0 * 16.0);
        n.ai[2] = 1.0;
        n.target = 0;
        n.vy = -5.0;
        n.vx = 1.0;
        n.facing = 1;
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.vx, 1.2, "the 0.2 accel");
        // At the 3 cap: no steer at all.
        let mut capped = hopper(174, 80.0 * 16.0);
        capped.ai[2] = 1.0;
        capped.target = 0;
        capped.vy = -5.0;
        capped.vx = 3.0;
        capped.facing = 1;
        style41_step(&mut capped, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(capped.vx, 3.0, "the cap blocks the steer");
        // Moving backwards (dir 1, vx <= -0.1): the 0.93 damp.
        let mut back = hopper(174, 80.0 * 16.0);
        back.ai[2] = 1.0;
        back.target = 0;
        back.vy = -5.0;
        back.vx = -1.0;
        back.facing = 1;
        style41_step(&mut back, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(back.vx, -1.0 * 0.93, "the backwards damp");
        // The Derpling's cap is 4.
        let mut d = hopper(177, 80.0 * 16.0);
        d.ai[2] = 1.0;
        d.target = 0;
        d.vy = -5.0;
        d.vx = 3.5;
        d.facing = 1;
        style41_step(&mut d, &w, &player, 177, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(d.vx, 3.7, "the Derpling steers up to 4");
        // No target: the early return skips the steer (vx untouched)
        // but the caller still integrates the gravity.
        let mut t = hopper(174, 80.0 * 16.0);
        t.ai[2] = 1.0;
        t.target = 255;
        t.vy = -5.0;
        t.vx = 1.0;
        let gt = dry_gravity(&w, t.y);
        style41_step(&mut t, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(t.vx, 1.0, "no steer without a target");
        assert_eq!(t.vy, -5.0 + gt, "the integration still runs");
    }

    /// `NPC.cs:30348-30372` — the Derpling's above-player hover damp:
    /// the box fully above the player's top with X overlap damps vx
    /// ×0.92 and a rising vy ×0.9 +0.1, and SKIPS the steer.
    #[test]
    fn s1_d_3_s41_the_derpling_hover_damp() {
        let w = arena();
        // The player directly below the Derpling's box.
        let mut n = hopper(177, 80.0 * 16.0);
        let player = player_at(&w, n.x + 10.0, n.y + 44.0 + 10.0);
        n.ai[2] = 1.0;
        n.target = 0;
        n.vy = -5.0;
        n.vx = 2.0;
        n.facing = 1;
        let gh = dry_gravity(&w, n.y);
        style41_step(&mut n, &w, &player, 177, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        // vx: ×0.92 = 1.84 (no steer — flag49 blocks it).
        assert_eq!(n.vx, 2.0 * 0.92);
        // vy: ×0.9 +0.1 = -4.4, then the depth-scaled gravity = -4.1.
        assert_eq!(n.vy, -5.0 * 0.9 + 0.1 + gh);
    }

    /// `NPC.cs:30336-30339` — the windup frame hint: ai[0] in [-30, 0)
    /// writes aiAction = 1; the arm never clears it (the C# quirk).
    #[test]
    fn s1_d_3_s41_the_windup_frame_hint_latches() {
        let w = arena();
        let player = player_at(&w, 200.0 * 16.0, 110.0 * 16.0);
        let mut n = hopper(174, 80.0 * 16.0);
        n.ai[2] = 1.0;
        n.ai[0] = -30.0; // +5 + bonus keeps it < 0 but >= -30
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.ai_action, 1);
        // A later hop tick never clears it.
        n.ai[0] = 0.0;
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.ai_action, 1, "the C# never clears aiAction here");
    }

    /// The `(int)` cast helper: in-range truncates toward zero, NaN and
    /// ±inf wrap to int.MinValue (the C# unchecked conv.i4).
    #[test]
    fn s1_d_3_s41_the_int_cast_matches_csharp() {
        assert_eq!(csharp_int_cast(5.9), 5);
        assert_eq!(csharp_int_cast(-5.9), -5);
        assert_eq!(csharp_int_cast(30.0), 30);
        assert_eq!(csharp_int_cast(f32::NAN), i32::MIN);
        assert_eq!(csharp_int_cast(f32::INFINITY), i32::MIN);
        assert_eq!(csharp_int_cast(f32::NEG_INFINITY), i32::MIN);
        assert_eq!(csharp_int_cast(2147483648.0), i32::MIN);
        assert_eq!(csharp_int_cast(-2147483648.0), i32::MIN);
    }

    /// W4-e2: the determinism witness re-armed — same-seed streams +
    /// fresh pools produce identical state across 200 steps of every
    /// kind (incl. the bomb's full fuse, the dustiest path), and the two
    /// streams stay equal draw-for-draw.
    #[test]
    fn s1_d_3_s41_the_arm_is_deterministic_without_an_rng() {
        let w = arena();
        let dc = permissive_ctx(&w);
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        for npc_type in [174, 177, 378] {
            let mut a = hopper(npc_type, 80.0 * 16.0);
            let mut b = hopper(npc_type, 80.0 * 16.0);
            let mut ra = UnifiedRandom::new(777);
            let mut rb = UnifiedRandom::new(777);
            let mut pa = DustPool::new();
            let mut pb = DustPool::new();
            for _ in 0..200 {
                style41_step(&mut a, &w, &player, npc_type, &mut ra, &mut pa, &dc);
                style41_step(&mut b, &w, &player, npc_type, &mut rb, &mut pb, &dc);
                assert_eq!((a.x, a.y, a.vx, a.vy), (b.x, b.y, b.vx, b.vy));
                assert_eq!(a.ai, b.ai);
                assert_eq!(a.hp, b.hp);
                assert_eq!(ra, rb, "the streams stay equal");
            }
        }
    }

    /// W4-e2 (site 30142) — the fuse trail: the `ai[1] != 5 && Next(3)`
    /// gate draws ONLY on the non-explosion arm (the C# && short-circuit);
    /// a passed gate rolls the type-6 body at Center + vector72 − (5, 5)
    /// and the post-writes pin scale 1.5 / noGravity / the rotated
    /// velocity. The mirror replays gate + body on a cloned stream.
    #[test]
    fn w4_e2_the_bomb_fuse_trail_gates_and_shapes() {
        let w = arena();
        let dc = permissive_ctx(&w);
        let player = player_at(&w, 200.0 * 16.0, 110.0 * 16.0);
        let mut n = hopper(378, 80.0 * 16.0);
        n.ai[2] = 1.0;
        n.ai[0] = -100000.0; // no hop this tick
        n.sprite_dir = 1;
        n.facing = 1;
        let mut rng = UnifiedRandom::new(5);
        let mut probe = rng.clone();
        let mut pool = DustPool::new();
        let mut mpool = DustPool::new();
        let (cx, cy) = n.center();
        style41_step(&mut n, &w, &player, 378, &mut rng, &mut pool, &dc);
        let g = probe.next_max(3); // the fuse gate (:30139)
        if g == 0 {
            // vector72 = (-6·1, -10); anchor Center + vector72 − (5, 5).
            let idx = mpool.new_dust(
                &mut probe, &dc, &w, Vec2::new(cx - 11.0, cy - 15.0),
                4, 4, 6, 0.0, 0.0, 0, Color::default(), 1.0,
            );
            let d = mpool.slot_mut(idx);
            d.scale = 1.5;
            d.no_gravity = true;
            let len = (36.0f32 + 100.0).sqrt();
            d.velocity = d.velocity * 0.25 + Vec2::new(-6.0 / len, -10.0 / len);
            let a = (-(std::f32::consts::PI / 2.0)) as f64;
            let (vx, vy) = (d.velocity.x, d.velocity.y);
            d.velocity = Vec2::new(
                vx * a.cos() as f32 - vy * a.sin() as f32,
                vx * a.sin() as f32 + vy * a.cos() as f32,
            );
            let act: Vec<usize> = (0..6000).filter(|&i| pool.slot(i).active).collect();
            assert_eq!(act.len(), 1, "one fuse dust");
            let pd = pool.slot(act[0]);
            assert_eq!(pd.scale, 1.5);
            assert!(pd.no_gravity);
            assert_eq!(pd.position, mpool.slot(idx).position);
            assert_eq!(pd.velocity, mpool.slot(idx).velocity);
        }
        assert_eq!(rng, probe, "gate + body draw order");
        // The explosion arm (ai[1] == 5): the fuse gate NEVER draws.
        let mut m = hopper(378, 80.0 * 16.0);
        m.ai[1] = 5.0;
        m.ai[2] = 5.0; // <= 7: no burst either
        let mut rng2 = UnifiedRandom::new(6);
        let mut probe2 = rng2.clone();
        style41_step(&mut m, &w, &player, 378, &mut rng2, &mut DustPool::new(), &dc);
        assert_eq!(rng2, probe2, "the explosion arm draws nothing at ai[2] <= 7");
    }

    /// W4-e2 (sites 30164/30168/30172) — the ai[2] > 7 explosion burst:
    /// 8 type-31 spawns, then 32 type-6 pairs, then the 2 gores' 7 draws
    /// each (offset ×2, type, the two NewGore body kicks, the two caller
    /// nudges — `Gore.cs:1401-1402`). The mirror replays every draw
    /// through the same pool calls on a cloned stream and compares full
    /// state.
    #[test]
    fn w4_e2_the_bomb_burst_draw_order() {
        let w = arena();
        let dc = permissive_ctx(&w);
        let player = player_at(&w, 200.0 * 16.0, 110.0 * 16.0);
        let mut n = hopper(378, 80.0 * 16.0);
        n.ai[1] = 5.0;
        n.ai[2] = 10.0;
        let mut rng = UnifiedRandom::new(11);
        let mut probe = rng.clone();
        let mut pool = DustPool::new();
        let mut mpool = DustPool::new();
        style41_step(&mut n, &w, &player, 378, &mut rng, &mut pool, &dc);
        // The 160-box centring: (x + 10 − 80, y + 13 − 80).
        let (bx, by) = (80.0 * 16.0 + 10.0 - 80.0, 1920.0 - 26.0 + 13.0 - 80.0);
        for _ in 0..8 {
            mpool.new_dust(
                &mut probe, &dc, &w, Vec2::new(bx, by), 160, 160,
                31, 0.0, 0.0, 100, Color::default(), 1.5,
            );
        }
        for _ in 0..32 {
            mpool.new_dust(
                &mut probe, &dc, &w, Vec2::new(bx, by), 160, 160,
                6, 0.0, 0.0, 100, Color::default(), 2.5,
            );
            mpool.new_dust(
                &mut probe, &dc, &w, Vec2::new(bx, by), 160, 160,
                6, 0.0, 0.0, 100, Color::default(), 1.5,
            );
        }
        for _ in 0..2 {
            probe.next_max(100); // the gore offset X (:30179)
            probe.next_max(100); // the gore offset Y
            probe.next_range(61, 64); // the gore type
            probe.next_range(10, 31); // NewGore body Y kick (Gore.cs:1401)
            probe.next_range(-20, 21); // NewGore body X kick (Gore.cs:1402)
            probe.next_range(-10, 11); // the velocity nudge X (:30182)
            probe.next_range(-10, 11); // the velocity nudge Y (:30183)
        }
        assert_eq!(rng, probe, "8 + 64 spawns + 10 gore args in C# order");
        let act: Vec<usize> = (0..6000).filter(|&i| pool.slot(i).active).collect();
        assert_eq!(act.len(), 72, "8 + 32×2 dusts (the permissive pool never culls)");
        assert_eq!(n.ai[2], 9.0, "the head decrement ran first");
    }

    /// c11023 — the windup distance and the Derpling hover use the LIVE
    /// player hitbox (`NPC.cs:30262-30263`/`:30351`), not the stock
    /// 20x42 constants: a mounted-size box (14x8) still yields the exact
    /// 800 px distance → (int)(400/800 × 10) = 5 bonus.
    #[test]
    fn audit4_c11023_the_windup_distance_uses_the_live_player_box() {
        let w = arena();
        let mut n = hopper(174, 80.0 * 16.0);
        let (cx, cy) = n.center();
        let mut player = player_at(&w, cx + 800.0 - 14.0 * 0.5, cy - 8.0 * 0.5);
        player.width = 14.0;
        player.height = 8.0;
        n.ai[2] = 1.0;
        n.ai[0] = -1000.0;
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.ai[0], -1000.0 + 5.0 + 5.0, "live 14x8 box: dist 800 → bonus 5");
    }

    /// A02-0061 — the aiStyle-41 integration runs the slope passes:
    /// `Collision_WalkDownSlopes` (`NPC.cs:93807`, `:94625-94633`) adds
    /// |vx| to the gravity-row vy at the top of a descending ramp BEFORE
    /// the clip, and `Collision_MoveSlopesAndStairFall` (`:93857`,
    /// `:93917-93985`) snaps the body onto the ramp surface and zeroes
    /// the downward vy AFTER the dry move.
    #[test]
    fn a02_0061_the_slope_passes_snap_down_the_ramp() {
        let mut w = arena();
        // The upper ledge at row 119 (cols 70..80) ends in a slope-1 ramp
        // tile at col 80 that descends right onto the row-120 floor.
        for x in 70..80 {
            let i = w.index(x, 119);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let si = w.index(80, 119);
        w.tiles[si] = Tile { kind: 1, ..Default::default() };
        w.tiles[si].flags |= FLAG_ACTIVE;
        w.tiles[si].set_slope(1);
        let player = player_at(&w, 300.0 * 16.0, 100.0 * 16.0);
        let mut n = hopper(174, 80.0 * 16.0 - 40.0);
        n.y = 119.0 * 16.0 - 26.0; // feet on the row-119 ledge top (1904)
        n.vy = 0.0;
        n.vx = 2.0;
        n.ai[2] = 1.0;
        n.ai[0] = -100000.0; // grounded windup far below 0: no hop
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        // The grounded AI damped the walk to 1.6; WalkDownSlope added
        // |vx| on top of the gravity row (1.9) and SlopeCollision then
        // snapped the body back up to the ramp top, zeroing vy.
        assert_eq!(n.vx, 1.6);
        assert_eq!(n.x, 80.0 * 16.0 - 40.0 + 1.6, "the dry move advanced x");
        assert_eq!(n.y, 119.0 * 16.0 - 26.0, "snapped onto the ramp surface");
        assert_eq!(n.vy, 0.0, "the ramp zeroed the downward velocity");
    }

    /// Audit 5 c0319 — `UpdateCollision` stamps `oldPosition`/`oldDirection`
    /// right before `position += velocity` in BOTH move arms
    /// (`NPC.cs:93888-93890` dry, `:94085-94087` wet); the style-41 step
    /// must not leave `old_x`/`old_y`/`old_direction` stale at 0.
    #[test]
    fn a5_c0319_style41_stamps_old_position_and_direction_before_move() {
        let w = arena();
        let player = player_at(&w, 200.0 * 16.0, 110.0 * 16.0);
        // Dry arm: an airborne Herpling with a live target and facing -1
        // (the airborne steer never flips the facing).
        let mut n = hopper(174, 80.0 * 16.0);
        n.ai[2] = 1.0;
        n.ai[0] = -100000.0;
        n.target = 0;
        n.facing = -1;
        n.sprite_dir = -1;
        n.y = 1800.0;
        n.vx = 2.0;
        n.vy = 1.0;
        let (x0, y0) = (n.x, n.y);
        style41_step(&mut n, &w, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&w));
        assert_eq!(n.old_x, x0, "dry: oldPosition.X = position.X before the move");
        assert_eq!(n.old_y, y0, "dry: oldPosition.Y = position.Y before the move");
        assert_eq!(n.old_direction, -1, "dry: oldDirection = direction before the move");
        assert!((n.x - (n.old_x + n.vx)).abs() < 1e-4, "dry: x = old_x + velocity.X");
        assert!((n.y - (n.old_y + n.vy)).abs() < 1e-4, "dry: y = old_y + velocity.Y");

        // Wet arm (`Collision_MoveWhileWet`, `:94085-94087`).
        let mut ww = arena();
        for x in 0..400 {
            for y in 0..120 {
                let i = ww.index(x, y);
                ww.tiles[i].liquid = 255;
            }
        }
        let mut m = hopper(174, 80.0 * 16.0);
        m.ai[2] = 1.0;
        m.ai[0] = -100000.0;
        m.y = 1700.0;
        m.vx = 1.0;
        m.vy = 0.0;
        m.facing = 1;
        let (mx0, my0) = (m.x, m.y);
        style41_step(&mut m, &ww, &player, 174, &mut UnifiedRandom::new(0), &mut DustPool::new(), &permissive_ctx(&ww));
        assert!(m.wet, "the fixture is submerged");
        assert_eq!(m.old_x, mx0, "wet: oldPosition.X = position.X before the move");
        assert_eq!(m.old_y, my0, "wet: oldPosition.Y = position.Y before the move");
        assert_eq!(m.old_direction, 1, "wet: oldDirection = direction before the move");
        assert!(
            (m.x - (m.old_x + m.vx * WATER_SLOWDOWN)).abs() < 1e-4,
            "wet: free X is slowed"
        );
        assert!(
            (m.y - (m.old_y + m.vy * WATER_SLOWDOWN)).abs() < 1e-4,
            "wet: free Y is slowed"
        );
    }
}
