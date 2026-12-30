//! W4-d80 — the DD2 aiStyle-1 one-shot riders whose `AI_001` per-type hooks
//! carry a tracked sound: the Phantom Phoenix shot (706,
//! `Projectile.cs:56722-56826`) and the Sky Dragon's Fury shot (709,
//! `:55642-55671`). Both rest their flight counter (`flag3 = false`,
//! `:56987-56995`), so the generic `ai[0] >= 15` gravity arm never fires —
//! they fly straight at their spawn velocity.
//!
//! The tracked plays ride the `ProjTrackedCue` queue (the `wants_sound`
//! convention): the 706 stores its `DD2_PhantomPhoenixShot` handle into
//! `localAI[0]` and follows it every tick (`HandlePlayFollow`, idx 0); the
//! 709's `DD2_SkyDragonsFuryShot` is a fire-and-forget one-shot (`OneShot`)
//! on the `ai[1] == 0` tick. The 709 spends ZERO `Main.rand` draws; the
//! 706 replays its C# draw census count-only (the play-tick burst
//! `:56736-56746`, the `alpha <= 0` block `:56759-56796` and the alpha-0
//! ring `:56808-56821` — see `step`), while its dust BODIES stay the
//! no-dust-layer skip; the variation/pitch picks ride the two audio-only
//! statics (research/64).
//!
//! Deliberate skips (the slice-B/C precedent, ANALYSIS): the 706's dust
//! bodies (`:56740`/`:56765`/`:56777`/`:56786`/`:56815`; 709 has none) and
//! the `Lighting.AddLight`/`PlotTileLine` (706 `:56824-56825`, 709 `:55660`).
//! The 706's wet kill (`:56724-56728`, `if (wet)`) reads the `Projectile.wet`
//! FIELD the previous Update's wet block wrote after `AI()` (`:16800-16926`,
//! `:16925`/`:16929`) from the pre-`HandleMovement` probe
//! `Collision.WetCollision(position, width, height)` (`:16807`) over the
//! projectile's own 66x66 box (`:7507-7508`; spawn `:10952`). The port
//! mirrors the 1-Update lag through `p.wet_latch` (the p00472 Sharknado
//! bolt precedent): `crate::player::wet_collision` (the `Collision.cs:1572-
//! 1651` port, F376 c1925) probes the pre-move box every tick and the kill
//! reads the previous tick's latch.
//!
//! CODE-ONLY MODE (W4-d80): the witness tests at the bottom are WRITTEN NOT
//! RUN (no compiler invoked); verified by re-reading the cited C# blocks.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::projectile::{ProjTrackedCue, Projectile, PHANTOM_PHOENIX, SKY_DRAGONS_FURY_SHOT};

/// The slice's kind set — the two DD2 aiStyle-1 tracked-shot riders.
pub(crate) const DD2_SHOT_KINDS: [u16; 2] = [PHANTOM_PHOENIX, SKY_DRAGONS_FURY_SHOT];

/// Whether this module owns the kind's aiStyle-1 arm.
pub(crate) fn covers(kind: u16) -> bool {
    DD2_SHOT_KINDS.contains(&kind)
}

/// `AI_001`'s per-type body for the two DD2 tracked shots, in the C#'s own
/// block order. The flight counter rests (`flag3 = false`), the generic
/// gravity arm is unreachable, and the movement is the `HandleMovement`
/// port (`move_only`: sweep/short `TileCollision` + `SlopeCollision`, the
/// default kill arm and the trailing `UpdatePosition`).
/// `rng` is the pass's `UpdateProjectiles` stream: the 706's dust blocks
/// (`:56736-56746`, `:56759-56796`, `:56808-56821`) spend `Main.rand`
/// draws there; the 709 spends none.
pub(crate) fn step(p: &mut Projectile, world: &World, rng: &mut dyn DropRng) {
    // Each arm returns `true` when the C# block `return`s out of `AI_001`
    // (the 706 wet kill `:56726-56727`, the 709 age kill `:55668-55669`).
    // That `return` exits `AI_001()` itself, so it also skips the shared
    // `flag8` +16 Y clamp (`:58718-58734`) of the tail below; `Update` still
    // runs `oldPosition`, `HandleMovement` (`:17025`), the direction write
    // (`:17026-17036`) and `UpdatePosition` (`:20454-20467`) before its
    // `if (!active) return;` (`:17037-17040`), so the dying shot still moves
    // on its kill tick, with the unclamped velocity (A04-0153; c18080, the
    // dead-owner precedent `projectile_ai_light_pets.rs:212-216`).
    let early_return = match p.kind {
        PHANTOM_PHOENIX => phoenix(p, world, rng),
        SKY_DRAGONS_FURY_SHOT => sky_dragons_fury(p),
        _ => unreachable!("the dispatch gates on DD2_SHOT_KINDS"),
    };
    // The shared tail: the +16 Y clamp (`flag8`, `:58718-58734`; `flag4` is
    // false — no slice kind sets it) skipped on the early-return tick, then
    // the kill-on-tile movement.
    if !early_return && p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    move_only(p, world, rng);
}

/// The Phantom Phoenix shot (706, `Projectile.cs:56722-56826`): the wet
/// kill, the `localAI[1] == 0` one-shot play into `localAI[0]` + the
/// per-tick follow, the 40-tick frame machine (`frame = frameCounter / 5`),
/// the alpha fade 55 and the rotation tail (`:58562-58573`). Returns `true`
/// when the wet kill `return`s out of `AI_001` (`:56726-56727`), skipping
/// the shared `flag8` +16 Y clamp (`:58718-58734`, A04-0153).
fn phoenix(p: &mut Projectile, world: &World, rng: &mut dyn DropRng) -> bool {
    // `:56724-56728` — the wet kill: `if (wet) { Kill(); return; }` reads
    // the `Projectile.wet` FIELD, which spawn seeds from
    // `Collision.WetCollision(position, width, height)` (`:10952-10956`) and
    // `Update`'s wet block rewrites AFTER `AI()` (`:16800-16926`,
    // `:16925`/`:16929`) from the pre-`HandleMovement` probe `Collision.
    // WetCollision(position, width, height)` (`:16807` over the projectile's
    // own 66x66 box `:7507-7508`). Mirror the spawn seed + 1-Update lag with
    // the `p00472` `wet_latch` pattern (the 385 Sharknado bolt precedent):
    // the first tick reads the spawn seed `p.wet` (the pool's pending wet
    // seed, A04-0154) + latch this tick's pre-move probe for the next AI;
    // later ticks read last tick's pre-move probe. `crate::player::
    // wet_collision` is the `Collision.cs:1572-1651` port (the 10 ×
    // `height / 2` inset box + the slope branch; the honey/shimmer
    // out-params have no consumer here).
    let first_tick = p.local_ai[1] == 0.0;
    let wet = p.wet_latch || (first_tick && p.wet);
    p.wet_latch = crate::player::wet_collision(world, p.pos.x, p.pos.y, p.w, p.h);
    if wet {
        p.active = false;
        p.time_left = 0;
        return true;
    }
    // `:56729-56758` — the one-shot play (`DD2_PhantomPhoenixShot`) into
    // `localAI[0]` on the `localAI[1] == 0` tick, then the per-tick follow
    // (null → Invalid, else Position = Center). The play tick's 15-dust
    // burst (`:56736-56746`) spends `Main.rand`: each of the 15 iterations
    // rolls `Next(4)` (`:56738`) and, when != 0, `Utils.SelectRandom<int>(
    // Main.rand, 6, 31, 31)` (`Next(3)`, `Utils.cs:2620-2623`, index 0 ->
    // type 6, else 31) + the `Dust.NewDustDirect(Center - Size / 4f,
    // width / 2, height / 2, type)` internals (`Dust.cs:160-226`: the
    // 33x33 box = 6 draws, +1 `Next(-10, 6)` for type 6). Count-only: the
    // dust bodies are the no-dust-layer skip (c18084/c18085).
    let play = p.local_ai[1] == 0.0;
    if play {
        p.local_ai[1] += 1.0;
        for _ in 0..15 {
            if rng.next_range(0, 4) != 0 {
                let dust_type = if rng.next_range(0, 3) == 0 { 6 } else { 31 };
                crate::projectile_ai_201_210::new_dust_direct_draws(rng, dust_type, 33, 33);
            }
        }
    }
    p.wants_tracked = Some(ProjTrackedCue::HandlePlayFollow {
        style: "DD2_PhantomPhoenixShot",
        idx: 0,
        play,
    });
    // `:56759-56797` — the `alpha <= 0` dust block: 2 iterations of
    // `Next(4)` (`:56763`) -> (on != 0) the SelectRandom `Next(3)` +
    // `NewDustDirect(33x33)` internals, then the num125 loop's TWO
    // unconditional `Dust.NewDustDirect(Center - Size / 4f, width / 2,
    // height / 2, 6)` (`:56777`/`:56786`, 7 draws each). Draws only; the
    // bodies stay skipped.
    if p.alpha <= 0 {
        for _ in 0..2 {
            if rng.next_range(0, 4) != 0 {
                let dust_type = if rng.next_range(0, 3) == 0 { 6 } else { 31 };
                crate::projectile_ai_201_210::new_dust_direct_draws(rng, dust_type, 33, 33);
            }
        }
        crate::projectile_ai_201_210::new_dust_direct_draws(rng, 6, 33, 33);
        crate::projectile_ai_201_210::new_dust_direct_draws(rng, 6, 33, 33);
    }
    // `:56798-56802` — the 40-tick frame machine: `frameCounter++`, wrap at
    // 40, `frame = frameCounter / 5` (the 8-row sheet, `Main.cs:8456`).
    p.frame_counter += 1;
    if p.frame_counter >= 40 {
        p.frame_counter = 0;
    }
    p.frame = p.frame_counter / 5;
    // `:56803-56823` — the alpha fade 55 (clamped at 0); when the fade
    // crosses below 0 the 16-dust ring runs `Dust.NewDust(Center, 0, 0, 6)`
    // 16 times (`:56810-56821`; the box clamps to 5x5: 6 draws + the
    // type-6 `Next(-10, 6)` = 7 each; bodies skipped, draws kept).
    if p.alpha > 0 {
        p.alpha -= 55;
        if p.alpha < 0 {
            p.alpha = 0;
            for _ in 0..16 {
                crate::projectile_ai_201_210::new_dust_direct_draws(rng, 6, 0, 0);
            }
        }
    }
    // `:56824-56825` — the light cast + `PlotTileLine` (skipped).
    // `:58562-58573` — the rotation tail: `spriteDirection = direction`,
    // the velocity angle (the `direction < 0` flip). Reads `base.direction`
    // (owned by the pool's post-movement `AutomaticallyChangesDirection`),
    // not the velocity sign (D4-#9).
    let dir = p.direction;
    p.sprite_direction = dir;
    p.rot = if dir < 0 {
        ((0.0 - p.vel.y) as f64).atan2((0.0 - p.vel.x) as f64) as f32
    } else {
        (p.vel.y as f64).atan2(p.vel.x as f64) as f32
    };
    false
}

/// The Sky Dragon's Fury shot (709, `Projectile.cs:55642-55671`): the alpha
/// fade 30, the 3-tick frame machine (wrap 3), the `ai[1] == 0` one-shot
/// (`DD2_SkyDragonsFuryShot`), the `ai[1]++` age and the >= 30 kill, then
/// the rotation tail (`:58607-58614`). Draws nothing. Returns `true` when
/// the age kill `return`s out of `AI_001` (`:55668-55669`), skipping the
/// shared `flag8` +16 Y clamp (`:58718-58734`, A04-0153).
fn sky_dragons_fury(p: &mut Projectile) -> bool {
    // `:55644-55648` — the alpha fade 30, clamped at 0.
    p.alpha -= 30;
    if p.alpha < 0 {
        p.alpha = 0;
    }
    // `:55649` — `spriteDirection = direction` (D4-#9: the pool keeps
    // `direction` live via `AutomaticallyChangesDirection`).
    p.sprite_direction = p.direction;
    // `:55650-55659` — the 3-tick frame machine: `frameCounter++`, at >= 3
    // `frame++` + reset, wrap `frame >= 3` to 0 (the 3-row sheet,
    // `Main.cs:8554`).
    p.frame_counter += 1;
    if p.frame_counter >= 3 {
        p.frame += 1;
        p.frame_counter = 0;
        if p.frame >= 3 {
            p.frame = 0;
        }
    }
    // `:55660` — the light cast (skipped).
    // `:55661-55664` — the one-shot (`DD2_SkyDragonsFuryShot`) on the
    // `ai[1] == 0` tick, the handle discarded. W4-d80.
    if p.ai[1] == 0.0 {
        p.wants_tracked = Some(ProjTrackedCue::OneShot("DD2_SkyDragonsFuryShot"));
    }
    // `:55665-55670` — the age counter + the >= 30 kill.
    p.ai[1] += 1.0;
    if p.ai[1] >= 30.0 {
        p.active = false;
        p.time_left = 0;
        return true;
    }
    // `:58607-58614` — the rotation tail: the velocity angle, + π when
    // `direction == -1` (D4-#9: the pool's live `direction`, not the
    // velocity sign).
    p.rot = (p.vel.y as f64).atan2(p.vel.x as f64) as f32;
    if p.direction == -1 {
        p.rot += std::f32::consts::PI;
    }
    false
}

/// The tile-collide movement — the `HandleMovement` port for the two
/// aiStyle-1 shots (`Projectile.cs:17602-17915` dry `TileCollision` sweep /
/// short arm + `SlopeCollision`, the `:17626-17713` wet arm, then the default
/// arm `:19869-19873` `position += velocity; Kill();` and the trailing
/// `UpdatePosition` `:19878`/`:20460-20467`). Both kinds keep
/// `tileCollide = true` and `correctSlopeCollision = false`; 706 narrows to
/// the 10×10 collision box (`:19967-19971`), 709 (7×7) keeps its row box.
fn move_only(p: &mut Projectile, world: &World, rng: &mut dyn DropRng) {
    if !p.tile_collide {
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        return;
    }
    // `:19887-19971` — `GetCollisionParams`: 706 narrows to 10x10 (the
    // 66x66 sprite box would die on almost any nearby wall). `resizeAnchor`
    // is (0.5, 0.5) (`:19889`), so the probe top-left is `pos + ((w - cw) *
    // 0.5, (h - ch) * 0.5)` (`:17602-17603`) — 28 px for 706's 66x66 -> 10x10.
    let (cw, ch) = if p.kind == 706 { (10.0, 10.0) } else { (p.w, p.h) };
    let off_x = (p.w - cw) * 0.5;
    let off_y = (p.h - ch) * 0.5;
    let last = p.vel;
    let mut position = p.pos;
    let mut vector = Vec2::new(position.x + off_x, position.y + off_y);
    let mut velocity = p.vel;
    let mut flag = false;
    // C0410 — `:17626-17713`: C# chooses the wet arm from the fresh post-AI
    // `wet` the wet block (`:16807`/`:16925-16934`) writes BEFORE
    // `HandleMovement` (`:17025`). The pool's `wet_block` runs after the
    // fused AI arm, so `p.wet` is the previous tick's probe — consult the
    // fresh probe instead (same gates as `wet_block`, `fresh_wet_factor`).
    if let Some(f) = crate::projectile_wet::fresh_wet_factor(p, world) {
        let before = velocity;
        // `:17628-17668` — full-velocity `TileCollision` on the probe box,
        // then `wetVelocity = velocity * f` with the changed-axis restore.
        let tc = crate::collision::tile_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            cw,
            ch,
            true,
            true,
        );
        velocity = Vec2::new(tc.vel[0], tc.vel[1]);
        let mut wet_velocity = velocity * f;
        if velocity.x != before.x {
            wet_velocity.x = velocity.x;
        }
        if velocity.y != before.y {
            wet_velocity.y = velocity.y;
        }
        // `:17670-17712` — the wet slope post-pass (`!correctSlopeCollision`,
        // both slice kinds). Re-positions the probe box and rewrites the
        // post-collision velocity; the slope snap sets `flag`.
        if !crate::projectile_wet::correct_slope_collision(p.kind) {
            let sc = crate::collision::slope_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                cw,
                ch,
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
        }
        // `:17912-17915`.
        if velocity != last {
            flag = true;
        }
        p.vel = velocity;
        if flag {
            // `:17964` — blocked-move cut roll.
            let _ = rng.next_range(0, 3);
            // `:19869-19873` — `position += velocity; Kill();`.
            position += velocity;
            p.pos = position;
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            // `:20460-20462` — `if (wet) position += wetVelocity;`.
            p.pos += wet_velocity;
        } else {
            p.pos = position;
            // `:20460-20462` — wet integrate is `wetVelocity`, not `velocity`.
            p.pos += wet_velocity;
        }
        return;
    }
    // `:17716-17724` — `num2 = Clamp(Min(colWidth, colHeight), 3, 16)`.
    let num2 = cw.min(ch).clamp(3.0, 16.0);
    if velocity.length() > num2 {
        // `:17725-17861` — the hoik sub-step sweep (<= num2 px steps), each
        // step followed by `SlopeCollision` (`:17759-17801`), then the
        // accumulated velocity with the epsilon snap (`:17810-17818`) and
        // the final `SlopeCollision` (`:17819-17861`).
        let probe = crate::collision::tile_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            cw,
            ch,
            true,
            true,
        );
        let len = velocity.length();
        let mut dir = velocity / len;
        if probe.vel[1] == 0.0 {
            dir.y = 0.0;
        }
        let mut num3 = len;
        let mut zero = Vec2::ZERO;
        let mut steps = 0;
        while num3 > 0.0 {
            steps += 1;
            if steps > 300 {
                break;
            }
            let num6 = num3.min(num2);
            num3 -= num6;
            let step = dir * num6;
            let tc = crate::collision::tile_collision(
                world,
                [vector.x, vector.y],
                [step.x, step.y],
                cw,
                ch,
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
                cw,
                ch,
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
            zero += velocity;
        }
        velocity = zero;
        if (velocity.x - last.x).abs() < 0.0001 {
            velocity.x = last.x;
        }
        if (velocity.y - last.y).abs() < 0.0001 {
            velocity.y = last.y;
        }
        let sc = crate::collision::slope_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            cw,
            ch,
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
        // `:17862-17908` — the short-velocity arm: `TileCollision` then the
        // `SlopeCollision` pass on the probe box.
        let tc = crate::collision::tile_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            cw,
            ch,
            true,
            true,
        );
        velocity = Vec2::new(tc.vel[0], tc.vel[1]);
        let sc = crate::collision::slope_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            cw,
            ch,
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
    p.vel = velocity;
    if flag {
        // `:17964` — the blocked-move cut roll (`Main.rand.Next(3)` is the
        // leftmost `&&` operand, consumed on every blocked move).
        let _ = rng.next_range(0, 3);
        // `:19869-19873` — the default aiStyle-1 arm `position += velocity;
        // Kill();` with the clipped residual (Kill does not zero velocity),
        // then the trailing `UpdatePosition` (`:19878`/`:20460-20467`) adds
        // the residual once more (dry: `velocity`, wet: `wetVelocity`).
        position += velocity;
        p.pos = position;
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        // `:20464-20466` — dry `UpdatePosition`: `position += velocity`.
        p.pos += velocity;
    } else {
        p.pos = position;
        // `:20464-20466` — dry `UpdatePosition`: `position += velocity`.
        p.pos += velocity;
    }
}

// ---------------------------------------------------------------------------
// Witness tests — WRITTEN NOT RUN (code-only mode, W4-d80). Verified by
// re-reading the cited C# blocks and hand arithmetic.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;
    use glam::Vec2;
    use tr_core::tile::Tile;

    fn world() -> World {
        World::new("t".into(), 200, 200)
    }

    fn proj(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("the rowed kind");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(100.0 * 16.0, 50.0 * 16.0);
        p.vel = Vec2::new(8.0, 0.0);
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

    /// The rows carry the census slices (`Projectile.cs:7505-7517` /
    /// `:7552-7564`). F617 c1927: the 709 `melee = true` (`:7558`) is live
    /// through `MONK_STAFF_T3_ALT_SHOT` (== 709) in `projectile/data.rs`'s
    /// melee `matches!`, so the witness pins it; the stale 1.4.6.2 line
    /// numbers of both rows are re-anchored here.
    #[test]
    fn w4_d80_the_dd2_shot_rows() {
        let d = proj_data(PHANTOM_PHOENIX).unwrap();
        assert_eq!(d.ai_style, 1, "`:7509`");
        assert_eq!((d.w, d.h), (66.0, 66.0), "`:7507-7508`");
        assert_eq!(d.time_left, 120, "`:7512`");
        assert_eq!(d.penetrate, -1, "`:7515`");
        assert!(d.uses_local_immunity, "`:7514`");
        assert_eq!(d.local_hit_cooldown, 10, "`:7516`");
        assert!(d.ranged, "`:7513`");
        let d = proj_data(SKY_DRAGONS_FURY_SHOT).unwrap();
        assert_eq!(d.ai_style, 1, "`:7556`");
        assert_eq!((d.w, d.h), (7.0, 7.0), "`:7554-7555` + post-scale `:10727-10728`");
        assert_eq!(d.extra_updates, 1, "`:7561`");
        assert!(d.melee, "`:7558`");
        assert!(d.ignore_water, "`:7560`");
        assert!((d.scale - 0.6).abs() < 1e-6, "`:7563`");
    }

    /// The 706 one-shot latch: the first tick queues the play
    /// (`localAI[1] == 0`), the follow every tick; `localAI[1]` latches to 1.
    #[test]
    fn w4_d80_the_phoenix_plays_once_then_follows() {
        let w = world();
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut p = proj(PHANTOM_PHOENIX);
        step(&mut p, &w, &mut rng);
        assert_eq!(p.local_ai[1], 1.0, "the latch (`:56735`)");
        assert_eq!(
            p.wants_tracked,
            Some(ProjTrackedCue::HandlePlayFollow { style: "DD2_PhantomPhoenixShot", idx: 0, play: true }),
            "the play tick"
        );
        // The second tick: no play, the follow alone.
        p.wants_tracked = None;
        step(&mut p, &w, &mut rng);
        assert_eq!(
            p.wants_tracked,
            Some(ProjTrackedCue::HandlePlayFollow { style: "DD2_PhantomPhoenixShot", idx: 0, play: false }),
            "the follow tick"
        );
    }

    /// The 706 wet kill (`:56724-56728`): `if (wet)` reads the
    /// `Projectile.wet` FIELD the previous Update's wet block wrote
    /// (`:16807`/`:16925`/`:16929`) from `Collision.WetCollision(position,
    /// width, height)` on the 66x66 box (`:7507-7508`). The port mirrors the
    /// 1-Update lag through `wet_latch` (the p00472 sharknado precedent):
    /// tick 1 only latches the pre-move probe, tick 2 kills. The inset
    /// 10 × 33 probe overlap latches; a liquid cell inside the sprite box
    /// but outside the probe does not.
    #[test]
    fn w4_d80_the_phoenix_dies_wet() {
        let mut w = world();
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut p = proj(PHANTOM_PHOENIX);
        let tx = (p.pos.x + p.w * 0.5) as i32 / 16;
        let ty = (p.pos.y + p.h * 0.5) as i32 / 16;
        let i = w.index(tx, ty);
        w.tiles[i] = Tile { liquid: 100, ..Default::default() };
        step(&mut p, &w, &mut rng);
        assert!(p.active, "tick 1 reads the spawn wet=false (`:10952` convention)");
        assert!(p.wet_latch, "the pre-move box probe latches (centre cell)");
        step(&mut p, &w, &mut rng);
        assert!(!p.active, "tick 2 reads the latched wet and kills (`:56724-56727`)");
        assert_eq!(p.time_left, 0, "Kill zeroes timeLeft");
        // Off-centre cell inside the inset probe. For pos (1600, 800) the
        // probe is x 1628..1638, y 817..850; cell (101, 51) spans
        // x 1616..1632, y 816..832 — it overlaps the probe, not (102, 52).
        let mut w2 = world();
        let mut rng2 = tr_core::UnifiedRandom::new(0);
        let mut q = proj(PHANTOM_PHOENIX);
        let i = w2.index(101, 51);
        w2.tiles[i] = Tile { liquid: 255, ..Default::default() };
        step(&mut q, &w2, &mut rng2);
        assert!(q.active, "tick 1 only latches");
        assert!(q.wet_latch, "the box probe catches an off-centre cell");
        step(&mut q, &w2, &mut rng2);
        assert!(!q.active, "tick 2 kills on the latched probe");
        // A liquid cell inside the 66x66 sprite box but outside the inset
        // probe — cell (100, 50) spans x 1600..1616, y 800..816 — is dry.
        let mut w3 = world();
        let mut rng3 = tr_core::UnifiedRandom::new(0);
        let mut r = proj(PHANTOM_PHOENIX);
        let i = w3.index(100, 50);
        w3.tiles[i] = Tile { liquid: 255, ..Default::default() };
        step(&mut r, &w3, &mut rng3);
        assert!(!r.wet_latch, "outside the 10 x 33 inset probe");
        step(&mut r, &w3, &mut rng3);
        assert!(r.active, "outside the 10 x 33 inset probe");
    }

    /// The 706 frame machine (`:56798-56802`): `frame = frameCounter / 5`,
    /// the 40-tick wrap; the alpha fade 55 (`:56803-56808`).
    #[test]
    fn w4_d80_the_phoenix_frame_and_alpha() {
        let w = world();
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut p = proj(PHANTOM_PHOENIX);
        p.alpha = 255;
        for _ in 0..5 {
            step(&mut p, &w, &mut rng);
        }
        assert_eq!(p.frame_counter, 5);
        assert_eq!(p.frame, 1, "5 / 5 = 1");
        assert_eq!(p.alpha, 0, "255 - 5*55 = -20 → 0");
        // The 40-tick wrap.
        let mut q = proj(PHANTOM_PHOENIX);
        q.frame_counter = 39;
        step(&mut q, &w, &mut rng);
        assert_eq!(q.frame_counter, 0, "the 40 wrap");
        assert_eq!(q.frame, 0);
    }

    /// The 709 one-shot (`:55661-55664`): the `ai[1] == 0` tick queues the
    /// fire-and-forget play; the age counter kills at >= 30 (`:55666`).
    /// The kill returns only out of `AI()`, so the shot still moves on its
    /// death tick (`:17025`/`:20454-20467`; c18080).
    #[test]
    fn w4_d80_the_sky_dragons_fury_plays_once_and_ages() {
        let w = world();
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut p = proj(SKY_DRAGONS_FURY_SHOT);
        step(&mut p, &w, &mut rng);
        assert_eq!(
            p.wants_tracked,
            Some(ProjTrackedCue::OneShot("DD2_SkyDragonsFuryShot")),
            "the ai[1]==0 play"
        );
        assert_eq!(p.ai[1], 1.0);
        // The second tick: no play (ai[1] != 0).
        p.wants_tracked = None;
        step(&mut p, &w, &mut rng);
        assert_eq!(p.wants_tracked, None, "no re-play");
        assert_eq!(p.ai[1], 2.0);
        // The age kill at 30.
        let mut q = proj(SKY_DRAGONS_FURY_SHOT);
        q.ai[1] = 29.0;
        let before = q.pos;
        step(&mut q, &w, &mut rng);
        assert!(!q.active, "the >= 30 kill (`:55666-55670`)");
        assert_eq!(q.pos, before + q.vel, "the death tick still integrates");
    }

    /// The 709 frame machine (`:55650-55659`): the 3-tick stride, wrap 3;
    /// the alpha fade 30 (`:55644-55648`).
    #[test]
    fn w4_d80_the_sky_dragons_fury_frame_and_alpha() {
        let w = world();
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut p = proj(SKY_DRAGONS_FURY_SHOT);
        p.alpha = 255;
        for _ in 0..3 {
            step(&mut p, &w, &mut rng);
        }
        assert_eq!(p.frame, 1, "3 ticks → frame 1");
        assert_eq!(p.frame_counter, 0);
        assert_eq!(p.alpha, 165, "255 - 3*30");
        // The frame wrap at 3.
        let mut q = proj(SKY_DRAGONS_FURY_SHOT);
        q.frame = 2;
        q.frame_counter = 2;
        step(&mut q, &w, &mut rng);
        assert_eq!(q.frame, 0, "the wrap 3 → 0");
    }

    /// A scripted stream: records every `(min, max)` roll and hands out the
    /// scripted values front-to-back (0 once exhausted).
    struct TraceRng {
        ranges: Vec<(i32, i32)>,
        script: std::collections::VecDeque<i32>,
    }

    impl TraceRng {
        fn new(script: impl IntoIterator<Item = i32>) -> Self {
            TraceRng { ranges: Vec::new(), script: script.into_iter().collect() }
        }
    }

    impl tr_core::loot::DropRng for TraceRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            self.script.pop_front().unwrap_or(0)
        }
        fn next_float(&mut self) -> f32 {
            panic!("the dd2 shots draw no floats");
        }
    }

    /// The RNG census (C# 1.4.6.2): the 709 draws nothing; the 706 replays
    /// the `Main.rand` draws of its play-tick burst (`:56736-56746`), its
    /// `alpha <= 0` block (`:56759-56796`) and the alpha->0 ring
    /// (`:56808-56821`) count-only (the dust bodies stay skipped).
    #[test]
    fn w4_d80_the_phoenix_draws_the_csharp_census() {
        let w = world();
        // 709: draw-free.
        let mut q = proj(SKY_DRAGONS_FURY_SHOT);
        let mut r709 = TraceRng::new([]);
        step(&mut q, &w, &mut r709);
        assert!(r709.ranges.is_empty(), "709 spends no Main.rand draws");

        // 706 play tick, every Next(4) gate dry (`!= 0`): 15 gate rolls.
        let mut p = proj(PHANTOM_PHOENIX);
        let mut r = TraceRng::new([]);
        step(&mut p, &w, &mut r);
        assert_eq!(r.ranges, vec![(0, 4); 15], "15 Next(4) gates `:56738`");

        // 706 play tick, every gate hits and SelectRandom picks index 1
        // (type 31: the 33x33 NewDustDirect internals are 6 draws). `TraceRng`
        // pops one scripted value per DRAW (including the 6 internals), so a
        // successful iteration consumes 1 + 1 + 6 scripted values.
        let script = vec![1i32; 15 * 8];
        let mut p31 = proj(PHANTOM_PHOENIX);
        let mut r31 = TraceRng::new(script);
        step(&mut p31, &w, &mut r31);
        let mut expect = Vec::new();
        for _ in 0..15 {
            expect.push((0, 4));
            expect.push((0, 3));
            expect.extend_from_slice(&[
                (0, 29), (0, 29), (-20, 21), (-20, 21), (0, 3), (-20, 21),
            ]);
        }
        assert_eq!(r31.ranges, expect, "15x [Next(4) + Next(3) + NewDustDirect(33x33, 31)] = 120");

        // SelectRandom index 0 (type 6) adds the `Next(-10, 6)` reroll
        // (`Dust.cs:221-226`): one gate + 7 internals.
        let mut p6 = proj(PHANTOM_PHOENIX);
        let mut r6 = TraceRng::new([1, 0]);
        step(&mut p6, &w, &mut r6);
        assert_eq!(r6.ranges[0], (0, 4));
        assert_eq!(r6.ranges[1], (0, 3));
        assert_eq!(r6.ranges.len(), 15 + 1 + 7, "15 gates + one SelectRandom + type-6 internals");

        // `alpha <= 0` block: 2 Next(4) gates (dry here) + 2 unconditional
        // type-6 NewDustDirect(33x33) = 2 + 2*7 draws (no play tick: the
        // latch is already 1; alpha 0 skips the fade ring).
        let mut pa = proj(PHANTOM_PHOENIX);
        pa.alpha = 0;
        pa.local_ai[1] = 1.0;
        let mut ra = TraceRng::new([]);
        step(&mut pa, &w, &mut ra);
        let mut expect_a = vec![(0, 4), (0, 4)];
        for _ in 0..2 {
            expect_a.extend_from_slice(&[
                (0, 29), (0, 29), (-20, 21), (-20, 21), (0, 3), (-20, 21), (-10, 6),
            ]);
        }
        assert_eq!(ra.ranges, expect_a, "2 gates + 2 NewDustDirect(33x33, 6) = 16 draws");

        // Alpha crossing below 0: 16x Dust.NewDust(Center, 0, 0, 6) — the
        // 5x5 clamped box spends Next(1) twice + 4 internals + type 6 = 7.
        let mut pb = proj(PHANTOM_PHOENIX);
        pb.alpha = 30;
        pb.local_ai[1] = 1.0;
        let mut rb = TraceRng::new([]);
        step(&mut pb, &w, &mut rb);
        let mut expect_b = Vec::new();
        for _ in 0..16 {
            expect_b.extend_from_slice(&[
                (0, 1), (0, 1), (-20, 21), (-20, 21), (0, 3), (-20, 21), (-10, 6),
            ]);
        }
        assert_eq!(rb.ranges, expect_b, "16 x 7 = 112 draws on the alpha->0 ring");
    }

    /// c18089/c18090/c18091 — a 706 tile hit clips to the wall residual
    /// (`Projectile.cs:17865` `Collision.TileCollision`), then the
    /// `HandleMovement` default arm (`:19871-19872` `position += velocity;
    /// Kill();`) and the trailing `UpdatePosition` (`:19878`/`:20466`) each
    /// add that residual before the slot ends dead.
    #[test]
    fn c18089_the_706_tile_hit_advances_by_the_clipped_residual_twice() {
        let mut w = world();
        // 706 probes the centred 10x10 box (`:19967-19971`): at pos
        // (1590, 800) the box is x 1618..1628, y 828..838. The wall at col
        // 102 (x 1632..1648), rows 51..52 (y 816..848) cuts the 8 px +X
        // step at x = 1632 — a 4 px residual. The box must START fully left
        // of the wall: `Collision.TileCollision` clips only through
        // `vector3.X + Width <= rx` (`Collision.cs:2406/2418`), so the
        // default pos.x 1600 (box 1628..1638) already straddles x 1632.
        for ty in [51i32, 52] {
            let i = w.index(102, ty);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut p = proj(PHANTOM_PHOENIX);
        p.pos.x = 100.0 * 16.0 - 10.0;
        let before = p.pos.x;
        step(&mut p, &w, &mut rng);
        assert!(!p.active, "the blocked default arm kills (`:19872`)");
        assert_eq!(p.time_left, 0, "Kill zeroes timeLeft");
        assert_eq!(p.kill_time_left, 120, "Kill latches the pre-kill timeLeft");
        assert!(
            p.vel.x > 0.0 && p.vel.x < 8.0,
            "velocity is the clipped residual, not the pre-hit 8 px: {}",
            p.vel.x
        );
        let clipped = p.vel.x;
        assert!(
            ((p.pos.x - before) - 2.0 * clipped).abs() < 1e-3,
            "pos advances by the clipped residual twice (`:19871` + `:20466`): moved {} vs 2 x {}",
            p.pos.x - before,
            clipped
        );
    }

    /// A04-0153 / `Projectile.cs:55666-55670`, `:56724-56728`, `:58718-58734`:
    /// the 709 age kill and the 706 wet kill `return` out of `AI_001` BEFORE
    /// the shared `flag8` +16 Y clamp, while `Update` still runs
    /// `HandleMovement` (`:17025`) on the dying tick — so the death tick
    /// integrates the unclamped velocity (|vy| > 16 stays), and only a live
    /// tick clamps to 16.
    #[test]
    fn a04_0153_kill_tick_skips_the_y_clamp() {
        let w = world();
        let mut rng = tr_core::UnifiedRandom::new(0);
        // 709: a live tick clamps 20 -> 16 (`:58730-58733`).
        let mut live = proj(SKY_DRAGONS_FURY_SHOT);
        live.vel = Vec2::new(0.0, 20.0);
        step(&mut live, &w, &mut rng);
        assert!(live.active, "tick 1 does not kill");
        assert_eq!(live.vel.y, 16.0, "the live tick runs the flag8 clamp");
        // 709: the age kill tick skips the clamp.
        let mut q = proj(SKY_DRAGONS_FURY_SHOT);
        q.vel = Vec2::new(0.0, 20.0);
        q.ai[1] = 29.0;
        let before = q.pos;
        step(&mut q, &w, &mut rng);
        assert!(!q.active, "the >= 30 kill (`:55666-55670`)");
        assert_eq!(q.vel.y, 20.0, "the early return skips `:58730-58733`");
        assert_eq!(
            q.pos,
            before + Vec2::new(0.0, 20.0),
            "the death tick still moves with the unclamped velocity (`:17025`)"
        );
        // 706: the wet kill tick skips the clamp.
        let mut r = proj(PHANTOM_PHOENIX);
        r.vel = Vec2::new(0.0, 20.0);
        r.wet_latch = true;
        let before_r = r.pos;
        step(&mut r, &w, &mut rng);
        assert!(!r.active, "the wet kill (`:56724-56727`)");
        assert_eq!(r.vel.y, 20.0, "the early return skips `:58730-58733`");
        assert_eq!(
            r.pos,
            before_r + Vec2::new(0.0, 20.0),
            "the death tick still moves with the unclamped velocity (`:17025`)"
        );
    }

    /// A04-0154 / `Projectile.cs:10952-10956`, `:56724-56727`: the 706 wet
    /// kill reads the spawn-time `Collision.WetCollision` seed (the pool's
    /// `pending_wet_seeds` probe lands in `p.wet` before the slot's first AI
    /// tick), so a shot spawned already inside liquid dies on tick 1 — no
    /// one-tick delay, no play-tick burst. A dry spawn (`p.wet == false`)
    /// keeps the first-tick latch and dies on tick 2.
    #[test]
    fn a04_0154_phoenix_spawn_wet_dies_on_first_tick() {
        let w = world();
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut p = proj(PHANTOM_PHOENIX);
        p.wet = true; // the spawn wet seed (`:10952`)
        let before = p.pos;
        step(&mut p, &w, &mut rng);
        assert!(!p.active, "tick 1 reads the spawn wet and kills (`:56724-56727`)");
        assert_eq!(p.time_left, 0, "Kill zeroes timeLeft");
        assert_eq!(p.local_ai[1], 0.0, "the play arm never ran (early return)");
        // `wet` stays true in the slot (Update still calls HandleMovement
        // `:17025`), but the C# wet block runs BEFORE HandleMovement on this
        // tick (`:16807`/`:16927-16934`): the dry world probe clears the wet
        // flag, so the dry arm integrates the full `velocity` (`:20464-20466`).
        assert_eq!(
            p.pos,
            before + p.vel,
            "fresh dry probe clears wet before HandleMovement; dry integrate adds velocity"
        );
        assert_eq!(p.vel, Vec2::new(8.0, 0.0), "the wet arm keeps the full velocity");
        // A later tick does not re-read the stale spawn flag: the latch owns
        // the wet state after tick 1.
        let mut q = proj(PHANTOM_PHOENIX);
        q.wet = true;
        q.local_ai[1] = 1.0; // past the play tick
        step(&mut q, &w, &mut rng);
        assert!(q.active, "not the first tick: only the pre-move latch is read");
        assert!(!q.wet_latch, "dry world probe latches false");
    }

    /// C0410 — `Projectile.cs:17626-17713` + `:16807`/`:16925-16934`:
    /// `HandleMovement` picks the wet arm from the fresh post-AI probe, not
    /// the previous tick's `p.wet`. Entry tick (`p.wet == false`, fresh probe
    /// wet): wet drag ×0.5 integrates `wetVelocity` = 4, p.vel stays 8.
    /// Stale `p.wet == true` with a dry probe: the dry arm integrates the
    /// full velocity (`:20464-20466`), no `wet_velocity_mut` re-run.
    /// While wet with a wall: one `TileCollision` clip (4 px residual), the
    /// blocked-axis drag restore keeps `wetVelocity.x = 4`, so the death tick
    /// advances 4 + 4 = 8 px (not the double-pass 4 + 2).
    #[test]
    fn a5_c0410_phoenix_uses_fresh_wet_probe_in_handle_movement() {
        // Entry tick: water covers the 66x66 box (tiles 100..104, 50..54),
        // p.wet is false (pool wet_block runs after the AI arm).
        let mut w = world();
        for tx in 100..=104 {
            for ty in 50..=54 {
                let i = w.index(tx, ty);
                w.tiles[i] = Tile { liquid: 255, ..Default::default() };
            }
        }
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut p = proj(PHANTOM_PHOENIX);
        p.wet = false;
        let before = p.pos;
        step(&mut p, &w, &mut rng);
        assert_eq!(
            p.pos,
            before + Vec2::new(4.0, 0.0),
            "entry tick wet arm integrates wetVelocity = 8 * 0.5 (`:17660`)"
        );
        assert_eq!(p.vel, Vec2::new(8.0, 0.0), "wet arm keeps the full velocity");
        assert!(p.wet_latch, "the pre-move probe latched wet");

        // Stale p.wet == true, fresh probe dry: dry UpdatePosition integrates
        // velocity (8), not a second wet_drag (4).
        let dry = world();
        let mut stale = proj(PHANTOM_PHOENIX);
        stale.wet = true; // stale field, fresh probe dry
        stale.wet_latch = false;
        stale.local_ai[1] = 1.0; // past the wet-kill read
        let before_s = stale.pos;
        step(&mut stale, &dry, &mut rng);
        assert_eq!(
            stale.pos,
            before_s + stale.vel,
            "fresh dry probe: dry arm integrates velocity (`:20464-20466`)"
        );

        // While wet with the c18089 wall: box x 1618..1628, wall at x 1632
        // clips the 8 px step to a 4 px residual. The wet arm's changed-axis
        // restore keeps wetVelocity.x = 4, so the blocked death tick advances
        // 4 (position += velocity) + 4 (wetVelocity) = 8 (old double pass:
        // 4 + 2). p.wet is stale false here: the fresh probe must select wet.
        let mut ww = world();
        for tx in 100..=104 {
            for ty in 50..=54 {
                let i = ww.index(tx, ty);
                ww.tiles[i] = Tile { liquid: 255, ..Default::default() };
            }
        }
        for ty in [51i32, 52] {
            let i = ww.index(102, ty);
            ww.tiles[i] = Tile { kind: 1, ..Default::default() };
            ww.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut walled = proj(PHANTOM_PHOENIX);
        walled.pos.x = 100.0 * 16.0 - 10.0;
        let before_w = walled.pos;
        step(&mut walled, &ww, &mut rng);
        assert!(!walled.active, "the blocked default arm kills (`:19872`)");
        assert!(
            (walled.vel.x - 4.0).abs() < 1e-3,
            "one TileCollision clip to the 4 px residual: {}",
            walled.vel.x
        );
        assert!(
            ((walled.pos.x - before_w.x) - 8.0).abs() < 1e-3,
            "blocked wet death tick: 4 residual + 4 wetVelocity (not 4 + 2): moved {}",
            walled.pos.x - before_w.x
        );
    }
}
