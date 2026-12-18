//! S1-D-4 — the Frost Moon projectile family, RETIRED DEAD DUPLICATE.
//!
//! F055 (audit c1933, HIGH): the seven Frost Moon boss shot kinds
//! (`FROST_SHOT_KINDS` = 345/346/348/349/350/351/352) are ALL gated to
//! `projectile_frost_shots` BEFORE the aiStyle match in
//! `ProjectilePool::update` (`projectile.rs:41038`: `if
//! crate::projectile_frost_shots::handles(kind) { ... } else { match
//! data.ai_style { ... } }`). Every call into this module sits in that
//! `else` branch and is unreachable:
//!
//! * `projectile.rs:41196-41197` — `covers(kind)` / [`step`];
//! * `projectile.rs:41873` — [`ornament`] (inside the aiStyle-14 arm);
//! * `projectile.rs:41898` — [`spike_pulse`] (inside the aiStyle-14 arm);
//! * `projectile.rs:42849` — [`present`] (inside the aiStyle-58 arm).
//!
//! The live 1:1 port (with the diverged fixes: 350's re-armed dust window,
//! 346's `owner == local_owner` burst gate + `wants_dart_spawns`, 349's
//! spawn payload) is `projectile_frost_shots.rs`; its witnesses cover all
//! seven kinds. This module keeps ONLY the compile-time facade the dead
//! arms still name — the duplicated C# bodies and their witness tests are
//! deleted — so the two copies can no longer diverge:
//!
//! * [`covers`] / [`step`] forward the four aiStyle-1 kinds to the live
//!   `projectile_frost_shots::frost_shot_step` (the dust-free scratch
//!   entry; unreachable anyway while the `handles` gate stands);
//! * [`ornament`] and [`spike_pulse`] cannot forward without the pool's
//!   `world`/`local_owner` (their dead-arm signatures do not carry them),
//!   so they assert the invariant with `unreachable!` — reaching them
//!   means the `handles` gate at `projectile.rs:41038` stopped covering
//!   346/352 and must be fixed there;
//! * [`present`] forwards the 351 style-58 arm to the live step.
//!
//! Cross-file remainder (PARTIAL — `projectile.rs` is not in F055's
//! files): delete the four dead dispatch arms listed above (and this
//! module from `main.rs:503`) in a follow-up job.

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
/// first for every one of these kinds (`projectile.rs:41038`).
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

/// The 346 shrapnel burst record (`Projectile.cs:24883-24896`): the dead
/// dispatch arm at `projectile.rs:41873-41895` reads these fields. Kept
/// only so that unreachable arm still type-checks; the live copy pushes
/// `wants_dart_spawns` directly (`projectile_frost_shots.rs`).
#[allow(dead_code)]
pub(crate) struct ShrapnelSpawn {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub ai1: f32,
}

/// Dead-arm shim for 346 (aiStyle 14, `Projectile.cs:24867-24897`): the
/// live implementation is `projectile_frost_shots`'s private `ornament`
/// (called from `frost_shot_step_dust`), which needs the pool's `world`
/// and `local_owner` that this dead signature does not carry
/// (`projectile.rs:41873`). Reaching this function means the live
/// `handles` gate (`projectile.rs:41038`) no longer claims 346 — fix the
/// gate there instead of resurrecting the deleted duplicate.
pub(crate) fn ornament(
    _p: &mut Projectile,
    _rng: &mut dyn tr_core::loot::DropRng,
    _out: &mut Vec<ShrapnelSpawn>,
) {
    unreachable!(
        "projectile_ai_frostmoon::ornament is the retired 346 duplicate; \
         the live arm is projectile_frost_shots::frost_shot_step_dust \
         (gated at projectile.rs:41038)"
    );
}

/// Dead-arm shim for 352 (aiStyle 14, `Projectile.cs:24848-24866`): the
/// live implementation is `projectile_frost_shots`'s private `spike`
/// (called from `frost_shot_step_dust`). Reaching this function means the
/// live `handles` gate (`projectile.rs:41038`) no longer claims 352.
pub(crate) fn spike_pulse(_p: &mut Projectile) {
    unreachable!(
        "projectile_ai_frostmoon::spike_pulse is the retired 352 duplicate; \
         the live arm is projectile_frost_shots::frost_shot_step_dust \
         (gated at projectile.rs:41038)"
    );
}

/// Dead-arm shim for 351 (aiStyle 58, `Projectile.cs:28906-28937`):
/// forwards to the live `projectile_frost_shots` step, whose `present` arm
/// is draw-free and matches this signature's `world`/`p` exactly. The
/// caller gates `kind == SANTA_PRESENT` (`projectile.rs:42849`); any other
/// kind is ignored so a mis-gated slot cannot run a wrong arm here.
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
