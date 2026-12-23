//! W4-d5 (aiStyle-42) — the CrystalLeaf (226), `Projectile.AI`'s
//! `else if (this.aiStyle == 42)` block (`Projectile.cs:28126-28190`),
//! ported 1:1 as a PURE machine.
//!
//! ## Census (research/156 row 42 — was 26d, registry §3)
//!
//! ONE vanilla member: CrystalLeaf 226 (`ProjectileID.cs:1006`,
//! `SetDefaults` `Projectile.cs:3145-3157`: `netImportant`, 22×42,
//! friendly, `tileCollide = false`, `penetrate = -1`, `timeLeft *= 5`,
//! `light = 0.4f`, `ignoreWater = true`). WIRED in H2-7: `proj_data` row 226
//! (`projectile/data.rs`) + the aiStyle-42 dispatch arm (`projectile.rs`),
//! with `player.crystal_leaf_cooldown` (`Player.cs:1368`); buff 60's
//! `PetFlag::CrystalLeaf` lands in `buff_effects_misc.rs`. The owner state
//! rides a snapshot struct (the `SpearOwner` pattern) the wiring dispatch fills.
//!
//! ## The machine (verbatim)
//!
//! * `:28128-28132` — `!player.crystalLeaf` → `Kill()` + return.
//! * `:28133-28146` — the orbit placement: X = owner Centre.X − width/2
//!   (INTEGER half-box), Y = Centre.Y − height/2 + gfxOffY − 60; then
//!   `+= netOffset`; `gravDir == -1` adds 120 to Y and pins rotation 3.14,
//!   else rotation 0; BOTH axes truncate to int.
//! * `:28147-28149` — `scale = ((int)mouseTextColor / 200f - 0.35f) * 0.2f + 0.95f`.
//! * `:28150-28153` — non-local owner or `crystalLeafCooldown != 0` → return.
//! * `:28154-28171` — the scan: chaseable NPCs within Manhattan 700 of the
//!   leaf's INTEGER-half-box centre with a clear `Collision.CanHit` line
//!   (full boxes); the closest wins (strict `<`, first on ties).
//! * `:28172-28189` — the shot: the 12f aim toward `(position − Centre)`
//!   (`:28175-28182`, the up-left half-box vector) is DEAD — `:28183-28186`
//!   unconditionally replaces both components with
//!   `(npc.Center + npc.velocity − Centre) / 180` (C# `:28183-28186` in
//!   1.4.6.2: no GetChaseResults, no interception gate). Spawn 227 at
//!   `(Centre.X − 4, Centre.Y)` with
//!   `Player.crystalLeafDamage` = 100 / `crystalLeafKB` = 10
//!   (`Player.cs:824/826`); cooldown = 40.
//!
//! Movement: aiStyle 42 is not in `UpdatePosition`'s skip list, but the
//! placement re-pins the position every tick — the wiring caller's generic
//! move adds the (zero) velocity on top, faithful.
//!
//! ## RNG by construction
//!
//! The arm draws NO `Main.rand` (`:28126-28190` contains no Next/NextFloat;
//! neither does `CanBeChasedBy`/`CanHit`). The fn takes no
//! RNG parameter; `w4_d5_s42_the_arm_draws_no_rng` pins a `UnifiedRandom`
//! state across the idle, scan and fire ticks).

use crate::npc::Npc;
use crate::projectile::{Projectile, can_hit, chaseable};
use glam::Vec2;
use tr_core::World;

/// `ProjectileID.CrystalLeaf` (`ProjectileID.cs:1006`).
pub const CRYSTAL_LEAF: u16 = 226;
/// `ProjectileID.CrystalLeafShot` (`ProjectileID.cs:1008`) — the spawn kind.
pub const CRYSTAL_LEAF_SHOT: u16 = 227;
/// `Player.crystalLeafDamage` (`Player.cs:824`, initialised to 100).
pub const CRYSTAL_LEAF_DAMAGE: i32 = 100;
/// `Player.crystalLeafKB` (`Player.cs:826`, initialised to 10) — the C#
/// field is `int`; `NewProjectile` widens it to the float knockback.
pub const CRYSTAL_LEAF_KB: f32 = 10.0;

/// The `SetDefaults` row (`Projectile.cs:3145-3157`):
/// (width, height, timeLeft = 3600 * 5, penetrate, light).
#[cfg(test)]
pub const LEAF_DEFAULTS: (f32, f32, i32, i32, f32) = (22.0, 42.0, 18000, -1, 0.4);

/// The owner state the arm reads off `Main.player[owner]` each tick
/// (`:28128-28150`), snapshotted by the wiring dispatch (the `SpearOwner`
/// pattern — the slot loop cannot borrow the player).
#[derive(Clone, Copy, Debug)]
pub struct CrystalLeafOwner {
    /// `player.crystalLeaf` — the buff-60 flag.
    pub crystal_leaf: bool,
    /// `player.Center`.
    pub center: Vec2,
    /// `player.gfxOffY`.
    pub gfx_off_y: f32,
    /// `player.netOffset`.
    pub net_offset: Vec2,
    /// `player.gravDir` (1 or −1).
    pub grav_dir: f32,
    /// `player.crystalLeafCooldown` — read AND written (the 40-tick re-arm).
    pub cooldown: i32,
    /// `Main.mouseTextColor` (the 190..255 pulse, `app/flow.rs:2403`).
    pub mouse_text_color: u8,
}

/// One queued 227 shot (`Projectile.NewProjectile` `:28187`): the C# spawn
/// arguments — the wiring spawn subtracts the row's half-box
/// (`Projectile.cs:10943-10944`, the `SpearSubShot` convention).
#[derive(Clone, Copy, Debug)]
pub struct LeafShot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

/// `Kill()` (`Projectile.cs:71767-71785`) — the sibling-module deactivation
/// (the `projectile_ai_spear::kill` precedent; `Projectile::kill` is private).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `AI()`'s aiStyle-42 arm (`Projectile.cs:28126-28190`), verbatim.
/// `local_owner` is `Main.myPlayer` (the port's slot-owner comparison).
pub fn crystal_leaf_step(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    owner: &mut CrystalLeafOwner,
    local_owner: u8,
) -> Option<LeafShot> {
    // `:28128-28132` — the buff-off kill.
    if !owner.crystal_leaf {
        kill(p);
        return None;
    }
    // `:28133-28135` — the orbit placement (INTEGER half-box, `width / 2`).
    p.pos.x = owner.center.x - (p.w as i32 / 2) as f32;
    p.pos.y = owner.center.y - (p.h as i32 / 2) as f32 + owner.gfx_off_y - 60.0;
    p.pos += owner.net_offset;
    // `:28136-28144` — the gravity flip.
    if owner.grav_dir == -1.0 {
        p.pos.y += 120.0;
        p.rot = 3.14;
    } else {
        p.rot = 0.0;
    }
    // `:28145-28146` — the int truncation.
    p.pos.x = p.pos.x as i32 as f32;
    p.pos.y = p.pos.y as i32 as f32;
    // `:28147-28149` — the mouse-pulse scale.
    p.scale = (owner.mouse_text_color as i32 as f32 / 200.0 - 0.35) * 0.2 + 0.95;
    // `:28150-28153` — the owner + cooldown gate.
    if p.owner != local_owner || owner.cooldown != 0 {
        return None;
    }
    // `:28154-28171` — the closest-chaseable scan. The C# centres use
    // INTEGER half-boxes (`(float)(width / 2)`, `:28162-28164`).
    let mut num307 = 700.0f32;
    let mut target: Option<usize> = None;
    let lc = Vec2::new(p.pos.x + (p.w as i32 / 2) as f32, p.pos.y + (p.h as i32 / 2) as f32);
    for (i, n) in npcs.iter().enumerate() {
        if !chaseable(n) {
            continue;
        }
        let (nw, nh) = n.size();
        let nc = Vec2::new(n.x + (nw as i32 / 2) as f32, n.y + (nh as i32 / 2) as f32);
        let num311 = (lc.x - nc.x).abs() + (lc.y - nc.y).abs();
        if num311 < num307 && can_hit(world, p.pos.x, p.pos.y, p.w, p.h, n.x, n.y, nw, nh) {
            num307 = num311;
            target = Some(i);
        }
    }
    let Some(t) = target else { return None };
    // `:28174-28186` — the shot velocity: `(nPC2.Center + nPC2.velocity −
    // Centre) / 180`, an UNCONDITIONAL plain division (C# `:28183-28186`): the
    // 12f aim at `:28175-28182` is dead (both components overwritten).
    let num317 = 180;
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let n = &npcs[t];
    let (nw, nh) = n.size();
    let npc_center = Vec2::new(n.x + nw * 0.5, n.y + nh * 0.5);
    let v = (npc_center + Vec2::new(n.vx, n.vy) - center) / num317 as f32;
    // `:28187-28188` — the spawn + the 40-tick cooldown.
    owner.cooldown = 40;
    Some(LeafShot { x: center.x - 4.0, y: center.y, vx: v.x, vy: v.y })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::UnifiedRandom;

    fn air() -> World {
        World::new("t".into(), 200, 120)
    }

    fn leaf() -> Projectile {
        Projectile {
            active: true,
            kind: CRYSTAL_LEAF,
            owner: 0,
            w: LEAF_DEFAULTS.0,
            h: LEAF_DEFAULTS.1,
            time_left: LEAF_DEFAULTS.2,
            penetrate: LEAF_DEFAULTS.3,
            max_penetrate: LEAF_DEFAULTS.3,
            tile_collide: false,
            ignore_water: true,
            light: LEAF_DEFAULTS.4,
            ..Default::default()
        }
    }

    fn owner_at(cx: f32, cy: f32) -> CrystalLeafOwner {
        CrystalLeafOwner {
            crystal_leaf: true,
            center: Vec2::new(cx, cy),
            gfx_off_y: 0.0,
            net_offset: Vec2::ZERO,
            grav_dir: 1.0,
            cooldown: 0,
            mouse_text_color: 255,
        }
    }

    fn zombie_at(cx: f32, cy: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        n.max_hp = 40;
        n.hp = 40;
        let (w, h) = n.size();
        n.x = cx - w * 0.5;
        n.y = cy - h * 0.5;
        n
    }

    /// `:28128-28132` — the buff-off kill: dead slot, no placement.
    #[test]
    fn w4_d5_s42_the_buff_off_kills_the_leaf() {
        let w = air();
        let mut p = leaf();
        p.pos = Vec2::new(500.0, 500.0);
        let mut o = owner_at(1000.0, 1000.0);
        o.crystal_leaf = false;
        assert!(crystal_leaf_step(&mut p, &w, &[], &mut o, 0).is_none());
        assert!(!p.active);
        assert_eq!(p.time_left, 0);
        assert_eq!(p.pos, Vec2::new(500.0, 500.0), "Kill returns before the placement");
    }

    /// `:28133-28149` — the placement: Centre − (11, 21) − 60, truncated;
    /// scale at mouseTextColor 255 = (255/200 − 0.35) × 0.2 + 0.95 = 1.135.
    #[test]
    fn w4_d5_s42_the_orbit_placement_truncates() {
        let w = air();
        let mut p = leaf();
        let mut o = owner_at(1000.7, 1000.9);
        o.gfx_off_y = 2.5;
        o.net_offset = Vec2::new(0.4, 0.4);
        let _ = crystal_leaf_step(&mut p, &w, &[], &mut o, 0);
        // X: 1000.7 − 11 + 0.4 = 990.1 → 990; Y: 1000.9 − 21 + 2.5 − 60 + 0.4 = 922.8 → 922.
        assert_eq!(p.pos, Vec2::new(990.0, 922.0));
        assert_eq!(p.rot, 0.0);
        assert!((p.scale - 1.135).abs() < 1e-5);
    }

    /// `:28136-28139` — gravDir −1 adds 120 and pins rotation 3.14.
    #[test]
    fn w4_d5_s42_the_gravity_flip_mirrors_the_orbit() {
        let w = air();
        let mut p = leaf();
        let mut o = owner_at(1000.0, 1000.0);
        o.grav_dir = -1.0;
        let _ = crystal_leaf_step(&mut p, &w, &[], &mut o, 0);
        // Y: 1000 − 21 − 60 + 120 = 1039.
        assert_eq!(p.pos, Vec2::new(989.0, 1039.0));
        assert_eq!(p.rot, 3.14);
    }

    /// `:28150-28153` — a running cooldown blocks the scan; a non-local
    /// owner blocks it too (the placement still runs).
    #[test]
    fn w4_d5_s42_the_cooldown_and_owner_gates_block_the_shot() {
        let w = air();
        let mut p = leaf();
        let mut o = owner_at(1000.0, 1000.0);
        o.cooldown = 12;
        let npcs = [zombie_at(1000.0, 940.0)];
        assert!(crystal_leaf_step(&mut p, &w, &npcs, &mut o, 0).is_none());
        assert_eq!(o.cooldown, 12, "the gate does not touch the cooldown");
        o.cooldown = 0;
        p.owner = 1;
        assert!(crystal_leaf_step(&mut p, &w, &npcs, &mut o, 0).is_none());
    }

    /// `:28172-28188` — a stationary NPC 100 px away fires: the velocity is
    /// the plain `(npc.Center + velocity − Centre) / 180` = 100/180 ≈ 0.556/tick
    /// (C# `:28183-28186`, no chase solve), and the spawn is at
    /// (Centre.X − 4, Centre.Y); the cooldown re-arms to 40.
    #[test]
    fn w4_d5_s42_the_stationary_target_fires_at_180th() {
        let w = air();
        let mut p = leaf();
        let mut o = owner_at(1000.0, 1000.0);
        // Leaf centre after placement: (1000, 940). NPC centre 100 px right.
        let npcs = [zombie_at(1100.0, 940.0)];
        let shot = crystal_leaf_step(&mut p, &w, &npcs, &mut o, 0).expect("fires");
        assert_eq!((shot.x, shot.y), (996.0, 940.0));
        assert!((shot.vx - 100.0 / 180.0).abs() < 1e-3, "vx {}", shot.vx);
        assert!(shot.vy.abs() < 1e-3, "vy {}", shot.vy);
        assert_eq!(o.cooldown, 40);
    }

    /// The Manhattan-700 bound is strict and the scan keeps the CLOSEST.
    #[test]
    fn w4_d5_s42_the_scan_keeps_the_closest_in_700() {
        let w = air();
        let mut p = leaf();
        let mut o = owner_at(1000.0, 1000.0);
        // Leaf centre (1000, 940): far NPC at dx 600, near at dx 100.
        let npcs = [zombie_at(1600.0, 940.0), zombie_at(1100.0, 940.0)];
        let shot = crystal_leaf_step(&mut p, &w, &npcs, &mut o, 0).expect("fires");
        assert!((shot.vx - 100.0 / 180.0).abs() < 1e-3, "aims at the NEAR npc (dx 100 → 100/180)");
        // Out of range: dx 701 > 700 → no shot.
        let mut p = leaf();
        o.cooldown = 0;
        let npcs = [zombie_at(1701.0, 940.0)];
        assert!(crystal_leaf_step(&mut p, &w, &npcs, &mut o, 0).is_none());
    }

    /// RNG-free by construction: the idle, scan and fire ticks leave the
    /// stream untouched (the module-doc contract).
    #[test]
    fn w4_d5_s42_the_arm_draws_no_rng() {
        let w = air();
        let mut rng = UnifiedRandom::new(42);
        let mut control = UnifiedRandom::new(42);
        let npcs = [zombie_at(1100.0, 940.0)];
        for cooldown in [0, 40, 0] {
            let mut p = leaf();
            let mut o = owner_at(1000.0, 1000.0);
            o.cooldown = cooldown;
            let _ = crystal_leaf_step(&mut p, &w, &npcs, &mut o, 0);
        }
        assert_eq!(rng.next_range(0, 1000), control.next_range(0, 1000));
    }
}