//! W4-d9 aiStyle 89 — the CultistRitual 490 marker (`AI()`'s inline arm
//! `Projectile.cs:32783-32909`). Census: aiStyles 82/83/84/85/88 were armed
//! on main; 89 was a gap (the row + id landed with the W4-d9 census commit).
//!
//! The marker machine:
//! * `:32785-32807` — the alpha ramp (`ai[1]==-1` the cancel fade +12, else
//!   −5 to 300 then +12), the scale `(1 - alpha/255) * 0.6`, the `PI/210`
//!   rotation step.
//! * `:32808-32812` — the first-tick sound latch (Item123).
//! * `:32813-32841` — the alpha-0 burst (two dusts, the `Next(2,4)` speed,
//!   the `Next(-10,11)`×2 direction, each `Dust.NewDust` body's six draws
//!   plus the type-228 family draw, the `Next(8)` variant gate).
//! * `:32842-32868` — the `ai[0]++` and the per-tick `ai[0] >= 60` dust
//!   (the `Next(1,3)` speed, the `Next(-10,11)`×2 direction, the
//!   `Dust.NewDust` body's six draws plus the family draw, the `Next(2)`
//!   variant gate) — it runs every tick from 60 to the 320 kill, not once at 60.
//!   Both dust bodies are emitted by the dispatch arm
//!   (`projectile.rs`'s `89 =>`, `projectile_dust::style89_ritual_ring_490`
//!   / `_puff_490`) after the pre-dust step; this machine draws nothing
//!   there.
//! * `:32869-32879` — the 300-tick spawn: `NPC.NewNPC` at the int-truncated
//!   centre, the dragon head (454) if `!NPC.AnyNPCs(454)` else the squidhead
//!   (521). `NPC.NewNPC`'s For-the-Worthy `Next(3)` (`NPC.cs:81731`) is drawn
//!   AFTER the ring/puff dust — the split `ai_cultist_ritual_pre_dust` +
//!   `ai_cultist_ritual_spawn_after_dust` pair (C0081).
//! * `:32880-32884` — the 320-tick kill.
//! * `:32885-32908` — the host-validity kill: `ai[1]==-1` dies at alpha 255;
//!   else the host NPC must be active (`hp > 0`, the port's liveness) and
//!   type 439/454/521.
//!
//! The dragon/squid spawn rides `p.wants_ritual_npc_spawn` (the pool's
//! NPC-vec drain, the `AI_103` precedent), carrying the VANILLA id 454/521
//! verbatim (`:32873`/`:32877`). The C# stores the returned NPC index into
//! `ai[1]`; the port's drain resolves the spawn after this pass and stores
//! the host's stable `uid` (the vec index shifts on the per-tick retain), so
//! the spawn tick skips the same-tick validity check and the next tick reads
//! the drained uid.
//!
//! W4-d9 WIRING: the dragon head (vanilla 454, the d40 7a88c61c/45dbafc3
//! rows) and the squidhead (521, ported from `NPC.cs:15768-15779`) now have
//! port `NpcKind`s. The pool's `drain_ritual_npc_spawns` resolves the ids
//! through `kind_from_net_id` (the bestiary NET-id space, the
//! `spawn_shimmer_release` precedent) and writes the spawned NPC's stable
//! `uid` back into the marker's `ai[1]` — the host-validity arm below reads it.
//!
//! Movement: the marker is stationary (the C# `UpdatePosition` adds the
//! zero velocity); the dispatch runs the generic `kill_step` (tileCollide
//! false → the free-move branch, net zero).
//!
//! RNG contract (the `UpdateProjectiles` stream): the alpha-0 burst's
//! per-dust `Next(2,4)`/`Next(-10,11)`×2 + `Dust.NewDust`'s six draws
//! (`Dust.cs:177-197`, the min-5 dimensions clamp `:160-169`: `Next(width-4)`,
//! `Next(height-4)`, `Next(-20,21)`×2,
//! `Next(3)`, `Next(-20,21)`) + the type-228 family draw (`:223`,
//! `Next(-10,6)`) + `Next(8)` (`:32830-32835`), and the `ai[0] >= 60`
//! per-tick dust's `Next(1,3)`/`Next(-10,11)`×2 + the same six `NewDust`
//! draws + the same family draw + `Next(2)` (`:32856-32866`). Dust-only,
//! consumed in order by the dispatch emitters (this module draws nothing).
//! The 300-tick spawn adds `NPC.NewNPC`'s FTW `Next(3)` (`NPC.cs:81731`) —
//! C# draws it AFTER the ring/puff dust (`:32869-32878`), so the split pair
//! `ai_cultist_ritual_pre_dust` (step up to `ai[0]++` + spawn queue) /
//! `ai_cultist_ritual_spawn_after_dust` (`Next(3)` roll) brackets the dust
//! emitters. `ai_cultist_ritual` is the legacy single-call entry (immediate
//! roll, old callers/tests unchanged).
//!
//! Code-only round (W4-d9): the witness tests below are WRITTEN NOT RUN.

use std::f32::consts::PI;

use glam::Vec2;
use tr_core::loot::DropRng;

use crate::npc::Npc;
use crate::projectile::Projectile;

/// `Kill()` (`Projectile.cs:71767-71785`) — the sibling-module deactivation
/// (the `projectile_ai_spear` precedent; `Projectile::kill` is private).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `Entity.Center` for the pool's slots (`pos + size/2`).
fn center(p: &Projectile) -> Vec2 {
    Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5)
}

/// The body of the aiStyle-89 arm up to the spawn queue (`Projectile.cs:32783-
/// 32909`), shared by the legacy [`ai_cultist_ritual`] entry and the split
/// pre/post-dust pair. `npcs` is the live NPC list (the host-validity read),
/// `any_dragon` is `NPC.AnyNPCs(454)`; the dust draws ride the dispatch
/// emitters, so this step consumes no RNG. The dragon/squid spawn rides
/// `p.wants_ritual_npc_spawn`; `hostile_local` is the pool's `!is_client()`
/// authority flag — the C# `Main.netMode != 1` gate on the 300-tick spawn
/// (`:32869`). Returns `true` when the 300-tick spawn request was queued on
/// this call (the caller then owns the FTW `Next(3)` roll).
fn ritual_step(
    p: &mut Projectile,
    npcs: &[Npc],
    any_dragon: bool,
    hostile_local: bool,
) -> bool {
    // `:32785-32807` — the alpha/scale/rotation ramp.
    if p.ai[1] == -1.0 {
        p.alpha += 12;
    } else if p.ai[0] < 300.0 {
        p.alpha -= 5;
    } else {
        p.alpha += 12;
    }
    p.alpha = p.alpha.clamp(0, 255);
    p.scale = 1.0 - p.alpha as f32 / 255.0;
    p.scale *= 0.6;
    p.rot += PI / 210.0;
    // `:32808-32812` — the first-tick sound latch (Item123, style 2).
    if p.local_ai[1] == 0.0 {
        p.local_ai[1] = 1.0;
        p.wants_sound = Some((2, 123, p.pos.x, p.pos.y, 0.0, 1.0));
    }
    // `:32813-32841` — the alpha-0 burst and `:32842-32868` — the per-tick
    // `ai[0] >= 60` puff: the type-228 bodies (and their draws) are emitted by
    // the dispatch arm (`projectile.rs`'s `89 =>`, `style89_ritual_ring_490`
    // / `style89_ritual_puff_490`), in the C# order (ring first, then puff).
    // Nothing is drawn here.
    p.ai[0] += 1.0;
    // `:32869-32879` — the 300-tick dragon/squid spawn. The C#'
    // `Main.netMode != 1` guard: a client skips the spawn (and its Next(3)
    // draw in the pool drain); the 320-tick kill stays independent.
    if p.ai[0] == 300.0 && p.ai[1] != -1.0 && hostile_local {
        let c = center(p);
        // NPC.NewNPC receives `(int)base.Center.X/Y` (`:32873`/`:32877`) —
        // the C# integer cast truncates before the Bottom placement.
        let spawn_x = c.x as i32 as f32;
        let spawn_y = c.y as i32 as f32;
        // NPC.NewNPC's Bottom = (X, Y) (`NPC.cs:81729`/`:81749`); the dragon head
        // (454) if none alive, else the squidhead (521). The spawn rides
        // wants_ritual_npc_spawn (the pool's NPC-vec drain).
        let npc_type = if !any_dragon { 454u16 } else { 521u16 };
        // The spawn request carries the raw vanilla id; the FTW `Next(3)`
        // roll (`NPC.cs:81731`) is applied separately (see `roll_ritual_ftw`).
        p.wants_ritual_npc_spawn = Some((npc_type, spawn_x, spawn_y));
        // The C# writes the returned NPC index into `ai[1]` synchronously
        // (`:32873`) and the host-validity check below then reads that NEW
        // index. The port cannot know it until the drain runs (after this
        // pass), so skip the same-tick check: NewNPC returned a live,
        // in-range host and the next tick reads the drained index. This
        // avoids the stale old `ai[1]` killing the marker on the spawn tick.
        return true;
    } else if p.ai[0] == 320.0 {
        // `:32880-32884` — the 320-tick kill.
        kill(p);
        return false;
    }
    // `:32885-32908` — the host-validity kill.
    let flag43 = if p.ai[1] == -1.0 {
        p.alpha == 255
    } else {
        // `Main.npc[ai[1]]` (`:32895`): the C#'s `whoAmI` is a FIXED slot.
        // Before the 300-tick spawn `ai[1]` is the boss's stable `Npc::uid`
        // (the `npc.rs` identity convention), and after it is the spawned
        // host's `uid` (the drain's write-back — the vec index is not stable
        // across the per-tick `retain`), so the host resolves by identity,
        // never by the raw Vec position (a07-st8789-01-2).
        let host = npcs
            .iter()
            .find(|n| n.uid as f32 == p.ai[1] && matches!(n.kind.net_id(), 439 | 454 | 521));
        // `Main.npc[ai[1]].active` (`:32895`): the port has no `active`
        // field — `App::npcs` is compacted to `hp > 0` by `update_npcs`'
        // tail retain before this pass (`world_sim/npcs.rs`), so `hp > 0`
        // is the port's liveness binding for a present slot.
        let invalid = p.ai[1] < 0.0 || host.map_or(true, |h| h.hp <= 0);
        // The C# reads `Main.npc[ai[1]].type` (the vanilla id 439/454/521);
        // the port's `net_id()` carries the vanilla id (the `to_u16` CS id
        // maps AncientCultist→112, NOT 439).
        let kind_ok = host.map_or(false, |h| matches!(h.kind.net_id(), 439 | 454 | 521));
        invalid || !kind_ok
    };
    if flag43 {
        kill(p);
    }
    // `:32907` — the light (skipped: the ProjLight seam owns lights).
    false
}

/// `NPC.NewNPC`'s For-the-Worthy `Next(3)` gate (`NPC.cs:81731`) over the
/// queued 300-tick spawn request. Split from [`ritual_step`] so the dispatch
/// can run it AFTER the ring/puff dust emitters, in C# order: alpha-0 ring
/// (`Projectile.cs:32813-32841`) → `ai[0]++` (`:32842`) → `>=60` puff
/// (`:32843-32868`) → `==300` spawn + `Next(3)` (`:32869-32878`).
fn roll_ritual_ftw(p: &mut Projectile, rng: &mut dyn DropRng, ftw: bool) {
    if let Some((npc_type, x, y)) = p.wants_ritual_npc_spawn {
        let rolled = crate::world_sim::projectiles::new_npc_ftw_type(ftw, rng, npc_type);
        p.wants_ritual_npc_spawn = Some((rolled, x, y));
    }
}

/// Legacy single-call entry (`Projectile.cs:32783-32909`): [`ritual_step`]
/// plus the immediate FTW roll. Kept so existing callers/tests compile
/// unchanged; the dispatch arm should use [`ai_cultist_ritual_pre_dust`] +
/// [`ai_cultist_ritual_spawn_after_dust`] around the dust emitters for the
/// C# RNG order (C0081).
pub(crate) fn ai_cultist_ritual(
    p: &mut Projectile,
    npcs: &[Npc],
    any_dragon: bool,
    hostile_local: bool,
    rng: &mut dyn DropRng,
    ftw: bool,
) {
    if ritual_step(p, npcs, any_dragon, hostile_local) {
        roll_ritual_ftw(p, rng, ftw);
    }
}

/// C0081 — phase 1: the ramp/sound/`ai[0]++`/spawn-queue (and the 320-tick +
/// host-validity kills) WITHOUT the FTW `Next(3)` draw. Call BEFORE the
/// `style89_ritual_ring_490` / `style89_ritual_puff_490` dust emitters; call
/// [`ai_cultist_ritual_spawn_after_dust`] right after them.
#[allow(dead_code)] // wired by the projectile.rs `89 =>` arm (CROSS_FILE follow-up, C0081)
pub(crate) fn ai_cultist_ritual_pre_dust(
    p: &mut Projectile,
    npcs: &[Npc],
    any_dragon: bool,
    hostile_local: bool,
) {
    ritual_step(p, npcs, any_dragon, hostile_local);
}

/// C0081 — phase 2: the FTW `Next(3)` draw (`NPC.cs:81731`) for the spawn
/// queued by [`ai_cultist_ritual_pre_dust`] on tick 300, AFTER the ring/puff
/// dust emitters. A no-op on every other tick / when no spawn was queued.
#[allow(dead_code)] // wired by the projectile.rs `89 =>` arm (CROSS_FILE follow-up, C0081)
pub(crate) fn ai_cultist_ritual_spawn_after_dust(
    p: &mut Projectile,
    rng: &mut dyn DropRng,
    ftw: bool,
) {
    if p.ai[0] == 300.0 && p.ai[1] != -1.0 && p.wants_ritual_npc_spawn.is_some() {
        roll_ritual_ftw(p, rng, ftw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;
    use tr_core::TILE_PX;

    struct Recorder {
        draws: Vec<(i32, i32)>,
    }
    impl DropRng for Recorder {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            1
        }
        fn next_float(&mut self) -> f32 {
            0.5
        }
    }

    fn proj() -> Projectile {
        let d = proj_data(crate::projectile::CULTIST_RITUAL).expect("the 490 row");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = crate::projectile::CULTIST_RITUAL;
        p.owner = 255;
        p.friendly = false;
        p.pos = Vec2::new(10.0 * TILE_PX, 10.0 * TILE_PX);
        p.vel = Vec2::ZERO;
        p.w = d.w;
        p.h = d.h;
        p.damage = 0;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.alpha = d.alpha;
        p.tile_collide = d.tile_collide;
        p.net_important = d.net_important;
        p.ignore_water = d.ignore_water;
        p
    }

    fn host() -> Npc {
        let mut n = Npc::new(crate::npc::NpcKind::AncientCultist, 0.0, 0.0, 1, 0.0);
        n.hp = n.max_hp;
        n
    }

    /// The row matches `SetDefaults` verbatim (`Projectile.cs:5693-5704`).
    #[test]
    fn w4_d9_the_ritual_row_matches_set_defaults() {
        let d = proj_data(crate::projectile::CULTIST_RITUAL).unwrap();
        assert_eq!((d.w, d.h), (14.0, 14.0));
        assert_eq!(d.ai_style, 89);
        assert_eq!(d.alpha, 255);
        assert!(d.ignore_water);
        assert!(!d.tile_collide);
        assert_eq!(d.time_left, 600);
        assert!(d.net_important);
    }

    /// The 300-tick spawn (no dragon → 454) + the 320-tick kill.
    #[test]
    fn w4_d9_the_ritual_spawns_and_dies() {
        let mut p = proj();
        p.ai[1] = 0.0; // a valid host index
        let npcs = vec![host()];
        let mut rng = Recorder { draws: Vec::new() };
        for _ in 0..300 {
            ai_cultist_ritual(&mut p, &npcs, false, true, &mut rng, false);
        }
        let req = p.wants_ritual_npc_spawn.expect("the 300-tick spawn");
        assert_eq!(req.0, 454, "the dragon head");
        for _ in 0..20 {
            ai_cultist_ritual(&mut p, &npcs, false, true, &mut rng, false);
        }
        assert!(!p.active, "the ritual dies at 320");
    }

    /// The 300-tick spawn with a dragon alive → the squidhead 521.
    #[test]
    fn w4_d9_the_ritual_spawns_the_squidhead_when_a_dragon_lives() {
        let mut p = proj();
        p.ai[1] = 0.0;
        let npcs = vec![host()];
        let mut rng = Recorder { draws: Vec::new() };
        for _ in 0..300 {
            ai_cultist_ritual(&mut p, &npcs, true, true, &mut rng, false);
        }
        assert_eq!(p.wants_ritual_npc_spawn.expect("the 300-tick spawn").0, 521, "the squidhead");
    }

    /// c18677 — `Projectile.cs:32869`: the `Main.netMode != 1` guard skips
    /// the 300-tick spawn on a client (`hostile_local == false`) while the
    /// 320-tick kill stays independent.
    #[test]
    fn c18677_the_ritual_spawn_requires_authority() {
        let mut p = proj();
        p.ai[1] = 0.0;
        let npcs = vec![host()];
        let mut rng = Recorder { draws: Vec::new() };
        for _ in 0..300 {
            ai_cultist_ritual(&mut p, &npcs, false, false, &mut rng, false);
        }
        assert!(p.wants_ritual_npc_spawn.is_none(), "a client never queues the spawn");
        assert!(p.active, "the client marker survives past 300");
        for _ in 0..20 {
            ai_cultist_ritual(&mut p, &npcs, false, false, &mut rng, false);
        }
        assert!(!p.active, "the 320 kill still fires on a client");
    }

    /// The host-validity kill: a dead host kills the marker.
    #[test]
    fn w4_d9_the_ritual_host_validity_dead() {
        let mut p = proj();
        p.ai[1] = 0.0;
        let mut h = host();
        h.hp = 0;
        let npcs = vec![h];
        let mut rng = Recorder { draws: Vec::new() };
        ai_cultist_ritual(&mut p, &npcs, false, true, &mut rng, false);
        assert!(!p.active, "a dead host kills the marker");
    }

    /// The host-validity kill: a wrong-kind host kills the marker.
    #[test]
    fn w4_d9_the_ritual_host_validity_wrong_kind() {
        let mut p = proj();
        p.ai[1] = 0.0;
        let mut h = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        h.hp = h.max_hp;
        let npcs = vec![h];
        let mut rng = Recorder { draws: Vec::new() };
        ai_cultist_ritual(&mut p, &npcs, false, true, &mut rng, false);
        assert!(!p.active, "a non-cultist host kills the marker");
    }

    /// `Main.npc[ai[1]].active` (`Projectile.cs:32895`): the host rides
    /// `Npc::uid`, so a compaction (a dead NPC ahead of it) cannot
    /// re-target the read onto the wrong Vec slot.
    #[test]
    fn w4_d9_the_ritual_host_resolves_by_uid() {
        let mut p = proj();
        p.ai[1] = 17.0; // the boss's uid, NOT its vec index
        let filler = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        let mut boss = host();
        boss.uid = 17;
        let npcs = vec![filler, boss];
        let mut rng = Recorder { draws: Vec::new() };
        ai_cultist_ritual(&mut p, &npcs, false, true, &mut rng, false);
        assert!(p.active, "the uid host keeps the marker alive");
    }

    /// A uid no live NPC carries (the boss despawned) is the `!active` arm.
    #[test]
    fn w4_d9_the_ritual_host_uid_gone() {
        let mut p = proj();
        p.ai[1] = 99.0;
        let npcs = vec![host()];
        let mut rng = Recorder { draws: Vec::new() };
        ai_cultist_ritual(&mut p, &npcs, false, true, &mut rng, false);
        assert!(!p.active, "a missing uid host kills the marker");
    }

    /// The cancel form (ai[1]==-1): the alpha fades up and dies at 255.
    #[test]
    fn w4_d9_the_ritual_cancel_fades_out() {
        let mut p = proj();
        p.ai[1] = -1.0;
        p.alpha = 0;
        let npcs: Vec<Npc> = Vec::new();
        let mut rng = Recorder { draws: Vec::new() };
        // +12/tick from 0: 22 ticks reach 264 → clamp 255 → kill.
        for _ in 0..22 {
            ai_cultist_ritual(&mut p, &npcs, false, true, &mut rng, false);
        }
        assert!(!p.active, "the cancel form dies at alpha 255");
    }

    /// The first-tick sound latch (Item123).
    #[test]
    fn w4_d9_the_ritual_sound_latch() {
        let mut p = proj();
        p.ai[1] = 0.0;
        let npcs = vec![host()];
        let mut rng = Recorder { draws: Vec::new() };
        ai_cultist_ritual(&mut p, &npcs, false, true, &mut rng, false);
        assert_eq!(p.wants_sound, Some((2, 123, p.pos.x, p.pos.y, 0.0, 1.0)));
        assert_eq!(p.local_ai[1], 1.0);
    }

    /// C0081 — on For-the-Worthy worlds the FTW `Next(3)` draw
    /// (`NPC.cs:81731`) must land AFTER the tick-300 ring/puff dust draws
    /// (`Projectile.cs:32813-32868`) and BEFORE the spawn drain. The staged
    /// pre/post-dust pair defers the draw to `ai_cultist_ritual_spawn_after_
    /// dust`; here the dust draws are represented by two Recorder draws
    /// between the phases.
    #[test]
    fn a5_c0081_ftw_roll_after_ring_and_puff_dust() {
        let mut p = proj();
        p.ai[1] = 0.0;
        let npcs = vec![host()];
        let mut rng = Recorder { draws: Vec::new() };
        for _ in 0..299 {
            ai_cultist_ritual_pre_dust(&mut p, &npcs, false, true);
        }
        assert!(rng.draws.is_empty(), "no FTW draw before tick 300");
        // Tick 300: pre-dust queues the raw vanilla spawn, draws nothing.
        ai_cultist_ritual_pre_dust(&mut p, &npcs, false, true);
        assert_eq!(p.ai[0], 300.0);
        let (cx, cy) = (
            (p.pos.x + p.w * 0.5) as i32 as f32,
            (p.pos.y + p.h * 0.5) as i32 as f32,
        );
        assert_eq!(
            p.wants_ritual_npc_spawn,
            Some((454u16, cx, cy)),
            "the raw spawn is queued before the dust"
        );
        assert!(rng.draws.is_empty(), "the FTW Next(3) waits for the dust emitters");
        // Stand-ins for the dispatch's ring + puff dust draws (this module
        // does not own the dust pool); they must precede the Next(3).
        rng.next_range(-10, 11);
        rng.next_range(0, 8);
        // Post-dust: the Next(3) roll lands after the dust draws.
        ai_cultist_ritual_spawn_after_dust(&mut p, &mut rng, true);
        assert_eq!(
            rng.draws,
            vec![(-10, 11), (0, 8), (0, 3)],
            "Next(3) is drawn after the ring/puff dust"
        );
        assert_eq!(p.wants_ritual_npc_spawn.expect("spawn queued").0, 454);
        // Tick 301: the post-dust hook is a no-op (no second Next(3) draw).
        ai_cultist_ritual_pre_dust(&mut p, &npcs, false, true);
        ai_cultist_ritual_spawn_after_dust(&mut p, &mut rng, true);
        assert_eq!(
            rng.draws,
            vec![(-10, 11), (0, 8), (0, 3)],
            "no extra FTW draw on tick 301"
        );
        assert!(p.active);
    }

    /// C0081 — the legacy single-call entry keeps its old immediate FTW
    /// roll for existing callers (one `Next(3)` at tick 300, none before).
    #[test]
    fn a5_c0081_legacy_entry_draws_ftw_next3_once_at_tick_300() {
        let mut p = proj();
        p.ai[1] = 0.0;
        let npcs = vec![host()];
        let mut rng = Recorder { draws: Vec::new() };
        for _ in 0..299 {
            ai_cultist_ritual(&mut p, &npcs, false, true, &mut rng, true);
        }
        assert!(rng.draws.is_empty(), "no draw before tick 300");
        ai_cultist_ritual(&mut p, &npcs, false, true, &mut rng, true);
        assert_eq!(rng.draws, vec![(0, 3)], "legacy entry keeps the single call");
        assert_eq!(p.wants_ritual_npc_spawn.expect("spawn queued").0, 454);
    }
}
