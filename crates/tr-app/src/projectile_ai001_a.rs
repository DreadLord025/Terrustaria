//! S1-D-5 slice A — `AI_001`'s per-type arms for the LOW-id rowed kinds
//! (`Projectile.cs:54933-58760`, the aiStyle-1 inline region). The port ran
//! ONE generic flight (`projectile.rs::ai_style1_flight`) for every rowed
//! aiStyle-1 kind; the C# has ~142 per-type branches. This module ports the
//! 17 lowest-id kinds whose branches need no NPC scan; slice B takes the
//! higher ids (≥ 449) disjointly — the kind set is [`SLICE_A_KINDS`] below
//! and is recorded in ROADMAP S1-D-5 / ANALYSIS "aiStyle-1 per-type arms".
//!
//! Kind set (all rowed in `projectile/data.rs`, C# `SetDefaults` aiStyle 1):
//! 14 MusketBall, 81 WoodenArrowHostile, 82 FlamingArrowHostile,
//! 83 EyeLaser, 84 DeathLaser (the Probe's laser, S1-D-3-wire-destroyer),
//! 98 TrapDart, 100 DestroyerLaser, 180 PirateArrow, 184 SuperDart,
//! 248 FlowerPowPetal, 259 GolemEyeBeam, 270 Skull, 299 Shadowflames
//! (W4-c3, the Giant Cursed Skull's bolt), 325 FlamingWood,
//! 389 MiniRetinaLaser, 436 BrainScrambler, 438 RayGunner.
//!
//! C# structure preserved (the per-kind hooks above the flight, the shared
//! `flag3` counter switch `:56908-57004`, the gravity else-if chain
//! `:57852-58545`, the rotation tail chain `:58547-58717`, the ±16 clamp
//! `:58718-58734`): every kind here except 81 and 82 is on the `flag3 =
//! false` skip list, so its flight counter rests at 0 and the generic
//! `ai[0] >= 15f` gravity arm (`:58533-58544`) is unreachable — a laser,
//! bullet or dart flies exactly straight, as in vanilla. 81 keeps the
//! counter and takes its own 20-tick / 0.07 gravity arm (`:57852-57859`);
//! 82 is off the skip list too and takes the generic 15/0.1 arm.
//!
//! RNG: none of the ported STATE paths draws `Main.rand` — every rand in
//! these kinds' C# blocks feeds dust/sound only (the skull's `:57042-57050`
//! burst + `:57641-57648` trail, the flaming wood's `:56124-56138` dust,
//! the shadowflames' `:57599-57618` burst + trail, the scrambler's light
//! `:55113`). The three dust arcs that are re-armed (270, 299 and 325) DO
//! draw, and after AI001a-125 they draw from the caller's
//! `UpdateProjectiles` stream (`Main.cs:18055-18058`) at their C# statement
//! positions through [`ai001_slice_a_dust`]; every other kind's tick
//! consumes no rng at all. [`ai001_slice_a`] is the test-only scratch entry
//! (its own throwaway stream + pool), never the live sim path.
//!
//! Movement is the port's documented tile-model stand-in (the same
//! destination-box probe `ai_style1_flight` uses, `HandleMovement`'s
//! default arm `:19844-19848`); the C# rotation tail runs BEFORE the clamp
//! (`:58547` then `:58718`), which this module keeps — the generic
//! `ai_style1_flight` keeps its own pre-existing order for the other kinds
//! (byte-identical, A/B-pinned by the tests below).
//!
//! `base.direction` reads (`:58564-58572`, `:58629-58634`) use the port's
//! velocity-sign stand-in — the same substitution `ai_book_of_skulls`
//! makes (the C# updates `direction` from `velocity.X`'s sign after each
//! sub-step's movement, `:17026-17036` + `AutomaticallyChangesDirection`
//! `:17292-17299`, which is true for aiStyle 1).

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::npc::Npc;
use crate::projectile::{
    Projectile, BRAIN_SCRAMBLER, DESTROYER_LASER, EYE_LASER, FLOWER_POW_PETAL, FLAMING_WOOD,
    FLAMING_ARROW_HOSTILE, GOLEM_EYE_BEAM, MINI_RETINA_LASER, MUSKET_BALL, PIRATE_ARROW,
    PROBE_LASER, RAY_GUNNER, SHADOWFLAMES, SKULL, TRAP_DART, TRAP_SUPERDART, WOODEN_ARROW_HOSTILE,
};

/// The slice-A kind set — slice B must take ids ≥ 449 disjointly
/// (ROADMAP S1-D-5). 185 (TrapSpikyBall) is deliberately NOT here: the
/// C# `SetDefaults` gives it aiStyle **14** (`Projectile.cs:2751-2761`);
/// its row carried aiStyle 1 until the S1-D-5/S1-D-4c data-row fix split it
/// onto its own style-14 arm.
pub(crate) const SLICE_A_KINDS: [u16; 17] = [
    MUSKET_BALL,          // 14
    WOODEN_ARROW_HOSTILE, // 81
    FLAMING_ARROW_HOSTILE, // 82
    EYE_LASER,            // 83
    PROBE_LASER,          // 84 (S1-D-3-wire-destroyer: the Probe's laser)
    TRAP_DART,            // 98
    DESTROYER_LASER,      // 100
    PIRATE_ARROW,         // 180
    TRAP_SUPERDART,       // 184
    FLOWER_POW_PETAL,     // 248
    GOLEM_EYE_BEAM,       // 259
    SKULL,                // 270
    SHADOWFLAMES,         // 299 (W4-c3: the Giant Cursed Skull's bolt)
    FLAMING_WOOD,         // 325
    MINI_RETINA_LASER,    // 389
    BRAIN_SCRAMBLER,      // 436
    RAY_GUNNER,           // 438
];

/// The dispatch gate: only these kinds leave the generic `ai_arrow` arm.
pub(crate) fn handles(kind: u16) -> bool {
    SLICE_A_KINDS.contains(&kind)
}

/// The per-kind gravity arm of the `:57852-58545` else-if chain. Every
/// slice-A kind except 81 and 82 rests its counter (`flag3 = false`), so
/// the chain's generic `ai[0] >= 15f` tail is unreachable for them; 82
/// keeps the counter and takes that tail (`:58533-58544`).
enum Gravity {
    /// `flag3 = false` (`:56910-57000`): `ai[0]` never increments, no
    /// gravity arm fires — straight flight.
    Rest,
    /// `:57852-57859` - `if (ai[0] >= 20f) { ai[0] = 20f;
    /// velocity.Y += 0.07f; }` (the hostile wooden arrow).
    HostileArrow,
    /// `:58533-58544` — the generic arrow arm: `if (ai[0] >= 15f) {
    /// ai[0] = 15f; velocity.Y += 0.1f; }` (`flag4` false — the 1006
    /// inversion is not a slice-A kind). The hostile FlamingArrow 82.
    GenericArrow,
}

/// The per-kind rotation tail of the `:58547-58717` chain.
enum Rot {
    /// `:58713-58716` — `rotation = Atan2(vy, vx) + 1.57f` (the literal
    /// 1.57, not π/2 — the C# spells the constant).
    Default,
    /// `:58551-58561` — the petal spins by `(|vx| + |vy|) * 0.05f`,
    /// signed by `velocity.X < 0f`.
    Petal,
    /// `:58562-58573` — `spriteDirection = direction`; the sprite faces
    /// the flight direction, mirrored when `direction < 0`.
    Skull,
    /// `:58627-58635` — `rotation = ToRotation() + π`, plus another π
    /// when `direction == -1`.
    Scrambler,
    /// `:58709-58712` — `rotation = ToRotation() - π/2`.
    FlamingWood,
}

/// `AI_001` for one slice-A kind: the per-type hooks in the C#'s own
/// order, then the shared counter/gravity/rotation/clamp tail, then the
/// movement stand-in. `owner` is the owner player's center (the pool's
/// `Main.player[owner]` channel) — only the skull's homing reads it.
///
/// AI001a-125 — TEST-ONLY scratch entry. The live sim (`ProjectilePool::
/// update_dust`) calls [`ai001_slice_a_dust`] with the real
/// `UpdateProjectiles` stream + live dust pool; this wrapper keeps the
/// witness tests' one-call shape with its own throwaway stream/pool. It
/// must never be the dispatch target: the private `UnifiedRandom::new(0)`
/// silently swallowed the 270/325 dust draws instead of advancing the
/// shared stream.
#[cfg(test)]
pub(crate) fn ai001_slice_a(
    p: &mut Projectile,
    world: &World,
    owner: Option<(f32, f32)>,
    npcs: &[Npc],
    immune: &[i32],
) {
    // W4-g63 — the dust-free scratch entry (the `ProjectilePool::update`
    // precedent): the witnesses below run the flight on a scratch pool;
    // the live sim threads the real pool through [`ai001_slice_a_dust`].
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
    ai001_slice_a_dust(p, world, owner, &mut rng, &mut dust, &ctx, npcs, immune);
}

/// W4-g63 — the full slice-A step with the caller's `UpdateProjectiles`
/// stream + the live dust pool: the 270 Skull's first-tick burst
/// (`:57042-57050`) + per-tick trail (`:57641-57648`), the 325 Flaming
/// Wood's `alpha == 0` window (`:56121-56139`) and the 299 Shadowflames'
/// tick-6 burst + post-6 trail (`:57599-57618`) are RE-ARMED at their C#
/// statement positions. Every other kind's stream stays untouched.
/// W4-f20 F7: `npcs`/`immune` feed the Harpy-charm tail (`:58735-58759`)
/// in `finish` — the slice-A kinds are not arrows (the producer's `arrow`
/// gate never charms them), so the tail is the two-bit no-op for them.
pub(crate) fn ai001_slice_a_dust(
    p: &mut Projectile,
    world: &World,
    owner: Option<(f32, f32)>,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    npcs: &[Npc],
    immune: &[i32],
) {
    // `Projectile.cs:56552-56599` — the shared `alpha -= 15` fade switch
    // runs above the per-type hooks. The slice-A members of its case list
    // are 14/83/84/100/180/389 (`:56554-56574`); 180/389 spawn at alpha 255
    // (`:2702`, `:4771`) and fade in over 17 calls. The other slice-A kinds
    // take their own fades below (259 `-10`, 325 `-100`, 436 `-40`).
    if matches!(
        p.kind,
        MUSKET_BALL | EYE_LASER | PROBE_LASER | DESTROYER_LASER | PIRATE_ARROW | MINI_RETINA_LASER
    ) {
        if p.alpha > 0 {
            p.alpha -= 15;
        }
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }
    match p.kind {
        // `:56913` case 14 — no per-type hook at all: the musket ball is
        // a straight bullet (the generic flight's gravity was the bug).
        MUSKET_BALL => finish(p, world, false, Gravity::Rest, Rot::Default, npcs, immune),
        // `:56295-56299` — the first-tick sound latch: the C# plays
        // `SoundID.Item5` BEFORE setting `ai[1] = 1f` (S1-E-21h: the cue
        // rides the latch helper below), then the counter runs (`flag3`
        // true — 81 is not on the skip list) into the 20/0.07 gravity arm.
        WOODEN_ARROW_HOSTILE => {
            latch_ai1(p, 5, rng); // Projectile.cs:56295-56299
            finish(p, world, true, Gravity::HostileArrow, Rot::Default, npcs, immune);
        }
        // `:56295-56299` — the 81/82 shared latch arm: the C# plays
        // `SoundID.Item5` for BOTH 81 and 82, then `ai[1] = 1f` (the code
        // queues it via `latch_ai1(p, 5)`). 82 is NOT on the flag3 skip list
        // (`:56910-57000`) so the counter runs, and NOT on the 81/91 gravity arm
        // (`:57852`) — it takes the GENERIC arrow gravity (`:58533-58544`: at 15
        // ticks `ai[0] = 15`, `velocity.Y += 0.1f`), unlike the wooden twin's 20/0.07. The
        // ElfArcher's shot (S1-D-3 W-6). The per-tick flame dust
        // (`Projectile.cs:17046-17049` in 1.4.6.2: `Dust.NewDust` type 6
        // for types 2/82) IS ported: the pool snapshots it as
        // `DustBurst::ArrowTrail` post-move (`projectile.rs:49304-49317`)
        // and drains it at the pass tail (`world_sim/projectiles.rs:2048`,
        // the documented queue→drain deviation — ANALYSIS "The projectile
        // dust sites" batch 1; c1880).
        FLAMING_ARROW_HOSTILE => {
            latch_ai1(p, 5, rng); // Projectile.cs:56295-56299 (SoundID.Item5)
            finish(p, world, true, Gravity::GenericArrow, Rot::Default, npcs, immune);
        }
        // `:56178-56182` — `ai[1] = 1f` + `SoundID.Item33` (S1-E-21h).
        EYE_LASER => {
            latch_ai1(p, 33, rng); // Projectile.cs:56178-56182
            finish(p, world, false, Gravity::Rest, Rot::Default, npcs, immune);
        }
        // `:56240-56244` — `ai[1] = 1f` + `SoundID.Item12` (S1-E-21h); 84 is
        // on the `flag3 = false` skip list (`:56919`) — straight flight.
        PROBE_LASER => {
            latch_ai1(p, 12, rng); // Projectile.cs:56240-56244
            finish(p, world, false, Gravity::Rest, Rot::Default, npcs, immune);
        }
        // `:56260-56264` — `ai[1] = 1f` + `SoundID.Item17` (S1-E-21h).
        TRAP_DART => {
            latch_ai1(p, 17, rng); // Projectile.cs:56260-56264
            finish(p, world, false, Gravity::Rest, Rot::Default, npcs, immune);
        }
        // `:56255-56259` — `ai[1] = 1f` + `SoundID.Item33` (S1-E-21h).
        DESTROYER_LASER => {
            latch_ai1(p, 33, rng); // Projectile.cs:56255-56259
            finish(p, world, false, Gravity::Rest, Rot::Default, npcs, immune);
        }
        // `:56300-56304` — the sound (`SoundID.Item11`) plays BEFORE the
        // latch in the C# (S1-E-21h: the helper keeps that order).
        PIRATE_ARROW => {
            latch_ai1(p, 11, rng); // Projectile.cs:56300-56304
            finish(p, world, false, Gravity::Rest, Rot::Default, npcs, immune);
        }
        // `:56270-56274` — `ai[1] = 1f` + `SoundID.Item17` (S1-E-21h).
        TRAP_SUPERDART => {
            latch_ai1(p, 17, rng); // Projectile.cs:56270-56274
            finish(p, world, false, Gravity::Rest, Rot::Default, npcs, immune);
        }
        // `:56305-56309` — the sound-then-latch pair (`SoundID.Item17`,
        // S1-E-21h); the spin tail is `:58551-58561`.
        FLOWER_POW_PETAL => {
            latch_ai1(p, 17, rng); // Projectile.cs:56305-56309
            finish(p, world, false, Gravity::Rest, Rot::Petal, npcs, immune);
        }
        GOLEM_EYE_BEAM => {
            // `:56188-56192` — `ai[1] = 1f` + `SoundID.Item33` (S1-E-21h).
            latch_ai1(p, 33, rng);
            // `:57662-57672` — the alpha fade-in: `alpha -= 10`, clamp 0.
            if p.alpha > 0 {
                p.alpha -= 10;
            }
            if p.alpha < 0 {
                p.alpha = 0;
            }
            finish(p, world, false, Gravity::Rest, Rot::Default, npcs, immune);
        }
        SKULL => skull(p, world, owner, rng, dust, dust_ctx, npcs, immune),
        // W4-c3 / AI001a-131 — `Projectile.cs:57594-57619` — the
        // Shadowflames bolt's `localAI[0]` counter: at 6 the Item8 cast cue
        // AND the 40-dust burst fire (`:57598-57606`), then the counter
        // increments; past 6 the per-tick 3-dust trail (`:57611-57618`).
        // Both loops ride the caller's stream through
        // `projectile_trail_dust::shadowflames_dust`, fed the
        // PRE-increment counter. The bolt is on the `flag3 = false` skip
        // list (`:56944`) — the counter rests, no gravity; the default
        // rotation tail + the +16 clamp + the free move (tileCollide
        // false) ride `finish`.
        SHADOWFLAMES => {
            if p.local_ai[0] == 6.0 {
                // `:57598` — `SoundEngine.PlaySound(SoundID.Item8,
                // base.position)` (the S1-E-21h cue seam). The id-2 case's
                // pitch roll `Main.rand.Next(-6, 7)` (`LegacySoundPlayer.cs:632`)
                // draws inline here, BEFORE the 40-dust burst (c17529); the
                // drain replays it from `wants_sound_prepitch` (no second draw).
                p.wants_sound_prepitch = Some(rng.next_range(-6, 7));
                p.wants_sound = Some((2, 8, p.pos.x, p.pos.y, 0.0, 1.0));
            }
            // `:57599-57618` — the 40-dust burst at 6 and the 3-dust trail
            // past 6 (the counter is read BEFORE the `:57608` increment).
            crate::projectile_trail_dust::shadowflames_dust(
                &crate::projectile_trail_dust::TrailSlot::of(p),
                p.local_ai[0], rng, dust, dust_ctx, world,
            );
            p.local_ai[0] += 1.0;
            finish(p, world, false, Gravity::Rest, Rot::Default, npcs, immune);
        }
        FLAMING_WOOD => {
            // `:56113-56145` — `alpha -= 100` clamp 0; the light plot
            // (`:56120`) stays skipped.
            p.alpha -= 100;
            if p.alpha < 0 {
                p.alpha = 0;
            }
            // `:56121-56139` — W4-g63: the `alpha == 0` dust window
            // RE-ARMED (the Next(3)/Next(10)/Next(4)/Next(5) draws ride
            // the pass's stream at their C# positions).
            if p.alpha == 0 {
                crate::projectile_trail_dust::flaming_wood_dust(
                    &crate::projectile_trail_dust::TrailSlot::of(p),
                    rng, dust, dust_ctx, world,
                );
            }
            // `:56140-56144` — `ai[1] = 1f` + `SoundID.Item42`: a plain
            // legacy id-2 style (`new LegacySoundStyle(2, 42)`,
            // `SoundID.cs:498`), NOT a trackable — `LegacySoundPlayer` case 2
            // plays `Item_42` and draws the default
            // `Main.rand.Next(-6, 7) * 0.01f` pitch (`LegacySoundPlayer.cs:
            // 607`, `:631-633`). The S1-E-21h "trackable" deferral was a
            // misclassification (c1881); the queue payload is the same
            // legacy id-2 pair the other arms queue.
            latch_ai1(p, 42, rng);
            finish(p, world, false, Gravity::Rest, Rot::FlamingWood, npcs, immune);
        }
        // `:56245-56249` — `ai[1] = 1f` + `SoundID.Item12` (S1-E-21h).
        MINI_RETINA_LASER => {
            latch_ai1(p, 12, rng); // Projectile.cs:56245-56249
            finish(p, world, false, Gravity::Rest, Rot::Default, npcs, immune);
        }
        BRAIN_SCRAMBLER => {
            // `:55090-55114` — the head block: the latch, the alpha fade,
            // the sprite direction and the 3-tick frame machine.
            latch_ai1(p, 12, rng); // :55092-55096 (SoundID.Item12, S1-E-21h)
            p.alpha -= 40; // :55097-55101
            if p.alpha < 0 {
                p.alpha = 0;
            }
            // `:55102` — `spriteDirection = base.direction` (the persisted
            // pre-move facing, updated after the movement in `finish`).
            p.sprite_direction = if p.direction < 0 { -1 } else { 1 };
            // `:55103-55112` — `frameCounter++`, at 3: `frame++`,
            // `frameCounter = 0`, wrap at 4. The light (`:55113`) SKIPPED.
            p.frame_counter += 1;
            if p.frame_counter >= 3 {
                p.frame += 1;
                p.frame_counter = 0;
                if p.frame >= 4 {
                    p.frame = 0;
                }
            }
            finish(p, world, false, Gravity::Rest, Rot::Scrambler, npcs, immune);
        }
        RAY_GUNNER => {
            // `:55777-55780` — the light plot only (SKIPPED).
            // `:56203-56207` — `ai[1] = 1f` + `SoundID.Item12` (S1-E-21h).
            latch_ai1(p, 12, rng);
            // `:56609-56620` — the speed-scaled fade: `num109 =
            // (float)Math.Sqrt(vx*vx + vy*vy)` (a DOUBLE sqrt cast back
            // to float), `alpha -= (byte)((double)num109 * 0.9)` while
            // positive, clamp 0. The `byte` cast truncates toward zero and
            // keeps the low 8 bits (unchecked wrap mod 256); a saturating
            // float→u8 cast would only differ above speed 284.
            let speed = ((p.vel.x * p.vel.x + p.vel.y * p.vel.y) as f64).sqrt() as f32;
            if p.alpha > 0 {
                p.alpha -= ((speed as f64 * 0.9) as i64 & 0xff) as i32;
            }
            if p.alpha < 0 {
                p.alpha = 0;
            }
            finish(p, world, false, Gravity::Rest, Rot::Default, npcs, immune);
        }
        _ => unreachable!("the dispatch gates on SLICE_A_KINDS"),
    }
}

/// The `ai[1] == 0f → ai[1] = 1f` first-tick latch every laser/dart arm
/// in the `:56178-56309` chain shares. S1-E-21h: the arm's `SoundID.ItemN`
/// cue queues with the latch — `base.position`, the legacy id-2 style
/// play. The C# orders the play before the latch on 81/180/248 and after
/// it on the rest; the gameplay pitch roll (`Main.rand.Next(-6, 7)`,
/// `LegacySoundPlayer.cs:632`) draws inline here on the `UpdateProjectiles`
/// stream, BEFORE the arm's own dust draws (c17529), and rides
/// `wants_sound_prepitch` so the drain replays it without a second draw.
fn latch_ai1(p: &mut Projectile, style: i32, rng: &mut dyn DropRng) {
    if p.ai[1] == 0.0 {
        p.wants_sound_prepitch = Some(rng.next_range(-6, 7));
        p.wants_sound = Some((2, style, p.pos.x, p.pos.y, 0.0, 1.0));
        p.ai[1] = 1.0;
    }
}

/// The XNA `Vector2.Length()` rounding (`(float)Math.Sqrt(X * X + Y * Y)`):
/// the sum is f32, the sqrt is taken in double, cast back to f32.
#[inline]
fn xna_length(v: Vec2) -> f32 {
    ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32
}

/// The Skull 270 — the Skeletron head's expert spin shot
/// (`Projectile.cs:57019-57052` the homing, `:57620-57660` the
/// alpha/frame block, `:58562-58573` the rotation tail). `flag3 = false`
/// (`:56937`), so the counter rests and the generic gravity never fires;
/// the shot steers at the player only inside the `30 < ai[1] < 110`
/// window and accelerates 2%/tick below the speed 18.
fn skull(
    p: &mut Projectile,
    world: &World,
    owner: Option<(f32, f32)>,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    npcs: &[Npc],
    immune: &[i32],
) {
    // `:57021-57023` — `Player.FindClosest(Center, 1, 1)` then `ai[1]++`.
    // The port has one player: the owner center IS the closest player
    // (the pool's `Main.player[owner]` stand-in). No owner resolved →
    // no steer target (the C# always has a player; recorded in ANALYSIS).
    p.ai[1] += 1.0;
    // `:57024-57033` — the steer window: blend the velocity toward the
    // player at the weight 25, then re-normalise to the cached speed.
    if p.ai[1] < 110.0 && p.ai[1] > 30.0 {
        if let Some((ox, oy)) = owner {
            let speed = xna_length(p.vel);
            let cx = p.pos.x + p.w * 0.5;
            let cy = p.pos.y + p.h * 0.5;
            let mut toward = Vec2::new(ox - cx, oy - cy);
            let len = xna_length(toward);
            // XNA `Normalize()` on a zero vector is undefined; the port
            // keeps zero (a skull spawned on the player's center).
            if len > 0.0 {
                toward /= len;
            }
            toward *= speed;
            p.vel = (p.vel * 24.0 + toward) / 25.0;
            let len = xna_length(p.vel);
            if len > 0.0 {
                p.vel = p.vel / len * speed;
            }
        }
    }
    // `:57034-57037` — `if (velocity.Length() < 18f) velocity *= 1.02f`.
    if xna_length(p.vel) < 18.0 {
        p.vel *= 1.02;
    }
    // `:57038-57051` — the first-tick latch: `SoundID.Item8` (S1-E-21h d76,
    // `:57041` — `base.position`) and the 10× dust-5 burst (`:57042-57050`)
    // share the ONE C# `localAI[0] == 0f` guard, so both fire together.
    if p.local_ai[0] == 0.0 {
        p.local_ai[0] = 1.0;
        // `:57041` / `LegacySoundPlayer.cs:632` — the Item8 play's case-2
        // pitch roll `Main.rand.Next(-6, 7)` draws inline BEFORE the 10-dust
        // burst (`:57042-57050`); the drain replays it (c17529).
        p.wants_sound_prepitch = Some(rng.next_range(-6, 7));
        p.wants_sound = Some((2, 8, p.pos.x, p.pos.y, 0.0, 1.0));
        crate::projectile_trail_dust::skull_first_burst(
            &crate::projectile_trail_dust::TrailSlot::of(p),
            rng, dust, dust_ctx, world,
        );
    }
    // `:57626-57638` — `alpha = 0` (the fade below it is a no-op for
    // 270), `frame++` wrapping at 2.
    p.alpha = 0;
    p.frame += 1;
    if p.frame > 2 {
        p.frame = 0;
    }
    // `:57639-57648` — W4-g63: the 2× dust 5 trail RE-ARMED (the
    // `type == 270` arm; the 837 twin is `ai_book_of_skulls`' kind).
    crate::projectile_trail_dust::skull_trail(
        &crate::projectile_trail_dust::TrailSlot::of(p),
        rng, dust, dust_ctx, world,
    );
    // 270 falls through the gravity chain to the generic `ai[0] >= 15f`
    // tail (`:58533-58544`), unreachable with the resting counter.
    finish(p, world, false, Gravity::Rest, Rot::Skull, npcs, immune);
}

/// The shared tail: the `flag3` counter (`:57001-57004`), the per-kind
/// gravity arm, the rotation tail (`:58547-58717`), the `flag8` clamp
/// (`:58718-58734` — only the +16 bound; the −16 bound is `flag4`'s,
/// kind 1006 only, not a slice-A kind), then the movement stand-in.
/// W4-f20 F7: the Harpy-charm tail (`:58735-58759`) runs after the clamp,
/// before the movement — the C#'s own slot.
fn finish(
    p: &mut Projectile,
    world: &World,
    count_flight: bool,
    gravity: Gravity,
    rot: Rot,
    npcs: &[Npc],
    immune: &[i32],
) {
    // `Projectile.cs:57001-57004` — `if (flag3) ai[0]++`.
    if count_flight {
        p.ai[0] += 1.0;
    }
    match gravity {
        Gravity::Rest => {}
        // `Projectile.cs:57852-57858`.
        Gravity::HostileArrow => {
            if p.ai[0] >= 20.0 {
                p.ai[0] = 20.0;
                p.vel.y += 0.07;
            }
        }
        // `Projectile.cs:58533-58544` — the generic arrow gravity (the
        // hostile FlamingArrow 82; `flag4` false, so the +0.1 branch).
        Gravity::GenericArrow => {
            if p.ai[0] >= 15.0 {
                p.ai[0] = 15.0;
                p.vel.y += 0.1;
            }
        }
    }
    // The rotation tail chain, in the C#'s order BEFORE the clamp.
    // C# `Math.Atan2` is double precision (`(float)Math.Atan2(...)`).
    let angle = (p.vel.y as f64).atan2(p.vel.x as f64) as f32;
    match rot {
        // `Projectile.cs:58715`.
        Rot::Default => p.rot = angle + 1.57,
        // `Projectile.cs:58551-58561`.
        Rot::Petal => {
            let spin = (p.vel.x.abs() + p.vel.y.abs()) * 0.05;
            if p.vel.x < 0.0 {
                p.rot -= spin;
            } else {
                p.rot += spin;
            }
        }
        // `Projectile.cs:58562-58572` — `spriteDirection = direction`; the
        // rotation faces the flight, mirrored when `direction < 0`. `direction`
        // is the pre-move facing (updated after movement below, `:17026-17036`).
        Rot::Skull => {
            p.sprite_direction = p.direction;
            p.rot = if p.direction < 0 {
                (0.0 - p.vel.y as f64).atan2(0.0 - p.vel.x as f64) as f32
            } else {
                angle
            };
        }
        // `Projectile.cs:58627-58635`.
        Rot::Scrambler => {
            p.rot = angle + std::f32::consts::PI;
            if p.direction == -1 {
                p.rot += std::f32::consts::PI;
            }
        }
        // `Projectile.cs:58709-58712`.
        Rot::FlamingWood => p.rot = angle - std::f32::consts::FRAC_PI_2,
    }
    // `Projectile.cs:58718-58734` — `flag8` is true for every slice-A
    // kind (only 577 opts out); `flag4` is false, so just the +16 bound.
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    // `Projectile.cs:58735-58759` — the Harpy-charm tail (W4-f20 F7).
    crate::projectile_harpy_charm::charm_tail(p, world, npcs, immune);
    // The movement: the port's tile-model stand-in, byte-identical to
    // `ai_style1_flight`'s probe (`HandleMovement`'s default arm
    // `Projectile.cs:19843-19848`; the blocked hit kills — the arrows
    // break on contact).
    if p.tile_collide {
        // `Projectile.cs:17602-17603` + `:17865` — the dry TileCollision
        // probes the `GetCollisionParams` box (`:19977-19981`: 10x10 for
        // 270; `:19987-19990`: (w-12)x(h-12) for 248), not the full box.
        let (cw, ch, ox, oy) = p.collision_params();
        let bx = p.pos.x + ox;
        let by = p.pos.y + oy;
        let nx = bx + p.vel.x;
        let ny = by + p.vel.y;
        let hit_x = crate::player::collides_rect(world, nx, by, cw, ch);
        let hit_y = crate::player::collides_rect(world, bx, ny, cw, ch);
        if hit_x || hit_y {
            // A04-0079 / `Projectile.cs:19869-19873` + `:19878` → `:20460-20467`
            // — the blocked move takes the chain default `position += velocity;
            // Kill();` with the collision-clipped velocity (`:17865`
            // `TileCollision` + `:17904-17906` `SlopeCollision`, whose flat-tile
            // placement leaves `position` where it was), then the trailing
            // `UpdatePosition` adds that same clipped velocity again
            // (`if (!active) return;` at `:17037` is only after HandleMovement).
            // Mirror slice B (projectile_ai001_b.rs:379-405): the clipped delta
            // is added twice before the slot deactivates.
            let tc = crate::collision::tile_collision(
                world,
                [bx, by],
                [p.vel.x, p.vel.y],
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
            // `:19878`/`:20466` — UpdatePosition still adds velocity on the
            // death tick.
            p.pos += clipped;
        } else {
            // S1-P-i57 — the `ai_style1_flight` swap rides here too (the
            // replica stays byte-identical): `:20454-20463`'s `wet ? wetVelocity :
            // velocity` via `wet_velocity_mut` (the `:17626-17713` drag wet).
            let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
            p.pos += wet_disp;
        }
    } else {
        p.pos += p.vel;
    }
    // `Projectile.cs:17026-17036` — `AutomaticallyChangesDirection()` is
    // true for aiStyle 1, so `direction` takes `velocity.X`'s sign AFTER
    // the movement (zero maps to +1). The NEXT tick's `AI()` (which runs
    // before `HandleMovement`, `:17025`) reads this snapshot.
    p.direction = if p.vel.x < 0.0 { -1 } else { 1 };
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value below is hand-derived from the cited C# lines;
// the state assertions run through the test-only scratch entry
// [`ai001_slice_a`] (no shared-stream draws), the live dust streaming is
// pinned by the wrapper-free arms' own witnesses in `projectile_trail_dust`.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::{
        proj_data, FlailInputs, ProjectilePool, YoyoInputs, WOODEN_ARROW, SAUCER_LASER,
    };
    use tr_core::{TILE_PX, World};

    /// A tile-free world: the flight witnesses run in open air.
    fn world() -> World {
        World::new("t".into(), 512, 64)
    }

    /// A slot carrying its `SetDefaults` row slice (box, tileCollide,
    /// alpha), spawned at (160, 160) with the given velocity.
    fn proj(kind: u16, vx: f32, vy: f32) -> Projectile {
        let d = proj_data(kind).expect("the rowed kind");
        // Field-by-field on `Default` — the struct has private bookkeeping
        // fields (E0451 outside projectile.rs).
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
            // The host/single-player simulation flag: `spawn_hostile` parks
            // the owner at 255, so its machine only runs with this set (the
            // update's `simulated` gate, `Projectile.cs:17210`).
            true,
        );
    }

    /// `:56913` case 14 + `:57001-57004`: the musket ball's counter rests
    /// at 0, so the generic `ai[0] >= 15f` gravity (`:58533`) never fires.
    /// Hand arithmetic: 30 ticks at (2, 0) → vel stays (2, 0), ai[0] = 0,
    /// rot = atan2(0, 2) + 1.57 = 1.57 every tick (`:58715`).
    #[test]
    fn s1_d_5a_the_musket_ball_flies_straight_with_a_resting_counter() {
        let w = world();
        let mut p = proj(MUSKET_BALL, 2.0, 0.0);
        for _ in 0..30 {
            ai001_slice_a(&mut p, &w, None, &[], &[]);
        }
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:56913`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — the generic arm is unreachable");
        assert!((p.rot - 1.57).abs() < 1e-6);
        assert!((p.pos.x - (160.0 + 60.0)).abs() < 1e-4, "2 px/tick × 30");
    }

    /// `:56295-56299` latch + `:57852-57858`: the hostile arrow counts
    /// (`flag3` true), pins ai[0] at 20 and adds 0.07/tick from tick 20.
    /// Hand arithmetic: after 25 ticks ai[0] = 20 (pinned), gravity fired
    /// on ticks 20..25 = 6 times → vel.y ≈ 6 × 0.07 = 0.42.
    #[test]
    fn s1_d_5a_the_hostile_arrow_pins_at_twenty_and_falls_at_007() {
        let w = world();
        let mut p = proj(WOODEN_ARROW_HOSTILE, 2.0, 0.0);
        for _ in 0..25 {
            ai001_slice_a(&mut p, &w, None, &[], &[]);
        }
        assert_eq!(p.ai[1], 1.0, "the first-tick latch (`:56298`)");
        assert_eq!(p.ai[0], 20.0, "the pin (`:57856`)");
        assert!(
            (p.vel.y - 6.0 * 0.07).abs() < 1e-5,
            "6 gravity ticks × 0.07, got {}",
            p.vel.y
        );
        // The plain arrow's 15/0.1 gravity must NOT apply: at tick 16
        // the hostile arrow still flies flat (its arm starts at 20).
        let mut q = proj(WOODEN_ARROW_HOSTILE, 2.0, 0.0);
        for _ in 0..16 {
            ai001_slice_a(&mut q, &w, None, &[], &[]);
        }
        assert_eq!(q.vel.y, 0.0, "no gravity before tick 20");
    }

    /// S1-D-3 W-6 — the hostile FlamingArrow 82 (the ElfArcher's shot):
    /// the 81/82 shared latch (`:56295-56299`), the counter runs (82 is
    /// NOT on the flag3 skip list), and the GENERIC arrow gravity
    /// (`:58533-58544`: pin at 15, +0.1/tick) — NOT the wooden twin's
    /// 20/0.07. Hand arithmetic: after 20 ticks ai[0] = 15 (pinned),
    /// gravity fired on ticks 15..20 = 6 times → vel.y ≈ 6 × 0.1 = 0.6.
    #[test]
    fn s1_d_3_w6_the_flaming_arrow_hostile_pins_at_fifteen_and_falls_at_01() {
        let w = world();
        let mut p = proj(FLAMING_ARROW_HOSTILE, 2.0, 0.0);
        for _ in 0..20 {
            ai001_slice_a(&mut p, &w, None, &[], &[]);
        }
        assert_eq!(p.ai[1], 1.0, "the first-tick latch (`:56298`)");
        assert_eq!(p.ai[0], 15.0, "the generic pin (`:58535`)");
        assert!(
            (p.vel.y - 6.0 * 0.1).abs() < 1e-5,
            "6 gravity ticks × 0.1, got {}",
            p.vel.y
        );
        // Before tick 15 the arrow flies flat (the generic arm's gate).
        let mut q = proj(FLAMING_ARROW_HOSTILE, 2.0, 0.0);
        for _ in 0..14 {
            ai001_slice_a(&mut q, &w, None, &[], &[]);
        }
        assert_eq!(q.vel.y, 0.0, "no gravity before tick 15");
        // The row: 10x10, stock penetrate 1 / timeLeft 3600, arrow false.
        let d = proj_data(FLAMING_ARROW_HOSTILE).expect("the rowed kind");
        assert_eq!((d.w, d.h), (10.0, 10.0));
        assert_eq!(d.penetrate, 1);
        assert_eq!(d.time_left, 3600);
        assert!(!d.arrow, "the 82 arm never sets `arrow` (`:1656-1662`)");
    }

    /// The six latch-only lasers/darts (`:56178`/`:56260`/`:56255`/
    /// `:56300`/`:56270`/`:56245`): ai[1] latches to 1 on tick 1 and
    /// holds; the counter rests; 30 ticks at (2, 0) stay flat.
    #[test]
    fn s1_d_5a_the_laser_and_dart_latches_hold_and_fly_straight() {
        let w = world();
        for kind in [
            EYE_LASER,
            TRAP_DART,
            DESTROYER_LASER,
            PIRATE_ARROW,
            TRAP_SUPERDART,
            MINI_RETINA_LASER,
        ] {
            let mut p = proj(kind, 2.0, 0.0);
            // The row's extraUpdates would multiply sub-steps in the
            // pool; the direct arm call is one C# AI() invocation.
            ai001_slice_a(&mut p, &w, None, &[], &[]);
            assert_eq!(p.ai[1], 1.0, "kind {kind}: the latch (`ai[1] = 1f`)");
            for _ in 0..29 {
                ai001_slice_a(&mut p, &w, None, &[], &[]);
            }
            assert_eq!(p.ai[1], 1.0, "kind {kind}: the latch holds");
            assert_eq!(p.ai[0], 0.0, "kind {kind}: flag3 = false");
            assert_eq!(p.vel.y, 0.0, "kind {kind}: straight flight");
        }
    }

    /// `:57662-57672`: the eye beam fades 10/tick. Hand arithmetic:
    /// alpha 255 → after 10 ticks 155; after 30 ticks 0 (clamped).
    #[test]
    fn s1_d_5a_the_golem_eye_beam_fades_ten_per_tick() {
        let w = world();
        let mut p = proj(GOLEM_EYE_BEAM, 2.0, 0.0);
        p.alpha = 255; // the spawn-site override (the row keeps 0)
        for _ in 0..10 {
            ai001_slice_a(&mut p, &w, None, &[], &[]);
        }
        assert_eq!(p.alpha, 155);
        assert_eq!(p.ai[1], 1.0, "the `:56188` latch");
        for _ in 0..20 {
            ai001_slice_a(&mut p, &w, None, &[], &[]);
        }
        assert_eq!(p.alpha, 0, "255 − 300 clamps at 0");
        assert_eq!(p.vel.y, 0.0, "tileCollide = false, straight (`:56935`)");
    }

    /// `:58551-58561`: the petal spins (|vx|+|vy|)·0.05 per tick, signed
    /// by vx. Hand arithmetic: (2, 0) → +0.1/tick → rot 1.0 after 10;
    /// (−2, 0) → −0.1/tick → rot −1.0. The counter rests (`:56933`).
    #[test]
    fn s1_d_5a_the_flower_pow_petal_spins_by_its_speed() {
        let w = world();
        let mut p = proj(FLOWER_POW_PETAL, 2.0, 0.0);
        for _ in 0..10 {
            ai001_slice_a(&mut p, &w, None, &[], &[]);
        }
        assert!((p.rot - 1.0).abs() < 1e-5, "10 × (2 × 0.05)");
        assert_eq!(p.ai[1], 1.0, "the `:56305` latch");
        assert_eq!(p.ai[0], 0.0);
        let mut q = proj(FLOWER_POW_PETAL, -2.0, 0.0);
        for _ in 0..10 {
            ai001_slice_a(&mut q, &w, None, &[], &[]);
        }
        assert!((q.rot + 1.0).abs() < 1e-5, "the negative-x sign flips");
    }

    /// `:57019-57052`: the skull's speed boost and steer window. Hand
    /// arithmetic: start (10, 0); each tick with speed < 18 multiplies
    /// 1.02. 10·1.02^29 ≈ 17.758 < 18 → tick 30 boosts to ≈ 18.113 ≥ 18,
    /// so after 30 ticks the boost stops and ai[1] = 30 (not > 30, no
    /// steer yet). Tick 31 enters the window: the owner sits above and
    /// behind (the skull flew ~400 px right), so the blend
    /// (v·24 + toward)/25 re-normalised to the cached speed turns vy
    /// negative and keeps |v| — the assertions only need the sign and
    /// the magnitude, not the exact heading.
    #[test]
    fn s1_d_5a_the_skull_boosts_to_eighteen_then_steers_in_its_window() {
        let w = world();
        let mut p = proj(SKULL, 10.0, 0.0);
        p.alpha = 255; // the SetDefaults row (`:3592-3600`)
        let owner = Some((p.pos.x + p.w * 0.5, p.pos.y - 100.0));
        for _ in 0..30 {
            ai001_slice_a(&mut p, &w, owner, &[], &[]);
        }
        assert_eq!(p.ai[1], 30.0, "ai[1]++ per tick (`:57023`)");
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:56937`)");
        assert_eq!(p.local_ai[0], 1.0, "the first-tick latch (`:57040`)");
        assert_eq!(p.alpha, 0, "the 270 alpha pin (`:57624`)");
        let expect = 10.0f32 * 1.02f32.powi(30);
        assert!(
            (p.vel.length() - expect).abs() < 1e-3,
            "10 × 1.02^30 ≈ {expect}, got {}",
            p.vel.length()
        );
        assert!(p.vel.y == 0.0, "no steer at ai[1] = 30 (strict > 30)");
        let speed_before = p.vel.length();
        ai001_slice_a(&mut p, &w, owner, &[], &[]);
        assert_eq!(p.ai[1], 31.0);
        assert!(p.vel.y < 0.0, "the steer turns toward the owner above");
        assert!(
            (p.vel.length() - speed_before).abs() < 1e-3,
            "the re-normalise keeps the cached speed (`:57031-57032`)"
        );
        // The frame machine wraps 0→1→2→0 (`:57634-57638`): 31 ticks
        // from frame 0 → 31 % 3 = 1.
        assert_eq!(p.frame, 31 % 3);
    }

    /// `:56113-56145` + `:58709-58712`: the flaming wood fades 100/tick and
    /// faces angle − π/2. Hand arithmetic: alpha 255 → 155 → 55 → 0;
    /// (2, 0) → rot = −π/2.
    #[test]
    fn s1_d_5a_the_flaming_wood_fades_fast_and_faces_minus_half_pi() {
        let w = world();
        let mut p = proj(FLAMING_WOOD, 2.0, 0.0);
        let (px, py) = (p.pos.x, p.pos.y);
        ai001_slice_a(&mut p, &w, None, &[], &[]);
        assert_eq!(p.alpha, 155);
        // c1881 — `Projectile.cs:56140-56144`: the first-tick latch queues
        // `SoundEngine.PlaySound(SoundID.Item42, position)` — the legacy id-2
        // style 42 (`SoundID.cs:498`) at `base.position`.
        assert_eq!(
            p.wants_sound,
            Some((2, 42, px, py, 0.0, 1.0)),
            "the Item42 cue queues with the latch (`:56140-56144`)"
        );
        p.wants_sound = None;
        ai001_slice_a(&mut p, &w, None, &[], &[]);
        assert_eq!(p.alpha, 55);
        ai001_slice_a(&mut p, &w, None, &[], &[]);
        assert_eq!(p.alpha, 0, "55 − 100 clamps at 0");
        assert_eq!(p.ai[1], 1.0, "the `:56140` latch");
        assert_eq!(p.wants_sound, None, "one cue per life (ai[1] latched)");
        assert!(
            (p.rot + std::f32::consts::FRAC_PI_2).abs() < 1e-6,
            "atan2(0, 2) − π/2"
        );
        assert_eq!(p.vel.y, 0.0, "flag3 = false (`:56947`)");
    }

    /// `:55090-55114` + `:58627-58635`: the scrambler fades 40/tick,
    /// runs the 3-tick frame machine (wrap 4) and faces angle + π (+ π
    /// more when `direction == -1`). Hand arithmetic: alpha 255 → 0 after 7
    /// ticks (255 − 280); 12 ticks → frame 0, frameCounter 0 (4 frames
    /// × 3 ticks); (2, 0) → rot π; a fresh (−2, 0) still has direction +1
    /// (`Entity.direction` default; updated after HandleMovement,
    /// `:17026-17036`) → rot 2π, sprite +1, then direction = −1.
    #[test]
    fn s1_d_5a_the_brain_scrambler_fades_flaps_and_faces_backwards() {
        let w = world();
        let mut p = proj(BRAIN_SCRAMBLER, 2.0, 0.0);
        p.alpha = 255;
        for _ in 0..7 {
            ai001_slice_a(&mut p, &w, None, &[], &[]);
        }
        assert_eq!(p.alpha, 0);
        assert_eq!(p.ai[1], 1.0, "the `:55092` latch");
        for _ in 0..5 {
            ai001_slice_a(&mut p, &w, None, &[], &[]);
        }
        assert_eq!(p.frame, 0, "12 ticks = 4 frames, wrapped (`:55108`)");
        assert_eq!(p.frame_counter, 0);
        assert!((p.rot - std::f32::consts::PI).abs() < 1e-5, "angle + π");
        assert_eq!(p.sprite_direction, 1);
        let mut q = proj(BRAIN_SCRAMBLER, -2.0, 0.0);
        ai001_slice_a(&mut q, &w, None, &[], &[]);
        assert!(
            (q.rot - 2.0 * std::f32::consts::PI).abs() < 1e-4,
            "fresh direction +1: atan2(0, −2) = π, + π = 2π"
        );
        assert_eq!(q.sprite_direction, 1, "spriteDirection = direction (+1)");
        assert_eq!(q.direction, -1, "post-move direction update (`:17026-17036`)");
        ai001_slice_a(&mut q, &w, None, &[], &[]);
        assert!(
            (q.rot - 3.0 * std::f32::consts::PI).abs() < 1e-4,
            "next tick direction == −1 adds the second π → 3π"
        );
    }

    /// `:56609-56620`: the ray gunner's fade is (byte)(speed·0.9)/tick.
    /// Hand arithmetic: (10, 0) → speed 10 → 9/tick; alpha 255 → 165
    /// after 10 ticks. The latch (`:56203`) holds; flight is straight.
    #[test]
    fn s1_d_5a_the_ray_gunner_fades_by_nine_at_speed_ten() {
        let w = world();
        let mut p = proj(RAY_GUNNER, 10.0, 0.0);
        p.alpha = 255;
        for _ in 0..10 {
            ai001_slice_a(&mut p, &w, None, &[], &[]);
        }
        assert_eq!(p.alpha, 165, "255 − 10 × (byte)(10 × 0.9)");
        assert_eq!(p.ai[1], 1.0);
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:56957`)");
        assert_eq!(p.vel.y, 0.0);
    }

    /// The A/B seam witness, pool-level: a slice-A kind (14) takes the
    /// new arm through the dispatch (resting counter, flat flight) while
    /// the plain wooden arrow keeps the generic flight byte-identical
    /// (15 ticks → vel.y = 0.1, the pre-existing DW-3.2 pin) and a
    /// slice-B kind (449, the saucer laser) rides slice B's landed arm.
    #[test]
    fn s1_d_5a_the_seam_gates_only_the_slice_a_kinds() {
        // The musket ball: the old generic arm would have gravity after
        // 15 ticks; the new arm rests the counter.
        let mut pool = ProjectilePool::new();
        pool.spawn_with_data(MUSKET_BALL, 160.0, 160.0, 2.0, 0.0, 200, 0.0);
        let mut w = world();
        for _ in 0..30 {
            step_pool(&mut pool, &mut w);
        }
        let p = &pool.slots()[0];
        assert_eq!(p.ai[0], 0.0, "the seam routed 14 to the slice-A arm");
        assert_eq!(p.vel.y, 0.0);

        // The plain arrow: unchanged generic flight (the DW-3.2 pin).
        let mut arrow = ProjectilePool::new();
        arrow.spawn_with_data(WOODEN_ARROW, 160.0, 160.0, 2.0, 0.0, 200, 0.0);
        let mut w = world();
        for _ in 0..15 {
            step_pool(&mut arrow, &mut w);
        }
        assert!(
            (arrow.slots()[0].vel.y - 0.1).abs() < 1e-6,
            "the generic flight is byte-identical for the plain arrow"
        );

        // A slice-B kind (449 ≥ 449): now rides slice B's arm (landed —
        // the flag3 list rests its counter and the localAI[0] flight-time
        // ramp runs +3/tick, `:55742-55751`).
        let mut saucer = ProjectilePool::new();
        saucer.spawn_with_data(SAUCER_LASER, 160.0, 160.0, 2.0, 0.0, 200, 0.0);
        let mut w = world();
        for _ in 0..20 {
            step_pool(&mut saucer, &mut w);
        }
        assert_eq!(
            saucer.slots()[0].ai[0], 0.0,
            "449 rides slice B's resting counter (flag3, :56960)"
        );
        assert_eq!(
            saucer.slots()[0].local_ai[0], 100.0,
            "slice B's +3/tick flight-time ramp saturates at the 100 cap \
             (20 ticks x 2 sub-steps x 3 = 120 -> 100, :55751-55765; the \
             row's extraUpdates = 1)"
        );
        assert!(!handles(SAUCER_LASER), "the kind sets are disjoint");
    }

    /// W4-c3 — the Shadowflames bolt (299): the `SetDefaults` row
    /// (`Projectile.cs:3927-3939`) and the `AI_001` arm
    /// (`Projectile.cs:57594-57619`). The bolt rests its flight counter
    /// (`flag3 = false`, `:56944`), flies straight (no gravity), and its
    /// `localAI[0]` counter fires the Item8 cue exactly once at 6. The
    /// on-hit Cursed debuff rides `damage_player` (the `StatusPlayer`
    /// `:12226-12229` arm). WRITTEN, NOT RUN (code-only mode).
    #[test]
    fn w4_c3_the_shadowflames_bolt_row_and_arm() {
        // The row: 6x6, aiStyle 1, penetrate -1, extraUpdates 2,
        // tileCollide false, alpha 255.
        let d = proj_data(SHADOWFLAMES).expect("the 299 row");
        assert_eq!((d.w, d.h), (6.0, 6.0), "Projectile.cs:3929-3930");
        assert_eq!(d.ai_style, 1, "Projectile.cs:3931");
        assert_eq!(d.penetrate, -1, "Projectile.cs:3934");
        assert_eq!(d.extra_updates, 2, "Projectile.cs:3935");
        assert!(!d.tile_collide, "Projectile.cs:3938");
        assert_eq!(d.alpha, 255, "Projectile.cs:3933");
        assert!(d.magic, "Projectile.cs:3936");
        assert!(d.ignore_water, "Projectile.cs:3937");
        assert!(handles(SHADOWFLAMES), "the slice-A gate claims 299");
        // The arm: the counter rests, the flight is straight, the Item8 cue
        // fires once at localAI[0] == 6 (the 7th tick). The cue rides the
        // PRE-move position (the C# plays inside AI(), before
        // HandleMovement) — capture it before the step.
        let mut p = proj(SHADOWFLAMES, 6.0, 0.0);
        let w = world();
        let mut cues = 0;
        for tick in 0..10 {
            p.wants_sound = None;
            let (px, py) = (p.pos.x, p.pos.y);
            ai001_slice_a(&mut p, &w, None, &[], &[]);
            if p.wants_sound.is_some() {
                cues += 1;
                assert_eq!(tick, 6, "the cue fires on the 7th tick (localAI[0] == 6)");
                assert_eq!(p.wants_sound, Some((2, 8, px, py, 0.0, 1.0)));
            }
        }
        assert_eq!(cues, 1, "one Item8 cue per life (:57596-57598)");
        assert_eq!(p.ai[0], 0.0, "the flag3 counter rests (:56944)");
        assert_eq!(p.vel.y, 0.0, "no gravity — straight flight");
        assert_eq!(p.local_ai[0], 10.0, "the counter increments every tick");
    }

    /// W4-c3 gap 1 — the 299 SPAWN-side census + drain witness. The whole
    /// decompiled tree carries exactly ONE `NewProjectile` site for type
    /// 299: `NPC.cs:21808-21810` (the 289 Giant Cursed Skull's volley,
    /// `short num158 = 299`). Item 3014 is the ClingerStaff (`Item.cs:27882`
    /// shoots 482, `ProjectileID.cs:1518`); the ShadowFlameBow is item
    /// **3052** (`ItemID.cs:7787`, `Item.cs:28223` shoots the arrow 495) —
    /// neither fires 299. GoblinSummoner 471 is aiStyle-3 (`NPC.cs:15731`)
    /// whose flight arm spawns NPC 30 (`:56514`), never a 299 projectile.
    /// So the spawn side is fully claimed by the style-10 machine's
    /// `wants_hostile_shot` push — this witness pins the sim drain's seam:
    /// `spawn_hostile` (`world_sim/npcs.rs`'s shot drain) lands the 299
    /// row, hostile, and the pool's slice-A dispatch flies it.
    /// WRITTEN, NOT RUN (code-only mode).
    #[test]
    fn w4_c3_the_299_spawn_drain_lands_the_row_hostile() {
        let mut pool = ProjectilePool::new();
        // The drain's call shape: kind, centre, the 6-speed aim, damage
        // 25, knockback 0 (`NPC.cs:21810` → `spawn_hostile`).
        let slot = pool
            .spawn_hostile(SHADOWFLAMES, Vec2::new(160.0, 160.0), Vec2::new(6.0, 0.0), 25, 0.0)
            .expect("the 299 row spawns");
        let p = &pool.slots()[slot];
        assert_eq!(p.kind, SHADOWFLAMES);
        assert!(p.active);
        assert!(!p.friendly, "spawn_hostile clears friendly");
        assert_eq!(p.damage, 25, "the volley's num157 (:21807)");
        assert_eq!((p.w, p.h), (6.0, 6.0), "the row rides the spawn");
        assert_eq!(p.extra_updates, 2, "Projectile.cs:3935");
        assert_eq!(p.penetrate, -1);
        assert!(!p.tile_collide);
        // One pool step routes it through the slice-A arm (the resting
        // counter + the straight flight — the row/arm witness above pins
        // the machine itself).
        let mut w = world();
        step_pool(&mut pool, &mut w);
        let p = &pool.slots()[slot];
        assert_eq!(p.ai[0], 0.0, "the seam routed 299 to the slice-A arm");
        assert_eq!(p.local_ai[0], 3.0, "3 sub-steps (extraUpdates 2) per tick");

    }
    /// S1-E-21h d76 (`:57041`): the skull's first-tick Item8 queues at
    /// base.position with the localAI[0] one-shot, once per life.
    #[test]
    fn s1_e_21h_d76_the_skull_first_tick_cue() {
        let w = world();
        let mut p = proj(SKULL, 10.0, 0.0);
        let (x0, y0) = (p.pos.x, p.pos.y);
        ai001_slice_a(&mut p, &w, None, &[], &[]);
        assert_eq!(p.local_ai[0], 1.0, "the one-shot (`:57040`)");
        assert_eq!(
            p.wants_sound,
            Some((2, 8, x0, y0, 0.0, 1.0)),
            "Item8 at the play-time position"
        );
        p.wants_sound = None;
        ai001_slice_a(&mut p, &w, None, &[], &[]);
        assert_eq!(p.wants_sound, None, "one cue per life");
    }

    /// A04-0079 / `Projectile.cs:19869-19873` + `:19878` → `:20460-20467` —
    /// a slice-A tile-hit death adds the collision-clipped velocity twice (the
    /// HandleMovement chain default `position += velocity; Kill();` and the
    /// trailing `UpdatePosition` add that still runs after Kill), mirroring
    /// slice B (`projectile_ai001_b.rs:379-405`).
    #[test]
    fn a04_0079_tile_hit_death_adds_the_clipped_step_twice() {
        // Row 50 sits inside the bottom-40-row SolidCollision/TileCollision
        // clamp on a 64-row world (`Collision.cs:2314-2315`), so use 128 rows.
        let mut w = World::new("a04_0079".into(), 512, 128);
        // Solid tile (100, 50) spans x 1600..1616, y 800..816.
        let i = w.index(100, 50);
        w.tiles[i] = tr_core::tile::Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        // MusketBall 14: 4×4 full collision box at (1590, 800), +10 X: the
        // probe lands at 1600..1604 (hit), TileCollision clips to the 6 px gap
        // to the wall face: 1590 + 6 (`:19871`) + 6 (`:20466`) = 1602.
        let mut p = proj(MUSKET_BALL, 10.0, 0.0);
        p.pos = Vec2::new(1590.0, 800.0);
        ai001_slice_a(&mut p, &w, None, &[], &[]);
        assert!(!p.active, "the blocked move kills (`:19872`)");
        assert_eq!(p.time_left, 0);
        assert_eq!(
            p.pos,
            Vec2::new(1602.0, 800.0),
            "clipped step (`:19871`) + UpdatePosition (`:20466`)"
        );

        // FlowerPowPetal 248: 18×18 row, but the `GetCollisionParams` box is
        // 6×6 at offset (6, 6) (`:19987-19990`). At (1580, 800) the box sits
        // at (1586, 806); +10 X → 1596..1602 overlaps the wall at 1600,
        // TileCollision clips to 8: 1580 + 8 + 8 = 1596.
        let mut q = proj(FLOWER_POW_PETAL, 10.0, 0.0);
        q.pos = Vec2::new(1580.0, 800.0);
        ai001_slice_a(&mut q, &w, None, &[], &[]);
        assert!(!q.active, "the trimmed collision box hits the wall too");
        assert_eq!(q.time_left, 0);
        assert_eq!(
            q.pos,
            Vec2::new(1596.0, 800.0),
            "the clipped delta rides the GetCollisionParams box, twice"
        );
    }
}
