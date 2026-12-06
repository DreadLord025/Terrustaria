//! W4-g63 — the projectile TRAIL dust lane 1 (kinds 1-400): the per-kind
//! trailing/ambient `Dust.NewDust*` arms inside `Projectile.AI()`
//! (`Projectile.cs:23199-36807`) and the named AI machines, re-armed onto
//! the live `DustPool` (the d50 contract, `tr_core::particles`).
//!
//! Co-lanes (research/66): W4-g64 owns kinds 401+, W4-g65 the `Kill()`
//! death dust; the d53/e3/f5 site batches own the per-file line-order
//! census — this module only carries the per-kind AI arms.
//!
//! Contract (the co-lane rule, research/66):
//! - every draw rides the caller's **UpdateProjectiles** stream
//!   (`Main.cs:17775-17777`'s `SwapRandom` wraps `UpdateWorld_Projectiles`,
//!   `Main.cs:17996-18022`) in C# statement order: the explicit `Main.rand`
//!   ARGUMENT draws first (C# evaluates arguments before the call), then
//!   the `NewDust` internals inside `DustPool::new_dust` (`Dust.cs:75-256`),
//!   then the post-spawn writes — which land on the sentinel slot 6000
//!   when the pool refuses (the d52/e2 convention).
//! - gore siblings between dust draws: their ARGUMENT draws are consumed
//!   here in order (the `Next(61,64)` type rolls); the `NewGore` bodies
//!   stay the gore lane's (W4-d55, the e2 split).
//! - the earlier "dust SKIPPED — the roll skips with it" entries are
//!   RE-ARMED here: the gate rolls return to the stream at their C#
//!   positions (the S1-F-13c/d52 precedent). Each re-arm is cited at its
//!   machine in `projectile.rs`.
//!
//! The emitters are pure fns over the slot snapshot + the pool, so the
//! machines call them at the exact C# statement position (the
//! `npc_dust.rs` shared-emitter shape, W4-e2). `DustRng` is the pool's
//! draw seam; the machines' `DropRng` stream adapts through [`DustDraw`]
//! (one `Next(max)` = one `Next(0, max)` — the same `Sample()` step,
//! `UnifiedRandom.cs:120-141`).
//!
//! WRITTEN NOT RUN (code-only mode): the witnesses below are compiled by
//! the merge-verify wave, not executed here.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;
use tr_core::particles::{Color, DustPool, DustRng, SpawnCtx};

use crate::projectile::Projectile;

/// The machines' `DropRng` stream seen as the pool's [`DustRng`] seam:
/// `Next(max)` delegates to `Next(0, max)` — both are one `Sample()` draw
/// (`UnifiedRandom.cs:120-141`), so the interleaving with the machine's
/// own behaviour rolls stays byte-identical.
pub(crate) struct DustDraw<'a>(pub &'a mut dyn DropRng);

impl DustRng for DustDraw<'_> {
    fn next_max(&mut self, max: i32) -> i32 {
        self.0.next_range(0, max)
    }
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        self.0.next_range(min, max)
    }
    fn next_float(&mut self) -> f32 {
        self.0.next_float()
    }
}

/// `Utils.NextVector2Circular` (`Utils.cs:1276-1279`):
/// `NextVector2Unit() * (hw, hh) * NextFloat()` — TWO `NextFloat` draws
/// (the unit angle `:1266-1269`, then the radius scale). The lane's
/// later batches (the 261/196 dart sparkles, the 114 trident trail)
/// consume it; batch 1's emitters are all box/point spawns.
#[allow(dead_code)]
pub(crate) fn next_vector2_circular(rng: &mut dyn DropRng, hw: f32, hh: f32) -> Vec2 {
    let angle = rng.next_float() * std::f32::consts::TAU;
    let unit = Vec2::new(angle.cos(), angle.sin());
    unit * Vec2::new(hw, hh) * rng.next_float()
}

/// `Utils.NextVector2Square` (`Utils.cs:1251-1254`):
/// `((max-min)*NextDouble()+min, (max-min)*NextDouble()+min)` — TWO
/// `NextDouble` draws (X then Y). The 229 Chlorophyte Orb's dust point
/// consumes it (batch 6).
#[allow(dead_code)]
pub(crate) fn next_vector2_square(rng: &mut dyn DropRng, min: f32, max: f32) -> Vec2 {
    let span = max - min;
    Vec2::new(
        span * rng.next_double() as f32 + min,
        span * rng.next_double() as f32 + min,
    )
}

/// The slot snapshot the emitters read (`base.position/width/height/
/// velocity/Center/scale/alpha` at the C# call site). The machines pass
/// the LIVE slot fields — the snapshot exists only so the emitter can
/// hold `&Projectile` and `&mut DustPool` at once.
pub(crate) struct TrailSlot {
    pub pos: Vec2,
    pub w: f32,
    pub h: f32,
    pub vel: Vec2,
    pub scale: f32,
    pub alpha: i32,
    pub direction: i32,
    /// `base.oldVelocity` — the sub-step start velocity the aiStyle-27
    /// trident trail reads (`Projectile.cs:26451` passim). ZERO for the
    /// arms that don't read it.
    pub old_vel: Vec2,
}

impl TrailSlot {
    pub fn of(p: &Projectile) -> Self {
        Self {
            pos: p.pos,
            w: p.w,
            h: p.h,
            vel: p.vel,
            scale: p.scale,
            alpha: p.alpha,
            direction: p.direction,
            old_vel: p.old_velocity,
        }
    }
    fn center(&self) -> Vec2 {
        Vec2::new(self.pos.x + self.w * 0.5, self.pos.y + self.h * 0.5)
    }
}

// ---------------------------------------------------------------------------
// aiStyle 2 — the thrown family (`Projectile.cs:23205-23689`).
// ---------------------------------------------------------------------------

/// Site 23687 — the Poisoned Knife's 1-in-20 drip (`Projectile.cs:
/// 23685-23688`), AFTER the fall clamp: `Next(20) == 0` gates one
/// `NewDust(position, w, h, 40, vx*0.1, vy*0.1, 0, default, 0.75)`.
/// The gate draw runs EVERY tick (the C# `&&` left operand); the dust
/// body rolls only on the taken branch. Re-arms the i4b-8 skip.
pub(crate) fn poisoned_knife_drip(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:23685` — the gate, always drawn.
    if rng.next_range(0, 20) != 0 {
        return;
    }
    // `:23687` — no post-spawn writes.
    dust.new_dust(
        &mut DustDraw(rng),
        ctx,
        world,
        p.pos,
        p.w as i32,
        p.h as i32,
        40,
        p.vel.x * 0.1,
        p.vel.y * 0.1,
        0,
        Color::default(),
        0.75,
    );
}

/// Sites 23296/23302/23306 — the 162 Frost Shard's `ai[0] == 3f` burst
/// (`Projectile.cs:23289-23318`): 10× dust 31 (×0.5 velocity + v×0.1),
/// then 5× the dust-6 pair (the noGravity ×3 + v×0.2, then the plain ×2
/// + v×0.3), then the gore's `Next(61,64)` ARGUMENT draw (the body is
/// W4-d55's). The 281 twin shares the shape at `:23337-23363` (its own
/// arm, aiStyle 49 — [`bunny_burst`]).
pub(crate) fn frost_shard_burst(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:23294-23299` — the 10 smoke puffs.
    for _ in 0..10 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            31, 0.0, 0.0, 100, Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 0.5; // `:23297`
        d.velocity += p.vel * 0.1; // `:23298`
    }
    // `:23300-23309` — the 5 ember pairs.
    for _ in 0..5 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            6, 0.0, 0.0, 100, Color::default(), 2.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:23303`
        d.velocity *= 3.0; // `:23304`
        d.velocity += p.vel * 0.2; // `:23305`
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            6, 0.0, 0.0, 100, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 2.0; // `:23307`
        d.velocity += p.vel * 0.3; // `:23308`
    }
    // `:23312` — the gore's type roll stays on the stream (the body is
    // the gore lane's; the position/scale/velocity writes ride it).
    let _ = rng.next_range(61, 64);
}

/// Sites 23386/23392/23396 — the Dutchman shell 240's `ai[0] == 3f`
/// burst (`Projectile.cs:23379-23408`): 7× dust 31, 3× the dust-6 pair,
/// the gore `Next(61,64)` argument (scale 1.25 — the 162/281's is 1.5).
pub(crate) fn dutchman_shell_burst(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:23384-23389` — the 7 smoke puffs.
    for _ in 0..7 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            31, 0.0, 0.0, 100, Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 0.5;
        d.velocity += p.vel * 0.1;
    }
    // `:23390-23399` — the 3 ember pairs.
    for _ in 0..3 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            6, 0.0, 0.0, 100, Color::default(), 2.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 3.0;
        d.velocity += p.vel * 0.2;
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            6, 0.0, 0.0, 100, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 2.0;
        d.velocity += p.vel * 0.3;
    }
    // `:23402` — the gore argument draw (scale 1.25, `:23404`).
    let _ = rng.next_range(61, 64);
}

/// Site 23618 — the 306 Terra Blade beam's four-point trail
/// (`Projectile.cs:23610-23624`): while `alpha <= 200`, four dust 184
/// at `Center - velocity/4 * i`, velocity zeroed, scale pinned 0.7.
/// NO gate draws — the loop is unconditional inside the alpha gate.
pub(crate) fn terra_beam_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if p.alpha > 200 {
        return; // `:23612`
    }
    let center = p.center();
    for i in 0..4 {
        // `:23616-23617` — the trail offsets (f32 × int-as-f32).
        let ox = p.vel.x / 4.0 * i as f32;
        let oy = p.vel.y / 4.0 * i as f32;
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            184, 0.0, 0.0, 0, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.position.x = center.x - ox; // `:23619`
        d.position.y = center.y - oy; // `:23620`
        d.velocity *= 0.0; // `:23621`
        d.scale = 0.7; // `:23622`
    }
}

// ---------------------------------------------------------------------------
// aiStyle 4 — the Vilethorn/Nettle family (`Projectile.cs:23694-23829`).
// ---------------------------------------------------------------------------

/// Sites 23790/23808/23810 — the fade-cross burst (`Projectile.cs:
/// 23784-23812`): the tick whose alpha crosses 170 (`alpha < 170 &&
/// alpha + 5 >= 170` — the PRE-increment read) spawns the per-family
/// burst: the 150-152 Nettle pair 8× dust 7 (noGravity, ×0.5 velocity),
/// the default 3× dust 18 + 1× dust 14. The 493/494 variant (`:23795-
/// 23803`, kinds > 400) is W4-g64's. `fade` is the tick's alpha step
/// (3 for the Nettle pair, 5 for the Vilethorn — the C# gate reads the
/// literal 5, so only the +5 families ever cross; kept as the parameter
/// to mirror the read).
pub(crate) fn thorn_fade_burst(
    p: &TrailSlot,
    nettle: bool,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:23784` — the crossing gate on the PRE-increment alpha. The C#
    // literal is `+ 5`; the Nettle pair's +3 step can never satisfy it
    // (165..169 + 5 >= 170 needs alpha >= 165, but alpha < 170 and the
    // +3 ladder lands 168 → 171 skipping the window's lower edge only
    // when alpha ∈ [165,170) — reachable at 168: 168+5=173 >= 170, so
    // the gate DOES fire for the Nettle pair at alpha 165..169).
    if !(p.alpha < 170 && p.alpha + 5 >= 170) {
        return;
    }
    if nettle {
        // `:23786-23794` — the 150-152 arm: 8× dust 7.
        for _ in 0..8 {
            let idx = dust.new_dust(
                &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
                7, p.vel.x * 0.025, p.vel.y * 0.025, 200, Color::default(), 1.3,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true; // `:23791`
            d.velocity *= 0.5; // `:23792`
        }
    } else {
        // `:23804-23811` — the default: 3× dust 18 + 1× dust 14.
        for _ in 0..3 {
            dust.new_dust(
                &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
                18, p.vel.x * 0.025, p.vel.y * 0.025, 170, Color::default(), 1.2,
            );
        }
        dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            14, 0.0, 0.0, 170, Color::default(), 1.1,
        );
    }
}

// ---------------------------------------------------------------------------
// aiStyle 5 — the falling stars (`Projectile.cs:23830-24099`).
// ---------------------------------------------------------------------------

/// Site 24041 — the Starfury 9's 1-in-4 spark (`Projectile.cs:
/// 24039-24049`): `NewDustDirect(position, w, h, 86, 0, 0, 127)`, then
/// velocity ×0.7, noGravity, velocity += v×0.3, and the `Next(2) == 0`
/// position pull-back `-= v*4`. The gate draw runs every tick; the
/// pull-back roll only on a landed spawn (the C# writes through the
/// sentinel too — the roll is INSIDE the gate, after the call).
pub(crate) fn starfury_spark(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:24039` — the gate, always drawn.
    if rng.next_range(0, 4) != 0 {
        return;
    }
    // `:24041` — NewDustDirect: a NewDust whose NaN velocity is zeroed
    // (`Dust.cs:65-73`). The velocity here is the pool's own jitter + 0
    // (never NaN), so the fix folds away — the spawn is the plain
    // NewDust on the same stream (the `new_dust_direct` body, cited).
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        86, 0.0, 0.0, 127, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.velocity *= 0.7; // `:24042`
    d.no_gravity = true; // `:24043`
    d.velocity += p.vel * 0.3; // `:24044`
    // `:24045-24048` — the conditional pull-back.
    if rng.next_range(0, 2) == 0 {
        d.position -= p.vel * 4.0;
    }
}

/// Site 24056 — the `ai[1] == 1 || type == 92` arm's 1-in-10 sparkle
/// (`Projectile.cs:24051-24061`): light 0.9 (the machine keeps the
/// write), `Next(10) == 0` → dust 58 at v×0.5, alpha 150, scale 1.2;
/// then the `Next(20) == 0` gore gate whose taken branch draws
/// `Next(16,18)` for the type (the body is W4-d55's). BOTH gate draws
/// run every tick the arm is reached. The 955 Star Cannon star shares
/// the arm when bounced (`ai[1] == 1`) — kind > 400, W4-g64's gate.
pub(crate) fn falling_star_sparkle(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:24054` — the dust gate, always drawn.
    if rng.next_range(0, 10) == 0 {
        dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            58, p.vel.x * 0.5, p.vel.y * 0.5, 150, Color::default(), 1.2,
        );
    }
    // `:24058-24061` — the gore gate + its type argument (the body is
    // the gore lane's; the velocity argument is a fixed expression).
    if rng.next_range(0, 20) == 0 {
        let _ = rng.next_range(16, 18);
    }
}

// ---------------------------------------------------------------------------
// aiStyle 8 — the bouncing casters (`Projectile.cs:24233-24365`).
// ---------------------------------------------------------------------------

/// Sites 24261/24276/24286/24296 — the Water Bolt 27's lava-bounce
/// burst + the bounced trail (`Projectile.cs:24245-24301`).
/// `lava_bounce` fires the 4× dust 31 (×0.6 velocity, Y −2) + the
/// `Next(3)` gore gate (`Next(61,64)` argument) at the bounce tick;
/// the per-tick tail draws the `ai[1]==1 && Next(2)==0` centre puff
/// (dust 31, ×0.2) and the `ai[1]==0 || Next(5)==0` five-point 172
/// trail (+ the nested `Next(5)==0` sixth at 0.6). The C# order: the
/// bounce block first (inside the lava probe), then the two tails.
pub(crate) fn water_bolt_bounce(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:24259-24264` — the 4 lava puffs.
    for _ in 0..4 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            31, 0.0, 0.0, 100, Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 0.6; // `:24262`
        d.velocity.y -= 2.0; // `:24263`
    }
    // `:24265-24271` — the gore gate + type argument.
    if rng.next_range(0, 3) == 0 {
        let _ = rng.next_range(61, 64);
    }
}

/// The Water Bolt's per-tick dust tail (`Projectile.cs:24274-24300`),
/// AFTER the lava probe. `bounced` is `ai[1] == 1f` (the read happens
/// after the probe may have set it — the machine passes the live flag).
pub(crate) fn water_bolt_trail(
    p: &TrailSlot,
    bounced: bool,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:24274-24278` — the bounced centre puff: the `Next(2)` gate is
    // drawn ONLY when bounced (the C# `&&` short-circuit).
    if bounced && rng.next_range(0, 2) == 0 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.center(), 0, 0,
            31, 0.0, 0.0, 100, Color::default(), 0.8,
        );
        dust.slot_mut(idx).velocity *= 0.2; // `:24277`
    }
    // `:24279-24300` — the five-point trail: `ai[1]==0 || Next(5)==0`
    // (the roll skipped when unbounced — the `||` short-circuit).
    if !bounced || rng.next_range(0, 5) == 0 {
        for i in 0..5 {
            let ox = p.vel.x / 3.0 * i as f32; // `:24283`
            let oy = p.vel.y / 3.0 * i as f32; // `:24284`
            // `:24285-24286` — the 4-px inset box.
            let idx = dust.new_dust(
                &mut DustDraw(rng), ctx, world,
                Vec2::new(p.pos.x + 4.0, p.pos.y + 4.0),
                p.w as i32 - 8, p.h as i32 - 8,
                172, 0.0, 0.0, 100, Color::default(), 1.2,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true; // `:24287`
            d.velocity *= 0.1; // `:24288`
            d.velocity += p.vel * 0.1; // `:24289`
            d.position.x -= ox; // `:24290`
            d.position.y -= oy; // `:24291`
        }
        // `:24293-24299` — the nested 1-in-5 sixth puff.
        if rng.next_range(0, 5) == 0 {
            let idx = dust.new_dust(
                &mut DustDraw(rng), ctx, world,
                Vec2::new(p.pos.x + 4.0, p.pos.y + 4.0),
                p.w as i32 - 8, p.h as i32 - 8,
                172, 0.0, 0.0, 100, Color::default(), 0.6,
            );
            let d = dust.slot_mut(idx);
            d.velocity *= 0.25; // `:24297`
            d.velocity += p.vel * 0.5; // `:24298`
        }
    }
}

/// Site 24311 — the cursed flames 95/96's per-tick flame
/// (`Projectile.cs:24309-24313`): one dust 75 at `position + velocity`,
/// speeds = velocity, alpha 100, scale `3 * this.scale`, noGravity.
/// No gate draws.
pub(crate) fn cursed_flame_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world,
        Vec2::new(p.pos.x + p.vel.x, p.pos.y + p.vel.y),
        p.w as i32, p.h as i32,
        75, p.vel.x, p.vel.y, 100, Color::default(), 3.0 * p.scale,
    );
    dust.slot_mut(idx).no_gravity = true; // `:24312`
}

/// Sites 24318/24328 — the Ball of Frost 253's 2× dust 135
/// (`Projectile.cs:24314-24323`) and the default arm's 2× dust 6
/// (`:24324-24337`, the 15/258 kinds ≤ 400; the 258's getGoodWorld
/// noLight write folds false — the classic port, `Main.cs:66841`).
/// Both: speeds v×0.2, alpha 100, scale 2, noGravity, velocity ×0.3
/// per axis. `frost` picks the 135 arm.
pub(crate) fn caster_default_trail(
    p: &TrailSlot,
    frost: bool,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let dust_type = if frost { 135 } else { 6 }; // `:24318` / `:24328`
    for _ in 0..2 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            dust_type, p.vel.x * 0.2, p.vel.y * 0.2, 100, Color::default(), 2.0,
        );
        let d = dust.slot_mut(idx);
        // `:24329-24332` — the 258 getGoodWorld noLight (false here).
        d.no_gravity = true; // `:24319` / `:24333`
        d.velocity.x *= 0.3; // `:24320` / `:24334`
        d.velocity.y *= 0.3; // `:24321` / `:24335`
    }
}

// ---------------------------------------------------------------------------
// aiStyle 12 — the Aqua Scepter / Golden Shower streams
// (`Projectile.cs:24501-24635`).
// ---------------------------------------------------------------------------

/// Sites 24577/24583 — the Aqua Scepter's lava-bounce burst
/// (`Projectile.cs:24575-24587`): 4× dust 31 (×0.6, Y −2) + the
/// `Next(3)` gore gate (`Next(61,64)` argument). The LCG bounce itself
/// is the machine's (seeded off `ai[2]`, NOT the pass stream).
pub(crate) fn aqua_lava_burst(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..4 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            31, 0.0, 0.0, 100, Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 0.6; // `:24578`
        d.velocity.y -= 2.0; // `:24579`
    }
    // `:24581-24587` — the gore gate + type argument (the i20 arm
    // already kept these two draws; the emitter owns them now).
    if rng.next_range(0, 3) == 0 {
        let _ = rng.next_range(61, 64);
    }
}

/// Sites 24601/24615/24625 — the Aqua Scepter's gravity-arm trail
/// (`Projectile.cs:24596-24630`): the bounced 1-in-2 centre puff
/// (dust 31 at Center, ×0.1), the `ai[1]!=0 && Next(2)!=0` early-return
/// gate, then the 3× dust 172 five-point-style trail (×0.3 + v×0.5,
/// the velocity/3 offsets) + the nested `Next(8)==0` sixth at 0.75
/// (×0.5 + v×0.5). Returns TRUE when the C# `return` fires (the
/// machine skips the trail but keeps the movement).
pub(crate) fn aqua_gravity_trail(
    p: &TrailSlot,
    bounced: bool,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) -> bool {
    // `:24599-24603` — the bounced puff (the gate drawn only bounced).
    if bounced && rng.next_range(0, 2) == 0 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.center(), 0, 0,
            31, 0.0, 0.0, 100, Color::default(), 0.8,
        );
        dust.slot_mut(idx).velocity *= 0.1; // `:24602`
    }
    // `:24604-24607` — the early-return gate.
    if bounced && rng.next_range(0, 2) != 0 {
        return true;
    }
    // `:24608-24621` — the 3-point trail (the C# wraps it in a
    // one-iteration outer loop — kept as the plain loop).
    for i in 0..3 {
        let ox = p.vel.x / 3.0 * i as f32; // `:24612`
        let oy = p.vel.y / 3.0 * i as f32; // `:24613`
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world,
            Vec2::new(p.pos.x + 6.0, p.pos.y + 6.0),
            p.w as i32 - 12, p.h as i32 - 12,
            172, 0.0, 0.0, 100, Color::default(), 1.2,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:24616`
        d.velocity *= 0.3; // `:24617`
        d.velocity += p.vel * 0.5; // `:24618`
        d.position.x -= ox; // `:24619`
        d.position.y -= oy; // `:24620`
    }
    // `:24622-24628` — the nested 1-in-8 sixth puff.
    if rng.next_range(0, 8) == 0 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world,
            Vec2::new(p.pos.x + 6.0, p.pos.y + 6.0),
            p.w as i32 - 12, p.h as i32 - 12,
            172, 0.0, 0.0, 100, Color::default(), 0.75,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 0.5; // `:24626`
        d.velocity += p.vel * 0.5; // `:24627`
    }
    false
}

/// Sites 24527/24537 — the 280/288 shared head's arc trail
/// (`Projectile.cs:24519-24541`): past `ai[0] > 3`, 3× dust 170 (the
/// 14-px inset box, ×0.1 + v×0.5, the velocity/3 offsets) + the
/// `Next(8)==0` sixth at the 16-px inset, scale 0.5 (×0.25 + v×0.5).
/// The 288 hostile twin shares the block (kind ≤ 400).
pub(crate) fn golden_shower_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for i in 0..3 {
        let ox = p.vel.x / 3.0 * i as f32; // `:24524`
        let oy = p.vel.y / 3.0 * i as f32; // `:24525`
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world,
            Vec2::new(p.pos.x + 14.0, p.pos.y + 14.0),
            p.w as i32 - 28, p.h as i32 - 28,
            170, 0.0, 0.0, 100, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:24528`
        d.velocity *= 0.1; // `:24529`
        d.velocity += p.vel * 0.5; // `:24530`
        d.position.x -= ox; // `:24531`
        d.position.y -= oy; // `:24532`
    }
    // `:24534-24540` — the nested 1-in-8 sixth.
    if rng.next_range(0, 8) == 0 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world,
            Vec2::new(p.pos.x + 16.0, p.pos.y + 16.0),
            p.w as i32 - 32, p.h as i32 - 32,
            170, 0.0, 0.0, 100, Color::default(), 0.5,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 0.25; // `:24538`
        d.velocity += p.vel * 0.5; // `:24539`
    }
}

// ---------------------------------------------------------------------------
// aiStyle 21 — the music notes (`Projectile.cs:25585-25606`).
// ---------------------------------------------------------------------------

/// Site 25596 — the note's 1-in-3 sparkle (`Projectile.cs:25594-25599`):
/// dust 27, alpha 80, noGravity, velocity ×0.2. The gate draw runs
/// every tick. All three notes (76/77/78) share the arm.
pub(crate) fn music_note_sparkle(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if rng.next_range(0, 3) != 0 {
        return; // `:25594`
    }
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        27, 0.0, 0.0, 80, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.no_gravity = true; // `:25597`
    d.velocity *= 0.2; // `:25598`
}

// ---------------------------------------------------------------------------
// aiStyle 22 — the Ice Rod block (`Projectile.cs:25607-25860`).
// ---------------------------------------------------------------------------

/// Site 25665 — the standing block's per-tick puff (`Projectile.cs:
/// 25665-25668`): dust 67, noGravity, velocity ×0.3. Runs AFTER the
/// kill scan (the C# spawns even on the kill tick — the scan's `Kill()`
/// does not return), BEFORE the phase `return`.
pub(crate) fn ice_block_standing_puff(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        67, 0.0, 0.0, 0, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.no_gravity = true; // `:25666`
    d.velocity *= 0.3; // `:25667`
}

/// Sites 25676/25683 — the placed block's burst + drip (`Projectile.cs:
/// 25670-25685`): on `ai[0] == -1` (the placement tick) 10× dust 67
/// (scale 1.1, noGravity, ×1.3); afterwards the `Next(30)==0` single
/// puff (alpha 100, ×0.2). The gate draw runs every placed tick EXCEPT
/// the -1 tick (the C# else-if).
pub(crate) fn ice_block_placed_dust(
    p: &TrailSlot,
    placement_tick: bool,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if placement_tick {
        // `:25672-25680` — the 10-puff burst.
        for _ in 0..10 {
            let idx = dust.new_dust(
                &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
                67, 0.0, 0.0, 0, Color::default(), 1.1,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true; // `:25677`
            d.velocity *= 1.3; // `:25678`
        }
    } else if rng.next_range(0, 30) == 0 {
        // `:25681-25685` — the 1-in-30 drip.
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            67, 0.0, 0.0, 100, Color::default(), 1.0,
        );
        dust.slot_mut(idx).velocity *= 0.2; // `:25684`
    }
}

/// Site 25756 — the flying block's per-tick puff (`Projectile.cs:
/// 25756-25758`): dust 67, noGravity, ×0.3 — AFTER the kill/lava/
/// shimmer probes' `!active` return, BEFORE the target-tile walk.
pub(crate) fn ice_block_flying_puff(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        67, 0.0, 0.0, 0, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.no_gravity = true; // `:25757`
    d.velocity *= 0.3; // `:25758`
}

// ---------------------------------------------------------------------------
// aiStyle 24 — the Crystal Storm shard (`Projectile.cs:25936-26014`).
// ---------------------------------------------------------------------------

/// Site 25960 — the 94 shard's 1-in-4 sparkle (`Projectile.cs:
/// 25956-25964`): dust 70, noGravity, velocity ×0.5, scale ×0.9. The
/// gate draw runs every tick inside the 94 arm (before the ×0.985
/// drag). The 1114/1134 variants are kinds > 400 — W4-g64's.
pub(crate) fn crystal_shard_sparkle(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if rng.next_range(0, 4) != 0 {
        return; // `:25958`
    }
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        70, 0.0, 0.0, 0, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.no_gravity = true; // `:25961`
    d.velocity *= 0.5; // `:25962`
    d.scale *= 0.9; // `:25963`
}

// ---------------------------------------------------------------------------
// aiStyle 49 — the Bunny Cannon's bunny (`Projectile.cs:28243-28322`).
// ---------------------------------------------------------------------------

/// Sites 28292/28298/28302 — the 281 bunny's `ai[0] == 3f` burst
/// (`Projectile.cs:28288-28314`, the LIVE aiStyle-49 arm — the `:23337-
/// 23363` aiStyle-2 twin is dead code, 281 rides style 49): the
/// 162-shaped 10× dust 31 + 5× the dust-6 pair + the gore `Next(61,64)`
/// argument (scale 1.5). UNWIRED: the machine is W4-d5's
/// `projectile_ai_style49.rs` (`5f7390a30`, unmerged) and the 281 row is
/// unclaimed on every pushed tip. At activation the d5 tick-3 block's
/// body-skipped gore draws (its `Next(61,64)` + the two NewGore kicks)
/// are superseded by this emitter's gore row + the gore lane's pool
/// (the 162 `frost_shard_burst` / g16 `tombstone_landing_gore` seam).
pub(crate) fn bunny_burst(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    bunny_burst_dust(p, rng, dust, ctx, world);
    // `:28308` — the gore argument draw.
    let _ = rng.next_range(61, 64);
}

/// The 10 smoke puffs + 5 ember pairs of the tick-3 burst (the `:28290-28305`
/// bodies only). Split out so the LIVE arm can emit them at the C# point —
/// inside the AI tick, after the gravity/rotation writes and before the gore
/// draws — without double-consuming the `Next(61,64)`.
pub(crate) fn bunny_burst_dust(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:28290-28295` — the 10 smoke puffs.
    for _ in 0..10 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            31, 0.0, 0.0, 100, Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 0.5;
        d.velocity += p.vel * 0.1;
    }
    // `:28296-28305` — the 5 ember pairs.
    for _ in 0..5 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            6, 0.0, 0.0, 100, Color::default(), 2.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 3.0;
        d.velocity += p.vel * 0.2;
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            6, 0.0, 0.0, 100, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 2.0;
        d.velocity += p.vel * 0.3;
    }
}

// ---------------------------------------------------------------------------
// aiStyle 27 — the Unholy Trident family (`Projectile.cs:26420-26548`).
// ---------------------------------------------------------------------------

/// Site 26451 — the friendly Trident 114's per-tick trail (`Projectile.cs:
/// 26449-26456`): the `Next(2) == 0 && NextFloat() + 0.2 < num211` gate
/// (num211 = the cached-speed Remap the machine already computed), then
/// one dust 27 at `(x, y+4)`, box 8×8, speeds = oldVelocity, scale
/// `1 + 0.6*NextFloat()`; post-spawn velocity ×−0.5, position += vel×5,
/// position += NextVector2Circular(16,16), velocity ×−1. The C# draw
/// order: the Next(2) gate, the NextFloat gate, the scale NextFloat
/// ARGUMENT, the NewDust internals, then the circular pair (TWO floats).
pub(crate) fn trident_trail(
    p: &TrailSlot,
    cached_speed_remap: f32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:26449` — the two-part gate (the `&&` short-circuit: the float
    // gate draws only when the Next(2) passes).
    if rng.next_range(0, 2) != 0 {
        return;
    }
    if rng.next_float() + 0.2 >= cached_speed_remap {
        return;
    }
    // `:26451` — the scale argument draws BEFORE the call.
    let scale = 1.0 + 0.6 * rng.next_float();
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world,
        Vec2::new(p.pos.x, p.pos.y + 4.0), 8, 8,
        27, p.old_vel.x, p.old_vel.y, 100, Color::default(), scale,
    );
    let d = dust.slot_mut(idx);
    d.velocity *= -0.5; // `:26452`
    d.position += d.velocity * 5.0; // `:26453`
    // `:26454` — the circular jitter (two NextFloat draws).
    d.position += next_vector2_circular(rng, 16.0, 16.0);
    d.velocity *= -1.0; // `:26455`
}

/// Site 26465 — the hostile twin 115's first-hit 20-step trail
/// (`Projectile.cs:26458-26468`): on the `localAI[1] < 5` latch tick,
/// 20 dusts 27 at `position - velocity*(30/i)*80` (i = 5..24), box 8×8,
/// speeds = oldVelocity, scale 0.9; velocity ×0.25 then −= velocity×5.
/// No gate draws — the loop is unconditional inside the latch.
pub(crate) fn trident_hostile_latch_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for i in 5..25 {
        // `:26463-26464` — the per-step offsets (f32 × (30/i)).
        let ox = p.vel.x * (30.0 / i as f32);
        let oy = p.vel.y * (30.0 / i as f32);
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world,
            Vec2::new(p.pos.x - ox * 80.0, p.pos.y - oy * 80.0), 8, 8,
            27, p.old_vel.x, p.old_vel.y, 100, Color::default(), 0.9,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 0.25; // `:26466`
        d.velocity -= p.vel * 5.0; // `:26467`
    }
}

/// Site 26472 — the Enchanted Beam 173's post-7 pulse sparkle
/// (`Projectile.cs:26470-26479`): the `Next(3)` type pick (0→15, 1→57,
/// else 58) draws FIRST (the C# named-argument `Type:` evaluates before
/// the call), then one dust at `position - velocity*4 + (2,2)`, box
/// 8×8, speeds 0, alpha 100, scale 1.25; velocity ×0.1.
pub(crate) fn enchanted_beam_sparkle(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:26472-26477` — the type argument draw.
    let dust_type = match rng.next_range(0, 3) {
        0 => 15,
        1 => 57,
        _ => 58,
    };
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world,
        Vec2::new(p.pos.x - p.vel.x * 4.0 + 2.0, p.pos.y + 2.0 - p.vel.y * 4.0),
        8, 8, dust_type, 0.0, 0.0, 100, Color::default(), 1.25,
    );
    dust.slot_mut(idx).velocity *= 0.1; // `:26478`
}

/// Site 26482/26484 — the Terra Beam 132's post-7 pulse pair
/// (`Projectile.cs:26480-26487`): two dusts 107 at the same
/// `position - velocity*4 + (2,2)` point, box 8×8, speeds = oldVelocity,
/// scale 1.25; both velocity ×−0.25, the second position −= velocity×0.5.
pub(crate) fn terra_beam_pulse(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let at = Vec2::new(p.pos.x - p.vel.x * 4.0 + 2.0, p.pos.y + 2.0 - p.vel.y * 4.0);
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, at, 8, 8,
        107, p.old_vel.x, p.old_vel.y, 100, Color::default(), 1.25,
    );
    dust.slot_mut(idx).velocity *= -0.25; // `:26483`
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, at, 8, 8,
        107, p.old_vel.x, p.old_vel.y, 100, Color::default(), 1.25,
    );
    let d = dust.slot_mut(idx);
    d.velocity *= -0.25; // `:26485`
    d.position -= p.vel * 0.5; // `:26486`
}

/// Sites 26496/26501 — the post-15 pulse dust (`Projectile.cs:
/// 26492-26504`): the 114/115 pair one dust 27 at `(x, y+4)` (scale 0.6,
/// velocity ×−0.25); the 116 Sword Beam one dust 64 at
/// `position - velocity*5 + (2,2)` (scale 1.5, ×−0.25, noGravity).
/// `kind` picks the arm (the C# if/else-if). No gate draws.
pub(crate) fn trident_pulse_dust(
    p: &TrailSlot,
    kind: u16,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if kind == 114 || kind == 115 {
        // `:26494-26498`.
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world,
            Vec2::new(p.pos.x, p.pos.y + 4.0), 8, 8,
            27, p.old_vel.x, p.old_vel.y, 100, Color::default(), 0.6,
        );
        dust.slot_mut(idx).velocity *= -0.25; // `:26497`
    } else if kind == 116 {
        // `:26499-26504`.
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world,
            Vec2::new(p.pos.x - p.vel.x * 5.0 + 2.0, p.pos.y + 2.0 - p.vel.y * 5.0),
            8, 8, 64, p.old_vel.x, p.old_vel.y, 100, Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= -0.25; // `:26502`
        d.no_gravity = true; // `:26503`
    }
}

// ---------------------------------------------------------------------------
// aiStyle 28 — the Frost Bolt family (`Projectile.cs:26555-26675`).
// ---------------------------------------------------------------------------

/// Site 26633 — the Frost Blast 309's per-tick 3× dust 185
/// (`Projectile.cs:26629-26637`): speeds = velocity, alpha 50, scale
/// 1.2, noGravity, velocity ×0.3. The 118/119/128/129/177 variants
/// (`:26602-26647`) are unrowed — their emitters land with their rows.
pub(crate) fn frost_blast_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..3 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            185, p.vel.x, p.vel.y, 50, Color::default(), 1.2,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:26634`
        d.velocity *= 0.3; // `:26635`
    }
}

// ---------------------------------------------------------------------------
// aiStyle 50 — the Inferno Fork family (`Projectile.cs:28323-28401`).
// ---------------------------------------------------------------------------

/// Site 28354 — the Inferno bolt 295's whole AI arm: 8× dust 174
/// (`Projectile.cs:28350-28359`), alpha 100, scale 1.2, noGravity,
/// velocity ×0.5 + v×0.1. No gate draws.
pub(crate) fn inferno_bolt_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..8 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            174, 0.0, 0.0, 100, Color::default(), 1.2,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:28355`
        d.velocity *= 0.5; // `:28356`
        d.velocity += p.vel * 0.1; // `:28357`
    }
}

/// Site 28392 — the Inferno blast 296's fade-window burst
/// (`Projectile.cs:28371-28400`): `num350 = 25 - (ai[0]-180)/2` once
/// `ai[0] > 540`, ×0.7 for the 296; the loop spawns that many dusts 174
/// (scale 1.5), each with the THREE argument draws (Next(-10,11) ×2 +
/// Next(3,9) the speed divisor) BEFORE the call, then the position
/// jitter Next(-10,11) ×2 AFTER. `count` is the machine's resolved
/// num350 (the kill at <= 0 already ran). The velocity is the
/// normalized jitter × the speed factor.
pub(crate) fn inferno_blast_burst(
    p: &TrailSlot,
    count: i32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let center = p.center();
    for _ in 0..count {
        // `:28387-28391` — the three argument draws + the normalize.
        let mut jx = rng.next_range(-10, 11) as f32;
        let mut jy = rng.next_range(-10, 11) as f32;
        let factor = rng.next_range(3, 9) as f32 / (jx * jx + jy * jy).sqrt();
        jx *= factor;
        jy *= factor;
        // `:28392` — the spawn (scale 1.5).
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            174, 0.0, 0.0, 100, Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:28393`
        d.position.x = center.x; // `:28394`
        d.position.y = center.y; // `:28395`
        d.position.x += rng.next_range(-10, 11) as f32; // `:28396`
        d.position.y += rng.next_range(-10, 11) as f32; // `:28397`
        d.velocity.x = jx; // `:28398`
        d.velocity.y = jy; // `:28399`
    }
}

// ---------------------------------------------------------------------------
// aiStyle 51 — the Spectre Staff family (`Projectile.cs:28402-28503`).
// ---------------------------------------------------------------------------

/// Site 28411 — the friendly Lost Soul 297's post-4 burst
/// (`Projectile.cs:28404-28415`): once `localAI[0] > 4`, 5× dust 175
/// (scale 2, noGravity, velocity zeroed). No gate draws.
pub(crate) fn spectre_soul_burst(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..5 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            175, 0.0, 0.0, 100, Color::default(), 2.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:28412`
        d.velocity *= 0.0; // `:28413`
    }
}

/// Site 28426 — the hostile Lost Soul 293's per-tick 9× dust 175
/// (`Projectile.cs:28424-28429`): scale 1.3, noGravity, velocity zeroed.
/// No gate draws (the sound latch is the machine's).
pub(crate) fn spectre_hostile_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..9 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            175, 0.0, 0.0, 100, Color::default(), 1.3,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:28427`
        d.velocity *= 0.0; // `:28428`
    }
}

// ---------------------------------------------------------------------------
// aiStyle 23 — the Eye Fire / Flames Trap (`Projectile.cs:25861-25935`).
// ---------------------------------------------------------------------------

/// Site 25900 — the Eye Fire 101 / Flames Trap 188 launch-ramp dust
/// (`Projectile.cs:25875-25928`): past `ai[0] > 7`, the 8/9/10 scale
/// ladder (0.25/0.5/0.75, else 1), the counter++, then the type pick
/// (101 → 75, else 6). The `num192 == 6 || Next(2) == 0` gate (the
/// 188's 6 short-circuits it; the 101's 75 draws), one dust at v×0.2
/// alpha 100, then the `Next(3) != 0 || (75 && Next(3) == 0)`
/// noGravity/×3/×2 boost, the 188 ×1.25 vs ×1.5 scale, the ×1.2
/// velocity, the ×num191 scale, and the 75's velocity += v (+ the
/// !noGravity ×0.5). `ramp` is the PRE-increment ai[0] (the ladder
/// read); the machine increments after.
pub(crate) fn eye_fire_ramp_dust(
    p: &TrailSlot,
    kind: u16,
    ramp: f32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:25877-25889` — the scale ladder.
    let num191 = if ramp == 8.0 {
        0.25
    } else if ramp == 9.0 {
        0.5
    } else if ramp == 10.0 {
        0.75
    } else {
        1.0
    };
    // `:25891-25895` — the type pick.
    let num192 = if kind == 101 { 75 } else { 6 };
    // `:25896` — `num192 == 6 || Next(2) == 0`: the 188 (type 6)
    // short-circuits the gate; the 101 (type 75) draws the Next(2).
    if num192 != 6 && rng.next_range(0, 2) != 0 {
        return;
    }
    // `:25900` — the spawn (scale 1, the default).
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        num192, p.vel.x * 0.2, p.vel.y * 0.2, 100, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    // `:25901-25907` — the boost gate: `Next(3) != 0 || (75 && Next(3)==0)`.
    // The first Next(3) always draws; the second only when the first == 0
    // AND the type is 75 (the `||` right operand's `&&`).
    let first = rng.next_range(0, 3);
    let boost = first != 0 || (num192 == 75 && rng.next_range(0, 3) == 0);
    if boost {
        d.no_gravity = true;
        d.scale *= 3.0;
        d.velocity.x *= 2.0;
        d.velocity.y *= 2.0;
    }
    // `:25908-25915` — the 188 ×1.25 vs ×1.5 scale.
    d.scale *= if kind == 188 { 1.25 } else { 1.5 };
    // `:25916-25918` — the ×1.2 velocity + the ×num191 scale.
    d.velocity.x *= 1.2;
    d.velocity.y *= 1.2;
    d.scale *= num191;
    // `:25919-25926` — the 75's velocity += v (+ the !noGravity ×0.5).
    if num192 == 75 {
        d.velocity += p.vel;
        if !d.no_gravity {
            d.velocity *= 0.5;
        }
    }
}

// ---------------------------------------------------------------------------
// aiStyle 59 — the Spectre Wrath (`Projectile.cs:28938-28993`).
// ---------------------------------------------------------------------------

/// Site 28987 — the Spectre Wrath 356's per-tick 5-point ring
/// (`Projectile.cs:28983-28992`): five dusts 175 (scale 1.3, noGravity,
/// velocity zeroed) at `position - (vx*0.2*i, -vy*0.2*i)` — the X
/// offset subtracts `vx*0.2*i`, the Y subtracts `(0 - vy*0.2)*i` (so
/// the Y trail rides +vy). No gate draws; the ring runs every tick
/// (the C# block sits after the steering, before the arm's end).
pub(crate) fn spectre_wrath_ring(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for i in 0..5 {
        let ox = p.vel.x * 0.2 * i as f32; // `:28985`
        let oy = (0.0 - p.vel.y * 0.2) * i as f32; // `:28986`
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            175, 0.0, 0.0, 100, Color::default(), 1.3,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:28988`
        d.velocity *= 0.0; // `:28989`
        d.position.x -= ox; // `:28990`
        d.position.y -= oy; // `:28991`
    }
}

// ---------------------------------------------------------------------------
// aiStyle 65 — the Sharknado bolt (`Projectile.cs:29534-29603`).
// ---------------------------------------------------------------------------

/// Site 29549 — the Sharknado bolt 385's post-10 six-dust ring
/// (`Projectile.cs:29544-29554`): six dusts 172 (scale 1.4, noGravity,
/// noLight) at the rotated box-edge point + the random velocity vector;
/// each draws `NextDouble()` (the angle) + `Next(3,8)` (the speed)
/// BEFORE the spawn, then velocity /= 4 and −= velocity. The C# uses
/// the f64 literal π (3.1415927410125732) for the angle and the f32
/// `Math.PI / num503` for the per-dust rotation. `center` is the bolt's
/// Centre; the machine passes the live velocity.
pub(crate) fn sharknado_bolt_ring(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let num503 = 6;
    let center = p.center();
    let norm = p.vel.normalize_or_zero();
    for i in 0..num503 {
        // `:29547` — the box-edge point, rotated by (i - (6/2 - 1))·π/6.
        let edge = norm * Vec2::new(p.w / 2.0, p.h) * 0.75;
        let angle = (i - (num503 / 2 - 1)) as f32 * std::f32::consts::PI / num503 as f32;
        let vector37 = crate::projectile::rotate(edge, angle) + center;
        // `:29548` — the two argument draws: the NextDouble angle (the
        // f64 π literal) + the Next(3,8) speed.
        let a = (rng.next_double() * 3.1415927410125732) as f32 - std::f32::consts::FRAC_PI_2;
        let speed = rng.next_range(3, 8) as f32;
        let vector38 = Vec2::new(a.cos(), a.sin()) * speed;
        // `:29549` — the spawn at vector37 + vector38, speeds vector38×2.
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, vector37 + vector38, 0, 0,
            172, vector38.x * 2.0, vector38.y * 2.0, 100, Color::default(), 1.4,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:29550`
        d.no_light = true; // `:29551`
        d.velocity /= 4.0; // `:29552`
        d.velocity -= p.vel; // `:29553`
    }
}

// ---------------------------------------------------------------------------
// aiStyle 68 — the Molotov cocktail (`Projectile.cs:30166-30238`).
// ---------------------------------------------------------------------------

/// Site 30202 — the Molotov 399's `alpha == 0` fire dust
/// (`Projectile.cs:30189-30207`, flag34 = type 399): the (4,−8) spin
/// point (X −4 when direction == −1) rotated by the rotation, one
/// dust 6 at `Center + spin − (5,5)`, box 4×4, scale 1.5, noGravity;
/// velocity = velocity×0.25 + Normalize(spin), then rotated by
/// −π/2·direction. No gate draws (the alpha==0 window is the gate,
/// the machine checks it). The 669's flag35 two-dust block is kind
/// > 400 — W4-g64's.
pub(crate) fn molotov_fire_dust(
    p: &TrailSlot,
    rotation: f32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:30193-30199` — the spin point.
    let mut spin = Vec2::new(4.0, -8.0);
    if p.direction == -1 {
        spin.x = -4.0;
    }
    let spin = crate::projectile::rotate(spin, rotation);
    // `:30202` — the spawn at Center + spin − (5,5).
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world,
        p.center() + spin - Vec2::splat(5.0), 4, 4,
        6, 0.0, 0.0, 0, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.scale = 1.5; // `:30203`
    d.no_gravity = true; // `:30204`
    // `:30205` — velocity×0.25 + Normalize(spin).
    d.velocity = d.velocity * 0.25 + spin.normalize_or_zero();
    // `:30206` — the −π/2·direction rotation.
    d.velocity = crate::projectile::rotate(
        d.velocity,
        -std::f32::consts::FRAC_PI_2 * p.direction as f32,
    );
}

// ---------------------------------------------------------------------------
// AI_001 — the aiStyle-1 per-kind trail arms (kinds ≤400, batch 5).
// `Projectile.cs:54002-57825`. The contested slice modules (ai001_a/b/c/d,
// special_arrows, projectile_special_bullets, projectile_ai_frostmoon,
// ai_blizzard) keep their flight machines; these emitters ride the C#
// statement positions through the machines' dust seams (research/66).
// ---------------------------------------------------------------------------

/// Sites 55485/55487 — the Hellfire Arrow 41's per-tick pair
/// (`Projectile.cs:55483-55489`): dust 31 (alpha 100, scale 1.6) then
/// dust 6 (alpha 100, scale 2), both noGravity, at position, box w×h.
/// NO explicit draws — the pool internals only.
pub(crate) fn hellfire_arrow_dust(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        31, 0.0, 0.0, 100, Color::default(), 1.6,
    );
    dust.slot_mut(idx).no_gravity = true; // `:55486`
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        6, 0.0, 0.0, 100, Color::default(), 2.0,
    );
    dust.slot_mut(idx).no_gravity = true; // `:55488`
}

/// Site 55005 — the Venom Arrow 282's per-tick dust 171 (`Projectile.cs:
/// 55003-55011`): alpha 100, then the `Next(1,10)*0.1` scale (the draw
/// runs AFTER the spawn — a post-spawn write, not an argument),
/// noGravity, fadeIn 1.5, velocity ×0.25 + v×0.25.
pub(crate) fn venom_arrow_dust(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        171, 0.0, 0.0, 100, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.scale = rng.next_range(1, 10) as f32 * 0.1; // `:55006`
    d.no_gravity = true; // `:55007`
    d.fade_in = 1.5; // `:55008`
    d.velocity *= 0.25; // `:55009`
    d.velocity += p.vel * 0.25; // `:55010`
}

/// Site 57251 — the Frost Arrow 120's dust 67 trail (`Projectile.cs:
/// 57249-57259`, inside the gravity else-if chain — it runs EVERY tick
/// the kind reaches its arm, before the 30-tick gravity pin): one dust
/// at `position - velocity`, box w×h, speeds = velocity, alpha 100,
/// scale 1.2; noGravity, velocity ×0.3. No explicit draws.
pub(crate) fn frost_arrow_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos - p.vel, p.w as i32, p.h as i32,
        67, p.vel.x, p.vel.y, 100, Color::default(), 1.2,
    );
    let d = dust.slot_mut(idx);
    d.no_gravity = true; // `:57252`
    d.velocity *= 0.3; // `:57253`
}

/// Site 56951 — the Blizzard icicle 337's 1-in-2 sparkle (`Projectile.cs:
/// 56938-56955`): the `Next(2) == 0` gate draws every tick the arm runs;
/// taken → one dust 197 at position, box w×h, defaults (alpha 0, scale
/// 1); velocity ×0.5, noGravity.
pub(crate) fn blizzard_sparkle(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:56949` — the gate, always drawn.
    if rng.next_range(0, 2) != 0 {
        return;
    }
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        197, 0.0, 0.0, 0, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.velocity *= 0.5; // `:56952`
    d.no_gravity = true; // `:56953`
}

/// Sites 55143/55152 — the SantaNK1 Missile 350's `alpha == 0` window
/// (`Projectile.cs:55138-55157`, AFTER the machine's alpha −100 fade):
/// the `Next(3) != 0` gate → dust 6 at `Center − (2,4) − v×0.5`, box
/// 4×4, alpha 100; scale ×= `1.3 + Next(10)*0.05` (the draw AFTER the
/// spawn), velocity ×0.2, noGravity + noLight, velocity += v×0.25.
/// Then the `Next(4) == 0` gate → dust 31 at the same point, box 4×4,
/// alpha 100, scale 0.5; fadeIn = `0.6 + Next(5)*0.1`, velocity ×0.05
/// + v×0.25. BOTH gate draws run every tick the window is open.
pub(crate) fn santa_missile_dust(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let at = p.center() - Vec2::new(2.0, 4.0) - p.vel * 0.5; // `:55143`
    // `:55141` — the first gate, always drawn inside the window.
    if rng.next_range(0, 3) != 0 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, at, 4, 4,
            6, 0.0, 0.0, 100, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.scale *= 1.3 + rng.next_range(0, 10) as f32 * 0.05; // `:55144`
        d.velocity *= 0.2; // `:55145`
        d.no_gravity = true; // `:55146`
        d.no_light = true; // `:55147`
        d.velocity += p.vel * 0.25; // `:55148`
    }
    // `:55150` — the second gate, always drawn.
    if rng.next_range(0, 4) == 0 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, at, 4, 4,
            31, 0.0, 0.0, 100, Color::default(), 0.5,
        );
        let d = dust.slot_mut(idx);
        d.fade_in = 0.6 + rng.next_range(0, 5) as f32 * 0.1; // `:55153`
        d.velocity *= 0.05; // `:55154`
        d.velocity += p.vel * 0.25; // `:55155`
    }
}

/// Sites 55177/55186 — the Flaming Wood 325's `alpha == 0` window
/// (`Projectile.cs:55172-55190`, the 350 twin with its own constants):
/// `Next(3) != 0` → dust 6, scale ×= `1.2 + Next(10)*0.05`; `Next(4) ==
/// 0` → dust 31, fadeIn = `0.5 + Next(5)*0.05`, velocity ×0.05 (NO
/// velocity += v — the 350's `:55155` has no twin here).
pub(crate) fn flaming_wood_dust(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let at = p.center() - Vec2::new(2.0, 4.0) - p.vel * 0.5; // `:55177`
    if rng.next_range(0, 3) != 0 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, at, 4, 4,
            6, 0.0, 0.0, 100, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.scale *= 1.2 + rng.next_range(0, 10) as f32 * 0.05; // `:55178`
        d.velocity *= 0.2; // `:55179`
        d.no_gravity = true; // `:55180`
        d.no_light = true; // `:55181`
        d.velocity += p.vel * 0.25; // `:55182`
    }
    if rng.next_range(0, 4) == 0 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, at, 4, 4,
            31, 0.0, 0.0, 100, Color::default(), 0.5,
        );
        let d = dust.slot_mut(idx);
        d.fade_in = 0.5 + rng.next_range(0, 5) as f32 * 0.05; // `:55187`
        d.velocity *= 0.05; // `:55188`
    }
}

/// Site 56081 — the Skull 270's first-tick 10× dust 5 burst
/// (`Projectile.cs:56075-56088`, inside the `localAI[0] == 0` latch the
/// machine already runs): speeds = velocity, alpha 0, scale 2,
/// noGravity; velocity = Normalize(Center − dust.position) × −5 + v/2.
/// No explicit draws (the sound latch is the machine's).
pub(crate) fn skull_first_burst(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let center = p.center();
    for _ in 0..10 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            5, p.vel.x, p.vel.y, 0, Color::default(), 2.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:56082`
        // `:56083-56086` — the inward-then-out velocity.
        d.velocity = (center - d.position).normalize_or_zero();
        d.velocity *= -5.0;
        d.velocity += p.vel / 2.0;
    }
}

/// Site 56680 — the Skull 270's per-tick 2× dust 5 trail (`Projectile.cs:
/// 56676-56686`, the `type == 270` arm of the 270/837 block): dust 5 at
/// `position + (4,4)`, box (w−8)×(h−8), speeds = v×0.2, alpha 100,
/// scale 1.5; position −= v, noGravity, velocity ×0.3. No explicit draws.
pub(crate) fn skull_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..2 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world,
            p.pos + Vec2::splat(4.0), p.w as i32 - 8, p.h as i32 - 8,
            5, p.vel.x * 0.2, p.vel.y * 0.2, 100, Color::default(), 1.5,
        );
        let d = dust.slot_mut(idx);
        d.position -= p.vel; // `:56681`
        d.no_gravity = true; // `:56682`
        d.velocity *= 0.3; // `:56683-56684`
    }
}

/// Site 56722 — the Poison Fang 265's `alpha == 0` dust 163 (`Projectile.
/// cs:56710-56727`, AFTER the machine's alpha −50 fade): speeds =
/// velocity, alpha 100, scale 1.2; noGravity, velocity ×0.3 − v×0.4.
/// No explicit draws. The 355 VenomFang twin ([`venom_fang_dust`]) shares
/// the shape with dust 205.
pub(crate) fn poison_fang_dust(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        163, p.vel.x, p.vel.y, 100, Color::default(), 1.2,
    );
    let d = dust.slot_mut(idx);
    d.no_gravity = true; // `:56723`
    d.velocity *= 0.3; // `:56724`
    d.velocity -= p.vel * 0.4; // `:56725`
}

/// Site 56740 — the Venom Fang 355's `alpha == 0` dust 205 (`Projectile.
/// cs:56728-56745`): the 265 twin with dust 205. No explicit draws.
pub(crate) fn venom_fang_dust(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        205, p.vel.x, p.vel.y, 100, Color::default(), 1.2,
    );
    let d = dust.slot_mut(idx);
    d.no_gravity = true; // `:56741`
    d.velocity *= 0.3; // `:56742`
    d.velocity -= p.vel * 0.4; // `:56743`
}

/// Site 56786 — the Chlorophyte Bullet 207's `alpha < 170` 10-point trail
/// (`Projectile.cs:56778-56793`, the 207/837 block's 207 arm): ten dusts
/// 75 at `position − v/10·i` (i = 0..9), box 1×1; alpha = the slot's
/// alpha, position pinned to the trail point, velocity ×0, noGravity.
/// No explicit draws. The 357 PulseBolt twin ([`pulse_bolt_trail`]) uses
/// dust 206 (W4-f20b's slice-D kind).
pub(crate) fn chlorophyte_bullet_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for i in 0..10 {
        let x = p.pos.x - p.vel.x / 10.0 * i as f32; // `:56784`
        let y = p.pos.y - p.vel.y / 10.0 * i as f32; // `:56785`
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, Vec2::new(x, y), 1, 1,
            75, 0.0, 0.0, 0, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.alpha = p.alpha; // `:56787`
        d.position = Vec2::new(x, y); // `:56788-56789`
        d.velocity *= 0.0; // `:56790`
        d.no_gravity = true; // `:56791`
    }
}

/// Site 56761 — the Pulse Bolt 357's `alpha < 170` 10-point trail
/// (`Projectile.cs:56753-56768`): the 207 twin with dust 206. UNWIRED on
/// this branch — the 357's flight arm is W4-f20 slice D
/// (`projectile_ai001_d`, 4bd2f496; the f20 tip was 5aa190e3 at the
/// first cross-note — slice E added on top, D unchanged), not yet
/// merged. CROSS-NOTE for f20c:
/// this emitter is READY for slice D — the row is already in main
/// (`data.rs:3289`); the wiring is one `step_dust` variant + this call
/// gated `alpha < 170` BEFORE the fade-25 (`:56769`, the trail copies
/// the PRE-fade alpha onto every dust). The full seam is research/199.
/// RETIRE refresh: the f20 tip is now 31386266 (F4/F6/F7/F3/F5 past
/// slice E) — slice D still unchanged underneath; F7 widened
/// `step`/`finish` to `(p, world, npcs, immune)` + the RNG-free
/// `charm_tail` AFTER the flag8 clamp, so the `step_dust` variant
/// threads npcs+immune too and this call still seats BEFORE the
/// fade-25 (C# order: trail < fade < charm tail — no stream collision).
/// No explicit draws.
#[allow(dead_code)]
pub(crate) fn pulse_bolt_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for i in 0..10 {
        let x = p.pos.x - p.vel.x / 10.0 * i as f32; // `:56759`
        let y = p.pos.y - p.vel.y / 10.0 * i as f32; // `:56760`
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, Vec2::new(x, y), 1, 1,
            206, 0.0, 0.0, 0, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.alpha = p.alpha; // `:56762`
        d.position = Vec2::new(x, y); // `:56763-56764`
        d.velocity *= 0.0; // `:56765`
        d.no_gravity = true; // `:56766`
    }
}

// ---------------------------------------------------------------------------
// Unrowed-kind emitters (batch 6) — kinds with NO ported `proj_data` row
// at this tip. The emitters are written + witnessed but UNWIRED (the row
// is the wiring gate, the S1-F-9b convention; the 281 bunny precedent).
// They activate when the d-lanes row the kind. Cited at the C# AI site.
// ---------------------------------------------------------------------------

/// Site 23213 — the Magic Dagger 93's 1-in-5 head dust (`Projectile.cs:
/// 23211-23218`, the aiStyle-2 arm's head, AFTER the wind term): the
/// `Next(5) == 0` gate draws every tick; taken → one dust 57 at position,
/// box w×h, speeds = `v×0.2 + (direction*3, 0)`, alpha 100; noGravity,
/// fadeIn 1, velocity ×0.3. UNWIRED (no 93 row).
#[allow(dead_code)]
pub(crate) fn magic_dagger_drip(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:23211` — the gate, always drawn.
    if rng.next_range(0, 5) != 0 {
        return;
    }
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        57, p.vel.x * 0.2 + (p.direction * 3) as f32, p.vel.y * 0.2,
        100, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.no_gravity = true; // `:23214`
    d.fade_in = 1.0; // `:23215`
    d.velocity *= 0.3; // `:23216-23217`
}

/// Site 24406 — the fairy 1-in-6 sparkle (`Projectile.cs:24395-24409`,
/// the aiStyle-11 light-pet head): the `Next(6) == 0` gate draws every
/// tick; taken → one dust (56 blue / 73 pink / 74 green, the `dust_type`
/// argument the machine picks) at position, box w×h, alpha 200, scale
/// 0.8; velocity ×0.3. The shader write (`:24408`) is a visual, skipped.
/// UNWIRED at this tip (the 72/86/87 fairy rows are W4-d2's, unmerged).
#[allow(dead_code)]
pub(crate) fn fairy_sparkle(
    p: &TrailSlot,
    dust_type: i32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:24395` — the gate, always drawn.
    if rng.next_range(0, 6) != 0 {
        return;
    }
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        dust_type, 0.0, 0.0, 200, Color::default(), 0.8,
    );
    dust.slot_mut(idx).velocity *= 0.3; // `:24407`
}

/// Site 23985 — the natural FallingStar 12's 1-in-20 sparkle (`Projectile.
/// cs:23970-23987`, the `type == 12 || type == 955` block): the screen-
/// gated gore (`:23973-23981`, the `Next(6)` gate + the SelectRandom
/// 16/17/17/17 type pick, the anniversary 16/16/16/17 RE-PICK — both
/// `Next(4)` draws stay, the second wins) then the
/// light 0.9 (`:23982`) then the `Next(20) == 0 || (anniversary &&
/// Next(15) == 0)` dust gate → dust 58 at v×0.5, alpha 150, scale 1.2.
/// The gore ARGUMENT draws are consumed (the body is W4-d55's). UNWIRED
/// at this tip (the 12 row is W4-d15's, unmerged).
#[allow(dead_code)]
pub(crate) fn natural_falling_star_sparkle(
    p: &TrailSlot,
    tenth_anniversary: bool,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:23973-23981` — the screen-gated gore: the screen-intersect gate
    // folds true (the single-player view, the d52 convention), the
    // `Next(6)` gate draws, the taken branch draws the SelectRandom type
    // (one `Next(4)` — `Utils.SelectRandom` over 4 entries). On an
    // anniversary world the C# RE-PICKS (`:23976-23978`) — BOTH `Next(4)`
    // draws stay on the stream, the second value wins (the g16
    // `falling_star_trail` pin).
    if rng.next_range(0, 6) == 0 {
        let _ = rng.next_range(0, 4); // SelectRandom(16,17,17,17)
        if tenth_anniversary {
            let _ = rng.next_range(0, 4); // SelectRandom(16,16,16,17)
        }
    }
    // `:23983` — the dust gate: `Next(20) == 0 || (anniversary && Next(15)==0)`.
    // The Next(20) always draws; the Next(15) only on anniversary + a
    // refused Next(20) (the `||` short-circuit).
    let take = rng.next_range(0, 20) == 0
        || (tenth_anniversary && rng.next_range(0, 15) == 0);
    if take {
        dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            58, p.vel.x * 0.5, p.vel.y * 0.5, 150, Color::default(), 1.2,
        );
    }
}

/// Site 26606 — the Icewater Spit 177's 3× dust 137 trail (`Projectile.cs:
/// 26602-26610`, the aiStyle-28 frost family): per dust the alpha argument
/// `Next(0,101)` and the scale argument `1 + Next(-20,40)*0.01` draw BEFORE
/// the spawn; speeds = velocity, box w×h; noGravity, velocity ×0.3.
/// UNWIRED (no 177 row).
#[allow(dead_code)]
pub(crate) fn icewater_spit_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..3 {
        // `:26606` — the two argument draws (alpha, then scale).
        let alpha = rng.next_range(0, 101);
        let scale = 1.0 + rng.next_range(-20, 40) as f32 * 0.01;
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            137, p.vel.x, p.vel.y, alpha, Color::default(), scale,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:26607`
        d.velocity *= 0.3; // `:26608`
    }
}

/// Site 26615 — the Ice Bolt 118's 2× dust 92 trail (`Projectile.cs:
/// 26611-26619`): speeds = velocity, alpha 50, scale 1.2; noGravity,
/// velocity ×0.3. No explicit draws. UNWIRED (no 118 row).
#[allow(dead_code)]
pub(crate) fn ice_bolt_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..2 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            92, p.vel.x, p.vel.y, 50, Color::default(), 1.2,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:26616`
        d.velocity *= 0.3; // `:26617`
    }
}

/// Site 26624 — the 119/128/359 frost trio's 3× dust 92 trail
/// (`Projectile.cs:26620-26628`): the 118 shape with 3 dusts. The 359
/// FrostBolt is rowed (batch 2's `frost_blast_trail` is the 309 twin);
/// the 119 FrostBoltSword stays UNWIRED (no row on any pushed tip);
/// the 128 FrostBlastHostile is ROWED on W4-g8 `0a4b76e3f` (retire
/// re-probe) — activates at g8's merge, the call in its
/// `ai_frost_bolt` before the `ai[1]` latch (research/199).
#[allow(dead_code)]
pub(crate) fn frost_sword_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..3 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            92, p.vel.x, p.vel.y, 50, Color::default(), 1.2,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:26625`
        d.velocity *= 0.3; // `:26626`
    }
}

/// Site 26642 — the Rune Blast 129's 6× dust 106 trail (`Projectile.cs:
/// 26638-26647`): speeds = velocity, alpha 100; noGravity, then the
/// velocity ×`(0.1 + Next(4)*0.1)` and scale ×`(1 + Next(5)*0.1)`
/// post-spawn draws (one Next(4) + one Next(5) per dust, AFTER the spawn).
/// UNWIRED on this branch — the 129 row landed on W4-g5 `96f074959`
/// (retire re-probe); its `ai_frost_bolt` census block consumes the
/// SAME 6×[Next(4)+Next(5)] draws (bodies skipped) — the merge
/// REPLACES that block with this call (research/199).
#[allow(dead_code)]
pub(crate) fn rune_blast_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..6 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            106, p.vel.x, p.vel.y, 100, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:26643`
        d.velocity *= 0.1 + rng.next_range(0, 4) as f32 * 0.1; // `:26644`
        d.scale *= 1.0 + rng.next_range(0, 5) as f32 * 0.1; // `:26645`
    }
}

/// Site 24903 — the Smoke Bomb 196's `Next(1,3)`-count dust 31 burst
/// (`Projectile.cs:24898-24910`, the aiStyle-14 arm): the count draws
/// FIRST (`Next(1,3)` = 1 or 2 dusts), then per dust the spawn (alpha
/// 100) followed by the post-spawn draws: alpha += `Next(100)`, velocity
/// ×0.3, velocity.X += `Next(-10,11)*0.025`, velocity.Y −= `0.4 +
/// Next(-3,14)*0.15`, fadeIn = `1.25 + Next(20)*0.15`. UNWIRED (no 196 row).
#[allow(dead_code)]
pub(crate) fn smoke_bomb_burst(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:24900` — the count argument draw.
    let count = rng.next_range(1, 3);
    for _ in 0..count {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            31, 0.0, 0.0, 100, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.alpha += rng.next_range(0, 100); // `:24904`
        d.velocity *= 0.3; // `:24905`
        d.velocity.x += rng.next_range(-10, 11) as f32 * 0.025; // `:24906`
        d.velocity.y -= 0.4 + rng.next_range(-3, 14) as f32 * 0.15; // `:24907`
        d.fade_in = 1.25 + rng.next_range(0, 20) as f32 * 0.15; // `:24908`
    }
}

/// Sites 25032/25038 — the Boulder Staff of Earth 261's `localAI[0] > 0`
/// dust window (`Projectile.cs:25017-25042`, the aiStyle-14 arm): the
/// machine decrements localAI[0] and computes `maxValue` (5, doubled to
/// 10 below 20, tripled to 15 below 10); the `Next(maxValue) == 0` gate →
/// dust 31 Perfect at `Center + NextVector2Circular(w/2, h/2)`, velocity
/// ×0.33, scale 0.7; then a SECOND `Next(maxValue) == 0` gate → dust 228
/// Perfect at `Center + NextVector2Circular(w/2, h/2)`, velocity =
/// `NextVector2Circular(3,3)`, scale 0.6, velocity ×0.33. Both gates draw
/// every tick the window is open. UNWIRED (no 261 row).
#[allow(dead_code)]
pub(crate) fn boulder_staff_dust(
    p: &TrailSlot,
    max_value: i32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let center = p.center();
    // `:25030-25035` — the first gate + the dust 31 Perfect.
    if rng.next_range(0, max_value) == 0 {
        // The circular point: TWO NextFloat draws (the unit angle + the
        // radius scale), consumed as the position ARGUMENT before the spawn.
        let point = center + next_vector2_circular(rng, p.w / 2.0, p.h / 2.0);
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, point, 0, 0,
            31, 0.0, 0.0, 0, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.position = point; // NewDustPerfect pins the position
        d.velocity *= 0.33; // `:25033`
        d.scale = 0.7; // `:25034`
    }
    // `:25036-25041` — the second gate + the dust 228 Perfect.
    if rng.next_range(0, max_value) == 0 {
        let point = center + next_vector2_circular(rng, p.w / 2.0, p.h / 2.0);
        // The velocity argument: NextVector2Circular(3,3) — TWO NextFloat.
        let vel = next_vector2_circular(rng, 3.0, 3.0);
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, point, 0, 0,
            228, vel.x, vel.y, 0, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.position = point;
        d.velocity = vel; // NewDustPerfect pins the velocity
        d.scale = 0.6; // `:25039`
        d.velocity *= 0.33; // `:25040`
    }
}

/// Site 27936 — the Chlorophyte Orb 229's 4× dust 157 trail (`Projectile.
/// cs:27922-27940`, the aiStyle-44 arm): per dust the point =
/// `Center + NextVector2Square(-4,4)` (TWO NextDouble draws, the position
/// argument), dust 157 Perfect, velocity = v×0.25, alpha 0, scale 0.4;
/// noGravity, scale = 1.4 (the post-spawn write overrides the 0.4).
/// UNWIRED on this branch — the 229 row landed on W4-g2 `ee857a368`
/// (retire re-probe); its `ai_spear_subshot_44` 229 arm skips the
/// dust AND its draws — this emitter re-arms both at g2's merge
/// (research/199).
#[allow(dead_code)]
pub(crate) fn chlorophyte_orb_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let center = p.center();
    for _ in 0..4 {
        // `:27936` — the square point (two NextDouble draws) + the
        // velocity argument v×0.25.
        let point = center + next_vector2_square(rng, -4.0, 4.0);
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, point, 0, 0,
            157, p.vel.x * 0.25, p.vel.y * 0.25, 0, Color::default(), 0.4,
        );
        let d = dust.slot_mut(idx);
        d.position = point; // NewDustPerfect pins the position
        d.velocity = p.vel * 0.25; // NewDustPerfect pins the velocity
        d.no_gravity = true; // `:27937`
        d.scale = 1.4; // `:27938`
    }
}

/// Site 27327 — the Tiny Eater 307's 3× dust 184 trail (`Projectile.cs:
/// 27310-27333`, the aiStyle-36 arm's `type == 307` block): per dust the
/// point = `Center − v/3·i` (i = 0..2), dust 184 at position box w×h;
/// position pinned to the trail point, velocity ×0, scale 0.5. No
/// explicit draws. UNWIRED (no 307 row).
#[allow(dead_code)]
pub(crate) fn tiny_eater_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let center = p.center();
    for i in 0..3 {
        let ox = p.vel.x / 3.0 * i as f32; // `:27325`
        let oy = p.vel.y / 3.0 * i as f32; // `:27326`
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            184, 0.0, 0.0, 0, Color::default(), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.position = Vec2::new(center.x - ox, center.y - oy); // `:27328-27329`
        d.velocity *= 0.0; // `:27330`
        d.scale = 0.5; // `:27331`
    }
}

/// Site 26754 — the Ornament Friendly 335's gem sparkle (`Projectile.cs:
/// 26722-26758`, the aiStyle-30 arm's `type == 335` else branch, the
/// `ai[0] >= 0` window): the `Next(Max(4, 8 − (int)v.Length())) == 0`
/// gate draws every tick; taken → the colour picks by frame (0→
/// (255,100,100), 1→(100,255,100), 2→(100,100,255), 3→(255,255,100),
/// else White), dust 43 at `position + (5,5)`, box (w−10)×(h−10), alpha
/// 254, the picked colour; velocity = v×0.75. UNWIRED (no 335 row).
#[allow(dead_code)]
pub(crate) fn ornament_sparkle(
    p: &TrailSlot,
    frame: i32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:26735` — the gate: Next(Max(4, 8 − (int)speed)).
    let max = (8 - p.vel.length() as i32).max(4);
    if rng.next_range(0, max) != 0 {
        return;
    }
    // `:26737-26752` — the colour by frame.
    let color = match frame {
        0 => Color { r: 255, g: 100, b: 100, a: 255 },
        1 => Color { r: 100, g: 255, b: 100, a: 255 },
        2 => Color { r: 100, g: 100, b: 255, a: 255 },
        3 => Color { r: 255, g: 255, b: 100, a: 255 },
        _ => Color { r: 255, g: 255, b: 255, a: 255 },
    };
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world,
        p.pos + Vec2::splat(5.0), p.w as i32 - 10, p.h as i32 - 10,
        43, 0.0, 0.0, 254, color, 1.0,
    );
    dust.slot_mut(idx).velocity = p.vel * 0.75; // `:26755`
}

/// Site 28343 — the Inferno Hostile Bolt 291's 10× dust 174 trail
/// (`Projectile.cs:28325-28349`, the aiStyle-50 arm's `type == 291`
/// block): the 295 bolt twin with 10 dusts (the 295's
/// [`inferno_bolt_trail`] draws 8). alpha 100, scale 1.2, noGravity,
/// velocity ×0.5 + v×0.1. No explicit draws. UNWIRED (no 291 row).
#[allow(dead_code)]
pub(crate) fn inferno_hostile_bolt_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..10 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            174, 0.0, 0.0, 100, Color::default(), 1.2,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:28344`
        d.velocity *= 0.5; // `:28345`
        d.velocity += p.vel * 0.1; // `:28346`
    }
}

/// Site 28539 — the Vampire Heal 305's 3× dust 183 trail (`Projectile.cs:
/// 28533-28545`, the aiStyle-52 heal-orb arm's `type == 305` block): per
/// dust the point = `position − (v.x*0.334*i, −v.y*0.334*i)` (the Y
/// offset SUBTRACTS a negative, so it rides +vy), dust 183 at position
/// box w×h, alpha 100, scale 1.1; noGravity, velocity ×0, position −=
/// the offset. No explicit draws. UNWIRED at this tip (the 305 row is
/// W4-d6's, unmerged).
#[allow(dead_code)]
pub(crate) fn vampire_heal_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for i in 0..3 {
        let ox = p.vel.x * 0.334 * i as f32; // `:28537`
        let oy = (0.0 - p.vel.y * 0.334) * i as f32; // `:28538`
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            183, 0.0, 0.0, 100, Color::default(), 1.1,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:28540`
        d.velocity *= 0.0; // `:28541`
        d.position.x -= ox; // `:28542`
        d.position.y -= oy; // `:28543`
    }
}

/// Site 28552 — the Spirit Heal 298's 5× dust 175 trail (`Projectile.cs:
/// 28546-28558`, the aiStyle-52 heal-orb arm's else block): the 305 twin
/// with 5 dusts, dust 175, scale 1.3, the 0.2 velocity factor. No
/// explicit draws. UNWIRED at this tip (the 298 row is W4-d6's, unmerged).
#[allow(dead_code)]
pub(crate) fn spirit_heal_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for i in 0..5 {
        let ox = p.vel.x * 0.2 * i as f32; // `:28550`
        let oy = (0.0 - p.vel.y * 0.2) * i as f32; // `:28551`
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
            175, 0.0, 0.0, 100, Color::default(), 1.3,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:28553`
        d.velocity *= 0.0; // `:28554`
        d.position.x -= ox; // `:28555`
        d.position.y -= oy; // `:28556`
    }
}

/// Sites 29167/29191 — the Water Gun 358's stream dust (`Projectile.cs:
/// 29158-29196`, the aiStyle-60 gun arm's `type == 358` block): 6× dust
/// 211 at `position + (6,6)`, box (w−12)×(h−12), alpha 75, scale 1.2;
/// per dust THREE `Next(2) == 0` alpha gates (each taken adds 25 to
/// alpha), then noGravity, velocity ×0.3 + v×0.5, position = Center −
/// v/6·i, velocity ×0.2. Then the `Next(4) == 0` extra gate → dust 211
/// scale 0.65, velocity ×0.5 + v×0.5. UNWIRED at this tip (the 358 row
/// is W4-d6's, unmerged).
#[allow(dead_code)]
pub(crate) fn water_gun_stream(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let center = p.center();
    for i in 0..6 {
        let ox = p.vel.x / 6.0 * i as f32; // `:29164`
        let oy = p.vel.y / 6.0 * i as f32; // `:29165`
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world,
            p.pos + Vec2::splat(6.0), p.w as i32 - 12, p.h as i32 - 12,
            211, 0.0, 0.0, 75, Color::default(), 1.2,
        );
        let d = dust.slot_mut(idx);
        // `:29168-29179` — the three alpha gates (each draws Next(2)).
        if rng.next_range(0, 2) == 0 {
            d.alpha += 25;
        }
        if rng.next_range(0, 2) == 0 {
            d.alpha += 25;
        }
        if rng.next_range(0, 2) == 0 {
            d.alpha += 25;
        }
        d.no_gravity = true; // `:29180`
        d.velocity *= 0.3; // `:29181`
        d.velocity += p.vel * 0.5; // `:29182`
        d.position = Vec2::new(center.x - ox, center.y - oy); // `:29183-29185`
        d.velocity *= 0.2; // `:29186`
    }
    // `:29188-29194` — the extra-dust gate.
    if rng.next_range(0, 4) == 0 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world,
            p.pos + Vec2::splat(6.0), p.w as i32 - 12, p.h as i32 - 12,
            211, 0.0, 0.0, 75, Color::default(), 0.65,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 0.5; // `:29192`
        d.velocity += p.vel * 0.5; // `:29193`
    }
}

// ---------------------------------------------------------------------------
// Batch 7 — the owed AI_001 unrowed-kind emitters (55/174/176/299/374/376,
// the research/66 remainder census). Written + witnessed UNWIRED: the rows
// live on UNMERGED branches (55 on W4-d22 `204e0651`, 299 on W4-c3
// `f6b0468d`) or nowhere yet (174/176/374/376 — the all-branch sweep) —
// the row is the wiring gate (the S1-F-9b convention). The activation
// checklist (research/199, was 67 — the registry-150 rename) names
// each merge + call site.
// ---------------------------------------------------------------------------

/// Site 55492 — the Hornet Stinger 55's per-tick dust (`Projectile.cs:
/// 55490-55494`, AI_001): ONE dust 18 at position, box w×h, alpha 0,
/// scale 0.9; noGravity. No gate draws — unconditional every tick.
/// UNWIRED at this tip (the 55 row + `ai_hornet_stinger` arm are W4-d22's
/// `204e0651`, unmerged; its arm body-skips this block).
#[allow(dead_code)]
pub(crate) fn hornet_stinger_trail(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        18, 0.0, 0.0, 0, Color::default(), 0.9,
    );
    dust.slot_mut(idx).no_gravity = true; // `:55493`
}

/// Site 55036 — the Ice Spike 174's `alpha == 0` dust (`Projectile.cs:
/// 55032-55040`, AI_001, BEFORE the machine's alpha −50 fade at `:55041`):
/// ONE dust 76 at `oldPosition − velocity×3`, box w×h, alpha 50;
/// noGravity + noLight, velocity ×0.5. No explicit draws. `old_pos` is
/// the slot's `base.oldPosition` latch (`Projectile.cs:16766` region —
/// the trident `old_vel` precedent). UNWIRED (no 174 row on any pushed
/// tip; the Frost Legion's spike, `SetDefaults :2602-2611`).
#[allow(dead_code)]
pub(crate) fn ice_spike_dust(
    p: &TrailSlot,
    old_pos: Vec2,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if p.alpha != 0 {
        return; // `:55034` — the window closes after the first fade.
    }
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, old_pos - p.vel * 3.0, p.w as i32, p.h as i32,
        76, 0.0, 0.0, 50, Color::default(), 1.0,
    );
    let d = dust.slot_mut(idx);
    d.no_gravity = true; // `:55037`
    d.no_light = true; // `:55038`
    d.velocity *= 0.5; // `:55039`
}

/// Site 55113 — the Jungle Spike 176's `alpha == 0` dust (`Projectile.cs:
/// 55109-55118`, AI_001, BEFORE the alpha −50 fade at `:55119`): ONE dust
/// 22 at `oldPosition`, box w×h, alpha 100, scale 0.5; noGravity +
/// noLight, velocity ×0.15, fadeIn 0.8. No explicit draws. UNWIRED (no
/// 176 row on any pushed tip; `SetDefaults :2621-2629`).
#[allow(dead_code)]
pub(crate) fn jungle_spike_dust(
    p: &TrailSlot,
    old_pos: Vec2,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if p.alpha != 0 {
        return; // `:55111`
    }
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, old_pos, p.w as i32, p.h as i32,
        22, 0.0, 0.0, 100, Color::default(), 0.5,
    );
    let d = dust.slot_mut(idx);
    d.no_gravity = true; // `:55114`
    d.no_light = true; // `:55115`
    d.velocity *= 0.15; // `:55116`
    d.fade_in = 0.8; // `:55117`
}

/// Sites 56638/56650 — the Shadowflames 299's burst + trail
/// (`Projectile.cs:56631-56656`, AI_001). `local_ai0` is the counter
/// BEFORE the C# `:56645` increment: at 6 → 40× dust 181 (alpha 100,
/// default scale; velocity ×3 + v×0.75, scale ×1.2, noGravity); then
/// the caller increments; past 6 → 3× dust 181 per tick (speeds =
/// v×0.2, alpha 100; velocity ×0.6, scale ×1.4, noGravity). The
/// `localAI[0]++` + the Item8 cue stay the machine's (the c3 slice-A
/// arm owns them). No explicit draws. UNWIRED at this tip (the 299 row
/// + slice-A arm are W4-c3's `f6b0468d`, unmerged; its arm body-skips
/// both dust loops).
#[allow(dead_code)]
pub(crate) fn shadowflames_dust(
    p: &TrailSlot,
    local_ai0: f32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:56633-56644` — the tick-6 burst (the counter pre-increment).
    if local_ai0 == 6.0 {
        for _ in 0..40 {
            let idx = dust.new_dust(
                &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
                181, 0.0, 0.0, 100, Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.velocity *= 3.0; // `:56639`
            d.velocity += p.vel * 0.75; // `:56640`
            d.scale *= 1.2; // `:56641`
            d.no_gravity = true; // `:56642`
        }
    }
    // `:56646-56655` — the post-6 trail (the counter AFTER the `:56645`
    // increment — the caller passes the pre-increment value, so the
    // C# `localAI[0] > 6` reads `local_ai0 + 1 > 6` here).
    if local_ai0 + 1.0 > 6.0 {
        for _ in 0..3 {
            let idx = dust.new_dust(
                &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
                181, p.vel.x * 0.2, p.vel.y * 0.2, 100, Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.velocity *= 0.6; // `:56651`
            d.scale *= 1.4; // `:56652`
            d.no_gravity = true; // `:56653`
        }
    }
}

/// Site 55553 — the Hornet Stinger 374's 1-in-2 dust (`Projectile.cs:
/// 55544-55557`, AI_001; the `localAI[0]` Item17 latch is the machine's):
/// the `Next(2) == 0` gate draws every tick; taken → ONE dust 18 at
/// position, box w×h, alpha 0, scale 0.9; noGravity, velocity ×0.5.
/// UNWIRED (no 374 row on any pushed tip; the Hornet minion's shot,
/// `SetDefaults :4576-4586` — scale ×0.9 at spawn).
#[allow(dead_code)]
pub(crate) fn hornet_minion_stinger_dust(
    p: &TrailSlot,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:55551` — the gate, always drawn.
    if rng.next_range(0, 2) != 0 {
        return;
    }
    let idx = dust.new_dust(
        &mut DustDraw(rng), ctx, world, p.pos, p.w as i32, p.h as i32,
        18, 0.0, 0.0, 0, Color::default(), 0.9,
    );
    let d = dust.slot_mut(idx);
    d.no_gravity = true; // `:55554`
    d.velocity *= 0.5; // `:55555`
}

/// Site 55574 — the Imp Fireball 376's post-3 dust (`Projectile.cs:
/// 55558-55586`, AI_001). `local_ai0` is the counter AFTER the C#
/// `:55564` increment (the machine owns the Item20 latch + the
/// increment): past 3 → `count` dusts 6 (1, or 2 past 5) at
/// `position + (0,2)`, box w×h, speeds = v×0.2, alpha 100, scale 2;
/// noGravity, velocity ×0.3 per axis, noLight. The `wet && !lavaWet`
/// Kill (`:55580-55584`) is the machine's. No explicit draws. UNWIRED
/// (no 376 row on any pushed tip; the Flying Imp's shot, `SetDefaults
/// :4600-4614`).
#[allow(dead_code)]
pub(crate) fn imp_fireball_dust(
    p: &TrailSlot,
    local_ai0: f32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if local_ai0 <= 3.0 {
        return; // `:55565`
    }
    let count = if local_ai0 > 5.0 { 2 } else { 1 }; // `:55567-55571`
    for _ in 0..count {
        let idx = dust.new_dust(
            &mut DustDraw(rng), ctx, world,
            p.pos + Vec2::new(0.0, 2.0), p.w as i32, p.h as i32,
            6, p.vel.x * 0.2, p.vel.y * 0.2, 100, Color::default(), 2.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:55575`
        d.velocity *= 0.3; // `:55576-55577` (both axes — the Vec2 mul)
        d.no_light = true; // `:55578`
    }
}

// ---------------------------------------------------------------------------
// Witnesses — WRITTEN NOT RUN (code-only mode). Each mirrors the C#
// draw sequence on a recording stream + a scratch pool with the
// permissive ctx (the npc.rs `dust_ctx` convention), so the pool never
// culls and every spawn lands.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::TILE_PX;

    /// A recording stream: every `(min, max)` range draw and every
    /// float lands in order (the `projectile_ai_darts` Recorder shape).
    struct Recorder {
        ranges: Vec<(i32, i32)>,
        floats: usize,
        /// The value every range draw returns (the gate-forcing knob).
        roll: i32,
    }
    impl Recorder {
        fn new(roll: i32) -> Self {
            Self { ranges: Vec::new(), floats: 0, roll }
        }
    }
    impl DropRng for Recorder {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            self.roll
        }
        fn next_float(&mut self) -> f32 {
            self.floats += 1;
            0.5
        }
    }

    fn world() -> World {
        World::new("t".into(), 200, 120)
    }

    /// The permissive ctx (the whole world on-screen, full budget) —
    /// the pool never culls, so every spawn lands and the draw count
    /// matches the live empty-pool path (the npc.rs `dust_ctx`).
    fn ctx(w: &World) -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        }
    }

    fn slot(kind_pos: Vec2, vel: Vec2) -> TrailSlot {
        TrailSlot {
            pos: kind_pos,
            w: 16.0,
            h: 16.0,
            vel,
            scale: 1.0,
            alpha: 0,
            direction: 1,
            old_vel: Vec2::ZERO,
        }
    }

    /// The live dust count (the sentinel excluded).
    fn live(dust: &DustPool) -> usize {
        dust.slots()[..tr_core::particles::DUST_SENTINEL]
            .iter()
            .filter(|d| d.active)
            .count()
    }

    /// `Dust.NewDust`'s default-block scale (`Dust.cs:155-160`):
    /// `(1 + Next(-20, 21) * 0.01) * Scale` — pin the 41-step quantum.
    fn scale_from(actual: f32, scale: f32) -> bool {
        let k = (actual / scale - 1.0) * 100.0;
        let q = k.round();
        (k - q).abs() < 0.02 && (-20.0..=20.0).contains(&q)
    }

    /// W4-g63 — the 54 drip: the `Next(20)` gate draws EVERY tick; a
    /// refused gate spawns nothing, a taken gate spawns ONE dust 40
    /// whose velocity carries the v×0.1 speeds (plus the pool jitter).
    #[test]
    fn w4_g63_the_poisoned_knife_drip_gates_every_tick() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 2.0));
        let mut dust = DustPool::new();
        // Refused gate (roll 1): one draw, no dust.
        let mut rng = Recorder::new(1);
        poisoned_knife_drip(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges, vec![(0, 20)]);
        assert_eq!(live(&dust), 0);
        // Taken gate (roll 0): the gate + the 7 NewDust internals
        // (2 position, 2 velocity, 1 frame row, 1 scale = 6 range
        // draws — the pressure bands are skipped below 0.5·6000).
        let mut rng = Recorder::new(0);
        poisoned_knife_drip(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges[0], (0, 20), "the gate first");
        assert_eq!(live(&dust), 1);
        let d = dust.slots().iter().find(|d| d.active).unwrap();
        assert_eq!(d.dust_type, 40);
        assert!((d.scale - 0.75).abs() < 0.2, "0.75 × the ±0.2 jitter");
    }

    /// W4-g63 — the 162 burst: 10 + 5×2 = 20 dusts, then the gore
    /// argument roll LAST; the ember pair's first dust is noGravity.
    #[test]
    fn w4_g63_the_frost_shard_burst_draws_twenty_and_the_gore_roll() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(3.0, -1.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        frost_shard_burst(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 20, "10 smoke + 5 pairs");
        assert_eq!(*rng.ranges.last().unwrap(), (61, 64), "the gore roll last");
        let types: Vec<i32> = dust.slots()[..20].iter().map(|d| d.dust_type).collect();
        assert_eq!(types[..10], [31; 10]);
        assert_eq!(types[10..], [6; 10]);
        assert!(dust.slot(10).no_gravity, "the pair's first is noGravity");
        assert!(!dust.slot(11).no_gravity, "the pair's second is not");
    }

    /// W4-g63 — the 240 burst: 7 + 3×2 = 13 dusts + the gore roll.
    #[test]
    fn w4_g63_the_dutchman_shell_burst_draws_thirteen() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(2.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        dutchman_shell_burst(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 13, "7 smoke + 3 pairs");
        assert_eq!(*rng.ranges.last().unwrap(), (61, 64));
    }

    /// W4-g63 — the 306 trail: four dust 184 at the Centre − v/4·i
    /// points, velocity zeroed, scale 0.7; the alpha > 200 gate skips
    /// whole (no draws).
    #[test]
    fn w4_g63_the_terra_beam_trail_pins_four_points() {
        let w = world();
        let c = ctx(&w);
        let mut p = slot(Vec2::new(100.0, 100.0), Vec2::new(8.0, 4.0));
        p.alpha = 200;
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        terra_beam_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 4);
        // The Centre is (108, 108); the offsets are v/4·i = (2,1)·i.
        for i in 0..4 {
            let d = dust.slot(i);
            assert_eq!(d.dust_type, 184);
            assert!((d.position.x - (108.0 - 2.0 * i as f32)).abs() < 1e-4);
            assert!((d.position.y - (108.0 - 1.0 * i as f32)).abs() < 1e-4);
            assert_eq!(d.velocity, Vec2::ZERO);
            assert!((d.scale - 0.7).abs() < 1e-6);
        }
        // Above the gate: nothing, no draws.
        p.alpha = 201;
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        terra_beam_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 0);
        assert!(rng.ranges.is_empty());
    }

    /// W4-g63 — the Water Bolt tail: unbounced draws NO centre-puff
    /// gate (the `&&` short-circuit), the five-point trail runs (the
    /// `||` left operand), the nested `Next(5)` sixth fires on roll 0.
    #[test]
    fn w4_g63_the_water_bolt_trail_short_circuits_like_the_csharp() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(6.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        water_bolt_trail(&p, false, &mut rng, &mut dust, &c, &w);
        // No (0,2) centre gate; the trail's nested (0,5) fires.
        assert!(!rng.ranges.contains(&(0, 2)), "the unbounced puff gate skips");
        assert_eq!(live(&dust), 6, "5 trail + the nested sixth");
        // Bounced + roll 0: the centre puff fires, then the trail gate
        // (0,5)==0 runs the trail, then the early-return gate is NOT
        // reached (the C# order: puff, trail gate, trail, sixth).
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        water_bolt_trail(&p, true, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges[0], (0, 2), "the bounced puff gate first");
        assert_eq!(live(&dust), 7, "the centre puff + 5 + the sixth");
    }

    /// W4-g63 — the Aqua gravity trail's early return: bounced +
    /// `Next(2) != 0` returns TRUE after the puff gate, spawning
    /// nothing further (the C# `return` leaves AI(), not Update()).
    #[test]
    fn w4_g63_the_aqua_trail_early_return_keeps_the_draw_order() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(6.0, 0.0));
        let mut dust = DustPool::new();
        // Roll 1: the puff gate (0,2) refuses, the return gate (0,2)
        // takes the != 0 branch -> TRUE, no trail.
        let mut rng = Recorder::new(1);
        let returned = aqua_gravity_trail(&p, true, &mut rng, &mut dust, &c, &w);
        assert!(returned);
        assert_eq!(rng.ranges, vec![(0, 2), (0, 2)]);
        assert_eq!(live(&dust), 0);
        // Roll 0: the puff fires, the return gate passes, the 3-point
        // trail + the nested (0,8) sixth run.
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        let returned = aqua_gravity_trail(&p, true, &mut rng, &mut dust, &c, &w);
        assert!(!returned);
        assert_eq!(live(&dust), 5, "the puff + 3 trail + the sixth");
        assert_eq!(rng.ranges[0], (0, 2));
        // The puff's NewDust internals sit between the two gates
        // (`:24599-24607`), so count the two Next(2) gates rather than
        // indexing.
        assert_eq!(
            rng.ranges.iter().filter(|r| **r == (0, 2)).count(),
            2,
            "the puff gate + the return gate"
        );
        assert_eq!(
            rng.ranges.iter().filter(|r| **r == (0, 8)).count(),
            1,
            "the sixth-puff gate"
        );
    }

    /// W4-g63 — the ice block's placed phase: the -1 tick bursts 10
    /// (no gate draw), every later tick draws the (0,30) gate.
    #[test]
    fn w4_g63_the_ice_block_placed_burst_then_drip() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::ZERO);
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        ice_block_placed_dust(&p, true, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 10);
        // The burst's NewDust internals still draw; the DRIP gate
        // (`Next(30)`, `:25681`) is the one that must not run.
        assert!(!rng.ranges.contains(&(0, 30)), "the burst tick draws no drip gate");
        let mut rng = Recorder::new(1);
        ice_block_placed_dust(&p, false, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges, vec![(0, 30)], "the drip gate every later tick");
        assert_eq!(live(&dust), 10, "roll 1 refuses the drip");
    }

    /// W4-g63 — the 281 bunny burst mirrors the 162 shape (20 dusts +
    /// the gore roll) at the aiStyle-49 site.
    #[test]
    fn w4_g63_the_bunny_burst_mirrors_the_frost_shard() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(3.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        bunny_burst(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 20);
        assert_eq!(*rng.ranges.last().unwrap(), (61, 64));
    }

    /// W4-g63 — the thorn fade-cross gate: alpha 168 (+5 >= 170) fires
    /// the Nettle 8× dust 7; alpha 164 (+5 = 169 < 170) skips whole.
    #[test]
    fn w4_g63_the_thorn_fade_cross_gate() {
        let w = world();
        let c = ctx(&w);
        let mut p = slot(Vec2::new(100.0, 100.0), Vec2::new(32.0, 0.0));
        p.alpha = 168;
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        thorn_fade_burst(&p, true, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 8, "the Nettle arm's 8 dust 7");
        assert!(dust.slots()[..8].iter().all(|d| d.dust_type == 7 && d.no_gravity));
        p.alpha = 164;
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        thorn_fade_burst(&p, true, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 0, "below the crossing window");
        // The Vilethorn default arm: 3× dust 18 + 1× dust 14.
        p.alpha = 165;
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        thorn_fade_burst(&p, false, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 4);
        assert_eq!(dust.slot(3).dust_type, 14);
    }

    /// W4-g63 — the 114 trident trail's two-part gate: the Next(2)
    /// short-circuits the float gate; a taken pair draws the scale
    /// argument BEFORE the spawn and the circular pair AFTER (the
    /// C# order: 2 gates + 1 scale + 6 internals + 2 circular floats).
    #[test]
    fn w4_g63_the_trident_trail_gate_order() {
        let w = world();
        let c = ctx(&w);
        let mut p = slot(Vec2::new(100.0, 100.0), Vec2::new(6.0, 0.0));
        p.old_vel = Vec2::new(5.0, 1.0);
        // Refused Next(2) (roll 1): one draw, no dust, no floats.
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(1);
        trident_trail(&p, 1.0, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges, vec![(0, 2)]);
        assert_eq!(rng.floats, 0);
        assert_eq!(live(&dust), 0);
        // Taken pair (roll 0, float 0.5 + 0.2 < 1.0): the NextFloat gate,
        // the scale float, then AFTER the spawn the circular pair — 4
        // floats (`:26449-26455`).
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        trident_trail(&p, 1.0, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges[0], (0, 2), "the Next(2) gate first");
        assert_eq!(rng.floats, 4, "the float gate + the scale + the circular pair");
        assert_eq!(live(&dust), 1);
        assert_eq!(dust.slot(0).dust_type, 27);
    }

    /// W4-g63 — the 115 hostile latch trail: 20 dusts 27 at the
    /// velocity*(30/i)*80 offsets (i = 5..24), no gate draws.
    #[test]
    fn w4_g63_the_hostile_latch_trail_draws_twenty() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(1000.0, 1000.0), Vec2::new(1.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        trident_hostile_latch_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 20);
        assert!(dust.slots()[..20].iter().all(|d| d.dust_type == 27));
        // The first offset: velocity.X * (30/5) * 80 = 480 → the box at
        // 520; `Dust.NewDust`'s position jitter adds Next(8-4)+4 = 4..7
        // (`Dust.cs:153-193`), so the spawn lands inside [524, 527].
        let d = dust.slot(0);
        let jitter = d.position.x - (1000.0 - 480.0);
        assert!((4.0..=7.0).contains(&jitter), "the i=5 offset + the 8×8 jitter");
    }

    /// W4-g63 — the 173 enchanted sparkle: the Next(3) type pick draws
    /// FIRST (0→15, 1→57, else 58), then the spawn.
    #[test]
    fn w4_g63_the_enchanted_sparkle_type_pick() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        for (roll, want) in [(0, 15), (1, 57), (2, 58)] {
            let mut dust = DustPool::new();
            let mut rng = Recorder::new(roll);
            enchanted_beam_sparkle(&p, &mut rng, &mut dust, &c, &w);
            assert_eq!(rng.ranges[0], (0, 3), "the type pick first");
            assert_eq!(dust.slot(0).dust_type, want);
        }
    }

    /// W4-g63 — the 295 inferno bolt: 8× dust 174, noGravity, the
    /// velocity ×0.5 + v×0.1; no gate draws.
    #[test]
    fn w4_g63_the_inferno_bolt_trail_draws_eight() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(10.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        inferno_bolt_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 8);
        assert!(dust.slots()[..8].iter().all(|d| d.dust_type == 174 && d.no_gravity));
    }

    /// W4-g63 — the 296 inferno blast burst: each dust draws 3 argument
    /// ranges + 2 position-jitter ranges (5 per dust), the velocity is
    /// the normalized jitter.
    #[test]
    fn w4_g63_the_inferno_blast_burst_draw_order() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(0.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        inferno_blast_burst(&p, 3, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 3);
        // Per dust: (-10,11) ×2 + (3,9) the arguments, then (-10,11) ×2
        // the position jitter (the 6 NewDust internals interleave).
        let arg_ranges: Vec<_> = rng.ranges.iter().filter(|r| **r == (3, 9)).collect();
        assert_eq!(arg_ranges.len(), 3, "one speed divisor per dust");
    }

    /// W4-g63 — the 297 spectre burst (5× dust 175, scale 2) vs the 293
    /// hostile trail (9× dust 175, scale 1.3); both velocity-zeroed.
    #[test]
    fn w4_g63_the_spectre_burst_and_trail() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(3.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        spectre_soul_burst(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 5);
        assert!(dust.slots()[..5].iter().all(|d| d.dust_type == 175 && d.velocity == Vec2::ZERO));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        spectre_hostile_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 9);
    }

    /// W4-g63 — the eye-fire ramp: the 188 (type 6) short-circuits the
    /// Next(2) gate (no draw), the 101 (type 75) draws it; the boost
    /// gate's first Next(3) always draws, the second only on a 0 + 75.
    #[test]
    fn w4_g63_the_eye_fire_ramp_gate_chain() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        // The 188 at ramp 8: no Next(2) gate (the 6 short-circuit), the
        // first Next(3) draws (roll 0 → the boost's second Next(3) is
        // NOT drawn — the type is 6, not 75).
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        eye_fire_ramp_dust(&p, 188, 8.0, &mut rng, &mut dust, &c, &w);
        assert!(!rng.ranges.contains(&(0, 2)), "the 188 short-circuits the Next(2)");
        assert_eq!(live(&dust), 1);
        assert_eq!(dust.slot(0).dust_type, 6);
        // The 101 at ramp 8: the Next(2) gate draws (roll 0 passes),
        // the first Next(3) == 0 → the second Next(3) draws (the 75).
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        eye_fire_ramp_dust(&p, 101, 8.0, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges[0], (0, 2), "the 101 draws the Next(2) gate");
        assert_eq!(live(&dust), 1);
        assert_eq!(dust.slot(0).dust_type, 75);
        // The 101's Next(2) refused (roll 1): no dust.
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(1);
        eye_fire_ramp_dust(&p, 101, 8.0, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 0);
    }

    /// W4-g63 — the 356 spectre-wrath ring: 5× dust 175 at the
    /// velocity-offset points, velocity zeroed, no gate draws.
    #[test]
    fn w4_g63_the_spectre_wrath_ring_draws_five() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(10.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        spectre_wrath_ring(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 5);
        assert!(dust.slots()[..5].iter().all(|d| d.dust_type == 175 && d.no_gravity));
        // The i=1 X offset: vx*0.2*1 = 2. The spawn's x is
        // pos + Next(16-4)+4 = 104..115 (`Dust.cs:153-193`), so the
        // offset point lands in [102, 113].
        let x = dust.slot(1).position.x;
        assert!((102.0..=113.0).contains(&x), "the i=1 offset + the 16×16 jitter");
    }

    /// W4-g63 — the 385 sharknado ring: 6× dust 172, each with the
    /// NextDouble + Next(3,8) argument pair (the Next(3,8) draws 6×).
    #[test]
    fn w4_g63_the_sharknado_ring_draws_six() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(6.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        sharknado_bolt_ring(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 6);
        assert!(dust.slots()[..6].iter().all(|d| d.dust_type == 172 && d.no_gravity && d.no_light));
        let speed_draws: Vec<_> = rng.ranges.iter().filter(|r| **r == (3, 8)).collect();
        assert_eq!(speed_draws.len(), 6, "one Next(3,8) per dust");
    }

    /// W4-g63 — the 399 molotov fire dust: one dust 6 at the rotated
    /// spin point, scale 1.5, noGravity; no gate draws (the alpha==0
    /// window is the machine's gate).
    #[test]
    fn w4_g63_the_molotov_fire_dust() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        molotov_fire_dust(&p, 0.0, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 1);
        let d = dust.slot(0);
        assert_eq!(d.dust_type, 6);
        assert!(d.no_gravity);
        assert!((d.scale - 1.5).abs() < 1e-6);
        // The spin point (4,-8) rotated by 0 → the spawn at
        // Center + (4,-8) - (5,5) = (107, 95), then `Dust.NewDust`'s
        // position jitter Next(5-4)+4 = 4 (`Dust.cs:153-193`).
        assert_eq!(d.position, Vec2::new(111.0, 99.0));
    }

    // ---- batch 5: the AI_001 per-kind trail arms (kinds ≤400) ----

    /// W4-g63 — the 41 Hellfire pair: dust 31 (scale 1.6) + dust 6
    /// (scale 2), both noGravity, no explicit draws (the 6 internals
    /// each: 2 position + 2 velocity + 1 frame + 1 scale).
    #[test]
    fn w4_g63_the_hellfire_pair_draws_two() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        hellfire_arrow_dust(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 2);
        assert_eq!(dust.slot(0).dust_type, 31);
        assert_eq!(dust.slot(1).dust_type, 6);
        assert!(dust.slot(0).no_gravity && dust.slot(1).no_gravity);
        assert!(rng.ranges.iter().all(|r| *r != (1, 10)), "no scale argument draw");
    }

    /// W4-g63 — the 282 Venom dust: the `Next(1,10)` scale draw runs
    /// AFTER the spawn (a post-spawn write), fadeIn 1.5, noGravity.
    #[test]
    fn w4_g63_the_venom_arrow_scale_draw() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        venom_arrow_dust(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 1);
        assert_eq!(dust.slot(0).dust_type, 171);
        assert!(dust.slot(0).no_gravity);
        assert!((dust.slot(0).fade_in - 1.5).abs() < 1e-6);
        assert!(rng.ranges.contains(&(1, 10)), "the scale draw");
        // roll 0 → Next(1,10) returns 0 → scale 0 (the C# draw range).
        assert!((dust.slot(0).scale - 0.0).abs() < 1e-6);
    }

    /// W4-g63 — the 120 Frost trail: dust 67 at position − velocity,
    /// speeds = velocity, noGravity, velocity ×0.3; no explicit draws.
    #[test]
    fn w4_g63_the_frost_arrow_trail() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(6.0, 2.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        frost_arrow_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 1);
        let d = dust.slot(0);
        assert_eq!(d.dust_type, 67);
        assert!(d.no_gravity);
        // The spawn point is position − v = (94, 98); the pool adds its
        // own jitter (roll 0 → +4 each axis) → (98, 102).
        assert!((d.position.x - 98.0).abs() < 1.0);
        assert!((d.position.y - 102.0).abs() < 1.0);
    }

    /// W4-g63 — the 337 Blizzard sparkle: the Next(2) gate draws every
    /// tick; a refused gate spawns nothing, a taken gate spawns dust 197.
    #[test]
    fn w4_g63_the_blizzard_sparkle_gates_every_tick() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(1);
        blizzard_sparkle(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges, vec![(0, 2)]);
        assert_eq!(live(&dust), 0);
        let mut rng = Recorder::new(0);
        blizzard_sparkle(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 1);
        assert_eq!(dust.slot(0).dust_type, 197);
        assert!(dust.slot(0).no_gravity);
    }

    /// W4-g63 — the 350 Missile window: roll 0 → the Next(3)!=0 gate
    /// refuses the dust 6, the Next(4)==0 gate takes the dust 31 (its
    /// fadeIn draws Next(5)). Two gate draws + the fadeIn draw.
    #[test]
    fn w4_g63_the_santa_missile_window_gates() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        santa_missile_dust(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges[0], (0, 3), "the first gate");
        assert!(rng.ranges.contains(&(0, 4)), "the second gate");
        assert!(rng.ranges.contains(&(0, 5)), "the fadeIn draw");
        assert_eq!(live(&dust), 1, "roll 0: only the dust 31");
        assert_eq!(dust.slot(0).dust_type, 31);
        // roll 1 → Next(3)!=0 takes the dust 6 (scale draw Next(10)),
        // Next(4)==0 refuses the dust 31.
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(1);
        santa_missile_dust(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 1);
        assert_eq!(dust.slot(0).dust_type, 6);
        assert!(rng.ranges.contains(&(0, 10)), "the scale draw");
    }

    /// W4-g63 — the 325 Flaming Wood window: the 350 twin with the 1.2
    /// scale base + the 0.05 fadeIn step; the dust 31 has NO velocity+=v.
    #[test]
    fn w4_g63_the_flaming_wood_window_gates() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(1);
        flaming_wood_dust(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 1, "roll 1: the dust 6");
        assert_eq!(dust.slot(0).dust_type, 6);
        assert!(dust.slot(0).no_gravity && dust.slot(0).no_light);
    }

    /// W4-g63 — the 270 Skull first burst: 10× dust 5, noGravity, the
    /// velocity points inward-then-out (Normalize(Center−pos)×−5 + v/2).
    #[test]
    fn w4_g63_the_skull_first_burst_draws_ten() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        skull_first_burst(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 10);
        assert!(dust.slots()[..10].iter().all(|d| d.dust_type == 5 && d.no_gravity));
    }

    /// W4-g63 — the 270 Skull trail: 2× dust 5 at position+(4,4), box
    /// (w−8)×(h−8), position −= v, noGravity, velocity ×0.3.
    #[test]
    fn w4_g63_the_skull_trail_draws_two() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        skull_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 2);
        assert!(dust.slots()[..2].iter().all(|d| d.dust_type == 5 && d.no_gravity));
    }

    /// W4-g63 — the 265/355 fang dusts: dust 163 / 205, noGravity,
    /// velocity ×0.3 − v×0.4; no explicit draws.
    #[test]
    fn w4_g63_the_fang_dusts() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        poison_fang_dust(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(dust.slot(0).dust_type, 163);
        assert!(dust.slot(0).no_gravity);
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        venom_fang_dust(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(dust.slot(0).dust_type, 205);
        assert!(dust.slot(0).no_gravity);
    }

    /// W4-g63 — the 207 Chlorophyte trail: 10× dust 75 at the
    /// position − v/10·i points, alpha = the slot's alpha, velocity
    /// zeroed, noGravity; no explicit draws.
    #[test]
    fn w4_g63_the_chlorophyte_trail_draws_ten() {
        let w = world();
        let c = ctx(&w);
        let mut p = slot(Vec2::new(100.0, 100.0), Vec2::new(10.0, 0.0));
        p.alpha = 100;
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        chlorophyte_bullet_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 10);
        assert!(dust.slots()[..10].iter().all(|d| d.dust_type == 75 && d.no_gravity));
        assert!(dust.slots()[..10].iter().all(|d| d.alpha == 100));
        // The i=1 X point: 100 − 10/10·1 = 99.
        assert!((dust.slot(1).position.x - 99.0).abs() < 1e-4);
        assert!(dust.slots()[..10].iter().all(|d| d.velocity == Vec2::ZERO));
    }

    /// W4-g63 — the 357 PulseBolt trail (UNWIRED, f20b's): the 207 twin
    /// with dust 206.
    #[test]
    fn w4_g63_the_pulse_bolt_trail_draws_ten() {
        let w = world();
        let c = ctx(&w);
        let mut p = slot(Vec2::new(100.0, 100.0), Vec2::new(10.0, 0.0));
        p.alpha = 100;
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        pulse_bolt_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 10);
        assert!(dust.slots()[..10].iter().all(|d| d.dust_type == 206 && d.no_gravity));
    }

    // ---- batch 6: the unrowed-kind emitters (UNWIRED, row-gated) ----

    /// W4-g63 — the 93 Magic Dagger drip: the Next(5) gate draws every
    /// tick; taken → dust 57, noGravity, fadeIn 1, the direction*3 X speed.
    #[test]
    fn w4_g63_the_magic_dagger_drip_gates() {
        let w = world();
        let c = ctx(&w);
        let mut p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        p.direction = -1;
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(1);
        magic_dagger_drip(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges, vec![(0, 5)]);
        assert_eq!(live(&dust), 0);
        let mut rng = Recorder::new(0);
        magic_dagger_drip(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 1);
        assert_eq!(dust.slot(0).dust_type, 57);
        assert!(dust.slot(0).no_gravity);
        assert!((dust.slot(0).fade_in - 1.0).abs() < 1e-6);
    }

    /// W4-g63 — the fairy sparkle: the Next(6) gate, the dust-type
    /// argument (56/73/74), alpha 200, scale 0.8, velocity ×0.3.
    #[test]
    fn w4_g63_the_fairy_sparkle_type_argument() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(2.0, 0.0));
        for dt in [56, 73, 74] {
            let mut dust = DustPool::new();
            let mut rng = Recorder::new(0);
            fairy_sparkle(&p, dt, &mut rng, &mut dust, &c, &w);
            assert_eq!(rng.ranges[0], (0, 6));
            assert_eq!(dust.slot(0).dust_type, dt);
            assert_eq!(dust.slot(0).alpha, 200);
        }
    }

    /// W4-g63 — the 12 natural star: the gore Next(6) gate + SelectRandom
    /// Next(4), then the Next(20) dust gate (the anniversary Next(15)
    /// only on a refused Next(20)).
    #[test]
    fn w4_g63_the_natural_star_gore_and_dust_gates() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        // roll 0: the gore gate takes (Next(4) type draw), the dust gate
        // takes (Next(20)==0) → no Next(15) even on anniversary.
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        natural_falling_star_sparkle(&p, true, &mut rng, &mut dust, &c, &w);
        assert!(rng.ranges.contains(&(0, 6)));
        // Anniversary: BOTH SelectRandom Next(4) draws (:23975-23978).
        let picks: Vec<_> = rng.ranges.iter().filter(|r| **r == (0, 4)).collect();
        assert_eq!(picks.len(), 2, "the anniversary re-pick draws twice");
        assert!(rng.ranges.contains(&(0, 20)));
        assert!(!rng.ranges.contains(&(0, 15)), "the Next(20) short-circuits");
        assert_eq!(live(&dust), 1);
        assert_eq!(dust.slot(0).dust_type, 58);
    }

    /// W4-g63 — the 177 Icewater Spit: 3× dust 137, each with the
    /// Next(0,101) alpha + Next(-20,40) scale argument draws BEFORE the
    /// spawn.
    #[test]
    fn w4_g63_the_icewater_spit_argument_draws() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        icewater_spit_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 3);
        assert!(dust.slots()[..3].iter().all(|d| d.dust_type == 137 && d.no_gravity));
        let alpha_draws: Vec<_> = rng.ranges.iter().filter(|r| **r == (0, 101)).collect();
        assert_eq!(alpha_draws.len(), 3, "one alpha argument per dust");
        let scale_draws: Vec<_> = rng.ranges.iter().filter(|r| **r == (-20, 40)).collect();
        assert_eq!(scale_draws.len(), 3, "one scale argument per dust");
    }

    /// W4-g63 — the 118 Ice Bolt (2×) vs the 119/128 frost trio (3×):
    /// dust 92, alpha 50, scale 1.2, noGravity, velocity ×0.3.
    #[test]
    fn w4_g63_the_frost_family_trails() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        ice_bolt_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 2);
        assert!(dust.slots()[..2].iter().all(|d| d.dust_type == 92 && d.no_gravity));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        frost_sword_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 3);
    }

    /// W4-g63 — the 129 Rune Blast: 6× dust 106, each with the Next(4)
    /// velocity + Next(5) scale post-spawn draws.
    #[test]
    fn w4_g63_the_rune_blast_post_spawn_draws() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        rune_blast_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 6);
        assert!(dust.slots()[..6].iter().all(|d| d.dust_type == 106 && d.no_gravity));
        let v_draws: Vec<_> = rng.ranges.iter().filter(|r| **r == (0, 4)).collect();
        assert_eq!(v_draws.len(), 6, "one velocity draw per dust");
        let s_draws: Vec<_> = rng.ranges.iter().filter(|r| **r == (0, 5)).collect();
        assert_eq!(s_draws.len(), 6, "one scale draw per dust");
    }

    /// W4-g63 — the 196 Smoke Bomb: the Next(1,3) count draw first, then
    /// per dust the 5 post-spawn draws (alpha/velocity.X/velocity.Y/fadeIn).
    #[test]
    fn w4_g63_the_smoke_bomb_count_and_draws() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        smoke_bomb_burst(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges[0], (1, 3), "the count draw first");
        // roll 0 → Next(1,3) returns 0 → 0 dusts (the C# count is the
        // draw value, 0..2). Verify the count gate draws.
        assert!(rng.ranges.contains(&(1, 3)));
    }

    /// W4-g63 — the 261 Boulder Staff: the two Next(maxValue) gates, the
    /// circular point floats (2 per taken gate) + the velocity floats.
    #[test]
    fn w4_g63_the_boulder_staff_gates() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        boulder_staff_dust(&p, 5, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges[0], (0, 5), "the first gate");
        assert_eq!(live(&dust), 2, "roll 0: both gates take");
        assert_eq!(dust.slot(0).dust_type, 31);
        assert_eq!(dust.slot(1).dust_type, 228);
        // The circular points + velocity: 2 floats per point ×2 + 2 for
        // the velocity = 6 floats.
        assert_eq!(rng.floats, 6);
    }

    /// W4-g63 — the 229 Chlorophyte Orb: 4× dust 157, each with the
    /// NextVector2Square point (2 NextDouble draws), scale 1.4, noGravity.
    #[test]
    fn w4_g63_the_chlorophyte_orb_square_points() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        chlorophyte_orb_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 4);
        assert!(dust.slots()[..4].iter().all(|d| d.dust_type == 157 && d.no_gravity));
        assert!(dust.slots()[..4].iter().all(|d| (d.scale - 1.4).abs() < 1e-6));
    }

    /// W4-g63 — the 307 Tiny Eater: 3× dust 184 at the Center − v/3·i
    /// points, velocity zeroed, scale 0.5.
    #[test]
    fn w4_g63_the_tiny_eater_trail() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(9.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        tiny_eater_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 3);
        assert!(dust.slots()[..3].iter().all(|d| d.dust_type == 184 && d.velocity == Vec2::ZERO));
        // The i=1 X point: Center.X − 9/3·1 = 108 − 3 = 105.
        assert!((dust.slot(1).position.x - 105.0).abs() < 1e-4);
    }

    /// W4-g63 — the 335 Ornament sparkle: the Next(Max(4,8−speed)) gate,
    /// the frame colour pick, dust 43 alpha 254, velocity = v×0.75.
    #[test]
    fn w4_g63_the_ornament_sparkle_colour() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(2.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        ornament_sparkle(&p, 0, &mut rng, &mut dust, &c, &w);
        // speed 2 → Max(4, 8−2)=6 → the gate is Next(6).
        assert_eq!(rng.ranges[0], (0, 6));
        assert_eq!(live(&dust), 1);
        assert_eq!(dust.slot(0).dust_type, 43);
        assert_eq!(dust.slot(0).alpha, 254);
        assert_eq!(dust.slot(0).color, Color { r: 255, g: 100, b: 100, a: 255 });
    }

    /// W4-g63 — the 291 Inferno Hostile Bolt: 10× dust 174 (the 295's 8
    /// twin), noGravity, velocity ×0.5 + v×0.1.
    #[test]
    fn w4_g63_the_inferno_hostile_bolt_draws_ten() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        inferno_hostile_bolt_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 10);
        assert!(dust.slots()[..10].iter().all(|d| d.dust_type == 174 && d.no_gravity));
    }

    /// W4-g63 — the 305 Vampire Heal (3× dust 183) vs the 298 Spirit Heal
    /// (5× dust 175): velocity zeroed, noGravity, the velocity-offset points.
    #[test]
    fn w4_g63_the_heal_orb_trails() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 2.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        vampire_heal_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 3);
        assert!(dust.slots()[..3].iter().all(|d| d.dust_type == 183 && d.no_gravity));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        spirit_heal_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 5);
        assert!(dust.slots()[..5].iter().all(|d| d.dust_type == 175 && d.no_gravity));
    }

    /// W4-g63 — the 358 Water Gun: 6× dust 211 each with THREE Next(2)
    /// alpha gates, then the Next(4) extra gate. roll 0 → all alpha gates
    /// take (+75 alpha) and the extra dust spawns.
    #[test]
    fn w4_g63_the_water_gun_alpha_gates() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(6.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        water_gun_stream(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 7, "6 stream + 1 extra");
        let alpha_gates: Vec<_> = rng.ranges.iter().filter(|r| **r == (0, 2)).collect();
        assert_eq!(alpha_gates.len(), 18, "3 alpha gates × 6 dusts");
        assert!(rng.ranges.contains(&(0, 4)), "the extra gate");
        // roll 0 → each alpha gate adds 25 → 75 + 75 = 150.
        assert_eq!(dust.slot(0).alpha, 150);
        assert!(dust.slots()[..6].iter().all(|d| d.dust_type == 211 && d.no_gravity));
    }

    // ---- batch 7: the owed AI_001 emitters (UNWIRED, row-gated) ----

    /// W4-g63 — the 55 stinger trail: ONE dust 18 per tick, noGravity,
    /// scale 0.9, no gate draws.
    #[test]
    fn w4_g63_the_hornet_stinger_trail_draws_one() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(6.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        hornet_stinger_trail(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 1);
        assert_eq!(dust.slot(0).dust_type, 18);
        assert!(dust.slot(0).no_gravity);
        assert!((dust.slot(0).scale - 0.9).abs() < 0.2, "0.9 × the ±0.2 jitter");
    }

    /// W4-g63 — the 174 ice spike: the alpha==0 window spawns ONE dust 76
    /// at oldPosition − v×3 (noGravity + noLight, velocity ×0.5); a faded
    /// slot (alpha > 0) spawns nothing.
    #[test]
    fn w4_g63_the_ice_spike_window_and_point() {
        let w = world();
        let c = ctx(&w);
        let mut p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 2.0));
        let old = Vec2::new(96.0, 98.0);
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        ice_spike_dust(&p, old, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 1);
        let d = dust.slot(0);
        assert_eq!(d.dust_type, 76);
        assert!(d.no_gravity && d.no_light);
        assert_eq!(d.alpha, 50);
        // The spawn point: (96,98) − (12,6) = (84,92), box 16×16 jitter.
        assert!((d.position.x - 84.0 - 8.0).abs() <= 8.0);
        assert!((d.position.y - 92.0 - 8.0).abs() <= 8.0);
        // Faded: no spawn.
        p.alpha = 205;
        let mut dust = DustPool::new();
        ice_spike_dust(&p, old, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 0);
    }

    /// W4-g63 — the 176 jungle spike: ONE dust 22 at oldPosition, alpha
    /// 100, scale 0.5, fadeIn 0.8, velocity ×0.15.
    #[test]
    fn w4_g63_the_jungle_spike_fade_in() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 2.0));
        let old = Vec2::new(96.0, 98.0);
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        jungle_spike_dust(&p, old, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 1);
        let d = dust.slot(0);
        assert_eq!(d.dust_type, 22);
        assert!(d.no_gravity && d.no_light);
        assert_eq!(d.alpha, 100);
        assert!((d.fade_in - 0.8).abs() < 1e-6);
        assert!((d.scale - 0.5).abs() < 0.2);
    }

    /// W4-g63 — the 299 shadowflames: the pre-increment counter 6 fires
    /// the 40-burst AND the post-increment 7 > 6 fires the 3-trail on the
    /// SAME tick (43 dusts); counter 5 fires neither; counter 7 fires
    /// only the trail.
    #[test]
    fn w4_g63_the_shadowflames_burst_and_trail_cadence() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(0);
        shadowflames_dust(&p, 6.0, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 43, "40 burst + 3 trail on the tick-6");
        assert!(dust.slots()[..43].iter().all(|d| d.dust_type == 181 && d.no_gravity));
        let mut dust = DustPool::new();
        shadowflames_dust(&p, 5.0, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 0, "counter 5: no burst, 6 not > 6");
        let mut dust = DustPool::new();
        shadowflames_dust(&p, 7.0, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 3, "counter 7: trail only");
    }

    /// W4-g63 — the 374 minion stinger: the Next(2) gate draws every
    /// tick; taken → dust 18 noGravity velocity ×0.5.
    #[test]
    fn w4_g63_the_hornet_minion_stinger_gate() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(6.0, 0.0));
        let mut dust = DustPool::new();
        let mut rng = Recorder::new(1);
        hornet_minion_stinger_dust(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges, vec![(0, 2)]);
        assert_eq!(live(&dust), 0, "refused gate");
        let mut rng = Recorder::new(0);
        hornet_minion_stinger_dust(&p, &mut rng, &mut dust, &c, &w);
        assert_eq!(rng.ranges[0], (0, 2));
        assert_eq!(live(&dust), 1);
        assert_eq!(dust.slot(0).dust_type, 18);
        assert!(dust.slot(0).no_gravity);
    }

    /// W4-g63 — the 376 imp fireball: the post-increment counter gates —
    /// 3 draws nothing, 4 draws ONE dust 6, 6 draws TWO; the point is
    /// position + (0,2), noGravity + noLight, scale 2.
    #[test]
    fn w4_g63_the_imp_fireball_count_ladder() {
        let w = world();
        let c = ctx(&w);
        let p = slot(Vec2::new(100.0, 100.0), Vec2::new(4.0, 0.0));
        let mut rng = Recorder::new(0);
        let mut dust = DustPool::new();
        imp_fireball_dust(&p, 3.0, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 0, "counter 3: not > 3");
        let mut dust = DustPool::new();
        imp_fireball_dust(&p, 4.0, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 1, "counter 4: one");
        let d = dust.slot(0);
        assert_eq!(d.dust_type, 6);
        assert!(d.no_gravity && d.no_light);
        // dust-6 takes the `:214-252` `scale *= 0.7` tweak: grid around 1.4.
        assert!(scale_from(d.scale, 2.0 * 0.7), "the scale-2 argument jitter x0.7");
        let mut dust = DustPool::new();
        imp_fireball_dust(&p, 6.0, &mut rng, &mut dust, &c, &w);
        assert_eq!(live(&dust), 2, "counter 6: two");
    }
}
