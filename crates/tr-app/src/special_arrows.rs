//! S1-P-i17 — the special arrows' shoot/hit effects: `AI_001`'s per-type
//! arrow arms (`Projectile.cs:54933-58760`), `StatusNPC`'s per-type debuff
//! arms (`:11107-11665`), `Damage_PVE_Inner`'s arrow hits (`:13213-13216`),
//! the `Kill()` death spawns (`:76763-76802` Holy Arrow star, `:77959-77997`
//! Hellfire blast, `:78072-78097` Bee Arrow swarm) and the Chlorophyte
//! bounce (`HandleMovement` `:18556-18579`).
//!
//! Kind set ([`ARROW_KINDS`]): 4 Unholy / 5 Jester's / 41 Hellfire / 91 Holy /
//! 103 Cursed / 117 Bone / 120 Frost / 172 Frostburn / 225 Chlorophyte /
//! 278 Ichor / 282 Venom / 469 Bee / 474 Bone-from-merchant / 495
//! Shadowflame / 1006 Shimmer. Disjoint from the ai001 A/B/C kind lists,
//! the riders (20/88/355/660/110), the frost shots, the empress kinds and
//! the moon-lord drop shots (638/639/640 keep `projectile_ai_moonlord`).
//! 1/2/81/82 (the plain wooden/flame arrows and their hostile twins) keep
//! their existing arms: the generic flight IS their C# arm (the slice-C
//! census escape clause), and their effects live in [`status_npc`] (the
//! flame arrow's OnFire roll) and the pool (the 469 wet kill needs world
//! access, wired at the dispatch).
//!
//! Structure mirrors `AI_001`'s own order (the ai001_b/c precedent):
//! 1. the hook group above the counter (469's fade `:56146-56157`),
//! 2. the `flag3` counter switch (`:56908-57004` — 5 `:56912` and 469
//!    `:56965` REST; 1006 sets `flag4` `:56997-56999`),
//! 3. the gravity else-if chain: 91 joins 81's 20-tick/+0.07 arm
//!    (`:57852-57859`), 172's 17/+0.085 (`:58197-58204`), 117's
//!    35/+0.06 (`:58205-58212` — the chain names ONLY 117; the 474
//!    falls to the generic 15/+0.1 tail), 120's 30/+0.05
//!    (`:58213-58223`), 495's 30/+0.04 (`:58444-58454`),
//!    the generic 15/+0.1 with the `flag4` inversion (`:58533-58544`),
//! 4. the rotation tail (469's spriteDirection arm `:58636-58648`, the
//!    rest the default `:58715`),
//! 5. the `flag8` clamp (`:58718-58734` — the C#'s exact bounds: −16 only
//!    for `flag4` kinds, +16 for all), then the movement stand-in.
//!
//! RNG: the flight body takes no rng parameter, so the scratch-pool
//! [`step`] wrapper is stream-free; the `UpdateProjectiles` stream
//! (`Main.cs:18055-18058`) reaches the live machine only through
//! [`step_dust`]. The per-tick AI dusts re-armed there: 41's two dusts,
//! 282's `Next(1,10)` scale, 120's gravity-arm trail, 1006's 1/8 sparkle,
//! and — F486 c2340 — 225's 1/2 gate (`Projectile.cs:55974-55980`), 91's
//! 1/2 gate + 1/2 type pick (`:56536-56540`) and 495's dust-27 inside the
//! gravity arm (`:58444-58454`). Remaining `Main.rand` draws in these
//! kinds' C# AI blocks feed dust/gore only and stay SKIPPED with the dust
//! layer (the ai001_a/b/c convention, cited at each point):
//! - 5's rainbow dust `Next(3)` type pick (`:17081-17087`, the Update
//!   chain), 4's 1/5 dust gate (`:17074`),
//!   103's 1/2 dust gate (`:17057`), 278's 1/2 dust gate (`:17066`),
//!   819 keeps the generic flight (its own arm
//!   `:57351-57385` is dust/alpha/light only — ANALYSIS records the
//!   deferral; the Blood Rain Bow's rain is a SHOOT-side effect,
//!   `Player.cs:47967-48001`).
//! The STATUS (hit-time) and KILL (death-time) halves DO draw — their
//! rolls are gameplay (debuff durations, spawn positions, bee counts) and
//! ride the caller's `UpdateProjectiles` stream in the C#'s exact order;
//! each function's doc lists its draws.
//!
//! Movement is the port's documented kill-on-tile stand-in
//! (`HandleMovement`'s default arm `:19869-19873`): a blocked move takes
//! one last full-velocity step and kills (`kill_step`, projectile.rs).
//! The falling star (F396 c2345) resolves its blocked step through
//! `TileCollision` + `SlopeCollision` (`:17865`/`:17904`) and spends the
//! `:17964` tile-cut `Next(3)` before the kill. The 225 Chlorophyte bounce
//! substitutes the C#'s `TileCollision` blocked-axis detection with the
//! port's per-axis destination probe (the same stand-in every arrow arm
//! uses) and threads the slot's `immune` row into the retarget
//! (`FindTargetWithLineOfSight` skips `localNPCImmunity[i] != 0`,
//! `:46461-46464`, F396 c2341); the bounce STATE machine (ai[1] counter,
//! ×0.66 first-bounce damage, 4-bounce kill, retarget lead) is verbatim.
//!
//! CODE-ONLY MODE (S1-P-i17): the witness tests at the bottom are WRITTEN
//! NOT RUN (no compiler invoked on this branch); they were verified by
//! re-reading the cited C# blocks and hand arithmetic.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::npc::Npc;
use crate::projectile::{
    Projectile, BEE, BEE_ARROW, BONE_ARROW, BONE_ARROW_MERCHANT, CASCADE_EXPLOSION, CASCADE_YOYO,
    CHLOROPHYTE_ARROW, CURSED_ARROW, CURSED_FLAME_FRIENDLY, FALLING_STAR, FLAME_ARROW,
    FROSTBURN_ARROW, FROST_ARROW, GIANT_BEE, GOLDEN_SHOWER, HELLFIRE_ARROW, HOLY_ARROW,
    ICHOR_ARROW, JESTERS_ARROW, SHADOWFLAME_ARROW, SHIMMER_ARROW, UNHOLY_ARROW, VENOM_ARROW,
};

/// The aiStyle-1 per-type kind set this module owns. Disjoint from
/// `projectile_ai001_a::SLICE_A_KINDS`, `_b::SLICE_B_KINDS`,
/// `_c::SLICE_C_KINDS`, `AI_STYLE_1_RIDERS`, the frost/empress/moon-lord
/// gates. 1/2 keep the generic flight (their C# arm IS the generic tail);
/// 81/82 ride slice A; 639/640 ride `projectile_ai_moonlord`.
pub(crate) const ARROW_KINDS: [u16; 15] = [
    UNHOLY_ARROW,        // 4
    JESTERS_ARROW,       // 5
    HELLFIRE_ARROW,      // 41
    HOLY_ARROW,          // 91
    CURSED_ARROW,        // 103
    BONE_ARROW,          // 117
    FROST_ARROW,         // 120
    FROSTBURN_ARROW,     // 172
    CHLOROPHYTE_ARROW,   // 225
    ICHOR_ARROW,         // 278
    VENOM_ARROW,         // 282
    BEE_ARROW,           // 469
    BONE_ARROW_MERCHANT, // 474
    SHADOWFLAME_ARROW,   // 495
    SHIMMER_ARROW,       // 1006
];

/// Whether this module owns the kind's aiStyle-1 arm.
pub(crate) fn covers(kind: u16) -> bool {
    ARROW_KINDS.contains(&kind)
}

/// The per-kind gravity arm of the `:57852-58544` else-if chain.
enum Gravity {
    /// `flag3 = false` (`:56912` the Jester's 5, `:56965` the Bee 469):
    /// the counter rests at 0, no gravity arm fires — straight flight.
    Rest,
    /// `:57852-57859` — the 81/91 arm: `if (ai[0] >= 20f) { ai[0] = 20f;
    /// velocity.Y += 0.07f; }` (the Holy Arrow shares the hostile wooden
    /// arrow's softer gravity).
    Holy,
    /// `:58197-58204` — the Frostburn 172: pin 17, +0.085.
    Frostburn,
    /// `:58205-58212` — the Bone 117: pin 35, +0.06.
    Bone,
    /// `:58213-58223` — the Frost 120: pin 30, +0.05 (its dust-67 trail
    /// `:58215-58217` is the documented skip).
    Frost,
    /// `:58444-58454` — the Shadowflame 495: pin 30, +0.04 (the dust-27
    /// trail `:58446-58448` skipped).
    Shadowflame,
    /// `:58533-58544` — the generic arrow tail: pin 15, +0.1; `flag4`
    /// (the Shimmer 1006, `:56997-56999`) INVERTS it to −0.1.
    Generic { inverted: bool },
}

fn gravity_of(kind: u16) -> Gravity {
    match kind {
        JESTERS_ARROW | BEE_ARROW => Gravity::Rest,
        HOLY_ARROW => Gravity::Holy,
        FROSTBURN_ARROW => Gravity::Frostburn,
        BONE_ARROW => Gravity::Bone,
        FROST_ARROW => Gravity::Frost,
        SHADOWFLAME_ARROW => Gravity::Shadowflame,
        SHIMMER_ARROW => Gravity::Generic { inverted: true },
        // 4/41/103/225/278/282/474 — no own arm in the C# chain, the
        // generic tail serves them (474 is NOT named at `:58205` — only
        // 117 is).
        _ => Gravity::Generic { inverted: false },
    }
}

/// `AI_001` for one special-arrow kind, in the C#'s own block order.
/// The 225's bounce needs the NPC scan, so the whole step takes `npcs`
/// (the ai001_c precedent); no other kind reads it. W4-f20 F7: `immune`
/// feeds the Harpy-charm tail (`:58735-58759`) — the special arrows ARE
/// charm-eligible (the producer's `arrow` gate).
pub(crate) fn step(p: &mut Projectile, world: &World, npcs: &[Npc], immune: &[i32]) {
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
    let mut rng = tr_core::UnifiedRandom::new(0);
    step_dust(p, world, npcs, &mut rng, &mut dust, &ctx, immune);
}

/// W4-g63 — the full step with the caller's `UpdateProjectiles` stream +
/// the live dust pool: the 41/282 per-tick dusts (`:56432-56438` /
/// `:55952-55960`) and the 120's gravity-arm trail (`:58215-58217`) are
/// RE-ARMED at their C# statement positions; the `AI_001_Features`
/// PhoenixQuivered dust gate (`:54944-54951`) runs once per aiStyle-1
/// sub-step in the pool dispatch (`projectile_harpy_charm::
/// phoenix_quivered_head`), NOT here (c19289). F486 c2340 adds the 225 1/2 gate (`Projectile.cs:55974-55980`),
/// the 91 1/2 + 1/2 pair (`:56536-56540`) and the 495 dust-27
/// (`:58444-58454`). Every other kind's stream stays untouched (no emitter
/// fires).
pub(crate) fn step_dust(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    immune: &[i32],
) {
    // W4-f20 F7 — `immune` feeds the Harpy-charm tail (`:58735-58759`):
    // the special arrows ARE charm-eligible (the producer's `arrow` gate).
    // `:54944-54951` — the `AI_001_Features` PhoenixQuivered `Next(3)` +
    // dust-6 head runs ONCE per aiStyle-1 sub-step in the pool dispatch
    // (`projectile.rs` → `projectile_harpy_charm::phoenix_quivered_head`),
    // ahead of every per-kind arm (c19289: the duplicate that used to sit
    // here was removed so the gate is not spent twice).
    // `Projectile.cs:54952-54955` (1.4.6.2) — the 469 water kill at the
    // AI_001 head: `type == 469 && wet && !honeyWet && !shimmerWet` →
    // `Kill()`. The C# `wet`/`honeyWet`/`shimmerWet` are the STICKY flags the
    // previous tick's post-move probe latched (`:16806-16925` → the port's
    // `wet_block`), so the check reads `p.wet` HERE, before the movement,
    // not a fresh probe at the post-move box. `Kill()` only flips `active`
    // (the rest of AI_001 still runs); the movement half below is skipped so
    // the deferred `Kill()` hook (`bee_arrow_kill`) spawns the swarm from
    // the pre-move `position`, as the C# does.
    let bee_water_kill =
        p.kind == BEE_ARROW && p.wet && !p.honey_wet && !p.shimmer_wet;
    if bee_water_kill {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
    }
    // ---- 1. The hook group above the counter ------------------------------
    // `:55952-55960` — W4-g63: the 282 Venom Arrow's per-tick dust 171
    // RE-ARMED (the `Next(1,10)` scale draw rides the pass's stream).
    // The C# block sits ABOVE the 469 hook (`:56146`) — order kept.
    if p.kind == VENOM_ARROW {
        crate::projectile_trail_dust::venom_arrow_dust(
            &crate::projectile_trail_dust::TrailSlot::of(p),
            rng, dust, dust_ctx, world,
        );
    }
    // `Projectile.cs:55974-55980` — F486 c2340: the 225 Chlorophyte Arrow's
    // 1/2 dust-40 gate, drawn EVERY tick at the C# slot (after the 282 arm
    // `:55952-55960`, before the 469 hook `:56146`). Taken → one dust 40 at
    // position, box w×h, defaults; noGravity, scale 1.3, velocity ×0.5.
    // No explicit argument draw: the gate `Next(2)` then the six NewDust
    // internals ride the pass stream.
    if p.kind == CHLOROPHYTE_ARROW && rng.next_range(0, 2) == 0 {
        let idx = dust.new_dust(
            &mut crate::projectile_trail_dust::DustDraw(rng),
            dust_ctx,
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            40,
            0.0,
            0.0,
            0,
            tr_core::particles::Color::default(),
            1.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:55977`
        d.scale = 1.3; // `:55978`
        d.velocity *= 0.5; // `:55979`
    }
    // `:56146-56157` — the Bee Arrow (469): `localAI[1]++`, then from the
    // 3rd sub-step the alpha loses 50 with the 0 floor (the row seeds
    // alpha 255, `:5474`).
    if p.kind == BEE_ARROW {
        p.local_ai[1] += 1.0;
        if p.local_ai[1] > 2.0 {
            p.alpha -= 50;
            if p.alpha < 0 {
                p.alpha = 0;
            }
        }
    }
    // `:56432-56438` — W4-g63: the 41 Hellfire Arrow's per-tick dust
    // 31 + dust 6 pair RE-ARMED (no explicit draws).
    if p.kind == HELLFIRE_ARROW {
        crate::projectile_trail_dust::hellfire_arrow_dust(
            &crate::projectile_trail_dust::TrailSlot::of(p),
            rng, dust, dust_ctx, world,
        );
    }
    // `Projectile.cs:56536-56540` — F486 c2340: the 91 Holy Arrow's 1/2
    // dust gate in the C# `else if` chain (after the 41 arm `:56432`, before
    // the flag3 counter `:56908`). Gate `Next(2)`; taken → the named-argument
    // Type expression `Next(2) != 0 ? 58 : 15` draws FIRST, then NewDust at
    // position, box w×h, speed = velocity ×0.25, alpha 150, scale 0.9, then
    // velocity ×0.25.
    if p.kind == HOLY_ARROW && rng.next_range(0, 2) == 0 {
        let dust_type = if rng.next_range(0, 2) != 0 { 58 } else { 15 };
        let idx = dust.new_dust(
            &mut crate::projectile_trail_dust::DustDraw(rng),
            dust_ctx,
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            dust_type,
            p.vel.x * 0.25,
            p.vel.y * 0.25,
            150,
            tr_core::particles::Color::default(),
            0.9,
        );
        dust.slot_mut(idx).velocity *= 0.25; // `:56539`
    }
    // The 469's water kill (1.4.6.2 `:54952`, `wet && !honeyWet &&
    // !shimmerWet`) reads the sticky wet flags at the AI_001 head — ABOVE
    // this step's body (after the PhoenixQuivered `Next(3)`), exactly as the
    // C# `Kill()` does; the movement half is skipped so the deferred swarm
    // hook spawns from the pre-move position.

    // ---- 2. The flight counter (`:56908-57004`) ---------------------------
    let count_flight = !matches!(p.kind, JESTERS_ARROW | BEE_ARROW);
    if count_flight {
        p.ai[0] += 1.0;
    }
    // W4-e3 — `:57005-57018`: the 1006's Next(8)-gated rainbow sparkle +
    // CloneDust twin, on the pass's stream (the emitter kind-gates; every
    // other arrow draws nothing and consumes nothing).
    {
        let mut d = crate::projectile_dust::ProjDust {
            pool: dust,
            ctx: dust_ctx,
            rng,
        };
        crate::projectile_dust::ai001_shimmer_sparkle_1006(p, world, &mut d);
    }

    // ---- 3. The gravity else-if chain -------------------------------------
    match gravity_of(p.kind) {
        Gravity::Rest => {}
        Gravity::Holy => {
            if p.ai[0] >= 20.0 {
                p.ai[0] = 20.0;
                p.vel.y += 0.07;
            }
        }
        Gravity::Frostburn => {
            if p.ai[0] >= 17.0 {
                p.ai[0] = 17.0;
                p.vel.y += 0.085;
            }
        }
        Gravity::Bone => {
            if p.ai[0] >= 35.0 {
                p.ai[0] = 35.0;
                p.vel.y += 0.06;
            }
        }
        Gravity::Frost => {
            // `:58215-58217` — W4-g63: the 120's dust-67 trail RE-ARMED
            // (it runs EVERY tick inside the gravity arm, before the pin).
            crate::projectile_trail_dust::frost_arrow_trail(
                &crate::projectile_trail_dust::TrailSlot::of(p),
                rng, dust, dust_ctx, world,
            );
            if p.ai[0] >= 30.0 {
                p.ai[0] = 30.0;
                p.vel.y += 0.05;
            }
        }
        Gravity::Shadowflame => {
            // `Projectile.cs:58444-58454` — F486 c2340: the 495's dust-27
            // runs EVERY tick inside the gravity arm, BEFORE the 30-tick pin:
            // at position − velocity, box w×h, speed = velocity, alpha 100,
            // scale 1.2; noGravity, velocity ×0.3. No explicit draw (the six
            // NewDust internals ride the pass stream).
            let idx = dust.new_dust(
                &mut crate::projectile_trail_dust::DustDraw(rng),
                dust_ctx,
                world,
                p.pos - p.vel,
                p.w as i32,
                p.h as i32,
                27,
                p.vel.x,
                p.vel.y,
                100,
                tr_core::particles::Color::default(),
                1.2,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true; // `:58447`
            d.velocity *= 0.3; // `:58448`
            if p.ai[0] >= 30.0 {
                p.ai[0] = 30.0;
                p.vel.y += 0.04;
            }
        }
        Gravity::Generic { inverted } => {
            if p.ai[0] >= 15.0 {
                p.ai[0] = 15.0;
                if inverted {
                    p.vel.y -= 0.1;
                } else {
                    p.vel.y += 0.1;
                }
            }
        }
    }

    // ---- 4. The rotation tail (`:58547-58716`) ----------------------------
    let angle = p.vel.y.atan2(p.vel.x);
    if p.kind == BEE_ARROW {
        // `:58636-58648` — both branches compute the SAME rotation; only
        // the spriteDirection differs (the C# spells both arms out).
        p.sprite_direction = if p.vel.x > 0.0 { -1 } else { 1 };
        p.rot = angle + 1.57;
    } else {
        // `:58713-58716` — the default: `Atan2(vy, vx) + 1.57f` (the
        // literal 1.57, not π/2 — the C# spells the constant).
        p.rot = angle + 1.57;
    }

    // ---- 5. The `flag8` clamp (`:58718-58734`) ----------------------------
    // The C#'s exact bounds: the −16 clamp fires ONLY for `flag4` kinds
    // (the 1006); the +16 clamp fires for every kind. The legacy generic
    // flight's symmetric ±16 (projectile.rs `ai_style1_flight`) is NOT
    // copied here — the per-type arms take the exact C# bounds like
    // slices A/C.
    if p.kind == SHIMMER_ARROW && p.vel.y < -16.0 {
        p.vel.y = -16.0;
    }
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }

    // ---- 5b. The Harpy-charm tail (`:58735-58759`, W4-f20 F7) -----------
    // After the clamp, before the movement — the C#'s own slot.
    crate::projectile_harpy_charm::charm_tail(p, world, npcs, immune);

    // ---- 6. Movement -------------------------------------------------------
    if bee_water_kill {
        // `:54952` killed the 469 at the head; the C# `Kill()` spawned the
        // swarm from the pre-move `position`, so the corpse does not step.
    } else if p.kind == CHLOROPHYTE_ARROW {
        chlorophyte_move(p, world, npcs, immune);
    } else {
        // The `HandleMovement` default arm (`:19869-19873`): free move
        // steps forward; a blocked move takes one last full-velocity step
        // and kills (the port's `kill_step` shape, replicated so the
        // module keeps the ai001 modules' no-pool-dependency convention).
        if p.tile_collide {
            let last = p.vel;
            let hit_x =
                crate::player::collides_rect(world, p.pos.x + last.x, p.pos.y, p.w, p.h);
            let hit_y =
                crate::player::collides_rect(world, p.pos.x, p.pos.y + last.y, p.w, p.h);
            // S1-P-i57 swap point 3 (the default-arm half) — `:19871`'s last
            // step + `:19878`'s `UpdatePosition`: wet adds `wetVelocity`
            // (`:20462` via `wet_velocity` — the `:17626-17669` drag), dry
            // `velocity`; the kill still fires on the port's own probe.
            let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
            p.pos += wet_disp;
            if hit_x || hit_y {
                p.kill_time_left = p.time_left;
                p.active = false;
                p.time_left = 0;
            }
        } else {
            p.pos += p.vel;
        }
    }
}

/// The Bee Arrow's water kill (`Projectile.cs:54952-54955`): `type == 469
/// && base.wet && !base.honeyWet && !base.shimmerWet` → `Kill()`. The
/// port has no `wet`/`honeyWet`/`shimmerWet` fields, so it replays
/// `Collision.WetCollision`'s exact geometry (`Collision.cs:1575-1655`):
/// the CENTRED `min(10, w) × min(h/2, h)` probe rect, the per-tile
/// `(256 - liquid) / 32 * 2` surface offset with the matching reduced
/// height, and the FIRST intersecting tile decides (only THAT tile's
/// honey/shimmer flag is read — C# returns from the loop) in the C#
/// x-outer / y-inner walk order (`:1600-1602`). The C# flags
/// are per-tick sticky, the port's probe is instantaneous — a bee leaving
/// honey into water kills a tick earlier than the C#'s flag decay;
/// recorded in ANALYSIS. Lava does NOT suppress (`!honeyWet &&
/// !shimmerWet` only — a lava-wet bee dies, the C# arm names no lava).
///
/// The `liquid == 0` arm (`:1630-1650`) is the sloped-solid case: an
/// active sloped tile with liquid directly above it counts as a full
/// (16 px) probe body and takes its honey/shimmer from the tile ABOVE,
/// with honey tested first and shimmer only as the else-if (unlike the
/// liquid arm's two independent flags).
/// (`Kill_Inner`'s 469 arm). The live check now reads the sticky `p.wet`
/// flags at the [`step_dust`] head (`:54952`), so this helper is kept as the
/// WetCollision geometry reference and for tests.
#[allow(dead_code)]
pub(crate) fn bee_water_kill(p: &Projectile, world: &World) -> bool {
    if p.kind != BEE_ARROW {
        return false;
    }
    // `:1579-1590` — the centred probe rect. `Width / 2` and `num / 2` are
    // the C# INTEGER divisions; `num2` starts at `Height / 2`.
    let w = p.w as i32;
    let h = p.h as i32;
    let num = 10.min(w);
    let num2 = (h / 2).min(h);
    let rx = p.pos.x + (w / 2) as f32 - (num / 2) as f32;
    let ry = p.pos.y + (h / 2) as f32 - (num2 / 2) as f32;
    // `:1591-1598` — the scan box with the ±1/+2 margins, clamped to the
    // world (the C# `Utils.Clamp(value, 0, Main.maxTilesY - 40)`).
    let x0 = ((p.pos.x / 16.0) as i32 - 1).clamp(0, world.width - 1);
    let x1 = (((p.pos.x + p.w) / 16.0) as i32 + 2).clamp(0, world.width - 1);
    let y0 = ((p.pos.y / 16.0) as i32 - 1).clamp(0, world.height - 40);
    let y1 = (((p.pos.y + p.h) / 16.0) as i32 + 2).clamp(0, world.height - 40);
    // `:1600-1602`: the C# nests `for (i = x) { for (j = y) }`, and the
    // FIRST intersecting tile decides — so the walk order is x outer, y
    // inner (a y-outer walk would return a different tile's flags).
    for (tx, ty) in (x0..x1).flat_map(|tx| (y0..y1).map(move |ty| (tx, ty))) {
        let t = match world.tile(tx, ty) {
            Some(t) => t,
            None => continue,
        };
        if t.liquid > 0 {
            // `:1610-1617` — the liquid surface offset + the reduced
            // probe body, then the overlap test.
            let sx = (tx * 16) as f32;
            let surface = (256 - t.liquid as i32) as f32 / 32.0;
            let sy = (ty * 16) as f32 + surface * 2.0;
            let body = (16 - (surface * 2.0) as i32) as f32;
            if rx + num as f32 > sx
                && rx < sx + 16.0
                && ry + num2 as f32 > sy
                && ry < sy + body
            {
                // `:1619-1627` — the FIRST hit decides the flags and
                // returns; honey/shimmer are independent here.
                let honey = t.flags & tr_core::tile::FLAG_LIQUID_HONEY != 0;
                let shimmer = t.flags & tr_core::tile::FLAG_LIQUID_SHIMMER != 0;
                return !honey && !shimmer;
            }
        } else {
            // `:1632-1650` — the sloped-solid arm: an active sloped
            // tile with liquid directly above it is a full probe body;
            // its flags come from the tile ABOVE (honey first, shimmer
            // as the else).
            if !t.active() || t.slope() == 0 || ty <= 0 {
                continue;
            }
            let above = match world.tile(tx, ty - 1) {
                Some(a) => a,
                None => continue,
            };
            if above.liquid <= 0 {
                continue;
            }
            let sx = (tx * 16) as f32;
            let sy = (ty * 16) as f32;
            if rx + num as f32 > sx
                && rx < sx + 16.0
                && ry + num2 as f32 > sy
                && ry < sy + 16.0
            {
                let honey = above.flags & tr_core::tile::FLAG_LIQUID_HONEY != 0;
                if honey {
                    return false;
                }
                return above.flags & tr_core::tile::FLAG_LIQUID_SHIMMER == 0;
            }
        }
    }
    false
}

/// The Chlorophyte Arrow's bounce (`HandleMovement` `:18556-18579`): on a
/// blocked move, `ai[1]++`; the FIRST bounce scales the damage ×0.66
/// (`(int)((float)damage * 0.66f)`), the FOURTH kills; the velocity
/// reverses (`0f - lastVelocity`), then `FindTargetWithLineOfSight`
/// (default range 800, `:46448-46475`) retargets: the C# instance call
/// passes `this` as targeter, so the static scan skips NPCs with
/// `localNPCImmunity[i] != 0` (`:46461-46464`) — the port threads the slot's
/// `immune` row for that. The aim leads ABOVE the
/// NPC's centre by `-UnitY * Lerp(h*0.1, h*0.5, GetLerpValue(0, 300,
/// dist, clamped))` — the near target gets the low lead, the far one the
/// high — normalized (`SafeNormalize(-UnitY)`) to the reversed speed.
/// A free move integrates normally.
fn chlorophyte_move(p: &mut Projectile, world: &World, npcs: &[Npc], immune: &[i32]) {
    if !p.tile_collide {
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        return;
    }
    let last = p.vel;
    let hit_x = crate::player::collides_rect(world, p.pos.x + last.x, p.pos.y, p.w, p.h);
    let hit_y = crate::player::collides_rect(world, p.pos.x, p.pos.y + last.y, p.w, p.h);
    if !hit_x && !hit_y {
        // S1-P-i57 — the unblocked move rides `:20462`'s wet swap
        // (`wet_velocity`: the `:17626-17669` drag while wet).
        let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
        p.pos += wet_disp;
        return;
    }
    // `:18558-18567` — the bounce counter, the first-bounce damage cut,
    // the 4-bounce kill.
    p.ai[1] += 1.0;
    if p.ai[1] == 1.0 {
        p.damage = (p.damage as f32 * 0.66) as i32;
    }
    if p.ai[1] >= 4.0 {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return;
    }
    // S1-P-i57 swap point 3 (the bounce half) — the C# wet arm (`:17626-
    // 17669`) computes `wetVelocity` from the POST-`TileCollision` velocity
    // BEFORE the `:18568-18578` bounce chain rewrites it, so the capture
    // happens HERE (the pre-reversal slot state; `wet_velocity` also applies
    // the collision rewrite the port's probe stands in for). The dry arm
    // integrates the post-bounce velocity below (`:20466`).
    let wet_step = crate::projectile_wet::wet_velocity_mut(p, world);
    // `:18568-18569` — the full reversal (the C# writes `0f - last`, not
    // a per-axis conditional — both axes flip unconditionally).
    p.vel = -last;
    // `:18570-18578` — the retarget. The port's blocked-axis probe stands
    // in for `TileCollision`'s velocity rewrite, so `last` is the
    // pre-collision velocity (the same stand-in the movement arms use).
    let target = crate::projectile::find_target_with_line_of_sight_pub(
        world, npcs, p.pos, p.w, p.h, 800.0, immune,
    );
    if target != -1 {
        let n = &npcs[target as usize];
        let (nw, nh) = n.size();
        let nc = Vec2::new(n.x + nw * 0.5, n.y + nh * 0.5);
        let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5);
        let t = center.distance(nc);
        // `Utils.GetLerpValue(0f, 300f, t)` (`:18575`) — the C# omits the
        // optional `clamped` argument and it defaults to FALSE
        // (`Utils.cs:315`), so the ramp is the RAW `(t - 0) / (300 - 0)`
        // and keeps growing past 300 px (up to ~1.17× the NPC height at
        // the 800-px LOS range). F1-S1 W5: the port used the clamped
        // helper and capped the lead at 0.5× height.
        let lerp = t / 300.0;
        let lead = nh * 0.1 + (nh * 0.5 - nh * 0.1) * lerp;
        let aim = nc + Vec2::new(0.0, -lead) - center;
        let speed = p.vel.length();
        // `SafeNormalize(-Vector2.UnitY)` — a zero aim falls back to up.
        let dir = if aim.length() > 0.0 {
            aim / aim.length()
        } else {
            Vec2::new(0.0, -1.0)
        };
        p.vel = dir * speed;
        // `Projectile.cs:18577` — a successful bounce retarget flags the net
        // update so the client sees the new velocity (`a07-arrows-01-3`).
        p.net_update = true;
    }
    // `UpdatePosition(wetVelocity)` (`:19878` → `:20454-20467`) runs
    // UNCONDITIONALLY after the collision chain: `base.wet ? wetVelocity :
    // velocity` (`:20460-20467`). The DRY arm (`:20466`) integrates
    // `base.velocity` — the POST-bounce reversed/retargeted velocity, so
    // the bounce tick steps the NEW direction immediately. The WET arm
    // (`:20462`) integrates the PRE-bounce capture taken above (the
    // `:17626-17669` dragged `wetVelocity` — the chain's reversal never
    // feeds it; only the aiStyle-15 flail refreshes it, `:44488-44491`).
    p.pos += if p.wet { wet_step } else { p.vel };
}

// ---------------------------------------------------------------------------
// StatusNPC — the hit-time debuffs (`Projectile.cs:11107-11665`)
// ---------------------------------------------------------------------------

/// `new AI_001_Features(ai[2]).PhoenixQuivered` (`Projectile.cs:270-280`):
/// bit 2 of the `FloatIntUnion` read of `ai[2]`. The 6181 producer is
/// `ApplyHarpyCharm` (`projectile_harpy_charm::apply_harpy_charm`).
fn phoenix_quivered(p: &Projectile) -> bool {
    crate::projectile_harpy_charm::bits(p) & crate::projectile_harpy_charm::PHOENIX_QUIVERED != 0
}

/// The `Main.player[owner]` half of `StatusNPC` (`Projectile.cs:11107`): the
/// accessory/set flags the C# reads off the owning player on EVERY hit.
/// `Player.frostBurn` (`ArmorSetBonuses.cs:271`), `Player.catalystBand`
/// (`Player.cs:14711`) and `Player.accPoisonBarb` (`Player.cs:1226`, the
/// Poison Barb 6165) are all ported fields; the live damage path fills
/// `acc_poison_barb` + `catalyst_band` + `frost_burn` are all wired by the
/// live callers (`projectile.rs::damage_pve` and the boxed walk build the
/// snapshot from `Main.player[owner]`; the 283 spread walk too) — the arm
/// below is live against C# `:11456-11459`.
/// `Projectile.noEnchantments` (`Projectile.cs:445`) and `npcProj` are
/// enforced at [`status_npc_projectile_flags`] via
/// `set_defaults_no_enchantments(p.kind)` (the kind set 480/1121/1131/1132,
/// `SetDefaults` the only writer) and `p.hostile`.
#[derive(Clone, Copy, Default)]
pub(crate) struct PlayerHitFlags {
    /// `Player.accPoisonBarb` (`Projectile.cs:11114`) — buff 20, 1/100.
    pub acc_poison_barb: bool,
    /// `Player.catalystBand` (`Projectile.cs:11123`) — buff 398/300.
    pub catalyst_band: bool,
    /// `Player.frostBurn` (`Projectile.cs:11456`) — buff 324 for
    /// `60 * Next(5, 15)`.
    pub frost_burn: bool,
    /// `Player.meleeEnchant` (`Projectile.cs:11128`) — the flask imbue 0..8.
    pub melee_enchant: u8,
    /// `Player.magmaStone` (`Projectile.cs:11460`) — OnFire3 323 on melee hits.
    pub magma_stone: bool,
    /// `Player.setHuntressT2` (`Projectile.cs:11371`) — the 694-696 Oiled arm.
    pub set_huntress_t2: bool,
}

impl PlayerHitFlags {
    /// The all-false snapshot: a hit whose owner is not the local player (or
    /// whose player slice is missing) draws none of the three heads.
    pub(crate) const NONE: Self = Self {
        acc_poison_barb: false,
        catalyst_band: false,
        frost_burn: false,
        melee_enchant: 0,
        magma_stone: false,
        set_huntress_t2: false,
    };
}

/// `StatusNPC`'s projectile-level head (`Projectile.cs:11107-11127`, the
/// F2-S1 W5 arm): `aiStyle == 1 && PhoenixQuivered` applies Hellfire
/// (323) for 300 ticks on EVERY hit, above the per-type chain. The port
/// dispatches `StatusNPC` for every landed projectile, so the aiStyle
/// gate is read from the row (the C# `this.aiStyle`). Draw-free.
/// Then [`status_npc`]'s per-type chain runs in the C# order.
pub(crate) fn status_npc_projectile(p: &Projectile, npc: &mut Npc, rng: &mut dyn DropRng) {
    status_npc_projectile_flags(p, npc, rng, PlayerHitFlags::NONE, false, None);
}

/// [`status_npc_projectile`] with the owner's flags threaded (the C#
/// `Main.player[owner]`): the `accPoisonBarb` roll, the `catalystBand` 398
/// and — inside the type chain, after the 495 arm — `frostBurn`'s 324.
/// The three enchantment arms also carry the projectile-level conjunctions
/// of C# `:11114`/`:11123`/`:11456`: `!npcProj` (the port's `p.hostile`)
/// and `!noEnchantments` (`crate::projectile::set_defaults_no_enchantments`,
/// the kind set 480/1121/1131/1132).
///
/// RNG: the poison `Next(100)` is drawn FIRST (`:11118`), before the 495
/// `Next(120, 300)` and the `frostBurn` `Next(5, 15)` — the C# order.
///
/// A04-0091/A04-0092: `remix_world` is `Main.remixWorld` (the 15/954/979
/// arms pick 323/323/324 off it) and `whip_tip` is the 1104 Slime Whip's
/// collision tip (`WhipPointsForCollision[^1]` from `FillWhipControlPoints(..,
/// getActualCollisionPoints: true)`), both supplied by the live callers.
#[allow(clippy::too_many_arguments)]
pub(crate) fn status_npc_projectile_flags(
    p: &Projectile,
    npc: &mut Npc,
    rng: &mut dyn DropRng,
    flags: PlayerHitFlags,
    remix_world: bool,
    whip_tip: Option<Vec2>,
) {
    if crate::projectile::proj_data(p.kind).map_or(0, |d| d.ai_style) == 1 && phoenix_quivered(p) {
        npc.buffs.add_buff(323, 300);
    }
    // `!npcProj && !noEnchantments` (`:11114`/`:11123`/`:11456`).
    let enchant_ok =
        !p.hostile && !crate::projectile::set_defaults_no_enchantments(p.kind);
    // `:11114-11121` — `arrow && !npcProj && Main.player[owner].accPoisonBarb
    // && !noEnchantments`: `int num = 100; if (Main.rand.Next(100) < num)`
    // AddBuff(20, 90). The roll is unconditional (it always lands, the num
    // equals the roll's span), so the DRAW is the part that must ride the
    // pass stream.
    if p.arrow && enchant_ok && flags.acc_poison_barb {
        let num = 100;
        if rng.next_range(0, 100) < num {
            npc.buffs.add_buff(20, 90);
        }
    }
    // `:11123-11127` — `!npcProj && catalystBand && !noEnchantments`:
    // AddBuff(398, 300) — no roll.
    if enchant_ok && flags.catalyst_band {
        npc.buffs.add_buff(398, 300);
    }
    status_npc_flags(
        Some(p),
        p.kind,
        npc,
        rng,
        if enchant_ok { flags } else { PlayerHitFlags::NONE },
        remix_world,
        whip_tip,
    );
}

/// The arrow-family arms of `StatusNPC`, in the C#'s own statement order.
/// Called from `damage_pve`'s landed block at the `StatusNPC(victimIndex)`
/// site (`:13561`) — AFTER the strike, BEFORE the penetrate decrement.
/// Only the arms whose kinds the port rows are ported; the per-hit accessory
/// heads ride [`PlayerHitFlags`] (`accPoisonBarb` `:11114`, `catalystBand`
/// `:11123`, `frostBurn` `:11456`), and the `meleeEnchant` `:11128` /
/// `magmaStone` `:11460` chains are melee-only — they never fire for an arrow
/// (`this.melee` false) and are skipped by construction.
///
/// RNG draws, in order (all on the caller's `UpdateProjectiles` stream):
/// 1. 495 Shadowflame: `Next(120, 300)` — the ShadowFlame duration
///    (`:11398`).
/// 2. 2 FlameArrow: `Next(3)` — the 1/3 OnFire roll (`:11490`).
/// 3. 172 Frostburn: `Next(3)` — the 1/3 Frostburn roll (`:11496`).
///    NOTE the C# shape: the 172 test OPENS an else-if chain (`:11494-
///    11664`) whose later arms include 103/278/282 — so for those three
///    kinds the 172/15/253/… tests all evaluate FALSE without drawing,
///    and their own arm's fixed-duration AddBuff runs draw-free.
/// 4. 282 Venom: no draw (the fixed 600/120 pair, `:11613-11617`).
/// The flame arrow's roll is INDEPENDENT of the 172 chain (a separate
/// `if`, `:11490`), so a FlameArrow hit draws `Next(3)` once; a Frostburn
/// hit draws `Next(3)` once; Cursed/Ichor/Venom hits draw nothing.
///
/// The owner-flag arms (the [`PlayerHitFlags`] snapshot) add, in position:
/// the `accPoisonBarb` `Next(100)` BEFORE the 495 arm (`:11118`) and the
/// `frostBurn` `Next(5, 15)` between the 495 and flame arms (`:11458`).
pub(crate) fn status_npc(kind: u16, npc: &mut Npc, rng: &mut dyn DropRng) {
    status_npc_flags(None, kind, npc, rng, PlayerHitFlags::NONE, false, None);
}

/// [`status_npc`] with the projectile (`p`, when a live shot drives the hit)
/// and the owner flags: arms the full `StatusNPC` per-type chain
/// (`Projectile.cs:11128-11664`) in the C#'s statement order, keeping every
/// `Next` draw on the caller's stream. Kinds whose arms live in sibling
/// helpers (`54`/`598`/`636`/`971`/`975`/`614` in `thrown_on_hit`,
/// `287`/`285`/`104`/`279`/`283` in
/// `bullet_on_hit_debuffs`, `476`/`379`/`390-392`/`611`/`612`/`953`/`978` in
/// `special_bullet_status_npc`, `482` in `clinger_staff_status_npc`,
/// `267` in the dart match, the flares, and the whip `ApplyWhipDebuffs`)
/// are skipped here so each arm fires once. A04-0059: the 669 Ale, 478-480
/// darts and 399-402 Molotov rolls now run here at their C# positions above
/// the frostBurn arm (`:11251-11254`, `:11420-11427`, `:11444-11447`).
/// A04-0091/A04-0092: `remix_world` switches the 15/954/979 arms to
/// 323/323/324 (`Main.remixWorld`); `whip_tip` is the 1104 tip point.
#[allow(clippy::too_many_arguments)]
pub(crate) fn status_npc_flags(
    p: Option<&Projectile>,
    kind: u16,
    npc: &mut Npc,
    rng: &mut dyn DropRng,
    flags: PlayerHitFlags,
    remix_world: bool,
    whip_tip: Option<Vec2>,
) {
    let melee = p.is_some_and(|p| p.melee);
    let ranged = p.is_some_and(|p| p.ranged);
    let is_whip = tr_core::whip::is_whip(kind);
    let no_ench = crate::projectile::set_defaults_no_enchantments(kind);
    // `:11128-11160` — the flask `meleeEnchant` chain for `(melee ||
    // IsAWhip[type]) && !npcProj && meleeEnchant > 0 && !noEnchantments`.
    // Source order 1, 2, 3, 5, 6, 8, 4 (enchant 7 has no debuff arm).
    if (melee || is_whip) && !no_ench && flags.melee_enchant > 0 {
        let enc = flags.melee_enchant;
        if enc == 1 {
            npc.buffs.add_buff(70, 60 * rng.next_range(5, 10));
            npc.buffs.add_buff(395, 60);
        }
        if enc == 2 {
            npc.buffs.add_buff(39, 60 * rng.next_range(3, 7));
        }
        if enc == 3 {
            npc.buffs.add_buff(24, 60 * rng.next_range(3, 7));
        }
        if enc == 5 {
            npc.buffs.add_buff(69, 60 * rng.next_range(10, 20));
        }
        if enc == 6 {
            npc.buffs.add_buff(31, 60 * rng.next_range(1, 4));
        }
        if enc == 8 {
            npc.buffs.add_buff(20, 60 * rng.next_range(5, 10));
        }
        if enc == 4 {
            npc.buffs.add_buff(72, 120);
        }
    }
    // `:11161-11455` — the standalone per-type arms ABOVE the frostBurn arm.
    if kind == 1117 {
        npc.buffs.add_buff(323, 60 * rng.next_range(4, 8));
        npc.buffs.add_buff(399, 60 * rng.next_range(4, 8));
    }
    if kind == 1122 {
        npc.buffs.add_buff(400, 60 * rng.next_range(4, 8));
    }
    if kind == 1083 {
        npc.buffs.add_buff(30, 60 * rng.next_range(4, 7));
    }
    if kind == 1078 {
        npc.buffs.add_buff(24, rng.next_range(300, 600));
    }
    if kind == 114 {
        npc.buffs.add_buff(153, rng.next_range(300, 600));
    }
    if kind == 1026 {
        npc.buffs.add_buff(20, rng.next_range(300, 600));
    }
    if kind == 1104 {
        // `:11186-11201` — AddBuff(137, 180), then the whip-tip OnFire window
        // (A04-0091): `GetWhipSettings` → `num2 = (int)(timeToFlyOut / 3f) * 2`,
        // `num3 = 1`; when `!wet && ai[0] ∈ [num2-1, num2+1]` the collision
        // curve's last point's 50×50 centred rect (`Utils.CenteredRectangle`)
        // meets `nPC.Hitbox` → `AddBuff(24, 60 * Next(3, 6))`.
        npc.buffs.add_buff(137, 180);
        if let Some(p) = p {
            if let Some(settings) = p.whip_settings {
                let num2 = ((settings.time_fly_out / 3.0) as i32 * 2) as f32;
                if !p.wet && p.ai[0] >= num2 - 1.0 && p.ai[0] <= num2 + 1.0 {
                    if let Some(tip) = whip_tip {
                        // `Utils.CenteredRectangle(tip, (50, 50))` (`Utils.cs:961-964`).
                        let tip_rect = tr_core::whip::Rect::new(
                            (tip.x - 25.0) as i32,
                            (tip.y - 25.0) as i32,
                            50,
                            50,
                        );
                        let (nw, nh) = npc.size();
                        let hitbox = tr_core::whip::Rect::new(
                            npc.x as i32,
                            npc.y as i32,
                            nw as i32,
                            nh as i32,
                        );
                        if tip_rect.intersects(hitbox) {
                            npc.buffs.add_buff(24, 60 * rng.next_range(3, 6));
                        }
                    }
                }
            }
        }
    }
    if kind == 182 {
        npc.buffs.add_buff(375, 60 * rng.next_range(2, 5));
    }
    if kind == 190 {
        npc.buffs.add_buff(375, 60 * rng.next_range(4, 7));
    }
    if kind == 301 {
        npc.buffs.add_buff(36, 90);
    }
    if kind == 383 && rng.next_range(0, 3) == 0 {
        let d = rng.next_range(10, 21);
        npc.buffs.add_buff(31, 60 * ((d as f64) * 0.1) as i32);
    }
    // `:11218-11220` — the Golem fist (262): `Main.rand.Next(3) == 0` then
    // Confused (31) for `60 * (int)(Next(10, 21) * 0.1)` ticks (60–120).
    // The draw order is gate-then-duration, and the duration draw rides the
    // gate only.
    if kind == 262 && rng.next_range(0, 3) == 0 {
        let d = rng.next_range(10, 21);
        npc.buffs.add_buff(31, 60 * ((d as f64) * 0.1) as i32);
    }
    // `:11222-11224` — the harpoon (23): Poisoned (30) for
    // `60 * Next(8, 13)` ticks on EVERY hit.
    if kind == 23 {
        npc.buffs.add_buff(30, 60 * rng.next_range(8, 13));
    }
    if kind == 320 {
        npc.buffs.add_buff(30, 60 * rng.next_range(3, 6));
    }
    if kind == 195 {
        npc.buffs.add_buff(70, 60 * rng.next_range(5, 11));
    }
    if kind == 119 {
        npc.buffs.add_buff(324, 240);
    }
    if kind == 309 {
        npc.buffs.add_buff(324, 300);
    }
    if kind == 359 {
        npc.buffs.add_buff(324, 420);
    }
    if kind == 1097 {
        // `:11246-11250` — `ai[1] > 0f ? 323 : 24`, `Next(300, 600)`.
        let buff = if p.is_some_and(|p| p.ai[1] > 0.0) { 323 } else { 24 };
        npc.buffs.add_buff(buff, rng.next_range(300, 600));
    }
    // `:11251-11254` — 669 Ale: 1/20 Confused (31) for `60 * Next(2, 6)`
    // (the Next(20) gate draws first, the duration only on a hit). A04-0059:
    // the C# arm sits above `ApplyWhipDebuffs` and the frostBurn arm.
    if kind == 669 && rng.next_range(0, 20) == 0 {
        npc.buffs.add_buff(31, 60 * rng.next_range(2, 6));
    }
    if kind == 664 && rng.next_range(0, 3) == 0 {
        npc.buffs.add_buff(24, 60 * rng.next_range(3, 6));
    }
    if kind == 666 && rng.next_range(0, 2) == 0 {
        npc.buffs.add_buff(323, 60 * rng.next_range(3, 9));
    }
    if kind == 668 && rng.next_range(0, 3) != 0 {
        npc.buffs.add_buff(323, 60 * rng.next_range(6, 9));
    }
    if kind == 567 || kind == 568 {
        npc.buffs.add_buff(20, 60 * rng.next_range(5, 11));
    }
    if kind == 711 {
        npc.buffs.add_buff(203, 600);
    }
    if kind == 706 {
        npc.buffs.add_buff(323, 480);
    }
    if kind == 585 {
        npc.buffs.add_buff(153, 60 * rng.next_range(5, 11));
    }
    if kind == 583 {
        npc.buffs.add_buff(20, 60 * rng.next_range(3, 6));
    }
    if kind == 524 {
        npc.buffs.add_buff(69, 60 * rng.next_range(3, 8));
    }
    if kind == 954 && rng.next_range(0, 2) == 0 {
        // `:11328-11343` — `num5 = 24`, `Main.remixWorld` → 323 (A04-0092).
        let num5 = if remix_world { 323 } else { 24 };
        if rng.next_range(0, 3) == 0 {
            npc.buffs.add_buff(num5, rng.next_range(60, 240));
        } else {
            npc.buffs.add_buff(num5, rng.next_range(60, 120));
        }
    }
    if kind == 504 && rng.next_range(0, 2) == 0 {
        if rng.next_range(0, 3) == 0 {
            npc.buffs.add_buff(323, rng.next_range(60, 240));
        } else {
            npc.buffs.add_buff(323, rng.next_range(60, 120));
        }
    }
    if kind == 979 && rng.next_range(0, 2) == 0 {
        // `:11355-11370` — `num6 = 44`, `Main.remixWorld` → 324 (A04-0092).
        let num6 = if remix_world { 324 } else { 44 };
        if rng.next_range(0, 3) == 0 {
            npc.buffs.add_buff(num6, rng.next_range(60, 240));
        } else {
            npc.buffs.add_buff(num6, rng.next_range(60, 120));
        }
    }
    if matches!(kind, 694 | 695 | 696) && flags.set_huntress_t2 {
        npc.buffs.add_buff(204, rng.next_range(8, 18) * 30);
    }
    // `:11375-11382` — the Cascade yoyo (545) and Cascade explosion (1125):
    // 1/3 OnFire (24) for `Next(60, 240)` (two independent `if`s).
    if kind == CASCADE_YOYO && rng.next_range(0, 3) == 0 {
        npc.buffs.add_buff(24, rng.next_range(60, 240));
    }
    if kind == CASCADE_EXPLOSION && rng.next_range(0, 3) == 0 {
        npc.buffs.add_buff(24, rng.next_range(60, 240));
    }
    // `:11383-11395` — the yoyos.
    if kind == 553 {
        npc.buffs.add_buff(323, rng.next_range(180, 480));
    }
    if kind == 549 {
        npc.buffs.add_buff(70, 120);
    }
    if kind == 552 && rng.next_range(0, 3) != 0 {
        npc.buffs.add_buff(324, rng.next_range(120, 320));
    }
    // `:11396-11399` — the Shadowflame Arrow: ShadowFlame (153) for
    // `Next(120, 300)` ticks.
    if kind == SHADOWFLAME_ARROW {
        let time = rng.next_range(120, 300);
        npc.buffs.add_buff(153, time);
    }
    if kind == 497 {
        npc.buffs.add_buff(153, rng.next_range(60, 180));
    }
    if kind == 496 {
        npc.buffs.add_buff(153, rng.next_range(240, 480));
    }
    if kind == 46 {
        npc.buffs.add_buff(153, rng.next_range(240, 300));
    }
    if kind == 523 {
        npc.buffs.add_buff(20, 60 * rng.next_range(10, 30));
    }
    if kind == 374 {
        npc.buffs.add_buff(20, 60 * rng.next_range(4, 7));
    }
    if kind == 376 {
        npc.buffs.add_buff(24, 60 * rng.next_range(3, 7));
    }
    // `:11420-11427` — 478/480 Cursed Flames (39) `60 * Next(3, 7)` and
    // 479 Ichor (69) `60 * Next(7, 15)`. A04-0059: the C# arms sit above the
    // frostBurn arm (`:11456-11458`).
    if kind == 478 || kind == 480 {
        let t = 60 * rng.next_range(3, 7);
        npc.buffs.add_buff(39, t);
    }
    if kind == 479 {
        let t = 60 * rng.next_range(7, 15);
        npc.buffs.add_buff(69, t);
    }
    // `:11444-11447` — 399 Molotov + 400-402 Greek fires: OnFire (24)
    // `60 * Next(3, 7)`, also above frostBurn (A04-0059).
    if kind == 399 || (400..=402).contains(&kind) {
        npc.buffs.add_buff(24, 60 * rng.next_range(3, 7));
    }
    if (1107..=1109).contains(&kind) {
        npc.buffs.add_buff(323, 60 * rng.next_range(3, 7));
    }
    if kind == 295 || kind == 296 {
        npc.buffs.add_buff(323, 60 * rng.next_range(8, 16));
    }
    // `:11456-11459` — `(melee || ranged) && !npcProj && frostBurn &&
    // !noEnchantments`: AddBuff(324, 60 * Main.rand.Next(5, 15)).
    if (melee || ranged) && !no_ench && flags.frost_burn {
        let time = 60 * rng.next_range(5, 15);
        npc.buffs.add_buff(324, time);
    }
    // `:11460-11474` — `melee && magmaStone && !noEnchantments`: OnFire3 323
    // always; the 1/7 roll picks 360, else the 1/3 roll picks 120 vs 60.
    if melee && !no_ench && flags.magma_stone {
        if rng.next_range(0, 7) == 0 {
            npc.buffs.add_buff(323, 360);
        } else if rng.next_range(0, 3) == 0 {
            npc.buffs.add_buff(323, 120);
        } else {
            npc.buffs.add_buff(323, 60);
        }
    }
    // `:11490-11493` — the FlameArrow (2, the Flaming Arrow item's shot
    // and the Molten Fury/Molten Quiver conversion): 1/3 OnFire (24) 180.
    if kind == FLAME_ARROW && rng.next_range(0, 3) == 0 {
        npc.buffs.add_buff(24, 180);
    }
    // `:11494-11664` — the else-if chain. The ported arms (the kinds served
    // by the sibling helpers are not chain members here):
    if kind == FROSTBURN_ARROW {
        // `:11494-11500` — 1/3 Frostburn (44) 180.
        if rng.next_range(0, 3) == 0 {
            npc.buffs.add_buff(44, 180);
        }
    } else if kind == 15 {
        // `:11501-11512` — `num7 = 24`, `Main.remixWorld` → 323 (A04-0092).
        let num7 = if remix_world { 323 } else { 24 };
        if rng.next_range(0, 2) == 0 {
            npc.buffs.add_buff(num7, 300);
        }
    } else if kind == 253 {
        npc.buffs.add_buff(324, 480);
    } else if kind == 19 {
        if rng.next_range(0, 2) == 0 {
            npc.buffs.add_buff(24, 360);
        }
    } else if kind == 113 {
        if rng.next_range(0, 2) == 0 {
            npc.buffs.add_buff(44, 180);
        }
    } else if kind == 33 {
        if rng.next_range(0, 2) == 0 {
            npc.buffs.add_buff(20, 420);
        }
    } else if kind == 976 {
        if rng.next_range(0, 4) == 0 {
            npc.buffs.add_buff(20, 420);
        }
    } else if kind == 34 {
        // `:11545-11551` — Flamelash: 1/2 OnFire 24 for `Next(240, 480)`.
        if rng.next_range(0, 2) == 0 {
            npc.buffs.add_buff(24, rng.next_range(240, 480));
        }
    } else if kind == 948 {
        // `:11552-11558` — Flaming Mace: 1/6 OnFire 24 for `60 * Next(2, 4)`.
        if rng.next_range(0, 6) == 0 {
            npc.buffs.add_buff(24, 60 * rng.next_range(2, 4));
        }
    } else if kind == 35 {
        // `:11559-11565` — Sunfury: 1/2 OnFire 24, 300.
        if rng.next_range(0, 2) == 0 {
            npc.buffs.add_buff(24, 300);
        }
    } else if kind == 63 {
        // `:11584-11590` — Dao of Pow: `Next(5) != 0` → Confused 31 for
        // `60 * Next(2, 5)`.
        if rng.next_range(0, 5) != 0 {
            npc.buffs.add_buff(31, 60 * rng.next_range(2, 5));
        }
    } else if kind == 85 {
        // `:11591-11595` — `ai[0] == 1f ? 324 : 323`, 1200.
        let buff = if p.is_some_and(|p| p.ai[0] == 1.0) { 324 } else { 323 };
        npc.buffs.add_buff(buff, 1200);
    } else if kind == 1106 {
        // `:11596-11600` — Foxsparks' Flames: `velocity.Length() > 10f ?
        // 323 : 24`, 300.
        let fast = p.is_some_and(|p| p.vel.length() > 10.0);
        npc.buffs.add_buff(if fast { 323 } else { 24 }, 300);
    } else if kind == 188 {
        // `:11601-11604` — Flames Trap: Hellfire 323, 1200.
        npc.buffs.add_buff(323, 1200);
    } else if kind == CURSED_ARROW || kind == CURSED_FLAME_FRIENDLY {
        // `:11605-11608` — the 95/103/104/482 group: CursedInferno (39)
        // 420, unconditional. A04-0036 / Projectile.cs:11605: 95 (Cursed
        // Flame Friendly) shares the arm; 104/482 live in sibling helpers.
        npc.buffs.add_buff(39, 420);
    } else if kind == ICHOR_ARROW || kind == GOLDEN_SHOWER {
        // `:11609-11612` — the 278/279/280 group: Ichor (69) 600.
        // A04-0036 / Projectile.cs:11609: 280 (Golden Shower) shares the arm.
        npc.buffs.add_buff(69, 600);
    } else if kind == VENOM_ARROW {
        // `:11613-11617` — the 282/283 group: Venom (70) 600 AND
        // PotentAcid (395) 120.
        npc.buffs.add_buff(70, 600);
        npc.buffs.add_buff(395, 120);
    }
    // `:11629-11631` — 1053 OnFire 24, 300. (The flares 163/310/1008/1009/
    // 1010/1011 are handled by the flare block in `projectile.rs`.)
    if kind == 1053 {
        npc.buffs.add_buff(24, 300);
    }
    // `:11637-11664` — the tail else-if chain after the 1009 arm.
    if kind == 98 {
        npc.buffs.add_buff(20, 600);
    } else if kind == 184 {
        npc.buffs.add_buff(20, 900);
    } else if kind == 980 {
        npc.buffs.add_buff(70, 300);
    } else if kind == 265 {
        npc.buffs.add_buff(20, 1800);
    } else if kind == 355 {
        npc.buffs.add_buff(70, 1800);
    } else if kind == 1103 {
        npc.buffs.add_buff(137, 180);
    } else if kind == 1127 {
        npc.buffs.add_buff(397, 300);
    }
    // The wooden/unholy/jester/holy/hellfire/bone/frost/chlorophyte/bee/
    // shimmer arrows have NO StatusNPC arm — their effects are the pierce
    // counts (rows), the death spawns (below) and the flight quirks.
}

/// `Damage_PVE_Inner`'s Hellfire clamp (`Projectile.cs:13213-13216`):
/// `if (type == 41 && timeLeft > 1) timeLeft = 1` — the FIRST landed hit
/// arms the arrow to die at the next lifetime decrement, which fires the
/// Kill() blast. Runs BEFORE the strike (the C# site sits above the
/// `StrikeNPC` call at `:13630`).
pub(crate) fn hellfire_hit_clamp(p: &mut Projectile) {
    if p.kind == HELLFIRE_ARROW && p.time_left > 1 {
        p.time_left = 1;
    }
}

// ---------------------------------------------------------------------------
// Kill() — the death spawns
// ---------------------------------------------------------------------------

/// The Holy Arrow's `Kill()` arm (`Projectile.cs:76763-76802`): the star
/// spawn. Returns the spawn request `(x, y, vx, vy, damage, ai0, ai1)`
/// for the pool to resolve through `spawn_with_data_ai_owned` (the slot
/// array is the pool's). `None` for every other kind.
///
/// The C# block (`:76774-76801`): `x = position.X + Next(-400, 400)`,
/// `y = position.Y - Next(600, 900)`; the velocity aims from (x, y) at
/// the arrow's CENTRE (`position + width/2, position + height/2`),
/// normalized to 22 (`22f / sqrt(dx² + dy²)`); the star's damage is the
/// arrow's `damage / 3` (integer division, `:76786-76790`); `ai[1] =
/// position.Y` (the tile-collision floor, `:76794`) and `ai[0] = 1f` (the
/// "spawned by a Holy Arrow" marker, `:76795` — the star's OWN death
/// re-spawn `:76774` gates on `ai[0] > 0` for kind 92, so a Holy star
/// chains ONE more star at full star damage).
///
/// RNG: the 10-dust + 3-gore burst (`:76765-76773`) precedes these 2
/// positional draws on the same stream — the dust is the death-dust lane's
/// 91/92 arm and the 3 gores are `gore_death_arms`'s 91/92 arm
/// (`projectile_gore_i::falling_star_kill_gores`) — then `Next(-400, 400)`
/// then `Next(600, 900)` (`:76776-76777`). The `SoundID.Item10` cue is the
/// sound skip.
pub(crate) fn holy_arrow_kill(
    p: &Projectile,
    rng: &mut dyn DropRng,
    local_owner: u8,
) -> Option<(f32, f32, f32, f32, i32, f32, f32)> {
    if p.kind != HOLY_ARROW {
        return None;
    }
    // `:76774` — `(type == 91 || ...) && owner == Main.myPlayer`: the spawn
    // (and its 2 positional draws) only for the local owner; the dust and
    // the 3 gores are the dust/gore lanes' (`:76765-76773`).
    if p.owner != local_owner {
        return None;
    }
    let x = p.pos.x + rng.next_range(-400, 400) as f32;
    let y = p.pos.y - rng.next_range(600, 900) as f32;
    // `:76779-76780` — `width / 2` / `height / 2` are C# INTEGER halves.
    let mut dx = p.pos.x + ((p.w as i32) / 2) as f32 - x;
    let mut dy = p.pos.y + ((p.h as i32) / 2) as f32 - y;
    let scale = 22.0 / (dx * dx + dy * dy).sqrt();
    dx *= scale;
    dy *= scale;
    let damage = p.damage / 3;
    Some((x, y, dx, dy, damage, 1.0, p.pos.y))
}

/// The falling star's OWN `Kill()` re-spawn (`Projectile.cs:76774`,
/// the `type == 92 && ai[0] > 0f` spawn gate inside the 91/92 arm): the
/// same spawn shape as the Holy Arrow's but at FULL damage (`num673 =
/// this.damage`, no /3, `:76786-76790`) and NO `ai[0] = 1` write (`:76799`
/// sets only `ai[1]`) — so the chain is exactly two stars deep. The
/// dust+gore burst (`:76765-76773`) precedes on the dust/gore lanes for
/// EVERY 92 death (even `ai[0] <= 0`); the spawn adds the same 2 positional
/// draws.
pub(crate) fn falling_star_kill(
    p: &Projectile,
    rng: &mut dyn DropRng,
    local_owner: u8,
) -> Option<(f32, f32, f32, f32, i32, f32, f32)> {
    if p.kind != FALLING_STAR {
        return None;
    }
    // `:76774` — `(type == 92 && ai[0] > 0f) && owner == Main.myPlayer`.
    if p.ai[0] <= 0.0 || p.owner != local_owner {
        return None;
    }
    let x = p.pos.x + rng.next_range(-400, 400) as f32;
    let y = p.pos.y - rng.next_range(600, 900) as f32;
    // `:76779-76780` — C# integer `width / 2` / `height / 2` (19 / 2 = 9).
    let mut dx = p.pos.x + ((p.w as i32) / 2) as f32 - x;
    let mut dy = p.pos.y + ((p.h as i32) / 2) as f32 - y;
    let scale = 22.0 / (dx * dx + dy * dy).sqrt();
    dx *= scale;
    dy *= scale;
    Some((x, y, dx, dy, p.damage, 0.0, p.pos.y))
}

/// The Hellfire Arrow's `Kill()` blast resize (`Projectile.cs:77986-
/// 77996`): `penetrate = -1`, the box grows to 64×64 centred on the old
/// centre, then `Damage()` runs through the resized box (the pool's
/// `damage_pve_boxed` seam, the gem-bolt AoE precedent). Returns `true`
/// when the resize fired so the pool runs the box walk. The dust/gore
/// burst (`:77962-77985`, 2× `Next(61, 64)` gore types + the NewGore
/// kicks) runs at the death-dust `41` arm and `kill41_gores` (the C#
/// order: dust → gores → resize → `Damage()`); the `SoundID.Item14` cue is
/// the documented skip. The C# gates the resize on `owner == Main.myPlayer`
/// — the live path is the owner-gated `41` arm of `gore_death_arms`; this
/// helper stays as the direct test seam (same maths).
#[allow(dead_code)]
pub(crate) fn hellfire_kill_resize(p: &mut Projectile) -> bool {
    if p.kind != HELLFIRE_ARROW {
        return false;
    }
    let cx = p.pos.x + p.w * 0.5;
    let cy = p.pos.y + p.h * 0.5;
    p.penetrate = -1;
    p.w = 64.0;
    p.h = 64.0;
    p.pos = Vec2::new(cx - 32.0, cy - 32.0);
    true
}

/// One bee of the Bee Arrow's death swarm — the spawn request the pool
/// resolves. `(kind, x, y, vx, vy, damage, kb, penetrate)`.
pub(crate) struct BeeSpawn {
    pub kind: u16,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
    pub kb: f32,
}

/// The Bee Arrow's `Kill()` swarm (`Projectile.cs:78072-78097`): 6 bee
/// slots, the odd-indexed ones spawn only on `Next(3) == 0`; each bee
/// spawns at `position - normalize(oldVelocity)*8 * i` (the trail behind
/// the arrow), velocity `Next(-35,36)*0.01 + oldVelocity/6` per axis,
/// kind `beeType()` (the strong-bee coin flip), damage
/// `beeDamage(damage/3)`, knockback `beeKB(0f)`; the pool writes
/// `penetrate = 2` after the spawn (`:78093`).
///
/// RNG per spawned bee, in the C#'s named-argument evaluation order
/// (`:78090` — SpeedX, SpeedY, then Type, Damage, KnockBack): the odd
/// gate `Next(3)` FIRST (only for i = 1/3/5), then `Next(-35,36)` ×2
/// (the velocity jitters), then `beeType`'s `Next(2)` (only when
/// `strongBees`, `Player.cs:12495`), then `beeDamage`'s `Next(1,4)` or
/// `Next(2)` (`:12508`/`:12510`).
///
/// `old_velocity` is the slot's velocity at the START of the update tick
/// (`base.oldVelocity = base.velocity`, `:16776`) — the pool passes it.
pub(crate) fn bee_arrow_kill(
    p: &Projectile,
    old_velocity: Vec2,
    strong_bees: bool,
    rng: &mut dyn DropRng,
    out: &mut Vec<BeeSpawn>,
    local_owner: u8,
) {
    if p.kind != BEE_ARROW {
        return;
    }
    // `:78074` — the whole 469 swarm (odd gates, draws and spawns) sits
    // inside `if (owner == Main.myPlayer)`.
    if p.owner != local_owner {
        return;
    }
    let mut lead = old_velocity;
    let len = lead.length();
    if len > 0.0 {
        lead /= len;
    }
    lead *= 8.0;
    for i in 0..6 {
        // `:78079` — `num825 % 2 != 1 || Main.rand.Next(3) == 0`: the
        // even indices always spawn (no draw), the odd ones roll.
        if i % 2 == 1 && rng.next_range(0, 3) != 0 {
            continue;
        }
        let pos = p.pos - lead * i as f32;
        let vx = rng.next_range(-35, 36) as f32 * 0.01 + old_velocity.x / 6.0;
        let vy = rng.next_range(-35, 36) as f32 * 0.01 + old_velocity.y / 6.0;
        // `Player.beeType` (`Player.cs:12493-12502`).
        let strong = strong_bees && rng.next_range(0, 2) == 0;
        let kind = if strong { GIANT_BEE } else { BEE };
        // `Player.beeDamage(this.damage / 3)` (`:12504-12511`) — the
        // integer /3 BEFORE the bee roll.
        let base = p.damage / 3;
        let damage = if strong {
            base + rng.next_range(1, 4)
        } else {
            base + rng.next_range(0, 2)
        };
        // `Player.beeKB(0f)` (`:12513-12520`): strong → 0.5, plain → 0.
        let kb = if strong { 0.5 } else { 0.0 };
        out.push(BeeSpawn { kind, x: pos.x, y: pos.y, vx, vy, damage, kb });
    }
}

/// `AI()`'s aiStyle-5 block for the falling star 92 (`Projectile.cs:
/// 24020-24303`): the `position.Y > ai[1]` tile-collision arm (`:24048-
/// 24054`), the alpha pulse (`:24118-24135` — the generic else arm: the
/// localAI[0] latch, `alpha += (int)(25 * localAI[0])` with the 200/0
/// bounce), the spin (`:24142` — `rotation += (|vx|+|vy|) * 0.01 *
/// direction`), the light 0.9 (`:24249`). The star's `soundDelay` arm
/// (`:24071-24075`, `20 + Next(40)`) is ported (S1-E-21h d75): the re-arm
/// roll rides the arm's rng seam, the Item9 cue queues draw-free.
/// W4-g63: the 1/10 dust + 1/20 gore gates (`:24250-24257`) are RE-ARMED
/// on the live pool (the `type == 92` arm runs them EVERY tick — the
/// `||` right operand is always true for the 92). PP1: the gore half is
/// now the live `projectile_gore_a::ai_style2_gore` call (one gate, the
/// dust half never duplicates it).
pub(crate) fn falling_star_step(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    // PP1: the `:24254-24257` gore half. `None` keeps the four
    // gate/type/NewGore draws on the stream (the scratch-pool convention), so
    // a missing live pool never desyncs the RNG.
    gore: Option<&mut tr_core::gore::GorePool>,
) {
    // `:24048-24054` — the 92 arm: below the spawn floor the star
    // collides with tiles (above it, it falls through — the Holy Arrow
    // spawns it 600-900 px up with ai[1] = the arrow's death Y).
    if p.pos.y > p.ai[1] {
        p.tile_collide = true;
    }
    // S1-E-21h d75 — `:24071-24075`: the hum cooldown (the 92 is neither
    // 1037 nor 1049 — the gate is unconditional over this row). The
    // `20 + Main.rand.Next(40)` re-arm rolls on the UpdateProjectiles
    // stream BEFORE the Item9 cue queues at `base.position`.
    if p.sound_delay == 0 {
        p.sound_delay = 20 + rng.next_range(0, 40);
        p.wants_sound = Some((2, 9, p.pos.x, p.pos.y, 0.0, 1.0));
    }
    // `:24118-24135` — the generic alpha pulse (the 92 is not on any of
    // the special-case lists above it).
    if p.local_ai[0] == 0.0 {
        p.local_ai[0] = 1.0;
    }
    p.alpha += (25.0 * p.local_ai[0]) as i32;
    if p.alpha > 200 {
        p.alpha = 200;
        p.local_ai[0] = -1.0;
    }
    if p.alpha < 0 {
        p.alpha = 0;
        p.local_ai[0] = 1.0;
    }
    // `:24142` — the spin (the 92 is not 503/1037/1049).
    p.rot += (p.vel.x.abs() + p.vel.y.abs()) * 0.01 * p.direction as f32;
    // `:24247-24257` — the `ai[1] == 1 || type == 92` arm: light 0.9,
    // then W4-g63's re-armed 1/10 dust + 1/20 gore gates (the 92 takes
    // the arm every tick — the `||` right operand).
    p.light = 0.9;
    crate::projectile_trail_dust::falling_star_sparkle(
        &crate::projectile_trail_dust::TrailSlot::of(p),
        rng, dust, dust_ctx, world,
    );
    // `:24254-24257` — the gore half, AFTER the dust gate (the exact C#
    // order). `ai_style2_gore` owns the `Next(20)` gate + `Next(16,18)`
    // type + the NewGore body, so the gate is drawn once, never twice.
    if let Some(g) = gore {
        crate::projectile_gore_a::ai_style2_gore(p, g, rng, world);
    } else if rng.next_range(0, 20) == 0 {
        // No live pool: keep the gate + type + both `Gore.NewGore` draws on
        // the stream (the call-site census convention used by the other gore
        // lanes): `Next(10,31)` then `Next(-20,21)` (Gore.cs:1401-1402).
        let _ = rng.next_range(16, 18);
        let _ = rng.next_range(10, 31);
        let _ = rng.next_range(-20, 21);
    }
    // Movement: the star keeps the generic `HandleMovement` default —
    // free fall until tileCollide arms, then kill-on-contact
    // (`:19869-19873`). F396 c2345: on the collision tick the C#
    // `TileCollision` (`:17865`) + `SlopeCollision` (`:17904`) rewrite the
    // velocity and position BEFORE the terminal `position += velocity;
    // Kill()` (`:19869-19873`), and the blocked-move `flag` block draws the
    // tile-cut `Next(3)` (`:17964`) ahead of the `Kill()` spawn (the chained
    // star's `ai[1]` and spawn point read that Kill-time position). The port
    // probes `pos + vel` for the blocked move (the `kill_step` stand-in) and
    // resolves the last step with the swept collision.
    if p.tile_collide {
        let last = p.vel;
        let hit_x = crate::player::collides_rect(world, p.pos.x + last.x, p.pos.y, p.w, p.h);
        let hit_y = crate::player::collides_rect(world, p.pos.x, p.pos.y + last.y, p.w, p.h);
        if hit_x || hit_y {
            // `:17964` — `Main.rand.Next(3) == 0 && owner == Main.myPlayer
            // && CanCutTiles() && (friendly || hostile) && damage > 0`: the
            // `Next(3)` is the FIRST `&&` operand, so C# draws it on every
            // blocked move regardless of the rest of the gate (those decide
            // only whether tiles are cut; the star's aiStyle 5 is not on the
            // `CanCutTiles` refusal list, `:15336-15347`; the port's local
            // player id is 0). The tile-cut body is the world-mutating
            // layer, not this step's seam, so the draw is unconditional.
            let _ = rng.next_range(0, 3);
            // `:17865`/`:17904` — the dry TileCollision + SlopeCollision
            // result the terminal `position += velocity; Kill()` integrates
            // (the star's default collision box: `flag6` true, no slope
            // exemption, `:19887-19930`). `wet_velocity` only computes the
            // WET drag (`:17626-17669`), so it is not the dry post-collision
            // velocity; the Kill-time position is `sc.pos + post`.
            let tc = crate::collision::tile_collision(
                world,
                [p.pos.x, p.pos.y],
                [last.x, last.y],
                p.w,
                p.h,
                true,
                true,
            );
            let sc = crate::collision::slope_collision(
                world,
                [p.pos.x, p.pos.y],
                tc.vel,
                p.w,
                p.h,
                true,
            );
            let post = Vec2::new(sc.vel[0], sc.vel[1]);
            p.vel = post;
            p.pos = Vec2::new(sc.pos[0], sc.pos[1]) + post;
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
        } else {
            p.pos += p.vel;
        }
    } else {
        p.pos += p.vel;
    }
}

// ---------------------------------------------------------------------------
// Witness tests-as-code — WRITTEN NOT RUN (code-only mode, S1-P-i17).
// Verified by re-reading the cited C# and hand arithmetic; run them with
// `cargo test -p tr-app special_arrows` once a compiler is available.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use crate::projectile::{proj_data, FlailInputs, ProjectilePool, YoyoInputs, WOODEN_ARROW};

    fn air() -> World {
        tr_core::World::new("t".into(), 200, 200)
    }

    /// A rowed arrow at (1600, 800) flying right at 10 px/tick (the
    /// ai001/moonlord `shot` fixture shape).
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

    /// A scripted `DropRng` that records every `(min, max)` range draw
    /// (the hurt_modifiers `ScriptRng` pattern).
    struct ScriptRng {
        rolls: Vec<i32>,
        cursor: usize,
        ranges: Vec<(i32, i32)>,
    }
    impl ScriptRng {
        fn new(rolls: Vec<i32>) -> Self {
            Self { rolls, cursor: 0, ranges: Vec::new() }
        }
    }
    impl DropRng for ScriptRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            let v = self.rolls[self.cursor];
            self.cursor += 1;
            v
        }
        fn next_float(&mut self) -> f32 {
            panic!("the arrow arms draw no floats")
        }
    }

    fn npc_at(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Zombie, x, y, 0, 0.0);
        n.hp = 100;
        n.max_hp = 100;
        n
    }

    /// The gate claims ONLY the 15 special arrows — never the plain
    /// arrows (1/2 generic, 81/82 slice A), the ai001 A/B/C kinds, the
    /// riders or the moon-lord shots.
    #[test]
    fn the_gate_is_disjoint() {
        for k in [1u16, 2, 81, 82, 14, 98, 184, 259, 270, 449, 462, 601,
                  680, 980, 110, 275, 634, 645, 20, 88, 355, 660, 837,
                  638, 639, 640, 92] {
            assert!(!covers(k), "kind {k} belongs to another arm");
        }
        for k in ARROW_KINDS {
            assert!(covers(k));
        }
    }

    /// The rows are the verbatim `SetDefaults` slices.
    #[test]
    fn the_rows_are_verbatim() {
        // `:852-863` — the Unholy Arrow: penetrate 5, 1200 life.
        let u = proj_data(UNHOLY_ARROW).unwrap();
        assert_eq!((u.w, u.h), (10.0, 10.0));
        assert_eq!(u.ai_style, 1);
        assert_eq!(u.penetrate, 5);
        assert_eq!(u.time_left, 1200);
        assert!(u.arrow);
        assert_eq!(u.light, 0.35);
        // `:864-878` — the Jester's: infinite pierce, 120 life,
        // extraUpdates 1, alpha 100, ignoreWater, light 0.4.
        let j = proj_data(JESTERS_ARROW).unwrap();
        assert_eq!(j.penetrate, -1);
        assert_eq!(j.time_left, 120);
        assert_eq!(j.extra_updates, 1);
        assert_eq!(j.alpha, 100);
        assert!(j.ignore_water);
        assert_eq!(j.light, 0.4);
        // `:1267-1277` — the Hellfire: infinite pierce, STOCK 3600 life.
        let h = proj_data(HELLFIRE_ARROW).unwrap();
        assert_eq!(h.penetrate, -1);
        assert_eq!(h.time_left, 3600);
        assert_eq!(h.light, 0.3);
        // `:1774-1783` — the Holy: stock pierce 1, 1200 life.
        let ho = proj_data(HOLY_ARROW).unwrap();
        assert_eq!(ho.penetrate, 1);
        assert_eq!(ho.time_left, 1200);
        // `:1784-1795` — the star: 24x24 PRE-scale, (int)(24x0.8) = 19x19
        // post-scale (`:10727-10728`, F455 c1862), aiStyle 5, alpha 50,
        // scale 0.8, tileCollide FALSE.
        let s = proj_data(FALLING_STAR).unwrap();
        assert_eq!((s.w, s.h), (19.0, 19.0));
        assert_eq!(s.ai_style, 5);
        assert_eq!(s.penetrate, 1);
        assert_eq!(s.alpha, 50);
        assert_eq!(s.scale, 0.8);
        assert!(!s.tile_collide);
        // `:1935-1945` / `:2613-2624` / `:3672-3683` — the debuff trio's
        // lights and updates.
        assert_eq!(proj_data(CURSED_ARROW).unwrap().light, 1.0);
        assert_eq!(proj_data(FROSTBURN_ARROW).unwrap().light, 1.0);
        let ic = proj_data(ICHOR_ARROW).unwrap();
        assert_eq!(ic.light, 1.0);
        assert_eq!(ic.extra_updates, 1);
        assert_eq!(proj_data(VENOM_ARROW).unwrap().extra_updates, 1);
        // `:2124-2135` / `:3134-3144` — Frost/Chlorophyte extraUpdates 1.
        assert_eq!(proj_data(FROST_ARROW).unwrap().extra_updates, 1);
        assert_eq!(proj_data(CHLOROPHYTE_ARROW).unwrap().extra_updates, 1);
        // `:5512-5522` — the merchant bone: penetrate 2.
        assert_eq!(proj_data(BONE_ARROW_MERCHANT).unwrap().penetrate, 2);
        // `:9624-9633` — the Shimmer: stock values.
        let sh = proj_data(SHIMMER_ARROW).unwrap();
        assert_eq!(sh.penetrate, 1);
        assert_eq!(sh.time_left, 1200);
        // `:5472-5482` — the Bee Arrow's alpha 255 (the fade seeds it).
        assert_eq!(proj_data(BEE_ARROW).unwrap().alpha, 255);
    }

    /// The Jester's and the Bee rest their flight counters (`:56912`,
    /// `:56965`) — 30 straight ticks, no gravity, `ai[0]` stays 0.
    #[test]
    fn the_resting_arrows_fly_straight() {
        let w = air();
        for kind in [JESTERS_ARROW, BEE_ARROW] {
            let mut p = shot(kind);
            for _ in 0..30 {
                step(&mut p, &w, &[], &[]);
            }
            assert_eq!(p.ai[0], 0.0, "kind {kind}: the counter rests");
            assert_eq!(p.vel.y, 0.0, "kind {kind}: no gravity");
            assert_eq!(p.pos.x, 1600.0 + 300.0);
        }
    }

    /// The Holy Arrow shares the hostile wooden arrow's 20-tick/+0.07
    /// gravity (`:57852-57859`), NOT the generic 15/+0.1.
    #[test]
    fn the_holy_arrow_takes_the_soft_gravity() {
        let w = air();
        let mut p = shot(HOLY_ARROW);
        for _ in 0..19 {
            step(&mut p, &w, &[], &[]);
        }
        assert_eq!(p.vel.y, 0.0, "19 ticks: below the 20 gate");
        step(&mut p, &w, &[], &[]); // tick 20: ai[0] = 20 → pin + 0.07
        assert_eq!(p.ai[0], 20.0);
        assert!((p.vel.y - 0.07).abs() < 1e-6);
        step(&mut p, &w, &[], &[]);
        assert_eq!(p.ai[0], 20.0, "the pin holds");
        assert!((p.vel.y - 0.14).abs() < 1e-6);
    }

    /// The per-kind gravity pins: Frostburn 17/+0.085 (`:58199`), Bone
    /// 35/+0.06 (`:58207`), Frost 30/+0.05 (`:58218`), Shadowflame
    /// 30/+0.04 (`:58449`), the merchant Bone 474 the GENERIC 15/+0.1
    /// (the C# chain names only 117).
    #[test]
    fn the_gravity_pins_are_per_kind() {
        let w = air();
        let cases: [(u16, f32, f32); 5] = [
            (FROSTBURN_ARROW, 17.0, 0.085),
            (BONE_ARROW, 35.0, 0.06),
            (FROST_ARROW, 30.0, 0.05),
            (SHADOWFLAME_ARROW, 30.0, 0.04),
            (BONE_ARROW_MERCHANT, 15.0, 0.1),
        ];
        for (kind, pin, grav) in cases {
            let mut p = shot(kind);
            let ticks = pin as usize;
            for _ in 0..ticks - 1 {
                step(&mut p, &w, &[], &[]);
            }
            assert_eq!(p.vel.y, 0.0, "kind {kind}: below the pin");
            step(&mut p, &w, &[], &[]);
            assert_eq!(p.ai[0], pin, "kind {kind}");
            assert!((p.vel.y - grav).abs() < 1e-6, "kind {kind}");
        }
    }

    /// The Shimmer Arrow's gravity INVERTS (`flag4`, `:56997-56999` +
    /// `:58536-58543`) and the −16 clamp arms for it alone (`:58726`).
    #[test]
    fn the_shimmer_arrow_falls_up() {
        let w = air();
        let mut p = shot(SHIMMER_ARROW);
        for _ in 0..15 {
            step(&mut p, &w, &[], &[]);
        }
        assert!((p.vel.y - (-0.1)).abs() < 1e-6, "tick 15: −0.1");
        // Drive it past the −16 bound.
        for _ in 0..200 {
            step(&mut p, &w, &[], &[]);
        }
        assert!(p.vel.y >= -16.0, "the flag4 −16 clamp holds");
        // A NON-flag4 arrow keeps the C#'s +16-only clamp — its upward
        // velocity is never clamped at −16 by AI_001 (`:58726` gates on
        // flag4).
        let mut q = shot(UNHOLY_ARROW);
        q.vel.y = -20.0;
        q.ai[0] = 0.0;
        step(&mut q, &w, &[], &[]);
        assert_eq!(q.vel.y, -20.0, "no −16 clamp without flag4");
    }

    /// The Bee Arrow's fade (`:56146-56157`): localAI[1] counts every
    /// tick; from the 3rd the alpha loses 50/tick with the 0 floor.
    #[test]
    fn the_bee_arrow_fades_from_the_third_tick() {
        let w = air();
        let mut p = shot(BEE_ARROW);
        step(&mut p, &w, &[], &[]);
        assert_eq!(p.alpha, 255, "tick 1: no fade");
        step(&mut p, &w, &[], &[]);
        assert_eq!(p.alpha, 255, "tick 2: no fade");
        step(&mut p, &w, &[], &[]);
        assert_eq!(p.alpha, 205, "tick 3: −50");
        for _ in 0..5 {
            step(&mut p, &w, &[], &[]);
        }
        assert_eq!(p.alpha, 0, "the floor holds");
        // `:58636-58648` — the spriteDirection flips by the velocity sign.
        assert_eq!(p.sprite_direction, -1, "flying right → −1");
        p.vel.x = -10.0;
        step(&mut p, &w, &[], &[]);
        assert_eq!(p.sprite_direction, 1);
    }

    /// F486 c2340 — the per-tick RNG dusts AI_001 draws for 225/91/495 are
    /// re-armed on the pass stream at the C# statement positions:
    /// 225's `Next(2)` gate + dust-40 (`Projectile.cs:55974-55980`), 91's
    /// `Next(2)` gate + `Next(2)` type pick + dust-15/58 (`:56536-56540`)
    /// and 495's dust-27 before the 30-tick pin (`:58444-58454`).
    #[test]
    fn f486_the_225_91_495_per_tick_dusts_draw_on_the_pass_stream() {
        let w = air();
        let c = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(
                w.width as f32 * tr_core::TILE_PX,
                w.height as f32 * tr_core::TILE_PX,
            ),
            max_dust_to_draw: 6000,
        };

        // 225 Chlorophyte (`:55974-55980`): gate `Next(2)`, taken → dust 40
        // at position, box 10×10, defaults; noGravity, scale 1.3, vel ×0.5.
        let mut p = shot(CHLOROPHYTE_ARROW);
        let mut dust = tr_core::particles::DustPool::new();
        let mut r = ScriptRng::new(vec![0, 0, 0, 0, 0, 0, 0]);
        step_dust(&mut p, &w, &[], &mut r, &mut dust, &c, &[]);
        assert_eq!(
            r.ranges,
            vec![(0, 2), (0, 6), (0, 6), (-20, 21), (-20, 21), (0, 3), (-20, 21)],
            "225: the gate then the dust-40 NewDust internals"
        );
        let d = dust.slots().iter().find(|d| d.active).expect("225 dust 40");
        assert_eq!(d.dust_type, 40);
        assert!(d.no_gravity, ":55977");
        assert_eq!(d.scale, 1.3, ":55978");
        assert_eq!(d.position, Vec2::new(1604.0, 804.0));
        assert_eq!(d.velocity, Vec2::ZERO, ":55979 velocity ×0.5");
        // Gate failure draws only the gate.
        let mut p = shot(CHLOROPHYTE_ARROW);
        let mut dust = tr_core::particles::DustPool::new();
        let mut r = ScriptRng::new(vec![1]);
        step_dust(&mut p, &w, &[], &mut r, &mut dust, &c, &[]);
        assert_eq!(r.ranges, vec![(0, 2)]);
        assert!(dust.slots().iter().all(|d| !d.active));

        // 91 Holy (`:56536-56540`): gate → type pick `Next(2) != 0 ? 58 : 15`
        // → NewDust at position, box 10×10, speed = vel × 0.25, alpha 150,
        // scale 0.9; velocity × 0.25.
        let mut p = shot(HOLY_ARROW);
        let mut dust = tr_core::particles::DustPool::new();
        let mut r = ScriptRng::new(vec![0, 1, 0, 0, 0, 0, 0, 0]);
        step_dust(&mut p, &w, &[], &mut r, &mut dust, &c, &[]);
        assert_eq!(
            r.ranges,
            vec![
                (0, 2), (0, 2), (0, 6), (0, 6), (-20, 21), (-20, 21), (0, 3), (-20, 21),
            ],
            "91: gate, type pick, NewDust internals"
        );
        let d = dust.slots().iter().find(|d| d.active).expect("91 dust 58");
        assert_eq!(d.dust_type, 58, ":56538 type pick != 0 → 58");
        assert_eq!(d.alpha, 150);
        assert!((d.scale - 0.9).abs() < 1e-6);
        assert!((d.velocity.x - 0.625).abs() < 1e-6, ":56538-56539");
        assert_eq!(d.velocity.y, 0.0);
        // Type pick 0 → dust 15.
        let mut p = shot(HOLY_ARROW);
        let mut dust = tr_core::particles::DustPool::new();
        let mut r = ScriptRng::new(vec![0, 0, 0, 0, 0, 0, 0, 0]);
        step_dust(&mut p, &w, &[], &mut r, &mut dust, &c, &[]);
        let d = dust.slots().iter().find(|d| d.active).expect("91 dust 15");
        assert_eq!(d.dust_type, 15, ":56538 type pick 0 → 15");
        // Gate failure draws only the gate.
        let mut p = shot(HOLY_ARROW);
        let mut dust = tr_core::particles::DustPool::new();
        let mut r = ScriptRng::new(vec![1]);
        step_dust(&mut p, &w, &[], &mut r, &mut dust, &c, &[]);
        assert_eq!(r.ranges, vec![(0, 2)]);
        assert!(dust.slots().iter().all(|d| !d.active));

        // 495 Shadowflame (`:58444-58454`): dust-27 EVERY tick inside the
        // gravity arm before the pin — position − velocity, box 10×10,
        // speed = velocity, alpha 100, scale 1.2; noGravity, velocity × 0.3.
        let mut p = shot(SHADOWFLAME_ARROW);
        let mut dust = tr_core::particles::DustPool::new();
        let mut r = ScriptRng::new(vec![0, 0, 0, 0, 0, 0]);
        step_dust(&mut p, &w, &[], &mut r, &mut dust, &c, &[]);
        assert_eq!(
            r.ranges,
            vec![(0, 6), (0, 6), (-20, 21), (-20, 21), (0, 3), (-20, 21)],
            "495: the dust-27 NewDust internals"
        );
        let d = dust.slots().iter().find(|d| d.active).expect("495 dust 27");
        assert_eq!(d.dust_type, 27);
        assert_eq!(d.alpha, 100);
        assert!(d.no_gravity);
        assert_eq!(d.position, Vec2::new(1594.0, 804.0));
        assert!((d.velocity.x - 3.0).abs() < 1e-6, ":58448 velocity ×0.3");
        assert!((d.velocity.y).abs() < 1e-6);
        assert_eq!(p.ai[0], 1.0, "first tick below the 30 pin");
    }

    /// StatusNPC's draw order and durations: the Shadowflame roll
    /// (`Next(120,300)`), the FlameArrow 1/3, the Frostburn 1/3, and the
    /// draw-free Cursed/Ichor/Venom arms.
    #[test]
    fn status_npc_draws_in_c_order() {
        // 495: one Next(120, 300) → ShadowFlame 153.
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![200]);
        status_npc(SHADOWFLAME_ARROW, &mut n, &mut r);
        assert_eq!(r.ranges, vec![(120, 300)]);
        let i = n.buffs.find_buff_index(153).expect("shadowflame");
        assert_eq!(n.buffs.buff_time[i], 200);
        // 2: Next(3) == 0 → OnFire 24/180; != 0 → nothing.
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![0]);
        status_npc(FLAME_ARROW, &mut n, &mut r);
        assert_eq!(r.ranges, vec![(0, 3)]);
        assert!(n.buffs.find_buff_index(24).is_some());
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![1]);
        status_npc(FLAME_ARROW, &mut n, &mut r);
        assert!(n.buffs.find_buff_index(24).is_none());
        // 172: Next(3) == 0 → Frostburn 44/180.
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![0]);
        status_npc(FROSTBURN_ARROW, &mut n, &mut r);
        assert_eq!(r.ranges, vec![(0, 3)]);
        let i = n.buffs.find_buff_index(44).expect("frostburn");
        assert_eq!(n.buffs.buff_time[i], 180);
        // 103/278/282: NO draws (the else-if chain's earlier tests are
        // kind comparisons, not rolls).
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![]);
        status_npc(CURSED_ARROW, &mut n, &mut r);
        assert!(r.ranges.is_empty());
        let i = n.buffs.find_buff_index(39).expect("cursed inferno");
        assert_eq!(n.buffs.buff_time[i], 420);
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![]);
        status_npc(ICHOR_ARROW, &mut n, &mut r);
        let i = n.buffs.find_buff_index(69).expect("ichor");
        assert_eq!(n.buffs.buff_time[i], 600);
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![]);
        status_npc(VENOM_ARROW, &mut n, &mut r);
        assert!(r.ranges.is_empty());
        let i = n.buffs.find_buff_index(70).expect("venom");
        assert_eq!(n.buffs.buff_time[i], 600);
        let i = n.buffs.find_buff_index(395).expect("potent acid");
        assert_eq!(n.buffs.buff_time[i], 120);
        // The flags-off owner snapshot (the `.NONE` default the live call
        // still passes): the plain arrows draw nothing and apply nothing,
        // and the three accessory arms stay cold.
        for kind in [WOODEN_ARROW, UNHOLY_ARROW, JESTERS_ARROW, HOLY_ARROW,
                     HELLFIRE_ARROW, BONE_ARROW, FROST_ARROW, CHLOROPHYTE_ARROW,
                     BEE_ARROW, SHIMMER_ARROW] {
            let mut n = npc_at(0.0, 0.0);
            let mut r = ScriptRng::new(vec![]);
            let mut p = shot(kind);
            p.ranged = true; // the ranged row alone must not arm any head
            status_npc_projectile_flags(&p, &mut n, &mut r, PlayerHitFlags::NONE, false, None);
            assert!(r.ranges.is_empty(), "kind {kind} draws nothing");
            assert!(n.buffs.find_buff_index(20).is_none(), "kind {kind}: no barb");
            assert!(n.buffs.find_buff_index(324).is_none(), "kind {kind}: no frost");
            assert!(n.buffs.find_buff_index(398).is_none(), "kind {kind}: no catalyst");
        }
        // The flagged owner (C# `:11114-11127`, `:11456-11459`): the poison
        // Next(100) FIRST, then the 495 Next(120, 300), then the frost
        // Next(5, 15); the catalystBand 398 is draw-free and lands anyway.
        let flags = PlayerHitFlags {
            acc_poison_barb: true,
            catalyst_band: true,
            frost_burn: true,
            melee_enchant: 0,
            magma_stone: false,
            set_huntress_t2: false,
        };
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![50, 200, 5]);
        let mut p = shot(SHADOWFLAME_ARROW);
        p.ranged = true;
        status_npc_projectile_flags(&p, &mut n, &mut r, flags, false, None);
        assert_eq!(r.ranges, vec![(0, 100), (120, 300), (5, 15)]);
        let i = n.buffs.find_buff_index(20).expect("poisoned");
        assert_eq!(n.buffs.buff_time[i], 90);
        let i = n.buffs.find_buff_index(398).expect("accelerated poisons");
        assert_eq!(n.buffs.buff_time[i], 300);
        let i = n.buffs.find_buff_index(153).expect("shadowflame");
        assert_eq!(n.buffs.buff_time[i], 200);
        let i = n.buffs.find_buff_index(324).expect("frostburn2");
        assert_eq!(n.buffs.buff_time[i], 300, "60 * 5");
        // The per-arm gates: a non-arrow shot skips the barb roll and a slot
        // that is neither melee nor ranged skips the frost arm; the catalyst
        // has no gate but the (seam-folded) `!npcProj`.
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![]);
        let mut p = shot(WOODEN_ARROW);
        p.arrow = false;
        status_npc_projectile_flags(&p, &mut n, &mut r, flags, false, None);
        assert!(r.ranges.is_empty(), "neither gate armed → no draws");
        let i = n.buffs.find_buff_index(398).expect("catalyst still lands");
        assert_eq!(n.buffs.buff_time[i], 300);
        assert!(n.buffs.find_buff_index(20).is_none());
        assert!(n.buffs.find_buff_index(324).is_none());
    }

    /// A04-0036 / `Projectile.cs:11605-11612` — the StatusNPC chain:
    /// 95 CursedFlameFriendly joins the 103 arm (CursedInferno 39/420) and
    /// 280 GoldenShower joins the 278 arm (Ichor 69/600); both draw-free.
    #[test]
    fn a04_0036_cursed_flame_friendly_and_golden_shower_debuffs() {
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![]);
        status_npc(CURSED_FLAME_FRIENDLY, &mut n, &mut r);
        assert!(r.ranges.is_empty(), "95 draws nothing");
        let i = n.buffs.find_buff_index(39).expect("cursed inferno");
        assert_eq!(n.buffs.buff_time[i], 420);
        assert!(n.buffs.find_buff_index(69).is_none(), "95 is not Ichor");
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![]);
        status_npc(GOLDEN_SHOWER, &mut n, &mut r);
        assert!(r.ranges.is_empty(), "280 draws nothing");
        let i = n.buffs.find_buff_index(69).expect("ichor");
        assert_eq!(n.buffs.buff_time[i], 600);
        assert!(n.buffs.find_buff_index(39).is_none(), "280 is not CursedInferno");
    }

    /// A04-0059 — StatusNPC's pre-frostBurn delegated arms stay above the
    /// frostBurn draw (`Projectile.cs:11420-11427` darts, `:11444-11447`
    /// Molotov/Greek fires, `:11251-11254` Ale, `:11456-11458` frostBurn):
    /// with the Frost armor flag active the type-arm Next runs FIRST.
    #[test]
    fn a04_0059_pre_frostburn_dart_and_thrown_rolls_come_first() {
        let flags = PlayerHitFlags {
            frost_burn: true,
            ..PlayerHitFlags::NONE
        };
        // 478 Cursed Dart: Next(3,7) [39] → frostBurn Next(5,15) [324].
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![4, 7]);
        let mut p = shot(478);
        p.ranged = true;
        status_npc_projectile_flags(&p, &mut n, &mut r, flags, false, None);
        assert_eq!(r.ranges, vec![(3, 7), (5, 15)]);
        let i = n.buffs.find_buff_index(39).expect("cursed flames");
        assert_eq!(n.buffs.buff_time[i], 240);
        let i = n.buffs.find_buff_index(324).expect("frostburn");
        assert_eq!(n.buffs.buff_time[i], 420);
        // 479 Ichor Dart: Next(7,15) [69] → frostBurn Next(5,15) [324].
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![9, 6]);
        let mut p = shot(479);
        p.ranged = true;
        status_npc_projectile_flags(&p, &mut n, &mut r, flags, false, None);
        assert_eq!(r.ranges, vec![(7, 15), (5, 15)]);
        let i = n.buffs.find_buff_index(69).expect("ichor");
        assert_eq!(n.buffs.buff_time[i], 540);
        // 399 Molotov: Next(3,7) [24] → frostBurn Next(5,15) [324].
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![5, 8]);
        let mut p = shot(399);
        p.ranged = true;
        status_npc_projectile_flags(&p, &mut n, &mut r, flags, false, None);
        assert_eq!(r.ranges, vec![(3, 7), (5, 15)]);
        // 669 Ale: Next(20) [31] (+ Next(2,6) on a hit) → frostBurn Next(5,15).
        let mut n = npc_at(0.0, 0.0);
        let mut r = ScriptRng::new(vec![0, 3, 8]);
        let mut p = shot(669);
        p.ranged = true;
        status_npc_projectile_flags(&p, &mut n, &mut r, flags, false, None);
        assert_eq!(r.ranges, vec![(0, 20), (2, 6), (5, 15)]);
    }

    /// A04-0091 — 1104 Slime Whip `StatusNPC` (`Projectile.cs:11186-11201`):
    /// always Slimed (137, 180); inside the `ai[0]` window
    /// `[(int)(timeToFlyOut / 3f) * 2 - 1, +1]`, dry, a 50×50 centred rect at
    /// the collision curve's last point that overlaps `NPC.Hitbox` rolls
    /// OnFire (24) for `60 * Next(3, 6)`; a miss, wet, or closed window draws
    /// nothing.
    #[test]
    fn a04_0091_slime_whip_tip_window_onfire() {
        let settings = tr_core::whip::get_whip_settings(1104, 45.0, 1.0, 0.0, false);
        let num2 = ((settings.time_fly_out / 3.0) as i32 * 2) as f32; // 30
        let mut p = shot(1104);
        p.whip_settings = Some(settings);
        p.ai[0] = num2 + 1.0; // inclusive upper edge of the window
        p.wet = false;
        let base_n = npc_at(100.0, 100.0);
        let (nw, nh) = base_n.size();
        let nw_i = nw as i32;
        let cx = 100.0 + nw * 0.5;
        let cy = 100.0 + nh * 0.5;
        // Hit at the tip: one Next(3, 6) draw → 60 * 4 = 240 ticks.
        let mut n = npc_at(100.0, 100.0);
        let mut r = ScriptRng::new(vec![4]);
        status_npc_projectile_flags(
            &p, &mut n, &mut r, PlayerHitFlags::NONE, false, Some(Vec2::new(cx, cy)),
        );
        assert_eq!(r.ranges, vec![(3, 6)]);
        let i = n.buffs.find_buff_index(137).expect("Slimed 137/180");
        assert_eq!(n.buffs.buff_time[i], 180);
        let i = n.buffs.find_buff_index(24).expect("tip OnFire 24");
        assert_eq!(n.buffs.buff_time[i], 240);
        // A 1-px overlap still intersects; touching edges do not.
        let mut n = npc_at(100.0, 100.0);
        let mut r = ScriptRng::new(vec![3]);
        let inside = Vec2::new(100.0 + nw_i as f32 + 24.0, cy);
        status_npc_projectile_flags(&p, &mut n, &mut r, PlayerHitFlags::NONE, false, Some(inside));
        assert_eq!(r.ranges, vec![(3, 6)]);
        assert!(n.buffs.find_buff_index(24).is_some());
        let mut n = npc_at(100.0, 100.0);
        let mut r = ScriptRng::new(vec![]);
        let touching = Vec2::new(100.0 + nw_i as f32 + 25.0, cy);
        status_npc_projectile_flags(&p, &mut n, &mut r, PlayerHitFlags::NONE, false, Some(touching));
        assert!(r.ranges.is_empty(), "edge-touching tip rect does not hit");
        assert!(n.buffs.find_buff_index(24).is_none());
        // Far tip: no intersect → Slimed only, no draw.
        let mut n = npc_at(100.0, 100.0);
        let mut r = ScriptRng::new(vec![]);
        status_npc_projectile_flags(
            &p, &mut n, &mut r, PlayerHitFlags::NONE, false, Some(Vec2::new(10.0, 10.0)),
        );
        assert!(r.ranges.is_empty());
        let i = n.buffs.find_buff_index(137).expect("Slimed still lands");
        assert_eq!(n.buffs.buff_time[i], 180);
        assert!(n.buffs.find_buff_index(24).is_none());
        // Wet: the `!wet` gate closes the arm.
        let mut wet = shot(1104);
        wet.whip_settings = Some(settings);
        wet.ai[0] = num2;
        wet.wet = true;
        let mut n = npc_at(100.0, 100.0);
        let mut r = ScriptRng::new(vec![]);
        status_npc_projectile_flags(
            &wet, &mut n, &mut r, PlayerHitFlags::NONE, false, Some(Vec2::new(cx, cy)),
        );
        assert!(r.ranges.is_empty(), "wet whip draws nothing");
        assert!(n.buffs.find_buff_index(24).is_none());
        // Closed window: ai[0] one past the edge (and below the lower edge).
        for ai0 in [num2 - 1.5, num2 + 1.5] {
            let mut out = shot(1104);
            out.whip_settings = Some(settings);
            out.ai[0] = ai0;
            let mut n = npc_at(100.0, 100.0);
            let mut r = ScriptRng::new(vec![]);
            status_npc_projectile_flags(
                &out, &mut n, &mut r, PlayerHitFlags::NONE, false, Some(Vec2::new(cx, cy)),
            );
            assert!(r.ranges.is_empty(), "ai[0] = {ai0} is outside the window");
            assert!(n.buffs.find_buff_index(24).is_none());
        }
        // Lower edge inclusive: ai[0] = num2 - 1 still rolls.
        let mut low = shot(1104);
        low.whip_settings = Some(settings);
        low.ai[0] = num2 - 1.0;
        let mut n = npc_at(100.0, 100.0);
        let mut r = ScriptRng::new(vec![5]);
        status_npc_projectile_flags(
            &low, &mut n, &mut r, PlayerHitFlags::NONE, false, Some(Vec2::new(cx, cy)),
        );
        assert_eq!(r.ranges, vec![(3, 6)]);
        let i = n.buffs.find_buff_index(24).expect("lower edge OnFire");
        assert_eq!(n.buffs.buff_time[i], 300);
    }

    /// A04-0092 — `Main.remixWorld` picks Hellfire (323/323/324) for the
    /// 15/954/979 StatusNPC arms (`Projectile.cs:11503-11507,11330-11334,
    /// 11357-11361`); the plain world keeps 24/24/44. Draw order unchanged.
    #[test]
    fn a04_0092_remix_world_status_picks_hellfire_and_324() {
        let bare = |kind: u16| {
            let mut p = Projectile::default();
            p.active = true;
            p.kind = kind;
            p.owner = 0;
            p
        };
        // 15: Next(2) == 0 → num7 (24 | 323), 300 ticks.
        for (remix, want, other) in [(false, 24i32, 323i32), (true, 323, 24)] {
            let mut n = npc_at(0.0, 0.0);
            let mut r = ScriptRng::new(vec![0]);
            let p = bare(15);
            status_npc_projectile_flags(&p, &mut n, &mut r, PlayerHitFlags::NONE, remix, None);
            assert_eq!(r.ranges, vec![(0, 2)]);
            let i = n.buffs.find_buff_index(want).expect("15 buff");
            assert_eq!(n.buffs.buff_time[i], 300);
            assert!(n.buffs.find_buff_index(other).is_none());
            // Gate fail: Next(2) != 0 → nothing.
            let mut n = npc_at(0.0, 0.0);
            let mut r = ScriptRng::new(vec![1]);
            status_npc_projectile_flags(&p, &mut n, &mut r, PlayerHitFlags::NONE, remix, None);
            assert_eq!(r.ranges, vec![(0, 2)]);
            assert!(n.buffs.find_buff_index(want).is_none());
        }
        // 954: Next(2)==0 → Next(3)==0 → num5 (24 | 323), Next(60, 240).
        for (remix, want) in [(false, 24i32), (true, 323)] {
            let mut n = npc_at(0.0, 0.0);
            let mut r = ScriptRng::new(vec![0, 0, 180]);
            let p = bare(954);
            status_npc_projectile_flags(&p, &mut n, &mut r, PlayerHitFlags::NONE, remix, None);
            assert_eq!(r.ranges, vec![(0, 2), (0, 3), (60, 240)]);
            let i = n.buffs.find_buff_index(want).expect("954 buff");
            assert_eq!(n.buffs.buff_time[i], 180);
            // Next(3) != 0 → Next(60, 120).
            let mut n = npc_at(0.0, 0.0);
            let mut r = ScriptRng::new(vec![0, 1, 90]);
            status_npc_projectile_flags(&p, &mut n, &mut r, PlayerHitFlags::NONE, remix, None);
            assert_eq!(r.ranges, vec![(0, 2), (0, 3), (60, 120)]);
            let i = n.buffs.find_buff_index(want).expect("954 buff short");
            assert_eq!(n.buffs.buff_time[i], 90);
        }
        // 979: Next(2)==0 → Next(3)!=0 → num6 (44 | 324), Next(60, 120).
        for (remix, want, other) in [(false, 44i32, 324i32), (true, 324, 44)] {
            let mut n = npc_at(0.0, 0.0);
            let mut r = ScriptRng::new(vec![0, 1, 90]);
            let p = bare(979);
            status_npc_projectile_flags(&p, &mut n, &mut r, PlayerHitFlags::NONE, remix, None);
            assert_eq!(r.ranges, vec![(0, 2), (0, 3), (60, 120)]);
            let i = n.buffs.find_buff_index(want).expect("979 buff");
            assert_eq!(n.buffs.buff_time[i], 90);
            assert!(n.buffs.find_buff_index(other).is_none());
        }
    }

    /// The Hellfire clamp (`:13213-13216`): the first hit pins timeLeft
    /// to 1; a timeLeft already ≤ 1 stays; other kinds untouched.
    #[test]
    fn the_hellfire_hit_clamps_the_life() {
        let mut p = shot(HELLFIRE_ARROW);
        hellfire_hit_clamp(&mut p);
        assert_eq!(p.time_left, 1);
        p.time_left = 1;
        hellfire_hit_clamp(&mut p);
        assert_eq!(p.time_left, 1);
        let mut q = shot(UNHOLY_ARROW);
        hellfire_hit_clamp(&mut q);
        assert_eq!(q.time_left, 1200, "only the 41 clamps");
    }

    /// The Hellfire blast resize (`:77986-77996`): 64×64 centred, the
    /// penetrate opens to −1.
    #[test]
    fn the_hellfire_blast_resizes_centred() {
        let mut p = shot(HELLFIRE_ARROW);
        assert!(hellfire_kill_resize(&mut p));
        assert_eq!((p.w, p.h), (64.0, 64.0));
        assert_eq!(p.pos, Vec2::new(1600.0 + 5.0 - 32.0, 800.0 + 5.0 - 32.0));
        assert_eq!(p.penetrate, -1);
        let mut q = shot(HOLY_ARROW);
        assert!(!hellfire_kill_resize(&mut q));
    }

    /// The Holy Arrow's star spawn (`:76763-76802`): the 2 positional draws
    /// in order (the 10-dust + 3-gore burst `:76765-76773` precedes on the
    /// death-dust lane's 91/92 arm and `gore_death_arms`'s 91/92 arm), the
    /// 22-speed aim at the centre, damage/3, ai0 = 1, ai1 = position.Y.
    #[test]
    fn the_holy_arrow_spawns_a_third_damage_star() {
        let mut p = shot(HOLY_ARROW);
        p.damage = 30;
        // The two spawn rolls: Next(-400, 400) → 0, Next(600, 900) → 600 →
        // the star at (1600, 200), aiming down at (1605, 805).
        let mut r = ScriptRng::new(vec![0, 600]);
        let (x, y, vx, vy, dmg, ai0, ai1) =
            holy_arrow_kill(&p, &mut r, 0).expect("the star");
        assert_eq!(r.ranges, vec![(-400, 400), (600, 900)]);
        assert_eq!((x, y), (1600.0, 200.0));
        let len = (vx * vx + vy * vy).sqrt();
        assert!((len - 22.0).abs() < 1e-4, "the 22 speed");
        assert!(vx > 0.0 && vy > 0.0, "aims at the centre");
        assert_eq!(dmg, 10, "30 / 3");
        assert_eq!(ai0, 1.0);
        assert_eq!(ai1, 800.0);
        // The star's own re-spawn (`ai[0] > 0`, `:76774`): full damage,
        // ai0 = 0 (no third star). F455: the 92 box is 19×19 post-scale.
        let mut s = shot(FALLING_STAR);
        assert_eq!((s.w, s.h), (19.0, 19.0), "F455 c1862 post-scale box");
        s.damage = 10;
        s.ai[0] = 1.0;
        let mut r = ScriptRng::new(vec![0, 600]);
        let (_, _, _, _, dmg, ai0, _) = falling_star_kill(&s, &mut r, 0).expect("the chain");
        assert_eq!(r.ranges, vec![(-400, 400), (600, 900)]);
        assert_eq!(dmg, 10, "the star chains at FULL damage");
        assert_eq!(ai0, 0.0, "the chain stops at two");
        // `ai[0] <= 0`: the spawn gate (`:76774`) is closed here (the
        // dust+gore burst above it is the dust/gore lanes').
        s.ai[0] = 0.0;
        let mut r = ScriptRng::new(vec![]);
        assert!(falling_star_kill(&s, &mut r, 0).is_none(), "ai0 = 0: no spawn");
        assert!(r.ranges.is_empty(), "no spawn rolls without the gate");
    }

    /// c21653-c21660: the star spawn (91/92) and the bee swarm (469) are
    /// gated on `owner == Main.myPlayer` (`:76774`, `:78074`), and the aim
    /// centre uses the C# integer halves (`:76779-76780`:
    /// 19 / 2 = 9, not 9.5) for the 19×19 falling star. (The dust+gore burst
    /// `:76765-76773` is the dust/gore lanes' and runs for every owner.)
    #[test]
    fn the_star_and_bee_kill_gate_on_the_local_owner_and_integer_half() {
        // A foreign-owned Holy Arrow: no draw in the spawn lane, no spawn.
        let mut p = shot(HOLY_ARROW);
        p.owner = 3;
        let mut r = ScriptRng::new(vec![]);
        assert!(holy_arrow_kill(&p, &mut r, 0).is_none(), "foreign owner");
        assert!(r.ranges.is_empty());
        // A foreign-owned 92: no draw in the spawn lane, no spawn.
        let mut s = shot(FALLING_STAR);
        s.owner = 3;
        s.ai[0] = 1.0;
        let mut r = ScriptRng::new(vec![]);
        assert!(falling_star_kill(&s, &mut r, 0).is_none(), "foreign owner");
        assert!(r.ranges.is_empty());
        // A foreign-owned 469: no draw at all.
        let mut b = shot(BEE_ARROW);
        b.owner = 3;
        let mut r = ScriptRng::new(vec![]);
        let mut out = Vec::new();
        bee_arrow_kill(&b, Vec2::new(6.0, 0.0), false, &mut r, &mut out, 0);
        assert!(out.is_empty() && r.ranges.is_empty(), "foreign owner: no swarm");
        // The local 19×19 star aims from position + 9 (integer 19 / 2).
        s.owner = 0;
        let mut r = ScriptRng::new(vec![0, 600]);
        let (x, y, vx, vy, _, _, _) = falling_star_kill(&s, &mut r, 0).expect("local star");
        assert_eq!((x, y), (1600.0, 200.0));
        let want = 22.0 / (9.0f32 * 9.0 + 609.0 * 609.0).sqrt();
        assert!((vx - 9.0 * want).abs() < 1e-4, "integer width/2 = 9");
        assert!((vy - 609.0 * want).abs() < 1e-4, "integer height/2 = 9");
    }

    /// PP1 — the falling star's `:24254-24257` gore half is connected to
    /// the live pool AFTER the dust gate, exactly once: the scripted
    /// stream is then `(0,40)` hum, `(0,10)` dust, `(0,20)` gore,
    /// `(16,18)` type, then the two `NewGore` kicks. The old dust-lane
    /// copy drew the gate/type but never spawned, so the body was lost.
    #[test]
    fn pp1_the_falling_star_gore_half_spawns_once_after_the_dust_gate() {
        let w = air();
        let mut dust = tr_core::particles::DustPool::new();
        let dctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(3200.0, 3200.0),
            max_dust_to_draw: 6000,
        };
        let mut rng = ScriptRng::new(vec![0, 1, 0, 17, 20, 0]);
        let mut gore = tr_core::gore::GorePool::new();
        let mut p = shot(FALLING_STAR);
        p.ai[1] = 100000.0;
        p.vel = Vec2::new(0.0, 22.0);
        falling_star_step(&mut p, &w, &mut rng, &mut dust, &dctx, Some(&mut gore));
        assert_eq!(
            rng.ranges,
            vec![(0, 40), (0, 10), (0, 20), (16, 18), (10, 31), (-20, 21)],
            "the gate is drawn once, the type and the two NewGore kicks follow"
        );
        let g = gore.slot(0);
        assert!(g.active, "the taken gate spawns one gore");
        assert_eq!(g.gore_type, 17);
        assert_eq!(g.light, 1.0, "type 17 arms the gore light");
    }

    /// The Bee Arrow's swarm (`:78072-78097`): the odd-slot gates, the
    /// trail positions, the velocity jitters + oldVelocity/6, the
    /// beeType/beeDamage/beeKB draw order, the /3 base.
    #[test]
    fn the_bee_arrow_swarm_draws_in_order() {
        let mut p = shot(BEE_ARROW);
        p.damage = 30; // base 10
        let old = Vec2::new(6.0, 0.0);
        // The script interleaves: i0 (no gate) vx vy dmg, i1 gate vx vy
        // dmg, … — in the exact call order (all odd gates pass).
        let rolls = vec![
            0, 0, 1,        // i0: vx, vy, dmg
            0, 0, 0, 1,     // i1: gate, vx, vy, dmg
            0, 0, 1,        // i2
            0, 0, 0, 1,     // i3
            0, 0, 1,        // i4
            0, 0, 0, 1,     // i5
        ];
        let mut r = ScriptRng::new(rolls);
        let mut out = Vec::new();
        bee_arrow_kill(&p, old, false, &mut r, &mut out, 0);
        assert_eq!(out.len(), 6, "all gates passed");
        assert_eq!(out[0].kind, BEE);
        assert_eq!(out[0].damage, 11, "10 + Next(2)=1");
        assert_eq!(out[0].kb, 0.0);
        assert_eq!(out[0].vx, 1.0, "0*0.01 + 6/6");
        // The trail: bee i at position − (8,0)*i.
        assert_eq!(out[3].x, 1600.0 - 24.0);
        assert_eq!(out[3].y, 800.0);
        // An odd gate that fails skips the bee AND its draws.
        let mut r = ScriptRng::new(vec![
            0, 0, 1,        // i0
            1,              // i1 gate FAILS
            0, 0, 1,        // i2
            1,              // i3 fails
            0, 0, 1,        // i4
            1,              // i5 fails
        ]);
        let mut out = Vec::new();
        bee_arrow_kill(&p, old, false, &mut r, &mut out, 0);
        assert_eq!(out.len(), 3, "only the even slots");
        // Strong bees: the coin flip precedes the damage roll; a strong
        // bee is 566, damage 10 + Next(1,4), kb 0.5. i0 is the strong bee;
        // every odd gate fails (1) and i2/i4 take plain-bee draws, so the
        // script never runs off.
        let mut r = ScriptRng::new(vec![
            0, 0, 0, 2,     // i0: vx, vy, beeType Next(2)=0 → strong, Next(1,4)=2
        ]);
        let mut out = Vec::new();
        r.rolls.extend([
            1,              // i1 gate FAILS
            0, 0, 1, 0,     // i2: vx, vy, beeType=1 → plain, Next(2)=0
            1,              // i3 gate FAILS
            0, 0, 1, 0,     // i4
            1,              // i5 gate FAILS
        ]);
        bee_arrow_kill(&p, old, true, &mut r, &mut out, 0);
        assert_eq!(out[0].kind, GIANT_BEE);
        assert_eq!(out[0].damage, 12);
        assert_eq!(out[0].kb, 0.5);
        assert_eq!(out.len(), 3, "i0/i2/i4 — the odd gates failed");
    }

    /// The Chlorophyte bounce (`:18556-18579`): first bounce ×0.66, the
    /// reversal, the retarget lead, the 4-bounce kill.
    #[test]
    fn the_chlorophyte_bounce_machine() {
        let mut w = air();
        // A solid tile at (101, 50) — the arrow at (1600, 800) flying
        // right at 10 hits it (the box spans x 1600-1610 → 1610-1620).
        let t = w.tile_mut(101, 50).unwrap();
        t.kind = 1; // dirt
        t.flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = shot(CHLOROPHYTE_ARROW);
        p.damage = 100;
        let mut n = npc_at(1400.0, 700.0); // up-left of the bounce
        n.max_hp = 100;
        step(&mut p, &w, &[n], &[]);
        assert_eq!(p.ai[1], 1.0, "first bounce");
        assert_eq!(p.damage, 66, "(int)(100 * 0.66)");
        assert!(p.active);
        assert!(p.vel.x < 0.0 || p.vel.y < 0.0, "reversed/retargeted");
        // The bounce tick integrates the POST-bounce velocity: the C#
        // `UpdatePosition` dry arm (`:20464-20467`) steps `base.velocity`
        // (the reversed/retargeted value), NOT the pre-collision
        // `wetVelocity` (only the `base.wet` arm reads that, `:20460-
        // 20463`). The retarget aims up-left at the NPC, so the arrow
        // moves BACK (x decreases), not forward into the tile.
        assert!(p.pos.x < 1600.0, "the bounce steps the retargeted velocity");
        // The retarget aims at the NPC (within 800 px, clear line).
        let speed = p.vel.length();
        assert!((speed - 10.0).abs() < 1e-4, "the speed survives");
        // Three more bounces kill it (ai[1] reaches 4).
        for _ in 0..3 {
            // Re-arm the collision: put the arrow back against the tile.
            p.pos = Vec2::new(1600.0, 800.0);
            p.vel = Vec2::new(10.0, 0.0);
            step(&mut p, &w, &[], &[]);
        }
        assert!(!p.active, "the 4th bounce kills");
        assert_eq!(p.ai[1], 4.0);
    }

    /// F396 c2341 — the Chlorophyte bounce retarget honours the slot's
    /// `localNPCImmunity` row: C# `FindTargetWithLineOfSight` is an
    /// instance call (`targeter = this`), so the static scan skips every
    /// NPC with `projectile.localNPCImmunity[i] != 0` (`:46461-46464`).
    #[test]
    fn f396_the_chlorophyte_bounce_retarget_honours_local_immunity() {
        let mut w = air();
        let t = w.tile_mut(101, 50).unwrap();
        t.kind = 1; // dirt
        t.flags |= tr_core::tile::FLAG_ACTIVE;
        // Two NPCs: a NEAR one straight left (immune) and a FAR one
        // up-left (clear). The far aim has a strong upward component; the
        // near aim is almost horizontal.
        let near = || npc_at(1450.0, 800.0);
        let far = || npc_at(1100.0, 300.0);
        // Immune row `[1, 0]`: the near NPC is skipped, the far NPC taken.
        let mut p = shot(CHLOROPHYTE_ARROW);
        p.damage = 100;
        step(&mut p, &w, &[near(), far()], &[1, 0]);
        assert_eq!(p.ai[1], 1.0, "first bounce");
        assert!(p.active);
        assert!(
            p.vel.x < -5.0 && p.vel.y < -5.0,
            "retargets the far non-immune NPC (up-left), got {:?}",
            p.vel
        );
        // Control, immune row `[0, 0]`: the nearer NPC wins the scan.
        let mut q = shot(CHLOROPHYTE_ARROW);
        q.damage = 100;
        step(&mut q, &w, &[near(), far()], &[0, 0]);
        assert_eq!(q.ai[1], 1.0, "first bounce");
        assert!(
            q.vel.x < -9.0 && q.vel.y.abs() < 2.0,
            "without immunity the near NPC is targeted, got {:?}",
            q.vel
        );
        // All NPCs immune: no retarget; the pure reversal `-last` is kept
        // and `netUpdate` is not flagged.
        let mut r = shot(CHLOROPHYTE_ARROW);
        r.damage = 100;
        step(&mut r, &w, &[near()], &[1]);
        assert_eq!(r.ai[1], 1.0, "first bounce");
        assert_eq!(r.vel, Vec2::new(-10.0, 0.0), "reversed, no retarget");
        assert!(!r.net_update, "no retarget → no netUpdate");
    }

    /// The falling star's AI_005 slice: the ai[1] floor arms tileCollide,
    /// the alpha pulse bounces 50→200→0, the spin rides the direction.
    /// W4-g63: the 1/10 dust + 1/20 gore gates are re-armed — the state
    /// census runs on a scratch pool + permissive ctx + a seeded stream.
    #[test]
    fn the_falling_star_pulse_and_floor() {
        let w = air();
        let mut dust = tr_core::particles::DustPool::new();
        let dctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * tr_core::TILE_PX, w.height as f32 * tr_core::TILE_PX),
            max_dust_to_draw: 6000,
        };
        let mut rng = ScriptRng::new(vec![
            7, 1, 1, // p tick 1: hum 20+Next(40), dust gate, gore gate
            1, 1, // p tick 2: dust gate, gore gate (the cooldown holds)
            0, 1, 1, // q tick 1: hum, dust gate, gore gate
            1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // q ticks 2-7
            1, 1, // q tick 8
        ]);
        let mut p = shot(FALLING_STAR);
        p.ai[1] = 900.0; // the floor below the star
        p.vel = Vec2::new(0.0, 22.0);
        assert!(!p.tile_collide);
        falling_star_step(&mut p, &w, &mut rng, &mut dust, &dctx, None);
        assert!(!p.tile_collide, "above the floor: falls through");
        assert_eq!(p.alpha, 75, "50 + 25");
        assert_eq!(p.light, 0.9);
        // S1-E-21h d75 — the hum: the first tick re-arms 20 + Next(40)
        // and queues the Item9 cue; the cooldown holds the next tick.
        assert_eq!(p.sound_delay, 27, "20 + the scripted 7");
        // The cue carries the WRITE-TIME position (before the movement tail
        // steps `p.pos` to y 822): the C# queues at `base.position`.
        assert_eq!(p.wants_sound, Some((2, 9, 1600.0, 800.0, 0.0, 1.0)));
        // The C# draw order on this tick: the hum re-arm (0,40) first, then
        // the re-armed dust (0,10) + gore (0,20) gates (`:24250-24257`).
        assert_eq!(rng.ranges, vec![(0, 40), (0, 10), (0, 20)]);
        p.wants_sound = None;
        p.pos.y = 950.0;
        falling_star_step(&mut p, &w, &mut rng, &mut dust, &dctx, None);
        assert!(p.tile_collide, "below the floor: collides");
        assert_eq!(p.wants_sound, None, "the cooldown holds");
        assert_eq!(rng.ranges.len(), 5, "no second re-arm roll; dust+gore only");
        // Drive the pulse to the 200 cap and the flip: 50 +25×6 = 200 on
        // step 6 (NOT > 200, no flip yet); step 7 rolls 225 → clamps 200
        // and flips localAI[0] to −1.
        let mut q = shot(FALLING_STAR);
        q.ai[1] = 100000.0;
        for _ in 0..7 {
            falling_star_step(&mut q, &w, &mut rng, &mut dust, &dctx, None);
        }
        assert_eq!(q.alpha, 200);
        assert_eq!(q.local_ai[0], -1.0, "the cap flips the pulse");
        falling_star_step(&mut q, &w, &mut rng, &mut dust, &dctx, None);
        assert_eq!(q.alpha, 175, "200 − 25");
    }

    /// F396 c2345 — the falling star's blocked move follows C#
    /// `HandleMovement`: `TileCollision` + `SlopeCollision` clip the last
    /// step before the terminal `position += velocity; Kill()`
    /// (`:19869-19873`), and the `flag` block draws the tile-cut `Next(3)`
    /// (`:17964`) ahead of the `Kill()` spawn.
    #[test]
    fn f396_the_falling_star_collision_steps_post_collision_and_draws_next3() {
        let mut w = air();
        let t = w.tile_mut(101, 50).unwrap();
        t.kind = 1; // dirt
        t.flags |= tr_core::tile::FLAG_ACTIVE;
        let mut dust = tr_core::particles::DustPool::new();
        let dctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * tr_core::TILE_PX, w.height as f32 * tr_core::TILE_PX),
            max_dust_to_draw: 6000,
        };
        // The 19×19 star sits at y 780 (bottom 799, 1 px above the tile row
        // 50 = y 800) falling at 22 px/tick: TileCollision clips the step to
        // 1 px, so the terminal else leaves it at y 781 (flush on the tile),
        // NOT the unclipped 802 inside the tile.
        let mut p = shot(FALLING_STAR);
        p.ai[0] = 1.0;
        p.ai[1] = 700.0; // the floor arms tileCollide
        p.pos = Vec2::new(1600.0, 780.0);
        p.vel = Vec2::new(0.0, 22.0);
        p.damage = 10;
        p.friendly = true;
        p.owner = 0;
        let tl = p.time_left;
        let mut rng = ScriptRng::new(vec![7, 1, 1, 0]);
        falling_star_step(&mut p, &w, &mut rng, &mut dust, &dctx, None);
        assert_eq!(
            rng.ranges,
            vec![(0, 40), (0, 10), (0, 20), (0, 3)],
            "hum, dust gate, gore gate, then the :17964 tile-cut Next(3)"
        );
        assert!(!p.active, "the star dies on the blocked move");
        assert_eq!(p.time_left, 0);
        assert_eq!(p.kill_time_left, tl, "kill_time_left captures the pre-zero life");
        assert_eq!(p.vel, Vec2::new(0.0, 1.0), "post-collision velocity");
        assert_eq!(
            p.pos,
            Vec2::new(1600.0, 781.0),
            "the Kill-time position stops flush on the tile face"
        );
        // `damage > 0` fails: the `:17964` gate is false, but the `Next(3)`
        // first-operand draw STILL happens (C# short-circuits only after it).
        let mut p0 = shot(FALLING_STAR);
        p0.ai[0] = 1.0;
        p0.ai[1] = 700.0;
        p0.pos = Vec2::new(1600.0, 780.0);
        p0.vel = Vec2::new(0.0, 22.0);
        p0.damage = 0;
        let mut rng0 = ScriptRng::new(vec![7, 1, 1, 0]);
        falling_star_step(&mut p0, &w, &mut rng0, &mut dust, &dctx, None);
        assert_eq!(
            rng0.ranges,
            vec![(0, 40), (0, 10), (0, 20), (0, 3)],
            "the :17964 Next(3) draws even when damage == 0"
        );
        assert!(!p0.active, "the kill itself is not gated on damage");
    }

    /// The pool seam end-to-end: a Holy Arrow killed by the lifetime
    /// block spawns its star through the death hook (the moonlord-trail
    /// precedent), the star rowed and aimed. The arrow sits at y 1600
    /// so the star's 600-900 px upward offset stays inside the world
    /// (the out-of-world guard would eat a negative-Y spawn).
    #[test]
    fn the_pool_death_hook_spawns_the_star() {
        let mut w = air();
        let mut pool = ProjectilePool::new();
        let slot = pool
            .spawn_with_data_ai_owned(HOLY_ARROW, 0, 1600.0, 1600.0, 10.0, 0.0, 30, 2.0, 0.0, 0.0)
            .expect("the arrow");
        pool.slots_mut()[slot].time_left = 1;
        pool.update(
            &mut w,
            &mut [],
            None,
            None,
            None,
            YoyoInputs::default(),
            FlailInputs::default(),
            &mut tr_core::UnifiedRandom::new(7),
            0,
            true,
        );
        assert!(!pool.slots()[slot].active, "the arrow died");
        let star = pool
            .slots()
            .iter()
            .find(|p| p.active && p.kind == FALLING_STAR)
            .expect("the star spawned");
        assert_eq!(star.damage, 10, "30/3");
        assert_eq!(star.ai[0], 1.0);
        assert_eq!(star.ai[1], 1600.0, "the death-Y floor");
        assert!(!star.tile_collide, "the star row's false survives");
        assert!(star.pos.y < 1600.0, "the star spawns above");
    }

    /// The pool seam: a Bee Arrow's death spawns the swarm through the
    /// death hook — the bees carry the row's box/extraUpdates and the
    /// `penetrate = 2` override (`:78093`).
    #[test]
    fn the_pool_death_hook_spawns_the_bee_swarm() {
        let mut w = air();
        let mut pool = ProjectilePool::new();
        let slot = pool
            .spawn_with_data_ai_owned(BEE_ARROW, 0, 1600.0, 1600.0, 6.0, 0.0, 30, 2.0, 0.0, 0.0)
            .expect("the arrow");
        pool.slots_mut()[slot].time_left = 1;
        pool.update(
            &mut w,
            &mut [],
            None,
            None,
            None,
            YoyoInputs::default(),
            FlailInputs::default(),
            &mut tr_core::UnifiedRandom::new(7),
            0,
            true,
        );
        assert!(!pool.slots()[slot].active, "the arrow died");
        let bees: Vec<_> = pool
            .slots()
            .iter()
            .filter(|p| p.active && (p.kind == BEE || p.kind == GIANT_BEE))
            .collect();
        assert!((3..=6).contains(&bees.len()), "the even slots + the odd gates");
        for b in &bees {
            assert_eq!(b.penetrate, 2, "the :78093 override");
            assert!(b.damage >= 10, "the /3 base 10 + the bee roll");
            assert_eq!(b.extra_updates, 3, "the bee row's extraUpdates");
        }
    }
}
