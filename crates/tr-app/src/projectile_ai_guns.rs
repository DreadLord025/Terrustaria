//! W4-d6 — the aiStyle-60 gun streams (`AI()`'s inline
//! `else if (this.aiStyle == 60)`, `Projectile.cs:29365-29722`): the Water
//! Gun's blob (358, `:4521-4530`), the Slime Gun's (406, `:4903-4912`) and
//! the Shimmer Gun's (1042, `:9902-9911`). The three rows share the arm;
//! the per-kind switch (`:29380-29394`) picks the debuff (103 Wet 1500 /
//! 137 Slimed 180 / 353 Shimmer 100), the buff duration and the tile-walk
//! mode (lights OFF / lights ON / biome-torch conversion).
//!
//! C# sources read WHOLE (the golden rule):
//! - the AI arm `Projectile.cs:29365-29722`: the 0.015 scale decay + the
//!   ×5 velocity death kick (`:29367-29373` — `oldVelocity = velocity`
//!   BEFORE the Kill, so the death dust reads the kicked velocity), the
//!   `ai[0] > 3` arming gate, the owner-gated NPC/player box-buff scan
//!   (`:29395-29434` — the NPC loop keeps buffing EVERY intersecting NPC
//!   after the first Kill; `Kill()`'s `!active` head makes the repeats
//!   no-ops), the three tile walks (`:29435-29537`), the `ai[0] += ai[1]`
//!   accumulator + the >30 gravity (`:29539-29543`) and the per-kind dust
//!   draws (`:29544-29716`); the else arm's `ai[0]++` (`:29718-29721`).
//! - `GetCollisionParams` (`:19887-19901`): aiStyle 60 collides through a
//!   1×1 centre box (`:19892-19896`) — the movement stand-in probes that box.
//! - `WorldGen.TryToggleLight` (`WorldGen.cs:73790-73844`) →
//!   `tr_core::wiring::try_toggle_light` (the `Wiring.Toggle*` family,
//!   `Wiring.cs:2800-3072`); the campfire validate's mismatch kills ride
//!   the returned `ObjectDrop`s out to the pool's drain.
//! - `Player.BiomeTorchPlaceStyle` (`Player.cs:40633-40686`) →
//!   `world_sim::editing::biome_torch_place_style` (the
//!   `useWithoutTorchGodsFavor: true` call at `:29528` runs the body
//!   unconditionally). `TorchID.Sets.IsABiomeTorch` (`TorchID.cs:12`):
//!   `CreateBoolSet(false, 0, 18, 19, 20, 21, 23, 13, 7, 9, 22, 16)` —
//!   the listed styles TRUE (`SetFactory.cs:97-109`).
//! - the `Kill()` dust arms (`:75478-75617`): the 358's 50× dust 211, the
//!   406's 40× dust 4 and the 1042's 50× dust 324 — each reads
//!   `oldVelocity * 0.2f` as its velocity base. W4-d6 residual 8 ported
//!   the bodies in `projectile_gun_splash.rs`; F444 c1939 emits them
//!   INLINE inside `gun_kill` at the death-time position, before the AI
//!   arm's dust bodies and movement.
//!
//! RNG contract (the `UpdateProjectiles` stream): every EXPLICIT
//! `Main.rand` draw stays in the C#'s order, and the `Dust.NewDust` bodies
//! with their internal rolls land on the caller's stream through the pool
//! adapters (`proj_trail_dust::water_gun_stream`,
//! `projectile_dust::style60_shimmer_gun_trail_1042`, `trail_406`). Per
//! tick while armed: the 358/406 six dusts each draw 6 internals + 3
//! `Next(2)` alpha gates, then one `Next(4)` extra-dust gate (+ its 6
//! internals when taken); the 1042 adds a `Next(6)` colour pick per dust
//! and on the taken extra gate. The per-DEATH 50/40/50 burst is emitted
//! INLINE inside `gun_kill` at the death site (before the arm's per-tick
//! dust body and movement), as the C# `Kill()` does (`:75478-75617`).
//!
//! Movement: the rows keep `tileCollide = true`; `HandleMovement`'s
//! generic arm (`Projectile.cs:17490-17910`, `19869-19873`, `20439-20446`)
//! collides through the 1×1 `GetCollisionParams` box (`:19892-19896`,
//! `:20037-20041`) — the swept `TileCollision` pass (`num2 = 3`, ≤3-px
//! steps) / single short step, `SlopeCollision` after each, the `flag`
//! fallback `position += velocity; Kill()` and `UpdatePosition`
//! (`position += velocity`). The pre-F444 destination-box probe (raw
//! `pos += vel` with no blocked-axis resolution) was replaced by that
//! shape (F444 c1939).
//!
//! F444 c1938/c1939: `Kill()` runs `Kill_Inner`'s 358/406/1042 arm INLINE
//! (`velocity = oldVelocity * 0.2f` + the 50/40/50 dust burst,
//! `:75480-75617`) at every implemented Kill site — the scale death (`:29372`),
//! the NPC scan (`:29417`), the liquid walk (`:29457`/`:29489`/`:29521`)
//! and the blocked-move fallback (`:19872`) — so the remaining arm (gravity
//! `:29539-29543`, the dust bodies `:29544-29716`, and the movement) reads
//! the 0.2× velocity and the burst draws land at the death-time `position`
//! BEFORE the arm's dust bodies/movement, as in the C#. `gun_kill` emits
//! through `projectile_gun_splash::drain_one` on the live stream and sets
//! `p.gun_splash_emitted`, so the pool's post-step gun-splash hook
//! (`projectile.rs`) skips the slot (no double emission). The scale-death
//! latch is restored at exit for the hook's scripted-stream path.
//!
//! Deliberate skips (ANALYSIS): the `NetMessage.SendData(66)`-
//! shaped MP tails, `ApplyBuffTo`'s `trap && deadMansSweater` halving
//! (`:12393-12396` — the rows carry `trap = false`, so the branch is dead
//! for them anyway), the `NPCID.Sets.ShimmerTownTransform` gate (flag24 is
//! false for all three kinds — the branch is dead), the player-buff scan
//! (`:29420-29434`): the 255-slot walk folds to the single local player,
//! which is the owner under the outer gate; the `num454 != owner` exclusion
//! keeps the owner unbuffed and remote players are not threaded here — the
//! dead branch was removed (A04-0156).
//!
//! CODE-ONLY MODE (W4-d6): the witness tests at the bottom are WRITTEN NOT
//! RUN; every expected value is hand-derived from the cited C# lines.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::npc::Npc;
use crate::projectile::{Projectile, SHIMMER_GUN_STREAM, SLIME_GUN, WATER_GUN};

/// `TorchID.Sets.IsABiomeTorch` (`TorchID.cs:12`):
/// `CreateBoolSet(false, 0, 18, 19, 20, 21, 23, 13, 7, 9, 22, 16)` — the
/// listed styles TRUE (`SetFactory.cs:97-109`), every other style false.
pub(crate) fn is_a_biome_torch(style: i32) -> bool {
    matches!(style, 0 | 7 | 9 | 13 | 16 | 18 | 19 | 20 | 21 | 22 | 23)
}

/// `Rectangle.Intersects` (`XNA`: strict `<` on all four edges) over the
/// int-truncated boxes the C# builds (`:29397`/`:29405`/`:29426`).
fn rects_intersect(ax: f32, ay: f32, aw: f32, ah: f32, bx: f32, by: f32, bw: f32, bh: f32) -> bool {
    let (ax, ay, aw, ah) = (ax as i32, ay as i32, aw as i32, ah as i32);
    let (bx, by, bw, bh) = (bx as i32, by as i32, bw as i32, bh as i32);
    bx < ax + aw && ax < bx + bw && by < ay + ah && ay < by + bh
}

/// `Kill()`'s `!active` head + `Kill_Inner`'s 358/406/1042 arm
/// (`Projectile.cs:71769-71772`, `:75478-75617`): `if (!active) return; ...
/// velocity = oldVelocity * 0.2f; timeLeft = 0; <50/40/50 dust burst>;
/// active = false;`. `base` is the C# `oldVelocity` for this Kill (the
/// style-60 arm never rewrites `velocity` before a non-scale Kill, so the
/// sub-step-start capture is the incoming `p.vel`; the scale death passes
/// its own ×5 latch). Applied INLINE (F444 c1938/c1939): the burst draws at
/// the death-time `position` BEFORE the rest of the arm (gravity
/// `:29539-29543`, the dust bodies `:29544-29716`, the movement), as the C#
/// `Kill()` does, and the arm then reads the 0.2× velocity.
fn gun_kill(
    p: &mut Projectile,
    base: Vec2,
    dust: &mut tr_core::particles::DustPool,
    rng: &mut dyn DropRng,
    dust_ctx: &tr_core::particles::SpawnCtx,
    world: &World,
) {
    if !p.active {
        return;
    }
    p.vel = base * 0.2;
    p.time_left = 0;
    // `:75478-75617` — the 50×211 / 40×4 / 50×324 burst, emitted inline at
    // the death-time `position` (the C# `Kill()` position) on the live
    // `UpdateProjectiles` stream; the pool's post-step hook skips the slot
    // through `gun_splash_emitted` (a scripted test stream keeps the hook).
    let snapshot = crate::projectile_gun_splash::GunSplash {
        kind: p.kind,
        pos: p.pos,
        w: p.w,
        h: p.h,
        vel: p.vel,
    };
    if let Some(ur) = rng.as_unified_random() {
        crate::projectile_gun_splash::drain_one(&snapshot, dust, ur, dust_ctx, world);
        p.gun_splash_emitted = true;
    }
    p.active = false;
}

/// `Wiring.Toggle*`'s campfire validate-kill rides the active `Main.rand`
/// stream: forward the live `UnifiedRandom` view; a scripted test stream has
/// no `UnifiedRandom` and falls back to the world-seeded stand-in.
fn toggle_light_with_rng(
    world: &mut World,
    x: i32,
    y: i32,
    forced: bool,
    rng: &mut dyn DropRng,
    drops: &mut Vec<tr_core::edit::ObjectDrop>,
) {
    let mut scratch;
    let ur = match rng.as_unified_random() {
        Some(ur) => ur,
        None => {
            scratch = tr_core::UnifiedRandom::new(world.seed as i32);
            &mut scratch
        }
    };
    let _ = tr_core::wiring::try_toggle_light(world, x, y, Some(forced), None, drops, ur);
}

/// `AI()`'s aiStyle-60 arm (`Projectile.cs:29365-29722`). Returns the
/// campfire-validate mismatch kills the slime walk produced (the pool
/// drains them into item spawns). `old_velocity` is the sub-step-start
/// velocity (`Projectile.cs:16776`), captured before the scale decay/AI
/// and passed as the Kill base in the movement fallback (`Kill_Inner`'
/// `velocity = oldVelocity * 0.2f`).
pub(crate) fn gun_stream_dust(
    p: &mut Projectile,
    world: &mut World,
    npcs: &mut [Npc],
    player: Option<&mut crate::player::Player>,
    local_owner: u8,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) -> Vec<tr_core::edit::ObjectDrop> {
    let mut drops = Vec::new();
    // `Projectile.cs:16776` — `oldVelocity = velocity` before `AI()`.
    let old_velocity = p.vel;
    // `:29367-29373` — the scale decay; at <= 0 the ×5 kick, the
    // oldVelocity latch (restored at exit for the scripted-stream hook)
    // and the Kill. NO return — the armed block below still runs on the
    // dead slot.
    let mut scale_kick: Option<Vec2> = None;
    p.scale -= 0.015;
    if p.scale <= 0.0 {
        // `:29370-29372` — `velocity *= 5; oldVelocity = velocity; Kill();`.
        // F444 c1938/c1939: `Kill_Inner`'s type arm (`:75480-75617`) writes
        // `velocity = oldVelocity * 0.2f` and emits the 50/40/50 burst
        // immediately, so the arm's gravity/dust/movement read `(5·v)·0.2`
        // (the pre-kick velocity), not the 5× kick. The kicked latch is kept
        // for the pool hook's `scale <= 0` marker and restored at exit.
        let kicked = p.vel * 5.0;
        scale_kick = Some(kicked);
        gun_kill(p, kicked, dust, rng, dust_ctx, &*world);
    }
    // `:29374-29721` — the arming gate.
    if p.ai[0] > 3.0 {
        // `:29376-29394` — the per-kind constants.
        let (buff, duration) = match p.kind {
            WATER_GUN => (103, 1500),
            SLIME_GUN => (137, 180),
            SHIMMER_GUN_STREAM => (353, 100),
            _ => (103, 1500),
        };
        // `:29395-29537` — the owner-gated contact + tile block.
        if p.owner == local_owner {
            // `:29398-29419` — the NPC scan: EVERY intersecting NPC gets
            // the buff (the Kill repeats are no-ops through the !active
            // head). `active` folds to hp > 0 (the port convention).
            for n in npcs.iter_mut() {
                if n.hp > 0
                    && !n.dont_take_damage
                    && n.max_hp > 1
                    && rects_intersect(p.pos.x, p.pos.y, p.w, p.h, n.x, n.y, n.size().0, n.size().1)
                {
                    // flag24 is false for all three kinds — the
                    // ShimmerTownTransform gate (`:29409-29412`) is dead.
                    n.buffs.add_buff(buff, duration);
                    // `:29417` — `Kill()` runs inside the loop for EVERY
                    // intersecting NPC; the `!active` head makes the
                    // repeats no-ops.
                    let base = p.vel;
                    gun_kill(p, base, dust, rng, dust_ctx, &*world);
                }
            }
            // `:29420-29434` — the 358/406 player scan is a deliberate skip
            // (A04-0156): C# loops every slot and skips `num454 == owner`;
            // under the outer owner gate the only player threaded here is the
            // local owner, so the loop has no reachable target. Remote
            // players are not threaded into `gun_stream_dust`; the dead
            // `players_too` branch was removed rather than faking the walk.
            // (`ApplyBuffTo`'s trap halving is dead too — trap = false.)
            // `player` stays an immutable read for the Shimmer tile walk below.
            // `:29435-29537` — the tile walks. The three share the box
            // decode: `(int)Left.X / 16 ..= (int)Right.X / 16`,
            // `(int)(Top.Y / 16) ..= (int)(Bottom.Y / 16)`; the liquid
            // kill compares `Bottom.Y > y*16 + (256 - liquid)/32*2` (the
            // int arithmetic verbatim).
            let bottom = p.pos.y + p.h;
            let x0 = p.pos.x as i32 / 16;
            let x1 = (p.pos.x + p.w) as i32 / 16;
            let y0 = (p.pos.y / 16.0) as i32;
            let y1 = (bottom / 16.0) as i32;
            for tx in x0..=x1 {
                for ty in y0..=y1 {
                    // `WorldGen.InWorld(x, y, 10)` (`WorldGen.cs:9688`).
                    if tx < 10 || tx >= world.width - 10 || ty < 10 || ty >= world.height - 10 {
                        continue;
                    }
                    // Copy the cell facts out before any mutable call
                    // (the walk writes tiles / lights below).
                    let Some(t) = world.tile(tx, ty) else { continue };
                    let (liquid, active, kind, frame_y) = (t.liquid, t.active(), t.kind, t.frame_y);
                    if liquid > 0 {
                        if bottom > (ty * 16 + (256 - liquid as i32) / 32 * 2) as f32 {
                            // `:29457`/`:29489`/`:29521` — the liquid Kill.
                            let base = p.vel;
                            gun_kill(p, base, dust, rng, dust_ctx, &*world);
                        }
                    } else if active {
                        match buff {
                            // `:29462` — the Water Gun turns lights OFF.
                            103 => {
                                toggle_light_with_rng(world, tx, ty, false, rng, &mut drops);
                            }
                            // `:29494` — the Slime Gun turns them ON.
                            137 => {
                                toggle_light_with_rng(world, tx, ty, true, rng, &mut drops);
                            }
                            // `:29520-29535` — the Shimmer Gun converts
                            // biome torches to the owner's biome style.
                            353 => {
                                if kind == 4 && is_a_biome_torch(frame_y as i32 / 22) {
                                    let style = player
                                        .as_deref()
                                        .map(|pl| {
                                            crate::world_sim::editing::biome_torch_place_style(pl, world)
                                        })
                                        .unwrap_or(0);
                                    if style != frame_y as i32 / 22 {
                                        if let Some(mt) = world.tile_mut(tx, ty) {
                                            mt.frame_y = (style * 22) as i16;
                                        }
                                        // NetMessage.SendTileSquare — MP-only.
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        // `:29539-29543` — the accumulator and the >30 gravity.
        p.ai[0] += p.ai[1];
        if p.ai[0] > 30.0 {
            p.vel.y += 0.1;
        }
        // `:29544-29716` — the per-kind dust bodies (emitted on the pool).
        match p.kind {
            WATER_GUN => {
                // `:29544-29591` — the 358's six-dust body (dust 211, scale
                // 1.2, the three `Next(2)` alpha gates, the `Center − v/6·i`
                // position) + the `Next(4)` seventh-dust gate (scale 0.65).
                // Wired to the g63 lane's real pool emitter so the six
                // `NewDust` internals land on the caller's stream.
                crate::projectile_trail_dust::water_gun_stream(
                    &crate::projectile_trail_dust::TrailSlot::of(&*p),
                    rng,
                    dust,
                    dust_ctx,
                    &*world,
                );
            }
            SLIME_GUN => {
                // `:29592-29641` — the 406's six-dust body + the `Next(4)`
                // seventh-dust gate, re-armed on the live pool (F8-1).
                crate::proj_trail_dust::trail_406(
                    p.pos,
                    p.w as i32,
                    p.h as i32,
                    p.vel,
                    rng,
                    dust,
                    dust_ctx,
                    world,
                );
            }
            SHIMMER_GUN_STREAM => {
                // `:29642-29716` — the 1042's six-point dust-324 body: three
                // `Next(2)` alpha gates + the `Next(6)` colour per dust, then
                // the `Next(4)` seventh gate (scale 0.6, its own `Next(6)`).
                // Wired to the staged real-pool emitter so the six `NewDust`
                // internals land on the caller's stream.
                let mut d = crate::projectile_dust::ProjDust {
                    pool: dust,
                    ctx: dust_ctx,
                    rng,
                };
                crate::projectile_dust::style60_shimmer_gun_trail_1042(&*p, &*world, &mut d);
            }
            _ => {}
        }
    } else {
        // `:29718-29721` — the pre-arm counter.
        p.ai[0] += 1.0;
    }
    // `HandleMovement` (`Projectile.cs:17483-19885`) — the aiStyle-60
    // `tileCollide` arm with the 1×1 centre box (`GetCollisionParams`
    // `:19892-19896`, `:20037-20041`): `num2 = clamp(min(1,1),3,16) = 3`,
    // the swept `TileCollision` pass / single short step, `SlopeCollision`
    // after each, the `flag` fallback `position += velocity; Kill()`
    // (`:19869-19873`) and `UpdatePosition` (`:20439-20446`). Runs on the
    // dead slot too (the `!active` return sits after, `:17037`); the
    // fallback's `Kill()` is a no-op once an AI-time Kill already ran.
    // F444 c1939: the fallback previously added the RAW velocity and never
    // zeroed the blocked axis; the TileCollision resolution now clamps the
    // move before `position += velocity` and the Kill writes
    // `oldVelocity * 0.2f` (the pre-AI `old_velocity`, `Kill_Inner`
    // `:75480`; `last` stays the C# `lastVelocity` for the snap/compare).
    let last = p.vel;
    let old_position = p.pos;
    let mut position = p.pos;
    let mut velocity = p.vel;
    let mut vector = Vec2::new(position.x + p.w * 0.5 - 0.5, position.y + p.h * 0.5 - 0.5);
    let w = 1.0f32;
    let h = 1.0f32;
    let num2 = 3.0f32;
    let mut flag = false;
    let mut flag2 = false;
    if velocity.length() > num2 {
        // `:17728-17735` — the full-velocity probe + sweep direction.
        let probe = crate::collision::tile_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            w,
            h,
            true,
            true,
        );
        let len = velocity.length();
        let mut dir = velocity / len;
        if probe.vel[1] == 0.0 {
            dir.y = 0.0;
        }
        // `:17741-17809` — the swept loop (≤3-px steps).
        let mut num3 = len;
        let num4 = num2;
        let mut zero = Vec2::ZERO;
        let mut steps = 0;
        while num3 > 0.0 {
            steps += 1;
            if steps > 300 {
                break;
            }
            // `:17748` — `vector9` snapshots the box top-left for the step's
            // SwitchTiles compare (`:17803`).
            let vector9 = vector;
            let mut num6 = num3;
            if num6 > num4 {
                num6 = num4;
            }
            num3 -= num6;
            let step = dir * num6;
            let tc = crate::collision::tile_collision(
                world,
                [vector.x, vector.y],
                [step.x, step.y],
                w,
                h,
                true,
                true,
            );
            let resolved = Vec2::new(tc.vel[0], tc.vel[1]);
            vector += resolved;
            velocity = resolved;
            let sc = crate::collision::slope_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                w,
                h,
                true,
            );
            let offset = position - vector;
            let new_vector = Vec2::new(sc.pos[0], sc.pos[1]);
            let new_vel = Vec2::new(sc.vel[0], sc.vel[1]);
            if new_vector.x != vector.x
                || new_vector.y != vector.y
                || new_vel.x != velocity.x
                || new_vel.y != velocity.y
            {
                flag = true;
            }
            vector = new_vector;
            position = vector + offset;
            velocity = new_vel;
            // `:17802` — `flag2`: the sweep loop ran.
            flag2 = true;
            // `:17803-17806` — the per-step `SwitchTiles` (objType 4): the
            // box moved and the owner is local; `flag4` is false for
            // 358/406/1042 (not in `ProjectileID.Sets.ForcePlateDetection`).
            // Parked for the world-sim drain.
            if p.owner == local_owner && vector != vector9 {
                p.wants_boulder_switches.push((
                    vector.x, vector.y, vector9.x, vector9.y,
                    w as i32, h as i32, 4,
                ));
            }
            zero += velocity;
        }
        // `:17810-17818` — the accumulated velocity + the epsilon snap.
        velocity = zero;
        if (velocity.x - last.x).abs() < 0.0001 {
            velocity.x = last.x;
        }
        if (velocity.y - last.y).abs() < 0.0001 {
            velocity.y = last.y;
        }
        // `:17819-17861` — the final SlopeCollision.
        let sc = crate::collision::slope_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            w,
            h,
            true,
        );
        let offset = position - vector;
        let new_vector = Vec2::new(sc.pos[0], sc.pos[1]);
        let new_vel = Vec2::new(sc.vel[0], sc.vel[1]);
        if new_vector.x != vector.x
            || new_vector.y != vector.y
            || new_vel.x != velocity.x
            || new_vel.y != velocity.y
        {
            flag = true;
        }
        position = new_vector + offset;
        velocity = new_vel;
    } else {
        // `:17865-17907` — the short-velocity branch.
        let tc = crate::collision::tile_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            w,
            h,
            true,
            true,
        );
        velocity = Vec2::new(tc.vel[0], tc.vel[1]);
        let sc = crate::collision::slope_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            w,
            h,
            true,
        );
        let offset = position - vector;
        let new_vector = Vec2::new(sc.pos[0], sc.pos[1]);
        let new_vel = Vec2::new(sc.vel[0], sc.vel[1]);
        if new_vector.x != vector.x
            || new_vector.y != vector.y
            || new_vel.x != velocity.x
            || new_vel.y != velocity.y
        {
            flag = true;
        }
        position = new_vector + offset;
        velocity = new_vel;
    }
    // `:17912-17915` — the post-collision velocity mismatch flag.
    if velocity != last {
        flag = true;
    }
    // `:18609` chain → the aiStyle-60 fallback `else` (`:19869-19873`):
    // `position += velocity; Kill();`. `Kill_Inner` reads the sub-step-start
    // `oldVelocity` (`old_velocity`, captured before the AI/gravity at
    // `Projectile.cs:16776`), not the collision-resolved `velocity`.
    if flag {
        // `:17964` — the cut roll is the FIRST `&&` operand of the flagged
        // prologue, so it is consumed on every flagged move even though the
        // gun items' damage is 0 (the cut body is skipped; `:17926`/`:17964`).
        let _ = rng.next_range(0, 3);
        position += velocity;
        // A04-0084 / `Projectile.cs:19871-19872,75483` — C# mutates the
        // shared `position` BEFORE `Kill()`, so `Kill_Inner`'s 50/40/50
        // `Dust.NewDust(new Vector2(position.X, position.Y), ...)` reads
        // the already-moved position; sync the local before `gun_kill`.
        p.pos = position;
        // `Kill_Inner` rewrites `velocity = oldVelocity * 0.2f` only when
        // the slot was still active; on an AI-time Kill the `!active` head
        // makes `Kill()` a no-op and the collision-resolved velocity stands.
        p.vel = velocity;
        gun_kill(p, old_velocity, dust, rng, dust_ctx, &*world);
    } else {
        p.vel = velocity;
    }
    // `UpdatePosition` (`:20445`) — `position += velocity` with the
    // post-Kill velocity (0.2×oldVelocity after a fresh Kill).
    p.pos = position + p.vel;
    // `:19879-19884` — the tail `SwitchTiles` (objType 4): `!flag2` (the
    // sweep loop did not run), `!flag4`, the local owner,
    // `tileCollide | flag5` (flag5 false for the guns) and a moved box. The
    // scan box is `position + Size/2 - (colW,colH) * anchor`
    // (`:19881-19883`, anchor 0.5,0.5, 1×1 box). Parked for the drain.
    if !flag2 && p.owner == local_owner && p.tile_collide && p.pos != old_position {
        let off = Vec2::new(p.w * 0.5 - w * 0.5, p.h * 0.5 - h * 0.5);
        p.wants_boulder_switches.push((
            p.pos.x + off.x, p.pos.y + off.y,
            old_position.x + off.x, old_position.y + off.y,
            w as i32, h as i32, 4,
        ));
    }
    // The pool's post-step gun-splash hook (`projectile.rs`) skips slots
    // whose burst was emitted inline (`p.gun_splash_emitted`); a scripted
    // (test) stream still uses the hook: `base = if p.scale <= 0 { p.vel }
    // else { old_velocity }; p.vel = base * 0.2`. On the scale death it
    // expects the ×5-kicked latch, so restore it only on that hook path
    // (the live path keeps the C# `Kill_Inner` velocity `(5·v)·0.2`).
    if let Some(kicked) = scale_kick {
        if !p.gun_splash_emitted {
            p.vel = kicked;
        }
    }
    drops
}

/// The dust-free test wrapper (the pre-wiring signature): a scratch pool +
/// permissive ctx so the draw-census witnesses assemble unchanged.
#[cfg(test)]
pub(crate) fn gun_stream(
    p: &mut Projectile,
    world: &mut World,
    npcs: &mut [Npc],
    player: Option<&mut crate::player::Player>,
    local_owner: u8,
    rng: &mut dyn DropRng,
) -> Vec<tr_core::edit::ObjectDrop> {
    let mut dust = tr_core::particles::DustPool::new();
    let ctx = tr_core::particles::SpawnCtx {
        game_menu: false,
        game_paused: false,
        generating: false,
        screen_position: Vec2::ZERO,
        screen_size: Vec2::new(world.width as f32 * 16.0, world.height as f32 * 16.0),
        max_dust_to_draw: 6000,
    };
    gun_stream_dust(p, world, npcs, player, local_owner, rng, &mut dust, &ctx)
}

/// (W4-d6 residual 8: the `Kill()` dust census stub that sat here —
/// `gun_stream_death_draws` — is REPLACED by the real port in
/// `projectile_gun_splash.rs`: the death hook snapshots the corpse, the
/// pass-tail drain emits the 50/40/50 dusts on the live `DustPool` with
/// the explicit gates + the `new_dust` internals in C# order. The
/// velocity-base contract (the scale death's kicked velocity) moved to
/// the hook unchanged.)

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value is hand-derived from the cited C# lines.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    /// A draw-recording stream (the `projectile_ai_misc` CensusRng shape).
    struct CensusRng {
        ranges: Vec<(i32, i32)>,
    }
    impl DropRng for CensusRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            min
        }
        fn next_float(&mut self) -> f32 {
            0.0
        }
    }

    fn world() -> World {
        World::new("t".into(), 300, 200)
    }

    fn proj(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("the rowed kind");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(100.0 * 16.0, 50.0 * 16.0);
        p.w = d.w;
        p.h = d.h;
        p.tile_collide = d.tile_collide;
        p.alpha = d.alpha;
        p.scale = d.scale;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.extra_updates = d.extra_updates;
        p
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, frame_x, frame_y, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn w4_d6_the_gun_rows_are_verbatim() {
        // `:4521-4530` / `:4903-4912` / `:9902-9911`.
        let d = proj_data(WATER_GUN).unwrap();
        assert_eq!((d.w, d.h), (18.0, 18.0));
        assert_eq!(d.ai_style, 60);
        assert_eq!(d.alpha, 255);
        assert_eq!(d.penetrate, -1);
        assert_eq!(d.extra_updates, 2);
        assert!(d.ignore_water);
        assert!(d.tile_collide);
        let d = proj_data(SLIME_GUN).unwrap();
        assert_eq!((d.w, d.h), (14.0, 14.0));
        assert_eq!(d.ai_style, 60);
        let d = proj_data(SHIMMER_GUN_STREAM).unwrap();
        assert_eq!((d.w, d.h), (18.0, 18.0));
        assert_eq!(d.ai_style, 60);
        assert_eq!(d.extra_updates, 2);
    }

    #[test]
    fn w4_d6_the_scale_decays_and_the_death_kicks_the_velocity_x5() {
        // `:28996-29002`: 1.0 − 0.015 per sub-step; at <= 0 the ×5 kick
        // and the kill (`Kill_Inner` rewrites velocity = oldVelocity·0.2
        // inline; the ×5 kick survives only as the pool hook's `scale <= 0`
        // marker, which `gun_stream_dust` restores at exit). 67 sub-steps
        // land 1.0 − 67·0.015 = −0.005.
        let mut w = world();
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(WATER_GUN);
        p.vel = Vec2::new(2.0, 0.0);
        for _ in 0..66 {
            let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        }
        assert!(p.active, "66 decays stay positive (1.0 − 0.99)");
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        assert!(!p.active, "the 67th decay crosses zero");
        assert!(p.scale <= 0.0);
        assert_eq!(p.vel.x, 10.0, "the ×5 hook marker (2·5)");
        // The pre-arm counter ran 4 ticks then the accumulator took over.
        assert_eq!(p.ai[0], 4.0, "ai[0]++ while <= 3, then += ai[1] = 0");
    }

    /// F444 c1938 — `Kill_Inner`'s `velocity = oldVelocity * 0.2f`
    /// (`Projectile.cs:75480`) runs inline at the NPC-contact Kill
    /// (`:29417`) BEFORE gravity (`:29539-29543`), the dust bodies and
    /// `HandleMovement`/`UpdatePosition`: the blob moves 0.4 px, not 2.
    #[test]
    fn w4_d6_the_contact_kill_rewrites_velocity_inline() {
        let mut w = world();
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(WATER_GUN);
        p.ai[0] = 4.0;
        p.ai[1] = 30.0; // ai[0] += 30 → 34 > 30: gravity +0.1 after the Kill
        p.vel = Vec2::new(2.0, 0.0);
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, p.pos.x, p.pos.y, 1, 0.0);
        n.max_hp = 40;
        n.hp = 40;
        let mut npcs = vec![n];
        let _ = gun_stream(&mut p, &mut w, &mut npcs, None, 0, &mut rng);
        assert!(!p.active, "the contact kill");
        assert!((p.vel.x - 0.4).abs() < 1e-6, "2 · 0.2 (`:75480`)");
        assert!((p.vel.y - 0.1).abs() < 1e-6, "gravity runs on the 0.2× velocity");
        assert!((p.pos.x - 1600.4).abs() < 1e-4, "movement integrates 0.4, not 2.0");
        assert!((p.pos.y - 800.1).abs() < 1e-4, "movement integrates the +0.1 gravity");
    }

    /// F444 c1938 — the scale death's `velocity *= 5; oldVelocity = velocity;
    /// Kill()` (`:29370-29372`) is followed inline by `Kill_Inner`'s
    /// `velocity = oldVelocity * 0.2f` (`:75480`): the rest of the arm moves
    /// the blob by the pre-kick velocity (`(2·5)·0.2 = 2`), not the 5× kick.
    #[test]
    fn w4_d6_the_scale_death_rewrites_velocity_before_the_arm_continues() {
        let mut w = world();
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(WATER_GUN);
        p.ai[0] = 4.0;
        p.ai[1] = 30.0; // gravity +0.1 after the rewrite
        p.scale = 0.01; // 0.01 − 0.015 ≤ 0 on this tick
        p.vel = Vec2::new(2.0, 0.0);
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        assert!(!p.active);
        assert!(p.scale <= 0.0);
        assert!((p.pos.x - 1602.0).abs() < 1e-4, "moved by (2·5)·0.2 = 2, not the 5× kick");
        assert!((p.pos.y - 800.1).abs() < 1e-4, "gravity on the post-Kill velocity");
        assert!((p.vel.x - 10.0).abs() < 1e-5, "the hook's scale-death ×5 marker");
    }

    #[test]
    fn w4_d6_the_arm_gate_counts_to_4_then_accumulates_ai1_and_gravitates_past_30() {
        // `:29003`/`:29305-29308`: ai[0]++ until > 3; then ai[0] += ai[1]
        // and the >30 gravity (`:29153-29157`).
        let mut w = world();
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(SLIME_GUN);
        p.ai[1] = 10.0;
        for _ in 0..4 {
            let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        }
        assert_eq!(p.ai[0], 4.0);
        assert!(rng.ranges.is_empty(), "no draws before the arm gate");
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        assert_eq!(p.ai[0], 14.0, "the first += ai[1]");
        assert_eq!(p.vel.y, 0.0, "no gravity at 14");
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        assert_eq!(p.ai[0], 34.0);
        assert!((p.vel.y - 0.1).abs() < 1e-6, "the >30 gravity");
        // The armed 406 tick now spawns the six-box flame on the live pool
        // (F8-1): 6 dusts × (6 NewDust internals + 3 `Next(2)` alpha) = 54,
        // then the `Next(4)` seventh gate, then its 6 internals = 61.
        assert_eq!(rng.ranges.len(), 3 * 61, "three armed ticks");
        assert_eq!(
            rng.ranges.iter().filter(|r| **r == (0, 4)).count(),
            3,
            "the seventh-dust gate closes each tick"
        );
        assert_eq!(rng.ranges[54], (0, 4), "the gate after the six-box loop");
    }

    #[test]
    fn w4_d6_the_water_stream_buffs_every_intersecting_npc_and_turns_lights_off() {
        // `:29027-29043`: the NPC loop buffs EVERY intersecting NPC (the
        // Kill repeats no-op). `:29078-29081`: the walk forces lights OFF
        // (the torch's ±66 frameX flip, `Wiring.cs:2903-2918`).
        let mut w = world();
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(WATER_GUN);
        p.ai[0] = 4.0;
        let mut n1 = Npc::new(crate::npc::NpcKind::Zombie, p.pos.x, p.pos.y, 1, 0.0);
        n1.max_hp = 40;
        n1.hp = 40;
        let mut n2 = Npc::new(crate::npc::NpcKind::Zombie, p.pos.x + 2.0, p.pos.y, 1, 0.0);
        n2.max_hp = 40;
        n2.hp = 40;
        // A LIT torch under the blob's centre (frameX 66 = OFF, 0 = ON).
        let tx = (p.pos.x + p.w * 0.5) as i32 / 16;
        let ty = (p.pos.y + p.h * 0.5) as i32 / 16;
        put(&mut w, tx, ty, 4, 0, 0);
        let mut npcs = vec![n1, n2];
        let _ = gun_stream(&mut p, &mut w, &mut npcs, None, 0, &mut rng);
        assert!(!p.active, "the contact kills");
        assert!(npcs[0].buffs.has_buff(103), "Wet on the first");
        assert!(npcs[1].buffs.has_buff(103), "Wet on the second too (no break)");
        assert_eq!(w.tile(tx, ty).unwrap().frame_x, 66, "the lit torch goes OFF");
        // A second pass on an already-OFF torch leaves it (the forced
        // state matches — `Wiring.cs:2906`).
        let mut p = proj(WATER_GUN);
        p.ai[0] = 4.0;
        let _ = gun_stream(&mut p, &mut w, &mut npcs, None, 0, &mut rng);
        assert_eq!(w.tile(tx, ty).unwrap().frame_x, 66, "no double flip");
    }

    #[test]
    fn w4_d6_the_slime_stream_turns_lights_on_and_the_liquid_kills() {
        // `:29108-29111`: forced ON. `:29100-29107`: a liquid cell deeper
        // than the surface line kills (`Bottom.Y > y*16 + (256-l)/32*2`).
        let mut w = world();
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(SLIME_GUN);
        p.ai[0] = 4.0;
        let tx = (p.pos.x + p.w * 0.5) as i32 / 16;
        let ty = (p.pos.y + p.h * 0.5) as i32 / 16;
        put(&mut w, tx, ty, 4, 66, 0); // an OFF torch
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        assert_eq!(w.tile(tx, ty).unwrap().frame_x, 0, "the OFF torch goes ON");
        // The liquid kill: full water (255) in the centre cell — the
        // surface line sits at ty*16 + 0; the blob's bottom is below it.
        let mut p = proj(SLIME_GUN);
        p.ai[0] = 4.0;
        let i = w.index(tx, ty);
        w.tiles[i] = Tile { liquid: 255, ..Default::default() };
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        assert!(!p.active, "the submerged blob dies");
    }

    #[test]
    fn w4_d6_the_shimmer_stream_converts_biome_torches_and_draws_the_colour_picks() {
        // `:29138-29148`: a biome torch's frameY becomes the owner's
        // biome style × 22. `:29265-29279`: the per-dust Next(6) colour.
        let mut w = World::new("t".into(), 300, 1200);
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(SHIMMER_GUN_STREAM);
        p.ai[0] = 4.0;
        let tx = (p.pos.x + p.w * 0.5) as i32 / 16;
        let ty = (p.pos.y + p.h * 0.5) as i32 / 16;
        put(&mut w, tx, ty, 4, 0, 0); // the plain torch (style 0, in the set)
        let mut player = crate::player::Player::spawn(&w);
        player.y = 100.0; // above the underworld line ((1200-200)*16)
        player.zones.snow = true; // the snow arm → style 9 (`Player.cs:40272`)
        let _ = gun_stream(&mut p, &mut w, &mut [], Some(&mut player), 0, &mut rng);
        assert_eq!(w.tile(tx, ty).unwrap().frame_y, 9 * 22, "the snow torch style");
        // The 1042 body (`Projectile.cs:29238-29303`): 6 dust, each the six
        // NewDust internals + 3 Next(2) alpha rolls + Next(6) colour = 10
        // draws; then the Next(4) gate (the CensusRng's min 0 TAKES) and the
        // seventh dust's internals + Next(6) = 7 more. 60 + 1 + 7 = 68.
        assert_eq!(rng.ranges.len(), 6 * 10 + 1 + 7);
        assert_eq!(rng.ranges[9], (0, 6), "the first colour pick (`:29265`)");
        assert_eq!(rng.ranges[60], (0, 4), "the extra gate (`:29283`)");
        assert_eq!(rng.ranges[67], (0, 6), "the taken gate's colour (`:29299`)");
    }

    /// W4-d6 residual 9 — the ShimmerGun's shimmer-source chain
    /// (`Projectile.cs:29018-29043`): the 1042's contact grants buff 353
    /// (Shimmering) for 100 ticks through `NPC.AddBuff`'s immune guard —
    /// the `ShimmerImmunity` set (`NPCID.cs:10467`, `NPC.cs:17838`)
    /// refuses the listed kinds, but the Kill runs either way (`:29041`
    /// sits OUTSIDE the flag26 gate). The 1042 sets flag25 = false
    /// (`:29021`) — NO player-buff loop. The projectile NEVER writes
    /// `shimmerWet` on an NPC: the only NPC-side writer is the NPC's own
    /// liquid contact (`NPC.cs:93070`, the f47 lane); the gun's chain is
    /// buff 353 → the `shimmering` flag (`NPC.cs:92133-92143`, f47's
    /// set-flags arm) → the transparency ramp → GetShimmered.
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_d6_the_shimmer_stream_buffs_353_through_the_immunity_gate() {
        let mut w = world();
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(SHIMMER_GUN_STREAM);
        p.ai[0] = 4.0;
        // A plain zombie (type 3 — outside the ShimmerImmunity set) and
        // a ForceBubble (384 — inside it) both overlapping the blob.
        let mut zombie = Npc::new(crate::npc::NpcKind::Zombie, p.pos.x, p.pos.y, 1, 0.0);
        zombie.max_hp = 40;
        zombie.hp = 40;
        let mut bubble = Npc::new(crate::npc::NpcKind::ForceBubble, p.pos.x + 2.0, p.pos.y, 1, 0.0);
        bubble.max_hp = 40;
        bubble.hp = 40;
        assert!(!zombie.buffs.buff_immune[353], "type 3 outside the set");
        assert!(bubble.buffs.buff_immune[353], "type 384 in the :10467 set");
        let mut npcs = vec![zombie, bubble];
        let _ = gun_stream(&mut p, &mut w, &mut npcs, None, 0, &mut rng);
        assert!(!p.active, "the contact kills (:29041)");
        assert!(npcs[0].buffs.has_buff(353), "the zombie takes Shimmering");
        let idx = npcs[0].buffs.find_buff_index(353).unwrap();
        assert_eq!(npcs[0].buffs.buff_time[idx], 100, "the :29020 duration");
        assert!(!npcs[1].buffs.has_buff(353), "the immune guard refuses the bubble");
        // The 1042 has NO player-buff loop (flag25 = false, `:29021`):
        // a foreign-owner player overlapping the blob takes nothing.
        let mut w = world();
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(SHIMMER_GUN_STREAM);
        p.ai[0] = 4.0;
        p.owner = 1; // the local player (index 0) is NOT the owner
        let mut player = crate::player::Player::spawn(&w);
        player.x = p.pos.x;
        player.y = p.pos.y;
        let _ = gun_stream(&mut p, &mut w, &mut [], Some(&mut player), 0, &mut rng);
        assert!(player.buffs.find_buff_index(353).is_none(), "no player loop for 1042");
        assert!(p.active, "no NPC contact, no kill");
    }

    // (W4-d6 residual 8: the death-dust census witness that sat here is
    // REPLACED by `projectile_gun_splash.rs`'s real-pool mirrors — the
    // stub it pinned no longer exists.)

    #[test]
    fn w4_d6_the_1x1_collision_probe_kills_on_contact() {
        // `GetCollisionParams` (`:19892-19896`): the 1×1 centre box. The
        // open-air move integrates (UpdatePosition, `:20445`); a wall tile
        // at the box's leading edge stops it via TileCollision, sets `flag`
        // (`:17912-17915`), the fallback runs `position += velocity; Kill()`
        // (`:19869-19873`) — `Kill()` → `velocity = oldVelocity * 0.2f`
        // (`:75480`) — and `UpdatePosition` adds the post-Kill velocity.
        let mut w = world();
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(WATER_GUN);
        p.vel = Vec2::new(2.0, 0.0);
        // Open air: no collision, the box moves +2.
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        assert!(p.active);
        assert_eq!(p.pos.x, 1602.0, "open-air UpdatePosition move");
        // Place the 1×1 box (x 1614..1615, y 808.5..809.5) so the +2 move
        // hits tile (101,50) (px x 1616..1632, y 800..816) at its left edge:
        // TileCollision resolves X to 1.0 (`:2418`), not the raw 2.0.
        p.pos = Vec2::new(1605.5, 800.0);
        put(&mut w, 101, 50, 1, 0, 0);
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        assert!(!p.active, "the 1×1 box hits the wall");
        assert!((p.vel.x - 0.4).abs() < 1e-6, "Kill sets oldVelocity·0.2 = 0.4");
        assert_eq!(p.vel.y, 0.0);
        // position += resolved 1.0 (flag fallback) then += 0.4 (UpdatePosition).
        assert!((p.pos.x - 1606.9).abs() < 1e-4, "resolved 1.0 + post-Kill 0.4");
        assert_eq!(p.pos.y, 800.0);
        // An embedded box (the old test's shape) does NOT collide in the C#
        // TileCollision (`:2388-2456` has no branch for an interior box) —
        // the faithful port leaves it moving.
        let mut w2 = world();
        let mut p2 = proj(WATER_GUN);
        p2.vel = Vec2::new(2.0, 0.0);
        put(&mut w2, 100, 50, 1, 0, 0); // the box centre is inside tile (100,50)
        let _ = gun_stream(&mut p2, &mut w2, &mut [], None, 0, &mut rng);
        assert!(p2.active, "an interior start is not a collision (C# branch chain)");
        assert_eq!(p2.pos.x, 1602.0);
    }

    /// F444 c1939 — the Kill burst is emitted INLINE at the death-time
    /// position (`Projectile.cs:75478-75617`) before the arm's per-tick dust
    /// body and the movement; the pool's post-step hook skips the slot via
    /// `gun_splash_emitted`.
    #[test]
    fn w4_d6_the_kill_burst_emits_at_the_death_position_before_movement() {
        let mut w = world();
        let mut rng = tr_core::UnifiedRandom::new(7);
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        };
        let mut p = proj(WATER_GUN);
        p.ai[0] = 4.0;
        p.vel = Vec2::new(2.0, 0.0);
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, p.pos.x, p.pos.y, 1, 0.0);
        n.max_hp = 40;
        n.hp = 40;
        let mut npcs = vec![n];
        let _ = gun_stream_dust(&mut p, &mut w, &mut npcs, None, 0, &mut rng, &mut dust, &ctx);
        assert!(!p.active, "the contact kill");
        assert!(p.gun_splash_emitted, "the inline burst fired at the Kill site");
        assert!((p.pos.x - 1600.4).abs() < 1e-4, "the 0.2× velocity still integrates");
        let mut found = 0;
        for i in 0..50 {
            let d = dust.slot(i);
            if d.active && d.dust_type == 211 {
                // Center of the DEATH-time box (1600, 800) + (9, 9).
                assert_eq!(d.position, Vec2::new(1609.0, 809.0), "death-time centre, not post-move");
                found += 1;
            }
        }
        assert_eq!(found, 50, "the 50×211 Kill burst");
    }

    /// A04-0084 / `Projectile.cs:19871-19872,75483` — the blocked-move
    /// fallback runs `position += velocity; Kill();`, so `Kill_Inner`'s
    /// 50×211 burst is spawned at the ALREADY-MOVED `position`, not the
    /// pre-move one the Rust local lagged behind.
    #[test]
    fn a04_0084_blocked_move_kill_burst_uses_moved_position() {
        let mut w = world();
        let mut rng = tr_core::UnifiedRandom::new(7);
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        };
        let mut p = proj(WATER_GUN);
        p.vel = Vec2::new(2.0, 0.0);
        p.pos = Vec2::new(1605.5, 800.0);
        put(&mut w, 101, 50, 1, 0, 0);
        let _ = gun_stream_dust(&mut p, &mut w, &mut [], None, 0, &mut rng, &mut dust, &ctx);
        assert!(!p.active, "the blocked move kills (`:19872`)");
        assert!((p.vel.x - 0.4).abs() < 1e-6, "oldVelocity·0.2 (`:75480`)");
        // Resolved move 1.0: position 1605.5 → 1606.5 before Kill; the burst
        // centre is the moved box centre = (1606.5 + 9, 800 + 9).
        let mut found = 0;
        for i in 0..50 {
            let d = dust.slot(i);
            if d.active && d.dust_type == 211 {
                assert_eq!(
                    d.position,
                    Vec2::new(1615.5, 809.0),
                    "post-move centre, not the pre-move 1614.5"
                );
                found += 1;
            }
        }
        assert_eq!(found, 50, "the 50×211 blocked-move Kill burst");
    }

    /// c18205/c18206 — `HandleMovement` parks the objType-4 `SwitchTiles`
    /// requests (`:17803-17806` per sweep step, `:19879-19884` tail) and the
    /// flagged prologue consumes the `Main.rand.Next(3)` cut roll (`:17964`).
    #[test]
    fn w4_d6_movement_parks_switch_tiles_and_draws_the_blocked_cut_roll() {
        // Short open-air move: no sweep (`flag2` false) → one tail switch
        // (post-move box vs old box, 1×1, objType 4), no RNG draw.
        let mut w = world();
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(WATER_GUN);
        p.vel = Vec2::new(2.0, 0.0);
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        assert!(rng.ranges.is_empty(), "an unblocked move draws nothing");
        assert_eq!(p.wants_boulder_switches.len(), 1, "the tail switch");
        assert_eq!(
            p.wants_boulder_switches[0],
            (1602.0 + 8.5, 800.0 + 8.5, 1600.0 + 8.5, 800.0 + 8.5, 1, 1, 4),
            "box = position + Size/2 - 0.5 (`:19882-19883`)"
        );
        // Swept move (len 5 > 3): two 3-px/2-px steps → two per-step
        // switches, no tail one.
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(WATER_GUN);
        p.vel = Vec2::new(5.0, 0.0);
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        assert_eq!(p.wants_boulder_switches.len(), 2, "one per sweep step");
        assert_eq!(
            p.wants_boulder_switches[0],
            (1611.5, 808.5, 1608.5, 808.5, 1, 1, 4),
            "step 1: box 1608.5 → 1611.5 (`:17803-17806`)"
        );
        assert_eq!(
            p.wants_boulder_switches[1],
            (1613.5, 808.5, 1611.5, 808.5, 1, 1, 4),
            "step 2: box 1611.5 → 1613.5"
        );
        // Blocked move: the flagged prologue consumes the Next(3) cut roll
        // before the fallback Kill (`:17964`), even with damage 0.
        let mut w = world();
        let mut rng = CensusRng { ranges: Vec::new() };
        let mut p = proj(WATER_GUN);
        p.vel = Vec2::new(2.0, 0.0);
        p.pos = Vec2::new(1605.5, 800.0);
        put(&mut w, 101, 50, 1, 0, 0);
        let _ = gun_stream(&mut p, &mut w, &mut [], None, 0, &mut rng);
        assert!(!p.active);
        assert_eq!(
            rng.ranges.iter().filter(|r| **r == (0, 3)).count(),
            1,
            "one Next(3) roll on the blocked move"
        );
    }
}