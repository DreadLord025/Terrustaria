//! W4-e4 — the world dust sites' SECOND batch: the
//! `ParticleOrchestrator.cs` `Dust.NewDust*` sites 41-61 (lines 2666-3942,
//! research/66's claim doc). The first 40 orchestrator sites (423-2582)
//! stay W4-d54's lane; WorldGen.cs is W4-g14's and Main.cs is
//! W4-g11/g12/g13's (g12's pushed census). The Mount.cs sites 1-19 live
//! in `mount_dust.rs` (batches 3-4).
//!
//! Contract (the S1-E-1 pool, `tr_core::particles`, d50's DustPool):
//! the orchestrator spawns run SYNCHRONOUSLY inside
//! `RequestParticleSpawn`/`BroadcastParticleSpawn`
//! (`ParticleOrchestrator.cs:52-90` → `SpawnParticlesDirect` :162), so
//! every draw rides the caller's pass stream in C# statement order —
//! the explicit `Main.rand` argument draws FIRST (C# evaluates arguments
//! before the call), then the `NewDust` internals roll inside
//! `DustPool::new_dust` (`Dust.cs:76-263`), then the post-spawn writes
//! (which read `Main.dust[6000]` when the pool refuses — the sentinel
//! slot takes the writes exactly like the C#). The `PrettySparkle` /
//! `Flame` / `Fading` / `RandomizedFrame` particle-pool requests are
//! RNG-free (`ParticlePool.RequestParticle`,
//! `Graphics/Renderers/ParticlePool.cs:32`); their ARGUMENT draws are
//! consumed in order, the particle visuals themselves are the documented
//! renderer skip (research/15: no particle renderer exists).
//!
//! Batch ledger (C# `Dust.NewDust*` line = site id):
//! - 2666/2671 — `Spawn_ShimmerArrow`'s i==0 dust pair (`:2605-2680`).
//! - 2788/2791 — `Spawn_TerraBlade`'s pair (`:2715-2796`).
//! - 2850/2853 — `Spawn_Excalibur`'s pair (`:2798-2858`).
//! - 2906 — `Spawn_ClassyCane`'s 7-dust loop (`:2887-2912`); the gore
//!   sibling :2901's ARGUMENT draws AND its `NewGore` body kicks
//!   (`Gore.cs:1401-1402`: `Next(10, 31)` then `Next(-20, 21)`) are consumed
//!   here in C# order, and gore 1218 is spawned into the gore pool with the
//!   `:2902` velocity overwrite.
//! - 3012/3015/3073/3076 — `Spawn_TrueExcalibur`'s two gated pairs
//!   (`:2970-3081`), ported WHOLE (the golden rule).
//! - 3211/3214 — `Spawn_TrueNightsEdge`'s double pair (`:3155-3219`),
//!   both loops step +2 over <3 (the num==1f arms are DEAD, cited).
//! - 3221 — `Spawn_NightsEdge` (`:3221-3276`): both loops are sparkle-only
//!   (step +1 over <3, the num==1f arms LIVE) and spawn NO dust — a
//!   draw-free emitter whose kind (10) exists so the 972 hit queues it.
//! - 3340/3395/3446/3497 — the 267-sparkle tail family: PaladinsHammer
//!   (`:3302-3355`), PrincessWeapon (`:3357-3410`), StardustPunch
//!   (`:3412-3460`), RainbowRodHit (`:3462-3511`); each clone re-rolls a
//!   fresh NewDust. RainbowRodHit's 272-draw contract matches prefix.rs
//!   (S1-P-i45) — the wiring wave folds that count-only drain in here.
//! - 3661 — `Spawn_LightningSmall`'s gated 226/331 dust (`:3619-3673`).
//! - 3743 — `Spawn_FormatC`'s 12 type-213 sparks (`:3703-3763`).
//! - 3904/3942 — `Spawn_FlameWaders` / `Spawn_WallOfFleshGoatMountFlames`
//!   (`:3885-3959`), the Next(16)/Next(8)-gated 4×4 type-6 pair.
//! WRITTEN NOT RUN (code-only mode): the witnesses below are compiled by
//! the merge-verify wave, not executed here.

// The wiring wave landed the drains (`world_sim/projectiles.rs` +
// `world_sim/player.rs` + `world_sim/editing.rs`); the kinds whose callers
// are unported (PaladinsHammer has ZERO C# callers; the AI_186 / useStyle-5
// PrincessWeapon arms wait on their machines) keep the emitters reachable
// through `spawn_orchestra` below.
#![allow(dead_code)]

use glam::Vec2;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

use crate::bow_launch::{rotated_by, safe_normalize};
use crate::lightning_generator::{Lcg32Random, LightningGenerator};
use crate::ui::color::hsl_to_rgb;

/// `ParticleOrchestraSettings` (`ParticleOrchestraSettings.cs:6-14`):
/// the four fields every `Spawn_*` arm reads. The net carrier
/// (`app/netmodules.rs::Particles`) adds the type byte on top.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OrchestraSettings {
    pub position: Vec2,
    pub movement: Vec2,
    pub info: i32,
    pub invoker: u8,
}

/// `Utils.ToRotationVector2` (`Utils.cs:1733-1736`): cos/sin in DOUBLE
/// of the widened float, cast back to f32.
pub(crate) fn to_rotation_vector2(f: f32) -> Vec2 {
    Vec2::new((f as f64).cos() as f32, (f as f64).sin() as f32)
}

/// `Utils.ToRotation` (`Utils.cs:1721-1724`): `Math.Atan2(Y, X)` in
/// double of the widened floats, cast back.
pub(crate) fn to_rotation(v: Vec2) -> f32 {
    (v.y as f64).atan2(v.x as f64) as f32
}

/// `Utils.NextVector2Unit` (`Utils.cs:1288-1291`) — one `NextFloat`;
/// the angle is FLOAT arithmetic (`rotationRange * NextFloat()`, the
/// default range `(float)Math.PI * 2f`), then `ToRotationVector2`.
fn next_vector2_unit(rng: &mut UnifiedRandom) -> Vec2 {
    let angle = std::f32::consts::PI * 2.0 * rng.next_float();
    to_rotation_vector2(angle)
}

/// `Utils.NextVector2Circular` (`Utils.cs:1293-1296`) — the unit draw
/// THEN a second `NextFloat` radius scale; the half-extents multiply
/// per axis before the radius.
pub(crate) fn next_vector2_circular(rng: &mut UnifiedRandom, half_w: f32, half_h: f32) -> Vec2 {
    let unit = next_vector2_unit(rng);
    let r = rng.next_float();
    Vec2::new(unit.x * half_w * r, unit.y * half_h * r)
}

/// `Utils.NextVector2Square` (`Utils.cs:1278-1281`) — TWO `NextDouble`
/// draws (X first), each `(max - min) * (float)NextDouble() + min`.
pub(crate) fn next_vector2_square(rng: &mut UnifiedRandom, min: f32, max: f32) -> Vec2 {
    let x = (max - min) * rng.next_double() as f32 + min;
    let y = (max - min) * rng.next_double() as f32 + min;
    Vec2::new(x, y)
}

/// XNA `Color.Lerp` (`MonoGame Color.cs`): `MathHelper.Lerp` per channel
/// in f32, then the ctor's truncating `(int)` cast (the `dust_table.rs`
/// convention, kept local — that helper is private to the table).
pub(crate) fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let ch = |x: u8, y: u8| ((x as f32 + (y as f32 - x as f32) * t) as i32) as u8;
    Color::new(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b), ch(a.a, b.a))
}

/// XNA `new Color(float, float, float, float)`: every channel `* 255f`
/// then the truncating byte cast.
fn color_f(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::new(
        (r * 255.0) as u8,
        (g * 255.0) as u8,
        (b * 255.0) as u8,
        (a * 255.0) as u8,
    )
}

/// `Main.hslToRgb(Hue, 1f, Luminosity)` with the default `a = 255`
/// (`Main.cs:49226-49253`) — the port's byte-exact banker's-rounding walk
/// (`ui::color::hsl_to_rgb`), the float args widened on the way in.
fn hsl(h: f32, l: f32) -> Color {
    let [r, g, b, a] = hsl_to_rgb(h as f64, 1.0, l as f64, 255);
    Color::new(r, g, b, a)
}

/// The sword-sparkle dust pair every blade arm shares
/// (`:2666-2675` / `:2788-2793` / `:2850-2855` / `:3012-3017` /
/// `:3073-3078` / `:3211-3216`): per dust the velocity argument draws
/// `NextFloatDirection` THEN `NextFloat` (the `RotatedBy` angle is
/// `dir * ((float)Math.PI * 2f) * 0.025f`, all f32, widened for the
/// double `RotatedBy`), then the `NewDustPerfect` internals, then the
/// post-writes. The second dust spins the NEGATED base vector.
#[allow(clippy::too_many_arguments)]
fn blade_dust_pair(
    base: Vec2,
    dust_type: i32,
    scale_a: f32,
    scale_b: f32,
    fade: Option<f32>,
    color: Option<Color>,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
) {
    for (sign, scale) in [(1.0f32, scale_a), (-1.0, scale_b)] {
        let dir = rng.next_float_direction();
        let angle = dir * (std::f32::consts::PI * 2.0) * 0.025;
        let mag = rng.next_float();
        let vel = rotated_by(base * sign, angle as f64) * mag;
        let idx = dust.new_dust_perfect(rng, ctx, world, pos, dust_type, Some(vel), 0, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.scale = scale;
        if let Some(f) = fade {
            d.fade_in = f;
        }
        if let Some(c) = color {
            d.color = c;
        }
    }
}

/// Sites 2666/2671 — `Spawn_ShimmerArrow` (`ParticleOrchestrator.cs:
/// 2605-2680`). Per outer iteration: the spin `num2` draw + the hue draw
/// (`:2610-2611`), `color.A /= 2` is INTEGER division (255 → 127), the
/// `value` copy keeps A=255 and lerps to White 0.5. The two 4-iteration
/// PrettySparkle loops are RNG-free (the visuals are the renderer skip);
/// ONLY the i==0 pass spawns dust — one 306 pair per second-loop
/// iteration, colour = the half-alpha `color`, fadeIn 1.2, scale 1.4.
pub(crate) fn shimmer_arrow(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for i in 0..2 {
        // `:2610` — num2 = 2π * NextFloatDirection() * 0.05f (f32 chain).
        let num2 = std::f32::consts::PI * 2.0 * rng.next_float_direction() * 0.05;
        // `:2611-2615` — the hue draw, then the byte surgery.
        let mut color = hsl(rng.next_float(), 0.5);
        color.a /= 2; // `:2612` — integer division.
        let mut value = color;
        value.a = 255;
        let _value = lerp_color(value, Color::WHITE, 0.5); // sparkle tint only
        // `:2616-2639` — the first sparkle loop: zero draws (skip cited).
        for num4 in 0..4 {
            // `:2640-2661` — the second sparkle loop's vector feeds the
            // dust; the sparkle fields themselves draw nothing.
            let vector2 = to_rotation_vector2(std::f32::consts::PI / 2.0 * num4 as f32 + num2) * 4.0;
            if i == 0 {
                // `:2664-2676` — the j<1 loop: one pair per iteration.
                blade_dust_pair(vector2, 306, 1.4, 1.4, Some(1.2), Some(color), rng, dust, ctx, world, s.position);
            }
        }
    }
}

/// Sites 2788/2791 — `Spawn_TerraBlade` (`:2715-2796`). `num2` = the
/// movement's rotation + π/2 (`:2718`, NO draw); the three sparkle loops
/// (4 + 2 + 4 iterations) are RNG-free; the final 4-iteration loop spawns
/// one 107 pair each — scales 0.8 then 1.4, no fadeIn write, no colour.
pub(crate) fn terra_blade(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let num2 = to_rotation(s.movement) + std::f32::consts::PI / 2.0; // `:2718`
    // `:2720-2763` — the 4 + 2 sparkle loops: zero draws (skip cited).
    for num5 in 0..4 {
        // `:2764-2785` — the third sparkle loop: zero draws.
        let vector3 = to_rotation_vector2(std::f32::consts::PI / 2.0 * num5 as f32 + num2) * 4.0;
        // `:2786-2794` — the i<1 loop: one pair per iteration.
        blade_dust_pair(vector3, 107, 0.8, 1.4, None, None, rng, dust, ctx, world, s.position);
    }
}

/// Sites 2850/2853 — `Spawn_Excalibur` (`:2798-2858`). `num2 = 0f`
/// (`:2801`); the first 4-iteration sparkle loop is RNG-free; the second
/// spawns one 169 pair per iteration, both scales 1.4.
pub(crate) fn excalibur(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let num2 = 0.0f32; // `:2801`
    // `:2802-2825` — the first sparkle loop: zero draws (skip cited).
    for num4 in 0..4 {
        let vector2 = to_rotation_vector2(std::f32::consts::PI / 2.0 * num4 as f32 + num2) * 4.0;
        // `:2848-2856` — the i<1 loop: one pair per iteration.
        blade_dust_pair(vector2, 169, 1.4, 1.4, None, None, rng, dust, ctx, world, s.position);
    }
}

/// Site 2906 — `Spawn_ClassyCane` (`:2887-2912`). The box recentres by
/// INTEGER halves (`num2 / 2`, `num3 / 2`, `:2896-2897`); `num4 =
/// Next(0, 2)` (`:2898`) gates the gore loop. Gore sibling :2901's argument
/// draws (X `Next(num2)`, Y `Next(num3)`), then `Gore.NewGore`'s two body
/// kicks (`Gore.cs:1401-1402`: `Next(10, 31)` on Y, `Next(-20, 21)` on X;
/// skipped on the paused/generating early returns `Gore.cs:1366-1373`),
/// then the `:2902` velocity overwrite's `Next(-10, 11)` + `Next(6)` are
/// consumed HERE in C# order (type 1218 has SpecialAI 0 and is not
/// DangerousGore, so no extra rolls). The gore body itself is spawned into
/// the gore pool (type 1218), with the velocity overwrite landing on its
/// slot (or the sentinel slot on a refused spawn, `Main.gore[600]`). Then 7
/// type-10 dusts, alpha 80, scale 1.1, speedY -1, each with a `Next(3) != 0`
/// noGravity gate.
pub(crate) fn classy_cane(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    gore: &mut tr_core::gore::GorePool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let num2 = 20; // `:2894`
    let num3 = 20; // `:2895`
    let pos = Vec2::new(s.position.x - (num2 / 2) as f32, s.position.y - (num3 / 2) as f32);
    let num4 = rng.next_range(0, 2); // `:2898`
    for _ in 0..num4 {
        // `:2901` — the gore ARGUMENT draws.
        let gx = rng.next_max(num2);
        let gy = rng.next_max(num3);
        let gpos = Vec2::new(pos.x + gx as f32, pos.y + gy as f32);
        // `Gore.NewGore(gpos, Vector2.Zero, 1218)` (`Gore.cs:1360-1402`):
        // the paused/generating guards return 600 BEFORE the two body kicks
        // (`Gore.cs:1366-1373`/`:1401-1402`), so the live pool is bypassed
        // there; otherwise the pool allocates the slot and rolls the kicks
        // (`Next(10, 31)` then `Next(-20, 21)`, `Gore.cs:1401-1402`).
        let idx = if ctx.game_paused || ctx.generating {
            tr_core::gore::GORE_SENTINEL
        } else {
            gore.new_gore(rng, world, gpos, Vec2::ZERO, 1218, 1.0)
        };
        // `:2902` — the velocity overwrite's argument draws (unconditional
        // in C#; a refused spawn writes the sentinel slot `Main.gore[600]`).
        let vx = rng.next_range(-10, 11) as f32 * 0.4;
        let vy = 0.0 - (3.0 + rng.next_max(6) as f32 * 0.3);
        gore.slot_mut(idx).velocity = Vec2::new(vx, vy);
    }
    for _ in 0..7 {
        // `:2906` — NewDust(pos, 20, 20, 10, 0, -1, 80, default, 1.1).
        let idx = dust.new_dust(rng, ctx, world, pos, num2, num3, 10, 0.0, -1.0, 80, Color::default(), 1.1);
        if rng.next_max(3) != 0 {
            // `:2907-2910`
            dust.slot_mut(idx).no_gravity = true;
        }
    }
}

/// `ParticleOrchestrator.Spawn_Keybrand` (`ParticleOrchestrator.cs:3816-3883`)
/// — the Keybrand hit burst (`NPC.KeyBrandStrike`, `NPC.cs:82159-82163`).
/// The PrettySparkle / Fading particles are the documented renderer skip
/// (research/15); the emission here is the RNG contract: 32 draws on the
/// caller's stream in C# statement order — 3 sparkle iterations
/// (`NextFloatDirection`, `NextVector2Circular(4,4)` ×2, colour `NextFloat`),
/// 3 fading iterations (same), then one iteration (colour `NextFloat`,
/// `NextVector2Circular(4,4)`, `NextVector2Square(0.7, 1.3)`). No dust.
pub(crate) fn keybrand(s: &OrchestraSettings, rng: &mut dyn tr_core::loot::DropRng) {
    fn circular4(rng: &mut dyn tr_core::loot::DropRng) -> Vec2 {
        let unit = to_rotation_vector2(std::f32::consts::PI * 2.0 * rng.next_float());
        let r = rng.next_float();
        Vec2::new(unit.x * 4.0 * r, unit.y * 4.0 * r)
    }
    fn square(rng: &mut dyn tr_core::loot::DropRng) -> Vec2 {
        let x = (1.3f32 - 0.7f32) * rng.next_double() as f32 + 0.7f32;
        let y = (1.3f32 - 0.7f32) * rng.next_double() as f32 + 0.7f32;
        Vec2::new(x, y)
    }
    let two_pi = std::f32::consts::PI * 2.0;
    let vector = Vec2::splat(0.7); // `:3820`
    let mut num = rng.next_float() * two_pi; // `:3818`
    let mut num2 = 3.0f32; // `:3819`
    // `:3821-3835` — the PrettySparkle ring (num3 = 0, 1/3, 2/3).
    let mut num3 = 0.0f32;
    while num3 < 1.0 {
        let num4 = two_pi * num3 + num + rng.next_float_direction() * 0.1; // `:3823`
        let vector2 = 1.5 * vector; // `:3824`
        let num5 = 60.0f32; // `:3825`
        let vector3 = circular4(rng) * vector; // `:3826`
        let _tint = rng.next_float(); // `:3830` Color.Lerp(Gold, OrangeRed, NextFloat())
        let _ = (s.position, num4, vector2, num5, vector3);
        num3 += 1.0 / num2;
    }
    num += 1.0 / num2 / 2.0 * two_pi; // `:3836`
    num = rng.next_float() * two_pi; // `:3837`
    // `:3838-3859` — the Fading ring (num6 = 0, 1/3, 2/3).
    let mut num6 = 0.0f32;
    while num6 < 1.0 {
        let num7 = two_pi * num6 + num + rng.next_float_direction() * 0.1; // `:3840`
        let vector4 = vector; // `:3841`
        let num8 = 30.0f32; // `:3842`
        let color = rng.next_float(); // `:3843` Color.Lerp(Gold, OrangeRed, NextFloat())
        let vector5 = circular4(rng) * vector; // `:3846`
        let _ = (s.position, num7, vector4, num8, color, vector5);
        num6 += 1.0 / num2;
    }
    num2 = 1.0f32; // `:3860`
    num = rng.next_float() * two_pi; // `:3861`
    // `:3862-3882` — one Fading iteration (num9 = 0).
    let num10 = two_pi * 0.0 + num; // `:3864`
    let color_tint = rng.next_float(); // `:3866` Color.Lerp(CornflowerBlue, White, NextFloat())
    let vector6 = circular4(rng) * vector; // `:3868`
    let vector7 = square(rng); // `:3869`
    let _ = (s.position, num10, color_tint, vector6, vector7);
}

/// Sites 3012/3015/3073/3076 — `Spawn_TrueExcalibur` (`:2970-3081`),
/// ported WHOLE. `num2 = π/4` (`:2973`); the first two sparkle loops
/// (2 + 2 iterations) are RNG-free, but the SECOND loop's dust pair is
/// gated per iteration by `Next(2) != 0` (`:3010`) — type 242, both
/// scales 1.4. Then `num = 30f; num2 = 0f` (`:3021-3022`); the third
/// sparkle loop (4 iterations) is RNG-free; the fourth gates its 169
/// pair the same way (`:3071`). A FAILED gate still spends its draw.
pub(crate) fn true_excalibur(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let num2 = std::f32::consts::PI / 4.0; // `:2973`
    // `:2974-2991` — the first sparkle loop: zero draws (skip cited).
    for num4 in 0..2 {
        // `:2992-3007` — the second sparkle loop: zero draws.
        let vector = to_rotation_vector2(std::f32::consts::PI / 2.0 * num4 as f32 + num2) * 4.0;
        if rng.next_max(2) != 0 {
            // `:3010-3018`
            blade_dust_pair(vector, 242, 1.4, 1.4, None, None, rng, dust, ctx, world, s.position);
        }
    }
    let num2 = 0.0f32; // `:3022`
    // `:3023-3046` — the third sparkle loop: zero draws (skip cited).
    for num6 in 0..4 {
        let vector3 = to_rotation_vector2(std::f32::consts::PI / 2.0 * num6 as f32 + num2) * 4.0;
        if rng.next_max(2) != 0 {
            // `:3071-3079`
            blade_dust_pair(vector3, 169, 1.4, 1.4, None, None, rng, dust, ctx, world, s.position);
        }
    }
}

/// Sites 3211/3214 — `Spawn_TrueNightsEdge` (`ParticleOrchestrator.cs:
/// 3155-3219`). `num2 = 0f`; both sparkle loops step `num += 2f` over
/// `< 3f` (iterations 0 and 2 — the `num == 1f` scale arms are DEAD,
/// cited); the second loop spawns TWO 75 pairs per iteration (the inner
/// `i < 2` loop, `:3209`), both scales 1.4, no fadeIn/colour writes.
pub(crate) fn true_nights_edge(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let num2 = 0.0f32; // `:3158`
    // `:3159-3184` — the first sparkle loop (0, 2): zero draws.
    let mut num4 = 0.0f32;
    while num4 < 3.0 {
        // `:3185-3208` — the second sparkle loop: zero draws; the vector
        // feeds the dust pairs.
        let vector2 =
            to_rotation_vector2(std::f32::consts::PI / 4.0 + std::f32::consts::PI / 4.0 * num4 + num2) * 4.0;
        for _ in 0..2 {
            // `:3209-3217`
            blade_dust_pair(vector2, 75, 1.4, 1.4, None, None, rng, dust, ctx, world, s.position);
        }
        num4 += 2.0;
    }
}

/// `Spawn_NightsEdge` (`ParticleOrchestrator.cs:3221-3276`) — the plain
/// Night's Edge hit emitter. Both loops (`num3`/`num4` step `+1f` over
/// `< 3f` → iterations 0/1/2, so the `== 1f` scale/velocity boosts are
/// LIVE, unlike `Spawn_TrueNightsEdge`) are `_poolPrettySparkle`
/// `RequestParticle` blocks: RNG-free and renderer-skipped (the module
/// contract), and neither loop spawns dust. The emitter therefore draws
/// nothing and spawns nothing; the kind exists so the 972 hit queues the
/// C# byte the same way 973 queues `TrueNightsEdge`.
pub(crate) fn nights_edge(
    _s: &OrchestraSettings,
    _rng: &mut UnifiedRandom,
    _dust: &mut DustPool,
    _ctx: &SpawnCtx,
    _world: &World,
) {
}

/// The 267-sparkle dust tail shared by PaladinsHammer / PrincessWeapon /
/// StardustPunch / RainbowRodHit (`:3338-3354` et al.): per dust the
/// colour argument draws first (the caller supplies them), then the
/// `NewDust` internals, then velocity = Circular(2,2), += movement *
/// (0.5 + 0.5*NextFloat) * 1.4, noGravity, the scale write, position +=
/// Circular(16,16), and the final velocity overwrite the hammer/princess
/// arms carry. When the spawn is refused (idx == 6000) the clone is
/// skipped but the post-writes still land on the sentinel. The clone
/// re-rolls a fresh `NewDust` (6 internals), then scale /= 2, fadeIn *=
/// 0.75, colour White.
#[allow(clippy::too_many_arguments)]
fn sparkle_267_tail(
    color: Color,
    scale_write: Option<f32>,
    scale_roll: bool,
    final_velocity: Option<Vec2>,
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let idx = dust.new_dust(rng, ctx, world, s.position, 0, 0, 267, 0.0, 0.0, 0, color, 1.0);
    {
        let d = dust.slot_mut(idx);
        d.velocity = next_vector2_circular(rng, 2.0, 2.0);
        let f = 0.5 + 0.5 * rng.next_float();
        d.velocity += s.movement * f * 1.4;
        d.no_gravity = true;
        if scale_roll {
            // StardustPunch: scale = 0.6 + NextFloat * 2 (`:3450`).
            d.scale = 0.6 + rng.next_float() * 2.0;
        } else {
            d.scale = scale_write.unwrap_or(0.1);
        }
        d.position += next_vector2_circular(rng, 16.0, 16.0);
        if let Some(v) = final_velocity {
            d.velocity = v;
        }
    }
    if idx != tr_core::particles::DUST_SENTINEL {
        let cidx = dust.clone_dust(rng, ctx, world, idx);
        let cd = dust.slot_mut(cidx);
        cd.scale /= 2.0;
        cd.fade_in *= 0.75;
        cd.color = Color::WHITE;
    }
}

/// Site 3340 — `Spawn_PaladinsHammer` (`:3302-3355`). The head phase
/// draw + the single-iteration sparkle block's 6 draws (scale, size,
/// angle, Circular(12,12)×2 — `:3304-3314`) are consumed though the
/// sparkles are the renderer skip; then 2 iterations of the 267 tail
/// with the fixed colour (1, 0.7, 0.3, 0), scale 0.1 and the final
/// velocity = movement overwrite.
pub(crate) fn paladins_hammer(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let _num = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3304`
    // `:3306-3337` — the num3 < 1f sparkle block (one iteration):
    let _num4 = 0.6 + rng.next_float() * 0.35; // `:3308`
    let _size = rng.next_float() * 0.4 + 0.2; // `:3310`
    let _f = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3311`
    let _circ = next_vector2_circular(rng, 12.0, 12.0); // `:3314`
    for _ in 0..2 {
        // `:3340` — newColor = new Color(1f, 0.7f, 0.3f, 0f).
        sparkle_267_tail(color_f(1.0, 0.7, 0.3, 0.0), Some(0.1), false, Some(s.movement), s, rng, dust, ctx, world);
    }
}

/// Site 3395 — `Spawn_PrincessWeapon` (`:3357-3410`). Same head shape as
/// the hammer but the sparkle block draws Circular(8,8) and TWO colour
/// floats (`:3363-3375`); the dust colour is the hsl roll
/// `(0.92 + NextFloat*0.02) % 1, 1, 0.4 + NextFloat*0.25` drawn as the
/// NewDust ARGUMENT (before the internals), scale 0.1, final velocity =
/// movement.
pub(crate) fn princess_weapon(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let _num = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3359`
    // `:3361-3391` — the one-iteration sparkle block:
    let _scale = rng.next_float() * 0.35; // `:3363` (0.6 + … factor)
    let _size = rng.next_float() * 0.4 + 0.2; // `:3364`
    let _f = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3365`
    let _circ = next_vector2_circular(rng, 8.0, 8.0); // `:3369`
    let _hue = rng.next_float(); // `:3375` — the sparkle tint's hue
    let _lum = rng.next_float(); // `:3375` — the sparkle tint's luminosity
    for _ in 0..2 {
        // `:3395` — the dust colour argument: two floats, then hsl.
        let h = (0.92 + rng.next_float() * 0.02) % 1.0;
        let l = 0.4 + rng.next_float() * 0.25;
        sparkle_267_tail(hsl(h, l), Some(0.1), false, Some(s.movement), s, rng, dust, ctx, world);
    }
}

/// Site 3446 — `Spawn_StardustPunch` (`:3412-3460`). The sparkle block's
/// scale factor is `0.3 + NextFloat*0.35`, size `NextFloat*0.4 + 0.4`,
/// Circular(8,8), two colour floats; the dust colour hue base is 0.59
/// (NOT the sparkle's 0.6), scale = 0.6 + NextFloat*2 (a POST-spawn roll),
/// NO final velocity overwrite (the Circular+blend velocity stays).
pub(crate) fn stardust_punch(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let _num = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3414`
    // `:3416-3442` — the one-iteration sparkle block:
    let _scale = rng.next_float() * 0.35; // `:3418`
    let _size = rng.next_float() * 0.4 + 0.4; // `:3419`
    let _f = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3420`
    let _circ = next_vector2_circular(rng, 8.0, 8.0); // `:3424`
    let _hue = rng.next_float(); // `:3428`
    let _lum = rng.next_float(); // `:3428`
    for _ in 0..2 {
        // `:3446` — the dust colour argument: hue base 0.59, span 0.05.
        let h = (0.59 + rng.next_float() * 0.05) % 1.0;
        let l = 0.4 + rng.next_float() * 0.25;
        sparkle_267_tail(hsl(h, l), None, true, None, s, rng, dust, ctx, world);
    }
}

/// Site 3497 — `Spawn_RainbowRodHit` (`:3462-3511`). Two head floats
/// (`:3464`/`:3466` — num, num3), then SIX sparkle iterations each
/// drawing dir + scale + angle + Circular(8,8)×2 + two colour floats
/// (`:3469-3479`); then 12 dust iterations: colour argument
/// `(num3 + NextFloat*0.12) % 1, 1, 0.4 + NextFloat*0.25`, internals,
/// velocity = Circular(1,1) += movement * NextFloatDirection * 0.5,
/// noGravity, scale = 0.6 + NextFloat*0.9, fadeIn = 0.7 + NextFloat*0.8,
/// clone (scale/2, fadeIn*0.75, White). NOTE (the wiring-wave fold,
/// research/66): this FULL emitter owns every IN-WORLD RainbowRodHit site
/// (the 79 projectile hit `Projectile.cs:14226` + death `:72437`/`:72515`, the
/// Kaleidoscope tag `WhipTagEffect_Kaleidoscope.cs:9`; the 1047
/// RainbowBoulder's `:71244` loop is deferred with its unported machine).
/// A01-0028/A01-0066: the REFORGE tail (`Main.cs:43009-43025`) now also runs
/// through this emitter — `prefix.rs::reforge_presentation_tail_fx` with
/// `Some(ReforgeTailFx)` (the live `App::reforge_click` path) calls
/// `rainbow_rod_hit` for the two RainbowRodHit spawns and `best_reforge` for
/// the three BestReforge spawns, so the dust lands in the live pool and the
/// `Dust.cs:97-152` cull + pressure bands apply. `prefix.rs`'s count-only
/// `reforge_rainbow_rod_hit_draws` remains only for the RNG-only replays
/// (`fx = None`, exact under the empty-pool / on-screen assumption).
pub(crate) fn rainbow_rod_hit(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let _num = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3464`
    let num3 = rng.next_float(); // `:3466`
    for _ in 0..6 {
        // `:3467-3493` — the sparkle block (num4 < 1f, step 1/6):
        let _dir = rng.next_float_direction(); // `:3469`
        let _size = rng.next_float() * 0.4 + 0.4; // `:3470`
        let _f = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3471`
        let _circ = next_vector2_circular(rng, 8.0, 8.0); // `:3475`
        let _hue = rng.next_float(); // `:3479`
        let _lum = rng.next_float(); // `:3479`
    }
    for _ in 0..12 {
        // `:3497` — the colour argument draws BEFORE the internals.
        let h = (num3 + rng.next_float() * 0.12) % 1.0;
        let l = 0.4 + rng.next_float() * 0.25;
        let idx = dust.new_dust(rng, ctx, world, s.position, 0, 0, 267, 0.0, 0.0, 0, hsl(h, l), 1.0);
        {
            let d = dust.slot_mut(idx);
            d.velocity = next_vector2_circular(rng, 1.0, 1.0); // `:3498`
            let dir = rng.next_float_direction(); // `:3499`
            d.velocity += s.movement * dir * 0.5;
            d.no_gravity = true; // `:3500`
            d.scale = 0.6 + rng.next_float() * 0.9; // `:3501`
            d.fade_in = 0.7 + rng.next_float() * 0.8; // `:3502`
        }
        if idx != tr_core::particles::DUST_SENTINEL {
            // `:3503-3509`
            let cidx = dust.clone_dust(rng, ctx, world, idx);
            let cd = dust.slot_mut(cidx);
            cd.scale /= 2.0;
            cd.fade_in *= 0.75;
            cd.color = Color::WHITE;
        }
    }
}

/// Site 3661 — `Spawn_LightningSmall` (`:3619-3673`). Head: phase float,
/// `Next(1,3)` count, a DISCARDED `Next(1,3)` (`:3623`); the
/// `UniqueInfoPiece != 0` arm re-packs the colour (no draws); the `:3635`
/// `Lighting.AddLight` queues on `DustPool::pending_lights` (A05-0115).
/// Per iteration (count = 1 or 2): angle
/// dir, speed float, Circular(6,6)×2, colour-lerp float (the
/// RandomizedFrame particle is the renderer skip), then a `Next(2) == 0`
/// gate: type 226 (331 when info != 0), NewDustPerfect at the particle's
/// position with its velocity, scale 0.8 → velocity = Circular(4,4) →
/// scale *= 1.25 → noLight, colour = the lerp when info != 0.
pub(crate) fn lightning_small(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let num = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3621`
    let num2 = rng.next_range(1, 3); // `:3622`
    let _discarded = rng.next_range(1, 3); // `:3623`
    let num3 = 0.7f32; // `:3624`
    let mut color = Color::new(133, 255, 255, 0); // `:3627`
    let mut value = Color::new(15, 100, 155, 0); // `:3628`
    if s.info != 0 {
        // `:3629-3634` — PackedValue = (uint)info, A = 0, value = color*0.75.
        let packed = s.info as u32;
        color = Color::new(
            (packed & 0xFF) as u8,
            ((packed >> 8) & 0xFF) as u8,
            ((packed >> 16) & 0xFF) as u8,
            0,
        );
        value = Color::new(
            (color.r as f32 * 0.75) as u8,
            (color.g as f32 * 0.75) as u8,
            (color.b as f32 * 0.75) as u8,
            0,
        );
    }
    // A05-0115 / `:3635` — Lighting.AddLight(settings.PositionInWorld,
    // new Vector3(0.4f, 0.8f, 1f) * 0.7f): the Vector2 overload truncates
    // `position / 16f` to tile coords (`Lighting.cs:139-142`). Queued on the
    // pool (this emitter has no EntityLights sink); the frame pass drains it.
    dust.pending_lights.push((
        (s.position.x / 16.0) as i32,
        (s.position.y / 16.0) as i32,
        [0.4f32 * 0.7, 0.8f32 * 0.7, 1.0f32 * 0.7],
    ));
    let mut num5 = 0.0f32;
    while num5 < 1.0 {
        // `:3638-3641` — the particle argument draws.
        let f = std::f32::consts::PI * 2.0 * num5 + num + rng.next_float_direction() * 0.25;
        let num6 = rng.next_float() * 4.0 + 0.1;
        let vector = next_vector2_circular(rng, 6.0, 6.0) * num3;
        let color2 = lerp_color(color, value, rng.next_float());
        // `:3642-3653` — the RandomizedFrame particle: renderer skip.
        // Its LocalPosition/Velocity feed the dust:
        let local = s.position + vector;
        let vel = to_rotation_vector2(f) * num6 * Vec2::new(1.0, 0.5) * 0.2 + s.movement;
        if rng.next_max(2) == 0 {
            // `:3654-3671`
            let dtype = if s.info != 0 { 331 } else { 226 };
            let idx = dust.new_dust_perfect(rng, ctx, world, local, dtype, Some(vel), 0, Color::default(), 1.0);
            let d = dust.slot_mut(idx);
            d.scale = 0.8; // `:3662`
            d.no_gravity = true; // `:3663`
            d.velocity = next_vector2_circular(rng, 4.0, 4.0); // `:3664`
            d.scale *= 1.25; // `:3665`
            d.no_light = true; // `:3666`
            if s.info != 0 {
                d.color = color2; // `:3667-3670`
            }
        }
        num5 += 1.0 / num2 as f32;
    }
}

/// `ParticleOrchestrator.Spawn_BlueLightningSmallLong`
/// (`ParticleOrchestrator.cs:3595-3617`): `vector =
/// MovementVector.SafeNormalize(Vector2.Zero)`, `num = MovementVector.Length()`;
/// when `num >= 40` it steps `Spawn_LightningSmall` (`:3619-3673`) every 25 px
/// up the movement vector, each inner call with `MovementVector = vector * 2f`
/// and the same `UniqueInfoPiece`. The C# `Spawn_LightningSmall` body (and its
/// draws) is [`lightning_small`].
pub(crate) fn blue_lightning_small_long(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // A05-0116 / `:3598-3599` — XNA SafeNormalize / `Vector2.Length`:
    // f32 sum of squares, double `Math.Sqrt` cast to f32 (`bow_launch::safe_normalize`).
    let vector = safe_normalize(s.movement, Vec2::ZERO);
    let num = ((s.movement.x * s.movement.x + s.movement.y * s.movement.y) as f64).sqrt() as f32;
    let mut position_in_world = s.position;
    if num >= 40.0 {
        let mut num4 = 0.0f32;
        while num4 < num {
            lightning_small(
                &OrchestraSettings {
                    position: position_in_world,
                    movement: vector * 2.0,
                    info: s.info,
                    invoker: 0,
                },
                rng,
                dust,
                ctx,
                world,
            );
            num4 += 25.0;
            position_in_world += vector * 25.0;
        }
    }
}

/// Site 3743 — `Spawn_FormatC` (`:3703-3763`). Head: `num` = movement
/// rotation + π/2 + 0.9424779 * dir (`:3705`); the one-iteration Fading
/// block draws dir + dir + Circular(8,8)×2 (`:3710-3715`, the particles
/// are the renderer skip); then 12 type-213 dusts: the velocity ARGUMENTS
/// are `Next(-2,3)` X then Y (drawn before the internals), noGravity,
/// fadeIn = scale + 1 + 0.01*Next(0,51), noGravity again, velocity *=
/// Next(15,51)*0.01, X *= Next(25,101)*0.01, Y -= Next(15,31)*0.1,
/// position.Y -= 4, velocity = RotatedBy(num ± π/2 by the X sign),
/// position -= velocity*5, then Next(3): != 0 → noGravity false, else
/// scale *= 0.6.
pub(crate) fn format_c(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let num = to_rotation(s.movement) + std::f32::consts::PI / 2.0
        + 0.9424779 * rng.next_float_direction(); // `:3705`
    // `:3708-3740` — the one-iteration Fading block:
    let _dir1 = rng.next_float_direction(); // `:3710`
    let _dir2 = rng.next_float_direction(); // `:3711`
    let _circ = next_vector2_circular(rng, 8.0, 8.0); // `:3715`
    for _ in 0..12 {
        // `:3743` — the speed arguments draw X then Y.
        let sx = rng.next_range(-2, 3) as f32;
        let sy = rng.next_range(-2, 3) as f32;
        let idx = dust.new_dust(rng, ctx, world, s.position, 1, 1, 213, sx, sy, 0, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        d.no_gravity = true; // `:3744`
        d.fade_in = d.scale + 1.0 + 0.01 * rng.next_range(0, 51) as f32; // `:3745`
        d.no_gravity = true; // `:3746`
        d.velocity *= rng.next_range(15, 51) as f32 * 0.01; // `:3747`
        d.velocity.x *= rng.next_range(25, 101) as f32 * 0.01; // `:3748`
        d.velocity.y -= rng.next_range(15, 31) as f32 * 0.1; // `:3749`
        d.position.y -= 4.0; // `:3750`
        // `:3751` — the spin angle picks ±π/2 by the velocity's X sign.
        let half = if d.velocity.x > 0.0 { std::f32::consts::PI / 2.0 } else { -(std::f32::consts::PI / 2.0) };
        d.velocity = rotated_by(d.velocity, (num + half) as f64);
        d.position -= d.velocity * 5.0; // `:3752`
        if rng.next_max(3) != 0 {
            d.no_gravity = false; // `:3753-3756`
        } else {
            d.scale *= 0.6; // `:3757-3760`
        }
    }
}

/// `ParticleOrchestrator.Spawn_StellarTune` (`ParticleOrchestrator.cs:3675-3701`)
/// — `ParticleOrchestraType.StellarTune` (byte 2), the 856 death burst
/// (`Projectile.cs:72850-72853`). `num = NextFloat() * 2π`, then five
/// iterations `num3 = 0, 0.2, …, 0.8` (float step `1f / 5f`): each draws
/// `NextFloatDirection` (the angle), `NextVector2Circular(12, 12)` (the two
/// NextFloat draws), the `NextFloat` tint pick, `Next(2)` (a 0 re-rolls the
/// tint with another `NextFloat`) and the scale `NextFloat`. The
/// PrettySparkle particle requests are the documented renderer skip
/// (research/15); the draws ride the caller's stream in statement order.
pub(crate) fn stellar_tune(s: &OrchestraSettings, rng: &mut UnifiedRandom) {
    let num = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3677`
    let vector = Vec2::new(0.7, 0.7); // `:3679`
    let num2 = 5.0f32; // `:3678`
    let mut num3 = 0.0f32;
    while num3 < 1.0 {
        let _num4 = std::f32::consts::PI * 2.0 * num3
            + num
            + rng.next_float_direction() * 0.25; // `:3682`
        let _vector3 = next_vector2_circular(rng, 12.0, 12.0) * vector; // `:3685`
        let _tint_t = rng.next_float(); // `:3686` Lerp(Gold, HotPink, NextFloat)
        if rng.next_max(2) == 0 {
            let _tint_t2 = rng.next_float(); // `:3689` Lerp(Violet, HotPink, NextFloat)
        }
        let _scale = vector * (rng.next_float() * 0.8 + 0.2); // `:3697`
        let _ = s;
        num3 += 1.0 / num2;
    }
}

/// The FlameWaders / WoFGoatMountFlames shared shape
/// (`:3885-3921` / `:3923-3959`): three iterations i = -1..1, each draws
/// `NextFromList([326,327,328])` (one Next(3)), a scale float, then a
/// `Next(16)` / `Next(8)` gate; a passed gate spawns a 4×4 type-6
/// NewDustDirect alpha 100 at position + (i*5.3333335, 0), then
/// `Next(2) == 0` → noGravity + fadeIn 1.15 else scale 0.6; velocity *=
/// 0.6, Y -= 1.2, noLight, position.Y -= 4. The FlameParticle + the
/// `dust.shader` write are renderer skips (the port has no shader chain).
fn flame_mount_arm(
    gate_max: i32,
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for i in -1..=1 {
        let _proj = rng.next_max(3); // `:3890`/`:3928` — NextFromList
        let _scale = rng.next_float() * 0.9 + 0.1; // `:3893`/`:3931`
        let vector = s.position + Vec2::new(i as f32 * 5.3333335, 0.0);
        // `:3895-3901`/`:3933-3939` — the FlameParticle: renderer skip.
        if rng.next_max(gate_max) == 0 {
            // `:3902`/`:3940`
            let idx = dust.new_dust_direct(rng, ctx, world, vector, 4, 4, 6, 0.0, 0.0, 100, Color::default(), 1.0);
            let d = dust.slot_mut(idx);
            if rng.next_max(2) == 0 {
                d.no_gravity = true;
                d.fade_in = 1.15;
            } else {
                d.scale = 0.6;
            }
            d.velocity *= 0.6;
            d.velocity.y -= 1.2;
            d.no_light = true;
            d.position.y -= 4.0;
            // `dust.shader = …` (`:3918`/`:3956`): dropped field, cited.
        }
    }
}

/// Site 3904 — `Spawn_FlameWaders` (`:3885-3921`): the Next(16) gate.
pub(crate) fn flame_waders(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    flame_mount_arm(16, s, rng, dust, ctx, world);
}

/// Site 3942 — `Spawn_WallOfFleshGoatMountFlames` (`:3923-3959`): the
/// Next(8) gate; the body is otherwise identical (the shader source is
/// cMount vs cFlameWaker — a dropped field either way).
pub(crate) fn wof_goat_mount_flames(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    flame_mount_arm(8, s, rng, dust, ctx, world);
}

/// `Utils.NextVector2FromRectangle` (`Utils.cs:1283-1286`): TWO `NextFloat`
/// draws, X FIRST — `(float)rect.X + NextFloat() * (float)rect.Width`, then
/// Y. The rect is the C#'s integer `Rectangle` (the NPC `Hitbox` / the
/// whip-tag `npcHit.Hitbox`); the caller truncates the entity box to ints
/// exactly like `Entity.getRect()`.
pub(crate) fn next_vector2_from_rectangle(
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Vec2 {
    let px = x as f32 + rng.next_float() * w as f32;
    let py = y as f32 + rng.next_float() * h as f32;
    Vec2::new(px, py)
}

/// `ParticleOrchestraType` (`GameContent/Drawing/ParticleOrchestraType.cs:3-88`)
/// — the enum's byte values, in declaration order. Only the kinds this lane
/// owns emitters for are named; the dispatch below routes them.
pub(crate) mod orchestra_kind {
    pub const KEYBRAND: u8 = 0;
    pub const FLAME_WADERS: u8 = 1;
    /// `ParticleOrchestraType.StellarTune` (`ParticleOrchestraType.cs:7`,
    /// byte 2): the 856 death burst (`Projectile.cs:72850-72853`,
    /// `Spawn_StellarTune` `ParticleOrchestrator.cs:3675-3701`).
    pub const STELLAR_TUNE: u8 = 2;
    pub const WOF_GOAT_MOUNT_FLAMES: u8 = 3;
    pub const RAINBOW_ROD_HIT: u8 = 5;
    pub const STARDUST_PUNCH: u8 = 7;
    pub const PRINCESS_WEAPON: u8 = 8;
    pub const PALADINS_HAMMER: u8 = 9;
    pub const NIGHTS_EDGE: u8 = 10;
    pub const TRUE_NIGHTS_EDGE: u8 = 12;
    pub const EXCALIBUR: u8 = 13;
    pub const TRUE_EXCALIBUR: u8 = 14;
    pub const TERRA_BLADE: u8 = 15;
    pub const SHIMMER_ARROW: u8 = 25;
    pub const SHIMMER_BLOCK: u8 = 28;
    pub const BLUE_LIGHTNING_SMALL: u8 = 37;
    pub const CLASSY_CANE: u8 = 55;
    /// `ParticleOrchestraType.BlueLightningSmallLong` (`ParticleOrchestraType.cs:70`,
    /// 0-based byte 65): the ElectricEel proc bolts' particle
    /// (`WhipTagEffect_ElectricEel.cs:42-46`).
    pub const BLUE_LIGHTNING_SMALL_LONG: u8 = 65;
    pub const FORMAT_C: u8 = 72;
    pub const RED_LIGHTNING_SMALL: u8 = 77;
    /// The three sound-only hit orchestras (`ParticleOrchestrator.cs:2860-
    /// 2868`, `:2914-2917`) — played by the call sites via `audio.play_at`.
    pub const SLAP_HAND: u8 = 20;
    pub const FLY_MEAL: u8 = 21;
    pub const WAFFLE_IRON: u8 = 30;
    /// `ParticleOrchestraType.SporeCloud` (`ParticleOrchestraType.cs:78`,
    /// byte 73): `Spawn_Chlorophyte` (`:3798-3814`) — RNG-free.
    pub const SPORE_CLOUD: u8 = 73;
    /// `HarpyCharm` / `PhoenixQuiver` / `SeraphNecklace`
    /// (`ParticleOrchestraType.cs:75`/`:81`/`:83`, bytes 70/76/78):
    /// `Spawn_HarpyCharm(settings, 6166 | 6181 | 6180)` (`:472-591`).
    pub const HARPY_CHARM: u8 = 70;
    pub const PHOENIX_QUIVER: u8 = 76;
    pub const SERAPH_NECKLACE: u8 = 78;
    // A05-0002 — the 24 `Spawn_*` bodies that were parked in `UNPORTED`
    // (c12829) are now ported in C# statement order (`ParticleOrchestrator.cs`).
    pub const BLACK_LIGHTNING_HIT: u8 = 4;
    pub const BLACK_LIGHTNING_SMALL: u8 = 6;
    pub const SILVER_BULLET_SPARKLE: u8 = 11;
    pub const CHLOROPHYTE_LEAF_CRYSTAL_PASSIVE: u8 = 16;
    pub const CHLOROPHYTE_LEAF_CRYSTAL_SHOT: u8 = 17;
    pub const BEST_REFORGE: u8 = 18;
    pub const PET_EXCHANGE: u8 = 19;
    pub const VAMPIRE_ON_FIRE: u8 = 22;
    pub const GAS_TRAP: u8 = 23;
    pub const ITEM_TRANSFER: u8 = 24;
    pub const SHIMMER_TOWN_NPC_SEND: u8 = 33;
    pub const DEAD_CELLS_MUSHROOM_BOI_EXPLOSION: u8 = 34;
    pub const DEAD_CELLS_BEHEADED_EFFECT: u8 = 40;
    pub const DEAD_CELLS_MUSHROOM_BOI_TARGET_FOUND: u8 = 43;
    pub const MOON_LORD_WHIP_EYE: u8 = 45;
    pub const PLAYER_VOICE_OVERRIDE_SOUND: u8 = 46;
    pub const FAKE_FISH: u8 = 51;
    pub const LAKE_SPARKLE: u8 = 52;
    pub const FAKE_FISH_JUMP: u8 = 54;
    pub const STORMLIGHTNING_WINDUP: u8 = 62;
    pub const HEROICIS_SET_SPAWN_SOUND: u8 = 64;
    pub const IN_SCREEN_DUNGEON_SPAWN: u8 = 66;
    pub const CATTIVA_HIT: u8 = 67;
    pub const ARC_SURGE: u8 = 71;
    /// The enum bytes whose `Spawn_*` bodies are STILL UNPORTED. A05-0002
    /// ported the last 24 (4,6,11,16,17,18,19,22,23,24,33,34,40,43,45,46,51,
    /// 52,54,62,64,66,67,71), so the list is empty; it stays so
    /// `router_kind_sets_partition_the_enum` keeps pinning e4 + d54 + this
    /// list against the 82-value `ParticleOrchestraType`.
    pub const UNPORTED: &[u8] = &[];
}

/// `ParticleOrchestrator.Spawn_Chlorophyte` (`:3798-3814`): the
/// `ParticleOrchestraType.SporeCloud` (byte 73) body — ONE RNG-free
/// `RandomizedFrameParticle` (projectile 228 frames, TTL 100, velocity =
/// `MovementVector`, tint `White * 0.75`, scale 1.1). Zero `Main.rand`
/// draws; the world particle pool is the documented renderer skip
/// (research/15), so the RNG-faithful router arm is a no-op.
fn spore_cloud() {}

/// `ParticleOrchestrator.Spawn_ShimmerBlock` (`ParticleOrchestrator.cs:2358-2377`)
/// — the `MakeFloorDust` 659/667 request (`Player.cs:23989-23993`, whoAmI) and
/// the town shimmer (`NPC.cs:53855-53859`). The `FadingParticle` pool request
/// (`:2365-2376`) is RNG-free and its renderer is the documented particle-system
/// skip (research/15); the three `Main.rand.NextFloat` draws — the `hslToRgb`
/// hue (`:2370`), the rotation (`:2374`) and the scale (`:2375`) — ride the
/// caller's stream in source order, and the particle fields are derived here
/// (star, lifetime 45, `AccelerationPerFrame = movement / 45`, tint A 30,
/// fade in/out 0.5) for the future renderer seam.
pub(crate) fn shimmer_block(s: &OrchestraSettings, rng: &mut UnifiedRandom) {
    // `:2360-2364`: `num = (float)UniqueInfoPiece / 1000f; if (num <= 0f) num = 1f;`
    let num = {
        let n = s.info as f32 / 1000.0;
        if n <= 0.0 { 1.0 } else { n }
    };
    // `:2365-2369`: FadingParticle (Star[0], `null`, movement, position),
    // type time 45, acceleration per frame.
    let _acceleration_per_frame = s.movement / 45.0;
    // `:2370-2371`: `ColorTint = Main.hslToRgb(NextFloat(), 0.75f, 0.8f); A = 30`.
    let [r, g, b, _] = hsl_to_rgb(rng.next_float() as f64, 0.75, 0.8, 255);
    let _color_tint = Color::new(r, g, b, 30);
    // `:2372-2373`: FadeIn/FadeOutNormalizedTime = 0.5f.
    // `:2374`: `Rotation = NextFloat() * ((float)Math.PI * 2f)`.
    let _rotation = rng.next_float() * (std::f32::consts::PI * 2.0);
    // `:2375`: `Scale = Vector2.One * (0.5f + 0.5f * NextFloat()) * num`.
    let _scale = (0.5 + 0.5 * rng.next_float()) * num;
}

// ---------------------------------------------------------------------------
// A05-0002 — the 24 `Spawn_*` bodies that were parked in `UNPORTED` (c12829),
// ported in C# statement order (`ParticleOrchestrator.cs:166-414`). Every arm
// replays the lexical `Main.rand.*` draws of its `Spawn_*` body; the particle
// pool objects (PrettySparkle / Fading / RandomizedFrame / Gas / …) stay the
// documented renderer skip (research/15), while the ported `GorePool` allocator
// runs its full body (`Gore.cs:1360-1422`).
// ---------------------------------------------------------------------------

/// `Spawn_BlackLightningSmall` (byte 6, `ParticleOrchestrator.cs:3513-3552`)
/// and `Spawn_BlackLightningHit` (byte 4, `:3554-3593`). Head: phase
/// `NextFloat*2π`; Hit fixes `num2 = 7f`, Small draws `num2 = Next(1,3)`.
/// Per iteration: `NextFloatDirection` (`:3525`/`:3566`), speed `NextFloat`
/// (`:3526`/`:3567`), `NextVector2Circular(12,12)` (`:3527`/`:3568`), two
/// colour `NextFloat`s (`:3528`/`:3569`), `Next(4)` (`:3530`/`:3571`) and
/// the 1/2-arm tint `NextFloat` (`:3533`/`:3537`/`:3574`/`:3578`).
fn black_lightning_ring(
    rng: &mut UnifiedRandom,
    s: &OrchestraSettings,
    num: f32,
    num2: f32,
    small: bool,
) {
    let mut num5 = 0.0f32;
    while num5 < 1.0 {
        let f = std::f32::consts::PI * 2.0 * num5 + num + rng.next_float_direction() * 0.25; // `:3525`/`:3566`
        let speed = rng.next_float() * 4.0 + 0.1; // `:3526`/`:3567`
        let vector = next_vector2_circular(rng, 12.0, 12.0) * 0.7; // `:3527`/`:3568`
        let _tint_a = rng.next_float() * 0.5; // `:3528`/`:3569` Lerp(Black, Indigo, …)
        let _tint_b = rng.next_float() * 0.6; // `:3528`/`:3569` Lerp(…, value, …)
        let color_pick = rng.next_max(4); // `:3530`/`:3571`
        if color_pick == 1 {
            let _t = rng.next_float(); // `:3533`/`:3574`
        }
        if color_pick == 2 {
            let _t = rng.next_float(); // `:3537`/`:3578`
        }
        // RandomizedFrameParticle (`:3539-3550`/`:3580-3591`): renderer skip;
        // velocities derived for the seam.
        let _velocity = if small {
            to_rotation_vector2(f) * speed * Vec2::new(1.0, 0.5) * 0.2 + s.movement // `:3542`
        } else {
            to_rotation_vector2(f) * speed * Vec2::new(1.0, 0.5) // `:3583`
        };
        let _local = s.position + vector; // `:3544`/`:3585`
        num5 += 1.0 / num2;
    }
}

pub(crate) fn black_lightning_hit(s: &OrchestraSettings, rng: &mut UnifiedRandom) {
    let num = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3556`
    black_lightning_ring(rng, s, num, 7.0, false); // `:3557-3592`
}

fn black_lightning_small(s: &OrchestraSettings, rng: &mut UnifiedRandom) {
    let num = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3515`
    let num2 = rng.next_range(1, 3) as f32; // `:3516`
    black_lightning_ring(rng, s, num, num2, true); // `:3523-3551`
}

/// `Spawn_SilverBulletSparkle` (byte 11, `ParticleOrchestrator.cs:3278-3300`)
/// — the Silver Bullet (proj 981) death burst (`Projectile.cs:77667-77676`,
/// queued at `projectile.rs:41157` with Center / Zero movement / info 0) and
/// the Seraph Necklace sparkle (`:71911-71922`). Five `NextFloat` draws in C#
/// order: discarded phase angle (`:3280`), scale `NextFloat*0.2+0.4` (`:3282`),
/// discarded `NextFloat` (`:3283`), then the `NextVector2Circular(4,4)`
/// unit+radius pair (`:3285`). The PrettySparkleParticle fields
/// (`:3286-3299`) are derived here for the future renderer seam.
pub(crate) fn silver_bullet_sparkle(s: &OrchestraSettings, rng: &mut UnifiedRandom) {
    let _phase = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3280`
    let vector = rng.next_float() * 0.2 + 0.4; // `:3282`
    let _discarded = rng.next_float(); // `:3283`
    let _rotation = std::f32::consts::PI / 2.0; // `:3284`
    let vector2 = next_vector2_circular(rng, 4.0, 4.0) * vector; // `:3285`
    // PrettySparkleParticle (`:3286-3299`, renderer skip).
    let _acceleration_per_frame = -s.movement / 30.0; // `:3287`
    let _velocity = s.movement; // `:3288`
    let _local_position = s.position + vector2; // `:3290`
    let _scale = Vec2::splat(vector); // `:3292`
    let _fade_in = 5e-6f32; // `:3293`
    let _fade_out = 0.95f32; // `:3294`
    let _ttl = 30.0f32; // `:3298`
}

/// `Spawn_LeafCrystalPassive` (byte 16, `:3104-3128`): one phase `NextFloat`
/// (`:3107`), then three RNG-free PrettySparkle ring particles.
fn chlorophyte_leaf_crystal_passive(rng: &mut UnifiedRandom) {
    let _num2 = std::f32::consts::PI * 2.0 * rng.next_float(); // `:3107`
}

/// `Spawn_BestReforge` (byte 18, `:3084-3102`): 8 iterations of
/// `NextVector2Circular(3,4)` (`:3090`, 16 `NextFloat`s). The 8
/// `CreativeSacrificeParticle` adds into `ParticleSystem_World_OverPlayers`
/// (`:3096`) are the port-wide particle-renderer skip; the reforge tail's
/// three BestReforge spawns (A01-0066) call this directly.
pub(crate) fn best_reforge(rng: &mut UnifiedRandom) {
    for _ in 0..8 {
        let _vector = next_vector2_circular(rng, 3.0, 4.0); // `:3090`
    }
}

/// `Spawn_PetExchange` (byte 19, `:2704-2713`): 13 gore spawns, each with the
/// argument draws in C# order — `NextVector2Circular(20,20)` (2 floats),
/// `Next(61,64)`, `1 + NextFloat*0.3` — then `Gore.NewGore`'s body kicks
/// (`Next(10,31)`, `Next(-20,21)`, `Gore.cs:1401-1402`, skipped while
/// paused/generating), then the alpha write and the velocity
/// `(2π * Next()).ToRotationVector2() * NextFloat() + MovementVector * 0.5`
/// (`:2711`, one `Next()` int draw then one `NextFloat`).
fn pet_exchange(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    gore: &mut tr_core::gore::GorePool,
    ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..13 {
        let jitter = next_vector2_circular(rng, 20.0, 20.0); // `:2709`
        let gpos = s.position + Vec2::new(-20.0, -20.0) + jitter; // `:2709`
        let gtype = rng.next_range(61, 64); // `:2709`
        let scale = 1.0 + rng.next_float() * 0.3; // `:2709`
        let idx = if ctx.game_paused || ctx.generating {
            tr_core::gore::GORE_SENTINEL
        } else {
            gore.new_gore_direct(rng, world, gpos, Vec2::ZERO, gtype, scale)
        };
        let g = gore.slot_mut(idx);
        g.alpha = 100; // `:2710`
        let angle = std::f32::consts::PI * 2.0 * (rng.next() as f32); // `:2711`
        let mag = rng.next_float(); // `:2711`
        g.velocity = to_rotation_vector2(angle) * mag + s.movement * 0.5; // `:2711`
    }
}

/// `Spawn_GasTrap` (byte 23, `:2924-2968`): `SoundEngine.PlaySound(SoundID.Item16,
/// PositionInWorld)` runs FIRST (`:2926`) — `(2,16)`; its case-2 default pitch
/// roll `Main.rand.Next(-6, 7)` (`LegacySoundPlayer.cs:632`) fires after the
/// attenuation gate and BEFORE the particle draws (C0045). Loop `i < 12`:
/// radius `NextFloat` (`:2938`),
/// `RotatedByRandom(π/20)` (2 `NextDouble`, `Utils.cs:1777-1780`),
/// `50 + Next(20)` (`:2946`), `1 + NextFloat*0.35` (`:2947`). Loop `j < 10`:
/// radius `NextFloat` (`:2952`), `RotatedByRandom(π/15)` (2 `NextDouble`,
/// `:2953`), `80 + Next(30)` (`:2964`), `1 + NextFloat*0.5` (`:2965`).
fn gas_trap(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    audio: Option<&mut crate::audio::Audio>,
) {
    if let Some(audio) = audio {
        let _ = audio.play_proj_sound((2, 16), s.position.x, s.position.y, 0.0, 1.0, rng);
    }
    let num5 = (std::f32::consts::PI / 20.0) as f64; // `:2934`
    let num6 = (std::f32::consts::PI / 15.0) as f64; // `:2935`
    for _ in 0..12 {
        let len = 5.0 + rng.next_float() * 1.0; // `:2938`
        let _spin = crate::bow_launch::rotated_by_random(Vec2::new(len, 0.0), num5, rng); // `:2939`
        let _ttl = 50 + rng.next_max(20); // `:2946`
        let _scale = 1.0 + rng.next_float() * 0.35; // `:2947`
    }
    for _ in 0..10 {
        let len = 2.5 + rng.next_float() * 1.45; // `:2952`
        let _spin = crate::bow_launch::rotated_by_random(Vec2::new(len, 0.0), num6, rng); // `:2953`
        let _ttl = 80 + rng.next_max(30); // `:2964`
        let _scale = 1.0 + rng.next_float() * 0.5; // `:2965`
    }
}

/// `Spawn_ItemTransfer` (byte 24, `:2682-2702`): the gate
/// `ContentSamples.ItemsByType.TryGetValue(key) && !value.IsAir`
/// (`ContentSamples.cs:867-876`: every `key in 1..ItemID.Count` gets a
/// non-air sample, 0 is air) then `Next(60,80)` (`:2695`) and
/// `NextVector2Square(-1,1)` = two `NextDouble`s (`:2697`). The
/// ItemTransferParticle.Prepare internals are the renderer skip.
fn item_transfer(s: &OrchestraSettings, rng: &mut UnifiedRandom) {
    let key = s.info & 0xFFFFFF; // `:2686`
    if key > 0 && key < tr_core::loot::ITEM_COUNT {
        let _num = rng.next_range(60, 80); // `:2695`
        let _vector2 = next_vector2_square(rng, -1.0, 1.0); // `:2697`
    }
}

/// `Spawn_ShimmerTownNPCSend` (byte 33, `:2224-2261`): 20 iterations of
/// `Next(20,40)` (`:2230`) + hue `NextFloat` (`:2231`) +
/// `NextVector2FromRectangle` (2 floats, `:2232`) + two scale `NextFloat`s
/// (`:2234`) + the second particle's rectangle (2 floats, `:2247`) = 8 draws
/// each (160 total). Unlike ShimmerTownNPC (32) there is no dust tail.
fn shimmer_town_npc_send(s: &OrchestraSettings, rng: &mut UnifiedRandom) {
    let rx = (s.position.x - 15.0) as i32;
    let ry = (s.position.y - 30.0) as i32;
    for _ in 0..20 {
        let _ttl = rng.next_range(20, 40); // `:2230`
        let _hue = rng.next_float(); // `:2231`
        let _p1 = next_vector2_from_rectangle(rng, rx, ry, 30, 60); // `:2232`
        let _sx = rng.next_float(); // `:2234`
        let _sy = rng.next_float(); // `:2234`
        let _p2 = next_vector2_from_rectangle(rng, rx, ry, 30, 60); // `:2247`
    }
}

/// `Spawn_DeadCellsMushroomBoiExplosion` (byte 34, `:2426-2517`):
/// `Next(2) == 0` → `Next(3)` sound-slot pick (`:2431-2433`,
/// `_mushBoiExplosionSounds.Length` = 3), the Fading rotation `NextFloat`
/// (`:2462`) + `NextFloatDirection` (`:2463`), then the `1f/6f` loop (6
/// iterations) with the two `SetBasicInfo` argument floats (`:2506`) and the
/// scale float (`:2514`).
fn dead_cells_mushroom_boi_explosion(rng: &mut UnifiedRandom) {
    if rng.next_max(2) == 0 {
        let _sound_slot = rng.next_max(3); // `:2433`
    }
    let _rotation = rng.next_float() * (std::f32::consts::PI * 2.0); // `:2462`
    let _rotation_velocity =
        std::f32::consts::PI * 2.0 * (1.0 / 15.0) * rng.next_float_direction(); // `:2463`
    let mut num3 = 0.0f32;
    while num3 < 1.0 {
        let _velocity = 4.0 + 7.0 * rng.next_float(); // `:2506`
        let _local = 10.0 + 90.0 * rng.next_float(); // `:2506`
        let _scale = 0.6 + 0.6 * rng.next_float(); // `:2514`
        num3 += 1.0 / 6.0;
    }
}

/// `Spawn_DeadCellsHeadEffect` (byte 40, `:1920-1954`): only when the
/// invoking player slot is active (`:1927-1928`); the `num += 0.5f` loop
/// (2 iterations) draws the angle `NextFloat` (`:1937`) and
/// `NextVector2Circular(4,4)` (`:1938`) each.
fn dead_cells_beheaded_effect(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    players: &crate::orch_dispatch::D54Players<'_>,
) {
    if !matches!(players.get(s.invoker as usize), Some(Some(_))) {
        return; // `player.active` gate (`:1928`)
    }
    let mut num = 0.0f32;
    while num < 1.0 {
        let _f = std::f32::consts::PI * 2.0 * rng.next_float(); // `:1937`
        let _vector = next_vector2_circular(rng, 4.0, 4.0) * 0.5; // `:1938` (× num2)
        num += 0.5;
    }
}

/// `Spawn_MoonLordWhipEye` (byte 45, `:1897-1918`): the asset-loaded gate is
/// always true in game; two `NextFloat`s — the phase (`:1904`) and the scale
/// (`:1915`).
pub(crate) fn moon_lord_whip_eye(rng: &mut UnifiedRandom) {
    let _f = std::f32::consts::PI * 2.0 * rng.next_float(); // `:1904`
    let _scale = 0.7 + 0.45 * rng.next_float(); // `:1915`
}

/// `Spawn_PlayerVoiceOverrideSound` (byte 46, `:2870-2885`): swaps the
/// player's `voiceOverride` to `(sbyte)info` and calls `PlayHurtSound`
/// (`Player.cs:38948-39092`); only voice 6 draws `Next(5)` (`Player.cs:38981`,
/// and the stoned early return `:38955` pre-empts it).
fn player_voice_override_sound(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    players: &crate::orch_dispatch::D54Players<'_>,
) {
    if s.invoker >= u8::MAX {
        return; // `:2873`
    }
    let Some(Some(player)) = players.get(s.invoker as usize) else { return }; // `:2875`
    if player.dead {
        return; // `player.active && !player.dead` (`:2876`)
    }
    if (s.info as i8) == 6 && !player.stoned {
        let _rare = rng.next_max(5); // `Player.cs:38981`
    }
}

/// `ItemID.Sets.IsFishingCrate` (`ItemID.cs:1084`) — the crate item ids that
/// make a `FakeFishParticle` inanimate (`FakeFishParticle.cs:424`; the other
/// inanimate id is `ItemID.Sets.FakeFishInanimate` = {2423}, `ItemID.cs:1080`).
const FISHING_CRATES: &[i32] = &[
    2334, 2335, 2336, 3203, 3204, 3205, 3206, 3207, 3208, 4405, 4407, 4877, 5002, 3979, 3980, 3981, 3982,
    3983, 3984, 3985, 3986, 3987, 4406, 4408, 4878, 5003,
];

/// `Spawn_FakeFish` (byte 51, `:1355-1370`) / `Spawn_FakeFishJump` (byte 54,
/// same body with `jumping: true`): `lifeTimeTotal = Next(240,421)` (`:1360`),
/// then `FakeFishParticle.Prepare` (`FakeFishParticle.cs:415-434`):
/// `NextFloat` (`:418`), `Next(3)` state (`:422`), the inanimate gate by item
/// id (`:424-429`), `PickNewVelocity` — `NextVector2Circular(1.5,0.6)` and,
/// only when InterestedInBobber, one more `NextFloat` (`:404-407`) —
/// `Next(30,121)` (`:431`); `TryJumping` adds `Next(0,11)` when not inanimate
/// (`:438-443`).
fn fake_fish(s: &OrchestraSettings, rng: &mut UnifiedRandom, jumping: bool) {
    let item_type = s.info; // `UniqueInfoPiece = fisher.rolledItemDrop` (`Projectile.cs:20875`)
    let _life_time = rng.next_range(240, 421); // `:1360`
    let _total_scale = 0.6 + 0.15 * rng.next_float(); // `FakeFishParticle.cs:418`
    let mut interested = rng.next_max(3) != 0; // `:422`
    let inanimate = FISHING_CRATES.contains(&item_type) || item_type == 2423; // `:424`
    if inanimate {
        interested = false;
        // `_state = FreeRoaming; _isInanimate = true` (`:426-428`)
    }
    let _target_velocity = next_vector2_circular(rng, 1.5, 0.6); // `:404`
    if interested {
        let _bobber_scale = rng.next_float(); // `:407`
    }
    let _steer_time = rng.next_range(30, 121); // `:431`
    if jumping && !inanimate {
        let _jump_delay = rng.next_range(0, 11); // `:443`
    }
}

/// `Spawn_LakeSparkle` (byte 52, `:1336-1353`): six `NextFloat`s in C# order —
/// discarded sink `-0.1 - 0.4*NextFloat` (`:1339`), lifetime
/// `50 + 90*NextFloat` (`:1342`), tint `NextFloat` (`:1345`), rotation
/// `NextFloat*2π` (`:1348`), `NextFloatDirection*2π/32` (`:1349`), scale
/// `0.5 + 0.5*NextFloat` (`:1351`).
fn lake_sparkle(s: &OrchestraSettings, rng: &mut UnifiedRandom) {
    let _sink = -0.1 - 0.4 * rng.next_float(); // `:1339`
    let _num = 50.0 + 90.0 * rng.next_float(); // `:1342`
    let _tint = rng.next_float(); // `:1345`
    let _rotation = rng.next_float() * (std::f32::consts::PI * 2.0); // `:1348`
    let _rotation_velocity = rng.next_float_direction() * (std::f32::consts::PI * 2.0) / 32.0; // `:1349`
    let _scale = 0.5 + 0.5 * rng.next_float(); // `:1351`
    let _ = s;
}

/// `Spawn_StormLightningWindup` (byte 62, `:975-1025`): phase `NextFloat`
/// (`:977`), `num2 = Next(1,3)` (`:978`), then `num2` iterations:
/// `Next(7,11)` (`:990`), `NextFloatDirection` (`:991`), `NextFloat` speed
/// (`:992`), `NextVector2Circular(6,6)` (`:993`), `Next(3)` flip gate (`:1006`).
fn stormlightning_windup(rng: &mut UnifiedRandom) {
    let num = rng.next_float() * (std::f32::consts::PI * 2.0); // `:977`
    let num2 = rng.next_range(1, 3) as f32; // `:978`
    let mut num5 = 0.0f32;
    while num5 < 1.0 {
        let _num6 = rng.next_range(7, 11); // `:990`
        let _f = std::f32::consts::PI * 2.0 * num5 + num + rng.next_float_direction() * 0.25; // `:991`
        let _num7 = rng.next_float() * 3.0 + 0.1; // `:992`
        let _vector = next_vector2_circular(rng, 6.0, 6.0) * 0.7; // `:993`
        if rng.next_max(3) == 0 {
            // `:1006-1010` — position/velocity writes only, no extra draw.
        }
        num5 += 1.0 / num2;
    }
}

/// `Spawn_InScreenDungeonSpawn` (byte 66, `:882-896`): `num = Next(2,5)`
/// (`:888`); per iteration the `NewGorePerfect` argument draws in C# order —
/// `movementVector * new Vector2(NextFloat, 0.5 + NextFloat*0.5)` (2 floats),
/// `NextVector2Circular(2,2)` (2 floats), `Next(61,64)` — then
/// `Gore.NewGorePerfect` (`Gore.cs:1347-1353` → `NewGore` kicks
/// `Next(10,31)`, `Next(-20,21)` unless paused/generating), then
/// `scale *= 1f; position -= velocity * 5f` (`:892-893`). After the loop the
/// `:895` `SoundEngine.PlaySound(NpcsByNetId[info].HitSound, (int)X, (int)Y)`
/// plays the spawned NPC's hit cue (C0840).
fn in_screen_dungeon_spawn(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    gore: &mut tr_core::gore::GorePool,
    ctx: &SpawnCtx,
    world: &World,
    audio: Option<&mut crate::audio::Audio>,
) {
    let vector = s.position + Vec2::new(-0.5, -1.0) * s.movement; // `:887`
    let num = rng.next_range(2, 5); // `:888`
    for _ in 0..num {
        let fx = rng.next_float(); // `:891`
        let fy = 0.5 + rng.next_float() * 0.5; // `:891`
        let gpos = vector + Vec2::new(-16.0, -16.0) + s.movement * Vec2::new(fx, fy); // `:891`
        let gvel = next_vector2_circular(rng, 2.0, 2.0); // `:891`
        let gtype = rng.next_range(61, 64); // `:891`
        let idx = if ctx.game_paused || ctx.generating {
            tr_core::gore::GORE_SENTINEL
        } else {
            gore.new_gore_perfect(rng, world, gpos, gvel, gtype, 1.0)
        };
        let g = gore.slot_mut(idx);
        g.scale *= 1.0; // `:892`
        let v = g.velocity;
        g.position -= v * 5.0; // `:893`
    }
    // C0840 / `:895` — `SoundEngine.PlaySound(ContentSamples.NpcsByNetId[
    // uniqueInfoPiece].HitSound, (int)settings.PositionInWorld.X,
    // (int)settings.PositionInWorld.Y)`: the legacy-style façade draws the
    // case-3 pitch roll on the caller's stream after the gore loop.
    if let Some(audio) = audio {
        if let Some((kind, _)) = crate::npc::kind_from_net_id(s.info) {
            if let Some(cue) = kind.hit_sound() {
                let _ = audio.play_npc_hit_sound(cue, s.position.x, s.position.y, rng);
            }
        }
    }
}

/// `Spawn_CattivaHit` (byte 67, `:3765-3796`): phase `NextFloat` (`:3767`),
/// then the `1f/6f` loop (6 iterations): `NextFloatDirection` (`:3772`),
/// `NextVector2Circular(6,6)` (`:3775`), tint `NextFloat` (`:3776`),
/// `Next(2)` (`:3777`) with its `NextFloat` re-tint (`:3779`), scale
/// `NextFloat*0.7+0.1` (`:3787`).
pub(crate) fn cattiva_hit(rng: &mut UnifiedRandom) {
    let num = rng.next_float() * (std::f32::consts::PI * 2.0); // `:3767`
    let num2 = 6.0f32; // `:3768`
    let mut num3 = 0.0f32;
    while num3 < 1.0 {
        let _num4 = std::f32::consts::PI * 2.0 * num3 + num + rng.next_float_direction() * 0.25; // `:3772`
        let _vector3 = next_vector2_circular(rng, 6.0, 6.0) * 0.7; // `:3775`
        let _tint = rng.next_float(); // `:3776`
        if rng.next_max(2) == 0 {
            let _tint2 = rng.next_float(); // `:3779`
        }
        let _scale = rng.next_float() * 0.7 + 0.1; // `:3787`
        num3 += 1.0 / num2;
    }
}

/// `LCG32Random.Next(int maxValue)` (`LCG32Random.cs:14-27`): advance, then
/// `(uint)((ulong)((long)state * (long)maxValue) >> 32)`.
fn lcg_next_int(lcg: &mut Lcg32Random, max_value: u32) -> u32 {
    lcg.state = lcg
        .state
        .wrapping_mul(-1856014347i32 as u32)
        .wrapping_add(1);
    ((lcg.state as u64 * max_value as u64) >> 32) as u32
}

/// `StormLightningParticle.EmitSpawnDust` (`StormLightningParticle.cs:78-135`)
/// for the `Spawn_ArcLightning` `Prepare` overload (`AnchorToPlayerHand >= 0`,
/// `SteadyLight = true`): `flag` true picks type 278, `num4 = Remap(dist(last,
/// first), 100, 500, 2, 5)`, `color *= 1.2f`, `num = 1.2`, `num2 = 0.7`,
/// `num3 = 2`. Per LCG hit: `NewDustPerfect(position, 278)` + `HackFrame(278)`
/// + the field writes, `noLight = noLightEmittance = true`, the
/// `lcg.Next(positions.Length) >= i` anchor customData roll, then
/// `Dust.CloneDust` and the `flag` overwrites (velocity = dust.velocity,
/// scale = dust.scale * 0.66, color = (255,255,255,0)). The per-hit
/// `LCG32Random(seed)` is NOT `Main.rand`; the `Main.rand` draws are only the
/// NewDustPerfect/HackFrame/CloneDust internals.
#[allow(clippy::too_many_arguments)]
fn emit_arc_surge_spawn_dust(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    seed: u32,
    color: Color,
    positions: &[Vec2],
    rotations: Option<&[f32]>,
) {
    let mut lcg = Lcg32Random::new(seed); // `:80`
    let first = positions.first().copied().unwrap_or_default();
    let last = positions.last().copied().unwrap_or_default();
    // XNA `Vector2.Distance`: f32 sum of squares, double sqrt cast to f32.
    let dx = last.x - first.x;
    let dy = last.y - first.y;
    let distance = ((dx * dx + dy * dy) as f64).sqrt() as f32;
    let num4 = crate::projectile::remap(distance, 100.0, 500.0, 2.0, 5.0); // `:85-88`
    // XNA `color *= 1.2f` (`:89`): truncating per channel, clamped to 255.
    let mul = crate::ui::color::mul([color.r, color.g, color.b, color.a], 1.2);
    let color = Color::new(mul[0], mul[1], mul[2], mul[3]);
    let dust_type = 278; // `:88`
    let num = 1.2f32; // `:90`
    let num2 = 0.7f32; // `:87`
    let num3 = 2.0f32; // `:91`
    let len = positions.len();
    let max_value = (len as f32 / num4).ceil() as i32; // `:95`
    for i in 5..len.saturating_sub(5) {
        if lcg_next_int(&mut lcg, max_value.max(0) as u32) != 0 { // `:98`
            continue;
        }
        let position = positions[i]; // `:99`
        let velocity = match rotations {
            Some(r) => -to_rotation_vector2(r[i]), // `:100-105`
            None => Vec2::Y,
        };
        let idx = dust.new_dust_perfect(
            rng,
            ctx,
            world,
            position,
            dust_type,
            None,
            0,
            Color::default(),
            1.0,
        ); // `:107`
        let d = dust.slot_mut(idx);
        d.hack_frame(rng, 278); // `:108`
        d.color = color; // `:109`
        d.velocity = velocity; // `:110-111`
        d.velocity *= (3.0 + lcg.next_float() * 6.5) * num; // `:112-113`
        d.fade_in = 0.0; // `:114`
        d.scale = num2 + lcg.next_float() * 0.5; // `:115`
        d.no_gravity = true; // `:116`
        d.no_light = true; // `:118-120` steadyLight
        d.no_light_emittance = true;
        d.position -= d.velocity * num3; // `:121`
        if lcg_next_int(&mut lcg, len as u32) >= i as u32 { // `:122-125`
            d.custom_player = true;
        }
        let clone = dust.clone_dust(rng, ctx, world, idx); // `:126`
        {
            let c = dust.slot_mut(clone);
            c.velocity *= 0.5; // `:127`
            c.scale -= 0.3; // `:128`
        }
        // `:129-134` — flag (AnchorToPlayerHand >= 0) is always true on this lane.
        let (v, sc) = {
            let d = dust.slot(idx);
            (d.velocity, d.scale)
        };
        let c = dust.slot_mut(clone);
        c.velocity = v;
        c.scale = sc * 0.66;
        c.color = Color::new(255, 255, 255, 0);
    }
}

/// `Spawn_ArcLightning`'s `Prepare` half (`ParticleOrchestrator.cs:1248-1266`):
/// `white` is `Color.White` unless `info != 0` packs it; `flag = movement.y == 1`
/// only scales the (renderer-only) lifetime `num = 16/48`; `seed = (int)movement.x`;
/// `stormLightningParticle.Prepare(LightningGenerator.GetArcSurgeWeaponGenerator(
/// playerAnchorPos, positionInWorld), seed, playerAnchorPos, positionInWorld, ...,
/// steadyLight: true)` -> `Generate(bolts, seed, position, position - anchor)` +
/// `EmitSpawnDust`; then `PositionInWorld = EndPosition` and `Lighting.AddLight(
/// EndPosition, white.R/255f, white.G/255f, white.B/255f)` (queued on
/// `DustPool::pending_lights` like Spawn_LightningSmall, A05-0115).
fn arc_surge_emit(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    anchor: Vec2,
) {
    let white = if s.info != 0 {
        let packed = s.info as u32;
        Color::new(
            (packed & 0xFF) as u8,
            ((packed >> 8) & 0xFF) as u8,
            ((packed >> 16) & 0xFF) as u8,
            ((packed >> 24) & 0xFF) as u8,
        )
    } else {
        Color::WHITE
    };
    let seed = s.movement.x as i32 as u32; // `:1260`
    let generator = LightningGenerator::arc_surge_weapon(anchor, s.position); // `:1262`
    let mut bolts = Vec::new();
    let main_bolt = generator.generate(
        Some(&mut bolts),
        seed,
        s.position,
        s.position - anchor,
        world,
        true,
        true,
    );
    emit_arc_surge_spawn_dust(
        rng,
        dust,
        ctx,
        world,
        seed,
        white,
        &main_bolt.positions,
        main_bolt.rotations.as_deref(),
    );
    // `:1264-1266` — settings.PositionInWorld = stormLightningParticle.EndPosition;
    // Lighting.AddLight(settings.PositionInWorld, white.R/255f, white.G/255f,
    // white.B/255f): the Vector2 overload truncates `position / 16f` (`Lighting.cs:139-142`).
    let end_position = main_bolt.positions.last().copied().unwrap_or(s.position);
    dust.pending_lights.push((
        (end_position.x / 16.0) as i32,
        (end_position.y / 16.0) as i32,
        [
            white.r as f32 / 255.0,
            white.g as f32 / 255.0,
            white.b as f32 / 255.0,
        ],
    ));
}

/// `Spawn_ArcLightning`'s sparkle loops (`ParticleOrchestrator.cs:1269-1320`):
/// `num2 = 1`, so each loop runs once. Loop 1: discarded `Next(4,9)` (`:1274`),
/// `NextVector2Circular(6,6)` (`:1275`), `Next(6)` frame (`:1278`); loop 2:
/// `Next(4,9)` (`:1293`), `NextVector2Circular(6,6)` (`:1294`). The Fading /
/// RandomizedFrame particle stores are the renderer skip.
fn arc_surge_loops(rng: &mut UnifiedRandom) {
    for _ in 0..1 {
        let _num4 = rng.next_range(4, 9); // `:1274`
        let _circ = next_vector2_circular(rng, 6.0, 6.0) * 0.7; // `:1275`
        let _frame = rng.next_max(6); // `:1278`
    }
    for _ in 0..1 {
        let _num6 = rng.next_range(4, 9); // `:1293`
        let _circ = next_vector2_circular(rng, 6.0, 6.0) * 0.7; // `:1294`
    }
}

/// `Spawn_ArcLightning` (byte 71, `ParticleOrchestrator.cs:1245-1321`, C0046):
/// the full C# order — `Prepare` (hand-anchored bolt + `EmitSpawnDust` on
/// `Main.rand` + `AddLight`) FIRST, then `SoundEngine.PlaySound(SoundID.Item15,
/// playerAnchorPos)` `(2,15)` (case-2 pitch roll `Next(-6,7)` after the
/// attenuation gate), then the `SoundID.ArcSurge` `(2,203)` pitch ARGUMENT
/// `Main.rand.NextFloatDirection() * 0.2f - 0.05f` (drawn unconditionally, even
/// when muted), then its `(2,203)` play with volume-scale 0.6 (second
/// attenuation-gated `Next(-6,7)`), then the two sparkle loops. `playerAnchorPos`
/// is `StormLightningParticle.GetPlayerAnchorPos(player)` = `HandPosition`
/// rotated relative to the player; an unresolved invoker falls back to
/// `settings.position` (zero-length bolt: zero EmitSpawnDust draws, loops intact).
fn arc_surge(
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    players: &crate::orch_dispatch::D54Players<'_>,
    mut audio: Option<&mut crate::audio::Audio>,
) {
    let anchor = players
        .get(s.invoker as usize)
        .and_then(|p| *p)
        .map(|p| p.hand_position())
        .unwrap_or(s.position);
    arc_surge_emit(s, rng, dust, ctx, world, anchor);
    if let Some(audio) = audio.as_deref_mut() {
        let _ = audio.play_proj_sound((2, 15), anchor.x, anchor.y, 0.0, 1.0, rng); // `:1267`
    }
    let pitch = rng.next_float_direction() * 0.2 - 0.05; // `:1268` argument
    if let Some(audio) = audio.as_deref_mut() {
        let _ = audio.play_proj_sound((2, 203), anchor.x, anchor.y, pitch, 0.6, rng); // `:1268`
    }
    arc_surge_loops(rng);
}

/// `ParticleOrchestrator.SpawnParticlesDirect` (`ParticleOrchestrator.cs:162-
/// 416`) — the synchronous dispatch the `RequestParticleSpawn` head (`:52-59`)
/// calls. ONE composed router (research/131 §8.5, the d54j declaration):
/// this match owns e4's lane kinds (sites 41-61 plus the draw-free Night's
/// Edge 10, BlueLightningSmallLong 65, SporeCloud 73, the HarpyCharm trio
/// 70/76/78, the sound-only 20/21/22/30/64 and the 24 bodies A05-0002
/// ported out of `orchestra_kind::UNPORTED`); the `_` arm delegates
/// to `orch_dispatch::spawn_orchestra_d54` (d54's 24 arms / 31 kind bytes,
/// sites 1-40, research/370) — never both for one kind (the kind sets are
/// DISJOINT, verified byte-for-byte and pinned by
/// `router_kind_sets_partition_the_enum`). `BlueLightningSmall` (37) and
/// `RedLightningSmall` (77) BOTH route to `Spawn_LightningSmall`
/// (`:291-292`/`:399-400`); the red caller packs
/// `GetLightningColor(1122).PackedValue` into `settings.info` (the emitter's
/// `info != 0` arm re-types 226→331 and re-colours). The draws ride the
/// CALLER's pass stream in C# statement order (the module contract).
/// `WorldGen.genRand` is `Main.rand` (`WorldGen.cs:4349`), so the d54 tile
/// sweeps' ladder draws ride that same pass stream (A05-0001 — no separate
/// `frame_rng` clone). `disco` the `Main.DiscoR/G/B` snapshot, `players`
/// the `Main.player` resolution slice — the d54 arms' inputs (the e4 arms
/// ignore them).
/// `flashy_effects_world`/`shimmer_alpha` are the
/// `Main.FlashyEffectsWorld`/`Main.shimmerAlpha` pair `Main.NewLightning`
/// reads (`Main.cs:60344`; the d54 StormLightning arm's `!weapon` gate).
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_orchestra(
    kind: u8,
    s: &OrchestraSettings,
    rng: &mut UnifiedRandom,
    disco: [u8; 3],
    dust: &mut DustPool,
    gore: &mut tr_core::gore::GorePool,
    ctx: &SpawnCtx,
    world: &World,
    players: &crate::orch_dispatch::D54Players<'_>,
    flashy_effects_world: bool,
    shimmer_alpha: f32,
    audio: Option<&mut crate::audio::Audio>,
) {
    use orchestra_kind::*;
    match kind {
        KEYBRAND => keybrand(s, rng),
        FLAME_WADERS => flame_waders(s, rng, dust, ctx, world),
        WOF_GOAT_MOUNT_FLAMES => wof_goat_mount_flames(s, rng, dust, ctx, world),
        RAINBOW_ROD_HIT => rainbow_rod_hit(s, rng, dust, ctx, world),
        STARDUST_PUNCH => stardust_punch(s, rng, dust, ctx, world),
        PRINCESS_WEAPON => princess_weapon(s, rng, dust, ctx, world),
        PALADINS_HAMMER => paladins_hammer(s, rng, dust, ctx, world),
        NIGHTS_EDGE => nights_edge(s, rng, dust, ctx, world),
        TRUE_NIGHTS_EDGE => true_nights_edge(s, rng, dust, ctx, world),
        EXCALIBUR => excalibur(s, rng, dust, ctx, world),
        TRUE_EXCALIBUR => true_excalibur(s, rng, dust, ctx, world),
        TERRA_BLADE => terra_blade(s, rng, dust, ctx, world),
        SHIMMER_ARROW => shimmer_arrow(s, rng, dust, ctx, world),
        SHIMMER_BLOCK => shimmer_block(s, rng),
        BLUE_LIGHTNING_SMALL | RED_LIGHTNING_SMALL => lightning_small(s, rng, dust, ctx, world),
        BLUE_LIGHTNING_SMALL_LONG => blue_lightning_small_long(s, rng, dust, ctx, world),
        CLASSY_CANE => classy_cane(s, rng, dust, gore, ctx, world),
        FORMAT_C => format_c(s, rng, dust, ctx, world),
        // `Spawn_StellarTune` (`:3675-3701`): draw-only sparkle burst.
        STELLAR_TUNE => stellar_tune(s, rng),
        // `Spawn_Chlorophyte` (`:3798-3814`): RNG-free particle-only body.
        SPORE_CLOUD => spore_cloud(),
        // `Spawn_HarpyCharm` (`:472-591`) for the three item ids: sound is
        // the audio lane's, the draws are `harpy_charm_particle_draws`.
        HARPY_CHARM => crate::projectile_harpy_charm::harpy_charm_particle_draws(rng, 6166),
        PHOENIX_QUIVER => crate::projectile_harpy_charm::harpy_charm_particle_draws(rng, 6181),
        SERAPH_NECKLACE => crate::projectile_harpy_charm::harpy_charm_particle_draws(rng, 6180),
        // The sound-only hit orchestras live in the audio lane (the call
        // sites play Item175/Item178/Item16); no draws here.
        SLAP_HAND | FLY_MEAL | WAFFLE_IRON => {}
        // A05-0002 — the last 24 bodies (C# statement-order `Main.rand` draws).
        BLACK_LIGHTNING_HIT => black_lightning_hit(s, rng),
        BLACK_LIGHTNING_SMALL => black_lightning_small(s, rng),
        SILVER_BULLET_SPARKLE => silver_bullet_sparkle(s, rng),
        CHLOROPHYTE_LEAF_CRYSTAL_PASSIVE => chlorophyte_leaf_crystal_passive(rng),
        // `Spawn_LeafCrystalShot` (`:3130-3153`): RNG-free particle-only body.
        CHLOROPHYTE_LEAF_CRYSTAL_SHOT => {}
        BEST_REFORGE => best_reforge(rng),
        PET_EXCHANGE => pet_exchange(s, rng, gore, ctx, world),
        // `Spawn_VampireOnFire` (`:2919-2922`): sound only (Item20), no draws.
        VAMPIRE_ON_FIRE => {}
        GAS_TRAP => gas_trap(s, rng, audio),
        ITEM_TRANSFER => item_transfer(s, rng),
        SHIMMER_TOWN_NPC_SEND => shimmer_town_npc_send(s, rng),
        DEAD_CELLS_MUSHROOM_BOI_EXPLOSION => dead_cells_mushroom_boi_explosion(rng),
        DEAD_CELLS_BEHEADED_EFFECT => dead_cells_beheaded_effect(s, rng, players),
        // `Spawn_DeadCellsMushroomBoiTargetFound` (`:2519-2532`): RNG-free.
        DEAD_CELLS_MUSHROOM_BOI_TARGET_FOUND => {}
        MOON_LORD_WHIP_EYE => moon_lord_whip_eye(rng),
        PLAYER_VOICE_OVERRIDE_SOUND => player_voice_override_sound(s, rng, players),
        FAKE_FISH => fake_fish(s, rng, false),
        LAKE_SPARKLE => lake_sparkle(s, rng),
        FAKE_FISH_JUMP => fake_fish(s, rng, true),
        STORMLIGHTNING_WINDUP => stormlightning_windup(rng),
        // `Spawn_HeroicisSetSpawnSound` (`:898-901`): sound only, no draws.
        HEROICIS_SET_SPAWN_SOUND => {}
        IN_SCREEN_DUNGEON_SPAWN => in_screen_dungeon_spawn(s, rng, gore, ctx, world, audio),
        CATTIVA_HIT => cattiva_hit(rng),
        ARC_SURGE => arc_surge(s, rng, dust, ctx, world, players, audio),
        // The d54 half of the ONE composed router (research/131 §8.5):
        // its 31 kind bytes (24 arms) own the remaining ported bodies.
        _ => crate::orch_dispatch::spawn_orchestra_d54(kind, s, rng, disco, dust, ctx, world, players, flashy_effects_world, shimmer_alpha, audio, Some(gore)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World::new("e4".into(), 200, 200)
    }

    /// A permissive ctx: the whole world on-screen, the full budget —
    /// the pool never culls (the e2 `ctx()` convention).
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

    fn settings() -> OrchestraSettings {
        OrchestraSettings {
            position: Vec2::new(900.0, 900.0),
            movement: Vec2::new(3.0, -4.0),
            info: 0,
            invoker: 0,
        }
    }

    /// W4-e4 — sites 2653/2658: 2 head draws per outer iteration, then
    /// ONLY i==0 spawns — 4 pairs × 2 dusts × (2 argument draws + 6
    /// internals; 306 is outside the tweak chain). The mirror walks the
    /// same sequence; the colour's A halves by INTEGER division.
    #[test]
    fn w4_e4_shimmer_arrow_spends_the_head_draws_and_the_i0_pairs() {
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(17);
        let s = settings();
        shimmer_arrow(&s, &mut rng, &mut pool, &c, &w);
        // 8 dusts, all type 306, fadeIn 1.2, scale 1.4, noGravity, the
        // half-alpha colour (255 / 2 = 127 integer); position pinned by
        // NewDustPerfect.
        let slots = active(&pool);
        assert_eq!(slots.len(), 8);
        for &i in &slots {
            let d = pool.slot(i);
            assert_eq!(d.dust_type, 306);
            assert!(d.no_gravity);
            assert_eq!(d.scale, 1.4);
            assert_eq!(d.fade_in, 1.2);
            assert_eq!(d.color.a, 127);
            assert_eq!(d.position, s.position);
        }
        // c12831 — an explicit C#-derived velocity oracle (`:2666` / `:2671`):
        // per i==0 num4 iteration the two type-306 dusts take
        // `vector2.RotatedBy(NextFloatDirection() * 2π * 0.025f) * NextFloat()`
        // and the NEGATED base for dust2 (`vector2 = (π/2 * num4 + num2)
        // .ToRotationVector2() * 4`). Replay the draws from the same seed and
        // assert every velocity and colour against the formula (not itself).
        let mut mirror = UnifiedRandom::new(17);
        let mut mpool = DustPool::new();
        let mut k = 0usize;
        for i in 0..2 {
            let num2 = std::f32::consts::PI * 2.0 * mirror.next_float_direction() * 0.05;
            let mut color = hsl(mirror.next_float(), 0.5);
            color.a /= 2;
            for num4 in 0..4 {
                let vector2 = to_rotation_vector2(std::f32::consts::PI / 2.0 * num4 as f32 + num2) * 4.0;
                if i == 0 {
                    for sign in [1.0f32, -1.0f32] {
                        let dir = mirror.next_float_direction();
                        let mag = mirror.next_float();
                        let expected_vel = rotated_by(
                            vector2 * sign,
                            (dir * (std::f32::consts::PI * 2.0) * 0.025) as f64,
                        ) * mag;
                        let _ = mpool.new_dust_perfect(&mut mirror, &c, &w, s.position, 306, Some(expected_vel), 0, Color::default(), 1.0);
                        let d = pool.slot(slots[k]);
                        assert_eq!(d.velocity, expected_vel, "shimmer-arrow dust {k} velocity");
                        assert_eq!(d.color, color, "shimmer-arrow dust {k} colour");
                        k += 1;
                    }
                }
            }
        }
        assert_eq!(k, 8);
        assert_eq!(rng.peek(), mirror.peek(), "shimmer-arrow draw ledger (68 draws)");
        // The draw-count contract against a bare stream: 2 head draws per
        // outer iteration (2×2) + i==0's 4 pairs × 2 dusts × (2 argument +
        // 6 internals; 306 is outside the tweak chain) = 4 + 64 = 68.
        let mut bare = UnifiedRandom::new(17);
        for _ in 0..68 {
            bare.next();
        }
        assert_eq!(rng.next_range(0, 1000), bare.next_range(0, 1000));
    }

    /// W4-e4 — site 2906: the Next(0,2) gate, the gore 1218 spawn (argument
    /// pair + the two `NewGore` velocity kicks, `Gore.cs:1401-1402`), then 7
    /// dusts each with a Next(3) noGravity gate. The mirror replays the exact
    /// draw sequence.
    #[test]
    fn w4_e4_classy_cane_keeps_the_gore_argument_split() {
        let w = world();
        let c = ctx();
        let s = settings();
        let mut pool = DustPool::new();
        let mut gore = tr_core::gore::GorePool::new();
        let mut rng = UnifiedRandom::new(23);
        let mut mirror = UnifiedRandom::new(23);
        let mut mpool = DustPool::new();
        classy_cane(&s, &mut rng, &mut pool, &mut gore, &c, &w);
        let pos = Vec2::new(s.position.x - 10.0, s.position.y - 10.0);
        let num4 = mirror.next_range(0, 2) as usize;
        for _ in 0..num4 {
            let _gx = mirror.next_max(20);
            let _gy = mirror.next_max(20);
            // `Gore.NewGore`'s two velocity kicks (`Gore.cs:1401-1402`) ride
            // BEFORE the `:2902` velocity overwrite (production replays them).
            let _gy_kick = mirror.next_range(10, 31);
            let _gx_kick = mirror.next_range(-20, 21);
            let _vx = mirror.next_range(-10, 11);
            let _vy = mirror.next_max(6);
        }
        let mut expect = 0usize;
        for _ in 0..7 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, pos, 20, 20, 10, 0.0, -1.0, 80, Color::default(), 1.1);
            let gate = mirror.next_max(3) != 0;
            let d = pool.slot(expect);
            assert_eq!(d.dust_type, 10);
            assert_eq!(d.alpha, 80);
            assert_eq!(d.no_gravity, gate);
            assert_eq!(d.position, mpool.slot(idx).position);
            assert_eq!(d.velocity, mpool.slot(idx).velocity);
            expect += 1;
        }
        assert_eq!(active(&pool).len(), expect);
        // The gore 1218 body (`:2901-2902`) is spawned, one per gate pass.
        let live: Vec<_> = gore.slots().iter().filter(|g| g.active).collect();
        assert_eq!(live.len(), num4);
        for g in live {
            assert_eq!(g.gore_type, 1218);
            assert!(g.velocity.y <= -3.0);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e4 — `Gore.cs:1366-1373`/`:1401-1402` + `:2901-2902`: while paused /
    /// generating `Gore.NewGore` returns 600 BEFORE its two velocity kicks;
    /// the argument pair (`Next(20)`×2) and the velocity-overwrite draws
    /// (`Next(-10, 11)` + `Next(6)`) still roll, and no gore becomes active.
    #[test]
    fn w4_e4_classy_cane_gore_kicks_follow_the_new_gore_guards() {
        let w = world();
        let s = settings();
        let pos = Vec2::new(s.position.x - 10.0, s.position.y - 10.0);
        for (paused, generating) in [(true, false), (false, true), (false, false)] {
            let mut c = ctx();
            c.game_paused = paused;
            c.generating = generating;
            let mut saw_gore = false;
            for seed in 0..64 {
                let mut pool = DustPool::new();
                let mut gore = tr_core::gore::GorePool::new();
                let mut rng = UnifiedRandom::new(seed);
                classy_cane(&s, &mut rng, &mut pool, &mut gore, &c, &w);
                let live = gore.slots().iter().filter(|g| g.active).count();
                let mut probe = UnifiedRandom::new(seed);
                let mut mpool = DustPool::new();
                let num4 = probe.next_range(0, 2) as usize;
                if paused || generating {
                    assert_eq!(live, 0, "paused/generating refuses the gore body");
                } else {
                    saw_gore |= live > 0;
                }
                for _ in 0..num4 {
                    probe.next_max(20);
                    probe.next_max(20);
                    if !(paused || generating) {
                        probe.next_range(10, 31);
                        probe.next_range(-20, 21);
                    }
                    probe.next_range(-10, 11);
                    probe.next_max(6);
                }
                for _ in 0..7 {
                    mpool.new_dust(&mut probe, &c, &w, pos, 20, 20, 10, 0.0, -1.0, 80, Color::default(), 1.1);
                    probe.next_max(3);
                }
                assert_eq!(rng.peek(), probe.peek(), "paused {paused} generating {generating} seed {seed}");
            }
            if !(paused || generating) {
                assert!(saw_gore, "the Next(0,2) gate fires within 64 seeds");
            }
        }
    }

    /// W4-e4 — sites 2997/3000/3058/3061: six Next(2) gates (2 + 4),
    /// each PASSED gate spawns a pair (2 argument draws + 7 internals —
    /// 242 and 169 both ride the tweak chain's extra Next(-10,6)); a
    /// failed gate spends only its one draw. Twin-pool parity over the
    /// whole arm.
    #[test]
    fn w4_e4_true_excalibur_gates_both_pairs() {
        let w = world();
        let c = ctx();
        let s = settings();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(29);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(29);
        true_excalibur(&s, &mut rng, &mut pool, &c, &w);
        let mut expect = 0usize;
        for (count, dtype) in [(2, 242), (4, 169)] {
            for _ in 0..count {
                if mirror.next_max(2) != 0 {
                    for _ in 0..2 {
                        let _dir = mirror.next_float_direction();
                        let _mag = mirror.next_float();
                        let idx = mpool.new_dust_perfect(&mut mirror, &c, &w, s.position, dtype, Some(Vec2::ZERO), 0, Color::default(), 1.0);
                        let d = pool.slot(expect);
                        assert_eq!(d.dust_type, dtype);
                        assert!(d.no_gravity);
                        assert_eq!(d.scale, 1.4);
                        // The internals' positions match (the Perfect
                        // overwrite pins position; velocity is the
                        // argument, checked via the stream parity below).
                        assert_eq!(d.position, mpool.slot(idx).position);
                        expect += 1;
                    }
                }
            }
        }
        assert_eq!(active(&pool).len(), expect);
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
    }

    /// W4-e4 — sites 2775/2778 + 2837/2840: the blade arms draw NO head
    /// floats — 4 pairs × 2 dusts × (2 + internals) each; 107 is outside
    /// the tweak chain (6), 169 inside (7). The terra blade's angle rides
    /// the movement's atan2, the excalibur's is flat 0.
    #[test]
    fn w4_e4_terra_blade_and_excalibur_draw_only_the_pairs() {
        let w = world();
        let c = ctx();
        let s = settings();
        // TerraBlade: type 107, 6 internals → 8 × (2 + 6) = 64 draws.
        {
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(37);
            terra_blade(&s, &mut rng, &mut pool, &c, &w);
            let slots = active(&pool);
            assert_eq!(slots.len(), 8);
            for &i in &slots {
                assert_eq!(pool.slot(i).dust_type, 107);
                assert!(pool.slot(i).no_gravity);
                assert_eq!(pool.slot(i).position, s.position);
            }
            let mut bare = UnifiedRandom::new(37);
            for _ in 0..8 * (2 + 6) {
                bare.next();
            }
            assert_eq!(rng.next_range(0, 1000), bare.next_range(0, 1000));
        }
        // Excalibur: type 169, 7 internals → 8 × (2 + 7) = 72 draws.
        {
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(37);
            excalibur(&s, &mut rng, &mut pool, &c, &w);
            let slots = active(&pool);
            assert_eq!(slots.len(), 8);
            for &i in &slots {
                assert_eq!(pool.slot(i).dust_type, 169);
                assert!(pool.slot(i).no_gravity);
                assert_eq!(pool.slot(i).position, s.position);
            }
            let mut bare = UnifiedRandom::new(37);
            for _ in 0..8 * (2 + 7) {
                bare.next();
            }
            assert_eq!(rng.next_range(0, 1000), bare.next_range(0, 1000));
        }
    }

    /// W4-e4 — sites 3195/3198: both loops step +2 over <3 (iterations 0
    /// and 2), the second spawns 2 pairs each → 4 pairs = 8 dusts, type
    /// 75 (tweak chain → 7 internals), 2 argument draws each = 9 × 8 = 72.
    #[test]
    fn w4_e4_true_nights_edge_steps_by_two_and_pairs_twice() {
        let w = world();
        let c = ctx();
        let s = settings();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(43);
        true_nights_edge(&s, &mut rng, &mut pool, &c, &w);
        let slots = active(&pool);
        assert_eq!(slots.len(), 8);
        for &i in &slots {
            assert_eq!(pool.slot(i).dust_type, 75);
            assert!(pool.slot(i).no_gravity);
            assert_eq!(pool.slot(i).scale, 1.4);
        }
        let mut bare = UnifiedRandom::new(43);
        for _ in 0..72 {
            bare.next();
        }
        assert_eq!(rng.next_range(0, 1000), bare.next_range(0, 1000));
    }

    /// W4-e4 — site 3478: the FULL RainbowRodHit body draws exactly 272
    /// (2 head + 6×7 sparkle + 12×19 dust), the same contract `prefix.rs`
    /// (S1-P-i45) consumes count-only — the wiring wave folds that drain
    /// into this emitter. 12 dusts + 12 clones = 24 live slots, type 267.
    #[test]
    fn w4_e4_rainbow_rod_hit_matches_the_prefix_272_contract() {
        let w = world();
        let c = ctx();
        let s = settings();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(53);
        rainbow_rod_hit(&s, &mut rng, &mut pool, &c, &w);
        let slots = active(&pool);
        assert_eq!(slots.len(), 24, "12 dusts + 12 clones");
        for &i in &slots {
            assert_eq!(pool.slot(i).dust_type, 267);
            assert!(pool.slot(i).no_gravity);
        }
        let mut bare = UnifiedRandom::new(53);
        for _ in 0..272 {
            bare.next();
        }
        assert_eq!(rng.next_range(0, 1000), bare.next_range(0, 1000));
    }

    /// W4-e4 — site 3324: 6 head draws (phase + the 5 sparkle-block:
    /// scale, size, angle, Circular(12,12)×2) + 2 × 17 tail (6 internals
    /// + 2 circular + 1 blend float + 2 circular + 6 clone internals) =
    /// 40; 2 dusts + 2 clones live, the final velocity overwrite pins
    /// movement, the clone halves scale.
    #[test]
    fn w4_e4_paladins_hammer_tail_overwrites_velocity_and_clones() {
        let w = world();
        let c = ctx();
        let s = settings();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(47);
        paladins_hammer(&s, &mut rng, &mut pool, &c, &w);
        let slots = active(&pool);
        assert_eq!(slots.len(), 4, "2 dusts + 2 clones");
        // The parent dusts (even slots) carry the movement velocity and
        // scale 0.1; the clones (odd slots) halve it and go White.
        for (k, &i) in slots.iter().enumerate() {
            let d = pool.slot(i);
            assert_eq!(d.dust_type, 267);
            assert!(d.no_gravity);
            if k % 2 == 0 {
                assert_eq!(d.velocity, s.movement);
                assert_eq!(d.scale, 0.1);
            } else {
                assert_eq!(d.scale, 0.05);
                assert_eq!(d.color, Color::WHITE);
            }
        }
        let mut bare = UnifiedRandom::new(47);
        for _ in 0..40 {
            bare.next();
        }
        assert_eq!(rng.next_range(0, 1000), bare.next_range(0, 1000));
    }

    /// W4-e4 — site 3723: 5 head draws (1 num dir + 2 block dirs + 2
    /// circular) + 12 × 13 (2 speed args + 6 internals + 5 post rolls) =
    /// 161; 12 type-213 dusts, the Next(3) tail splits noGravity/scale.
    /// c12832: the mirror replays every post-spawn write (fadeIn, the three
    /// velocity multipliers, Y -= 4, the sign-dependent
    /// `RotatedBy(num ± π/2)` spin, `position -= velocity * 5` and the
    /// Next(3) tail), so the spin and the tail split are actually pinned
    /// (`ParticleOrchestrator.cs:3743-3760`).
    #[test]
    fn w4_e4_format_c_spins_the_minecart_sparks() {
        let w = world();
        let c = ctx();
        let s = settings();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(61);
        format_c(&s, &mut rng, &mut pool, &c, &w);
        let slots = active(&pool);
        assert_eq!(slots.len(), 12);
        // Independent C# oracle from the same seed.
        let mut mirror = UnifiedRandom::new(61);
        let mut mpool = DustPool::new();
        let num = to_rotation(s.movement) + std::f32::consts::PI / 2.0
            + 0.9424779 * mirror.next_float_direction(); // `:3705`
        // `:3710-3715` — the one-iteration Fading block arguments: two
        // direction floats + the Circular(8,8) pair, no dust.
        let _dir1 = mirror.next_float_direction();
        let _dir2 = mirror.next_float_direction();
        let _circ = next_vector2_circular(&mut mirror, 8.0, 8.0);
        let mut tail_zero = 0usize;
        let mut tail_nonzero = 0usize;
        let mut spin_plus = 0usize;
        let mut spin_minus = 0usize;
        for (n, &slot) in slots.iter().enumerate() {
            // `:3743` — the two speed arguments draw X then Y.
            let sx = mirror.next_range(-2, 3) as f32;
            let sy = mirror.next_range(-2, 3) as f32;
            let idx = mpool.new_dust(&mut mirror, &c, &w, s.position, 1, 1, 213, sx, sy, 0, Color::default(), 1.0);
            let base_scale = mpool.slot(idx).scale;
            let base_pos = mpool.slot(idx).position;
            // `:3745-3749` — the five post-spawn rolls in source order.
            let fade = base_scale + 1.0 + 0.01 * mirror.next_range(0, 51) as f32;
            let mut vel = mpool.slot(idx).velocity;
            vel *= mirror.next_range(15, 51) as f32 * 0.01;
            vel.x *= mirror.next_range(25, 101) as f32 * 0.01;
            vel.y -= mirror.next_range(15, 31) as f32 * 0.1;
            // `:3751` — the spin picks +π/2 when the post-multiplier
            // velocity X is positive, -π/2 otherwise; RNG-free.
            let half = if vel.x > 0.0 {
                spin_plus += 1;
                std::f32::consts::PI / 2.0
            } else {
                spin_minus += 1;
                -(std::f32::consts::PI / 2.0)
            };
            let expect_vel = rotated_by(vel, (num + half) as f64);
            let tail = mirror.next_max(3);
            let d = pool.slot(slot);
            assert_eq!(d.dust_type, 213, "dust {n}");
            assert_eq!(d.fade_in, fade, "dust {n} fadeIn");
            assert_eq!(d.velocity, expect_vel, "dust {n} spin velocity");
            assert_eq!(d.position, base_pos - Vec2::new(0.0, 4.0) - expect_vel * 5.0, "dust {n} position");
            if tail != 0 {
                assert!(!d.no_gravity, "dust {n} Next(3)={tail} clears noGravity");
                assert_eq!(d.scale, base_scale, "dust {n} scale");
                tail_nonzero += 1;
            } else {
                assert!(d.no_gravity, "dust {n} Next(3)=0 keeps noGravity");
                assert_eq!(d.scale, base_scale * 0.6, "dust {n} scale *= 0.6");
                tail_zero += 1;
            }
        }
        assert!(tail_zero > 0 && tail_nonzero > 0, "seed 61 must exercise both Next(3) outcomes");
        assert!(spin_plus > 0 && spin_minus > 0, "seed 61 must exercise both ±π/2 spin signs");
        assert_eq!(rng.peek(), mirror.peek(), "format_c draw ledger (161 draws)");
        let mut bare = UnifiedRandom::new(61);
        for _ in 0..161 {
            bare.next();
        }
        assert_eq!(rng.next_range(0, 1000), bare.next_range(0, 1000));
    }

    /// W4-e4 — sites 3882/3920: three iterations each draw Next(3) + a
    /// scale float + the gate; a passed gate spawns one 4×4 type-6
    /// NewDustDirect (alpha 100), then `Next(2) == 0` → noGravity + fadeIn
    /// 1.15, else scale 0.6; velocity *= 0.6, Y -= 1.2, noLight,
    /// position.Y -= 4 (`ParticleOrchestrator.cs:3902-3918` / `:3940-3956`).
    /// c12833/c12834: seed 155 trips the Next(16) gate (iterations 1 and 2)
    /// and the Next(8) gate (iterations 0 and 1) TWICE each, with BOTH
    /// Next(2) outcomes, so the spawn body and its fadeIn/scale/velocity
    /// writes into the `Next(2)` split are actually executed and asserted.
    #[test]
    fn w4_e4_flame_arms_gate_per_iteration() {
        let w = world();
        let c = ctx();
        let s = settings();
        for gate in [16i32, 8i32] {
            let mut pool = DustPool::new();
            let mut rng = UnifiedRandom::new(155);
            let mut mpool = DustPool::new();
            let mut mirror = UnifiedRandom::new(155);
            if gate == 16 {
                flame_waders(&s, &mut rng, &mut pool, &c, &w);
            } else {
                wof_goat_mount_flames(&s, &mut rng, &mut pool, &c, &w);
            }
            let mut expect = 0usize;
            let mut gate2_pass = 0usize;
            let mut gate2_fail = 0usize;
            for i in -1..=1 {
                let _proj = mirror.next_max(3);
                let _scale = mirror.next_float() * 0.9 + 0.1;
                let vector = s.position + Vec2::new(i as f32 * 5.3333335, 0.0);
                if mirror.next_max(gate) == 0 {
                    let idx = mpool.new_dust_direct(&mut mirror, &c, &w, vector, 4, 4, 6, 0.0, 0.0, 100, Color::default(), 1.0);
                    let gate2 = mirror.next_max(2) == 0;
                    let md_position = mpool.slot(idx).position;
                    let md_scale = mpool.slot(idx).scale;
                    let md_velocity = mpool.slot(idx).velocity;
                    let d = pool.slot(expect);
                    assert_eq!(d.dust_type, 6);
                    assert_eq!(d.alpha, 100);
                    assert_eq!(d.no_gravity, gate2, "gate {gate} iter {i} Next(2) split");
                    assert!(d.no_light);
                    // The emitter nudges position.Y -= 4 after the spawn.
                    assert_eq!(d.position, md_position - Vec2::new(0.0, 4.0));
                    if gate2 {
                        assert_eq!(d.fade_in, 1.15, "gate {gate} iter {i} fadeIn");
                        assert_eq!(d.scale, md_scale, "gate {gate} iter {i} scale untouched");
                        gate2_pass += 1;
                    } else {
                        assert_eq!(d.fade_in, 0.0, "gate {gate} iter {i} fadeIn untouched");
                        assert_eq!(d.scale, 0.6, "gate {gate} iter {i} scale overwritten");
                        gate2_fail += 1;
                    }
                    let mut expect_velocity = md_velocity * 0.6;
                    expect_velocity.y -= 1.2;
                    assert_eq!(d.velocity, expect_velocity, "gate {gate} iter {i} velocity post-write");
                    expect += 1;
                }
            }
            assert!(expect >= 1, "seed 155 must trip the Next({gate}) gate");
            assert!(gate2_pass > 0 && gate2_fail > 0, "both Next(2) arms fire for gate {gate}");
            assert_eq!(active(&pool).len(), expect);
            assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000));
        }
    }

    /// c12829 — the three router sets partition the 82-value
    /// `ParticleOrchestraType` (`ParticleOrchestraType.cs:5-86`): e4's
    /// match arms (51 bytes after A05-0002 ported the 24 `UNPORTED`
    /// bodies), d54's 31 kind bytes, and `UNPORTED` (now empty).
    /// Disjoint, and every enum value sits in exactly one set.
    #[test]
    fn router_kind_sets_partition_the_enum() {
        use crate::orch_dispatch::d54_kind;
        let e4 = [
            orchestra_kind::KEYBRAND, orchestra_kind::FLAME_WADERS,
            orchestra_kind::WOF_GOAT_MOUNT_FLAMES, orchestra_kind::RAINBOW_ROD_HIT,
            orchestra_kind::STARDUST_PUNCH, orchestra_kind::PRINCESS_WEAPON,
            orchestra_kind::PALADINS_HAMMER, orchestra_kind::NIGHTS_EDGE,
            orchestra_kind::TRUE_NIGHTS_EDGE, orchestra_kind::EXCALIBUR,
            orchestra_kind::TRUE_EXCALIBUR, orchestra_kind::TERRA_BLADE,
            orchestra_kind::SHIMMER_ARROW, orchestra_kind::SHIMMER_BLOCK,
            orchestra_kind::BLUE_LIGHTNING_SMALL, orchestra_kind::CLASSY_CANE,
            orchestra_kind::BLUE_LIGHTNING_SMALL_LONG, orchestra_kind::FORMAT_C,
            orchestra_kind::RED_LIGHTNING_SMALL, orchestra_kind::SPORE_CLOUD,
            orchestra_kind::HARPY_CHARM, orchestra_kind::PHOENIX_QUIVER,
            orchestra_kind::SERAPH_NECKLACE, orchestra_kind::SLAP_HAND,
            orchestra_kind::FLY_MEAL, orchestra_kind::WAFFLE_IRON,
            orchestra_kind::STELLAR_TUNE,
            orchestra_kind::BLACK_LIGHTNING_HIT, orchestra_kind::BLACK_LIGHTNING_SMALL,
            orchestra_kind::SILVER_BULLET_SPARKLE,
            orchestra_kind::CHLOROPHYTE_LEAF_CRYSTAL_PASSIVE,
            orchestra_kind::CHLOROPHYTE_LEAF_CRYSTAL_SHOT, orchestra_kind::BEST_REFORGE,
            orchestra_kind::PET_EXCHANGE, orchestra_kind::VAMPIRE_ON_FIRE,
            orchestra_kind::GAS_TRAP, orchestra_kind::ITEM_TRANSFER,
            orchestra_kind::SHIMMER_TOWN_NPC_SEND,
            orchestra_kind::DEAD_CELLS_MUSHROOM_BOI_EXPLOSION,
            orchestra_kind::DEAD_CELLS_BEHEADED_EFFECT,
            orchestra_kind::DEAD_CELLS_MUSHROOM_BOI_TARGET_FOUND,
            orchestra_kind::MOON_LORD_WHIP_EYE, orchestra_kind::PLAYER_VOICE_OVERRIDE_SOUND,
            orchestra_kind::FAKE_FISH, orchestra_kind::LAKE_SPARKLE,
            orchestra_kind::FAKE_FISH_JUMP, orchestra_kind::STORMLIGHTNING_WINDUP,
            orchestra_kind::HEROICIS_SET_SPAWN_SOUND, orchestra_kind::IN_SCREEN_DUNGEON_SPAWN,
            orchestra_kind::CATTIVA_HIT, orchestra_kind::ARC_SURGE,
        ];
        let d54 = [
            d54_kind::TOWN_SLIME_TRANSFORM, d54_kind::LOADOUT_CHANGE, d54_kind::DIGESTION,
            d54_kind::POO_FLY, d54_kind::SHIMMER_TOWN_NPC,
            d54_kind::DEAD_CELLS_DOWN_DASH_EXPLOSION, d54_kind::DEAD_CELLS_BARNACLE_SHOT_FIRING,
            d54_kind::SHADOW_ORB_EXPLOSION, d54_kind::UFO_LASER, d54_kind::DEAD_CELLS_FLINT,
            d54_kind::DEAD_CELLS_BARREL_EXPLOSION, d54_kind::MOON_LORD_WHIP_HIT,
            d54_kind::RAINBOW_BOULDER1, d54_kind::RAINBOW_BOULDER2, d54_kind::RAINBOW_BOULDER3,
            d54_kind::RAINBOW_BOULDER4, d54_kind::NATURE_FLY, d54_kind::MAGNET_SPHERE_BOLT,
            d54_kind::HEAT_RAY, d54_kind::SHADOWBEAM_HOSTILE, d54_kind::SHADOWBEAM_FRIENDLY,
            d54_kind::RAINBOW_BOULDER_PET_BOUNCE, d54_kind::STORM_LIGHTNING,
            d54_kind::PALADINS_SHIELD_HIT, d54_kind::PALADINS_HAMMER_SHOCKWAVE,
            d54_kind::SNAPPING_STONE, d54_kind::SNAPPING_STONE_MELEE, d54_kind::SNAPPING_STONE_SUMMON,
            d54_kind::SNAPPING_STONE_RECHARGE, d54_kind::PYROCLASTIC_STONE_RECHARGE,
            d54_kind::ARMLET_OF_RUIN_RECHARGE,
        ];
        let sets: [&[u8]; 3] = [&e4[..], &d54[..], orchestra_kind::UNPORTED];
        for kind in 0u8..82 {
            let hits = sets.iter().filter(|set| set.contains(&kind)).count();
            assert_eq!(hits, 1, "kind {kind} must be in exactly one router set");
        }
        for set in sets {
            for (i, a) in set.iter().enumerate() {
                assert!(!set[i + 1..].contains(a), "duplicate kind {a}");
            }
        }
        assert_eq!(e4.len() + d54.len() + orchestra_kind::UNPORTED.len(), 82);
    }

    /// A05-0002 — the 24 former `UNPORTED` `Spawn_*` bodies now consume the
    /// C# `Main.rand` draws in statement order: run `spawn_orchestra` on a
    /// seed and check the post-call stream position against a mirror replay
    /// of the C# draw sequence (`ParticleOrchestrator.cs:3278-3300` et al.).
    #[test]
    fn a05_0002_unported_bodies_replay_csharp_main_rand_draws() {
        let w = world();
        let c = ctx();
        let players: &[Option<&crate::player::Player>] = &[];
        let s = settings();
        let run = |kind: u8, s: &OrchestraSettings, seed: i32| -> UnifiedRandom {
            let mut rng = UnifiedRandom::new(seed);
            let mut dust = DustPool::new();
            let mut gore = tr_core::gore::GorePool::new();
            spawn_orchestra(
                kind, s, &mut rng, [0, 0, 0], &mut dust, &mut gore, &c, &w, players, false, 0.0, None,
            );
            rng
        };
        let same = |kind: u8, s: &OrchestraSettings, replay: fn(&mut UnifiedRandom)| {
            for seed in [7, 12345] {
                let mut rng = run(kind, s, seed);
                let mut m = UnifiedRandom::new(seed);
                replay(&mut m);
                assert_eq!(
                    rng.next_range(0, 1_000_000),
                    m.next_range(0, 1_000_000),
                    "kind {kind} seed {seed} stream position"
                );
            }
        };
        const TWO_PI: f32 = std::f32::consts::PI * 2.0;

        // 11 SilverBulletSparkle (`:3280-3285`): exactly five NextFloat draws.
        same(orchestra_kind::SILVER_BULLET_SPARKLE, &s, |m: &mut UnifiedRandom| {
            for _ in 0..5 {
                m.next_float();
            }
        });
        // 6 BlackLightningSmall (`:3515-3551`).
        same(orchestra_kind::BLACK_LIGHTNING_SMALL, &s, |m: &mut UnifiedRandom| {
            let num = m.next_float() * TWO_PI;
            let num2 = m.next_range(1, 3) as f32;
            let mut num5 = 0.0f32;
            while num5 < 1.0 {
                let _f = TWO_PI * num5 + num + m.next_float_direction() * 0.25;
                m.next_float();
                m.next_float();
                m.next_float();
                m.next_float();
                m.next_float();
                let pick = m.next_max(4);
                if pick == 1 || pick == 2 {
                    m.next_float();
                }
                num5 += 1.0 / num2;
            }
        });
        // 4 BlackLightningHit (`:3556-3592`): fixed 7 iterations.
        same(orchestra_kind::BLACK_LIGHTNING_HIT, &s, |m: &mut UnifiedRandom| {
            let _num = m.next_float() * TWO_PI;
            let mut num5 = 0.0f32;
            while num5 < 1.0 {
                m.next_float_direction();
                for _ in 0..5 {
                    m.next_float();
                }
                let pick = m.next_max(4);
                if pick == 1 || pick == 2 {
                    m.next_float();
                }
                num5 += 1.0 / 7.0;
            }
        });
        // 16 (`:3107`) and 45 (`:1904`, `:1915`).
        same(orchestra_kind::CHLOROPHYTE_LEAF_CRYSTAL_PASSIVE, &s, |m: &mut UnifiedRandom| {
            m.next_float();
        });
        same(orchestra_kind::MOON_LORD_WHIP_EYE, &s, |m: &mut UnifiedRandom| {
            m.next_float();
            m.next_float();
        });
        // 18 BestReforge (`:3090`): 8 × NextVector2Circular(3,4).
        same(orchestra_kind::BEST_REFORGE, &s, |m: &mut UnifiedRandom| {
            for _ in 0..8 {
                m.next_float();
                m.next_float();
            }
        });
        // 52 LakeSparkle (`:1339-1351`): six NextFloat draws.
        same(orchestra_kind::LAKE_SPARKLE, &s, |m: &mut UnifiedRandom| {
            for _ in 0..6 {
                m.next_float();
            }
        });
        // 33 ShimmerTownNPCSend (`:2227-2260`): 20 × (Next(20,40) + 7 floats).
        same(orchestra_kind::SHIMMER_TOWN_NPC_SEND, &s, |m: &mut UnifiedRandom| {
            for _ in 0..20 {
                m.next_range(20, 40);
                for _ in 0..7 {
                    m.next_float();
                }
            }
        });
        // 23 GasTrap (`:2936-2967`): NextFloat + RotatedByRandom pair + Next + NextFloat.
        // Audio lane None: the `:2926` Item16 play (and its pitch roll) is skipped.
        same(orchestra_kind::GAS_TRAP, &s, |m: &mut UnifiedRandom| {
            for _ in 0..12 {
                m.next_float();
                m.next_double();
                m.next_double();
                m.next_max(20);
                m.next_float();
            }
            for _ in 0..10 {
                m.next_float();
                m.next_double();
                m.next_double();
                m.next_max(30);
                m.next_float();
            }
        });
        // 67 CattivaHit (`:3767-3793`).
        same(orchestra_kind::CATTIVA_HIT, &s, |m: &mut UnifiedRandom| {
            let _num = m.next_float() * TWO_PI;
            let mut num3 = 0.0f32;
            while num3 < 1.0 {
                m.next_float_direction();
                m.next_float();
                m.next_float();
                m.next_float();
                if m.next_max(2) == 0 {
                    m.next_float();
                }
                m.next_float();
                num3 += 1.0 / 6.0;
            }
        });
        // 71 ArcSurge (`:1245-1320`): empty players slice -> anchor falls back to
        // settings.position (zero-length bolt, no EmitSpawnDust rolls) and audio
        // None skips both item plays: the unconditional pitch argument + loops.
        // The full hand-anchored bolt/dust/sound shape is pinned in a5_c0046 below.
        same(orchestra_kind::ARC_SURGE, &s, |m: &mut UnifiedRandom| {
            m.next_float_direction();
            m.next_range(4, 9);
            m.next_float();
            m.next_float();
            m.next_max(6);
            m.next_range(4, 9);
            m.next_float();
            m.next_float();
        });
        // 62 StormlightningWindup (`:977-1024`).
        same(orchestra_kind::STORMLIGHTNING_WINDUP, &s, |m: &mut UnifiedRandom| {
            let _num = m.next_float() * TWO_PI;
            let num2 = m.next_range(1, 3) as f32;
            let mut num5 = 0.0f32;
            while num5 < 1.0 {
                m.next_range(7, 11);
                m.next_float_direction();
                m.next_float();
                m.next_float();
                m.next_float();
                m.next_max(3);
                num5 += 1.0 / num2;
            }
        });
        // 34 DeadCellsMushroomBoiExplosion (`:2431-2516`).
        same(orchestra_kind::DEAD_CELLS_MUSHROOM_BOI_EXPLOSION, &s, |m: &mut UnifiedRandom| {
            if m.next_max(2) == 0 {
                m.next_max(3);
            }
            m.next_float();
            m.next_float_direction();
            let mut num3 = 0.0f32;
            while num3 < 1.0 {
                for _ in 0..3 {
                    m.next_float();
                }
                num3 += 1.0 / 6.0;
            }
        });
        // 24 ItemTransfer (`:2692-2701`): valid key → Next(60,80) + 2 NextDouble; 0 → nothing.
        let mut s_item = s;
        s_item.info = 5;
        same(orchestra_kind::ITEM_TRANSFER, &s_item, |m: &mut UnifiedRandom| {
            m.next_range(60, 80);
            m.next_double();
            m.next_double();
        });
        let mut s_air = s;
        s_air.info = 0;
        same(orchestra_kind::ITEM_TRANSFER, &s_air, |_m: &mut UnifiedRandom| {});
        // 51 / 54 FakeFish / FakeFishJump (`:1360`, `FakeFishParticle.cs:402-443`).
        same(orchestra_kind::FAKE_FISH, &s, |m: &mut UnifiedRandom| {
            m.next_range(240, 421);
            m.next_float();
            let interested = m.next_max(3) != 0;
            m.next_float();
            m.next_float();
            if interested {
                m.next_float();
            }
            m.next_range(30, 121);
        });
        same(orchestra_kind::FAKE_FISH_JUMP, &s, |m: &mut UnifiedRandom| {
            m.next_range(240, 421);
            m.next_float();
            let interested = m.next_max(3) != 0;
            m.next_float();
            m.next_float();
            if interested {
                m.next_float();
            }
            m.next_range(30, 121);
            m.next_range(0, 11);
        });
        // Inanimate crate (2334): no bobber float, no TryJumping draw.
        let mut s_crate = s;
        s_crate.info = 2334;
        same(orchestra_kind::FAKE_FISH_JUMP, &s_crate, |m: &mut UnifiedRandom| {
            m.next_range(240, 421);
            m.next_float();
            m.next_max(3);
            m.next_float();
            m.next_float();
            m.next_range(30, 121);
        });
        // 19 PetExchange (`:2709-2711`): argument draws + NewGore kicks + velocity draws.
        same(orchestra_kind::PET_EXCHANGE, &s, |m: &mut UnifiedRandom| {
            for _ in 0..13 {
                m.next_float();
                m.next_float();
                m.next_range(61, 64);
                m.next_float();
                m.next_range(10, 31);
                m.next_range(-20, 21);
                m.next();
                m.next_float();
            }
        });
        // 66 InScreenDungeonSpawn (`:888-894`): 2..4 gore bodies.
        same(orchestra_kind::IN_SCREEN_DUNGEON_SPAWN, &s, |m: &mut UnifiedRandom| {
            let num = m.next_range(2, 5);
            for _ in 0..num {
                m.next_float();
                m.next_float();
                m.next_float();
                m.next_float();
                m.next_range(61, 64);
                m.next_range(10, 31);
                m.next_range(-20, 21);
            }
        });
        // Draw-free bodies: 17, 22, 43, 64 (particle/sound only); 46 with no player slot.
        for kind in [
            orchestra_kind::CHLOROPHYTE_LEAF_CRYSTAL_SHOT,
            orchestra_kind::VAMPIRE_ON_FIRE,
            orchestra_kind::DEAD_CELLS_MUSHROOM_BOI_TARGET_FOUND,
            orchestra_kind::HEROICIS_SET_SPAWN_SOUND,
            orchestra_kind::PLAYER_VOICE_OVERRIDE_SOUND,
            orchestra_kind::DEAD_CELLS_BEHEADED_EFFECT,
        ] {
            same(kind, &s, |_m: &mut UnifiedRandom| {});
        }
    }

    /// A05-0115 — `Spawn_LightningSmall`'s `Lighting.AddLight`
    /// (`ParticleOrchestrator.cs:3635`) is queued once per call at the
    /// position's truncated tile coords with `(0.4, 0.8, 1) * 0.7` before the
    /// dust gate (so it fires even when no dust spawns); the long variant
    /// queues one per 25-px step.
    #[test]
    fn a05_0115_lightning_small_queues_the_addlight_at_tile_coords() {
        let c = ctx();
        let w = world();
        let s = OrchestraSettings {
            position: Vec2::new(100.0, 200.0),
            // length 50 >= 40: two Spawn_LightningSmall steps (num4 = 0, 25).
            movement: Vec2::new(30.0, 40.0),
            info: 0,
            invoker: 0,
        };
        let light = (6, 12, [0.4f32 * 0.7, 0.8f32 * 0.7, 1.0f32 * 0.7]);
        let mut rng = UnifiedRandom::new(7);
        let mut dust = DustPool::new();
        lightning_small(&s, &mut rng, &mut dust, &c, &w);
        assert_eq!(dust.pending_lights, vec![light]);
        let mut rng = UnifiedRandom::new(7);
        let mut dust = DustPool::new();
        blue_lightning_small_long(&s, &mut rng, &mut dust, &c, &w);
        // The second step lands at position + unit(30,40) * 25 = (115, 220)
        // -> tiles (7, 13).
        assert_eq!(
            dust.pending_lights,
            vec![light, (7, 13, [0.4f32 * 0.7, 0.8f32 * 0.7, 1.0f32 * 0.7])]
        );
    }

    /// A05-0116 — the XNA `Vector2.Length`/`Distance`/`SafeNormalize`
    /// sequence (f32 sum of squares, double `Math.Sqrt` cast to f32;
    /// `1f /` + multiply) at the four positional sites instead of glam's f32
    /// sqrt helpers.
    #[test]
    fn a05_0116_orchestrator_lengths_use_the_xna_double_sqrt() {
        let here = include_str!("orchestrator_dust.rs");
        let boulder = include_str!("orch_dust_boulder.rs");
        let town = include_str!("orch_dust_town.rs");
        assert!(here.contains(concat!("let vector = safe_normalize(s.movement, ", "Vec2::ZERO);")));
        assert!(here.contains(concat!(
            "let num = ((s.movement.x * s.movement.x + ",
            "s.movement.y * s.movement.y) as f64).sqrt() as f32;"
        )));
        assert!(boulder.contains(concat!(
            "((dx * dx + dy * dy) as f64)",
            ".sqrt() as f32 > num4 as f32"
        )));
        assert!(boulder.contains(concat!(
            "let num = ((delta.x * delta.x + ",
            "delta.y * delta.y) as f64).sqrt() as f32;"
        )));
        assert!(boulder.contains(concat!(
            "let mut num2 = ((arg.x * arg.x + ",
            "arg.y * arg.y) as f64).sqrt() as f32;"
        )));
        assert!(town.contains(concat!(
            "((dx * dx + dy * dy) as f64)",
            ".sqrt() as f32 > num2 as f32"
        )));
        assert!(!here.contains(concat!("s.movement.normalize_or", "_zero()")));
        assert!(!here.contains(concat!("let num = s.movement.", "length();")));
    }

    /// C0045 — `Spawn_GasTrap` (`ParticleOrchestrator.cs:2924-2968`): the
    /// `:2926` `SoundEngine.PlaySound(SoundID.Item16, PositionInWorld)`
    /// `(2,16)` runs BEFORE the 12+10 particle draws; its case-2 default pitch
    /// roll `Main.rand.Next(-6, 7)` (`LegacySoundPlayer.cs:632`) fires after
    /// the attenuation gate, so an audible lane consumes exactly one extra
    /// draw ahead of the particle stream and a muted lane consumes none.
    #[test]
    fn a5_c0045_gas_trap_item16_pitch_precedes_particle_draws() {
        let mut s = settings();
        s.position = Vec2::new(8.0, 8.0); // audible at the default listener (0,0)
        let base = UnifiedRandom::new(23);
        // Audio lane None: the 110 particle draws only.
        let mut bare = base.clone();
        gas_trap(&s, &mut bare, None);
        // Audible: Item16 pitch roll first, then the untouched particle draws.
        let mut probe = base.clone();
        probe.next_range(-6, 7);
        gas_trap(&s, &mut probe, None);
        let mut with_audio = base.clone();
        let mut audio = crate::audio::Audio::new(None);
        gas_trap(&s, &mut with_audio, Some(&mut audio));
        assert_eq!(
            with_audio.peek(),
            probe.peek(),
            "Item16 pitch draw precedes the particle draws"
        );
        assert_eq!(with_audio.draws(), probe.draws());
        assert_eq!(with_audio.draws(), bare.draws() + 1, "exactly one Next(-6, 7)");
        assert_eq!(audio.played_count(), 1, "Item_16 play counted");
        // Muted: the attenuation gate refuses before the pitch roll (no draw).
        let mut muted = crate::audio::Audio::new(None);
        let mut l = muted.listener();
        l.sound_volume = 0.0;
        muted.set_listener(l);
        let mut r_muted = base.clone();
        gas_trap(&s, &mut r_muted, Some(&mut muted));
        assert_eq!(r_muted.peek(), bare.peek(), "muted gate: no draw");
        assert_eq!(r_muted.draws(), bare.draws());
        assert_eq!(muted.played_count(), 0);
        // Router path threads the audio lane the same way (C0045's reachable arm).
        let w = world();
        let c = ctx();
        let players: &[Option<&crate::player::Player>] = &[];
        let mut dust = DustPool::new();
        let mut gore = tr_core::gore::GorePool::new();
        let mut rng_router = base.clone();
        let mut audio2 = crate::audio::Audio::new(None);
        spawn_orchestra(
            orchestra_kind::GAS_TRAP,
            &s,
            &mut rng_router,
            [0, 0, 0],
            &mut dust,
            &mut gore,
            &c,
            &w,
            players,
            false,
            0.0,
            Some(&mut audio2),
        );
        let mut rng_router_probe = base.clone();
        rng_router_probe.next_range(-6, 7);
        let mut dust2 = DustPool::new();
        let mut gore2 = tr_core::gore::GorePool::new();
        spawn_orchestra(
            orchestra_kind::GAS_TRAP,
            &s,
            &mut rng_router_probe,
            [0, 0, 0],
            &mut dust2,
            &mut gore2,
            &c,
            &w,
            players,
            false,
            0.0,
            None,
        );
        assert_eq!(rng_router.peek(), rng_router_probe.peek(), "router GAS_TRAP audio/rng");
        assert_eq!(rng_router.draws(), rng_router_probe.draws());
        assert_eq!(audio2.played_count(), 1, "router GAS_TRAP plays Item_16");
    }

    /// C0046 — `Spawn_ArcLightning` (`ParticleOrchestrator.cs:1245-1321`):
    /// C# statement order is Prepare (`arc_surge_weapon` hand-anchored bolt +
    /// `EmitSpawnDust` on Main.rand: type 278, SteadyLight, anchor clone, then
    /// AddLight at EndPosition), Item15 `(2,15)` pitch roll, the unconditional
    /// ArcSurge pitch argument, ArcSurge `(2,203)` pitch roll, then both
    /// 7-draw sparkle loops. Audible / muted / audio-None lanes are replayed
    /// against `arc_surge_emit` + `arc_surge_loops`.
    #[test]
    fn a5_c0046_arc_surge_prepare_dust_sounds_and_loops() {
        let w = world();
        let c = ctx();
        let mut p = crate::player::Player::spawn(&w);
        p.x = 590.0;
        p.y = 870.0;
        p.full_rotation = 0.0;
        p.sleeping = false;
        p.sitting = false;
        p.facing = 1;
        p.grav_dir = 1.0;
        p.body_frame = 0;
        let anchor = p.hand_position();
        let players = [Some(&p)];
        let s = OrchestraSettings {
            position: Vec2::new(900.0, 900.0),
            movement: Vec2::new(7.0, 0.0), // seed 7
            info: 0,
            invoker: 0,
        };
        // Pick a seed whose ~300 px bolt produces at least one EmitSpawnDust hit.
        let mut chosen = None;
        for seed in 1..=32 {
            let mut r = UnifiedRandom::new(seed);
            let mut d = DustPool::new();
            arc_surge_emit(&s, &mut r, &mut d, &c, &w, anchor);
            if !active(&d).is_empty() {
                chosen = Some(seed);
                break;
            }
        }
        let seed = chosen.expect("a bolt seed with EmitSpawnDust hits");
        let base = UnifiedRandom::new(seed);
        // Audible lane: Prepare dust, Item15 roll, pitch, ArcSurge roll, loops.
        let mut rng_audio = base.clone();
        let mut audio = crate::audio::Audio::new(None);
        let mut dust_audio = DustPool::new();
        arc_surge(&s, &mut rng_audio, &mut dust_audio, &c, &w, &players, Some(&mut audio));
        assert_eq!(
            audio.played_count(),
            2,
            "Item_15 + Item_203 plays (`played_cues` only witnesses play_at)"
        );
        let slots = active(&dust_audio);
        assert!(!slots.is_empty());
        assert_eq!(slots.len() % 2, 0, "each hit spawns a primary + CloneDust pair");
        let white120 = crate::ui::color::mul([255, 255, 255, 255], 1.2);
        let white120 = Color::new(white120[0], white120[1], white120[2], white120[3]);
        for pair in slots.chunks(2) {
            let a = dust_audio.slot(pair[0]);
            let b = dust_audio.slot(pair[1]);
            assert_eq!(a.dust_type, 278);
            assert_eq!(b.dust_type, 278);
            assert_eq!(a.color, white120, "color *= 1.2f truncating/clamped");
            assert_eq!(b.color, Color::new(255, 255, 255, 0));
            assert_eq!(a.fade_in, 0.0);
            assert!(a.no_gravity && a.no_light && a.no_light_emittance);
            assert!(a.scale >= 0.7 && a.scale <= 1.2, "scale = 0.7 + lcg*0.5");
            assert_eq!(b.velocity, a.velocity, "flag clone keeps dust.velocity");
            assert!(
                (b.scale - a.scale * 0.66).abs() < 1e-4,
                "flag clone scale = dust.scale * 0.66"
            );
        }
        // AddLight at EndPosition with white/255 per channel.
        assert_eq!(dust_audio.pending_lights.len(), 1);
        let (lx, ly, rgb) = dust_audio.pending_lights[0];
        assert!((lx - 56).abs() <= 1 && (ly - 56).abs() <= 1, "tile of EndPosition");
        assert_eq!(rgb, [1.0f32, 1.0, 1.0]);
        // Probe replay: emit + Item15 roll + pitch + ArcSurge roll + loops.
        let mut rng_probe = base.clone();
        let mut dust_probe = DustPool::new();
        arc_surge_emit(&s, &mut rng_probe, &mut dust_probe, &c, &w, anchor);
        rng_probe.next_range(-6, 7);
        let _pitch = rng_probe.next_float_direction();
        rng_probe.next_range(-6, 7);
        arc_surge_loops(&mut rng_probe);
        assert_eq!(
            rng_audio.peek(),
            rng_probe.peek(),
            "C# order: Prepare, Item15, pitch arg, ArcSurge, loops"
        );
        assert_eq!(rng_audio.draws(), rng_probe.draws());
        let probe_slots = active(&dust_probe);
        assert_eq!(slots, probe_slots);
        for (&i, &j) in slots.iter().zip(&probe_slots) {
            assert_eq!(
                dust_audio.slot(i),
                dust_probe.slot(j),
                "Prepare/EmitSpawnDust runs before the item-sound rolls"
            );
        }
        // Muted: both item plays refused (no rolls), pitch argument still drawn.
        let mut muted = crate::audio::Audio::new(None);
        let mut l = muted.listener();
        l.sound_volume = 0.0;
        muted.set_listener(l);
        let mut rng_muted = base.clone();
        let mut dust_muted = DustPool::new();
        arc_surge(&s, &mut rng_muted, &mut dust_muted, &c, &w, &players, Some(&mut muted));
        assert_eq!(muted.played_count(), 0);
        let mut rng_mute_probe = base.clone();
        let mut dust_mute_probe = DustPool::new();
        arc_surge_emit(&s, &mut rng_mute_probe, &mut dust_mute_probe, &c, &w, anchor);
        let _pitch = rng_mute_probe.next_float_direction();
        arc_surge_loops(&mut rng_mute_probe);
        assert_eq!(rng_muted.peek(), rng_mute_probe.peek(), "muted: pitch argument only");
        assert_eq!(rng_muted.draws(), rng_mute_probe.draws());
        assert_eq!(active(&dust_muted), active(&dust_mute_probe));
        // Audio lane None: identical stream/dust to the muted probe.
        let mut rng_none = base.clone();
        let mut dust_none = DustPool::new();
        arc_surge(&s, &mut rng_none, &mut dust_none, &c, &w, &players, None);
        assert_eq!(rng_none.peek(), rng_mute_probe.peek());
        assert_eq!(rng_none.draws(), rng_mute_probe.draws());
        assert_eq!(active(&dust_none), active(&dust_mute_probe));
    }

    /// C0840 / `ParticleOrchestrator.cs:895` — Spawn_InScreenDungeonSpawn plays
    /// `ContentSamples.NpcsByNetId[info].HitSound` at the truncated position
    /// AFTER the gore loop: an audible lane draws one case-3 `Next(-10, 11)`
    /// pitch roll on the caller stream; muted / audio-None / unknown info draw
    /// none. The router threads the audio lane to the arm.
    #[test]
    fn a5_c0840_in_screen_dungeon_spawn_plays_npc_hit_sound() {
        let w = world();
        let c = ctx();
        let mut s = settings();
        s.position = Vec2::new(8.0, 8.0); // audible at the default listener (0, 0)
        s.info = 3; // Zombie: NPC_Hit_1 (case 3)
        assert_eq!(
            crate::npc::kind_from_net_id(3).and_then(|(k, _)| k.hit_sound()),
            Some("NPC_Hit_1"),
            "fixture precondition: net id 3 hits with NPC_Hit_1"
        );
        let base = UnifiedRandom::new(41);
        // Audio lane None: the gore stream only.
        let mut bare_rng = base.clone();
        let mut bare_gore = tr_core::gore::GorePool::new();
        in_screen_dungeon_spawn(&s, &mut bare_rng, &mut bare_gore, &c, &w, None);
        // Audible: the hit cue's pitch roll follows the gore loop.
        let mut probe = bare_rng.clone();
        probe.next_range(-10, 11);
        let mut with_audio_rng = base.clone();
        let mut with_audio_gore = tr_core::gore::GorePool::new();
        let mut audio = crate::audio::Audio::new(None);
        in_screen_dungeon_spawn(
            &s,
            &mut with_audio_rng,
            &mut with_audio_gore,
            &c,
            &w,
            Some(&mut audio),
        );
        assert_eq!(
            with_audio_rng.peek(),
            probe.peek(),
            "pitch draw follows the gore loop"
        );
        assert_eq!(with_audio_rng.draws(), probe.draws());
        assert_eq!(
            with_audio_rng.draws(),
            bare_rng.draws() + 1,
            "one Next(-10, 11)"
        );
        assert_eq!(audio.played_count(), 1, "NPC_Hit_1 emitted");
        assert_eq!(
            with_audio_gore.slots().iter().filter(|g| g.active).count(),
            bare_gore.slots().iter().filter(|g| g.active).count()
        );
        // Muted: the attenuation gate refuses before the pitch roll (no draw).
        let mut muted = crate::audio::Audio::new(None);
        let mut l = muted.listener();
        l.sound_volume = 0.0;
        muted.set_listener(l);
        let mut r_muted = base.clone();
        let mut g_muted = tr_core::gore::GorePool::new();
        in_screen_dungeon_spawn(&s, &mut r_muted, &mut g_muted, &c, &w, Some(&mut muted));
        assert_eq!(r_muted.peek(), bare_rng.peek(), "muted gate: no draw");
        assert_eq!(r_muted.draws(), bare_rng.draws());
        assert_eq!(muted.played_count(), 0);
        // Unknown info piece: no NPC row, no cue and no draw.
        let mut unknown = s;
        unknown.info = 99999;
        let mut r_unknown = base.clone();
        let mut g_unknown = tr_core::gore::GorePool::new();
        let mut audio3 = crate::audio::Audio::new(None);
        in_screen_dungeon_spawn(
            &unknown,
            &mut r_unknown,
            &mut g_unknown,
            &c,
            &w,
            Some(&mut audio3),
        );
        assert_eq!(r_unknown.peek(), bare_rng.peek());
        assert_eq!(audio3.played_count(), 0);
        // Router threads the audio lane to the arm (`spawn_orchestra`).
        let mut router_rng = base.clone();
        let mut dust = DustPool::new();
        let mut router_gore = tr_core::gore::GorePool::new();
        let mut audio4 = crate::audio::Audio::new(None);
        let players: &[Option<&crate::player::Player>] = &[];
        spawn_orchestra(
            orchestra_kind::IN_SCREEN_DUNGEON_SPAWN,
            &s,
            &mut router_rng,
            [0, 0, 0],
            &mut dust,
            &mut router_gore,
            &c,
            &w,
            players,
            false,
            0.0,
            Some(&mut audio4),
        );
        assert_eq!(router_rng.peek(), probe.peek(), "router matches the audible arm");
        assert_eq!(
            audio4.played_count(),
            1,
            "router IN_SCREEN_DUNGEON_SPAWN plays the NPC hit sound"
        );
    }
}
