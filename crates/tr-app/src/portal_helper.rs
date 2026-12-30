//! Portal Gun portal helper (`Terraria/GameContent/PortalHelper.cs:64-214,
//! 396-459`): `UpdatePortalPoints`, `TryGoingThroughPortals` (player/NPC) and
//! `SyncPortalsOnPlayerJoin`, plus the `96`+`13` (client player) and `100`+`23`
//! (host NPC) sync tails. A09-0027.
//!
//! Ticked from `world_sim::player::update_player_body` head (C#
//! `PortalHelper.UpdatePortalPoints()` runs once per tick in
//! `UpdateInMainThread`, `Main.cs:17551`; `Player.TryPortalJumping` runs in
//! `Player.Update`, `Player.cs:24878`; `NPC.TryPortalJumping` runs in
//! `NPC.UpdateNPC` for town NPCs when `netMode != 1`, `NPC.cs:91655/96559`).
//! Residual: `Projectile.cs:34947` `SyncPortalSections` (section catch-up for
//! everyone when a new portal lands) is not wired.

use glam::Vec2;

use crate::app::{App, NetRole};
use crate::collision::{check_aabb_v_line_collision, tile_collision};
use crate::orchestrator_dust::to_rotation_vector2;

/// `MathHelper.WrapAngle` (same transcription as `npc_ai_style16.rs`).
fn wrap_angle(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    if angle > -PI && angle <= PI {
        return angle;
    }
    let rem = angle - (angle / TAU).round_ties_even() * TAU;
    if rem <= -PI {
        rem + TAU
    } else if rem > PI {
        rem - TAU
    } else {
        rem
    }
}

/// `PortalHelper.UpdatePortalPoints` (`PortalHelper.cs:64-98`): rebuild
/// `FoundPortals[256, 2]` from the type-602 projectiles (`ai[1]` is the form
/// 0/1, `owner` the player slot) and decay both cooldown tables (`:72-85`).
pub(crate) fn update_portal_points(app: &mut App) {
    let mut found = [[-1i32; 2]; 256];
    for (slot, p) in app.projectiles.slots().iter().enumerate() {
        if p.active && p.kind == 602 && p.ai[1] >= 0.0 && p.ai[1] <= 1.0 {
            // `(int)projectile.ai[1]` — truncation toward zero.
            let form = p.ai[1] as i32;
            if (0..=1).contains(&form) {
                found[p.owner as usize][form as usize] = slot as i32;
            }
        }
    }
    let mut any = false;
    for row in found.iter() {
        if row[0] != -1 && row[1] != -1 {
            any = true;
        }
    }
    for c in app.portal_cooldown_players.iter_mut() {
        if *c > 0 {
            *c -= 1;
        }
    }
    for c in app.portal_cooldown_npcs.iter_mut() {
        if *c > 0 {
            *c -= 1;
        }
    }
    app.portal_points = found;
    app.portal_any_at_all = any;
}

/// `PortalHelper.GetPortalEdges` (`PortalHelper.cs:396-401`).
fn portal_edges(position: Vec2, angle: f32) -> (Vec2, Vec2) {
    let vector = to_rotation_vector2(angle);
    (position + vector * -22.0, position + vector * 22.0)
}

/// `PortalHelper.GetPortalOutingPoint` (`PortalHelper.cs:403-433`): the
/// destination corner and the facing bonus `(bonusX, bonusY)` for a portal's
/// angle octant.
fn portal_outing_point(size: Vec2, portal_position: Vec2, portal_angle: f32) -> (Vec2, i32, i32) {
    // C0871 / `PortalHelper.cs:405` — `(int)Math.Round(WrapAngle(portalAngle)
    // / ((float)Math.PI / 4f))`: the float quotient is promoted to double and
    // Math.Round defaults to MidpointRounding.ToEven (banker's rounding).
    let num = (wrap_angle(portal_angle) / (std::f32::consts::PI / 4.0)).round_ties_even() as i32;
    match num {
        -2 | 2 => {
            let bonus_x = if num != 2 { 1 } else { -1 };
            let bonus_y = 0;
            let out =
                portal_position + Vec2::new(if num == 2 { -size.x } else { 0.0 }, -size.y / 2.0);
            (out, bonus_x, bonus_y)
        }
        0 | 4 => {
            let bonus_x = 0;
            let bonus_y = if num == 0 { 1 } else { -1 };
            let out =
                portal_position + Vec2::new(-size.x / 2.0, if num == 0 { 0.0 } else { -size.y });
            (out, bonus_x, bonus_y)
        }
        -3 | 3 => {
            let bonus_x = if num == -3 { 1 } else { -1 };
            let bonus_y = -1;
            let out = portal_position
                + Vec2::new(if num == -3 { 0.0 } else { -size.x }, -size.y);
            (out, bonus_x, bonus_y)
        }
        -1 | 1 => {
            let bonus_x = if num == -1 { 1 } else { -1 };
            let bonus_y = 1;
            let out = portal_position
                + Vec2::new(if num == -1 { 0.0 } else { -size.x }, 0.0);
            (out, bonus_x, bonus_y)
        }
        _ => (portal_position, 0, 0),
    }
}

/// One entity's passage result: the destination vector, the portal colour
/// index (`num4`), the flipped parity index (`lastPortalColorIndex`), the
/// matched portal owner slot `i`, the outward bonus and the gravity sign.
struct Passage {
    dest: Vec2,
    color_index: i32,
    last_color_index: i32,
    owner_slot: usize,
    bonus: Vec2,
    bonus_y: i32,
    num: i32,
    angle: f32,
}

/// `PortalHelper.TryGoingThroughPortals`'s shared entity walk
/// (`PortalHelper.cs:105-181`). `size` is `ent.Size`, `velocity` the pre-pass
/// velocity, `num` the player's `gravDir` (`1` for NPCs), `is_player` picks
/// the cooldown table.
#[allow(clippy::too_many_arguments)]
fn find_portal_passage(
    app: &App,
    x: f32,
    y: f32,
    size: Vec2,
    velocity: Vec2,
    num: i32,
    is_player: bool,
) -> Option<Passage> {
    if !app.portal_any_at_all {
        return None;
    }
    let world = &app.world;
    let slots = app.projectiles.slots();
    for i in 0..256usize {
        let a = app.portal_points[i][0];
        let b = app.portal_points[i][1];
        if a == -1 || b == -1 {
            continue;
        }
        // `:122` — the per-owner cooldown gate (player / NPC table).
        let cd_blocks = if is_player {
            app.portal_cooldown_players[i] > 0
        } else {
            i >= app.portal_cooldown_npcs.len() || app.portal_cooldown_npcs[i] > 0
        };
        if cd_blocks {
            continue;
        }
        for j in 0..2usize {
            let pi = app.portal_points[i][j];
            if pi < 0 || (pi as usize) >= slots.len() {
                continue;
            }
            let projectile = &slots[pi as usize];
            if !projectile.active {
                continue;
            }
            let (cx, cy) = projectile.center();
            let (start, end) = portal_edges(Vec2::new(cx, cy), projectile.ai[0]);
            // `:130` — `CheckAABBvLineCollision(ent.position + ent.velocity,
            // ent.Size, start, end, 2f, ref collisionPoint)`.
            if !check_aabb_v_line_collision(
                [x + velocity.x, y + velocity.y],
                [size.x, size.y],
                [start.x, start.y],
                [end.x, end.y],
                2.0,
            ) {
                continue;
            }
            let pi2 = app.portal_points[i][1 - j];
            if pi2 < 0 || (pi2 as usize) >= slots.len() {
                continue;
            }
            let projectile2 = &slots[pi2 as usize];
            if !projectile2.active {
                continue;
            }
            let (p2x, p2y) = projectile2.center();
            let p2_center = Vec2::new(p2x, p2y);
            // `:135` — `ent.Hitbox.Distance(projectile.Center)`: the ENTRY
            // portal (`projectile`), not the exit portal `projectile2`.
            let num2 = crate::npc_ai_style64::rect_distance(
                x as i32,
                y as i32,
                size.x as i32,
                size.y as i32,
                cx,
                cy,
            );
            let (outing, bonus_x, bonus_y) =
                portal_outing_point(size, p2_center, projectile2.ai[0]);
            let bonus = Vec2::new(bonus_x as f32, bonus_y as f32);
            // `:136` — `GetPortalOutingPoint(...) + Vector2.Normalize(new
            // Vector2(bonusX, bonusY)) * num2`.
            let dest = outing + bonus.normalize_or_zero() * num2;
            // `:137-156` — the four 16-px tile-collision probes.
            let mut clear = true;
            for probe in [
                Vec2::new(16.0, 0.0),
                Vec2::new(-16.0, 0.0),
                Vec2::new(0.0, 16.0),
                Vec2::new(0.0, -16.0),
            ] {
                let tc = tile_collision(
                    world,
                    [dest.x - probe.x, dest.y - probe.y],
                    [probe.x, probe.y],
                    size.x,
                    size.y,
                    true,
                    true,
                );
                if tc.vel != [probe.x, probe.y] {
                    clear = false;
                    break;
                }
            }
            if !clear {
                continue;
            }
            // `:181-182` — `num4 = (int)(projectile2.owner * 2 + ai[1])`,
            // `lastPortalColorIndex = num4 + (num4 % 2 == 0 ? 1 : -1)`.
            let num4 = (projectile2.owner as i32) * 2 + projectile2.ai[1] as i32;
            let last_portal_color_index = num4 + if num4 % 2 == 0 { 1 } else { -1 };
            return Some(Passage {
                dest,
                color_index: num4,
                last_color_index: last_portal_color_index,
                owner_slot: i,
                bonus,
                bonus_y,
                num,
                angle: projectile.ai[0],
            });
        }
    }
    None
}

/// The velocity rewrite (`PortalHelper.cs:157-180`) before the teleport: the
/// 0.1 speed floor, the outward `bonus` direction, the `ent.direction`
/// fallback and the `-num` Y rule.
fn portal_velocity(
    velocity: Vec2,
    angle: f32,
    bonus: Vec2,
    bonus_y: i32,
    num: i32,
    direction: i32,
) -> Vec2 {
    let num3 = 0.1f32;
    let mut vel = velocity;
    if vel == Vec2::ZERO {
        // `(projectile.ai[0] - PI/2).ToRotationVector2() * 0.1f`.
        vel = to_rotation_vector2(angle - std::f32::consts::FRAC_PI_2) * num3;
    }
    if vel.length() < num3 {
        vel = vel.normalize_or_zero() * num3;
    }
    let mut vector3 = bonus.normalize_or_zero();
    if vector3 == Vec2::ZERO {
        vector3 = Vec2::new(1.0, 0.0) * direction as f32;
    }
    vel = vector3 * vel.length();
    if (bonus_y == -num && vel.y.signum() != (-num) as f32) || vel.y.abs() < 0.1 {
        vel.y = (-num) as f32 * 0.1;
    }
    vel
}

/// `Player.TryPortalJumping` + `PortalHelper.TryGoingThroughPortals(player)`
/// (`Player.cs:57485-57491`, `PortalHelper.cs:183-194`). Runs for the local
/// player only (the C# caller gate `whoAmI == Main.myPlayer`).
pub(crate) fn try_portal_player(app: &mut App) {
    let (x, y, size, vel, dir, grav, allowed) = {
        let Some(p) = app.player.as_ref() else {
            return;
        };
        // `:57487` — `if (!mount.Active && !dead && !isLockedToATile)`;
        // `isLockedToATile` is `sitting || sleeping` (`Player.cs:4007-4017`).
        (
            p.x,
            p.y,
            Vec2::new(p.width, p.height),
            Vec2::new(p.vx, p.vy),
            p.facing,
            p.grav_dir as i32,
            !p.mount.is_active() && !p.dead && !p.sitting && !p.sleeping,
        )
    };
    if !allowed {
        return;
    }
    let Some(pass) = find_portal_passage(app, x, y, size, vel, grav, true) else {
        return;
    };
    let new_vel = portal_velocity(vel, pass.angle, pass.bonus, pass.bonus_y, pass.num, dir);
    // `:186-187` — `player.lastPortalColorIndex = lastPortalColorIndex;`
    // then `player.Teleport(vector, 4, num4)`. The pre-set flipped colour is
    // what `queue_teleport_effect` captures as the Entry `extraInfo2`; the
    // style-4 move then stores `num4` (the un-flipped wire colour).
    if let Some(p) = app.player.as_mut() {
        p.last_portal_color_index = pass.last_color_index;
        p.vx = new_vel.x;
        p.vy = new_vel.y;
        p.teleport_style_with_extra(pass.dest.x, pass.dest.y, 4, pass.color_index);
    }
    // Replay the Entry/Exit pair on `UpdatePlayers` (the `Player.Update`
    // stream — the rod / recall precedent).
    if let Some((ox, oy, nx, ny, style, e2, ei, mult)) =
        app.player.as_mut().and_then(|p| p.take_teleport_effect())
    {
        crate::main_dust::player_teleport(
            app,
            crate::main_dust::PlayerTeleportReq {
                old_x: ox,
                old_y: oy,
                new_x: nx,
                new_y: ny,
                style,
                extra_info2: e2,
                extra_info: ei,
                mult,
                key: crate::app::RngKey::UpdatePlayers,
            },
        );
    }
    // `:188-192` — `if (Main.netMode == 1) { SendData(96, ...);
    // SendData(13, ...); }`. The folded Host role (Host & Play) broadcasts the
    // same pair for its local player; SP (`NetRole::Off`) sends nothing.
    if !matches!(app.net, NetRole::Off) {
        let (vx, vy) = app
            .player
            .as_ref()
            .map_or((new_vel.x, new_vel.y), |p| (p.vx, p.vy));
        app.send_player_portal_teleport_96(
            pass.dest.x,
            pass.dest.y,
            pass.color_index as i16,
            vx,
            vy,
        );
        app.send_player_state_13_now();
    }
    // `:193` — `PortalCooldownForPlayers[i] = 10`.
    app.portal_cooldown_players[pass.owner_slot] = 10;
}

/// `NPC.TryPortalJumping` + `PortalHelper.TryGoingThroughPortals(npc)`
/// (`NPC.cs:91655`, `:96559-96565`, `PortalHelper.cs:195-210`): town NPCs
/// only, and not on a netMode 1 client (`Main.netMode != 1`).
pub(crate) fn try_portal_npcs(app: &mut App) {
    if matches!(app.net, NetRole::Client(_)) {
        return;
    }
    let count = app.npcs.len();
    for idx in 0..count {
        let is_town = app
            .npcs
            .get(idx)
            .is_some_and(|n| n.kind.is_town_npc_flag() && n.hp > 0);
        if !is_town {
            continue;
        }
        let (x, y, size, vel, dir) = {
            let n = &app.npcs[idx];
            let (w, h) = n.size();
            (
                n.x,
                n.y,
                Vec2::new(w, h),
                Vec2::new(n.vx, n.vy),
                n.facing,
            )
        };
        let Some(pass) = find_portal_passage(app, x, y, size, vel, 1, false) else {
            continue;
        };
        let mut new_vel = portal_velocity(vel, pass.angle, pass.bonus, pass.bonus_y, pass.num, dir);
        // `:206-209` — the NPC arm's upward boost after the pass.
        if pass.bonus_y == -1 && new_vel.y > -3.0 {
            new_vel.y = -3.0;
        }
        // `:197-199` — `lastPortalColorIndex = <flipped>` then
        // `Teleport(vector, 4, num4)`: the Entry reads the flipped colour,
        // the style-4 hand-off stores `num4` for the Exit.
        if let Some(n) = app.npcs.get_mut(idx) {
            n.last_portal_color_index = pass.last_color_index;
            n.vx = new_vel.x;
            n.vy = new_vel.y;
        }
        crate::main_dust::npc_teleport(
            app,
            crate::main_dust::NpcTeleportReq {
                index: idx,
                old_x: x,
                old_y: y,
                new_x: pass.dest.x,
                new_y: pass.dest.y,
                style: 4,
                extra_info: pass.color_index,
                key: crate::app::RngKey::UpdateNpcs,
            },
        );
        // `:200-204` — `if (Main.netMode == 2) { SendData(100, ...);
        // SendData(23, ...); }` (host-only inside the helper).
        app.send_npc_portal_teleport_100(
            idx as u16,
            pass.dest.x,
            pass.dest.y,
            pass.color_index as i16,
            new_vel.x,
            new_vel.y,
        );
        // `:205` — the C# writes `PortalCooldownForPlayers[i] = 10` in the NPC
        // arm too (the portal owner's slot `i`).
        app.portal_cooldown_players[pass.owner_slot] = 10;
    }
}

/// One 60 Hz portal tick (`UpdatePortalPoints` then the player / NPC passes).
pub(crate) fn portal_tick(app: &mut App) {
    update_portal_points(app);
    try_portal_player(app);
    try_portal_npcs(app);
}

/// `PortalHelper.SyncPortalsOnPlayerJoin` (`PortalHelper.cs:435-459`): the
/// `fluff = 1` section box around every active portal bolt/gate projectile
/// (`601`/`602`) the joining client does not hold yet, skipping sections in
/// `dont_include` (the join's main section list) and already latched ones.
pub(crate) fn sync_portals_on_player_join(
    slots: &[crate::projectile::Projectile],
    world_w: i32,
    world_h: i32,
    dont_include: &[(i32, i32)],
    already_sent: impl Fn(i32, i32) -> bool,
) -> Vec<(i32, i32)> {
    let gx = crate::net::stream_sections_x(world_w);
    let gy = crate::net::stream_sections_y(world_h);
    let fluff = 1;
    let mut out = Vec::new();
    for p in slots.iter() {
        if !p.active || (p.kind != 602 && p.kind != 601) {
            continue;
        }
        let (cx, cy) = p.center();
        // `Netplay.GetSectionX((int)(center.X / 16f))`.
        let sx = crate::net::section_x((cx / 16.0) as i32);
        let sy = crate::net::section_y((cy / 16.0) as i32);
        for j in (sx - fluff)..(sx + fluff + 1) {
            for k in (sy - fluff)..(sy + fluff + 1) {
                if j >= 0
                    && j < gx
                    && k >= 0
                    && k < gy
                    && !already_sent(j, k)
                    && !dont_include.contains(&(j, k))
                {
                    out.push((j, k));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;
    use tr_core::World;

    /// A 256×256 open-air world with the local player parked at `(px, py)` px.
    fn rig(px: f32, py: f32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let w = World::new("portal".into(), 256, 256);
        app.world = w;
        app.gfx_quality.max_dust_to_draw = 6000;
        let mut p = Player::spawn(&app.world);
        p.x = px;
        p.y = py;
        p.vx = -2.0;
        p.vy = 0.0;
        p.facing = -1;
        app.player = Some(p);
        app.camera = Vec2::new(px, py);
        app
    }

    /// Spawns the A09-0027 portal pair: vertical lines (`ai[0] = PI/2`) at
    /// `(100, 100)` (form 0) and `(400, 100)` (form 1), owned by slot 0.
    fn spawn_portal_pair(app: &mut App) {
        let d = crate::projectile::proj_data(602).expect("602 has data");
        app.projectiles
            .spawn_with_data_ai_owned(
                602,
                0,
                100.0 - d.w * 0.5,
                100.0 - d.h * 0.5,
                0.0,
                0.0,
                0,
                0.0,
                std::f32::consts::FRAC_PI_2,
                0.0,
            )
            .expect("portal 0 spawned");
        app.projectiles
            .spawn_with_data_ai_owned(
                602,
                0,
                400.0 - d.w * 0.5,
                100.0 - d.h * 0.5,
                0.0,
                0.0,
                0,
                0.0,
                std::f32::consts::FRAC_PI_2,
                1.0,
            )
            .expect("portal 1 spawned");
    }

    /// A09-0027 — `UpdatePortalPoints` records both forms for an owner and
    /// `TryGoingThroughPortals` moves the player to the paired portal with the
    /// style-4 teleport, the velocity rewrite and the 10-tick cooldown.
    #[test]
    fn a09_0027_update_portal_points_and_player_passage() {
        let mut app = rig(95.0, 90.0);
        let d = crate::projectile::proj_data(602).expect("602 has data");
        // Two vertical portal lines (`ai[0] = PI/2`): form 0 at (100, 100),
        // form 1 at (400, 100), both owned by slot 0.
        let p1 = app
            .projectiles
            .spawn_with_data_ai_owned(
                602,
                0,
                100.0 - d.w * 0.5,
                100.0 - d.h * 0.5,
                0.0,
                0.0,
                0,
                0.0,
                std::f32::consts::FRAC_PI_2,
                0.0,
            )
            .expect("portal 0 spawned");
        let p2 = app
            .projectiles
            .spawn_with_data_ai_owned(
                602,
                0,
                400.0 - d.w * 0.5,
                100.0 - d.h * 0.5,
                0.0,
                0.0,
                0,
                0.0,
                std::f32::consts::FRAC_PI_2,
                1.0,
            )
            .expect("portal 1 spawned");
        let _ = (p1, p2);
        update_portal_points(&mut app);
        let f0 = app.portal_points[0][0];
        let f1 = app.portal_points[0][1];
        assert!(f0 >= 0 && f1 >= 0, "both forms found: {f0}, {f1}");
        assert!(app.portal_any_at_all);
        try_portal_player(&mut app);
        let p = app.player.as_ref().unwrap();
        // `num4 = owner*2 + ai[1] = 1`; `last = 1 - 1 = 0`; the style-4
        // hand-off leaves `last_portal_color_index = num4 = 1`.
        assert_eq!(p.last_portal_color_index, 1, "style-4 stores num4");
        assert!(
            (p.vy + 0.1).abs() < 1e-6,
            "the |vy| < 0.1 rule pins |vy| to 0.1 * -gravDir, got {}",
            p.vy
        );
        assert!(p.portal_physics_flag, "style 4 arms portalPhysicsFlag");
        // Entry centre (100, 100) lies inside the hitbox (95, 90, 20, 42), so
        // `num2 = ent.Hitbox.Distance(projectile.Center) == 0`; the exit outing
        // on portal2 (400, 100) is `(400 - w, 100 - h/2) = (380, 79)`.
        assert!(
            (p.x - 380.0).abs() < 0.01 && (p.y - 79.0).abs() < 0.01,
            "stepped through to the outing point: ({}, {})",
            p.x,
            p.y
        );
        assert_eq!(app.portal_cooldown_players[0], 10);
        // The cooldown blocks an immediate second pass on the same tick.
        let x_before = p.x;
        try_portal_player(&mut app);
        assert_eq!(app.player.as_ref().unwrap().x, x_before, "cooldown blocks the pass");
        assert_eq!(app.portal_cooldown_players[0], 10);
    }

    /// A09-0027 — `GetPortalOutingPoint` octants and `SyncPortalsOnPlayerJoin`
    /// section box (3×3 around each portal, skipping listed/sent sections).
    #[test]
    fn a09_0027_sync_portals_on_player_join_sections() {
        let size = Vec2::new(20.0, 42.0);
        let portal = Vec2::new(100.0, 100.0);
        // `ai[0] = PI/2` -> octant 2: bonusX -1, bonusY 0, outing = portal + (-w, -h/2).
        let (out, bx, by) = portal_outing_point(size, portal, std::f32::consts::FRAC_PI_2);
        assert_eq!((bx, by), (-1, 0));
        assert_eq!(out, portal + Vec2::new(-20.0, -21.0));
        // `ai[0] = 0` -> octant 0: bonusX 0, bonusY 1, outing = portal + (-w/2, 0).
        let (out, bx, by) = portal_outing_point(size, portal, 0.0);
        assert_eq!((bx, by), (0, 1));
        assert_eq!(out, portal + Vec2::new(-10.0, 0.0));

        let mut app = rig(0.0, 0.0);
        // 512×512 tiles -> section grid 2×3 (`sections_x = 512/200 = 2`).
        app.world = World::new("portal".into(), 512, 512);
        let d = crate::projectile::proj_data(602).expect("602 has data");
        // Portal centre (100, 100) px = tile (6, 6) -> section (0, 0).
        app.projectiles
            .spawn_with_data_ai_owned(
                602,
                0,
                100.0 - d.w * 0.5,
                100.0 - d.h * 0.5,
                0.0,
                0.0,
                0,
                0.0,
                0.0,
                0.0,
            )
            .expect("spawn");
        // Without exclusions: the 3×3 box around section (0, 0) is
        // -1..=1 on both axes and clamps to 0..=1 × 0..=1 (the 2×3 grid's
        // row 2 is never reached from the corner section).
        let got = sync_portals_on_player_join(
            app.projectiles.slots(),
            app.world.width,
            app.world.height,
            &[],
            |_, _| false,
        );
        assert_eq!(got, vec![(0, 0), (0, 1), (1, 0), (1, 1)]);
        // Already listed in dont_include or already latched: skipped.
        let got = sync_portals_on_player_join(
            app.projectiles.slots(),
            app.world.width,
            app.world.height,
            &[(0, 0)],
            |sx, sy| (sx, sy) == (0, 1),
        );
        assert_eq!(got, vec![(1, 0), (1, 1)]);
    }

    /// A5 C0002/C0053 — the exit offset `num2` is the hitbox distance to the
    /// ENTRY portal centre (`projectile.Center`, `PortalHelper.cs:135`), not
    /// the exit portal centre.
    #[test]
    fn a5_c0002_exit_offset_uses_entry_portal_center() {
        let mut app = rig(95.0, 130.0);
        spawn_portal_pair(&mut app);
        let (w, h) = {
            let p = app.player.as_mut().unwrap();
            p.vx = 0.0;
            p.vy = -20.0;
            (p.width, p.height)
        };
        update_portal_points(&mut app);
        let pass = find_portal_passage(
            &app,
            95.0,
            130.0,
            Vec2::new(w, h),
            Vec2::new(0.0, -20.0),
            1,
            true,
        )
        .expect("the swept hitbox crosses the entry portal line");
        // Hitbox (95, 130, w, h) is 30 px below the entry centre (100, 100);
        // distance to the exit centre (400, 100) would be ~285 px + 30.
        assert_eq!(pass.bonus, Vec2::new(-1.0, 0.0));
        let out_x = 400.0 - w;
        let out_y = 100.0 - h * 0.5;
        assert!(
            (pass.dest.x - (out_x - 30.0)).abs() < 0.01
                && (pass.dest.y - out_y).abs() < 0.01,
            "exit offset must use the 30 px entry distance: ({}, {}), want ({}, {})",
            pass.dest.x,
            pass.dest.y,
            out_x - 30.0,
            out_y
        );
    }

    /// A5 C0054 — `Player.TryPortalJumping` (`Player.cs:57487`) refuses the
    /// portal pass for a sitting/sleeping (`isLockedToATile`) or mounted player.
    #[test]
    fn a5_c0054_portal_player_locked_or_mounted_gate() {
        for case in ["sitting", "sleeping", "mount"] {
            let mut app = rig(95.0, 90.0);
            spawn_portal_pair(&mut app);
            let (x0, y0) = {
                let p = app.player.as_mut().unwrap();
                match case {
                    "sitting" => p.sitting = true,
                    "sleeping" => p.sleeping = true,
                    _ => assert!(p.set_mount(2, false), "the Pigron mount equips"),
                }
                // Equipping the mount resizes the hitbox and re-anchors the
                // player box (set_mount), so the refusal compares against the
                // position AFTER the setup.
                (p.x, p.y)
            };
            update_portal_points(&mut app);
            try_portal_player(&mut app);
            let p = app.player.as_ref().unwrap();
            assert!(
                (p.x - x0).abs() < 0.01 && (p.y - y0).abs() < 0.01,
                "{case}: the portal pass must be refused, got ({}, {})",
                p.x,
                p.y
            );
            assert_eq!(
                app.portal_cooldown_players[0], 0,
                "{case}: no cooldown without a pass"
            );
        }
    }

    /// C0871 / `PortalHelper.cs:405` — `Math.Round` on the promoted double
    /// quotient is MidpointRounding.ToEven, so an exact half-octant rounds to
    /// the EVEN octant: PI/8 (quotient 0.5) -> 0 (warm/down bonus 0,1),
    /// 3*PI/8 (1.5) -> 2 (bonus -1,0), and the negative halves -0.5 -> 0,
    /// -1.5 -> -2 (`f32::round` would have given 1 / 2 / -1 / -2 instead).
    #[test]
    fn a5_c0871_portal_outing_point_rounds_half_octants_ties_to_even() {
        let size = Vec2::new(20.0, 42.0);
        let portal = Vec2::new(100.0, 100.0);
        let pi = std::f32::consts::PI;
        let (out, bx, by) = portal_outing_point(size, portal, pi / 8.0);
        assert_eq!((bx, by), (0, 1), "0.5 ties to even 0 (octant 0)");
        assert_eq!(out, portal + Vec2::new(-10.0, 0.0));
        let (_, bx, by) = portal_outing_point(size, portal, 3.0 * pi / 8.0);
        assert_eq!((bx, by), (-1, 0), "1.5 ties to even 2 (octant 2)");
        let (_, bx, by) = portal_outing_point(size, portal, -pi / 8.0);
        assert_eq!((bx, by), (0, 1), "-0.5 ties to even 0");
        let (_, bx, by) = portal_outing_point(size, portal, -3.0 * pi / 8.0);
        assert_eq!((bx, by), (1, 0), "-1.5 ties to even -2 (octant -2)");
    }
}
