//! W4-d5 (aiStyle-49) — the Bunny Cannon's ExplosiveBunny (281):
//! `Projectile.AI`'s `else if (this.aiStyle == 49)` block
//! (`Projectile.cs:28583-28671`), its `HandleMovement` collision arm
//! (`:18850-18878`) and its `Kill()` hook (`:77341-77404`), ported 1:1 as
//! PURE machines (code-only mode: no compiler/tests were run on this
//! branch; the witness tests below are written, not executed).
//!
//! ## Census (research/156 row 49, finding F2 — was 26d, registry §3)
//!
//! ONE vanilla member: ExplosiveBunny 281 (`ProjectileID.cs:1014`,
//! `SetDefaults` `Projectile.cs:3710-3721`: 28×28, friendly, `alpha = 255`,
//! `timeLeft = 600`, the id-static immunity pair (true, 10),
//! `penetrate = -1`). The port carries the `CANNON_BUNNY` const
//! (`projectile/data.rs:1164`, anchors the `BunnyCannonCanFire` scan) and
//! is wired: the 281 `proj_data` row lives at `projectile/data.rs:7743`
//! and aiStyle 49 dispatches `bunny_step_with_dust` (`projectile.rs`, the
//! `UpdateProjectiles` aiStyle-49 arm). The `ai_style2` `162 | 281` ladder
//! (projectile.rs:2658) mirrors the C#'s DEAD `AI_002` type-281 branch
//! (`:23488-23541`): 281 rides aiStyle 49, so `AI_002` never runs for it
//! in C# either — faithful mirror, kept. The live paths now exist as the
//! pool's own copies: `Projectile::bunny_move` (`projectile.rs`, the
//! blocked-move release arm, `:18850-18879`) and
//! `ProjectilePool::bunny_kill_tail` (`projectile.rs`, the death resize +
//! `Damage()` + cues, `:77341-77404`); the two fns here stay the
//! witness-pinned reference bodies (they draw the same stream).
//!
//! ## The AI machine (verbatim, `:28583-28671`)
//!
//! * `ai[0] == -2` → `hostile = true`, Kill, return; `ai[0] == -3` → Kill,
//!   return (the released-bunny corpse states).
//! * `soundDelay == 0` → re-arm 3000, play Item14 (the fuse hiss loop).
//! * `ai[0] >= 0` — the flight: direction from the X sign (0 keeps),
//!   spriteDirection = direction, `ai[0]++`,
//!   `rotation += vel.X * 0.05 + direction * 0.05`; at `ai[0] >= 18`
//!   gravity `vy += 0.28`, `vx *= 0.99`; the Y cap is a DOUBLE compare
//!   (`(double)vy > 15.9` → `vy = 15.9f`); `!(ai[0] > 2)` returns; alpha 0;
//!   at `ai[0] == 3` the fuse-spark burst (10× dust 31 + 5×2 dust 6 — no
//!   call-site draws — and ONE gore `Next(61,64)` + its two internal
//!   kicks).
//! * `ai[0] == -1` — the rest: rotation 0, `vx *= 0.95`, `vy += 0.2`.
//!
//! ## The movement arm (verbatim, `:18850-18878`)
//!
//! On a blocked move: `flag15 = |vx| + |vy| < 2 || ai[0] == -1`, forced
//! false at −2/−3. flag15 + local owner → `NPC.ReleaseNPC(Style:
//! (vx > 0 ? 1 : 2) + 2, x: (int)Center.X, y: (int)Bottom.Y − 4, Type: 614)`
//! + `ai[0] = -3` + netUpdate. Else the 0.5× per-axis bounce against
//! `lastVelocity`.
//!
//! ## The Kill hook (verbatim, `:77341-77404`)
//!
//! `ai[0] != -3` only: sound 4 (int overload, style 1), gore 76 + 77 (each
//! TWO call-site `Next(-20,21) * 0.2` velocity draws, X then Y, + the two
//! NewGore internal kicks — Y `Next(10,31)` then X `Next(-20,21)`,
//! `Gore.cs:1401-1402` — then `velocity -= base.velocity * 0.5`), Item14,
//! 20× dust 31 + 10×2 dust 6 (no call-site draws), 4× gore `Next(61,64)`
//! (+ kicks, ×0.4 velocity, the ±1 cardinal nudges); `damage > 0` → the
//! 128×128 centre-preserving resize, `ai[0] == -2` → hostile, `Damage()`.
//!
//! ## Skips (documented)
//!
//! The gore BODIES here: `bunny_kill`/`bunny_step` are the witness-pinned
//! reference bodies and only keep the draws; the LIVE paths spawn the gores —
//! the tick-3 fuse gore through `projectile_gore_b::ai49_tombstone_landing`
//! (`:28652-28661`) and the Kill gores (76/77 + the 4 corners, `:77346-77388`)
//! through `gore_death_arms`'s 281 arm (`projectile_gore_j`). The ChildSafety
//! replacement draws (`Gore.cs:1408-1414`) are the standing
//! port scope-out (ChildSafety off). The `Damage()` walk is the wiring
//! caller's (the resized box rides the slot; [`BunnyKill`] reports the
//! intent). The two Kill sounds ride the two-slot cue pair — the thud
//! `(4, 1)` on `wants_sound`, `SoundID.Item14` `(2, 14)` on
//! `wants_sound_extra` — and the dispatch drains both into
//! `pending_proj_sounds` in C# order (`projectile.rs`, the aiStyle-197
//! barnacle pair precedent), so neither cue is lost.
//!
//! ## The g65-Kill-309 compose (research/361 §3)
//!
//! The dust BODIES of BOTH 281 blocks are W4-g65/g63's, superseded here
//! (the g65-Kill-309 owed pool, `Kill-remainder-309-distinct-kinds-ALL-
//! 406-Dust.NewDust-sites-ported-or-accounted`, g65 FINAL research/346):
//!
//! * The Kill hook's 20× dust-31 + 10×2 dust-6 (`:77353-77368`) ride
//!   g65's `projectile_death_dust.rs` 281 drain arm (`:3295` at
//!   `b0842907c`) — the SAME 20-draw gore census kept in the SAME order
//!   (g65 keeps the interleaved gore draws per its bible §5; g16's
//!   `tombstone_head_gores`/`corner_gores` bodies are the gore lane's).
//!   This module keeps the cues + the gore-draw census + the resize/Damage
//!   state; at the merge the gore census drops from ONE side only
//!   (research/361's drop-hunk), never both.
//! * The tick-3 fuse spark's 10× dust-31 + 5×2 dust-6 (`:28630-28651`)
//!   ride `projectile_trail_dust.rs::bunny_burst_dust` on the live pool
//!   (wired below). The ONE gore
//!   `Next(61,64)` + kicks (`:28652-28661`) is emitted on the live path by
//!   `projectile_gore_b::ai49_tombstone_landing` (scale 1.5).
#![allow(dead_code)] // `bunny_kill`/`bunny_bounce` are the witness-pinned reference bodies; the live copies are `Projectile::bunny_move` / `ProjectilePool::bunny_kill_tail`

use crate::projectile::Projectile;
use glam::Vec2;
use tr_core::World;
use tr_core::gore::GorePool;
use tr_core::loot::DropRng;
use tr_core::particles::{DustPool, SpawnCtx};

/// `ProjectileID.ExplosiveBunny` (`ProjectileID.cs:1014`).
pub const EXPLOSIVE_BUNNY: u16 = 281;

/// The `SetDefaults` row (`Projectile.cs:3710-3721`):
/// (width, height, timeLeft, penetrate, alpha, idStaticNPCHitCooldown).
pub const BUNNY_DEFAULTS: (f32, f32, i32, i32, i32, i32) = (28.0, 28.0, 600, -1, 255, 10);

/// One `Gore.NewGore` internal-kick pair (`Gore.cs:1401-1402`): Y first
/// (`-= Next(10,31) * 0.1`), then X (`+= Next(-20,21) * 0.1`). The gore
/// body is the documented skip; the kicks stay on the stream.
fn gore_kicks(rng: &mut dyn DropRng) {
    let _ = rng.next_range(10, 31);
    let _ = rng.next_range(-20, 21);
}

/// `AI()`'s aiStyle-49 arm (`Projectile.cs:28583-28671`), verbatim. Test /
/// dust-free entry (the tick-3 burst bodies are skipped; the gore draws stay).
pub fn bunny_step(p: &mut Projectile, rng: &mut dyn DropRng) {
    bunny_step_inner(p, rng, None, None, None, None);
}

/// The LIVE entry: same machine, but the tick-3 fuse spark emits its 10 smoke
/// puffs + 5 ember pairs through the dust pool at the C# point (after the
/// gravity/rotation writes, before the gore draws) through `bunny_burst_dust`
/// — and the ONE `Gore.NewGore` (`:28652-28661`) through the gore
/// pool (`projectile_gore_b::ai49_tombstone_landing`, scale 1.5).
pub fn bunny_step_with_dust(
    p: &mut Projectile,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    gore: Option<&mut GorePool>,
) {
    bunny_step_inner(p, rng, Some(dust), Some(ctx), Some(world), gore);
}

fn bunny_step_inner(
    p: &mut Projectile,
    rng: &mut dyn DropRng,
    mut dust: Option<&mut DustPool>,
    ctx: Option<&SpawnCtx>,
    world: Option<&World>,
    mut gore: Option<&mut GorePool>,
) {
    // `:28585-28595` — the corpse states.
    if p.ai[0] == -2.0 {
        p.hostile = true; // `:28587` — C# sets hostile and leaves friendly alone
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return;
    }
    if p.ai[0] == -3.0 {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return;
    }
    // `:28596-28600` — the fuse hiss re-arm.
    if p.sound_delay == 0 {
        p.sound_delay = 3000;
        p.wants_sound = Some((2, 14, p.pos.x, p.pos.y, 0.0, 1.0));
    }
    if p.ai[0] >= 0.0 {
        // `:28601-28611` — the facing latch.
        if p.vel.x > 0.0 {
            p.direction = 1;
        } else if p.vel.x < 0.0 {
            p.direction = -1;
        }
        p.sprite_direction = p.direction;
        // `:28612-28613` — the counter + the signed spin.
        p.ai[0] += 1.0;
        p.rot += p.vel.x * 0.05 + p.direction as f32 * 0.05;
        // `:28614-28618` — the 18-tick gravity.
        if p.ai[0] >= 18.0 {
            p.vel.y += 0.28;
            p.vel.x *= 0.99;
        }
        // `:28619-28622` — the DOUBLE-compare Y cap (15.9f truncates below
        // the 15.9 double, so a capped vy never re-triggers).
        if p.vel.y as f64 > 15.9 {
            p.vel.y = 15.9;
        }
        // `:28623-28626` — the first two ticks stay hidden.
        if !(p.ai[0] > 2.0) {
            return;
        }
        p.alpha = 0;
        // `:28628-28662` — the tick-3 fuse spark: the dust loops' bodies
        // are `projectile_trail_dust::bunny_burst_dust` (wired on the live
        // path, no explicit dust draws exist here);
        // the ONE gore draws Next(61,64) + its kicks (g16's body seam).
        if p.ai[0] == 3.0 {
            // `:28630-28651` — the dust bodies (the live path emits them here;
            // the test path skips them).
            if let (Some(dust), Some(ctx), Some(world)) =
                (dust.as_deref_mut(), ctx, world)
            {
                crate::projectile_trail_dust::bunny_burst_dust(
                    &crate::projectile_trail_dust::TrailSlot::of(p),
                    rng,
                    dust,
                    ctx,
                    world,
                );
            }
            // `:28652-28661` — the ONE gore: `NewGore(position − 10, −10,
            // default, Next(61,64))` (type draw + the two kicks), then
            // `position += velocity * 1.25`, `scale = 1.5`,
            // `velocity += velocity * 0.5`, `velocity *= 0.02`. The live
            // path spawns it through the gore lane's
            // `ai49_tombstone_landing`; the test path (`None` pool) keeps
            // the same three draws without a body.
            if let (Some(g), Some(w)) = (gore.as_deref_mut(), world) {
                crate::projectile_gore_b::ai49_tombstone_landing(p, g, rng, w);
            } else {
                let _ = rng.next_range(61, 64);
                gore_kicks(rng);
            }
        }
    } else if p.ai[0] == -1.0 {
        // `:28665-28670` — the rest branch.
        p.rot = 0.0;
        p.vel.x *= 0.95;
        p.vel.y += 0.2;
    }
}

/// One `NPC.ReleaseNPC` request (`Projectile.cs:18863`): the wiring sim
/// resolves it into the NPC vec (the `wants_mark_spawn` pattern).
#[derive(Clone, Copy, Debug)]
pub struct BunnyRelease {
    /// `(vx > 0 ? 1 : 2) + 2` — the ReleaseNPC style (3 or 4).
    pub style: i32,
    pub x: i32,
    pub y: i32,
    /// `Type: 614` — the vanilla Bunny.
    pub npc_type: u16,
    /// `who: this.owner` — the releasing projectile's owner index (`:18863`).
    pub who: u8,
}

/// `HandleMovement`'s type-281 collision arm (`Projectile.cs:18850-18878`),
/// verbatim. The wiring caller invokes it when the move was blocked, with
/// the pre-collision `lastVelocity`; the free move stays the generic tail.
pub fn bunny_bounce(
    p: &mut Projectile,
    last_vel: Vec2,
    local_owner: u8,
) -> Option<BunnyRelease> {
    // `:18852-18856` — the slow/rest release gate, forced off at −2/−3.
    let mut flag15 = p.vel.x.abs() + p.vel.y.abs() < 2.0 || p.ai[0] == -1.0;
    if p.ai[0] == -2.0 || p.ai[0] == -3.0 {
        flag15 = false;
    }
    if flag15 {
        if p.owner == local_owner {
            // `:18861-18864` — the release + the corpse latch.
            let release = BunnyRelease {
                style: (if p.vel.x > 0.0 { 1 } else { 2 }) + 2,
                x: (p.pos.x + p.w * 0.5) as i32,
                y: (p.pos.y + p.h) as i32 - 4,
                npc_type: 614,
                who: p.owner,
            };
            p.ai[0] = -3.0;
            p.net_update = true;
            return Some(release);
        }
        None
    } else {
        // `:18868-18877` — the 0.5× per-axis bounce.
        if p.vel.x != last_vel.x {
            p.vel.x = (0.0 - last_vel.x) * 0.5;
        }
        if p.vel.y != last_vel.y {
            p.vel.y = (0.0 - last_vel.y) * 0.5;
        }
        None
    }
}

/// One `SoundEngine.PlaySound` request in the `wants_sound` shape —
/// `(sound id, style, x, y, pitchOffset, volumeScale)`.
pub type BunnyCue = (u16, i32, f32, f32, f32, f32);

/// The Kill hook's outcome (`Projectile.cs:77389-77402`): `damage > 0`
/// resized the box to 128×128 (applied to the slot) and ran `Damage()` —
/// the wiring caller owns the damage walk.
#[derive(Clone, Copy, Debug, Default)]
pub struct BunnyKill {
    pub damage: bool,
    /// `:77345` + `:77352` — the C# plays BOTH cues: the int-overload thud
    /// `PlaySound(4, …, Style = 1)` and then `PlaySound(SoundID.Item14, …)`
    /// (`LegacySoundStyle(2, 14)`). They are parked on the two cue slots
    /// (`wants_sound` / `wants_sound_extra`) and replayed here in C# order
    /// as well. `None` slots for the `ai[0] == -3` corpse gate (it plays
    /// nothing).
    pub cues: [Option<BunnyCue>; 2],
}

/// `Kill()`'s type-281 hook (`Projectile.cs:77341-77404`), verbatim. The
/// gore-census slice (the dust internals are `projectile_death_dust.rs`'s
/// 281 arm; the LIVE gores are `gore_death_arms`'s 281 arm): 76 (2
/// call-site + 2 kicks), 77 (same), then 4× (Next(61,64) + 2 kicks) — in
/// that order.
pub fn bunny_kill(p: &mut Projectile, rng: &mut dyn DropRng) -> BunnyKill {
    let mut out = BunnyKill::default();
    if p.ai[0] != -3.0 {
        // `:77345` — the int-overload NPCHit thud (style 1 default).
        let thud: BunnyCue = (4, 1, p.pos.x, p.pos.y, 0.0, 1.0);
        p.wants_sound = Some(thud);
        // `:77346-77349` — gore 76 + 77: the call-site velocity pair
        // (X then Y, `Next(-20,21) * 0.2`), then the internal kicks.
        for _ in 0..2 {
            let _ = rng.next_range(-20, 21);
            let _ = rng.next_range(-20, 21);
            gore_kicks(rng);
        }
        // `:77352` — the explosion blast. The C# plays BOTH (thud at
        // `:77345`, Item14 here); the second slot keeps it alive beside the
        // primary one, and the dispatch drains `wants_sound` then
        // `wants_sound_extra` into `pending_proj_sounds` in that order
        // (`projectile.rs`, the aiStyle-197 pair).
        let blast: BunnyCue = (2, 14, p.pos.x, p.pos.y, 0.0, 1.0);
        p.wants_sound_extra = Some(blast);
        out.cues = [Some(thud), Some(blast)];
        // `:77353-77368` — the dust loops: bodies + internals are the g65
        // drain's 281 arm (research/361 §3, the g65-Kill-309 compose); the
        // loops roll no explicit draws, so nothing stays on this stream.
        // `:77369-77388` — the 4 cardinal gibs.
        for _ in 0..4 {
            let _ = rng.next_range(61, 64);
            gore_kicks(rng);
        }
        // `:77389-77402` — the resize + the Damage intent.
        if p.damage > 0 {
            let cx = p.pos.x + p.w * 0.5;
            let cy = p.pos.y + p.h * 0.5;
            p.w = 128.0;
            p.h = 128.0;
            p.pos = Vec2::new(cx - 64.0, cy - 64.0);
            if p.ai[0] == -2.0 {
                p.hostile = true; // `:77397` — C# sets hostile and leaves friendly alone
            }
            out.damage = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::UnifiedRandom;

    fn bunny() -> Projectile {
        Projectile {
            active: true,
            kind: EXPLOSIVE_BUNNY,
            owner: 0,
            pos: Vec2::new(1600.0, 800.0),
            vel: Vec2::new(6.0, -4.0),
            w: BUNNY_DEFAULTS.0,
            h: BUNNY_DEFAULTS.1,
            time_left: BUNNY_DEFAULTS.2,
            penetrate: BUNNY_DEFAULTS.3,
            max_penetrate: BUNNY_DEFAULTS.3,
            alpha: BUNNY_DEFAULTS.4,
            damage: 60,
            uses_id_static_immunity: true,
            id_static_hit_cooldown: BUNNY_DEFAULTS.5,
            ..Default::default()
        }
    }

    /// `:28585-28595` — −2 flips hostile and kills; −3 kills silently.
    #[test]
    fn w4_d5_s49_the_corpse_states_kill() {
        let mut rng = UnifiedRandom::new(49);
        let mut p = bunny();
        p.ai[0] = -2.0;
        bunny_step(&mut p, &mut rng);
        assert!(!p.active);
        assert!(p.hostile, "−2 flips hostile (`:28587`)");
        assert!(p.friendly, "the C# never clears friendly");
        let mut p = bunny();
        p.ai[0] = -3.0;
        bunny_step(&mut p, &mut rng);
        assert!(!p.active);
        assert!(p.friendly, "−3 keeps friendly");
    }

    /// `:28596-28626` — the fuse re-arms 3000 once; the first two ticks
    /// keep alpha 255; tick 3 clears alpha and draws EXACTLY 3 (the gore
    /// pick + its two kicks).
    #[test]
    fn w4_d5_s49_the_fuse_spark_draws_three_on_tick_3() {
        let mut rng = UnifiedRandom::new(49);
        let mut oracle = UnifiedRandom::new(49);
        let mut p = bunny();
        for tick in 1..=3 {
            bunny_step(&mut p, &mut rng);
            assert_eq!(p.ai[0], tick as f32);
            if tick < 3 {
                assert_eq!(p.alpha, 255, "hidden @{tick}");
            }
        }
        assert_eq!(p.alpha, 0);
        assert_eq!(p.sound_delay, 3000);
        // The module already spent the three tick-3 draws on `rng`; replay
        // them on the oracle and compare the FOLLOWING stream state — a
        // different count or order desynchronises the LCG and fails here.
        oracle.next_range(61, 64);
        oracle.next_range(10, 31);
        oracle.next_range(-20, 21);
        assert_eq!(rng.next_range(0, 999), oracle.next_range(0, 999), "exactly 3");
        // Ticks 4+ draw nothing.
        for _ in 0..10 {
            bunny_step(&mut p, &mut rng);
        }
        assert_eq!(rng.next_range(0, 999), oracle.next_range(0, 999));
    }

    /// `:28652-28661` — the LIVE tick-3 path spawns the fuse gore: ONE
    /// `NewGore(position − 10/−10, Next(61,64))`, `position += vel*1.25`,
    /// `scale = 1.5`, `velocity += vel*0.5`, `velocity *= 0.02`; the stream
    /// matches the draw-only (`None` pool) path exactly.
    #[test]
    fn w4_d5_s49_the_live_tick_3_spawns_the_fuse_gore() {
        let w = World::new("t".into(), 200, 120);
        let ctx = SpawnCtx {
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
        let mut rng = UnifiedRandom::new(49);
        let mut p = bunny();
        let mut dust = DustPool::new();
        let mut gore = GorePool::new();
        for _ in 0..3 {
            bunny_step_with_dust(&mut p, &mut rng, &mut dust, &ctx, &w, Some(&mut gore));
        }
        let g = gore.slot(0);
        assert!(g.active, "the tick-3 gore spawned");
        assert!((61..64).contains(&g.gore_type), "type Next(61,64)");
        assert_eq!(g.scale, 1.5);
        // bunny(): pos (1600, 800), vel (6, -4); no gravity before ai[0] 18.
        assert_eq!(
            g.position,
            Vec2::new(1590.0, 790.0) + Vec2::new(6.0, -4.0) * 1.25
        );
        // The live tick-3 path also emits the 10 smoke puffs (dust 31) + 5
        // ember pairs (dust 6) through `bunny_burst_dust` BEFORE the gore
        // (`Projectile.cs:28630-28651` then `:28652-28661`): each `NewDust`
        // rolls 6 draws on the passed stream (pos x/y `Next(24)` for the 28x28
        // box, velocity x/y `Next(-20,21)`, frame `Next(3)`, scale
        // `Next(-20,21)`) and the type-6 tweak adds its `Next(-10,6)`
        // (`Dust.cs:221-259`); then the gore type `Next(61,64)` + its two
        // `Gore.NewGore` kicks (`Next(10,31)`, `Next(-20,21)`).
        let mut oracle = UnifiedRandom::new(49);
        for _ in 0..10 {
            oracle.next_range(0, 24);
            oracle.next_range(0, 24);
            oracle.next_range(-20, 21);
            oracle.next_range(-20, 21);
            oracle.next_range(0, 3);
            oracle.next_range(-20, 21);
        }
        for _ in 0..10 {
            oracle.next_range(0, 24);
            oracle.next_range(0, 24);
            oracle.next_range(-20, 21);
            oracle.next_range(-20, 21);
            oracle.next_range(0, 3);
            oracle.next_range(-20, 21);
            oracle.next_range(-10, 6);
        }
        oracle.next_range(61, 64);
        oracle.next_range(10, 31);
        oracle.next_range(-20, 21);
        assert_eq!(
            rng.next_range(0, 999),
            oracle.next_range(0, 999),
            "130 dust draws + 3 gore draws on the live tick-3 path"
        );
    }

    /// `:28614-28622` — the 18-tick gravity and the DOUBLE-compare cap:
    /// vy 15.9f (15.899999618…) does NOT exceed the 15.9 double, so a
    /// capped vy stays; 15.95 caps to 15.9f.
    #[test]
    fn w4_d5_s49_the_gravity_and_the_double_cap() {
        let mut rng = UnifiedRandom::new(1);
        let mut p = bunny();
        p.ai[0] = 17.0; // becomes 18 → gravity fires
        p.vel = Vec2::new(10.0, 0.0);
        bunny_step(&mut p, &mut rng);
        assert!((p.vel.y - 0.28).abs() < 1e-6);
        assert!((p.vel.x - 9.9).abs() < 1e-5);
        p.ai[0] = 20.0;
        p.vel.y = 15.9;
        bunny_step(&mut p, &mut rng);
        // 15.9f + 0.28 = 16.18 > 15.9 → capped to 15.9f.
        assert_eq!(p.vel.y, 15.9);
        p.vel.y = 15.9; // the f32 truncation is BELOW the double 15.9
        p.ai[0] = 10.0; // no gravity this tick
        bunny_step(&mut p, &mut rng);
        assert_eq!(p.vel.y, 15.9, "the capped value never re-triggers");
    }

    /// `:28665-28670` — the −1 rest: rotation 0, vx ×0.95, vy +0.2.
    #[test]
    fn w4_d5_s49_the_rest_branch_damps() {
        let mut rng = UnifiedRandom::new(2);
        let mut p = bunny();
        p.ai[0] = -1.0;
        p.rot = 2.0;
        p.vel = Vec2::new(4.0, 1.0);
        bunny_step(&mut p, &mut rng);
        assert_eq!(p.rot, 0.0);
        assert!((p.vel.x - 3.8).abs() < 1e-6);
        assert!((p.vel.y - 1.2).abs() < 1e-6);
    }

    /// `:18852-18864` — a slow bunny releases NPC 614 (style 3 right /
    /// 4 left) at (int Centre.X, int Bottom.Y − 4) and latches −3.
    #[test]
    fn w4_d5_s49_the_slow_bunny_releases() {
        let mut p = bunny();
        p.vel = Vec2::new(1.0, 0.5); // |1| + |0.5| < 2
        let r = bunny_bounce(&mut p, Vec2::new(6.0, -4.0), 0).expect("releases");
        assert_eq!(r.style, 3, "vx > 0 → 1 + 2");
        assert_eq!(r.npc_type, 614);
        assert_eq!((r.x, r.y), (1614, 824));
        assert_eq!(p.ai[0], -3.0);
        assert!(p.net_update);
        let mut p = bunny();
        p.vel = Vec2::new(-1.0, 0.5);
        let r = bunny_bounce(&mut p, Vec2::new(-6.0, -4.0), 0).expect("releases");
        assert_eq!(r.style, 4, "vx <= 0 → 2 + 2");
    }

    /// `:18868-18877` — a fast bunny bounces at 0.5× per changed axis;
    /// the −2/−3 states force the bounce even when slow.
    #[test]
    fn w4_d5_s49_the_fast_bunny_bounces_half() {
        let mut p = bunny(); // |6| + |−4| = 10 ≥ 2
        let last = Vec2::new(6.0, -4.0);
        p.vel = Vec2::new(0.0, -4.0); // the X axis was blocked
        assert!(bunny_bounce(&mut p, last, 0).is_none());
        assert_eq!(p.vel.x, -3.0, "−lastX × 0.5");
        assert_eq!(p.vel.y, -4.0, "the unchanged Y keeps");
        let mut p = bunny();
        p.ai[0] = -3.0;
        p.vel = Vec2::new(0.0, 0.5); // slow, but −3 forces the bounce
        assert!(bunny_bounce(&mut p, Vec2::new(0.5, 0.5), 0).is_none());
        assert_eq!(p.vel.x, -0.25);
    }

    /// `:77341-77402` — the gore-census slice of the Kill hook: 20 explicit
    /// gore `Next` calls in order (76: 2+2, 77: 2+2, 4× gib: 1+2), resizes to
    /// 128×128 about the centre and reports the Damage intent; −3 draws
    /// NOTHING. The `Dust.NewDust` internals between the head gores and the
    /// gibs (20× dust-31 + 10×2 dust-6, `:77353-77368`) are replayed by
    /// `projectile_death_dust.rs`'s 281 arm, not here.
    #[test]
    fn w4_d5_s49_the_kill_hook_draws_twenty_and_resizes() {
        let mut rng = UnifiedRandom::new(7);
        let mut oracle = UnifiedRandom::new(7);
        let mut p = bunny();
        let out = bunny_kill(&mut p, &mut rng);
        assert!(out.damage);
        assert_eq!((p.w, p.h), (128.0, 128.0));
        assert_eq!(p.pos, Vec2::new(1614.0 - 64.0, 814.0 - 64.0));
        let want: [(i32, i32); 20] = [
            (-20, 21), (-20, 21), (10, 31), (-20, 21), // gore 76
            (-20, 21), (-20, 21), (10, 31), (-20, 21), // gore 77
            (61, 64), (10, 31), (-20, 21), // gib 1
            (61, 64), (10, 31), (-20, 21), // gib 2
            (61, 64), (10, 31), (-20, 21), // gib 3
            (61, 64), (10, 31), (-20, 21), // gib 4
        ];
        for (lo, hi) in want {
            oracle.next_range(lo, hi);
        }
        assert_eq!(
            rng.next_range(0, 999),
            oracle.next_range(0, 999),
            "20 gore-census draws only"
        );
        // The released corpse (−3) is silent.
        let mut p = bunny();
        p.ai[0] = -3.0;
        let out = bunny_kill(&mut p, &mut rng);
        assert!(!out.damage);
        assert_eq!((p.w, p.h), (28.0, 28.0));
        assert_eq!(rng.next_range(0, 999), oracle.next_range(0, 999));
    }

    /// `:77345` + `:77352` — the Kill hook queues BOTH cues: the
    /// int-overload thud `(4, style 1)` on `wants_sound`, then
    /// `SoundID.Item14` `(2, 14)` on `wants_sound_extra`, so the dispatch
    /// drains (and plays) both in C# order. `BunnyKill::cues` reports the
    /// same pair. The −3 corpse gate queues neither.
    #[test]
    fn w4_d5_s49_the_kill_keeps_both_cues() {
        let mut rng = UnifiedRandom::new(11);
        let mut p = bunny();
        let out = bunny_kill(&mut p, &mut rng);
        assert_eq!(out.cues[0].map(|c| (c.0, c.1)), Some((4, 1)), "the thud");
        assert_eq!(out.cues[1].map(|c| (c.0, c.1)), Some((2, 14)), "Item14");
        // Both cues sit on the pre-resize position (the C# order).
        assert_eq!((out.cues[0].unwrap().2, out.cues[0].unwrap().3), (1600.0, 800.0));
        assert_eq!((out.cues[1].unwrap().2, out.cues[1].unwrap().3), (1600.0, 800.0));
        // The pair rides the two cue slots (the dispatch pushes
        // `wants_sound` then `wants_sound_extra` onto `pending_proj_sounds`).
        assert_eq!(p.wants_sound.map(|r| (r.0, r.1)), Some((4, 1)), "the thud slot");
        assert_eq!(
            p.wants_sound_extra.map(|r| (r.0, r.1)),
            Some((2, 14)),
            "the Item14 slot"
        );
        let mut p = bunny();
        p.ai[0] = -3.0;
        let out = bunny_kill(&mut p, &mut rng);
        assert_eq!(out.cues, [None, None], "−3 plays nothing");
        assert_eq!(p.wants_sound, None);
        assert_eq!(p.wants_sound_extra, None);
    }

    /// The g65-Kill-309 compose (research/361 §3): g65's 281 drain arm
    /// (`projectile_death_dust.rs:3295` @ b0842907c) keeps the SAME 20-draw
    /// gore census this hook keeps — replaying its census shape (2×
    /// [(-20,21),(-20,21),(10,31),(-20,21)] then 4× [(61,64),(10,31),
    /// (-20,21)], the −3 gate drawing nothing) on a cloned stream lands
    /// EXACTLY where `bunny_kill` lands. The dust internals between the
    /// census blocks are g65's pool-side draws (not replayed here); at the
    /// merge the census drops from ONE side only. WRITTEN NOT RUN.
    #[test]
    fn w4_d5_s49_the_g65_compose_census_is_stream_identical() {
        let mut rng = UnifiedRandom::new(7);
        let mut g65 = UnifiedRandom::new(7);
        let mut p = bunny();
        let _ = bunny_kill(&mut p, &mut rng);
        // The g65 arm's kept gore draws, verbatim order (its :3297-3319).
        for _ in 0..2 {
            let _ = g65.next_range(-20, 21);
            let _ = g65.next_range(-20, 21);
            let _ = g65.next_range(10, 31);
            let _ = g65.next_range(-20, 21);
        }
        for _ in 0..4 {
            let _ = g65.next_range(61, 64);
            let _ = g65.next_range(10, 31);
            let _ = g65.next_range(-20, 21);
        }
        assert_eq!(rng.next_range(0, 999), g65.next_range(0, 999), "census-aligned");
        // The −3 gate: neither side draws.
        let mut p = bunny();
        p.ai[0] = -3.0;
        let _ = bunny_kill(&mut p, &mut rng);
        assert_eq!(rng.next_range(0, 999), g65.next_range(0, 999), "−3 inert both sides");
    }
}