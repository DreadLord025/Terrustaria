//! `Projectile.cs`'s `Gore.NewGore*` spawn sites — wave M: sites 132-141,
//! the first ten of `Kill_Bombs_DoUsualKillCode` (`:79387`-`:79726`).
//!
//! The pool + the wave-A contract live in `projectile_gore_a.rs` (W4-g16,
//! the `npc_hit_effect_a.rs` precedent). Dust bodies are the dust lanes'
//! skip; argument draws precede the pool call, kicks roll inside
//! `new_gore`, post-writes land on the returned slot (sentinel included).
//!
//! ## Scope — sites 132-141 (source order)
//!
//! | # | C# site | arm |
//! | --- | --- | --- |
//! | 132-135 | `:79413`-`:79428` | 1077 frost bomb, 4 corners (the wave-J row) |
//! | 136 | `:79455`-`:79466` | 910/911 dirt bomb, 8-gore two-pass (the wave-L row) |
//! | 137 | `:79500`-`:79511` | 784-903 water bomb, the same two-pass row |
//! | 138 | `:79540`-`:79551` | 787-904 lava bomb, the same two-pass row |
//! | 139 | `:79580`-`:79591` | 790-905 honey bomb, the same two-pass row |
//! | 140 | `:79620`-`:79631` | 799-906 dry bomb, the same two-pass row |
//! | 141 | `:79696`-`:79724` | 793-809 bomb bundle, 12-gore three-pass |
//!
//! ## RNG notes specific to this wave
//!
//! * The bomb family's gore blocks are all `NewGore(Direct)(pos, Zero,
//!   Next(61,64))` with a scale-then-sign postlude; only the pass count,
//!   the scale values and the sign magnitude differ. The 4-corner ×0.4
//!   block is the wave-J `corner_gores(p, 1.0)`; the 8-gore two-pass
//!   (0.4/0.8) block is its own loop-order row (NOT `kill312_gores`, whose
//!   source order is (+,+) first). Both are keep-ones.
//! * The bomb bundle (141) is a THREE-pass block: `num38` 1..3, scale
//!   `num38/3` (1/3, 2/3, 1), then the ±1 signs — 12 gores. A distinct fn
//!   (the two-pass row cannot express the third pass / fractional scale).
//! * Every block's caller ran `Resize(22, 22)` (or the bundle's 50×50)
//!   first; the dust loops before each are the dust lane's.
//!
//! See docs/ANALYSIS.md "The Projectile gore sites (W4-g16)".
#![allow(dead_code)] // wiring deferred (code-only mode)

use crate::projectile::Projectile;
use crate::projectile_gore_j::corner_gores;
use glam::Vec2;
use tr_core::gore::GorePool;
use tr_core::World;
use tr_core::loot::DropRng;
#[cfg(test)]
use tr_core::UnifiedRandom;

/// Sites 132-135 — the 1077 frost bomb's four corners (`Projectile.cs:
/// 79413-79428`): the wave-J corner row at magnitude 1.0, keep-one.
pub fn frost_bomb_gores(
    p: &Projectile,
    gore: &mut GorePool,
    rng: &mut dyn DropRng,
    world: &World,
) {
    // `:79391`-`:79398` - C# runs `Resize(22, 22)` then re-centres, so the
    // spawn anchor is the OLD centre minus (11, 11) (the dispatch hands the
    // un-resized 6x6 default slot). `corner_gores` reads `p.pos`, so hand it
    // the recentred copy.
    let mut q = p.clone();
    q.pos = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5) - Vec2::splat(11.0);
    q.w = 22.0;
    q.h = 22.0;
    corner_gores(&q, 1.0, gore, rng, world);
}

/// Sites 136-140 — the dirt/water/lava/honey/dry bombs' eight-gore two-pass
/// block (`Projectile.cs:79455-79466` / `:79500-79511` / `:79540-79551` /
/// `:79580-79591` / `:79620-79631`): the two-pass 0.4/0.8 × four corners
/// block, scale before signs (the nested loop's (-,-)…(+,+) order), keep-one.
/// The five arms differ only in their dust type / spread delegate, not the
/// gore block.
pub fn fluid_bomb_gores(
    p: &Projectile,
    gore: &mut GorePool,
    rng: &mut dyn DropRng,
    world: &World,
) {
    // `:79455-79466` - the nested loop emits (-,-), (-,+), (+,-), (+,+)
    // (the fluid bombs are NOT the `:76912` kill312 row, which is (+,+) first).
    // C# runs `Resize(22, 22)` first (`:79437` / `:79475` / `:79520` /
    // `:79560` / `:79600`), so `base.position` is the old
    // centre minus (11, 11) - 4 px left/up from the un-resized top-left on a
    // 14x14 row.
    let pos = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5) - Vec2::splat(11.0);
    let signs = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
    for pass in 0..2 {
        let scale = if pass == 1 { 0.8 } else { 0.4 };
        for (sx, sy) in signs {
            let ty = rng.next_range(61, 64);
            let idx = gore.new_gore(&mut crate::projectile::DynGoreRng(rng), world, pos, Vec2::ZERO, ty, 1.0);
            let g = gore.slot_mut(idx);
            g.velocity *= scale;
            g.velocity.x += sx;
            g.velocity.y += sy;
        }
    }
}

/// Site 141 — the 793-809 bomb bundle's twelve-gore three-pass block
/// (`Projectile.cs:79696-79724`): `num38` 1..3, each four corners
/// `NewGoreDirect(pos, Zero, Next(61,64))`, post `velocity *= num38/3`
/// then the ±1 signs. The caller ran `Resize(50, 50)` first (`:79648`).
pub fn bomb_bundle_gores(
    p: &Projectile,
    gore: &mut GorePool,
    rng: &mut dyn DropRng,
    world: &World,
) {
    // `:79648` - C# runs `Resize(50, 50)` first, so `base.position` is the
    // old centre minus (25, 25) (the 18 px shift on a 14x14 row).
    let pos = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5) - Vec2::splat(25.0);
    // `:79696-79724` - the nested loop emits (-,-), (-,+), (+,-), (+,+).
    let signs = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
    for pass in 1..=3 {
        let scale = pass as f32 / 3.0;
        for (sx, sy) in signs {
            let ty = rng.next_range(61, 64);
            let idx = gore.new_gore_direct(&mut crate::projectile::DynGoreRng(rng), world, pos, Vec2::ZERO, ty, 1.0);
            let g = gore.slot_mut(idx);
            g.velocity *= scale;
            g.velocity.x += sx;
            g.velocity.y += sy;
        }
    }
}

// ---- witness tests (WRITTEN, NOT RUN — code-only mode, no compiler) ----
#[cfg(test)]
mod tests {
    use super::*;

    fn air() -> World {
        World::new("t".into(), 200, 200)
    }

    fn proj() -> Projectile {
        let mut p = Projectile::default();
        p.active = true;
        p.pos = Vec2::new(100.0, 100.0);
        p.vel = Vec2::new(2.0, -1.0);
        p.w = 22.0;
        p.h = 22.0;
        p
    }

    /// `Projectile.cs:79696-79724` — the bundle: 12 gores, three passes at
    /// scale 1/3, 2/3, 1, each four corners scale-before-signs.
    #[test]
    fn w4_g16_the_bomb_bundle_three_passes_fractional_scale() {
        let w = air();
        let p = proj();
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(93);
        bomb_bundle_gores(&p, &mut gore, &mut rng, &w);
        let mut twin = UnifiedRandom::new(93);
        // `:79713-79718` — num39/num40 both run -1..1 step 2, so the four
        // corners are (-,-), (-,+), (+,-), (+,+).
        let signs = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
        for pass in 1..=3 {
            let scale = pass as f32 / 3.0;
            for (i, (sx, sy)) in signs.iter().enumerate() {
                let _ = twin.next_range(61, 64);
                let ky = twin.next_range(10, 31);
                let kx = twin.next_range(-20, 21);
                let kicked = Vec2::new(kx as f32 * 0.1, -(ky as f32 * 0.1)) * scale;
                let idx = (pass - 1) * 4 + i;
                assert_eq!(gore.slot(idx).velocity, kicked + Vec2::new(*sx, *sy));
            }
        }
        assert_eq!(rng.peek(), twin.peek());
        let active = gore.slots()[..12].iter().filter(|g| g.active).count();
        assert_eq!(active, 12);
    }

    /// The keep-one delegations: the frost bomb = the corner row (4 gores),
    /// the fluid bombs = the two-pass row (8 gores).
    #[test]
    fn w4_g16_the_bomb_delegations_match_their_rows() {
        let w = air();
        let p = proj();
        // Frost: 4 gores, ×0.4 then ±1.
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(95);
        frost_bomb_gores(&p, &mut gore, &mut rng, &w);
        let mut twin = UnifiedRandom::new(95);
        for _ in 0..4 {
            let _ = twin.next_range(61, 64);
            let _ = twin.next_range(10, 31);
            let _ = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek());
        assert_eq!(gore.slots()[..4].iter().filter(|g| g.active).count(), 4);
        // Un-resized 6x6 default slot: C# `:79391`-`:79398` Resize(22,22)
        // + recentre puts the anchor at old centre - (11,11) = (92, 92).
        let mut small = Projectile::default();
        small.active = true;
        small.pos = Vec2::new(100.0, 100.0);
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(95);
        frost_bomb_gores(&small, &mut gore, &mut rng, &w);
        for i in 0..4 {
            assert_eq!(gore.slot(i).position, Vec2::new(92.0, 92.0));
        }
        // Fluid: 8 gores, two passes.
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(97);
        fluid_bomb_gores(&p, &mut gore, &mut rng, &w);
        let mut twin = UnifiedRandom::new(97);
        for _ in 0..8 {
            let _ = twin.next_range(61, 64);
            let _ = twin.next_range(10, 31);
            let _ = twin.next_range(-20, 21);
        }
        assert_eq!(rng.peek(), twin.peek());
        assert_eq!(gore.slots()[..8].iter().filter(|g| g.active).count(), 8);
    }
}
