//! S1-D-4 — the Frost Moon projectile family, RETIRED DEAD DUPLICATE.
//!
//! F055 (audit c1933, HIGH): the seven Frost Moon boss shot kinds
//! (`FROST_SHOT_KINDS` = 345/346/348/349/350/351/352) are ALL gated to
//! `projectile_frost_shots` at the
//! `if crate::projectile_frost_shots::handles(self.slots[i].kind)` branch
//! in `ProjectilePool::update` (`projectile.rs`), BEFORE the
//! `match data.ai_style` dispatch. The four arms that used to call into
//! this module (`covers`/`step`, `ornament`, `spike_pulse`, `present`)
//! lived in the `else` branch and were unreachable; they were deleted
//! together with the `mod projectile_ai_frostmoon;` declaration in
//! `main.rs`. This file remains only as the historical record (the live
//! witness is `projectile_frost_shots::the_gate_claims_the_seven_kinds`).
//!
//! The live 1:1 port (with the diverged fixes: 350's re-armed dust window,
//! 346's `owner == local_owner` burst gate + `wants_dart_spawns`, 349's
//! spawn payload) is `projectile_frost_shots.rs`; its witnesses cover all
//! seven kinds. The shims below are inert no-ops, never `unreachable!()`,
//! so a gate regression cannot panic if this module is ever resurrected.

use tr_core::World;

use crate::projectile::{
    FROST_SHARD, FROST_WAVE, PINE_NEEDLE_HOSTILE, Projectile, SANTA_MISSILE, SANTA_PRESENT,
};

/// The aiStyle-1 kinds this module's dead gate still lists (the live copy
/// is `projectile_frost_shots::FROST_SHOT_KINDS`, a strict superset).
pub(crate) const FROSTMOON_AI001_KINDS: [u16; 4] =
    [PINE_NEEDLE_HOSTILE, FROST_WAVE, FROST_SHARD, SANTA_MISSILE];

/// Whether the (unreachable) aiStyle-1 `projectile_ai_frostmoon::step` gate
/// claims the kind. The live `projectile_frost_shots::handles` gate runs
/// first for every one of these kinds in `ProjectilePool::update`.
pub(crate) fn covers(kind: u16) -> bool {
    FROSTMOON_AI001_KINDS.contains(&kind)
}

/// Dead-arm shim: forwards to the live `projectile_frost_shots` dust-free
/// step (`projectile_frost_shots::frost_shot_step`), which routes by kind
/// to the C#-faithful 345/348/349/350 arms. Never reached through the pool
/// dispatch (`handles` gates all four first).
pub(crate) fn step(p: &mut Projectile, world: &World) {
    crate::projectile_frost_shots::frost_shot_step(p, world);
}

/// The 346 shrapnel burst record (`Projectile.cs:25117-25134`): the removed
/// dead dispatch arm (aiStyle-14 `ORNAMENT_HOSTILE`) read these fields. Kept
/// only as a historical type; the live copy pushes `wants_dart_spawns`
/// directly (`projectile_frost_shots.rs`).
#[allow(dead_code)]
pub(crate) struct ShrapnelSpawn {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub ai1: f32,
}

/// Retired shim for 346 (aiStyle 14, `Projectile.cs:25101-25134`): the
/// live implementation is `projectile_frost_shots`'s `ornament` (called
/// from `frost_shot_step_dust`), which needs the pool's `world` and
/// `local_owner` that this signature does not carry. The dead dispatch
/// arm was deleted; this is an inert no-op (never panics) if ever called.
pub(crate) fn ornament(
    _p: &mut Projectile,
    _rng: &mut dyn tr_core::loot::DropRng,
    _out: &mut Vec<ShrapnelSpawn>,
) {
    // Retired 346 duplicate: the live arm is
    // projectile_frost_shots::frost_shot_step_dust (gated by `handles`).
}

/// Retired shim for 352 (aiStyle 14, `Projectile.cs:25082-25100`): the
/// live implementation is `projectile_frost_shots`'s `spike` (called from
/// `frost_shot_step_dust`). The dead dispatch arm was deleted; this is an
/// inert no-op (never panics) if ever called.
pub(crate) fn spike_pulse(_p: &mut Projectile) {
    // Retired 352 duplicate: the live arm is
    // projectile_frost_shots::frost_shot_step_dust (gated by `handles`).
}

/// Retired shim for 351 (aiStyle 58, `Projectile.cs:29272-29303`):
/// forwards to the live `projectile_frost_shots` step, whose `present` arm
/// is draw-free and matches this signature's `world`/`p` exactly. The dead
/// dispatch arm was deleted; any other kind is ignored so a mis-gated slot
/// cannot run a wrong arm here.
pub(crate) fn present(p: &mut Projectile, world: &World) {
    if p.kind == SANTA_PRESENT {
        crate::projectile_frost_shots::frost_shot_step(p, world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// F055/c1933 — the dead gate's four aiStyle-1 kinds are a subset of
    /// the live `projectile_frost_shots::handles` gate, so the
    /// `projectile_ai_frostmoon` dispatch arms can never be reached; the
    /// family's remaining styles (346/351/352) are gated there too.
    #[test]
    fn f055_the_ai001_gate_is_a_subset_of_the_live_dispatch() {
        for k in FROSTMOON_AI001_KINDS {
            assert!(covers(k), "kind {k} is listed by the dead gate");
            assert!(
                crate::projectile_frost_shots::handles(k),
                "kind {k}: the live dispatch gates it before the aiStyle match"
            );
        }
        for k in [346u16, 351, 352] {
            assert!(!covers(k), "kind {k} is not an aiStyle-1 kind");
            assert!(
                crate::projectile_frost_shots::handles(k),
                "kind {k}: the live dispatch gates it"
            );
        }
    }
}
