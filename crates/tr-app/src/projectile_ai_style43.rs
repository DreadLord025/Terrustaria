//! W4-d5 (aiStyle-43) — the CrystalLeafShot (227), `Projectile.AI`'s
//! `else if (this.aiStyle == 43)` block (`Projectile.cs:28191-28228`) plus
//! its `Kill()` hook (`:76033-76044`), ported 1:1 as a PURE machine
//! (the witness tests below run under `cargo test`).
//!
//! ## Census (research/156 row 43 — was 26d, registry §3)
//!
//! ONE vanilla member: CrystalLeafShot 227 (`ProjectileID.cs:906`,
//! `SetDefaults` `Projectile.cs:3158-3170`: `netImportant`,
//! `tileCollide = false`, 14×14, friendly, `penetrate = 1`,
//! `timeLeft = 180`, `extraUpdates = 180`, `hide = true`). The 227
//! `proj_data` row (`projectile/data.rs` `proj_data` `227 =>`) and the
//! aiStyle-43 dispatch arm (`projectile.rs` `43 =>` → `leaf_shot_step`) are
//! live (H2-7), and the death cue is the live `kill_tail_cue_t3` 227 row
//! (`projectile.rs` `227 => Some((6, …))`; `leaf_shot_kill` keeps the
//! draw-free intent). The 226
//! leaf's spawn request (`projectile_ai_style42`) is the producer.
//!
//! ## The machine (verbatim)
//!
//! * `:28193` — `rotation = atan2(velocity.Y, velocity.X) + 3.14f`.
//! * `:28194-28207` — the one-shot cue: `soundDelay == 0 && type == 227`
//!   latches `soundDelay = -1`, plays sound 6 (the INT overload
//!   `PlaySound(6, (int)X, (int)Y)` — default style 1; the int overload
//!   draws nothing, and case 6's pitch roll `Main.rand.Next(-30, 31)`
//!   (`LegacySoundPlayer.cs:714`) is consumed INLINE here, BEFORE the dust
//!   burst (c18583), then carried on the queue's `pitch_offset` term with
//!   the style-2 pre-rolled marker) and spawns 8× dust
//!   157 through [`crystal_leaf_burst_227`] — the W4-e3 STAGED emitter
//!   ACTIVATED here (research/231 row 1: the 8 kept call-site `NextFloat`
//!   draws are REPLACED by the emitter — the g63 body-skip supersede
//!   convention). Per dust: `NewDust` internals FIRST, then `noGravity`,
//!   `velocity *= 3`, `scale = 1.5`, then the POST-spawn
//!   `velocity += base.velocity * NextFloat()` (`:28206`).
//! * `:28209-28213` — the hue chain: `num320 = (((1 − timeLeft/180) * −6 *
//!   0.85 + 0.33) % 1 + 1) % 1`; `Lerp(hslToRgb(num320, 1, 0.5), Red,
//!   Remap(num320, 0.33, 0.7, 0, 1))`, then `Lerp(value, Lerp(LimeGreen,
//!   Gold, 0.3), value.R / 255f)`.
//! * `:28214-28227` — the local-owner velocity accumulator:
//!   `localAI[0] += velocity.Length();` and, once it reaches 12f, reset it
//!   to 0 and request the ChlorophyteLeafCrystalShot particle with
//!   `UniqueInfoPiece = (byte)(rgbToHsl(value).X * 255f)`. The whole block
//!   is inside `if (owner == Main.myPlayer)`; the cadence is therefore
//!   speed-driven (a 227 travels 180 extra-update sub-steps per tick), not
//!   a tick latch.
//!
//! ## Skips (documented)
//!
//! The particle-orchestrator request's BODIES are render state (no particle
//! layer) — the hue chain is ported as [`leaf_shot_hue`] so the wiring draw
//! can read it. Its synchronous `Spawn_LeafCrystalShot` side effect
//! `Lighting.AddLight(PositionInWorld, new Vector3(0.05f, 0.2f, 0.1f) * 1.5f)`
//! (`ParticleOrchestrator.cs:3151`) IS kept: it queues on `wants_ai_light` at
//! the truncated `Center / 16` tile (a07-096). The id-6 sound rides
//! `wants_sound` as `(6, 2, (int)X, (int)Y, pitch, 1.0)` — the int overload
//! truncates the position (`:28197`, `:76035`) and its default `Style = 1`
//! (`SoundEngine.cs:89`) is ignored by case 6 (`LegacySoundPlayer.cs:706-716`).
//! Because case 6's pitch roll (`Next(-30, 31)`, `:714`) precedes the 8×
//! dust burst in C# (c18583), the AI arm consumes the roll inline and puts
//! the pre-rolled value on the `pitch_offset` term with the style-2 marker.
//! The pass-tail drain's `id == 6` arm (`world_sim/projectiles.rs`
//! `else if id == 6`) routes style 2 to the pre-pitched Grass façade
//! (`audio.rs` `play_grass_prepitched`, no second draw) and every other
//! id-6 cue to `audio.rs` `grass_play` (its one `Next(-30, 31)`).
//! The death cue is the live 227 `kill_tail_cue_t3` row (`projectile.rs`,
//! `Projectile.cs:76035`), not the AI cue route — the intent + the −1
//! latch are the observable state.
//! The Kill hook's 15× dust-157 bodies + their 15
//! `NextFloat` draws are W4-g65's (`projectile_death_dust.rs`'s 227 drain
//! arm, `:76033-76044`, snapshot→drain on the live stream) — the g65
//! body-lane supersede; `leaf_shot_kill` keeps only the id-6 cue intent.
//!
//! ## RNG contract
//!
//! The AI arm: first the id-6 Grass pitch roll (`Next(-30, 31)`,
//! `LegacySoundPlayer.cs:714`, before the dust burst — c18583), then per
//! dust the `NewDust` internals and ONE POST-spawn `NextFloat` (`:28206`),
//! ×8, first tick only (the soundDelay latch) — the e3 emitter's draw
//! order, no longer a bare 8-float census. The Kill
//! hook draws NOTHING at the machine (the cue is draw-free); its 15
//! `NextFloat` + internals ride the g65 death drain. Both on the
//! `UpdateProjectiles` stream, in the C#'s order.
#![allow(dead_code)] // 227 row + aiStyle-43 arm landed (H2-7); leaf_shot_kill pending

use crate::projectile::{Projectile, get_lerp_value};
use tr_core::loot::DropRng;
use tr_core::particles::{Color, DustPool, DustRng, SpawnCtx};
use tr_core::World;

/// `ProjectileID.CrystalLeafShot` (`ProjectileID.cs:906`).
pub const CRYSTAL_LEAF_SHOT: u16 = 227;

/// The `SetDefaults` row (`Projectile.cs:3158-3170`):
/// (width, height, timeLeft, penetrate, extraUpdates).
pub const SHOT_DEFAULTS: (f32, f32, i32, i32, u32) = (14.0, 14.0, 180, 1, 180);

/// The pool's [`DustRng`] over the pass's [`DropRng`] stream (the W4-e3
/// `ProjDustRng` bundle, `projectile_dust.rs:47-59` — merger keep-one):
/// `Next(max)` is `Next(0, max)` (`UnifiedRandom.cs:136-139`).
struct LeafDustRng<'a>(&'a mut dyn DropRng);

impl DustRng for LeafDustRng<'_> {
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

/// `:28198-28207` — the 227's first-tick 8× dust-157 burst: the W4-e3
/// STAGED emitter `style43_crystal_leaf_burst_227`
/// (`projectile_dust.rs:1707`, research/231 row 1) ACTIVATED — body
/// verbatim (merger keep-one with e3's copy; this lane's machine is its
/// only caller). Per dust: internals, `noGravity`, vel×3, scale 1.5, then
/// the POST-spawn `vel += base.vel * NextFloat()`. Sentinel behaviour is
/// the pool's (post-writes land on slot 6000, `Dust.cs:79`). The caller
/// owns the soundDelay latch.
pub(crate) fn crystal_leaf_burst_227(
    p: &Projectile,
    world: &World,
    dust: &mut DustPool,
    rng: &mut dyn DropRng,
    ctx: &SpawnCtx,
) {
    for _ in 0..8 {
        let idx = dust.new_dust(
            &mut LeafDustRng(rng),
            ctx,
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
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 3.0;
        d.scale = 1.5;
        d.velocity += p.vel * rng.next_float();
    }
}

/// XNA `Color.Lerp` (`Color.cs`): per-channel float lerp, `(byte)`
/// truncation — NOT banker's rounding (the `ui::color` module doc).
fn lerp_byte(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t) as u8
}

fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [lerp_byte(a[0], b[0], t), lerp_byte(a[1], b[1], t), lerp_byte(a[2], b[2], t)]
}

/// The hue chain (`Projectile.cs:28209-28213` + `:28224`): the shot's
/// rainbow colour and its `UniqueInfoPiece` byte. `Main.hslToRgb` /
/// `Main.rgbToHsl` are the ported `ui::color` pair (banker's-rounded bytes
/// out, float hue back); `Utils.Remap` is the clamped `GetLerpValue` ramp.
pub fn leaf_shot_hue(time_left: i32) -> (u8, [u8; 3]) {
    // `:28210` — the double-mod wrap keeps the hue in [0, 1).
    let num320 = (((1.0 - time_left as f32 / 180.0) * -6.0 * 0.85 + 0.33) % 1.0 + 1.0) % 1.0;
    // `:28211-28212` — hsl → the Red lerp over the 0.33..0.7 remap.
    let base = crate::ui::color::hsl_to_rgb(num320 as f64, 1.0, 0.5, 255);
    let red_t = get_lerp_value(0.33, 0.7, num320);
    let mut value = lerp_rgb([base[0], base[1], base[2]], [255, 0, 0], red_t);
    // `:28213` — the LimeGreen→Gold 0.3 blend, weighted by value.R / 255.
    let lime_gold = lerp_rgb([50, 205, 50], [255, 215, 0], 0.3);
    value = lerp_rgb(value, lime_gold, value[0] as f32 / 255.0);
    // `:28224` — `(byte)(Main.rgbToHsl(value).X * 255f)`.
    let (h, _, _) = crate::ui::color::rgb_to_hsl([value[0], value[1], value[2], 255]);
    ((h as f32 * 255.0) as u8, value)
}

/// `AI()`'s aiStyle-43 arm (`Projectile.cs:28191-28228`), verbatim.
/// `local_owner` is `Main.myPlayer`; the particle request's bodies are the
/// documented render skip — the latch + the hue stay, and its synchronous
/// `Lighting.AddLight` rides `wants_ai_light`. The dust burst is
/// the activated e3 emitter ([`crystal_leaf_burst_227`]).
#[allow(clippy::too_many_arguments)]
pub fn leaf_shot_step(
    p: &mut Projectile,
    world: &World,
    dust: &mut DustPool,
    rng: &mut dyn DropRng,
    ctx: &SpawnCtx,
    local_owner: u8,
) {
    // `:28193` — the velocity-facing spin (+π: the sheet faces down-left):
    // `rotation = (float)Math.Atan2(velocity.Y, velocity.X) + 3.14f` — the
    // double atan2 cast to f32, then the f32 add.
    p.rot = (p.vel.y as f64).atan2(p.vel.x as f64) as f32 + 3.14;
    // `:28194-28207` — the one-shot cue (the −1 latch never re-arms: the
    // generic decrement only runs while positive, `:16778-16780`).
    if p.sound_delay == 0 && p.kind == CRYSTAL_LEAF_SHOT {
        p.sound_delay = -1;
        // `:28197` — `SoundEngine.PlaySound(6, (int)base.position.X,
        // (int)base.position.Y)`: the int overload truncates the position
        // (a07-098) and draws NOTHING; case 6's one pitch roll
        // (`LegacySoundPlayer.cs:714`, `Next(-30, 31)`) runs INLINE before
        // the 8× dust burst below (c18583) and rides the queue's
        // `pitch_offset` term with the style-2 pre-rolled marker (the
        // drain's `id == 6` arm, `world_sim/projectiles.rs`).
        let pitch_roll = rng.next_range(-30, 31);
        p.wants_sound = Some((
            6,
            2,
            (p.pos.x as i32) as f32,
            (p.pos.y as i32) as f32,
            pitch_roll as f32,
            1.0,
        ));
        // `:28198-28207` — the 8× dust-157 burst, pool internals + the
        // POST-spawn NextFloat blend (the e3 emitter, activated).
        crystal_leaf_burst_227(p, world, dust, rng, ctx);
    }
    // `:28214-28227` — the localAI[0] velocity accumulator: every sub-step
    // adds `velocity.Length()`, and at ≥ 12f it resets and (local owner
    // only) refreshes the ChlorophyteLeafCrystalShot request. The whole
    // block is owner-gated in the C#.
    if p.owner == local_owner {
        p.local_ai[0] += p.vel.length();
        if p.local_ai[0] >= 12.0 {
            p.local_ai[0] = 0.0;
            // `:28220-28225` — `ParticleOrchestrator.RequestParticleSpawn`
            // runs synchronously in SP; `Spawn_LeafCrystalShot` calls
            // `Lighting.AddLight(settings.PositionInWorld, new Vector3(0.05f,
            // 0.2f, 0.1f) * 1.5f)` (`ParticleOrchestrator.cs:3151`) at the
            // Centre tile (`AddLight(Vector2, …)` truncates `position / 16f`,
            // `Lighting.cs`). The particle bodies stay the render skip; the
            // glow queues on `wants_ai_light` (a07-096).
            let cx = p.pos.x + p.w * 0.5;
            let cy = p.pos.y + p.h * 0.5;
            p.wants_ai_light = Some((
                (cx / 16.0) as i32,
                (cy / 16.0) as i32,
                [0.05f32 * 1.5, 0.2f32 * 1.5, 0.1f32 * 1.5],
            ));
            // `:28224` — `UniqueInfoPiece = (byte)(rgbToHsl(value).X * 255f)`
            // is the skipped particle's hue payload (draw-side read).
            let _ = leaf_shot_hue(p.time_left);
        }
    }
}

/// `Kill()`'s type-227 hook (`Projectile.cs:76033-76044`): the sound-6 int
/// play (draw-free) — the same `(6, 1, …)` cue the AI arm queues; the
/// drain's `id == 6` arm plays Grass (`LegacySoundPlayer.cs:706-716`). The
/// 15× dust-157 bodies + their POST-spawn
/// `NextFloat` blends (`:76038-76042`) are W4-g65's death drain
/// (`projectile_death_dust.rs`'s 227 arm — snapshot→drain on the live
/// `UpdateProjectiles` stream); the g65 body-lane supersedes this hook's
/// former 15-float census, exactly like the AI burst's e3 supersede.
pub fn leaf_shot_kill(p: &mut Projectile) {
    // `:76035` — `SoundEngine.PlaySound(6, (int)position.X, (int)position.Y)`:
    // the int overload truncates the position (a07-098).
    p.wants_sound = Some((
        6,
        1,
        (p.pos.x as i32) as f32,
        (p.pos.y as i32) as f32,
        0.0,
        1.0,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use tr_core::UnifiedRandom;

    fn shot(vel: Vec2) -> Projectile {
        Projectile {
            active: true,
            kind: CRYSTAL_LEAF_SHOT,
            owner: 0,
            vel,
            w: SHOT_DEFAULTS.0,
            h: SHOT_DEFAULTS.1,
            time_left: SHOT_DEFAULTS.2,
            penetrate: SHOT_DEFAULTS.3,
            extra_updates: SHOT_DEFAULTS.4,
            tile_collide: false,
            ..Default::default()
        }
    }

    fn ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1280.0, 720.0),
            max_dust_to_draw: 6000,
        }
    }

    fn world() -> World {
        World::new("test".into(), 64, 64)
    }

    /// `:28193` — the rotation faces the velocity + π.
    #[test]
    fn w4_d5_s43_the_rotation_faces_the_velocity_plus_pi() {
        let (w, c) = (world(), ctx());
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(43);
        let mut p = shot(Vec2::new(12.0, 0.0));
        leaf_shot_step(&mut p, &w, &mut dust, &mut rng, &c, 0);
        assert!((p.rot - 3.14).abs() < 1e-5, "atan2(0,12)=0 → 3.14");
        let mut p = shot(Vec2::new(0.0, -12.0));
        leaf_shot_step(&mut p, &w, &mut dust, &mut rng, &c, 0);
        assert!((p.rot - (3.14 - std::f32::consts::FRAC_PI_2)).abs() < 1e-5);
        // c1971 — `(float)Math.Atan2(4.0, 3.0) + 3.14f` (double atan2 cast).
        let want = (4.0f64).atan2(3.0f64) as f32 + 3.14;
        let mut p = shot(Vec2::new(3.0, 4.0));
        leaf_shot_step(&mut p, &w, &mut dust, &mut rng, &c, 0);
        assert_eq!(p.rot.to_bits(), want.to_bits(), "double atan2 cast to f32");
    }

    /// `:28194-28207` — the first tick latches soundDelay −1, queues the
    /// id-6 cue and emits EXACTLY 8 dust-157 bodies through the pool
    /// (noGravity, scale 1.5); later ticks emit nothing. The draw-mirror
    /// witness below pins the stream position.
    #[test]
    fn w4_d5_s43_the_first_tick_emits_eight_bodies_once() {
        let (w, c) = (world(), ctx());
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(43);
        let mut p = shot(Vec2::new(12.0, 0.0));
        leaf_shot_step(&mut p, &w, &mut dust, &mut rng, &c, 0);
        assert_eq!(p.sound_delay, -1);
        // c18583 — the id-6 case-6 pitch roll (`Next(-30, 31)`,
        // `LegacySoundPlayer.cs:714`) is drawn inline BEFORE the burst and
        // rides the queue's `pitch_offset` term with the style-2 marker.
        let mut probe = UnifiedRandom::new(43);
        let pitch = probe.next_range(-30, 31);
        assert_eq!(
            p.wants_sound,
            Some((6, 2, (p.pos.x as i32) as f32, (p.pos.y as i32) as f32, pitch as f32, 1.0))
        );
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 8);
        for d in &active {
            assert_eq!(d.dust_type, 157);
            assert!(d.no_gravity);
            assert_eq!(d.scale, 1.5);
        }
        for _ in 0..20 {
            leaf_shot_step(&mut p, &w, &mut dust, &mut rng, &c, 0);
        }
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 8, "no further bursts");
    }

    /// The activated emitter's draw order (research/231's activation
    /// contract): per dust, the verbatim `NewDust` internals FIRST, then
    /// the post-writes with the POST-spawn `NextFloat` blend — mirrored
    /// body-for-body against a direct `DustPool::new_dust` loop on a
    /// cloned stream; the streams re-align afterwards. WRITTEN NOT RUN.
    #[test]
    fn w4_d5_s43_the_burst_mirrors_the_pool_internals_and_post_float() {
        let (w, c) = (world(), ctx());
        let p = shot(Vec2::new(12.0, -5.0));
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(43);
        crystal_leaf_burst_227(&p, &w, &mut dust, &mut rng, &c);
        let mut mpool = DustPool::new();
        let mut mirror = UnifiedRandom::new(43);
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
        for i in 0..8 {
            assert_eq!(dust.slot(i).dust_type, 157);
            assert_eq!(dust.slot(i).position, mpool.slot(i).position);
            assert_eq!(dust.slot(i).velocity, mpool.slot(i).velocity);
            assert_eq!(dust.slot(i).scale, mpool.slot(i).scale);
        }
        assert_eq!(rng.next_range(0, 1000), mirror.next_range(0, 1000), "stream re-aligned");
    }

    /// c18583 — `Projectile.cs:28197` (`SoundEngine.PlaySound(6, (int)X,
    /// (int)Y)`) precedes the 8× dust loop (`:28198-28207`): case 6's pitch
    /// roll (`LegacySoundPlayer.cs:714`, `Next(-30, 31)`) is drawn INLINE
    /// first, so the first tick's stream is [pitch, 8× (NewDust internals +
    /// POST-spawn NextFloat)].
    #[test]
    fn w4_d5_s43_the_first_tick_draws_the_grass_pitch_before_the_burst() {
        let (w, c) = (world(), ctx());
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(43);
        let mut p = shot(Vec2::new(12.0, 0.0));
        leaf_shot_step(&mut p, &w, &mut dust, &mut rng, &c, 0);
        // Oracle: the pitch first, then the burst's draw-for-draw mirror.
        let mut oracle = UnifiedRandom::new(43);
        let pitch = oracle.next_range(-30, 31);
        assert_eq!(
            p.wants_sound,
            Some((6, 2, (p.pos.x as i32) as f32, (p.pos.y as i32) as f32, pitch as f32, 1.0))
        );
        let mut mpool = DustPool::new();
        for _ in 0..8 {
            let idx = mpool.new_dust(
                &mut oracle, &c, &w, p.pos, 14, 14, 157,
                0.0, 0.0, 0, Color::default(), 1.0,
            );
            let md = mpool.slot_mut(idx);
            md.no_gravity = true;
            md.velocity *= 3.0;
            md.scale = 1.5;
            md.velocity += p.vel * oracle.next_float();
        }
        for i in 0..8 {
            assert_eq!(dust.slot(i).position, mpool.slot(i).position, "dust {i} position");
            assert_eq!(dust.slot(i).velocity, mpool.slot(i).velocity, "dust {i} velocity");
        }
        assert_eq!(rng.next_range(0, 1000), oracle.next_range(0, 1000), "stream re-aligned");
    }

    /// `:28214-28227` — the localAI[0] accumulator: `velocity.Length()`
    /// every sub-step, the request at ≥ 12 (a speed-2 shot refreshes every
    /// 6 steps). The C# has no `frameCounter` write in this arm.
    #[test]
    fn w4_d5_s43_the_local_ai_accumulator_fires_at_twelve() {
        let (w, c) = (world(), ctx());
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(1);
        let mut p = shot(Vec2::new(2.0, 0.0));
        p.sound_delay = -1; // silence the cue's burst
        let mut fires = 0;
        for tick in 0..12 {
            leaf_shot_step(&mut p, &w, &mut dust, &mut rng, &c, 0);
            assert_eq!(p.frame_counter, 0, "the arm never touches frameCounter @{tick}");
            if p.local_ai[0] == 0.0 {
                fires += 1;
            } else {
                // Partial accumulation: 2, 4, 6, 8, 10 (then the 6th fires).
                assert_eq!(p.local_ai[0], 2.0 * ((tick % 6) + 1) as f32, "partial @{tick}");
            }
        }
        assert_eq!(fires, 2, "12 steps of speed 2 = two refreshes");
        // `:28214` — the accumulator is inside `owner == Main.myPlayer`: a
        // foreign-owned shot neither accumulates nor resets.
        let mut q = shot(Vec2::new(12.0, 0.0));
        q.sound_delay = -1;
        q.owner = 7;
        for _ in 0..4 {
            leaf_shot_step(&mut q, &w, &mut dust, &mut rng, &c, 0);
        }
        assert_eq!(q.local_ai[0], 0.0, "non-owner keeps localAI[0] untouched");
    }

    /// `:28209-28213` — the hue at spawn (timeLeft 180): num320 = 0.33,
    /// the Red remap is 0, so the colour is hslToRgb(0.33, 1, 0.5) lerped
    /// toward LimeGreen/Gold by its own R/255. The piece byte round-trips
    /// through rgbToHsl.
    #[test]
    fn w4_d5_s43_the_hue_chain_is_byte_exact_at_spawn() {
        let (piece, value) = leaf_shot_hue(180);
        // `:28210` — the exact f32 expression (the `+1 %1` step rounds
        // through 1.33f32, so the hue is 0.33000004, NOT the 0.33 literal;
        // the Red remap is therefore 8.05e-8, not 0, and its per-channel
        // truncation drops G 255 -> 254 before the LimeGreen/Gold blend).
        let num320 = (((1.0f32 - 180.0 / 180.0) * -6.0 * 0.85 + 0.33) % 1.0 + 1.0) % 1.0;
        let base = crate::ui::color::hsl_to_rgb(num320 as f64, 1.0, 0.5, 255);
        assert_eq!(base, [5, 255, 0, 255], "hslToRgb(0.33000004, 1, 0.5)");
        let value0 = lerp_rgb(
            [base[0], base[1], base[2]],
            [255, 0, 0],
            get_lerp_value(0.33, 0.7, num320),
        );
        assert_eq!(value0, [5, 254, 0], "the Red lerp's truncation");
        let lg = lerp_rgb([50, 205, 50], [255, 215, 0], 0.3);
        let want = lerp_rgb(value0, lg, value0[0] as f32 / 255.0);
        assert_eq!(value, want);
        // The literal oracle (XNA `Color.Lerp` truncates per channel).
        assert_eq!(value, [7, 253, 0], "the byte-exact spawn colour");
        let (h, _, _) = crate::ui::color::rgb_to_hsl([want[0], want[1], want[2], 255]);
        assert_eq!(piece, (h as f32 * 255.0) as u8);
    }

    /// The Kill hook queues the id-6 cue and draws NOTHING — the 15×
    /// dust-157 bodies + their NextFloat blends ride the g65 death drain
    /// (`projectile_death_dust.rs`'s 227 arm, `:76033-76044`).
    #[test]
    fn w4_d5_s43_the_kill_hook_queues_the_cue_draw_free() {
        let mut rng = UnifiedRandom::new(5);
        let mut oracle = UnifiedRandom::new(5);
        let mut p = shot(Vec2::new(3.0, 4.0));
        leaf_shot_kill(&mut p);
        assert_eq!(
            p.wants_sound,
            Some((6, 1, (p.pos.x as i32) as f32, (p.pos.y as i32) as f32, 0.0, 1.0))
        );
        assert_eq!(rng.next_float().to_bits(), oracle.next_float().to_bits(), "zero draws");
        assert_eq!(rng.next_range(0, 999), oracle.next_range(0, 999));
    }

    /// a07-098 — the id-6 sound int overload truncates both coordinates
    /// (`Projectile.cs:28197` AI cue, `:76035` Kill cue:
    /// `SoundEngine.PlaySound(6, (int)position.X, (int)position.Y)`).
    #[test]
    fn w4_d5_s43_the_id6_cue_truncates_the_position_to_int() {
        let (w, c) = (world(), ctx());
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(43);
        let mut p = shot(Vec2::new(12.0, 0.0));
        p.pos = Vec2::new(100.9, 50.2);
        leaf_shot_step(&mut p, &w, &mut dust, &mut rng, &c, 0);
        // c18583 — the AI cue carries the inline pre-rolled pitch (style 2).
        let mut probe = UnifiedRandom::new(43);
        let pitch = probe.next_range(-30, 31);
        assert_eq!(p.wants_sound, Some((6, 2, 100.0, 50.0, pitch as f32, 1.0)));
        assert_eq!(p.sound_delay, -1);
        // Negative truncation is toward zero on both sides (`(int)-3.7f == -3`).
        p.pos = Vec2::new(-3.7, 9.99);
        leaf_shot_kill(&mut p);
        assert_eq!(p.wants_sound, Some((6, 1, -3.0, 9.0, 0.0, 1.0)));
    }

    /// a07-096 — the synchronous `ParticleOrchestrator.RequestParticleSpawn`
    /// body adds `Lighting.AddLight(PositionInWorld, (0.05, 0.2, 0.1) * 1.5)`
    /// (`ParticleOrchestrator.cs:3151`) on every `localAI[0] >= 12` reset
    /// (`Projectile.cs:28217-28225`); the tile is the truncated `Center / 16`
    /// (`Lighting.cs` AddLight(Vector2, …)). The accumulator is local-owner
    /// gated (`:28214`).
    #[test]
    fn w4_d5_s43_the_reset_queues_the_leaf_crystal_light() {
        let (w, c) = (world(), ctx());
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(43);
        let mut p = shot(Vec2::new(2.0, 0.0));
        p.sound_delay = -1; // silence the cue's burst
        p.pos = Vec2::new(100.5, 50.25);
        for step in 0..5 {
            leaf_shot_step(&mut p, &w, &mut dust, &mut rng, &c, 0);
            assert!(p.wants_ai_light.is_none(), "no reset before 12 @{step}");
        }
        leaf_shot_step(&mut p, &w, &mut dust, &mut rng, &c, 0);
        assert_eq!(p.local_ai[0], 0.0);
        // Centre = (107.5, 57.25) → (6.71875, 3.578125) → tiles (6, 3).
        assert_eq!(
            p.wants_ai_light,
            Some((6, 3, [0.05f32 * 1.5, 0.2f32 * 1.5, 0.1f32 * 1.5]))
        );
        // `:28214` — a foreign-owned shot never reaches the request.
        let mut q = shot(Vec2::new(12.0, 0.0));
        q.sound_delay = -1;
        q.owner = 7;
        leaf_shot_step(&mut q, &w, &mut dust, &mut rng, &c, 0);
        assert!(q.wants_ai_light.is_none(), "owner gated");
    }
}
