//! W4-d2 — the aiStyle-11 light pets: the Shadow Orb (18) and the three
//! fairies (72/86/87). `AI()`'s `else if (this.aiStyle == 11)`
//! (`Projectile.cs:24589-24719`), the style's whole body.
//!
//! Census verdicts (the C# the port now matches):
//!
//! * **The fairy head** (`flag5 = type == 72 || 86 || 87`, `:24591-24601`):
//!   the sprite flips AGAINST the X velocity (`> 0 → -1`, `< 0 → 1`),
//!   `rotation = velocity.X * 0.1f` (a SET, not an add), the 4-tick frame
//!   cycle (`frameCounter >= 4 → frame++`, `frame >= 4 → 0`) and the
//!   1-in-6 dust (`Next(6) == 0`, types 56/73/74, alpha 200, scale 0.8).
//!   The orb's else arm spins `rotation += 0.02f` (`:24632`).
//! * **The keep-alive pin** (`:24634-24658`): the AFFIRMATIVE flag read —
//!   `blueFairy`/`redFairy`/`greenFairy`/`lightOrb` true pins
//!   `timeLeft = 2` (the `AI_026` keep-alive's exact shape,
//!   `projectile_ai026_a::keep_alive`): the buff pass re-grants the flag
//!   every tick, so the pin holds the pet alive; the tick the buff lapses
//!   the flag stays false and the 2-tick life runs out. The port reads
//!   `Player.pet_flags[kind]` — the accessory pass's flag seam
//!   (`buff_effects_accessory.rs:247`, `Player.cs:11286-11297` /
//!   `:11008`).
//! * **The follow block** (`:24659-24718`): owner dead → `Kill()`; else
//!   the owner-center seek — speed 3 (fairies 6), the 800-px teleport,
//!   the 70-px rest band (fairies 50; the orb's controlUp/controlDown
//!   shifts the target ±40 Y / −6 X and narrows the band to 4), and the
//!   fairy-only `velocity.Length() > num89` cap to the band overshoot
//!   (`SafeNormalize(Zero) * num89`, `:24705-24708`). Inside the band the
//!   velocity zeroes (`:24712`'s chained assign).
//! * **The movement**: the rows keep `tileCollide = false`
//!   (`:1008-1022`/`:1552-1565`/`:1705-1718`/`:1719-1732`), so `HandleMovement`'s collision
//!   half never runs and `UpdatePosition` integrates `position +=
//!   velocity` (`:20454`/`:20466` — aiStyle 11 is not on the skip list `:20456`).
//!   `AutomaticallyChangesDirection` (`:17292`) does NOT exclude 11: the
//!   direction follows `velocity.X`'s sign after the move (`:17026-
//!   17036`), ported at the arm's tail (the same-sub-step order).
//!
//! RNG by construction:
//! - The fairy head consumes exactly ONE `Next(6)` per tick (`:24613`,
//!   1.4.6.2 numbering). On a hit the C# calls `Dust.NewDust(base.position,
//!   width, height, num80, 0f, 0f, 200, default, 0.8f)` (`:24624`;
//!   num80 = 56 / 73 (PINK_FAIRY 86) / 74 (GREEN_FAIRY 87), `:24615-24623`)
//!   and `velocity *= 0.3f` (`:24626`). `Dust.NewDust` returns 6000 BEFORE
//!   any `Main.rand` draw when the menu/paused/loading/invalid-type guards
//!   fire (`Dust.cs:78-101`) or when the `(pos, 10, 10)` box misses the
//!   screen+cull rectangle (`:102-108`); only on acceptance do the six
//!   default-block draws run — the two box `Next(max(w,5)-4)`/`Next(max(h,5)-4)`
//!   (`:177-178`), the velocity `Next(-20, 21)` pair (`:179-180`), the frame
//!   `Next(3)` (`:182`) and the scale `Next(-20, 21)` (`:197`). The live
//!   pool/ctx path is [`light_pet_step_dust`] (`DustPool::new_dust` ports the
//!   gates and the body verbatim); the legacy [`light_pet_step`] has no
//!   world/ctx and keeps the empty-pool six-draw mirror (`new_dust_draws`,
//!   the `projectile_ai_geyser` helper).
//! - The orb arm draws NOTHING.
//!
//! CODE-ONLY MODE (W4-d2): the witness tests at the bottom are WRITTEN
//! NOT RUN (no compiler invoked on this branch); verified by re-reading
//! the cited C# blocks and hand arithmetic.
//!
//! Deliberate skips (ANALYSIS "The aiStyle-11 light pets"): the dust
//! visuals, `netUpdate`, the wet movement half (`ignoreWater = true` on
//! every row — the C# wet flags never set), the owner's `cLight` shader
//! read (draw state).

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::particles::{DustPool, SpawnCtx};
use tr_core::World;

use crate::player::Player;
use crate::projectile::{safe_normalize, Projectile, BLUE_FAIRY, GREEN_FAIRY, PINK_FAIRY, SHADOW_ORB};

/// The aiStyle-11 kinds (`Projectile.cs:1008-1022`/`:1552-1565`/
/// `:1705-1718`/`:1719-1732` — the style's whole SetDefaults census).
pub(crate) const LIGHT_PET_KINDS: [u16; 4] = [SHADOW_ORB, BLUE_FAIRY, PINK_FAIRY, GREEN_FAIRY];

/// `Dust.NewDust`'s six default-block draws (`Dust.cs:177-182`, `:197`):
/// the two box `Next(w-4)`/`Next(h-4)` (dimensions clamped to 5,
/// `:160-169`), the velocity `Next(-20, 21)` pair, the frame `Next(3)`,
/// then the scale `Next(-20, 21)`. The call at `:24624` runs these on
/// EVERY hit regardless of pool pressure (the occupancy bands `:121-155`
/// only add draws), so the draws must ride the pass's stream. The dust
/// body itself is a skipped visual; the ChildSafety re-type (`:201-220`)
/// stays with the dust layer (`ChildSafety.Disabled == true`).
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

/// One aiStyle-11 tick: the AI body (`Projectile.cs:24589-24719`) plus the free-move integration and the direction flip.
/// `player` is the owner snapshot (`Main.player[this.owner]` — the C# reads it
/// unconditionally); `None` kills the orphan (the `ai_drill` guard).
#[allow(dead_code)] // test-only legacy mirror: the live arm calls `light_pet_step_dust`
pub(crate) fn light_pet_step(p: &mut Projectile, player: Option<&Player>, rng: &mut dyn DropRng) {
    light_pet_step_inner(p, player, None, rng, None);
}

/// The owner state `AI_011` reads (`Main.player[owner]`): the live `Player`
/// for the local owner, the synced peer snapshot for a foreign one
/// (Audit 4 c16107).
pub(crate) struct LightPetOwner {
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
    pub dead: bool,
    /// `Player.petFlags[kind]` (`:24415-24439`); a synced foreign pet keeps
    /// its owner buff (`true`).
    pub pet_flag: bool,
    pub control_up: bool,
    pub control_down: bool,
}

/// The live-dust form of the aiStyle-11 tick: the 1-in-6 fairy puff is
/// emitted through `Dust.NewDust` on the pass's pool/ctx (`Projectile.cs:
/// 24624`). `DustPool::new_dust` ports the menu/paused/loading/invalid-type
/// guards and the screen+cull early-out (`Dust.cs:78-108`), which return 6000
/// with ZERO draws; the six default-block internals and the `velocity *=
/// 0.3f` post-arm (`:24626`) only run on an accepted spawn. The live
/// dispatch is `projectile.rs`'s aiStyle-11 arm (the
/// `glowstick_step_with_spot` landing-target pattern).
pub(crate) fn light_pet_step_dust(
    p: &mut Projectile,
    player: Option<&Player>,
    rng: &mut dyn DropRng,
    world: &World,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
) {
    light_pet_step_inner(p, player, None, rng, Some((world, dust, ctx)));
}

/// Live-dispatch form with the foreign owner's synced snapshot
/// (`Main.player[owner]` when `owner != Main.myPlayer`, Audit 4 c16107).
pub(crate) fn light_pet_step_dust_owned(
    p: &mut Projectile,
    player: Option<&Player>,
    remote_owner: Option<LightPetOwner>,
    rng: &mut dyn DropRng,
    world: &World,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
) {
    light_pet_step_inner(p, player, remote_owner, rng, Some((world, dust, ctx)));
}

fn light_pet_step_inner(
    p: &mut Projectile,
    player: Option<&Player>,
    remote_owner: Option<LightPetOwner>,
    rng: &mut dyn DropRng,
    dust_seam: Option<(&World, &mut DustPool, &SpawnCtx)>,
) {
    let kind = p.kind;
    let owner = match (player, remote_owner) {
        (Some(pl), _) => LightPetOwner {
            x: pl.x,
            y: pl.y,
            width: pl.width as i32,
            height: pl.height as i32,
            dead: pl.dead,
            pet_flag: pl.pet_flags[usize::from(kind)],
            control_up: pl.control_up,
            control_down: pl.control_down,
        },
        (None, Some(remote)) => remote,
        (None, None) => {
            // No owner resolved — the C# cannot read `Main.player[owner]`;
            // the port's orphan guard (the ai026_a dead-owner precedent).
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            return;
        }
    };
    // `:24591` — `flag5 = type == 72 || type == 86 || type == 87`.
    let fairy = matches!(p.kind, BLUE_FAIRY | PINK_FAIRY | GREEN_FAIRY);
    if fairy {
        // `:24594-24601` — the sprite flips AGAINST the velocity sign.
        if p.vel.x > 0.0 {
            p.sprite_direction = -1;
        } else if p.vel.x < 0.0 {
            p.sprite_direction = 1;
        }
        // `:24602` — `rotation = velocity.X * 0.1f` (a set).
        p.rot = p.vel.x * 0.1;
        // `:24603-24612` — the 4-tick frame cycle.
        p.frame_counter += 1;
        if p.frame_counter >= 4 {
            p.frame += 1;
            p.frame_counter = 0;
        }
        if p.frame >= 4 {
            p.frame = 0;
        }
        // `:24613-24627` — the 1-in-6 dust gate. The explicit Next(6)
        // rides the pass's stream; a hit then runs
        // `Dust.NewDust(base.position, width, height, num80, 0f, 0f, 200,
        // default, 0.8f)` (`:24624`) and `velocity *= 0.3f` (`:24626`).
        // num80 = 56 (BLUE_FAIRY 72) / 73 (PINK_FAIRY 86) / 74
        // (GREEN_FAIRY 87) (`:24615-24623`). The live pool path emits the
        // typed dust (with the `Dust.cs:78-108` guards/cull ahead of the
        // six default-block draws); the legacy no-world path mirrors the
        // six empty-pool draws. The shader write (`:24627`) stays a skip.
        if rng.next_range(0, 6) == 0 {
            let dust_type = match p.kind {
                PINK_FAIRY => 73,
                GREEN_FAIRY => 74,
                _ => 56,
            };
            match dust_seam {
                Some((world, dust, ctx)) => {
                    let mut proj_rng = crate::projectile_dust3::ProjDustRng3(rng);
                    let idx = dust.new_dust(
                        &mut proj_rng,
                        ctx,
                        world,
                        p.pos,
                        p.w as i32,
                        p.h as i32,
                        dust_type,
                        0.0,
                        0.0,
                        200,
                        tr_core::particles::Color::default(),
                        0.8,
                    );
                    dust.slot_mut(idx).velocity *= 0.3;
                }
                None => new_dust_draws(rng, p.w as i32, p.h as i32),
            }
        }
    } else {
        // `:24413` — the orb's spin.
        p.rot += 0.02;
    }
    // `:24415-24439` — the keep-alive pin (the AFFIRMATIVE flag read —
    // the buff pass re-grants `pet_flags[kind]` every tick; a lapsed
    // buff leaves it false and the 2-tick life runs out).
    if owner.pet_flag {
        p.time_left = 2;
    }
    // `:24440-24499` — the follow block / the dead-owner kill.
    if owner.dead {
        // `:24498` — `this.Kill()`. `Update` does not stop at the kill: it
        // still runs the free-move `UpdatePosition` step (`:17015` →
        // `:20445`) and the `AutomaticallyChangesDirection` write
        // (`:17016-17026`) before its `if (!this.active) return;`
        // (`:17027`). This branch is the arm's tail, so it owns the last
        // `position += velocity` (tileCollide=false, dry); the direction
        // write is the shared post-AI pass.
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        p.pos += p.vel;
        return;
    }
    // `:24442-24446` — num83 = 3f (fairies 6f).
    let speed = if fairy { 6.0 } else { 3.0 };
    // `:24447` — vector11 = the projectile centre (float halves).
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    // `:24448-24449` — the owner centre: `(float)(width / 2)` is the
    // C# INTEGER division of the int box (20/2 = 10, 42/2 = 21).
    let mut dx = owner.x + (owner.width / 2) as f32 - center.x;
    let mut dy = owner.y + (owner.height / 2) as f32 - center.y;
    // `:24450-24451` — num86 = 800 (the teleport), num87 = 70 (the band).
    let teleport_range = 800.0;
    let mut band = 70.0;
    if p.kind == SHADOW_ORB {
        // `:24452-24466` — the orb's controlUp/controlDown target shift.
        if owner.control_up {
            dy = owner.y - 40.0 - center.y;
            dx -= 6.0;
            band = 4.0;
        } else if owner.control_down {
            dy = owner.y + owner.height as f32 + 40.0 - center.y;
            dx -= 6.0;
            band = 4.0;
        }
    }
    if fairy {
        // `:24467-24470` — the fairies' wide band.
        band = 50.0;
    }
    // `:24471-24472` — num88 = sqrt(dx² + dy²) (the C# computes it twice
    // into the same local; one sqrt is the identical value).
    let mut dist = (dx * dx + dy * dy).sqrt();
    if dist > teleport_range {
        // `:24473-24477` — the teleport onto the owner centre, the box
        // halves INTEGER-divided (`(float)(base.width / 2)`).
        p.pos.x = owner.x + (owner.width / 2) as f32 - (p.w as i32 / 2) as f32;
        p.pos.y = owner.y + (owner.height / 2) as f32 - (p.h as i32 / 2) as f32;
    } else if dist > band {
        // `:24478-24490` — the normalized seek at num83, the fairy-only
        // overshoot cap to num89 = dist − band.
        let overshoot = dist - band;
        dist = speed / dist;
        dx *= dist;
        dy *= dist;
        p.vel.x = dx;
        p.vel.y = dy;
        if fairy && p.vel.length() > overshoot {
            p.vel = safe_normalize(p.vel) * overshoot;
        }
    } else {
        // `:24491-24494` — inside the band both axes zero.
        p.vel.x = 0.0;
        p.vel.y = 0.0;
    }
    // `UpdatePosition` (`:20445`): the free move — the rows keep
    // `tileCollide = false`, `ignoreWater = true` (the wet branch folds
    // dry, module doc).
    p.pos += p.vel;
    // `AutomaticallyChangesDirection` (`:17283` — 11 not excluded) +
    // `:17016-17026`: the direction follows the X sign AFTER the move.
    p.direction = if p.vel.x < 0.0 { -1 } else { 1 };
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value is hand-derived from the cited C# lines; the RNG
// order is asserted against a UnifiedRandom mirror (the rabid-roll
// mirror pattern, buff_effects_misc.rs).
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::{proj_data, proj_frames};
    use tr_core::{UnifiedRandom, World};

    /// A scripted stream: every draw lands in `draws` in order.
    struct Recorder {
        draws: Vec<(i32, i32)>,
        next: i32,
    }
    impl DropRng for Recorder {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            self.next
        }
        fn next_float(&mut self) -> f32 {
            panic!("the light pets draw no floats");
        }
    }

    fn pet(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("the light-pet row");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(320.0, 320.0);
        p.w = d.w;
        p.h = d.h;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.tile_collide = d.tile_collide;
        p.alpha = d.alpha;
        p.scale = d.scale;
        p
    }

    fn owner() -> Player {
        let w = World::new("t".into(), 512, 256);
        let mut pl = Player::spawn(&w);
        pl.x = 320.0;
        pl.y = 320.0;
        pl
    }

    #[test]
    fn the_light_pet_rows_match_set_defaults() {
        // The style census: every rowed aiStyle-11 kind is a light pet.
        assert_eq!(LIGHT_PET_KINDS.len(), 4);
        for k in LIGHT_PET_KINDS {
            assert_eq!(proj_data(k).unwrap().ai_style, 11);
        }
        // `Projectile.cs:1008-1022` — the orb: 32x32 pre-scale, 25x25 post-scale
        // (`:10727-10728`), style 11, pen −1,
        // life ×5, no tile collide, alpha 150, scale 0.8, light 0.9.
        let d = proj_data(SHADOW_ORB).unwrap();
        assert_eq!((d.w, d.h), (25.0, 25.0));
        assert_eq!(d.ai_style, 11);
        assert_eq!(d.penetrate, -1);
        assert_eq!(d.time_left, 18000);
        assert!(!d.tile_collide);
        assert_eq!(d.alpha, 150);
        assert_eq!(d.scale, 0.8);
        assert_eq!(d.light, 0.9);
        assert!(d.net_important && d.ignore_water);
        // `:1552-1565`/`:1705-1732` — the fairies: 18x18 pre-scale with the
        // 0.8 scale → 14x14 post-scale (`:10727-10728`), NO alpha line.
        for k in [BLUE_FAIRY, PINK_FAIRY, GREEN_FAIRY] {
            let d = proj_data(k).unwrap();
            assert_eq!((d.w, d.h), (14.0, 14.0));
            assert_eq!(d.ai_style, 11);
            assert_eq!(d.penetrate, -1);
            assert_eq!(d.time_left, 18000);
            assert!(!d.tile_collide);
            assert_eq!(d.alpha, 0, "the fairies keep the stock alpha (:779)");
            assert_eq!(d.scale, 0.8);
            assert_eq!(d.light, 0.9);
            assert!(d.net_important && d.ignore_water);
            assert_eq!(proj_frames(k), 4, "Main.cs:8578-8580");
        }
        assert_eq!(proj_frames(SHADOW_ORB), 1, "no projFrames[18] override");
    }

    #[test]
    fn the_fairy_frame_cycle_wraps_at_four() {
        // `:24385-24394` — frame advances every 4 ticks, wraps 4 → 0.
        let mut p = pet(BLUE_FAIRY);
        let pl = owner();
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        for tick in 1..=16 {
            light_pet_step(&mut p, Some(&pl), &mut rng);
            let expect_frame = (tick / 4) % 4;
            assert_eq!(p.frame, expect_frame, "tick {tick}");
            assert_eq!(p.frame_counter, tick % 4);
        }
    }

    #[test]
    fn the_fairy_head_flips_the_sprite_and_sets_the_rotation() {
        // `:24376-24384` — vel.x > 0 → sprite −1; rotation = vx·0.1.
        let mut p = pet(PINK_FAIRY);
        p.vel = Vec2::new(5.0, 0.0);
        let pl = owner();
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        light_pet_step(&mut p, Some(&pl), &mut rng);
        assert_eq!(p.sprite_direction, -1);
        // The follow block rewrites the velocity, but the rotation was
        // set from the PRE-follow velocity (the C# order).
        assert!((p.rot - 0.5).abs() < 1e-6, "rotation = 5·0.1, got {}", p.rot);
        p.vel = Vec2::new(-5.0, 0.0);
        light_pet_step(&mut p, Some(&pl), &mut rng);
        assert_eq!(p.sprite_direction, 1);
    }

    #[test]
    fn the_orb_spins_and_draws_nothing() {
        // `:24413` — rotation += 0.02; the orb arm has NO rand gate.
        let mut p = pet(SHADOW_ORB);
        let pl = owner();
        let mut rng = Recorder { draws: Vec::new(), next: 0 };
        for _ in 0..10 {
            light_pet_step(&mut p, Some(&pl), &mut rng);
        }
        assert!((p.rot - 0.2).abs() < 1e-5, "10 × 0.02, got {}", p.rot);
        assert!(rng.draws.is_empty(), "the orb draws nothing");
    }

    #[test]
    fn the_fairy_dust_gate_drives_the_live_pool_on_the_pass_stream() {
        // `:24613` — ONE `Next(6)` gate per fairy tick; on a hit the live
        // `light_pet_step_dust` runs `Dust.NewDust` (`:24624`): the six
        // default-block internals (`Dust.cs:177-182`, `:197`) run ONLY after
        // the guards/cull (`Dust.cs:78-108`) accept the spawn, and on an
        // empty on-screen pool every hit is accepted. Seed 1234 is hand-pinned:
        // 60 ticks hit on the 0-based ticks 17, 36, 47, 49, 55, 56 (6 hits)
        // and spend 60 gates + 6 × 6 internals = 96 draws.
        let w = World::new("t".into(), 512, 256);
        let ctx = crate::projectile_dust3::test_dust_ctx(&w);
        let pl = owner();
        let mut p = pet(GREEN_FAIRY);
        p.pos = Vec2::new(320.0, 320.0);
        let mut pool = tr_core::particles::DustPool::new();
        let mut rng = UnifiedRandom::new(1234);
        let active = |pool: &tr_core::particles::DustPool| {
            (0..6000).filter(|&i| pool.slot(i).active).count()
        };
        let mut hits = 0;
        let mut first_spawn_pos = Vec2::ZERO;
        for _tick in 0..60 {
            let before = active(&pool);
            let pre_pos = p.pos;
            light_pet_step_dust(&mut p, Some(&pl), &mut rng, &w, &mut pool, &ctx);
            let after = active(&pool);
            assert!(
                after == before || after == before + 1,
                "at most one puff per tick"
            );
            if after > before {
                if hits == 0 {
                    first_spawn_pos = pre_pos;
                }
                hits += 1;
            }
        }
        assert_eq!(hits, 6, "seed 1234 hits on ticks 17, 36, 47, 49, 55, 56");
        assert_eq!(active(&pool), 6, "one dust puff per accepted hit");
        // Draw count: the arm consumed exactly 96 samples (one gate per tick
        // + six internals per accepted spawn). A clone advanced 96 samples
        // must land on the identical stream state.
        let mut mirror = UnifiedRandom::new(1234);
        for _ in 0..96 {
            let _ = mirror.next_range(0, 6);
        }
        assert_eq!(rng, mirror, "60 gates + 6 × 6 internals = 96 draws");
        // First accepted hit (tick 17): box draws 0/1, velocity 11/4, frame 1,
        // scale draw −15 (all hand-pinned from seed 1234).
        let d = pool.slot(0);
        assert!(d.active, "the first accepted puff occupies slot 0");
        assert_eq!(d.dust_type, 74, "GREEN_FAIRY → num80 74 (`:24615-24623`)");
        assert!(
            (d.position - (first_spawn_pos + Vec2::new(4.0, 5.0))).length() < 1e-3,
            "`:24624` base.position + Next(10)=(0,1) + 4 (fairy box 14) -> (4,5), got {:?}",
            d.position
        );
        assert_eq!(d.frame_y, 10, "`:182` 10 * Next(3) with Next(3)=1");
        assert!((d.velocity.x - 0.33).abs() < 1e-6, "11 · 0.1 · 0.3, got {}", d.velocity.x);
        assert!((d.velocity.y - 0.12).abs() < 1e-6, "4 · 0.1 · 0.3, got {}", d.velocity.y);
        assert!((d.scale - 0.68).abs() < 1e-6, "(1 + −15·0.01) · 0.8, got {}", d.scale);
    }

    /// A scripted stream returning exact values in call order (the
    /// `projectile_ai_light_items::tests::SpotRng` shape) so the dust
    /// position/velocity/scale arithmetic can be hand-checked.
    struct Scripted {
        draws: Vec<(i32, i32)>,
        values: Vec<i32>,
        at: usize,
    }
    impl DropRng for Scripted {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            let v = self.values[self.at];
            self.at += 1;
            v
        }
        fn next_float(&mut self) -> f32 {
            panic!("the fairy puff draws no floats");
        }
    }

    #[test]
    fn the_fairy_puff_emits_the_csharp_dust_type_and_scales_velocity() {
        // `Projectile.cs:24615-24626` — `int num80 = 56; if (type == 86)
        // num80 = 73; else if (type == 87) num80 = 74; int num81 =
        // Dust.NewDust(base.position, width, height, num80, 0f, 0f, 200,
        // default, 0.8f); Dust dust2 = Main.dust[num81]; dust2.velocity *=
        // 0.3f;`.
        let w = World::new("t".into(), 512, 256);
        let ctx = crate::projectile_dust3::test_dust_ctx(&w);
        let pl = owner();
        for (kind, want_type) in [(BLUE_FAIRY, 56), (PINK_FAIRY, 73), (GREEN_FAIRY, 74)] {
            let mut p = pet(kind);
            p.pos = Vec2::new(240.0, 240.0);
            let mut pool = tr_core::particles::DustPool::new();
            // gate 0 (hit), then the six NewDust internals: pos.X 5, pos.Y 7,
            // vel.X 10, vel.Y -5, frame 2, scale-draw 5 (14 - 4 = 10 box).
            let mut rng = Scripted {
                draws: Vec::new(),
                values: vec![0, 5, 7, 10, -5, 2, 5],
                at: 0,
            };
            light_pet_step_dust(&mut p, Some(&pl), &mut rng, &w, &mut pool, &ctx);
            assert_eq!(
                rng.draws,
                vec![
                    (0, 6),    // `:24613` gate
                    (0, 10),   // `Dust.cs:177` position.X (14 - 4; runtime width = (int)(18*0.8))
                    (0, 10),   // `:178` position.Y
                    (-20, 21), // `:179` velocity.X
                    (-20, 21), // `:180` velocity.Y
                    (0, 3),    // `:182` frame.Y
                    (-20, 21), // `:197` scale
                ],
                "kind {kind}: gate + six NewDust internals"
            );
            let d = pool.slot(0);
            assert!(d.active, "kind {kind}: the dust spawned");
            assert_eq!(d.dust_type, want_type, "kind {kind}: `:24615-24623`");
            assert_eq!(d.alpha, 200, "`:24624` alpha");
            assert_eq!(
                d.position,
                Vec2::new(240.0 + 5.0 + 4.0, 240.0 + 7.0 + 4.0),
                "`:24624` base.position + Next(w-4) + 4"
            );
            assert_eq!(d.frame_y, 20, "`:182` 10 * Next(3)");
            // velocity = Next(-20,21) * 0.1 → (1.0, -0.5); then the `:24626`
            // `velocity *= 0.3f` → (0.3, -0.15).
            assert!((d.velocity.x - 0.3).abs() < 1e-6, "kind {kind} vx {}", d.velocity.x);
            assert!((d.velocity.y - (-0.15)).abs() < 1e-6, "kind {kind} vy {}", d.velocity.y);
            // scale = (1 + Next(-20,21) * 0.01) * 0.8 = 1.05 * 0.8 = 0.84.
            assert!((d.scale - 0.84).abs() < 1e-6, "kind {kind} scale {}", d.scale);
        }
    }

    #[test]
    fn the_fairy_puff_culls_offscreen_and_paused_hits_with_zero_draws() {
        // `Dust.cs:78-108` — `NewDust` returns 6000 BEFORE the first
        // `Main.rand` draw on gameMenu/gamePaused/isGeneratingOrLoadingWorld,
        // an invalid type, or when the `(Position, 10, 10)` box misses the
        // screen rect expanded by `(int)(400f * (1f - dCount))`. The `:24613`
        // Next(6) gate has already drawn; the six internals do not.
        let w = World::new("t".into(), 512, 256);
        let pl = owner();
        // Off-screen: the screen rect sits 10 000 px away.
        let off = tr_core::particles::SpawnCtx {
            screen_position: Vec2::new(10_000.0, 10_000.0),
            screen_size: Vec2::new(1280.0, 720.0),
            ..crate::projectile_dust3::test_dust_ctx(&w)
        };
        let mut p = pet(GREEN_FAIRY);
        p.pos = Vec2::new(320.0, 320.0);
        let mut pool = tr_core::particles::DustPool::new();
        let mut rec = Recorder { draws: Vec::new(), next: 0 };
        light_pet_step_dust(&mut p, Some(&pl), &mut rec, &w, &mut pool, &off);
        assert_eq!(rec.draws, vec![(0, 6)], "culled: gate only, zero internals");
        assert!(!pool.slot(0).active, "no dust spawned off-screen");
        // game_paused: the same zero-draw return even on-screen.
        let paused = tr_core::particles::SpawnCtx {
            game_paused: true,
            ..crate::projectile_dust3::test_dust_ctx(&w)
        };
        let mut rec2 = Recorder { draws: Vec::new(), next: 0 };
        let mut pool2 = tr_core::particles::DustPool::new();
        light_pet_step_dust(&mut p, Some(&pl), &mut rec2, &w, &mut pool2, &paused);
        assert_eq!(rec2.draws, vec![(0, 6)], "paused: gate only");
        assert!(!pool2.slot(0).active, "no dust spawned while paused");
    }

    #[test]
    fn the_affirmative_flag_pins_the_life_and_the_dead_owner_kills() {
        // `:24417-24419` — blueFairy TRUE pins timeLeft = 2 (the
        // AI_026 keep-alive shape); `:24498` — dead → Kill().
        let mut p = pet(BLUE_FAIRY);
        let mut pl = owner();
        pl.pet_flags[usize::from(BLUE_FAIRY)] = true;
        p.time_left = 900;
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        light_pet_step(&mut p, Some(&pl), &mut rng);
        assert_eq!(p.time_left, 2, "the flag pins the 2-tick life");
        assert!(p.active);
        pl.pet_flags[usize::from(BLUE_FAIRY)] = false;
        p.time_left = 900;
        light_pet_step(&mut p, Some(&pl), &mut rng);
        assert_eq!(p.time_left, 900, "no flag → no pin (the buff-lapsed death)");
        pl.dead = true;
        light_pet_step(&mut p, Some(&pl), &mut rng);
        assert!(!p.active && p.time_left == 0);
        assert_eq!(p.kill_time_left, 900, "Kill()'s num capture (:71798)");
    }

    #[test]
    fn the_orb_flag_reads_the_light_orb_seam() {
        // `:24436-24439` — type 18 && lightOrb → the same pin.
        let mut p = pet(SHADOW_ORB);
        let mut pl = owner();
        pl.pet_flags[usize::from(SHADOW_ORB)] = true;
        p.time_left = 500;
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        light_pet_step(&mut p, Some(&pl), &mut rng);
        assert_eq!(p.time_left, 2);
    }

    #[test]
    fn the_far_pet_teleports_onto_the_owner() {
        // `:24473-24477` — dist > 800 → position = owner centre − box/2.
        let mut p = pet(BLUE_FAIRY);
        let pl = owner(); // centre (330, 341)
        p.pos = Vec2::new(330.0 + 900.0, 341.0); // 900 px right
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        light_pet_step(&mut p, Some(&pl), &mut rng);
        // The teleport lands at (330−7, 341−7) = (323, 334) — runtime box
        // 14×14 (`width = (int)(18*0.8)`, `:10727-10728`), half 7; the velocity
        // is UNTOUCHED by the teleport arm (the C# writes position only),
        // so the integration adds the stock zero.
        assert_eq!(p.pos, Vec2::new(323.0, 334.0));
        assert_eq!(p.vel, Vec2::ZERO);
    }

    #[test]
    fn the_mid_range_seek_normalizes_to_the_family_speed() {
        // `:24478-24485` — 70 < dist ≤ 800 → velocity = delta·(speed/dist).
        let mut p = pet(BLUE_FAIRY);
        let pl = owner(); // centre (330, 341)
        // Centre at (430, 341): pos (423,334) + box/2 (7,7) → dist 100
        // (> band 50, < 800).
        p.pos = Vec2::new(423.0, 334.0);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        light_pet_step(&mut p, Some(&pl), &mut rng);
        // delta = (−100, 0), speed 6 → vel (−6, 0); overshoot 50 > 6 so
        // the cap does not fire. Integration: pos.x 423 − 6 = 417.
        assert_eq!(p.vel, Vec2::new(-6.0, 0.0));
        assert_eq!(p.pos, Vec2::new(417.0, 334.0));
        assert_eq!(p.direction, -1, "the X sign flips the direction");
        // The orb seeks at 3 with the 70-px band. Orb box 25×25 → half 12.5.
        let mut q = pet(SHADOW_ORB);
        q.pos = Vec2::new(417.5, 328.5); // centre (430, 341), dist 100
        light_pet_step(&mut q, Some(&pl), &mut rng);
        assert_eq!(q.vel, Vec2::new(-3.0, 0.0));
    }

    #[test]
    fn the_fairy_overshoot_caps_at_the_band_remainder() {
        // `:24486-24489` — fairy && |vel| > dist − 50 → normalize·(dist−50).
        let mut p = pet(PINK_FAIRY);
        let pl = owner();
        // Centre 51 px right of the owner (box 14 + half 7): dist 51,
        // band 50 → cap 1 (< 6).
        p.pos = Vec2::new(374.0, 334.0);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        light_pet_step(&mut p, Some(&pl), &mut rng);
        assert!((p.vel.x + 1.0).abs() < 1e-4, "capped to -1, got {}", p.vel.x);
        assert!(p.vel.y.abs() < 1e-6);
    }

    #[test]
    fn the_rest_band_zeroes_the_velocity() {
        // `:24491-24494` — dist ≤ band → both axes zero.
        let mut p = pet(GREEN_FAIRY);
        let pl = owner();
        p.pos = Vec2::new(351.0, 332.0); // centre (360, 341), dist 30 ≤ 50
        p.vel = Vec2::new(4.0, 4.0);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        light_pet_step(&mut p, Some(&pl), &mut rng);
        assert_eq!(p.vel, Vec2::ZERO);
        assert_eq!(p.pos, Vec2::new(351.0, 332.0), "no move at rest");
    }

    #[test]
    fn the_orb_control_shifts_the_target_and_narrows_the_band() {
        // `:24452-24466` — controlUp: target = (ownerCentre.X − 6,
        // owner.Y − 40), band 4. A spot 50 px below the SHIFTED target is
        // out of the 4-px band (the seek fires) while sitting inside the
        // unshifted 70-px band (rest without the control).
        let mut p = pet(SHADOW_ORB);
        let mut pl = owner();
        pl.control_up = true;
        // Centre (324, 330): pos (311.5, 317.5) + box/2 (12.5, 12.5) (orb
        // 25×25) → shifted target (324, 280) → dist 50 > 4.
        p.pos = Vec2::new(311.5, 317.5);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        light_pet_step(&mut p, Some(&pl), &mut rng);
        assert_eq!(p.vel, Vec2::new(0.0, -3.0), "the shifted target seeks up");
        // Without the control the same centre is ~12.5 px from the owner
        // centre — inside the 70-px band, so the velocity zeroes.
        pl.control_up = false;
        p.pos = Vec2::new(311.5, 317.5);
        p.vel = Vec2::new(2.0, 0.0);
        light_pet_step(&mut p, Some(&pl), &mut rng);
        assert_eq!(p.vel, Vec2::ZERO, "the unshifted band rests the orb");
    }

    #[test]
    fn the_orphan_guard_kills_the_unowned_pet() {
        let mut p = pet(BLUE_FAIRY);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        light_pet_step(&mut p, None, &mut rng);
        assert!(!p.active && p.time_left == 0);
        assert!(rng.draws.is_empty(), "the guard draws nothing");
    }
}
