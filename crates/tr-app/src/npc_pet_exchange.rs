//! W4-g10 lane 3 FINAL — the pet-license EXCHANGE chain, NPC side, over the
//! LIVE town-pet kinds (`NPC.RerollVariationForNPCType` `NPC.cs:81899-81910`,
//! `NPC.RerollVariation` `:81912-81941`, the `TownNPCProfiles` rows
//! `GameContent/TownNPCProfiles.cs:138-180` + `Profiles.cs:83-86`/`:214-222`,
//! the `Spawn_PetExchange` burst
//! `GameContent/Drawing/ParticleOrchestrator.cs:2704-2713`).
//!
//! The a6/g87 use-arm machine (`Player.ItemCheck_UsePetLicenses` →
//! `LicenseOrExchangePet` → `NPC.UnlockOrExchangePet`, `Player.cs:45352-45365`
//! /`:45438-45445`, `NPC.cs:81873-81897`) owns the bought flags, the gate and
//! the chat; the kinds carrying 637/638/656 now exist (W4-g10 batches 1/2),
//! so the Success arm is live. The wired production dispatch is
//! `powerups::use_pet_license` → `town_arrival_pets::exchange_resident_pet`
//! (netglue.rs/powerups.rs), which runs the roll → re-name → heal and fires
//! this module's [`spawn_pet_exchange_burst`] — C#'s ONE path
//! `NPC.RerollVariationForNPCType` → `NPC.RerollVariation` (`NPC.cs:81899-81941`).
//! The earlier kind-keyed drop-in `reroll_variation_for_kind` (a dead duplicate
//! that split `Main.rand` into two slots) has been removed.
//!
//! Keep-one (f43) — EXECUTED at the batch-L merge: the shared 100-draw loop,
//! the variant rosters and the name-category switch dedup onto f43's pure
//! fns (`town_arrival_pets.rs::reroll_variation`/`variant_count_for`/
//! `name_category_for` — the shape owner per research/360 §3 + research/368);
//! the wired production dispatch is f43's `exchange_resident_pet` (which runs
//! the live-`Npc` scan, the heal/name writes and then fires this module's
//! burst on success). This module keeps only the gore burst f43 leaves to the
//! caller.
//!
//! RNG (f43 research/368): `WorldGen.genRand` is an ALIAS for `Main.rand`
//! (`WorldGen.cs:4349`), so at the exchange site the variation roll, the name
//! draw and the burst all ride the ONE active stage stream (the
//! `UpdatePlayers` swap) in the order roll → name → burst.
//!
//! RNG census (the whole chain, research/138 §12.2 + f43's module note):
//! * the variation roll is `Main.rand.Next(6)` (`Profiles.cs:216`) — the
//!   ONLY `Main.rand` slot before the burst; the Legacy profiles (the eight
//!   town slimes) roll the CONSTANT 0 with NO draw (`Profiles.cs:83-86`);
//! * the name draw rides `WorldGen.genRand` (`Profiles.cs:221` →
//!   `LanguageManager.RandomFromCategory` `LanguageManager.cs:425-432`) — the
//!   SAME active `Main.rand` (the alias above), drawn right after the roll;
//! * the `PetExchange` burst (`NPC.cs:81930-81938`, SP arm) draws 8 per gore
//!   × 13 gores = 104 on `Main.rand`: the position's
//!   `NextVector2Circular(20, 20)` (`Utils.cs:1288-1295` = `NextFloat` angle
//!   + `NextFloat` radius), the type `Next(61, 64)`, the scale
//!   `1 + NextFloat() * 0.3`, `NewGore`'s two velocity jitters
//!   (`Gore.cs:1401-1402`, the 61-63 smoke row is sticky-false `:1415-1418`
//!   and ChildSafety-safe, so no extra draws), then the velocity overwrite's
//!   `(2π·Next()).ToRotationVector2() · NextFloat()` (2 draws).

use glam::Vec2;
use tr_core::UnifiedRandom;
use tr_core::gore::GorePool;
use tr_core::World;

// f43 keep-one EXECUTED (batch-L): the variant rosters
// (`TownNPCProfiles.cs:139-147`), the `VariantNPCProfile` roll bound
// (`Profiles.cs:214-217` vs the legacy constant-0 `:83-86`) and the
// name-category switch (`Profiles.cs:219-222` / `NPC.cs:7312-7322`) dedup
// onto `town_arrival_pets.rs`'s `variant_count_for`/`name_category_for`
// (the shape owner, keyed on the vanilla net id — `kind.net_id()` bridges).

/// `ParticleOrchestrator.Spawn_PetExchange`
/// (`ParticleOrchestrator.cs:2704-2713`): 13 smoke gores (type `Next(61, 64)`
/// = `GoreID.Smoke1..3`, `GoreID.cs:45-49`), alpha 100, the velocity
/// overwrite after the spawn. Every draw rides the caller's `Main.rand`
/// (the burst runs inside `RerollVariation`, `NPC.cs:81937`, under no
/// `SwapRandom` block — the bare stream). 8 draws per gore, 104 total.
pub(crate) fn spawn_pet_exchange_burst(
    gore: &mut GorePool,
    world: &World,
    center: Vec2,
    movement: Vec2,
    rng: &mut UnifiedRandom,
) {
    for _ in 0..13 {
        // `NextVector2Circular(20, 20)` (`Utils.cs:1288-1295`):
        // `NextVector2Unit()` (one NextFloat angle) * (20, 20) * NextFloat.
        let angle = rng.next_float() * std::f32::consts::PI * 2.0;
        // `Utils.ToRotationVector2(this float)` widens to double for
        // `Math.Cos/Sin` then casts back (`Utils.cs:1733-1736`).
        let unit = Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32);
        let radius = rng.next_float();
        let offset = unit * Vec2::new(20.0, 20.0) * radius;
        let position = center + Vec2::new(-20.0, -20.0) + offset;
        let gore_type = rng.next_range(61, 64);
        let scale = 1.0 + rng.next_float() * 0.3;
        // `Gore.NewGoreDirect(position, Vector2.Zero, type, scale)`.
        let slot = gore.new_gore_direct(rng, world, position, Vec2::ZERO, gore_type, scale);
        // `(2π·Next()).ToRotationVector2() * NextFloat() + MovementVector*0.5`
        // — the raw `Next()` (NOT NextFloat) through `Utils.cs:1733-1736`
        // (double `Math.Cos/Sin` of the widened f32, cast back). A refused
        // spawn returns the sentinel index, and the C# still writes
        // `Main.gore[600]` (`Gore.cs:1391-1394`), so the write is not gated.
        let rot = std::f32::consts::PI * 2.0 * rng.next() as f32;
        let speed = rng.next_float();
        let g = gore.slot_mut(slot);
        g.alpha = 100;
        g.velocity = Vec2::new((rot as f64).cos() as f32, (rot as f64).sin() as f32) * speed
            + movement * 0.5;
    }
}

#[cfg(test)]
mod tests {
    //! W4-g10 lane 3 FINAL — witnesses for this module's kept half, the
    //! `Spawn_PetExchange` burst (`ParticleOrchestrator.cs:2704-2713`).
    use super::*;

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    /// `ParticleOrchestrator.cs:2704-2713` — the burst's 104-draw census
    /// (8 per gore × 13) against a mirrored oracle on ONE `Main.rand`
    /// stream, plus the alpha-100 / velocity-overwrite writes.
    #[test]
    fn w4_g10_the_pet_exchange_burst_draws_104_and_writes_the_gores() {
        let w = world();
        let center = Vec2::new(320.0, 480.0);
        let movement = Vec2::new(2.0, -1.0);
        let mut rng = UnifiedRandom::new(0);
        let mut gore = GorePool::new();
        spawn_pet_exchange_burst(&mut gore, &w, center, movement, &mut rng);
        // The mirrored stream: 13 × (angle, radius, type, scale, NewGore's
        // two jitters, rotation Next(), speed NextFloat).
        let mut witness = UnifiedRandom::new(0);
        let mut expected: Vec<(f32, f32, i32, f32, f32, f32)> = Vec::new();
        for _ in 0..13 {
            let angle = witness.next_float() * std::f32::consts::PI * 2.0;
            let radius = witness.next_float();
            let off = Vec2::new(angle.cos(), angle.sin()) * Vec2::new(20.0, 20.0) * radius;
            let pos = center + Vec2::new(-20.0, -20.0) + off;
            let ty = witness.next_range(61, 64);
            let scale = 1.0 + witness.next_float() * 0.3;
            // NewGore's default-block velocity jitters (`Gore.cs:1401-1402`)
            // — drawn, then OVERWRITTEN by the burst's velocity write.
            let _jy = witness.next_range(10, 31);
            let _jx = witness.next_range(-20, 21);
            let rot = std::f32::consts::PI * 2.0 * witness.next() as f32;
            let speed = witness.next_float();
            let vel = Vec2::new(rot.cos(), rot.sin()) * speed + movement * 0.5;
            expected.push((pos.x, pos.y, ty, scale, vel.x, vel.y));
        }
        assert_eq!(rng.peek(), witness.peek(), "the 104-draw burst census");
        for (i, (px, py, ty, scale, vx, vy)) in expected.iter().enumerate() {
            let g = gore.slot(i);
            assert!(g.active, "gore {i} active");
            assert_eq!(g.gore_type, *ty, "gore {i} type 61..63");
            assert_eq!(g.alpha, 100, "gore {i} alpha 100");
            assert!((g.position.x - px).abs() < 1e-3, "gore {i} position.x");
            assert!((g.position.y - py).abs() < 1e-3, "gore {i} position.y");
            assert!((g.scale - scale).abs() < 1e-5, "gore {i} scale");
            assert!((g.velocity.x - vx).abs() < 1e-3, "gore {i} velocity.x");
            assert!((g.velocity.y - vy).abs() < 1e-3, "gore {i} velocity.y");
            assert!(!g.sticky, "the smoke row is sticky-false");
        }
        assert!(!gore.slot(13).active, "exactly 13 gores");
    }

    /// A full 600-gore pool still gets the alpha/velocity writes on the
    /// sentinel slot (`Main.gore[600]`, `Gore.cs:1391-1394`); a refused spawn
    /// skips NewGore's two jitters (`Gore.cs:1400-1402`), so 6 draws per gore.
    #[test]
    fn w4_g10_the_pet_exchange_burst_writes_the_sentinel_slot_on_a_full_pool() {
        let w = world();
        let mut gore = GorePool::new();
        for i in 0..tr_core::gore::GORE_SLOTS {
            gore.slot_mut(i).active = true;
        }
        let center = Vec2::new(320.0, 480.0);
        let movement = Vec2::new(2.0, -1.0);
        let mut rng = UnifiedRandom::new(5);
        spawn_pet_exchange_burst(&mut gore, &w, center, movement, &mut rng);
        let mut witness = UnifiedRandom::new(5);
        let mut vel = Vec2::ZERO;
        for _ in 0..13 {
            let _angle = witness.next_float();
            let _radius = witness.next_float();
            let _ty = witness.next_range(61, 64);
            let _scale = witness.next_float();
            let rot = std::f32::consts::PI * 2.0 * witness.next() as f32;
            let speed = witness.next_float();
            vel = Vec2::new(rot.cos(), rot.sin()) * speed + movement * 0.5;
        }
        assert_eq!(rng.peek(), witness.peek(), "13 × 6 = 78 draws");
        let sentinel = gore.slot(tr_core::gore::GORE_SENTINEL);
        assert_eq!(sentinel.alpha, 100, "Main.gore[600].alpha = 100");
        assert!(
            (sentinel.velocity.x - vel.x).abs() < 1e-3,
            "Main.gore[600].velocity.x"
        );
        assert!(
            (sentinel.velocity.y - vel.y).abs() < 1e-3,
            "Main.gore[600].velocity.y"
        );
        assert!(!sentinel.active, "the sentinel slot stays inactive");
    }
}