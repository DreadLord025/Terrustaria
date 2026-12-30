//! W4-e3 — the projectile dust seam (the SECOND batch of `Projectile.cs`
//! `Dust.NewDust` sites, sites 41+ of the file's line-ordered census; d53's
//! first ~40 — `:16851-22161` — stay that lane's claim, unpushed at this
//! writing). Batch 1 covers the aiStyle-2 thrown chain's head sites
//! (`Projectile.cs:23367-23615`): the 93 puff, the 968 burst, the 162/281/240 bursts and
//! the 497 trail. Later batches add the spark window / 306 trail / 54 tail
//! (`:23707-23879`), the aiStyle-4 Vilethorn fade (`:23972-24002`), the
//! aiStyle-5 falling-star family (`:24144-24302`), the aiStyle-6 first-tick
//! burst (`:24304-24358`), the aiStyle-8 magic-bolt chain (`:24441-24515`)
//! and the STAGED aiStyle-152 emitters (`:22297-22345` — the machine is the
//! pushed W4-d16 lane's; see the section note).
//!
//! The seam rides the landed S1-E-1 pool (`tr_core::particles::DustPool`,
//! the verbatim `NewDust` family — the d50 lane's `UpdateDust` physics
//! chain is NOT a dependency): the pool threads its live `DustPool` + the
//! frame's `SpawnCtx` through `ProjectilePool::update_dust` (the
//! `Npc::update_rng_dust` precedent, `npc.rs:4622`); the plain `update`
//! runs on a scratch pool with a permissive ctx (`Npc::update_rng`,
//! `npc.rs:4595`), so the AI-level draws still ride the caller's stream
//! and the pool's own rolls land on the scratch pool — the draw COUNT
//! matches the live empty-pool path.
//!
//! RNG: every roll (the gates, the `NewDust` internals, the post-arms)
//! rides the pass's `UpdateProjectiles` stream (`Main.cs:17775-17777`'s
//! `SwapRandom("UpdateProjectiles")` wraps the whole walk, dust included)
//! in the C#'s order. The [`DustRng`] adapter maps the pool's
//! `Next`/`NextFloat` onto the pass's [`DropRng`] (`next_max(n)` =
//! `next_range(0, n)`, one draw).
//!
//! Documented skips (each at its site): the `Gore.NewGore` BODIES
//! interleaved with these dust blocks (the gore lane is d55/e5 — their
//! internal `Main.rand` rolls go with them, the `ai_volcano` precedent)
//! while their call-site TYPE/GATE argument draws stay on the stream
//! (they are AI-level draws the C# evaluates before the call), the
//! `shader` write (dropped field, `particles.rs`), and the
//! `Lighting.AddLight` arms (the light lane is c19/e6).

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::particles::{Color, DustPool, DustRng, SpawnCtx};
use tr_core::World;

use crate::projectile::Projectile;
use crate::app::App;
use crate::projectile_wet::SplashKind;
use tr_core::UnifiedRandom;

/// The pool's [`DustRng`] over the pass's [`DropRng`] stream: `Next(max)` is
/// `Next(0, max)` (`UnifiedRandom.cs:136-139`), one draw either way.
pub(crate) struct ProjDustRng<'a>(pub(crate) &'a mut dyn DropRng);

impl DustRng for ProjDustRng<'_> {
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

/// The per-pass dust context: the live pool (or the scratch pool), the
/// frame's `SpawnCtx` and the pass's stream. One bundle serves every armed
/// slot in the tick (the `Style44Env` precedent, `npc_ai_style44.rs:181`).
pub(crate) struct ProjDust<'a> {
    pub pool: &'a mut DustPool,
    pub ctx: &'a SpawnCtx,
    pub rng: &'a mut dyn DropRng,
}

impl ProjDust<'_> {
    /// `Dust.NewDust` (`Dust.cs:76-263`) on the pass's stream.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new_dust(
        &mut self,
        world: &World,
        pos: Vec2,
        w: i32,
        h: i32,
        dust_type: i32,
        speed_x: f32,
        speed_y: f32,
        alpha: i32,
        color: Color,
        scale: f32,
    ) -> usize {
        self.pool.new_dust(
            &mut ProjDustRng(self.rng),
            self.ctx,
            world,
            pos,
            w,
            h,
            dust_type,
            speed_x,
            speed_y,
            alpha,
            color,
            scale,
        )
    }
}

/// `Utils.RotatedByRandom` (`Utils.cs:1777-1780`) — TWO `NextDouble` draws,
/// the double subtraction, then the float-cos/sin spin (`Utils.RotatedBy`,
/// `Utils.cs:1744-1753`). The draws ride `next_double` (the real `Sample()`,
/// the `bow_launch.rs:90` convention) so the f64 angle precision survives —
/// `next_float() as f64` would truncate the mantissa before the spin.
fn rotated_by_random(v: Vec2, max_radians: f64, rng: &mut dyn DropRng) -> Vec2 {
    let angle = rng.next_double() * max_radians - rng.next_double() * max_radians;
    crate::bow_launch::rotated_by(v, angle)
}

// ---------------------------------------------------------------------------
// aiStyle 2 — the thrown family (`Projectile.cs:23361-23880`).
// ---------------------------------------------------------------------------

/// `:23367-23374` — the type-93 (the Poison Staff's bolt) head: the `Next(5)`
/// gate, then the dust-57 puff with `noGravity`, `fadeIn = 1` and the ×0.3
/// velocity damp. The gate draws EVERY tick the 93 flies (the C# `&&`
/// evaluates `Next(5)` first).
pub(crate) fn style2_head_93(p: &Projectile, world: &World, d: &mut ProjDust) {
    if p.kind == 93 && d.rng.next_range(0, 5) == 0 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            57,
            p.vel.x * 0.2 + p.direction as f32 * 3.0,
            p.vel.y * 0.2,
            100,
            Color::default(),
            1.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.fade_in = 1.0;
        dust.velocity.x *= 0.3;
        dust.velocity.y *= 0.3;
    }
}

/// `:23375-23397` — the 968 Pew-matic shot's one-shot 8-dust burst. The
/// caller owns the `localAI[0]` latch; this runs only on the latch tick.
/// `owner_vel` is `Main.player[owner].velocity` (the pass snapshots it; the
/// scratch path passes zero). Per dust: the scale arg's `NextFloat`, the
/// `NewDust` internals, `RotatedByRandom(0.7)`'s two draws, the velocity
/// `NextFloat`, then the post-arms.
pub(crate) fn style2_burst_968(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    owner_vel: Vec2,
) {
    // `:23381` — `num2 = Remap(ownerVel.Length(), 0, 3, 0, 0.5)`.
    let num2 = crate::projectile::remap(owner_vel.length(), 0.0, 3.0, 0.0, 0.5);
    // `:23382` — the burst anchor: centre − (8,8) + 25 px along the velocity.
    let (cx, cy) = p.center();
    let anchor = Vec2::new(cx - 8.0, cy - 8.0)
        + crate::bow_launch::safe_normalize(p.vel, Vec2::ZERO) * 25.0;
    for _ in 0..8 {
        // `:23385` — the scale arg draws its NextFloat BEFORE NewDust runs.
        let scale = 0.75 + d.rng.next_float() * 0.3;
        let idx = d.new_dust(
            world,
            anchor,
            16,
            16,
            31,
            p.vel.x,
            p.vel.y,
            50,
            Color::default(),
            scale,
        );
        // `:23386-23392` — the velocity recipe, then fadeIn/position/noGravity.
        let mut vel = rotated_by_random(p.vel * (0.2 + num2), 0.699999988079071, d.rng)
            + owner_vel * 0.25;
        vel *= d.rng.next_float();
        let dust = d.pool.slot_mut(idx);
        dust.velocity = vel;
        dust.fade_in = 0.1;
        dust.position -= dust.velocity;
        dust.no_gravity = true;
    }
}

/// `:23434-23487` / `:23488-23541` / `:23542-23595` — the 162/281/240
/// `ai[0] == 3f` burst: `n31` dust-31 puffs (×0.5 velocity + 0.1·vel), then
/// `n6` pairs (the dust-6 ×3 + 0.2·vel noGravity, the dust-6 ×2 + 0.3·vel).
/// The trailing `Gore.NewGore` (`Next(61,64)`, `:23476`/`:23530`/`:23584`)
/// spawns through `projectile_gore_a::tombstone_landing_gore` on the live
/// path (scale 1.5 for 162/281, 1.25 for 240); the pure replay (`gore =
/// None`) keeps the type draw + the two `Gore.NewGore` kicks (`Gore.cs:1401-
/// 1402`, A04-0163).
pub(crate) fn style2_burst_31_6(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    n31: i32,
    n6: i32,
    scale: f32,
    gore: Option<&mut tr_core::gore::GorePool>,
) {
    for _ in 0..n31 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            31,
            0.0,
            0.0,
            100,
            Color::default(),
            1.5,
        );
        let dust = d.pool.slot_mut(idx);
        dust.velocity *= 0.5;
        dust.velocity += p.vel * 0.1;
    }
    for _ in 0..n6 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            6,
            0.0,
            0.0,
            100,
            Color::default(),
            2.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.velocity *= 3.0;
        dust.velocity += p.vel * 0.2;
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            6,
            0.0,
            0.0,
            100,
            Color::default(),
            1.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.velocity *= 2.0;
        dust.velocity += p.vel * 0.3;
    }
    // `:23476`/`:23530`/`:23584` — the trailing gore (`:23474-23484`,
    // `:23528-23538`, `:23582-23592`): live path spawns through
    // `tombstone_landing_gore` (Next(61,64) + kicks + post-writes); the
    // pure replay keeps the Next(61,64) draw and the two `Gore.NewGore`
    // kicks (`Gore.cs:1401-1402`, A04-0163).
    match gore {
        Some(g) => crate::projectile_gore_a::tombstone_landing_gore(p, scale, g, d.rng, world),
        None => {
            let _ = d.rng.next_range(61, 64);
            let _ = d.rng.next_range(10, 31); // Gore.NewGore Y kick
            let _ = d.rng.next_range(-20, 21); // Gore.NewGore X kick
        }
    }
}

/// `:23596-23615` — the 497 Bone Throwing Knife's per-tick dust-27 trail:
/// the position blends toward the centre, `noGravity`, ×0.3 velocity minus
/// 0.1·vel. Runs EVERY tick (no gate).
pub(crate) fn style2_trail_497(p: &Projectile, world: &World, d: &mut ProjDust) {
    let idx = d.new_dust(
        world,
        p.pos,
        p.w as i32,
        p.h as i32,
        27,
        p.vel.x,
        p.vel.y,
        100,
        Color::default(),
        1.2,
    );
    let (cx, cy) = p.center();
    let dust = d.pool.slot_mut(idx);
    dust.position = (dust.position + Vec2::new(cx, cy)) / 2.0;
    dust.no_gravity = true;
    dust.velocity *= 0.3;
    dust.velocity -= p.vel * 0.1;
}
// ---------------------------------------------------------------------------
// Batch 2 — the spark window, the 306 trail, the 54 tail (aiStyle 2 tail)
// and the aiStyle-4 Vilethorn fade (`Projectile.cs:23707-24002`).
// ---------------------------------------------------------------------------

/// `:23728-23739` — the 504/954/979 spark family's dust window: the
/// `Next(100) < num19` gate (the caller computed the fade ramp), then the
/// dust-6 (or the 979's dust-135) with the centre blend, `noGravity`, ×2
/// velocity, ×1.6 scale and the +vel add.
pub(crate) fn style2_spark_dust(p: &Projectile, world: &World, d: &mut ProjDust) {
    let dust_type = if p.kind != 979 { 6 } else { 135 };
    let idx = d.new_dust(
        world,
        p.pos,
        p.w as i32,
        p.h as i32,
        dust_type,
        0.0,
        0.0,
        150,
        Color::default(),
        1.0,
    );
    let (cx, cy) = p.center();
    let dust = d.pool.slot_mut(idx);
    dust.position = (dust.position + Vec2::new(cx, cy)) / 2.0;
    dust.no_gravity = true;
    dust.velocity *= 2.0;
    dust.scale *= 1.6;
    dust.velocity += p.vel;
}

/// `:23800-23822` — the 306 Ichor Dart's four trail dust-184: each sits at
/// `centre − vel/4·i`, zero velocity, scale 0.7. The caller gates on
/// `alpha <= 200`.
pub(crate) fn style2_trail_306(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    for i in 0..4 {
        let num26 = p.vel.x / 4.0 * i as f32;
        let num27 = p.vel.y / 4.0 * i as f32;
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            184,
            0.0,
            0.0,
            0,
            Color::default(),
            1.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.position.x = cx - num26;
        dust.position.y = cy - num27;
        dust.velocity *= 0.0;
        dust.scale = 0.7;
    }
}

/// `:23876-23879` — the type-54 Poisoned Knife's tail: the `Next(20)` gate,
/// then the dust-40 puff (×0.1 velocity, scale 0.75, no post-arms).
pub(crate) fn style2_tail_54(p: &Projectile, world: &World, d: &mut ProjDust) {
    if p.kind == 54 && d.rng.next_range(0, 20) == 0 {
        d.new_dust(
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
}

// ---------------------------------------------------------------------------
// aiStyle 4 — the Vilethorn fade (`Projectile.cs:23972-24002`).
// ---------------------------------------------------------------------------

/// `:23972-24002` — the fade-out's `alpha < 170 && alpha + 5 >= 170` crossing
/// burst: the 150-152 Nettle Burst's 8 dust-7 (×0.025 velocity, alpha 200,
/// scale 1.3, noGravity, ×0.5), the 493/494's 8 dust-`Next(68,71)` (same
/// shape), or the Vilethorn's 3 dust-18 + 1 dust-14. The caller gates on the
/// crossing; the 493/494 arm is implemented below (`Next(68,71)` per dust,
/// `:23988`). Wired into the live `ai_style4` (`projectile.rs`) at the
/// alpha-170 crossing, replacing the old count-only `dust_new_dust_draws`.
pub(crate) fn style4_fade_burst(p: &Projectile, world: &World, d: &mut ProjDust) {
    let nettle = matches!(p.kind, 150 | 151 | 152);
    if nettle {
        for _ in 0..8 {
            let idx = d.new_dust(
                world,
                p.pos,
                p.w as i32,
                p.h as i32,
                7,
                p.vel.x * 0.025,
                p.vel.y * 0.025,
                200,
                Color::default(),
                1.3,
            );
            let dust = d.pool.slot_mut(idx);
            dust.no_gravity = true;
            dust.velocity *= 0.5;
        }
    } else if matches!(p.kind, 493 | 494) {
        for _ in 0..8 {
            // `:23799` — the type arg draws Next(68,71) BEFORE NewDust runs.
            let dust_type = d.rng.next_range(68, 71);
            let idx = d.new_dust(
                world,
                p.pos,
                p.w as i32,
                p.h as i32,
                dust_type,
                p.vel.x * 0.025,
                p.vel.y * 0.025,
                200,
                Color::default(),
                1.3,
            );
            let dust = d.pool.slot_mut(idx);
            dust.no_gravity = true;
            dust.velocity *= 0.5;
        }
    } else {
        for _ in 0..3 {
            d.new_dust(
                world,
                p.pos,
                p.w as i32,
                p.h as i32,
                18,
                p.vel.x * 0.025,
                p.vel.y * 0.025,
                170,
                Color::default(),
                1.2,
            );
        }
        d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            14,
            0.0,
            0.0,
            170,
            Color::default(),
            1.1,
        );
    }
}

// ---------------------------------------------------------------------------
// Batch 3 - the aiStyle-5 falling-star family (`Projectile.cs:24020-24303`).
// ---------------------------------------------------------------------------

/// `Utils.NextVector2Unit` (`Utils.cs:1261-1264`) — one `NextFloat`; the
/// angle is FLOAT arithmetic, then `ToRotationVector2` (`Utils.cs:1665-1668`)
/// cos/sin in double of the widened float, cast back to f32 (the
/// `npc_ai_empress.rs:477` convention).
fn next_vector2_unit(rng: &mut dyn DropRng) -> Vec2 {
    let angle = std::f32::consts::PI * 2.0 * rng.next_float();
    Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32)
}

/// `Utils.NextVector2Circular` (`Utils.cs:1266-1269`) — the unit draw THEN a
/// second `NextFloat` radius scale.
fn next_vector2_circular(rng: &mut dyn DropRng, half_w: f32, half_h: f32) -> Vec2 {
    let unit = next_vector2_unit(rng);
    let r = rng.next_float();
    Vec2::new(unit.x * half_w * r, unit.y * half_h * r)
}

/// The C# `base.Hitbox.Intersects(Utils.CenteredRectangle(Main.screenPosition
/// + screen/2, screen + 400))` gate (`Projectile.cs:23973` and passim;
/// `Utils.cs:947-950`): the on-screen box widened by 200 px per side, XNA
/// `Rectangle.Intersects`' strict `<` on both axes.
pub(crate) fn on_screen_wide(p: &Projectile, ctx: &SpawnCtx) -> bool {
    let sw = ctx.screen_size.x;
    let sh = ctx.screen_size.y;
    let rx = (ctx.screen_position.x + sw / 2.0 - (sw + 400.0) / 2.0) as i32;
    let ry = (ctx.screen_position.y + sh / 2.0 - (sh + 400.0) / 2.0) as i32;
    let rw = (sw + 400.0) as i32;
    let rh = (sh + 400.0) as i32;
    let sx = p.pos.x as i32;
    let sy = p.pos.y as i32;
    let pw = p.w as i32;
    let ph = p.h as i32;
    rx < sx + pw && sx < rx + rw && ry < sy + ph && sy < ry + rh
}

impl ProjDust<'_> {
    /// `Dust.NewDustDirect` (`Dust.cs:65-73`).
    #[allow(clippy::too_many_arguments)]
    fn new_dust_direct(
        &mut self,
        world: &World,
        pos: Vec2,
        w: i32,
        h: i32,
        dust_type: i32,
        speed_x: f32,
        speed_y: f32,
        alpha: i32,
        color: Color,
        scale: f32,
    ) -> usize {
        self.pool.new_dust_direct(
            &mut ProjDustRng(self.rng),
            self.ctx,
            world,
            pos,
            w,
            h,
            dust_type,
            speed_x,
            speed_y,
            alpha,
            color,
            scale,
        )
    }

    /// `Dust.NewDustPerfect` (`Dust.cs:54-63`).
    fn new_dust_perfect(
        &mut self,
        world: &World,
        pos: Vec2,
        dust_type: i32,
        velocity: Option<Vec2>,
        alpha: i32,
        color: Color,
        scale: f32,
    ) -> usize {
        self.pool.new_dust_perfect(
            &mut ProjDustRng(self.rng),
            self.ctx,
            world,
            pos,
            dust_type,
            velocity,
            alpha,
            color,
            scale,
        )
    }

    /// `Dust.CloneDust(Dust)` (`Dust.cs:263-286`) — the W4-e3 AI-inline
    /// window's 1006 ShimmerArrow twin (`Projectile.cs:56052`): the fresh
    /// spawn's internals ride the pass's stream (the pool's `clone_dust`
    /// went generic over `DustRng` this round, the g64 `853039bfc`
    /// precedent — keep-one at merge, identical signatures).
    fn clone_dust(&mut self, world: &World, dust_index: usize) -> usize {
        self.pool.clone_dust(
            &mut ProjDustRng(self.rng),
            self.ctx,
            world,
            dust_index,
        )
    }
}

/// `:24143-24151` - the 503 Star Wrath's dust-58 spark: the `Next(16)` gate,
/// the `UnitX.RotatedByRandom(π/2).RotatedBy(vel.ToRotation())` direction
/// (two draws), then the dust at `centre + dir·12` with velocity `dir·0.66`.
/// The trailing `Next(48)` gore GATE (`:23963`) is an AI-level draw and stays
/// on the stream; the taken branch's gore body (type literal 16, no pick
/// draw) is the gore lane's skip.
/// `:18226-18237` - the 502 Meowmere star's bounce rainbow ring, spawned by
/// the aiStyle-8 tile-bounce arm. One `Vector2(0, -3 - ai0).RotatedByRandom(3.1415927410125732)`
/// (TWO `NextDouble` draws; the max is the double value of f32 PI, `:18242`),
/// then `num21 = 10 + ai0*4` iterations: a type-66 dust at the centre whose
/// velocity is `spin.RotatedBy((float)PI * 2f * i / num21) * (1.05, 1) *
/// (0.8 + NextFloat()*0.4)` — the angle is f32 left-to-right then widened
/// (`:18249`) — colour `hslToRgb(i/num21, 1, 0.5)`, noGravity, scale
/// `1 + ai0/3`. The retail `Damage()` resize (`:18238-18253`) is the damage
/// lane's, not this one.
pub(crate) fn meowmere_bounce_ring(
    world: &World,
    center: Vec2,
    ai0: f32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
) {
    // `:18242` — `RotatedByRandom(3.1415927410125732)`: the max is the DOUBLE
    // value of f32 PI (not f64 `Math.PI`); `Utils.cs:1779` is
    // `NextDouble()*max - NextDouble()*max` in f64.
    let max = 3.1415927410125732f64;
    let ang = rng.next_double() * max - rng.next_double() * max;
    let spinning = crate::bow_launch::rotated_by(Vec2::new(0.0, -3.0 - ai0), ang);
    let num21 = 10.0 + ai0 * 4.0;
    let mut i = 0.0f32;
    while i < num21 {
        let idx = dust.new_dust(
            &mut ProjDustRng(rng),
            ctx,
            world,
            center,
            0,
            0,
            66,
            0.0,
            0.0,
            0,
            Color::TRANSPARENT,
            1.0,
        );
        // `:18249` — `spinningpoint.RotatedBy((float)Math.PI * 2f * num22 / num21)`:
        // f32 left-to-right, widened to the double `RotatedBy` argument.
        let angle = (std::f32::consts::PI * 2.0 * i) / num21;
        let spin = crate::bow_launch::rotated_by(spinning, angle as f64);
        let d = dust.slot_mut(idx);
        d.position = center;
        d.velocity = spin * Vec2::new(1.05, 1.0) * (0.8 + rng.next_float() * 0.4);
        let rgb = crate::ui::color::hsl_to_rgb((i / num21) as f64, 1.0, 0.5, 255);
        d.color = Color::new(rgb[0], rgb[1], rgb[2], rgb[3]);
        d.no_gravity = true;
        d.scale = 1.0 + ai0 / 3.0;
        i += 1.0;
    }
}

pub(crate) fn style5_spark_503(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    gore: Option<&mut tr_core::gore::GorePool>,
) {
    // `:24144-24152` — the 1-in-16 dust-58 spark (RotatedByRandom(π/2)
    // spun by `velocity.ToRotation()`): the single live implementation is
    // `proj_trail_dust::trail_503` (the STAR_WRATH path in `projectile.rs`).
    crate::proj_trail_dust::trail_503(
        p.pos,
        p.w as i32,
        p.h as i32,
        p.vel,
        &mut *d.rng,
        &mut *d.pool,
        d.ctx,
        world,
    );
    // `:24153-24160` — the gore gate (the body is the gore lane's skip; the
    // gate draw stays).
    match gore {
        Some(g) => crate::projectile_gore_a::ai503_trail(p, g, d.rng, world),
        None => {
            let _ = d.rng.next_range(0, 48);
        }
    }
}

/// `:24162-24179` — the 12/955 falling star's dust-58: the on-screen gate +
/// `Next(6)` gore pick (the gore lane's skip — the `Next(6)` and the taken
/// branch's `SelectRandom` `Next(4)` go with it; on an anniversary world
/// the C# RE-PICKS at `:24168-24170` — BOTH `Next(4)` draws stay on the
/// stream, the second wins: the g63 `036901a5e` / g16 `falling_star_trail`
/// pin, the g63 research/240 §3.2 third-copy flag FIXED here), the
/// `light = 0.9` write (`:24174`), then the `Next(20)` dust gate (the
/// anniversary `Next(15)` is the second `||` operand). `anniversary` is
/// `Main.tenthAnniversaryWorld` (the pass reads `world.seeds`).
///
/// NOTE (F059 c2022; audit c18978): the emitter matches
/// `Projectile.cs:24162-24179` and IS live for kind 12 (`FALLING_STAR_NATURAL`,
/// via `ai_falling_star_family`). Kind 955 (`STAR_CANNON_STAR`) is routed to
/// `ai_falling_star_wired` in `projectile.rs`, whose 955 tail now sets
/// `light = 0.9` and runs the same `Next(20)` / anniversary `Next(15)`
/// dust-58 (`:24174-24178`) plus the `falling_star_trail` gore gate.
pub(crate) fn style5_star_dust(
    p: &mut Projectile,
    world: &World,
    d: &mut ProjDust,
    anniversary: bool,
    gore: Option<&mut tr_core::gore::GorePool>,
) {
    // `:24165-24172` — the gore gate: the on-screen test short-circuits the
    // Next(6); the taken branch's SelectRandom draws Next(4), then the
    // `Gore.NewGore` body (or, on the replay `gore = None` arm, its two kick
    // draws `Gore.cs:1401-1402` — A04-0163). All stay on the stream.
    if on_screen_wide(p, d.ctx) && d.rng.next_range(0, 6) == 0 {
        let mut ty = [16u16, 17, 17, 17][d.rng.next_range(0, 4) as usize];
        // `:24168-24170` — the anniversary RE-PICK: SelectRandom(16,16,16,17)
        // draws a SECOND Next(4) (the second value wins; both stay on the
        // stream — the g63/g16 pin, the research/240 §3.2 correction).
        if anniversary {
            ty = [16u16, 16, 16, 17][d.rng.next_range(0, 4) as usize];
        }
        match gore {
            Some(g) => {
                g.new_gore(
                    &mut crate::projectile::DynGoreRng(d.rng),
                    world,
                    p.pos,
                    p.vel * 0.2,
                    ty as i32,
                    1.0,
                );
            }
            None => {
                let _ = d.rng.next_range(10, 31); // Gore.NewGore Y kick
                let _ = d.rng.next_range(-20, 21); // Gore.NewGore X kick
            }
        }
    }
    p.light = 0.9; // `:24174`
    // `:24175` — the dust gate: Next(20), then the anniversary Next(15) only
    // when the first failed AND the world is the anniversary one.
    if d.rng.next_range(0, 20) == 0 || (anniversary && d.rng.next_range(0, 15) == 0) {
        d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            58,
            p.vel.x * 0.5,
            p.vel.y * 0.5,
            150,
            Color::default(),
            1.2,
        );
    }
}

/// `:24180-24224` — the 723-726/1133 shooting-star family. The 726/725 arm:
/// the on-screen `Next(24)` gore gate (`SelectRandom(16,17)` then the
/// `Gore.NewGore` body/kicks), the `Next(3)` dust-86 gate
/// (×0.5 velocity, noGravity). The 1133 arm delegates to the live
/// `proj_trail_dust::trail_1133` (`Next(6)` dust-89 + `Next(3)` dust-87).
/// The 723's three-ring dust-267 pair (Blue + White, noLight/noGravity)
/// delegates to the live `proj_trail_dust::trail_723`.
pub(crate) fn style5_shooting_star(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    gore: Option<&mut tr_core::gore::GorePool>,
) {
    if matches!(p.kind, 726 | 725 | 1133) {
        // `:24184-24188` — the gore gate: Next(24), `SelectRandom(16, 17)`,
        // then `Gore.NewGore` (its two kicks `Next(10,31)` / `Next(-20,21)`,
        // `Gore.cs:1401-1402`, spent on the stream when no pool is handed).
        if on_screen_wide(p, d.ctx) && d.rng.next_range(0, 24) == 0 {
            let ty = [16i32, 17][d.rng.next_range(0, 2) as usize];
            match gore {
                Some(g) => {
                    g.new_gore(
                        &mut crate::projectile::DynGoreRng(d.rng),
                        world,
                        p.pos,
                        p.vel * 0.2,
                        ty,
                        1.0,
                    );
                }
                None => {
                    let _ = d.rng.next_range(10, 31); // Gore.NewGore Y kick
                    let _ = d.rng.next_range(-20, 21); // Gore.NewGore X kick
                }
            }
        }
        if p.kind == 1133 {
            // `:24189-24204` — the 1133's dust-89 gate + the dust-87 gate
            // (single live implementation, SNAKE_BAND_STAR path).
            crate::proj_trail_dust::trail_1133(
                p.pos,
                p.w as i32,
                p.h as i32,
                &mut *d.rng,
                &mut *d.pool,
                d.ctx,
                world,
            );
        } else if d.rng.next_range(0, 3) == 0 {
            // `:24198-24204` — the dust-86 gate.
            let idx = d.new_dust_direct(
                world,
                p.pos,
                p.w as i32,
                p.h as i32,
                86,
                0.0,
                0.0,
                127,
                Color::default(),
                1.0,
            );
            let dust = d.pool.slot_mut(idx);
            dust.velocity *= 0.5;
            dust.no_gravity = true;
        }
    }
    if p.kind == 723 {
        // `:24209-24212` — the 723's gore gate (skip; the gate draws stay).
        if on_screen_wide(p, d.ctx) && d.rng.next_range(0, 6) == 0 {
            // Gore.NewGore(..., 17) — no pick draw (the type is literal).
        }
        // `:24213-24222` — the three-ring dust-267 pair (single live
        // implementation, MANA_CLOAK_STAR path).
        let (cx, cy) = p.center();
        crate::proj_trail_dust::trail_723(
            Vec2::new(cx, cy),
            p.pos.y,
            p.rot,
            p.scale,
            p.vel,
            &mut *d.rng,
            &mut *d.pool,
            d.ctx,
            world,
        );
    }
}

/// `:24225-24246` — the 9 Starfury star's dust-86: the on-screen `Next(20)`
/// gore gate (skip), then the `Next(4)` dust gate (×0.7 velocity, noGravity,
/// +0.3·vel, the `Next(2)` position pull).
///
/// NOTE (F059 c2023): live kind 9 is wired in `projectile.rs` (F017 c1565)
/// through `ai9_trail` + `projectile_trail_dust::starfury_spark`, which
/// implement the same `Projectile.cs:24225-24246` block; this emitter is its
/// equivalent and has test callers only.
pub(crate) fn style5_star9_dust(p: &Projectile, world: &World, d: &mut ProjDust) {
    // `:24227-24231` — the gore gate (skip; the gate draws stay).
    if on_screen_wide(p, d.ctx) && d.rng.next_range(0, 20) == 0 {
        let _ = d.rng.next_range(16, 18); // the gore type pick
    }
    // `:24232-24246` — the dust-86 gate.
    if d.rng.next_range(0, 4) == 0 {
        let idx = d.new_dust_direct(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            86,
            0.0,
            0.0,
            127,
            Color::default(),
            1.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.velocity *= 0.7;
        dust.no_gravity = true;
        dust.velocity += p.vel * 0.3;
        if d.rng.next_range(0, 2) == 0 {
            dust.position -= p.vel * 4.0;
        }
    }
}

/// `:24247-24257` — the generic `ai[1] == 1 || type == 92` arm: the light
/// 0.9 write (the caller owns it), the `Next(10)` dust-58 gate, then the
/// `Next(20)` gore gate (skip).
pub(crate) fn style5_generic_dust(p: &Projectile, world: &World, d: &mut ProjDust) {
    if d.rng.next_range(0, 10) == 0 {
        d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            58,
            p.vel.x * 0.5,
            p.vel.y * 0.5,
            150,
            Color::default(),
            1.2,
        );
    }
    // `:24254-24257` — the gore gate (skip; the gate draws stay).
    if d.rng.next_range(0, 20) == 0 {
        let _ = d.rng.next_range(16, 18);
    }
}

/// `:24259-24302` — the 1037/1049 comet tail: the two `Next(2)` dust gates
/// (each with the `Next(4)` type pick, the two velocity `NextFloat`s), then
/// the `!wet` dust-6 perfect (the `NextVector2Circular(25,25)` pair).
/// `vector9` normalizes with the unguarded XNA `Normalize` (`Projectile.cs`
/// `:24263` — a zero velocity yields NaN, exactly like the C#).
pub(crate) fn style5_comet_tail(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    // XNA `Vector2.Normalize`: f32 sum, f64 sqrt cast to f32, `1f/len`,
    // then two multiplies (the `xna_normalize` helper's `v/len` divisions
    // differ by 1 ulp).
    let inv = 1.0f32 / ((p.vel.x * p.vel.x + p.vel.y * p.vel.y) as f64).sqrt() as f32;
    let vector9 = Vec2::new(cx, cy) + Vec2::new(p.vel.x * inv, p.vel.y * inv) * 10.0;
    for sign in [1.0f64, -1.0f64] {
        if d.rng.next_range(0, 2) == 0 {
            // `:24266`/`:24279` — the type arg draws Next(4) BEFORE NewDust.
            let dust_type = if d.rng.next_range(0, 4) == 0 { 6 } else { 31 };
            let idx = d.new_dust(
                world,
                p.pos,
                p.w as i32,
                p.h as i32,
                dust_type,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0,
            );
            let rotated = crate::bow_launch::rotated_by(p.vel, sign * 1.5707963705062866);
            let dust = d.pool.slot_mut(idx);
            dust.position = vector9;
            dust.velocity = (rotated * 0.25 + p.vel / 3.0) * 0.9;
            dust.position += rotated;
            dust.scale *= 0.3 + 0.9 * d.rng.next_float();
            dust.velocity *= d.rng.next_float();
            dust.no_gravity = true;
        }
    }
    // `:24290-24302` — the !wet dust-6 perfect.
    if !p.wet {
        let offset = next_vector2_circular(d.rng, 25.0, 25.0);
        let idx = d.new_dust_perfect(
            world,
            Vec2::new(cx, cy) + offset,
            6,
            None,
            0,
            Color::default(),
            1.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.velocity *= 0.5;
        dust.scale *= 1.3;
        dust.fade_in = 1.0;
        dust.no_gravity = true;
    }
}

// ---------------------------------------------------------------------------
// Batch 4 — the aiStyle-6 first-tick burst (`Projectile.cs:24304-24359`),
// the aiStyle-8 magic-bolt chain (`:24441-24515`) and the aiStyle-152
// emitters (`:22428-22484` — the machine is `projectile_ai_misc::
// ai_super_star_slash`, which calls these emitters on the live pool; WIRED,
// see the aiStyle-152 section note below).
//
// KEEP-ONE (1051 vs W4-d1, tip e271b5bc): d1's `projectile_ai_powder::step`
// owns the FULL aiStyle-6 machine (the rows 10/11/463/1019/1051, the tile
// scan / Convert, the sapling-growth defer, the free move) but its burst is
// count-only — the 1051 keeps ONLY the 50 per-dust `Next(3)` picks on the
// stream, the bodies + `NewDust` internals skip. This `style6_burst` is the
// full-bodied twin: SAME explicit draw (`:24336` first, one per dust, loop
// order) PLUS the pool internals + the flag2 post-arms. At the merge keep
// d1's machine + rows and feed THIS emitter through its burst loop (replace
// the count-only `for` body); retire the e3 `ai_style6` duplicate arm + its
// `6 =>` kind gate (it would double-run the machine). The 1051 witness
// below mirrors the FULL sequence — the pick, the internals, the post-arms
// — so it stays the stream-parity pin after the swap; d1's
// `w4_d1_the_super_fertilizer_burst_draws_50` (50 ranges, no floats) is the
// count-only pin and must be re-derived at the swap (the internals add
// floats/ranges per dust).
// ---------------------------------------------------------------------------

/// `:24304-24359` — the aiStyle-6 first-tick (`ai[1] == 0`) dust burst: the
/// 10/11/463/1019/1051 family's `num52` dust (the 1051's per-dust `Next(3)`
/// type pick, the 1019/1051's noGravity/scale/velocity ladder). The caller
/// owns the `ai[1]` latch and the `num51`/`num52` parameter ladder.
pub(crate) fn style6_burst(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    mut num51: i32,
    num52: i32,
    flag: bool,
    flag2: bool,
) {
    for num53 in 0..num52 {
        if flag {
            // `:24334-24337` — the 1051's per-dust type pick.
            num51 = if d.rng.next_range(0, 3) == 0 { 309 } else { 0 };
        }
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            num51,
            p.vel.x,
            p.vel.y,
            50,
            Color::default(),
            1.0,
        );
        if flag2 {
            let dust = d.pool.slot_mut(idx);
            dust.no_gravity = num53 % 3 != 0;
            if !dust.no_gravity {
                dust.scale *= 1.25;
                dust.velocity /= 2.0;
                dust.velocity.y -= 2.2;
            } else {
                dust.scale *= 1.75;
                dust.velocity += p.vel * 0.65;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// aiStyle 8 — the magic-bolt chain (`Projectile.cs:24441-24515`).
// ---------------------------------------------------------------------------

/// `:24467-24473` — the 27 Water Bolt's lava-bounce burst: four dust-31
/// (×0.6 velocity, Y −2). The trailing `Next(3)` gore gate (`:24474-24481`)
/// is the gore lane's skip (the caller keeps its draws).
pub(crate) fn style8_water_bolt_lava(p: &Projectile, world: &World, d: &mut ProjDust) {
    for _ in 0..4 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            31,
            0.0,
            0.0,
            100,
            Color::default(),
            1.5,
        );
        let dust = d.pool.slot_mut(idx);
        dust.velocity *= 0.6;
        dust.velocity.y -= 2.0;
    }
}

/// `:24484-24489` — the 27 Water Bolt's `ai[1] == 1` dust-31: the `Next(2)`
/// gate, then the centre puff (×0.2 velocity, scale 0.8).
pub(crate) fn style8_water_bolt_trail(p: &Projectile, world: &World, d: &mut ProjDust) {
    if p.ai[1] == 1.0 && d.rng.next_range(0, 2) == 0 {
        let (cx, cy) = p.center();
        let idx = d.new_dust(
            world,
            Vec2::new(cx, cy),
            0,
            0,
            31,
            0.0,
            0.0,
            100,
            Color::default(),
            0.8,
        );
        d.pool.slot_mut(idx).velocity *= 0.2;
    }
}

/// `:24490-24515` — the 27 Water Bolt's dust-172 trail: the `ai[1] == 0 ||
/// Next(5) == 0` gate, then the five-dust ladder (the 4-px inset box, ×0.1
/// velocity + 0.1·vel, the position pull) and the `Next(5)` dust-172 extra
/// (×0.25 velocity + 0.5·vel, scale 0.6).
pub(crate) fn style8_water_bolt_172(p: &Projectile, world: &World, d: &mut ProjDust) {
    if p.ai[1] == 0.0 || d.rng.next_range(0, 5) == 0 {
        for num66 in 0..5 {
            let num67 = p.vel.x / 3.0 * num66 as f32;
            let num68 = p.vel.y / 3.0 * num66 as f32;
            let num69 = 4;
            let idx = d.new_dust(
                world,
                Vec2::new(p.pos.x + num69 as f32, p.pos.y + num69 as f32),
                p.w as i32 - num69 * 2,
                p.h as i32 - num69 * 2,
                172,
                0.0,
                0.0,
                100,
                Color::default(),
                1.2,
            );
            let dust = d.pool.slot_mut(idx);
            dust.no_gravity = true;
            dust.velocity *= 0.1;
            dust.velocity += p.vel * 0.1;
            dust.position.x -= num67;
            dust.position.y -= num68;
        }
        if d.rng.next_range(0, 5) == 0 {
            let num71 = 4;
            let idx = d.new_dust(
                world,
                Vec2::new(p.pos.x + num71 as f32, p.pos.y + num71 as f32),
                p.w as i32 - num71 * 2,
                p.h as i32 - num71 * 2,
                172,
                0.0,
                0.0,
                100,
                Color::default(),
                0.6,
            );
            let dust = d.pool.slot_mut(idx);
            dust.velocity *= 0.25;
            dust.velocity += p.vel * 0.5;
        }
    }
}

/// `:24527-24531` — the 95/96 cursed flame's dust-75: one puff at
/// `position + velocity`, scale `3·scale`, noGravity.
pub(crate) fn style8_cursed_flame(p: &Projectile, world: &World, d: &mut ProjDust) {
    let idx = d.new_dust(
        world,
        Vec2::new(p.pos.x + p.vel.x, p.pos.y + p.vel.y),
        p.w as i32,
        p.h as i32,
        75,
        p.vel.x,
        p.vel.y,
        100,
        Color::default(),
        3.0 * p.scale,
    );
    d.pool.slot_mut(idx).no_gravity = true;
}

/// `:24532-24541` — the 253 Ball of Frost's two dust-135 (×0.2 velocity,
/// scale 2, noGravity, ×0.3 velocity).
pub(crate) fn style8_frost(p: &Projectile, world: &World, d: &mut ProjDust) {
    for _ in 0..2 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            135,
            p.vel.x * 0.2,
            p.vel.y * 0.2,
            100,
            Color::default(),
            2.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.velocity.x *= 0.3;
        dust.velocity.y *= 0.3;
    }
}

/// `:24542-24555` — the aiStyle-8 default's two dust-6 (×0.2 velocity,
/// scale 2, noGravity, ×0.3 velocity); the 258 Golem fireball's
/// `getGoodWorld` arm sets noLight.
pub(crate) fn style8_default(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    get_good_world: bool,
) {
    for _ in 0..2 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            6,
            p.vel.x * 0.2,
            p.vel.y * 0.2,
            100,
            Color::default(),
            2.0,
        );
        let dust = d.pool.slot_mut(idx);
        if p.kind == 258 && get_good_world {
            dust.no_light = true;
        }
        dust.no_gravity = true;
        dust.velocity.x *= 0.3;
        dust.velocity.y *= 0.3;
    }
}

// ---------------------------------------------------------------------------
// aiStyle 152 — the SuperStarSlash (`Projectile.cs:22366-22488`). WIRED:
// `projectile_ai_misc::ai_super_star_slash` now takes `DustPool` + `SpawnCtx`,
// builds the `ProjDust` bundle and calls `star_slash_dust` /
// `star_slash_976` (the dispatch at `projectile.rs` `152 =>` threads both).
// Draw order per dust: the `NewDustDirect` internals FIRST, then the
// velocity overwrite's draws (`:22436` / `:22482` evaluate after the call).
// ---------------------------------------------------------------------------

/// `:22428-22449` — the 977/1045 Zenith slash's dust: the `Next(8)` gate,
/// then the dust-172 (977) / dust-229 (1045) at the centre (noGravity, the
/// `NextVector2Circular(1,1)` + 0.5·vel velocity). The caller owns the
/// ×0.96 drag.
// WIRED: called by `projectile_ai_misc::ai_super_star_slash` on the live
// pool (the dispatch threads `DustPool` + `SpawnCtx`).
pub(crate) fn star_slash_dust(p: &Projectile, world: &World, d: &mut ProjDust) {
    let dust_type = if p.kind == 977 { 172 } else { 229 };
    if d.rng.next_range(0, 8) == 0 {
        let (cx, cy) = p.center();
        let idx = d.new_dust_direct(
            world,
            Vec2::new(cx, cy),
            0,
            0,
            dust_type,
            p.vel.x * 0.1,
            p.vel.y * 0.1,
            100,
            Color::default(),
            0.9,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.position = Vec2::new(cx, cy);
        dust.velocity = next_vector2_circular(d.rng, 1.0, 1.0) + p.vel * 0.5;
    }
}

/// `:22471-22484` — the 976 Terraprisma slash's dust: the `Next(3)` dust-40
/// trail (noGravity, ×0.5 velocity), then the `localAI[1] == 0` one-shot
/// 10-dust burst (each with the two `NextFloat` velocity draws). The latch is
/// the emitter's own (C# `localAI[1] = 1f;` before the loop,
/// `:22477-22479`).
// WIRED: called by `projectile_ai_misc::ai_super_star_slash` (:2113).
pub(crate) fn star_slash_976(p: &mut Projectile, world: &World, d: &mut ProjDust) {
    if d.rng.next_range(0, 3) == 0 {
        let idx = d.new_dust_direct(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            40,
            0.0,
            0.0,
            0,
            Color::default(),
            1.2,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.velocity = p.vel * 0.5;
    }
    if p.local_ai[1] == 0.0 {
        p.local_ai[1] = 1.0;
        for _ in 0..10 {
            let idx = d.new_dust_direct(
                world,
                p.pos,
                p.w as i32,
                p.h as i32,
                40,
                0.0,
                0.0,
                0,
                Color::default(),
                0.7,
            );
            // `:22482` — the velocity: SafeNormalize(UnitY).RotatedBy(
            // NextFloat·2π·0.25) · (NextFloat·3). TWO NextFloat draws.
            let angle = d.rng.next_float() * (std::f32::consts::PI * 2.0) * 0.25;
            let mag = d.rng.next_float() * 3.0;
            let dir = crate::bow_launch::rotated_by(
                crate::bow_launch::safe_normalize(p.vel, Vec2::Y),
                angle as f64,
            );
            d.pool.slot_mut(idx).velocity = dir * mag;
        }
    }
}

// ---------------------------------------------------------------------------
// Coverage phase — the `Kill_Bombs_DoUsualKillCode` dust tail
// (`Projectile.cs:79387-80282`, the bomb dust/gore sites :79958-80282,
// bomb family :80078-80132). THE smallest
// genuinely unclaimed window (docs/research/231-proj-dust-coverage.md,
// was 125 — the registry-150 rename):
// g65's Kill() span ends at :77262, g16 owns only the GORE sites here
// (waves M/O leave "the dust loops before each" to the dust lane), main's
// `rocket_kill_census` covers :77648-78210 only.
//
// The e3 emitter pattern: argument draws FIRST (the C# evaluates arguments
// before the call), then the `NewDust` internals inside the pool, then the
// post-spawn writes on the returned slot (the sentinel included). The gore
// siblings' TYPE argument draws (`Next(61,64)`, the confetti `Next(276,283)`)
// and kicks belong to the `projectile_gore_o` rows (`bomb_corner_gores`/
// `big_bomb_gores`/`confetti_bomb_gores`/`scarab_bomb_gores`), which the
// Kill-host runs at the same stream slot right after each dust emitter (the
// keep-one).
//
// `Resize` (`Projectile.cs:22490-22496`) recentres on the OLD centre; the
// callers resize BEFORE these emitters (the box the dust reads is the
// resized one). The C#'s `(float)(base.width / 2)` is INTEGER division
// widened — the port's `((p.w as i32) / 2) as f32` keeps it.
// ---------------------------------------------------------------------------

/// `:80087-80099` — the bomb family's dust (the C# `:80078` kind list
/// 28/1136/30/37/75/102/164/397/517/516/519): 20× dust-31 (scale 1.5, ×1.4
/// velocity), then 10× the pair (dust-`num84` scale 2.5 noGravity ×5 +
/// scale 1.5 ×3). `num84` is 6 (the C#'s `type == 773` override at `:80083`
/// is DEAD inside this arm — 773 takes the `:79958` branch first; kept as
/// the caller's constant). The caller ran `Resize(22, 22)` (`:80081`).
/// WIRED through `explode_bomb_wired` (the port's kind gate admits
/// 28/37/516/519/1136 bombs, the grenades 30/397/517, and 102/75/164).
pub(crate) fn bomb_family_dust(p: &Projectile, world: &World, d: &mut ProjDust) {
    for _ in 0..20 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            31,
            0.0,
            0.0,
            100,
            Color::default(),
            1.5,
        );
        d.pool.slot_mut(idx).velocity *= 1.4;
    }
    for _ in 0..10 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            6,
            0.0,
            0.0,
            100,
            Color::default(),
            2.5,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.velocity *= 5.0;
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            6,
            0.0,
            0.0,
            100,
            Color::default(),
            1.5,
        );
        d.pool.slot_mut(idx).velocity *= 3.0;
    }
    // `:80100-80115` — the four corner gores' TYPE + kick rows belong to
    // `projectile_gore_o::bomb_corner_gores`, which the Kill-host's
    // `gore_death_arms` runs after this dust lane (same tick, same pass
    // stream). Drawing them here too would double-consume the four
    // `Next(61,64)` values, so the dust lane stops at the `:80099` pair.
}

/// A04-0014 / `:79389-79434` — the 1077 frost bomb's `Kill_Bombs_DoUsualKillCode`
/// dust (the arm's `Resize(22, 22)` + Item14 cue run in `ai_bomb`/
/// `gore_death_arms`): 20× dust-31 (alpha 100, scale 1.5, ×1.4 velocity), then
/// 10× the dust-135 pair (scale 2.5 noGravity ×5 + scale 1.5 ×3; 135 takes the
/// `Next(-10, 6)` type tweak). The four corner gores are `frost_bomb_gores`.
pub(crate) fn frost_bomb_dust(p: &Projectile, world: &World, d: &mut ProjDust) {
    for _ in 0..20 {
        let idx = d.new_dust(
            world, p.pos, p.w as i32, p.h as i32, 31, 0.0, 0.0, 100, Color::default(), 1.5,
        );
        d.pool.slot_mut(idx).velocity *= 1.4;
    }
    for _ in 0..10 {
        let idx = d.new_dust(
            world, p.pos, p.w as i32, p.h as i32, 135, 0.0, 0.0, 100, Color::default(), 2.5,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.velocity *= 5.0;
        let idx = d.new_dust(
            world, p.pos, p.w as i32, p.h as i32, 135, 0.0, 0.0, 100, Color::default(), 1.5,
        );
        d.pool.slot_mut(idx).velocity *= 3.0;
    }
}

/// A04-0014 / `:79435-79637` — the 910/911 dirt bombs' and the 903-906
/// wet/lava/honey/dry bombs' `Kill_Bombs_DoUsualKillCode` dust (the caller ran
/// `Resize(22, 22)` and the Item14 cue): 30× dust-31 (alpha 100, scale 1.5,
/// ×1.4 velocity), then 80× a dust-type pair:
/// - 910/911: type 0 (scale 2.2 noGravity Y −1.2 ×4 + scale 1.3 Y −1.2 ×2);
/// - 903: type `Dust.dustWater()` (C0420; scale 2.2 noGravity
///   Y −1.2 ×7 + scale 1.3 Y −1.2 ×4);
/// - 904: type 35 (scale 1.2 ×7 + scale 0.3 ×4);
/// - 905: type 152 (scale 2.2 ×7 + scale 1.3 ×4; C# `:79576-79578` has NO
///   `noGravity` and NO `velocity.Y -= 1.2` — those belong to the 903 arm);
/// - 906: type 31 (scale 1.2 ×7 + scale 0.3 ×4).
/// C0420 / `:79485` — `int num7 = Dust.dustWater()`: the 903 arm resolves
/// the live water style (98..105 / 123 / 288; 33 only for the default style),
/// threaded through `fluid_bomb_kill_dust_ws` from `ProjectilePool::water_style`.
///
/// Fix7 low-76 C0420: the caller in `projectile.rs` (`gore_death_arms`, arm
/// `903..=906 | 910 | 911`) still calls the legacy wrapper with style 0; the
/// coordinator must switch it to `fluid_bomb_kill_dust_ws(..., self.water_style)`.
pub(crate) fn fluid_bomb_kill_dust(p: &Projectile, world: &World, d: &mut ProjDust) {
    fluid_bomb_kill_dust_ws(p, world, d, 0)
}

pub(crate) fn fluid_bomb_kill_dust_ws(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    water_style: i32,
) {
    let water_dust = tr_core::particles::dust_water(water_style);
    for _ in 0..30 {
        let idx = d.new_dust_direct(
            world, p.pos, p.w as i32, p.h as i32, 31, 0.0, 0.0, 100, Color::TRANSPARENT, 1.5,
        );
        d.pool.slot_mut(idx).velocity *= 1.4;
    }
    for _ in 0..80 {
        match p.kind {
            910 | 911 => {
                let idx = d.new_dust_direct(
                    world, p.pos, p.w as i32, p.h as i32, 0, 0.0, 0.0, 100, Color::TRANSPARENT, 2.2,
                );
                let dust = d.pool.slot_mut(idx);
                dust.no_gravity = true;
                dust.velocity.y -= 1.2;
                dust.velocity *= 4.0;
                let idx = d.new_dust_direct(
                    world, p.pos, p.w as i32, p.h as i32, 0, 0.0, 0.0, 100, Color::TRANSPARENT, 1.3,
                );
                let dust = d.pool.slot_mut(idx);
                dust.velocity.y -= 1.2;
                dust.velocity *= 2.0;
            }
            903 => {
                // `:79485` — `Dust.dustWater()` (C0420), not the default 33.
                let idx = d.new_dust_direct(
                    world, p.pos, p.w as i32, p.h as i32, water_dust, 0.0, 0.0, 100, Color::TRANSPARENT, 2.2,
                );
                let dust = d.pool.slot_mut(idx);
                dust.no_gravity = true;
                dust.velocity.y -= 1.2;
                dust.velocity *= 7.0;
                let idx = d.new_dust_direct(
                    world, p.pos, p.w as i32, p.h as i32, water_dust, 0.0, 0.0, 100, Color::TRANSPARENT, 1.3,
                );
                let dust = d.pool.slot_mut(idx);
                dust.velocity.y -= 1.2;
                dust.velocity *= 4.0;
            }
            904 => {
                let idx = d.new_dust_direct(
                    world, p.pos, p.w as i32, p.h as i32, 35, 0.0, 0.0, 100, Color::TRANSPARENT, 1.2,
                );
                d.pool.slot_mut(idx).velocity *= 7.0;
                let idx = d.new_dust_direct(
                    world, p.pos, p.w as i32, p.h as i32, 35, 0.0, 0.0, 100, Color::TRANSPARENT, 0.3,
                );
                d.pool.slot_mut(idx).velocity *= 4.0;
            }
            905 => {
                let idx = d.new_dust_direct(
                    world, p.pos, p.w as i32, p.h as i32, 152, 0.0, 0.0, 100, Color::TRANSPARENT, 2.2,
                );
                d.pool.slot_mut(idx).velocity *= 7.0;
                let idx = d.new_dust_direct(
                    world, p.pos, p.w as i32, p.h as i32, 152, 0.0, 0.0, 100, Color::TRANSPARENT, 1.3,
                );
                d.pool.slot_mut(idx).velocity *= 4.0;
            }
            _ => {
                let idx = d.new_dust_direct(
                    world, p.pos, p.w as i32, p.h as i32, 31, 0.0, 0.0, 100, Color::TRANSPARENT, 1.2,
                );
                d.pool.slot_mut(idx).velocity *= 7.0;
                let idx = d.new_dust_direct(
                    world, p.pos, p.w as i32, p.h as i32, 31, 0.0, 0.0, 100, Color::TRANSPARENT, 0.3,
                );
                d.pool.slot_mut(idx).velocity *= 4.0;
            }
        }
    }
}

/// `:80154-80166` — the big bomb's dust (the C# `:80133` kind list
/// 29/108/470/637/1002/1086/1087): 50× dust-31 (scale 2, ×1.4 velocity),
/// then 80× the pair (dust-6 scale 3 noGravity ×5 + scale 2 ×3). The caller
/// resized first (the 29: 200×200 `:80136-80144`; the 1086/1087: 240×240
/// `:80145-80153`; the rest keep the `PrepareBombToBlow` box). WIRED through
/// `explode_bomb_wired` for the dynamite 29 and the 108 (EXPLOSIVES_BLAST)
/// (the 29's 200×200 resize lands before the burst and the 10×10 shrink
/// after it); the 470/637/1002/1086/1087 halves cited (the gate refuses
/// them).
pub(crate) fn big_bomb_dust(p: &Projectile, world: &World, d: &mut ProjDust) {
    for _ in 0..50 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            31,
            0.0,
            0.0,
            100,
            Color::default(),
            2.0,
        );
        d.pool.slot_mut(idx).velocity *= 1.4;
    }
    for _ in 0..80 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            6,
            0.0,
            0.0,
            100,
            Color::default(),
            3.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.velocity *= 5.0;
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            6,
            0.0,
            0.0,
            100,
            Color::default(),
            2.0,
        );
        d.pool.slot_mut(idx).velocity *= 3.0;
    }
    // `:80167-80185` — the 2×4 boulder gores' TYPE + kick rows belong to
    // `projectile_gore_o::big_bomb_gores`, which the Kill-host's
    // `gore_death_arms` runs after this dust lane (same tick, same pass
    // stream). Drawing the eight `Next(61,64)` values here too would
    // double-consume them.
}

// ---------------------------------------------------------------------------
// Coverage batch B — the scarab/confetti/acorn bomb-kill emitters.
// WIRED: `projectile.rs`'s `gore_death_arms` runs `scarab_bomb_dust` /
// `confetti_bomb_dust` ahead of their gore rows, and the death hook's 1088
// arm runs `acorn_bomb_dust` ahead of the plant/drop tail (C# body order).
// Keep-one: the gore rows (`projectile_gore_o`) own the gore TYPE draws.
// ---------------------------------------------------------------------------

/// `GetScarabBombDigDirectionSnap8` (`Projectile.cs:71596-71610`) — the
/// 8-way dig snap from the owner's centre: the sign pair (X/Y each −1 when
/// the direction component is > 0, else +1), then the dominant-axis zeroing
/// (|X| > 2|Y| → Y = 0; |Y| > 2|X| → X = 0). `dir` is
/// `base.DirectionTo(player.Center)` — XNA Normalize, NO zero guard (the
/// d50 convention); the caller resolves the player seam.
pub(crate) fn scarab_dig_snap(dir: Vec2) -> Vec2 {
    let mut snap = Vec2::new(
        if dir.x > 0.0 { -1.0 } else { 1.0 },
        if dir.y > 0.0 { -1.0 } else { 1.0 },
    );
    if dir.x.abs() > dir.y.abs() * 2.0 {
        snap.y = 0.0;
    } else if dir.y.abs() > dir.x.abs() * 2.0 {
        snap.x = 0.0;
    }
    snap
}

/// `:79958-80077` — the 773 scarab bomb's dust (WIRED: `gore_death_arms`
/// runs it after `Resize(80, 80)` and before `scarab_bomb_gores`; the
/// `GetScarabBombDigDirectionSnap8` player seam is the caller's). The caller
/// ran `Resize(80, 80)` (`:79973`). `num70` = the snap's rotation + π/2
/// (`:79964` — the `:79961-79962` DirectionTo+π line is DEAD, overwritten
/// before any read). Three blocks:
/// 1. 60× dust-31 Direct scale 2: Y −0.5, ×1.2, Black×0.9; the `Next(2)`
///    gate → scale 0.5 + fadeIn `1 + Next(10)·0.1` + Black×0.8.
/// 2. 30× the dust-59 triple: the first noGravity + the BASE velocity-X
///    clamp (`:79991-79994` — a behaviour write, kept per-iteration; after
///    the first clamp |X| = 0.25 so the rest no-op), Y −0.5, fadeIn 1.2,
///    ×8, RotatedBy(num70); the second scale 1.5 ×2 rotated Y −1.5; the
///    third scale 1.5 noGravity Y−− fadeIn 2 ×4 rotated.
/// 3. Three rings (`num73` 1..=3, the f32 `+= 1f/12f` accumulation — **13
///    iterations**, the drift included: 1/12 rounds UP in f32, the 12th
///    sum stays below 1.0; the cluster-ring convention, pinned by the
///    witness): ONE `NextFloat` rotation per ring,
///    then per dust the Perfect's velocity argument
///    `(2π·t + rot).ToRotationVector2() · (0.7, 0.3)` (no draws), the
///    internals, fadeIn 2 + noGravity, `vel *= num73 + NextFloat·0.6`,
///    `Y -= num73·0.8`, rotated, then the dig push — the axis-aligned snap
///    (|X|+|Y| == 1) takes `NextFloat·11 + 6`, the diagonal `NextFloat·7 + 5`.
/// The four gore TYPE draws (`:80041`) stay on the gore row
/// (`scarab_bomb_gores`); the `Resize(10,10)` + the owner-gated dig walk
/// (`:80047-80077`) are the host's.
// WIRED — see the batch-B header.
pub(crate) fn scarab_bomb_dust(
    p: &mut Projectile,
    world: &World,
    d: &mut ProjDust,
    dig_snap: Vec2,
) {
    // `:79964` — num70 = snap.ToVector2().ToRotation() + π/2. ToRotation is
    // the DOUBLE atan2 cast to f32 (`Utils.cs:1655-1658`).
    let num70 = (dig_snap.y as f64).atan2(dig_snap.x as f64) as f32
        + std::f32::consts::FRAC_PI_2;
    let (cx, cy) = p.center();
    let center = Vec2::new(cx, cy);
    for _ in 0..60 {
        let idx = d.new_dust_direct(
            world, p.pos, p.w as i32, p.h as i32, 31,
            0.0, 0.0, 100, Color::default(), 2.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.velocity.y -= 0.5;
        dust.velocity *= 1.2;
        dust.color = Color::new(0, 0, 0, (255.0 * 0.9) as u8);
        if d.rng.next_range(0, 2) == 0 {
            let dust = d.pool.slot_mut(idx);
            dust.scale = 0.5;
            dust.fade_in = 1.0 + d.rng.next_range(0, 10) as f32 * 0.1;
            dust.color = Color::new(0, 0, 0, (255.0 * 0.8) as u8);
        }
    }
    for _ in 0..30 {
        let idx = d.new_dust_direct(
            world, p.pos, p.w as i32, p.h as i32, 59,
            0.0, 0.0, 100, Color::default(), 1.0,
        );
        d.pool.slot_mut(idx).no_gravity = true;
        // `:79991-79994` — the BASE velocity clamp (behaviour, per dust).
        if p.vel.x.abs() > 0.25 {
            p.vel.x *= 0.25 / p.vel.x.abs();
        }
        let dust = d.pool.slot_mut(idx);
        dust.velocity.y -= 0.5;
        dust.fade_in = 1.2;
        dust.velocity *= 8.0;
        dust.velocity = crate::bow_launch::rotated_by(dust.velocity, num70 as f64);
        let idx = d.new_dust_direct(
            world, p.pos, p.w as i32, p.h as i32, 59,
            0.0, 0.0, 100, Color::default(), 1.5,
        );
        let dust = d.pool.slot_mut(idx);
        dust.velocity *= 2.0;
        dust.velocity = crate::bow_launch::rotated_by(dust.velocity, num70 as f64);
        dust.velocity.y -= 1.5;
        let idx = d.new_dust_direct(
            world, p.pos, p.w as i32, p.h as i32, 59,
            0.0, 0.0, 100, Color::default(), 1.5,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.velocity.y -= 1.0;
        dust.fade_in = 2.0;
        dust.velocity *= 4.0;
        dust.velocity = crate::bow_launch::rotated_by(dust.velocity, num70 as f64);
    }
    // `:80010` — the axis-aligned flag for the dig push.
    let flag = dig_snap.x.abs() + dig_snap.y.abs() == 1.0;
    for num73 in 1..=3 {
        let num74 = std::f32::consts::PI * 2.0 * d.rng.next_float();
        // `:80014` — the C#'s f32 `num75 += 1f/12f` accumulation: 1/12
        // rounds UP in f32, so the 12th sum stays below 1.0 — the loop runs
        // THIRTEEN iterations (the drift included; the cluster-ring
        // convention, the witness pins it).
        let mut t = 0.0f32;
        while t < 1.0 {
            let angle = std::f32::consts::PI * 2.0 * t + num74;
            let vel_arg = Vec2::new(
                (angle as f64).cos() as f32 * 0.7,
                (angle as f64).sin() as f32 * 0.3,
            );
            let idx = d.new_dust_perfect(
                world, center, 59, Some(vel_arg), 0, Color::default(), 1.0,
            );
            let dust = d.pool.slot_mut(idx);
            dust.fade_in = 2.0;
            dust.no_gravity = true;
            dust.velocity *= num73 as f32 + d.rng.next_float() * 0.6;
            dust.velocity.y -= num73 as f32 * 0.8;
            dust.velocity = crate::bow_launch::rotated_by(dust.velocity, num70 as f64);
            if flag {
                dust.velocity += dig_snap * (d.rng.next_float() * 11.0 + 6.0);
            } else {
                dust.velocity += dig_snap * (d.rng.next_float() * 7.0 + 5.0);
            }
            t += 1.0f32 / 12.0f32;
        }
    }
    // `:80041` — the four gores' TYPE draws belong to `scarab_bomb_gores`
    // (the gore row runs right after this emitter, the keep-one).
}

/// `:80198-80218` — the 588 confetti bomb's dust (WIRED: `gore_death_arms`
/// runs it after `Resize(22, 22)` and before `confetti_bomb_gores`).
/// The caller recentered (`position = Center; width = height = 22;
/// Center = position`, `:80201-80203` — `p.pos` IS the pre-resize centre,
/// the g16 wave-O note). 8× dust `219 + Next(5)` (the TYPE argument draw
/// BEFORE the internals; ×1.4 velocity, fadeIn 1, noGravity), then 15× the
/// pair `139 + Next(4)` (scale 1.6 noGravity ×5 / scale 1.9 ×3, alpha 0).
/// The four INDEPENDENT `Next(2)` gore gates follow (`:80219-80246`), each
/// taken → one `Next(276,283)` confetti TYPE draw (owned by
/// `confetti_bomb_gores`, the keep-one — NOT the corner 61-64 range).
// WIRED — see the batch-B header.
pub(crate) fn confetti_bomb_dust(p: &Projectile, world: &World, d: &mut ProjDust) {
    for _ in 0..8 {
        let dust_type = 219 + d.rng.next_range(0, 5);
        let idx = d.new_dust(
            world, p.pos, p.w as i32, p.h as i32, dust_type,
            0.0, 0.0, 0, Color::default(), 1.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.velocity *= 1.4;
        dust.fade_in = 1.0;
        dust.no_gravity = true;
    }
    for _ in 0..15 {
        let dust_type = 139 + d.rng.next_range(0, 4);
        let idx = d.new_dust(
            world, p.pos, p.w as i32, p.h as i32, dust_type,
            0.0, 0.0, 0, Color::default(), 1.6,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.velocity *= 5.0;
        let dust_type = 139 + d.rng.next_range(0, 4);
        let idx = d.new_dust(
            world, p.pos, p.w as i32, p.h as i32, dust_type,
            0.0, 0.0, 0, Color::default(), 1.9,
        );
        d.pool.slot_mut(idx).velocity *= 3.0;
    }
    // `:80219-80246` — the four independent `Next(2)` gates + `Next(276,283)`
    // confetti TYPE draws belong to `confetti_bomb_gores` (the gore row runs
    // right after this emitter, the keep-one).
}

/// `:80250-80262` — the 1088 acorn's dust (WIRED: the kill pass's 1088 arm
/// in `projectile.rs` calls it before the owner-gated plant/drop). 10× dust-2
/// at the Centre in a 10×10 box: noGravity, `vel ×2 −= oldVel·0.3`, then the
/// POST-spawn scale draw `+= Next(150)·0.001`. `old_vel` is
/// `base.oldVelocity` (the last sub-step's start velocity — the pass's
/// `old_velocity` latch, the `special_arrow_kill` precedent). The
/// `SoundEngine.PlaySound(0, Center)` cue (`:80254`) is the sound lane's
/// skip; the owner-gated acorn plant (`:80263-80281`) is the host's.
// WIRED — see the batch-B header.
pub(crate) fn acorn_bomb_dust(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    old_vel: Vec2,
) {
    let (cx, cy) = p.center();
    for _ in 0..10 {
        let idx = d.new_dust(
            world, Vec2::new(cx, cy), 10, 10, 2,
            0.0, 0.0, 0, Color::default(), 1.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.velocity *= 2.0;
        dust.velocity -= old_vel * 0.3;
        dust.scale += d.rng.next_range(0, 150) as f32 * 0.001;
    }
}

/// `Utils.SelectRandom<T>` (`Utils.cs:2459-2462`) — ONE `Next(len)` pick.
fn select_random<const N: usize>(rng: &mut dyn DropRng, choices: [i32; N]) -> i32 {
    choices[rng.next_range(0, N as i32) as usize]
}

/// `Utils.RandomVector2` (`Utils.cs:2431-2434`) — TWO `NextDouble` draws
/// cast to float BEFORE the affine map (the g64 `853039bfc` decode; the
/// `rotated_by_random` next_double convention).
fn random_vector2(rng: &mut dyn DropRng, min: f32, max: f32) -> Vec2 {
    Vec2::new(
        (max - min) * rng.next_double() as f32 + min,
        (max - min) * rng.next_double() as f32 + min,
    )
}

/// `Main.hslToRgb(h, s, l)` as a dust `Color` (`Main.cs:47890-47917`,
/// default `a = 255`): the palette port returns byte-exact components as
/// `[f32]` in 0..1 (`palette.rs:196-227`, the banker's-rounding port); the
/// ×255 round-trip is exact for k/255 in f32.
fn hsl_color(h: f32, s: f32, l: f32) -> Color {
    let rgb = tr_core::tile_light::hsl_to_rgb(h, s, l);
    Color::new(
        (rgb[0] * 255.0) as u8,
        (rgb[1] * 255.0) as u8,
        (rgb[2] * 255.0) as u8,
        255,
    )
}

// ---------------------------------------------------------------------------
// The AI-INLINE-40 window (research/231 re-probe round, was 125): the AI()
// inline remainder + the AI_001 edges. Emitters follow the e3 pattern —
// argument draws FIRST, pool internals, post-writes on the returned slot
// incl. the sentinel. Each emitter's WIRED/STAGED status is in its doc (the
// still-staged kinds and their host machines are pinned in research/231's
// FINAL activation-order table).
// ---------------------------------------------------------------------------

/// `:57005-57018` — the 1006 ShimmerArrow's rainbow sparkle (AI_001, WIRED
/// on this base — `special_arrows::step`'s flight-counter tail): the
/// `Next(8)` gate every tick, the wet-halved ×1.25 velocity, the
/// `NextVector2Circular(4,4)` point (TWO draws), the hue `NextFloat`
/// (argument order: position THEN colour), the scale `NextFloat` — then
/// `NewDustPerfect` type 306, noGravity, `fadeIn = scale + 0.05`, and the
/// `CloneDust` twin recoloured White with scale −0.3 (the clone's own
/// internals ride the stream; the sentinel guard is the pool's).
pub(crate) fn ai001_shimmer_sparkle_1006(p: &Projectile, world: &World, d: &mut ProjDust) {
    if p.kind != 1006 || d.rng.next_range(0, 8) != 0 {
        return;
    }
    let mut value = p.vel * 1.25;
    if p.wet {
        value *= 0.5;
    }
    let (cx, cy) = p.center();
    let point = Vec2::new(cx, cy) + next_vector2_circular(d.rng, 4.0, 4.0);
    let color = hsl_color(d.rng.next_float(), 1.0, 0.5);
    let scale = 1.0 + d.rng.next_float() * 0.4;
    let idx = d.new_dust_perfect(world, point, 306, Some(value), 0, color, scale);
    let dust = d.pool.slot_mut(idx);
    dust.no_gravity = true;
    dust.fade_in = dust.scale + 0.05;
    let clone = d.clone_dust(world, idx);
    let cd = d.pool.slot_mut(clone);
    cd.color = Color::WHITE;
    cd.scale -= 0.3;
}

/// `:57709-57715` — the 981 SilverBullet's 1-in-6 dust-279 drip (AI_001,
/// WIRED — `projectile_special_bullets::step_dust` calls this at the
/// fade-chain slot, between the 265/355 arms and the 357 trail, replacing
/// the count-only `Next(6)` skip):
/// `noLightEmittance` (the pool carries the field), noGravity, ×0.2.
pub(crate) fn ai001_silver_bullet_drip_981(p: &Projectile, world: &World, d: &mut ProjDust) {
    if p.kind != 981 || d.rng.next_range(0, 6) != 0 {
        return;
    }
    let idx = d.new_dust(
        world,
        p.pos,
        p.w as i32,
        p.h as i32,
        279,
        p.vel.x,
        p.vel.y,
        100,
        Color::default(),
        1.2,
    );
    let dust = d.pool.slot_mut(idx);
    dust.no_light_emittance = true;
    dust.no_gravity = true;
    dust.velocity *= 0.2;
}

/// `:29638-29716` — the 1042 ShimmerGunStream's six-point dust-324 trail
/// (aiStyle-60's `type == 1042` tail, WIRED — `projectile_ai_guns.rs`
/// calls this at the live 1042 tail; the g63 doc-66 census row
/// mis-lists these two sites under the 358 — the emitter census correction
/// is in research/231, was 125). Per point: THREE independent Next(2) alpha+25
/// gates, noGravity, vel×0.3 + vel×0.5, position = Centre − v·i/6, vel×0.2,
/// then the Next(6) colour switch (3 named + default). The Next(4) extra
/// dust takes scale 0.6, vel×0.5 + vel×0.5 and its OWN Next(6) colour pick
/// — no alpha gates, no position rewrite (the C# asymmetry).
pub(crate) fn style60_shimmer_gun_trail_1042(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    for i in 0..6 {
        let off_x = p.vel.x / 6.0 * i as f32;
        let off_y = p.vel.y / 6.0 * i as f32;
        let idx = d.new_dust(
            world,
            p.pos + Vec2::splat(6.0),
            p.w as i32 - 12,
            p.h as i32 - 12,
            324,
            0.0,
            0.0,
            75,
            Color::default(),
            1.0,
        );
        let dust = d.pool.slot_mut(idx);
        for _ in 0..3 {
            if d.rng.next_range(0, 2) == 0 {
                dust.alpha += 25;
            }
        }
        dust.no_gravity = true;
        dust.velocity *= 0.3;
        dust.velocity += p.vel * 0.5;
        dust.position = Vec2::new(cx - off_x, cy - off_y);
        dust.velocity *= 0.2;
        dust.color = shimmer_gun_color(d.rng.next_range(0, 6));
    }
    if d.rng.next_range(0, 4) == 0 {
        let idx = d.new_dust(
            world,
            p.pos + Vec2::splat(6.0),
            p.w as i32 - 12,
            p.h as i32 - 12,
            324,
            0.0,
            0.0,
            75,
            Color::default(),
            0.6,
        );
        let dust = d.pool.slot_mut(idx);
        dust.velocity *= 0.5;
        dust.velocity += p.vel * 0.5;
        dust.color = shimmer_gun_color(d.rng.next_range(0, 6));
    }
}

/// `:29265-29279`/`:29287-29301` — the 1042's Next(6) colour switch.
fn shimmer_gun_color(pick: i32) -> Color {
    match pick {
        0 => Color::new(255, 255, 220, 255),
        1 => Color::new(230, 255, 255, 255),
        2 => Color::new(255, 210, 255, 255),
        _ => Color::new(225, 210, 255, 255),
    }
}

/// `:27867-27874` — the 227 CrystalLeafShot's first-tick 8× dust-157 burst
/// (aiStyle-43, STAGED — the machine is W4-d5's `projectile_ai_style43`,
/// UNWIRED, no row; its 8 kept call-site NextFloat draws are REPLACED by
/// this emitter at the d5 merge, the g63 body-skip supersede convention).
/// Per dust: internals, noGravity, vel×3, scale 1.5, then the POST-spawn
/// `vel += base.vel * NextFloat()`. The caller owns the soundDelay latch.
pub(crate) fn style43_crystal_leaf_burst_227(p: &Projectile, world: &World, d: &mut ProjDust) {
    for _ in 0..8 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            157,
            0.0,
            0.0,
            0,
            Color::default(),
            1.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.velocity *= 3.0;
        dust.scale = 1.5;
        dust.velocity += p.vel * d.rng.next_float();
    }
}

/// `:29196-29204` — the 321 FlamingJack's per-tick dust-6 head (aiStyle-55,
/// live: `ai_flaming_jack` calls it inside the `ai[0] >= 0` window
/// (`:29159`); `Dust.NewDust` = 6 internals + the type-6 tweak
/// `Next(-10, 6)` = 7 draws). The dust itself is unconditional inside the
/// window: the 8-px inset box, vel×0.5 + vel×0.5, noGravity, noLight,
/// scale 1.4.
pub(crate) fn style55_flaming_jack_head_321(p: &Projectile, world: &World, d: &mut ProjDust) {
    let idx = d.new_dust(
        world,
        p.pos + Vec2::splat(8.0),
        p.w as i32 - 16,
        p.h as i32 - 16,
        6,
        0.0,
        0.0,
        0,
        Color::default(),
        1.0,
    );
    let dust = d.pool.slot_mut(idx);
    dust.velocity *= 0.5;
    dust.velocity += p.vel * 0.5;
    dust.no_gravity = true;
    dust.no_light = true;
    dust.scale = 1.4;
}

/// `:31011-31022`/`:31047-31058`/`:31141-31152`/`:31201-31209` — the 451
/// InfluxWaver's four rotated-corner sparks (aiStyle-81, STAGED — the row +
/// machine are W4-d9's `projectile_ai_style81`, dust-skipped there). ONE
/// shape, four call sites: the SelectRandom(226,229) type pick, the
/// (−32,32) offset rotated by the rotation, the 8×8 box at
/// Centre + offset − (4,4), alpha 100, the given scale, vel×0.1, then
/// noGravity — the two fade arms gate it on Next(6)!=0, the homing arm on
/// an OUTER Next(3)==0 (the caller's gate, drawn before the pick), the
/// strike arm writes it unconditionally. `gate_next6` selects the fade-arm
/// gate; the homing/strike callers pass false and own their outer gates.
pub(crate) fn style81_influx_spark_451(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    scale: f32,
    gate_next6: bool,
) {
    let ty = select_random(d.rng, [226, 229]);
    let (cx, cy) = p.center();
    let offset = crate::bow_launch::rotated_by(Vec2::new(-32.0, 32.0), p.rot as f64);
    let idx = d.new_dust(
        world,
        Vec2::new(cx, cy) + offset - Vec2::splat(4.0),
        8,
        8,
        ty,
        0.0,
        0.0,
        100,
        Color::default(),
        scale,
    );
    let dust = d.pool.slot_mut(idx);
    dust.velocity *= 0.1;
    if !gate_next6 || d.rng.next_range(0, 6) != 0 {
        dust.no_gravity = true;
    }
}

/// `:32399-32411` — the 464 CultistBossIceMist's six-spoke expanding ring
/// (aiStyle-86's mist form, STAGED — the d9 `projectile_ai_style86` machine
/// body-skips the dust). The caller gates `ai[1] != 1` + the pre-dust
/// machine walk (the 45-tick kill RETURNS before any dust). Per tick: the
/// (0,−720) spin rotated by the velocity's rotation, scaled by
/// `ai[0]%45/45`; 6 spokes × 2 dusts each at spoke + RandomVector2(−8,8)/2
/// (TWO NextDouble-cast draws per dust), 8×8 box, type 197, alpha 100,
/// Color.Transparent, noGravity. The AddLight per spoke is the light
/// lane's (c19/e6).
pub(crate) fn style86_ice_mist_ring_464(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    let spin = crate::bow_launch::rotated_by(
        Vec2::new(0.0, -720.0),
        (p.vel.y as f64).atan2(p.vel.x as f64) as f32 as f64,
    ) * (p.ai[0] % 45.0 / 45.0);
    for k in 0..6 {
        // `:32404` — `(float)num706 * ((float)Math.PI * 2f) / 6f` is FLOAT
        // arithmetic (multiply then divide), widened to double only at the
        // RotatedBy call — the float rounding is kept.
        let angle = (k as f32 * (std::f32::consts::PI * 2.0) / 6.0) as f64;
        let spoke = Vec2::new(cx, cy) + crate::bow_launch::rotated_by(spin, angle);
        for _ in 0..2 {
            let jitter = random_vector2(d.rng, -8.0, 8.0) / 2.0;
            let idx = d.new_dust(
                world,
                spoke + jitter,
                8,
                8,
                197,
                0.0,
                0.0,
                100,
                Color::TRANSPARENT,
                1.0,
            );
            d.pool.slot_mut(idx).no_gravity = true;
        }
    }
}

/// `:32437-32448` — the 482 ClingerStaff's wall curtain (aiStyle-87,
/// STAGED — the d9 `projectile_ai_style87` machine keeps ZERO explicit
/// draws; the pool internals are the whole stream cost). Count =
/// `(width*height)*0.0045` (the C# float loop bound); per dust: type 75,
/// alpha 100, noGravity, vel×0.5, vel.Y −0.5, scale 1.4, pos.X +6,
/// pos.Y −2. The caller owns the keep-one sibling kill's early return.
pub(crate) fn style87_clinger_curtain_482(p: &Projectile, world: &World, d: &mut ProjDust) {
    let count = p.w * p.h * 0.0045;
    let mut i = 0.0f32;
    while i < count {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            75,
            0.0,
            0.0,
            100,
            Color::default(),
            1.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.velocity *= 0.5;
        dust.velocity.y -= 0.5;
        dust.scale = 1.4;
        dust.position.x += 6.0;
        dust.position.y -= 2.0;
        i += 1.0;
    }
}

/// `:32813-32841` — the 490 CultistRitual's alpha-0 two-dust ring (aiStyle-
/// 89, STAGED — the d9 `projectile_ai_style89` machine keeps the explicit
/// draws, bodies skipped; this emitter REPLACES that census at merge).
/// Per dust (i=0,1): speed = Next(2,4) as float, i=1 flips it ×−0.75 and
/// scales ×0.42; direction = Normalize(Next(-10,11), Next(-10,11)) — the
/// UNGUARDED XNA normalize (zero → NaN, the empress convention); type 228,
/// alpha 100, scale 2, noGravity + noLight, position = Centre + dir·204·
/// scale; the Next(8) gate doubles the inward velocity + scale +0.5.
pub(crate) fn style89_ritual_ring_490(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    for i in 0..2 {
        let mut speed = d.rng.next_range(2, 4) as f32;
        let mut sc = p.scale;
        if i == 1 {
            sc *= 0.42;
            speed *= -0.75;
        }
        let mut dir = Vec2::new(
            d.rng.next_range(-10, 11) as f32,
            d.rng.next_range(-10, 11) as f32,
        );
        dir = xna_normalize(dir);
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            228,
            0.0,
            0.0,
            100,
            Color::default(),
            2.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.no_light = true;
        dust.position = Vec2::new(cx, cy) + dir * 204.0 * sc;
        if d.rng.next_range(0, 8) == 0 {
            dust.velocity = dir * (0.0 - speed) * 2.0;
            dust.scale += 0.5;
        } else {
            dust.velocity = dir * (0.0 - speed);
        }
    }
}

/// `:32843-32868` — the 490's post-60 per-tick centre puff (the caller
/// gates `ai[0] >= 60` AFTER the increment): speed = Next(1,3), the same
/// normalized Next(-10,11)² direction, type 228 scale 2, noGravity +
/// noLight, position = Centre, the Next(2) gate doubles + scale +0.5,
/// fadeIn 2.
pub(crate) fn style89_ritual_puff_490(p: &Projectile, world: &World, d: &mut ProjDust) {
    let speed = d.rng.next_range(1, 3) as f32;
    let dir = xna_normalize(Vec2::new(
        d.rng.next_range(-10, 11) as f32,
        d.rng.next_range(-10, 11) as f32,
    ));
    let (cx, cy) = p.center();
    let idx = d.new_dust(
        world,
        p.pos,
        p.w as i32,
        p.h as i32,
        228,
        0.0,
        0.0,
        100,
        Color::default(),
        2.0,
    );
    let dust = d.pool.slot_mut(idx);
    dust.no_gravity = true;
    dust.no_light = true;
    dust.position = Vec2::new(cx, cy);
    if d.rng.next_range(0, 2) == 0 {
        dust.velocity = dir * speed * 2.0;
        dust.scale += 0.5;
    } else {
        dust.velocity = dir * speed;
    }
    dust.fade_in = 2.0;
}

/// `Vector2.Normalize()` (`Vector2.cs`) — XNA's exact sequence: `X*X + Y*Y`
/// in f32, `Math.Sqrt` in double cast to f32, then `1f /` and the two
/// multiplies (the `bow_launch::safe_normalize` shape). UNGUARDED: a zero
/// vector yields NaN (the (0,0) direction pick propagates NaN into the
/// position/velocity exactly as the original).
pub(crate) fn xna_normalize(v: Vec2) -> Vec2 {
    let inv = 1.0f32 / ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
    Vec2::new(v.x * inv, v.y * inv)
}

/// `:32947-32953` — ONE spelunkable cell's dust-204 (the 492 MagicLantern's
/// 10-tick scan body, STAGED — the d9 `projectile_ai_style90` machine keeps
/// the per-cell Next(4) head draws and skips the body; the scan walk +
/// `is_tile_spelunkable` are that machine's, this emitter is the per-hit
/// drop-in at its :32949 slot). Type 204 at the tile's 16×16 box, alpha
/// 150, scale 0.3, fadeIn 0.75, vel×0.1, noLight. NO explicit draws — the
/// Next(4) is the caller's && head, consumed for EVERY cell.
pub(crate) fn style90_lantern_spark_492(world: &World, d: &mut ProjDust, tx: i32, ty: i32) {
    let idx = d.new_dust(
        world,
        Vec2::new(tx as f32 * 16.0, ty as f32 * 16.0),
        16,
        16,
        204,
        0.0,
        0.0,
        150,
        Color::default(),
        0.3,
    );
    let dust = d.pool.slot_mut(idx);
    dust.fade_in = 0.75;
    dust.velocity *= 0.1;
    dust.no_light = true;
}

/// `:33068-33083` — the 496 ShadowFlame's scale-shrinking dust-27 tail
/// (aiStyle-91, STAGED — the d10 `projectile_ai_91_100` machine's skip).
/// The caller gates `scale < 1`; count = the C# float loop `i < scale*10`.
/// Per dust: type 27 with the VELOCITY args (speedX/Y = base.velocity),
/// alpha 100, scale 1.1; position = (pos + Centre)/2, noGravity, vel×0.1,
/// vel −= base.vel·(1.3−scale), fadeIn = 100 + owner (the C# owner-tagged
/// fadeIn), scale += scale·0.75.
pub(crate) fn style91_shadowflame_tail_496(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    let mut i = 0.0f32;
    while i < p.scale * 10.0 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            27,
            p.vel.x,
            p.vel.y,
            100,
            Color::default(),
            1.1,
        );
        let dust = d.pool.slot_mut(idx);
        dust.position = (dust.position + Vec2::new(cx, cy)) / 2.0;
        dust.no_gravity = true;
        dust.velocity *= 0.1;
        dust.velocity -= p.vel * (1.3 - p.scale);
        dust.fade_in = 100.0 + p.owner as f32;
        dust.scale += p.scale * 0.75;
        i += 1.0;
    }
}

/// `:33500-33508` — the 518 CoinPortal's 1-in-3 orbiting dust-246 (aiStyle-
/// 94, STAGED — the d10 machine's skip). The caller gates `alpha < 90`
/// BEFORE the Next(3) (the C# && order). The point: (w,h)·scale·0.85/2,
/// UnitY.RotatedByRandom(2π) scaled — TWO NextDouble draws; the dust spawns
/// at Centre+point with a 0×0 box then BOTH position and velocity are
/// overwritten (position = Centre+point exactly, velocity = Zero).
pub(crate) fn style94_coin_portal_spark_518(p: &Projectile, world: &World, d: &mut ProjDust) {
    let half = Vec2::new(p.w, p.h) * p.scale * 0.85 / 2.0;
    let point = rotated_by_random(Vec2::Y, 6.2831854820251465, d.rng) * half;
    let (cx, cy) = p.center();
    let at = Vec2::new(cx, cy) + point;
    let idx = d.new_dust(world, at, 0, 0, 246, 0.0, 0.0, 0, Color::default(), 1.0);
    let dust = d.pool.slot_mut(idx);
    dust.position = at;
    dust.velocity = Vec2::ZERO;
}

/// `:33554-33580` — the 524 IchorSplash's two 2-in-3 dust-170 puffs
/// (aiStyle-96, STAGED — the d10 `projectile_ai_91_100` machine's skip).
/// Per iteration: the Next(3)!=0 gate; type 170 alpha 100; position =
/// (pos + Centre)/2, noGravity, vel×0.1; i=1 adds vel/2 to the position;
/// scale ×= (800−ai[0])/800 + 0.1 (the C# age read AFTER the +=0.6 and the
/// >500 kill — the caller owns both; the kill does NOT return).
pub(crate) fn style96_ichor_puffs_524(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    for i in 0..2 {
        if d.rng.next_range(0, 3) != 0 {
            let idx = d.new_dust(
                world,
                p.pos,
                p.w as i32,
                p.h as i32,
                170,
                0.0,
                0.0,
                100,
                Color::default(),
                1.0,
            );
            let dust = d.pool.slot_mut(idx);
            dust.position = (dust.position + Vec2::new(cx, cy)) / 2.0;
            dust.no_gravity = true;
            dust.velocity *= 0.1;
            if i == 1 {
                dust.position += p.vel / 2.0;
            }
            dust.scale *= (800.0 - p.ai[0]) / 800.0 + 0.1;
        }
    }
}

/// `:33699-33707` — the 526 CultistBossParticle's two Centre dust-228s
/// (aiStyle-98, STAGED — the d10 machine's skip; the caller owns the
/// arrival kill's early return). Per dust: 0×0 box at Centre, alpha 100,
/// noGravity, position += (4,4), scale += NextFloat.
pub(crate) fn style98_cultist_particle_pair_526(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    for _ in 0..2 {
        let idx = d.new_dust(
            world,
            Vec2::new(cx, cy),
            0,
            0,
            228,
            0.0,
            0.0,
            100,
            Color::default(),
            1.0,
        );
        let dust = d.pool.slot_mut(idx);
        dust.no_gravity = true;
        dust.position += Vec2::splat(4.0);
        dust.scale += d.rng.next_float();
    }
}

/// ONE 578/579 dissolve-ring dust (`:34557-34580`'s two case bodies share
/// the shape): the UnitY.RotatedByRandom(2π)·scale spin (TWO NextDouble
/// draws), the spawn at Centre − spin·30, noGravity; `reroll` selects the
/// case-0 body (position re-rolled to Centre − spin·Next(10,21), velocity
/// spin.RotatedBy(+π/2)·6) vs case-1 (position kept, velocity
/// spin.RotatedBy(−π/2)·3); then scale = 0.5 + NextFloat, fadeIn 0.5. The
/// `customData = Centre` write (`:34566`) feeds the type-229 Vector2
/// follower (`Dust::custom_vec`, `Dust.cs:901-920`; only the case-0 229).
fn vortex_dissolve_dust(
    world: &World,
    d: &mut ProjDust,
    center: Vec2,
    scale: f32,
    dust_type: i32,
    reroll: bool,
) {
    let spin = rotated_by_random(Vec2::Y, 6.2831854820251465, d.rng) * scale;
    let idx = d.new_dust(
        world,
        center - spin * 30.0,
        0,
        0,
        dust_type,
        0.0,
        0.0,
        0,
        Color::default(),
        1.0,
    );
    let dust = d.pool.slot_mut(idx);
    dust.no_gravity = true;
    if reroll {
        dust.position = center - spin * d.rng.next_range(10, 21) as f32;
        dust.velocity = crate::bow_launch::rotated_by(spin, 1.5707963705062866) * 6.0;
    } else {
        dust.position = center - spin * 30.0;
        dust.velocity = crate::bow_launch::rotated_by(spin, -1.5707963705062866) * 3.0;
    }
    dust.scale = 0.5 + d.rng.next_float();
    dust.fade_in = 0.5;
    if reroll {
        dust.custom_vec = Some(center); // `:34566` customData = Center (229)
    }
}

/// `:34553-34582` — the 578/579 Vortex markers' dissolve twin switch
/// (WIRED on this base — `ai_vortex_ritual`'s dissolve arm; the g64
/// remainder-2 census explicitly leaves ":34553-34582 the co-lane's
/// unmodelled skip" — THIS is that co-lane port). TWO iterations, each a
/// Next(3) switch: case 0 → dust 229 with the Next(10,21) position
/// re-roll, case 1 → dust 240 at the ×30 keep, case 2 → nothing (the
/// switch draw is consumed regardless). The 813's scale-premultiplied
/// twin (:34518-34550) is g64's `trail_813_dissolve` — the kind gates are
/// disjoint; the 813 opacity tail (:34585-34591) is g64's too.
pub(crate) fn vortex_dissolve_twin_578_579(
    world: &World,
    d: &mut ProjDust,
    center: Vec2,
    scale: f32,
) {
    for _ in 0..2 {
        match d.rng.next_range(0, 3) {
            0 => vortex_dissolve_dust(world, d, center, scale, 229, true),
            1 => vortex_dissolve_dust(world, d, center, scale, 240, false),
            _ => {} // `:34581` — case 2 draws nothing further.
        }
    }
}

/// `:34682-34696` — the 836 DandelionSeed's first-tick 3× dust-31 burst
/// (aiStyle-112's `type == 836` head; LIVE-WIRED into the dispatch-112 arm
/// ahead of `ai_dandelion_seed` — B2 review P1). The caller flips
/// `localAI[0]` first (`:34686`), then emits (18 NewDust internals). NOTE:
/// the only spawner (`npc_ai_style119`) is still unwired — no Dandelion AI
/// dispatch exists — so the arm is LATENT in the game until the NPC lands.
/// Per dust: type 31, alpha 50, Color.White, scale 1.2, vel×0.3, noGravity.
pub(crate) fn style112_dandelion_burst_836(p: &Projectile, world: &World, d: &mut ProjDust) {
    for _ in 0..3 {
        let idx = d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            31,
            0.0,
            0.0,
            50,
            Color::WHITE,
            1.2,
        );
        let dust = d.pool.slot_mut(idx);
        dust.velocity *= 0.3;
        dust.no_gravity = true;
    }
}

/// `:35079-35117` (aiStyle 117 at :35036-35215) - the aiStyle-117 flag58 half (the 612 SolarWhipSword /
/// 953 Daybreak / 978 explosions; STAGED — the d12
/// `projectile_ai_explosions` machine keeps the explicit draws, bodies
/// skipped; this emitter REPLACES that census at merge). The caller owns
/// the tick-1 gate + the 52·scale resize (the emitter reads the RESIZED
/// box). Four loops: 4×31 (alpha 100, scale 1.5), 10×(6 alpha-200 ×2.7
/// noGravity ×3 + 6 alpha-100 ×1.5 ×2 noGravity fadeIn 2.5), 5×6 (alpha 0,
/// ×2.7, the UnitX velocity-rotated recipe), 10×31 (alpha 0, ×1.5, same
/// UnitX recipe). Every position write is POST-spawn:
/// RotatedByRandom(π)'s TWO NextDouble draws then ONE NextDouble radius
/// (the UnitY loops × width/2; the UnitX loops rotate by the velocity's
/// rotation and take the full width/2, no NextDouble radius).
pub(crate) fn style117_whip_explosion_612(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    let center = Vec2::new(cx, cy);
    let vel_rot = (p.vel.y as f64).atan2(p.vel.x as f64) as f32 as f64;
    let unit_y_point = |d: &mut ProjDust| {
        center
            + rotated_by_random(Vec2::Y, 3.1415927410125732, d.rng)
                * (d.rng.next_double() as f32)
                * p.w
                / 2.0
    };
    let unit_x_point = |d: &mut ProjDust| {
        center
            + crate::bow_launch::rotated_by(
                rotated_by_random(Vec2::X, 3.1415927410125732, d.rng),
                vel_rot,
            )
                * p.w
                / 2.0
    };
    for _ in 0..4 {
        let idx = d.new_dust(world, p.pos, p.w as i32, p.h as i32, 31, 0.0, 0.0, 100, Color::default(), 1.5);
        let at = unit_y_point(d);
        d.pool.slot_mut(idx).position = at;
    }
    for _ in 0..10 {
        let idx = d.new_dust(world, p.pos, p.w as i32, p.h as i32, 6, 0.0, 0.0, 200, Color::default(), 2.7);
        let at = unit_y_point(d);
        let dust = d.pool.slot_mut(idx);
        dust.position = at;
        dust.no_gravity = true;
        dust.velocity *= 3.0;
        let idx = d.new_dust(world, p.pos, p.w as i32, p.h as i32, 6, 0.0, 0.0, 100, Color::default(), 1.5);
        let at = unit_y_point(d);
        let dust = d.pool.slot_mut(idx);
        dust.position = at;
        dust.velocity *= 2.0;
        dust.no_gravity = true;
        dust.fade_in = 2.5;
    }
    for _ in 0..5 {
        let idx = d.new_dust(world, p.pos, p.w as i32, p.h as i32, 6, 0.0, 0.0, 0, Color::default(), 2.7);
        let at = unit_x_point(d);
        let dust = d.pool.slot_mut(idx);
        dust.position = at;
        dust.no_gravity = true;
        dust.velocity *= 3.0;
    }
    for _ in 0..10 {
        let idx = d.new_dust(world, p.pos, p.w as i32, p.h as i32, 31, 0.0, 0.0, 0, Color::default(), 1.5);
        let at = unit_x_point(d);
        let dust = d.pool.slot_mut(idx);
        dust.position = at;
        dust.no_gravity = true;
        dust.velocity *= 3.0;
    }
}

/// `:35118-35215` — the aiStyle-117 flag59 half (the 624 StardustGuardian
/// dash explosion; STAGED — the d12 machine's skip). 20×135 (alpha 100,
/// ×1.5, the UnitY recipe, ×2 noGravity fadeIn 2.5), 15×135 (alpha 0,
/// ×2.7, the UnitX recipe, noGravity ×3), then the SIX pre-loop draws
/// (three NextDouble angles, three 7+NextDouble·7 radii, num862 = max)
/// and the 200×135 ring: 6×6 box at position, alpha 100, stock scale;
/// velocity captured, position = Centre, the UNGUARDED normalize × the
/// i-banded radius (>50 → r2, >100 → r1, >150 → r3, else max), the
/// i-banded axis-half + rotation (>150 Y+angle3, >100 X+angle1, >50
/// Y+angle2), vel×0.2 + spin, scale 2, noGravity, fadeIn NextFloat·2 with
/// the Next(4)==0 → 2.5 override, noLight, and the i<100 position
/// += vel·20 / vel ×= −1 flip. The `shader` writes are the pool's dropped
/// field (all three loops).
pub(crate) fn style117_guardian_explosion_624(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    let center = Vec2::new(cx, cy);
    let vel_rot = (p.vel.y as f64).atan2(p.vel.x as f64) as f32 as f64;
    for _ in 0..20 {
        let idx = d.new_dust(world, p.pos, p.w as i32, p.h as i32, 135, 0.0, 0.0, 100, Color::default(), 1.5);
        let at = center
            + rotated_by_random(Vec2::Y, 3.1415927410125732, d.rng)
                * (d.rng.next_double() as f32)
                * p.w
                / 2.0;
        let dust = d.pool.slot_mut(idx);
        dust.position = at;
        dust.velocity *= 2.0;
        dust.no_gravity = true;
        dust.fade_in = 2.5;
    }
    for _ in 0..15 {
        let idx = d.new_dust(world, p.pos, p.w as i32, p.h as i32, 135, 0.0, 0.0, 0, Color::default(), 2.7);
        let at = center
            + crate::bow_launch::rotated_by(
                rotated_by_random(Vec2::X, 3.1415927410125732, d.rng),
                vel_rot,
            )
                * p.w
                / 2.0;
        let dust = d.pool.slot_mut(idx);
        dust.position = at;
        dust.no_gravity = true;
        dust.velocity *= 3.0;
    }
    // `:35140-35145` — the six draws + the max, in FLOAT like the C#:
    // `(float)NextDouble() * ((float)Math.PI * 2f)` and
    // `7f + (float)NextDouble() * 7f`, then widened for `RotatedBy`.
    let a1 = (d.rng.next_double() as f32 * (std::f32::consts::PI * 2.0)) as f64;
    let a2 = (d.rng.next_double() as f32 * (std::f32::consts::PI * 2.0)) as f64;
    let a3 = (d.rng.next_double() as f32 * (std::f32::consts::PI * 2.0)) as f64;
    let r1 = (7.0f32 + (d.rng.next_double() as f32) * 7.0f32) as f64;
    let r2 = (7.0f32 + (d.rng.next_double() as f32) * 7.0f32) as f64;
    let r3 = (7.0f32 + (d.rng.next_double() as f32) * 7.0f32) as f64;
    let rmax = r1.max(r2).max(r3);
    for i in 0..200 {
        let radius = if i > 150 {
            r3
        } else if i > 100 {
            r1
        } else if i > 50 {
            r2
        } else {
            rmax
        };
        let idx = d.new_dust(world, p.pos, 6, 6, 135, 0.0, 0.0, 100, Color::default(), 1.0);
        let mut spin = d.pool.slot(idx).velocity;
        let dust = d.pool.slot_mut(idx);
        dust.position = center;
        spin = xna_normalize(spin);
        spin *= radius as f32;
        if i > 150 {
            spin.y *= 0.5;
            spin = crate::bow_launch::rotated_by(spin, a3);
        } else if i > 100 {
            spin.x *= 0.5;
            spin = crate::bow_launch::rotated_by(spin, a1);
        } else if i > 50 {
            spin.y *= 0.5;
            spin = crate::bow_launch::rotated_by(spin, a2);
        }
        dust.velocity *= 0.2;
        dust.velocity += spin;
        dust.scale = 2.0;
        dust.no_gravity = true;
        dust.fade_in = d.rng.next_float() * 2.0;
        if d.rng.next_range(0, 4) == 0 {
            dust.fade_in = 2.5;
        }
        dust.no_light = true;
        if i < 100 {
            dust.position += dust.velocity * 20.0;
            dust.velocity *= -1.0;
        }
    }
}

/// `:36446-36453` - the aiStyle-126 state-0 rise (the 654 GeyserTrap + the
/// 670 DD2OgreStomp; STAGED — the d13 `projectile_ai_geyser` machine keeps
/// the explicit draws, bodies skipped; this REPLACES that census). THREE
/// dust-31s, alpha 100; per dust the POST-spawn pair: scale = 0.1 +
/// Next(5)·0.1, fadeIn = 1.5 + Next(5)·0.1 (the d13 census's TWO Next(5)
/// per dust); noGravity, position = Centre + rot((0,−h/2), rotation)·1.1.
pub(crate) fn style126_column_rise(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    // `:36452` — `-base.height / 2` is INTEGER division in the C# (the
    // height is an int field); the 30-px rows are even, but the truncation
    // is kept verbatim.
    let at = Vec2::new(cx, cy)
        + crate::bow_launch::rotated_by(
            Vec2::new(0.0, -(p.h as i32 / 2) as f32),
            p.rot as f64,
        ) * 1.1;
    for _ in 0..3 {
        let idx = d.new_dust(world, p.pos, p.w as i32, p.h as i32, 31, 0.0, 0.0, 100, Color::default(), 1.0);
        let dust = d.pool.slot_mut(idx);
        dust.scale = 0.1 + d.rng.next_range(0, 5) as f32 * 0.1;
        dust.fade_in = 1.5 + d.rng.next_range(0, 5) as f32 * 0.1;
        dust.no_gravity = true;
        dust.position = at;
    }
}

/// ONE SelectRandom(6,259,158) column dust (`:36506-36524`/`:36527-36543`
/// share the body): the type pick FIRST (one Next(3)), the spawn with
/// SpeedY = −2.5·(−sign) = 2.5·sign, alpha 200 post-write, vel ×(0.3,2),
/// vel.Y += 2·sign, scale += NextFloat, position pinned to the column
/// base edge; the sign==−1-only Next(4)!=0 → vel.Y −0.2. `pin_edge`
/// selects the burst/plume position rewrite (the :36584-36601 tail keeps the
/// spawn position); `vel_mul` is (0.3,2) for the burst/plume, (0.6,1.5)
/// for the tail; `add_sign2` is the burst/plume's vel.Y += 2·sign (the
/// tail omits it). customData = num974 is stored in `Dust::custom_int`
/// (1 when sign != -1, 0 when sign == -1; `:36517`).
#[allow(clippy::too_many_arguments)]
fn column_select_dust(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    pos: Vec2,
    w: i32,
    h: i32,
    sign: i32,
    pin_edge: bool,
    vel_mul: Vec2,
    add_sign2: bool,
) {
    let ty = select_random(d.rng, [6, 259, 158]);
    let idx = d.new_dust(world, pos, w, h, ty, 0.0, 2.5 * sign as f32, 0, Color::default(), 1.0);
    let dust = d.pool.slot_mut(idx);
    dust.alpha = 200;
    dust.velocity *= vel_mul;
    if add_sign2 {
        dust.velocity.y += (2 * sign) as f32;
    }
    dust.scale += d.rng.next_float();
    if pin_edge {
        let (cx, cy) = p.center();
        dust.position = Vec2::new(cx, cy + p.h * 0.5 * (-sign) as f32);
    }
    dust.custom_int = Some(if sign == -1 { 0 } else { 1 }); // `:36517`/`:36599` customData = num974
    if sign == -1 && d.rng.next_range(0, 4) != 0 {
        dust.velocity.y -= 0.2;
    }
}

/// `:36506-36524` — the aiStyle-126 first-solid 60-dust burst (the caller
/// owns the localAI[0] latch; the Item34 cue at :36523 is the sound
/// lane's). STAGED — the d13 geyser machine's skip.
pub(crate) fn style126_column_burst(p: &Projectile, world: &World, d: &mut ProjDust, sign: i32) {
    for _ in 0..60 {
        column_select_dust(
            p, world, d, p.pos, p.w as i32, p.h as i32, sign,
            true, Vec2::new(0.3, 2.0), true,
        );
    }
}

/// `:36527-36543` - the aiStyle-126 sign==1 nine-dust plume (the caller
/// gates `num938 == 1`). STAGED — the d13 machine's skip.
pub(crate) fn style126_column_plume(p: &Projectile, world: &World, d: &mut ProjDust, sign: i32) {
    for _ in 0..9 {
        column_select_dust(
            p, world, d, p.pos, p.w as i32, p.h as i32, sign,
            true, Vec2::new(0.3, 2.0), true,
        );
    }
}

/// `:36552-36583` — the aiStyle-126 column's six 2-in-3 dust-6s. The
/// caller computes `num951 = min((int)(ai[1]/60·h)·3, h)` and the two
/// anchors (vector156 = position + the sign==−1 height offset, vector157
/// = position + (0,h) when sign==−1). Per iteration: the Next(3)<2 gate;
/// dust 6 alpha 90 scale 2.5 at (vector156, w, num951); noGravity,
/// fadeIn 1; vel.Y>0 → ×−1; then the Next(6)<3 split — taken: position.Y
/// lerps to vector157.Y at 0.5, vel ×5, vel.Y −3, position.X = Centre.X,
/// noGravity FALSE, noLight, fadeIn 0.4, scale ×0.3; else: vel =
/// DirectionFrom(dust.position)·|vel|·0.25 (the UNGUARDED normalize of
/// Centre − dustpos); then vel.Y ×= −sign. customData = num974 rides
/// `Dust::custom_int` (1 when sign != -1, 0 when sign == -1; `:36581`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn style126_column_body(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    sign: i32,
    anchor: Vec2,
    edge_y: f32,
    col_h: i32,
) {
    let (cx, cy) = p.center();
    for _ in 0..6 {
        if d.rng.next_range(0, 3) < 2 {
            let idx = d.new_dust(world, anchor, p.w as i32, col_h, 6, 0.0, 0.0, 90, Color::default(), 2.5);
            let dust = d.pool.slot_mut(idx);
            dust.no_gravity = true;
            dust.fade_in = 1.0;
            if dust.velocity.y > 0.0 {
                dust.velocity.y *= -1.0;
            }
            if d.rng.next_range(0, 6) < 3 {
                dust.position.y += (edge_y - dust.position.y) * 0.5;
                dust.velocity *= 5.0;
                dust.velocity.y -= 3.0;
                dust.position.x = cx;
                dust.no_gravity = false;
                dust.no_light = true;
                dust.fade_in = 0.4;
                dust.scale *= 0.3;
            } else {
                let dir = xna_normalize(Vec2::new(cx, cy) - dust.position);
                dust.velocity = dir * dust.velocity.length() * 0.25;
            }
            dust.velocity.y *= (-sign) as f32;
            dust.custom_int = Some(if sign == -1 { 0 } else { 1 }); // `:36581` customData = num974
        }
    }
}

/// `:35982-35996` — the aiStyle-126 column's six NextFloat()<0.5-gated
/// SelectRandom tails (the gate is `!(NextFloat() < 0.5)` — the draw is
/// consumed EVERY iteration). The (0.6,1.5) velocity mul, NO +2·sign,
/// NO position pin (the spawn position stands). STAGED — the d13 skip.
pub(crate) fn style126_column_tail(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    sign: i32,
    anchor: Vec2,
    col_h: i32,
) {
    for _ in 0..6 {
        if !(d.rng.next_float() < 0.5) {
            column_select_dust(
                p, world, d, anchor, p.w as i32, col_h, sign,
                false, Vec2::new(0.6, 1.5), false,
            );
        }
    }
}

/// `MathHelper.Lerp` (`MathHelper.cs`) — the UNCLAMPED linear interpolation
/// (the Clamp variant is a different method; the C# sites here use Lerp).
fn math_lerp(a: f32, b: f32, amount: f32) -> f32 {
    a + (b - a) * amount
}

/// `:36699-36721` — the 658 SandnadoHostileMark's spawn plume (aiStyle-128,
/// STAGED — the d13 `projectile_ai_sandnado_mark` machine keeps the
/// explicit draws, bodies skipped; this REPLACES that census). The caller
/// gates `localAI[1] < 30`. ONE dust-269: amount = NextFloat FIRST, then
/// the X-lerp NextFloat (the Y lerp reuses amount); X ×= Lerp(2.2,0.6,
/// amount) then ×−1; point = Centre + (60,200)·dir·0.5 + (2,10); the 0×0
/// spawn, position = point exactly, `customData = Center + (2,10)` (`:36713`)
/// stored in `Dust::custom_vec` (the type-269 follower in `dust_physics`),
/// fadeIn 1, scale 0.3; the `dir.X > −1.2`-gated NextFloat velocity.X = 1+f,
/// then the unconditional NextFloat velocity.Y = f·−0.5 − 1.
pub(crate) fn style128_sandnado_plume_658(p: &Projectile, world: &World, d: &mut ProjDust) {
    let amount = d.rng.next_float();
    let mut dir = Vec2::new(
        math_lerp(0.1, 1.0, d.rng.next_float()),
        math_lerp(-0.5, 0.9, amount),
    );
    dir.x *= math_lerp(2.2, 0.6, amount);
    dir.x *= -1.0;
    let offset = Vec2::new(2.0, 10.0);
    let (cx, cy) = p.center();
    let point = Vec2::new(cx, cy) + Vec2::new(60.0, 200.0) * dir * 0.5 + offset;
    let idx = d.new_dust(world, point, 0, 0, 269, 0.0, 0.0, 0, Color::default(), 1.0);
    let dust = d.pool.slot_mut(idx);
    dust.position = point;
    dust.custom_vec = Some(Vec2::new(cx, cy) + offset); // `:36713` customData = Center + vector159
    dust.fade_in = 1.0;
    dust.scale = 0.3;
    if dir.x > -1.2 {
        dust.velocity.x = 1.0 + d.rng.next_float();
    }
    dust.velocity.y = d.rng.next_float() * -0.5 - 1.0;
}

/// `:36757-36782` — the 658's TWO orbit-dust loops (aiStyle-128, STAGED -
/// the d13 machine's skip). Each: 2 iterations, a Next(10)==0 gate; the
/// spin = UnitY.RotatedBy(i·π) — the FIRST loop additionally
/// .RotatedBy(rotation), the second does NOT (the C# asymmetry); dust 267
/// at Centre, 0×0, alpha 225, Color.White, scale 1.5; noGravity, noLight,
/// scale = Opacity·localAI[0] (the caller passes the product), position =
/// Centre, velocity = spin·2.5.
pub(crate) fn style128_sandnado_orbits_658(
    p: &Projectile,
    world: &World,
    d: &mut ProjDust,
    opacity_x_local0: f32,
) {
    let (cx, cy) = p.center();
    let center = Vec2::new(cx, cy);
    for i in 0..2 {
        if d.rng.next_range(0, 10) == 0 {
            // `:36156` — `(float)num964 * (float)Math.PI` is FLOAT math.
            let spin = crate::bow_launch::rotated_by(
                crate::bow_launch::rotated_by(
                    Vec2::Y,
                    (i as f32 * std::f32::consts::PI) as f64,
                ),
                p.rot as f64,
            );
            let idx = d.new_dust(world, center, 0, 0, 267, 0.0, 0.0, 225, Color::WHITE, 1.5);
            let dust = d.pool.slot_mut(idx);
            dust.no_gravity = true;
            dust.no_light = true;
            dust.scale = opacity_x_local0;
            dust.position = center;
            dust.velocity = spin * 2.5;
        }
    }
    for i in 0..2 {
        if d.rng.next_range(0, 10) == 0 {
            // `:36169` — same float multiply, NO rotation spin.
            let spin = crate::bow_launch::rotated_by(
                Vec2::Y,
                (i as f32 * std::f32::consts::PI) as f64,
            );
            let idx = d.new_dust(world, center, 0, 0, 267, 0.0, 0.0, 225, Color::WHITE, 1.5);
            let dust = d.pool.slot_mut(idx);
            dust.no_gravity = true;
            dust.no_light = true;
            dust.scale = opacity_x_local0;
            dust.position = center;
            dust.velocity = spin * 2.5;
        }
    }
}

/// `:37027-37043` — the 672 DD2ElderWins' destruction motes (aiStyle-132,
/// STAGED — the d14 `ai_elder_wins` machine's skip). The caller gates
/// `localAI[1] >= 1`; count = `1 + (int)(0 − vel.Y)` (the C# int cast
/// truncates toward zero). Per iteration: the Next(2)==0 gate; rise =
/// NextFloat·(−vel.Y); X = NextFloat·0.1 − 0.05 then += sin((pos.Y+rise)·
/// 0.01 + 2π·(Next(3)/3.0))·0.5 (the float multiply BEFORE the double
/// widen, the integer Next(3) over the double 3.0); X = Lerp(NextFloat −
/// 0.5, X, Clamp(−vel.Y, 0, 1)); Y = 0.5 − |X|; ×(100,50); Y += rise;
/// NewDustPerfect type 27 at Centre+point, velocity Zero, alpha 0,
/// `Color.White * 0.1` = (25,25,25,25) (the XNA byte multiply), scale 1.1;
/// then velocity.Y = NextFloat·2, fadeIn 0.1.
///
/// WIRED: the live `ai_elder_wins` in `projectile.rs` calls this emitter in
/// its `localAI[1] >= 1` branch (F059 c2025 wired).
pub(crate) fn style132_elder_wins_motes_672(p: &Projectile, world: &World, d: &mut ProjDust) {
    let (cx, cy) = p.center();
    let count = 1 + (0.0 - p.vel.y) as i32;
    for _ in 0..count {
        if d.rng.next_range(0, 2) == 0 {
            let rise = d.rng.next_float() * (0.0 - p.vel.y);
            let mut x = d.rng.next_float() * 0.1 - 0.05;
            let phase = d.rng.next_range(0, 3) as f64 / 3.0;
            x += (((p.pos.y + rise) * 0.01) as f64 + 6.2831854820251465 * phase).sin() as f32 * 0.5;
            let amount = (0.0 - p.vel.y).clamp(0.0, 1.0);
            x = math_lerp(d.rng.next_float() - 0.5, x, amount);
            let mut point = Vec2::new(x, 0.5 - x.abs());
            point *= Vec2::new(100.0, 50.0);
            point.y += rise;
            let idx = d.new_dust_perfect(
                world,
                Vec2::new(cx, cy) + point,
                27,
                Some(Vec2::ZERO),
                0,
                Color::new(25, 25, 25, 25),
                1.1,
            );
            let dust = d.pool.slot_mut(idx);
            dust.velocity.y = d.rng.next_float() * 2.0;
            dust.fade_in = 0.1;
        }
    }
}

// ---------------------------------------------------------------------------
// W4-d53 — the projectile-TICK dust lanes (the first ~40 sites,
// Projectile.cs:16851-22161: the arrow trail / Vortex-bolt trail /
// enchantment visuals + the wet-splash family). UNIONED into this module
// at the batch-F integration (research/131 §8.3 step 9: the d53×e3
// fn-name sets are DISJOINT; one file, two lanes). The d53 drain half
// snapshots via `DustBurst`/`EnchantmentBurst` and replays through
// `drain(app, b)` on the UpdateProjectiles stream.
// ---------------------------------------------------------------------------

/// `ProjectileID.Sets` stand-in: the kinds whose `SetDefaults` arm writes
/// `noEnchantmentVisuals = true` (`Projectile.cs:2717/3181/3194/4384/4845/
/// 4869/5803/6222/6623/7213/7427/7444/7562/7758/8926/9065/9288/10335/10393/
/// 10631/10651` — types 181/228/229/344/399/401/504/566/611/669/697/698/709/
/// 732/933/954/979/1100/1108/1128/1129) plus the WHOLE shared arms
/// `type >= 400 && type <= 402` (`:4847-4870`, so 400/401/402) and
/// `type >= 1107 && type <= 1109` (`:10371-10394`, so 1107/1108/1109) — the
/// flag sits on the outer arm, not on the per-type `if`. The `Update` gate
/// (`:16733-16736`) skips the whole visuals call for them.
pub(crate) fn no_enchantment_visuals(kind: u16) -> bool {
    matches!(
        kind,
        181 | 228 | 229 | 344 | 399 | 400 | 401 | 402 | 504 | 566 | 611 | 669 | 697 | 698 | 709
            | 732 | 933 | 954 | 979 | 1100 | 1107 | 1108 | 1109 | 1128 | 1129
    )
}

/// The kinds whose `SetDefaults` arm writes `noEnchantments = true`
/// (`Projectile.cs:5597/10557/10677/10689` — types 480/1121/1131/1132).
/// Every `EmitEnchantmentVisualsAt` gate reads it.
fn no_enchantments(kind: u16) -> bool {
    matches!(kind, 480 | 1121 | 1131 | 1132)
}

/// The per-tick arrow-trail kinds (`Projectile.cs:17046-17088`): the
/// FireArrow 2 / hostile FlamingArrow 82, Frostburn 172, Cursed 103, Ichor
/// 278, Unholy 4 and Jester's 5. Every other kind draws nothing here.
pub(crate) fn arrow_trail_kind(kind: u16) -> bool {
    matches!(kind, 2 | 82 | 172 | 103 | 278 | 4 | 5)
}

/// One queued dust burst — the snapshot the tick takes at the C# read
/// moment; the drain replays the draws + post-arms on the
/// `UpdateProjectiles` stream.
pub(crate) enum DustBurst {
    /// `EmitEnchantmentVisualsAt` (`:17331-17481`) — the owner-flag snapshot.
    Enchantment(EnchantmentBurst),
    /// The per-tick arrow trail (`:17046-17088`).
    ArrowTrail { kind: u16, pos: Vec2, w: i32, h: i32, vel: Vec2 },
    /// The stationary Vortex-bolt 229 puff (`:17119-17127`; the 580 twin
    /// shares the body at `:17128-17136`).
    StationaryTrail { at: Vec2, rot: f32 },
    /// The Sword Beam's 30-puff impact burst (`:19823-19848`).
    SwordBeam { pos: Vec2, w: i32, h: i32 },
    /// The Light Disc's bounce sparks (`LightDisc_Bounce` `:20338-20350`):
    /// the hit point, the surface normal and the PRE-bounce velocity (the
    /// reflect reads it). Both callers (`:13032-13034` NPC-hit, `:19537` tile).
    LightDiscBounce { hit_point: Vec2, normal: Vec2, vel: Vec2 },
    /// W4-d53 batch 4 — the wet entry/exit splash (`:16851-17007`, the
    /// generic wet machine's edge): the slot position/box at the C# read
    /// moment, the entry flag and the resolved liquid kind. The case-19
    /// sound replays inside [`drain`] interleaved with the dust draws at the
    /// C# edge position (c26824/c26825: shimmer per iteration, the rest
    /// after the ten dusts — `Projectile.cs:16859-16908` / `:16941-16994`).
    WetSplash { pos: Vec2, w: i32, h: i32, entry: bool, kind: SplashKind },
}

/// The enchantment-visuals snapshot — everything `EmitEnchantmentVisualsAt`
/// reads off the projectile + `Main.player[owner]` at the `:16735` call
/// moment (PRE-AI: the C# runs the visuals before the AI dispatch).
#[derive(Clone, Copy, Debug)]
pub(crate) struct EnchantmentBurst {
    /// The emit box — the plain position/width/height
    /// (`UpdateEnchantmentVisuals` `:17307-17309`), or the whip-tip box
    /// (`:17322-17323`).
    pub pos: Vec2,
    /// The projectile's own `position` (`Projectile.cs:17466` reads it for
    /// the enchant-7 gore, not the whip-tip box).
    pub origin: Vec2,
    pub w: i32,
    pub h: i32,
    pub vel: Vec2,
    pub direction: i32,
    pub extra_updates: i32,
    pub melee: bool,
    pub ranged: bool,
    pub friendly: bool,
    pub hostile: bool,
    pub is_whip: bool,
    pub no_enchant: bool,
    pub frost_burn: bool,
    pub magma_stone: bool,
    pub mount_active: bool,
    pub mount_kind: i32,
    pub melee_enchant: u8,
}

/// `Main.player[owner]`'s enchantment-visual flags
/// (`Projectile.cs:17333-17352`): the owner's own state, never another
/// player's. Local owners snapshot the live `Player`; a remote owner derives
/// them from the synced `PlayerNet` (buffs + equipped armor/accessories +
/// mount).
#[derive(Clone, Copy, Debug)]
pub(crate) struct EnchantOwnerFlags {
    pub frost_burn: bool,
    pub magma_stone: bool,
    pub mount_active: bool,
    pub mount_kind: i32,
    pub melee_enchant: u8,
    pub whip_range_multiplier: f32,
    pub center: Option<(f32, f32)>,
    /// A04-0065 — `Main.player[owner].setApprenticeT3` (Apprentice Tier 3
    /// armor set 3874/3875/3876, `ArmorSetBonuses.cs:99-104`). The owner's
    /// flag, read by the 664/666/668/706 Kill arms (`Projectile.cs:73085`).
    pub set_apprentice_t3: bool,
    /// A04-0127 — `Main.player[owner].setSquireT2` (`ArmorSetBonuses.cs:68-72`
    /// Squire T2 3800/3801/3802; its T3 upgrade 3871/3872/3873 also sets it,
    /// `:92-97`), read by the 680 Brand of the Inferno's
    /// `SetDefaultsFromSpawnValues` arm (`Projectile.cs:22157-22162`).
    pub squire_t2: bool,
}

impl Default for EnchantOwnerFlags {
    fn default() -> Self {
        Self {
            frost_burn: false,
            magma_stone: false,
            mount_active: false,
            mount_kind: 0,
            melee_enchant: 0,
            whip_range_multiplier: 1.0,
            center: None,
            set_apprentice_t3: false,
            squire_t2: false,
        }
    }
}

impl EnchantOwnerFlags {
    pub(crate) fn of_player(pl: &crate::player::Player) -> Self {
        let (cx, cy) = pl.center();
        Self {
            frost_burn: pl.frost_burn,
            magma_stone: pl.magma_stone,
            mount_active: pl.mount.is_active(),
            mount_kind: pl.mount.kind(),
            melee_enchant: pl.melee_enchant,
            whip_range_multiplier: pl.whip_range_multiplier,
            center: Some((cx, cy)),
            set_apprentice_t3: pl.set_apprentice_t3,
            squire_t2: pl.set_squire_t2,
        }
    }

    /// Derive the same flags from a remote peer's synced state (`Main.player
    /// [owner]` on the host/client): Frost armor set (684/685/686), the
    /// Magma Stone accessories (1322/1343/6178), the melee-imbue buffs
    /// (71/73-79) and the mount type (`Player.mount.Type`).
    pub(crate) fn of_net(peer: &crate::net::PlayerNet) -> Self {
        const ARMOR_0: i16 = 59;
        const LOADOUT_ARMOR_0: i16 = 900;
        const LOADOUT_STRIDE: i16 = 30;
        let equipped = |s: i16| -> i16 {
            let worn = peer
                .inventory
                .get(&(ARMOR_0 + s))
                .filter(|it| it.kind > 0 && it.stack > 0)
                .map(|it| it.kind);
            worn.or_else(|| {
                (0..3i16).find_map(|i| {
                    peer.inventory
                        .get(&(LOADOUT_ARMOR_0 + i * LOADOUT_STRIDE + s))
                        .filter(|it| it.favorited && it.kind > 0 && it.stack > 0)
                        .map(|it| it.kind)
                })
            })
            .unwrap_or(0)
        };
        let (head, body, legs) = (equipped(0), equipped(1), equipped(2));
        let frost_burn = head == 684 && body == 685 && legs == 686;
        // A04-0065 — `Benefits.ApprenticeTier3` (`ArmorSetBonuses.cs:99-104`,
        // 3874/3875/3876) sets `setApprenticeT3` + `setApprenticeT2`.
        let set_apprentice_t3 = head == 3874 && body == 3875 && legs == 3876;
        // A04-0127 — `Benefits.SquireTier2` (3800/3801/3802) and its T3
        // upgrade (3871/3872/3873, also sets `setSquireT2`,
        // `ArmorSetBonuses.cs:68-72`/`:92-97`).
        let squire_t2 = matches!((head, body, legs), (3800, 3801, 3802) | (3871, 3872, 3873));
        let magma_stone = (3i16..10).any(|s| matches!(equipped(s), 1322 | 1343 | 6178));
        let mut melee_enchant = 0u8;
        for b in &peer.buffs {
            if !peer.has_live_buff(*b) {
                continue;
            }
            let e = match *b {
                71 => 1,
                73 => 2,
                74 => 3,
                75 => 4,
                76 => 5,
                77 => 6,
                78 => 7,
                79 => 8,
                _ => continue,
            };
            melee_enchant = e;
            // A04-0164 / `Player.cs:12088-12119` — the C# loop walks every
            // buff slot in ascending order and the LAST assignment wins.
        }
        let (x, y, w, h) = peer.hitbox();
        Self {
            frost_burn,
            magma_stone,
            mount_active: peer.mount_type != 0,
            mount_kind: peer.mount_type as i32,
            melee_enchant,
            whip_range_multiplier: 1.0,
            center: Some((x as f32 + w as f32 * 0.5, y as f32 + h as f32 * 0.5)),
            set_apprentice_t3,
            squire_t2,
        }
    }
}

/// A04-0165 / `Projectile.cs:49164` — the whip-curve anchor for
/// `UpdateEnchantmentVisuals`'s `FillWhipControlPoints` (`:17320-17322`):
/// the live owner's `GetArmPosition()`, falling back to the supplied centre
/// tuple when no live player resolves (pool-only callers / remote snapshots).
pub(crate) fn enchant_owner_arm(
    player: Option<&crate::player::Player>,
    fallback_center: Option<(f32, f32)>,
) -> Option<(f32, f32)> {
    player
        .map(|pl| {
            let arm = crate::projectile_ai_kites::get_arm_position(
                pl,
                pl.item_animation_active as i32,
            );
            (arm.x, arm.y)
        })
        .or(fallback_center)
}

/// `EmitEnchantmentVisualsAt`'s owner-flag gates (`Projectile.cs:17334-17377`)
/// with no RNG: when every leading flag check fails the C# does no box/dust
/// work at all. C0422/C0423 — lets [`enchantment_burst`] return before
/// allocating anything in the common no-enchant case.
fn enchantment_flags_active(p: &Projectile, flags: &EnchantOwnerFlags) -> bool {
    let no_enchant = no_enchantments(p.kind);
    let is_whip = tr_core::whip::is_whip(p.kind);
    let frost_burn = flags.frost_burn
        && (p.melee || p.ranged)
        && p.friendly
        && !p.hostile
        && !no_enchant;
    let magma_stone = p.melee && flags.magma_stone && !no_enchant;
    let mount = flags.mount_active
        && matches!(flags.mount_kind, 62 | 63 | 64 | 65)
        && (p.melee || p.ranged)
        && p.friendly
        && !p.hostile
        && !no_enchant;
    let imbue = (p.melee || is_whip) && flags.melee_enchant != 0 && !no_enchant;
    frost_burn || magma_stone || mount || imbue
}

/// `UpdateEnchantmentVisuals` (`:17301-17329`) + the owner reads: build the
/// emit box(es) and snapshot the flags. The aiStyle-190/191 ring arm
/// (`:17310-17316`, W4-d53 batch 3 — d19 landed the 190 rows/machine)
/// emits TWO boxes: `num` walks −π/4 → +π/4 by π/2, each a
/// `Utils.CenteredRectangle(Center + (rotation+num).ToRotationVector2() *
/// 70·scale, (60·scale, 60·scale))` whose TopLeft/Width/Height feed
/// `EmitEnchantmentVisualsAt`. The whip arm fills the control-point curve
/// anchored on `owner.GetArmPosition()` (`:49164`, A04-0165) and centres the
/// box on its TIP (`:17320-17323`); every other kind the plain box. Called at
/// the sub-step head, ahead of the minion block + AI, exactly as the C# orders
/// it. Returns one burst per emit call; no owner enchant flag active → an
/// empty Vec with zero heap allocations (C0422/C0423).
pub(crate) fn enchantment_burst(
    p: &Projectile,
    flags: &EnchantOwnerFlags,
    owner_arm: Option<(f32, f32)>,
) -> Vec<DustBurst> {
    if !enchantment_flags_active(p, flags) {
        return Vec::new();
    }
    let (w, h) = (p.w as i32, p.h as i32);
    let ai_style = crate::projectile::proj_data(p.kind).map_or(255, |d| d.ai_style);
    let is_whip = tr_core::whip::is_whip(p.kind);
    let no_enchant = no_enchantments(p.kind);
    let make = |pos: Vec2, bw: i32, bh: i32| {
        DustBurst::Enchantment(EnchantmentBurst {
            pos,
            origin: p.pos,
            w: bw,
            h: bh,
            vel: p.vel,
            direction: p.direction,
            extra_updates: p.extra_updates as i32,
            melee: p.melee,
            ranged: p.ranged,
            friendly: p.friendly,
            hostile: p.hostile,
            is_whip,
            no_enchant,
            frost_burn: flags.frost_burn,
            magma_stone: flags.magma_stone,
            mount_active: flags.mount_active,
            mount_kind: flags.mount_kind,
            melee_enchant: flags.melee_enchant,
        })
    };
    if ai_style == 190 || ai_style == 191 {
        // `:17312-17315` — the two ring rectangles (the C# float loop's
        // −π/4 and +π/4 steps; the third comparison π/4+π/2 > π/4 exits).
        let (cx, cy) = p.center();
        let center = Vec2::new(cx, cy);
        let side = 60.0 * p.scale;
        let mut out = Vec::with_capacity(2);
        for num in [-std::f32::consts::FRAC_PI_4, std::f32::consts::FRAC_PI_4] {
            let angle = p.rot + num;
            // `ToRotationVector2` (`Utils.cs:1665-1668`) — f64 cos/sin
            // of the widened float, cast back.
            let dir = Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32);
            let c = center + dir * 70.0 * p.scale;
            // `Utils.CenteredRectangle` (`Utils.cs`) — the (int)
            // truncating casts on the top-left AND the size.
            let x = (c.x - side / 2.0) as i32;
            let y = (c.y - side / 2.0) as i32;
            out.push(make(Vec2::new(x as f32, y as f32), side as i32, side as i32));
        }
        out
    } else if is_whip {
        match p.whip_settings {
            Some(settings) => {
                // `FillWhipControlPoints(this, list)` (`:17321-17322`) — the
                // DEFAULT args: getActualCollisionPoints false, frameOffset
                // 0 (the damage walk's `true` sweep is a different call).
                // A04-0165 — the owner arm (`enchant_owner_arm`), not centre.
                let arm = owner_arm
                    .map(|(x, y)| Vec2::new(x, y))
                    .unwrap_or(p.pos + Vec2::new(p.w * 0.5, p.h * 0.5));
                let inputs = tr_core::whip::WhipCurveInputs {
                    kind: p.kind,
                    ai0: p.ai[0],
                    frame_offset: 0,
                    ai1: p.ai[1],
                    ai2: p.ai[2],
                    sprite_direction: p.sprite_direction,
                    rotation: p.rot,
                    arm_position: arm,
                    held_use_animation: p.whip_use_animation,
                    whip_range_multiplier: flags.whip_range_multiplier,
                    velocity_len: p.vel.length(),
                    get_actual_collision_points: false,
                };
                let pts = tr_core::whip::fill_whip_control_points(&inputs, &settings);
                let tip = pts.last().copied().unwrap_or(p.pos);
                // `:17323` — `(vector.X - width/2, vector.Y - height/2)`,
                // the C# int division.
                vec![make(
                    Vec2::new(tip.x - (w / 2) as f32, tip.y - (h / 2) as f32),
                    w,
                    h,
                )]
            }
            // No settings (a non-spawned whip in a pool test): the plain box.
            None => vec![make(p.pos, w, h)],
        }
    } else {
        vec![make(p.pos, w, h)]
    }
}

/// Emit a pre-AI enchantment snapshot inline on the live pass
/// (`Projectile.cs:16733-16736`): the C# `UpdateEnchantmentVisuals` draws on
/// `Main.rand` BEFORE the minion block/AI, so the calls must not be deferred to
/// the pass tail.
pub(crate) fn emit_enchantment_live(
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    mut gore: Option<&mut tr_core::gore::GorePool>,
    bursts: &[DustBurst],
) {
    for burst in bursts {
        if let DustBurst::Enchantment(e) = burst {
            enchantment_visuals(rng, dust, ctx, world, e, gore.as_deref_mut());
        }
    }
}

/// One `Dust.NewDust` on the caller's stream, returning the slot index (the
/// sentinel included — the C# writes `Main.dust[6000]` on a refusal).
#[allow(clippy::too_many_arguments)]
fn nd(
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
    w: i32,
    h: i32,
    ty: i32,
    sx: f32,
    sy: f32,
    alpha: i32,
    color: Color,
    scale: f32,
) -> usize {
    dust.new_dust(
        &mut ProjDustRng(rng),
        ctx,
        world,
        pos,
        w,
        h,
        ty,
        sx,
        sy,
        alpha,
        color,
        scale,
    )
}

/// XNA `Color.Lerp` (`MonoGame Color.cs`): `MathHelper.Lerp` per channel
/// (`a + (b - a) * t`), then the ctor's truncating `(byte)` cast — the
/// `dust_table::lerp_color` shape.
fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let ch = |x: u8, y: u8| {
        let (x, y) = (x as f32, y as f32);
        (x + (y - x) * t) as u8
    };
    Color::new(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b), ch(a.a, b.a))
}

/// The App-facing drain: replay one queued burst on the live pool + the
/// `UpdateProjectiles` stream (the `player_dust::drain_*` shape). The wet
/// splash resolves `Main.waterStyle` from the pool's per-tick feed.
///
/// c26824/c26825 — the wet edge's case-19 sound play is NOT a separate
/// pass-tail queue any more: it replays here interleaved with the edge's
/// dust at the C# position, which draws EVERY dust first and only then
/// spends the sound's one pitch draw: shimmer inside each iteration
/// (`Projectile.cs:16859-16882` entry / `:16941-16964` exit — `NewDust`,
/// `Next(6)` colour, `PlaySound(19, ..., 4|5)`), honey/water/lava once
/// after the ten dusts (`:16886-16908` / `:16966-16994`).
pub(crate) fn drain(app: &mut App, b: DustBurst) {
    let ctx = app.spawn_ctx();
    let water_style = app.projectiles.water_style();
    let rng = app.rngs.stream(crate::app::RngKey::UpdateProjectiles);
    // W4-g16 — the enchant-7 gore body (`:17463-17472`) spawns into the live
    // pool here (the pass restored `app.gore` before the drain); the pure
    // `drain_burst` replay keeps the census draws only.
    if let DustBurst::Enchantment(e) = b {
        enchantment_visuals(rng, &mut app.dust, &ctx, &app.world, &e, Some(&mut app.gore));
        return;
    }
    if let DustBurst::WetSplash { pos, w, h, entry, kind } = b {
        // The machine's style pick: shimmer entry 4 / exit 5, the rest the
        // int overload's default style 1 (`SoundEngine.cs:102`).
        let style = match kind {
            SplashKind::Shimmer => {
                if entry { 4 } else { 5 }
            }
            _ => 1,
        };
        let sx = pos.x as i32 as f32;
        let sy = pos.y as i32 as f32;
        let shimmer = matches!(kind, SplashKind::Shimmer);
        for _ in 0..10 {
            wet_splash_one(rng, &mut app.dust, &ctx, &app.world, pos, w, h, entry, kind, water_style);
            if shimmer {
                app.audio.play_splash_sound(style, sx, sy, rng);
            }
        }
        if !shimmer {
            app.audio.play_splash_sound(style, sx, sy, rng);
        }
        return;
    }
    drain_burst(rng, &mut app.dust, &ctx, &app.world, water_style, b);
}

/// The pure replay — the witnesses call this on a scratch pool (the d52
/// convention), the live pass through [`drain`]. `water_style` feeds only
/// the wet-splash water arm's `dustWater()` pick (every other burst ignores
/// it, so the batch-1/2 witnesses pass 0).
pub(crate) fn drain_burst(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    water_style: i32,
    b: DustBurst,
) {
    match b {
        DustBurst::Enchantment(e) => enchantment_visuals(rng, dust, ctx, world, &e, None),
        DustBurst::ArrowTrail { kind, pos, w, h, vel } => {
            arrow_trail(rng, dust, ctx, world, kind, pos, w, h, vel)
        }
        DustBurst::StationaryTrail { at, rot } => stationary_trail(rng, dust, ctx, world, at, rot),
        DustBurst::SwordBeam { pos, w, h } => sword_beam_burst(rng, dust, ctx, world, pos, w, h),
        DustBurst::LightDiscBounce { hit_point, normal, vel } => {
            light_disc_bounce(rng, dust, ctx, world, hit_point, normal, vel)
        }
        DustBurst::WetSplash { pos, w, h, entry, kind } => {
            wet_splash(rng, dust, ctx, world, pos, w, h, entry, kind, water_style)
        }
    }
}

/// The four shimmer-palette colours the `Next(6)` switch picks
/// (`Projectile.cs:16856-16870` entry / `:16938-16952` exit): cases 0/1/2
/// the three bright tints, the default (3/4/5) the lavender. The g15
/// `item_dust::shimmer_palette` mirror.
fn shimmer_palette(roll: i32) -> Color {
    match roll {
        0 => Color::new(255, 255, 210, 255),
        1 => Color::new(190, 245, 255, 255),
        2 => Color::new(255, 150, 255, 255),
        _ => Color::new(190, 175, 255, 255),
    }
}

/// One wet entry/exit splash burst (`Projectile.cs:16843-16996`) — the 8
/// census sites (16851/16878/16891/16905 entry, 16933/16960/16973/16987
/// exit). TEN dust per arm; the box `(pos.X - 6, pos.Y + height/2 - 8)`
/// with `width + 12, 24` — EXCEPT the exit WATER arm (`:16973`) which drops
/// the `- 8` (the C#'s own asymmetry, kept verbatim, the item `:1011`
/// mirror). Post-arms per kind: shimmer vy −4 / ×2.5 vx / scale 1.3 /
/// noGravity / the `Next(6)` colour (NO alpha write); honey vy −1 / ×2.5 /
/// 1.3 / alpha 100 / noGravity; water vy −4 / ×2.5 / 1.3 / alpha 100 /
/// noGravity; lava vy −1.5 / ×2.5 / 1.3 / alpha 100 / noGravity. The
/// case-19 SOUND replays in [`drain`] interleaved with these dust draws
/// (c26824/c26825: shimmer inside each iteration, the rest after the ten —
/// `Projectile.cs:16859-16908` / `:16941-16994`).
#[allow(clippy::too_many_arguments)]
fn wet_splash(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
    w: i32,
    h: i32,
    entry: bool,
    kind: SplashKind,
    water_style: i32,
) {
    for _ in 0..10 {
        wet_splash_one(rng, dust, ctx, world, pos, w, h, entry, kind, water_style);
    }
}

/// One of the ten wet-edge dusts — the per-iteration body of [`wet_splash`],
/// split out so [`drain`] can place the shimmer arm's per-dust
/// `PlaySound(19, ..., 4|5)` pitch draw inside the loop exactly as the C#
/// edge does (`Projectile.cs:16859-16882` entry / `:16941-16964` exit).
#[allow(clippy::too_many_arguments)]
fn wet_splash_one(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
    w: i32,
    h: i32,
    entry: bool,
    kind: SplashKind,
    water_style: i32,
) {
    // The common box (`:16851` etc.); the exit-water arm overrides the y.
    let mut at = Vec2::new(pos.x - 6.0, pos.y + (h / 2) as f32 - 8.0);
    let (bw, bh) = (w + 12, 24);
    match kind {
        SplashKind::Shimmer => {
            // `:16849-16872` entry / `:16931-16954` exit — 10 × type 308.
            let idx = nd(rng, dust, ctx, world, at, bw, bh, 308, 0.0, 0.0, 0, Color::default(), 1.0);
            let d = dust.slot_mut(idx);
            d.velocity.y -= 4.0;
            d.velocity.x *= 2.5;
            d.scale = 1.3;
            d.no_gravity = true;
            // `:16856`/`:16938` — the colour draw AFTER the spawn.
            let roll = rng.next_max(6);
            dust.slot_mut(idx).color = shimmer_palette(roll);
        }
        SplashKind::Honey => {
            // `:16876-16885` entry / `:16958-16967` exit — 10 × type 152.
            let idx = nd(rng, dust, ctx, world, at, bw, bh, 152, 0.0, 0.0, 0, Color::default(), 1.0);
            let d = dust.slot_mut(idx);
            d.velocity.y -= 1.0;
            d.velocity.x *= 2.5;
            d.scale = 1.3;
            d.alpha = 100;
            d.no_gravity = true;
        }
        SplashKind::Water => {
            // `:16889-16898` entry / `:16971-16980` exit — 10 × dustWater().
            // The EXIT arm's box drops the `- 8` (`:16973`).
            if !entry {
                at = Vec2::new(pos.x - 6.0, pos.y + (h / 2) as f32);
            }
            let ty = tr_core::particles::dust_water(water_style);
            let idx = nd(rng, dust, ctx, world, at, bw, bh, ty, 0.0, 0.0, 0, Color::default(), 1.0);
            let d = dust.slot_mut(idx);
            d.velocity.y -= 4.0;
            d.velocity.x *= 2.5;
            d.scale = 1.3;
            d.alpha = 100;
            d.no_gravity = true;
        }
        SplashKind::Lava => {
            // `:16903-16912` entry / `:16985-16994` exit — 10 × type 35.
            let idx = nd(rng, dust, ctx, world, at, bw, bh, 35, 0.0, 0.0, 0, Color::default(), 1.0);
            let d = dust.slot_mut(idx);
            d.velocity.y -= 1.5;
            d.velocity.x *= 2.5;
            d.scale = 1.3;
            d.alpha = 100;
            d.no_gravity = true;
        }
    }
}

/// The Sword Beam's impact burst (`Projectile.cs:19823-19848`): 30 type-64
/// puffs at the impact position, box = the beam's own, alpha 100,
/// `Color.White`, scale 1.8; each noGravity + `velocity *= Next(1,7)` (the
/// kick draw rides AFTER the pool's own rolls). Type 64 is in the `:221-226`
/// tweak family (one extra `Next(-10,6)` per dust).
fn sword_beam_burst(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
    w: i32,
    h: i32,
) {
    for _ in 0..30 {
        let idx = nd(rng, dust, ctx, world, pos, w, h, 64, 0.0, 0.0, 100, Color::WHITE, 1.8);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= rng.next_range(1, 7) as f32;
    }
}

/// Live inline replay of [`sword_beam_burst`] on the machine's `DropRng`
/// stream (`Projectile.cs:19829-19834`): called directly from `unholy_step`
/// at the Sword Beam's bounce point (before the next projectile slot), the
/// same 30 × (6 NewDust internals + the type-64 `Next(-10,6)` tweak +
/// `Next(1,7)` speed kick) draw order as the pooled replay.
pub(crate) fn sword_beam_burst_live(
    rng: &mut dyn tr_core::loot::DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
    w: i32,
    h: i32,
) {
    for _ in 0..30 {
        let idx = dust.new_dust(
            &mut crate::projectile_trail_dust::DustDraw(rng),
            ctx,
            world,
            pos,
            w,
            h,
            64,
            0.0,
            0.0,
            100,
            Color::WHITE,
            1.8,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= rng.next_range(1, 7) as f32;
    }
}

/// `Vector2.Reflect(vector, normal)` (XNA): `vector - 2 * Dot(vector, normal)
/// * normal` — NO normalization (the C# passes the raw normal).
fn reflect(v: Vec2, n: Vec2) -> Vec2 {
    v - 2.0 * v.dot(n) * n
}

/// `LightDisc_Bounce` (`Projectile.cs:20338-20350`): the reflected velocity
/// `spinningpoint = Reflect(velocity, normal)`, then 4 iterations — each a
/// type-306 `NewDustPerfect` at the hit point whose velocity is the
/// spinningpoint rotated by `π/4 * NextFloatDirection()`, then `* 0.6f`,
/// then `* NextFloat()` (alpha 200, scale 1.6), the colour a
/// `NextFloat`-lerp of (219,253,0)→Cyan; then a `CloneDust` (a fresh
/// `NewDust` of the source's type/position) overwritten White / scale 1 /
/// alpha 50. The draw order per iteration: NextFloatDirection (1),
/// NextFloat (1), the Perfect's NewDust (6), the colour NextFloat (1), the
/// CloneDust's NewDust (6) = 15.
fn light_disc_bounce(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    hit_point: Vec2,
    normal: Vec2,
    vel: Vec2,
) {
    let spinningpoint = reflect(vel, normal);
    for _ in 0..4 {
        // `:20343` — the rotate angle (NextFloatDirection) THEN the radius
        // scale (NextFloat), both argument draws ahead of the NewDust.
        let angle = std::f32::consts::FRAC_PI_4 * rng.next_float_direction();
        let v = crate::bow_launch::rotated_by(spinningpoint, angle as f64) * 0.6f32
            * rng.next_float();
        let idx = dust.new_dust_perfect(
            rng, ctx, world, hit_point, 306, Some(v), 200, Color::default(), 1.6,
        );
        // `:20344` — the colour lerp draw, then the write.
        let t = rng.next_float();
        dust.slot_mut(idx).color =
            lerp_color(Color::new(219, 253, 0, 255), Color::new(0, 255, 255, 255), t);
        // `:20345-20348` — the CloneDust (a fresh NewDust + the field copy),
        // then the White / scale-1 / alpha-50 overwrite.
        let clone = dust.clone_dust(rng, ctx, world, idx);
        let c = dust.slot_mut(clone);
        c.color = Color::WHITE;
        c.scale = 1.0;
        c.alpha = 50;
    }
}

/// The same `LightDisc_Bounce` (`Projectile.cs:20338-20350`) body on the
/// pass's `&mut dyn DropRng` stream: the `HandleMovement` tile-bounce arm
/// (`Projectile.cs:19533-19537`) calls it inline, at the disc's position in
/// the update order. `DustPool`'s generic [`DustRng`] seam takes
/// [`ProjDustRng`] so the 15 draws per iteration are stream-identical.
pub(crate) fn light_disc_bounce_dyn(
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    hit_point: Vec2,
    normal: Vec2,
    vel: Vec2,
) {
    let spinningpoint = reflect(vel, normal);
    for _ in 0..4 {
        let angle = std::f32::consts::FRAC_PI_4 * rng.next_float_direction();
        let v = crate::bow_launch::rotated_by(spinningpoint, angle as f64) * 0.6f32
            * rng.next_float();
        let idx = dust.new_dust_perfect(
            &mut ProjDustRng(&mut *rng),
            ctx,
            world,
            hit_point,
            306,
            Some(v),
            200,
            Color::default(),
            1.6,
        );
        let t = rng.next_float();
        dust.slot_mut(idx).color =
            lerp_color(Color::new(219, 253, 0, 255), Color::new(0, 255, 255, 255), t);
        let clone = dust.clone_dust(&mut ProjDustRng(&mut *rng), ctx, world, idx);
        let c = dust.slot_mut(clone);
        c.color = Color::WHITE;
        c.scale = 1.0;
        c.alpha = 50;
    }
}

/// The per-tick arrow trail (`Projectile.cs:17046-17088`): the per-kind
/// `NewDust` at the POST-movement position, box = the projectile's own.
/// 2/82 type 6, 172 type 135, 103 type 75 + the `Next(2)` noGravity/scale×2
/// arm, 278 type 169 + the `Next(2)` noGravity/scale×1.5 arm, 4 the
/// `Next(5)`-gated type 14 (alpha 150, scale 1.1), 5 the `Next(3)` type pick
/// (15/57/58) at half velocity (alpha 150, scale 1.2).
fn arrow_trail(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    kind: u16,
    pos: Vec2,
    w: i32,
    h: i32,
    vel: Vec2,
) {
    match kind {
        // `:17046-17049` — the FireArrow pair, type 6.
        2 | 82 => {
            nd(rng, dust, ctx, world, pos, w, h, 6, 0.0, 0.0, 100, Color::default(), 1.0);
        }
        // `:17050-17053` — the Frostburn Arrow, type 135.
        172 => {
            nd(rng, dust, ctx, world, pos, w, h, 135, 0.0, 0.0, 100, Color::default(), 1.0);
        }
        // `:17054-17062` — the Cursed Arrow, type 75 + the 1-in-2 lift.
        103 => {
            let idx = nd(rng, dust, ctx, world, pos, w, h, 75, 0.0, 0.0, 100, Color::default(), 1.0);
            if rng.next_max(2) == 0 {
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.scale *= 2.0;
            }
        }
        // `:17063-17071` — the Ichor Arrow, type 169 + the 1-in-2 lift.
        278 => {
            let idx = nd(rng, dust, ctx, world, pos, w, h, 169, 0.0, 0.0, 100, Color::default(), 1.0);
            if rng.next_max(2) == 0 {
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.scale *= 1.5;
            }
        }
        // `:17072-17078` — the Unholy Arrow, the 1-in-5 type-14 gate.
        4 => {
            if rng.next_max(5) == 0 {
                nd(rng, dust, ctx, world, pos, w, h, 14, 0.0, 0.0, 150, Color::default(), 1.1);
            }
        }
        // `:17079-17088` — the Jester's Arrow: the `Next(3)` type pick feeds
        // the NewDust Type argument (the draw runs BEFORE the pool's own).
        5 => {
            let ty = match rng.next_max(3) {
                0 => 15,
                1 => 57,
                _ => 58,
            };
            nd(rng, dust, ctx, world, pos, w, h, ty, vel.x * 0.5, vel.y * 0.5, 150, Color::default(), 1.2);
        }
        _ => {}
    }
}

/// The stationary Vortex-bolt trail (`Projectile.cs:17119-17127`, site
/// 17122): while `velocity == Zero` at the mode-1 history shift, one type-229
/// puff at the OLDEST ring entry — the angle = `rotation + π/2 ± π/2` (the
/// `Next(2)` sign), the radius `NextDouble()*2 + 2`, then noGravity +
/// scale 1.7. The 580 twin (`:17128-17136`, W4-d53 batch 3) shares this
/// body verbatim — the kind never enters the burst.
fn stationary_trail(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    at: Vec2,
    rot: f32,
) {
    // `:17121` — the sign draw, then `:17122` the NextDouble radius:
    // `float num19 = (float)Main.rand.NextDouble() * 2f + 2f` — the cast to
    // f32 happens BEFORE the multiply/add.
    let sign = if rng.next_max(2) == 1 { -1.0f32 } else { 1.0 };
    let angle = rot + std::f32::consts::FRAC_PI_2 + sign * std::f32::consts::FRAC_PI_2;
    let r = (rng.next_double() as f32) * 2.0 + 2.0;
    let v = Vec2::new((angle as f64).cos() as f32 * r, (angle as f64).sin() as f32 * r);
    let idx = nd(rng, dust, ctx, world, at, 0, 0, 229, v.x, v.y, 0, Color::default(), 1.0);
    let d = dust.slot_mut(idx);
    d.no_gravity = true;
    d.scale = 1.7;
}

/// C0916 / `Projectile.cs:17367-17370` — the mount enchantment (306) puff
/// colour: `Color.Lerp(new Color(0.9f, 0.7f, 1f), White, t)` (or the
/// `(1f, 0.7f, 0.5f)` warm base for mounts 63/65). FNA's `Color(float)`
/// ctor uses banker's `Math.Round(v * 255)` — `chillet_base_color` gives
/// `(230,178,255)` / `(255,178,128)`, not the truncating `(229,…)`/`(…,127)`.
fn mount_enchant_color(mount_kind: i32, t: f32) -> Color {
    let base = crate::player_dust::chillet_base_color(mount_kind == 63 || mount_kind == 65);
    lerp_color(base, Color::WHITE, t)
}

/// `EmitEnchantmentVisualsAt` (`Projectile.cs:17331-17481`) — the owner-flag
/// dust chain, verbatim draw order. Every gate short-circuits exactly as the
/// C# `&&` does (a failed leading condition draws NOTHING).
fn enchantment_visuals(
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    e: &EnchantmentBurst,
    mut gore: Option<&mut tr_core::gore::GorePool>,
) {
    // `:17334-17340` — the Frost set's frostBurn trail (melee/ranged,
    // friendly, !hostile, !noEnchantments): the `Next(2*(1+extraUpdates))`
    // gate, type 135 at `vel*0.2 + dir*3` x.
    if e.frost_burn
        && (e.melee || e.ranged)
        && e.friendly
        && !e.hostile
        && !e.no_enchant
        && rng.next_max(2 * (1 + e.extra_updates)) == 0
    {
        let idx = nd(
            rng, dust, ctx, world, e.pos, e.w, e.h, 135,
            e.vel.x * 0.2 + e.direction as f32 * 3.0, e.vel.y * 0.2,
            100, Color::default(), 2.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 0.7;
        d.velocity.y -= 0.5;
    }
    // `:17341-17351` — the Magma Stone: melee + `Next(3) != 0`, type 6 at
    // the -4-inflated box, the `Next(2)` scale-1.5 arm, then ×2 velocity.
    if e.melee && e.magma_stone && !e.no_enchant && rng.next_max(3) != 0 {
        let idx = nd(
            rng, dust, ctx, world, e.pos - Vec2::splat(4.0), e.w + 8, e.h + 8, 6,
            e.vel.x * 0.2, e.vel.y * 0.2, 100, Color::default(), 2.0,
        );
        if rng.next_max(2) == 0 {
            dust.slot_mut(idx).scale = 1.5;
        }
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity.x *= 2.0;
        d.velocity.y *= 2.0;
    }
    // `:17352-17373` — the bee/hornet mounts (62-65): the AddLight is the
    // light-feed column (no RNG); the `Next(5)` gate opens the type-306
    // puff with the `Next(2)` scale-1.2 arm, ×0.2 velocity and the
    // `NextFloat`-cubed white lerp (the 63/65 orange hue).
    if e.mount_active
        && matches!(e.mount_kind, 62 | 63 | 64 | 65)
        && (e.melee || e.ranged)
        && e.friendly
        && !e.hostile
        && !e.no_enchant
    {
        if rng.next_max(5) == 0 {
            let idx = nd(
                rng, dust, ctx, world, e.pos - Vec2::splat(4.0), e.w + 8, e.h + 8, 306,
                e.vel.x * 0.2, e.vel.y * 0.2, 100, Color::default(), 1.0,
            );
            if rng.next_max(2) == 0 {
                dust.slot_mut(idx).scale = 1.2;
            }
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity.x *= 0.2;
            d.velocity.y *= 0.2;
            let num4 = rng.next_float();
            let t = num4 * num4 * num4;
            // `new Color(0.9f, 0.7f, 1f)` / `(1f, 0.7f, 0.5f)` — the FNA float
            // ctor's banker's `Math.Round(v*255)` (C0916, `mount_enchant_color`).
            d.color = mount_enchant_color(e.mount_kind, t);
        }
    }
    // `:17374-17377` — the melee-imbue gate: neither melee nor whip, no
    // imbue, or noEnchantments → the chain ends.
    if (!e.melee && !e.is_whip) || e.melee_enchant == 0 || e.no_enchant {
        return;
    }
    // `:17378-17384` — imbue 1 (Venom): the FIRST `Next(3)` gate, type 171.
    if e.melee_enchant == 1 && rng.next_max(3) == 0 {
        let idx = nd(rng, dust, ctx, world, e.pos, e.w, e.h, 171, 0.0, 0.0, 100, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.fade_in = 1.5;
        d.velocity *= 0.25;
    }
    // `:17385-17480` — the SECOND imbue ladder. Imbue 1 draws its OWN
    // `Next(3)` again (`:17387`) — the C# has two independent blocks, both
    // gates ride the stream every tick.
    if e.melee_enchant == 1 {
        if rng.next_max(3) == 0 {
            let idx = nd(rng, dust, ctx, world, e.pos, e.w, e.h, 171, 0.0, 0.0, 100, Color::default(), 1.0);
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.fade_in = 1.5;
            d.velocity *= 0.25;
        }
    } else if e.melee_enchant == 2 {
        // `:17395-17404` — Fire: `Next(2)`, type 75 at dir-boosted velocity.
        if rng.next_max(2) == 0 {
            let idx = nd(
                rng, dust, ctx, world, e.pos, e.w, e.h, 75,
                e.vel.x * 0.2 + e.direction as f32 * 3.0, e.vel.y * 0.2,
                100, Color::default(), 2.5,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 0.7;
            d.velocity.y -= 0.5;
        }
    } else if e.melee_enchant == 3 {
        // `:17405-17414` — Cursed Flames: `Next(2)`, type 6, same post-arms.
        if rng.next_max(2) == 0 {
            let idx = nd(
                rng, dust, ctx, world, e.pos, e.w, e.h, 6,
                e.vel.x * 0.2 + e.direction as f32 * 3.0, e.vel.y * 0.2,
                100, Color::default(), 2.5,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 0.7;
            d.velocity.y -= 0.5;
        }
    } else if e.melee_enchant == 4 {
        // `:17415-17425` — Ichor: `Next(2)`, type 57 scale 1.1, halved vel.
        if rng.next_max(2) == 0 {
            let idx = nd(
                rng, dust, ctx, world, e.pos, e.w, e.h, 57,
                e.vel.x * 0.2 + e.direction as f32 * 3.0, e.vel.y * 0.2,
                100, Color::default(), 1.1,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity.x /= 2.0;
            d.velocity.y /= 2.0;
        }
    } else if e.melee_enchant == 5 {
        // `:17426-17435` — Confetti: `Next(2)`, type 169, +dir/+0.2 velocity.
        if rng.next_max(2) == 0 {
            let idx = nd(rng, dust, ctx, world, e.pos, e.w, e.h, 169, 0.0, 0.0, 100, Color::default(), 1.0);
            let d = dust.slot_mut(idx);
            d.velocity.x += e.direction as f32;
            d.velocity.y += 0.2;
            d.no_gravity = true;
        }
    } else if e.melee_enchant == 6 {
        // `:17436-17445` — Nanites: `Next(2)`, type 135, same post-arms.
        if rng.next_max(2) == 0 {
            let idx = nd(rng, dust, ctx, world, e.pos, e.w, e.h, 135, 0.0, 0.0, 100, Color::default(), 1.0);
            let d = dust.slot_mut(idx);
            d.velocity.x += e.direction as f32;
            d.velocity.y += 0.2;
            d.no_gravity = true;
        }
    } else if e.melee_enchant == 7 {
        // `:17446-17473` — Party: the velocity clamped to length 4, the
        // `Next(20)` gate + the `Next(139,143)` type pick + the five jitter
        // draws; then the `Next(40)` gore sibling (W4-d55's visual — its
        // type/kick/post draws stay, the d52 body_landing_burst precedent).
        let mut vector = e.vel;
        if vector.length() > 4.0 {
            vector *= 4.0 / vector.length();
        }
        if rng.next_max(20) == 0 {
            let ty = rng.next_range(139, 143);
            let idx = nd(
                rng, dust, ctx, world, e.pos, e.w, e.h, ty, vector.x, vector.y,
                0, Color::default(), 1.2,
            );
            let d = dust.slot_mut(idx);
            d.velocity.x *= 1.0 + rng.next_range(-50, 51) as f32 * 0.01;
            d.velocity.y *= 1.0 + rng.next_range(-50, 51) as f32 * 0.01;
            d.velocity.x += rng.next_range(-50, 51) as f32 * 0.05;
            d.velocity.y += rng.next_range(-50, 51) as f32 * 0.05;
            d.scale *= 1.0 + rng.next_range(-30, 31) as f32 * 0.01;
        }
        if let Some(g) = gore.as_deref_mut() {
            // `:17463-17472` — the live pool path: the gore fn owns the
            // `Next(40)` gate + type + kicks + post-writes.
            crate::projectile_gore_a::enchant_seven_gore(
                e.origin,
                e.vel,
                g,
                &mut *rng,
                world,
            );
        } else if rng.next_max(40) == 0 {
            // `Gore.NewGore(Type: Next(276,283), Position, Velocity: vector)`
            // — the type-argument draw, then the NewGore-internal velocity
            // kicks (`Gore.cs:1401-1402`: Y `Next(10,31)` then X
            // `Next(-20,21)`), then the four post-arms. 276-282 are SafeGore
            // → the ChildSafety arm draws nothing.
            let _gore_type = rng.next_range(276, 283);
            let _kick_y = rng.next_range(10, 31) as f32 * 0.1;
            let _kick_x = rng.next_range(-20, 21) as f32 * 0.1;
            let _ = rng.next_range(-50, 51); // vel.X mul (`:17467`)
            let _ = rng.next_range(-50, 51); // vel.Y mul (`:17468`)
            let _ = rng.next_range(-20, 21); // scale mul (`:17469`)
            let _ = rng.next_range(-50, 51); // vel.X add (`:17470`)
            let _ = rng.next_range(-50, 51); // vel.Y add (`:17471`)
        }
    } else if e.melee_enchant == 8 && rng.next_max(4) == 0 {
        // `:17474-17480` — Midas: `Next(4)`, type 46, fadeIn 1.5 + ×0.25 vel.
        let idx = nd(rng, dust, ctx, world, e.pos, e.w, e.h, 46, 0.0, 0.0, 100, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.fade_in = 1.5;
        d.velocity *= 0.25;
    }
}

// ---------------------------------------------------------------------------
// STAGED aiStyle-151 emitter (W4-d53 batch 3, site :22161 — this lane's
// window). The machine + dispatch + the 728 row are the pushed W4-d16
// lane's (`projectile_ai_misc::ai_super_star`, tip e122a6b2 — its two
// `Next(8)` gate blocks are count-only). DROP-IN CONTRACT (the e3
// `star_slash_dust` precedent, one edit on the d16 side): REPLACE each
// `if rng.next_range(0, 8) == 0 { /* skipped */ }` iteration body with a
// call that passes the loop index — or replace the whole `for i in 0..2`
// loop with `super_star_dust(p, i, …)` per iteration; the emitter re-draws
// the gate itself, so leaving d16's gate beside the call DOUBLE-DRAWS it.
// The velocity blend's `RotatedBy` is deterministic — no draws inside.
// ---------------------------------------------------------------------------

/// `AI_151_SuperStar`'s dust gate (`Projectile.cs:22280-22291`), iteration
/// `i` of the `for i in 0..2` loop: the `Next(8)` gate, then ONE type-228
/// `NewDustDirect` at the projectile box (alpha 127), ×0.25 velocity,
/// scale 1.3, noGravity, then `velocity += velocity.RotatedBy(π/8 *
/// (1 - 2i)) * 0.2` (the +π/8 / −π/8 pair). Type 228 is in the `:221-226`
/// tweak family (one extra `Next(-10,6)` inside the pool).
/// The `UpdateProjectiles` aiStyle-151 arm owns the caller (the emitter
/// re-draws the gate, so the AI must not draw it twice — a07-dust-05-1).
pub(crate) fn super_star_dust(
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
    w: i32,
    h: i32,
    vel: Vec2,
    i: i32,
) {
    if rng.next_range(0, 8) == 0 {
        let idx = dust.new_dust_direct(
            &mut ProjDustRng(rng),
            ctx,
            world,
            pos,
            w,
            h,
            228,
            0.0,
            0.0,
            127,
            Color::default(),
            1.0,
        );
        let d = dust.slot_mut(idx);
        d.velocity *= 0.25;
        d.scale = 1.3;
        d.no_gravity = true;
        let angle = std::f32::consts::FRAC_PI_8 * (1.0 - (2 * i) as f32);
        d.velocity += crate::bow_launch::rotated_by(vel, angle as f64) * 0.2;
    }
}

// ---------------------------------------------------------------------------
// Boulder-family emitters (W4-d53 FINAL phase, the 11-skips re-probe): d3
// `2d01693ca` rowed the aiStyle-25 family and its
// `projectile_ai_boulder::bounce_ladder` ALREADY carries both bodies verbatim
// — the 1053 dust is inline at `:1096-1117` (Projectile.cs:18964-18976, the
// ten scale-2 + scale-1.25 type-6 pairs) and the 1048 dust at `:1256-1263`
// (Projectile.cs:19261-19265, the per-iteration rectangle-pair type-322
// block). The two emitters below are therefore DEAD DUPLICATES: their only
// caller is each emitter's witness, and the merge owes no edit on the d3
// side. They stay as the census doubles those witnesses pin against the
// ladder's live stream.
// ---------------------------------------------------------------------------

/// The LavaBoulder 1053's hard-landing dust (`Projectile.cs:18960-18988`,
/// loop 18966-18975): TEN iterations, each TWO type-6 `NewDust` at the box
/// `(pos.X, pos.Y + 8)` × `(width, height − 8)`, alpha 100 — the first scale
/// 2 with `velocity *= 8` + noGravity, the second scale 1.25 with
/// `velocity *= 2`, `velocity.X *= 1.5`, `velocity.Y -= 2`. No argument
/// draws (every argument is a constant); type 6 is in the `Dust.cs:221-226`
/// tweak family (one extra `Next(-10,6)` per dust, INSIDE new_dust).
// TEST-ONLY duplicate: the live body is `projectile_ai_boulder::bounce_ladder`
// (`:1096-1117`); the witnesses are the only caller here.
#[allow(dead_code)]
pub(crate) fn lava_boulder_impact_dust(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
    w: i32,
    h: i32,
) {
    let at = Vec2::new(pos.x, pos.y + 8.0);
    for _ in 0..10 {
        // `:18968-18970` — the scale-2 puff, ×8 velocity kick.
        let idx = nd(rng, dust, ctx, world, at, w, h - 8, 6, 0.0, 0.0, 100, Color::default(), 2.0);
        let d = dust.slot_mut(idx);
        d.velocity *= 8.0;
        d.no_gravity = true;
        // `:18971-18974` — the scale-1.25 puff, ×2 then ×1.5 X / −2 Y.
        let idx = nd(rng, dust, ctx, world, at, w, h - 8, 6, 0.0, 0.0, 100, Color::default(), 1.25);
        let d = dust.slot_mut(idx);
        d.velocity *= 2.0;
        d.velocity.x *= 1.5;
        d.velocity.y -= 2.0;
    }
}

/// The Poulder 1048's hard-bounce dust (`Projectile.cs:19261-19265`, site
/// 19263): TEN type-322 `NewDust`, each anchored at
/// `NextVector2FromRectangle(base.Hitbox) − Vector2.One` (the Hitbox is
/// `((int)pos.X, (int)pos.Y, width, height)`, `Entity.cs:171-176` — the
/// truncating casts), box 2×2, speed `(−velocity.X·0.5, −velocity.Y·0.5)`
/// (the POST-bounce velocity — the C# reads it after the ladder's reverse).
/// Draw order per iteration: the rectangle's TWO `NextFloat` (X first,
/// `Utils.cs:1283-1286`), then the NewDust internals; no post-writes (the
/// C# discards the dust). Type 322 draws no extra tweak roll. Then
/// `:19266-19273` — the `for (num64 < 2 + Main.rand.Next(2))` PooFly loop:
/// the `Next(2)` bound is re-rolled on EVERY loop test, and each iteration
/// draws the rectangle pair then the `Spawn_PooFly` prepare draws.
// TEST-ONLY duplicate: the live body is `projectile_ai_boulder::bounce_ladder`
// (`:1256-1263`); the witnesses are the only caller here.
#[allow(dead_code)]
pub(crate) fn poulder_bounce_dust(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
    w: i32,
    h: i32,
    vel: Vec2,
) {
    // `Entity.cs:175` — the (int) truncating Hitbox origin.
    let (rx, ry) = (pos.x as i32, pos.y as i32);
    for _ in 0..10 {
        // `:19263` — NextVector2FromRectangle: the X float THEN the Y float.
        let vx = rx as f32 + rng.next_float() * w as f32;
        let vy = ry as f32 + rng.next_float() * h as f32;
        let at = Vec2::new(vx - 1.0, vy - 1.0);
        // `:19264` — the speed arguments are pure arithmetic (no draws).
        nd(rng, dust, ctx, world, at, 2, 2, 322, -vel.x * 0.5, -vel.y * 0.5, 0, Color::default(), 1.0);
    }
    // `:19266-19273` — the 2+Next(2) PooFly requests: the bound is re-rolled
    // on EVERY loop test (the C# puts `Main.rand.Next(2)` in the condition),
    // then per iteration the rectangle's X/Y float pair and the synchronous
    // `Spawn_PooFly` → `LittleFlyingCritterParticle.Prepare` draws — the
    // live `projectile_ai_boulder::bounce_ladder` twin.
    let mut flies = 0i32;
    while flies < 2 + rng.next_range(0, 2) {
        let _ = (rng.next_float(), rng.next_float());
        poo_fly_prepare_draws(rng);
        flies += 1;
    }
}

/// `Spawn_PooFly`'s `LittleFlyingCritterParticle.Prepare` draws
/// (`LittleFlyingCritterParticle.cs:44-61`): Next(8), Next(5),
/// `NextVector2Circular(4, 8)` (2 NextFloat), `NextVector2Circular(1, 1)`
/// (2 NextFloat), Next(6) — 7 stream steps.
fn poo_fly_prepare_draws(rng: &mut UnifiedRandom) {
    let _ = rng.next_range(0, 8);
    let _ = rng.next_range(0, 5);
    let _ = (rng.next_float(), rng.next_float());
    let _ = (rng.next_float(), rng.next_float());
    let _ = rng.next_range(0, 6);
}


// --- W4-d53 witnesses (WRITTEN NOT RUN — code-only mode) -------------------
#[cfg(test)]
mod d53_tests {
    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::TILE_PX;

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

    /// A permissive ctx: the whole world on-screen, the full dust budget —
    /// the pool never culls, so every spawn lands on the empty-pool path
    /// (the d52 convention).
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

    /// The `NewDust` default-block census on the empty-pool path (the d52
    /// `burst_block` shape): the two position rolls, the two velocity rolls,
    /// the frame row, the scale roll, then the per-type tweak's extra draw
    /// for the types in the `:221-226` family (6/75/135/169 — one
    /// `Next(-10,6)` each). Types 14/15/46/57/58/171/229/306 draw nothing
    /// extra; ChildSafety is disarmed (the default), so no re-type draws.
    fn burst_block(r: &mut UnifiedRandom, dust_type: i32, box_w: i32, box_h: i32) {
        r.next_max(box_w.max(5) - 4);
        r.next_max(box_h.max(5) - 4);
        r.next_range(-20, 21);
        r.next_range(-20, 21);
        r.next_max(3);
        r.next_range(-20, 21);
        if matches!(
            dust_type,
            228 | 279 | 269 | 135 | 6 | 242 | 75 | 169 | 29 | 59..=65 | 158
                | 293..=298 | 302 | 307 | 310
        ) {
            r.next_range(-10, 6);
        }
    }

    /// W4-d53 — `Projectile.cs:17046-17088`: the per-kind arrow-trail draw
    /// census. The mirror replays 200 ticks per kind from one seed, draining
    /// the pool per tick so the census stays on the empty-pool path. 2/82/172
    /// draw one block; 103/278 add the `Next(2)` lift gate; 4 draws the
    /// `Next(5)` gate EVERY tick then the block on a pass; 5 draws the
    /// `Next(3)` type pick then the block.
    #[test]
    fn w4_d53_arrow_trail_draws_match_the_oracle() {
        let w = ground_air();
        let c = ctx(&w);
        let pos = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        let vel = Vec2::new(6.0, -2.0);
        for kind in [2u16, 82, 172, 103, 278, 4, 5] {
            let mut rng = UnifiedRandom::new(53);
            let mut probe = UnifiedRandom::new(53);
            let mut dust = DustPool::new();
            for tick in 0..200 {
                drain_burst(
                    &mut rng, &mut dust, &c, &w, 0,
                    DustBurst::ArrowTrail { kind, pos, w: 10, h: 10, vel },
                );
                match kind {
                    2 | 82 => burst_block(&mut probe, 6, 10, 10),
                    172 => burst_block(&mut probe, 135, 10, 10),
                    103 => {
                        burst_block(&mut probe, 75, 10, 10);
                        probe.next_max(2);
                    }
                    278 => {
                        burst_block(&mut probe, 169, 10, 10);
                        probe.next_max(2);
                    }
                    4 => {
                        if probe.next_max(5) == 0 {
                            burst_block(&mut probe, 14, 10, 10);
                        }
                    }
                    5 => {
                        let ty = match probe.next_max(3) {
                            0 => 15,
                            1 => 57,
                            _ => 58,
                        };
                        burst_block(&mut probe, ty, 10, 10);
                    }
                    _ => unreachable!(),
                }
                assert_eq!(rng.peek(), probe.peek(), "kind {kind} trail stream @{tick}");
                for s in dust.slots_mut() {
                    s.active = false;
                }
            }
        }
    }

    /// W4-d53 — `Projectile.cs:17046-17088`: the arrow trail's per-kind dust
    /// type + post-arms: 2/82 type 6, 172 type 135, 103 type 75 (the lift arm
    /// doubles the scale when it fires), 278 type 169, 4 type 14 alpha 150,
    /// 5 one of 15/57/58 at half velocity alpha 150. The trail's gates are
    /// mirrored on a twin stream so the lift arm's `no_gravity`/scale and the
    /// Jester's `velocity * 0.5` speed argument are pinned exactly.
    #[test]
    fn w4_d53_arrow_trail_writes_the_post_fields() {
        let w = ground_air();
        let c = ctx(&w);
        let pos = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        let vel = Vec2::new(6.0, -2.0);
        for (kind, tys) in [
            (2u16, vec![6]),
            (82, vec![6]),
            (172, vec![135]),
            (103, vec![75]),
            (278, vec![169]),
            (4, vec![14]),
            (5, vec![15, 57, 58]),
        ] {
            let mut rng = UnifiedRandom::new(0);
            let mut probe = UnifiedRandom::new(0);
            let mut dust = DustPool::new();
            let mut emitted = 0;
            let mut lift = false;
            let mut lift_seen = [false; 2];
            let mut jx = 0i32;
            let mut jy = 0i32;
            // Spin until the kind emits (4's gate is 1-in-5), mirroring every
            // draw on the twin stream: the 103/278 `Next(2)` lift gate runs
            // AFTER the NewDust block (`:17056-17070`), 4's `Next(5)` gate
            // BEFORE (`:17074`), 5's `Next(3)` type pick BEFORE (`:17081`).
            for _ in 0..60 {
                drain_burst(
                    &mut rng, &mut dust, &c, &w, 0,
                    DustBurst::ArrowTrail { kind, pos, w: 10, h: 10, vel },
                );
                match kind {
                    2 | 82 => burst_block(&mut probe, 6, 10, 10),
                    172 => burst_block(&mut probe, 135, 10, 10),
                    103 => {
                        burst_block(&mut probe, 75, 10, 10);
                        lift = probe.next_max(2) == 0;
                    }
                    278 => {
                        burst_block(&mut probe, 169, 10, 10);
                        lift = probe.next_max(2) == 0;
                    }
                    4 => {
                        if probe.next_max(5) == 0 {
                            burst_block(&mut probe, 14, 10, 10);
                        }
                    }
                    5 => {
                        let ty = match probe.next_max(3) {
                            0 => 15,
                            1 => 57,
                            _ => 58,
                        };
                        // burst_block's order, keeping the two velocity
                        // jitter rolls so the half-velocity write can be
                        // checked exactly (type 57/58 draw no tweak roll).
                        probe.next_max(10 - 4);
                        probe.next_max(10 - 4);
                        jx = probe.next_range(-20, 21);
                        jy = probe.next_range(-20, 21);
                        probe.next_max(3);
                        probe.next_range(-20, 21);
                        let _ = ty;
                    }
                    _ => unreachable!(),
                }
                assert_eq!(rng.peek(), probe.peek(), "kind {kind} post-field stream");
                if dust.slot(0).active {
                    emitted += 1;
                    let d = dust.slot(0);
                    assert!(tys.contains(&d.dust_type), "kind {kind} type {}", d.dust_type);
                    if kind == 4 || kind == 5 {
                        assert_eq!(d.alpha, 150, "kind {kind} alpha");
                    }
                    match kind {
                        103 => {
                            assert_eq!(d.no_gravity, lift, "kind 103 noGravity follows Next(2)");
                            let (lo, hi) = if lift { (1.115f32, 1.685f32) } else { (0.555, 0.845) };
                            assert!((lo..=hi).contains(&d.scale), "kind 103 lift={lift} scale {}", d.scale);
                            if lift {
                                lift_seen[1] = true;
                            } else {
                                lift_seen[0] = true;
                            }
                        }
                        278 => {
                            assert_eq!(d.no_gravity, lift, "kind 278 noGravity follows Next(2)");
                            let (lo, hi) = if lift { (0.835f32, 1.265f32) } else { (0.555, 0.845) };
                            assert!((lo..=hi).contains(&d.scale), "kind 278 lift={lift} scale {}", d.scale);
                            if lift {
                                lift_seen[1] = true;
                            } else {
                                lift_seen[0] = true;
                            }
                        }
                        5 => {
                            // `:17087` — the speed arguments are
                            // `velocity.X * 0.5f, velocity.Y * 0.5f` on top of
                            // NewDust's `Next(-20, 21) * 0.1` jitter.
                            assert_eq!(
                                d.velocity.x,
                                vel.x * 0.5 + jx as f32 * 0.1,
                                "kind 5 half-velocity x"
                            );
                            assert_eq!(
                                d.velocity.y,
                                vel.y * 0.5 + jy as f32 * 0.1,
                                "kind 5 half-velocity y"
                            );
                        }
                        _ => {}
                    }
                }
                for s in dust.slots_mut() {
                    s.active = false;
                }
                if emitted > 0 && !matches!(kind, 103 | 278) {
                    break;
                }
                if emitted > 0 && lift_seen[0] && lift_seen[1] {
                    break;
                }
            }
            assert!(emitted > 0, "kind {kind} emitted a dust");
            if matches!(kind, 103 | 278) {
                assert!(
                    lift_seen[0] && lift_seen[1],
                    "kind {kind}: both Next(2) lift branches covered"
                );
            }
        }
    }

    /// W4-d53 — `Projectile.cs:17128-17136`: the stationary 580 puff draws
    /// the `Next(2)` sign, the `NextDouble` radius, then the six default
    /// rolls (type 229 has no tweak draw); the post-arms write noGravity +
    /// scale 1.7 at the oldest ring entry.
    #[test]
    fn w4_d53_stationary_trail_draws_and_writes() {
        let w = ground_air();
        let c = ctx(&w);
        let at = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        let mut rng = UnifiedRandom::new(53);
        let mut probe = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        for tick in 0..50 {
            drain_burst(&mut rng, &mut dust, &c, &w, 0, DustBurst::StationaryTrail { at, rot: 0.7 });
            probe.next_max(2);
            probe.next_double();
            burst_block(&mut probe, 229, 0, 0);
            assert_eq!(rng.peek(), probe.peek(), "stationary stream @{tick}");
            let d = dust.slot(0);
            assert!(d.no_gravity);
            assert_eq!(d.scale, 1.7);
            // The 0×0 box clamps to 5×5 (`Dust.cs:160-169`), so the default
            // block's position is `at + Next(1) + 4` = `at + 4` per axis
            // (`:177-178`) — the anchor plus the inset, NOT the exact anchor.
            assert_eq!(d.position, at + Vec2::splat(4.0), "the oldest-ring-entry anchor + inset");
            for s in dust.slots_mut() {
                s.active = false;
            }
        }
    }

    /// A melee/ranged-friendly enchantment snapshot with every owner flag
    /// off except the one under test (the plain box, no whip).
    fn ench(melee_enchant: u8) -> EnchantmentBurst {
        EnchantmentBurst {
            pos: Vec2::new(60.0 * 16.0, 100.0 * 16.0),
            origin: Vec2::new(60.0 * 16.0, 100.0 * 16.0),
            w: 16,
            h: 16,
            vel: Vec2::new(6.0, -2.0),
            direction: 1,
            extra_updates: 0,
            melee: true,
            ranged: false,
            friendly: true,
            hostile: false,
            is_whip: false,
            no_enchant: false,
            frost_burn: false,
            magma_stone: false,
            mount_active: false,
            mount_kind: -1,
            melee_enchant,
        }
    }

    /// W4-d53 — `Projectile.cs:17334-17340`: the frostBurn gate draws
    /// `Next(2*(1+extraUpdates))` then the type-135 block; the magmaStone
    /// gate draws `Next(3)` then (on a pass) the type-6 block + the `Next(2)`
    /// scale arm. With both flags off and no imbue the chain draws NOTHING.
    #[test]
    fn w4_d53_enchantment_frost_and_magma_gates() {
        let w = ground_air();
        let c = ctx(&w);
        // Nothing armed → zero draws.
        let mut rng = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        drain_burst(&mut rng, &mut dust, &c, &w, 0, DustBurst::Enchantment(ench(0)));
        assert_eq!(rng.peek(), UnifiedRandom::new(53).peek(), "no flags, no draws");
        // frostBurn only: the gate + the 135 block, every tick.
        let mut e = ench(0);
        e.frost_burn = true;
        e.extra_updates = 2;
        let mut rng = UnifiedRandom::new(53);
        let mut probe = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        for tick in 0..100 {
            drain_burst(&mut rng, &mut dust, &c, &w, 0, DustBurst::Enchantment(e.clone()));
            if probe.next_max(2 * (1 + 2)) == 0 {
                burst_block(&mut probe, 135, 16, 16);
            }
            assert_eq!(rng.peek(), probe.peek(), "frost stream @{tick}");
            for s in dust.slots_mut() {
                s.active = false;
            }
        }
        // magmaStone only: Next(3) != 0 opens the 6 block + the Next(2) arm.
        let mut e = ench(0);
        e.magma_stone = true;
        let mut rng = UnifiedRandom::new(53);
        let mut probe = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        for tick in 0..100 {
            drain_burst(&mut rng, &mut dust, &c, &w, 0, DustBurst::Enchantment(e.clone()));
            if probe.next_max(3) != 0 {
                burst_block(&mut probe, 6, 16 + 8, 16 + 8);
                probe.next_max(2);
            }
            assert_eq!(rng.peek(), probe.peek(), "magma stream @{tick}");
            for s in dust.slots_mut() {
                s.active = false;
            }
        }
    }

    /// W4-d53 — `Projectile.cs:17378-17480`: the imbue ladder's per-value
    /// census. Imbue 1 draws TWO `Next(3)` gates (the `:17378` block AND the
    /// `:17385` one), each opening a type-171 block; 2/3/4/5/6 draw one
    /// `Next(2)` gate + their type's block; 8 draws one `Next(4)` gate.
    #[test]
    fn w4_d53_enchantment_imbue_ladder_census() {
        let w = ground_air();
        let c = ctx(&w);
        for enchant in [1u8, 2, 3, 4, 5, 6, 8] {
            let mut rng = UnifiedRandom::new(53);
            let mut probe = UnifiedRandom::new(53);
            let mut dust = DustPool::new();
            for tick in 0..100 {
                drain_burst(
                    &mut rng, &mut dust, &c, &w, 0,
                    DustBurst::Enchantment(ench(enchant)),
                );
                match enchant {
                    1 => {
                        // The first block's gate + body.
                        if probe.next_max(3) == 0 {
                            burst_block(&mut probe, 171, 16, 16);
                        }
                        // The second block's gate + body (independent draw).
                        if probe.next_max(3) == 0 {
                            burst_block(&mut probe, 171, 16, 16);
                        }
                    }
                    2 => {
                        if probe.next_max(2) == 0 {
                            burst_block(&mut probe, 75, 16, 16);
                        }
                    }
                    3 => {
                        if probe.next_max(2) == 0 {
                            burst_block(&mut probe, 6, 16, 16);
                        }
                    }
                    4 => {
                        if probe.next_max(2) == 0 {
                            burst_block(&mut probe, 57, 16, 16);
                        }
                    }
                    5 => {
                        if probe.next_max(2) == 0 {
                            burst_block(&mut probe, 169, 16, 16);
                        }
                    }
                    6 => {
                        if probe.next_max(2) == 0 {
                            burst_block(&mut probe, 135, 16, 16);
                        }
                    }
                    8 => {
                        if probe.next_max(4) == 0 {
                            burst_block(&mut probe, 46, 16, 16);
                        }
                    }
                    _ => unreachable!(),
                }
                assert_eq!(rng.peek(), probe.peek(), "imbue {enchant} stream @{tick}");
                for s in dust.slots_mut() {
                    s.active = false;
                }
            }
        }
    }

    /// W4-d53 — `Projectile.cs:17446-17472`: imbue 7's Party census — the
    /// `Next(20)` gate, the `Next(139,143)` type pick + the five jitter
    /// draws, then the `Next(40)` gore gate whose body draws the type pick +
    /// the two NewGore kicks + the four post-arms (the d55 visual skip keeps
    /// every draw).
    #[test]
    fn w4_d53_enchantment_party_census_incl_gore_sibling() {
        let w = ground_air();
        let c = ctx(&w);
        let mut rng = UnifiedRandom::new(53);
        let mut probe = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        let mut dust_passes = 0;
        let mut gore_passes = 0;
        for tick in 0..400 {
            drain_burst(&mut rng, &mut dust, &c, &w, 0, DustBurst::Enchantment(ench(7)));
            if probe.next_max(20) == 0 {
                dust_passes += 1;
                let ty = probe.next_range(139, 143);
                burst_block(&mut probe, ty, 16, 16);
                probe.next_range(-50, 51);
                probe.next_range(-50, 51);
                probe.next_range(-50, 51);
                probe.next_range(-50, 51);
                probe.next_range(-30, 31);
            }
            if probe.next_max(40) == 0 {
                gore_passes += 1;
                probe.next_range(276, 283);
                probe.next_range(10, 31);
                probe.next_range(-20, 21);
                probe.next_range(-50, 51);
                probe.next_range(-50, 51);
                probe.next_range(-20, 21);
                probe.next_range(-50, 51);
                probe.next_range(-50, 51);
            }
            assert_eq!(rng.peek(), probe.peek(), "party stream @{tick}");
            for s in dust.slots_mut() {
                s.active = false;
            }
        }
        assert!(dust_passes > 5, "the 1-in-20 dust gate fired {dust_passes}/400");
        assert!(gore_passes > 2, "the 1-in-40 gore gate fired {gore_passes}/400");
    }

    /// W4-d53 — the imbue post-arms: 1/8 noGravity + fadeIn 1.5 + ×0.25 vel;
    /// 2/3 noGravity + ×0.7 vel + vy -0.5; 4 noGravity + halved vel; 5/6
    /// +dir/+0.2 vel + noGravity. The mount arm's colour lerp rides the
    /// NextFloat cube (63/65 the orange hue).
    #[test]
    fn w4_d53_enchantment_imbue_post_fields() {
        let w = ground_air();
        let c = ctx(&w);
        for enchant in [1u8, 2, 3, 4, 5, 6, 8] {
            let mut rng = UnifiedRandom::new(0);
            let mut dust = DustPool::new();
            loop {
                drain_burst(&mut rng, &mut dust, &c, &w, 0, DustBurst::Enchantment(ench(enchant)));
                if dust.slot(0).active {
                    break;
                }
            }
            let d = dust.slot(0);
            assert!(d.no_gravity, "imbue {enchant} noGravity");
            match enchant {
                1 | 8 => {
                    assert_eq!(d.fade_in, 1.5, "imbue {enchant} fadeIn");
                    assert_eq!(d.dust_type, if enchant == 1 { 171 } else { 46 });
                }
                2 => assert_eq!(d.dust_type, 75),
                3 => assert_eq!(d.dust_type, 6),
                4 => assert_eq!(d.dust_type, 57),
                5 => assert_eq!(d.dust_type, 169),
                6 => assert_eq!(d.dust_type, 135),
                _ => unreachable!(),
            }
        }
    }

    /// W4-d53 — the noEnchantments / npcProj folds: a noEnchant kind draws
    /// nothing even with every flag armed; the owner-255 hostile proxy is
    /// the tick's gate (the drain itself trusts the snapshot).
    #[test]
    fn w4_d53_no_enchant_kind_draws_nothing() {
        let w = ground_air();
        let c = ctx(&w);
        let mut e = ench(7);
        e.no_enchant = true;
        e.frost_burn = true;
        e.magma_stone = true;
        e.mount_active = true;
        e.mount_kind = 62;
        let mut rng = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        drain_burst(&mut rng, &mut dust, &c, &w, 0, DustBurst::Enchantment(e));
        assert_eq!(rng.peek(), UnifiedRandom::new(53).peek(), "noEnchantments folds out");
        assert!(no_enchantments(480) && no_enchantments(1121));
        assert!(no_enchantment_visuals(181) && no_enchantment_visuals(566));
        assert!(!no_enchantment_visuals(2) && !no_enchantments(2));
    }

    /// W4-d53 — the inline/queue split: a pool tick of a FireArrow (2) with a
    /// linked player emits the PRE-AI enchantment visuals inline (the
    /// `Projectile.cs:16700-16703` site, before the minion block/AI) and still
    /// queues the post-move arrow-trail burst; the `npcProj` gate
    /// (`Projectile.cs:17303-17306`) suppresses the enchantment lane on an
    /// NPC-fired shot while the arrow trail still fires.
    #[test]
    fn w4_d53_the_tick_queues_the_bursts() {
        use crate::projectile::{FlailInputs, ProjectilePool, YoyoInputs};
        let w = ground_air();
        let mut pl = crate::player::Player::spawn(&w);
        pl.x = 60.0 * 16.0;
        pl.y = 100.0 * 16.0;
        let player_pos = (pl.x, pl.y);
        let mut pool = ProjectilePool::new();
        pool.spawn(2, 0, Vec2::new(60.0 * 16.0, 100.0 * 16.0), Vec2::new(6.0, 0.0), 10, 4.0, false);
        let mut rng = UnifiedRandom::new(53);
        pool.update(
            &mut w.clone(), &mut [], Some(player_pos), None, Some(&mut pl),
            YoyoInputs::default(), FlailInputs::default(), &mut rng, 0, false,
        );
        let bursts = pool.drain_dust_bursts();
        assert!(
            !bursts.iter().any(|b| matches!(b, DustBurst::Enchantment(_))),
            "the PRE-AI enchantment visuals emit inline, not at the pass tail"
        );
        let trail = bursts.iter().filter(|b| matches!(b, DustBurst::ArrowTrail { .. })).count();
        assert!(trail >= 1, "the post-move arrow trail queued");
        // The npcProj gate: an NPC-fired shot still queues its trail, but the
        // enchantment lane is suppressed even with a live player linked (the
        // old `player = None` shape never reached the `if let Some(pl)` arm).
        let mut pool2 = ProjectilePool::new();
        pool2.spawn(2, 0, Vec2::new(60.0 * 16.0, 100.0 * 16.0), Vec2::new(6.0, 0.0), 10, 4.0, false);
        pool2.slots_mut()[0].npc_proj = true;
        let mut rng2 = UnifiedRandom::new(53);
        pool2.update(
            &mut w.clone(), &mut [], Some(player_pos), None, Some(&mut pl),
            YoyoInputs::default(), FlailInputs::default(), &mut rng2, 0, true,
        );
        let bursts2 = pool2.drain_dust_bursts();
        assert!(
            !bursts2.iter().any(|b| matches!(b, DustBurst::Enchantment(_))),
            "npc_proj folds the enchantment lane"
        );
        assert!(
            bursts2.iter().any(|b| matches!(b, DustBurst::ArrowTrail { .. })),
            "the arrow trail still fires for an npcProj shot"
        );
    }

    /// W4-d53 — `Projectile.cs:19823-19848`: the Sword Beam's 30 type-64
    /// puffs, each the six default rolls + the type-64 tweak draw, then the
    /// `Next(1,7)` velocity kick. The post-arms write noGravity + White +
    /// alpha 100 + scale 1.8 (the pool's jitter rides the scale).
    #[test]
    fn w4_d53_sword_beam_burst_draws_and_writes() {
        let w = ground_air();
        let c = ctx(&w);
        let pos = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        let mut rng = UnifiedRandom::new(53);
        let mut probe = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        drain_burst(&mut rng, &mut dust, &c, &w, 0, DustBurst::SwordBeam { pos, w: 16, h: 16 });
        for _ in 0..30 {
            burst_block(&mut probe, 64, 16, 16);
            probe.next_range(1, 7);
        }
        assert_eq!(rng.peek(), probe.peek(), "the 30-puff census");
        assert_eq!(dust.slots().iter().filter(|s| s.active).count(), 30);
        let d = dust.slot(0);
        assert!(d.no_gravity);
        assert_eq!(d.dust_type, 64);
        assert_eq!(d.color, Color::WHITE);
        assert_eq!(d.alpha, 100);
    }

    /// W4-d53 — `Projectile.cs:20338-20350`: the Light Disc bounce's 4
    /// iterations, each 15 draws (NextFloatDirection + NextFloat + the
    /// Perfect's 6 + the colour NextFloat + the CloneDust's 6). The source
    /// is type 306 alpha 200 scale 1.6 with the (219,253,0)→Cyan lerp; the
    /// clone is White / scale 1 / alpha 50 at the same hit point.
    #[test]
    fn w4_d53_light_disc_bounce_draws_and_writes() {
        let w = ground_air();
        let c = ctx(&w);
        let hit_point = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        let normal = Vec2::new(-1.0, 0.0);
        let vel = Vec2::new(8.0, 3.0);
        let mut rng = UnifiedRandom::new(53);
        let mut probe = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        drain_burst(
            &mut rng, &mut dust, &c, &w, 0,
            DustBurst::LightDiscBounce { hit_point, normal, vel },
        );
        for _ in 0..4 {
            probe.next_float_direction();
            probe.next_float();
            burst_block(&mut probe, 306, 0, 0);
            probe.next_float();
            burst_block(&mut probe, 306, 0, 0);
        }
        assert_eq!(rng.peek(), probe.peek(), "the 4x15 bounce census");
        // 8 active slots: 4 sources + 4 clones.
        assert_eq!(dust.slots().iter().filter(|s| s.active).count(), 8);
        let src = dust.slot(0);
        assert_eq!(src.dust_type, 306);
        assert_eq!(src.alpha, 200);
        assert_eq!(src.position, hit_point, "the Perfect anchors the hit point");
        let clone = dust.slot(1);
        assert_eq!(clone.color, Color::WHITE);
        assert_eq!(clone.scale, 1.0);
        assert_eq!(clone.alpha, 50);
        assert_eq!(clone.position, hit_point, "the clone copies the position");
    }

    /// W4-d53 — `Vector2.Reflect` is `v - 2*Dot(v,n)*n` (no normalization):
    /// a head-on x-bounce flips x, keeps y; a zero normal leaves v unchanged.
    #[test]
    fn w4_d53_reflect_matches_xna() {
        let v = Vec2::new(8.0, 3.0);
        assert_eq!(reflect(v, Vec2::new(-1.0, 0.0)), Vec2::new(-8.0, 3.0));
        assert_eq!(reflect(v, Vec2::new(0.0, -1.0)), Vec2::new(8.0, -3.0));
        assert_eq!(reflect(v, Vec2::ZERO), v);
    }

    /// W4-d53 — the queue half: a Sword Beam (116) driven into a wall queues
    /// the impact burst (and the Item10 cue); a Light Disc (106) driven into
    /// a wall spends its bounce sparks INLINE on the pass stream
    /// (`Projectile.cs:19533-19537` -> `:20338-20350`), so nothing queues for
    /// the pass tail (the aiStyle-3 tile bounce's `Collision.HitTiles` dust
    /// `:19568` remains the documented tile-dust-layer gap, ANALYSIS E-13).
    #[test]
    fn w4_d53_the_tick_queues_sword_beam_and_light_disc() {
        use crate::projectile::{FlailInputs, ProjectilePool, YoyoInputs};
        // A solid wall at x >= 100 tiles; the shots fly right into it.
        let mut w = ground_air();
        for x in 100..200 {
            for y in 0..120 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        // The Sword Beam: spawn just left of the wall, fly right.
        let mut pool = ProjectilePool::new();
        pool.spawn_with_data_owned(116, 0, 98.0 * 16.0, 100.0 * 16.0, 20.0, 0.0, 10, 4.0, 0.0, 0.0);
        let mut rng = UnifiedRandom::new(53);
        for _ in 0..4 {
            pool.update(
                &mut w.clone(), &mut [], None, None, None,
                YoyoInputs::default(), FlailInputs::default(), &mut rng, 0, false,
            );
        }
        // `Projectile.cs:19829-19834`: the 30-puff type-64 burst runs INLINE at
        // the bounce (`sword_beam_burst_live`): it spends the pass stream's
        // draws at the bounce (30 x (NewDust internals + the type-64 tweak +
        // the `Next(1,7)` kick)) and is not queued for the pass tail.
        assert_ne!(
            rng.peek(),
            UnifiedRandom::new(53).peek(),
            "the Sword Beam impact burst draws inline on the pass stream"
        );
        assert!(
            !pool.drain_dust_bursts().iter().any(|b| matches!(b, DustBurst::SwordBeam { .. })),
            "the Sword Beam impact burst is inline, not queued"
        );
        // The Light Disc: same wall, outbound (ai0 = 0).
        let mut pool2 = ProjectilePool::new();
        pool2.spawn_with_data_owned(106, 0, 98.0 * 16.0, 100.0 * 16.0, 20.0, 0.0, 10, 4.0, 0.0, 0.0);
        let mut rng2 = UnifiedRandom::new(53);
        for _ in 0..4 {
            pool2.update(
                &mut w.clone(), &mut [], None, None, None,
                YoyoInputs::default(), FlailInputs::default(), &mut rng2, 0, false,
            );
        }
        assert_ne!(
            rng2.peek(),
            UnifiedRandom::new(53).peek(),
            "the Light Disc bounce draws its 4 x 15 sparks inline on the pass stream"
        );
        assert!(
            !pool2.drain_dust_bursts().iter().any(|b| matches!(b, DustBurst::LightDiscBounce { .. })),
            "the Light Disc bounce is inline, not queued"
        );
    }

    /// W4-d53 batch 3 — `Projectile.cs:17119-17127`: the 466 arc's
    /// stationary trail is the 580 twin's body verbatim (`:17128-17136`: the
    /// same `Next(2)` sign + `NextDouble` radius + type-229 block +
    /// noGravity/scale-1.7 writes). The row + TrailingMode-1 entry landed
    /// with it; the census pins both kinds share `trailing_mode == 1`, the
    /// 466 row's `ignoreWater` (`:5436`) and the exact trail velocity.
    #[test]
    fn w4_d53_466_trail_matches_the_580_twin() {
        use crate::projectile::{trailing_mode, CULTIST_LIGHTNING_ORB_ARC, VORTEX_RITUAL_BOLT};
        assert_eq!(trailing_mode(CULTIST_LIGHTNING_ORB_ARC), 1, "`ProjectileID.cs:521` — 466,1");
        assert_eq!(trailing_mode(VORTEX_RITUAL_BOLT), 1);
        let row = crate::projectile::proj_data(CULTIST_LIGHTNING_ORB_ARC).expect("the 466 row");
        assert_eq!((row.w, row.h, row.ai_style, row.extra_updates), (14.0, 14.0, 88, 4));
        assert_eq!(row.alpha, 255, "`:5435`");
        assert!(row.ignore_water, "`:5436`");
        assert!(row.tile_collide, "`:5437`");
        let bolt = crate::projectile::proj_data(VORTEX_RITUAL_BOLT).expect("the 580 row");
        assert!(bolt.ignore_water, "`:6341`");
        // The drain body is shared: one StationaryTrail burst draws the
        // same census for either kind (the kind never enters the burst).
        let w = ground_air();
        let c = ctx(&w);
        let at = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        let rot = 1.1f32;
        let mut rng = UnifiedRandom::new(53);
        let mut probe = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        drain_burst(&mut rng, &mut dust, &c, &w, 0, DustBurst::StationaryTrail { at, rot });
        // Mirror `:17121-17126`: the `Next(2)` sign, the `NextDouble` radius
        // (cast to f32 BEFORE `*2 + 2`), then the type-229 new_dust internals
        // including the two velocity jitter rolls.
        let sign = if probe.next_max(2) == 1 { -1.0f32 } else { 1.0 };
        let angle = rot + std::f32::consts::FRAC_PI_2 + sign * std::f32::consts::FRAC_PI_2;
        let r = (probe.next_double() as f32) * 2.0 + 2.0;
        let vx = (angle as f64).cos() as f32 * r;
        let vy = (angle as f64).sin() as f32 * r;
        probe.next_max(5 - 4);
        probe.next_max(5 - 4);
        let jx = probe.next_range(-20, 21) as f32 * 0.1;
        let jy = probe.next_range(-20, 21) as f32 * 0.1;
        probe.next_max(3);
        probe.next_range(-20, 21);
        assert_eq!(rng.peek(), probe.peek(), "the 466/580 shared trail census");
        let d = dust.slot(0);
        assert_eq!(d.dust_type, 229);
        assert!(d.no_gravity);
        assert_eq!(d.scale, 1.7);
        assert_eq!(d.velocity.x, vx + jx, "the 466/580 trail x velocity (f32 radius)");
        assert_eq!(d.velocity.y, vy + jy, "the 466/580 trail y velocity (f32 radius)");
    }

    /// W4-d53 batch 3 — `Projectile.cs:17310-17316`: the aiStyle-190/191
    /// ring builder emits TWO boxes per call — the −π/4 and +π/4 steps of
    /// the C# float loop — each `CenteredRectangle(Center + dir·70·scale,
    /// 60·scale)` with the (int) truncating casts. A plain kind still
    /// emits ONE plain box.
    #[test]
    fn w4_d53_enchantment_ring_emits_two_boxes() {
        use crate::projectile::{Projectile, ProjectilePool};
        // C0422/C0423 — no owner enchant flag → empty, zero allocations; give
        // the owner the Frost set flag so the box builders still run.
        let flags = EnchantOwnerFlags {
            frost_burn: true,
            ..Default::default()
        };
        // A plain kind (580, aiStyle 88) emits the single plain box.
        let mut pool = ProjectilePool::new();
        pool.spawn_with_data_owned(580, 0, 60.0 * 16.0, 100.0 * 16.0, 0.0, 0.0, 10, 0.0, 0.0, 0.0);
        pool.slots_mut()[0].melee = true;
        pool.slots_mut()[0].friendly = true;
        pool.slots_mut()[0].hostile = false; // 580's row is hostile; clear for Frost
        let p = &pool.slots()[0];
        let bursts = enchantment_burst(p, &flags, None);
        assert_eq!(bursts.len(), 1, "a non-190/191 kind emits the single plain box");
        match &bursts[0] {
            DustBurst::Enchantment(e) => {
                assert_eq!(e.pos, p.pos);
                assert_eq!((e.w, e.h), (p.w as i32, p.h as i32));
            }
            _ => panic!("the plain box is an Enchantment burst"),
        }
        // The ring rows exercise the `:17310` two-box loop: 972 Night's Edge
        // (aiStyle 190) and 973 True Night's Edge (aiStyle 191). Center
        // (100, 100), rotation 0, scale 1 → the ±π/4 dirs
        // (√2/2, ±√2/2)·70 = (49.497, ±49.497); the centered 60×60 rect's
        // top-left truncates to (119, 20) and (119, 119).
        for (kind, ai_style) in [(972u16, 190), (973u16, 191)] {
            let p = Projectile {
                active: true,
                kind,
                pos: Vec2::new(92.0, 92.0),
                w: 16.0,
                h: 16.0,
                rot: 0.0,
                scale: 1.0,
                melee: true,
                ..Default::default()
            };
            assert_eq!(p.center(), (100.0, 100.0));
            assert_eq!(
                crate::projectile::proj_data(kind).map(|d| d.ai_style),
                Some(ai_style),
                "kind {kind} row aiStyle"
            );
            let bursts = enchantment_burst(&p, &flags, None);
            assert_eq!(
                bursts.len(),
                2,
                "kind {kind} (aiStyle {ai_style}): the ring emits two boxes"
            );
            let mut boxes: Vec<(i32, i32, i32, i32)> = bursts
                .iter()
                .map(|b| match b {
                    DustBurst::Enchantment(e) => {
                        (e.pos.x as i32, e.pos.y as i32, e.w, e.h)
                    }
                    _ => panic!("the ring box is an Enchantment burst"),
                })
                .collect();
            boxes.sort();
            assert_eq!(
                boxes,
                vec![(119, 20, 60, 60), (119, 119, 60, 60)],
                "kind {kind}: CenteredRectangle top-lefts + size"
            );
        }
    }

    /// A04-0065 — `Main.player[owner].setApprenticeT3`: the local owner reads
    /// the live `Player`, a remote owner derives it from the synced armor
    /// (Apprentice Tier 3 set 3874/3875/3876, `ArmorSetBonuses.cs:99-104`).
    #[test]
    fn a04_0065_enchant_owner_flags_carry_set_apprentice_t3() {
        let w = ground_air();
        let mut pl = crate::player::Player::spawn(&w);
        assert!(!EnchantOwnerFlags::of_player(&pl).set_apprentice_t3);
        pl.set_apprentice_t3 = true;
        assert!(EnchantOwnerFlags::of_player(&pl).set_apprentice_t3);

        let mut peer = crate::net::PlayerNet::default();
        fn wear(peer: &mut crate::net::PlayerNet, slot: i16, kind: i16) {
            peer.inventory.insert(
                slot,
                crate::net::NetItem { kind, stack: 1, ..Default::default() },
            );
        }
        // ARMOR_0 = 59: head/body/legs.
        wear(&mut peer, 59, 3874);
        wear(&mut peer, 60, 3875);
        wear(&mut peer, 61, 3876);
        assert!(
            EnchantOwnerFlags::of_net(&peer).set_apprentice_t3,
            "3874/3875/3876 = setApprenticeT3"
        );
        // A mixed set (Frost armor 684/685/686) is not Apprentice T3.
        wear(&mut peer, 59, 684);
        wear(&mut peer, 60, 685);
        wear(&mut peer, 61, 686);
        assert!(!EnchantOwnerFlags::of_net(&peer).set_apprentice_t3);
    }

    /// A04-0127 — `EnchantOwnerFlags::squire_t2`: the local owner reads
    /// `Player.set_squire_t2`; a remote owner derives the Squire T2 triple
    /// (3800/3801/3802) or its T3 upgrade (3871/3872/3873), which also sets
    /// `setSquireT2` (`ArmorSetBonuses.cs:68-72`/`:92-97`), from the synced
    /// armour block.
    #[test]
    fn a04_0127_enchant_owner_flags_carry_squire_t2() {
        let w = ground_air();
        let mut pl = crate::player::Player::spawn(&w);
        assert!(!EnchantOwnerFlags::of_player(&pl).squire_t2);
        pl.set_squire_t2 = true;
        assert!(EnchantOwnerFlags::of_player(&pl).squire_t2);

        let mut peer = crate::net::PlayerNet::default();
        fn wear(peer: &mut crate::net::PlayerNet, slot: i16, kind: i16) {
            peer.inventory.insert(
                slot,
                crate::net::NetItem { kind, stack: 1, ..Default::default() },
            );
        }
        // ARMOR_0 = 59: head/body/legs.
        wear(&mut peer, 59, 3800);
        wear(&mut peer, 60, 3801);
        wear(&mut peer, 61, 3802);
        assert!(EnchantOwnerFlags::of_net(&peer).squire_t2, "3800/3801/3802 = setSquireT2");
        wear(&mut peer, 59, 3871);
        wear(&mut peer, 60, 3872);
        wear(&mut peer, 61, 3873);
        assert!(
            EnchantOwnerFlags::of_net(&peer).squire_t2,
            "3871/3872/3873 = Squire T3 also sets setSquireT2"
        );
        // Apprentice T3 (3874/3875/3876) is not Squire T2.
        wear(&mut peer, 59, 3874);
        wear(&mut peer, 60, 3875);
        wear(&mut peer, 61, 3876);
        assert!(!EnchantOwnerFlags::of_net(&peer).squire_t2);
    }

    /// A04-0164 — `Player.cs:12088-12119`: the buff loop overwrites
    /// `meleeEnchant` slot by slot, so the LAST occupied imbue slot wins
    /// (the port used to stop at the first).
    #[test]
    fn a04_0164_remote_melee_enchant_last_buff_slot_wins() {
        let mut peer = crate::net::PlayerNet::default();
        peer.buffs = vec![71, 79];
        assert_eq!(
            EnchantOwnerFlags::of_net(&peer).melee_enchant,
            8,
            "buff 79 in a later slot overrides buff 71"
        );
        peer.buffs = vec![79, 71];
        assert_eq!(EnchantOwnerFlags::of_net(&peer).melee_enchant, 1);
        peer.buffs = vec![71, 73, 74, 75, 76, 77, 78, 79];
        assert_eq!(EnchantOwnerFlags::of_net(&peer).melee_enchant, 8);
    }

    /// A04-0165 — the whip enchantment anchor resolves to the live player's
    /// `GetArmPosition()` (`Projectile.cs:49164`), not the centre; without a
    /// live player it falls back to the supplied centre tuple.
    #[test]
    fn a04_0165_enchant_owner_arm_uses_get_arm_position() {
        let w = ground_air();
        let mut pl = crate::player::Player::spawn(&w);
        pl.body_frame = 5;
        pl.facing = 1;
        let center = pl.center();
        let arm = enchant_owner_arm(Some(&pl), Some(center)).expect("arm");
        let expected = crate::projectile_ai_kites::get_arm_position(&pl, 0);
        assert_eq!(arm, (expected.x, expected.y));
        let (cx, cy) = center;
        assert!(
            (arm.0 - cx).abs() > 0.5 || (arm.1 - cy).abs() > 0.5,
            "the arm anchor differs from the player centre"
        );
        assert_eq!(enchant_owner_arm(None, Some(center)), Some(center));
        assert_eq!(enchant_owner_arm(None, None), None);
    }

    /// W4-d53 batch 3 — `Projectile.cs:22280-22291`: the STAGED SuperStar
    /// 728 emitter's census — per iteration the `Next(8)` gate, then (on a
    /// pass) the type-228 Direct block (the six default rolls + the 228
    /// tweak draw). The velocity blend is deterministic (no draws). The
    /// post-arms write ×0.25 vel, scale 1.3, noGravity.
    #[test]
    fn w4_d53_super_star_staged_emitter_census() {
        let w = ground_air();
        let c = ctx(&w);
        let pos = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        let vel = Vec2::new(7.0, -3.0);
        let mut rng = UnifiedRandom::new(53);
        let mut probe = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        let mut passes = 0;
        for tick in 0..200 {
            for i in 0..2 {
                super_star_dust(&mut rng, &mut dust, &c, &w, pos, 24, 24, vel, i);
                if probe.next_max(8) == 0 {
                    passes += 1;
                    burst_block(&mut probe, 228, 24, 24);
                }
            }
            assert_eq!(rng.peek(), probe.peek(), "super star stream @{tick}");
            for s in dust.slots_mut() {
                s.active = false;
            }
        }
        assert!(passes > 10, "the 1-in-8 gates fired {passes}/400");
        // The post-fields on a fresh pass, for BOTH loop indices: the
        // velocity blend's RotatedBy angle is +π/8 for i=0 and −π/8 for i=1
        // (`Projectile.cs:22289`). The type-228 tweak rewrites vy before the
        // ×0.25 scale and the ±π/8 velocity blend.
        for i in 0..2i32 {
            let mut rng = UnifiedRandom::new(0);
            let mut probe = UnifiedRandom::new(0);
            let mut dust = DustPool::new();
            loop {
                super_star_dust(&mut rng, &mut dust, &c, &w, pos, 24, 24, vel, i);
                if probe.next_max(8) != 0 {
                    continue;
                }
                // Mirror NewDustDirect(position, 24, 24, 228, 0, 0, 127): the
                // six default-block draws then the type-228 tweak draw.
                let _ = probe.next_max(20);
                let _ = probe.next_max(20);
                let mut vx = probe.next_range(-20, 21) as f32 * 0.1;
                let _ = probe.next_range(-20, 21);
                let _ = probe.next_max(3);
                let _ = probe.next_range(-20, 21);
                let vy = probe.next_range(-10, 6) as f32 * 0.1;
                vx *= 0.3;
                assert_eq!(rng.peek(), probe.peek(), "super star fresh pass i={i}");
                let mut exp = Vec2::new(vx, vy);
                exp *= 0.25;
                let angle = std::f32::consts::FRAC_PI_8 * (1.0 - (2 * i) as f32);
                exp += crate::bow_launch::rotated_by(vel, angle as f64) * 0.2;
                let d = dust.slot(0);
                assert_eq!(d.velocity, exp, "post-arm velocity blend i={i}");
                assert_eq!(d.dust_type, 228);
                assert_eq!(d.alpha, 127);
                assert_eq!(d.scale, 1.3);
                assert!(d.no_gravity);
                break;
            }
        }
    }

    // --- W4-d53 batch 4: the wet entry/exit splash (WRITTEN NOT RUN) --------

    /// The wet-splash census per kind: TEN dust, each the six default rolls
    /// (`Dust.cs:170-190`); types 308/152/35/33 draw NO extra tweak roll
    /// (the `:214-252` arms are deterministic); the shimmer arm adds ONE
    /// `Next(6)` colour pick per dust AFTER the spawn. The mirror replays
    /// 200 edges per kind from one seed on the empty-pool path.
    #[test]
    fn w4_d53_wet_splash_draws_match_the_oracle() {
        let w = ground_air();
        let c = ctx(&w);
        let pos = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        for (kind, ty) in [
            (SplashKind::Shimmer, 308),
            (SplashKind::Honey, 152),
            (SplashKind::Water, 33),
            (SplashKind::Lava, 35),
        ] {
            for entry in [true, false] {
                let mut rng = UnifiedRandom::new(53);
                let mut probe = UnifiedRandom::new(53);
                let mut dust = DustPool::new();
                for tick in 0..200 {
                    drain_burst(
                        &mut rng, &mut dust, &c, &w, 0,
                        DustBurst::WetSplash { pos, w: 10, h: 10, entry, kind },
                    );
                    for _ in 0..10 {
                        burst_block(&mut probe, ty, 10 + 12, 24);
                        if kind == SplashKind::Shimmer {
                            probe.next_max(6);
                        }
                    }
                    assert_eq!(rng.peek(), probe.peek(), "{kind:?} entry={entry} @{tick}");
                    for s in dust.slots_mut() {
                        s.active = false;
                    }
                }
            }
        }
    }

    /// The wet-splash post-fields (`:16852-16855` etc.): scale 1.3 flat,
    /// noGravity, the per-kind vy kick + ×2.5 vx; honey/water/lava alpha
    /// 100, shimmer NO alpha write (the pool default 0 survives). The water
    /// dust type follows `dustWater(water_style)`.
    #[test]
    fn w4_d53_wet_splash_writes_the_post_fields() {
        let w = ground_air();
        let c = ctx(&w);
        let pos = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        for (kind, ty, kick) in [
            (SplashKind::Shimmer, 308, -4.0f32),
            (SplashKind::Honey, 152, -1.0),
            (SplashKind::Water, 33, -4.0),
            (SplashKind::Lava, 35, -1.5),
        ] {
            let mut rng = UnifiedRandom::new(0);
            let mut probe = UnifiedRandom::new(0);
            let mut dust = DustPool::new();
            drain_burst(
                &mut rng, &mut dust, &c, &w, 0,
                DustBurst::WetSplash { pos, w: 10, h: 10, entry: true, kind },
            );
            assert_eq!(dust.slots().iter().filter(|s| s.active).count(), 10, "{kind:?}");
            for s in dust.slots().iter().filter(|s| s.active) {
                assert_eq!(s.dust_type, ty, "{kind:?} type");
                assert_eq!(s.scale, 1.3, "{kind:?} scale");
                assert!(s.no_gravity, "{kind:?} noGravity");
                if kind == SplashKind::Shimmer {
                    assert_eq!(s.alpha, 0, "shimmer writes NO alpha");
                } else {
                    assert_eq!(s.alpha, 100, "{kind:?} alpha");
                }
                // Mirror the ten spawn blocks (box 22×24, type `ty`) on a
                // probe stream, apply the per-type tweak from `Dust.cs:214-252`
                // and the post arms (`Projectile.cs:16862-16865` etc.):
                // `velocity.Y += kick`, `velocity.X *= 2.5`. Shimmer also
                // draws its colour roll AFTER the spawn.
                let _ = probe.next_max(22 - 4);
                let _ = probe.next_max(24 - 4);
                let mut vx = probe.next_range(-20, 21) as f32 * 0.1;
                let mut vy = probe.next_range(-20, 21) as f32 * 0.1;
                let _ = probe.next_max(3);
                let _ = probe.next_range(-20, 21);
                match kind {
                    SplashKind::Shimmer | SplashKind::Water => {
                        vx *= 0.5;
                        vy *= 0.5;
                        vy += 1.0;
                    }
                    SplashKind::Honey | SplashKind::Lava => {
                        vx *= 0.1;
                        vy = -0.5;
                    }
                }
                vy += kick;
                vx *= 2.5;
                if kind == SplashKind::Shimmer {
                    probe.next_max(6);
                }
                assert_eq!(s.velocity, Vec2::new(vx, vy), "{kind:?} velocity post-arms");
            }
            assert_eq!(rng.peek(), probe.peek(), "{kind:?} stream");
        }
        // The water style feeds dustWater: style 7 → type 103.
        let mut rng = UnifiedRandom::new(0);
        let mut dust = DustPool::new();
        drain_burst(
            &mut rng, &mut dust, &c, &w, 7,
            DustBurst::WetSplash { pos, w: 10, h: 10, entry: true, kind: SplashKind::Water },
        );
        assert_eq!(dust.slot(0).dust_type, 103, "dustWater(7)");
    }

    /// The box asymmetry (`:16851` vs `:16973`): the entry water box keeps
    /// the `- 8` y-inset; the EXIT water box drops it. Every other kind
    /// keeps the `- 8` on both edges. The pool's position jitter rides on
    /// top, so the pin reads the box ANCHOR via the dust's position minus
    /// the default-block inset (the 0×0 clamp is not in play: 22×24 box).
    #[test]
    fn w4_d53_wet_splash_exit_water_box_drops_the_inset() {
        let w = ground_air();
        let c = ctx(&w);
        let pos = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        // Drive BOTH arms through drain_burst from the same seed: the box is
        // the same 22×24, so the jitter draws are identical and the entry
        // anchor (pos.y + h/2 − 8, `Projectile.cs:16901`) vs the exit water
        // anchor (pos.y + h/2, `:16983`) shows up as an exact 8 px y gap.
        let mut rng_in = UnifiedRandom::new(0);
        let mut dust_in = DustPool::new();
        drain_burst(
            &mut rng_in, &mut dust_in, &c, &w, 0,
            DustBurst::WetSplash { pos, w: 10, h: 10, entry: true, kind: SplashKind::Water },
        );
        let mut rng_out = UnifiedRandom::new(0);
        let mut dust_out = DustPool::new();
        drain_burst(
            &mut rng_out, &mut dust_out, &c, &w, 0,
            DustBurst::WetSplash { pos, w: 10, h: 10, entry: false, kind: SplashKind::Water },
        );
        let inside: Vec<_> = dust_in.slots().iter().filter(|s| s.active).collect();
        let outside: Vec<_> = dust_out.slots().iter().filter(|s| s.active).collect();
        assert_eq!(inside.len(), 10, "entry water splash count");
        assert_eq!(outside.len(), 10, "exit water splash count");
        let mut probe = UnifiedRandom::new(0);
        for (e, x) in inside.iter().zip(outside.iter()) {
            // The two position jitters of the NewDust default block.
            let jx = probe.next_max(22 - 4) as f32;
            let jy = probe.next_max(24 - 4) as f32;
            // Remaining default-block draws (velocity x2, frame, scale);
            // type 33 draws no tweak roll.
            let _ = (probe.next_range(-20, 21), probe.next_range(-20, 21));
            let _ = probe.next_max(3);
            let _ = probe.next_range(-20, 21);
            let ex = pos.x - 6.0 + jx + 4.0;
            let in_y = pos.y + 5.0 - 8.0 + jy + 4.0;
            let out_y = pos.y + 5.0 + jy + 4.0;
            assert_eq!(e.position, Vec2::new(ex, in_y), "entry anchor keeps −8");
            assert_eq!(x.position, Vec2::new(ex, out_y), "exit water anchor drops −8");
            assert_eq!(e.position.x, x.position.x);
            assert_eq!(x.position.y - e.position.y, 8.0, "the exit drops the −8");
        }
    }

    /// The queue half: a shot driven into a pond queues the entry splash
    /// (the dust burst AND the case-19 style-1 play); leaving the pond
    /// queues the exit. The machine's wetCount gates the churn.
    #[test]
    fn w4_d53_the_tick_queues_the_wet_splash() {
        use crate::projectile::{FlailInputs, ProjectilePool, YoyoInputs};
        use tr_core::tile::LiquidKind;
        let mut w = ground_air();
        for x in 55..65 {
            for y in 98..104 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
                w.tiles[i].set_liquid_kind(LiquidKind::Water);
            }
        }
        let mut pool = ProjectilePool::new();
        // The shuriken (3): aiStyle 2, tileCollide, no liquid kill arm —
        // spawned DRY just above the pond (`Projectile.cs:10952-10958` seeds
        // `wet` from `WetCollision` at spawn, so a spawn inside the water starts
        // already wet and has no entry edge), moving down fast enough that the
        // first tick's move lands the 22x22 box in the pond's top row.
        pool.spawn_with_data_owned(3, 0, 60.0 * 16.0, 95.0 * 16.0, 0.0, 32.0, 10, 4.0, 0.0, 0.0);
        let mut rng = UnifiedRandom::new(53);
        pool.update(
            &mut w.clone(), &mut [], None, None, None,
            YoyoInputs::default(), FlailInputs::default(), &mut rng, 0, false,
        );
        let bursts = pool.drain_dust_bursts();
        assert!(
            bursts.iter().any(|b| matches!(b, DustBurst::WetSplash { entry: true, kind: SplashKind::Water, .. })),
            "the water entry splash queued"
        );
        assert!(
            pool.drain_splashes().is_empty(),
            "c26824/c26825: the wet edge's sound rides its DustBurst, not drain_splashes"
        );
        // A dry world: the exit edge fires on the next tick.
        let dry = ground_air();
        pool.update(
            &mut dry.clone(), &mut [], None, None, None,
            YoyoInputs::default(), FlailInputs::default(), &mut rng, 0, false,
        );
        let bursts = pool.drain_dust_bursts();
        assert!(
            bursts.iter().any(|b| matches!(b, DustBurst::WetSplash { entry: false, kind: SplashKind::Water, .. })),
            "the water exit splash queued"
        );
    }

    /// W4-d53 FINAL — `Projectile.cs:18960-18988`: the 1053 impact pair draws
    /// NO argument rolls — 10 iterations × two type-6 default blocks (each
    /// with the `:214-219` tweak's extra `Next(-10,6)`), box (31, 23) at
    /// (pos.x, pos.y+8). The post-arms: puff A ×8 vel + noGravity, puff B
    /// ×2 then ×1.5 X / −2 Y.
    #[test]
    fn w4_d53_lava_boulder_impact_census_and_post_fields() {
        let w = ground_air();
        let c = ctx(&w);
        let pos = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        let mut rng = UnifiedRandom::new(53);
        let mut probe = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        lava_boulder_impact_dust(&mut rng, &mut dust, &c, &w, pos, 31, 31);
        for _ in 0..10 {
            burst_block(&mut probe, 6, 31, 23);
            burst_block(&mut probe, 6, 31, 23);
        }
        assert_eq!(rng.peek(), probe.peek(), "the 10×2 type-6 census (no argument draws)");
        assert_eq!(dust.slots().iter().filter(|s| s.active).count(), 20);
        let mut mprobe = UnifiedRandom::new(53);
        for (i, s) in dust.slots().iter().filter(|s| s.active).enumerate() {
            assert_eq!(s.dust_type, 6);
            assert_eq!(s.alpha, 100);
            // Mirror the type-6 NewDust block (box 31×23): the default draws,
            // then the `:214-219` tweak (vy = Next(-10,6)·0.1, vx ×0.3).
            let _ = mprobe.next_max(31 - 4);
            let _ = mprobe.next_max(23 - 4);
            let mut vx = mprobe.next_range(-20, 21) as f32 * 0.1;
            let _ = mprobe.next_range(-20, 21);
            let _ = mprobe.next_max(3);
            let _ = mprobe.next_range(-20, 21);
            let vy = mprobe.next_range(-10, 6) as f32 * 0.1;
            vx *= 0.3;
            // True bands: (1 ± 0.2) × Scale × 0.7 (Dust.cs:190-191, :221-225):
            // Scale 2 → 1.12..=1.68, Scale 1.25 → 0.70..=1.05.
            if i % 2 == 0 {
                assert!(s.no_gravity, "the scale-2 puff floats");
                assert!(
                    (1.12 - 1e-4..=1.68 + 1e-4).contains(&s.scale),
                    "scale-2 band: {}",
                    s.scale
                );
                let mut exp = Vec2::new(vx, vy);
                exp *= 8.0;
                assert_eq!(s.velocity, exp, "puff A velocity ×8");
            } else {
                assert!(!s.no_gravity, "the scale-1.25 puff falls");
                assert!(
                    (0.70 - 1e-4..=1.05 + 1e-4).contains(&s.scale),
                    "scale-1.25 band: {}",
                    s.scale
                );
                let mut exp = Vec2::new(vx, vy);
                exp *= 2.0;
                exp.x *= 1.5;
                exp.y -= 2.0;
                assert_eq!(s.velocity, exp, "puff B velocity ×2, X×1.5, Y−2");
            }
        }
    }

    /// W4-d53 FINAL — `Projectile.cs:19261-19265`: the 1048 bounce dust draws
    /// the rectangle's X float THEN Y float per iteration (the
    /// NextVector2FromRectangle pair), then the type-322 default block (no
    /// tweak draw); the anchor is the pair − Vector2.One, the box 2×2 clamps
    /// to 5×5 inside new_dust. The speed arguments are arithmetic only.
    #[test]
    fn w4_d53_poulder_bounce_census_and_anchor() {
        let w = ground_air();
        let c = ctx(&w);
        let pos = Vec2::new(60.0 * 16.0 + 0.7, 100.0 * 16.0 + 0.9);
        let vel = Vec2::new(-3.0, 4.0);
        let mut rng = UnifiedRandom::new(53);
        let mut mirror = UnifiedRandom::new(53);
        let mut dust = DustPool::new();
        let mut mdust = DustPool::new();
        poulder_bounce_dust(&mut rng, &mut dust, &c, &w, pos, 31, 31, vel);
        // Mirror the C# pair-then-block order per iteration through the same
        // pool call and compare the RNG-derived records (position, velocity):
        // a peek() check only compares consumed-sample counts, and the same
        // 80 samples in any order give the same peek().
        let rx = pos.x as i32;
        let ry = pos.y as i32;
        let mut mids = [0usize; 10];
        for mid in mids.iter_mut() {
            let vx = rx as f32 + mirror.next_float() * 31.0;
            let vy = ry as f32 + mirror.next_float() * 31.0;
            *mid = mdust.new_dust(
                &mut mirror, &c, &w, Vec2::new(vx - 1.0, vy - 1.0), 2, 2, 322,
                -vel.x * 0.5, -vel.y * 0.5, 0, Color::default(), 1.0,
            );
        }
        // `:19266-19273` — the 2+Next(2) PooFly loop: Next(2) per loop test,
        // the rectangle pair, then the 7 `Prepare` draws per fly.
        let mut flies = 0i32;
        while flies < 2 + mirror.next_range(0, 2) {
            let _ = (mirror.next_float(), mirror.next_float());
            poo_fly_prepare_draws(&mut mirror);
            flies += 1;
        }
        let act: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        assert_eq!(act.len(), 10);
        for (k, &i) in act.iter().enumerate() {
            assert_eq!(i, mids[k]);
            assert_eq!(dust.slot(i).position, mdust.slot(i).position, "pair-then-block position #{k}");
            assert_eq!(dust.slot(i).velocity, mdust.slot(i).velocity, "pair-then-block velocity #{k}");
        }
        // Negative control: drawing all ten rectangle pairs first and only
        // then the ten type-322 blocks spends the same 80 samples (equal
        // peek), yet the dust records diverge.
        let mut wrong = UnifiedRandom::new(53);
        let mut wdust = DustPool::new();
        let anchors: Vec<Vec2> = (0..10)
            .map(|_| {
                let vx = rx as f32 + wrong.next_float() * 31.0;
                let vy = ry as f32 + wrong.next_float() * 31.0;
                Vec2::new(vx - 1.0, vy - 1.0)
            })
            .collect();
        for at in anchors {
            wdust.new_dust(
                &mut wrong, &c, &w, at, 2, 2, 322,
                -vel.x * 0.5, -vel.y * 0.5, 0, Color::default(), 1.0,
            );
        }
        let mut flies = 0i32;
        while flies < 2 + wrong.next_range(0, 2) {
            let _ = (wrong.next_float(), wrong.next_float());
            poo_fly_prepare_draws(&mut wrong);
            flies += 1;
        }
        assert_eq!(wrong.peek(), mirror.peek(), "wrong order spends the same sample count");
        assert!(
            (0..10).any(|i| {
                wdust.slot(i).position != dust.slot(i).position
                    || wdust.slot(i).velocity != dust.slot(i).velocity
            }),
            "pairs-then-blocks differs from pair-then-block"
        );
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000), "the stream parity after 80 draws");
        // The (int) truncation: 960.7 → 960, 1600.9 → 1600. The anchor rides
        // inside [hitbox − 1, hitbox − 1 + 31) = [959, 990); the pool's jitter
        // adds Next(5−4) + 4 = 4 (the 2×2 box clamps to 5×5 FIRST,
        // Dust.cs:155-171, so Next(1) = 0 and the +4 inset applies) — the
        // final position band is [963, 994). Pin the band, not the pixel.
        for s in dust.slots().iter().filter(|s| s.active) {
            assert_eq!(s.dust_type, 322);
            assert!((963.0..994.0).contains(&s.position.x), "x band: {}", s.position.x);
            assert!((1603.0..1634.0).contains(&s.position.y), "y band: {}", s.position.y);
        }
    }

    /// W4-d53 FINAL — the draw-order census: d3's ladder
    /// (`projectile_ai_boulder::bounce_ladder`, tip 2d01693ca) already carries
    /// the 1053 body inline (`:1096-1117`) and the 1048 per-iteration
    /// rectangle-pair + type-322 block (`:1256-1263`), so
    /// `lava_boulder_impact_dust`/`poulder_bounce_dust` are test-only
    /// duplicates. This witness pins the 1048's C# order
    /// (`Projectile.cs:19261-19265`): the pair THEN the block per dust — the
    /// RNG-derived dust records are compared against the mirror because a
    /// `peek()` oracle compares the raw seed difference only and cannot tell
    /// pair-then-block from ten pairs then ten blocks (both spend 80 samples).
    #[test]
    fn w4_d53_boulder_sites_are_rowed_on_d3() {
        // The rows: `:1864-1872` (1053) and `:9981-9990` (1048), both
        // 31×31 aiStyle 25 trap.
        let w = ground_air();
        let c = ctx(&w);
        let pos = Vec2::new(60.0 * 16.0, 100.0 * 16.0);
        let vel = Vec2::new(1.0, -2.0);
        let mut rng = UnifiedRandom::new(7);
        let mut mirror = UnifiedRandom::new(7);
        let mut dust = DustPool::new();
        let mut mpool = DustPool::new();
        poulder_bounce_dust(&mut rng, &mut dust, &c, &w, pos, 31, 31, vel);
        let rx = pos.x as i32;
        let ry = pos.y as i32;
        for _ in 0..10 {
            let vx = rx as f32 + mirror.next_float() * 31.0;
            let vy = ry as f32 + mirror.next_float() * 31.0;
            mpool.new_dust(
                &mut mirror, &c, &w, Vec2::new(vx - 1.0, vy - 1.0), 2, 2, 322,
                -vel.x * 0.5, -vel.y * 0.5, 0, Color::default(), 1.0,
            );
        }
        let mut flies = 0i32;
        while flies < 2 + mirror.next_range(0, 2) {
            let _ = (mirror.next_float(), mirror.next_float());
            poo_fly_prepare_draws(&mut mirror);
            flies += 1;
        }
        for i in 0..10 {
            assert_eq!(dust.slot(i).position, mpool.slot(i).position, "1048 dust {i} position");
            assert_eq!(dust.slot(i).velocity, mpool.slot(i).velocity, "1048 dust {i} velocity");
            assert_eq!(dust.slot(i).dust_type, 322);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }
}


// ---------------------------------------------------------------------------
// Witness tests-as-code — WRITTEN NOT RUN (code-only mode, W4-e3 batch 1).
// Verified by re-reading the cited C# and mirroring every draw through the
// same pool call on a twin stream; run with
// `cargo test -p tr-app projectile_dust` once a compiler is available.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::UnifiedRandom;

    fn world() -> World {
        World::new("e3".into(), 200, 200)
    }

    /// A permissive ctx: the whole world on-screen, the full budget — the
    /// pool never culls (the `update_rng` scratch convention).
    fn ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(3200.0, 3200.0),
            max_dust_to_draw: 6000,
        }
    }

    fn active(pool: &DustPool) -> Vec<usize> {
        (0..6000).filter(|&i| pool.slot(i).active).collect()
    }

    fn proj(kind: u16) -> Projectile {
        Projectile {
            active: true,
            kind,
            pos: Vec2::new(1000.0, 900.0),
            vel: Vec2::new(4.0, 2.0),
            w: 10.0,
            h: 10.0,
            direction: 1,
            ..Default::default()
        }
    }

    /// C# `Resize(new_w, new_h)` (`Projectile.cs:22492-22495`): keeps the old
    /// centre — `position = Center; width = new_w; height = new_h;
    /// Center = position` → `position = old_centre - new_size / 2`.
    fn resize_recenter(p: &mut Projectile, new_w: f32, new_h: f32) {
        let (cx, cy) = p.center();
        p.pos = Vec2::new(cx - new_w * 0.5, cy - new_h * 0.5);
        p.w = new_w;
        p.h = new_h;
    }

    /// `:23367-23374` — the 93 head: the Next(5) gate draws every tick; a
    /// passed gate spawns one dust-57 with the direction kick and the ×0.3
    /// damp. Mirrored over 20 ticks: identical records + stream position.
    #[test]
    fn w4_e3_b1_head93_gates_every_tick_and_damps() {
        let w = world();
        let c = ctx();
        let p = proj(93);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(11);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(11);
        for _ in 0..20 {
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style2_head_93(&p, &w, &mut d);
            if mirror.next_range(0, 5) == 0 {
                let idx = mpool.new_dust(
                    &mut mirror, &c, &w, p.pos, 10, 10, 57,
                    p.vel.x * 0.2 + (p.direction as f32) * 3.0, p.vel.y * 0.2, 100,
                    Color::default(), 1.0,
                );
                let md = mpool.slot_mut(idx);
                md.no_gravity = true;
                md.fade_in = 1.0;
                md.velocity.x *= 0.3;
                md.velocity.y *= 0.3;
            }
        }
        let act = active(&pool);
        assert_eq!(act.len(), active(&mpool).len());
        assert!(!act.is_empty(), "seed 11 passes the 1-in-5 gate in 20 ticks");
        for &i in &act {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).dust_type, 57);
            assert!(pool.slot(i).no_gravity);
            assert_eq!(pool.slot(i).fade_in, 1.0);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // `Projectile.cs:23369` — the kick is `direction * 3`, not a constant
        // +3: a direction=-1 run mirrors the -3.0 kick (a hardcoded +3 fails).
        let mut p_back = proj(93);
        p_back.direction = -1;
        let mut bpool = DustPool::new();
        let mut brng = UnifiedRandom::new(11);
        let mut mbpool = DustPool::new();
        let mut bmirror = UnifiedRandom::new(11);
        for _ in 0..20 {
            let mut d = ProjDust { pool: &mut bpool, ctx: &c, rng: &mut brng };
            style2_head_93(&p_back, &w, &mut d);
            if bmirror.next_range(0, 5) == 0 {
                let idx = mbpool.new_dust(
                    &mut bmirror, &c, &w, p_back.pos, 10, 10, 57,
                    p_back.vel.x * 0.2 + (p_back.direction as f32) * 3.0,
                    p_back.vel.y * 0.2, 100, Color::default(), 1.0,
                );
                let md = mbpool.slot_mut(idx);
                md.no_gravity = true;
                md.fade_in = 1.0;
                md.velocity.x *= 0.3;
                md.velocity.y *= 0.3;
            }
        }
        let b_act = active(&bpool);
        assert_eq!(b_act.len(), active(&mbpool).len());
        assert!(!b_act.is_empty(), "seed 11 passes the gate for direction=-1 too");
        for &i in &b_act {
            assert_eq!(bpool.slot(i).velocity, mbpool.slot(i).velocity);
            assert!(bpool.slot(i).velocity.x < 0.0, "the direction=-1 kick is negative");
        }
        assert_eq!(brng.next_range(0, 1000), bmirror.next_range(0, 1000));
        // A non-93 kind draws nothing at all.
        let mut pool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(11);
        let mut d2 = ProjDust { pool: &mut pool2, ctx: &c, rng: &mut rng2 };
        style2_head_93(&proj(48), &w, &mut d2);
        assert!(active(&pool2).is_empty());
        assert_eq!(rng2.next_range(0, 1000), UnifiedRandom::new(11).next_range(0, 1000));
    }

    /// `:23375-23397` — the 968 burst: 8 dusts, the scale arg's NextFloat
    /// BEFORE the pool internals, then RotatedByRandom's two NextDouble +
    /// the velocity NextFloat. The owner-speed remap clamps at 0.5 for a
    /// length-5 velocity. Mirrored record-for-record.
    #[test]
    fn w4_e3_b1_burst968_mirrors_the_argument_order() {
        let w = world();
        let c = ctx();
        let p = proj(968);
        let owner_vel = Vec2::new(3.0, 4.0);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(21);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(21);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style2_burst_968(&p, &w, &mut d, owner_vel);
        // Mirror: num2 = Remap(5, 0, 3, 0, 0.5) = 0.5 (clamped).
        let num2 = 0.5f32;
        let (cx, cy) = p.center();
        let anchor = Vec2::new(cx - 8.0, cy - 8.0)
            + crate::bow_launch::safe_normalize(p.vel, Vec2::ZERO) * 25.0;
        for _ in 0..8 {
            let scale = 0.75 + mirror.next_float() * 0.3;
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, anchor, 16, 16, 31,
                p.vel.x, p.vel.y, 50, Color::default(), scale,
            );
            let angle = mirror.next_double() * 0.699999988079071
                - mirror.next_double() * 0.699999988079071;
            let mut vel = crate::bow_launch::rotated_by(p.vel * (0.2 + num2), angle)
                + owner_vel * 0.25;
            vel *= mirror.next_float();
            let md = mpool.slot_mut(idx);
            md.velocity = vel;
            md.fade_in = 0.1;
            md.position -= md.velocity;
            md.no_gravity = true;
        }
        assert_eq!(active(&pool).len(), 8);
        for i in 0..8 {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).fade_in, 0.1);
            assert!(pool.slot(i).no_gravity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// `:23434-23595` — the 162/281 burst (10× dust-31 + 5× dust-6 pairs =
    /// 20 dusts) and the trailing gore TYPE draw. Mirrored; the stream
    /// after the burst equals the mirror's (the Next(61,64) stays).
    #[test]
    fn w4_e3_b1_burst31_6_counts_and_keeps_the_gore_type_draw() {
        let w = world();
        let c = ctx();
        let p = proj(162);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(31);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(31);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style2_burst_31_6(&p, &w, &mut d, 10, 5, 1.5, None);
        for _ in 0..10 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 10, 10, 31,
                0.0, 0.0, 100, Color::default(), 1.5,
            );
            let md = mpool.slot_mut(idx);
            md.velocity *= 0.5;
            md.velocity += p.vel * 0.1;
        }
        for _ in 0..5 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 10, 10, 6,
                0.0, 0.0, 100, Color::default(), 2.0,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.velocity *= 3.0;
            md.velocity += p.vel * 0.2;
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 10, 10, 6,
                0.0, 0.0, 100, Color::default(), 1.0,
            );
            let md = mpool.slot_mut(idx);
            md.velocity *= 2.0;
            md.velocity += p.vel * 0.3;
        }
        let _ = mirror.next_range(61, 64);
        // A04-0163 — `Gore.NewGore`'s two kicks (`Gore.cs:1401-1402`).
        let _ = mirror.next_range(10, 31);
        let _ = mirror.next_range(-20, 21);
        assert_eq!(active(&pool).len(), 20);
        for i in 0..20 {
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).dust_type, mpool.slot(i).dust_type);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The 240 shell's (7, 3) shape: 7 + 3*2 = 13 dusts.
        let mut pool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(31);
        let mut d2 = ProjDust { pool: &mut pool2, ctx: &c, rng: &mut rng2 };
        style2_burst_31_6(&proj(240), &w, &mut d2, 7, 3, 1.25, None);
        assert_eq!(active(&pool2).len(), 13);
    }

    /// `:23596-23615` — the 497 trail: one dust-27 per tick, the centre
    /// blend, noGravity, ×0.3 velocity − 0.1·vel. Mirrored.
    #[test]
    fn w4_e3_b1_trail497_blends_to_the_centre() {
        let w = world();
        let c = ctx();
        let p = proj(497);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(41);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(41);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style2_trail_497(&p, &w, &mut d);
        let idx = mpool.new_dust(
            &mut mirror, &c, &w, p.pos, 10, 10, 27,
            p.vel.x, p.vel.y, 100, Color::default(), 1.2,
        );
        let (cx, cy) = p.center();
        let md = mpool.slot_mut(idx);
        md.position = (md.position + Vec2::new(cx, cy)) / 2.0;
        md.no_gravity = true;
        md.velocity *= 0.3;
        md.velocity -= p.vel * 0.1;
        assert_eq!(active(&pool).len(), 1);
        assert_eq!(pool.slot(0).position, mpool.slot(0).position);
        assert_eq!(pool.slot(0).velocity, mpool.slot(0).velocity);
        assert!(pool.slot(0).no_gravity);
        assert_eq!(pool.slot(0).dust_type, 27);
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// The off-screen cull (`Dust.cs:102-108`): a spawn outside the widened
    /// screen box returns the sentinel and consumes NO pool internals — the
    /// 497 trail (no gate) draws nothing when the ctx is far away.
    #[test]
    fn w4_e3_b1_offscreen_cull_consumes_no_internals() {
        let w = world();
        let far = SpawnCtx {
            screen_position: Vec2::new(100000.0, 100000.0),
            screen_size: Vec2::new(800.0, 600.0),
            ..ctx()
        };
        let p = proj(497);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(51);
        let mut d = ProjDust { pool: &mut pool, ctx: &far, rng: &mut rng };
        style2_trail_497(&p, &w, &mut d);
        assert!(active(&pool).is_empty(), "the cull returns the sentinel");
        assert_eq!(
            rng.next_range(0, 1000),
            UnifiedRandom::new(51).next_range(0, 1000),
            "no pool internals were drawn"
        );
    }

    /// W4-e3 batch 2 — `:23707-23745`: the spark window's dust-6 (the 979's
    /// dust-135) with the centre blend, ×2 velocity, ×1.6 scale, +vel. The
    /// dust-6/135 per-type tweak (`Dust.cs:221-226`) rolls ONE extra range
    /// and rewrites velocity.Y / ×0.3 X / ×0.7 scale BEFORE the post-arms —
    /// mirrored record-for-record.
    #[test]
    fn w4_e3_b2_spark_dust_blends_and_rides_the_type_tweak() {
        let w = world();
        let c = ctx();
        for kind in [504u16, 979] {
            let p = proj(kind);
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(61);
            let mut mpool = DustPool::new();
            let mut mirror = UnifiedRandom::new(61);
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style2_spark_dust(&p, &w, &mut d);
            let dust_type = if kind != 979 { 6 } else { 135 };
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 10, 10, dust_type,
                0.0, 0.0, 150, Color::default(), 1.0,
            );
            let (cx, cy) = p.center();
            let md = mpool.slot_mut(idx);
            md.position = (md.position + Vec2::new(cx, cy)) / 2.0;
            md.no_gravity = true;
            md.velocity *= 2.0;
            md.scale *= 1.6;
            md.velocity += p.vel;
            assert_eq!(active(&pool).len(), 1, "kind {kind}");
            assert_eq!(pool.slot(0).position, mpool.slot(0).position);
            assert_eq!(pool.slot(0).velocity, mpool.slot(0).velocity);
            assert_eq!(pool.slot(0).scale, mpool.slot(0).scale);
            assert_eq!(pool.slot(0).dust_type, dust_type);
            assert!(pool.slot(0).no_gravity);
            assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        }
    }

    /// W4-e3 batch 2 — `:23800-23822`: the 306 trail's four dust-184 sit at
    /// centre − vel/4·i with zero velocity and scale 0.7 (the post-writes
    /// overwrite the jittered positions exactly). Mirrored.
    #[test]
    fn w4_e3_b2_trail306_pins_the_four_positions() {
        let w = world();
        let c = ctx();
        let p = proj(306);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(71);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(71);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style2_trail_306(&p, &w, &mut d);
        let (cx, cy) = p.center();
        for i in 0..4 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 10, 10, 184,
                0.0, 0.0, 0, Color::default(), 1.0,
            );
            let md = mpool.slot_mut(idx);
            md.position.x = cx - p.vel.x / 4.0 * i as f32;
            md.position.y = cy - p.vel.y / 4.0 * i as f32;
            md.velocity *= 0.0;
            md.scale = 0.7;
        }
        assert_eq!(active(&pool).len(), 4);
        for i in 0..4 {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, Vec2::ZERO);
            assert_eq!(pool.slot(i).scale, 0.7);
            assert_eq!(pool.slot(i).dust_type, 184);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 batch 2 — `:23876-23879`: the 54 tail's Next(20) gate draws
    /// every tick the 54 flies; a passed gate spawns one dust-40 with the
    /// ×0.1 velocity and scale 0.75. Mirrored over 40 ticks.
    #[test]
    fn w4_e3_b2_tail54_gates_every_tick() {
        let w = world();
        let c = ctx();
        let p = proj(54);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(81);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(81);
        for _ in 0..40 {
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style2_tail_54(&p, &w, &mut d);
            if mirror.next_range(0, 20) == 0 {
                mpool.new_dust(
                    &mut mirror, &c, &w, p.pos, 10, 10, 40,
                    p.vel.x * 0.1, p.vel.y * 0.1, 0, Color::default(), 0.75,
                );
            }
        }
        let act = active(&pool);
        assert_eq!(act.len(), active(&mpool).len());
        assert!(!act.is_empty(), "seed 81 passes the 1-in-20 gate in 40 ticks");
        for &i in &act {
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).scale, mpool.slot(i).scale);
            assert_eq!(pool.slot(i).dust_type, 40);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 batch 2 — `:23972-24002`: the Vilethorn crossing burst is
    /// 3× dust-18 + 1× dust-14 (the else arm); the Nettle 150-152 arm is
    /// 8× dust-7 noGravity ×0.5. Mirrored; the 493/494 arm's per-dust
    /// Next(68,71) type draw rides BEFORE the pool internals.
    #[test]
    fn w4_e3_b2_fade_burst_shapes_per_kind() {
        let w = world();
        let c = ctx();
        // The Vilethorn else arm: 3 dust-18 + 1 dust-14.
        let p = proj(7);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(91);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(91);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style4_fade_burst(&p, &w, &mut d);
        for _ in 0..3 {
            mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 10, 10, 18,
                p.vel.x * 0.025, p.vel.y * 0.025, 170, Color::default(), 1.2,
            );
        }
        mpool.new_dust(
            &mut mirror, &c, &w, p.pos, 10, 10, 14,
            0.0, 0.0, 170, Color::default(), 1.1,
        );
        assert_eq!(active(&pool).len(), 4);
        for i in 0..4 {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).dust_type, mpool.slot(i).dust_type);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The Nettle arm: 8 dust-7, noGravity, ×0.5 velocity.
        let n = proj(150);
        let mut npool = DustPool::new();
        let mut nrng = UnifiedRandom::new(91);
        let mut nd = ProjDust { pool: &mut npool, ctx: &c, rng: &mut nrng };
        style4_fade_burst(&n, &w, &mut nd);
        assert_eq!(active(&npool).len(), 8);
        for i in 0..8 {
            assert_eq!(npool.slot(i).dust_type, 7);
            assert!(npool.slot(i).no_gravity);
        }
        // The 493/494 arm: 8 dusts, each type drawn Next(68,71) first.
        let s = proj(493);
        let mut spool = DustPool::new();
        let mut srng = UnifiedRandom::new(91);
        let mut smirror = UnifiedRandom::new(91);
        let mut sd = ProjDust { pool: &mut spool, ctx: &c, rng: &mut srng };
        style4_fade_burst(&s, &w, &mut sd);
        assert_eq!(active(&spool).len(), 8);
        // The mirror replays the FULL draw sequence: the Next(68,71) pick
        // first, then the pool internals, then the post-arms.
        for i in 0..8 {
            let t = smirror.next_range(68, 71);
            let mi = mpool.new_dust(
                &mut smirror, &c, &w, s.pos, 10, 10, t,
                s.vel.x * 0.025, s.vel.y * 0.025, 200, Color::default(), 1.3,
            );
            let md = mpool.slot_mut(mi);
            md.no_gravity = true;
            md.velocity *= 0.5;
            assert_eq!(spool.slot(i).dust_type, t, "the type arg precedes the internals");
            assert_eq!(spool.slot(i).position, md.position);
            assert_eq!(spool.slot(i).velocity, md.velocity);
            assert!(spool.slot(i).no_gravity);
        }
        assert_eq!(srng.next(), smirror.next(), "the streams stay aligned");
    }


    /// W4-e3 batch 3 - `:24144-24161`: the 503 spark's Next(16) gate + the
    /// RotatedByRandom(π/2) direction pair + the Next(48) gore gate (always
    /// drawn). Mirrored: the taken branch's dust sits at centre + dir·12
    /// with velocity dir·0.66.
    #[test]
    fn w4_e3_b3_spark503_direction_and_gore_gate() {
        let w = world();
        let c = ctx();
        let p = proj(503);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(101);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(101);
        for _ in 0..32 {
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style5_spark_503(&p, &w, &mut d, None);
            if mirror.next_range(0, 16) == 0 {
                let angle = mirror.next_double() * 1.5707963705062866
                    - mirror.next_double() * 1.5707963705062866;
                let dir = crate::bow_launch::rotated_by(
                    crate::bow_launch::rotated_by(Vec2::X, angle),
                    ((p.vel.y as f64).atan2(p.vel.x as f64) as f32) as f64,
                );
                let idx = mpool.new_dust(
                    &mut mirror, &c, &w, p.pos, 10, 10, 58,
                    p.vel.x * 0.5, p.vel.y * 0.5, 150, Color::default(), 1.2,
                );
                let (cx, cy) = p.center();
                let md = mpool.slot_mut(idx);
                md.velocity = dir * 0.66;
                md.position = Vec2::new(cx, cy) + dir * 12.0;
            }
            let _ = mirror.next_range(0, 48);
        }
        let act = active(&pool);
        assert_eq!(act.len(), active(&mpool).len());
        for &i in &act {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert!((pool.slot(i).velocity.length() - 0.66).abs() < 1e-4);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 batch 3 — `:24162-24178`: the 955 dust-58 gate is Next(20), the
    /// anniversary Next(15) only as the second || operand; the light 0.9
    /// write lands every call; the off-screen gore gate short-circuits its
    /// Next(6); the taken gore branch on an anniversary world draws the
    /// RE-PICK's SECOND Next(4) (`:24168-24171` — the research/240 §3.2
    /// correction, mirrored). Mirrored on both seed flags.
    #[test]
    fn w4_e3_b3_star_dust_anniversary_second_operand() {
        let w = world();
        let c = ctx();
        for anniversary in [false, true] {
            let mut p = proj(955);
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(111);
            let mut mpool = DustPool::new();
            let mut mirror = UnifiedRandom::new(111);
            for _ in 0..40 {
                let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
                style5_star_dust(&mut p, &w, &mut d, anniversary, None);
                if on_screen_wide(&p, &c) && mirror.next_range(0, 6) == 0 {
                    let _ = mirror.next_range(0, 4);
                    if anniversary {
                        let _ = mirror.next_range(0, 4); // the :24170 re-pick
                    }
                    // A04-0163 — `Gore.NewGore`'s two kicks (`Gore.cs:1401-1402`).
                    let _ = mirror.next_range(10, 31);
                    let _ = mirror.next_range(-20, 21);
                }
                if mirror.next_range(0, 20) == 0
                    || (anniversary && mirror.next_range(0, 15) == 0)
                {
                    mpool.new_dust(
                        &mut mirror, &c, &w, p.pos, 10, 10, 58,
                        p.vel.x * 0.5, p.vel.y * 0.5, 150, Color::default(), 1.2,
                    );
                }
            }
            assert_eq!(p.light, 0.9, "the light write");
            assert_eq!(active(&pool).len(), active(&mpool).len());
            assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        }
    }

    /// A04-0163 — `Gore.NewGore` spends two velocity kicks
    /// (`Gore.cs:1401-1402`: Next(10,31) then Next(-20,21)); both `gore =
    /// None` replay arms keep them on the stream (the live arms draw them
    /// inside the pool).
    #[test]
    fn a04_0163_none_gore_replay_arms_spend_the_two_kicks() {
        let w = world();
        let c = ctx();
        let mut hits = 0;
        for seed in 0i32..200 {
            let mut p = proj(12);
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(seed);
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style5_star_dust(&mut p, &w, &mut d, false, None);
            let mut probe = UnifiedRandom::new(seed);
            if on_screen_wide(&p, &c) && probe.next_range(0, 6) == 0 {
                hits += 1;
                let _ = probe.next_range(0, 4); // SelectRandom(16,17,17,17)
                let _ = probe.next_range(10, 31); // Gore.NewGore Y kick
                let _ = probe.next_range(-20, 21); // Gore.NewGore X kick
            }
            if probe.next_range(0, 20) != 0 {
                assert_eq!(rng.peek(), probe.peek(), "star dust stream @seed {seed}");
            }
        }
        assert!(hits > 10, "the 1-in-6 gore gate opened {hits}/200 times");
        // style2_burst_31_6: the None arm is type + both kicks (the w4_e3
        // burst mirror pins the full stream; here the dust count is checked).
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(31);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style2_burst_31_6(&proj(240), &w, &mut d, 7, 3, 1.25, None);
        assert_eq!(active(&pool).len(), 13);
    }

    /// W4-e3 batch 3 - `:24213-24222`: the 723's three-ring dust-267 pair -
    /// 6 dusts (Blue scale 1.0 + White scale 0.4 per ring), noLight +
    /// noGravity, the rotated (0, 12·scale) offset at pos.Y/200 + i·2π + rot.
    #[test]
    fn w4_e3_b3_shooting_star723_six_ring_dusts() {
        let w = world();
        let c = ctx();
        let mut p = proj(723);
        p.scale = 1.5;
        p.rot = 0.3;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(121);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style5_shooting_star(&p, &w, &mut d, None);
        let act = active(&pool);
        assert_eq!(act.len(), 6, "3 rings × (Blue + White)");
        let (cx, cy) = p.center();
        for ring in 0..3 {
            let offset = crate::bow_launch::rotated_by(
                Vec2::new(0.0, 12.0 * p.scale),
                (p.pos.y / 200.0 + ring as f32 * (std::f32::consts::PI * 2.0) + p.rot) as f64,
            );
            let anchor = Vec2::new(cx, cy) + offset - p.vel * 0.5;
            let blue = pool.slot(act[ring * 2]);
            let white = pool.slot(act[ring * 2 + 1]);
            assert_eq!(blue.position, anchor);
            assert_eq!(white.position, anchor);
            assert_eq!(blue.dust_type, 267);
            assert_eq!(blue.color, Color::new(0, 0, 255, 255));
            assert_eq!(white.color, Color::WHITE);
            // The White ring's scale is the 0.4 arg × the pool's jitter
            // (1 ± 0.2, `Dust.cs:197`) — the Blue ring's is 1.0 × jitter.
            // The jitter max is (1 + 20·0.01f)·0.4f = 0.48000001907348633f,
            // 1 ulp above the 0.48f literal (0.47999998927116394) — pin the
            // exact f32 product so k = +20 is not falsely rejected.
            let max_white = (1.0f32 + 20.0f32 * 0.01f32) * 0.4f32;
            assert!(white.scale >= 0.32 && white.scale <= max_white, "0.4 × jitter");
            assert!(blue.scale >= 0.8 && blue.scale <= 1.2, "1.0 × jitter");
            assert!(blue.no_light && blue.no_gravity);
            assert!(white.no_light && white.no_gravity);
            assert_eq!(blue.velocity, p.vel * 0.2 * ring as f32);
        }
        // The 724 draws NOTHING in the block (the C# inner gate omits it).
        let mut pool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(121);
        let mut d2 = ProjDust { pool: &mut pool2, ctx: &c, rng: &mut rng2 };
        style5_shooting_star(&proj(724), &w, &mut d2, None);
        assert!(active(&pool2).is_empty());
        assert_eq!(rng2.next_range(0, 1000), UnifiedRandom::new(121).next_range(0, 1000));
    }

    /// W4-e3 batch 3 — `:24232-24245`: the 9's dust-86 gate (Next(4)) with
    /// the ×0.7 velocity, +0.3·vel and the Next(2) position pull; the gore
    /// gate's Next(20) + Next(16,18) pick stay on the stream. Mirrored.
    #[test]
    fn w4_e3_b3_star9_dust_gate_and_position_pull() {
        let w = world();
        let c = ctx();
        let p = proj(9);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(131);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(131);
        for _ in 0..24 {
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style5_star9_dust(&p, &w, &mut d);
            if on_screen_wide(&p, &c) && mirror.next_range(0, 20) == 0 {
                let _ = mirror.next_range(16, 18);
            }
            if mirror.next_range(0, 4) == 0 {
                let idx = mpool.new_dust_direct(
                    &mut mirror, &c, &w, p.pos, 10, 10, 86,
                    0.0, 0.0, 127, Color::default(), 1.0,
                );
                let md = mpool.slot_mut(idx);
                md.velocity *= 0.7;
                md.no_gravity = true;
                md.velocity += p.vel * 0.3;
                if mirror.next_range(0, 2) == 0 {
                    md.position -= p.vel * 4.0;
                }
            }
        }
        let act = active(&pool);
        assert_eq!(act.len(), active(&mpool).len());
        assert!(!act.is_empty());
        for &i in &act {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert!(pool.slot(i).no_gravity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 batch 3 — `:24250-24257`: the generic 92 arm's Next(10) dust-58
    /// gate + the Next(20) gore gate (the taken branch's Next(16,18) pick
    /// stays). Mirrored over 30 ticks.
    #[test]
    fn w4_e3_b3_generic92_dust_and_gore_gates() {
        let w = world();
        let c = ctx();
        let p = proj(92);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(141);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(141);
        for _ in 0..30 {
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style5_generic_dust(&p, &w, &mut d);
            if mirror.next_range(0, 10) == 0 {
                mpool.new_dust(
                    &mut mirror, &c, &w, p.pos, 10, 10, 58,
                    p.vel.x * 0.5, p.vel.y * 0.5, 150, Color::default(), 1.2,
                );
            }
            if mirror.next_range(0, 20) == 0 {
                let _ = mirror.next_range(16, 18);
            }
        }
        assert_eq!(active(&pool).len(), active(&mpool).len());
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 batch 3 — `:24264-24302`: the comet tail's two Next(2) gates
    /// (each: the Next(4) type pick BEFORE the internals, the two velocity
    /// NextFloats after) + the !wet dust-6 perfect with the
    /// NextVector2Circular(25,25) pair. Mirrored; the wet flag kills only
    /// the perfect.
    #[test]
    fn w4_e3_b3_comet_tail_gates_and_wet_perfect() {
        let w = world();
        let c = ctx();
        for wet in [false, true] {
            let mut p = proj(1037);
            p.wet = wet;
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(151);
            let mut mpool = DustPool::new();
            let mut mirror = UnifiedRandom::new(151);
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style5_comet_tail(&p, &w, &mut d);
            let (cx, cy) = p.center();
            let vector9 = Vec2::new(cx, cy) + p.vel.normalize_or_zero() * 10.0;
            for sign in [1.0f64, -1.0f64] {
                if mirror.next_range(0, 2) == 0 {
                    let dust_type = if mirror.next_range(0, 4) == 0 { 6 } else { 31 };
                    let idx = mpool.new_dust(
                        &mut mirror, &c, &w, p.pos, 10, 10, dust_type,
                        0.0, 0.0, 0, Color::default(), 1.0,
                    );
                    let rotated = crate::bow_launch::rotated_by(p.vel, sign * 1.5707963705062866);
                    let md = mpool.slot_mut(idx);
                    md.position = vector9;
                    md.velocity = (rotated * 0.25 + p.vel / 3.0) * 0.9;
                    md.position += rotated;
                    md.scale *= 0.3 + 0.9 * mirror.next_float();
                    md.velocity *= mirror.next_float();
                    md.no_gravity = true;
                }
            }
            if !wet {
                let unit_angle = std::f32::consts::PI * 2.0 * mirror.next_float();
                let unit = Vec2::new(
                    (unit_angle as f64).cos() as f32,
                    (unit_angle as f64).sin() as f32,
                );
                let r = mirror.next_float();
                let offset = Vec2::new(unit.x * 25.0 * r, unit.y * 25.0 * r);
                let idx = mpool.new_dust_perfect(
                    &mut mirror, &c, &w, Vec2::new(cx, cy) + offset, 6,
                    None, 0, Color::default(), 1.0,
                );
                let md = mpool.slot_mut(idx);
                md.velocity *= 0.5;
                md.scale *= 1.3;
                md.fade_in = 1.0;
                md.no_gravity = true;
            }
            assert_eq!(active(&pool).len(), active(&mpool).len(), "wet={wet}");
            for i in active(&pool) {
                assert_eq!(pool.slot(i).position, mpool.slot(i).position);
                assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
                assert_eq!(pool.slot(i).scale, mpool.slot(i).scale);
            }
            assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        }
    }


    /// W4-e3 batch 4 — `:24304-24358`: the aiStyle-6 burst's parameter
    /// ladder — the plain 30-dust (num51 = 10+kind), the 1019/1051 40/50-dust
    /// noGravity ladder (num53 % 3: the gravity dust ×1.25 scale / ÷2 vel /
    /// −2.2 Y, the noGravity ×1.75 / +0.65·vel), the 1051's per-dust Next(3)
    /// type pick (309 vs 0). Mirrored.
    #[test]
    fn w4_e3_b4_style6_burst_ladder_and_type_pick() {
        let w = world();
        let c = ctx();
        // The plain 10-kind: 30 dusts, type 20, no post-arms.
        let p = proj(10);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(161);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(161);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style6_burst(&p, &w, &mut d, 20, 30, false, false);
        for _ in 0..30 {
            mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 10, 10, 20,
                p.vel.x, p.vel.y, 50, Color::default(), 1.0,
            );
        }
        assert_eq!(active(&pool).len(), 30);
        for i in 0..30 {
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).dust_type, 20);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The 1051: 50 dusts, per-dust Next(3) pick, the flag2 ladder.
        let q = proj(1051);
        let mut qpool = DustPool::new();
        let mut qrng = UnifiedRandom::new(161);
        let mut qmpool = DustPool::new();
        let mut qmirror = UnifiedRandom::new(161);
        let mut qd = ProjDust { pool: &mut qpool, ctx: &c, rng: &mut qrng };
        style6_burst(&q, &w, &mut qd, 0, 50, true, true);
        // The mirror replays the FULL draw sequence: the Next(3) pick, the
        // pool internals, then the flag2 post-arms.
        for num53 in 0..50 {
            let t = if qmirror.next_range(0, 3) == 0 { 309 } else { 0 };
            let idx = qmpool.new_dust(
                &mut qmirror, &c, &w, q.pos, 10, 10, t,
                q.vel.x, q.vel.y, 50, Color::default(), 1.0,
            );
            let md = qmpool.slot_mut(idx);
            md.no_gravity = num53 % 3 != 0;
            if !md.no_gravity {
                md.scale *= 1.25;
                md.velocity /= 2.0;
                md.velocity.y -= 2.2;
            } else {
                md.scale *= 1.75;
                md.velocity += q.vel * 0.65;
            }
        }
        assert_eq!(active(&qpool).len(), 50);
        for num53 in 0..50 {
            assert_eq!(qpool.slot(num53).dust_type, qmpool.slot(num53).dust_type);
            assert_eq!(qpool.slot(num53).no_gravity, num53 % 3 != 0);
            assert_eq!(qpool.slot(num53).velocity, qmpool.slot(num53).velocity);
            assert_eq!(qpool.slot(num53).scale, qmpool.slot(num53).scale);
            if num53 % 3 == 0 {
                assert!(qpool.slot(num53).velocity.y < 0.0, "the −2.2 Y kick");
            }
        }
        assert_eq!(qrng.next_range(0, 1000), qmirror.next_range(0, 1000));
    }

    /// W4-e3 keep-one pin — the 1051 burst vs W4-d1's count-only twin
    /// (`projectile_ai_powder::step`, tip e271b5bc): d1 keeps ONLY the 50
    /// per-dust `Next(3)` picks (`:24336`); this emitter draws the SAME
    /// pick FIRST per dust, then the `NewDust` internals + the flag2
    /// post-arms. The pick sequence must be identical on a twin seed —
    /// the merge swap (d1's machine + this burst) keeps the explicit-draw
    /// order and only ADDS the pool-internal draws between picks.
    #[test]
    fn w4_e3_keep_one_1051_picks_match_d1_count_only() {
        let w = world();
        let c = ctx();
        let p = proj(1051);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(271);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style6_burst(&p, &w, &mut d, 0, 50, true, true);
        // The FULL parallel replay: the Next(3) pick FIRST per dust, then the
        // pool internals, then the flag2 post-arms (the emitter's exact draw
        // order). d1's count-only stream keeps ONLY the bare picks, so only
        // the FIRST pick can be compared directly (`:24336` is both streams'
        // first draw); the merge adds the internals BETWEEN the picks.
        let mut d1 = UnifiedRandom::new(271);
        let first_pick = d1.next_range(0, 3);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(271);
        for i in 0..50 {
            let pick = mirror.next_range(0, 3);
            if i == 0 {
                assert_eq!(pick, first_pick, "the first pick is the first draw");
            }
            let want = if pick == 0 { 309 } else { 0 };
            let mi = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 10, 10, want,
                p.vel.x, p.vel.y, 50, Color::default(), 1.0,
            );
            let md = mpool.slot_mut(mi);
            md.no_gravity = i % 3 != 0;
            if !md.no_gravity {
                md.scale *= 1.25;
                md.velocity /= 2.0;
                md.velocity.y -= 2.2;
            } else {
                md.scale *= 1.75;
                md.velocity += p.vel * 0.65;
            }
            assert_eq!(pool.slot(i).dust_type, want, "dust {i}: the pick order");
            assert_eq!(pool.slot(i).velocity, md.velocity, "dust {i}: the post-arm");
            assert_eq!(pool.slot(i).scale, md.scale, "dust {i}: the scale");
            assert_eq!(pool.slot(i).no_gravity, md.no_gravity);
        }
        assert_eq!(active(&pool).len(), 50);
        assert_eq!(rng.next(), mirror.next(), "the full replay stays aligned");
    }

    /// W4-e3 batch 4 — `:24441-24515`: the WaterBolt's lava burst (4 dust-31
    /// ×0.6 −2 Y), the ai[1]==1 Next(2) centre trail (×0.2) and the
    /// ai[1]==0 five-dust 172 ladder + the Next(5) extra. Mirrored.
    #[test]
    fn w4_e3_b4_water_bolt_lava_trail_and_ladder() {
        let w = world();
        let c = ctx();
        let mut p = proj(27);
        p.w = 16.0;
        p.h = 16.0;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(171);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(171);
        {
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style8_water_bolt_lava(&p, &w, &mut d);
        }
        for _ in 0..4 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 16, 16, 31,
                0.0, 0.0, 100, Color::default(), 1.5,
            );
            let md = mpool.slot_mut(idx);
            md.velocity *= 0.6;
            md.velocity.y -= 2.0;
        }
        assert_eq!(active(&pool).len(), 4);
        // The 172 ladder (ai[1] == 0 → the gate short-circuits the Next(5)).
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style8_water_bolt_172(&p, &w, &mut d);
        for num66 in 0..5 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, Vec2::new(p.pos.x + 4.0, p.pos.y + 4.0),
                8, 8, 172, 0.0, 0.0, 100, Color::default(), 1.2,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.velocity *= 0.1;
            md.velocity += p.vel * 0.1;
            md.position.x -= p.vel.x / 3.0 * num66 as f32;
            md.position.y -= p.vel.y / 3.0 * num66 as f32;
        }
        if mirror.next_range(0, 5) == 0 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, Vec2::new(p.pos.x + 4.0, p.pos.y + 4.0),
                8, 8, 172, 0.0, 0.0, 100, Color::default(), 0.6,
            );
            let md = mpool.slot_mut(idx);
            md.velocity *= 0.25;
            md.velocity += p.vel * 0.5;
        }
        let act = active(&pool);
        assert!(act.len() >= 9, "4 lava + 5 ladder (+ the extra)");
        for &i in &act {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The ai[1]==1 trail: the Next(2) gate, the centre puff ×0.2.
        p.ai[1] = 1.0;
        let mut tpool = DustPool::new();
        let mut trng = UnifiedRandom::new(171);
        let mut tmpool = DustPool::new();
        let mut tmirror = UnifiedRandom::new(171);
        for _ in 0..10 {
            let mut td = ProjDust { pool: &mut tpool, ctx: &c, rng: &mut trng };
            style8_water_bolt_trail(&p, &w, &mut td);
            if tmirror.next_range(0, 2) == 0 {
                let (cx, cy) = p.center();
                let idx = tmpool.new_dust(
                    &mut tmirror, &c, &w, Vec2::new(cx, cy), 0, 0, 31,
                    0.0, 0.0, 100, Color::default(), 0.8,
                );
                tmpool.slot_mut(idx).velocity *= 0.2;
            }
        }
        assert_eq!(active(&tpool).len(), active(&tmpool).len());
        for i in active(&tpool) {
            assert_eq!(tpool.slot(i).velocity, tmpool.slot(i).velocity);
        }
        assert_eq!(trng.next_range(0, 1000), tmirror.next_range(0, 1000));
    }

    /// W4-e3 batch 4 — `:24527-24555`: the cursed flame's dust-75 at
    /// pos+vel (scale 3·scale, noGravity), the frost/default dust-135/6
    /// pairs (×0.2 vel, scale 2, noGravity, ×0.3), the 258 getGoodWorld
    /// noLight arm. Mirrored.
    #[test]
    fn w4_e3_b4_cursed_flame_frost_default_pairs() {
        let w = world();
        let c = ctx();
        // The 95 cursed flame: one dust-75 at pos+vel.
        let mut p = proj(95);
        p.scale = 1.5;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(181);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(181);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style8_cursed_flame(&p, &w, &mut d);
        let idx = mpool.new_dust(
            &mut mirror, &c, &w, Vec2::new(p.pos.x + p.vel.x, p.pos.y + p.vel.y),
            10, 10, 75, p.vel.x, p.vel.y, 100, Color::default(), 3.0 * p.scale,
        );
        mpool.slot_mut(idx).no_gravity = true;
        assert_eq!(active(&pool).len(), 1);
        assert_eq!(pool.slot(0).position, mpool.slot(0).position);
        assert_eq!(pool.slot(0).velocity, mpool.slot(0).velocity);
        assert_eq!(pool.slot(0).scale, mpool.slot(0).scale);
        assert!(pool.slot(0).no_gravity);
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The 258 default on a getGoodWorld: two dust-6, noLight.
        let g = proj(258);
        let mut gpool = DustPool::new();
        let mut grng = UnifiedRandom::new(181);
        let mut gd = ProjDust { pool: &mut gpool, ctx: &c, rng: &mut grng };
        style8_default(&g, &w, &mut gd, true);
        assert_eq!(active(&gpool).len(), 2);
        for i in 0..2 {
            assert_eq!(gpool.slot(i).dust_type, 6);
            assert!(gpool.slot(i).no_light, "the getGoodWorld noLight");
            assert!(gpool.slot(i).no_gravity);
        }
        // The 253 frost: two dust-135, no noLight.
        let f = proj(253);
        let mut fpool = DustPool::new();
        let mut frng = UnifiedRandom::new(181);
        let mut fd = ProjDust { pool: &mut fpool, ctx: &c, rng: &mut frng };
        style8_frost(&f, &w, &mut fd);
        assert_eq!(active(&fpool).len(), 2);
        for i in 0..2 {
            assert_eq!(fpool.slot(i).dust_type, 135);
            assert!(!fpool.slot(i).no_light);
        }
    }

    /// W4-e3 batch 4 (STAGED 152) — `:22428-22449`: the 977/1045 centre
    /// trail's Next(8) gate + the NextVector2Circular(1,1) pair + 0.5·vel.
    /// Mirrored; the emitter is the drop-in for d16's count-only skip.
    #[test]
    fn w4_e3_b4_star_slash_dust_centre_trail() {
        let w = world();
        let c = ctx();
        for kind in [977u16, 1045] {
            let p = proj(kind);
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(191);
            let mut mpool = DustPool::new();
            let mut mirror = UnifiedRandom::new(191);
            for _ in 0..24 {
                let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
                star_slash_dust(&p, &w, &mut d);
                if mirror.next_range(0, 8) == 0 {
                    let (cx, cy) = p.center();
                    let dust_type = if kind == 977 { 172 } else { 229 };
                    let idx = mpool.new_dust_direct(
                        &mut mirror, &c, &w, Vec2::new(cx, cy), 0, 0, dust_type,
                        p.vel.x * 0.1, p.vel.y * 0.1, 100, Color::default(), 0.9,
                    );
                    let unit_angle = std::f32::consts::PI * 2.0 * mirror.next_float();
                    let unit = Vec2::new(
                        (unit_angle as f64).cos() as f32,
                        (unit_angle as f64).sin() as f32,
                    );
                    let r = mirror.next_float();
                    let md = mpool.slot_mut(idx);
                    md.no_gravity = true;
                    md.position = Vec2::new(cx, cy);
                    md.velocity = Vec2::new(unit.x * r, unit.y * r) + p.vel * 0.5;
                }
            }
            let act = active(&pool);
            assert_eq!(act.len(), active(&mpool).len(), "kind {kind}");
            for &i in &act {
                assert_eq!(pool.slot(i).position, mpool.slot(i).position);
                assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            }
            assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        }
    }

    /// W4-e3 batch 4 (STAGED 152) — `:22450-22485`: the 976's Next(3) trail
    /// + the localAI[1]==0 one-shot 10-dust burst (the two NextFloat velocity
    /// draws per dust). The latch is the EMITTER's (`localAI[1] = 1f` before
    /// the loop) — the second call with the latch set spawns only the gated
    /// trail.
    #[test]
    fn w4_e3_b4_star_slash_976_trail_and_one_shot_burst() {
        let w = world();
        let c = ctx();
        let mut p = proj(976);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(201);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(201);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        star_slash_976(&mut p, &w, &mut d);
        // Mirror the first call: the Next(3) trail gate + the 10-dust burst.
        if mirror.next_range(0, 3) == 0 {
            let idx = mpool.new_dust_direct(
                &mut mirror, &c, &w, p.pos, 10, 10, 40,
                0.0, 0.0, 0, Color::default(), 1.2,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.velocity = p.vel * 0.5;
        }
        for _ in 0..10 {
            let idx = mpool.new_dust_direct(
                &mut mirror, &c, &w, p.pos, 10, 10, 40,
                0.0, 0.0, 0, Color::default(), 0.7,
            );
            let angle = mirror.next_float() * (std::f32::consts::PI * 2.0) * 0.25;
            let mag = mirror.next_float() * 3.0;
            let dir = crate::bow_launch::rotated_by(
                crate::bow_launch::safe_normalize(p.vel, Vec2::Y),
                angle as f64,
            );
            mpool.slot_mut(idx).velocity = dir * mag;
        }
        let act = active(&pool);
        assert_eq!(act.len(), active(&mpool).len());
        assert!(act.len() >= 10, "the one-shot burst always fires");
        for &i in &act {
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The emitter already latched localAI[1]; the second call draws only
        // the gate.
        assert_eq!(p.local_ai[1], 1.0, "the emitter self-latches");
        let before = active(&pool).len();
        let mut d2 = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        star_slash_976(&mut p, &w, &mut d2);
        let gate = mirror.next_range(0, 3);
        if gate == 0 {
            mpool.new_dust_direct(
                &mut mirror, &c, &w, p.pos, 10, 10, 40,
                0.0, 0.0, 0, Color::default(), 1.2,
            );
        }
        assert_eq!(active(&pool).len() - before, if gate == 0 { 1 } else { 0 });
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 coverage phase — `:80078-80132`: the bomb family's 20× dust-31
    /// (×1.4 velocity) + 10× the dust-6 pair (2.5 noGravity ×5 / 1.5 ×3).
    /// The caller resized to 22×22. Mirrored record-for-record on a twin
    /// stream; the four `Next(61,64)` gore rows are NOT part of this lane
    /// (they run in `goblin_bomb_gores`), so the mirror stops at `:80099`.
    #[test]
    fn w4_e3_cov_bomb_family_dust_counts_and_gore_types() {
        let w = world();
        let c = ctx();
        let mut p = proj(28);
        // `:80081` Resize(22, 22) keeps the old centre (`:22492-22495`).
        resize_recenter(&mut p, 22.0, 22.0);
        assert_eq!(p.center(), (1005.0, 905.0), "Resize keeps the old centre");
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(41);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(41);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        bomb_family_dust(&p, &w, &mut d);
        for _ in 0..20 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 22, 22, 31,
                0.0, 0.0, 100, Color::default(), 1.5,
            );
            mpool.slot_mut(idx).velocity *= 1.4;
        }
        for _ in 0..10 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 22, 22, 6,
                0.0, 0.0, 100, Color::default(), 2.5,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.velocity *= 5.0;
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 22, 22, 6,
                0.0, 0.0, 100, Color::default(), 1.5,
            );
            mpool.slot_mut(idx).velocity *= 3.0;
        }
        assert_eq!(active(&pool).len(), 40, "20 + 10×2");
        for i in 0..40 {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).scale, mpool.slot(i).scale);
            assert_eq!(pool.slot(i).no_gravity, mpool.slot(i).no_gravity);
        }
        for i in 0..20 {
            assert_eq!(pool.slot(i).dust_type, 31);
        }
        for i in 20..40 {
            assert_eq!(pool.slot(i).dust_type, 6);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 coverage phase — `:80133-80185`: the big bomb's 50× dust-31
    /// (scale 2, ×1.4) + 80× the dust-6 pair (3 noGravity ×5 / 2 ×3). The
    /// caller resized to 200×200 (the dynamite). Mirrored; the noGravity
    /// alternation pins (every pair's FIRST dust). The eight `Next(61,64)`
    /// gore rows are NOT part of this lane (they run in
    /// `dynamite_boulder_gores`), so the mirror stops at `:80165`.
    #[test]
    fn w4_e3_cov_big_bomb_dust_counts_and_pair_shape() {
        let w = world();
        let c = ctx();
        let mut p = proj(29);
        // `:80138-80143` the type-29 resize to 200×200 keeps the old centre.
        resize_recenter(&mut p, 200.0, 200.0);
        assert_eq!(p.center(), (1005.0, 905.0), "the resize keeps the old centre");
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(43);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(43);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        big_bomb_dust(&p, &w, &mut d);
        for _ in 0..50 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 200, 200, 31,
                0.0, 0.0, 100, Color::default(), 2.0,
            );
            mpool.slot_mut(idx).velocity *= 1.4;
        }
        for _ in 0..80 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 200, 200, 6,
                0.0, 0.0, 100, Color::default(), 3.0,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.velocity *= 5.0;
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 200, 200, 6,
                0.0, 0.0, 100, Color::default(), 2.0,
            );
            mpool.slot_mut(idx).velocity *= 3.0;
        }
        assert_eq!(active(&pool).len(), 210, "50 + 80×2");
        for i in 0..210 {
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).scale, mpool.slot(i).scale);
        }
        for i in 50..210 {
            // The pair's first dust (even offset) carries noGravity.
            assert_eq!(pool.slot(i).no_gravity, (i - 50) % 2 == 0);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 coverage batch B — `:71596-71610`: the dig snap's sign pair +
    /// the dominant-axis zeroing. The four axis cases + the four diagonals.
    /// WRITTEN NOT RUN.
    #[test]
    fn w4_e3_cov_scarab_dig_snap_eight_ways() {
        // Right-down dominant X: snap (-1, 0).
        assert_eq!(scarab_dig_snap(Vec2::new(3.0, 1.0)), Vec2::new(-1.0, 0.0));
        // Left-up dominant X: snap (1, 0).
        assert_eq!(scarab_dig_snap(Vec2::new(-3.0, -1.0)), Vec2::new(1.0, 0.0));
        // Down dominant Y: snap (0, -1).
        assert_eq!(scarab_dig_snap(Vec2::new(1.0, 3.0)), Vec2::new(0.0, -1.0));
        // Up dominant Y: snap (0, 1).
        assert_eq!(scarab_dig_snap(Vec2::new(-1.0, -3.0)), Vec2::new(0.0, 1.0));
        // The exact 2:1 boundary keeps BOTH (the strict >).
        assert_eq!(scarab_dig_snap(Vec2::new(2.0, 1.0)), Vec2::new(-1.0, -1.0));
        // The diagonal: both signs, no zeroing.
        assert_eq!(scarab_dig_snap(Vec2::new(1.0, 1.0)), Vec2::new(-1.0, -1.0));
        assert_eq!(scarab_dig_snap(Vec2::new(-1.0, 1.0)), Vec2::new(1.0, -1.0));
        assert_eq!(scarab_dig_snap(Vec2::new(1.0, -1.0)), Vec2::new(-1.0, 1.0));
        assert_eq!(scarab_dig_snap(Vec2::new(-1.0, -1.0)), Vec2::new(1.0, 1.0));
    }

    /// W4-e3 coverage batch B — `:79974-80033`: the scarab's 60 smoke +
    /// 30×3 triple + 3×13 ring dusts (the f32 1/12 drift runs THIRTEEN per
    /// ring). The four gore TYPE draws belong to `scarab_bomb_gores` (the
    /// keep-one). The base velocity-X clamp fires once (|4| > 0.25 → 0.25,
    /// the rest no-op). Mirrored on a twin stream.
    /// WRITTEN NOT RUN.
    #[test]
    fn w4_e3_cov_scarab_bomb_dust_full_sequence() {
        let w = world();
        let c = ctx();
        let mut p = proj(773);
        // `:79973` Resize(80, 80) keeps the old centre: pos=(965,865).
        resize_recenter(&mut p, 80.0, 80.0);
        assert_eq!(p.center(), (1005.0, 905.0), "Resize keeps the old centre");
        let snap = Vec2::new(-1.0, 0.0); // axis-aligned → the 11+6 push
        let num70 = (snap.y as f64).atan2(snap.x as f64) as f32
            + std::f32::consts::FRAC_PI_2;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(47);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(47);
        let mut mp = p.clone();
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        scarab_bomb_dust(&mut p, &w, &mut d, snap);
        // Mirror block 1: the 60 smoke.
        for _ in 0..60 {
            let idx = mpool.new_dust_direct(
                &mut mirror, &c, &w, mp.pos, 80, 80, 31,
                0.0, 0.0, 100, Color::default(), 2.0,
            );
            let md = mpool.slot_mut(idx);
            md.velocity.y -= 0.5;
            md.velocity *= 1.2;
            md.color = Color::new(0, 0, 0, 229);
            if mirror.next_range(0, 2) == 0 {
                let md = mpool.slot_mut(idx);
                md.scale = 0.5;
                md.fade_in = 1.0 + mirror.next_range(0, 10) as f32 * 0.1;
                md.color = Color::new(0, 0, 0, 204);
            }
        }
        // Mirror block 2: the 30 triples.
        for _ in 0..30 {
            let idx = mpool.new_dust_direct(
                &mut mirror, &c, &w, mp.pos, 80, 80, 59,
                0.0, 0.0, 100, Color::default(), 1.0,
            );
            mpool.slot_mut(idx).no_gravity = true;
            if mp.vel.x.abs() > 0.25 {
                mp.vel.x *= 0.25 / mp.vel.x.abs();
            }
            let md = mpool.slot_mut(idx);
            md.velocity.y -= 0.5;
            md.fade_in = 1.2;
            md.velocity *= 8.0;
            md.velocity = crate::bow_launch::rotated_by(md.velocity, num70 as f64);
            let idx = mpool.new_dust_direct(
                &mut mirror, &c, &w, mp.pos, 80, 80, 59,
                0.0, 0.0, 100, Color::default(), 1.5,
            );
            let md = mpool.slot_mut(idx);
            md.velocity *= 2.0;
            md.velocity = crate::bow_launch::rotated_by(md.velocity, num70 as f64);
            md.velocity.y -= 1.5;
            let idx = mpool.new_dust_direct(
                &mut mirror, &c, &w, mp.pos, 80, 80, 59,
                0.0, 0.0, 100, Color::default(), 1.5,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.velocity.y -= 1.0;
            md.fade_in = 2.0;
            md.velocity *= 4.0;
            md.velocity = crate::bow_launch::rotated_by(md.velocity, num70 as f64);
        }
        // Mirror block 3: the three 13-step rings.
        let (cx, cy) = mp.center();
        let center = Vec2::new(cx, cy);
        for num73 in 1..=3 {
            let num74 = std::f32::consts::PI * 2.0 * mirror.next_float();
            let mut t = 0.0f32;
            let mut steps = 0;
            while t < 1.0 {
                steps += 1;
                let angle = std::f32::consts::PI * 2.0 * t + num74;
                let vel_arg = Vec2::new(
                    (angle as f64).cos() as f32 * 0.7,
                    (angle as f64).sin() as f32 * 0.3,
                );
                let idx = mpool.new_dust_perfect(
                    &mut mirror, &c, &w, center, 59, Some(vel_arg), 0,
                    Color::default(), 1.0,
                );
                let md = mpool.slot_mut(idx);
                md.fade_in = 2.0;
                md.no_gravity = true;
                md.velocity *= num73 as f32 + mirror.next_float() * 0.6;
                md.velocity.y -= num73 as f32 * 0.8;
                md.velocity = crate::bow_launch::rotated_by(md.velocity, num70 as f64);
                md.velocity += snap * (mirror.next_float() * 11.0 + 6.0);
                t += 1.0f32 / 12.0f32;
            }
            assert_eq!(steps, 13, "the f32 1/12 drift runs thirteen");
        }
        assert_eq!(active(&pool).len(), 60 + 90 + 39, "60 + 30×3 + 3×13");
        for i in 0..active(&pool).len() {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).fade_in, mpool.slot(i).fade_in);
            assert_eq!(pool.slot(i).color, mpool.slot(i).color);
        }
        // The behaviour clamp fired exactly once.
        assert_eq!(p.vel.x, 0.25);
        assert_eq!(mp.vel.x, 0.25);
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 coverage batch B — `:80204-80218`: the confetti's 8 type-rolled
    /// (219+Next(5)) + 15×2 pair (139+Next(4)) dusts, the type arg BEFORE
    /// the internals; the four independent Next(2) gates + Next(276,283)
    /// types belong to `confetti_bomb_gores` (the keep-one). Mirrored.
    #[test]
    fn w4_e3_cov_confetti_bomb_dust_type_rolls_and_gates() {
        let w = world();
        let c = ctx();
        let mut p = proj(588);
        // `:80201-80203` — position = Center; 22×22; Center = position:
        // the re-centre keeps the old centre and sets pos=(994,894).
        resize_recenter(&mut p, 22.0, 22.0);
        assert_eq!(p.center(), (1005.0, 905.0), "the re-centre keeps the old centre");
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(53);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(53);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        confetti_bomb_dust(&p, &w, &mut d);
        for _ in 0..8 {
            let ty = 219 + mirror.next_range(0, 5);
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 22, 22, ty,
                0.0, 0.0, 0, Color::default(), 1.0,
            );
            let md = mpool.slot_mut(idx);
            md.velocity *= 1.4;
            md.fade_in = 1.0;
            md.no_gravity = true;
        }
        for _ in 0..15 {
            let ty = 139 + mirror.next_range(0, 4);
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 22, 22, ty,
                0.0, 0.0, 0, Color::default(), 1.6,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.velocity *= 5.0;
            let ty = 139 + mirror.next_range(0, 4);
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 22, 22, ty,
                0.0, 0.0, 0, Color::default(), 1.9,
            );
            mpool.slot_mut(idx).velocity *= 3.0;
        }
        assert_eq!(active(&pool).len(), 38, "8 + 15×2");
        for i in 0..8 {
            assert!((219..224).contains(&pool.slot(i).dust_type));
            assert_eq!(pool.slot(i).fade_in, 1.0);
            assert!(pool.slot(i).no_gravity);
        }
        for i in 8..38 {
            assert!((139..143).contains(&pool.slot(i).dust_type));
        }
        for i in 0..38 {
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 coverage batch B — `:80255-80262`: the acorn's 10× dust-2 at
    /// the Centre (the literal 10×10 NewDust box; the 1088 SetDefaults is
    /// 20×20, `:10200-10203`), noGravity, ×2 − oldVel·0.3, the POST-spawn
    /// Next(150)·0.001 scale bump. Mirrored. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_cov_acorn_bomb_dust_old_vel_and_scale_bump() {
        let w = world();
        let c = ctx();
        let mut p = proj(1088);
        p.w = 20.0;
        p.h = 20.0;
        assert_eq!(p.center(), (1010.0, 910.0), "1088 SetDefaults 20×20");
        let old_vel = Vec2::new(2.0, -3.0);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(59);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(59);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        acorn_bomb_dust(&p, &w, &mut d, old_vel);
        let (cx, cy) = p.center();
        for _ in 0..10 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, Vec2::new(cx, cy), 10, 10, 2,
                0.0, 0.0, 0, Color::default(), 1.0,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.velocity *= 2.0;
            md.velocity -= old_vel * 0.3;
            md.scale += mirror.next_range(0, 150) as f32 * 0.001;
        }
        assert_eq!(active(&pool).len(), 10);
        for i in 0..10 {
            assert_eq!(pool.slot(i).dust_type, 2);
            assert!(pool.slot(i).no_gravity);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).scale, mpool.slot(i).scale);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:57005-57018`: the 1006's Next(8) gate,
    /// the wet-halved velocity, Circular(4,4)'s unit+radius pair, the hue
    /// NextFloat BEFORE the scale NextFloat (argument order), the Perfect
    /// 306 + fadeIn = scale+0.05, then the CloneDust twin (White, −0.3).
    /// Mirrored over 40 ticks wet + dry. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_ai001_shimmer_1006_sparkle_and_clone_mirror() {
        let w = world();
        let c = ctx();
        for wet in [false, true] {
            let mut p = proj(1006);
            p.wet = wet;
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(31);
            let mut mpool = DustPool::new();
            let mut mirror = UnifiedRandom::new(31);
            for _ in 0..40 {
                let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
                ai001_shimmer_sparkle_1006(&p, &w, &mut d);
                if mirror.next_range(0, 8) == 0 {
                    let mut value = p.vel * 1.25;
                    if wet {
                        value *= 0.5;
                    }
                    let (cx, cy) = p.center();
                    let unit = {
                        let a = std::f32::consts::PI * 2.0 * mirror.next_float();
                        Vec2::new((a as f64).cos() as f32, (a as f64).sin() as f32)
                    };
                    let r = mirror.next_float();
                    let point = Vec2::new(cx, cy) + Vec2::new(unit.x * 4.0 * r, unit.y * 4.0 * r);
                    let hue = mirror.next_float();
                    let rgb = tr_core::tile_light::hsl_to_rgb(hue, 1.0, 0.5);
                    let color = Color::new(
                        (rgb[0] * 255.0) as u8, (rgb[1] * 255.0) as u8, (rgb[2] * 255.0) as u8, 255,
                    );
                    let scale = 1.0 + mirror.next_float() * 0.4;
                    let idx = mpool.new_dust_perfect(
                        &mut mirror, &c, &w, point, 306, Some(value), 0, color, scale,
                    );
                    let md = mpool.slot_mut(idx);
                    md.no_gravity = true;
                    md.fade_in = md.scale + 0.05;
                    let cl = mpool.clone_dust(&mut mirror, &c, &w, idx);
                    let mc = mpool.slot_mut(cl);
                    mc.color = Color::WHITE;
                    mc.scale -= 0.3;
                }
            }
            let act = active(&pool);
            assert_eq!(act.len(), active(&mpool).len());
            assert!(!act.is_empty(), "seed 31 passes the 1-in-8 gate in 40 ticks");
            assert_eq!(act.len() % 2, 0, "each pass spawns the source + its clone");
            for &i in &act {
                assert_eq!(pool.slot(i).position, mpool.slot(i).position);
                assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
                assert_eq!(pool.slot(i).color, mpool.slot(i).color);
                assert_eq!(pool.slot(i).scale, mpool.slot(i).scale);
                assert_eq!(pool.slot(i).fade_in, mpool.slot(i).fade_in);
                assert!(pool.slot(i).no_gravity);
            }
            assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        }
        // A non-1006 kind draws nothing (the gate short-circuits on kind).
        let mut pool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(31);
        let mut d2 = ProjDust { pool: &mut pool2, ctx: &c, rng: &mut rng2 };
        ai001_shimmer_sparkle_1006(&proj(981), &w, &mut d2);
        assert!(active(&pool2).is_empty());
        assert_eq!(rng2.next_range(0, 1000), UnifiedRandom::new(31).next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:57709-57715`: the 981's 1-in-6 dust-279
    /// with the velocity args, noLightEmittance + noGravity + ×0.2.
    /// Mirrored over 24 ticks. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_ai001_silver_bullet_981_drip_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(981);
        // SetDefaults `:9394-9397`: 4×4 → the pool clamps to 5 (Next(1)).
        p.w = 4.0;
        p.h = 4.0;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(17);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(17);
        for _ in 0..24 {
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            ai001_silver_bullet_drip_981(&p, &w, &mut d);
            if mirror.next_range(0, 6) == 0 {
                let idx = mpool.new_dust(
                    &mut mirror, &c, &w, p.pos, p.w as i32, p.h as i32, 279,
                    p.vel.x, p.vel.y, 100, Color::default(), 1.2,
                );
                let md = mpool.slot_mut(idx);
                md.no_light_emittance = true;
                md.no_gravity = true;
                md.velocity *= 0.2;
            }
        }
        let act = active(&pool);
        assert_eq!(act.len(), active(&mpool).len());
        assert!(!act.is_empty(), "seed 17 passes the 1-in-6 gate in 24 ticks");
        for &i in &act {
            assert_eq!(pool.slot(i).dust_type, 279);
            assert_eq!(pool.slot(i).position, mpool.slot(i).position, "the 4×4 box Next(1)");
            assert!(pool.slot(i).no_light_emittance);
            assert!(pool.slot(i).no_gravity);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:29642-29715`: the 1042's 6×324 trail
    /// (three alpha gates each, the Centre−v·i/6 position, the ×0.2 tail,
    /// the Next(6) colour) + the Next(4) extra (scale 0.6, no alpha gates,
    /// no position rewrite). Mirrored. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style60_shimmer_gun_1042_trail_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(1042);
        p.w = 18.0;
        p.h = 18.0;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(41);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(41);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style60_shimmer_gun_trail_1042(&p, &w, &mut d);
        let (cx, cy) = p.center();
        let pick_color = |k: i32| match k {
            0 => Color::new(255, 255, 220, 255),
            1 => Color::new(230, 255, 255, 255),
            2 => Color::new(255, 210, 255, 255),
            _ => Color::new(225, 210, 255, 255),
        };
        for i in 0..6 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos + Vec2::splat(6.0), 6, 6, 324,
                0.0, 0.0, 75, Color::default(), 1.0,
            );
            let md = mpool.slot_mut(idx);
            for _ in 0..3 {
                if mirror.next_range(0, 2) == 0 {
                    md.alpha += 25;
                }
            }
            md.no_gravity = true;
            md.velocity *= 0.3;
            md.velocity += p.vel * 0.5;
            md.position = Vec2::new(cx - p.vel.x / 6.0 * i as f32, cy - p.vel.y / 6.0 * i as f32);
            md.velocity *= 0.2;
            md.color = pick_color(mirror.next_range(0, 6));
        }
        if mirror.next_range(0, 4) == 0 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos + Vec2::splat(6.0), 6, 6, 324,
                0.0, 0.0, 75, Color::default(), 0.6,
            );
            let md = mpool.slot_mut(idx);
            md.velocity *= 0.5;
            md.velocity += p.vel * 0.5;
            md.color = pick_color(mirror.next_range(0, 6));
        }
        let act = active(&pool);
        assert!(act.len() >= 6);
        assert_eq!(act.len(), active(&mpool).len());
        for &i in &act {
            assert_eq!(pool.slot(i).dust_type, 324);
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).color, mpool.slot(i).color);
            assert_eq!(pool.slot(i).alpha, mpool.slot(i).alpha);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:28198-28207` (the 227's 8×157, the
    /// POST-spawn NextFloat velocity blend) + `:29196-29204` (the 321's
    /// inset dust-6, noLight, scale 1.4). Mirrored. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style43_burst227_and_style55_head321_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(227);
        p.w = 14.0;
        p.h = 14.0;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(43);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(43);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style43_crystal_leaf_burst_227(&p, &w, &mut d);
        for _ in 0..8 {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 14, 14, 157,
                0.0, 0.0, 0, Color::default(), 1.0,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.velocity *= 3.0;
            md.scale = 1.5;
            md.velocity += p.vel * mirror.next_float();
        }
        assert_eq!(active(&pool).len(), 8);
        for i in 0..8 {
            assert_eq!(pool.slot(i).dust_type, 157);
            assert_eq!(pool.slot(i).scale, 1.5);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The 321 head: one dust, no explicit draws.
        let mut q = proj(321);
        q.w = 30.0;
        q.h = 30.0;
        let mut pool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(44);
        let mut mpool2 = DustPool::new();
        let mut mirror2 = UnifiedRandom::new(44);
        let mut d2 = ProjDust { pool: &mut pool2, ctx: &c, rng: &mut rng2 };
        style55_flaming_jack_head_321(&q, &w, &mut d2);
        let idx = mpool2.new_dust(
            &mut mirror2, &c, &w, q.pos + Vec2::splat(8.0), 14, 14, 6,
            0.0, 0.0, 0, Color::default(), 1.0,
        );
        let md = mpool2.slot_mut(idx);
        md.velocity *= 0.5;
        md.velocity += q.vel * 0.5;
        md.no_gravity = true;
        md.no_light = true;
        md.scale = 1.4;
        assert_eq!(active(&pool2).len(), 1);
        assert!(pool2.slot(0).no_light);
        assert_eq!(pool2.slot(0).scale, 1.4);
        assert_eq!(pool2.slot(0).velocity, mpool2.slot(0).velocity);
        assert_eq!(rng2.next_range(0, 1000), mirror2.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:31482-31700`: the 451's four spark sites
    /// share ONE body (SelectRandom(226,229), the rotated (−32,32) corner,
    /// vel×0.1); the two fade arms (`:31493`/`:31531`) are scale 1f with the
    /// Next(6) noGravity gate, the homing arm (`:31627`) sits under an outer
    /// Next(3)==0 with scale 0.6f and unconditional noGravity, and the strike
    /// arm (`:31690`) is scale 0.6f. Mirrored over the four real sites.
    /// WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style81_influx_451_spark_shape_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(451);
        // SetDefaults `:5266-5269`: 16×16 → Center = pos + (8, 8); the
        // spark's own NewDust box stays the literal 8×8 (num649 = 4).
        p.w = 16.0;
        p.h = 16.0;
        p.rot = 0.7;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(47);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(47);
        let mut expected = 0usize;
        for site in 0..4 {
            // `:31493`/`:31531` fade (scale 1f, Next(6) gate); `:31627`
            // homing (outer Next(3)==0, scale 0.6f); `:31690` strike (0.6f).
            let (scale, gate) = match site {
                0 | 1 => (1.0f32, true),
                _ => (0.6f32, false),
            };
            if site == 2 {
                let hit = rng.next_range(0, 3) == 0;
                assert_eq!(mirror.next_range(0, 3) == 0, hit);
                if !hit {
                    continue;
                }
            }
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style81_influx_spark_451(&p, &w, &mut d, scale, gate);
            let ty = [226, 229][mirror.next_range(0, 2) as usize];
            let (cx, cy) = p.center();
            let off = crate::bow_launch::rotated_by(Vec2::new(-32.0, 32.0), p.rot as f64);
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, Vec2::new(cx, cy) + off - Vec2::splat(4.0),
                8, 8, ty, 0.0, 0.0, 100, Color::default(), scale,
            );
            let md = mpool.slot_mut(idx);
            md.velocity *= 0.1;
            if !gate || mirror.next_range(0, 6) != 0 {
                md.no_gravity = true;
            }
            expected += 1;
        }
        assert_eq!(active(&pool).len(), expected);
        for i in 0..expected {
            assert!([226, 229].contains(&pool.slot(i).dust_type));
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).no_gravity, mpool.slot(i).no_gravity);
        }
        assert!(pool.slot(expected - 1).no_gravity, "the strike arm writes noGravity unconditionally");
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:32399-32411`: the 464's 6×2 spoke ring
    /// (the velocity-rotated (0,−720) spin scaled by ai[0]%45/45, the
    /// RandomVector2(−8,8)/2 jitter = TWO NextDouble-cast draws per dust,
    /// 197 alpha-100 Transparent noGravity). Mirrored. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style86_ice_mist_464_ring_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(464);
        // SetDefaults `:5388-5391`: 60×60 → Center = pos + (30, 30).
        p.w = 60.0;
        p.h = 60.0;
        p.ai[0] = 20.0;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(53);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(53);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style86_ice_mist_ring_464(&p, &w, &mut d);
        let (cx, cy) = p.center();
        let spin = crate::bow_launch::rotated_by(
            Vec2::new(0.0, -720.0), (p.vel.y as f64).atan2(p.vel.x as f64) as f32 as f64,
        ) * (20.0f32 % 45.0 / 45.0);
        for k in 0..6 {
            let angle = (k as f32 * (std::f32::consts::PI * 2.0) / 6.0) as f64;
            let spoke = Vec2::new(cx, cy) + crate::bow_launch::rotated_by(spin, angle);
            for _ in 0..2 {
                let jx = 16.0 * mirror.next_double() as f32 - 8.0;
                let jy = 16.0 * mirror.next_double() as f32 - 8.0;
                let idx = mpool.new_dust(
                    &mut mirror, &c, &w, spoke + Vec2::new(jx, jy) / 2.0,
                    8, 8, 197, 0.0, 0.0, 100, Color::TRANSPARENT, 1.0,
                );
                mpool.slot_mut(idx).no_gravity = true;
            }
        }
        assert_eq!(active(&pool).len(), 12);
        for i in 0..12 {
            assert_eq!(pool.slot(i).dust_type, 197);
            assert_eq!(pool.slot(i).color, Color::TRANSPARENT);
            assert!(pool.slot(i).no_gravity);
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:32437-32448` (the 482 curtain: the
    /// (w·h)·0.0045 float count, the +6/−2 position nudge) +
    /// `:33039-33084` (the 496 tail: the scale·10 count, the velocity args,
    /// the (pos+Centre)/2 rewrite, fadeIn = 100+owner). Mirrored.
    /// WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style87_curtain482_and_style91_tail496_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(482);
        p.w = 16.0;
        p.h = 200.0;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(57);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(57);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style87_clinger_curtain_482(&p, &w, &mut d);
        // 16*200*0.0045 = 14.4 → 15 iterations (i = 0..14 < 14.4).
        let count = 16.0f32 * 200.0 * 0.0045;
        let mut n = 0;
        let mut i = 0.0f32;
        while i < count {
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, 16, 200, 75,
                0.0, 0.0, 100, Color::default(), 1.0,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.velocity *= 0.5;
            md.velocity.y -= 0.5;
            md.scale = 1.4;
            md.position.x += 6.0;
            md.position.y -= 2.0;
            n += 1;
            i += 1.0;
        }
        assert_eq!(active(&pool).len(), n);
        assert_eq!(n, 15, "the float bound admits i=14 (< 14.4)");
        for j in 0..n {
            assert_eq!(pool.slot(j).scale, 1.4);
            assert_eq!(pool.slot(j).position, mpool.slot(j).position);
            assert_eq!(pool.slot(j).velocity, mpool.slot(j).velocity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The 496 tail at scale 0.6: 6 dusts, fadeIn 100+owner.
        let mut q = proj(496);
        q.scale = 0.6;
        q.owner = 3;
        // `:33041-33046` — aiStyle 91 resizes the box to
        // width = height = (int)(20*scale) = 12 and re-centres around Center
        // before the NewDust loop.
        let (ocx, ocy) = q.center();
        q.w = (20.0 * q.scale) as i32 as f32;
        q.h = q.w;
        q.pos = Vec2::new(ocx - q.w / 2.0, ocy - q.h / 2.0);
        assert_eq!((q.w as i32, q.h as i32), (12, 12));
        let mut pool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(58);
        let mut mpool2 = DustPool::new();
        let mut mirror2 = UnifiedRandom::new(58);
        let mut d2 = ProjDust { pool: &mut pool2, ctx: &c, rng: &mut rng2 };
        style91_shadowflame_tail_496(&q, &w, &mut d2);
        let (qx, qy) = q.center();
        let mut i = 0.0f32;
        while i < 0.6 * 10.0 {
            let idx = mpool2.new_dust(
                &mut mirror2, &c, &w, q.pos, q.w as i32, q.h as i32, 27,
                q.vel.x, q.vel.y, 100, Color::default(), 1.1,
            );
            let md = mpool2.slot_mut(idx);
            md.position = (md.position + Vec2::new(qx, qy)) / 2.0;
            md.no_gravity = true;
            md.velocity *= 0.1;
            md.velocity -= q.vel * (1.3 - 0.6);
            md.fade_in = 103.0;
            md.scale += 0.6 * 0.75;
            i += 1.0;
        }
        assert_eq!(active(&pool2).len(), 6);
        for j in 0..6 {
            assert_eq!(pool2.slot(j).fade_in, 103.0);
            assert_eq!(pool2.slot(j).position, mpool2.slot(j).position);
            assert_eq!(pool2.slot(j).velocity, mpool2.slot(j).velocity);
            assert_eq!(pool2.slot(j).scale, mpool2.slot(j).scale);
        }
        assert_eq!(rng2.next_range(0, 1000), mirror2.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:32783-32868`: the 490's alpha-0 ring
    /// (Next(2,4) speed, i=1's ×−0.75/×0.42, the UNGUARDED normalize of the
    /// Next(-10,11)² pick, the Next(8) variant) + the post-60 puff
    /// (Next(1,3), Next(2), fadeIn 2). Mirrored. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style89_ritual_490_ring_and_puff_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(490);
        // `:5695-5696` type 490 is width=height=14; `:32805-32806` at
        // alpha==0 gives scale = (1 - 0/255) * 0.6 = 0.6.
        p.w = 14.0;
        p.h = 14.0;
        p.scale = 0.6;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(61);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(61);
        let norm = |v: Vec2| {
            let inv = 1.0f32 / ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
            Vec2::new(v.x * inv, v.y * inv)
        };
        {
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style89_ritual_ring_490(&p, &w, &mut d);
        }
        let (cx, cy) = p.center();
        for i in 0..2 {
            let mut speed = mirror.next_range(2, 4) as f32;
            let mut sc = p.scale;
            if i == 1 {
                sc *= 0.42;
                speed *= -0.75;
            }
            let dir = norm(Vec2::new(
                mirror.next_range(-10, 11) as f32,
                mirror.next_range(-10, 11) as f32,
            ));
            let idx = mpool.new_dust(
                &mut mirror, &c, &w, p.pos, p.w as i32, p.h as i32, 228,
                0.0, 0.0, 100, Color::default(), 2.0,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.no_light = true;
            md.position = Vec2::new(cx, cy) + dir * 204.0 * sc;
            if mirror.next_range(0, 8) == 0 {
                md.velocity = dir * -speed * 2.0;
                md.scale += 0.5;
            } else {
                md.velocity = dir * -speed;
            }
        }
        {
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style89_ritual_puff_490(&p, &w, &mut d);
        }
        let speed = mirror.next_range(1, 3) as f32;
        let dir = norm(Vec2::new(
            mirror.next_range(-10, 11) as f32,
            mirror.next_range(-10, 11) as f32,
        ));
        let idx = mpool.new_dust(
            &mut mirror, &c, &w, p.pos, p.w as i32, p.h as i32, 228,
            0.0, 0.0, 100, Color::default(), 2.0,
        );
        let md = mpool.slot_mut(idx);
        md.no_gravity = true;
        md.no_light = true;
        md.position = Vec2::new(cx, cy);
        if mirror.next_range(0, 2) == 0 {
            md.velocity = dir * speed * 2.0;
            md.scale += 0.5;
        } else {
            md.velocity = dir * speed;
        }
        md.fade_in = 2.0;
        assert_eq!(active(&pool).len(), 3);
        for j in 0..3 {
            assert_eq!(pool.slot(j).position, mpool.slot(j).position);
            assert_eq!(pool.slot(j).velocity, mpool.slot(j).velocity);
            assert_eq!(pool.slot(j).scale, mpool.slot(j).scale);
        }
        assert_eq!(pool.slot(2).fade_in, 2.0);
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:32424-32430` (the 492's per-cell 204:
    /// fadeIn 0.75, ×0.1, noLight, ZERO explicit draws) + `:32953-32961`
    /// (the 518's RotatedByRandom orbit point, the 0×0 spawn then the
    /// position/velocity overwrites). Mirrored. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style90_spark492_and_style94_orbit518_mirror() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(67);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(67);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style90_lantern_spark_492(&w, &mut d, 63, 57);
        let idx = mpool.new_dust(
            &mut mirror, &c, &w, Vec2::new(63.0 * 16.0, 57.0 * 16.0),
            16, 16, 204, 0.0, 0.0, 150, Color::default(), 0.3,
        );
        let md = mpool.slot_mut(idx);
        md.fade_in = 0.75;
        md.velocity *= 0.1;
        md.no_light = true;
        assert_eq!(active(&pool).len(), 1);
        assert_eq!(pool.slot(0).fade_in, 0.75);
        assert!(pool.slot(0).no_light);
        assert_eq!(pool.slot(0).velocity, mpool.slot(0).velocity);
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The 518 orbit spark.
        let mut p = proj(518);
        p.scale = 0.8;
        p.w = 32.0;
        p.h = 32.0;
        let mut pool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(68);
        let mut mpool2 = DustPool::new();
        let mut mirror2 = UnifiedRandom::new(68);
        let mut d2 = ProjDust { pool: &mut pool2, ctx: &c, rng: &mut rng2 };
        style94_coin_portal_spark_518(&p, &w, &mut d2);
        let half = Vec2::new(32.0, 32.0) * 0.8 * 0.85 / 2.0;
        let angle = mirror2.next_double() * 6.2831854820251465
            - mirror2.next_double() * 6.2831854820251465;
        let point = crate::bow_launch::rotated_by(Vec2::Y, angle) * half;
        let (cx, cy) = p.center();
        let at = Vec2::new(cx, cy) + point;
        let idx = mpool2.new_dust(&mut mirror2, &c, &w, at, 0, 0, 246, 0.0, 0.0, 0, Color::default(), 1.0);
        let md = mpool2.slot_mut(idx);
        md.position = at;
        md.velocity = Vec2::ZERO;
        assert_eq!(active(&pool2).len(), 1);
        assert_eq!(pool2.slot(0).position, at);
        assert_eq!(pool2.slot(0).velocity, Vec2::ZERO);
        assert_eq!(pool2.slot(0).dust_type, 246);
        assert_eq!(rng2.next_range(0, 1000), mirror2.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:33554-33580` (the 524's two Next(3)!=0
    /// puffs, i=1's +vel/2, the (800−ai[0])/800+0.1 scale) +
    /// `:33145-33151` (the 526's two Centre 228s, +(4,4), NextFloat scale)
    /// + `:34682-34695` (the 836's 3×31 White alpha-50 ×0.3 burst).
    /// Mirrored. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style96_puffs524_style98_pair526_style112_burst836_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(524);
        p.ai[0] = 100.6;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(71);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(71);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style96_ichor_puffs_524(&p, &w, &mut d);
        let (cx, cy) = p.center();
        for i in 0..2 {
            if mirror.next_range(0, 3) != 0 {
                let idx = mpool.new_dust(
                    &mut mirror, &c, &w, p.pos, 10, 10, 170,
                    0.0, 0.0, 100, Color::default(), 1.0,
                );
                let md = mpool.slot_mut(idx);
                md.position = (md.position + Vec2::new(cx, cy)) / 2.0;
                md.no_gravity = true;
                md.velocity *= 0.1;
                if i == 1 {
                    md.position += p.vel / 2.0;
                }
                md.scale *= (800.0 - 100.6) / 800.0 + 0.1;
            }
        }
        assert_eq!(active(&pool).len(), active(&mpool).len());
        for &i in &active(&pool) {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).scale, mpool.slot(i).scale);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        // The 526 pair.
        let q = proj(526);
        let mut pool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(72);
        let mut mpool2 = DustPool::new();
        let mut mirror2 = UnifiedRandom::new(72);
        let mut d2 = ProjDust { pool: &mut pool2, ctx: &c, rng: &mut rng2 };
        style98_cultist_particle_pair_526(&q, &w, &mut d2);
        let (qx, qy) = q.center();
        for _ in 0..2 {
            let idx = mpool2.new_dust(
                &mut mirror2, &c, &w, Vec2::new(qx, qy), 0, 0, 228,
                0.0, 0.0, 100, Color::default(), 1.0,
            );
            let md = mpool2.slot_mut(idx);
            md.no_gravity = true;
            md.position += Vec2::splat(4.0);
            md.scale += mirror2.next_float();
        }
        assert_eq!(active(&pool2).len(), 2);
        for j in 0..2 {
            assert_eq!(pool2.slot(j).position, mpool2.slot(j).position);
            assert_eq!(pool2.slot(j).scale, mpool2.slot(j).scale);
        }
        assert_eq!(rng2.next_range(0, 1000), mirror2.next_range(0, 1000));
        // The 836 burst.
        let mut r = proj(836);
        // `:8112-8113` type 836 is width=height=4 (NewDust clamps to 5).
        r.w = 4.0;
        r.h = 4.0;
        let mut pool3 = DustPool::new();
        let mut rng3 = UnifiedRandom::new(73);
        let mut mpool3 = DustPool::new();
        let mut mirror3 = UnifiedRandom::new(73);
        let mut d3 = ProjDust { pool: &mut pool3, ctx: &c, rng: &mut rng3 };
        style112_dandelion_burst_836(&r, &w, &mut d3);
        for _ in 0..3 {
            let idx = mpool3.new_dust(
                &mut mirror3, &c, &w, r.pos, r.w as i32, r.h as i32, 31,
                0.0, 0.0, 50, Color::WHITE, 1.2,
            );
            let md = mpool3.slot_mut(idx);
            md.velocity *= 0.3;
            md.no_gravity = true;
        }
        assert_eq!(active(&pool3).len(), 3);
        for j in 0..3 {
            assert_eq!(pool3.slot(j).color, Color::WHITE);
            assert_eq!(pool3.slot(j).velocity, mpool3.slot(j).velocity);
        }
        assert_eq!(rng3.next_range(0, 1000), mirror3.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:34518-34583`: the 578/579 dissolve twin
    /// switch. TWO Next(3) draws per tick regardless of outcome; case 0 =
    /// 229 + Next(10,21) re-roll + rot(+π/2)·6, case 1 = 240 at ×30 +
    /// rot(−π/2)·3, case 2 = nothing; each taken dust: the spin's TWO
    /// NextDouble draws FIRST, internals, then NextFloat scale + fadeIn
    /// 0.5. Mirrored over 30 dissolve ticks. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_vortex_dissolve_twin_578_579_mirror() {
        let w = world();
        let c = ctx();
        let center = Vec2::new(1016.0, 905.0);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(79);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(79);
        for t in 0..30 {
            let scale = 1.0 - (t as f32 + 1.0) / 60.0;
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            vortex_dissolve_twin_578_579(&w, &mut d, center, scale);
            for _ in 0..2 {
                let pick = mirror.next_range(0, 3);
                if pick == 2 {
                    continue;
                }
                let angle = mirror.next_double() * 6.2831854820251465
                    - mirror.next_double() * 6.2831854820251465;
                let spin = crate::bow_launch::rotated_by(Vec2::Y, angle) * scale;
                let ty = if pick == 0 { 229 } else { 240 };
                let idx = mpool.new_dust(
                    &mut mirror, &c, &w, center - spin * 30.0, 0, 0, ty,
                    0.0, 0.0, 0, Color::default(), 1.0,
                );
                let md = mpool.slot_mut(idx);
                md.no_gravity = true;
                if pick == 0 {
                    md.position = center - spin * mirror.next_range(10, 21) as f32;
                    md.velocity = crate::bow_launch::rotated_by(spin, 1.5707963705062866) * 6.0;
                } else {
                    md.position = center - spin * 30.0;
                    md.velocity = crate::bow_launch::rotated_by(spin, -1.5707963705062866) * 3.0;
                }
                md.scale = 0.5 + mirror.next_float();
                md.fade_in = 0.5;
            }
        }
        let act = active(&pool);
        assert_eq!(act.len(), active(&mpool).len());
        assert!(!act.is_empty());
        for &i in &act {
            assert!([229, 240].contains(&pool.slot(i).dust_type));
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).scale, mpool.slot(i).scale);
            assert_eq!(pool.slot(i).fade_in, 0.5);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:35079-35116`: the flag58 explosion's
    /// 4+20+5+10 = 39 dusts; the UnitY loops draw RotatedByRandom(π)'s TWO
    /// NextDoubles + ONE NextDouble radius, the UnitX loops rotate by the
    /// velocity and take the full width/2 (no radius draw). Mirrored.
    /// WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style117_whip_explosion_612_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(612);
        p.w = 52.0;
        p.h = 52.0;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(83);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(83);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style117_whip_explosion_612(&p, &w, &mut d);
        let (cx, cy) = p.center();
        let center = Vec2::new(cx, cy);
        let vel_rot = (p.vel.y as f64).atan2(p.vel.x as f64) as f32 as f64;
        let mut y_point = |m: &mut UnifiedRandom| {
            let a = m.next_double() * 3.1415927410125732 - m.next_double() * 3.1415927410125732;
            center + crate::bow_launch::rotated_by(Vec2::Y, a) * (m.next_double() as f32) * 52.0 / 2.0
        };
        let mut x_point = |m: &mut UnifiedRandom| {
            let a = m.next_double() * 3.1415927410125732 - m.next_double() * 3.1415927410125732;
            center + crate::bow_launch::rotated_by(crate::bow_launch::rotated_by(Vec2::X, a), vel_rot) * 52.0 / 2.0
        };
        for _ in 0..4 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 52, 52, 31, 0.0, 0.0, 100, Color::default(), 1.5);
            let at = y_point(&mut mirror);
            mpool.slot_mut(idx).position = at;
        }
        for _ in 0..10 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 52, 52, 6, 0.0, 0.0, 200, Color::default(), 2.7);
            let at = y_point(&mut mirror);
            let md = mpool.slot_mut(idx);
            md.position = at;
            md.no_gravity = true;
            md.velocity *= 3.0;
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 52, 52, 6, 0.0, 0.0, 100, Color::default(), 1.5);
            let at = y_point(&mut mirror);
            let md = mpool.slot_mut(idx);
            md.position = at;
            md.velocity *= 2.0;
            md.no_gravity = true;
            md.fade_in = 2.5;
        }
        for _ in 0..5 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 52, 52, 6, 0.0, 0.0, 0, Color::default(), 2.7);
            let at = x_point(&mut mirror);
            let md = mpool.slot_mut(idx);
            md.position = at;
            md.no_gravity = true;
            md.velocity *= 3.0;
        }
        for _ in 0..10 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 52, 52, 31, 0.0, 0.0, 0, Color::default(), 1.5);
            let at = x_point(&mut mirror);
            let md = mpool.slot_mut(idx);
            md.position = at;
            md.no_gravity = true;
            md.velocity *= 3.0;
        }
        assert_eq!(active(&pool).len(), 39);
        for i in 0..39 {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).fade_in, mpool.slot(i).fade_in);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:35118-35214`: the flag59 explosion's
    /// 20+15+200 = 235 dusts; the six pre-loop draws (3 angles + 3 radii +
    /// the max banding), the 200-ring's captured-velocity normalize, the
    /// i-banded axis-half/rotation, the NextFloat·2 + Next(4) fadeIn pair,
    /// the i<100 position/velocity flip. Mirrored. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style117_guardian_explosion_624_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(624);
        p.w = 52.0;
        p.h = 52.0;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(89);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(89);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style117_guardian_explosion_624(&p, &w, &mut d);
        let (cx, cy) = p.center();
        let center = Vec2::new(cx, cy);
        let vel_rot = (p.vel.y as f64).atan2(p.vel.x as f64) as f32 as f64;
        let norm = |v: Vec2| {
            let inv = 1.0f32 / ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
            Vec2::new(v.x * inv, v.y * inv)
        };
        for _ in 0..20 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 52, 52, 135, 0.0, 0.0, 100, Color::default(), 1.5);
            let a = mirror.next_double() * 3.1415927410125732 - mirror.next_double() * 3.1415927410125732;
            let at = center + crate::bow_launch::rotated_by(Vec2::Y, a) * (mirror.next_double() as f32) * 52.0 / 2.0;
            let md = mpool.slot_mut(idx);
            md.position = at;
            md.velocity *= 2.0;
            md.no_gravity = true;
            md.fade_in = 2.5;
        }
        for _ in 0..15 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 52, 52, 135, 0.0, 0.0, 0, Color::default(), 2.7);
            let a = mirror.next_double() * 3.1415927410125732 - mirror.next_double() * 3.1415927410125732;
            let at = center + crate::bow_launch::rotated_by(crate::bow_launch::rotated_by(Vec2::X, a), vel_rot) * 52.0 / 2.0;
            let md = mpool.slot_mut(idx);
            md.position = at;
            md.no_gravity = true;
            md.velocity *= 3.0;
        }
        // The C# widens from FLOAT (`:35140-35145`): `(float)NextDouble() *
        // ((float)Math.PI * 2f)` and `7f + (float)NextDouble() * 7f`.
        let two_pi = (std::f32::consts::PI * 2.0) as f64;
        let a1 = (mirror.next_double() as f32 * two_pi as f32) as f64;
        let a2 = (mirror.next_double() as f32 * two_pi as f32) as f64;
        let a3 = (mirror.next_double() as f32 * two_pi as f32) as f64;
        let r1 = (7.0f32 + mirror.next_double() as f32 * 7.0f32) as f64;
        let r2 = (7.0f32 + mirror.next_double() as f32 * 7.0f32) as f64;
        let r3 = (7.0f32 + mirror.next_double() as f32 * 7.0f32) as f64;
        let rmax = r1.max(r2).max(r3);
        for i in 0..200 {
            let radius = if i > 150 { r3 } else if i > 100 { r1 } else if i > 50 { r2 } else { rmax };
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 6, 6, 135, 0.0, 0.0, 100, Color::default(), 1.0);
            let mut spin = mpool.slot(idx).velocity;
            let md = mpool.slot_mut(idx);
            md.position = center;
            spin = norm(spin) * radius as f32;
            if i > 150 {
                spin.y *= 0.5;
                spin = crate::bow_launch::rotated_by(spin, a3);
            } else if i > 100 {
                spin.x *= 0.5;
                spin = crate::bow_launch::rotated_by(spin, a1);
            } else if i > 50 {
                spin.y *= 0.5;
                spin = crate::bow_launch::rotated_by(spin, a2);
            }
            md.velocity *= 0.2;
            md.velocity += spin;
            md.scale = 2.0;
            md.no_gravity = true;
            md.fade_in = mirror.next_float() * 2.0;
            if mirror.next_range(0, 4) == 0 {
                md.fade_in = 2.5;
            }
            md.no_light = true;
            if i < 100 {
                md.position += md.velocity * 20.0;
                md.velocity *= -1.0;
            }
        }
        assert_eq!(active(&pool).len(), 235);
        for i in 0..235 {
            assert_eq!(pool.slot(i).position, mpool.slot(i).position);
            assert_eq!(pool.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(pool.slot(i).scale, mpool.slot(i).scale);
            assert_eq!(pool.slot(i).fade_in, mpool.slot(i).fade_in);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:36428-36544`: the rise's 3×31
    /// (`:36446-36453`, the TWO Next(5) post-writes, the integer-half rotated
    /// pin at the SetDefaults height 30 → offset (0,−15)) + the 60-burst
    /// (`:36506-36524`) / 9-plume (`:36525-36544`, guarded by `num973 == 1`)
    /// SelectRandom(6,259,158) shape (pick FIRST, alpha 200, the (0.3,2) mul
    /// + 2·sign, NextFloat scale, the edge pin, the sign==−1 Next(4) kick).
    /// Mirrored both signs: 63 dusts for sign=−1 (no plume), 72 for sign=1.
    /// WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style126_rise_burst_plume_mirror() {
        let w = world();
        let c = ctx();
        for sign in [1i32, -1] {
            let mut p = proj(654);
            p.w = 30.0;
            // `:7068-7069` SetDefaults height is 30; the `:36460-36480`
            // resize runs only after the rise (`:36446-36453`).
            p.h = 30.0;
            p.rot = 0.3;
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(97);
            let mut mpool = DustPool::new();
            let mut mirror = UnifiedRandom::new(97);
            {
                let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
                style126_column_rise(&p, &w, &mut d);
            }
            let (rx, ry) = p.center();
            let at = Vec2::new(rx, ry)
                + crate::bow_launch::rotated_by(Vec2::new(0.0, -15.0), 0.3f64) * 1.1;
            for _ in 0..3 {
                let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 30, 30, 31, 0.0, 0.0, 100, Color::default(), 1.0);
                let md = mpool.slot_mut(idx);
                md.scale = 0.1 + mirror.next_range(0, 5) as f32 * 0.1;
                md.fade_in = 1.5 + mirror.next_range(0, 5) as f32 * 0.1;
                md.no_gravity = true;
                md.position = at;
            }
            // The post-resize fixture height (the C# sets height = num977):
            // the burst/plume spawn box and the edge pin read it.
            p.h = 96.0;
            let plume = if sign == 1 { 9 } else { 0 };
            {
                let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
                style126_column_burst(&p, &w, &mut d, sign);
                // `:36525` — the plume loop only runs when num973 == 1.
                if sign == 1 {
                    style126_column_plume(&p, &w, &mut d, sign);
                }
            }
            let (cx, cy) = p.center();
            for _ in 0..(60 + plume) {
                let ty = [6, 259, 158][mirror.next_range(0, 3) as usize];
                let idx = mpool.new_dust(
                    &mut mirror, &c, &w, p.pos, 30, 96, ty,
                    0.0, 2.5 * sign as f32, 0, Color::default(), 1.0,
                );
                let md = mpool.slot_mut(idx);
                md.alpha = 200;
                md.velocity *= Vec2::new(0.3, 2.0);
                md.velocity.y += (2 * sign) as f32;
                md.scale += mirror.next_float();
                md.position = Vec2::new(cx, cy + 96.0 * 0.5 * (-sign) as f32);
                if sign == -1 && mirror.next_range(0, 4) != 0 {
                    md.velocity.y -= 0.2;
                }
            }
            let total = 3 + 60 + plume;
            assert_eq!(active(&pool).len(), total, "3 + 60 + (9 iff sign == 1)");
            for j in 0..total {
                assert_eq!(pool.slot(j).position, mpool.slot(j).position);
                assert_eq!(pool.slot(j).velocity, mpool.slot(j).velocity);
                assert_eq!(pool.slot(j).scale, mpool.slot(j).scale);
                assert_eq!(pool.slot(j).alpha, mpool.slot(j).alpha);
            }
            assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        }
    }

    /// W4-e3 AI-inline window — `:36552-36601`: the column body's six
    /// Next(3)<2 gates + the Next(6)<3 lerp/pull split (the pull's
    /// UNGUARDED DirectionFrom normalize, the −sign Y flip) + the tail's
    /// six NextFloat()<0.5 gates with the (0.6,1.5) mul and NO pin.
    /// Mirrored. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style126_column_body_and_tail_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(670);
        p.w = 30.0;
        p.h = 160.0;
        let sign = -1i32;
        let anchor = p.pos + Vec2::new(0.0, p.h - 96.0);
        let edge_y = p.pos.y + p.h;
        let col_h = 96i32;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(101);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(101);
        {
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style126_column_body(&p, &w, &mut d, sign, anchor, edge_y, col_h);
            style126_column_tail(&p, &w, &mut d, sign, anchor, col_h);
        }
        let (cx, cy) = p.center();
        let norm = |v: Vec2| {
            let inv = 1.0f32 / ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
            Vec2::new(v.x * inv, v.y * inv)
        };
        for _ in 0..6 {
            if mirror.next_range(0, 3) < 2 {
                let idx = mpool.new_dust(&mut mirror, &c, &w, anchor, 30, col_h, 6, 0.0, 0.0, 90, Color::default(), 2.5);
                let md = mpool.slot_mut(idx);
                md.no_gravity = true;
                md.fade_in = 1.0;
                if md.velocity.y > 0.0 {
                    md.velocity.y *= -1.0;
                }
                if mirror.next_range(0, 6) < 3 {
                    md.position.y += (edge_y - md.position.y) * 0.5;
                    md.velocity *= 5.0;
                    md.velocity.y -= 3.0;
                    md.position.x = cx;
                    md.no_gravity = false;
                    md.no_light = true;
                    md.fade_in = 0.4;
                    md.scale *= 0.3;
                } else {
                    let dir = norm(Vec2::new(cx, cy) - md.position);
                    md.velocity = dir * md.velocity.length() * 0.25;
                }
                md.velocity.y *= (-sign) as f32;
            }
        }
        for _ in 0..6 {
            if !(mirror.next_float() < 0.5) {
                let ty = [6, 259, 158][mirror.next_range(0, 3) as usize];
                let idx = mpool.new_dust(
                    &mut mirror, &c, &w, anchor, 30, col_h, ty,
                    0.0, 2.5 * sign as f32, 0, Color::default(), 1.0,
                );
                let md = mpool.slot_mut(idx);
                md.alpha = 200;
                md.velocity *= Vec2::new(0.6, 1.5);
                md.scale += mirror.next_float();
                if sign == -1 && mirror.next_range(0, 4) != 0 {
                    md.velocity.y -= 0.2;
                }
            }
        }
        let act = active(&pool);
        assert_eq!(act.len(), active(&mpool).len());
        assert!(!act.is_empty());
        for &j in &act {
            assert_eq!(pool.slot(j).position, mpool.slot(j).position);
            assert_eq!(pool.slot(j).velocity, mpool.slot(j).velocity);
            assert_eq!(pool.slot(j).scale, mpool.slot(j).scale);
            assert_eq!(pool.slot(j).fade_in, mpool.slot(j).fade_in);
            assert_eq!(pool.slot(j).no_gravity, mpool.slot(j).no_gravity);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:36699-36782`: the 658 plume (amount
    /// NextFloat FIRST, the X-lerp second, the >−1.2-gated velocity.X
    /// NextFloat, the unconditional velocity.Y NextFloat) + the two orbit
    /// loops (first .RotatedBy(rotation), second NOT; Next(10) gates every
    /// iteration). Mirrored. WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style128_sandnado_658_plume_and_orbits_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(658);
        p.rot = 1.1;
        let opacity_x_local0 = 0.8 * 0.8;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(93);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(93);
        {
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            style128_sandnado_plume_658(&p, &w, &mut d);
            style128_sandnado_orbits_658(&p, &w, &mut d, opacity_x_local0);
        }
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let amount = mirror.next_float();
        let mut dir = Vec2::new(lerp(0.1, 1.0, mirror.next_float()), lerp(-0.5, 0.9, amount));
        dir.x *= lerp(2.2, 0.6, amount);
        dir.x *= -1.0;
        let (cx, cy) = p.center();
        let center = Vec2::new(cx, cy);
        let point = center + Vec2::new(60.0, 200.0) * dir * 0.5 + Vec2::new(2.0, 10.0);
        let idx = mpool.new_dust(&mut mirror, &c, &w, point, 0, 0, 269, 0.0, 0.0, 0, Color::default(), 1.0);
        let md = mpool.slot_mut(idx);
        md.position = point;
        md.fade_in = 1.0;
        md.scale = 0.3;
        if dir.x > -1.2 {
            md.velocity.x = 1.0 + mirror.next_float();
        }
        md.velocity.y = mirror.next_float() * -0.5 - 1.0;
        let mut rotated_fired = 0usize;
        for loop_i in 0..2 {
            for i in 0..2 {
                if mirror.next_range(0, 10) == 0 {
                    let mut spin = crate::bow_launch::rotated_by(
                        Vec2::Y, (i as f32 * std::f32::consts::PI) as f64,
                    );
                    if loop_i == 0 {
                        // `:36761` widens the f32 `rotation` into RotatedBy.
                        spin = crate::bow_launch::rotated_by(spin, p.rot as f64);
                        rotated_fired += 1;
                    }
                    let idx = mpool.new_dust(&mut mirror, &c, &w, center, 0, 0, 267, 0.0, 0.0, 225, Color::WHITE, 1.5);
                    let md = mpool.slot_mut(idx);
                    md.no_gravity = true;
                    md.no_light = true;
                    md.scale = opacity_x_local0;
                    md.position = center;
                    md.velocity = spin * 2.5;
                }
            }
        }
        let act = active(&pool);
        assert_eq!(act.len(), active(&mpool).len());
        assert!(act.len() >= 1);
        assert_eq!(rotated_fired, 1, "seed 93 passes loop_i == 0 i == 0 Next(10)==0");
        for &j in &act {
            assert_eq!(pool.slot(j).position, mpool.slot(j).position);
            assert_eq!(pool.slot(j).velocity, mpool.slot(j).velocity);
            assert_eq!(pool.slot(j).scale, mpool.slot(j).scale);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e3 AI-inline window — `:37027-37043`: the 672 motes at vel.Y −4
    /// (count 5): the Next(2) gate per iteration, rise NextFloat, the
    /// X-jitter NextFloat, the integer Next(3) phase, the Lerp NextFloat,
    /// the Perfect 27 (25,25,25,25), the velocity.Y NextFloat. Mirrored.
    /// WRITTEN NOT RUN.
    #[test]
    fn w4_e3_style132_elder_wins_672_motes_mirror() {
        let w = world();
        let c = ctx();
        let mut p = proj(672);
        p.vel = Vec2::new(0.0, -4.0);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(107);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(107);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        style132_elder_wins_motes_672(&p, &w, &mut d);
        let (cx, cy) = p.center();
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        for _ in 0..5 {
            if mirror.next_range(0, 2) == 0 {
                let rise = mirror.next_float() * 4.0;
                let mut x = mirror.next_float() * 0.1 - 0.05;
                let phase = mirror.next_range(0, 3) as f64 / 3.0;
                x += (((p.pos.y + rise) * 0.01) as f64 + 6.2831854820251465 * phase).sin() as f32 * 0.5;
                x = lerp(mirror.next_float() - 0.5, x, 1.0);
                let mut point = Vec2::new(x, 0.5 - x.abs()) * Vec2::new(100.0, 50.0);
                point.y += rise;
                let idx = mpool.new_dust_perfect(
                    &mut mirror, &c, &w, Vec2::new(cx, cy) + point, 27,
                    Some(Vec2::ZERO), 0, Color::new(25, 25, 25, 25), 1.1,
                );
                let md = mpool.slot_mut(idx);
                md.velocity.y = mirror.next_float() * 2.0;
                md.fade_in = 0.1;
            }
        }
        let act = active(&pool);
        assert_eq!(act.len(), active(&mpool).len());
        assert!(!act.is_empty(), "seed 107 passes the 1-in-2 gate in 5 tries");
        for &j in &act {
            assert_eq!(pool.slot(j).dust_type, 27);
            assert_eq!(pool.slot(j).color, Color::new(25, 25, 25, 25));
            assert_eq!(pool.slot(j).position, mpool.slot(j).position);
            assert_eq!(pool.slot(j).velocity, mpool.slot(j).velocity);
            assert_eq!(pool.slot(j).fade_in, 0.1);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

}

#[cfg(test)]
mod bug29_meowmere_ring_tests {
    use super::*;

    fn world() -> World {
        World::new("e3".into(), 200, 200)
    }

    fn ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(3200.0, 3200.0),
            max_dust_to_draw: 6000,
        }
    }

    fn active(pool: &DustPool) -> Vec<usize> {
        (0..6000).filter(|&i| pool.slot(i).active).collect()
    }

    fn proj(kind: u16) -> Projectile {
        Projectile {
            active: true,
            kind,
            pos: Vec2::new(1000.0, 900.0),
            vel: Vec2::new(4.0, 2.0),
            w: 10.0,
            h: 10.0,
            direction: 1,
            ..Default::default()
        }
    }

    /// BUG-29: the 502 star's bounce fires the rainbow ring
    /// (`Projectile.cs:18242-18253`): `10 + ai0*4` type-66 dusts at the
    /// centre, noGravity, scale `1 + ai0/3`, each with the hsl hue.
    #[test]
    fn meowmere_bounce_ring_draws_the_rainbow_ring() {
        let w = World::new("m29".into(), 100, 100);
        let c = SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        };
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(29);
        meowmere_bounce_ring(
            &w,
            Vec2::new(800.0, 800.0),
            1.0,
            &mut rng,
            &mut dust,
            &c,
        );
        let live: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        assert_eq!(live.len(), 14, "10 + ai0*4 dusts (ai0 = 1)");
        let first = dust.slot(live[0]);
        assert_eq!(first.dust_type, 66);
        assert_eq!(first.position, Vec2::new(800.0, 800.0));
        assert!(first.no_gravity);
        assert!((first.scale - (1.0 + 1.0 / 3.0)).abs() < 1e-6, "scale 1+ai0/3");
        // hslToRgb(0, 1, 0.5) = pure red for the first ring entry.
        assert_eq!((first.color.r, first.color.g, first.color.b), (255, 0, 0));
        // The ring repeats one hue step later: i/num21 must advance.
        assert_ne!(dust.slot(live[1]).color, first.color);
    }

    /// c2021 (audit 08 / a08-056) — the C# `:18242`/`:18249` angle math is
    /// f32: `RotatedByRandom(3.1415927410125732)` uses the DOUBLE value of
    /// f32 PI, and `RotatedBy((float)Math.PI * 2f * num22 / num21)` widens
    /// the f32 product/quotient to the double `RotatedBy` argument.
    /// Mirrored on a twin stream + scratch pool (seed 29, ai0 = 1).
    #[test]
    fn meowmere_bounce_ring_uses_csharp_f32_angle_and_float_pi() {
        let w = World::new("m29-pi".into(), 100, 100);
        let c = SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        };
        let center = Vec2::new(800.0, 800.0);
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(29);
        meowmere_bounce_ring(&w, center, 1.0, &mut rng, &mut dust, &c);
        let live: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        assert_eq!(live.len(), 14, "10 + ai0*4 dusts (ai0 = 1)");

        // `Projectile.cs:18242`: RotatedByRandom(3.1415927410125732).
        let max = 3.1415927410125732f64;
        let mut mrng = tr_core::UnifiedRandom::new(29);
        let ang = mrng.next_double() * max - mrng.next_double() * max;
        let spinning = crate::bow_launch::rotated_by(Vec2::new(0.0, -3.0 - 1.0), ang);
        let num21 = 10.0f32 + 1.0f32 * 4.0f32;
        let mut scratch = DustPool::new();
        let mut expected: Vec<Vec2> = Vec::new();
        let mut i = 0.0f32;
        while i < num21 {
            // The NewDust internals draw first (same order as the emitter).
            let _ = scratch.new_dust(
                &mut mrng,
                &c,
                &w,
                center,
                0,
                0,
                66,
                0.0,
                0.0,
                0,
                Color::TRANSPARENT,
                1.0,
            );
            // `Projectile.cs:18249`: (float)Math.PI * 2f * num22 / num21 (f32).
            let angle = (std::f32::consts::PI * 2.0 * i) / num21;
            let spin = crate::bow_launch::rotated_by(spinning, angle as f64);
            expected.push(spin * Vec2::new(1.05, 1.0) * (0.8 + mrng.next_float() * 0.4));
            i += 1.0;
        }
        for (k, &slot) in live.iter().enumerate() {
            assert_eq!(
                dust.slot(slot).velocity,
                expected[k],
                "C# f32 angle + float-PI max (ring index {k})"
            );
        }
        assert_eq!(
            rng.next_range(0, 1000),
            mrng.next_range(0, 1000),
            "the streams stay aligned"
        );
    }

    /// C0421 — `Projectile.cs:79558-79579` (type 905 HoneyBomb): the type-152
    /// kill dust has NO `noGravity` and NO `velocity.Y -= 1.2` (those belong
    /// to the 903 arm). After the type-152 `NewDust` tweak (`velocity *= 0.1;
    /// velocity.Y = -0.5`), only `velocity *= 7` / `*= 4` runs → Y = -3.5 / -2.0.
    #[test]
    fn a5_c0421_honey_bomb_905_dust_keeps_gravity_and_no_y_kick() {
        let w = world();
        let c = ctx();
        let p = proj(905);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(11);
        let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
        fluid_bomb_kill_dust(&p, &w, &mut d);
        let act = active(&pool);
        assert_eq!(act.len(), 30 + 80 * 2, "30 type-31 + 80 pairs of type-152");
        let (mut y7, mut y4) = (0, 0);
        for &i in &act {
            let dust = pool.slot(i);
            if dust.dust_type != 152 {
                continue;
            }
            assert!(!dust.no_gravity, "905 dust keeps gravity (C# has no noGravity)");
            if (dust.velocity.y + 3.5).abs() < 1e-4 {
                y7 += 1;
            } else if (dust.velocity.y + 2.0).abs() < 1e-4 {
                y4 += 1;
            } else {
                panic!("unexpected 905 velocity.y {}", dust.velocity.y);
            }
        }
        assert_eq!((y7, y4), (80, 80), "80 ×7 (-3.5) + 80 ×4 (-2.0), no Y−1.2");
    }

    /// C0420 — `Projectile.cs:79485` `int num7 = Dust.dustWater()`: the 903
    /// water bomb's 80 dust pairs take the live water-style dust
    /// (98..105/123/288), 33 only for the default style.
    #[test]
    fn a5_c0420_water_bomb_903_uses_water_style() {
        let w = world();
        let c = ctx();
        let p = proj(903);
        for (style, want) in [(0, 33), (7, 103), (10, 123), (12, 288)] {
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(11);
            let mut d = ProjDust { pool: &mut pool, ctx: &c, rng: &mut rng };
            fluid_bomb_kill_dust_ws(&p, &w, &mut d, style);
            let act = active(&pool);
            assert_eq!(act.len(), 30 + 80 * 2, "30 type-31 + 80 pairs");
            let water = act
                .iter()
                .filter(|&&i| pool.slot(i).dust_type == want)
                .count();
            assert_eq!(water, 80 * 2, "waterStyle {style} → dustWater() {want}");
        }
    }

    /// C0916 — `Projectile.cs:17367-17370`: the type-306 mount puff base is
    /// the FNA float ctor's banker's rounding: `(0.9, 0.7, 1.0)` →
    /// (230, 178, 255), warm `(1.0, 0.7, 0.5)` → (255, 178, 128).
    #[test]
    fn a5_c0916_mount_enchant_dust_base_uses_bankers_rounding() {
        assert_eq!(
            mount_enchant_color(62, 0.0),
            Color::new(230, 178, 255, 255),
            "violet base (62/64) rounds, not truncates"
        );
        assert_eq!(
            mount_enchant_color(63, 0.0),
            Color::new(255, 178, 128, 255),
            "warm base (63/65) rounds, not truncates"
        );
        assert_eq!(mount_enchant_color(64, 0.0), mount_enchant_color(62, 0.0));
        assert_eq!(mount_enchant_color(65, 0.0), mount_enchant_color(63, 0.0));
        // White lerp at t=1.
        assert_eq!(mount_enchant_color(62, 1.0), Color::WHITE);
        // The mount arm must route through the rounded helper, not `as u8`.
        let src = include_str!("projectile_dust.rs").replace("\r\n", "\n");
        let start = src.find("fn mount_enchant_color(").expect("helper");
        let end = start + src[start..].find("\n}\n").expect("body");
        assert!(src[start..end].contains("chillet_base_color"));
        let arm = src.find("if e.mount_active").expect("mount arm");
        let arm_body = &src[arm..arm + 1600];
        assert!(arm_body.contains("mount_enchant_color(e.mount_kind, t)"));
        assert!(!arm_body.contains("(0.9f32 * 255.0) as u8"));
        assert!(!arm_body.contains("(0.5f32 * 255.0) as u8"));
    }

    /// C0422/C0423 — `EmitEnchantmentVisualsAt` gates (`:17334-17377`): with
    /// no armed owner flag `enchantment_burst` returns an empty Vec before
    /// any box build; each single gate opens only when its C# conditions hold.
    #[test]
    fn a5_c0422_enchantment_burst_empty_without_owner_flags() {
        let mut p = proj(580);
        p.friendly = true;
        p.melee = true;
        p.ranged = false;
        p.hostile = false;
        assert!(
            enchantment_burst(&p, &EnchantOwnerFlags::default(), None).is_empty(),
            "no owner flag → empty Vec (no allocation path)"
        );
        // Frost set: needs melee/ranged + friendly + !hostile + !noEnchantments.
        let frost = EnchantOwnerFlags { frost_burn: true, ..Default::default() };
        assert_eq!(enchantment_burst(&p, &frost, None).len(), 1, "frost on melee");
        let mut hostile = p.clone();
        hostile.hostile = true;
        assert!(enchantment_burst(&hostile, &frost, None).is_empty(), "hostile excluded");
        let mut ranged_only = p.clone();
        ranged_only.melee = false;
        ranged_only.ranged = true;
        assert_eq!(enchantment_burst(&ranged_only, &frost, None).len(), 1, "frost on ranged");
        ranged_only.ranged = false;
        assert!(enchantment_burst(&ranged_only, &frost, None).is_empty(), "magic only excluded");
        // Magma Stone: melee + !noEnchantments.
        let magma = EnchantOwnerFlags { magma_stone: true, ..Default::default() };
        assert_eq!(enchantment_burst(&p, &magma, None).len(), 1, "magma on melee");
        assert!(enchantment_burst(&ranged_only, &magma, None).is_empty(), "magma needs melee");
        // Mount 62-65: melee/ranged + friendly + !hostile + !noEnchantments.
        let mount = EnchantOwnerFlags { mount_active: true, mount_kind: 62, ..Default::default() };
        assert_eq!(enchantment_burst(&p, &mount, None).len(), 1, "mount 62 on melee");
        let mount0 = EnchantOwnerFlags { mount_active: true, mount_kind: 0, ..Default::default() };
        assert!(enchantment_burst(&p, &mount0, None).is_empty(), "mount 0 has no dust");
        // Melee imbue: (melee || whip) + meleeEnchant > 0 + !noEnchantments.
        let imbue = EnchantOwnerFlags { melee_enchant: 2, ..Default::default() };
        assert_eq!(enchantment_burst(&p, &imbue, None).len(), 1, "imbue on melee");
        assert!(enchantment_burst(&ranged_only, &imbue, None).is_empty(), "imbue needs melee/whip");
        // noEnchantments kinds (480/1121/1131/1132) never emit.
        let mut sealed = p.clone();
        sealed.kind = 480;
        assert!(enchantment_burst(&sealed, &frost, None).is_empty(), "noEnchantments kind");
        assert!(enchantment_burst(&sealed, &imbue, None).is_empty(), "noEnchantments kind");
    }

    /// C0423 — the flag gate must precede every box builder and the
    /// intermediate `boxes: Vec` allocation is gone (one burst Vec only when
    /// a flag is actually armed).
    #[test]
    fn a5_c0423_enchantment_burst_gate_precedes_box_builders() {
        let src = include_str!("projectile_dust.rs").replace("\r\n", "\n");
        let start = src.find("pub(crate) fn enchantment_burst(").expect("fn");
        let body_start = src[start..].find('{').expect("brace") + start;
        let body = &src[body_start..body_start + 900];
        let gate = body.find("if !enchantment_flags_active(p, flags)").expect("flag gate");
        let early = body.find("return Vec::new();").expect("early return");
        assert!(gate < early, "the gate returns before any allocation");
        assert!(!body.contains("let boxes: Vec"), "no intermediate boxes Vec");
        assert!(
            !body.contains("boxes\n        .into_iter()"),
            "boxes are pushed straight into the burst Vec"
        );
    }
}
