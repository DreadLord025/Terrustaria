//! W4-d54 batch 6 — ParticleOrchestrator dust sites 11-20 (research/67):
//! `Spawn_PaladinsShieldHit` (`ParticleOrchestrator.cs:903-973`, sites
//! 932/964), `Spawn_StormLightning`'s tree arms (`:1027-1166`, sites
//! 1084/1091) and `SpawnLightningExplosionDust` (`:1164-1239`, sites
//! 1168/1181/1196/1209/1220/1231 — the six arms, two CloneDust siblings
//! riding :1214/:1225).
//!
//! RNG contract: the caller's pass stream (S1-A-10), argument draws
//! before the pool internals. The particle-pool requests are the
//! documented renderer skip; their ARGUMENT draws are consumed in order.
//!
//! StormLightning (`:1027-1166`, c1218): the full arm is
//! [`storm_lightning`] — the `Prepare` bolt generation
//! (`StormLightningParticle.cs:62-77` over `lightning_generator.rs`), the
//! `EmitSpawnDust` draws (`:78-135`, including its `Main.rand` internals:
//! `NewDustPerfect`, `HackFrame(278)` and `CloneDust`), the `!weapon`
//! camera-punch `NextFloat` + `Main.NewLightning` thunder draws
//! (`:1041-1047`, `Main.cs:60342-60369`), the `:1055` PlaySound (A05-0024:
//! LightningStrikeHit `(2, 204)` in weapon mode / InstantThunder `(42, 308)`
//! in storm mode, before the tile sweep), then [`storm_lightning_dust`] at
//! the resolved `EndPosition` (`:1038`). The renderer-side particle
//! (`StormLightningParticles`/`StormLightningDrawer`) and the
//! `PunchCameraModifier` stay outside this dust lane; the `:1056`
//! `Lighting.AddLight` at the resolved EndPosition queues on
//! `DustPool::pending_lights` like Spawn_LightningSmall (A05-0115, C0839).
//! `orch_dispatch.rs`'s `STORM_LIGHTNING` arm calls the full
//! [`storm_lightning`] with `settings.position`, the
//! `settings.movement.x as i32 as u32` seed, the weather fields and `audio`.
//!
//! WRITTEN NOT RUN (code-only mode).

use crate::lightning_generator::{Lcg32Random, LightningGenerator};
use crate::orch_dust::{next_vector2_circular, tile_coords, InvokedPlayer};
use glam::Vec2;
use tr_core::gore::{GorePool, GORE_SENTINEL};
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

/// `Utils.RotatedByRandom` (`Utils.cs:1777-1780`): TWO NextDouble draws,
/// `NextDouble·max − NextDouble·max`, then the float-cos/sin spin
/// (`Utils.RotatedBy`, `:1744-1775`, centre zero).
fn rotated_by_random(v: Vec2, max_radians: f64, rng: &mut UnifiedRandom) -> Vec2 {
    let angle = rng.next_double() * max_radians - rng.next_double() * max_radians;
    let c = angle.cos() as f32;
    let s = angle.sin() as f32;
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// XNA `Color.Lerp` (`MonoGame Color.cs`): per-channel float lerp, then
/// the ctor's truncating cast (the dust_table helper's shape).
fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as i32 as u8;
    Color::new(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b), ch(a.a, b.a))
}

/// `Spawn_PaladinsShieldHit` (`:903-973`, sites 932/964). The C# reads
/// TWO player indices out of the position's truncated components
/// (`num = (int)X`, `num2 = (int)Y`) and gates each arm on
/// `Main.player.IndexInRange`. The port is single-player: the caller
/// passes the resolved players (`None` = out of range). Each arm: a
/// FadingParticle request (RNG-free, dropped) then four type-57
/// `NewDustDirect` over the player box with `velocity *= 3`, noGravity,
/// scale 1, fadeIn 1.5, noLight. The item-938 asset gate is assumed
/// loaded (the port's assets are always present).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paladins_shield_hit(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    player_a: Option<&InvokedPlayer>,
    player_b: Option<&InvokedPlayer>,
) {
    if let Some(player) = player_a {
        for _ in 0..4 {
            let idx = dust.new_dust_direct(
                rng, ctx, world, player.position, player.width, player.height, 57, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.velocity *= 3.0;
            d.no_gravity = true;
            d.scale = 1.0;
            d.fade_in = 1.5;
            d.no_light = true;
        }
    }
    if let Some(player2) = player_b {
        for _ in 0..4 {
            let idx = dust.new_dust_direct(
                rng, ctx, world, player2.position, player2.width, player2.height, 57, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = dust.slot_mut(idx);
            d.velocity *= 3.0;
            d.no_gravity = true;
            d.scale = 1.0;
            d.fade_in = 1.5;
            d.no_light = true;
        }
    }
}

/// `Gore.NewGoreDirect` (`Gore.cs:1355-1358`, `NewGore` `:1360-1402`) for the
/// `Spawn_StormLightning` gore arm (`ParticleOrchestrator.cs:1104-1107`).
/// Mirrors `orch_dust_town::gore_direct`: `NewGore` returns 600 BEFORE the
/// slot scan and the two velocity kicks while `Main.gamePaused` or
/// `WorldGen.isGeneratingOrLoadingWorld` (`:1366-1373`); otherwise the shared
/// `Main.gore` pool scans the 600 slots (returning 600 with NO kicks when full,
/// `:1382-1394`) and rolls `Next(10, 31)` then `Next(-20, 21)`
/// (`:1401-1402`). `gore` is `None` when the lane carries no pool: the kicks
/// are still rolled under the same ctx guard so the stream stays aligned.
/// Returns the slot the caller's `velocity *= flag ? 1 : 0.5` post-write
/// lands on (`Some(GORE_SENTINEL)` = `Main.gore[600]`), or `None` with no pool.
#[allow(clippy::too_many_arguments)]
fn gore_direct(
    rng: &mut UnifiedRandom,
    gore: Option<&mut GorePool>,
    ctx: &SpawnCtx,
    world: &World,
    position: Vec2,
    gore_type: i32,
    scale: f32,
) -> Option<usize> {
    let Some(pool) = gore else {
        if !(ctx.game_paused || ctx.generating) {
            rng.next_range(10, 31);
            rng.next_range(-20, 21);
        }
        return None;
    };
    if ctx.game_paused || ctx.generating {
        return Some(GORE_SENTINEL);
    }
    Some(pool.new_gore_direct(rng, world, position, Vec2::ZERO, gore_type, scale))
}

/// `Spawn_StormLightning`'s dust half (`:1052-1161`, sites 1084/1091).
/// `end_position` is the bolt's resolved end (the renderer seam, module
/// doc); `white` is the settings colour (`Color.White` unless
/// `UniqueInfoPiece != 0` packs it). The `:1055` `SoundEngine.PlaySound`
/// runs first (A05-0024). The 3×3 tile sweep mirrors the
/// PaladinsHammerShockwave shape with `num2 = 3`: the tr-core
/// `kill_tile_make_tile_dust` delegation + lift arms, then the tree-5 arms — six
/// type-6 Directs (`velocity *= 2`, `fadeIn += NextFloat`,
/// noLightEmittance) and three type-31 Directs (`velocity *= 3`,
/// noGravity, `fadeIn += 1 + NextFloat`). Then
/// `SpawnLightningExplosionDust`, the four gore siblings (`:1100-1103`,
/// g17's — `RandomVector2`'s two NextDouble + `Next(3)` per gore consumed
/// in order), and the 12/24-iteration RandomizedFrame loop (`:1132-1161`,
/// `Next(14,22)` + two circulars per iteration, visuals dropped).
#[allow(clippy::too_many_arguments)]
pub(crate) fn storm_lightning_dust(
    rng: &mut UnifiedRandom,
    disco: [u8; 3],
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    end_position: Vec2,
    white: Color,
    weapon: bool,
    mut audio: Option<&mut crate::audio::Audio>,
    mut gore: Option<&mut GorePool>,
) {
    // A05-0024 / `ParticleOrchestrator.cs:1049-1055` — `SoundEngine.PlaySound`
    // runs BEFORE the tile sweep (`:1057`). Weapon mode plays
    // `SoundID.LightningStrikeHit` `(2, 204)`: case-2 default pitch
    // `Main.rand.Next(-6, 7)` (`LegacySoundPlayer.cs:632`) after the
    // attenuation gate. Storm mode plays `SoundID.InstantThunder`
    // `(42, 308)`: a case-42 trackable, no gameplay draw. `volumeScale` is
    // `Lerp(0.4f, 1f, outsideWeatherEffectIntensity)`; this lane carries no
    // SceneState, so the clear-weather value 1.0 is passed (the scale never
    // affects the gate or the RNG draws).
    if let Some(audio) = audio.as_deref_mut() {
        let style = if weapon { (2, 204) } else { (42, 308) };
        let _ = audio.play_proj_sound(style, end_position.x, end_position.y, 0.0, 1.0, rng);
    }
    // C0839 / `ParticleOrchestrator.cs:1056` — Lighting.AddLight at the
    // resolved EndPosition (`settings.PositionInWorld` was set at `:1042`):
    // the Vector2 overload truncates `position / 16f` (`Lighting.cs:139-142`)
    // and queues on the pool (this emitter has no EntityLights sink); the
    // frame pass drains it, like Spawn_LightningSmall (A05-0115).
    dust.pending_lights.push((
        (end_position.x / 16.0) as i32,
        (end_position.y / 16.0) as i32,
        [
            white.r as f32 / 255.0,
            white.g as f32 / 255.0,
            white.b as f32 / 255.0,
        ],
    ));
    let num2 = 3;
    let (px, py) = tile_coords(end_position);
    for i in px - 1..=px + 1 {
        for j in py - 1..=py + 1 {
            let Some(t) = world.tile(i, j).filter(|t| t.active()) else {
                continue;
            };
            let num3 = crate::collision::tile_dust_amount(t.kind, true, t.frame_x);
            for _ in 0..num3 {
                let idx = tr_core::worldgen_dust_tile::kill_tile_make_tile_dust_shared(i, j, t, (disco[0], disco[1], disco[2]), rng, dust, ctx, world);
                let obj = dust.slot_mut(idx);
                obj.velocity.y -= 3.0 + num2 as f32 * 1.5;
                obj.velocity.y *= rng.next_float();
                obj.velocity.y *= 0.75;
                obj.scale += num2 as f32 * 0.03;
            }
            for _ in 0..num3 - 1 {
                let idx = tr_core::worldgen_dust_tile::kill_tile_make_tile_dust_shared(i, j, t, (disco[0], disco[1], disco[2]), rng, dust, ctx, world);
                let obj2 = dust.slot_mut(idx);
                obj2.velocity.y -= 1.0 + num2 as f32;
                obj2.velocity.y *= rng.next_float();
                obj2.velocity.y *= 0.75;
            }
            if t.kind == 5 {
                let pos = Vec2::new(i as f32 * 16.0, j as f32 * 16.0);
                for _ in 0..6 {
                    let idx = dust.new_dust_direct(rng, ctx, world, pos, 16, 16, 6, 0.0, 0.0, 0, Color::default(), 1.0);
                    let d = dust.slot_mut(idx);
                    d.velocity *= 2.0;
                    d.fade_in += rng.next_float();
                    d.no_light_emittance = true;
                }
                for _ in 0..3 {
                    let idx = dust.new_dust_direct(rng, ctx, world, pos, 16, 16, 31, 0.0, 0.0, 0, Color::default(), 1.0);
                    let d = dust.slot_mut(idx);
                    d.velocity *= 3.0;
                    d.no_gravity = true;
                    d.fade_in += 1.0 + rng.next_float();
                }
            }
        }
    }
    lightning_explosion_dust(rng, dust, ctx, world, end_position, white);
    // `:1104-1107` — four gore siblings: argument draws first (the
    // `Utils.RandomVector2(Main.rand, -15f, 15f)` pair at `Utils.cs:2591-2594`
    // and the `61 + Next(3)` type), then `Gore.NewGoreDirect` through the
    // shared pool ([`gore_direct`]) and the `.velocity *= flag ? 1 : 0.5`
    // post-write (`weapon` = `flag`).
    let gore_velocity_scale = if weapon { 1.0f32 } else { 0.5f32 };
    for _ in 0..4 {
        let rx = 30.0f32 * rng.next_double() as f32 + -15.0f32;
        let ry = 30.0f32 * rng.next_double() as f32 + -15.0f32;
        let gore_pos = end_position + Vec2::new(rx * 0.5, ry) + Vec2::new(-20.0, 0.0);
        let gore_type = 61 + rng.next_max(3);
        if let Some(gi) = gore_direct(rng, gore.as_deref_mut(), ctx, world, gore_pos, gore_type, 1.0) {
            gore.as_deref_mut().unwrap().slot_mut(gi).velocity *= gore_velocity_scale;
        }
    }
    // `:1132-1161` — the RandomizedFrame loop (num6 = 24 weapon / 12
    // storm): Next(14,22) + circular(6,6) + circular(6,3) per step.
    let num6 = if weapon { 24.0 } else { 12.0 };
    let mut num7 = 0.0f32;
    while num7 < 1.0 {
        let _num8 = rng.next_range(14, 22);
        let _v3 = next_vector2_circular(rng, 6.0, 6.0);
        let _vel = next_vector2_circular(rng, 6.0, 3.0);
        num7 += 1.0 / num6;
    }
}

/// `Utils.ToRotationVector2` (`Utils.cs:1733-1736`): `(float)Math.Cos(f)`,
/// `(float)Math.Sin(f)` — the double trig cast to f32.
fn to_rotation_vector2(rot: f32) -> Vec2 {
    Vec2::new((rot as f64).cos() as f32, (rot as f64).sin() as f32)
}

/// `LCG32Random.Next(int maxValue)` (`LCG32Random.cs:14-27`):
/// `Advance()` then `(uint)((ulong)((long)state * (long)maxValue) >> 32)`.
/// `max_value` is `ceil(positions.Length / 10)` here, so the signed
/// `(long)` product always fits.
fn lcg_next(lcg: &mut Lcg32Random, max_value: u32) -> u32 {
    lcg.state = lcg
        .state
        .wrapping_mul(-1856014347i32 as u32)
        .wrapping_add(1);
    ((lcg.state as u64 * max_value as u64) >> 32) as u32
}

/// `StormLightningParticle.EmitSpawnDust` (`StormLightningParticle.cs:78-135`)
/// for the `Spawn_StormLightning` `Prepare` overload: `AnchorToPlayerHand`
/// is -1 and `SteadyLight` false (`:62-67`), so `num4 = 10`, `type = 226`,
/// `num = 1`, `num2 = 0.4`, `num3 = 6`, the anchor block (`:85-94`/`:122-134`)
/// never runs and `rotations` is never null. The per-hit `lCG32Random` is a
/// fresh `LCG32Random(seed)` — NOT `Main.rand`; the `Main.rand` draws are
/// the `Dust.NewDustPerfect`, `HackFrame(278)` (`Main.rand.Next(3)`,
/// `Dust.cs:305-316`) and `Dust.CloneDust` (`Dust.cs:270-276`) internals.
#[allow(clippy::too_many_arguments)]
fn emit_spawn_dust(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    seed: u32,
    color: Color,
    positions: &[Vec2],
    rotations: &[f32],
) {
    let mut lcg = Lcg32Random::new(seed); // `:80`
    let dust_type = 226; // `:82`
    let num = 1.0f32; // `:83`
    let num2 = 0.4f32; // `:84`
    let num3 = 6.0f32; // `:86`
    let num4 = 10.0f32; // `:87`
    let max_value = (positions.len() as f32 / num4).ceil() as i32; // `:95`
    let end = positions.len().saturating_sub(5);
    for i in 5..end {
        // `:96-98` — `lCG32Random.Next(maxValue) == 0`.
        if lcg_next(&mut lcg, max_value.max(0) as u32) != 0 {
            continue;
        }
        let position = positions[i]; // `:99`
        // `:100-106` — `rotations != null`, so `velocity =
        // -rotations[i].ToRotationVector2()`.
        let velocity = -to_rotation_vector2(rotations[i]);
        // `:107` — `Dust.NewDustPerfect(position, 226)`.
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
        );
        let d = dust.slot_mut(idx);
        d.hack_frame(rng, 278); // `:108`
        d.color = color; // `:109`
        d.velocity = velocity; // `:110-111`
        d.velocity *= (3.0 + lcg.next_float() * 6.5) * num; // `:112-113`
        d.fade_in = 0.0; // `:114`
        d.scale = num2 + lcg.next_float() * 0.5; // `:115`
        d.no_gravity = true; // `:116`
        // `:117-120` — `SteadyLight` is false on this overload.
        d.position -= d.velocity * num3; // `:121`
        // `:122-125` — the `AnchorToPlayerHand >= 0` customData arm is skipped.
        let clone = dust.clone_dust(rng, ctx, world, idx); // `:126`
        let c = dust.slot_mut(clone);
        c.velocity *= 0.5; // `:127`
        c.scale -= 0.3; // `:128`
        // `:129-134` — the weapon-anchor block is skipped (flag false).
    }
}

/// `Main.NewLightning(instant: true, skipSound: true)` (`Main.cs:60342-60369`):
/// the whole body is gated on `FlashyEffectsWorld && !(shimmerAlpha > 0f)`
/// (`:60344`); then `rand.Next(3)` (== 0 → `Next(1, 31)`; else `rand.Next(2)`
/// == 0 → `Next(31, 121)`; else `Next(11, 61)`) and the two `NextFloat()`
/// draws (`:60346-60360`). The weather-state writes and the sky flash belong
/// to the rain module; only the stream order is mirrored here.
fn new_lightning_draws(rng: &mut UnifiedRandom, flashy_effects_world: bool, shimmer_alpha: f32) {
    if !(flashy_effects_world && !(shimmer_alpha > 0.0)) {
        return;
    }
    if rng.next_max(3) == 0 {
        let _ = rng.next_range(1, 31);
    } else if rng.next_max(2) == 0 {
        let _ = rng.next_range(31, 121);
    } else {
        let _ = rng.next_range(11, 61);
    }
    rng.next_float();
    rng.next_float();
}

/// The `Spawn_StormLightning` front half (`ParticleOrchestrator.cs:1029-1047`):
/// the `Prepare` bolt generation (`StormLightningParticle.cs:62-77` with the
/// `LightningStrikeWeapon`/`StormLightning` generator chosen by `weapon`,
/// `:1035`), the `EmitSpawnDust` draws (`:78-135`), the `!weapon`
/// camera-punch `Main.rand.NextFloat()` (`:1041`) and the
/// `Main.NewLightning(instant: true, skipSound: true)` draws (`:1046`).
/// Returns the bolt's `EndPosition` (`StormLightningParticle.cs:40`). The
/// renderer-side particle and the `PunchCameraModifier` stay on the
/// orchestrator's renderer lane; the `:1056` AddLight queues in
/// [`storm_lightning_dust`] and the `:1055` PlaySound runs at the head of
/// [`storm_lightning_dust`] (A05-0024).
#[allow(clippy::too_many_arguments)]
fn storm_lightning_prepare(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    target_position: Vec2,
    seed: u32,
    color: Color,
    weapon: bool,
    flashy_effects_world: bool,
    shimmer_alpha: f32,
) -> Vec2 {
    let generator = if weapon {
        LightningGenerator::lightning_strike_weapon() // `:1035`
    } else {
        LightningGenerator::storm_lightning()
    };
    // `:1036-1037` — `Prepare(generator, seed, PositionInWorld, 45, white,
    // flag ? 12 : 16, DefaultAnim)` -> `_Prepare`: `Generate(bolts, seed,
    // target, null)` with the default `calcPositions/calcRotations = true`.
    let mut bolts = Vec::new();
    let main_bolt = generator.generate(
        Some(&mut bolts),
        seed,
        target_position,
        Vec2::Y,
        world,
        true,
        true,
    );
    // `StormLightningParticle.cs:72-75` — `EmitSpawnDust(seed, color,
    // mainBolt)`; the C# `Generate` fills `rotations` for every bolt in
    // `bolts` (`LightningGenerator.cs:106-112`) and `EmitSpawnDust` reads the
    // main bolt's.
    let rotations = main_bolt.rotations.clone().unwrap_or_default();
    emit_spawn_dust(
        rng,
        dust,
        ctx,
        world,
        seed,
        color,
        &main_bolt.positions,
        &rotations,
    );
    let end_position = main_bolt
        .positions
        .last()
        .copied()
        .unwrap_or(target_position); // `:40` `EndPosition => MainBolt.positions.Last()`
    if !weapon {
        // `:1041` — the camera-punch direction draw
        // (`(Main.rand.NextFloat() * 2π).ToRotationVector2()`).
        let _angle = rng.next_float();
        // `:1046` — `Main.NewLightning(instant: true, skipSound: true)`.
        new_lightning_draws(rng, flashy_effects_world, shimmer_alpha);
    }
    end_position
}

/// The full `Spawn_StormLightning` arm (`ParticleOrchestrator.cs:1027-1166`,
/// c1218): [`storm_lightning_prepare`] (bolt + `EmitSpawnDust` + the
/// `!weapon` draws) then the tile-sweep/explosion tail [`storm_lightning_dust`]
/// at the resolved `EndPosition` (`:1042`). Wired from `orch_dispatch.rs`'s
/// `STORM_LIGHTNING` arm with `settings.position`, the
/// `settings.movement.x as i32 as u32` seed, the weather fields
/// (`flashy_effects_world`, `shimmer_alpha`) and `audio` (the `:1055`
/// PlaySound, A05-0024).
#[allow(clippy::too_many_arguments)]
pub(crate) fn storm_lightning(
    rng: &mut UnifiedRandom,
    disco: [u8; 3],
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    position_in_world: Vec2,
    seed: u32,
    white: Color,
    weapon: bool,
    flashy_effects_world: bool,
    shimmer_alpha: f32,
    audio: Option<&mut crate::audio::Audio>,
    gore: Option<&mut GorePool>,
) {
    let end_position = storm_lightning_prepare(
        rng,
        dust,
        ctx,
        world,
        position_in_world,
        seed,
        white,
        weapon,
        flashy_effects_world,
        shimmer_alpha,
    );
    storm_lightning_dust(
        rng,
        disco,
        dust,
        ctx,
        world,
        end_position,
        white,
        weapon,
        audio,
        gore,
    );
}

/// `SpawnLightningExplosionDust` (`:1164-1239`, sites 1168/1181/1196/
/// 1209/1220/1231). Six arms, all type-226 perfects re-framed to 278 via
/// `HackFrame` (one `Next(3)` each, `Dust.cs:298-309`) except the 306/43
/// tails:
/// - 12×: velocity ·(1+NextFloat·2.5), −2Y, fadeIn 0, scale
///   0.4+NextFloat·0.5, X·2, position −velocity·3.
/// - 6×: the same head, fadeIn 1.7+Next()·1 (the C#'s int Next), noGravity,
///   then ·0.6 after the X·2.
/// - 6×: position +circular(20,20) BEFORE the spawn; velocity
///   (0,−1).RotatedByRandom(0.7853981852531433) ·(3+NextFloat·6.5); noGravity; −vel·2.
/// - 6× 306: velocity (0,−4).RotatedByRandom(1.5707963705062866); colour = custom RGB
///   with A 0; scale 2.8; fadeIn 0; noGravity = Next(3)!=0; CloneDust
///   sibling (white A0, scale 1.9).
/// - 6× 306: the (0,−2) twin.
/// - 3× 43: position +circular(20,20), velocity circular(6,6)·NextFloat,
///   alpha 26, colour Lerp(custom, White, NextFloat), scale
///   1+NextFloat·1.4 — all ARGUMENT draws before the pool; fadeIn 1.5,
///   the Y-flip gate `velocity.Y > 0 && Next(2)==0`, noGravity.
pub(crate) fn lightning_explosion_dust(
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    position: Vec2,
    custom_color: Color,
) {
    for _ in 0..12 {
        let idx = dust.new_dust_perfect(rng, ctx, world, position, 226, None, 0, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        d.hack_frame(rng, 278);
        d.color = custom_color;
        d.custom_color = Some(custom_color); // `:1175` `customData = dust.color`
        d.velocity *= 1.0 + rng.next_float() * 2.5;
        d.velocity += Vec2::new(0.0, -2.0);
        d.fade_in = 0.0;
        d.scale = 0.4 + rng.next_float() * 0.5;
        d.velocity.x *= 2.0;
        d.position -= d.velocity * 3.0;
    }
    for _ in 0..6 {
        let idx = dust.new_dust_perfect(rng, ctx, world, position, 226, None, 0, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        d.hack_frame(rng, 278);
        d.color = custom_color;
        d.custom_color = Some(custom_color); // `:1188` `customData = dust.color`
        d.velocity *= 1.0 + rng.next_float() * 2.5;
        d.velocity += Vec2::new(0.0, -2.0);
        d.fade_in = 1.7 + rng.next() as f32;
        d.no_gravity = true;
        d.scale = 0.4 + rng.next_float() * 0.5;
        d.velocity.x *= 2.0;
        d.velocity *= 0.6;
        d.position -= d.velocity * 3.0;
    }
    for _ in 0..6 {
        let offset = next_vector2_circular(rng, 20.0, 20.0);
        let idx = dust.new_dust_perfect(rng, ctx, world, position + offset, 226, None, 0, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        d.hack_frame(rng, 278);
        d.color = custom_color;
        d.custom_color = Some(custom_color); // `:1203` `customData = dust.color`
        d.velocity = rotated_by_random(Vec2::new(0.0, -1.0), 0.7853981852531433, rng);
        d.velocity *= 3.0 + rng.next_float() * 6.5;
        d.fade_in = 0.0;
        d.scale = 0.4 + rng.next_float() * 0.5;
        d.no_gravity = true;
        d.position -= d.velocity * 2.0;
    }
    for (count, up) in [(6, -4.0f32), (6, -2.0)] {
        for _ in 0..count {
            let vel = rotated_by_random(Vec2::new(0.0, up), 1.5707963705062866, rng);
            let idx = dust.new_dust_perfect(rng, ctx, world, position, 306, Some(vel), 0, Color::default(), 1.0);
            let d = dust.slot_mut(idx);
            d.color = Color::new(custom_color.r, custom_color.g, custom_color.b, 0);
            d.scale = 2.8;
            d.fade_in = 0.0;
            d.no_gravity = rng.next_max(3) != 0;
            let clone = dust.clone_dust(rng, ctx, world, idx);
            let c = dust.slot_mut(clone);
            c.color = Color::new(255, 255, 255, 0);
            c.scale = 1.9;
        }
    }
    for _ in 0..3 {
        let offset = next_vector2_circular(rng, 20.0, 20.0);
        let vel = next_vector2_circular(rng, 6.0, 6.0) * rng.next_float();
        let color = lerp_color(custom_color, Color::WHITE, rng.next_float());
        let scale = 1.0 + rng.next_float() * 1.4;
        let idx = dust.new_dust_perfect(rng, ctx, world, position + offset, 43, Some(vel), 26, color, scale);
        let d = dust.slot_mut(idx);
        d.fade_in = 1.5;
        if d.velocity.y > 0.0 && rng.next_max(2) == 0 {
            d.velocity.y *= -1.0;
        }
        d.no_gravity = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dust_ctx(w: &World) -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        }
    }

    /// The default block (the world_dust oracle): position pair, velocity
    /// pair, frame Next(3), scale roll; the 6/228 family adds Next(-10,6).
    fn block(r: &mut UnifiedRandom, dust_type: i32, box_w: i32, box_h: i32) {
        r.next_max(box_w.max(5) - 4);
        r.next_max(box_h.max(5) - 4);
        r.next_range(-20, 21);
        r.next_range(-20, 21);
        r.next_max(3);
        r.next_range(-20, 21);
        if matches!(dust_type, 6 | 228) {
            r.next_range(-10, 6);
        }
    }

    fn circular(r: &mut UnifiedRandom) {
        r.next_float();
        r.next_float();
    }

    fn drain(dust: &mut DustPool) {
        for s in dust.slots_mut() {
            s.active = false;
        }
    }

    /// `:930-938` + `:962-970` — two arms of four type-57 blocks over the
    /// 20×42 box, no post draws.
    #[test]
    fn w4_d54_shield_hit_draws_match_the_oracle() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let p = InvokedPlayer { position: Vec2::new(1600.0, 1600.0), width: 20, height: 42 };
        let mut rng = UnifiedRandom::new(54);
        let mut probe = UnifiedRandom::new(54);
        let mut dust = DustPool::new();
        for i in 0..100 {
            paladins_shield_hit(&mut rng, &mut dust, &ctx, &w, Some(&p), Some(&p));
            for _ in 0..8 {
                block(&mut probe, 57, 20, 42);
            }
            assert_eq!(rng.peek(), probe.peek(), "shield stream @{i}");
            drain(&mut dust);
        }
        // The out-of-range arm draws nothing.
        let mut rng2 = UnifiedRandom::new(54);
        let mut dust2 = DustPool::new();
        paladins_shield_hit(&mut rng2, &mut dust2, &ctx, &w, None, None);
        assert_eq!(rng2.peek(), UnifiedRandom::new(54).peek());
    }

    /// `:1166-1238` — the six-arm draw ledger. The 43-tail's Y-flip gate
    /// is short-circuit (`velocity.Y > 0 && Next(2)==0`), so the oracle
    /// mirrors the spawn on its own pool to read the same velocity sign.
    #[test]
    fn w4_d54_lightning_explosion_draws_match_the_oracle() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let pos = Vec2::new(1600.0, 1600.0);
        let white = Color::WHITE;
        let mut rng = UnifiedRandom::new(54);
        let mut probe = UnifiedRandom::new(54);
        let mut dust = DustPool::new();
        let mut mirror = DustPool::new();
        for i in 0..50 {
            lightning_explosion_dust(&mut rng, &mut dust, &ctx, &w, pos, white);
            for _ in 0..12 {
                block(&mut probe, 226, 0, 0);
                probe.next_max(3); // HackFrame
                probe.next_float();
                probe.next_float();
            }
            for _ in 0..6 {
                block(&mut probe, 226, 0, 0);
                probe.next_max(3);
                probe.next_float();
                probe.next();
                probe.next_float();
            }
            for _ in 0..6 {
                circular(&mut probe);
                block(&mut probe, 226, 0, 0);
                probe.next_max(3);
                probe.next_double();
                probe.next_double();
                probe.next_float();
                probe.next_float();
            }
            for _ in 0..12 {
                probe.next_double();
                probe.next_double();
                block(&mut probe, 306, 0, 0);
                probe.next_max(3);
                // The CloneDust sibling: a fresh type-306 block (the
                // drained pool keeps every index under the 50 % band).
                block(&mut probe, 306, 0, 0);
            }
            for _ in 0..3 {
                // The argument draws, mirrored through a real spawn so
                // the velocity sign is the port's own (perfect overwrites
                // the position, the velocity is the circular product).
                let offset = next_vector2_circular(&mut probe, 20.0, 20.0);
                let vel = next_vector2_circular(&mut probe, 6.0, 6.0) * probe.next_float();
                let _color_t = probe.next_float();
                let _scale_t = probe.next_float();
                let idx = mirror.new_dust_perfect(&mut probe, &ctx, &w, pos + offset, 43, Some(vel), 26, Color::default(), 1.0);
                if mirror.slot(idx).velocity.y > 0.0 {
                    probe.next_max(2);
                }
            }
            assert_eq!(rng.peek(), probe.peek(), "explosion stream @{i}");
            // `:1175/1188/1203` — `customData = dust.color` on the 226 arms;
            // the 306/43 arms never write customData.
            for d in dust.slots().iter().filter(|d| d.active) {
                if d.dust_type == 226 {
                    assert_eq!(d.custom_color, Some(white), "226 customData marker");
                } else {
                    assert_eq!(d.custom_color, None, "no Color customData");
                }
            }
            drain(&mut dust);
            drain(&mut mirror);
        }
    }

    /// `:1080-1096` — the tree-5 arms on a lone tree tile: the tile sweep
    /// delegates (type-5 ladder draws), then 6×(type-6 block + NextFloat)
    /// + 3×(type-31 block + NextFloat). Verified via the port's own
    /// kill_tile_make_tile_dust on both sides (the delegation is the oracle).
    #[test]
    fn w4_d54_storm_lightning_tree_arms_spawn_nine_dusts() {
        let mut w = World::new("t".into(), 200, 200);
        let (tx, ty) = (100, 100);
        if let Some(t) = w.tile_mut(tx, ty) {
            t.kind = 5;
            t.flags = tr_core::tile::FLAG_ACTIVE;
        }
        let ctx = dust_ctx(&w);
        let pos = Vec2::new(tx as f32 * 16.0 + 8.0, ty as f32 * 16.0 + 8.0);
        let mut rng = UnifiedRandom::new(54);
        let mut dust = DustPool::new();
        storm_lightning_dust(&mut rng, [255, 255, 255], &mut dust, &ctx, &w, pos, Color::WHITE, false, None, None);
        let six: Vec<_> = dust.slots().iter().filter(|d| d.active && d.dust_type == 6).collect();
        let thirty_one: Vec<_> = dust.slots().iter().filter(|d| d.active && d.dust_type == 31).collect();
        assert_eq!(six.len(), 6, "the tree-5 arm spawns six type-6");
        assert_eq!(thirty_one.len(), 3, "and three type-31");
        assert!(thirty_one.iter().all(|d| d.no_gravity));
        assert!(six.iter().all(|d| d.no_light_emittance));
    }

    /// c1218 — `Spawn_StormLightning`'s front half (`ParticleOrchestrator.cs:
    /// 1029-1047`): `Prepare` bolt generation, `EmitSpawnDust`'s `Main.rand`
    /// draws (`StormLightningParticle.cs:78-135`), the camera-punch
    /// `NextFloat` (`:1041`) and the `NewLightning` draws (`:1046`). The
    /// probe mirrors the C# statement order on its own pool/stream (the
    /// `w4_d54_lightning_explosion_draws_match_the_oracle` shape).
    #[test]
    fn c1218_storm_lightning_prepare_matches_the_csharp_draw_oracle() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let target = Vec2::new(800.0, 800.0);
        let seed = 77u32;
        let mut rng = UnifiedRandom::new(54);
        let mut dust = DustPool::new();
        let end = storm_lightning_prepare(
            &mut rng,
            &mut dust,
            &ctx,
            &w,
            target,
            seed,
            Color::WHITE,
            false,
            true,
            0.0,
        );
        let main = LightningGenerator::storm_lightning().generate(
            None,
            seed,
            target,
            Vec2::Y,
            &w,
            true,
            true,
        );
        assert_eq!(
            end,
            *main.positions.last().unwrap(),
            "EndPosition is MainBolt.positions.Last()"
        );
        let rotations = main.rotations.clone().unwrap_or_default();
        let mut probe = UnifiedRandom::new(54);
        let mut mirror = DustPool::new();
        let mut lcg = Lcg32Random::new(seed);
        let max_value = ((main.positions.len() as f32) / 10.0).ceil() as i32;
        let mut spawned = 0usize;
        for i in 5..main.positions.len().saturating_sub(5) {
            if lcg_next(&mut lcg, max_value as u32) != 0 {
                continue;
            }
            spawned += 1;
            let vel = -to_rotation_vector2(rotations[i]);
            let idx = mirror.new_dust_perfect(
                &mut probe,
                &ctx,
                &w,
                main.positions[i],
                226,
                None,
                0,
                Color::default(),
                1.0,
            );
            let d = mirror.slot_mut(idx);
            d.hack_frame(&mut probe, 278);
            d.velocity = vel;
            d.velocity *= 3.0 + lcg.next_float() * 6.5;
            d.scale = 0.4 + lcg.next_float() * 0.5;
            d.position -= d.velocity * 6.0;
            let clone = mirror.clone_dust(&mut probe, &ctx, &w, idx);
            let c = mirror.slot_mut(clone);
            c.velocity *= 0.5;
            c.scale -= 0.3;
        }
        assert!(spawned > 0, "the seed spawns at least one bolt dust");
        // `:1041` camera NextFloat + `:1046` NewLightning draws (flashy on).
        probe.next_float();
        if probe.next_max(3) == 0 {
            probe.next_range(1, 31);
        } else if probe.next_max(2) == 0 {
            probe.next_range(31, 121);
        } else {
            probe.next_range(11, 61);
        }
        probe.next_float();
        probe.next_float();
        assert_eq!(
            rng.peek(),
            probe.peek(),
            "EmitSpawnDust + camera + NewLightning stream"
        );
        let live: Vec<_> = dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 226)
            .collect();
        assert_eq!(live.len(), spawned * 2, "each hit spawns the dust + clone");
        // HackFrame(278): frame_x = 780; frame_y = 60 + 10*(0..2).
        assert!(live.iter().all(|d| d.frame_x == 780));
        assert!(live.iter().all(|d| d.frame_y >= 60 && d.frame_y <= 80));
        assert!(live.iter().all(|d| d.no_gravity && d.fade_in == 0.0));
        // `StormLightningParticle.cs:107-123` never writes a Color customData
        // on the non-anchor 226 bolt (`:122` sets a Player, type 278 only).
        assert!(live.iter().all(|d| d.custom_color.is_none()));
    }

    /// c1218 — `:1035` chooses `LightningStrikeWeapon` for a player-invoked
    /// bolt (`weapon`) and `StormLightning` otherwise; the storm bolt is the
    /// longer (1000 vs 750) so their `EndPosition`s differ.
    #[test]
    fn c1218_storm_lightning_prepare_picks_the_generator_by_weapon_flag() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let target = Vec2::new(800.0, 800.0);
        let seed = 91u32;
        let mut rng = UnifiedRandom::new(54);
        let mut dust = DustPool::new();
        let end_storm = storm_lightning_prepare(
            &mut rng,
            &mut dust,
            &ctx,
            &w,
            target,
            seed,
            Color::WHITE,
            false,
            false,
            0.0,
        );
        let end_weapon = storm_lightning_prepare(
            &mut rng,
            &mut dust,
            &ctx,
            &w,
            target,
            seed,
            Color::WHITE,
            true,
            true,
            0.0,
        );
        let storm_bolt =
            LightningGenerator::storm_lightning().generate(None, seed, target, Vec2::Y, &w, true, true);
        let weapon_bolt = LightningGenerator::lightning_strike_weapon().generate(
            None,
            seed,
            target,
            Vec2::Y,
            &w,
            true,
            true,
        );
        assert_eq!(end_storm, *storm_bolt.positions.last().unwrap());
        assert_eq!(end_weapon, *weapon_bolt.positions.last().unwrap());
        assert_ne!(end_storm, end_weapon);
    }

    /// c1218 — `Main.NewLightning`'s draw gate (`Main.cs:60344`):
    /// `FlashyEffectsWorld && !(shimmerAlpha > 0f)`.
    #[test]
    fn c1218_new_lightning_draws_follow_the_flashy_and_shimmer_gates() {
        let mut a = UnifiedRandom::new(7);
        new_lightning_draws(&mut a, false, 0.0);
        assert_eq!(a.peek(), UnifiedRandom::new(7).peek(), "flashy off: no draws");
        let mut b = UnifiedRandom::new(7);
        new_lightning_draws(&mut b, true, 0.01);
        assert_eq!(b.peek(), UnifiedRandom::new(7).peek(), "shimmer mutes");
        let mut c = UnifiedRandom::new(7);
        new_lightning_draws(&mut c, true, 0.0);
        let mut p = UnifiedRandom::new(7);
        if p.next_max(3) == 0 {
            p.next_range(1, 31);
        } else if p.next_max(2) == 0 {
            p.next_range(31, 121);
        } else {
            p.next_range(11, 61);
        }
        p.next_float();
        p.next_float();
        assert_eq!(c.peek(), p.peek());
    }

    /// `Spawn_StormLightning` `:1104-1107` + `Gore.cs:1366-1402` — the four
    /// gore siblings go through `Gore.NewGoreDirect`: argument draws first
    /// (`RandomVector2`'s two NextDouble + `61 + Next(3)`), then the shared
    /// pool's `new_gore` guards (paused/generating return 600 BEFORE the
    /// kicks; a full 600-slot pool returns 600 with no kicks) and the two
    /// velocity kicks `Next(10, 31)` / `Next(-20, 21)`.
    #[test]
    fn w4_d54_storm_gore_spawns_through_the_pool_and_gates() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let pos = Vec2::new(1600.0, 1600.0);
        let gore_pos = pos + Vec2::new((30.0f32 * 0.5 - 15.0) * 0.5 - 20.0, 30.0 * 0.5 - 15.0);
        // Unpaused: accepted spawn lands in slot 0; the stream is the two
        // kicks exactly (pool new_gore consumes no other draw for 61..63).
        let mut pool = GorePool::new();
        let mut a = UnifiedRandom::new(77);
        let mut b = UnifiedRandom::new(77);
        let gi = gore_direct(&mut a, Some(&mut pool), &ctx, &w, gore_pos, 62, 1.0);
        assert_eq!(gi, Some(0));
        b.next_range(10, 31);
        b.next_range(-20, 21);
        assert_eq!(a.peek(), b.peek(), "unpaused kick stream");
        let g = pool.slot(0);
        assert!(g.active, "the gore spawned into the pool");
        assert_eq!(g.gore_type, 62);
        assert_eq!(g.position, gore_pos, "position argument verbatim");
        // Paused / generating: 600 sentinel, no spawn, zero draws.
        for (paused, generating) in [(true, false), (false, true)] {
            let mut pool = GorePool::new();
            let mut ctx2 = dust_ctx(&w);
            ctx2.game_paused = paused;
            ctx2.generating = generating;
            let mut r = UnifiedRandom::new(77);
            assert_eq!(
                gore_direct(&mut r, Some(&mut pool), &ctx2, &w, gore_pos, 62, 1.0),
                Some(GORE_SENTINEL)
            );
            assert_eq!(r.peek(), UnifiedRandom::new(77).peek(), "guarded: no draws");
            assert!(!pool.slot(0).active, "guarded: no spawn");
        }
        // Full pool (all 600 active): sentinel, no kicks.
        let mut pool = GorePool::new();
        for i in 0..600 {
            pool.slot_mut(i).active = true;
        }
        let mut r = UnifiedRandom::new(77);
        assert_eq!(
            gore_direct(&mut r, Some(&mut pool), &ctx, &w, gore_pos, 62, 1.0),
            Some(GORE_SENTINEL)
        );
        assert_eq!(r.peek(), UnifiedRandom::new(77).peek(), "pool full: no kicks");
        // Pool-less lane (`None`): kicks still roll in C# order (guarded).
        let mut r = UnifiedRandom::new(77);
        let mut q = UnifiedRandom::new(77);
        assert_eq!(gore_direct(&mut r, None, &ctx, &w, gore_pos, 62, 1.0), None);
        q.next_range(10, 31);
        q.next_range(-20, 21);
        assert_eq!(r.peek(), q.peek(), "None lane kick stream");
    }

    /// A05-0024 / `ParticleOrchestrator.cs:1049-1055` — the `:1055`
    /// `SoundEngine.PlaySound` sits between the `!weapon` camera/NewLightning
    /// draws and the tile sweep (`:1057`): weapon mode plays
    /// `SoundID.LightningStrikeHit` `(2, 204)`, whose case-2 default pitch
    /// draws one `Main.rand.Next(-6, 7)` (`LegacySoundPlayer.cs:632`) after
    /// the attenuation gate and before the sweep; storm mode plays the
    /// `InstantThunder` `(42, 308)` trackable, which draws nothing on the
    /// gameplay stream.
    #[test]
    fn a05_0024_storm_lightning_sound_pitch_draws_before_the_sweep() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let pos = Vec2::new(8.0, 8.0); // audible at the default listener (0, 0)
        let seed = 54;
        let base = UnifiedRandom::new(seed);
        // Weapon mode (LightningStrikeHit): one Next(-6, 7) before the sweep.
        let mut after_pitch = base.clone();
        let _ = after_pitch.next_range(-6, 7);
        let mut with_audio = base.clone();
        let mut audio = crate::audio::Audio::new(None);
        let mut dust = DustPool::new();
        storm_lightning_dust(
            &mut with_audio,
            [255, 255, 255],
            &mut dust,
            &ctx,
            &w,
            pos,
            Color::WHITE,
            true,
            Some(&mut audio),
            None,
        );
        let mut probe = after_pitch;
        let mut dust2 = DustPool::new();
        storm_lightning_dust(
            &mut probe,
            [255, 255, 255],
            &mut dust2,
            &ctx,
            &w,
            pos,
            Color::WHITE,
            true,
            None,
            None,
        );
        assert_eq!(with_audio.peek(), probe.peek(), "pitch draw precedes the sweep");
        assert_eq!(with_audio.draws(), probe.draws(), "exactly one Next(-6, 7)");
        // Muted: the attenuation gate refuses before the pitch roll (no draw).
        let mut muted = crate::audio::Audio::new(None);
        let mut l = muted.listener();
        l.sound_volume = 0.0;
        muted.set_listener(l);
        let mut r_muted = base.clone();
        let mut dust3 = DustPool::new();
        storm_lightning_dust(
            &mut r_muted,
            [255, 255, 255],
            &mut dust3,
            &ctx,
            &w,
            pos,
            Color::WHITE,
            true,
            Some(&mut muted),
            None,
        );
        let mut r_none = base.clone();
        let mut dust4 = DustPool::new();
        storm_lightning_dust(
            &mut r_none,
            [255, 255, 255],
            &mut dust4,
            &ctx,
            &w,
            pos,
            Color::WHITE,
            true,
            None,
            None,
        );
        assert_eq!(r_muted.peek(), r_none.peek(), "muted gate: no draw");
        assert_eq!(r_muted.draws(), r_none.draws());
        // Storm mode (InstantThunder, case 42): zero gameplay draws.
        let mut storm_audio = base.clone();
        let mut audio2 = crate::audio::Audio::new(None);
        let mut dust5 = DustPool::new();
        storm_lightning_dust(
            &mut storm_audio,
            [255, 255, 255],
            &mut dust5,
            &ctx,
            &w,
            pos,
            Color::WHITE,
            false,
            Some(&mut audio2),
            None,
        );
        let mut storm_none = base.clone();
        let mut dust6 = DustPool::new();
        storm_lightning_dust(
            &mut storm_none,
            [255, 255, 255],
            &mut dust6,
            &ctx,
            &w,
            pos,
            Color::WHITE,
            false,
            None,
            None,
        );
        assert_eq!(storm_audio.peek(), storm_none.peek(), "InstantThunder draws nothing on rng");
        assert_eq!(storm_audio.draws(), storm_none.draws());
    }

    /// C0839 / `ParticleOrchestrator.cs:1056` — Spawn_StormLightning queues
    /// Lighting.AddLight at the resolved EndPosition (`settings.PositionInWorld`
    /// was overwritten at `:1042`) with `white.R/G/B / 255`, before the tile
    /// sweep, like Spawn_LightningSmall (A05-0115).
    #[test]
    fn a5_c0839_storm_lightning_dust_queues_end_position_addlight() {
        let w = World::new("t".into(), 200, 200);
        let ctx = dust_ctx(&w);
        let end = Vec2::new(200.0, 216.0); // tiles (12, 13)
        let white = Color::new(255, 128, 0, 255);
        let mut rng = UnifiedRandom::new(54);
        let mut dust = DustPool::new();
        storm_lightning_dust(
            &mut rng,
            [255, 255, 255],
            &mut dust,
            &ctx,
            &w,
            end,
            white,
            false,
            None,
            None,
        );
        assert_eq!(
            dust.pending_lights,
            vec![(12, 13, [1.0, 128.0 / 255.0, 0.0])]
        );
        // The full arm forwards the resolved EndPosition and the settings
        // colour (`:1030-1034` white; `:1042` PositionInWorld = EndPosition).
        let mut rng2 = UnifiedRandom::new(54);
        let mut dust2 = DustPool::new();
        storm_lightning(
            &mut rng2,
            [255, 255, 255],
            &mut dust2,
            &ctx,
            &w,
            Vec2::new(800.0, 800.0),
            77,
            Color::WHITE,
            false,
            true,
            0.0,
            None,
            None,
        );
        let bolt = LightningGenerator::storm_lightning().generate(
            None,
            77,
            Vec2::new(800.0, 800.0),
            Vec2::Y,
            &w,
            true,
            true,
        );
        let end2 = *bolt.positions.last().unwrap();
        assert_eq!(
            dust2.pending_lights,
            vec![(
                (end2.x / 16.0) as i32,
                (end2.y / 16.0) as i32,
                [1.0, 1.0, 1.0]
            )]
        );
    }
}
