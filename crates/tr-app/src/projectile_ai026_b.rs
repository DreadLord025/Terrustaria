//! AI_026 slice B (S1-D-4b-11) — the spinning boss-head pets of the
//! aiStyle-26 mega-family (`Projectile.cs:59077-66045`).
//!
//! # The slice boundary (verified against the C# type dispatch)
//!
//! The task's premise named "boomerangs/discs/paladin hammer" as the
//! higher-id AI_026 types — the decompiled dispatch says otherwise:
//! the boomerangs/discs are aiStyle **3** (`AI_003_Boomerang`,
//! `Projectile.cs:39520`, dispatched at `:23881-23884`; the port's
//! `ai_boomerang` already covers the family) and the Paladin's Hammer is
//! aiStyle **15** (`DefaultToFlail`, `:10809-10818`; the port's
//! `ai_flail`). The ROADMAP's S1-D-4b-8 row was corrected the same way
//! by slice A on 2026-11-18. Every type id appearing in `AI_026`'s body
//! (`:59077-66045`) is a pet, a minion or a Pal summon.
//!
//! Slice A (`task/S1-D-4b-10-melee-a`) claims the 14 early-return flyer
//! pets **175/197/198/199/211/380/774/815/817/886/892/894/901/1046**
//! (the five flight arms `:60096-61079`). This slice takes the two
//! HIGHER-id types with a self-contained early-return arm of their own:
//!
//! * **885** `ProjectileID.SkeletronPet` and
//! * **889** `ProjectileID.SkeletronPrimePet`
//!
//! — the shared boss-head spin arm `:61080-61245`, which returns before
//! the idle/walk/jump/attack machine (`:61246+`). Their `SetDefaults`
//! blocks are the 884-886 (`:8537-8546`) and 889-892 (`:8572-8581`)
//! ranges: 20x20, aiStyle 26, friendly, `penetrate = -1`,
//! `timeLeft *= 5` (3600 → 18000), `netImportant = true`. The keep-alive
//! flags are LIVE in the port: buffs 288/292 grant `pet_flags[885]` /
//! `pet_flags[889]` (`buff_effects_accessory.rs` `PET_BUFF_ARMS`,
//! `Player.cs:11182`/`:11198`).
//!
//! The rest of `AI_026` (the ground pets' idle machine `:61246-66045`,
//! the pygmies/spiders, the Pal summons 1094/1113, the 266 slime
//! minion's hop machine) stays unclaimed — the gate returns `false` for
//! every other kind and the pool's `_ => {}` fall-through keeps them
//! byte-identical.
//!
//! # RNG order (the golden rule)
//!
//! Per tick, in the C#'s evaluation order, the ONLY `Main.rand` draws
//! for these two types are the >2000 px teleport's 12 dusts
//! (`:61127-61134`): each `Dust.NewDust(position, width, height, num82,
//! speedX5, speedY5)` evaluates SpeedX's `NextFloat`, then SpeedY's
//! `NextFloat`, THEN the shared `Dust.NewDust` port (`tr_core::particles::
//! DustPool::new_dust`, `Dust.cs:75-256`): the off-screen cull
//! (`Dust.cs:102-108`, margin `400*(1-dCount)`) returns 6000 BEFORE any
//! internal draw, the pool-pressure bands (`:121-155`) may draw / refuse,
//! and a placed body pays the six default-block internals (`Dust.cs:177-180,
//! 182,197`: `Next(w-4)`, `Next(h-4)`, `Next(-20,21)` twice, `Next(3)`,
//! `Next(-20,21)`) plus — for the 889's dust type 60, in the 59..=65 list —
//! the `Next(-10, 6)` redraw (`Dust.cs:221-223`). So a culled (normally
//! off-screen, >2000 px) teleport costs 24 `NextFloat` draws and spawns
//! nothing; an on-screen one costs 96 (885, type 234) or 108 (889, type 60)
//! and spawns 12 bodies (`:61122-61133`: types 234/60, `noLightEmittance`,
//! `noGravity`).
//! No head rand fires for these types (the pygmy `Next(2, 10)`
//! `:59894` is not this slice); the near/far/spin paths draw nothing.
//!
//! # Documented stand-ins
//!
//! * `Collision.SolidCollision` → [`crate::projectile::box_solid`] (the
//!   5-point approximation, ANALYSIS-documented since M4-PROJ-8).
//! * `Main.myPlayer == owner → netUpdate = true` (`:61137-61140`) →
//!   no-op (single-player port, the pool's standing convention).
//! * The head's `num = 95` override (`:59129-59144`) and the
//!   `flag2`/`flag3` direction band (`:59923-60002`) feed only the idle
//!   machine these types never reach — not ported (slice A's precedent).
//! * The petting flag (`flag9`, `:59093`) is read only by the Pal
//!   summons — not this slice.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::player::Player;
use crate::projectile::{
    Projectile, SKELETRON_PET, SKELETRON_PRIME_PET, box_solid,
};

/// The slice-B type set — the two spinning boss-head pets. The dispatch
/// gate (`projectile.rs`'s `26 =>` arm) routes ONLY these; every other
/// aiStyle-26 kind keeps the pre-existing no-arm fall-through,
/// byte-identical.
pub(crate) const AI_026_B_KINDS: [u16; 2] = [SKELETRON_PET, SKELETRON_PRIME_PET];

/// The owner reads the arm shares — a snapshot of
/// `Main.player[this.owner]` taken once per tick (nothing in the arm
/// writes the player fields, so the C#'s re-reads are equivalent).
struct OwnerView {
    center: Vec2,
    /// `position.Y + height` — the grounded-reset bottom comparison
    /// (`:61096`).
    bottom: f32,
    /// `velocity.Y` — the grounded test (`:61096`).
    vel_y: f32,
    /// `Player.direction` (the port's `facing`).
    dir: i32,
}

impl OwnerView {
    fn capture(p: &Player) -> Self {
        let (cx, cy) = p.center();
        Self {
            center: Vec2::new(cx, cy),
            bottom: p.y + p.height,
            vel_y: p.vy,
            dir: p.facing,
        }
    }
}

/// The dispatch seam: `AI()`'s `else if (this.aiStyle == 26)
/// this.AI_026();` (`Projectile.cs:26703-26706`), gated to the slice-B
/// kinds. Returns `false` for every other kind — the caller keeps its
/// `_ => {}` fall-through, so non-slice routing is byte-identical.
///
/// On a slice-B tick this runs the observable head (the owner-inactive
/// kill `:59079-59083`, the keep-alive pin `:59644-59654`/`:59666-59676`,
/// the `flag11` pin `:59919-59922`), the shared boss-head spin arm
/// (`:61080-61245`), and `UpdatePosition`'s `position += velocity`
/// (`:20460-20466` — the arm sets `tileCollide = false` at `:61084`, so
/// `HandleMovement`'s `:17490` collision half never runs; while wet the
/// `:16775` pre-AI `wetVelocity` capture integrates, the `:17626` drag
/// never rewrites it; A04-0082: the `wet` gate is the fresh post-AI
/// `WetCollision` probe of `projectile_wet::fresh_wet`).
pub(crate) fn ai026_b_tick(
    p: &mut Projectile,
    world: &World,
    player: Option<&mut Player>,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) -> bool {
    if !AI_026_B_KINDS.contains(&p.kind) {
        return false;
    }
    // `:59079-59083` — `if (!Main.player[this.owner].active) { this.active
    // = false; return; }`. The port's `None` player is the unresolved /
    // inactive owner (the `ai_hook` dead-owner precedent).
    let Some(player) = player else {
        p.active = false;
        return true;
    };
    keep_alive(p, player);
    // `:59175` + `:59919-59922` — `flag11 = ai[0] == -1 || -2` pins
    // `timeLeft = 2` (the despawn request the buff pass writes).
    if p.ai[0] == -1.0 || p.ai[0] == -2.0 {
        p.time_left = 2;
    }
    // `:16775` — `Vector2 wetVelocity = velocity;` is captured BEFORE
    // `AI()` (`:16785`), so a wet slot integrates the PRE-AI velocity;
    // `UpdatePosition` reads it at `:20460-20462`. The arm below sets
    // `tileCollide = false` (`:61084`), which closes `HandleMovement`'s
    // `:17490` block — the `:17626-17667` drag never rewrites the capture.
    let wet_capture = p.vel;
    let owner = OwnerView::capture(player);
    boss_head_spin_arm(p, world, &owner, rng, dust, dust_ctx);
    // `UpdatePosition` (`:19878` → `:20454-20467`): the `wet ? wetVelocity :
    // velocity` integrate rides every tick — the arm's early returns leave
    // `AI_026`, not `Update`, so the integration still runs. A04-0082: the
    // `wet` gate is the FRESH post-AI `Collision.WetCollision` probe
    // (`:16807` → `:17025`; `p.wet` is the tick-tail `wet_block` value of
    // the previous move). The wet branch integrates the `:16775` pre-AI
    // capture (the arm clears `tileCollide` at `:61084`, so the `:17626`
    // drag never rewrites it), the dry branch the post-AI velocity
    // (`:20466`).
    let wet_disp = if crate::projectile_wet::fresh_wet(p, world) {
        wet_capture
    } else {
        p.vel
    };
    p.pos += wet_disp;
    true
}

/// The per-type pet keep-alive blocks — the 885 (`:59644-59654`) and the
/// 889 (`:59666-59676`): death clears `petFlagSkeletronPet` /
/// `petFlagSkeletronPrimePet`, then a STANDING flag pins `timeLeft = 2`.
/// The C# reads the flag AFTER the death write, so on the death tick the
/// cleared flag does not pin (the port's `pet_flags` array is indexed by
/// the pet projectile id, `player.rs:4459`).
fn keep_alive(p: &mut Projectile, player: &mut Player) {
    let idx = usize::from(p.kind);
    if player.dead {
        player.pet_flags[idx] = false;
    }
    if player.pet_flags[idx] {
        p.time_left = 2;
    }
}

/// The shared 885/889 arm (`Projectile.cs:61080-61245`) — the hover
/// chase at the `(-30 * direction, -65)` offset (the `dx -= 30 * dir`
/// at `:61090` puts the head BEHIND the owner), the >2000 px teleport
/// with its 12 pooled dusts (2 `NextFloat` + the `Dust.NewDust` internals:
/// 8 draws per 885 dust, 9 per 889 dust, 2 per dust when the off-screen
/// cull refuses), the ±accel steering with the
/// unconditional same-sign double boost, the far spin (frame 6,
/// `rotation += 0.5` wrapped at 2π) and the near walk (the 40-tick
/// `frameCounter` cycle, frames 0-5 at every 5th tick, the 885's
/// `localAI[0]` 0/1/2/1 ladder at counters 10/20/30/40 and the 889's
/// ±3 laser-eye accumulator capped at 100 / floored at 0).
fn boss_head_spin_arm(
    p: &mut Projectile,
    world: &World,
    owner: &OwnerView,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:61082-61095` — the parameter head.
    let mut accel = 0.15f32;
    p.tile_collide = false;
    let range = 150.0f32;
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let mut dx = owner.center.x - center.x;
    let mut dy = owner.center.y - center.y - 65.0;
    dx -= 30.0 * owner.dir as f32;
    let mut dist = (dx * dx + dy * dy).sqrt();
    let mut speed = 8.0f32;
    let raw_dist = dist;
    let teleport = dist > 2000.0;
    // `:61096-61099` — the grounded rise clamp.
    if dist < range
        && owner.vel_y == 0.0
        && p.pos.y + p.h <= owner.bottom
        && !box_solid(world, p.pos, p.w, p.h)
        && p.vel.y < -6.0
    {
        p.vel.y = -6.0;
    }
    // `:61100-61119` — the near damping / the far normalization.
    if dist < 10.0 {
        p.vel *= 0.9;
        if p.vel.length() < 0.5 {
            p.vel = Vec2::ZERO;
        }
        accel = 0.0;
    } else {
        if dist > range {
            accel = 0.2;
            speed = 12.0;
        }
        dist = speed / dist;
        dx *= dist;
        dy *= dist;
    }
    // `:61120-61141` — the teleport: 12 dusts (`:61127-61134`), each SpeedX
    // NextFloat, then SpeedY NextFloat, then the shared `Dust.NewDust`
    // port (`:61131` → `Dust.cs:75-256`): the guards (`:77-101`), the
    // off-screen cull (`:102-108`, margin `400*(1-dCount)`, returns 6000
    // before the internals), the pool scan + pressure bands (`:110-155`),
    // the six default-block internals (`:177-180,182,197`) and the 59..=65
    // `Next(-10, 6)` redraw (`:221-223`, the 889's type 60). The returned
    // slot gets `noLightEmittance` / `noGravity` (`:61132-61133`) — a
    // refusal is the C# `Main.dust[6000]` sentinel write
    // (`Main.cs:1716`), a no-op. Then the center snap and the velocity
    // zero. `netUpdate` (`:61137-61140`) is the single-player no-op.
    if teleport {
        let width = p.w as i32;
        let height = p.h as i32;
        // `:61122-61126` — `int num82 = 234; if (type == 889) num82 = 60;`
        let dust_type: i32 = if p.kind == SKELETRON_PRIME_PET { 60 } else { 234 };
        let mut d = crate::projectile_dust::ProjDust {
            pool: dust,
            ctx: dust_ctx,
            rng,
        };
        for _ in 0..12 {
            let speed_x = 1.0 - d.rng.next_float() * 2.0; // `:61129`
            let speed_y = 1.0 - d.rng.next_float() * 2.0; // `:61130`
            let idx = d.new_dust(
                world,
                p.pos,
                width,
                height,
                dust_type,
                speed_x,
                speed_y,
                0,
                tr_core::particles::Color::default(),
                1.0,
            );
            // `:61132-61133` — the two post-spawn writes.
            let slot = d.pool.slot_mut(idx);
            slot.no_light_emittance = true;
            slot.no_gravity = true;
        }
        p.pos = owner.center - Vec2::new(p.w * 0.5, p.h * 0.5);
        p.vel = Vec2::ZERO;
    }
    // `:61142-61173` — the steering. The same-sign second boost has NO
    // target-sign guard here (unlike the ground machine's `:61578+`) —
    // verbatim.
    if p.vel.x < dx {
        p.vel.x += accel;
        if p.vel.x < 0.0 {
            p.vel.x += accel;
        }
    }
    if p.vel.x > dx {
        p.vel.x -= accel;
        if p.vel.x > 0.0 {
            p.vel.x -= accel;
        }
    }
    if p.vel.y < dy {
        p.vel.y += accel;
        if p.vel.y < 0.0 {
            p.vel.y += accel;
        }
    }
    if p.vel.y > dy {
        p.vel.y -= accel;
        if p.vel.y > 0.0 {
            p.vel.y -= accel;
        }
    }
    // `:61174-61175` — the head faces AGAINST the owner; the sprite
    // faces with them.
    p.direction = -owner.dir;
    p.sprite_direction = -p.direction;
    // `:61176-61199` — the far spin (the test reads the PRE-scale
    // distance `num80`).
    if raw_dist >= range {
        p.rot += 0.5;
        if p.rot > std::f32::consts::PI * 2.0 {
            p.rot -= std::f32::consts::PI * 2.0;
        }
        p.frame = 6;
        p.frame_counter = 0;
        if p.kind == SKELETRON_PET {
            p.local_ai[0] = 0.0;
        }
        if p.kind == SKELETRON_PRIME_PET {
            p.local_ai[0] += 3.0;
            if p.local_ai[0] > 100.0 {
                p.local_ai[0] = 100.0;
            }
        }
        return;
    }
    // `:61200-61204` — the near rotation ease (the `< 0.05` test also
    // zeroes NEGATIVE rotations — verbatim quirk).
    p.rot *= 0.95;
    if p.rot < 0.05 {
        p.rot = 0.0;
    }
    // `:61205-61231` — the walk counter and the per-type accumulators.
    p.frame_counter += 1;
    if p.kind == SKELETRON_PET {
        match p.frame_counter {
            10 => p.local_ai[0] = 0.0,
            20 => p.local_ai[0] = 1.0,
            30 => p.local_ai[0] = 2.0,
            40 => p.local_ai[0] = 1.0,
            _ => {}
        }
    }
    if p.kind == SKELETRON_PRIME_PET {
        p.local_ai[0] -= 3.0;
        if p.local_ai[0] < 0.0 {
            p.local_ai[0] = 0.0;
        }
    }
    // `:61232-61243` — the 5-tick frame step (frames 0-5) and the 40-tick
    // counter wrap.
    if p.frame_counter % 5 == 0 {
        p.frame += 1;
        if p.frame > 5 {
            p.frame = 0;
        }
    }
    if p.frame_counter >= 40 {
        p.frame_counter = 0;
    }
}

#[cfg(test)]
mod tests {
    //! Witness tests-as-code (S1-D-4b-11, code-only mode — written, NOT
    //! run this round). Each pins a C# behaviour with its citation; the
    //! RNG-order witness records the draw sequence on a counting stream.

    use super::*;
    use crate::projectile::{BABY_BIRD, SLIME_MINION, proj_data, proj_frames};

    /// A recording `DropRng` — the draw log pins the C#'s `Main.rand`
    /// order (the golden rule's RNG witness).
    #[derive(Default)]
    struct RecordRng {
        draws: Vec<String>,
    }
    impl DropRng for RecordRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push(format!("range({min},{max})"));
            min
        }
        fn next_float(&mut self) -> f32 {
            self.draws.push("float".into());
            0.5
        }
    }

    /// The culled teleport stream: 12 × two `NextFloat` (`:61129-61130`);
    /// `Dust.NewDust`'s off-screen cull (`Dust.cs:102-108`) returns 6000
    /// before its internals — 24 draws, no body.
    fn teleport_culled_expected() -> Vec<String> {
        let mut out = Vec::with_capacity(24);
        for _ in 0..12 {
            out.push("float".to_string());
            out.push("float".to_string());
        }
        out
    }

    /// The 12-dust teleport stream on the shared `Dust.NewDust` port
    /// (`:61127-61134`): per dust two `NextFloat` (SpeedX then SpeedY), the
    /// six default-block internals (`Dust.cs:177-180,182,197`) and — for
    /// the 889's type 60 — the 59..=65 `Next(-10, 6)` redraw
    /// (`Dust.cs:221-223`): 8 draws × 12 = 96 (885), 9 × 12 = 108 (889).
    fn teleport_expected(width: i32, height: i32, prime: bool) -> Vec<String> {
        let w = width.max(5);
        let h = height.max(5);
        let mut one = vec![
            format!("range(0,{})", w - 4),
            format!("range(0,{})", h - 4),
            "range(-20,21)".to_string(),
            "range(-20,21)".to_string(),
            "range(0,3)".to_string(),
            "range(-20,21)".to_string(),
        ];
        if prime {
            one.push("range(-10,6)".to_string());
        }
        let mut out = Vec::with_capacity(12 * 9);
        for _ in 0..12 {
            out.push("float".to_string());
            out.push("float".to_string());
            out.extend(one.iter().cloned());
        }
        out
    }

    /// The `Dust.NewDust` frame statics (`Dust.cs:102-103`): a screen wide
    /// enough to see the far teleport fixture (x ≈ 2960), the default
    /// 6000-slot budget and no menu/paused/generating guard.
    fn dust_ctx() -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            screen_size: Vec2::new(4000.0, 2000.0),
            max_dust_to_draw: 6000,
            ..Default::default()
        }
    }

    /// A scratch pool + [`dust_ctx`] — the production corridor threads the
    /// live `app.dust` + `spawn_ctx()` (`projectile.rs`'s `update_dust`).
    fn arm_tick(
        p: &mut Projectile,
        w: &World,
        pl: Option<&mut Player>,
        rng: &mut dyn DropRng,
    ) -> bool {
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = dust_ctx();
        ai026_b_tick(p, w, pl, rng, &mut dust, &ctx)
    }

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn owner(w: &World) -> Player {
        let mut p = Player::spawn(w);
        p.x = 500.0;
        p.y = 500.0;
        p.vx = 0.0;
        p.vy = 0.0;
        p.facing = 1;
        p
    }

    fn pet(kind: u16, x: f32, y: f32) -> Projectile {
        let data = proj_data(kind).expect("slice-B row");
        // Field-by-field on `Default` — the struct has private bookkeeping
        // fields (E0451 outside projectile.rs).
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(x, y);
        p.w = data.w;
        p.h = data.h;
        p.friendly = true;
        p.time_left = data.time_left;
        p.penetrate = data.penetrate;
        p.max_penetrate = data.penetrate;
        p.tile_collide = data.tile_collide;
        p
    }

    /// The hover point the arm chases: `playerCenter + (-30 * direction,
    /// -65)` (`:61087-61090` — the `num76 -= 30 * player.direction`
    /// subtracts), as the pet's top-left.
    fn hover_pos(p: &Player, kind: u16) -> Vec2 {
        let (cx, cy) = p.center();
        let d = proj_data(kind).unwrap();
        Vec2::new(cx - 30.0 * p.facing as f32 - d.w * 0.5, cy - 65.0 - d.h * 0.5)
    }

    /// The two rows carry the C# `SetDefaults` slice (`:8537-8546` /
    /// `:8572-8581`): 20x20, aiStyle 26, penetrate -1, timeLeft 18000,
    /// the stock tileCollide, netImportant true, ignoreWater false; the
    /// sheets are 10/11 frames (`Main.cs:8673`/`:8677`).
    #[test]
    fn the_two_rows_carry_the_csharp_set_defaults() {
        for kind in AI_026_B_KINDS {
            let d = proj_data(kind).expect("row");
            assert_eq!((d.w, d.h), (20.0, 20.0), "kind {kind} box");
            assert_eq!(d.ai_style, 26, "kind {kind} aiStyle");
            assert_eq!(d.penetrate, -1, "kind {kind} penetrate");
            assert_eq!(d.time_left, 18000, "kind {kind} timeLeft *= 5");
            assert!(d.tile_collide, "kind {kind} stock tileCollide");
            assert!(!d.minion && !d.sentry, "kind {kind} is a pet");
            assert!(d.net_important, "kind {kind} netImportant");
            assert!(!d.ignore_water, "kind {kind} ignoreWater");
        }
        assert_eq!(proj_frames(SKELETRON_PET), 10);
        assert_eq!(proj_frames(SKELETRON_PRIME_PET), 11);
    }

    /// The gate routes ONLY the two — the 266 slime minion (the rest of
    /// AI_026) and a non-26 kind return false and nothing mutates, RNG
    /// untouched.
    #[test]
    fn the_gate_leaves_non_slice_kinds_byte_identical() {
        let w = world();
        let mut p = owner(&w);
        for kind in [SLIME_MINION, BABY_BIRD] {
            let mut slot = pet(kind, 480.0, 480.0);
            let before = slot.clone();
            let mut rng = RecordRng::default();
            assert!(!arm_tick(&mut slot, &w, Some(&mut p), &mut rng));
            assert_eq!(slot.pos, before.pos);
            assert_eq!(slot.vel, before.vel);
            assert_eq!(slot.time_left, before.time_left);
            assert!(rng.draws.is_empty(), "no rand for a non-slice kind");
        }
    }

    /// `:59079-59083` — an inactive owner kills the pet.
    #[test]
    fn an_absent_owner_kills_the_pet() {
        let w = world();
        let mut slot = pet(SKELETRON_PET, 480.0, 480.0);
        let mut rng = RecordRng::default();
        assert!(arm_tick(&mut slot, &w, None, &mut rng));
        assert!(!slot.active);
    }

    /// `:59644-59654`/`:59666-59676` — a standing flag pins timeLeft = 2;
    /// death clears the flag FIRST, so the death tick does not pin.
    #[test]
    fn the_keep_alive_pins_and_the_death_clears_first() {
        let w = world();
        let mut p = owner(&w);
        let pos = hover_pos(&p, SKELETRON_PET);
        let mut slot = pet(SKELETRON_PET, pos.x, pos.y);
        p.pet_flags[usize::from(SKELETRON_PET)] = true;
        let mut rng = RecordRng::default();
        assert!(arm_tick(&mut slot, &w, Some(&mut p), &mut rng));
        assert_eq!(slot.time_left, 2, "the standing flag pins");
        slot.time_left = 18000;
        p.dead = true;
        assert!(arm_tick(&mut slot, &w, Some(&mut p), &mut rng));
        assert!(!p.pet_flags[usize::from(SKELETRON_PET)], "death clears");
        assert_eq!(slot.time_left, 18000, "the cleared flag does not pin");
    }

    /// `:59919-59922` — `ai[0] == -1 || -2` pins timeLeft = 2.
    #[test]
    fn the_despawn_request_pins_the_lifetime() {
        let w = world();
        let mut p = owner(&w);
        let pos = hover_pos(&p, SKELETRON_PRIME_PET);
        for state in [-1.0f32, -2.0] {
            let mut slot = pet(SKELETRON_PRIME_PET, pos.x, pos.y);
            slot.ai[0] = state;
            let mut rng = RecordRng::default();
            assert!(arm_tick(&mut slot, &w, Some(&mut p), &mut rng));
            assert_eq!(slot.time_left, 2, "ai[0] = {state}");
        }
    }

    /// `:61176-61199` — beyond 150 px the head spins: frame 6, the +0.5
    /// rotation wrapped at 2π, the 885's accumulator reset and the 889's
    /// +3 capped at 100. The early return skips the walk counter.
    #[test]
    fn the_far_head_spins_and_caps_the_laser_accumulator() {
        let w = world();
        let mut p = owner(&w);
        let hover = hover_pos(&p, SKELETRON_PET);
        let mut rng = RecordRng::default();
        let mut s885 = pet(SKELETRON_PET, hover.x + 200.0, hover.y);
        s885.local_ai[0] = 2.0;
        s885.rot = std::f32::consts::PI * 2.0 - 0.1;
        assert!(arm_tick(&mut s885, &w, Some(&mut p), &mut rng));
        assert_eq!(s885.frame, 6);
        assert_eq!(s885.frame_counter, 0);
        assert_eq!(s885.local_ai[0], 0.0, "the 885 resets");
        assert!(
            (s885.rot - (std::f32::consts::PI * 2.0 - 0.1 + 0.5
                - std::f32::consts::PI * 2.0))
                .abs()
                < 1e-4,
            "the spin wraps at 2π"
        );
        let hover = hover_pos(&p, SKELETRON_PRIME_PET);
        let mut s889 = pet(SKELETRON_PRIME_PET, hover.x + 200.0, hover.y);
        s889.local_ai[0] = 99.0;
        assert!(arm_tick(&mut s889, &w, Some(&mut p), &mut rng));
        assert_eq!(s889.local_ai[0], 100.0, "the 889 caps at 100");
        assert!(rng.draws.is_empty(), "the spin draws no rand");
    }

    /// `:61205-61243` — at the hover point the walk runs: the 885's
    /// `localAI[0]` ladder 0/1/2/1 at counters 10/20/30/40, frames 0-5
    /// stepping every 5th tick, the counter wrapping at 40.
    #[test]
    fn the_skeletron_pet_walks_the_forty_tick_cycle() {
        let w = world();
        let mut p = owner(&w);
        let pos = hover_pos(&p, SKELETRON_PET);
        let mut slot = pet(SKELETRON_PET, pos.x, pos.y);
        let mut rng = RecordRng::default();
        let mut ladder = Vec::new();
        for tick in 1..=40 {
            assert!(arm_tick(&mut slot, &w, Some(&mut p), &mut rng));
            // Re-pin the hover point: the arm integrates the (zero)
            // velocity, so the pet stays put — but keep the fixture
            // explicit.
            slot.pos = pos;
            if matches!(tick, 10 | 20 | 30 | 40) {
                ladder.push(slot.local_ai[0]);
            }
            if tick == 5 {
                assert_eq!(slot.frame, 1, "the 5th tick steps the frame");
            }
            if tick == 25 {
                assert_eq!(slot.frame, 5, "frame 5 at tick 25");
            }
            if tick == 30 {
                assert_eq!(slot.frame, 0, "frame 6 wraps to 0 at tick 30");
            }
        }
        assert_eq!(ladder, vec![0.0, 1.0, 2.0, 1.0], "the 0/1/2/1 ladder");
        assert_eq!(slot.frame_counter, 0, "the counter wraps at 40");
        assert_eq!(slot.frame, 2, "frames 1/2 on ticks 35/40");
        assert!(rng.draws.is_empty(), "the walk draws no rand");
    }

    /// `:61224-61231` — the 889's near walk decays the laser accumulator
    /// by 3 per tick, floored at 0.
    #[test]
    fn the_prime_pet_decays_the_laser_accumulator() {
        let w = world();
        let mut p = owner(&w);
        let pos = hover_pos(&p, SKELETRON_PRIME_PET);
        let mut slot = pet(SKELETRON_PRIME_PET, pos.x, pos.y);
        slot.local_ai[0] = 7.0;
        let mut rng = RecordRng::default();
        for expected in [4.0f32, 1.0, 0.0, 0.0] {
            assert!(arm_tick(&mut slot, &w, Some(&mut p), &mut rng));
            slot.pos = pos;
            assert_eq!(slot.local_ai[0], expected);
        }
    }

    /// `:61120-61141` — the >2000 px teleport. Each of the 12 dusts draws
    /// SpeedX `NextFloat`, then SpeedY `NextFloat` (`:61129-61130`), then
    /// `Dust.NewDust(position, width, height, num82, speedX5, speedY5)`
    /// (`:61131`) on the shared pool. Off-screen the cull (`Dust.cs:102-108`,
    /// margin `400*(1-dCount)`) refuses before the internals — 24 draws and
    /// no body. On-screen it spawns 12 dust of type 234 (885) / 60 (889)
    /// (`:61122-61126`) with `noLightEmittance`/`noGravity` (`:61132-61133`):
    /// 96 draws for the 885 (the six `Dust.cs:177-180,182,197` internals),
    /// 108 for the 889 (the type-60 59..=65 redraw, `Dust.cs:221-223`).
    /// Then the center snap and the velocity zero.
    #[test]
    fn the_teleport_spawns_twelve_dust_with_the_gated_draws() {
        let w = world();
        let mut p = owner(&w);
        // Off-screen: the fixture (x ≈ 2960) sits outside the cull rect.
        let mut off_ctx = dust_ctx();
        off_ctx.screen_size = Vec2::new(1920.0, 1080.0);
        let hover = hover_pos(&p, SKELETRON_PET);
        let mut slot = pet(SKELETRON_PET, hover.x + 2500.0, hover.y);
        let mut rng = RecordRng::default();
        let mut dust = tr_core::particles::DustPool::new();
        assert!(ai026_b_tick(
            &mut slot,
            &w,
            Some(&mut p),
            &mut rng,
            &mut dust,
            &off_ctx
        ));
        assert_eq!(
            rng.draws,
            teleport_culled_expected(),
            "culled: 12 × 2 NextFloat only"
        );
        assert!(
            dust.slots().iter().all(|d| !d.active),
            "culled: no dust body"
        );
        let (cx, cy) = p.center();
        // The center snap, then the post-arm integration of the zeroed
        // velocity (the steering adds accel toward the hover offset).
        assert!((slot.pos.x + slot.w * 0.5 - cx).abs() < 1.0);
        assert!((slot.pos.y + slot.h * 0.5 - cy).abs() < 1.0);
        assert!(slot.vel.length() < 1.0, "the velocity was zeroed");
        // On-screen: the shared pool spawns the 12 typed bodies.
        let data = proj_data(SKELETRON_PET).expect("row");
        for (kind, dust_type, prime) in [
            (SKELETRON_PET, 234, false),
            (SKELETRON_PRIME_PET, 60, true),
        ] {
            let hover = hover_pos(&p, kind);
            let mut slot = pet(kind, hover.x + 2500.0, hover.y);
            slot.vel = Vec2::new(5.0, 5.0);
            let mut rng = RecordRng::default();
            let mut dust = tr_core::particles::DustPool::new();
            let ctx = dust_ctx();
            assert!(ai026_b_tick(
                &mut slot,
                &w,
                Some(&mut p),
                &mut rng,
                &mut dust,
                &ctx
            ));
            assert_eq!(
                rng.draws,
                teleport_expected(data.w as i32, data.h as i32, prime),
                "12 dusts of type {dust_type}"
            );
            let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 12, "12 dust bodies");
            for d in live {
                assert_eq!(d.dust_type, dust_type);
                assert!(d.no_light_emittance, "`noLightEmittance = true`");
                assert!(d.no_gravity, "`noGravity = true`");
            }
            assert!(slot.vel.length() < 1.0, "the velocity was zeroed");
        }
    }

    /// `:61096-61099` — the grounded rise clamp: near, owner grounded,
    /// pet bottom above the owner's, no solid tile, rising faster than
    /// -6 → the rise is clamped BEFORE the near damping (×0.9). The
    /// fixture sits AT the hover point (dist 0 < 10) so the damping
    /// branch runs; the steering's accel is 0 there.
    #[test]
    fn the_grounded_rise_clamps_before_the_damping() {
        let w = world();
        let mut p = owner(&w);
        let pos = hover_pos(&p, SKELETRON_PET);
        let mut slot = pet(SKELETRON_PET, pos.x, pos.y);
        slot.vel = Vec2::new(0.0, -10.0);
        let mut rng = RecordRng::default();
        assert!(arm_tick(&mut slot, &w, Some(&mut p), &mut rng));
        // -10 → clamp -6 → damping ×0.9 = -5.4 (accel 0 inside 10 px).
        assert!(
            (slot.vel.y - (-5.4)).abs() < 1e-4,
            "clamp then damp: {}",
            slot.vel.y
        );
    }

    /// `:61142-61157` — the steering's same-sign second boost has no
    /// target-sign guard (unlike the ground machine's `:61578+`): a
    /// velocity still moving WITH its own sign after the first accel
    /// step gets the second step too.
    #[test]
    fn the_steering_double_boosts_without_a_target_guard() {
        let w = world();
        let mut p = owner(&w);
        let hover = hover_pos(&p, SKELETRON_PET);
        // 50 px right of the hover point: dist 50 ∈ [10, 150), accel
        // 0.15, target dx = -8 * 50/50... normalized to speed 8.
        let mut slot = pet(SKELETRON_PET, hover.x + 50.0, hover.y);
        slot.vel = Vec2::new(8.2, 0.0);
        let mut rng = RecordRng::default();
        assert!(arm_tick(&mut slot, &w, Some(&mut p), &mut rng));
        // dx = -8: 8.2 > -8 → -= 0.15 → 8.05 > 0 → -= 0.15 → 7.9.
        assert!((slot.vel.x - 7.9).abs() < 1e-4, "vel.x = {}", slot.vel.x);
        // `:61174-61175` — the head faces against the owner.
        assert_eq!(slot.direction, -1);
        assert_eq!(slot.sprite_direction, 1);
    }
}

