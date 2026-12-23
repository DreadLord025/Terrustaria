//! S1-D-4 moon-lord projectile family completeness — the three Moon Lord
//! drop-weapon shots' `AI_001` per-type arms (`Projectile.cs:54933-58760`):
//! **638 MoonlordBullet** (the S.D.M.G.'s bullet), **639 MoonlordArrow** (the
//! Phantasm's arrow) and **640 MoonlordArrowTrail** (the arrow's ghost).
//!
//! Census (the family's other members are already armed on main):
//! - 452 PhantasmalEye / 454 PhantasmalSphere / 455 PhantasmalDeathray /
//!   456 MoonLeech — rows `projectile/data.rs` + arms `ai_phasmal_eye` /
//!   `ai_phasmal_sphere` / `ai_phasmal_deathray` / `ai_moon_leech`
//!   (projectile.rs, the aiStyle-82/83/84/85 dispatch).
//! - 462 PhantasmalBolt / 622 BlowupSmokeMoonlord — `projectile_ai001_b`.
//! - 641 MoonlordTurret / 642 MoonlordTurretLaser — S1-D-4b-3
//!   (`ai_floating_turrets` / `ai_moonlord_turret_laser`).
//! - 645 LunarFlare — the row exists under the misnamed `POISON_DART`
//!   constant (the C# `ProjectileID.PoisonDart` is 98, `ProjectileID.cs:648`;
//!   645 is `LunarFlare`, `:1742`); the placed-cloud arm is in flight on
//!   `task/S1-D-5-aistyle1-types-c` — EXCLUDED here (kind-disjoint).
//! - 634/635 NebulaBlaze — ai001-C (R19b), EXCLUDED.
//! - 615 VortexBeater / 616 VortexBeaterRocket / 607 SolarFlareRay /
//!   625-628 StardustDragon — lunar WEAPON projectiles, deferred (the census
//!   table + C# cites live in ANALYSIS "The Moon Lord projectile family
//!   (S1-D-4)"). The 615's style-75 dispatch currently falls into the Last
//!   Prism arm — a census finding recorded there, not changed here.
//!
//! The seam: `ProjectilePool::update`'s aiStyle-1 arm gates on [`covers`]
//! ONLY, chained after the ai001 A/B kind lists (all disjoint — A owns the
//! low-id arrow family, B the 449-980 slice, C the 110-685 mid-range slice;
//! none lists 638/639/640). Every other kind keeps the generic `ai_arrow`
//! flight BYTE-IDENTICAL.
//!
//! Structure mirrors `AI_001`'s own order (the ai001_b precedent):
//! 1. the hook group above the counter (638 `:56827-56862`, 639
//!    `:56364-56378`, 640 `:56379-56431`),
//! 2. the `flag3` counter switch (`:56908-57004` — 638 `:56981` and 639
//!    `:56982` REST; 640 is NOT on the list and counts),
//! 3. the gravity else-if chain (639's own arm `:58507-58513`; 640 takes
//!    the generic `ai[0] >= 15` arm `:58533-58544` with the C# pin),
//! 4. the rotation tail (640's own `:58702-58708`, the others the default
//!    `:58715`) + the ±16 clamp (`:58726-58733`, the port convention) +
//!    movement (the `HandleMovement` stand-in; 640's stick arm
//!    `:18324-18332` + the `:17604` collision skip).
//!
//! The 640's `ai[1]` spawn-delay countdown (`Projectile.cs:16713-16717`) is
//! pool-side (it skips the WHOLE sub-step, ahead of the out-of-world guard)
//! — it lives in `ProjectilePool::update`, cited there. The 639's `Kill()`
//! trail spawn (`:74827-74850`) is the pool's death hook
//! (`moonlord_arrow_kill`, projectile.rs); the 638/639/640 on-hit damage
//! decay (`:14169-14172`) rides `damage_pve`'s landed block.
//!
//! CODE-ONLY MODE (S1-D-4): the witness tests at the bottom are WRITTEN NOT
//! RUN (no compiler invoked on this branch); they were verified by re-reading
//! the cited C# blocks and hand arithmetic.
//!
//! RNG: this module consumes the shared `UpdateProjectiles` stream in C#
//! statement order (the ai001_a/b/d convention), replaying every dust draw:
//! - 638 MoonlordBullet (`:56827-56862`): after the alpha fade
//!   (`:56829-56837`), the velocity-offset hitbox NPC scan
//!   (`:56838-56849`; pure reads, gates only the burst) and, when it hits,
//!   `Next(15, 31)` (`:56852`) followed by that many
//!   `Dust.NewDust(Center, 0, 0, 229, 0f, 0f, 100, default, 0.8f)` bodies
//!   (`:56853-56860`, 6 stream draws each: `Dust.cs:177-197`) on the live
//!   pool.
//! - 640 MoonlordArrowTrail (`:56379-56431`): inside `velocity == ZERO`
//!   after the all-equal `Kill(); return` (`:56386-56401`), the at-rest
//!   dust gate (`:56402-56420`): `Next(extraUpdates)` (`:56402`), and only
//!   when it is 0 `Next(localAI[1] == 2f ? 2 : 6)`; when both are 0, two
//!   iterations of `Next(2)` + `NextDouble` + `Dust.NewDust(Center, 0, 0,
//!   229, vx, vy)` (`:56404-56412`, 6 draws each), then `Next(10)`
//!   (`:56413`) and on 0 `NextDouble` + `Dust.NewDust(Center +
//!   velocity.RotatedBy(PI/2) * (NextDouble - 0.5) * width - 4, 8, 8, 31,
//!   0, 0, 100, default, 1.5f)` (`:56415-56418`, 6 draws). The `else if
//!   (numUpdates == 1)` trail dust (`:56422-56430`): `Next(2)` +
//!   `NextDouble` + `Dust.NewDust(position, 0, 0, 229, vx, vy)`
//!   (`:56427`, 6 draws; the port's `num_updates` field mirrors the C#
//!   `numUpdates`, projectile.rs:933). (The 639/640 `Kill()` dust
//!   `Next(5, 10)` (`:74829`) was RECLAIMED by W4-g65 batch 16 and the 638
//!   `Kill()` dust `Next(2, 5)` (`:76123`) by batch 24 — the death-dust
//!   drain now runs the real bodies + those draws,
//!   `projectile_death_dust.rs`.)
//!
//! Other deliberate skips (ANALYSIS "The Moon Lord projectile family"):
//! - Dust, light, sound, `netUpdate` — no such layers in the pool.
//! - The 638's `base.wet = false` (`:16796-16799`) — no wet state.
//! - The 640's `TrailCacheLength` is 20 (`ProjectileID.Sets.TrailCacheLength`,
//!   `ProjectileID.cs:387`); the port's ring depth is PER-KIND
//!   (`trail_cache_length`, projectile.rs:21612) over a 120-slot storage cap
//!   (`TRAIL_RING_CAP`), and the shift runs per sub-step inside the
//!   `numUpdates` loop (projectile.rs:45288). The all-equal kill check reads
//!   the slot's live `trail_len` (20 for the 640).

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::World;

use crate::npc::Npc;
use crate::projectile::{
    MOONLORD_ARROW, MOONLORD_ARROW_TRAIL, MOONLORD_BULLET, Projectile,
};

/// The moon-lord drop-shot kind set this module owns. Disjoint from the
/// ai001 A/B/C kind lists and from every other aiStyle-1 rider.
pub(crate) const MOONLORD_SHOT_KINDS: [u16; 3] = [
    MOONLORD_BULLET,      // 638
    MOONLORD_ARROW,       // 639
    MOONLORD_ARROW_TRAIL, // 640
];

/// Whether this module owns the kind's aiStyle-1 arm.
pub(crate) fn covers(kind: u16) -> bool {
    MOONLORD_SHOT_KINDS.contains(&kind)
}

/// The `flag3` skip switch (`Projectile.cs:56908-57004`): 638 (`:56981`)
/// and 639 (`:56982`) rest their counters — the 639's `ai[0]` holds the
/// latched spawn velocity X, so counting would corrupt the trail spawn.
/// 640 is NOT on the C# list — it counts like an arrow.
fn counts_flight(kind: u16) -> bool {
    kind == MOONLORD_ARROW_TRAIL
}

/// The shared flight tail — the port's `ai_style1_flight` stand-in
/// (projectile.rs:5244-5267, the ai001_b `finish_flight` replication): the
/// default rotation (`:58715` `atan2(vy, vx) + 1.57f`, computed FIRST), then
/// the upper Y clamp only (`:58730-58733`; `flag4`'s lower clamp is 1006-only,
/// `:58726-58729`), and the kill-on-tile integration (the `HandleMovement`
/// default arm `:19869-19873`: one last `TileCollision`-resolved step, then
/// `Kill()`). `kill_time_left` captures the C# `Kill()`'s `num`
/// (`:71798`) for the 639's death-hook trail spawn.
fn finish_flight(p: &mut Projectile, world: &World, npcs: &[Npc], immune: &[i32]) {
    p.rot = ((p.vel.y as f64).atan2(p.vel.x as f64) as f32) + 1.57;
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    // `Projectile.cs:58735-58759` — the Harpy-charm tail (W4-f20 F7):
    // after the clamp, before the movement. The 639 IS an arrow (the
    // producer's `arrow` gate charms it); the 638 is not.
    crate::projectile_harpy_charm::charm_tail(p, world, npcs, immune);
    if p.tile_collide {
        // `Projectile.cs:17865` — the dry `TileCollision` residual: the move
        // becomes the collision-CLIPPED vector (the free gap to the wall), not
        // a zeroed axis.
        let tc = crate::collision::tile_collision(
            world,
            [p.pos.x, p.pos.y],
            [p.vel.x, p.vel.y],
            p.w,
            p.h,
            true,
            true,
        );
        let clipped = Vec2::new(tc.vel[0], tc.vel[1]);
        if clipped != p.vel {
            // `Projectile.cs:19869-19872` — the default aiStyle-1 arm
            // `position += velocity; Kill();` with `velocity` the clipped
            // residual (Kill does NOT zero it), then `HandleMovement` ALWAYS
            // calls `UpdatePosition` (`:19878`) whose dry branch
            // `position += velocity` (`:20466`) adds the SAME clipped vector
            // again — the corpse advances by it twice. While wet,
            // `HandleMovement`'s wet arm (`:17626-17669`) first computes
            // `wetVelocity` from the FULL pre-collision velocity (drag +
            // changed-axis restore), the kill arm still adds the clipped
            // `velocity`, and `UpdatePosition` (`:20460-20463`) adds that
            // `wetVelocity` instead of the clipped velocity (c18463).
            let wet_disp = if p.wet {
                Some(crate::projectile_wet::wet_velocity_mut(p, world))
            } else {
                None
            };
            p.vel = clipped;
            p.pos += clipped;
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            p.pos += wet_disp.unwrap_or(clipped);
        } else {
            // S1-P-i57 — the `ai_style1_flight` swap rides here too (the
            // replica stays byte-identical): `:20460-20467`'s `wet ?
            // wetVelocity : velocity` via `wet_velocity` (the `:17626-17669`
            // drag wet).
            let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
            p.pos += wet_disp;
        }
    } else {
        p.pos += p.vel;
    }
}

/// `AI_001`'s moon-lord-shot body for one slot, in the C#'s own block order.
/// Every early `Kill(); return` is the port's death convention
/// (`active = false`, `time_left = 0`) plus the `kill_time_left` capture.
/// W4-f20 F7: `npcs`/`immune` feed the Harpy-charm tail (`:58735-58759`).
pub(crate) fn step(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    immune: &[i32],
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // ---- 1. The hook group above the counter ------------------------------
    // `:56827-56862` — the Moonlord Bullet (638): the speed-scaled alpha
    // fade `alpha -= (byte)((double)velocity.Length() * 0.3)` (the double
    // product truncated toward zero, then the unchecked byte cast wraps mod
    // 256) `:56829-56837`, then the velocity-offset hitbox NPC scan and its
    // `Next(15, 31)` dust-229 burst (`:56838-56861`, replayed on the pass
    // stream + live dust pool in C# order).
    if p.kind == MOONLORD_BULLET {
        let speed = p.vel.length();
        if p.alpha > 0 {
            // D4-#10: the C# `(byte)` cast, not a plain i32 truncation —
            // `as i64` truncates toward zero, `as u8` takes the low byte.
            p.alpha -= (((speed as f64 * 0.3) as i64) as u8) as i32;
        }
        if p.alpha < 0 {
            p.alpha = 0;
        }
        // `:56838-56849` — the hitbox offset by `(int)velocity` and the NPC
        // scan (pure reads; gates the burst). The port's NPC list carries no
        // `active` flag: active == `hp > 0`.
        let mut hitbox = tr_core::whip::Rect::new(
            p.pos.x as i32,
            p.pos.y as i32,
            p.w as i32,
            p.h as i32,
        );
        hitbox.x += p.vel.x as i32;
        hitbox.y += p.vel.y as i32;
        let mut flag2 = false;
        for (num130, n) in npcs.iter().enumerate() {
            if n.hp <= 0 || n.dont_take_damage || n.immune[p.owner as usize] != 0 {
                continue;
            }
            if immune.get(num130).copied().unwrap_or(0) != 0 || n.friendly {
                continue;
            }
            let (nw, nh) = n.size();
            if tr_core::whip::Rect::new(n.x as i32, n.y as i32, nw as i32, nh as i32)
                .intersects(hitbox)
            {
                flag2 = true;
                break;
            }
        }
        if flag2 {
            // `:56852-56860` — `Next(15, 31)` then that many dust-229 bodies
            // with the `*1.6`, `Y--`, `+= velocity`, `noGravity` writes.
            let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            let num131 = rng.next_range(15, 31);
            for _ in 0..num131 {
                let idx = dust.new_dust(
                    &mut crate::projectile_trail_dust::DustDraw(rng),
                    dust_ctx,
                    world,
                    center,
                    0,
                    0,
                    229,
                    0.0,
                    0.0,
                    100,
                    Color::default(),
                    0.8,
                );
                if let Some(d) = dust.slots_mut().get_mut(idx) {
                    d.velocity *= 1.6;
                    d.velocity.y -= 1.0;
                    d.velocity += p.vel;
                    d.no_gravity = true;
                }
            }
        }
    }
    // `:56364-56378` — the Moonlord Arrow (639): the one-shot latch (both
    // localAI zero → localAI[0..1] = Centre, ai[0..1] = velocity — the
    // Kill() trail spawn reads them back), then the alpha fade 25.
    if p.kind == MOONLORD_ARROW {
        if p.local_ai[0] == 0.0 && p.local_ai[1] == 0.0 {
            p.local_ai[0] = p.pos.x + p.w * 0.5;
            p.local_ai[1] = p.pos.y + p.h * 0.5;
            p.ai[0] = p.vel.x;
            p.ai[1] = p.vel.y;
        }
        p.alpha -= 25;
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }
    // `:56379-56431` — the Moonlord Arrow Trail (640): the alpha fade 25,
    // then the at-rest block — `ai[0] = 0`, the oldPos all-equal scan
    // (`:56386-56401`, indices 1..len against [0]) and the `Kill(); return`
    // when every entry matches. The dust gates (`:56402-56420`: the
    // `Next(extraUpdates)` roll, the `Next(2|6)` at-rest roll gated on it,
    // the two `Next(2)` sign picks + `NextDouble` speeds, the `Next(10)`
    // dust-31 roll) and the `numUpdates == 1` trail dust (`:56422-56430`)
    // are replayed on the pass stream + live pool in C# order (c18464-c18467).
    if p.kind == MOONLORD_ARROW_TRAIL {
        p.alpha -= 25;
        if p.alpha < 0 {
            p.alpha = 0;
        }
        if p.vel == Vec2::ZERO {
            p.ai[0] = 0.0;
            // The C# scans `1..oldPos.Length` (`:56390`) — the slot's live
            // depth `trail_len`, which is 20 for the 640
            // (`TrailCacheLength`, `ProjectileID.cs:387`).
            let settled = p.old_pos[1..p.trail_len].iter().all(|&q| q == p.old_pos[0]);
            if settled {
                p.kill_time_left = p.time_left;
                p.active = false;
                p.time_left = 0;
                return;
            }
            // `:56402-56420` — the at-rest dust gate. `velocity == Zero`
            // inside this branch, so the `(velocity != Zero || Next(2|6))`
            // second operand is always evaluated once the first roll is 0.
            let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            if rng.next_range(0, p.extra_updates as i32) == 0
                && (p.vel != Vec2::ZERO
                    || rng.next_range(0, if p.local_ai[1] == 2.0 { 2 } else { 6 }) == 0)
            {
                for _ in 0..2 {
                    let sign = if rng.next_range(0, 2) == 1 { -1.0f32 } else { 1.0f32 };
                    let num92 = p.rot + sign * (std::f32::consts::PI / 2.0);
                    let num93 = rng.next_double() as f32 * 0.8 + 1.0;
                    let vector22 = Vec2::new(
                        (num92 as f64).cos() as f32 * num93,
                        (num92 as f64).sin() as f32 * num93,
                    );
                    let idx = dust.new_dust(
                        &mut crate::projectile_trail_dust::DustDraw(rng),
                        dust_ctx,
                        world,
                        center,
                        0,
                        0,
                        229,
                        vector22.x,
                        vector22.y,
                        0,
                        Color::default(),
                        1.0,
                    );
                    if let Some(d) = dust.slots_mut().get_mut(idx) {
                        d.no_gravity = true;
                        d.scale = 1.2;
                    }
                }
                if rng.next_range(0, 10) == 0 {
                    // `:56415-56418` — the `NextDouble` draw is spent; the
                    // offset `velocity.RotatedBy(PI/2) * (n - 0.5) * width`
                    // is zero because `velocity == Zero` in this branch.
                    let n = rng.next_double() as f32;
                    let vector23 = Vec2::ZERO * (n - 0.5) * p.w;
                    let idx = dust.new_dust(
                        &mut crate::projectile_trail_dust::DustDraw(rng),
                        dust_ctx,
                        world,
                        center + vector23 - Vec2::ONE * 4.0,
                        8,
                        8,
                        31,
                        0.0,
                        0.0,
                        100,
                        Color::default(),
                        1.5,
                    );
                    if let Some(d) = dust.slots_mut().get_mut(idx) {
                        d.velocity *= 0.5;
                        d.velocity.y = -(d.velocity.y.abs());
                    }
                }
            }
        } else if p.num_updates == 1 {
            // `:56422-56430` — the `numUpdates == 1` trail dust.
            let sign = if rng.next_range(0, 2) == 1 { -1.0f32 } else { 1.0f32 };
            let num96 = p.rot + std::f32::consts::FRAC_PI_2
                + sign * (std::f32::consts::PI / 2.0);
            let num97 = rng.next_double() as f32 * 0.25 + 0.25;
            let vector24 = Vec2::new(
                (num96 as f64).cos() as f32 * num97,
                (num96 as f64).sin() as f32 * num97,
            );
            let idx = dust.new_dust(
                &mut crate::projectile_trail_dust::DustDraw(rng),
                dust_ctx,
                world,
                p.pos,
                0,
                0,
                229,
                vector24.x,
                vector24.y,
                0,
                Color::default(),
                1.0,
            );
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.no_gravity = true;
                d.scale = 1.2;
            }
        }
    }

    // ---- 2. The flight counter (`:56908-57004`) ---------------------------
    if counts_flight(p.kind) {
        p.ai[0] += 1.0;
    }

    // ---- 3. The gravity else-if chain -------------------------------------
    // `:58507-58513` — the 639's own arm: from `timeLeft <= MaxUpdates * 45
    // - 14` (= 2 * 45 - 14 = 76, the row's `MaxUpdates = 2`, `:6923`) the
    // +0.1 gravity. No counter pin (the ai[0] holds the latched velocity).
    // The 638 rests its counter at 0 and never reaches the generic arm.
    if p.kind == MOONLORD_ARROW {
        if p.time_left <= ((1 + p.extra_updates) as i32) * 45 - 14 {
            p.vel.y += 0.1;
        }
    } else if p.kind == MOONLORD_ARROW_TRAIL && p.ai[0] >= 15.0 {
        // The generic arm (`:58533-58544`): the counter pinned at 15, the
        // +0.1 gravity (flag4's −0.1 is the 1006-only reverse — no kind
        // here sets it). While the trail rests, the at-rest hook resets
        // ai[0] to 0 each sub-step BEFORE this counter runs (→ 1), so the
        // gravity never fires on a stuck trail — it waits for the ring
        // settle and dies, exactly the C#'s shape.
        p.ai[0] = 15.0;
        p.vel.y += 0.1;
    }

    // ---- 4. The rotation tail + clamp (AI_001) then movement --------------
    if p.kind == MOONLORD_ARROW_TRAIL {
        // The 640's own rotation tail (`:58702-58708`) runs FIRST: the flight
        // angle + π/2 ONLY while moving. The upper Y clamp (`:58730-58733`;
        // `flag4`'s lower clamp is 1006-only) follows, so `rot` reads the
        // pre-clamp component. Both run inside AI_001, BEFORE HandleMovement
        // (so the stick tick still records the flight heading).
        if p.vel != Vec2::ZERO {
            p.rot = ((p.vel.y as f64).atan2(p.vel.x as f64) as f32)
                + std::f32::consts::FRAC_PI_2;
        }
        if p.vel.y > 16.0 {
            p.vel.y = 16.0;
        }
        // `Projectile.cs:58735-58759` — the Harpy-charm tail (W4-f20 F7):
        // the 640 is not an arrow (the producer never charms it), so the
        // tail is the two-bit no-op; the slice keeps the C# shape.
        crate::projectile_harpy_charm::charm_tail(p, world, npcs, immune);
        // `HandleMovement`'s 466/580/640 arm (`:18324-18332`): on the first
        // blocked move (`localAI[1] < 1`) the counter jumps to 2, the
        // projectile takes ONE last `TileCollision`-resolved (clipped) step
        // and the velocity zeroes (the stick). While `localAI[1] > 0` the
        // `:17604` gate skips `TileCollision` entirely — the resolved
        // velocity never differs, so the arm cannot re-fire and
        // `UpdatePosition` (`:19878`) integrates freely. S1-P-i57: the stuck
        // arm's integrate rides `wet_velocity` — the `:17604` 640-latch gate
        // exempts it from the drag (the un-scaled capture, wet AND dry
        // byte-identical). c18469: the whole `HandleMovement` tile pass sits
        // inside `if (tileCollide)` (`:17490`); without it `UpdatePosition`
        // (`:19878`, `:20460-20467`) integrates the wet capture / `p.vel`.
        if p.tile_collide {
            if p.local_ai[1] > 0.0 {
                let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
                p.pos += wet_disp;
            } else {
                // `HandleMovement`'s `:17865` `TileCollision` (the `:17886-17890`
                // slope-snap is an identity on flat ground, the port's existing
                // stand-in convention): the velocity becomes the collision-CLIPPED
                // move — the free gap to the wall, `tile.X - (pos.X + width)` — not
                // the requested vector and NOT a zeroed axis. Only a clamped move
                // sets the C# `flag` (`:17894-17901`, `lastVelocity != base.velocity`)
                // that gates the type switches in this `if (flag)` block.
                let last = p.vel;
                let tc = crate::collision::tile_collision(
                    world,
                    [p.pos.x, p.pos.y],
                    [last.x, last.y],
                    p.w,
                    p.h,
                    true,
                    true,
                );
                let clipped = Vec2::new(tc.vel[0], tc.vel[1]);
                if clipped != last {
                    // `:18328-18330` — `localAI[1] += 2f; position += velocity;
                    // velocity = Vector2.Zero`; `base.velocity` is the `:17865`
                    // TileCollision RESULT (the clipped residual), so the last
                    // step is exactly the permitted amount. While wet,
                    // `HandleMovement`'s wet arm (`:17626-17669`, BEFORE the
                    // latch increment arms the `:17604` gate) rewrites
                    // `wetVelocity` from the pre-collision velocity and
                    // `UpdatePosition` (`:20460-20463`) adds it after the stick
                    // (c18463); dry adds the zeroed velocity (nothing).
                    let wet_disp = if p.wet {
                        Some(crate::projectile_wet::wet_velocity_mut(p, world))
                    } else {
                        None
                    };
                    p.local_ai[1] += 2.0;
                    p.pos += clipped;
                    p.vel = Vec2::ZERO;
                    if let Some(d) = wet_disp {
                        p.pos += d;
                    }
                } else {
                    // S1-P-i57 — `:20460-20467`'s wet swap on the unblocked move.
                    let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
                    p.pos += wet_disp;
                }
            }
        } else {
            // `:17490` — `if (tileCollide)` closes the whole tile pass; the
            // `:17626` drag never runs, so `UpdatePosition` (`:20460-20467`)
            // adds the `:16775` capture while wet, else `p.vel`.
            let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
            p.pos += wet_disp;
        }
    } else {
        // 638/639 keep the default rotation (`:58715`) the shared tail
        // writes; the movement is the kill-on-tile default arm.
        finish_flight(p, world, npcs, immune);
    }
}

// ---------------------------------------------------------------------------
// Witness tests-as-code — WRITTEN NOT RUN (code-only mode, S1-D-4).
// Verified by re-reading the cited C# and hand arithmetic; run them with
// `cargo test -p tr-app projectile_ai_moonlord` once a compiler is available.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::{proj_data, ProjectilePool, YoyoInputs, FlailInputs};

    fn air() -> World {
        tr_core::World::new("t".into(), 200, 200)
    }

    /// The scratch dust pool frame ctx (the slice-D witness shape): the
    /// screen covers the whole test world, so `NewDust`'s cull passes.
    fn ctx(w: &World) -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(
                w.width as f32 * tr_core::TILE_PX,
                w.height as f32 * tr_core::TILE_PX,
            ),
            max_dust_to_draw: 6000,
        }
    }

    /// One moon-lord AI tick on a scratch stream + scratch dust pool.
    fn tick(p: &mut Projectile, w: &World) {
        let mut rng = tr_core::tile_light::FastRandom::new(7);
        let mut dust = DustPool::new();
        let c = ctx(w);
        step(p, w, &[], &[], &mut rng, &mut dust, &c);
    }

    /// A rowed moon-lord shot at (1600, 800) — tile (100, 50), open air in
    /// the 200×200 test world — flying right at 10 px/tick (the ai001_b
    /// `shot` fixture shape: field-by-field on `Default`, E0451).
    fn shot(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("rowed kind");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(1600.0, 800.0);
        p.vel = Vec2::new(10.0, 0.0);
        p.w = d.w;
        p.h = d.h;
        p.time_left = d.time_left;
        p.extra_updates = d.extra_updates;
        p.tile_collide = d.tile_collide;
        p.alpha = d.alpha;
        p.scale = d.scale;
        p.penetrate = d.penetrate;
        p.max_penetrate = d.penetrate;
        p.arrow = d.arrow;
        p
    }

    /// A/B: the gate claims ONLY the three drop shots — never the ai001
    /// A/B/C kinds, the riders or the phantasmal family (the 462/622 ride
    /// ai001_b, the 452/454/455/456 their own styles).
    #[test]
    fn the_gate_is_disjoint_from_the_other_arms() {
        for k in [1u16, 14, 81, 98, 184, 259, 270, 325, 389, 436, 438, 449,
                  462, 581, 601, 622, 680, 686, 962, 980, 110, 275, 276,
                  634, 635, 645, 662, 675, 685, 20, 88, 355, 660, 837] {
            assert!(!covers(k), "kind {k} belongs to another arm");
        }
        for k in MOONLORD_SHOT_KINDS {
            assert!(covers(k));
        }
    }

    /// The three rows are the verbatim `SetDefaults` slices
    /// (`Projectile.cs:6900-6914` / `:6915-6930` / `:6931-6945`).
    #[test]
    fn the_rows_are_verbatim() {
        let b = proj_data(MOONLORD_BULLET).unwrap();
        assert_eq!((b.w, b.h), (4.0, 4.0));
        assert_eq!(b.ai_style, 1);
        assert_eq!(b.penetrate, -1);
        assert_eq!(b.time_left, 600);
        assert_eq!(b.extra_updates, 5);
        assert!(b.tile_collide);
        assert!(b.ignore_water);
        assert!(b.uses_local_immunity);
        assert_eq!(b.local_hit_cooldown, -1);
        assert_eq!(b.alpha, 255);
        let a = proj_data(MOONLORD_ARROW).unwrap();
        assert_eq!((a.w, a.h), (10.0, 10.0));
        assert!(a.arrow, "`this.arrow = true` (`:6917`)");
        assert_eq!(a.penetrate, 4);
        // `MaxUpdates = 2` (`:6923`) → extraUpdates 1; `timeLeft =
        // MaxUpdates * 45` = 90 (`:6924`).
        assert_eq!(a.extra_updates, 1);
        assert_eq!(a.time_left, 90);
        assert_eq!(a.alpha, 255);
        assert!(a.uses_local_immunity);
        assert_eq!(a.local_hit_cooldown, -1);
        let t = proj_data(MOONLORD_ARROW_TRAIL).unwrap();
        assert_eq!((t.w, t.h), (10.0, 10.0));
        assert!(!t.arrow);
        assert_eq!(t.penetrate, 4);
        assert_eq!(t.extra_updates, 2, "`MaxUpdates = 3` (`:6938`)");
        assert_eq!(t.time_left, 90);
        assert_eq!(t.alpha, 255);
        // The TrailingMode-0 ring entries (`ProjectileID.cs:385`).
        for k in MOONLORD_SHOT_KINDS {
            assert_eq!(crate::projectile::trailing_mode(k), 0, "kind {k}");
        }
    }

    /// The flag3 membership (`:56981`/`:56982`): the 638/639 rest, the 640
    /// counts. The 639's ai[0] must hold the latched velocity X, not a
    /// counter — one tick at (10, 0) leaves ai = [10, 0].
    #[test]
    fn flag3_holds_the_bullet_and_arrow_counters() {
        let w = air();
        let mut b = shot(MOONLORD_BULLET);
        tick(&mut b, &w);
        assert_eq!(b.ai[0], 0.0, "the 638 rests (`:56981`)");
        let mut a = shot(MOONLORD_ARROW);
        tick(&mut a, &w);
        assert_eq!(a.ai[0], 10.0, "the latched vx (`:56370`)");
        assert_eq!(a.ai[1], 0.0);
        assert_eq!(a.local_ai[0], 1605.0, "the latched Centre.X (`:56368`)");
        assert_eq!(a.local_ai[1], 805.0);
        let mut t = shot(MOONLORD_ARROW_TRAIL);
        tick(&mut t, &w);
        assert_eq!(t.ai[0], 1.0, "the 640 counts (not on the C# list)");
    }

    /// 638 (`:56829-56837`): the byte-truncated speed fade — speed 10 →
    /// `(byte)(10.0 * 0.3)` = 3 per tick; 255 → 252 after one tick.
    #[test]
    fn the_bullet_fades_by_the_truncated_speed_product() {
        let w = air();
        let mut p = shot(MOONLORD_BULLET);
        tick(&mut p, &w);
        assert_eq!(p.alpha, 252);
        // Speed 0 → no fade; the alpha floors at 0, never negative.
        p.vel = Vec2::ZERO;
        tick(&mut p, &w);
        assert_eq!(p.alpha, 252);
        p.vel = Vec2::new(10.0, 0.0);
        p.alpha = 2;
        tick(&mut p, &w);
        assert_eq!(p.alpha, 0);
    }

    /// 639 (`:58507-58513`): the gravity starts at `timeLeft <= 76` — at
    /// the 90 spawn it flies straight; the latch fires once only.
    #[test]
    fn the_arrow_drops_only_after_fourteen_sub_steps() {
        let w = air();
        let mut p = shot(MOONLORD_ARROW);
        tick(&mut p, &w); // timeLeft 90 > 76 — no gravity
        assert_eq!(p.vel.y, 0.0);
        assert_eq!(p.alpha, 230, "the fade 25 (`:56373`)");
        p.time_left = 76;
        p.vel = Vec2::new(10.0, 0.0);
        tick(&mut p, &w);
        assert_eq!(p.vel.y, 0.1, "`timeLeft <= 76` → +0.1 (`:58511`)");
        // The latch does not re-fire (localAI non-zero).
        assert_eq!(p.local_ai[0], 1605.0);
    }

    /// 640 (`:18324-18332`): the first blocked move sticks — localAI[1]
    /// jumps to 2, one last `TileCollision`-clipped step (`:17865`: the move
    /// shrinks to the gap left in front of the wall), velocity zeroed. The
    /// subsequent steps integrate freely (the `:17604` collision skip).
    #[test]
    fn the_trail_sticks_on_the_first_blocked_move() {
        let mut w = air();
        // A wall at tile x = 102 (px 1632): the 10-wide trail at 1620 has its
        // right edge at 1630, so only the 2 px gap `1632 - 1630` is free.
        for y in 40..60 {
            let i = w.index(102, y);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = shot(MOONLORD_ARROW_TRAIL);
        p.pos = Vec2::new(1620.0, 800.0);
        tick(&mut p, &w);
        assert_eq!(p.local_ai[1], 2.0, "the stick latch (`:18328`)");
        // `:17865` clips `velocity` to `tile.X - (pos.X + width)` = 1632 - 1630
        // = 2, and `:18329` adds THAT (not the requested 10, not a zeroed
        // axis): 1620 + 2. (The old boolean `collides_rect` zeroed the axis
        // and lost the 2 px residual the original keeps.)
        assert_eq!(p.pos, Vec2::new(1622.0, 800.0), "the clipped last step (`:18329`)");
        assert_eq!(p.vel, Vec2::ZERO, "the velocity zeroes (`:18330`)");
        assert!(p.active);
        // At rest: the hook resets ai[0] then the counter increments (→ 1,
        // never 15 — a stuck trail takes no gravity); the ring is not yet
        // all-equal — alive. (The pool shifts the ring per update; the
        // direct-step fixture records the newest entry by hand.)
        p.old_pos[0] = p.pos;
        tick(&mut p, &w);
        assert_eq!(p.ai[0], 1.0);
        assert!(p.active);
    }

    /// 640 (`:17490`): with `tileCollide = false` the whole `HandleMovement`
    /// collision block is closed — no `TileCollision`, no stick latch.
    #[test]
    fn the_trail_ignores_tiles_without_tile_collide() {
        let mut w = air();
        for y in 40..60 {
            let i = w.index(102, y);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = shot(MOONLORD_ARROW_TRAIL);
        p.pos = Vec2::new(1620.0, 800.0);
        p.tile_collide = false;
        tick(&mut p, &w);
        assert_eq!(p.local_ai[1], 0.0, "no stick latch (`:17490`)");
        assert_eq!(p.pos, Vec2::new(1630.0, 800.0), "free `pos += vel`");
        assert_eq!(p.vel, Vec2::new(10.0, 0.0), "velocity untouched");
    }

    /// 640 (`:56386-56401`): with every ring entry equal the at-rest trail
    /// dies; the kill captures timeLeft for the death hook's convention.
    #[test]
    fn the_trail_dies_when_the_ring_settles() {
        let w = air();
        let mut p = shot(MOONLORD_ARROW_TRAIL);
        p.vel = Vec2::ZERO;
        p.local_ai[1] = 2.0;
        p.time_left = 90; // the row's stock life (the Kill() capture)
        // The live pool shifts the ring per update; this direct-step fixture
        // seeds the settled ring by hand (every entry equal to the centre).
        p.old_pos = [Vec2::new(1600.0, 800.0); 120];
        p.old_pos[..p.trail_len].fill(Vec2::new(1600.0, 800.0));
        tick(&mut p, &w);
        assert!(!p.active, "the all-equal Kill (`:56399`)");
        assert_eq!(p.kill_time_left, 90, "the Kill() `num` capture (`:71798`)");
    }

    /// The pool seam: the 640's `ai[1]` countdown (`:16713-16717`) skips
    /// whole sub-steps — a trail spawned with ai[1] = 3 runs NO AI and pays
    /// NO timeLeft until the counter drains (3 sub-steps = 1 update at
    /// extraUpdates 2).
    #[test]
    fn the_trail_waits_out_its_spawn_delay() {
        let mut w = air();
        let mut pool = ProjectilePool::new();
        let slot = pool
            .spawn_with_data_ai_owned(
                MOONLORD_ARROW_TRAIL, 0, 1600.0, 800.0, 10.0, 0.0, 10, 0.0,
                0.0, 3.0,
            )
            .unwrap();
        pool.update(
            &mut w, &mut [], None, None, None,
            YoyoInputs::default(), FlailInputs::default(),
            &mut tr_core::tile_light::FastRandom::new(7), 0, false,
        );
        let p = &pool.slots()[slot];
        assert_eq!(p.ai[1], 0.0, "3 sub-steps drained the counter");
        assert_eq!(p.time_left, 90, "no lifetime paid while waiting");
        assert_eq!(p.pos, Vec2::new(1600.0, 800.0), "no movement while waiting");
        // The next update runs the AI: the trail moves and sticks or flies.
        pool.update(
            &mut w, &mut [], None, None, None,
            YoyoInputs::default(), FlailInputs::default(),
            &mut tr_core::tile_light::FastRandom::new(7), 0, false,
        );
        assert!(pool.slots()[slot].pos.x > 1600.0, "the AI runs after the wait");
    }

    /// The 639's death hook (`:74827-74850`): a tile-killed arrow spawns
    /// its 640 ghost at the latched centre with the latched velocity and
    /// `ai1 = timeLeft + 1` (+1 more when the free slot sits above the
    /// update loop index, `:74843-74846`).
    #[test]
    fn the_arrow_death_spawns_its_trail() {
        let mut w = air();
        for y in 40..60 {
            let i = w.index(102, y);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut pool = ProjectilePool::new();
        let slot = pool
            .spawn_with_data_ai_owned(
                MOONLORD_ARROW, 0, 1620.0, 800.0, 10.0, 0.0, 25, 3.0,
                0.0, 0.0,
            )
            .unwrap();
        pool.update(
            &mut w, &mut [], None, None, None,
            YoyoInputs::default(), FlailInputs::default(),
            &mut tr_core::tile_light::FastRandom::new(7), 0, false,
        );
        assert!(!pool.slots()[slot].active, "the arrow dies on the wall");
        let trail = pool
            .slots()
            .iter()
            .find(|p| p.active && p.kind == MOONLORD_ARROW_TRAIL)
            .expect("the Kill() trail spawn (`:74848`)");
        // The C# passes the latched Centre (`localAI[0..1]`, `:74848`) and
        // `NewProjectile` recentres it to the top-left
        // (`position = X - width * 0.5f`, `Projectile.cs:10943-10944`), so the
        // ghost's `pos` is (1625, 805) − (5, 5) — the port's `pos` is the box
        // origin, not the centre (the arrow's spawn box, since the latch runs
        // before its last step).
        assert_eq!(trail.pos, Vec2::new(1620.0, 800.0), "the latched centre, recentred");
        assert_eq!(trail.vel, Vec2::new(10.0, 0.0), "the latched velocity");
        assert_eq!(trail.damage, 25);
        assert_eq!(trail.knock_back, 3.0);
        // The wall sits 12 px ahead of the 10-wide arrow, so the FIRST
        // sub-step's move is already blocked — the movement kill runs
        // BEFORE that sub-step's lifetime block, so `num` = 90 (the
        // pre-zeroing timeLeft). The free slot (1) sits above the loop
        // index (0) → ai1 = 90 + 1 + 1 = 92. The ghost sits ABOVE the loop
        // index, so the SAME update reaches it and drains 3 sub-steps of
        // the counter (extraUpdates 2) — exactly the C#'s same-tick
        // double-update the +1 bump compensates for.
        assert_eq!(trail.ai[1], 89.0, "`num + 1` + the bump − 3 same-tick sub-steps");
    }

    /// The on-hit decay (`:14169-14172`): every landed hit multiplies the
    /// shot's damage by 0.96 with the C# `(int)` truncation — 100 → 96.
    #[test]
    fn the_landed_hit_decays_the_damage() {
        use crate::npc::{Npc, SlimeVariant};
        let mut w = air();
        let mut pool = ProjectilePool::new();
        let mut npc = Npc::spawn_slime_sky(1600.0, 800.0, SlimeVariant::Blue);
        npc.defense_override = Some(0);
        let slot = pool
            .spawn_with_data_ai_owned(
                MOONLORD_BULLET, 0, 1598.0, 798.0, 0.0, 0.0, 100, 0.0,
                0.0, 0.0,
            )
            .unwrap();
        pool.update(
            &mut w, std::slice::from_mut(&mut npc), None, None, None,
            YoyoInputs::default(), FlailInputs::default(),
            &mut tr_core::tile_light::FastRandom::new(7), 0, false,
        );
        assert!(npc.hp < npc.max_hp, "the bullet lands");
        assert_eq!(pool.slots()[slot].damage, 96, "`(int)(100 * 0.96)`");
    }
}
