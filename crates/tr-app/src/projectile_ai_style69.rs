//! W4-d7 (aiStyle-69) — the Flairon's recall head (404), `Projectile.AI`'s
//! `else if (this.aiStyle == 69)` block (`Projectile.cs:30671-30737`), its
//! two hit latches (`Damage_PVE_Inner` `:14158-14162` / `Damage_PVP`
//! `:14707-14711`) and its `HandleMovement` blocked-move arm (the
//! `:19531-19592` aiStyle-3/13/69/109 group's 69 half), ported 1:1 as PURE
//! machines (code-only mode: no compiler/tests were run on this branch;
//! the witness tests below are written, not executed).
//!
//! ## Census (research/167 row 69)
//!
//! ONE vanilla member: Flairon 404 (`ProjectileID.cs:1362`, `SetDefaults`
//! `Projectile.cs:4882-4891`: 26×26, friendly, `penetrate = -1`,
//! `alpha = 255`, melee). NOT the port's `FLAIRON` const (1058 =
//! FlaironFlail, the aiStyle-15 flail BODY, data.rs:613): item 2611
//! Flairon shoots **404** (`Item.cs:25528` — the port's itemdata row
//! already carries `projectile: Some(404)`), item 5526 FlaironFlail shoots
//! 1058 (`Item.cs:43534`). The module landed UNWIRED (the d5 /
//! `npc_ai_style25` precedent) and is now WIRED (the W4-d7 rows+wiring
//! round): the 404 `proj_data` row + the dispatch's aiStyle-69 arm route
//! here. The weapon fires 404 outbound; the FIRST NPC hit (or tile block)
//! latches `ai[0] = 1` and the head recalls to the owner, spawning 405
//! bubbles on the way back.
//!
//! ## The AI machine (verbatim, `:30671-30737`)
//!
//! * `:30673-30674` — `v = owner.Center − Center`;
//!   `rotation = v.ToRotation() − 1.57f` (the f32 literal) BEFORE the
//!   dead check.
//! * `:30675-30679` — owner dead: `Kill()` + return.
//! * `:30680-30694` — `SetDummyItemTime(10)`, `ChangeDir(v.X < 0 ? 1 : −1)`
//!   + `direction` the same, `itemRotation = (v * −1 * direction)
//!   .ToRotation()`, `spriteDirection = !(v.X > 0) ? 1 : −1` (the X == 0
//!   quirk: direction −1 but spriteDirection +1 — kept).
//! * `:30695-30698` — the arm latch: `ai[0] == 0 && |v| > 400` → 1.
//! * `:30699-30723` — the recall (`ai[0]` 1 or 2): `|v| > 1500` → Kill +
//!   return; `|v| > 600` → state 2; `tileCollide = false`; speed 20
//!   (state 2: 40); `velocity = Normalize(v) * speed`; `|v| < speed` →
//!   the arrival Kill + return.
//! * `:30724-30728` — `ai[1]++` every tick; `> 5` → `alpha = 0`.
//! * `:30729-30736` — `(int)ai[1] % 4 == 0` + local owner: the 405 bubble
//!   spawn — `(−v).SafeNormalize(0) * (Next(45,65) * 0.1f)` rotated by
//!   `(NextDouble() − 0.5) * 1.5707963705062866` (the f64 seam,
//!   `bow_launch::rotated_by`), at Centre, `this.damage`/`this.knockBack`,
//!   `ai0 = −10f`.
//!
//! Movement: the row keeps `tileCollide = true` until the recall clears
//! it; `AutomaticallyChangesDirection` EXCLUDES 69 (`:17292`/`:17294`) —
//! the arm owns the direction. A blocked move reaches the `:19531` group
//! (NOT the kill-on-tile default): [`flairon_tile_hit`] runs the
//! `Collision.HitTiles` dust (`:19568`) then latches `ai[0] = 1` +
//! netUpdate with NO velocity flip (the flip is the 3/109-only arm
//! `:19584-19588`); `UpdatePosition`'s shared integrate (`:20445`, 69 is
//! not in the `:20435` skip list) is the wiring caller's.
//!
//! ## RNG contract
//!
//! The local-owner every-4th-tick bubble spawn draws `Next(45,65)` speed
//! THEN one `NextDouble` jitter (`:30733-30734`), on the
//! `UpdateProjectiles` stream (`Main.cs:17775-17777`). A blocked outbound
//! move draws the `Next(3)` grass-cut roll (`:17964`) then
//! `Collision.HitTiles`'s `KillTile(fail: true, effectOnly: true)` dust
//! (`:19568`). Every other path (the recall, the kills, the latches)
//! draws zero. `PlaySound(0)` (`:19591`) is the `wants_sound` cue.

use crate::projectile::Projectile;
use glam::Vec2;
use tr_core::loot::DropRng;

/// `ProjectileID.Flairon` (`ProjectileID.cs:1362`) — the recall head. The
/// port's `FLAIRON` const (data.rs:613) is 1058 FlaironFlail, a DIFFERENT
/// kind (the aiStyle-15 body); this module owns 404 only.
pub const FLAIRON_HEAD: u16 = 404;

/// The `SetDefaults` row (`Projectile.cs:4882-4891`):
/// (width, height, penetrate, alpha); friendly + melee + the stock
/// `timeLeft = 3600` / `tileCollide = true` ride the wiring row.
pub const FLAIRON_HEAD_DEFAULTS: (f32, f32, i32, i32) = (26.0, 26.0, -1, 255);

/// What the arm reads off `Main.player[owner]` each tick (the d5
/// `CrystalLeafOwner` snapshot precedent): the centre and the dead flag.
#[derive(Clone, Copy, Debug)]
pub struct FlaironOwner {
    pub center: Vec2,
    pub dead: bool,
}

/// The arm's player writes (`:30680-30694`), riding back to the wiring
/// caller (the `FlailTick.facing`/`item_rotation` + the golf
/// `dummy_item_time` precedents): `ChangeDir(dir)`,
/// `itemRotation = (−v * dir).ToRotation()`, `SetDummyItemTime(10)`
/// (`Player.cs:4432-4441`).
#[derive(Clone, Copy, Debug)]
pub struct FlaironPlayerWrites {
    pub facing: i32,
    pub item_rotation: f32,
    pub dummy_item_time: i32,
}

/// One queued 405 bubble spawn (`Projectile.NewProjectile` `:30735`): the
/// C# spawn arguments; `ai0 = −10f` is the constant below, the owner rides
/// the slot's. The wiring spawn subtracts the row's half-box
/// (`:10876-10877`, the `FlailSpawnRequest` precedent).
#[derive(Clone, Copy, Debug)]
pub struct FlaironBubbleSpawn {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
    pub knock_back: f32,
}

/// The bubble's `NewProjectile` `ai0` argument (`:30735`'s trailing −10f).
pub const FLAIRON_BUBBLE_AI0: f32 = -10.0;

/// The tick's outcomes: the player writes (None only on the dead-owner
/// early return) and the optional bubble spawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct FlaironTick {
    pub writes: Option<FlaironPlayerWrites>,
    pub spawn: Option<FlaironBubbleSpawn>,
}

/// The slot's `Kill()` shape (the pool's `kill` convention).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `AI()`'s aiStyle-69 arm (`Projectile.cs:30671-30737`), verbatim.
pub fn flairon_step(
    p: &mut Projectile,
    owner: &FlaironOwner,
    local_owner: u8,
    rng: &mut dyn DropRng,
) -> FlaironTick {
    let mut tick = FlaironTick::default();
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let v = owner.center - center;
    // `:30674` — the owner-facing rotation (the f32 literal 1.57):
    // `vector46.ToRotation()` = `(float)Math.Atan2(v.Y, v.X)`
    // (`Utils.cs:1721-1724`), the double atan2 cast to f32.
    p.rot = (v.y as f64).atan2(v.x as f64) as f32 - 1.57;
    // `:30675-30679` — the dead-owner kill.
    if owner.dead {
        kill(p);
        return tick;
    }
    // `:30680-30694` — the player writes + the facing pair.
    let dir = if v.x < 0.0 { 1 } else { -1 };
    p.direction = dir;
    let iv = v * -1.0 * dir as f32;
    let item_rotation = (iv.y as f64).atan2(iv.x as f64) as f32;
    tick.writes = Some(FlaironPlayerWrites {
        facing: dir,
        item_rotation,
        dummy_item_time: 10,
    });
    // `:30694` — the X == 0 quirk: spriteDirection reads `!(X > 0)`.
    p.sprite_direction = if !(v.x > 0.0) { 1 } else { -1 };
    // `:30695-30698` — the 400-px arm latch.
    if p.ai[0] == 0.0 && v.length() > 400.0 {
        p.ai[0] = 1.0;
    }
    // `:30699-30723` — the recall ladder.
    if p.ai[0] == 1.0 || p.ai[0] == 2.0 {
        let num545 = v.length();
        if num545 > 1500.0 {
            kill(p);
            return tick;
        }
        if num545 > 600.0 {
            p.ai[0] = 2.0;
        }
        p.tile_collide = false;
        let mut num546 = 20.0f32;
        if p.ai[0] == 2.0 {
            num546 = 40.0;
        }
        // `:30717` — `Vector2.Normalize(vector46) * num567`: `X*X + Y*Y` in
        // f32, `Math.Sqrt` in double, then `1f /` and the two f32 multiplies
        // (the `bow_launch::safe_normalize` inner sequence; glam's `normalize`
        // takes an f32 sqrt).
        let inv = 1.0 / ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
        p.vel = Vec2::new(v.x * inv, v.y * inv) * num546;
        if v.length() < num546 {
            kill(p);
            return tick;
        }
    }
    // `:30724-30728` — the age counter + the alpha fade-in.
    p.ai[1] += 1.0;
    if p.ai[1] > 5.0 {
        p.alpha = 0;
    }
    // `:30729-30736` — the local-owner every-4th-tick bubble spawn.
    if (p.ai[1] as i32) % 4 == 0 && p.owner == local_owner {
        // The speed draw FIRST, then the ONE NextDouble jitter (the f64
        // seam — `Utils.RotatedBy` takes double radians).
        let speed = rng.next_range(45, 65) as f32 * 0.1;
        let jitter = (rng.next_double() - 0.5) * 1.5707963705062866;
        // `:30731-30732` — `v4 = vector46 * -1f; v4 = v4.SafeNormalize(Vector2.Zero)`:
        // the exact `Utils.cs:1928-1935` unit vector (`bow_launch::safe_normalize`),
        // not the glam `projectile::safe_normalize`.
        let v49 = crate::bow_launch::rotated_by(
            crate::bow_launch::safe_normalize(v * -1.0, Vec2::ZERO) * speed,
            jitter,
        );
        tick.spawn = Some(FlaironBubbleSpawn {
            x: center.x,
            y: center.y,
            vx: v49.x,
            vy: v49.y,
            damage: p.damage,
            knock_back: p.knock_back,
        });
    }
    tick
}

/// `Damage_PVE_Inner`'s aiStyle-69 arm (`Projectile.cs:14158-14162`) and
/// `Damage_PVP`'s identical arm (`:14707-14711`): the FIRST hit latches
/// the recall (`ai[0] = 1`) + netUpdate. The live PVE latch is applied
/// inline by `damage_pve`'s aiStyle-13/69 arm (`projectile.rs:43549-43554`);
/// this helper mirrors those two writes and has no production caller yet
/// (the 404 row's penetrate −1 keeps the head alive until the hit).
pub fn flairon_hit_latch(p: &mut Projectile) {
    p.ai[0] = 1.0;
    p.net_update = true;
}

/// `HandleMovement`'s blocked-move group (`Projectile.cs:19531-19592`),
/// the 69 half: 404 matches none of the 106/23/383/301 type arms, so the
/// generic else runs `Collision.HitTiles(position, velocity, width,
/// height)` (`:19568` — the effect-only `KillTile(fail: true)` dust loop)
/// and, matching none of the 33/106/866 trio, latches `ai[0] = 1`
/// (`:19583`) — the velocity flip is the 3/109-only arm (`:19584-19588`),
/// NOT 69's — then netUpdate (`:19590`) + `PlaySound(0, (int)x, (int)y)`
/// (`:19591`, the int overload: style 0). `position` at `:19568` is the
/// resolved (post-collision) position, `p.pos + p.vel` pre-integrate. The
/// head does NOT die on the tile; it recalls.
#[allow(clippy::too_many_arguments)]
pub fn flairon_tile_hit(
    p: &mut Projectile,
    world: &tr_core::World,
    rng: &mut dyn DropRng,
    gen_rng: &mut tr_core::UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:19568` — `Collision.HitTiles(position, velocity, width, height)`:
    // C# `HitTiles` adds velocity once (`Collision.cs:3078`), so pass the
    // resolved `position` (p.pos) and let the scan apply the velocity.
    // A05 C0416: passing `p.pos + p.vel` here double-offset the swept box.
    crate::projectile_ai_boulder::hit_tiles_dust(
        world,
        p.pos,
        p.vel,
        p.w as i32,
        p.h as i32,
        rng,
        gen_rng,
        dust,
        dust_ctx,
    );
    // `:19583-19591` — the latch, netUpdate and int-overload sound 0.
    p.ai[0] = 1.0;
    p.net_update = true;
    p.wants_sound = Some((0, 0, p.pos.x, p.pos.y, 0.0, 1.0));
}

/// `HandleMovement`'s type-405 blocked-move arm (`Projectile.cs:18333-18351`,
/// W4-d7 F5): `localAI[0]++`; the FIRST bounce (`localAI[0] < 2`) reflects
/// each changed axis from `lastVelocity` (full speed, no damping); the
/// SECOND (`localAI[0] >= 2`) `Kill()`s (the type arm precedes the later
/// `aiStyle` gates). The wiring caller invokes it when the move was
/// blocked, with the pre-collision velocity. Returns true when the bubble
/// died (the second bounce).
pub fn bubble_bounce(p: &mut Projectile, last_vel: Vec2) -> bool {
    p.local_ai[0] += 1.0;
    if p.local_ai[0] < 2.0 {
        if p.vel.x != last_vel.x {
            p.vel.x = 0.0 - last_vel.x;
        }
        if p.vel.y != last_vel.y {
            p.vel.y = 0.0 - last_vel.y;
        }
        false
    } else {
        // `:18349` — `Kill()` (the pool's kill convention).
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        true
    }
}

/// `Kill()`'s type-405 arm (`Projectile.cs:74201-74225`, W4-d7 F5): sound
/// Item54 (`:74203`) + 20× `Dust.NewDust(..., 20, 20, 212)` (`:74208`).
/// Each iteration's `NewDust` spends the 6 default-block `Main.rand` draws
/// (`Dust.cs:177-197`: position X/Y `Next(16)`, velocity X/Y
/// `Next(-20,21)`, frame.Y `Next(3)`, scale `Next(-20,21)`; type 212 is
/// not in the `Dust.cs:221` special-family list and `ChildSafety.Disabled`
/// is true, so no extra draw) BEFORE the ONE `NextDouble` hue draw
/// (`:74220`) — 20×(6+1) = 140 draws on screen. The `num297 < 30` branch
/// (`:74212`) is ALWAYS taken (the loop runs 0..20), so the `Next(45,91)`
/// else arm (`:74218`) is DEAD — zero draws there. The dust bodies + hue
/// ride `projectile_death_dust`'s `chlorophyte_ring` (`:74201-74225`, the
/// live 405 death lane); this helper is the draw-census reference only.
pub fn bubble_kill_draws(rng: &mut dyn DropRng) {
    for _ in 0..20 {
        new_dust_draws(rng, 20, 20);
        let _ = rng.next_double(); // `:74220` — the hslToRgb hue
    }
}

/// `Dust.NewDust`'s six default-block draws (`Dust.cs:177-182`, `:197`):
/// the two box `Next(w-4)`/`Next(h-4)` (dimensions clamped to 5,
/// `:162-169`), the velocity `Next(-20, 21)` pair, the frame `Next(3)`,
/// then the scale `Next(-20, 21)`. The body/cull/pressure-band gates stay
/// with the dust layer (the `projectile_ai_style81.rs:87-96` shape).
fn new_dust_draws(rng: &mut dyn DropRng, width: i32, height: i32) {
    let w = width.max(5);
    let h = height.max(5);
    let _ = rng.next_max(w - 4); // `:177` position.X
    let _ = rng.next_max(h - 4); // `:178` position.Y
    let _ = rng.next_range(-20, 21); // `:179` velocity.X
    let _ = rng.next_range(-20, 21); // `:180` velocity.Y
    let _ = rng.next_max(3); // `:182` frame.Y
    let _ = rng.next_range(-20, 21); // `:197` scale
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::UnifiedRandom;

    fn head(pos: Vec2, vel: Vec2) -> Projectile {
        Projectile {
            active: true,
            kind: FLAIRON_HEAD,
            owner: 0,
            pos,
            vel,
            w: FLAIRON_HEAD_DEFAULTS.0,
            h: FLAIRON_HEAD_DEFAULTS.1,
            penetrate: FLAIRON_HEAD_DEFAULTS.2,
            max_penetrate: FLAIRON_HEAD_DEFAULTS.2,
            alpha: FLAIRON_HEAD_DEFAULTS.3,
            time_left: 3600,
            tile_collide: true,
            friendly: true,
            melee: true,
            damage: 66,
            knock_back: 4.5,
            ..Default::default()
        }
    }

    fn owner_at(cx: f32, cy: f32) -> FlaironOwner {
        FlaironOwner { center: Vec2::new(cx, cy), dead: false }
    }

    /// `:30673-30679` — the rotation faces the owner BEFORE the dead
    /// check; a dead owner kills and returns no writes, no draws.
    #[test]
    fn w4_d7_s69_the_dead_owner_kills_after_the_rotation() {
        let mut rng = UnifiedRandom::new(69);
        let mut control = UnifiedRandom::new(69);
        // Head centre (113, 113); owner (113, 613): v = (0, 500).
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::new(14.0, 0.0));
        let mut o = owner_at(113.0, 613.0);
        o.dead = true;
        let tick = flairon_step(&mut p, &o, 0, &mut rng);
        assert!(!p.active);
        assert!((p.rot - (std::f32::consts::FRAC_PI_2 - 1.57)).abs() < 1e-5);
        assert!(tick.writes.is_none() && tick.spawn.is_none());
        // `:30675-30679` — the dead-owner exit draws nothing. Compare a non-degenerate
        // draw: `Next(0, 1)` is 0 for every state, so it could never detect a
        // stray draw (a07-091).
        assert_eq!(
            rng.next_double().to_bits(),
            control.next_double().to_bits(),
            "zero draws"
        );
    }

    /// `:30680-30694` — the writes + the facing pair, incl. the X == 0
    /// quirk (direction −1, spriteDirection +1).
    #[test]
    fn w4_d7_s69_the_player_writes_and_the_zero_x_quirk() {
        let mut rng = UnifiedRandom::new(1);
        // Owner directly BELOW: v = (0, 500), X == 0.
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::ZERO);
        let tick = flairon_step(&mut p, &owner_at(113.0, 613.0), 0, &mut rng);
        let w = tick.writes.expect("the live owner writes");
        assert_eq!(w.facing, -1);
        assert_eq!(w.dummy_item_time, 10);
        // itemRotation = (−v * −1).ToRotation() = (0, 500) → +π/2.
        assert!((w.item_rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert_eq!(p.direction, -1);
        assert_eq!(p.sprite_direction, 1, "!(0 > 0) → +1");
        // Owner to the LEFT: v.X < 0 → direction +1, spriteDirection +1.
        let mut q = head(Vec2::new(100.0, 100.0), Vec2::ZERO);
        let t2 = flairon_step(&mut q, &owner_at(13.0, 113.0), 0, &mut rng);
        assert_eq!(t2.writes.unwrap().facing, 1);
        assert_eq!(q.direction, 1);
        assert_eq!(q.sprite_direction, 1);
        // Owner to the RIGHT: v.X > 0 → direction −1, spriteDirection −1.
        let mut r = head(Vec2::new(100.0, 100.0), Vec2::ZERO);
        let t3 = flairon_step(&mut r, &owner_at(213.0, 113.0), 0, &mut rng);
        assert_eq!(t3.writes.unwrap().facing, -1);
        assert_eq!(r.sprite_direction, -1);
    }

    /// `:30695-30723` — the 400-px latch arms the recall the SAME tick:
    /// state 1, speed 20 toward the owner, tileCollide cleared.
    #[test]
    fn w4_d7_s69_the_400px_latch_arms_the_recall() {
        let mut rng = UnifiedRandom::new(2);
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::new(14.0, 0.0));
        // v = (0, 500): > 400 latches, <= 600 keeps state 1.
        flairon_step(&mut p, &owner_at(113.0, 613.0), 0, &mut rng);
        assert_eq!(p.ai[0], 1.0);
        assert!(!p.tile_collide);
        assert!((p.vel.x).abs() < 1e-5 && (p.vel.y - 20.0).abs() < 1e-5);
        // A near owner (<= 400) keeps the outbound state 0.
        let mut q = head(Vec2::new(100.0, 100.0), Vec2::new(14.0, 0.0));
        flairon_step(&mut q, &owner_at(113.0, 413.0), 0, &mut rng);
        assert_eq!(q.ai[0], 0.0);
        assert!(q.tile_collide);
        assert_eq!(q.vel, Vec2::new(14.0, 0.0), "the outbound velocity holds");
    }

    /// `:30699-30723` — the ladder: > 1500 kills; > 600 escalates to
    /// state 2 / speed 40; the arrival (|v| < speed) kills.
    #[test]
    fn w4_d7_s69_the_recall_ladder() {
        let mut rng = UnifiedRandom::new(3);
        // 1600 px away, already armed → the cut kill (writes still ran).
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::ZERO);
        p.ai[0] = 1.0;
        let tick = flairon_step(&mut p, &owner_at(113.0, 1713.0), 0, &mut rng);
        assert!(!p.active);
        assert!(tick.writes.is_some(), "the writes precede the ladder");
        // 700 px away → state 2, speed 40.
        let mut q = head(Vec2::new(100.0, 100.0), Vec2::ZERO);
        q.ai[0] = 1.0;
        flairon_step(&mut q, &owner_at(113.0, 813.0), 0, &mut rng);
        assert_eq!(q.ai[0], 2.0);
        assert!((q.vel.y - 40.0).abs() < 1e-4);
        // 10 px away, armed → the arrival kill (10 < 20).
        let mut r = head(Vec2::new(100.0, 100.0), Vec2::ZERO);
        r.ai[0] = 1.0;
        flairon_step(&mut r, &owner_at(113.0, 123.0), 0, &mut rng);
        assert!(!r.active);
    }

    /// `:30724-30728` — the age counter ticks every path that survives;
    /// alpha pins 0 from the 6th tick.
    #[test]
    fn w4_d7_s69_the_age_counter_and_alpha() {
        let mut rng = UnifiedRandom::new(4);
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::ZERO);
        // A near owner keeps state 0 (no recall, no spawn before tick 4).
        for i in 1..=6 {
            flairon_step(&mut p, &owner_at(113.0, 213.0), 0, &mut rng);
            assert_eq!(p.ai[1], i as f32);
            if i <= 5 {
                assert_eq!(p.alpha, 255);
            } else {
                assert_eq!(p.alpha, 0);
            }
        }
    }

    /// `:30729-30736` — tick 4 spawns ONE bubble: Next(45,65) speed then
    /// ONE NextDouble jitter, the −v direction, the slot's damage/KB, the
    /// centre spawn point; the oracle replay pins the draw order.
    #[test]
    fn w4_d7_s69_the_bubble_spawn_draw_order() {
        let mut rng = UnifiedRandom::new(69);
        let mut oracle = UnifiedRandom::new(69);
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::ZERO);
        p.ai[1] = 3.0; // the next tick is the 4th
        // v = (0, 100): state 0 (<= 400), so only the spawn path draws.
        let tick = flairon_step(&mut p, &owner_at(113.0, 213.0), 0, &mut rng);
        let s = tick.spawn.expect("the 4th tick spawns");
        let speed = oracle.next_range(45, 65) as f32 * 0.1;
        let jitter = (oracle.next_double() - 0.5) * 1.5707963705062866;
        let want = crate::bow_launch::rotated_by(Vec2::new(0.0, -1.0) * speed, jitter);
        assert!((s.vx - want.x).abs() < 1e-5 && (s.vy - want.y).abs() < 1e-5);
        assert_eq!((s.x, s.y), (113.0, 113.0));
        assert_eq!(s.damage, 66);
        assert!((s.knock_back - 4.5).abs() < 1e-6);
        // `:30733-30734` — exactly two draws. Non-degenerate compare (a07-091):
        // `Next(0, 1)` is always 0 whatever the stream state.
        assert_eq!(
            rng.next_double().to_bits(),
            oracle.next_double().to_bits(),
            "exactly two draws"
        );
        // Ticks 1-3 and 5-7 spawn nothing.
        let mut q = head(Vec2::new(100.0, 100.0), Vec2::ZERO);
        for i in 1..=7 {
            let t = flairon_step(&mut q, &owner_at(113.0, 213.0), 0, &mut rng);
            assert_eq!(t.spawn.is_some(), i == 4, "tick {i}");
        }
    }

    /// `:30729` — a foreign-owned head never spawns and never draws.
    #[test]
    fn w4_d7_s69_the_spawn_is_local_owner_only() {
        let mut rng = UnifiedRandom::new(5);
        let mut control = UnifiedRandom::new(5);
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::ZERO);
        p.owner = 1;
        p.ai[1] = 3.0;
        let tick = flairon_step(&mut p, &owner_at(113.0, 213.0), 0, &mut rng);
        assert!(tick.spawn.is_none());
        // `:30729` — the foreign-owner gate draws nothing; non-degenerate
        // compare (a07-091).
        assert_eq!(
            rng.next_double().to_bits(),
            control.next_double().to_bits(),
            "zero draws"
        );
    }

    /// `:14158-14162` / `:14707-14711` — the hit latch arms the recall.
    #[test]
    fn w4_d7_s69_the_hit_latch() {
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::new(14.0, 0.0));
        flairon_hit_latch(&mut p);
        assert_eq!(p.ai[0], 1.0);
        assert!(p.net_update);
        assert!(p.active, "penetrate −1 — the hit does not kill");
    }

    /// `:19531-19592` — the tile block latches the recall with NO velocity
    /// flip (the 3/109-only arm) and queues the int-overload sound 0; the
    /// `:19568` `Collision.HitTiles` dust loop (`KillTile(fail: true,
    /// effectOnly: true)`) runs BEFORE the `:19583` latch.
    #[test]
    fn w4_d7_s69_the_tile_hit_latches_without_a_flip() {
        use std::cell::Cell;
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        struct Recorder {
            ranges: Vec<(i32, i32)>,
            floats: Cell<usize>,
        }
        impl DropRng for Recorder {
            fn next_range(&mut self, lo: i32, hi: i32) -> i32 {
                self.ranges.push((lo, hi));
                lo
            }
            fn next_float(&mut self) -> f32 {
                self.floats.set(self.floats.get() + 1);
                0.0
            }
        }
        let ctx = tr_core::particles::SpawnCtx::default();
        // Air: the latch fires and `HitTiles` finds no cell → zero draws.
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::new(14.0, 3.0));
        let world = tr_core::World::new("t".into(), 64, 64);
        let mut dust = tr_core::particles::DustPool::new();
        let mut gen_rng = UnifiedRandom::new(0);
        let mut air = Recorder { ranges: Vec::new(), floats: Cell::new(0) };
        flairon_tile_hit(&mut p, &world, &mut air, &mut gen_rng, &mut dust, &ctx);
        assert!(air.ranges.is_empty() && air.floats.get() == 0, "air draws nothing");
        assert_eq!(p.ai[0], 1.0);
        assert!(p.net_update);
        assert_eq!(p.vel, Vec2::new(14.0, 3.0), "69 keeps its velocity");
        assert_eq!(p.wants_sound, Some((0, 0, 100.0, 100.0, 0.0, 1.0)));
        assert!(p.active, "the head recalls, it does not die on the tile");
        // A solid grass tile (8, 7) = px 128..144 × 112..128 overlaps the
        // HitTiles target box ((100,100)+(14,3) + 26×26): the effect-only
        // `KillTile(fail: true)` genRand type-pick draws run on the same
        // stream before the latch.
        let mut w = tr_core::World::new("t".into(), 64, 64);
        let idx = w.index(8, 7);
        w.tiles[idx] = Tile { kind: 2, ..Default::default() };
        w.tiles[idx].flags |= FLAG_ACTIVE;
        let mut q = head(Vec2::new(100.0, 100.0), Vec2::new(14.0, 3.0));
        let mut solid = Recorder { ranges: Vec::new(), floats: Cell::new(0) };
        let mut dust2 = tr_core::particles::DustPool::new();
        flairon_tile_hit(&mut q, &w, &mut solid, &mut gen_rng, &mut dust2, &ctx);
        assert!(
            solid.ranges.len() + solid.floats.get() > 0,
            "the Collision.HitTiles dust draws run on the blocked arm"
        );
        assert_eq!(q.ai[0], 1.0);
        assert_eq!(q.vel, Vec2::new(14.0, 3.0));
    }

    /// W4-d7 F5 — `:18333-18351`: the first bounce reflects each changed axis
    /// at full speed; the second kills. An unchanged axis keeps its value.
    #[test]
    fn w4_d7_f5_the_bubble_bounce_ladder() {
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::new(0.0, 4.0));
        p.kind = 405;
        // First block: X changed (6→0), Y unchanged (4→4).
        let died = bubble_bounce(&mut p, Vec2::new(6.0, 4.0));
        assert!(!died);
        assert_eq!(p.local_ai[0], 1.0);
        assert!((p.vel.x - (-6.0)).abs() < 1e-6, "X reflects full speed");
        assert_eq!(p.vel.y, 4.0, "Y unchanged — no reflect");
        assert!(p.active);
        // Second block: both axes changed → Kill.
        p.vel = Vec2::new(0.0, 0.0);
        let died = bubble_bounce(&mut p, Vec2::new(-6.0, 4.0));
        assert!(died);
        assert_eq!(p.local_ai[0], 2.0);
        assert!(!p.active, "the second bounce kills");
        assert_eq!(p.time_left, 0);
    }

    /// W4-d7 F5 — `:74201-74225`: the Kill census draws 20× (the 6
    /// `Dust.NewDust` default-block internals + the `:74220` NextDouble hue)
    /// = 140 draws (the num297<30 branch always taken, the Next(45,91) dead).
    #[test]
    fn w4_d7_f5_the_bubble_kill_draws_twenty_hues() {
        let mut rng = UnifiedRandom::new(405);
        let mut oracle = UnifiedRandom::new(405);
        bubble_kill_draws(&mut rng);
        for _ in 0..20 {
            // `:74208` — Dust.NewDust's six default-block draws
            // (`Dust.cs:177-197`); type 212 has no family redraw.
            let _ = oracle.next_max(20 - 4);
            let _ = oracle.next_max(20 - 4);
            let _ = oracle.next_range(-20, 21);
            let _ = oracle.next_range(-20, 21);
            let _ = oracle.next_max(3);
            let _ = oracle.next_range(-20, 21);
            // `:74220` — the hslToRgb hue.
            let _ = oracle.next_double();
        }
        // `:74208`/`:74220` — exactly 140 draws; non-degenerate compare
        // (a07-091): `Next(0, 1)` is 0 for every state and could never fail.
        assert_eq!(
            rng.next_double().to_bits(),
            oracle.next_double().to_bits(),
            "exactly 140 draws"
        );
    }

    /// c1976/c1977 — `Projectile.cs:30674`/`:30693`/`:30717`: `ToRotation` is
    /// `(float)Math.Atan2(y, x)` (`Utils.cs:1721-1724`) and `Vector2.Normalize`
    /// is the f32 sum / double sqrt / f32 reciprocal-multiply sequence.
    #[test]
    fn c1976_c1977_to_rotation_and_normalize_use_the_double_sqrt_sequence() {
        let mut rng = UnifiedRandom::new(7);
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::ZERO);
        p.ai[0] = 1.0;
        // Centre (113, 113); owner (413, 713) → v = (300, 600), |v| ≈ 670.8.
        let tick = flairon_step(&mut p, &owner_at(413.0, 713.0), 0, &mut rng);
        let want_rot = (600.0f64).atan2(300.0f64) as f32 - 1.57;
        assert_eq!(p.rot.to_bits(), want_rot.to_bits(), "rotation = ToRotation − 1.57");
        let w = tick.writes.expect("the live owner writes");
        // v.X > 0 → direction −1 → iv = v * −1 * −1 = (300, 600).
        let want_item = (600.0f64).atan2(300.0f64) as f32;
        assert_eq!(w.item_rotation.to_bits(), want_item.to_bits(), "itemRotation");
        let inv = 1.0 / ((300.0f32 * 300.0 + 600.0f32 * 600.0) as f64).sqrt() as f32;
        let want_vel = Vec2::new(300.0f32 * inv, 600.0f32 * inv) * 40.0f32;
        assert_eq!(
            (p.vel.x.to_bits(), p.vel.y.to_bits()),
            (want_vel.x.to_bits(), want_vel.y.to_bits()),
            "Vector2.Normalize × 40"
        );
        assert!((p.vel.length() - 40.0).abs() < 1e-4);
    }

    /// A05 C0416 — `Projectile.cs:19568` + `Collision.cs:3076-3078`: the
    /// blocked Flairon head passes the RESOLVED `position` to `HitTiles`,
    /// which adds velocity itself once. With `pos = (100,100)` and
    /// `vel = (0,-20)` the correct target box is (100,80)..(126,106):
    /// the solid tile (7,6) = px 112..128 × 96..112 overlaps it, while the
    /// old double offset `(pos + vel) + vel` = (100,60)..(126,86) missed it.
    #[test]
    fn a5_c0416_flairon_hit_tiles_uses_resolved_position() {
        use std::cell::Cell;
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        struct Counter {
            draws: Cell<usize>,
        }
        impl DropRng for Counter {
            fn next_range(&mut self, _lo: i32, _hi: i32) -> i32 {
                self.draws.set(self.draws.get() + 1);
                0
            }
            fn next_float(&mut self) -> f32 {
                self.draws.set(self.draws.get() + 1);
                0.0
            }
        }
        let ctx = tr_core::particles::SpawnCtx::default();
        let mut w = tr_core::World::new("t".into(), 64, 64);
        let idx = w.index(7, 6);
        w.tiles[idx] = Tile { kind: 2, ..Default::default() };
        w.tiles[idx].flags |= FLAG_ACTIVE;
        let mut p = head(Vec2::new(100.0, 100.0), Vec2::new(0.0, -20.0));
        let mut rng = Counter { draws: Cell::new(0) };
        let mut gen_rng = UnifiedRandom::new(0);
        let mut dust = tr_core::particles::DustPool::new();
        flairon_tile_hit(&mut p, &w, &mut rng, &mut gen_rng, &mut dust, &ctx);
        assert!(
            rng.draws.get() > 0,
            "tile (7,6) overlaps pos + vel (not pos + 2*vel): HitTiles dust draws run"
        );
        assert_eq!(p.ai[0], 1.0);
        assert_eq!(p.wants_sound, Some((0, 0, 100.0, 100.0, 0.0, 1.0)));
    }
}
