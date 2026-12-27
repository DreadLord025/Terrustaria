//! W4-f20 slice D — `AI_001`'s per-type arms for the SEVEN rowed aiStyle-1
//! kinds the S1-D-5 slices A/B/C never covered (`Projectile.cs:54933-58761`,
//! the aiStyle-1 inline region). The census (`docs/research/167`, finding
//! F6) found these kinds rowed by S1-P-i13/i14/i17 AFTER the slices were
//! declared complete; each fell through to the generic `ai_arrow` despite
//! carrying per-type C# state. Kind set ([`SLICE_D_KINDS`]):
//! 323 Stake, 357 PulseBolt, 485 Hellwing, 661 OnyxBlackBolt,
//! 710 DD2BetsyArrow, 719 QueenBeeStinger, 819 BloodArrow.
//!
//! C# structure preserved (the per-kind hooks above the flight, the
//! `flag3` counter switch `:56908-57004`, the gravity else-if chain
//! `:57716-58545`, the rotation tail chain `:58547-58717`, the `flag8`
//! clamp `:58718-58734`):
//! - 323/485/661/710 are on the `flag3 = false` skip list (`:56946`,
//!   `:56969`, `:56984`, `:56989`) — their flight counter rests at 0.
//!   323/661 still reach the generic `ai[0] >= 15f` gravity arm
//!   (`:58533-58544`), which is unreachable with the resting counter —
//!   a stake or a black bolt flies exactly straight, as in vanilla.
//! - 357/719/819 count (`flag3` true). 719/819 reach the generic 15-tick
//!   gravity; **357 does NOT** — the gravity else-if chain is HEADED by
//!   the 357 fade block (`if (this.type == 357)` `:57716`, census F7), so
//!   the Pulse Bolt matches the first arm (fade only) and never falls.
//! - 485's counter rests, but its rotation-tail arm (`:58673-58701`)
//!   blends the velocity toward the (ai[0], ai[1]) launch vector the
//!   Hellwing Bow seeds (`Player.cs:48080-48086`) — the homing bat.
//! - 710 takes its OWN gravity arm (`:58514-58532`, inside the `:58485`
//!   `type != 442/634/635/675` guard): the counter rests (`flag3` false)
//!   but the arm's `ai[0] >= 0f` gate passes at 0, so it increments ONCE
//!   per tick here; from 20 the +0.2 fall / ×0.98 drag / 12 cap fire.
//!
//! RNG: every `Main.rand` draw in these kinds' C# blocks rides the
//! `UpdateProjectiles` stage stream (`Main.cs:18055-18057`). The dust
//! sites spawn on the LIVE `DustPool` through the verbatim `NewDust`
//! (`Dust.cs:77-256`: guards → off-screen cull → slot scan + pressure
//! bands → six default rolls → type tweak), in C# order: the 357 trail `:57718-57731`
//! (10 × NewDust once `alpha < 170`), the 661 rings `:56689-56718`
//! (3 when `alpha <= 0`, 16 at the fade crossing), the 710
//! `Next(4)`/`Next(2)` dust `:56338-56362`, the 719 `Next(2)` trail plus
//! the one-shot 20+10 dust burst `:56446-56465`, the 819 one-shot 8-dust
//! burst, the per-tick 5-dust trail and the `Next(2)`/`NextFloat` red dust
//! `:57356-57383`, and the 485 trail `:58677`. 323 draws nothing
//! (`:55082-55089`). The 719/819 `localAI[0]` one-shot latches gate only
//! these skipped cues + replayed draws, so their state rides alone.
//! The 710's nested wet `Kill()` (`:56358-56361`) is UNREACHABLE: the row
//! sets `ignoreWater` (`:7573`), so the Update head's wet block
//! (`:16800`) never sets `base.wet` — documented skip, not a behaviour.
//!
//! Movement is the port's documented kill-on-tile stand-in
//! (`HandleMovement`'s default arm `:19869-19873`), replicated verbatim
//! from `ai_style1_flight`'s tail as slices A/B/C do. The clamp is the
//! C#'s `flag8` tail EXACTLY (`:58718-58734`): only the +16 bound — the
//! −16 bound is `flag4`'s (kind 1006 only) and no slice-D kind sets it.
//!
//! CODE-ONLY MODE (W4-f20): the witness tests at the bottom are WRITTEN
//! NOT RUN (no compiler invoked on this branch); every expected value was
//! verified by re-reading the cited C# blocks and hand arithmetic.

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::World;

use crate::npc::Npc;
use crate::projectile::{
    Projectile, BETSY_ARROW, BLOOD_ARROW, HELLWING, ONYX_BLACK_BOLT, PULSE_BOLT, QUEEN_BEE_STINGER,
    STAKE,
};

/// The slice-D kind set — kind-disjoint from `projectile_ai001_a/b/c`,
/// the riders, the frostmoon/moonlord/darts/special-arrow/special-bullet
/// gates, the javelin and the Book of Skulls (the seam chains D after C).
pub(crate) const SLICE_D_KINDS: [u16; 7] = [
    STAKE,             // 323
    PULSE_BOLT,        // 357
    HELLWING,          // 485
    ONYX_BLACK_BOLT,   // 661
    BETSY_ARROW,       // 710
    QUEEN_BEE_STINGER, // 719
    BLOOD_ARROW,       // 819
];

/// Whether this module owns the kind's aiStyle-1 arm.
pub(crate) fn covers(kind: u16) -> bool {
    SLICE_D_KINDS.contains(&kind)
}

/// The per-kind gravity arm of the `:57716-58545` else-if chain.
enum Gravity {
    /// No arm fires: 323/485/661 rest their counter (`flag3 = false`), so
    /// the generic `ai[0] >= 15f` tail (`:58533`) is unreachable; 357
    /// matches the chain's FIRST arm (the fade head, `:57716` — census
    /// F7) and takes no gravity at all.
    None,
    /// `:58533-58544` — the generic arrow tail: at `ai[0] >= 15f` pin 15
    /// and `velocity.Y += 0.1f` (`flag4` false — no slice-D kind is 1006).
    /// 719/819 count into it.
    Generic,
    /// `:58514-58532` — the 710 arm: `ai[0] >= 0f` → `ai[0]++`; from 20
    /// `velocity.Y += 0.2f`, then `velocity.Y > 0f` → `velocity.X *=
    /// 0.98f`, then the 12 cap. The counter rests at the `flag3` switch
    /// but THIS arm increments it (the C#'s second write).
    Betsy,
}

/// `AI_001`'s slice-D body for one slot, in the C#'s own block order.
/// W4-f20 F7: `npcs`/`immune` feed the Harpy-charm tail (`:58735-58759`)
/// in `finish` — the 485/710/819 arrows ARE charm-eligible (the producer's
/// `arrow` gate), the rest are not.
pub(crate) fn step(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    immune: &[i32],
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // `Projectile.cs:54944-54951` — the `AI_001` head (the PhoenixQuivered
    // `Next(3)` + dust-6 gate) runs ONCE per aiStyle-1 sub-step ahead of
    // this body in the pool dispatch (`projectile.rs` →
    // `projectile_harpy_charm::phoenix_quivered_head`, c19289).
    match p.kind {
        STAKE => {
            // `:55082-55089` — `alpha -= 50`, clamp 0 (the row seeds
            // alpha 255, `:4201`). No latch, no dust, no draw.
            fade_alpha(p, 50);
            // `flag3 = false` (`:56946`): the counter rests, the generic
            // gravity never fires — a straight stake.
            finish(p, world, false, Gravity::None, npcs, immune, rng, dust, dust_ctx);
        }
        PULSE_BOLT => {
            // `:57718-57731` — the `< 170` trail: ten `Dust.NewDust`
            // (dust 206) drawn BEFORE the fade on the live pool (1×1 box,
            // `:57724`), then the alpha/position/velocity/noGravity writes.
            if p.alpha < 170 {
                for num182 in 0..10 {
                    let x = p.pos.x - p.vel.x / 10.0 * num182 as f32;
                    let y = p.pos.y - p.vel.y / 10.0 * num182 as f32;
                    let idx = dust.new_dust(
                        &mut crate::projectile_trail_dust::DustDraw(rng),
                        dust_ctx,
                        world,
                        Vec2::new(x, y),
                        1,
                        1,
                        206,
                        0.0,
                        0.0,
                        0,
                        Color::default(),
                        1.0,
                    );
                    if let Some(d) = dust.slots_mut().get_mut(idx) {
                        d.alpha = p.alpha;
                        d.position.x = x;
                        d.position.y = y;
                        d.velocity *= 0.0;
                        d.no_gravity = true;
                    }
                }
            }
            // `:57732-57739` — the chain-head fade: `alpha > 0` →
            // `alpha -= 25`, then the `< 0` clamp. The row seeds 255
            // (`:4515`).
            if p.alpha > 0 {
                p.alpha -= 25;
            }
            if p.alpha < 0 {
                p.alpha = 0;
            }
            // 357 is NOT on the flag3 skip list — the counter counts, but
            // the fade head consumed the gravity chain (census F7): NO
            // gravity, the bolt flies straight until its 600-tick life.
            finish(p, world, true, Gravity::None, npcs, immune, rng, dust, dust_ctx);
        }
        HELLWING => {
            // No head hook: the only per-type block is the rotation tail
            // (`:58673-58701`), ported in `finish`'s Hellwing arm (its
            // `:58677` NewDust rides there).
            // `flag3 = false` (`:56969`): the counter rests.
            finish(p, world, false, Gravity::None, npcs, immune, rng, dust, dust_ctx);
        }
        ONYX_BLACK_BOLT => {
            // `:56687-56721` — the `alpha <= 0` dust-240 trio
            // (`:56689-56698`, live pool, 10×10 box); then `alpha > 0` →
            // `alpha -= 55` AND `scale = 1.3f`; the `< 0` clamp sets alpha 0
            // and fires the 16-dust-62 ring (`:56706-56718`, `Center` 0×0).
            // The row seeds alpha 255 (`:7156`; width/height 10, `:7152-7153`).
            if p.alpha <= 0 {
                for _ in 0..3 {
                    let idx = dust.new_dust(
                        &mut crate::projectile_trail_dust::DustDraw(rng),
                        dust_ctx,
                        world,
                        p.pos,
                        p.w as i32,
                        p.h as i32,
                        240,
                        0.0,
                        0.0,
                        0,
                        Color::default(),
                        1.0,
                    );
                    if let Some(d) = dust.slots_mut().get_mut(idx) {
                        d.no_gravity = true;
                        d.velocity *= 0.3;
                        d.no_light = true;
                    }
                }
            }
            if p.alpha > 0 {
                p.alpha -= 55;
                p.scale = 1.3;
                if p.alpha < 0 {
                    p.alpha = 0;
                    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
                    let num120 = 16.0f32;
                    for num121 in 0..16 {
                        let angle = num121 as f32 * (std::f32::consts::PI * 2.0 / num120);
                        let (sa, ca) = (angle.sin(), angle.cos());
                        // `-Vector2.UnitY.RotatedBy(angle) * new Vector2(1f, 4f)`
                        let sx = sa;
                        let sy = -4.0 * ca;
                        let theta = p.vel.y.atan2(p.vel.x);
                        let spinningpoint7 = Vec2::new(
                            sx * theta.cos() - sy * theta.sin(),
                            sx * theta.sin() + sy * theta.cos(),
                        );
                        let idx = dust.new_dust(
                            &mut crate::projectile_trail_dust::DustDraw(rng),
                            dust_ctx,
                            world,
                            center,
                            0,
                            0,
                            62,
                            0.0,
                            0.0,
                            0,
                            Color::default(),
                            1.0,
                        );
                        if let Some(d) = dust.slots_mut().get_mut(idx) {
                            d.scale = 1.5;
                            d.no_light = true;
                            d.no_gravity = true;
                            d.position = center + spinningpoint7;
                            d.velocity = d.velocity * 4.0 + p.vel * 0.3;
                        }
                    }
                }
            }
            // `flag3 = false` (`:56984`): the counter rests, straight.
            finish(p, world, false, Gravity::None, npcs, immune, rng, dust, dust_ctx);
        }
        BETSY_ARROW => {
            // `:56331-56363` — `alpha -= 25`, clamp 0 (the row seeds 255,
            // `:7577`); then the Next(4) dust block (`:56338-56362`):
            // `Next(4) == 0` → optional `Next(2)` dust 31, then the dust 6
            // copy, both on the live pool with `width`/`height` = 10
            // (`:56343`/`:56346`) and their C# post-writes. The nested wet
            // Kill (`:56358-56361`) is unreachable (ignoreWater, module
            // doc).
            fade_alpha(p, 25);
            if rng.next_max(4) == 0 {
                if rng.next_max(2) == 0 {
                    let idx = dust.new_dust(
                        &mut crate::projectile_trail_dust::DustDraw(rng),
                        dust_ctx,
                        world,
                        p.pos,
                        p.w as i32,
                        p.h as i32,
                        31,
                        0.0,
                        0.0,
                        100,
                        Color::default(),
                        1.6,
                    );
                    if let Some(d) = dust.slots_mut().get_mut(idx) {
                        d.no_gravity = true;
                    }
                }
                let idx = dust.new_dust(
                    &mut crate::projectile_trail_dust::DustDraw(rng),
                    dust_ctx,
                    world,
                    p.pos,
                    p.w as i32,
                    p.h as i32,
                    6,
                    0.0,
                    0.0,
                    100,
                    Color::default(),
                    1.2,
                );
                if let Some(d) = dust.slots_mut().get_mut(idx) {
                    d.no_gravity = true;
                    d.velocity *= 2.0;
                    d.velocity += p.vel;
                    if p.ai[1] == -1.0 {
                        d.fade_in = 1.5;
                    } else {
                        d.fade_in = 1.22;
                    }
                }
            }
            // `flag3 = false` (`:56989`): the flag3 counter rests; the
            // 710 gravity arm (`:58514`) does its own increment.
            finish(p, world, false, Gravity::Betsy, npcs, immune, rng, dust, dust_ctx);
        }
        QUEEN_BEE_STINGER => {
            // `:56444-56466` — the `Next(2)` trail draw (`:56446-56449`)
            // comes BEFORE the latch; the localAI[0] one-shot's 20+10
            // dust bursts (`:56450-56465`) spawn on the live pool. All three
            // `Dust.NewDustDirect` calls pass `position - velocity` and
            // `width`/`height` = 10 (`:56448`/`:56455`/`:56461`).
            if rng.next_max(2) == 0 {
                let pos = p.pos - p.vel;
                let idx = dust.new_dust_direct(
                    &mut crate::projectile_trail_dust::DustDraw(rng),
                    dust_ctx,
                    world,
                    pos,
                    p.w as i32,
                    p.h as i32,
                    147,
                    0.0,
                    0.0,
                    0,
                    Color::default(),
                    0.9,
                );
                if let Some(d) = dust.slots_mut().get_mut(idx) {
                    d.no_gravity = true;
                }
            }
            if p.local_ai[0] == 0.0 {
                p.local_ai[0] = 1.0;
                let pos = p.pos - p.vel;
                for _ in 0..20 {
                    let idx = dust.new_dust_direct(
                        &mut crate::projectile_trail_dust::DustDraw(rng),
                        dust_ctx,
                        world,
                        pos,
                        p.w as i32,
                        p.h as i32,
                        147,
                        0.0,
                        0.0,
                        0,
                        Color::default(),
                        1.3,
                    );
                    if let Some(d) = dust.slots_mut().get_mut(idx) {
                        d.no_gravity = true;
                        d.velocity += p.vel * 0.75;
                    }
                }
                for _ in 0..10 {
                    let idx = dust.new_dust_direct(
                        &mut crate::projectile_trail_dust::DustDraw(rng),
                        dust_ctx,
                        world,
                        pos,
                        p.w as i32,
                        p.h as i32,
                        147,
                        0.0,
                        0.0,
                        0,
                        Color::default(),
                        1.3,
                    );
                    if let Some(d) = dust.slots_mut().get_mut(idx) {
                        d.no_gravity = true;
                        d.velocity *= 2.0;
                    }
                }
            }
            // 719 is NOT on the flag3 skip list — it counts into the
            // generic 15-tick gravity.
            finish(p, world, true, Gravity::Generic, npcs, immune, rng, dust, dust_ctx);
        }
        BLOOD_ARROW => {
            // `:57351-57385` — the localAI[0] one-shot's 8-dust burst
            // (`:57356-57364`) on the live pool, each followed by its
            // `NextFloatDirection` roll. Then `alpha -= 20` clamp 0 (the
            // row seeds 255, `:8049`), then the 5-dust trail
            // (`:57370-57377`) and the `Next(2)` red dust
            // (`:57378-57383`: `NextFloat` for the colour, then the
            // NewDustPerfect 267 body, 0×0) + the light (`:57384`) SKIPPED.
            // `width`/`height` = 10 (`:57358`/`:57372`).
            if p.local_ai[0] == 0.0 {
                p.local_ai[0] = 1.0;
                for _ in 0..8 {
                    let idx = dust.new_dust(
                        &mut crate::projectile_trail_dust::DustDraw(rng),
                        dust_ctx,
                        world,
                        p.pos,
                        p.w as i32,
                        p.h as i32,
                        5,
                        p.vel.x,
                        p.vel.y,
                        100,
                        Color::default(),
                        1.0,
                    );
                    let dir = rng.next_float_direction();
                    if let Some(d) = dust.slots_mut().get_mut(idx) {
                        let ang = dir * std::f32::consts::PI;
                        d.velocity = Vec2::new(ang.cos(), ang.sin()) * 2.0
                            + p.vel.normalize_or_zero() * 2.0;
                        d.scale = 0.9;
                        d.fade_in = 1.3;
                        d.position =
                            Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
                    }
                }
            }
            fade_alpha(p, 20);
            let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            for num163 in 1..6 {
                let idx = dust.new_dust(
                    &mut crate::projectile_trail_dust::DustDraw(rng),
                    dust_ctx,
                    world,
                    p.pos,
                    p.w as i32,
                    p.h as i32,
                    5,
                    0.0,
                    0.0,
                    100,
                    Color::default(),
                    1.0,
                );
                if let Some(d) = dust.slots_mut().get_mut(idx) {
                    d.velocity = d.velocity * 0.5 + p.vel * 0.5;
                    d.velocity *= 0.25;
                    d.scale = 0.9;
                    d.position = center - p.vel * num163 as f32 / 5.0;
                }
            }
            if rng.next_max(2) == 0 {
                let col_scale = rng.next_float() * 0.3 + 0.1;
                let color = Color {
                    r: (255.0 * col_scale) as u8,
                    g: 0,
                    b: 0,
                    a: (255.0 * col_scale) as u8,
                };
                let idx = dust.new_dust_perfect(
                    &mut crate::projectile_trail_dust::DustDraw(rng),
                    dust_ctx,
                    world,
                    center - p.vel * 3.0,
                    267,
                    Some(p.vel * 0.5),
                    0,
                    color,
                    1.0,
                );
                if let Some(d) = dust.slots_mut().get_mut(idx) {
                    d.no_gravity = true;
                    d.scale = 0.7;
                }
            }
            // 819 is NOT on the flag3 skip list — it counts into the
            // generic 15-tick gravity (the S1-P-i17 deferral closed).
            finish(p, world, true, Gravity::Generic, npcs, immune, rng, dust, dust_ctx);
        }
        _ => unreachable!("the dispatch gates on SLICE_D_KINDS"),
    }
}

/// The C# `alpha -= n` with the `< 0 → 0` clamp (the int alpha cannot
/// underflow the port's i32, so the unconditional subtract is faithful).
fn fade_alpha(p: &mut Projectile, n: i32) {
    p.alpha -= n;
    if p.alpha < 0 {
        p.alpha = 0;
    }
}

/// The shared tail: the `flag3` counter (`:57001-57004`), the per-kind
/// gravity arm, the rotation tail (`:58547-58717`), the `flag8` clamp
/// (`:58718-58734` — the exact C# +16 bound, module doc), then the
/// movement stand-in. W4-f20 F7: the Harpy-charm tail (`:58735-58759`)
/// runs after the clamp, before the movement.
fn finish(
    p: &mut Projectile,
    world: &World,
    count_flight: bool,
    gravity: Gravity,
    npcs: &[Npc],
    immune: &[i32],
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // `Projectile.cs:57001-57004` — `if (flag3) ai[0]++`.
    if count_flight {
        p.ai[0] += 1.0;
    }
    match gravity {
        Gravity::None => {}
        // `Projectile.cs:58533-58544` — the generic arrow gravity.
        Gravity::Generic => {
            if p.ai[0] >= 15.0 {
                p.ai[0] = 15.0;
                p.vel.y += 0.1;
            }
        }
        // `Projectile.cs:58514-58532` — the 710 arm (the C#'s order: the
        // increment, the >= 20 fall, the > 0 drag, the 12 cap).
        Gravity::Betsy => {
            if p.ai[0] >= 0.0 {
                p.ai[0] += 1.0;
                if p.ai[0] >= 20.0 {
                    p.vel.y += 0.2;
                    if p.vel.y > 0.0 {
                        p.vel.x *= 0.98;
                    }
                    if p.vel.y > 12.0 {
                        p.vel.y = 12.0;
                    }
                }
            }
        }
    }
    // The rotation tail chain, in the C#'s order BEFORE the clamp.
    if p.kind == HELLWING {
        // `Projectile.cs:58673-58701` — the 485 arm. The velocity blend
        // toward the (ai[0], ai[1]) launch vector (`:58675-58676`):
        // `velocity = (velocity * 39f + vector45) / 40f`.
        let launch = Vec2::new(p.ai[0], p.ai[1]);
        p.vel = (p.vel * 39.0 + launch) / 40.0;
        // `:58677-58680` — one `Dust.NewDust(position, width, height, 6)`
        // after the blend (the 485 row is 24×24, `:5645-5646`), on the live
        // pool, then noGravity, velocity ×0.2 and the midpoint reposition.
        let idx = dust.new_dust(
            &mut crate::projectile_trail_dust::DustDraw(rng),
            dust_ctx,
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            6,
            0.0,
            0.0,
            0,
            Color::default(),
            1.0,
        );
        let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.no_gravity = true;
            d.velocity *= 0.2;
            d.position = (d.position + center) / 2.0;
        }
        // `:58681-58690` — the 2-tick frame machine, wrap at 5
        // (`Main.projFrames[485] = 5`, `Main.cs:8768`, data.rs).
        p.frame_counter += 1;
        if p.frame_counter >= 2 {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame >= 5 {
                p.frame = 0;
            }
        }
        // `:58691-58700` — the direction-split atan2 (the velocity-sign
        // stand-in for `spriteDirection`, slices A/B/C's convention).
        if p.vel.x < 0.0 {
            p.sprite_direction = -1;
            p.rot = (0.0 - p.vel.y).atan2(0.0 - p.vel.x);
        } else {
            p.sprite_direction = 1;
            p.rot = p.vel.y.atan2(p.vel.x);
        }
    } else {
        // `Projectile.cs:58715` — the default tail (the literal 1.57).
        p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
    }
    // `Projectile.cs:58718-58734` — `flag8` is true for every slice-D
    // kind (only 577 opts out); `flag4` is false, so just the +16 bound.
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    // `Projectile.cs:58735-58759` — the Harpy-charm tail (W4-f20 F7).
    crate::projectile_harpy_charm::charm_tail(p, world, npcs, immune);
    move_only(p, world);
}

/// The movement stand-in — a verbatim replication of `ai_style1_flight`'s
/// integration (the `HandleMovement` default arm `Projectile.cs:19869-
/// 19873`, slices A/B/C's `move_only`), plus the 357 PulseBolt ricochet arm
/// (A04-0025 / `Projectile.cs:18924-18939`).
fn move_only(p: &mut Projectile, world: &World) {
    if p.tile_collide {
        // A04-0081 / Projectile.cs:19941-19945 — the dry TileCollision probes
        // the GetCollisionParams box (323 Stake: 6x6), not the full w x h rect.
        let (cw, ch, ox, oy) = p.collision_params();
        let bx = p.pos.x + ox;
        let by = p.pos.y + oy;
        let nx = bx + p.vel.x;
        let ny = by + p.vel.y;
        let hit_x = crate::player::collides_rect(world, nx, by, cw, ch);
        let hit_y = crate::player::collides_rect(world, bx, ny, cw, ch);
        if hit_x || hit_y {
            let last_vel = p.vel;
            if p.kind == PULSE_BOLT && p.penetrate > 0 {
                // `HandleMovement` overwrites `velocity` with the collision-resolved
                // vector before the per-type chain (`:17865` `Collision.TileCollision`
                // — a blocked axis is zeroed; the slice-C/E `move_only` shape).
                p.vel = Vec2::new(
                    if hit_x { 0.0 } else { last_vel.x },
                    if hit_y { 0.0 } else { last_vel.y },
                );
                // A04-0025 / `Projectile.cs:18924-18939` — the 357 ricochet:
                // `damage = (int)((double)damage * 0.9)`, `penetrate--`, reflect
                // each blocked axis from `lastVelocity`; `UpdatePosition`
                // (`:20466`) then integrates the bounced step, bolt stays alive.
                p.damage = (p.damage as f64 * 0.9) as i32;
                p.penetrate -= 1;
                if p.vel.x != last_vel.x {
                    p.vel.x = -last_vel.x;
                }
                if p.vel.y != last_vel.y {
                    p.vel.y = -last_vel.y;
                }
                p.pos += p.vel;
            } else {
                // A04-0079 / `:19869-19873` + `:19878` → `:20460-20467` — the
                // blocked move takes the chain default `position += velocity;
                // Kill();` with the collision-clipped velocity (`:17865`
                // `TileCollision` + `:17904-17906` `SlopeCollision`) and the
                // trailing `UpdatePosition` adds that clipped velocity again
                // (mirror slice A/B; `if (!active) return;` at `:17037` is only
                // after HandleMovement).
                let tc = crate::collision::tile_collision(
                    world,
                    [bx, by],
                    [last_vel.x, last_vel.y],
                    cw,
                    ch,
                    true,
                    true,
                );
                let sc = crate::collision::slope_collision(
                    world,
                    [bx, by],
                    tc.vel,
                    cw,
                    ch,
                    true,
                );
                let clipped = Vec2::new(sc.vel[0], sc.vel[1]);
                p.pos += clipped;
                p.active = false;
                p.time_left = 0;
                p.pos += clipped;
            }
        } else {
            // S1-P-i57 / B484-6 — the `ai_style1_flight` swap rides here
            // too, as slices A/B/C do: `:20460-20467`'s `wet ? wetVelocity :
            // velocity` via `wet_velocity` (the `:17626-17669` wet drag).
            let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
            p.pos += wet_disp;
        }
    } else {
        p.pos += p.vel;
    }
}

// =====================================================================
// Witness tests — every expected value below is hand-derived from the
// cited C# lines; the draw counts are asserted by `w2_ai001d_...` with a
// counting `DropRng`, the state witnesses ride a scratch stream.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::{
        proj_data, FlailInputs, ProjectilePool, YoyoInputs, MUSKET_BALL, WOODEN_ARROW,
    };
    use tr_core::{World, TILE_PX};

    /// A tile-free world: the flight witnesses run in open air.
    fn world() -> World {
        World::new("t".into(), 512, 64)
    }

    /// The scratch dust pool frame ctx (the slice-E witness shape): the
    /// screen covers the whole test world, so `NewDust`'s cull passes.
    fn ctx(w: &World) -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(
                w.width as f32 * TILE_PX,
                w.height as f32 * TILE_PX,
            ),
            max_dust_to_draw: 6000,
        }
    }

    /// A slot carrying its `SetDefaults` row slice, spawned at (160, 160)
    /// with the given velocity. Field-by-field on `Default` — the struct
    /// has private bookkeeping fields (E0451 outside projectile.rs).
    fn proj(kind: u16, vx: f32, vy: f32) -> Projectile {
        let d = proj_data(kind).expect("the rowed kind");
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
        p.extra_updates = d.extra_updates;
        p
    }

    /// One slice-D AI tick on a scratch stream + scratch dust pool. The
    /// state witnesses do not read the draws; the stream-exact counts are
    /// asserted separately.
    fn tick(p: &mut Projectile, w: &World) {
        let mut rng = tr_core::tile_light::FastRandom::new(7);
        let mut dust = DustPool::new();
        let c = ctx(w);
        step(p, w, &[], &[], &mut rng, &mut dust, &c);
    }

    /// One `step` on a fresh scratch pool/ctx (the draw-count witnesses).
    fn step_scratch(p: &mut Projectile, w: &World, rng: &mut dyn DropRng) {
        let mut dust = DustPool::new();
        let c = ctx(w);
        step(p, w, &[], &[], rng, &mut dust, &c);
    }

    fn step_pool(pool: &mut ProjectilePool, w: &mut World) {
        let mut rng = tr_core::tile_light::FastRandom::new(7);
        let mut npcs = Vec::new();
        pool.update(
            w,
            &mut npcs,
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

    /// The gate is disjoint from A/B/C's kind lists, the riders, the
    /// Book of Skulls and the escape-clause kinds — `covers` is the
    /// seam's whole contract.
    #[test]
    fn w4_f20d_the_gate_is_disjoint_from_a_b_and_c() {
        for k in crate::projectile_ai001_a::SLICE_A_KINDS {
            assert!(!covers(k), "slice A owns {k}");
        }
        for k in crate::projectile_ai001_b::SLICE_B_KINDS {
            assert!(!covers(k), "slice B owns {k}");
        }
        for k in crate::projectile_ai001_c::SLICE_C_KINDS {
            assert!(!covers(k), "slice C owns {k}");
        }
        assert!(!covers(WOODEN_ARROW)); // the generic arrow
        assert!(!covers(2)); // the flame arrow
        assert!(!covers(MUSKET_BALL)); // slice A
        assert!(!covers(20)); // the riders stay on ai_style1_rider
        assert!(!covers(88));
        assert!(!covers(355));
        assert!(!covers(660));
        assert!(!covers(837)); // the book of skulls keeps its own arm
        assert!(!covers(507)); // the javelin keeps projectile_ai_thrown
        assert!(!covers(344)); // the North Pole flake keeps its arm
        assert!(!covers(469)); // the special arrows keep their gate
        assert!(!covers(242)); // the special bullets keep their gate
        assert!(!covers(687)); // the aiStyle-136 data deviation (f19 F5)
        for k in SLICE_D_KINDS {
            assert!(covers(k));
        }
    }

    /// 323 (`:55082-55089` fade 50, `:56946` flag3 = false): 30 ticks at
    /// (2, 0) → vel stays (2, 0), ai[0] = 0, alpha 255 − 50×6 → 0 (6
    /// ticks to clear), rot = atan2(0, 2) + 1.57 = 1.57 every tick.
    #[test]
    fn w4_f20d_the_stake_flies_straight_and_fades_at_fifty() {
        let w = world();
        let mut p = proj(STAKE, 2.0, 0.0);
        for _ in 0..30 {
            tick(&mut p, &w);
        }
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:56946`)");
        assert_eq!(p.alpha, 0, "255 - 50/tick clamps at 0 (`:55084`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — the counter rests");
        assert!((p.rot - 1.57).abs() < 1e-6);
        assert!((p.pos.x - (160.0 + 60.0)).abs() < 1e-4, "2 px/tick × 30");
    }

    /// 357 (`:57716-57740` fade 25, the chain head — census F7): 30 ticks
    /// at (2, 0) → ai[0] = 30 (counts, NO pin), vel.y = 0 (NO gravity —
    /// the fade head consumed the chain), alpha 255 − 25×11 → 0 (11
    /// ticks: 255→230→…→5→0 at the 11th), rot = 1.57.
    #[test]
    fn w4_f20d_the_pulse_bolt_counts_but_never_falls() {
        let w = world();
        let mut p = proj(PULSE_BOLT, 2.0, 0.0);
        for _ in 0..30 {
            tick(&mut p, &w);
        }
        assert_eq!(p.ai[0], 30.0, "357 is off the flag3 skip list, no pin");
        assert_eq!(p.vel.y, 0.0, "the fade head (`:57716`) takes no gravity");
        assert_eq!(p.alpha, 0, "255 - 25/tick clamps at 0 (`:57734`)");
        assert!((p.rot - 1.57).abs() < 1e-6);
        assert!((p.pos.x - (160.0 + 60.0)).abs() < 1e-4, "2 px/tick × 30");
    }

    /// 485 (`:58673-58701`, `:56969` flag3 = false): the (ai0, ai1) =
    /// (0, −4) launch vector blends the velocity at the weight 40. From
    /// (8, 0): tick 1 vel = (8×39/40, −4/40) = (7.8, −0.1); the frame
    /// advances every 2 ticks (30 ticks → 15 advances → frame 0 mod 5);
    /// spriteDirection = 1 (vx > 0), rot = atan2(vy, vx).
    #[test]
    fn w4_f20d_the_hellwing_blends_toward_the_launch_vector() {
        let w = world();
        let mut p = proj(HELLWING, 8.0, 0.0);
        p.ai[0] = 0.0;
        p.ai[1] = -4.0;
        tick(&mut p, &w);
        assert!((p.vel.x - 7.8).abs() < 1e-5, "8 × 39/40 (`:58676`)");
        assert!((p.vel.y - (-0.1)).abs() < 1e-6, "-4/40 (`:58676`)");
        assert_eq!(p.ai[0], 0.0, "flag3 = false — the blend reads, never writes ai");
        assert_eq!(p.sprite_direction, 1, "vx > 0 (`:58698`)");
        assert!((p.rot - p.vel.y.atan2(p.vel.x)).abs() < 1e-6, "(`:58699`)");
        for _ in 0..29 {
            tick(&mut p, &w);
        }
        assert_eq!(p.frame, 0, "30 ticks / 2 = 15 advances mod 5 (`:58686`)");
        assert_eq!(p.frame_counter, 0, "the 2-tick cadence (`:58682`)");
        // The blend converges toward the launch (0, −4): vx decays by
        // ×39/40 each tick (the launch X is 0), so after 30 ticks
        // vx = 8 × 0.975^30; vy approaches −4 from above.
        assert!((p.vel.x - 8.0 * 0.975f32.powi(30)).abs() < 1e-4, "vx {}", p.vel.x);
        assert!(p.vel.y < 0.0 && p.vel.y > -4.0, "vy converges to −4: {}", p.vel.y);
    }

    /// 485's left-facing tail (`:58691-58695`): from (−8, 0) with launch
    /// (0, −4) → vx < 0 → spriteDirection = −1, rot = atan2(−vy, −vx).
    #[test]
    fn w4_f20d_the_hellwing_flips_the_rotation_when_left_facing() {
        let w = world();
        let mut p = proj(HELLWING, -8.0, 0.0);
        p.ai[1] = -4.0;
        tick(&mut p, &w);
        assert_eq!(p.sprite_direction, -1, "vx < 0 (`:58693`)");
        let want = (0.0 - p.vel.y).atan2(0.0 - p.vel.x);
        assert!((p.rot - want).abs() < 1e-6, "(`:58694`)");
    }

    /// 661 (`:56687-56721` fade 55 + scale 1.3, `:56984` flag3 = false):
    /// 30 ticks at (2, 0) → alpha 255 − 55×5 → 0 (5 ticks: 255→200→145→
    /// 90→35→0), scale 1.3 (set on every fade tick), vel.y = 0, ai[0] = 0.
    #[test]
    fn w4_f20d_the_black_bolt_fades_at_fiftyfive_and_scales() {
        let w = world();
        let mut p = proj(ONYX_BLACK_BOLT, 2.0, 0.0);
        for _ in 0..30 {
            tick(&mut p, &w);
        }
        assert_eq!(p.alpha, 0, "255 - 55/tick clamps at 0 (`:56701`)");
        assert!((p.scale - 1.3).abs() < 1e-6, "the scale write (`:56702`)");
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:56984`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — the counter rests");
    }

    /// 710 (`:56331-56363` fade 25 + `:58514-58532` gravity, `:56989`
    /// flag3 = false): the arm increments ai[0] from 0; 25 ticks at
    /// (10, 0) → ai[0] = 25, the fall fired on ticks 20..25 = 6 times →
    /// vel.y = 6 × 0.2 = 1.2, vx = 10 × 0.98^6 (the drag fires with the
    /// fall while vy > 0), alpha 255 − 25×11 → 0.
    #[test]
    fn w4_f20d_the_betsy_arrow_falls_after_twenty_at_02() {
        let w = world();
        let mut p = proj(BETSY_ARROW, 10.0, 0.0);
        for _ in 0..25 {
            tick(&mut p, &w);
        }
        assert_eq!(p.ai[0], 25.0, "the arm's own increment (`:58518`)");
        assert!((p.vel.y - 1.2).abs() < 1e-5, "6 fall ticks × 0.2 (`:58521`)");
        let want_vx = 10.0 * 0.98f32.powi(6);
        assert!((p.vel.x - want_vx).abs() < 1e-4, "vx {}", p.vel.x);
        assert_eq!(p.alpha, 0, "255 - 25/tick (`:56333`)");
    }

    /// 710's 12 cap (`:58526-58529`): 80 ticks → the fall fires 61 times
    /// (ticks 20..80), vel.y would be 12.2 but the cap pins 12 from the
    /// 61st fall tick (ai[0] = 80).
    #[test]
    fn w4_f20d_the_betsy_arrow_caps_the_fall_at_twelve() {
        let w = world();
        let mut p = proj(BETSY_ARROW, 10.0, 0.0);
        for _ in 0..80 {
            tick(&mut p, &w);
        }
        assert_eq!(p.ai[0], 80.0);
        assert!((p.vel.y - 12.0).abs() < 1e-5, "the 12 cap (`:58528`)");
    }

    /// 719 (`:56444-56466` latch, generic gravity): 20 ticks at (2, 0) →
    /// localAI[0] = 1 (the one-shot), ai[0] pinned at 15, the fall fired
    /// on ticks 15..20 = 6 times → vel.y = 0.6.
    #[test]
    fn w4_f20d_the_stinger_latches_and_falls_at_fifteen() {
        let w = world();
        let mut p = proj(QUEEN_BEE_STINGER, 2.0, 0.0);
        for _ in 0..20 {
            tick(&mut p, &w);
        }
        assert_eq!(p.local_ai[0], 1.0, "the one-shot (`:56452`)");
        assert_eq!(p.ai[0], 15.0, "the generic pin (`:58535`)");
        assert!((p.vel.y - 0.6).abs() < 1e-5, "6 gravity ticks × 0.1");
    }

    /// 819 (`:57351-57385` latch + fade 20, generic gravity): 20 ticks at
    /// (2, 0) → localAI[0] = 1, alpha 255 − 20×13 → 0 (13 ticks to
    /// clear), ai[0] pinned 15, vel.y = 0.6 (the i17 deferral closed).
    #[test]
    fn w4_f20d_the_blood_arrow_latches_fades_and_falls() {
        let w = world();
        let mut p = proj(BLOOD_ARROW, 2.0, 0.0);
        for _ in 0..20 {
            tick(&mut p, &w);
        }
        assert_eq!(p.local_ai[0], 1.0, "the one-shot (`:57355`)");
        assert_eq!(p.alpha, 0, "255 - 20/tick (`:57365`)");
        assert_eq!(p.ai[0], 15.0, "the generic pin (`:58535`)");
        assert!((p.vel.y - 0.6).abs() < 1e-5, "6 gravity ticks × 0.1");
    }

    /// The pool seam: a spawned 357 rides the slice-D arm (no gravity),
    /// NOT the generic `ai_arrow` (which would fall after 15 ticks). The
    /// row's extraUpdates 2 (`:4516`) means each `update` runs 3 sub-steps
    /// (`:16709-16712`), so 10 updates = 30 AI ticks: vel.y stays 0 and ai[0]
    /// counts to 30 — the census F7 behaviour through the live dispatch.
    #[test]
    fn w4_f20d_the_seam_routes_the_pulse_bolt_to_slice_d() {
        let mut w = world();
        let mut pool = ProjectilePool::new();
        let slot = pool
            .spawn_with_data_ai_owned(PULSE_BOLT, 0, 160.0, 160.0, 2.0, 0.0, 10, 0.0, 0.0, 0.0)
            .expect("the 357 row");
        for _ in 0..10 {
            step_pool(&mut pool, &mut w);
        }
        let p = &pool.slots()[slot];
        assert!(p.active);
        assert_eq!(p.vel.y, 0.0, "slice D: no gravity (the generic arm would fall)");
        assert_eq!(p.ai[0], 30.0, "10 updates × 3 sub-steps, no pin");
    }

    /// A draw counter that answers `min` to every range roll, so each
    /// conditional dust gate takes its draw branch (`Next(4) == 0`,
    /// `Next(2) == 0`, …). `Dust.NewDust`'s default block is six draws plus
    /// the `Dust.cs:221-226` type tweak on the live pool.
    struct CountRng {
        draws: usize,
    }

    impl DropRng for CountRng {
        fn next_range(&mut self, min: i32, _max: i32) -> i32 {
            self.draws += 1;
            min
        }
        fn next_float(&mut self) -> f32 {
            self.draws += 1;
            0.0
        }
        fn next_double(&mut self) -> f64 {
            self.draws += 1;
            0.0
        }
    }

    /// The per-tick `Main.rand` replay, one arm at a time (`Dust.cs:160-198`
    /// spends six internals per `NewDust`). 323 draws nothing; 485 one body
    /// per tick; 710 `Next(4)`+`Next(2)`+two bodies on the taken branch;
    /// 719 the pre-latch `Next(2)`+body and the 20+10 one-shot burst; 819
    /// the 8×(body+`NextFloatDirection`) burst, five bodies and the
    /// `Next(2)`/`NextFloat`/NewDustPerfect red dust; 661 the 16-dust ring
    /// at the crossing then the 3-dust trio; 357 ten bodies once
    /// `alpha < 170`.
    #[test]
    fn w2_ai001d_replays_each_arms_dust_draws() {
        let w = world();
        let six = |n: usize| n * 6;
        // A dust type on the `Dust.cs:221` list spends a 7th draw,
        // `Next(-10, 6)` (`:223`): 6 (485/710) and 59..=65 (661's 62).
        let seven = |n: usize| n * 7;

        let mut p = proj(STAKE, 2.0, 0.0);
        let mut r = CountRng { draws: 0 };
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(r.draws, 0, "323 has no `Main.rand` (`:55082-55089`)");

        let mut p = proj(HELLWING, 8.0, 0.0);
        let mut r = CountRng { draws: 0 };
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(r.draws, seven(1), "485 one NewDust type 6 (`:58677`, 7 draws `Dust.cs:223`)");

        let mut p = proj(BETSY_ARROW, 10.0, 0.0);
        let mut r = CountRng { draws: 0 };
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(
            r.draws,
            1 + 1 + six(1) + seven(1),
            "710 (`:56338-56346`, type 6 row adds `Dust.cs:223`)"
        );

        let mut p = proj(QUEEN_BEE_STINGER, 2.0, 0.0);
        let mut r = CountRng { draws: 0 };
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(
            r.draws,
            1 + six(1) + six(20 + 10),
            "719 latch (`:56446-56465`)"
        );
        let mut r = CountRng { draws: 0 };
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(r.draws, 1 + six(1), "719 steady tick (`:56446`)");

        let mut p = proj(BLOOD_ARROW, 2.0, 0.0);
        let mut r = CountRng { draws: 0 };
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(
            r.draws,
            8 * (six(1) + 1) + six(5) + 1 + 1 + six(1),
            "819 latch (`:57356-57380`)"
        );
        let mut r = CountRng { draws: 0 };
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(
            r.draws,
            six(5) + 1 + 1 + six(1),
            "819 steady tick (`:57370-57380`)"
        );

        let mut p = proj(ONYX_BLACK_BOLT, 2.0, 0.0);
        for _ in 0..4 {
            let mut r = CountRng { draws: 0 };
            step_scratch(&mut p, &w, &mut r);
            assert_eq!(r.draws, 0, "661 alpha {} > 0", p.alpha);
        }
        let mut r = CountRng { draws: 0 };
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(r.draws, seven(16), "661 the 16-dust ring type 62 (`:56712`, `Dust.cs:221-226`)");
        let mut r = CountRng { draws: 0 };
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(r.draws, six(3), "661 the 3-dust trio (`:56693`)");

        let mut p = proj(PULSE_BOLT, 2.0, 0.0);
        for _ in 0..4 {
            let a = p.alpha;
            let mut r = CountRng { draws: 0 };
            step_scratch(&mut p, &w, &mut r);
            assert_eq!(r.draws, 0, "357 tick-start alpha {a} >= 170");
        }
        let mut r = CountRng { draws: 0 };
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(r.draws, six(10), "357 the ten-dust trail (`:57720`)");
    }

    /// The `Dust.NewDust` positional rolls use `Next(max(Width, 5) - 4)` for X
    /// and Y (`Dust.cs:160-169`, `:177-178`), not a hard-coded `Next(1)`:
    /// slice-D callers pass their box — 485 24×24 → `Next(20)` (`:58677`),
    /// 710/661/719/819 10×10 → `Next(6)` (`:56346`/`:56693`/`:56448`/`:57358`),
    /// the 357 trail 1×1 and the `0×0` `Center`/`NewDustPerfect` calls →
    /// `Next(1)` (audit a06-425).
    #[test]
    fn w2_ai001d_dust_position_rolls_use_the_box_bounds() {
        struct MaxLog(Vec<i32>);
        impl DropRng for MaxLog {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                // `DustDraw` routes `NewDust`'s `Next(max)` through
                // `next_range(0, max)`; log those box/frame rolls.
                if min == 0 {
                    self.0.push(max);
                }
                min
            }
            fn next_float(&mut self) -> f32 {
                0.0
            }
            fn next_max(&mut self, max: i32) -> i32 {
                self.0.push(max);
                0 // take every `Next(n) == 0` gate
            }
        }
        let w = world();

        // 485: one `Dust.NewDust(position, 24, 24, 6)` → Next(20), Next(20),
        // then frame.Y Next(3).
        let mut p = proj(HELLWING, 8.0, 0.0);
        p.ai[1] = -4.0;
        let mut r = MaxLog(Vec::new());
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(r.0, vec![20, 20, 3], "485 24×24 → Next(20) (`:58677`)");

        // 719: the `Next(2)` trail gate, then the `Dust.NewDustDirect(...,
        // width, height, ...)` calls pass 10×10 → Next(6).
        let mut p = proj(QUEEN_BEE_STINGER, 2.0, 0.0);
        let mut r = MaxLog(Vec::new());
        step_scratch(&mut p, &w, &mut r);
        assert!(
            r.0.windows(2).any(|w| w.len() == 2 && w[0] == 6 && w[1] == 6),
            "719 10×10 → Next(6): {:?}",
            r.0
        );

        // 819: the 8-dust burst/trail pass 10×10 → Next(6); the red
        // `NewDustPerfect` is 0×0 → Next(1).
        let mut p = proj(BLOOD_ARROW, 2.0, 0.0);
        let mut r = MaxLog(Vec::new());
        step_scratch(&mut p, &w, &mut r);
        assert!(
            r.0.windows(2).any(|w| w.len() == 2 && w[0] == 6 && w[1] == 6),
            "819 10×10 → Next(6): {:?}",
            r.0
        );
        assert!(r.0.contains(&1), "819 0×0 → Next(1): {:?}", r.0);

        // 357: `Dust.NewDust(new Vector2(x, y), 1, 1, 206)` → Next(1) twice.
        let mut p = proj(PULSE_BOLT, 2.0, 0.0);
        p.alpha = 100;
        let mut r = MaxLog(Vec::new());
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(&r.0[..2], &[1, 1][..], "357 1×1 → Next(1) (`:57724`)");

        // 661: the trio passes 10×10 → Next(6); the 16-dust ring is
        // `Dust.NewDust(Center, 0, 0, 62)` → Next(1).
        let mut p = proj(ONYX_BLACK_BOLT, 2.0, 0.0);
        p.alpha = 0; // entry alpha <= 0 → the trio branch
        let mut r = MaxLog(Vec::new());
        step_scratch(&mut p, &w, &mut r);
        assert_eq!(r.0.first(), Some(&6), "661 trio 10×10 → Next(6): {:?}", r.0);
        let mut p = proj(ONYX_BLACK_BOLT, 2.0, 0.0);
        p.alpha = 50; // alpha -= 55 crosses 0 → alpha = 0 + ring
        let mut r = MaxLog(Vec::new());
        step_scratch(&mut p, &w, &mut r);
        assert!(r.0.contains(&1), "661 ring 0×0 → Next(1): {:?}", r.0);
    }

    /// c17602/c17606 — the live-pool `NewDust` path runs the C# pressure-band
    /// draw (`Dust.cs:121-127`: a slot past `maxDustToDraw*0.9` rolls
    /// `Next(4)` BEFORE the default block) and the off-screen cull
    /// (`:102-108`: zero draws when the padded screen rect misses the body).
    #[test]
    fn w2_ai001d_new_dust_uses_pool_pressure_and_cull() {
        let w = world();
        let c = ctx(&w);

        // Culled: screen far away → NewDust returns 6000 before any draw.
        let cull = SpawnCtx {
            screen_position: Vec2::new(-100000.0, -100000.0),
            ..c
        };
        let mut p = proj(HELLWING, 8.0, 0.0);
        let mut r = CountRng { draws: 0 };
        let mut dust = DustPool::new();
        step(&mut p, &w, &[], &[], &mut r, &mut dust, &cull);
        assert_eq!(r.draws, 0, "485 culled body spends zero draws (`Dust.cs:105-107`)");
        assert!(
            dust.slots().iter().all(|d| !d.active),
            "no body spawned off-screen"
        );

        // C# `i > maxDustToDraw * 0.9` (`Dust.cs:121`): slot 0 vs max 0 is
        // `0 > 0` = false, so the fresh pool spends only the default block +
        // type-6 `Next(-10, 6)` (seven draws, no pressure roll).
        let no_pressure = SpawnCtx {
            max_dust_to_draw: 0,
            ..c
        };
        let mut p = proj(HELLWING, 8.0, 0.0);
        let mut r = CountRng { draws: 0 };
        let mut dust = DustPool::new();
        step(&mut p, &w, &[], &[], &mut r, &mut dust, &no_pressure);
        assert_eq!(
            r.draws,
            7,
            "485: fresh slot 0 is not past the 0.9 band (`Dust.cs:121`); six rolls + type-6 roll"
        );
        // Pressure band 0.9: with slot 0 filled and maxDustToDraw = 1, the
        // next free slot 1 is past `1 * 0.9`, so the `Next(4)` gate runs
        // before the six defaults + type-6 `Next(-10, 6)`.
        let tight = SpawnCtx {
            max_dust_to_draw: 1,
            ..c
        };
        let mut p = proj(HELLWING, 8.0, 0.0);
        let mut r = CountRng { draws: 0 };
        let mut dust = DustPool::new();
        dust.slots_mut()[0].active = true;
        step(&mut p, &w, &[], &[], &mut r, &mut dust, &tight);
        assert_eq!(
            r.draws,
            1 + 7,
            "485: Next(4) gate + six rolls + type-6 roll (`Dust.cs:121-127`, `:221-223`)"
        );
    }

    /// c17609 — the `AI_001` head (`Projectile.cs:54944-54951`) runs for the
    /// slice-D aiStyle-1 arrows too: an armed PhoenixQuivered bit draws
    /// `Next(3)`; the taken branch adds the two `NextVector2Circular` floats,
    /// the type-6 `NewDustPerfect` (seven draws) and the scale `NextFloat`
    /// (11 draws total), then the 485 body's 7: 18.
    #[test]
    fn w2_ai001d_phoenix_quivered_head_draws_and_spawns_dust_six() {
        let w = world();
        let c = ctx(&w);
        let mut p = proj(HELLWING, 8.0, 0.0);
        p.ai[2] = f32::from_bits(crate::projectile_harpy_charm::PHOENIX_QUIVERED);
        let mut r = CountRng { draws: 0 };
        let mut dust = DustPool::new();
        // c19289: the head gate now runs ONCE in the pool dispatch ahead of
        // every aiStyle-1 arm; the slice-D body no longer repeats it.
        crate::projectile_harpy_charm::phoenix_quivered_head(&p, &w, &mut r, &mut dust, &c);
        step(&mut p, &w, &[], &[], &mut r, &mut dust, &c);
        assert_eq!(r.draws, 1 + 2 + 7 + 1 + 7, "head 11 + 485 body 7");
        assert_eq!(dust.slots()[0].dust_type, 6, "the sparkle is dust 6");
        assert!(dust.slots()[0].active);
        assert!(dust.slots()[0].no_gravity, "`dust.noGravity = true` (`:54948`)");
    }

    /// A04-0025 — the 357 PulseBolt ricochet arm (`Projectile.cs:18924-18939`):
    /// a blocked move with `penetrate > 0` decays damage by 10% (truncated),
    /// decrements `penetrate`, reflects the blocked axis from `lastVelocity`
    /// and integrates the bounced step (`:20466`), staying active; only with
    /// `penetrate <= 0` does the default arm (`:19869-19873`) kill it with the
    /// collision-clipped displacement. Other slice-D kinds still die on hit.
    #[test]
    fn a04_0025_pulse_bolt_ricochets_and_loses_ten_percent_damage() {
        let mut w = world();
        // Solid tile (11,10) spans px 176..192 × 160..176. The 4×4 bolt at
        // (160,160) = x 160..164, y 160..164 is clear; velocity (20,0) steps
        // x to 180..184 → blocked on X only.
        let i = w.index(11, 10);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;

        let mut p = proj(PULSE_BOLT, 20.0, 0.0);
        p.damage = 100;
        tick(&mut p, &w);
        assert!(p.active, "penetrate 6 > 0 → bounce, not kill");
        assert_eq!(p.penetrate, 5, "penetrate-- (`:18930`)");
        assert_eq!(p.damage, 90, "(int)((double)100 * 0.9) (`:18928`)");
        assert_eq!(p.vel, Vec2::new(-20.0, 0.0), "blocked X reverses (`:18933`)");
        assert_eq!(
            p.pos,
            Vec2::new(140.0, 160.0),
            "UpdatePosition adds the bounced step (`:20466`)"
        );

        // Five more bounces (penetrate 5..1) stay alive; penetrate 6 → 0.
        for want in (0..=4).rev() {
            p.pos = Vec2::new(160.0, 160.0);
            p.vel = Vec2::new(20.0, 0.0);
            let before = p.damage;
            tick(&mut p, &w);
            assert!(p.active, "penetrate {} → bounce", want + 1);
            assert_eq!(p.penetrate, want);
            assert_eq!(
                p.damage,
                (before as f64 * 0.9) as i32,
                "10% decay per bounce (`:18928`)"
            );
            assert_eq!(p.vel, Vec2::new(-20.0, 0.0));
        }
        assert_eq!(p.penetrate, 0);
        // Spent: the next blocked move falls to the default kill arm; the
        // collision-clipped delta (TileCollision + SlopeCollision, A04-0079)
        // is added twice (`:19871-19872` + `:20466`): X clips to 176-164 = 12,
        // Y is free (4) → (160,160) + 2×(12,4) = (184,168).
        p.pos = Vec2::new(160.0, 160.0);
        p.vel = Vec2::new(20.0, 4.0);
        tick(&mut p, &w);
        assert!(!p.active, "penetrate 0 → default kill (`:19869-19873`)");
        assert_eq!(p.time_left, 0);
        assert_eq!(
            p.pos,
            Vec2::new(184.0, 168.0),
            "clipped delta (12,4) added twice (`:19871` + `:20466`)"
        );
        assert_eq!(p.vel, Vec2::new(20.0, 4.0), "velocity stays the pre-hit vector");

        // A non-357 slice-D kind still dies on its first tile hit.
        let mut s = proj(STAKE, 20.0, 0.0);
        tick(&mut s, &w);
        assert!(!s.active, "323 has no bounce arm");
        assert_eq!(s.time_left, 0);
    }

    /// A04-0081 — the 323 Stake movement probe uses the GetCollisionParams
    /// 6x6 centred box (`Projectile.cs:19941-19945`), not the 11x11 body.
    #[test]
    fn a04_0081_stake_probe_uses_the_get_collision_params_box() {
        let mut w = world();
        // Tile (11, 10) spans px 176..192 x 160..176. The 11x11 Stake at
        // (160, 160) with vel 7: the full box would probe x 167..178 (hit),
        // the 6x6 centred box probes x 169.5..175.5 x 162.5..168.5 (clear).
        let i = w.index(11, 10);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = proj(STAKE, 7.0, 0.0);
        tick(&mut p, &w);
        assert!(p.active, "the 6x6 probe clears the tile 0.5 px ahead");
        assert!((p.pos.x - 167.0).abs() < 1e-4, "moved by vel 7: {}", p.pos.x);
        // Sanity: the old full box would have hit.
        assert!(crate::player::collides_rect(&w, 167.0, 160.0, 11.0, 11.0));
        assert!(!crate::player::collides_rect(&w, 169.5, 162.5, 6.0, 6.0));
    }

    /// A04-0079 / `Projectile.cs:19869-19873` + `:19878` → `:20460-20467` — a
    /// non-357 slice-D tile-hit kill adds the collision-clipped delta twice
    /// (the default arm + the trailing UpdatePosition).
    #[test]
    fn a04_0079_slice_d_tile_hit_death_adds_the_clipped_step_twice() {
        let mut w = world();
        // Tile (11, 10) spans px 176..192 x 160..176. The 323 Stake at
        // (160,160) has its 6x6 GetCollisionParams probe at
        // (162.5,162.5)..(168.5,168.5); vel 20 → probe lands at 182.5..188.5
        // (hit) and TileCollision clips X to 176-168.5 = 7.5:
        // 160 + 7.5 (`:19871`) + 7.5 (`:20466`) = 175.
        let i = w.index(11, 10);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = proj(STAKE, 20.0, 0.0);
        tick(&mut p, &w);
        assert!(!p.active, "the blocked move kills (`:19872`)");
        assert_eq!(p.time_left, 0);
        assert_eq!(
            p.pos,
            Vec2::new(175.0, 160.0),
            "clipped step (`:19871`) + UpdatePosition (`:20466`)"
        );
    }
}
