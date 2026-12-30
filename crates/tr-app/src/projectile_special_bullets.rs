//! S1-P-i18 — the special bullets' per-type effects (`Projectile.cs`):
//! **36 MeteorShot** (the one-bounce / reflect shot), **89 CrystalBullet**
//! (the two-shard death split), **104 CursedBullet** (CursedInferno 39),
//! **207 ChlorophyteBullet** (the homing flight), **242 BulletHighVelocity**
//! (the speed-scaled fade), **279 IchorBullet** (Ichor 69), **283
//! VenomBullet** (Venom 70 + PotentAcid 395 + the three-box debuff-spread
//! death burst), **284 PartyBullet** (the confetti death — visuals only),
//! **285 NanoBullet** (Confused 31 + the one-bounce re-target), **286
//! ExplosiveBullet** (the idStatic-60 AoE death burst) and **287
//! GoldenBullet** (Midas 72). The kind set is [`SPECIAL_BULLET_KINDS`]
//! (`projectile/data.rs`, the Lead-staged rows) and the dispatch seam in
//! `ProjectilePool::update`'s aiStyle-1 arm gates on [`covers`] ONLY —
//! chained after the ai001 A/B/C / frostmoon / moon-lord lists (all
//! kind-disjoint); every other kind keeps the generic `ai_arrow` flight
//! BYTE-IDENTICAL.
//!
//! Census base (`aa147ce0`): NONE of these kinds had a `proj_data` row, so
//! `spawn_with_data_ai_owned`'s `proj_data(kind)?` declined every special
//! bullet silently — the shots never spawned. The Lead staged the twelve
//! `SetDefaults` rows + constants + the `ProjLight` colour arms
//! (data.rs / proj_lights.rs, cited per row) and the pool-side death
//! hooks (`special_bullet_kill` / `venom_burst_spread` /
//! `exploding_bullet_burst`); this module ports the per-type AI arms and
//! the on-hit / spread debuff arms. **638 MoonlordBullet** (the Luminite
//! bullet's infinite pierce + 0.96 decay) is already S1-D-4's
//! (`projectile_ai_moonlord`) — FAITHFUL, excluded here. **90
//! CrystalShard** is aiStyle 24 — the existing `ai_crystal_storm` arm
//! flies it (its generic 0.96/15-tick arm IS the 90's C# arm,
//! `:26004-26013`).
//!
//! Structure mirrors `AI_001`'s own order (the ai001_a/c precedent):
//! 1. the hook group above the counter (the 242 fade `:56609-56620`),
//! 2. the `flag3` counter switch (`:56908-57004` — every kind here EXCEPT
//!    207 rests; 207 counts),
//! 3. the hook group below the counter (the 207 homing block
//!    `:57741-57851`, which CONSUMES the gravity chain — the C# else-if),
//! 4. the rotation tail (all default `:58713-58716` — no kind here has a
//!    per-type rotation arm) + the exact C# +16 clamp (`:58718-58734`,
//!    slice A/C's convention — `flag4` is 1006-only),
//! 5. the movement: the `HandleMovement` per-axis probe stand-in with the
//!    36 bounce arm (`:19297-19317`) and the 285 bounce + re-target arm
//!    (`:18580-18608`); the port's probe stands in for the swept
//!    `Collision.TileCollision` (the typhoon 409 precedent,
//!    projectile.rs `ai_typhoon`'s bounce comment).
//!
//! The on-hit debuffs ride `ProjectilePool::damage_pve`'s
//! `special_bullet_status_npc` call ([`bullet_on_hit_debuffs`] —
//! `StatusNPC` `:11475-11489` + `:11605-11617`, at `:13561` BEFORE
//! `StrikeNPC` `:13630`); the death effects ride the pool's `if !active`
//! hook block (`ProjectilePool::special_bullet_kill` — `Kill()`'s
//! `:76803-76824` / `:77527-77676`; the chain's outer gate is
//! `!Main.projPet[type]` `:76343`, NOT a tile-death gate — every death
//! path fires them, the `moonlord_arrow_kill` precedent). The 283
//! spread's debuff-only re-hit ([`venom_burst_debuffs`]) is the
//! `type == 283 && !active` early arm (`:12762-12766`).
//!
//! ## RNG (S1-A-10, the `UpdateProjectiles` stream `Main.cs:18055-18057`)
//!
//! The flight's own draws feed dust alone (the 207's trail dust 75
//! `:57745-57755`, the 36 bounce `HitTiles` `:19301`, the 285 bounce
//! sound) and ride the live pool + pass stream (W4-g63 / A04-0090), so
//! the flight is RNG-free for every other kind.
//! The state-bearing draws live at their C# sites on the pool's pass
//! stream (`rng` = the update loop's `Main.rand`):
//! - the 285 on-hit Confused roll: `Next(3) == 0` → 180 else 60
//!   (`StatusNPC` `:11479-11489`) — ONE draw per landed hit, at the
//!   StatusNPC position (before the strike, `:13561` < `:13630`);
//! - the 89 death split: per shard `Next(40, 70)` then `Next(-20, 21)`
//!   for X, then the same pair for Y (`Kill()` `:76819-76820`) — 8 draws,
//!   shard 0's four before shard 1's four, in the argument evaluation
//!   order. These are STATE-BEARING (they place AND velocity the shard),
//!   so they ride the pass stream INLINE in the pool's
//!   `special_bullet_kill` (the Lead wiring), not here.
//!
//! The death-burst dust/gore BODIES and their draws are SKIPPED with
//! their layers (the ai001_a/b/c dust-skip convention — the pool has no
//! dust/gore draw layer): the 283's three 10-dust-171 loops
//! (`:77530-77560`), the 284 confetti's 10 dust + 5 gore
//! (`:77598-77623`, purely visual — no state, no spawn, no damage), the
//! 286's 7 dust-31 + 6 dust-6 + 1 gore (`:77628-77646`) and the common
//! bullet arm's Item10 cue (`:77665`; its `HitTiles` dust `:77664` is
//! emitted on the pass stream by A04-0090 in `special_bullet_kill_dust`).
//! The 286 burst's
//! DAMAGE half draws only the per-NPC `DamageVar` the pool's boxed walk
//! already spends. This is the ai001 convention (NOT the
//! projectile_ai_misc draw-census convention, which keeps explicit
//! visual draws) — the Lead's chosen wiring for this family; recorded
//! in ANALYSIS "S1-P-i18 special bullets".
//!
//! ## Deliberate skips / stand-ins (ANALYSIS "S1-P-i18 special bullets")
//!
//! - Dust, gore, `Lighting`/`PlotTileLine` — no such layers in the pool
//!   (the ai001 convention; the 36 bounce and Kill-arm `HitTiles` dust
//!   rides the live pool since A04-0090). The 285 retarget's
//!   `netUpdate = true` (`:18606`) is written on the slot (A04-0166).
//!   The `Kill()` sound cues are
//!   skipped with the pool's death-hook sound convention
//!   (`moonlord_arrow_kill`); the 36 bounce's `SoundID.Item10` rides
//!   `wants_sound` (the legacy-Item facade carries it).
//! - `Projectile.appliesImmunityTimeOnSingleHits` (the 286's `:3788`)
//!   has no `ProjData` field: the pool's idStatic application gate reads
//!   a kind check (`max_penetrate != 1 || kind == EXPLODING_BULLET`) in
//!   both `damage_pve` and `damage_pve_boxed` — the Lead row note.
//! - The 283's `localAI[1] = -1f` write (`:77563`) has NO reader in the
//!   C# (the `== -1f` reader is aiStyle-10's `:12402` and other kinds'
//!   arms) — a verbatim dead write, ported for its shape.
//! - The 285 PvP Confused arm (`StatusPlayer` `:12064-12074`) — the port
//!   has no projectile-PVP layer (single-player); recorded, not ported.
//! - The 207's `Collision.CanHit` is the port's [`can_hit`] walk (the
//!   blaze acquisition precedent, ai001_c); the 285 re-target uses the
//!   shared [`find_target_with_line_of_sight`] (`:46443-46476`) with the
//!   slot's local-immunity row.
//! - The movement probe's blocked default arm (`:19869-19873`) adds the
//!   collision-clipped velocity (`:17865` TileCollision + `:17904-17906`
//!   SlopeCollision, the GetCollisionParams box) and the trailing
//!   `UpdatePosition` add (`:19878`/`:20466`) — A04-0079; the bounce arms
//!   integrate the reflected velocity on the bounce tick (the typhoon
//!   precedent).
//! - The 283 burst's `oldVelocity.ToRotation()` reads `p.vel` (the port
//!   has no `oldVelocity` field); the bullet RESTS its counter and flies
//!   straight, so `oldVelocity == velocity` at death — faithful for every
//!   reachable 283 (the Lead `venom_burst_spread` note).
//!
//! CODE-ONLY MODE: the witness tests at the bottom are WRITTEN NOT RUN
//! (no compiler invoked on this branch); every expected value is
//! hand-derived from the cited C# lines.

use glam::Vec2;
use tr_core::World;

use crate::npc::Npc;
use crate::projectile::{
    can_hit, chaseable, chaseable_held, find_target_with_line_of_sight, npc_center, Projectile,
    CHLOROPHYTE_BULLET, CRYSTAL_BULLET, CURSED_BULLET, EXPLODING_BULLET, GOLDEN_BULLET,
    HIGH_VELOCITY_BULLET, ICHOR_BULLET, METEOR_SHOT, NANO_BULLET, PARTY_BULLET, SILVER_BULLET,
    SPECIAL_BULLET_KINDS, VENOM_BULLET,
};

/// Whether this module owns the kind's aiStyle-1 arm. Disjoint from the
/// ai001 A/B/C kind lists, the riders, the frostmoon set and the
/// moon-lord set (the seam chains this gate after them).
pub(crate) fn covers(kind: u16) -> bool {
    SPECIAL_BULLET_KINDS.contains(&kind)
}

/// `AI_001`'s special-bullet body for one slot, in the C#'s own block
/// order. `npcs` is the pool's NPC slice (the 207 homing scan
/// `:57787-57828` and the 285 bounce re-target `:18600-18607`);
/// `local_immunity` is the slot's 256-entry local-NPC cooldown row (the
/// re-target's `localNPCImmunity[i] != 0` exclusion, `:46461-46464`).
/// Every early `Kill(); return` is the port's death convention
/// (`active = false`, `time_left = 0`) plus the `kill_time_left` capture
/// (`Kill()`'s `num`, `:71798`) the pool's death hooks read.
pub(crate) fn step(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    local_immunity: &[i32],
    // W4-d1 SEAL — the 981's `Next(6)` drip gate (`:57709`) is an EXPLICIT
    // call-site draw: it STAYS on the pass's `UpdateProjectiles` stream
    // (the W4-d1 falling/powder convention — the module's other kinds keep
    // their zero-draw census, the parameter is unread for them).
    rng: &mut dyn tr_core::loot::DropRng,
) {
    // W4-g63 — the dust-free scratch entry (the `ProjectilePool::update`
    // precedent): the witnesses below run the flight on a scratch pool;
    // the live sim threads the real pool through [`step_dust`].
    let mut dust = tr_core::particles::DustPool::new();
    let ctx = tr_core::particles::SpawnCtx {
        game_menu: false,
        game_paused: false,
        generating: false,
        screen_position: Vec2::ZERO,
        screen_size: Vec2::new(
            world.width as f32 * tr_core::TILE_PX,
            world.height as f32 * tr_core::TILE_PX,
        ),
        max_dust_to_draw: 6000,
    };
    // The caller's stream is threaded through: the 981's `Next(6)` drip
    // (`:57709`) is an explicit call-site draw on the pass stream, so the
    // scratch entry must not shadow it with a private stream.
    step_dust(p, world, npcs, local_immunity, rng, &mut dust, &ctx);
}

/// W4-g63 — the full step with the caller's `UpdateProjectiles` stream +
/// the live dust pool: the 207's `alpha < 170` 10-point trail
/// (`:57743-57756`) is RE-ARMED at the head of the homing block. Every
/// other kind's stream stays untouched (no emitter fires).
pub(crate) fn step_dust(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    local_immunity: &[i32],
    rng: &mut dyn tr_core::loot::DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // ---- 1. The hook group above the counter ------------------------------
    // `:56609-56620` — the 242 HighVelocity fade (the 302/438/462/592
    // siblings are other modules' kinds): `num109 = (float)Math.Sqrt(
    // vx*vx + vy*vy)` (a DOUBLE sqrt cast back to float), `alpha -=
    // (byte)((double)num109 * 0.9)` while positive, clamp 0. The C# byte
    // cast is an unchecked `conv.u1`: truncate toward zero, then wrap
    // modulo 256 — the `i64 as u8` pair below reproduces that (Rust's
    // direct `as u8` would saturate). Speeds stay under the ±16 clamp so
    // the product never wraps in practice (the RAY_GUNNER 438 precedent,
    // ai001_a).
    if p.kind == HIGH_VELOCITY_BULLET {
        let speed = ((p.vel.x * p.vel.x + p.vel.y * p.vel.y) as f64).sqrt() as f32;
        if p.alpha > 0 {
            p.alpha -= ((speed as f64 * 0.9) as i64 as u8) as i32;
        }
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }
    // `:56552-56583` — the shared `alpha -= 15` fade switch. Its case list
    // carries 36/89/104/279/283-287 (this module's kinds; 14/20/83/84/100/
    // 110/158-161/180/389 and the 576/577 pair are other modules' kinds):
    // `if (alpha > 0) alpha -= 15; if (alpha < 0) alpha = 0;`. All nine
    // rows spawn at alpha 255 (`projectile/data.rs` SetDefaults slices), so
    // the default `GetAlpha`'s `(255 - alpha)/255` darkens them in — without
    // this arm the bullets would draw fully transparent forever.
    if matches!(
        p.kind,
        METEOR_SHOT
            | CRYSTAL_BULLET
            | CURSED_BULLET
            | ICHOR_BULLET
            | VENOM_BULLET
            | PARTY_BULLET
            | NANO_BULLET
            | EXPLODING_BULLET
            | GOLDEN_BULLET
    ) {
        if p.alpha > 0 {
            p.alpha -= 15;
        }
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }

    // ---- 2. The flight counter (`:56908-57004`) ---------------------------
    // The `flag3 = false` list carries 36 (`:56915`), 89 (`:56921`), 104
    // (`:56924`), 242 (`:56932`), 279 (`:56938`), 283-287
    // (`:56939-56943`) and the 981 (`:56993`, W4-d1 SEAL) — they rest.
    // 207 is NOT on the list: it counts like an arrow (its homing block
    // consumes the gravity chain, so the generic `ai[0] >= 15f` arm never
    // fires for it either).
    if p.kind == CHLOROPHYTE_BULLET {
        p.ai[0] += 1.0;
    }

    // ---- 3. The hook group below the counter ------------------------------
    // WIRED — `:57709-57715`: the 981 SilverBullet drip. The gate
    // `type == 981 && Main.rand.Next(6) == 0` sits in the fade chain
    // BETWEEN the 265/355 arms (`:57673`, `:57691`) and the 357 trail (`:57716`);
    // the emitter re-draws the `Next(6)` gate and spawns the dust-279 body
    // (noLightEmittance + noGravity ×0.2) on the live pool.
    if p.kind == SILVER_BULLET {
        let mut d = crate::projectile_dust::ProjDust {
            pool: &mut *dust,
            ctx: dust_ctx,
            rng: &mut *rng,
        };
        crate::projectile_dust::ai001_silver_bullet_drip_981(p, world, &mut d);
    }
    // `:57741-57851` — the 207 Chlorophyte homing block (the 837 Book of
    // Skulls sibling is `ai_book_of_skulls`' kind). It sits in the C#'s
    // pre-gravity else-if chain (`:57741` `else if (type == 207 || type ==
    // 837)`), so a homing bullet NEVER reaches
    // the generic gravity arm — the steer replaces it.
    if p.kind == CHLOROPHYTE_BULLET {
        chlorophyte_homing(p, world, npcs, rng, dust, dust_ctx);
    }

    // ---- 4. The rotation tail + clamp -------------------------------------
    // `:58713-58716` — the default tail: `rotation = Atan2(vy, vx) +
    // 1.57f` (the literal 1.57, the C# spells the constant). No kind here
    // has a per-type rotation arm.
    p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
    // `:58718-58734` — `flag8` true (only 577 opts out), `flag4` false
    // (1006-only): just the +16 bound (slice A/C's exact-tail convention).
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }

    // ---- 5. The movement (the HandleMovement stand-in) --------------------
    move_bullet(p, world, npcs, local_immunity, rng, dust, dust_ctx);
}

/// `Projectile.cs:57791-57794` / `:57815-57821`: the 207 homing block's
/// NPC target point is `position + (width / 2, height / 2)` with the C#'s
/// INT division (an odd hitbox truncates: a 21-px-tall green slime gives
/// +10, not +10.5). The shared [`npc_center`] is the float
/// `Entity.Center` half and stays on the 285 re-target (`:18605`).
fn npc_center_int(n: &Npc) -> Vec2 {
    let (w, h) = n.size();
    Vec2::new(
        n.x + ((w as i32) / 2) as f32,
        n.y + ((h as i32) / 2) as f32,
    )
}

/// The 207's homing block (`Projectile.cs:57741-57851`), in the C#'s own
/// order: the trail-dust window (W4-g63 RE-ARMED, `:57743-57756`),
/// the speed latch, the alpha fade, the acquire scan, the held-target
/// validity check and the steer blend.
fn chlorophyte_homing(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    rng: &mut dyn tr_core::loot::DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:57743-57756` — W4-g63: the `alpha < 170` 10-point dust-75 trail
    // RE-ARMED (no explicit draws; the window reads the PRE-fade alpha,
    // the C# block sits above the `alpha -= 25` at `:57772`).
    if p.alpha < 170 {
        crate::projectile_trail_dust::chlorophyte_bullet_trail(
            &crate::projectile_trail_dust::TrailSlot::of(p),
            rng, dust, dust_ctx, world,
        );
    }
    // `:57765-57771` — `num185 = (float)Math.Sqrt(vx*vx + vy*vy)`; the
    // first tick latches `localAI[0]` to the launch speed (the steer
    // keeps THAT speed, not the current one).
    let launch = ((p.vel.x * p.vel.x + p.vel.y * p.vel.y) as f64).sqrt() as f32;
    if p.local_ai[0] == 0.0 {
        p.local_ai[0] = launch;
    }
    let speed = p.local_ai[0];
    // `:57772-57779` — `alpha -= 25` while positive, clamp 0.
    if p.alpha > 0 {
        p.alpha -= 25;
    }
    if p.alpha < 0 {
        p.alpha = 0;
    }
    // `:57780-57784` — the scan state: `num187/num188` the target centre
    // (seeded at the projectile's own position), `num189 = 300f` the
    // Manhattan range, `flag5` the found flag, `num190` the picked index.
    let cx = p.pos.x + p.w * 0.5;
    let cy = p.pos.y + p.h * 0.5;
    let mut tx = p.pos.x;
    let mut ty = p.pos.y;
    let mut best = 300.0f32;
    let mut found = false;
    // `:57785-57808` — the acquire scan, only while `ai[1] == 0f`: every
    // chaseable NPC inside the Manhattan 300 with a clear `Collision.
    // CanHit` line; the running minimum wins (a true nearest — the
    // earlier index keeps an exact tie: the strict `<` here mirrors the
    // C# `num196 < num191`, so an equal-distance LATER NPC never replaces
    // the current pick). The C# writes
    // `ai[1] = num192 + 1` AFTER the loop (`:57804-57807`) and resets
    // `flag5 = false` (`:57808`) — the held-target block below re-sets
    // it from the fresh lock, so the acquire tick DOES steer.
    if p.ai[1] == 0.0 {
        let mut picked = 0usize;
        for (i, n) in npcs.iter().enumerate() {
            if !chaseable(n) {
                continue;
            }
            let (nw, nh) = n.size();
            // `:57791-57794` — the NPC centre is `position + (width/2,
            // height/2)` with the C#'s INT division (an odd hitbox
            // truncates; e.g. a 21-px-tall scaled slime gives +10, not
            // +10.5). The projectile centre is its own `width * 0.5f`
            // float (`:57836` steer vector; 207's 4×4 row makes the scan's
            // `width / 2` identical).
            let nc = npc_center_int(n);
            let nx = nc.x;
            let ny = nc.y;
            let manhattan = (cx - nx).abs() + (cy - ny).abs();
            if manhattan < best && can_hit(world, cx, cy, 1.0, 1.0, n.x, n.y, nw, nh) {
                best = manhattan;
                tx = nx;
                ty = ny;
                found = true;
                picked = i;
            }
        }
        if found {
            // `:57806` — `ai[1] = num192 + 1` (the 1-based lock).
            p.ai[1] = (picked + 1) as f32;
        }
        // `:57808` — `flag5 = false`.
        found = false;
    }
    // `:57810-57828` — the held-target validity: `npc[ai[1]-1]` active
    // and `CanBeChasedBy(ignoreDontTakeDamage: true)` and
    // `!dontTakeDamage`. The C# `else` binds to that validity `if`, so the
    // lock (`ai[1]`) drops ONLY on an invalid NPC; a valid target that is
    // >= 1000 Manhattan away keeps the lock and simply does not steer this
    // tick (`flag5` stays false; it steers again inside 1000).
    if p.ai[1] > 0.0 {
        let idx = (p.ai[1] - 1.0) as usize;
        match npcs.get(idx) {
            Some(n) if chaseable_held(n) && !n.dont_take_damage => {
                // `:57815-57821` — the held target's centre is the same
                // INT-divided `width/2`, `height/2` (`npc_center_int`).
                let nc = npc_center_int(n);
                if (cx - nc.x).abs() + (cy - nc.y).abs() < 1000.0 {
                    found = true;
                    tx = nc.x;
                    ty = nc.y;
                }
            }
            _ => p.ai[1] = 0.0,
        }
    }
    // `:57829-57832` — `if (!this.friendly) flag5 = false`: a hostile
    // 207 never steers (the pool's friendly default is true).
    if !p.friendly {
        found = false;
    }
    // `:57833-57850` — the steer: the to-target direction at the LATCHED
    // speed, blended `(velocity * (num202 - 1) + d) / num202` with
    // `num202 = 8` (the 837 sibling uses 20 — not this kind).
    if found {
        let dx = tx - cx;
        let dy = ty - cy;
        // `:57835-57843` — `num201 = num198 / (float)Math.Sqrt(dx*dx + dy*dy)`
        // (the double sqrt). The C# divides UNGUARDED: an exactly
        // coincident centre yields infinity, `0 * infinity` then NaN in
        // both velocity components — the port keeps that same NaN so the
        // later out-of-world/NaN death guard sees the identical state
        // (no epsilon stand-in).
        let len = ((dx * dx + dy * dy) as f64).sqrt() as f32;
        let k = speed / len;
        let (dx, dy) = (dx * k, dy * k);
        p.vel.x = (p.vel.x * 7.0 + dx) / 8.0;
        p.vel.y = (p.vel.y * 7.0 + dy) / 8.0;
    }
}

/// The movement half — the port's per-axis destination-box probe (the
/// `ai_style1_flight` stand-in, `HandleMovement`'s default arm
/// `:19869-19873`) with the two bounce arms substituted: the 36's
/// one-bounce reflect (`:19297-19317`) and the 285's bounce + re-target
/// (`:18580-18608`). The C# `lastVelocity` is the PRE-collision velocity
/// (`:17601`); the port's probe reads the blocked axis the same way the
/// typhoon 409 arm does (projectile.rs `ai_typhoon`).
///
/// Wet ordering (C# `HandleMovement`): the wet arm (`:17626-17669`)
/// resolves `TileCollision` and the pre-bounce `wetVelocity` BEFORE the
/// type bounce arms rewrite `velocity` (`:19297-19317` / `:18580-18608`),
/// and `UpdatePosition` integrates that stored `wetVelocity`
/// (`:20460-20463`); dry ticks integrate the post-bounce `velocity`
/// (`:20464-20466`). So on a wet blocked tick the wet step runs first
/// (write-back + displacement), the bounce only rewrites `p.vel` for the
/// following ticks, and the killing bounce returns before `UpdatePosition`
/// (`:18589-18590`). A04-0090 — the 36 bounce's `Collision.HitTiles` dust
/// (`:19301`) rides `rng`/`dust`/`dust_ctx` (the caller's live pass stream).
fn move_bullet(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    local_immunity: &[i32],
    rng: &mut dyn tr_core::loot::DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    if !p.tile_collide {
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        return;
    }
    // A05 C0426 — the dry METEOR_SHOT uses the real `HandleMovement` dry
    // collision (`:17865` `TileCollision` + `:17904-17906` `SlopeCollision`
    // over the `GetCollisionParams` box) instead of the coarse per-axis
    // `collides_rect` probe: the type-36 arm decides the bounce from the
    // CLIPPED velocity (`velocity != lastVelocity`, `:19304-19311`) and
    // passes that clipped velocity to `Collision.HitTiles` (`:19301`).
    if p.kind == METEOR_SHOT && !p.wet {
        let last = p.vel;
        let (cw, ch, ox, oy) = p.collision_params();
        let tc = crate::collision::tile_collision(
            world,
            [p.pos.x + ox, p.pos.y + oy],
            [last.x, last.y],
            cw,
            ch,
            true,
            true,
        );
        let sc = crate::collision::slope_collision(
            world,
            [p.pos.x + ox, p.pos.y + oy],
            tc.vel,
            cw,
            ch,
            true,
        );
        let clipped = Vec2::new(sc.vel[0], sc.vel[1]);
        if clipped == last {
            // `flag` stays false (`:17912-17915`): no type-36 arm, just the
            // `UpdatePosition` integrate of the unchanged velocity.
            p.pos += last;
            return;
        }
        if p.penetrate > 1 {
            // `:19301` — `Collision.HitTiles(position, velocity, width,
            // height)` with the CLIPPED velocity, BEFORE the Item10 cue.
            let mut gen_rng = tr_core::UnifiedRandom::new(0);
            crate::projectile_ai_boulder::hit_tiles_dust(
                world,
                p.pos,
                clipped,
                p.w as i32,
                p.h as i32,
                rng,
                &mut gen_rng,
                dust,
                dust_ctx,
            );
            p.wants_sound = Some((2, 10, p.pos.x, p.pos.y, 0.0, 1.0));
            p.penetrate -= 1;
            p.vel = clipped;
            if clipped.x != last.x {
                p.vel.x = -last.x;
            }
            if clipped.y != last.y {
                p.vel.y = -last.y;
            }
            // `UpdatePosition`'s dry integrate of the post-bounce velocity.
            p.pos += p.vel;
        } else {
            // `:19313-19316` — penetrate <= 1: `Kill()` only; the trailing
            // `UpdatePosition` (`:20466`) still adds the clipped velocity once.
            kill(p);
            p.pos += clipped;
        }
        return;
    }
    let last = p.vel;
    let nx = p.pos.x + p.vel.x;
    let ny = p.pos.y + p.vel.y;
    let hit_x = crate::player::collides_rect(world, nx, p.pos.y, p.w, p.h);
    let hit_y = crate::player::collides_rect(world, p.pos.x, ny, p.w, p.h);
    if !hit_x && !hit_y {
        // S1-P-i57 — the unblocked move rides `:20460-20467`'s wet swap
        // (`wet_velocity_mut`: TileCollision + the `:17626-17669` drag).
        let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
        p.pos += wet_disp;
        return;
    }
    // `:17626-17669` — the wet arm runs BEFORE the bounce arms
    // (`:19297-19317` / `:18580-18608`) rewrite `velocity`; the
    // displacement is the pre-bounce `wetVelocity` `UpdatePosition`
    // integrates (`:20460-20463`). `None` (dry) ⇒ the arms integrate the
    // post-bounce `velocity` (`:20464-20466`).
    let wet_disp = if p.wet {
        Some(crate::projectile_wet::wet_velocity_mut(p, world))
    } else {
        None
    };
    match p.kind {
        // `:19297-19317` — the MeteorShot bounce (WET ticks only: the dry path
        // returned above). `wet_velocity_mut` already wrote the clipped
        // `TileCollision`/`SlopeCollision` velocity into `p.vel`, matching the
        // C# `velocity` the type arm reads; at `penetrate <= 1` it dies.
        // `Collision.HitTiles` (`:19301`) runs BEFORE the `SoundID.Item10`
        // (`:19302`) cue (A04-0090).
        METEOR_SHOT => {
            let clipped = p.vel;
            if clipped == last {
                // No collision change → C# `flag` is false, the arm is skipped.
                match wet_disp {
                    Some(d) => p.pos += d,
                    None => p.pos += last,
                }
                return;
            }
            if p.penetrate > 1 {
                let mut gen_rng = tr_core::UnifiedRandom::new(0);
                crate::projectile_ai_boulder::hit_tiles_dust(
                    world,
                    p.pos,
                    clipped,
                    p.w as i32,
                    p.h as i32,
                    rng,
                    &mut gen_rng,
                    dust,
                    dust_ctx,
                );
                p.wants_sound = Some((2, 10, p.pos.x, p.pos.y, 0.0, 1.0));
                p.penetrate -= 1;
                if clipped.x != last.x {
                    p.vel.x = -last.x;
                }
                if clipped.y != last.y {
                    p.vel.y = -last.y;
                }
                // The bounce tick's integrate: the pre-bounce wet
                // displacement while wet, else the post-bounce velocity
                // (`UpdatePosition` `:20460-20467`).
                match wet_disp {
                    Some(d) => p.pos += d,
                    None => p.pos += p.vel,
                }
            } else {
                // `:19313-19316` — penetrate <= 1: `Kill()` only (no
                // `position += velocity` in this arm); the trailing
                // `UpdatePosition` (`:19878` → `:20460-20467`) still adds the
                // wet arm's `wetVelocity` (A04-0079).
                match wet_disp {
                    Some(d) => {
                        kill(p);
                        p.pos += d;
                    }
                    None => {
                        kill(p);
                        p.pos += clipped;
                    }
                }
            }
        }
        // `:18580-18608` — the NanoBullet bounce: `ai[1]++`; the FIRST
        // bounce (`ai[1] == 1f`) scales the damage ×0.66 (the `(int)`
        // truncation); the SECOND (`ai[1] >= 2f`) kills BEFORE the
        // reflect. The reflect is full-strength on each blocked axis,
        // then `FindTargetWithLineOfSight()` (the 800f default,
        // `:46443-46476`) re-aims the velocity at the nearest chaseable
        // NPC with a clear line and no local immunity — the speed
        // survives (`DirectionTo(...).SafeNormalize(-UnitY) *
        // velocity.Length()`).
        NANO_BULLET => {
            p.ai[1] += 1.0;
            if p.ai[1] == 1.0 {
                p.damage = (p.damage as f32 * 0.66) as i32;
            }
            if p.ai[1] >= 2.0 {
                kill(p);
                return;
            }
            if hit_x {
                p.vel.x = -last.x;
            }
            if hit_y {
                p.vel.y = -last.y;
            }
            let target = find_target_with_line_of_sight(
                world,
                npcs,
                p.pos,
                p.w,
                p.h,
                800.0,
                local_immunity,
            );
            if target != -1 {
                let tc = npc_center(&npcs[target as usize]);
                let c = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
                let speed = p.vel.length();
                let dir = tc - c;
                // `SafeNormalize(-Vector2.UnitY)` (`:18605`): a zero
                // delta (the centre exactly on the NPC) falls back to
                // (0, -1).
                let dir = if dir == Vec2::ZERO {
                    Vec2::new(0.0, -1.0)
                } else {
                    dir.normalize()
                };
                p.vel = dir * speed;
                // A04-0166 / `Projectile.cs:18606` — `netUpdate = true`:
                // the re-aimed bounce velocity is flagged for sync.
                p.net_update = true;
            }
            // S1-P-i57 — the bounce-tick integrate: the pre-bounce wet
            // displacement while wet, else the post-bounce velocity
            // (`:20460-20467`).
            match wet_disp {
                Some(d) => p.pos += d,
                None => p.pos += p.vel,
            }
        }
        // Every other special bullet takes the generic kill-on-tile default
        // arm (`:19869-19873`). A04-0079 — the default arm adds the
        // collision-clipped velocity (`:17865` TileCollision + `:17904-17906`
        // SlopeCollision, the GetCollisionParams box) and the trailing
        // `UpdatePosition` (`:19878` → `:20460-20467`) adds it again; wet
        // folds the wet arm's write-back `p.vel` (the clipped residual) with
        // the stored `wetVelocity`.
        _ => {
            if let Some(d) = wet_disp {
                p.pos += p.vel;
                kill(p);
                p.pos += d;
            } else {
                let (cw, ch, ox, oy) = p.collision_params();
                let tc = crate::collision::tile_collision(
                    world,
                    [p.pos.x + ox, p.pos.y + oy],
                    [last.x, last.y],
                    cw,
                    ch,
                    true,
                    true,
                );
                let sc = crate::collision::slope_collision(
                    world,
                    [p.pos.x + ox, p.pos.y + oy],
                    tc.vel,
                    cw,
                    ch,
                    true,
                );
                let clipped = Vec2::new(sc.vel[0], sc.vel[1]);
                p.pos += clipped;
                kill(p);
                p.pos += clipped;
            }
        }
    }
}

/// The port's death convention plus `Kill()`'s `num = timeLeft` capture
/// (`:71798`, taken BEFORE the `:71799` zeroing) — the pool's death
/// hooks read `kill_time_left`.
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `StatusNPC`'s special-bullet debuff arms (`Projectile.cs:11475-11489`
/// + `:11605-11617`), called from `damage_pve`'s
/// `special_bullet_status_npc` at the StatusNPC position (`:13561` —
/// BEFORE `StrikeNPC` `:13630`). The C# order: the 287 Midas and the 285
/// Confused roll are standalone `if`s ABOVE the else-if chain; the
/// 104/279/283 arms are chain members (mutually exclusive — one kind
/// hits one arm).
///
/// RNG: the 285's `Main.rand.Next(3) == 0` (`:11481`) is ONE draw per
/// landed hit on the pass's `UpdateProjectiles` stream — 180 ticks on a
/// zero, 60 otherwise. Every other arm here is draw-free.
pub(crate) fn bullet_on_hit_debuffs(
    kind: u16,
    npc: &mut Npc,
    rng: &mut dyn tr_core::loot::DropRng,
) {
    // `:11475-11478` — GoldenBullet: Midas 72, 120 ticks.
    if kind == GOLDEN_BULLET {
        npc.buffs.add_buff(72, 120);
    }
    // `:11479-11489` — NanoBullet: Confused 31, `Next(3) == 0` → 180
    // else 60.
    if kind == NANO_BULLET {
        if rng.next_range(0, 3) == 0 {
            npc.buffs.add_buff(31, 180);
        } else {
            npc.buffs.add_buff(31, 60);
        }
    }
    // The else-if chain (`:11605-11617`) — the ported members only (the
    // 95/103/482, 278/280 and 282 siblings are unported kinds).
    if kind == CURSED_BULLET {
        // `:11605-11608` — CursedInferno 39, 420 ticks.
        npc.buffs.add_buff(39, 420);
    } else if kind == ICHOR_BULLET {
        // `:11609-11612` — Ichor 69, 600 ticks.
        npc.buffs.add_buff(69, 600);
    } else if kind == VENOM_BULLET {
        // `:11613-11617` — Venom 70 (600) + PotentAcid 395 (120).
        npc.buffs.add_buff(70, 600);
        npc.buffs.add_buff(395, 120);
    }
}

/// The 283 VenomBullet's death-burst debuff spread (`StatusNPC` called
/// from the burst's three `Damage()` walks through the
/// `type == 283 && !active` early arm, `Projectile.cs:12762-12766`): the
/// hit NPC takes Venom 70 (600) + PotentAcid 395 (120) and NOTHING else
/// — the early return skips the strike, the crit/variance rolls and the
/// rest of StatusNPC. Draw-free (the pool's `venom_spread_walk` calls it
/// directly, NOT through `bullet_on_hit_debuffs`, so no 285-style roll).
pub(crate) fn venom_burst_debuffs(npc: &mut Npc) {
    npc.buffs.add_buff(70, 600);
    npc.buffs.add_buff(395, 120);
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value below is hand-derived from the cited C# lines;
// the RNG-order argument mirrors the kept draws on a clone stream.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::{Npc, SlimeVariant};
    use crate::projectile::{
        proj_data, FlailInputs, ProjectilePool, YoyoInputs, CRYSTAL_BULLET, CRYSTAL_SHARD,
        EXPLODING_BULLET, MUSKET_BALL, PARTY_BULLET,
    };
    use tr_core::tile_light::FastRandom;
    use tr_core::{World, TILE_PX};

    /// A tile-free world: the flight witnesses run in open air.
    fn world() -> World {
        World::new("t".into(), 512, 64)
    }

    /// A slot carrying its `SetDefaults` row slice, spawned at (160, 160)
    /// with the given velocity. Field-by-field on `Default` — the struct
    /// has private bookkeeping fields (E0451 outside projectile.rs).
    fn proj(kind: u16, vx: f32, vy: f32) -> Projectile {
        let d = proj_data(kind).expect("the Lead-staged row");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(10.0 * TILE_PX, 10.0 * TILE_PX);
        p.vel = Vec2::new(vx, vy);
        p.w = d.w;
        p.h = d.h;
        p.tile_collide = d.tile_collide;
        p.alpha = d.alpha;
        p.scale = d.scale;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.max_penetrate = d.penetrate;
        p.extra_updates = d.extra_updates;
        p.uses_local_immunity = d.uses_local_immunity;
        p.local_hit_cooldown = d.local_hit_cooldown;
        p.uses_id_static_immunity = d.uses_id_static_immunity;
        p.id_static_hit_cooldown = d.id_static_hit_cooldown;
        p
    }

    fn step_pool(pool: &mut ProjectilePool, w: &mut World, npcs: &mut [Npc]) {
        let mut rng = FastRandom::new(7);
        pool.update(
            w,
            npcs,
            None,
            None,
            None,
            YoyoInputs::default(),
            FlailInputs::default(),
            &mut rng,
            0,
            false,
        );
    }

    /// The witness step wrapper — W4-d1 SEAL widened `step` with the
    /// pass's rng (the 981 drip gate). Of the twelve S1-P-i18 kinds only
    /// the 981 drip (one `Next(6)`) and the 207's `alpha < 170` trail dust
    /// spend draws on it; every other kind is draw-free, and both drawing
    /// kinds run on a per-call `FastRandom::new(7)` here, so every
    /// pre-existing witness stays byte-identical.
    fn step(p: &mut Projectile, w: &World, npcs: &[Npc], imm: &[i32]) {
        super::step(p, w, npcs, imm, &mut FastRandom::new(7));
    }

    /// A chaseable blue slime at the given centre (defense 0 so the
    /// damage witnesses read the raw strike).
    fn slime(cx: f32, cy: f32) -> Npc {
        let mut n = Npc::spawn_slime_sky(cx, cy, SlimeVariant::Blue);
        n.defense_override = Some(0);
        n
    }

    /// The Lead-staged rows are the verbatim `SetDefaults` slices
    /// (`Projectile.cs:1211-1226` 36 / `:1746-1759` 89 / `:1946-1959` 104 /
    /// `:2982-2995` 207 / `:3272-3288` 242 / `:3684-3697` 279 /
    /// `:3733-3746` 283 / `:3747-3760` 284 / `:3761-3774` 285 /
    /// `:3775-3791` 286 / `:3792-3805` 287 / `:9394-9407` 981).
    #[test]
    fn s1_p_i18_the_rows_are_verbatim() {
        let m = proj_data(METEOR_SHOT).unwrap();
        // F455 c1857: post-scale box `(int)(4 * 1.4) = 5` (`Projectile.cs:10727-10728`).
        assert_eq!((m.w, m.h, m.ai_style, m.penetrate), (5.0, 5.0, 1, 2));
        assert_eq!((m.time_left, m.extra_updates), (600, 1));
        assert!(m.uses_local_immunity);
        assert_eq!(m.local_hit_cooldown, 7);
        assert_eq!((m.alpha, m.scale), (255, 1.4));
        let c = proj_data(CRYSTAL_BULLET).unwrap();
        assert_eq!((c.penetrate, c.extra_updates, c.scale), (1, 1, 1.2));
        let s = proj_data(CRYSTAL_SHARD).unwrap();
        // F455 c1857: post-scale box `(int)(6 * 1.2) = 7` (`Projectile.cs:10727-10728`).
        assert_eq!((s.w, s.h, s.ai_style), (7.0, 7.0, 24));
        assert!(!s.tile_collide);
        assert_eq!((s.alpha, s.scale), (50, 1.2));
        let cb = proj_data(CURSED_BULLET).unwrap();
        assert_eq!((cb.extra_updates, cb.scale), (2, 1.2));
        let ch = proj_data(CHLOROPHYTE_BULLET).unwrap();
        assert_eq!((ch.extra_updates, ch.scale), (2, 1.2));
        let hv = proj_data(HIGH_VELOCITY_BULLET).unwrap();
        assert_eq!((hv.penetrate, hv.extra_updates), (3, 7));
        assert_eq!(hv.scale, 1.18);
        assert!(hv.ignore_water);
        assert!(hv.uses_local_immunity);
        assert_eq!(hv.local_hit_cooldown, -1);
        let ic = proj_data(ICHOR_BULLET).unwrap();
        assert_eq!(ic.scale, 1.25);
        let v = proj_data(VENOM_BULLET).unwrap();
        assert_eq!(v.scale, 1.25);
        let pa = proj_data(PARTY_BULLET).unwrap();
        assert_eq!(pa.scale, 1.3);
        let na = proj_data(NANO_BULLET).unwrap();
        assert_eq!(na.scale, 1.3);
        let ex = proj_data(EXPLODING_BULLET).unwrap();
        assert!(ex.uses_id_static_immunity);
        assert_eq!(ex.id_static_hit_cooldown, 60);
        assert_eq!(ex.scale, 1.3);
        let g = proj_data(GOLDEN_BULLET).unwrap();
        assert_eq!(g.scale, 1.3);
    }

    /// The gate claims ONLY the eleven aiStyle-1 specials — never the
    /// ai001 A/B/C kinds, the riders, the moon-lord set, the 90 shard
    /// (aiStyle 24) or the plain musket ball.
    #[test]
    fn s1_p_i18_the_gate_is_disjoint() {
        for k in [1u16, 14, 81, 98, 184, 259, 270, 325, 389, 436, 438, 449,
                  462, 581, 601, 622, 680, 686, 962, 980, 110, 275, 276,
                  634, 635, 645, 662, 675, 685, 20, 88, 355, 660, 837,
                  638, 639, 640, 90] {
            assert!(!covers(k), "kind {k} belongs to another arm");
        }
        for k in SPECIAL_BULLET_KINDS {
            assert!(covers(k));
        }
    }

    /// The resting counters (`:56908-56943`): 36/89/104/242/279/283-287
    /// hold `ai[0]` at 0; the 207 counts (`:57001-57004`, not on the
    /// list). One sub-step at (2, 0) in open air.
    #[test]
    fn s1_p_i18_the_counters_rest_except_the_chlorophyte() {
        let w = world();
        for k in [METEOR_SHOT, CRYSTAL_BULLET, CURSED_BULLET, HIGH_VELOCITY_BULLET,
                  ICHOR_BULLET, VENOM_BULLET, PARTY_BULLET, NANO_BULLET,
                  EXPLODING_BULLET, GOLDEN_BULLET] {
            let mut p = proj(k, 2.0, 0.0);
            step(&mut p, &w, &[], &[0; 256]);
            assert_eq!(p.ai[0], 0.0, "kind {k} rests");
            assert_eq!(p.vel.y, 0.0, "no gravity — the generic arm is unreachable");
        }
        let mut ch = proj(CHLOROPHYTE_BULLET, 2.0, 0.0);
        step(&mut ch, &w, &[], &[0; 256]);
        assert_eq!(ch.ai[0], 1.0, "the 207 counts");
        assert_eq!(ch.vel.y, 0.0, "the homing block consumes the gravity chain");
    }

    /// The 242 fade (`:56609-56620`): speed 10 → `(byte)(10.0 * 0.9)` = 9
    /// per sub-step; 255 → 246 after one. The floor clamps at 0.
    #[test]
    fn s1_p_i18_the_high_velocity_fades_by_the_truncated_speed_product() {
        let w = world();
        let mut p = proj(HIGH_VELOCITY_BULLET, 10.0, 0.0);
        step(&mut p, &w, &[], &[0; 256]);
        assert_eq!(p.alpha, 246);
        p.vel = Vec2::ZERO;
        step(&mut p, &w, &[], &[0; 256]);
        assert_eq!(p.alpha, 246, "speed 0 → no fade");
        p.vel = Vec2::new(10.0, 0.0);
        p.alpha = 2;
        step(&mut p, &w, &[], &[0; 256]);
        assert_eq!(p.alpha, 0, "the floor clamps");
    }

    /// The 207 acquire (`:57785-57808`): a chaseable NPC inside the
    /// Manhattan 300 with a clear line latches `ai[1] = index + 1`; the
    /// latch tick steers through the held block (`:57810-57849`) at the
    /// LATCHED speed (`localAI[0]`), blend `(v * 7 + d) / 8`.
    #[test]
    fn s1_p_i18_the_chlorophyte_acquires_and_steers() {
        let w = world();
        // The bullet at (160, 160) with the 4×4 box → centre (162, 162),
        // flying +x at 4; the slime centre at (162, 260) — Manhattan 98
        // < 300, straight below.
        let mut n = slime(162.0, 260.0);
        let (nw, nh) = n.size();
        n.x = 162.0 - nw * 0.5;
        n.y = 260.0 - nh * 0.5;
        let mut p = proj(CHLOROPHYTE_BULLET, 4.0, 0.0);
        step(&mut p, &w, std::slice::from_ref(&n), &[0; 256]);
        assert_eq!(p.ai[1], 1.0, "the 1-based lock");
        assert_eq!(p.local_ai[0], 4.0, "the latched launch speed");
        assert_eq!(p.alpha, 230, "the fade 25");
        // The steer: d = (0, 4) (the to-target direction at speed 4);
        // vel = ((4*7 + 0)/8, (0*7 + 4)/8) = (3.5, 0.5).
        assert!((p.vel.x - 3.5).abs() < 1e-5, "vx {}", p.vel.x);
        assert!((p.vel.y - 0.5).abs() < 1e-5, "vy {}", p.vel.y);
        // The second tick keeps the lock (no re-scan) and keeps blending.
        step(&mut p, &w, std::slice::from_ref(&n), &[0; 256]);
        assert_eq!(p.ai[1], 1.0);
        assert!(p.vel.y > 0.5, "the blend keeps turning down");
    }

    /// The 207 target centre is the C#'s INT-divided `width / 2`
    /// (`Projectile.cs:57791-57794`): an odd hitbox truncates. A 9×7
    /// slime at (200, 200) targets (204, 203) — not the float `Entity.Center`
    /// (204.5, 203.5) — so the steer reads dx = 42, dy = 41.
    #[test]
    fn s1_p_i18_the_chlorophyte_uses_the_truncated_int_npc_centre() {
        let w = world();
        let mut n = slime(0.0, 0.0);
        n.size_override = Some((9.0, 7.0));
        n.x = 200.0;
        n.y = 200.0;
        let mut p = proj(CHLOROPHYTE_BULLET, 4.0, 0.0);
        step(&mut p, &w, std::slice::from_ref(&n), &[0; 256]);
        assert_eq!(p.ai[1], 1.0, "the target is inside the Manhattan 300");
        let len = ((42.0f32 * 42.0 + 41.0 * 41.0) as f64).sqrt() as f32;
        let k = 4.0 / len;
        assert!((p.vel.x - (28.0 + 42.0 * k) / 8.0).abs() < 1e-5, "vx {}", p.vel.x);
        assert!((p.vel.y - (41.0 * k) / 8.0).abs() < 1e-5, "vy {}", p.vel.y);
        // The helper itself: (9 / 2, 7 / 2) = (4, 3), truncated.
        assert_eq!(npc_center_int(&n), Vec2::new(204.0, 203.0));
    }

    /// The 207 lock drop (`:57824-57827`): a `dontTakeDamage` target
    /// clears `ai[1]` and the shot flies straight again.
    #[test]
    fn s1_p_i18_the_chlorophyte_drops_a_shielded_lock() {
        let w = world();
        let mut n = slime(162.0, 260.0);
        let (nw, nh) = n.size();
        n.x = 162.0 - nw * 0.5;
        n.y = 260.0 - nh * 0.5;
        let mut p = proj(CHLOROPHYTE_BULLET, 4.0, 0.0);
        step(&mut p, &w, std::slice::from_ref(&n), &[0; 256]);
        assert_eq!(p.ai[1], 1.0);
        n.dont_take_damage = true;
        let vx = p.vel.x;
        step(&mut p, &w, std::slice::from_ref(&n), &[0; 256]);
        assert_eq!(p.ai[1], 0.0, "the lock drops");
        assert_eq!(p.vel.x, vx, "no steer without a lock");
    }

    /// The 36 bounce (`:19297-19317`): penetrate 2 → the first blocked
    /// move reflects the blocked axis at full strength, spends one
    /// penetrate and queues Item10; the second blocked move kills.
    #[test]
    fn s1_p_i18_the_meteor_bounces_once_then_dies() {
        let mut w = world();
        // A wall at tile x = 12 (px 192): the 4-wide bullet at 186 flies
        // 4 px into it on the first sub-step.
        for y in 8..14 {
            let i = w.index(12, y);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = proj(METEOR_SHOT, 4.0, 0.0);
        p.pos = Vec2::new(186.0, 160.0);
        step(&mut p, &w, &[], &[0; 256]);
        assert!(p.active, "the first bounce lives");
        assert_eq!(p.penetrate, 1, "one penetrate spent");
        assert_eq!(p.vel.x, -4.0, "the full-strength reflect");
        assert_eq!(p.wants_sound, Some((2, 10, 186.0, 160.0, 0.0, 1.0)));
        // Fly back left into a second wall at tile x = 10 (px 160..176):
        // the 5x5 box at 178..183 is 2 px clear of the wall and its -4
        // destination 174..179 overlaps it (TileCollision clips to -2).
        for y in 8..14 {
            let i = w.index(10, y);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        p.pos = Vec2::new(178.0, 160.0);
        p.wants_sound = None;
        step(&mut p, &w, &[], &[0; 256]);
        assert!(!p.active, "penetrate 1 → the second blocked move kills");
        assert_eq!(p.time_left, 0);
    }

    /// The 285 bounce (`:18580-18608`): the first bounce scales the
    /// damage ×0.66 (`(int)` truncation: 100 → 66), reflects and
    /// re-targets; the second kills BEFORE the reflect.
    #[test]
    fn s1_p_i18_the_nano_bounces_once_with_the_066_scale() {
        let mut w = world();
        for y in 8..14 {
            let i = w.index(12, y);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = proj(NANO_BULLET, 4.0, 0.0);
        p.pos = Vec2::new(186.0, 160.0);
        p.damage = 100;
        step(&mut p, &w, &[], &[0; 256]);
        assert!(p.active);
        assert_eq!(p.ai[1], 1.0);
        assert_eq!(p.damage, 66, "`(int)(100 * 0.66f)`");
        assert_eq!(p.vel.x, -4.0, "the reflect (no target in range)");
        // The second blocked move: ai[1] → 2 → Kill BEFORE the reflect.
        for y in 8..14 {
            let i = w.index(10, y);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        p.pos = Vec2::new(162.0, 160.0);
        step(&mut p, &w, &[], &[0; 256]);
        assert!(!p.active, "the second bounce kills");
        assert_eq!(p.damage, 66, "no second scale");
    }

    /// The 285 re-target (`:18600-18607` + `:46443-46476`): a chaseable
    /// NPC inside the Euclidean 800 with a clear line re-aims the
    /// reflected velocity at it, the speed surviving.
    #[test]
    fn s1_p_i18_the_nano_retargets_after_the_bounce() {
        let mut w = world();
        for y in 8..14 {
            let i = w.index(12, y);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        // The slime centre at (188, 260): below the bounce point, inside
        // 800, clear line (the wall is at x = 192, the NPC at 188).
        let mut n = slime(188.0, 260.0);
        let (nw, nh) = n.size();
        n.x = 188.0 - nw * 0.5;
        n.y = 260.0 - nh * 0.5;
        let mut p = proj(NANO_BULLET, 4.0, 0.0);
        p.pos = Vec2::new(186.0, 160.0);
        step(&mut p, &w, std::slice::from_ref(&n), &[0; 256]);
        assert!(p.active);
        // The reflected (-4, 0) re-aims at the slime centre (188, 260) from
        // the post-set-defaults box centre (188.5, 162.5): the NANO_BULLET
        // row is the 5x5 box `(int)(4 * 1.3)` (`Projectile.cs:10727-10728`,
        // `:3761-3774`), so the direction is (-0.5, 97.5) normalized x 4.
        let want = Vec2::new(-0.5, 97.5).normalize() * 4.0;
        assert!((p.vel.x - want.x).abs() < 1e-4, "vx {} want {}", p.vel.x, want.x);
        assert!((p.vel.y - want.y).abs() < 1e-4, "vy {} want {}", p.vel.y, want.y);
        assert!((p.vel.length() - 4.0).abs() < 1e-4, "the speed survives");
    }

    /// The on-hit debuffs (`StatusNPC` `:11475-11489` + `:11605-11617`):
    /// the durations and the 285's one-draw Confused roll. The roll is
    /// mirrored on a clone stream — the raw value pins the branch.
    #[test]
    fn s1_p_i18_the_on_hit_debuffs_carry_their_durations() {
        let mut rng = FastRandom::new(7);
        let mut n = slime(160.0, 160.0);
        bullet_on_hit_debuffs(GOLDEN_BULLET, &mut n, &mut rng);
        assert!(n.buffs.has_buff(72), "Midas");
        assert_eq!(n.buffs.buff_time_of(72), 120);
        let mut n = slime(160.0, 160.0);
        bullet_on_hit_debuffs(CURSED_BULLET, &mut n, &mut rng);
        assert!(n.buffs.has_buff(39), "CursedInferno");
        assert_eq!(n.buffs.buff_time_of(39), 420);
        let mut n = slime(160.0, 160.0);
        bullet_on_hit_debuffs(ICHOR_BULLET, &mut n, &mut rng);
        assert!(n.buffs.has_buff(69), "Ichor");
        assert_eq!(n.buffs.buff_time_of(69), 600);
        let mut n = slime(160.0, 160.0);
        bullet_on_hit_debuffs(VENOM_BULLET, &mut n, &mut rng);
        assert!(n.buffs.has_buff(70), "Venom");
        assert_eq!(n.buffs.buff_time_of(70), 600);
        assert!(n.buffs.has_buff(395), "PotentAcid");
        assert_eq!(n.buffs.buff_time_of(395), 120);
        // The 285: ONE Next(3) draw per hit — mirror it on a clone and
        // pin the branch the raw value selects.
        let mut mirror = FastRandom::new(7);
        let raw = mirror.next_range(0, 3);
        let mut n = slime(160.0, 160.0);
        bullet_on_hit_debuffs(NANO_BULLET, &mut n, &mut rng);
        assert!(n.buffs.has_buff(31), "Confused either way");
        assert_eq!(
            n.buffs.buff_time_of(31),
            if raw == 0 { 180 } else { 60 },
            "the roll's branch"
        );
        // A non-special kind draws nothing and applies nothing.
        let mut n = slime(160.0, 160.0);
        bullet_on_hit_debuffs(MUSKET_BALL, &mut n, &mut rng);
        assert!(!n.buffs.has_buff(31));
    }

    /// The 283 burst spread (`:12762-12766` → StatusNPC): Venom +
    /// PotentAcid only, draw-free.
    #[test]
    fn s1_p_i18_the_venom_burst_spreads_both_debuffs() {
        let mut n = slime(160.0, 160.0);
        venom_burst_debuffs(&mut n);
        assert!(n.buffs.has_buff(70));
        assert_eq!(n.buffs.buff_time_of(70), 600);
        assert!(n.buffs.has_buff(395));
        assert_eq!(n.buffs.buff_time_of(395), 120);
        assert!(
            !n.buffs.has_buff(31),
            "no Confused — the early arm is Venom-only"
        );
    }

    /// The pool seam: a special bullet takes the new arm through the
    /// dispatch (the 242 fade rides), the plain musket ball keeps slice
    /// A's resting-counter flight byte-identical.
    #[test]
    fn s1_p_i18_the_seam_chains_after_the_other_arms() {
        let mut w = world();
        let mut pool = ProjectilePool::new();
        pool.spawn_with_data(HIGH_VELOCITY_BULLET, 160.0, 160.0, 10.0, 0.0, 200, 0.0);
        step_pool(&mut pool, &mut w, &mut []);
        // extraUpdates 7 → 8 sub-steps; the fade spends 9 each: 255 − 72.
        assert_eq!(pool.slots()[0].alpha, 183, "the seam routed 242 here");
        assert_eq!(pool.slots()[0].ai[0], 0.0, "the counter rests");

        let mut musket = ProjectilePool::new();
        musket.spawn_with_data(MUSKET_BALL, 160.0, 160.0, 2.0, 0.0, 200, 0.0);
        let mut w = world();
        for _ in 0..30 {
            step_pool(&mut musket, &mut w, &mut []);
        }
        assert_eq!(musket.slots()[0].ai[0], 0.0, "slice A still owns 14");
        assert_eq!(musket.slots()[0].vel.y, 0.0);
    }

    // ---- W4-d1 SEAL: the 981 SilverBullet (the e3/d75-flagged row) --------

    /// The scripted stream (the w4_d1_falling_block_tests shape): records
    /// every `(min, max)` draw, replays the roll list.
    struct Script {
        rolls: Vec<i32>,
        draws: Vec<(i32, i32)>,
    }
    impl tr_core::loot::DropRng for Script {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            if self.rolls.is_empty() { max - 1 } else { self.rolls.remove(0) }
        }
        fn next_float(&mut self) -> f32 { 0.5 }
    }

    /// The 981 row (`Projectile.cs:9394-9407`): 4x4, aiStyle 1, friendly,
    /// penetrate 1, light 0.5, alpha 255, scale 1.2, timeLeft 600, ranged,
    /// extraUpdates 1; the stock tileCollide true stands. WRITTEN NOT RUN.
    #[test]
    fn w4_d1_the_silver_bullet_row_matches_set_defaults() {
        let d = proj_data(SILVER_BULLET).expect("the 981 row");
        assert_eq!((d.w, d.h, d.ai_style, d.penetrate), (4.0, 4.0, 1, 1));
        assert_eq!((d.time_left, d.extra_updates), (600, 1));
        assert!(d.tile_collide);
        assert_eq!((d.alpha, d.scale), (255, 1.2));
        assert!(d.ranged && !d.melee && !d.magic, ":9405 ranged only");
        assert!(!d.ignore_water, "the arm writes no ignoreWater");
        assert!(!d.uses_local_immunity && !d.uses_id_static_immunity);
        assert_eq!(crate::projectile::set_defaults_light(SILVER_BULLET), 0.5, ":9401");
        assert!(covers(SILVER_BULLET), "the module owns the 981 arm");
    }

    /// The resting counter (`:56993` — the 981 is on the `flag3 = false`
    /// list) + the drip gate (`:57709`): ONE `Next(6)` per sub-step on the
    /// pass stream (returns 1 here, so the gate is not taken and the
    /// dust-279 body is skipped); the flight stays straight
    /// (no gravity — the generic `ai[0] >= 15` arm never fires). WRITTEN
    /// NOT RUN.
    #[test]
    fn w4_d1_the_silver_bullet_rests_and_draws_the_drip_gate() {
        let w = world();
        let mut p = proj(SILVER_BULLET, 2.0, 0.0);
        let mut rng = Script { rolls: vec![1], draws: Vec::new() };
        super::step(&mut p, &w, &[], &[0; 256], &mut rng);
        assert_eq!(p.ai[0], 0.0, "the counter rests (:56993)");
        assert_eq!(p.vel.y, 0.0, "no gravity");
        assert_eq!(rng.draws, vec![(0, 6)], "the one Next(6) (:57709)");
        // The rotation tail: Atan2(0, 2) + 1.57 (`:58713-58716`).
        assert!((p.rot - 1.57).abs() < 1e-6);
        // The movement: the free step integrates (2, 0).
        assert_eq!(p.pos, Vec2::new(10.0 * TILE_PX + 2.0, 10.0 * TILE_PX));
    }

    /// The tile contact kills (the blocked-move default `:19869-19873`,
    /// the module's probe stand-in). The Kill arm's `HitTiles` + Item10
    /// (`:77664-77665`) skip with the module's death-hook sound convention
    /// (the common bullet arm `:77662-77666` precedent); the
    /// SilverBulletSparkle particle request (`:77671-77675`) skips with
    /// the particle layer. WRITTEN NOT RUN.
    #[test]
    fn w4_d1_the_silver_bullet_dies_on_tile_contact() {
        let mut w = world();
        // A solid cell at tile (10, 10) (px [160, 176)^2): the 4x4 box at
        // x = 156 spans [156, 160) — wholly OUTSIDE the cell — and the +2
        // destination probe [158, 162) enters it, so the test exercises tile
        // entry from outside (not a bullet spawned already inside the wall).
        let i = w.index(10, 10);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = proj(SILVER_BULLET, 2.0, 0.0);
        p.pos = Vec2::new(10.0 * TILE_PX - 4.0, 10.0 * TILE_PX);
        assert!(
            !crate::player::collides_rect(&w, p.pos.x, p.pos.y, p.w, p.h),
            "the spawn box is outside the solid cell"
        );
        let mut rng = Script { rolls: Vec::new(), draws: Vec::new() };
        super::step(&mut p, &w, &[], &[0; 256], &mut rng);
        assert!(!p.active, "the blocked-move kill");
        assert_eq!(p.time_left, 0);
    }

    /// A04-0079 / `Projectile.cs:19869-19873` + `:19878` → `:20460-20467` —
    /// a blocked special bullet takes the default arm's collision-clipped
    /// velocity (TileCollision + SlopeCollision) plus the trailing
    /// UpdatePosition add: two adds.
    #[test]
    fn a04_0079_special_bullet_tile_hit_death_adds_the_clipped_step_twice() {
        let mut w = world();
        // Tile (12, 10) spans px 192..208 x 160..176. The 4x4 CrystalBullet
        // at (180,160), vel 10 → probe lands at 190..194 (hit) and
        // TileCollision clips X to 192-184 = 8: 180 + 8 (`:19871`) + 8
        // (`:20466`) = 196.
        let i = w.index(12, 10);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = proj(CRYSTAL_BULLET, 10.0, 0.0);
        p.pos = Vec2::new(180.0, 160.0);
        step(&mut p, &w, &[], &[0; 256]);
        assert!(!p.active, "the blocked move kills (`:19872`)");
        assert_eq!(p.time_left, 0);
        assert_eq!(
            p.pos,
            Vec2::new(196.0, 160.0),
            "clipped step (`:19871`) + UpdatePosition (`:20466`)"
        );

        // 36 MeteorShot at penetrate 1: the 36 arm only calls Kill()
        // (`:19313-19316`); the trailing UpdatePosition (`:20466`) adds the
        // clipped velocity once. 5x5 box at (180,160), vel 10 → probe
        // 190..195 hits the tile at 192, clip = 192-185 = 7 → 180 + 7 = 187.
        let mut m = proj(METEOR_SHOT, 10.0, 0.0);
        m.penetrate = 1;
        m.pos = Vec2::new(180.0, 160.0);
        step(&mut m, &w, &[], &[0; 256]);
        assert!(!m.active, "penetrate 1 → the 36 arm kills (`:19315`)");
        assert_eq!(m.time_left, 0);
        assert_eq!(
            m.pos,
            Vec2::new(187.0, 160.0),
            "UpdatePosition's single clipped add (`:20466`)"
        );
    }

    /// A04-0090 / `Projectile.cs:19301` — the 36 MeteorShot bounce runs
    /// `Collision.HitTiles(position, velocity, width, height)` BEFORE the
    /// `SoundID.Item10` cue: the effect-only `KillTile(fail: true)` dust loop
    /// spawns the hit cell's fail-amount dust on the pass stream. The
    /// empty-world control draws nothing.
    #[test]
    fn a04_0090_the_meteor_bounce_emits_hit_tiles_dust() {
        let mut w = world();
        // A stone wall at tile x = 12 (px 192..208): the 5x5 shot at
        // (186, 161) flying +4 probes [190, 195) x [161, 166) into tile
        // (12, 10) only (the y = 161 offset keeps the row 9 edge at 160 out
        // of the inclusive box test).
        for y in 8..14 {
            let i = w.index(12, y);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        let mut p = proj(METEOR_SHOT, 4.0, 0.0);
        p.pos = Vec2::new(186.0, 161.0);
        let mut rng = tr_core::UnifiedRandom::new(7);
        let mut dust = tr_core::particles::DustPool::new();
        super::step_dust(&mut p, &w, &[], &[0; 256], &mut rng, &mut dust, &ctx);
        assert!(p.active, "the first bounce lives");
        assert_eq!(p.penetrate, 1, "one penetrate spent");
        assert_eq!(p.vel.x, -4.0, "the full-strength reflect");
        let active = (0..6000).filter(|&i| dust.slot(i).active).count();
        assert_eq!(active, 3, "the hit cell's 3 fail-amount dust (`:19301`)");
        assert_ne!(rng, tr_core::UnifiedRandom::new(7), "the dust draws advanced the stream");

        // The empty-world control: no hit cell → no dust, no draw.
        let empty = world();
        let mut p2 = proj(METEOR_SHOT, 4.0, 0.0);
        p2.pos = Vec2::new(186.0, 161.0);
        let mut rng2 = tr_core::UnifiedRandom::new(7);
        let mut dust2 = tr_core::particles::DustPool::new();
        super::step_dust(&mut p2, &empty, &[], &[0; 256], &mut rng2, &mut dust2, &ctx);
        assert!(p2.active);
        assert_eq!((0..6000).filter(|&i| dust2.slot(i).active).count(), 0);
        assert_eq!(rng2, tr_core::UnifiedRandom::new(7), "no draw in open air");
    }

    /// A05 C0426 — `Projectile.cs:17865, 19297-19317`: dry METEOR_SHOT runs
    /// `TileCollision` + `SlopeCollision` over the `GetCollisionParams` box;
    /// `Collision.HitTiles` and the bounce test read that CLIPPED velocity,
    /// not the pre-collision velocity or the coarse `collides_rect` probe.
    #[test]
    fn a5_c0426_meteor_uses_tile_collision_clipped_velocity() {
        let ctx = |w: &World| tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        // 1. A solid-top platform (19, frame_y 0) at the shot's side is NOT an
        // X block in TileCollision (`!solid_top`): the coarse collides_rect
        // probe used to see it, bounce and decrement penetrate. C# passes
        // through with the full velocity and spends no dust draws.
        let mut w = world();
        for y in 8..14 {
            let i = w.index(12, y);
            w.tiles[i].kind = 19; // tileSolid + tileSolidTop
            w.tiles[i].frame_y = 0;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = proj(METEOR_SHOT, 4.0, 0.0);
        p.pos = Vec2::new(186.0, 160.0);
        let mut rng = tr_core::UnifiedRandom::new(7);
        let mut dust = tr_core::particles::DustPool::new();
        super::step_dust(&mut p, &w, &[], &[0; 256], &mut rng, &mut dust, &ctx(&w));
        assert!(p.active);
        assert_eq!(p.penetrate, 2, "platform side is not a TileCollision block");
        assert_eq!(p.vel, Vec2::new(4.0, 0.0), "no reflect");
        assert_eq!(p.pos, Vec2::new(190.0, 160.0), "full velocity integrated");
        assert!(p.wants_sound.is_none(), "no Item10 bounce cue");
        assert_eq!(
            (0..6000).filter(|&i| dust.slot(i).active).count(),
            0,
            "no HitTiles dust on an unblocked tick"
        );
        assert_eq!(rng, tr_core::UnifiedRandom::new(7), "no dust draws");

        // 2. A stone wall clips +4 to +1 (box right edge 191 → 192): the
        // bounce reflects the CHANGED axis at full strength and HitTiles
        // scans the clipped target box.
        let mut w2 = world();
        for y in 8..14 {
            let i = w2.index(12, y);
            w2.tiles[i].kind = 1;
            w2.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = proj(METEOR_SHOT, 4.0, 0.0);
        p.pos = Vec2::new(186.0, 160.0);
        let mut rng = tr_core::UnifiedRandom::new(7);
        let mut dust = tr_core::particles::DustPool::new();
        super::step_dust(&mut p, &w2, &[], &[0; 256], &mut rng, &mut dust, &ctx(&w2));
        assert!(p.active, "penetrate 2 -> lives");
        assert_eq!(p.penetrate, 1);
        assert_eq!(p.vel.x, -4.0, "full-strength reflect of the changed axis");
        assert_eq!(p.pos, Vec2::new(182.0, 160.0));
        assert_eq!(p.wants_sound, Some((2, 10, 186.0, 160.0, 0.0, 1.0)));
        assert_eq!(
            (0..6000).filter(|&i| dust.slot(i).active).count(),
            6,
            "clipped target box (187..192) touches tiles (12, 9) and (12, 10)"
        );
    }

    /// A04-0166 / `Projectile.cs:18606` — the 285 bounce-retarget writes
    /// `netUpdate = true` when a target is found; the no-target reflect
    /// leaves it clear (`:18601`).
    #[test]
    fn a04_0166_the_nano_bounce_retarget_sets_net_update() {
        let mut w = world();
        for y in 8..14 {
            let i = w.index(12, y);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        // No NPC in range: the bounce reflects, no re-target, flag clear.
        let mut p = proj(NANO_BULLET, 4.0, 0.0);
        p.pos = Vec2::new(186.0, 160.0);
        step(&mut p, &w, &[], &[0; 256]);
        assert!(p.active);
        assert_eq!(p.vel.x, -4.0);
        assert!(!p.net_update, "no retarget -> no netUpdate");
        // A clear-line slime below the bounce point: the re-target sets it.
        let mut n = slime(188.0, 260.0);
        let (nw, nh) = n.size();
        n.x = 188.0 - nw * 0.5;
        n.y = 260.0 - nh * 0.5;
        let mut p = proj(NANO_BULLET, 4.0, 0.0);
        p.pos = Vec2::new(186.0, 160.0);
        step(&mut p, &w, std::slice::from_ref(&n), &[0; 256]);
        assert!(p.active);
        assert!(p.net_update, "the re-aimed velocity flags sync (`:18606`)");
    }
}
