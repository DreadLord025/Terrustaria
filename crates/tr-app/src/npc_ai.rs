//! The NPC movement framework — the movement archetypes extracted from the
//! per-kind `AI_00x` machines (`NPC.cs`'s `AI_001_Slimes`, `AI_002_FloatingEye`,
//! `AI_003_Fighters`, `AI_007_TownNPCs`). Every ported kind's `update_*` composes
//! these steps instead of re-deriving the collision/gravity choreography.
//!
//! The parameters mirror the vanilla per-kind tunables (the acceleration, the
//! max speed, the jump velocity) so a new kind ports as "pick the archetype +
//! the vanilla numbers".

use crate::npc::{Npc, NpcKind};
use tr_core::UnifiedRandom;
use tr_core::TILE_PX;
use tr_core::World;

/// The archetype tunables — the vanilla per-kind numbers (`NPC.SetDefaults`
/// line groups) a new kind fills in.
#[derive(Clone, Copy, Debug)]
pub struct WalkerParams {
    /// The walk speed toward the player (`npc.velocity.X`'s target).
    pub speed: f32,
    /// The jump velocity at a blocked path (`AI_003`'s `velocity.Y = -6f`
    /// for the humanoids, `NPC.cs:60785-60834`'s probe ladder, the one-tile
    /// wall arm at `:60820`; the skeleton family jumps the 3-tile walls).
    /// S1-D-3z / a04-s001-4: the old `-6.2` literal has no C# source (the
    /// only -6.28x in `NPC.cs` is `-6.2831` at `:40120`).
    pub jump: f32,
    /// The legacy aggro radius in pixels (the retired `AI_003` 80-tile ×
    /// 40-tile stand-in window). Kept for the call-site field syntax;
    /// neither [`walker_step`] nor [`walker_step_ladder`] reads it — the C#
    /// chase gate has no distance term (`NPC.cs:58014`, F119 c1045).
    #[allow(dead_code)] // constructed by the callers, never read
    pub aggro_x: f32,
    #[allow(dead_code)] // constructed by the callers, never read
    pub aggro_y: f32,
}

impl WalkerParams {
    /// The zombie's numbers (`AI_003_Fighters`, `NPC.cs:56496`).
    /// S1-D-3z / a04-s001-4: the jump is the C#'s `-6f` (`NPC.cs:60820`),
    /// not -6.2. The 0.6 speed is the legacy direct-write tunable; the
    /// 80×40 box fields are unread (F119 c1045: the faithful `AI_003` path
    /// is `walker_step_fighter`'s `TargetClosest`).
    pub const ZOMBIE: Self = Self {
        speed: 0.6,
        jump: -6.0,
        aggro_x: 80.0 * TILE_PX,
        aggro_y: 40.0 * TILE_PX,
    };
    /// The town-NPC wander archetype: the slower pace with a zero aggro
    /// radius (no live caller; neither walker reads the box).
    pub const WANDER: Self = Self {
        speed: 0.5,
        jump: -6.0,
        aggro_x: 0.0,
        aggro_y: 0.0,
    };
}

/// The flyer tunables — the RETIRED v1 archetype's shape. W4-b2b: the
/// false `AI_002` citation is dead — neither 0.12 nor 3.0 appears in
/// `AI_002_FloatingEye` (`NPC.cs:52274-52731`); the faithful eye machine
/// is `npc_ai_eye::floating_eye_ai`, wired on the aiStyle-2 axis. These
/// fields exist only for the test-only `flyer_step` A/B pin.
#[derive(Clone, Copy, Debug)]
pub struct FlyerParams {
    /// The v1 stand-in's normalized-aim acceleration (INVENTED — not an
    /// `AI_002` constant; the real arm steers 0.1/0.04 per axis).
    pub accel: f32,
    /// The v1 stand-in's symmetric speed clamp (INVENTED — the real arm
    /// clamps ±4 X / ±1.5 Y × `(2 − scale)`).
    pub max_speed: f32,
}

impl FlyerParams {
    /// The RETIRED v1 eye stand-in's numbers (W4-b2b killed the false
    /// `AI_002_FloatingEye` citation — the A-1 audit, research/54 §2).
    /// Test-only: `the_flyer_homes_and_bounces` pins the legacy archetype;
    /// no live caller remains (`update_eye` retired with the wiring).
    #[allow(dead_code)] // test-only A/B pin (W4-b2b) — no live caller
    pub const FLOATING_EYE: Self = Self {
        accel: 0.12,
        max_speed: 3.0,
    };
}

/// `AI_003_Fighters`' walk-and-jump step (`NPC.cs:56496`, the zombie
/// machine): walk toward the player (the C# has no distance gate), jump the
/// one-tile obstacles, integrate the gravity, land on the floor. The caller
/// derives the direction (the chase or the wander) before this runs.
///
/// `facing` and the movement integrate `self.x/y/vx/vy/on_ground`; the
/// function returns after one fixed step.
pub fn walker_step(
    npc: &mut Npc,
    world: &World,
    target_x: f32,
    target_y: f32,
    params: WalkerParams,
    gravity: f32,
    max_fall: f32,
) {
    let (w, h) = (npc_size_w(npc), npc_size_h(npc));
    let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
    let dx = target_x - cx;
    // a04-s001-1: `AI_003_Fighters` has NO distance gate — the chase is
    // gated only by `ai[3] < num58` + the despawn-discouragement test
    // (`NPC.cs:58014`) and `TargetClosest()` never rejects on range
    // (`:78637-78664`). The invented 80×40-tile aggro window (and its
    // `vx *= 0.9` freeze) is gone: the caller-supplied target is always
    // faced and chased.
    npc.facing = if dx >= 0.0 { 1 } else { -1 };
    // W4-g4 lane 15 — the Confused debuff (31) reverses the walk
    // direction (`NPC.cs:78728-78731`, the SetTargetTrackingValues
    // tail the fighter core's TargetClosest runs; the generic
    // archetype's ad-hoc facing carries the same flip — the P3
    // buff-31 latch convention: `buffs.find_buff_index(31)`).
    if npc.buffs.find_buff_index(31).is_some() {
        npc.facing *= -1;
    }
    // `NPC.spriteDirection` is the renderer's flip source
    // (`Main.cs:23124-23128`) and `AI_000_Fighters`' head keeps it in
    // lockstep with the movement direction (`NPC.cs:19867`,
    // `:24893`/`:25607`) — BUG-07: without this write every walker froze
    // at `spriteDirection`'s -1 default once the renderer read it.
    npc.sprite_dir = npc.facing;
    // `NPC.cs:78712-78716` — the tracking directionY (a target centre above
    // the NPC centre flips the vertical facing up).
    npc.direction_y = if target_y < cy { -1 } else { 1 };
    npc.vx = npc.facing as f32 * params.speed;
    // `AI_003_Fighters`' `flag5` ground probe + probe ladder
    // (`NPC.cs:60525-60834`) at the C# pre-integration position for the
    // aiStyle-3 kinds (the generic stand-in rides the fighter tail).
    if npc.kind.ai_style() == 3 {
        fighter_ground_probe(npc, world, w, h, false);
    }
    walker_integrate(npc, world, params, gravity, max_fall);
}

/// `WorldGen.SolidTileNoPlatforms` (`WorldGen.cs:70957-70979`): an active,
/// non-platform, solid-or-solidTop, non-actuated tile, out-of-world/null
/// counting as SOLID (the vanilla `InWorld`/null quirk). Local twin of the
/// `npc_ai_fighter_scan.rs` helper (that module keeps its copy private —
/// the shard boundary; unify when the shard owners touch both).
fn solid_no_platforms(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    let active = t.active() && !t.inactive();
    active
        && !tr_core::tiledata::SET_PLATFORMS.has(t.kind)
        && (tr_core::tiledata::TILE_SOLID.has(t.kind)
            || tr_core::tiledata::TILE_SOLID_TOP.has(t.kind))
}

/// `WorldGen.PlatformProperTopFrame` (`WorldGen.cs:70914-70926`): the
/// `frameX / 18` column inside the 0-7 / 12-16 ranges (and 25-26) is a
/// proper platform top. The tr-core twin (`torch.rs:69-75`) is
/// `pub(crate)` to its own crate, hence the app-side copy (same as
/// `npc_ai_fighter_scan.rs::platform_proper_top_frame`).
fn platform_proper_top_frame(frame_x: i16) -> bool {
    let n = frame_x as i32 / 18;
    if (n < 0 || n > 7) && (n < 12 || n > 16) {
        return n >= 25 && n <= 26;
    }
    true
}

/// `WorldGen.SolidTileAllowBottomSlope` (`WorldGen.cs:70928-70950`): an
/// active, solid-or-solidTop, non-halfBrick, non-actuated tile whose top
/// is not a slope — EXCEPT a platform with a proper top frame, which
/// still counts as solid (`!topSlope() || (Platforms && PlatformProperTopFrame)`,
/// `:70941`; the gap-leap floor test). Out-of-world/null → `true` (the
/// same quirk); the `tr-core` helper is `pub(crate)` to its own crate,
/// hence the twin.
fn solid_allow_bottom_slope(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    let active = t.active() && !t.inactive();
    active
        && (tr_core::tiledata::TILE_SOLID.has(t.kind)
            || tr_core::tiledata::TILE_SOLID_TOP.has(t.kind))
        && (!t.top_slope()
            || (tr_core::tiledata::SET_PLATFORMS.has(t.kind)
                && platform_proper_top_frame(t.frame_x)))
        && !t.half_brick()
}

/// `AI_003_Fighters`' probe jump ladder (`NPC.cs:60645-60834`, `:60785-60898`) —
/// the facing column `num200 = (position.X + width/2 + reach * direction) / 16`
/// (`:60645-60650`; `reach` is 15, or `width/2 + 16` for the 19 wide-body
/// ids) and the feet row `num201 = (position.Y + height - 15) / 16`
/// (`:60646`), the `velocity points with num203` gate (`:60785-60790`;
/// `num203 = spriteDirection`, negated for type 425), then the -8/-7
/// (height >= 32), -6 (one-tile wall), -5 (sunken floor) and -8 +
/// `velocity.X *= 1.5` (gap leap, `directionY < 0`) tiers, each arming
/// `netUpdate` (`:60797`/`:60802`/`:60822`/`:60827`/`:60833`), and finally
/// the expert / type-586 upward re-hop (`:60844-60898`; the player box
/// rides `npc.target_rect`). Returns the takeoff velocity, `None` when
/// nothing fires. The type-624 ceiling turn (`:60807-60817`) and the
/// flag8/flag6 arms (`:60835-60843`) are not ported here.
fn fighter_hop(npc: &mut Npc, world: &World, w: f32, h: f32) -> Option<f32> {
    let cs = npc.kind.cs_id();
    // `:60785-60790` — num203 = spriteDirection, negated for type 425.
    let num203 = if cs == 425 { -npc.sprite_dir } else { npc.sprite_dir };
    // `:60790` — only a walk INTO the blocked side hops.
    if !((npc.vx < 0.0 && num203 == -1) || (npc.vx > 0.0 && num203 == 1)) {
        return None;
    }
    // `:60645-60650` — num200 from `direction`; the 19 wide-body ids probe
    // `centre + (width/2 + 16) * direction` (integer width/2 as in C#).
    let half_w = (w as i32 / 2) as f32;
    let reach = if crate::npc_ai_fighter_scan::wide_probe_body(cs) {
        (w as i32 / 2 + 16) as f32
    } else {
        15.0
    };
    let col = ((npc.x + half_w + reach * npc.facing as f32) / TILE_PX) as i32;
    let row = ((npc.y + h - 15.0) / TILE_PX) as i32;
    // `:60792-60803` — the 2/3-tile wall (tall bodies only).
    if h >= 32.0 && solid_no_platforms(world, col, row - 2) {
        npc.net_update = true;
        return Some(if solid_no_platforms(world, col, row - 3) {
            -8.0
        } else {
            -7.0
        });
    }
    // `:60805-60823` — the one-tile wall: -6f (the 624 arm is unported).
    if solid_no_platforms(world, col, row - 1) {
        npc.net_update = true;
        return Some(-6.0);
    }
    // `:60824-60828` — the sunken floor: -5f (non-sloped, > 20 px drop).
    let sloped = world.tile(col, row).is_some_and(|t| matches!(t.slope(), 1 | 2));
    if npc.y + h - row as f32 * TILE_PX > 20.0
        && !sloped
        && solid_no_platforms(world, col, row)
    {
        npc.net_update = true;
        return Some(-5.0);
    }
    // `:60829-60834` — the gap leap: -8f and velocity.X ×1.5.
    if npc.direction_y < 0
        && cs != 67
        && !solid_allow_bottom_slope(world, col, row + 1)
        && !solid_allow_bottom_slope(world, col + npc.facing, row + 1)
    {
        npc.vx *= 1.5;
        npc.net_update = true;
        return Some(-8.0);
    }
    // `:60844-60898` — expert / type-586 upward re-hop (velocity.Y == 0f in
    // the C# = grounded here; the player box is the tracked target_rect).
    let expert = crate::npc::npc_expert_mode(world);
    if npc.on_ground && (expert || cs == 586) {
        let (rx, ry, rw, rh) = npc.target_rect;
        let (px, py, pw, ph) = (rx as f32, ry as f32, rw as f32, rh as f32);
        let player_bottom = py + ph;
        let (npc_top, npc_bottom) = (npc.y, npc.y + h);
        if player_bottom < npc_top
            && (npc.x + half_w - (px + pw * 0.5)).abs() < pw * 3.0
            && crate::projectile::can_hit(world, npc.x, npc.y, w, h, px, py, pw, ph)
        {
            if cs == 586 {
                // `:60848-60875` — the num205 ladder (-8.8 .. -11).
                let num205 = ((npc_bottom - 16.0 - player_bottom) / TILE_PX) as i32;
                if num205 < 14
                    && crate::projectile::can_hit(world, npc.x, npc.y, w, h, px, py, pw, ph)
                {
                    return Some(match num205 {
                        n if n < 7 => -8.8,
                        n if n < 8 => -9.2,
                        n if n < 9 => -9.7,
                        n if n < 10 => -10.3,
                        n if n < 11 => -10.6,
                        _ => -11.0,
                    });
                }
            }
            // `:60877-60897` — the -7.9 arm: within 6 tiles of the top, or a
            // platform in the column within 6 rows above the feet.
            if player_bottom > npc_top - 6.0 * TILE_PX {
                return Some(-7.9);
            }
            let num207 = ((npc.x + half_w) / TILE_PX) as i32;
            let num208 = (npc_bottom / TILE_PX) as i32 - 1;
            for num209 in (num208 - 5..=num208).rev() {
                if world.tile(num207, num209).is_some_and(|t| {
                    t.active()
                        && !t.inactive()
                        && tr_core::tiledata::SET_PLATFORMS.has(t.kind)
                }) {
                    return Some(-7.9);
                }
            }
        }
    }
    None
}

/// `AI_003_Fighters`' `flag5` ground probe plus the probe-ladder driver
/// (`NPC.cs:60525-60643`): the `(velocity.Y == 0f) | flag` gate, the floor
/// and head-room column scan (`:60525-60561`), the type-428 reset
/// (`:60562-60565`) and, when `flag5` holds, the `:60643-60834` ladder
/// ([`fighter_hop`]). Runs at the C# position — the end of `AI()`, BEFORE
/// the `UpdateNPC` gravity and `UpdateCollision` — not only after a blocked
/// horizontal move (the gap-leap arm fires while walking freely). The
/// `flag` half of the gate is the ladder's hop flag (`fx.hop_flag`, passed by
/// the callers; `false` where no ladder ran).
fn fighter_ground_probe(npc: &mut Npc, world: &World, w: f32, h: f32, hop_flag: bool) {
    let mut flag5 = false;
    if npc.vy == 0.0 || hop_flag {
        let num187 = (npc.y + h + 7.0) as i32 / 16;
        let num188 = (npc.y - 9.0) as i32 / 16;
        let num189 = npc.x as i32 / 16;
        let num190 = (npc.x + w) as i32 / 16;
        let num191 = (npc.x + 8.0) as i32 / 16;
        let num192 = (npc.x + w - 8.0) as i32 / 16;
        let mut flag24 = false;
        for col in num191..=num192 {
            let tile = world.tile(col, num187);
            let tile2 = world.tile(col, num188);
            if col >= num189 && col <= num190 && tile.is_none() {
                flag24 = true;
                continue;
            }
            if tile2.is_some() && solid_no_platforms(world, col, num188) {
                flag5 = false;
                break;
            }
            if !flag24
                && col >= num189
                && col <= num190
                && tile.is_some_and(|t| {
                    t.active() && !t.inactive() && tr_core::tiledata::TILE_SOLID.has(t.kind)
                })
            {
                flag5 = true;
            }
        }
        if !flag5 && npc.vy < 0.0 {
            npc.vy = 0.0;
        }
        if flag24 {
            return;
        }
    }
    // `:60562-60565` — the VortexHeadcrab (428) never runs the ladder.
    if npc.kind.cs_id() == 428 {
        flag5 = false;
    }
    if flag5 {
        if let Some(jump) = fighter_hop(npc, world, w, h) {
            npc.vy = jump;
            npc.on_ground = false;
        }
    }
}

/// `NPC.Collision_DecideFallThroughPlatforms` (`NPC.cs:94200-94333`): the
/// per-type / aiStyle `result = true` rows, the aiStyle-3 / aiStyle-107
/// `directionY == 1` arms and the target-relative arms (`target_rect` is
/// the stamped player box). The aiStyle-7 home-tile arm needs `homeTileY`
/// (not carried on the port's `Npc`) and no walker here is aiStyle 7.
pub(crate) fn decide_fall_through_platforms(npc: &Npc) -> bool {
    let id = npc.kind.cs_id();
    let style = npc.kind.ai_style();
    let mut result = matches!(
        id,
        2 | 190 | 191 | 192 | 193 | 194 | 317 | 318 | 133 | 467 | 477 | 173 | 247 | 248 | 418
            | 405 | 406 | 490 | 301
    ) || matches!(style, 10 | 5 | 40 | 44 | 22 | 49 | 14);
    if id == 469 && npc.ai[2] == 1.0 {
        result = true;
    }
    if style == 3 && npc.direction_y == 1 {
        result = true;
    }
    if id == 210 || id == 211 {
        result = true;
    }
    // The target-relative rows read `Main.player[target]`; the sentinel
    // target 255 (ClearTarget) has no live box. `target_rect` holds
    // `((int)position.X, (int)position.Y, width, height)`.
    let has_target = npc.target >= 0 && npc.target != 255;
    let (tr, h) = (npc.target_rect, npc.size().1);
    let target_y = tr.1 as f32;
    let target_bottom = (tr.1 + tr.3) as f32;
    if id == 50 && has_target && target_y > npc.y + h {
        result = true;
    }
    if id == 657 && has_target && target_y > npc.y + h {
        result = true;
    }
    if style == 26 && has_target && target_bottom - npc.vy > npc.y + h {
        result = true;
    }
    if id == 245 && has_target && target_y > npc.y + h {
        result = true;
    }
    if (542..=545).contains(&id) {
        result = true;
    }
    if style == 107 && npc.direction_y == 1 {
        result = true;
    }
    if style == 87 && target_y > npc.y + h {
        result = true;
    }
    if id == 620 {
        result = has_target && target_y > npc.y + h;
    }
    result
}

/// The gravity + tile-collision integration shared by [`walker_step`] and
/// [`walker_step_ladder`] — the port's stand-in for `NPC.UpdateNPC`'s
/// post-`AI()` tail, not a verbatim copy of one C# range: the gravity add +
/// ±0.005 X deadband (`NPC.cs:91704-91715`), the `UpdateCollision`
/// (`NPC.cs:93805-93863`): `Collision_WalkDownSlopes`, the
/// `Collision_DecideFallThroughPlatforms` `fall`, `Collision_MoveNormal`'s
/// `Collision.TileCollision(fall, fall)` (`:94006-94009`),
/// `Collision_MoveWhileDry` (`:93874-93891`) / `Collision_MoveWhileWet`
/// (`:94075-94090`, A02-0049) and
/// `Collision_MoveSlopesAndStairFall`'s `Collision.SlopeCollision`
/// (`:93917-93985`). Extracted so
/// the ladder variant swaps only the velocity write, never the
/// choreography. The frost mob wiring (`npc_ai_frost_mob.rs`, S1-D-3 W-6)
/// reuses it at the AI_003 movement-tail position with the -6.0 jump
/// (`NPC.cs:60820`'s one-tile-wall `velocity.Y = -6f`; a04-s001-4 — the old
/// -6.2 literal has no C# source; the live `WalkerParams` sites now carry
/// the -6.0 base arm, a04-s001-4 drain).
pub(crate) fn walker_integrate(
    npc: &mut Npc,
    world: &World,
    _params: WalkerParams,
    gravity: f32,
    max_fall: f32,
) {
    let (w, h) = (npc_size_w(npc), npc_size_h(npc));
    // I2-5 — the C# `UpdateNPC_UpdateGravity` (`NPC.cs:92134-92212`) scales
    // gravity by the depth factor (0.25..1) and carries the wet merges for
    // EVERY type; the pre-AI latch (`NPC.cs:91614`) holds the resulting pair.
    // Audit 4 c9661 / p00284 c8456-c8458 — route the default pair AND every
    // live (pre-AI-latched) caller through the shared depth-scaled producer;
    // the 426 caller now passes the default `(GRAVITY, MAX_FALL)` pair too
    // (its `0.1` row + `vy > 3` pre-clamp live in `apply_depth_gravity`);
    // only a direct call that never ran the pre-AI step keeps its explicit
    // values.
    let default_pair = gravity == crate::npc::GRAVITY && max_fall == crate::npc::MAX_FALL;
    let depth_scaled = default_pair || npc.pre_ai_gravity_valid;
    // `NPC.gravity` for `Collision.WalkDownSlope`'s gate (`NPC.cs:93807`).
    let g = if depth_scaled {
        npc.depth_gravity(world)
    } else {
        gravity
    };
    if depth_scaled {
        npc.apply_depth_gravity(world);
    } else {
        npc.vy = (npc.vy + gravity).min(max_fall);
    }
    // I1-14 — the pre-move oldPosition latch (`NPC.cs:93888-93890`).
    npc.old_x = npc.x;
    npc.old_y = npc.y;
    npc.old_direction = npc.facing;
    // R22 G4 (fix/verifier-w1): the generic `NPC.UpdateNPC` tail's ±0.005
    // X deadband (`NPC.cs:91712-91715`) — the compares are DOUBLE in the
    // C# (`(double)velocity.X < 0.005 && > -0.005`), zeroing the tiny
    // residual X velocity instead of drifting forever.
    if (npc.vx as f64) < 0.005 && (npc.vx as f64) > -0.005 {
        npc.vx = 0.0;
    }
    // `NPC.cs:93807` — `Collision_WalkDownSlopes` (velocity-only).
    let v = crate::collision::walk_down_slope(
        world,
        [npc.x, npc.y],
        [npc.vx, npc.vy],
        w,
        h,
        g,
    );
    // `NPC.cs:93820-93827` — `fall = Collision_DecideFallThroughPlatforms()`,
    // the `oldVelocity` latch, the collide flags reset and
    // `ApplyTileCollision` → `Collision_MoveNormal` (`:94006-94009`):
    // `Collision.TileCollision(cPosition, velocity, cWidth, cHeight, fall,
    // fall)` — platforms are solid on descent unless `fall`, slopes resolve
    // through the triangle branches instead of a square block.
    let fall = decide_fall_through_platforms(npc);
    npc.old_vx = v[0];
    npc.old_vy = v[1];
    npc.collide_x = false;
    npc.collide_y = false;
    let tc = crate::collision::tile_collision(
        world,
        [npc.x, npc.y],
        v,
        w,
        h,
        fall,
        fall,
    );
    npc.vx = tc.vel[0];
    npc.vy = tc.vel[1];
    // `NPC.cs:93808-93809` — `Collision_LavaCollision`/`Collision_WaterCollision`
    // resolve the wet latches BEFORE the dry/wet move (`stamp_wet`; A02-0049).
    npc.stamp_wet(world, w, h);
    // `NPC.cs:93828-93850` — the wet/dry move pair: `Collision_MoveWhileWet`
    // (`:94075-94090`) when `wet` (shimmer 0.375 / honey 0.25 / lava & water
    // 0.5, `:6029-6035`): the scaled move with the clipped axis unscaled and
    // its collide flag raised; else `Collision_MoveWhileDry` (`:93874-93891`):
    // the ceiling bump, the `oldVelocity` collide latches, the `oldPosition`
    // stamps and the raw move. A02-0049.
    if tc.up {
        npc.vy = 0.01;
    }
    let (mut mx, mut my) = if npc.wet {
        let slow = if npc.shimmer_wet {
            0.375
        } else if npc.honey_wet {
            0.25
        } else {
            0.5
        };
        (npc.vx * slow, npc.vy * slow)
    } else {
        (npc.vx, npc.vy)
    };
    if npc.old_vx != npc.vx {
        mx = npc.vx;
        npc.collide_x = true;
    }
    if npc.old_vy != npc.vy {
        my = npc.vy;
        npc.collide_y = true;
    }
    npc.old_x = npc.x;
    npc.old_y = npc.y;
    npc.old_direction = npc.facing;
    npc.x += mx;
    npc.y += my;
    // `NPC.cs:93917-93985` — `Collision_MoveSlopesAndStairFall`:
    // `Collision.SlopeCollision(cPosition, velocity, cWidth, cHeight,
    // gravity, stairFall)` then the position/velocity write-back (`cPosition
    // == position`: the tail shift is zero).
    let sc = crate::collision::slope_collision(
        world,
        [npc.x, npc.y],
        [npc.vx, npc.vy],
        w,
        h,
        fall,
    );
    npc.x = sc.pos[0];
    npc.y = sc.pos[1];
    npc.vx = sc.vel[0];
    npc.vy = sc.vel[1];
    // `NPC.cs:93858-93861` — `if (ConveyorBeltCollision()) { Collision.StepConveyorBelt(this, 1f); }`.
    if npc.conveyor_belt_collision() {
        let mut pos = [npc.x, npc.y];
        crate::collision::step_conveyor_belt(world, &mut pos, w as i32, h as i32, 1.0);
        npc.x = pos[0];
        npc.y = pos[1];
    }
    npc.on_ground = npc.collide_y && npc.vy >= 0.0;
}

/// `NPC.DespawnEncouragement_AIStyle3_Fighters_CanBeBusyWithAction`
/// (`NPC.cs:61027-61034`): true for the busy-action roster and 520. The
/// `AI_003_Fighters` discouraged arm runs only when `!(ai[2] > 0f) ||
/// !CanBeBusyWithAction(type)` (`:58053`, F119 c1046).
fn fighter_can_be_busy_with_action(id: u16) -> bool {
    id == 520
        || matches!(
            id,
            110 | 111 | 206 | 216 | 214 | 215 | 291 | 292 | 293 | 350 | 381 | 382 | 383 | 385
                | 386 | 389 | 391 | 469 | 166 | 466 | 471 | 411 | 409 | 424 | 425 | 426 | 415 | 419
        )
}

/// `AI_003`'s discouraged/wander arm (`NPC.cs:58053-58079`) — the `else`
/// of the chase gate in both [`walker_step_ladder`] and
/// `walker_step_fighter` (behind the `:58053` `!(ai[2] > 0f) ||
/// !CanBeBusyWithAction(type)` guard, [`fighter_can_be_busy_with_action`]).
/// By day above the surface (`Main.IsItDay()` = `!remixWorld && dayTime`,
/// `Main.cs:64539-64546`) it arms
/// `EncourageDespawn(10)` (`:58055-58058`), then runs the stationary
/// `ai[0]` two-tick facing flip (`:58059-58075`) and the
/// `direction == 0 → 1` fixup (`:58076-58079`).
pub(crate) fn fighter_discouraged_wander(npc: &mut Npc, world: &World) {
    let id = npc.kind.cs_id();
    // `:58055` — `Main.IsItDay() && position.Y / 16f < worldSurface &&
    // type != 624 && type != 631`. `Main.IsItDay()` (`Main.cs:64539-64546`)
    // is `!remixWorld && dayTime`, so a Remix day never arms the despawn.
    if world.day_time
        && !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
        && (npc.y as f64) / 16.0 < world.world_surface
        && id != 624
        && id != 631
    {
        npc.encourage_despawn(10);
    }
    // `:58059-58075` — only a fully stationary walker counts: velocity.X == 0,
    // then velocity.Y == 0 increments `ai[0]`; two ticks flip the direction.
    if npc.vx == 0.0 {
        if npc.vy == 0.0 {
            npc.ai[0] += 1.0;
            if npc.ai[0] >= 2.0 {
                npc.facing *= -1;
                npc.sprite_dir = npc.facing;
                npc.ai[0] = 0.0;
            }
        }
    } else {
        npc.ai[0] = 0.0;
    }
    // `:58076-58079` — a zero direction defaults to right.
    if npc.facing == 0 {
        npc.facing = 1;
    }
}

/// S1-D-3 (speed table) — [`walker_step`] with the `AI_003_Fighters`
/// per-type velocity ladder (`npc_ai3_speeds.rs`, `NPC.cs:57403-58401`)
/// replacing the direct `vx = facing * speed` write for the aiStyle-3
/// kinds. The facing/sprite writes, the gravity and the integration mirror
/// [`walker_step`]; a kind the ladder declines (sibling-owned frost ids, the
/// shooter-block exclusions) or a non-aiStyle-3 kind falls back to the
/// direct write. The chase gate is the C#'s `ai[3] < num58` +
/// [`fighters_not_discouraged`] (`NPC.cs:58014`), with NO distance window
/// (F119 c1045 replaced the invented 80×40-tile aggro box); the discouraged
/// arm runs [`fighter_discouraged_wander`] behind the C#'s `:58053`
/// `!(ai[2] > 0f) || !CanBeBusyWithAction(type)` guard (F119 c1046).
pub fn walker_step_ladder(
    npc: &mut Npc,
    world: &World,
    target_x: f32,
    target_y: f32,
    params: WalkerParams,
    gravity: f32,
    max_fall: f32,
    target_dead: bool,
) {
    let w = npc_size_w(npc);
    let h = npc_size_h(npc);
    let cx = npc.x + w * 0.5;
    let dx = target_x - cx;
    // `NPC.cs:56498-56501` — `AI_003_Fighters`' head: the target's bottom
    // edge exactly level with the NPC's bottom flips directionY up. Every
    // caller passes the target centre (`player.center().1`), so the bottom
    // is centre + half the stock 20×42 player box (`player::HEIGHT`).
    if npc.kind.ai_style() == 3 {
        crate::npc_ai_fighter_scan::fighter_head_direction_y(
            npc,
            target_y + crate::player::HEIGHT * 0.5,
        );
    }
    // `NPC.cs:57711-57714` — num58 (the 120 teleport arm's 180).
    let num58 = if npc.kind.cs_id() == 120 { 180.0 } else { 60.0 };
    // `:58014` — the chase gate has no distance test: `ai[3] < num58` and
    // the despawn-discouragement check only.
    let mut chasing = false;
    if npc.ai[3] < num58 && fighters_not_discouraged(npc, world) {
        chasing = true;
        // `NPC.cs:78690-78697` — a dead target is tracked, not faced
        // (`TargetClosest`'s `faceTarget = false`): facing/directionY stay.
        if !target_dead {
            npc.facing = if dx >= 0.0 { 1 } else { -1 };
            // W4-g4 lane 15 — the Confused (31) walk-direction reversal
            // (`NPC.cs:78728-78731`, the 1.4.6.2 `SetTargetTrackingValues`
            // tail), as `walker_step`'s generic facing.
            if npc.buffs.find_buff_index(31).is_some() {
                npc.facing *= -1;
            }
            // BUG-07's lockstep write, as `walker_step` (`NPC.cs:19867`).
            npc.sprite_dir = npc.facing;
            // `NPC.cs:78712-78724` — `SetTargetTrackingValues`' aiStyle-3
            // bottom-edge directionY rule, then `:58048-58051`'s in-gate
            // recheck (`player.Center.Y <= Bottom.Y` flips it back up).
            if npc.kind.ai_style() == 3 {
                npc.direction_y = 1;
                if target_y + crate::player::HEIGHT * 0.5 <= npc.y + h {
                    npc.direction_y = -1;
                }
                if npc.direction_y > 0 && target_y <= npc.y + h {
                    npc.direction_y = -1;
                }
            }
        }
    } else if !(npc.ai[2] > 0.0)
        || !fighter_can_be_busy_with_action(npc.kind.cs_id())
    {
        // `:58053` — `else if (!(ai[2] > 0f) || !CanBeBusyWithAction(type))`.
        fighter_discouraged_wander(npc, world);
    }
    // `:58081-59082` — the velocity ladder is a SIBLING of the chase/wander
    // if-chain in the C# and runs EVERY tick (also in the discouraged arm,
    // as `npc_ai_style3::fighter_core_step`); the direct `facing * speed`
    // fallback stays chase-only so declined kinds keep their velocity.
    let ladder = run_ai3_ladder(npc, world, target_x, target_y, gravity, target_dead);
    if ladder.is_none() && chasing {
        npc.vx = npc.facing as f32 * params.speed;
    }
    // `AI_003_Fighters`' `flag5` ground probe + probe ladder
    // (`NPC.cs:60525-60834`) at the C# pre-integration position (after the
    // ladder, before the gravity/collision): the walker entry has no
    // separate scan call, so the ladder's `hop_flag` rides the ground gate.
    if npc.kind.ai_style() == 3 {
        fighter_ground_probe(npc, world, w, h, ladder.unwrap_or(false));
    }
    walker_integrate(npc, world, params, gravity, max_fall);
}

/// Build the [`crate::npc_ai3_speeds::LadderCtx`] from the NPC + world +
/// target, run the ladder and write its results back. `None` when the kind is
/// not aiStyle 3 or the ladder declines the type (the caller keeps its
/// current walk). `Some(fx.hop_flag)` carries the scarecrow 305-309 arm's
/// `flag` write (`NPC.cs:58525`) out to the fighter obstacle scan's
/// `(velocity.Y == 0f) | flag` gate (`NPC.cs:60525`, a04-s004-4). The
/// zombie's own machine (`npc.rs`'s `update_zombie`) calls this at the C#'s
/// ladder position too.
pub fn run_ai3_ladder(
    npc: &mut Npc,
    world: &World,
    target_x: f32,
    target_y: f32,
    _gravity: f32,
    target_dead: bool,
) -> Option<bool> {
    if npc.kind.ai_style() != 3 {
        return None;
    }
    let (w, h) = (npc_size_w(npc), npc_size_h(npc));
    let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
    let mut ctx = crate::npc_ai3_speeds::LadderCtx {
        npc_type: npc.kind.cs_id(),
        vx: npc.vx,
        vy: npc.vy,
        direction: npc.facing,
        sprite_direction: npc.sprite_dir,
        scale: npc.scale,
        life: npc.hp,
        life_max: npc.max_hp,
        ai2: npc.ai[2],
        ai3: npc.ai[3],
        center_x: cx,
        center_y: cy,
        // `NPC.gravity` for this tick: the depth-scaled (+ wet override)
        // value the `UpdateNPC_UpdateGravity` port produces
        // (`NPC.cs:92134-92212`), exactly the static the ladder's
        // `:58180-58188` gate reads. (`_gravity` carries the caller's raw
        // constant only for signature parity; it is NOT the C# value.)
        gravity: npc.depth_gravity(world),
        target_center_x: target_x,
        target_center_y: target_y,
        target_dead,
        day_time: world.day_time,
        below_surface: (npc.y as f64) > world.world_surface * 16.0,
        above_surface: (npc.y as f64) < world.world_surface * 16.0,
        // `Collision.CanHit(Center, 1, 1, Main.player[target].Center, 1, 1)`
        // (`NPC.cs:58978`, the 430 family's proximity stop) — the port's
        // `CanHit` walk (`projectile::can_hit`, `Collision.cs:381-479`) at the
        // same 1×1 centres; `CanHit` is a Manhattan line test, NOT `CanHitLine`.
        can_hit_target: crate::projectile::can_hit(
            world, cx, cy, 1.0, 1.0, target_x, target_y, 1.0, 1.0,
        ),
        // A02-0010 / `NPC.cs:18209,18222,58266,58310` — the charge family
        // writes `damage = defDamage` (the POST-ScaleStats live damage),
        // not the Classic SetDefaults row.
        def_damage: npc
            .difficulty_damage
            .unwrap_or_else(|| npc.kind.contact_damage()),
        // `Main.expertMode` (`Main.cs:2899`: `Difficulty >= GameDifficultyLevel.Expert`)
        // — `Main.Difficulty` (`:2905-2924`) maps GameMode 1→Expert, 2→Master,
        // the Journey slider override (`World::difficulty_override`) wins when
        // present and then `if (getGoodWorld) num++`, so For The Worthy bumps a
        // Classic world into Expert (the `:59052` 489 row's half). Shared with
        // `npc::npc_expert_mode` so the override is honoured (C0305) — plus
        // `Main.remixWorld` (`World.seeds`' `SeedFlags::REMIX` bit), the other
        // world flag the 181/489 ladder rows read (`NPC.cs:57608-57612`, `:58372`).
        expert: crate::npc::npc_expert_mode(world),
        remix: world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
    };
    let Some(((vx, vy), fx)) = crate::npc_ai3_speeds::apply_ladder(&mut ctx) else {
        return None;
    };
    npc.vx = vx;
    npc.vy = vy;
    if let Some(v) = fx.ai2 {
        npc.ai[2] = v;
    }
    if let Some(v) = fx.ai3 {
        npc.ai[3] = v;
    }
    if let Some(v) = fx.damage {
        // The port's live `NPC.damage` seam is `damage_override` (the
        // contact path reads it at `npc.rs`'s `damage_override.unwrap_or`
        // over the kind's `contact_damage()` — the C# `this.damage` write,
        // `NPC.cs:58266`/`:58308`).
        npc.damage_override = Some(v);
    }
    // `fx.hop_flag` (the `:57847`/`:58525` flag) feeds the C#'s obstacle-jump
    // scan gate (`(velocity.Y == 0f) | flag`, `NPC.cs:60525`) — carried out
    // as `Some(fx.hop_flag)` so the caller can thread it into
    // `fighter_obstacle_scan_with_flag6` (a04-s004-4).
    Some(fx.hop_flag)
}

/// `NPC.DespawnEncouragement_AIStyle3_Fighters_NotDiscouraged`
/// (`NPC.cs:60995-61024`) — the aiStyle-3 chase gate. The long `&&` chain
/// is the DAY-ABOVE-SURFACE discouragement test: when it holds, the
/// `switch` decides (the pillar/carrier cases and 528-532 stay encouraged,
/// everything else falls to `NPCID.Sets.CritterThatCanTurnOnPlayers`,
/// `NPCID.cs:10436`); when ANY chain term fails (night, underground,
/// statue-spawned, an event that claims the type, ...) the method returns
/// true — every fighter chases.
///
/// Stock stand-ins (documented, ANALYSIS "The shared target selection"):
/// `Main.dontStarveWorld` has no port field — it reads false, so its chain
/// term passes. `Main.IsItDay()` is `!Main.remixWorld && Main.dayTime`
/// (`Main.cs:64539-64546`), so the Remix half is the explicit
/// `!world.seeds.contains(SeedFlags::REMIX)` conjunct below.
/// `Main.player[target].ZoneGraveyard` rides the sim's pre-stamp
/// (`Npc::target_zone_graveyard` ← `scene_metrics.zone_graveyard`, W4-g4
/// lane 15, the W4-d22 reconcile fold — the d120 biome pass); false
/// outside the sim (the solo/test convention).
pub fn fighters_not_discouraged(npc: &Npc, world: &World) -> bool {
    let id = npc.kind.cs_id();
    // `Main.player[npcInstance.target].ZoneGraveyard` — the pre-stamp.
    let zone_graveyard = npc.target_zone_graveyard;
    let chain = !world.eclipse
        && world.day_time // `Main.IsItDay()` (`Main.cs:64539-64546`)
        // `Main.IsItDay()` returns false under `remixWorld` — the Remix half.
        && !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
        && !npc.spawned_from_statue
        && !((npc.y as f64) > world.world_surface * 16.0)
        && !zone_graveyard
        && (!world.snow_moon || (id != 343 && id != 350))
        && (world.invasion_type != 1 || !matches!(id, 26 | 27 | 28 | 111 | 471))
        // `!Main.dontStarveWorld || (id != 164 && id != 163)` — the flag is
        // unported (false), the term passes.
        && id != 73
        && id != 624
        && (id != 631 || !(npc.ai[2] > 0.0))
        && (world.invasion_type != 3 || !(212..=216).contains(&id))
        && (world.invasion_type != 4
            || !matches!(id, 381 | 382 | 383 | 385 | 386 | 389 | 391 | 520))
        && !matches!(
            id,
            31 | 294
                | 295
                | 296
                | 47
                | 67
                | 77
                | 78
                | 79
                | 80
                | 630
                | 110
                | 120
                | 168
                | 181
                | 185
                | 198
                | 199
                | 206
                | 217
                | 218
                | 219
                | 220
                | 239
                | 243
                | 254
                | 255
                | 257
                | 258
                | 291
                | 292
                | 293
                | 379
                | 380
                | 464
                | 470
                | 424
        )
        && (id != 411 || (!(npc.ai[1] >= 180.0) && !(npc.ai[1] < 90.0)));
    if chain {
        // `:60304-60327` — the switch: the named cases break through to
        // `return true`; the default returns the critter set (528-532 skip
        // the return and break through too).
        match id {
            409 | 415 | 419 | 425 | 427 | 428 | 429 | 508 | 524 | 525 | 526 | 527
            | 580 | 582 | 528 | 529 | 530 | 532 => true,
            _ => crate::npc_ai3_speeds::TURN_CRITTERS.contains(&id),
        }
    } else {
        true
    }
}

/// S1-D-3p (walker migration) — [`walker_step_ladder`] with the C#'s
/// `AI_003_Fighters` target core replacing the invented 80×40-tile aggro
/// box: `TargetClosest()` at the C# position (`NPC.cs:58047`, under the
/// `ai[3] < num57` gate `:58014`/`:57711-57714` and
/// [`fighters_not_discouraged`]), the `:58048-58051` directionY bottom
/// re-check, then the SAME velocity write (the `npc_ai3_speeds` ladder,
/// the direct `facing * speed` fallback) and the SAME [`walker_integrate`]
/// choreography. The discouraged arm ports the C# wander
/// (`NPC.cs:58053-58079`) behind the `:58053` `!(ai[2] > 0f) ||
/// !CanBeBusyWithAction(type)` guard (F119 c1046): the day-above-surface
/// `EncourageDespawn(10)`, the stationary two-tick facing flip and the
/// `direction == 0 → 1` fixup ([`fighter_discouraged_wander`]).
///
/// Equivalence (BEHAVIOUR FROZEN, tests-as-code below): inside the chase
/// gate, for integer-aligned positions the helper's int-centre facing
/// (`NPC.cs:78707-78716`) equals the old float-centre dx sign bit-for-bit
/// (every batch kind has an even width, the player box is 20×42), the
/// ladder/direct velocity write reads the same inputs, and neither path
/// draws RNG — the A/B twin-seed tests bit-compare facing/sprite_dir/
/// velocity/position and the stream position. The deliberate differences
/// are the C# fidelity fixes: the fractional-position truncation boundary
/// (`:78689`, `:78707-78716`), the dropped distance box (the C# chases gated by the
/// despawn-discouragement arm, not a range window) and the dead-target
/// facing suppression (`:78690-78693`).
/// A02-0050 — TEST-ONLY entry: the live callers (`update_skeleton`,
/// `update_solar_selenian`, ...) thread the `UpdateNPCs` stream through
/// [`walker_step_fighter_rng`]; this wrapper keeps the seeded-0 stream for
/// the unit tests that never hit the graveyard door-bash draw.
#[cfg(test)]
pub fn walker_step_fighter(
    npc: &mut Npc,
    world: &World,
    player: &crate::player::Player,
    params: WalkerParams,
    gravity: f32,
    max_fall: f32,
) {
    let mut rng = tr_core::UnifiedRandom::new(0);
    walker_step_fighter_rng(npc, world, player, params, gravity, max_fall, &mut rng);
}

/// `walker_step_fighter_rng` with the caller's `UpdateNPCs` stream threaded into
/// the AI_003 obstacle scan (`NPC.cs:60525-60990`, the shared tail after the
/// ladder and before the integration: ground probe, step-up, door bash, jump
/// ladder; the only draw is the graveyard bash `Next(60)`).
pub fn walker_step_fighter_rng(
    npc: &mut Npc,
    world: &World,
    player: &crate::player::Player,
    params: WalkerParams,
    gravity: f32,
    max_fall: f32,
    rng: &mut tr_core::UnifiedRandom,
) {
    // The fighter core is `AI_003_Fighters`' — a kind of another style
    // riding this entry as a documented stand-in (the Present Mimic's
    // aiStyle-25 chest machine, `npc.rs`'s dispatch note) keeps the legacy
    // ladder step byte-for-byte until its own machine lands.
    if npc.kind.ai_style() != 3 {
        let (pcx, pcy) = player.center();
        walker_step_ladder(npc, world, pcx, pcy, params, gravity, max_fall, player.dead);
        return;
    }
    fighter_ai3_tail_rng(npc, world, player, params, rng);
    walker_integrate(npc, world, params, gravity, max_fall);
}

/// `AI_003_Fighters`' shared body after the per-type block — the
/// `:56500`/`:57693-57758` head flags, the `:58014` chase gate
/// (`TargetClosest()` at `:58047`), the `:58053` discouraged/wander arm, the
/// `:58081-59082` velocity ladder and the `:60525-60990` obstacle scan —
/// WITHOUT the gravity/collision integration. Returns `true` when the chase
/// arm ran. [`walker_step_fighter_rng`] runs this then [`walker_integrate`];
/// a kind with a per-tick `noGravity`/`noTileCollide` state (the Goblin
/// Summoner 471's `ai[3] < 0` shadowflame phase, `NPC.cs:57143-57144`)
/// runs this and its own integration.
pub fn fighter_ai3_tail_rng(
    npc: &mut Npc,
    world: &World,
    player: &crate::player::Player,
    params: WalkerParams,
    rng: &mut tr_core::UnifiedRandom,
) -> bool {
    // `:56500` — the unconditional bottom-aligned reset at the head of
    // `AI_003_Fighters`, before the chase gate. The in-gate `:58048-58051`
    // recheck below subsumes it while chasing but not in the discouraged arm.
    crate::npc_ai_fighter_scan::fighter_head_direction_y(npc, player.y + player.height);
    // `:57693-57702` — flag6 (`vx == 0 && !justHit`) sampled at the AI head,
    // BEFORE the ladder writes vx.
    let flag6 = npc.vx == 0.0 && !npc.just_hit;
    // `:57743-57752` — flag8 from the type gate.
    let flag8 = crate::npc_ai_fighter_scan::fighter_flag8(npc.kind.cs_id());
    // `:57711-57714` — num57 (the 120 teleport arm's 180; no batch kind
    // is 120, the fold keeps the gate verbatim).
    let num57 = if npc.kind.cs_id() == 120 { 180.0 } else { 60.0 };
    let mut chasing = false;
    // `:58014` — the chase gate.
    if npc.ai[3] < num57 && fighters_not_discouraged(npc, world) {
        chasing = true;
        // `:58047` — the shared selection (`npc_target.rs`, the
        // `update_zombie` wiring convention: one session player, stock
        // aggro/no-aggro/tank inputs, ticker 0 until the EverLastingTicker
        // plumb).
        let cand = crate::npc_target::session_candidate_for(player, npc.kind);
        crate::npc_target::target_closest(npc, world, &[cand], true, 3, 0);
        // BUG-07's lockstep write, as `walker_step` (`NPC.cs:19867`) and
        // the zombie wiring.
        npc.sprite_dir = npc.facing;
        // `:58048-58051` — `directionY > 0 && player.Center.Y <= Bottom.Y`
        // flips the vertical facing back up.
        let h = npc_size_h(npc);
        if npc.direction_y > 0 && player.center().1 <= npc.y + h {
            npc.direction_y = -1;
        }
    } else if !(npc.ai[2] > 0.0)
        || !fighter_can_be_busy_with_action(npc.kind.cs_id())
    {
        // `:58053` — `else if (!(ai[2] > 0f) || !CanBeBusyWithAction(type))`.
        fighter_discouraged_wander(npc, world);
    }
    // `:58081-59082` — the velocity ladder runs EVERY tick in the C# (a
    // sibling of the chase/wander if-chain, as `npc_ai_style3::fighter_core_step`);
    // the direct `facing * speed` fallback stays chase-only for the declined
    // kinds.
    let (pcx, pcy) = player.center();
    let ladder = run_ai3_ladder(
        npc,
        world,
        pcx,
        pcy,
        crate::npc::GRAVITY,
        player.dead,
    );
    if ladder.is_none() {
        if npc.kind.cs_id() == 424 {
            // `NPC.cs:60407-60483` — the 424 shooter-walker row uses the
            // defaults `num181 = 1`, `num182 = 0.07`, `num183 = 0.8`: over-cap
            // grounded `velocity *= 0.8`, else accelerate ±0.07 toward
            // `direction` clamped at ±1 (audit 4 c8439-c8443).
            // A02-0102: the C# block is a sibling of the `:58014` chase gate
            // — for 424 its gate is `flag17 == false`, so it runs whenever
            // `ai[2] <= 0` (also on discouraged ticks), not only while
            // chasing; the aim pose (`ai[2] > 0`) still skips it.
            if npc.ai[2] <= 0.0 {
                let cap = 1.0f32;
                if npc.vx < -cap || npc.vx > cap {
                    if npc.vy == 0.0 {
                        npc.vx *= 0.8;
                    }
                } else if npc.vx < cap && npc.facing == 1 {
                    npc.vx += 0.07;
                    if npc.vx > cap {
                        npc.vx = cap;
                    }
                } else if npc.vx > -cap && npc.facing == -1 {
                    npc.vx -= 0.07;
                    if npc.vx < -cap {
                        npc.vx = -cap;
                    }
                }
            }
        } else if chasing {
            npc.vx = npc.facing as f32 * params.speed;
        }
    }
    // `:60525-60990` — the shared obstacle scan tail at the C# position:
    // after the ladder, BEFORE the integration (the ground probe, the
    // step-up, the door bash and the jump ladder). `hop_flag` is the ladder's
    // `fx.hop_flag` (the `:57847`/`:58525` scarecrow flag).
    let hop_flag = ladder.unwrap_or(false);
    crate::npc_ai_fighter_scan::fighter_obstacle_scan_g(
        npc,
        world,
        rng,
        flag8,
        hop_flag,
        flag6,
        num57,
        player.center(),
    );
    chasing
}

/// The RETIRED v1 flyer archetype's fly-and-bob step (W4-b2b: was
/// false-cited as `AI_002_FloatingEye`, `NPC.cs:52274+` — the normalized
/// 0.12 aim, the ±3 clamp and the `sin(anim*3)*0.4` bob appear NOWHERE in
/// the C# arm; the faithful machine is `npc_ai_eye::floating_eye_ai`,
/// wired on the aiStyle-2 axis). Test-only: the last live caller
/// (`update_eye`) retired with the wiring; the archetype stays for the
/// A/B pin (`the_flyer_homes_and_bounces`).
#[allow(dead_code)]
pub fn flyer_step(
    npc: &mut Npc,
    world: &World,
    target_x: f32,
    target_y: f32,
    params: FlyerParams,
) {
    let (w, h) = (npc_size_w(npc), npc_size_h(npc));
    let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
    let dx = target_x - cx;
    let dy = target_y - cy;
    let d = (dx * dx + dy * dy).sqrt().max(1.0);
    npc.vx = (npc.vx + dx / d * params.accel).clamp(-params.max_speed, params.max_speed);
    npc.vy = (npc.vy + dy / d * params.accel).clamp(-params.max_speed, params.max_speed);
    let nx = npc.x + npc.vx;
    if !crate::player::collides_rect(world, nx, npc.y, w, h) {
        npc.x = nx;
    } else {
        npc.vx = -npc.vx * 0.5;
    }
    let bob = (npc.anim * 3.0).sin() * 0.4;
    let ny = npc.y + npc.vy + bob;
    if !crate::player::collides_rect(world, npc.x, ny, w, h) {
        npc.y = ny;
    } else {
        npc.vy = -npc.vy * 0.5;
    }
    npc.facing = if dx >= 0.0 { 1 } else { -1 };
    if npc.y > world.height as f32 * TILE_PX + 200.0 {
        npc.hp = 0;
    }
}

/// `AI_005`'s per-kind rotation arm (`NPC.cs:51180-51256`) — the four
/// shapes the fly core ends with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverRotation {
    /// `:51245-51248` — the aim tilt (`atan2(num5, num4) - 1.57`): the
    /// types 6/94/173/619.
    Aim,
    /// `:51180-51192` — the sprite-aim arm (type 23): the sprite direction
    /// follows the aim's x sign and the rotation is `atan2(num5, num4)`
    /// (+π when the aim points left).
    SpriteAim,
    /// `:51249-51253` — the type-42/176/205/231-235 arm: the sprite
    /// direction follows the velocity's x sign and the rotation is
    /// `velocity.X * 0.1`.
    VelocityX,
    /// `:51254-51257` — the else arm: the velocity tilt
    /// (`atan2(velocity.Y, velocity.X) - 1.57`).
    Velocity,
}

/// The hover tunables — `AI_005_EaterOfSouls`'s per-kind `num`/`num2`
/// pairs (`NPC.cs:50899-50980`: the max speed / the acceleration) plus the
/// per-kind gates of the shared fly core. The table is pinned by
/// `the_hover_presets_match_the_csharp_table`, so the anchors cannot drift
/// again (the pre-audit HORNET carried type 205's pair).
#[derive(Clone, Copy, Debug)]
pub struct HoverParams {
    /// `num` — the desired speed (the target vector scaled to it).
    pub max_speed: f32,
    /// `num2` — the velocity approach per tick.
    pub accel: f32,
    /// The type-42/231-235 family arm (`NPC.cs:50938-50959`): its `num`/`num2`
    /// take the `2f - scale` factor and its `velocity.Y` the surface-gated
    /// ×0.97 climb/dive damping. `false` for every other hover kind, which
    /// keeps the plain `num`/`num2` and never damps.
    pub surface_damped: bool,
    /// `flag5` (`NPC.cs:51045`) — the approach's extra add on a sign
    /// reversal. It is true for the kinds **outside** {6, 42, 94, 139, 173,
    /// 619} and outside [231, 235]; the Eater of Souls (6) and the Hornet
    /// (42) are in the excluded set and never get the extra add.
    pub double_add: bool,
    /// `noTileCollide` (`SetDefaults`) — the kinds that fly through the
    /// tiles: the hover kinds whose `SetDefaults` sets it are type 5
    /// (`NPC.cs:8771`), type 23 (`:9103-9117`) and type 139 (`:10773`);
    /// 6/173 are `noGravity`-only (`:8773-8802` / `:11208-11233`).
    /// W4-d22: this gates the WRAPPER's integration tail
    /// (raw `position += velocity` vs the flyer collision), NOT the bounce
    /// arm — the C# bounce list (`:51258`) holds the colliding kinds too,
    /// and only the noTileCollide ones skip it because the raw integration
    /// never latches `collideX/Y`; type 6/173 collide and take the 0.4
    /// bounce. The others bounce with `bounce`.
    pub no_tile_collide: bool,
    /// The tile bounce's restitution (`NPC.cs:51258-51308`): `num14` = 0.7
    /// for the family, 0.4 for the types 6/173.
    pub bounce: f32,
    /// The per-kind rotation arm (`NPC.cs:51180-51256`).
    pub rotation: HoverRotation,
    /// `flag4`'s ±0.023 `ai[0]` bob drift (`NPC.cs:51044-51071`) with the
    /// ALWAYS-true gate (`(num7 > 100f) | flag4`, `:51048` — `flag4` lists
    /// 619 at `:51044`). `true` only for the BloodSquid; the num8 kinds
    /// (6/139/173/205) and the other flag4 kinds (42/94/176/231-235) run
    /// their drift through the `drift: HoverDrift` arm below, and the bees
    /// run theirs kind-locally
    /// in `update_bee_hover`.
    pub bob_drift: bool,
    /// The <150px approach boost (`NPC.cs:51072-51076`): `velocity +=
    /// num4/num5 * 0.007` on the normalized aim when the snapped distance
    /// `num7 < 150f` — the C# gate lists {6, 94, 173, 619}. Only the
    /// BloodSquid's preset uses this flag; the 6/173 pair (num8) and 94
    /// (flag4) carry the same blend through `drift: HoverDrift` (205 is
    /// num8 without the near pass; 139 is num8 without it too).
    pub close_boost: bool,
    /// The BloodSquid's −0.3 rise (`NPC.cs:51083-51086`): the ELSE-if of
    /// the dead-target flee — `type == 619 && Center.Y > targetData.Center.Y
    /// - 200f` drops `velocity.Y` by 0.3 before the approach.
    pub hover_rise: bool,
    /// W4-d22: the `num8 | flag4` drift arm (`NPC.cs:51046-51077`). The
    /// Eater of Souls (6) takes it when the raw aim distance > 100; the
    /// Hornet (42) and the bees (210/211) take it every tick (`flag4`).
    pub drift: HoverDrift,
    /// W4-d22: the wet tail (`NPC.cs:51316-51327` for the types
    /// 6/94/173/619, `:51341-51355` for 42/176/231-235): the sinking
    /// ×0.95 damp, the lift and the −2/−4 cap. The Hornet row also
    /// re-picks the target (`:51354`) — the wrapper resolves it after
    /// the wet lift.
    pub wet: HoverWet,
    /// W4-d22: the per-tick dust gate (`NPC.cs:51258-51315`): the
    /// `Main.rand.Next(N) == 0` roll consumed EVERY tick, the dust type
    /// and the colour/scale the spawn carries. `None` for the kinds the
    /// gate excludes (the Hornet, the bees). The spawn's colour is
    /// `default(Color)` — the C# passes `this.color` (the NPC field is
    /// never written on these kinds, `NPC.cs:6503`) or the literal
    /// default; both are the all-zero XNA colour. The scale is the
    /// NPC's `scale`.
    pub dust: Option<HoverDust>,
    /// W4-d22: the day/dead flee exemption (`NPC.cs:51512`): the
    /// `Main.IsItDay()` term is gated OFF for the listed kinds, the dead
    /// term fires for everyone. The servant (5) is NOT on the list — it
    /// flees at dawn (`velocity.Y -= 0.06`); the Meteor Head (23) IS.
    pub dawn_exempt: bool,
}

/// W4-d22: the `num8 | flag4` drift arm (`NPC.cs:51046-51077`) — the
/// `ai[0]` counter's ±0.023 nudges on the velocity, ahead of the approach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverDrift {
    /// Outside both sets — no drift (the servant, the Meteor Head, the
    /// Parrot).
    None,
    /// `num8` (the Eater of Souls 6, the Crimera 173): the arm runs only
    /// when the raw aim distance `num7 > 100` (`:51048`), and the near pass
    /// (`num7 < 150`, `:51072-51076`) blends the velocity toward the aim by
    /// ×0.007 (both are in the `:51072` list).
    EaterOfSouls,
    /// `num8` WITHOUT the near pass (the Moth 205 — in `num8` but not in
    /// the `:51072` `{6, 94, 173, 619}` list): the arm runs only when
    /// `num7 > 100`, no close blend.
    Num8,
    /// `flag4` (the Hornet 42, the bees 210/211, the BloodSquid 619's
    /// `bob_drift` block, the Hornet variants 231-235, the Moss Hornet
    /// 176): the arm runs every tick (`(num7 > 100) | flag4` is
    /// unconditionally true); no near pass (the `:51072` type list holds
    /// only 6/94/173/619).
    Flag4,
    /// `flag4` WITH the near pass — the Corruptor (94): in `flag4`
    /// (`NPC.cs:51044`), so the arm runs every tick, AND in the `:51072`
    /// `{6, 94, 173, 619}` list, so the `num7 < 150` ×0.007 blend runs too.
    Flag4Near,
}

/// W4-d22: the wet tail rows (`NPC.cs:51316-51355`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverWet {
    /// No wet arm (the servant, the Meteor Head).
    None,
    /// `:51316-51327` — the Eater of Souls row: `velocity.Y > 0` damps
    /// ×0.95, then −0.3 lift, cap −2.
    EaterOfSouls,
    /// `:51341-51355` — the Hornet row: ×0.95, −0.5 lift, cap −4, and a
    /// `TargetClosest()` re-pick while wet.
    Hornet,
}

/// W4-d22: the per-tick dust gate row (`NPC.cs:51297-51315`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoverDust {
    /// The gate's `Main.rand.Next(N)` bound (20 for the bounce-list kinds,
    /// 40 for the else arm).
    pub gate: i32,
    /// The `Dust.NewDust` type (`num16`/the literal 5): 18 for the Eater
    /// of Souls / Meteor Head, 5 for the servant.
    pub dust_type: i32,
    /// The spawn's scale: the bounce-list arm passes `this.scale`
    /// (`:51304`), the else arm the stock 1.0 (`:51312`).
    pub use_npc_scale: bool,
    /// The `Dust.NewDust` alpha: the bounce-list arm passes the literal 75
    /// (`:51304`, the 9-arg overload with `this.color`/`this.scale`), the
    /// else arm keeps the 7-arg overload's default 0 (`:51312`).
    pub alpha: i32,
}

impl HoverParams {
    /// The Eater of Souls (type 6; `NPC.cs:50901-50914`: num 4, num2 0.02).
    /// `flag5` is false for it (`:51045`); its `SetDefaults` case 6
    /// (`:8773-8802`) sets `noGravity` ONLY — no `noTileCollide` row (the
    /// head default false, `:8522`) — so it COLLIDES with the tiles and takes
    /// the `:51261-51263` ±0.4 bounce (the same arm the Crimera's comment
    /// names for the colliding 6/173 pair). The rotation is the aim tilt
    /// (`:51245-51248`). The num8 drift (`:51043`, the >100px gate) and the
    /// type-6 <150px near blend (`:51072-51076`) are NOT frozen: both run
    /// through the `drift: HoverDrift::EaterOfSouls` arm below. The separate
    /// `close_boost` flag is inert for this preset (the blend is gated by
    /// `drift`, not by `close_boost`), so it correctly stays `false`.
    pub const EATER_OF_SOULS: Self = Self {
        max_speed: 4.0,
        accel: 0.02,
        surface_damped: false,
        double_add: false,
        no_tile_collide: false,
        bounce: 0.4,
        rotation: HoverRotation::Aim,
        bob_drift: false,
        close_boost: false,
        hover_rise: false,
        // W4-d22: `num8` holds type 6 (`:51043`) — the >100 drift + the
        // <150 near blend; the wet row `:51316`; the `:51297` Next(20)
        // gate spawns type-18 dust at `this.color`/`this.scale`; type 6
        // IS on the dawn-flee exemption list (`:51512`).
        drift: HoverDrift::EaterOfSouls,
        wet: HoverWet::EaterOfSouls,
        dust: Some(HoverDust {
            gate: 20,
            dust_type: 18,
            use_npc_scale: true,
            alpha: 75,
        }),
        dawn_exempt: true,
    };
    /// The Hornet (type 42; `NPC.cs:50938-50941`: num 3.5, num2 0.021).
    /// Type 205 is the *other* hover kind (`NPC.cs:50961-50964`: 3.25/0.018) —
    /// this preset must not carry its pair. `flag5` is false for the Hornet
    /// (`:51045`), it **collides** with the tiles (`SetDefaults` case 42 sets
    /// `noGravity` only), so it takes the ×0.7 bounce (`:51260`), and its
    /// rotation is the `velocity.X * 0.1` arm (`:51249-51253`).
    pub const HORNET: Self = Self {
        max_speed: 3.5,
        accel: 0.021,
        surface_damped: true,
        double_add: false,
        no_tile_collide: false,
        bounce: 0.7,
        rotation: HoverRotation::VelocityX,
        bob_drift: false,
        close_boost: false,
        hover_rise: false,
        // W4-d22: `flag4` holds type 42 (`:51044`) — the every-tick drift;
        // the wet row `:51343-51355` (the TargetClosest re-pick rides the
        // wrapper); the `:51297` dust gate EXCLUDES type 42 (no dust);
        // type 42 is on the dawn-flee exemption list (`:51512`).
        drift: HoverDrift::Flag4,
        wet: HoverWet::Hornet,
        dust: None,
        dawn_exempt: true,
    };
    /// The Servant of Cthulhu (type 5; `NPC.cs:50976-50979`: num 5, num2
    /// 0.03). The servant has its own arm now (S1-D-3k); the row stays as
    /// the record of the C#'s type-5 pair.
    pub const SERVANT_OF_CTHULHU: Self = Self {
        max_speed: 5.0,
        accel: 0.03,
        surface_damped: false,
        double_add: true,
        no_tile_collide: true,
        bounce: 0.4,
        rotation: HoverRotation::Velocity,
        bob_drift: false,
        close_boost: false,
        hover_rise: false,
        // W4-d22: type 5 is in neither drift set nor any wet row; it is
        // NOT on the `:51258` bounce list, so it takes the ELSE dust arm
        // (`:51310`): Next(40), type-5 dust, default colour/scale. It is
        // NOT on the dawn-flee exemption list (`:51512`) — the servant
        // climbs away at dawn (`velocity.Y -= 0.06`).
        drift: HoverDrift::None,
        wet: HoverWet::None,
        dust: Some(HoverDust {
            gate: 40,
            dust_type: 5,
            use_npc_scale: false,
            // `:51312` — the 7-arg overload keeps the default alpha 0.
            alpha: 0,
        }),
        dawn_exempt: false,
    };
    /// W4-d36 — the Crimera (173, `NPC.cs:50901-50914` shares the Eater of
    /// Souls' num 4 / num2 0.02): flag5 false (`:51045` lists 173), the
    /// ×0.4 bounce (`:51261-51263`), the aim-tilt rotation (`:51245`).
    /// FIX vs the in-flight stash: `SetDefaults` case 173 (`:11208-11233`)
    /// writes `noGravity` ONLY — no `noTileCollide` row (the head default
    /// false, `:8522`) — so the Crimera COLLIDES; the ×0.4 restitution
    /// arm exists precisely for the colliding 6/173 pair. (The base
    /// EATER_OF_SOULS row's old `no_tile_collide: true` claim was the same
    /// pre-audit error — corrected to match `:8733-8745`.)
    pub const CRIMERA: Self = Self {
        max_speed: 4.0,
        accel: 0.02,
        surface_damped: false,
        double_add: false,
        no_tile_collide: false,
        bounce: 0.4,
        rotation: HoverRotation::Aim,
        bob_drift: false,
        close_boost: false,
        hover_rise: false,
        // I2-2 review: the Crimera (173) is in `num8` (`:51043`) — the bob
        // runs at `num7 > 100` and the near blend at `num7 < 150` (the
        // `{6,94,173,619}` `:51072` list).
        drift: HoverDrift::EaterOfSouls,
        // 173 IS in the `:51316` wet row (the Eater of Souls' −0.3 lift).
        wet: HoverWet::EaterOfSouls,
        // I2-2 census: 173 is NOT on the `:51297` exclusion list, so it
        // rolls the per-tick `Next(20)` gate; the `:51300` override makes
        // its dust type 5 (`num16 = 5`).
        dust: Some(HoverDust {
            gate: 20,
            dust_type: 5,
            use_npc_scale: true,
            alpha: 75,
        }),
        // 173 IS on the `:51512` dawn-flee exemption list.
        dawn_exempt: true,
    };
    /// The Corruptor (type 94; `NPC.cs:50915-50919`: num 4.2, num2 0.022;
    /// `SetDefaults` case 94 `:10101-10115` sets `noGravity` ONLY — no
    /// `noTileCollide` row — so it collides and takes the ×0.7 family
    /// bounce `:51258-51264`). `flag5` false (`:51045` lists 94), the aim
    /// rotation (`:51245`: 6/94/173/619), the `flag4` drift every tick
    /// (`:51044`) WITH the <150px near blend (`:51072`), the `:51316`
    /// wet row (6/94/173/619), the `:51297` Next(20) type-18 dust gate
    /// (94 is not on the exclusion list and `num17` stays 18 — only 173
    /// overrides to 5), and the `:51512` dawn-flee exemption.
    pub const CORRUPTOR: Self = Self {
        max_speed: 4.2,
        accel: 0.022,
        surface_damped: false,
        double_add: false,
        no_tile_collide: false,
        bounce: 0.7,
        rotation: HoverRotation::Aim,
        bob_drift: false,
        close_boost: false,
        hover_rise: false,
        drift: HoverDrift::Flag4Near,
        wet: HoverWet::EaterOfSouls,
        dust: Some(HoverDust {
            gate: 20,
            dust_type: 18,
            use_npc_scale: true,
            alpha: 75,
        }),
        dawn_exempt: true,
    };
    /// W4-d36 — the Moss Hornet (176, `NPC.cs:50966-50969`: num 4 / num2
    /// 0.017): flag5 TRUE — FIX vs the in-flight stash, which carried
    /// false: the `:51045` exclusion list is {173, 6, 42, 231-235, 94,
    /// 139, 619} and 176 is NOT in it. It collides (`SetDefaults` case
    /// 176 sets `noGravity` only, `:11263`), the ×0.7 family bounce
    /// (`:51260`), the velocity-X rotation (`:51249-51252`).
    pub const MOSS_HORNET: Self = Self {
        max_speed: 4.0,
        accel: 0.017,
        surface_damped: false,
        double_add: true,
        no_tile_collide: false,
        bounce: 0.7,
        rotation: HoverRotation::VelocityX,
        bob_drift: false,
        close_boost: false,
        hover_rise: false,
        // I2-2 review: 176 is in `flag4` (`:51044`) — the bob runs EVERY
        // tick. The wet lift is the `:51341-51353` Hornet-family row, owned
        // by `style5_tail` (not `params.wet`).
        drift: HoverDrift::Flag4,
        wet: HoverWet::None,
        dust: None,
        // 176 IS on the `:51512` dawn-flee exemption list.
        dawn_exempt: true,
    };
    /// W4-d36 — the Moth (205, `NPC.cs:50961-50964`: num 3.25 / num2
    /// 0.018): flag5 true (outside the `:51045` exclusion set), the ×0.7
    /// bounce (`SetDefaults` case 205 sets `noGravity` only, `:11665`),
    /// the velocity-X rotation (`:51249-51252`).
    pub const MOTH: Self = Self {
        max_speed: 3.25,
        accel: 0.018,
        surface_damped: false,
        double_add: true,
        no_tile_collide: false,
        bounce: 0.7,
        rotation: HoverRotation::VelocityX,
        bob_drift: false,
        close_boost: false,
        hover_rise: false,
        // I2-2 review: 205 is in `num8` (`:51043`) — the bob runs at
        // `num7 > 100`; 205 is NOT in the `:51072` near-blend list, so no
        // close blend. The wet lift is `:51328-51340`, owned by
        // `style5_tail`.
        drift: HoverDrift::Num8,
        wet: HoverWet::None,
        dust: None,
        // 205 IS on the `:51512` dawn-flee exemption list.
        dawn_exempt: true,
    };
    /// The Meteor Head (type 23; `NPC.cs:50971-50974`: num 1, num2 0.03).
    /// `flag5` is true for it, it flies through the tiles (`SetDefaults`
    /// case 23) and its rotation is the sprite-aim arm (`:51180-51192`).
    pub const METEOR_HEAD: Self = Self {
        max_speed: 1.0,
        accel: 0.03,
        surface_damped: false,
        double_add: true,
        no_tile_collide: true,
        bounce: 0.7,
        rotation: HoverRotation::SpriteAim,
        bob_drift: false,
        close_boost: false,
        hover_rise: false,
        drift: HoverDrift::None,
        wet: HoverWet::None,
        dust: Some(HoverDust {
            gate: 20,
            dust_type: 18,
            use_npc_scale: true,
            alpha: 75,
        }),
        dawn_exempt: true,
    };
    /// W4-d42 - the Blood Squid (type 619; `NPC.cs:50920-50923`:
    /// num 6, num2 0.1). `flag5` is false for it (`:51045` lists
    /// 619 in the excluded set), it COLLIDES with the tiles
    /// (`SetDefaults` 619 writes noGravity only, `:16977`) so it
    /// takes the x0.7 bounce (`:51260`), and its rotation is the
    /// aim tilt (`:51245-51248` lists 619). W4-d42 FINAL: the flag4
    /// bob (`:51044-51071`, the ALWAYS-true `(num7 > 100f) | flag4`
    /// gate `:51048`), the <150px approach boost (`:51072-51076`,
    /// 619 in the {6, 94, 173, 619} set) and the -0.3 rise
    /// (`:51083-51086`, the dead-flee's else-if) are now modelled —
    /// the ANALYSIS roster-join gap CLOSED.
    pub const BLOOD_SQUID: Self = Self {
        max_speed: 6.0,
        accel: 0.1,
        surface_damped: false,
        double_add: false,
        no_tile_collide: false,
        bounce: 0.7,
        rotation: HoverRotation::Aim,
        bob_drift: true,
        close_boost: true,
        hover_rise: true,
        // 619's bob is `flag4` (`:51044`) and carries the <150 near blend
        // (`:51072`); the legacy `bob_drift` block above models that pair.
        drift: HoverDrift::None,
        // I2-2 review: 619 IS in the `:51316` wet row (the −0.3 lift).
        wet: HoverWet::EaterOfSouls,
        dust: None,
        dawn_exempt: true,
    };
    /// W4-d37 — the HornetFatty (type 231; `NPC.cs:50942-50945`: num 3,
    /// num2 0.017 — the type-231 override of the 42/231-235 family arm).
    /// The family's `2f - scale` factor + surface damping (`:50947-50959`),
    /// `flag5` false (`:51045` excludes 231-235), tile collision with the
    /// 0.7 bounce (`:51258`), the `velocity.X * 0.1` rotation (`:51249`).
    /// The stinger arm (`:51341+`) is the documented stand-in skip — the
    /// base Hornet's hover precedent.
    pub const HORNET_FATTY: Self = Self {
        max_speed: 3.0,
        accel: 0.017,
        surface_damped: true,
        double_add: false,
        no_tile_collide: false,
        bounce: 0.7,
        rotation: HoverRotation::VelocityX,
        bob_drift: false,
        close_boost: false,
        hover_rise: false,
        // I2-2 review: 231 is in `flag4` (`:51044`) — the bob runs every
        // tick. The wet lift is the `:51341-51353` family row
        // (`style5_tail`).
        drift: HoverDrift::Flag4,
        wet: HoverWet::None,
        dust: None,
        dawn_exempt: true,
    };
    /// W4-d37 — the HornetHoney/Leafy/Spikey/Stingy (types 232-235;
    /// `NPC.cs:50938-50941`: the family base num 3.5, num2 0.021 — no
    /// per-type override). The same family gates as HORNET_FATTY.
    pub const HORNET_VARIANT: Self = Self {
        max_speed: 3.5,
        accel: 0.021,
        surface_damped: true,
        double_add: false,
        no_tile_collide: false,
        bounce: 0.7,
        rotation: HoverRotation::VelocityX,
        bob_drift: false,
        close_boost: false,
        hover_rise: false,
        // I2-2 review: 232-235 are in `flag4` (`:51044`) — the bob runs
        // every tick. The wet lift is the `:51341-51353` family row
        // (`style5_tail`).
        drift: HoverDrift::Flag4,
        wet: HoverWet::None,
        dust: None,
        dawn_exempt: true,
    };
    /// W4-d37 — the Parrot (type 252; `NPC.cs:50925-50936`): num 6 /
    /// num2 0.1 when the target is hittable, else num 2 / num2 0.01. The
    /// preset carries the chase pair; `hover_step`/`hover_flee` swap to the
    /// idle pair through `parrot_pair` when `Collision.CanHit` fails.
    /// `flag5` true (`:51045` — 252 is outside the excluded set), tile
    /// collision with the 0.7 bounce (`:51258` — 252 is NOT in the
    /// noTileCollide list), the else-arm velocity tilt (`:51254-51257`).
    pub const PARROT: Self = Self {
        max_speed: 6.0,
        accel: 0.1,
        surface_damped: false,
        double_add: true,
        no_tile_collide: false,
        bounce: 0.7,
        rotation: HoverRotation::Velocity,
        bob_drift: false,
        close_boost: false,
        hover_rise: false,
        // I2-2 census: type 252 is NOT on the `:51258` bounce list and is
        // explicitly excluded from both dust arms (`:51297`'s list and
        // `:51310`'s `type != 252` gate) — no dust, no draw. 252 IS on the
        // dawn-flee exemption list (`:51512`).
        drift: HoverDrift::None,
        wet: HoverWet::None,
        dust: None,
        dawn_exempt: true,
    };
}

/// The hover AI's aim (`NPC.GetTargetData`): the centre drives the desired
/// velocity vector (`NPC.cs:51016-51024`: `position + size/2`), the top edge
/// drives the type-42/231-235 vertical-damping gate (`NPC.cs:50951`/`:50955`:
/// `Main.player[target].position.Y - base.position.Y` — a top-to-top
/// comparison, taken before the 8-px grid floor at `:51019-51024`).
#[derive(Clone, Copy, Debug)]
pub struct HoverTarget {
    /// The target's centre X (`targetData.Position.X + Width/2`); 0 when
    /// `targetData.Type == None` (the default struct).
    pub center_x: f32,
    /// The target's centre Y (`targetData.Position.Y + Height/2`); 0 when
    /// `targetData.Type == None`.
    pub center_y: f32,
    /// `Main.player[target].position.Y` — the type-42/231-235 damping gate
    /// reads the player position directly (`NPC.cs:50951`/`:50955`), so it
    /// stays the live player's top edge even when the target is invalid.
    pub top_y: f32,
    /// `targetData.Type != NPCTargetType.None` (`NPC.GetTargetData`,
    /// `NPC.cs:6932-6943` + `HasValidTarget` `:6688-6702`: an in-range
    /// active, non-dead, non-ghost player). `false` feeds the default
    /// `NPCAimedTarget` (centre 0,0, zero box): the C# `flag` at
    /// `:50891-50898` is then unreachable-false, the aim snaps to world
    /// origin, and the Parrot's `:50927` `Type != None` gate takes the
    /// idle 2 / 0.01 pair before `Collision.CanHit` is tested.
    pub valid: bool,
}

/// The 8-px grid floor of the aim (`NPC.cs:51019-51024`):
/// `(int)(value / 8f) * 8`.
pub(crate) fn snap8(value: f32) -> f32 {
    ((value / 8.0) as i32 * 8) as f32
}

/// `:51258`'s bounce-list membership: 6/619/23/42/94/139/173/176/205/
/// 210/211/231-235. The Parrot (252) is NOT in it — the C# never enters
/// the bounce block (and its dust arm is excluded at `:51297`/`:51310`),
/// so it must not reflect off tiles. The noTileCollide kinds (5/23/139)
/// never latch `collideX/Y`, so the gate is inert for them;
/// type 6/173 collide and their 0.4 bounce is live (`:51266-51277`).
fn hover_in_bounce_list(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::EaterOfSouls
            | NpcKind::BloodSquid
            | NpcKind::MeteorHead
            | NpcKind::Hornet
            | NpcKind::Corruptor
            | NpcKind::Probe
            | NpcKind::Crimera
            | NpcKind::MossHornet
            | NpcKind::Moth
            | NpcKind::Bee
            | NpcKind::BeeSmall
            | NpcKind::HornetFatty
            | NpcKind::HornetHoney
            | NpcKind::HornetLeafy
            | NpcKind::HornetSpikey
            | NpcKind::HornetStingy
    )
}

/// The Parrot (252) `Collision.CanHit` pair (`NPC.cs:50925-50936`): 6 / 0.1
/// while `targetData.Type != NPCTargetType.None` (`valid`) AND the tracked
/// player box is hittable, else the 2 / 0.01 idle drift. `Collision.CanHit(this,
/// targetData)` tests the NPC box against the player rectangle, which
/// `TargetClosest` stores in `npc.target_rect` (`NPC.SetTargetTrackingValues`,
/// `:78689`; the solo port's candidate has no tank pet, so this is always the
/// player box, matching `GetTargetData(ignorePlayerTankPets: true)`).
fn parrot_pair(npc: &Npc, world: &World, w: f32, h: f32, valid: bool) -> (f32, f32) {
    // `:50927` — the `targetData.Type != None` gate short-circuits CanHit:
    // an invalid target (dead/ghost/stale) takes the idle arm even when the
    // stored rect is hittable.
    if !valid {
        return (2.0, 0.01);
    }
    let (rx, ry, rw, rh) = npc.target_rect;
    if crate::projectile::can_hit(
        world, npc.x, npc.y, w, h, rx as f32, ry as f32, rw as f32, rh as f32,
    ) {
        (6.0, 0.1)
    } else {
        (2.0, 0.01)
    }
}

/// `NPC.cs:50901-50913` — the type 6/173 world-mode overlay on the base
/// 4 / 0.02 pair: the Eater of Souls takes the expert `num2 = 0.035`
/// whenever `Main.expertMode` holds (`Main.cs:2899`, `Difficulty >= Expert`;
/// `Main.Difficulty` `:2905-2923` maps GameMode 1/2 and adds one under
/// `getGoodWorld`, so a Classic For The Worthy world is Expert too — F119
/// c1047), and the Remix world overrides BOTH (`num = 5f; num2 = 0.06f`)
/// for the 6/173 pair (`Main.remixWorld`).
fn eos_world_pair(id: i32, world: &World, max_speed: f32, accel: f32) -> (f32, f32) {
    if id != 6 && id != 173 {
        return (max_speed, accel);
    }
    let mut max_speed = max_speed;
    let mut accel = accel;
    // `:50905-50908` — `if (type == 6 && Main.expertMode) num2 = 0.035f;`
    // with the `Main.Difficulty` mapping above (`Main.cs:2905-2923`, Journey
    // slider override included via `npc::npc_expert_mode`, C0305).
    if id == 6 && crate::npc::npc_expert_mode(world) {
        accel = 0.035;
    }
    if world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
        max_speed = 5.0;
        accel = 0.06;
    }
    (max_speed, accel)
}

/// `NPC.cs:51050-51070` — the `ai[0]` bob counter the drift arms share:
/// `ai[0]++`, the sign-driven ±0.023 Y nudge, the ±100 band's X nudge and
/// the 200 → -200 wrap. The C# writes these statements ONCE (inside
/// `if (num8 | flag4)` → `if ((num7 > 100f) | flag4)`); the BloodSquid's
/// `bob_drift` block (`:51044-51071`, `flag4`) and the `HoverDrift` arm
/// (the num8 kinds' >100 gate) both call this helper, so the two copies
/// cannot diverge (a04-s003-11).
fn hover_drift(npc: &mut Npc) {
    npc.ai[0] += 1.0;
    if npc.ai[0] > 0.0 {
        npc.vy += 0.023;
    } else {
        npc.vy -= 0.023;
    }
    if npc.ai[0] < -100.0 || npc.ai[0] > 100.0 {
        npc.vx += 0.023;
    } else {
        npc.vx -= 0.023;
    }
    if npc.ai[0] > 200.0 {
        npc.ai[0] = -200.0;
    }
}

/// `AI_005_EaterOfSouls`'s fly core (`NPC.cs:51016-51520`) — the AI-only
/// step: the desired velocity = the normalized target vector × `num`;
/// the `num8 | flag4` drift (`:51046-51077`); the velocity approaches the
/// aim by `num2` per tick with the `flag5`-gated double-add on the sign
/// flips (`:51147-51178`); the per-kind rotation (`:51180-51256`); the
/// tile bounce off the PREVIOUS tick's `collideX`/`collideY` latches with
/// `num14` (`:51258-51308`, the `npc_ai_eye` oldVelocity precedent); the
/// wet tail (`:51316-51355`); the day/dead flee (`:51512-51516`) and the
/// velocity-flip netUpdate tail (`:51517-51520`).
///
/// W4-d22: the step no longer integrates — the C# integrates in
/// `UpdateCollision` AFTER `AI()` (`NPC.cs:90490-90498`); the wrapper
/// (`npc.rs::update_hover`) owns the integration tail
/// (`integrate_flyer_collision` / `integrate_no_tile_collide`), the
/// dust/wet half ([`hover_dust_wet`]), the Hornet's stinger ladder
/// (`:51356-51412`) and the flee/netUpdate half ([`hover_flee`]). The
/// bounce reads `npc.old_vx`/`old_vy` (LAST tick's pre-collision velocity,
/// captured by the integration tail at `NPC.cs:92538`) and the
/// `collide_x`/`collide_y` latches it set — NOT an inline probe (the
/// pre-W4-d22 stand-in bounced off a same-tick wall test with a mid-step
/// velocity capture).
///
/// The aim is quantised to the 8-px grid (`:51019-51024`) — the target's
/// centre and the NPC's own centre both floor to 8 px — and the dead-target
/// flee vector (`:51078-51082`) replaces it AFTER the drift (the C# order:
/// normalize `:51025-51042` → drift `:51046` → flee `:51078` → approach).
pub fn hover_step(npc: &mut Npc, world: &World, target: HoverTarget, params: HoverParams) {
    let (w, h) = (npc_size_w(npc), npc_size_h(npc));
    // The type-42/231-235 arm (`NPC.cs:50947-50948`): `num`/`num2` scale by
    // `2f - this.scale` (identity for a default-scale Hornet). The Parrot
    // (252) instead swaps its whole pair on `Collision.CanHit`
    // (`:50925-50936`): the chase 6 / 0.1, or the 2 / 0.01 idle pair.
    let (max_speed, accel) = if npc.kind.cs_id() == 252 {
        parrot_pair(npc, world, w, h, target.valid)
    } else if params.surface_damped {
        let f = 2.0 - npc.scale;
        (params.max_speed * f, params.accel * f)
    } else {
        (params.max_speed, params.accel)
    };
    // a04-s001-3 / a04-s003-1: `NPC.cs:50901-50913` — the type 6/173
    // expert/remix overlay on the base 4 / 0.02 pair (the Eater of Souls
    // and the Crimera share the C# arm).
    let (max_speed, accel) = eos_world_pair(npc.kind.cs_id() as i32, world, max_speed, accel);
    // The same family's vertical damping (`NPC.cs:50949-50959`): only above
    // `worldSurface`, `velocity.Y *= 0.97` when the target is 300+ px below
    // (a climb) or < 80 px below (a dive). Applied before the approach (`:51147`).
    if params.surface_damped && (npc.y / TILE_PX) < world.world_surface as f32 {
        let top_dy = target.top_y - npc.y;
        if top_dy > 300.0 && npc.vy < 0.0 {
            npc.vy *= 0.97;
        }
        if top_dy < 80.0 && npc.vy > 0.0 {
            npc.vy *= 0.97;
        }
    }
    let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
    // `:51016-51024` — the 8-px grid snap: the target's centre and the
    // NPC's own centre both floor to the 8-px grid, and the aim is the
    // difference of the snapped values.
    let mut aim_x = snap8(target.center_x) - snap8(cx);
    let mut aim_y = snap8(target.center_y) - snap8(cy);
    // `:51025-51042` — the normalized aim at the `num` speed; a zero
    // distance keeps the current velocity (`num4 = velocity.X`). `num7`
    // (`:51026`) keeps the PRE-normalize snapped distance for the
    // bob/boost gates.
    // distance keeps the current velocity (`num4 = velocity.X`) — read
    // BEFORE the drift, exactly the C# order.
    let num6 = ((aim_x * aim_x + aim_y * aim_y) as f64).sqrt() as f32;
    // `NPC.cs:51025`: `float num6 = (float)Math.Sqrt(num4 * num4 + num5 * num5);`
    // — the promoted f64 sqrt narrowed back to f32 (a04-s002-5).
    let num7 = num6;
    if num6 == 0.0 {
        aim_x = npc.vx;
        aim_y = npc.vy;
    } else {
        let scale = max_speed / num6;
        aim_x *= scale;
        aim_y *= scale;
    }
    // `:51043-51077` — the `bob_drift` half (the BloodSquid 619, `flag4`
    // `:51044`): `bob_drift` is true only for 619, so the inner
    // `(num7 > 100f) | flag4` gate (`:51048`) is ALWAYS true here and the
    // ±0.023 bob runs every tick. Its `close_boost` carries the <150 blend
    // for 619 only; the num8 kinds (6/139/173/205) and the flag4 kinds
    // (42/94/176/231-235) run the same drift and near blend through the
    // `HoverDrift` arm just below.
    if params.bob_drift {
        // `:51050-51070` — the shared `ai[0]` bob (±0.023, the ±100 band,
        // the 200 wrap); the gate above is ALWAYS true for 619.
        hover_drift(npc);
        // `:51072-51076` — the <150px approach boost on the NORMALIZED
        // aim ({6, 94, 173, 619}; the BloodSquid's preset carries it).
        if params.close_boost && num7 < 150.0 {
            npc.vx += aim_x * 0.007;
            npc.vy += aim_y * 0.007;
        }
    }
    // `:51043-51077` — the `num8 | flag4` drift (the num8 half): the
    // ai[0] counter's ±0.023 nudges (Y by the counter's sign, X by the
    // ±100 band, the 200 wrap), gated on `num7 > 100` for the num8 kinds
    // and unconditional for flag4; then the listed kinds' <150 near blend
    // (6/94/173/619; ×0.007 of the normalized aim). The bees' old stand-in ran the
    // drift BEFORE the normalize (a zero-distance deviation) — the C#
    // order is restored.
    let drift_runs = match params.drift {
        HoverDrift::None => false,
        HoverDrift::EaterOfSouls => num7 > 100.0,
        HoverDrift::Num8 => num7 > 100.0,
        HoverDrift::Flag4 | HoverDrift::Flag4Near => true,
    };
    if params.drift != HoverDrift::None {
        if drift_runs {
            // The same `:51050-51070` counter the `bob_drift` arm runs.
            hover_drift(npc);
        }
        // `:51072-51076` — the near blend (the num8/flag4 type list
        // 6/94/173/619, the only `:51072` members that reach this arm).
        if matches!(params.drift, HoverDrift::EaterOfSouls | HoverDrift::Flag4Near)
            && num7 < 150.0
        {
            npc.vx += aim_x * 0.007;
            npc.vy += aim_y * 0.007;
        }
    }
    // `:51078-51082` — the dead-target flee (`if (flag)`): unreachable in
    // C# because `GetTargetData()` returns default (`Type None`) for a dead
    // player, so the `:50893` guard is skipped and `flag` stays false. No
    // dead branch; only the BloodSquid's ELSE-if rise runs below.
    if params.hover_rise && cy > target.center_y - 200.0 {
        // `:51083-51086` — the BloodSquid's rise: while its centre
        // is above `targetData.Center.Y - 200f` (0 for an invalid target)
        // it sheds 0.3 of upward velocity per tick, BEFORE the approach.
        npc.vy -= 0.3;
    }
    // `:51147-51178` — the approach (`num2`) with the `flag5` double-add
    // on the sign flips.
    if npc.vx < aim_x {
        npc.vx += accel;
        if params.double_add && npc.vx < 0.0 && aim_x > 0.0 {
            npc.vx += accel;
        }
    } else if npc.vx > aim_x {
        npc.vx -= accel;
        if params.double_add && npc.vx > 0.0 && aim_x < 0.0 {
            npc.vx -= accel;
        }
    }
    if npc.vy < aim_y {
        npc.vy += accel;
        if params.double_add && npc.vy < 0.0 && aim_y > 0.0 {
            npc.vy += accel;
        }
    } else if npc.vy > aim_y {
        npc.vy -= accel;
        if params.double_add && npc.vy > 0.0 && aim_y < 0.0 {
            npc.vy -= accel;
        }
    }
    // `:51180-51256` — the per-kind rotation arm. The C# computes
    // `(float)Math.Atan2(...)` in DOUBLE and narrows (`:51185`/`:51190`/
    // `:51247`/`:51256`); the f64 calls keep that rounding.
    match params.rotation {
        HoverRotation::Aim => npc.rotation = (aim_y as f64).atan2(aim_x as f64) as f32 - 1.57,
        HoverRotation::SpriteAim => {
            if aim_x > 0.0 {
                npc.sprite_dir = 1;
                npc.rotation = (aim_y as f64).atan2(aim_x as f64) as f32;
            } else if aim_x < 0.0 {
                npc.sprite_dir = -1;
                npc.rotation = (aim_y as f64).atan2(aim_x as f64) as f32 + 3.14;
            }
        }
        HoverRotation::VelocityX => {
            npc.sprite_dir = if npc.vx > 0.0 { 1 } else { -1 };
            npc.rotation = npc.vx * 0.1;
        }
        HoverRotation::Velocity => {
            npc.rotation = (npc.vy as f64).atan2(npc.vx as f64) as f32 - 1.57
        }
    }
    // `:51258-51308` — the tile bounce, gated on the kind list (the
    // ported kinds: 6/23/42/210/211). It reads the PREVIOUS tick's
    // `collideX`/`collideY` latches and `oldVelocity` (`NPC.cs:92538`'s
    // capture, the port's integration tail) — the `npc_ai_eye` bounce
    // precedent. `num14` = 0.4 for the types 6/173, 0.7 for the rest.
    // The noTileCollide kinds (5/23/139 — the hover `SetDefaults` rows)
    // never latch `collideX/Y`, so the arm is inert for them;
    // types 6/173 collide and bounce (the C# shape kept verbatim).
    if hover_in_bounce_list(npc.kind) && npc.collide_x {
        npc.net_update = true;
        npc.vx = npc.old_vx * -params.bounce;
        if npc.facing == -1 && npc.vx > 0.0 && npc.vx < 2.0 {
            npc.vx = 2.0;
        }
        if npc.facing == 1 && npc.vx < 0.0 && npc.vx > -2.0 {
            npc.vx = -2.0;
        }
    }
    if hover_in_bounce_list(npc.kind) && npc.collide_y {
        npc.net_update = true;
        npc.vy = npc.old_vy * -params.bounce;
        if npc.vy > 0.0 && npc.vy < 1.5 {
            npc.vy = 2.0;
        }
        if npc.vy < 0.0 && npc.vy > -1.5 {
            npc.vy = -2.0;
        }
    }
}

/// W4-d22: `AI_005`'s dust gate + wet lift (`NPC.cs:51292-51355`) — the
/// first half of the post-bounce tail. Split from the flee/netUpdate half
/// ([`hover_flee`]) so the wrapper can interleave the Hornet's stinger
/// ladder (`:51356-51412`, between the wet lift and the flee) in the C#
/// order. `dust`/`dust_ctx`/`rng` ride the `UpdateNPCs` stream.
pub fn hover_dust_wet(
    npc: &mut Npc,
    world: &World,
    params: HoverParams,
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    let (w, h) = (npc_size_w(npc), npc_size_h(npc));
    // `:51292-51296` — the BloodSquid (619) per-tick type-5 trail:
    // `Dust.NewDust(position, width, height, 5, velocity.X*0.2f,
    // velocity.Y*0.2f, 100)` then `velocity *= 0.5f`. It sits at the C# bounce
    // block's tail (after the approach; before the wet lift), so it runs here
    // ahead of the general dust gate.
    if npc.kind == NpcKind::BloodSquid {
        let idx = dust.new_dust(
            rng,
            dust_ctx,
            world,
            glam::Vec2::new(npc.x, npc.y),
            w as i32,
            h as i32,
            5,
            npc.vx * 0.2,
            npc.vy * 0.2,
            100,
            tr_core::particles::Color::default(),
            1.0,
        );
        if idx != tr_core::particles::DUST_SENTINEL {
            dust.slot_mut(idx).velocity *= 0.5;
        }
    }
    // `:51292-51315` — the per-tick dust gate. The bounce-list kinds
    // (6/23) roll `Next(20)`, the else arm (the servant) `Next(40)`; on 0
    // a dust spawns at (x, y + h*0.25) over width × (int)(h*0.5) at the
    // NPC's velocity (speedY literal 2), then velocity.X *= 0.5 /
    // velocity.Y *= 0.1. The alpha is 75 on the bounce arm (`:51304`, the
    // 9-arg overload) and 0 on the else arm (`:51312`, the 7-arg overload
    // default). The colour is `default(Color)` (`this.color`
    // is never written on these kinds); the scale is `this.scale` on the
    // bounce-list arm, the stock 1.0 on the else arm. The netOffset round
    // trip (`:51291`/`:51308`) is zero in single-player — dropped.
    if let Some(row) = params.dust {
        if rng.next_max(row.gate) == 0 {
            let scale = if row.use_npc_scale { npc.scale } else { 1.0 };
            let idx = dust.new_dust(
                rng,
                dust_ctx,
                world,
                glam::Vec2::new(npc.x, npc.y + h * 0.25),
                w as i32,
                (h * 0.5) as i32,
                row.dust_type,
                npc.vx,
                2.0,
                row.alpha,
                tr_core::particles::Color::default(),
                scale,
            );
            if idx != tr_core::particles::DUST_SENTINEL {
                let d = dust.slot_mut(idx);
                d.velocity.x *= 0.5;
                d.velocity.y *= 0.1;
            }
        }
    }
    // `:51316-51355` — the wet lift. The Eater of Souls row: the sinking
    // ×0.95 damp, −0.3 lift, −2 cap. The Hornet row: ×0.95, −0.5 lift, −4
    // cap (the TargetClosest re-pick rides the wrapper — the solo fold:
    // one player, `targetData` captured at `:50890` before the re-pick).
    match params.wet {
        HoverWet::None => {}
        HoverWet::EaterOfSouls => {
            if npc.wet {
                if npc.vy > 0.0 {
                    npc.vy *= 0.95;
                }
                npc.vy -= 0.3;
                if npc.vy < -2.0 {
                    npc.vy = -2.0;
                }
            }
        }
        HoverWet::Hornet => {
            if npc.wet {
                if npc.vy > 0.0 {
                    npc.vy *= 0.95;
                }
                npc.vy -= 0.5;
                if npc.vy < -4.0 {
                    npc.vy = -4.0;
                }
            }
        }
    }
}

/// W4-d22: `AI_005`'s flee + netUpdate tail (`NPC.cs:51512-51520`) — the
/// second half of the post-bounce tail, after the dust/wet half
/// ([`hover_dust_wet`]) and (for the Hornet) the stinger ladder.
pub fn hover_flee(npc: &mut Npc, world: &World, target: HoverTarget, params: HoverParams) {
    // `:51512-51516` — the day flee: `(IsItDay() && !exempt) | flag` →
    // `velocity.Y -= num2 * 2` + `EncourageDespawn(10)`. The `| flag` term
    // is unreachable-false (`flag = player.dead` only runs when
    // `targetData.Type == Player`, and a dead player reports `Type None`),
    // so only the day term remains. The exemption list holds
    // 6/23/42/94/173/176/205/210/211/231-235/252/619 (every ported kind but
    // the servant — the servant climbs away at dawn, `num2 * 2 = 0.06`).
    let accel = if npc.kind.cs_id() == 252 {
        // The Parrot's `num2` is the per-tick `Collision.CanHit` pair
        // (`NPC.cs:50925-50936`), not the chase constant.
        parrot_pair(npc, world, npc_size_w(npc), npc_size_h(npc), target.valid).1
    } else if params.surface_damped {
        params.accel * (2.0 - npc.scale)
    } else {
        params.accel
    };
    // a04-s003-1: the same `NPC.cs:50901-50913` type 6/173 world overlay the
    // fly core applies to `num2` (the C# computes the pair once, so the
    // flee's `num2 * 2` reads the overlaid value).
    let accel = eos_world_pair(npc.kind.cs_id() as i32, world, params.max_speed, accel).1;
    // `Main.IsItDay()` is `!remixWorld && dayTime` (`Main.cs:64539-64546`),
    // so a Remix world is never "day" for the flee even at `day_time`
    // (F119 c1048).
    let is_day = world.day_time && !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    if is_day && !params.dawn_exempt {
        npc.vy -= accel * 2.0;
        npc.encourage_despawn(10);
    }
    // `:51517-51520` — the velocity sign-flip netUpdate tail (vs the
    // previous tick's oldVelocity, gated on !justHit).
    if ((npc.vx > 0.0 && npc.old_vx < 0.0)
        || (npc.vx < 0.0 && npc.old_vx > 0.0)
        || (npc.vy > 0.0 && npc.old_vy < 0.0)
        || (npc.vy < 0.0 && npc.old_vy > 0.0))
        && !npc.just_hit
    {
        npc.net_update = true;
    }
}

// W4-f4 — `AI_005_EaterOfSouls`'s dust gate (`NPC.cs:51258-51315`, sites
// 51304/51312) lives INLINE in [`hover_dust_wet`]: `params.dust` carries
// the arm split (`HoverDust { gate, dust_type, use_npc_scale, alpha }` —
// the bounce arm 18/Next(20)/`this.scale`/alpha 75 (`:51304`), the servant
// else arm 5/Next(40)/stock/alpha 0 (`:51312`), and `None` for the
// `:51297` exclusion list). The old
// `hover_dust_gate` helper was a dead duplicate (only the tests called
// it); the I2-2 re-review removed it and retargeted the witnesses at the
// live path. The colour census: no hover kind writes `NPC.color`
// (`this.color` reads `default(Color)`, `:6503`), so the live path passes
// `Color::default()`. The gate rides the caller's `UpdateNPCs` stream;
// `new_dust`'s internals roll inside (types 18/5 hit no per-type tweak,
// `Dust.cs:214-252`).

// S1-D-3: the aiStyle-8 caster family (`CasterParams`/`CasterPhase`/
// `caster_cycle`/`find_teleport_spot`) moved to `npc_ai_bat.rs` —
// `ai_style_8_step` + `attempt_find_teleport_spot`, the faithful
// `NPC.cs:20817-21376` / `:18937-19007` port (the deferred teleport, the
// dungeon-wall gate, the telefrag velocity union, the firing-distance
// rect and the shared `TargetClosest` all landed there).

// S1-D-3 reconcile: the aiStyle-16 swimmer framework (`SwimParams`/
// `swim_step`) is RETIRED — the faithful whole-arm port lives in
// `npc_ai_style16.rs` (`ai_016_step`/`ai_016_arm`, `NPC.cs:23636-24165`),
// wired through `npc.rs::update_swimmer`. The stand-in lacked the head
// `TargetClosest` (`:23638-23641`), the integer feet-slope division
// (`:23853-23880`), the collide-latch bounces (`:23881-23905`), the
// Arapaima/Orca/Dolphin/Pufferfish arms and the beach-avoid `ai[0]` writes
// (`:24076-24100`), and integrated inside the AI (the C# integrates in
// `UpdateCollision` AFTER the arm).

fn npc_size_w(npc: &Npc) -> f32 {
    npc.size().0
}

fn npc_size_h(npc: &Npc) -> f32 {
    npc.size().1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::tile::FLAG_ACTIVE;
    use tr_core::Tile;

    fn ground() -> World {
        let mut w = World::new("t".into(), 200, 200);
        for x in 0..200 {
            for y in 120..200 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        // The 2-tall obstacle at x=75: the walker must jump it en route.
        for y in 118..120 {
            let i = w.index(75, y);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w
    }

    #[test]
    fn the_walker_chases_jumps_and_lands() {
        let w = ground();
        let mut npc = Npc::new(NpcKind::Zombie, 90.0 * 16.0, 118.0 * 16.0 - 40.0, 1, 0.0);
        npc.on_ground = true;
        let target = (60.0 * 16.0, 119.0 * 16.0); // to the left, on the ground
        let mut jumped = false;
        for _ in 0..600 {
            walker_step(&mut npc, &w, target.0, target.1, WalkerParams::ZOMBIE, 0.4, 10.0);
            if npc.vy < -1.0 {
                jumped = true;
            }
        }
        assert!(npc.x < 90.0 * 16.0, "the walker approached the target");
        assert!(jumped, "the walker jumped the obstacles");
        assert!(npc.on_ground, "the walker landed");
    }

    #[test]
    fn r22_g4_the_walker_deadband_zeroes_the_tiny_tail() {
        // R22 G4 (`NPC.cs:91712-91715`): the generic UpdateNPC tail
        // zeroes velocity.X inside the ±0.005 DOUBLE deadband. a04-s001-1
        // dropped `walker_step`'s invented `vx *= 0.9` decay arm, so this
        // witness drives `walker_integrate` directly. WRITTEN NOT RUN
        // (code-only).
        let w = ground();
        let mut npc = Npc::new(NpcKind::Zombie, 90.0 * 16.0, 118.0 * 16.0 - 40.0, 1, 0.0);
        npc.on_ground = true;
        npc.vx = 0.005; // the f32 literal widens just BELOW 0.005 in f64
        walker_integrate(&mut npc, &w, WalkerParams::ZOMBIE, 0.4, 10.0);
        assert_eq!(npc.vx, 0.0, "the sub-deadband tail dies");
        // The negative side mirrors (the compare is `> -0.005`).
        npc.vx = -0.005;
        walker_integrate(&mut npc, &w, WalkerParams::ZOMBIE, 0.4, 10.0);
        assert_eq!(npc.vx, 0.0, "the negative tail dies too");
        // Above the band the velocity survives unbroken (no decay arm).
        npc.vx = 0.02;
        walker_integrate(&mut npc, &w, WalkerParams::ZOMBIE, 0.4, 10.0);
        assert!(npc.vx > 0.005, "outside the band the velocity continues");
    }

    #[test]
    fn s1_d_3_the_ladder_walker_accelerates_at_the_csharp_rate() {
        // S1-D-3 (speed table): the zombie (type 3) rides the num108
        // default arm (`NPC.cs:59001-59081`) — the 0.07 accel, not the
        // old direct `vx = facing * speed` write. Flat ground, no
        // obstacles: the velocity curve is the C#'s own.
        let w = ground();
        let mut npc = Npc::new(NpcKind::Zombie, 90.0 * 16.0, 118.0 * 16.0 - 40.0, 1, 0.0);
        npc.on_ground = true;
        let target = (60.0 * 16.0, 119.0 * 16.0);
        walker_step_ladder(
            &mut npc,
            &w,
            target.0,
            target.1,
            WalkerParams::ZOMBIE,
            0.4,
            10.0,
            false,
        );
        // Tick 1: vx 0 → -0.07 (the target is left), NOT -1.0.
        assert!((npc.vx - (-0.07)).abs() < 1e-6, "vx {}", npc.vx);
        for _ in 0..14 {
            walker_step_ladder(
                &mut npc,
                &w,
                target.0,
                target.1,
                WalkerParams::ZOMBIE,
                0.4,
                10.0,
                false,
            );
        }
        // Tick 15: the cap 1 (`:59003`) — 15 × 0.07 = 1.05 clamps at 1.
        assert!((npc.vx - (-1.0)).abs() < 1e-5, "vx {}", npc.vx);
        assert!(npc.x < 90.0 * 16.0, "the ladder walker still chases");
    }

    #[test]
    fn s1_d_3_the_ladder_walker_keeps_the_direct_write_for_declined_kinds() {
        // A non-aiStyle-3 kind (the DemonEye, style 2) keeps the old
        // direct write byte-for-byte — the ladder only claims style 3.
        let mut w = ground();
        let mut npc = Npc::new(NpcKind::DemonEye, 90.0 * 16.0, 118.0 * 16.0 - 40.0, 1, 0.0);
        npc.on_ground = true;
        let params = WalkerParams {
            speed: 2.0,
            jump: -6.0,
            aggro_x: 80.0 * 16.0,
            aggro_y: 40.0 * 16.0,
        };
        walker_step_ladder(&mut npc, &w, 60.0 * 16.0, 119.0 * 16.0, params, 0.4, 10.0, false);
        assert_eq!(npc.vx, -2.0, "the declined kind keeps the direct write");
        // By day above the surface the C# chase gate fails (`NPC.cs:58014`
        // via `:60995-61024`) and the wander arm runs (`NPC.cs:58053-58079`):
        // a moving walker keeps its velocity (the invented `vx *= 0.9`
        // decay is gone — a04-s001-2) and the day-above-surface arm arms
        // `EncourageDespawn(10)` (`:58055-58057`). The old 80×40-tile box
        // no longer gates the chase (F119 c1045/c1046).
        w.world_surface = 130.0; // the NPC at y 1848 is above it
        walker_step_ladder(&mut npc, &w, 5000.0, 119.0 * 16.0, params, 0.4, 10.0, false);
        assert_eq!(npc.vx, -2.0, "the wander arm does not decay a moving walker");
        assert_eq!(npc.despawn_timer, 10, "`:58057` EncourageDespawn(10) at day");
    }

    #[test]
    fn the_flyer_homes_and_bounces() {
        let w = ground();
        let mut npc = Npc::new(NpcKind::DemonEye, 90.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        let target = (60.0 * 16.0, 100.0 * 16.0);
        for _ in 0..200 {
            flyer_step(&mut npc, &w, target.0, target.1, FlyerParams::FLOATING_EYE);
        }
        let dist = ((npc.x - target.0) / 16.0).abs();
        assert!(dist < 20.0, "the flyer homed (dist {dist} tiles)");
    }

    // ---- S1-D-3p (walker migration) — the A/B equivalence proof ----
    //
    // Code-only mode: tests-as-code, NOT run in this task (no compiler
    // invoked). The old path is `walker_step`/`walker_step_ladder` with
    // the invented 80×40-tile aggro box; the new path is
    // `walker_step_fighter` with `TargetClosest` at the C# position
    // (`NPC.cs:58047`). Twin seeds drive both paths tick-for-tick and
    // BIT-compare facing/sprite_dir/target + the velocity/position trace;
    // a `UnifiedRandom` pair (PartialEq over the full ring state) proves
    // the stream position is untouched — neither path draws (`:58014-58052`'s
    // core is RNG-free; the sound rolls `:58018-58045` are the
    // unported audio layer).

    /// The night ground: the chase gate (`NPC.cs:58014`,
    /// `:60995-61024`) passes for every fighter at night, so the A/B's
    /// equivalence domain is the whole arena.
    fn night_ground() -> World {
        let mut w = ground();
        w.day_time = false;
        w
    }

    /// A parked session player at (x, y) — the stock S1-D-3p inputs
    /// (aggro 0 / no-aggro false / tank pet none) make the helper's pick
    /// the plain nearest-slot form, slot 0.
    fn parked_player(w: &World, x: f32, y: f32) -> crate::player::Player {
        let mut p = crate::player::Player::spawn(w);
        p.x = x;
        p.y = y;
        p
    }

    /// The bit-compare of one step's outputs (the f32 fields compare by
    /// their bit patterns — the C#-float-op replay convention).
    /// `direction_y` is deliberately NOT compared old == new: the legacy
    /// `walker_step` computes the centre compare (`:78712-78716`) and the
    /// retired ladder wrote neither, while the fighter path carries the C#
    /// aiStyle-3 bottom-edge compare (`NPC.cs:78717-78724`, directionY = -1
    /// on this fixture); the new path's value is asserted in
    /// [`ab_fighter_kind`].
    fn assert_step_eq(old: &Npc, new: &Npc, tick: usize) {
        assert_eq!(old.facing, new.facing, "tick {tick}: facing");
        assert_eq!(old.sprite_dir, new.sprite_dir, "tick {tick}: sprite_dir");
        assert_eq!(old.vx.to_bits(), new.vx.to_bits(), "tick {tick}: vx");
        assert_eq!(old.vy.to_bits(), new.vy.to_bits(), "tick {tick}: vy");
        assert_eq!(old.x.to_bits(), new.x.to_bits(), "tick {tick}: x");
        assert_eq!(old.y.to_bits(), new.y.to_bits(), "tick {tick}: y");
        assert_eq!(old.on_ground, new.on_ground, "tick {tick}: on_ground");
        assert_eq!(old.ai, new.ai, "tick {tick}: ai");
        assert_eq!(
            old.damage_override, new.damage_override,
            "tick {tick}: damage_override"
        );
    }

    /// The twin-seed A/B over one kind: the old ladder step (the ad-hoc
    /// dx-sign facing; its chase gate is the same C# `:58014` gate after
    /// F119 c1045) vs the new fighter step, 240 ticks on the flat night
    /// ground, the player parked 30 tiles left.
    /// Every kind's width is even, so the helper's int-centre facing
    /// (`NPC.cs:78707-78716`) equals the old float-centre dx sign on the
    /// integer-aligned fixture; the ladder/direct velocity write reads
    /// the same inputs on both paths.
    fn ab_fighter_kind(kind: NpcKind, speed: f32, ladder: bool) {
        let w = night_ground();
        let player = parked_player(&w, 60.0 * 16.0, 118.0 * 16.0 - 42.0);
        let (pcx, pcy) = player.center();
        let params = WalkerParams {
            speed,
            jump: -6.0,
            aggro_x: 80.0 * 16.0,
            aggro_y: 40.0 * 16.0,
        };
        let mut old = Npc::new(kind, 90.0 * 16.0, 118.0 * 16.0 - kind.size().1, 1, 0.0);
        old.on_ground = true;
        let mut new = old.clone();
        // The twin RNG streams — both paths are RNG-free, so the pair
        // must stay equal (the stream-position witness).
        let mut rng_old = UnifiedRandom::new(12345);
        let mut rng_new = UnifiedRandom::new(12345);
        for tick in 0..240 {
            // `NPC.cs:78717-78724` / `:58048-58051` write directionY BEFORE
            // the integration, from the pre-move bottom; capture it first.
            let pre_bottom = new.y + npc_size_h(&new);
            if ladder {
                walker_step_ladder(
                    &mut old, &w, pcx, pcy, params, 0.4, 8.0, player.dead,
                );
            } else {
                walker_step(&mut old, &w, pcx, pcy, params, 0.4, 8.0);
            }
            walker_step_fighter(&mut new, &w, &player, params, 0.4, 8.0);
            assert_step_eq(&old, &new, tick);
            // `NPC.cs:78717-78724` — the aiStyle-3 bottom-edge compare
            // (`TargetClosest` -> `SetTargetTrackingValues`): the tracked
            // rect's bottom (1846 + 42 = 1888) <= the NPC's bottom -> -1,
            // else +1; then `:58048-58051` flips a +1 back to -1 while the
            // player's centre (1867) is still <= the NPC's bottom. On the
            // row-120 fixture floor (bottom 1920) directionY is -1; while
            // the probe jump over the 2-tall x=75 obstacle lifts the bottom
            // above 1867 the C# writes +1 (the old "always -1" pin only
            // held for a never-jumping fixture).
            let target_bottom = player.y + player.height;
            let target_center_y = player.center().1;
            let expected_dy = if target_bottom <= pre_bottom {
                -1
            } else if target_center_y <= pre_bottom {
                -1
            } else {
                1
            };
            assert_eq!(
                new.direction_y, expected_dy,
                "tick {tick}: direction_y (NPC.cs:78717-78724 / :58048-58051)"
            );
            // The new path's selection outputs: the session player is
            // slot 0 and the rect tracks it every tick. (The facing is NOT
            // pinned to a constant sign — a fast carrier reaches and
            // oscillates around the player within 240 ticks; the
            // equivalence claim is `assert_step_eq`'s old == new facing,
            // which holds because the player is parked at integer coords
            // so the helper's int-centre comparison and the old float dx
            // sign read the same boundary.)
            assert_eq!(new.target, 0, "tick {tick}: the slot-0 pick");
            assert_eq!(
                new.target_rect,
                (player.x as i32, player.y as i32, 20, 42),
                "tick {tick}: the rect tracks the player"
            );
        }
        assert_eq!(rng_old, rng_new, "the RNG stream position is untouched");
        assert!(new.x != 90.0 * 16.0, "the walker moved from its spawn");
    }

    #[test]
    fn s1_d_3p_ab_skeleton_matches_the_old_ladder_step_bit_for_bit() {
        // update_skeleton's kind family — the skeleton's num84 row
        // (`NPC.cs:58284-58286`, cap 1.5).
        ab_fighter_kind(NpcKind::Skeleton, 1.5, true);
    }

    #[test]
    fn s1_d_3p_ab_scutlix_matches_the_old_ladder_step_bit_for_bit() {
        // update_scutlix — the 391 carrier row (`NPC.cs:58881-58885`).
        ab_fighter_kind(NpcKind::Scutlix, 5.0, true);
    }

    #[test]
    fn s1_d_3p_ab_solar_carriers_match_the_old_ladder_step_bit_for_bit() {
        // update_solar_drakomire (415, `:58892-58897`),
        // update_solar_selenian (419, `:58898-58903`), the SolarSpearman
        // dispatch arm (518, `:58904-58909`) and the VortexSoldier arm
        // (429, the num84 row 58284 / cap 4f `:58359-58361`).
        ab_fighter_kind(NpcKind::SolarDrakomire, 4.0, true);
        ab_fighter_kind(NpcKind::SolarSelenian, 6.0, true);
        ab_fighter_kind(NpcKind::SolarSpearman, 5.0, true);
        ab_fighter_kind(NpcKind::VortexSoldier, 4.0, true);
    }

    #[test]
    fn s1_d_3p_ab_vortex_rifleman_matches_the_old_ladder_step_bit_for_bit() {
        // update_vortex_rifleman — the 425 num84 row (`NPC.cs:58355-58358`).
        ab_fighter_kind(NpcKind::VortexRifleman, 6.0, true);
    }

    #[test]
    fn s1_d_3p_ab_shooter_walkers_match_the_old_direct_step_bit_for_bit() {
        // update_stardust_spider_big (409), update_stardust_soldier
        // (411) — the ladder declines the shooter ids (`:59001`'s
        // exclusion), so the old path is the plain `walker_step` direct
        // write and the new path's fallback is the same write. The
        // Predictor (424) no longer rides the direct write: its
        // `:60407-60483` row (cap 1 / accel 0.07 / damp 0.8) is pinned in
        // `s1_d_3p_the_predictor_walker_uses_the_60407_accel_brake_row`.
        ab_fighter_kind(NpcKind::StardustSpiderBig, 2.0, false);
        ab_fighter_kind(NpcKind::StardustSoldier, 2.0, false);
    }

    #[test]
    fn s1_d_3p_the_predictor_walker_uses_the_60407_accel_brake_row() {
        // `NPC.cs:60409-60411`/`:60460-60482` — 424 has no override, so the
        // walker row uses the defaults `num181 = 1`, `num182 = 0.07`,
        // `num183 = 0.8` (audit 4 c8439-c8443).
        let w = night_ground();
        let params = WalkerParams {
            speed: 1.0,
            jump: -6.0,
            aggro_x: 0.0,
            aggro_y: 0.0,
        };
        let run = |vx0: f32, player_x: f32, vy0: f32| -> f32 {
            let player = parked_player(&w, player_x, 118.0 * 16.0 - 42.0);
            let mut n = Npc::new(
                NpcKind::Predictor,
                90.0 * 16.0,
                118.0 * 16.0 - NpcKind::Predictor.size().1,
                1,
                0.0,
            );
            n.on_ground = vy0 == 0.0;
            n.vx = vx0;
            n.vy = vy0;
            walker_step_fighter(&mut n, &w, &player, params, 0.4, 8.0);
            n.vx
        };
        let right = 150.0 * 16.0;
        let left = 30.0 * 16.0;
        assert!((run(0.0, right, 0.0) - 0.07).abs() < 1e-6, "0 -> +0.07 (`:60469`)");
        assert!((run(0.5, right, 0.0) - 0.57).abs() < 1e-5, "0.5 -> +0.57");
        assert_eq!(run(0.96, right, 0.0), 1.0, "clamped at cap 1 (`:60470-60473`)");
        assert!((run(1.5, right, 0.0) - 1.2).abs() < 1e-5, "over-cap grounded *= 0.8 (`:60464`)");
        assert_eq!(run(2.5, right, 1.0), 2.5, "airborne over-cap does not brake");
        assert!((run(0.0, left, 0.0) + 0.07).abs() < 1e-6, "0 -> -0.07 (`:60477`)");
        assert_eq!(run(-0.96, left, 0.0), -1.0, "clamped at -cap (`:60478-60481`)");
        assert!((run(-1.5, left, 0.0) + 1.2).abs() < 1e-5, "over-cap grounded *= 0.8");
    }

    #[test]
    fn s1_d_3p_the_day_gate_matches_the_csharp_discouragement() {
        // `NPC.cs:60995-61024`: by day above the surface the chain holds
        // and the switch decides; at night / underground it fails and
        // every fighter chases. The fixture's `world_surface` is pinned
        // ABOVE the NPC's y so "above the surface" is literal (the C#
        // compares `position.Y > worldSurface * 16`).
        let mut w = ground(); // day
        w.world_surface = 130.0; // 2080 px — the NPC at y 1880 is above it
        let mut sk = Npc::new(NpcKind::Skeleton, 1600.0, 1880.0, 1, 0.0);
        assert!(
            !fighters_not_discouraged(&sk, &w),
            "the skeleton is day-discouraged above the surface (:60997)"
        );
        // The pillar switch cases stay encouraged even by day
        // (`:60999-61024`; the switch cases at `:61007-61021`).
        for kind in [
            NpcKind::StardustSpiderBig, // 409
            NpcKind::SolarDrakomire,    // 415
            NpcKind::SolarSelenian,     // 419
            NpcKind::VortexRifleman,    // 425
            NpcKind::VortexSoldier,     // 429
        ] {
            let n = Npc::new(kind, 1600.0, 1880.0, 1, 0.0);
            assert!(
                fighters_not_discouraged(&n, &w),
                "{kind:?}'s switch case keeps it encouraged"
            );
        }
        // The StardustSoldier (411) is NOT a switch case: the chain term
        // `(npcID != 411 || (npcInstance != null && !(ai[1] >= 180f) &&
        // !(ai[1] < 90f)))` (`NPC.cs:60997`) breaks the chain for a fresh
        // `ai[1] = 0` or `ai[1] >= 180` (fallthrough to `return true`),
        // while `ai[1]` in [90,180) holds the chain and the switch default
        // returns CritterThatCanTurnOnPlayers[411] == false.
        for ai1 in [0.0f32, 180.0] {
            let mut n = Npc::new(NpcKind::StardustSoldier, 1600.0, 1880.0, 1, 0.0);
            n.ai[1] = ai1;
            assert!(
                fighters_not_discouraged(&n, &w),
                "411 with ai[1]={ai1} breaks the :60997 chain"
            );
        }
        let mut mid411 = Npc::new(NpcKind::StardustSoldier, 1600.0, 1880.0, 1, 0.0);
        mid411.ai[1] = 100.0;
        assert!(
            !fighters_not_discouraged(&mid411, &w),
            "411 inside its [90,180) ai[1] window falls to the default arm (false)"
        );
        // The Predictor (424) BREAKS the chain (`npcID != 424`,
        // `:60997`) — the lunar mobs are never discouraged, even by day.
        let pr = Npc::new(NpcKind::Predictor, 1600.0, 1880.0, 1, 0.0);
        assert!(fighters_not_discouraged(&pr, &w), "424 breaks the chain");
        // Night: the chain's IsItDay term fails → everyone chases.
        w.day_time = false;
        assert!(fighters_not_discouraged(&sk, &w));
        assert!(fighters_not_discouraged(&pr, &w));
        // Underground by day: the surface term fails → everyone chases.
        w.day_time = true;
        sk.y = 140.0 * 16.0; // 2240 > worldSurface 2080
        assert!(fighters_not_discouraged(&sk, &w));
        // The eclipse suppresses the discouragement (`!Main.eclipse`).
        sk.y = 1880.0;
        w.eclipse = true;
        assert!(fighters_not_discouraged(&sk, &w));
        // `Main.IsItDay()` (`Main.cs:64539-64546`) is false in a Remix
        // world, so the Remix seed breaks the chain even at day.
        w.eclipse = false;
        w.seeds.insert(tr_core::seeds::SeedFlags::REMIX);
        assert!(
            fighters_not_discouraged(&sk, &w),
            "remixWorld is never day (:64541-64544)"
        );
    }

    /// W4-g4 lane 15 — the graveyard term of the chain (`NPC.cs:60997`'s
    /// `!Main.player[target].ZoneGraveyard`): a day-discouraged skeleton
    /// above the surface chases again when the target's zone pre-stamp
    /// is set (the sim feeds `scene_metrics.zone_graveyard`).
    #[test]
    fn w4_g4_the_graveyard_stamp_cancels_the_day_discouragement() {
        let mut w = ground(); // day
        w.world_surface = 130.0;
        let mut sk = Npc::new(NpcKind::Skeleton, 1600.0, 1880.0, 1, 0.0);
        assert!(!fighters_not_discouraged(&sk, &w), "the day gate holds");
        sk.target_zone_graveyard = true;
        assert!(
            fighters_not_discouraged(&sk, &w),
            "the graveyard zone breaks the chain (:60997)"
        );
    }

    /// W4-g4 lane 15 — the confused walk-direction reversal in the
    /// GENERIC walker arms (`NPC.cs:78728-78731`, the
    /// SetTargetTrackingValues tail): the ad-hoc dx-sign facing flips
    /// under Confused (31) BEFORE the sprite lockstep and the velocity
    /// write, so the walker accelerates AWAY from the player. Both
    /// archetypes carry it — `walker_step` (the direct write) and
    /// `walker_step_ladder` (the aiStyle-3 ladder reads the flipped
    /// `direction`). The buff-31 latch convention (P3).
    #[test]
    fn w4_g4_the_confused_generic_walkers_reverse_the_walk() {
        let w = night_ground();
        // The player parked LEFT of the walker: the calm facing is -1.
        let player = parked_player(&w, 60.0 * 16.0, 118.0 * 16.0 - 42.0);
        let (pcx, pcy) = player.center();
        let params = WalkerParams {
            speed: 1.0,
            jump: -6.0,
            aggro_x: 80.0 * 16.0,
            aggro_y: 40.0 * 16.0,
        };
        // walker_step (the direct write — the archer/shooter stand-ins).
        let mut calm = Npc::new(NpcKind::GoblinArcher, 90.0 * 16.0, 118.0 * 16.0 - 38.0, 1, 0.0);
        calm.on_ground = true;
        let mut conf = calm.clone();
        conf.buffs.add_buff(31, 600);
        walker_step(&mut calm, &w, pcx, pcy, params, 0.4, 8.0);
        walker_step(&mut conf, &w, pcx, pcy, params, 0.4, 8.0);
        assert_eq!(calm.facing, -1, "the calm walker faces the player");
        assert_eq!(conf.facing, 1, "the confused flip (:78730)");
        assert_eq!(conf.sprite_dir, 1, "the lockstep rides the flip");
        assert_eq!(conf.vx.to_bits(), 1.0f32.to_bits(), "the walk reverses");
        assert_eq!(calm.vx.to_bits(), (-1.0f32).to_bits());
        // walker_step_ladder (the aiStyle-3 ladder — the VortexSoldier
        // stand-in): the ladder's accel reads the flipped direction.
        // W4-g4 P9: the kind is the Soldier 429 (null immunity row,
        // `NPCID.cs:2881`), NOT the Headcrab 428 — the headcrab is
        // Confused-immune (`NPCID.cs:2874-2880`), so its buff-31 add is
        // rejected and the flip never fires for it in the C#.
        let mut calm3 = Npc::new(NpcKind::VortexSoldier, 90.0 * 16.0, 118.0 * 16.0 - 56.0, 1, 0.0);
        calm3.on_ground = true;
        let mut conf3 = calm3.clone();
        conf3.buffs.add_buff(31, 600);
        walker_step_ladder(&mut calm3, &w, pcx, pcy, params, 0.4, 8.0, false);
        walker_step_ladder(&mut conf3, &w, pcx, pcy, params, 0.4, 8.0, false);
        assert_eq!(calm3.facing, -1);
        assert_eq!(conf3.facing, 1, "the ladder arm flips too");
        assert!(calm3.vx < 0.0, "the calm ladder accelerates left");
        assert!(conf3.vx > 0.0, "the confused ladder accelerates right");
        // The fighter core keeps ONE flip (its TargetClosest already
        // carries :78728 — the generic arms must not double it): the
        // confused skeleton chases away, not back toward the player.
        let mut sk = Npc::new(NpcKind::Skeleton, 90.0 * 16.0, 118.0 * 16.0 - 40.0, 1, 0.0);
        sk.on_ground = true;
        sk.buffs.add_buff(31, 600);
        walker_step_fighter(&mut sk, &w, &player, params, 0.4, 8.0);
        assert_eq!(sk.facing, 1, "one flip only — the core's selection owns it");
        assert!(sk.vx > 0.0, "the confused fighter walks away");
    }

    #[test]
    fn s1_d_3p_the_discouraged_arm_wanders_instead_of_chasing() {
        // By day above the surface the skeleton does not chase: the C#
        // `else` arm (`NPC.cs:58053-58080`) arms `EncourageDespawn(10)`,
        // then runs the stationary `ai[0]` two-tick facing flip and the
        // `direction == 0 → 1` fixup (a04-s001-2). The speed ladder is NOT
        // inside that arm: it runs every tick after the chase/wander gate
        // (`:58081` chain; skeleton 21 -> the num84 arm `:58284-58418`,
        // cap 1.5 `:58286`), so on the flip tick direction -1 with vx 0
        // gives `velocity.X -= 0.07f` (`:58398-58413`, the write at
        // `:58408`). A ladder-declined kind (StardustSoldier 411,
        // excluded at `:59001`) keeps its velocity unchanged.
        let mut w = ground(); // day
        w.world_surface = 130.0; // the NPC at y ~1880 is above the surface
        let player = parked_player(&w, 60.0 * 16.0, 118.0 * 16.0 - 42.0);
        let mut n = Npc::new(NpcKind::Skeleton, 90.0 * 16.0, 118.0 * 16.0 - 40.0, 1, 0.0);
        n.on_ground = true;
        n.vx = 0.0;
        n.vy = 0.0;
        n.ai[0] = 1.0; // one tick from the `>= 2` flip
        let params = WalkerParams {
            speed: 1.5,
            jump: -6.0,
            aggro_x: 0.0,
            aggro_y: 0.0,
        };
        walker_step_fighter(&mut n, &w, &player, params, 0.4, 8.0);
        assert_eq!(n.despawn_timer, 10, "`:58057` EncourageDespawn(10)");
        assert_eq!(n.facing, -1, "the two-tick flip reverses the facing");
        assert_eq!(n.sprite_dir, -1, "the sprite rides the flip");
        assert_eq!(n.ai[0], 0.0, "the counter wraps");
        assert_eq!(n.target, 255, "no selection ran — the ClearTarget default");
        assert!(
            (n.vx - (-0.07)).abs() < 1e-6,
            "the speed ladder runs after the wander arm (:58398-58413): vx {}",
            n.vx
        );
        // Ladder-declined kind: 411 is excluded from every arm (`:59001`)
        // and 411 with ai[1] in [90,180) is day-discouraged (`:60997`
        // chain holds, the switch default returns false), so the wander
        // arm runs and the ladder leaves vx untouched at 0.
        let mut d = Npc::new(NpcKind::StardustSoldier, 90.0 * 16.0, 118.0 * 16.0 - 56.0, 1, 0.0);
        d.on_ground = true;
        d.vx = 0.0;
        d.vy = 0.0;
        d.ai[1] = 100.0;
        walker_step_fighter(&mut d, &w, &player, params, 0.4, 8.0);
        assert_eq!(d.despawn_timer, 10, "`:58057` the declined kind still wanders");
        assert_eq!(d.ai[0], 1.0, "the stationary counter advances");
        assert_eq!(d.vx, 0.0, "411 is ladder-declined (:59001): vx unchanged");
    }

    #[test]
    fn s1_d_3p_the_chase_has_no_distance_box() {
        // The C# chases gated by the despawn-discouragement arm, not a
        // range window: a player 105 tiles away (outside the old 80×40
        // box, still in the world) is still faced and tracked at night.
        let w = night_ground();
        let player = parked_player(&w, 195.0 * 16.0, 118.0 * 16.0 - 42.0);
        let mut n = Npc::new(NpcKind::Skeleton, 90.0 * 16.0, 118.0 * 16.0 - 40.0, -1, 0.0);
        n.on_ground = true;
        let params = WalkerParams {
            speed: 1.5,
            jump: -6.0,
            aggro_x: 0.0,
            aggro_y: 0.0,
        };
        walker_step_fighter(&mut n, &w, &player, params, 0.4, 8.0);
        assert_eq!(n.target, 0, "the far player is still the pick");
        assert_eq!(n.facing, 1, "the NPC turns to face it");
        assert_eq!(n.sprite_dir, 1);
        assert!(n.vx > 0.0, "the ladder accelerates toward it");
    }

    #[test]
    fn s1_d_3p_the_dead_target_is_tracked_not_faced() {
        // `NPC.cs:78690-78693` — a dead picked player suppresses the
        // facing write; the port's velocity fallback keeps the old
        // facing's walk (the documented zombie convention).
        let w = night_ground();
        let mut player = parked_player(&w, 60.0 * 16.0, 118.0 * 16.0 - 42.0);
        player.dead = true;
        let mut n = Npc::new(NpcKind::StardustSoldier, 90.0 * 16.0, 118.0 * 16.0 - 56.0, 1, 0.0);
        n.on_ground = true;
        let params = WalkerParams {
            speed: 2.0,
            jump: -6.0,
            aggro_x: 0.0,
            aggro_y: 0.0,
        };
        walker_step_fighter(&mut n, &w, &player, params, 0.4, 8.0);
        assert_eq!(n.target, 0);
        assert_eq!(n.facing, 1, "the facing write is suppressed (:78690)");
        assert_eq!(
            n.target_rect,
            (player.x as i32, player.y as i32, 20, 42),
            "the corpse is still tracked"
        );
    }

    #[test]
    fn s1_d_3p_the_non_fighter_stand_in_keeps_the_legacy_step() {
        // Direct unit test of the helper branch: walker_step_fighter_rng
        // routes a non-aiStyle-3 kind through walker_step_ladder (`ai_style()
        // != 3` fallback). No live dispatch rides it — the Present Mimic
        // (aiStyle 25) goes to `npc_ai_frost_mob::frost_mob_step` (`npc.rs`'s
        // aiStyle-25 arm), not update_skeleton. The fallback must still keep
        // its legacy ladder step byte-for-byte (now behind the shared C#
        // `:58014` chase gate instead of the retired 80×40 box — F119 c1045).
        // a04-s003-7: a NON-default gravity/max_fall pair (the live
        // defaults are 0.3/10.0; the fixtures used 0.4/8.0) plus a concrete
        // first-tick facing/velocity assert, so the forwarding is exercised
        // instead of being a same-args tautology.
        let w = night_ground();
        let player = parked_player(&w, 60.0 * 16.0, 118.0 * 16.0 - 42.0);
        let (pcx, pcy) = player.center();
        let params = WalkerParams {
            speed: 3.5,
            jump: -6.0,
            aggro_x: 80.0 * 16.0,
            aggro_y: 40.0 * 16.0,
        };
        let mut old = Npc::new(NpcKind::PresentMimic, 90.0 * 16.0, 118.0 * 16.0 - 24.0, 1, 0.0);
        old.on_ground = true;
        let mut new = old.clone();
        for tick in 0..60 {
            walker_step_ladder(&mut old, &w, pcx, pcy, params, 0.37, 7.0, player.dead);
            walker_step_fighter(&mut new, &w, &player, params, 0.37, 7.0);
            assert_step_eq(&old, &new, tick);
            if tick == 0 {
                // The concrete expectation (the player parked 30 tiles
                // left): the legacy ladder faces/walks left, so a mis-wired
                // fallback cannot hide behind the same-args A/B.
                assert_eq!(new.facing, -1, "the fallback faces the parked player");
                assert!(new.vx < 0.0, "the fallback walks left");
            }
        }
        assert_eq!(new.target, 255, "the stand-in never runs the selection");
    }

    /// c1045 — `walker_step_ladder`'s chase gate is the C#'s
    /// `ai[3] < num58 && DespawnEncouragement_AIStyle3_Fighters_NotDiscouraged`
    /// (`NPC.cs:58014`), not the retired invented 80×40-tile aggro window:
    /// the VortexHeadcrab (428) live entry (`update_vortex_headcrab`) faces
    /// and accelerates toward a target far beyond 80 tiles.
    #[test]
    fn c1045_the_ladder_chase_gate_has_no_distance_box() {
        let w = ground(); // underground (y 1862 > worldSurface 800): encouraged
        let mut npc =
            Npc::new(NpcKind::VortexHeadcrab, 90.0 * 16.0, 118.0 * 16.0 - 26.0, 1, 0.0);
        npc.on_ground = true;
        let params = WalkerParams {
            speed: 1.0,
            jump: -6.0,
            aggro_x: 80.0 * TILE_PX,
            aggro_y: 40.0 * TILE_PX,
        };
        // 90 tiles left — outside the old 80×40-tile window.
        walker_step_ladder(&mut npc, &w, 0.0, 119.0 * 16.0, params, 0.4, 10.0, false);
        assert_eq!(npc.facing, -1, "no range window: the far target is faced");
        assert!(
            npc.vx < 0.0,
            "the 428 slow arm accelerates toward the far target (vx {})",
            npc.vx
        );
        assert_eq!(npc.ai[0], 0.0, "the chase branch ran, not the wander arm");
    }

    /// c1046 — `NPC.cs:58053`: the discouraged/wander arm is gated on
    /// `!(ai[2] > 0f) || !DespawnEncouragement_AIStyle3_Fighters_CanBeBusyWithAction(type)`
    /// (`NPC.cs:61027-61034`). A day-discouraged busy fighter (411 with
    /// `ai[1]` in the `:60995-61024` 411 window) with `ai[2] = 3` keeps the
    /// whole wander block skipped; `ai[2] = 0` still wanders. Both the
    /// fighter core and the ladder entry carry the gate.
    #[test]
    fn c1046_the_wander_arm_is_gated_on_ai2_and_can_be_busy_with_action() {
        let mut w = ground(); // day
        w.world_surface = 130.0; // the NPC at y 1832 is above the surface
        let player = parked_player(&w, 60.0 * 16.0, 118.0 * 16.0 - 42.0);
        let params = WalkerParams {
            speed: 2.0,
            jump: -6.0,
            aggro_x: 0.0,
            aggro_y: 0.0,
        };
        let make = |ai2: f32| {
            let mut n = Npc::new(
                NpcKind::StardustSoldier,
                90.0 * 16.0,
                118.0 * 16.0 - 56.0,
                1,
                0.0,
            );
            n.on_ground = true;
            n.vx = 0.0;
            n.vy = 0.0;
            n.ai[1] = 100.0; // the `:60997` 411 mid-cooldown term holds
            n.ai[2] = ai2;
            n
        };
        // ai[2] = 3 (the live 411 busy state, `stardust_shooter_cycle`'s
        // `ai[2] = octant(...)` at npc.rs:33659/33703): skipped.
        let mut busy = make(3.0);
        walker_step_fighter(&mut busy, &w, &player, params, 0.4, 8.0);
        assert_eq!(busy.despawn_timer, -1, "wander skipped by the `:58053` guard");
        assert_eq!(busy.ai[0], 0.0, "no stationary flip counter");
        assert_eq!(busy.facing, 1, "no direction fixup ran");
        assert_eq!(busy.target, 255, "no selection ran");
        // ai[2] = 0: the C# enters the wander arm (`:58053` first clause).
        let mut idle = make(0.0);
        walker_step_fighter(&mut idle, &w, &player, params, 0.4, 8.0);
        assert_eq!(idle.despawn_timer, 10, "`:58057` EncourageDespawn(10)");
        assert_eq!(idle.ai[0], 1.0, "the stationary counter advances");
        // The ladder entry carries the same `:58053` guard.
        let mut ladder_busy = make(3.0);
        walker_step_ladder(
            &mut ladder_busy,
            &w,
            60.0 * 16.0,
            119.0 * 16.0,
            params,
            0.4,
            8.0,
            false,
        );
        assert_eq!(
            ladder_busy.despawn_timer, -1,
            "the ladder skips the wander arm too"
        );
        assert_eq!(ladder_busy.ai[0], 0.0);
        let mut ladder_idle = make(0.0);
        walker_step_ladder(
            &mut ladder_idle,
            &w,
            60.0 * 16.0,
            119.0 * 16.0,
            params,
            0.4,
            8.0,
            false,
        );
        assert_eq!(ladder_idle.despawn_timer, 10, "the ladder wanders when idle");
        assert_eq!(ladder_idle.ai[0], 1.0);
    }

    /// c1043 — `WorldGen.SolidTileAllowBottomSlope` (`WorldGen.cs:70928-70950`)
    /// keeps a top-sloped PLATFORM solid when its frame is a proper top frame
    /// (`!tile.topSlope() || (TileID.Sets.Platforms[tile.type] &&
    /// PlatformProperTopFrame(tile.frameX))`, `:70941`). A sloped platform
    /// with a non-proper frame (e.g. frameX 144 -> n=8) still fails, and a
    /// sloped non-platform solid block stays non-solid for the test.
    #[test]
    fn c1043_solid_allow_bottom_slope_keeps_sloped_platforms() {
        let mut w = World::new("t".into(), 32, 32);
        let put = |w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, slope: u8| {
            let mut t = Tile {
                kind,
                frame_x,
                ..Default::default()
            };
            t.flags |= FLAG_ACTIVE;
            t.set_slope(slope);
            let i = w.index(x, y);
            w.tiles[i] = t;
        };
        // Wood platform (19, `SET_PLATFORMS`), top slope, proper top frames
        // 0..=7 / 12..=16 (frameX / 18) and 25..=26.
        for (x, frame_x) in [(1, 0), (2, 12 * 18), (3, 16 * 18), (4, 25 * 18)] {
            put(&mut w, x, 1, 19, frame_x, 1);
            assert!(
                solid_allow_bottom_slope(&w, x, 1),
                "sloped platform frameX {frame_x} is a proper top frame (:70941)"
            );
        }
        // Non-proper top frames: 8..=11, 17..=24, >=27.
        for (x, frame_x) in [(1, 8 * 18), (2, 17 * 18), (3, 27 * 18)] {
            put(&mut w, x, 2, 19, frame_x, 1);
            assert!(
                !solid_allow_bottom_slope(&w, x, 2),
                "sloped platform frameX {frame_x} is not a proper top frame"
            );
        }
        // Slope 2 is a top slope too; flat platform always passes.
        put(&mut w, 1, 3, 19, 0, 2);
        assert!(solid_allow_bottom_slope(&w, 1, 3));
        put(&mut w, 2, 3, 19, 0, 0);
        assert!(solid_allow_bottom_slope(&w, 2, 3));
        // A sloped solid block (dirt, 1) is not a platform: topSlope fails.
        put(&mut w, 3, 3, 1, 0, 1);
        assert!(!solid_allow_bottom_slope(&w, 3, 3));
        // halfBrick fails the `:70941` arm even on a proper-frame platform.
        put(&mut w, 4, 3, 19, 0, 1);
        let i = w.index(4, 3);
        w.tiles[i].flags |= tr_core::tile::FLAG_HALF_BRICK;
        assert!(!solid_allow_bottom_slope(&w, 4, 3));
    }

    /// c1044 — `NPC.cs:58055` uses `Main.IsItDay()`, which is
    /// `!remixWorld && dayTime` (`Main.cs:64539-64546`): a Remix day above
    /// the surface must NOT arm `EncourageDespawn(10)`. The wander arm is
    /// reached with `ai[3] >= 60` (the chase gate `:58014` is false).
    #[test]
    fn c1044_the_discouraged_despawn_uses_the_is_it_day_remix_rule() {
        let mut w = ground(); // day
        w.world_surface = 130.0; // the NPC at y ~1880 is above the surface
        let player = parked_player(&w, 60.0 * 16.0, 118.0 * 16.0 - 42.0);
        let params = WalkerParams {
            speed: 1.5,
            jump: -6.0,
            aggro_x: 0.0,
            aggro_y: 0.0,
        };
        let make = || {
            let mut n = Npc::new(NpcKind::Skeleton, 90.0 * 16.0, 118.0 * 16.0 - 40.0, 1, 0.0);
            n.on_ground = true;
            n.vx = 0.0;
            n.vy = 0.0;
            n.ai[3] = 60.0; // `:58014` `ai[3] < num58` fails -> wander arm
            n
        };
        // Stock day: the day gate holds — EncourageDespawn(10).
        let mut stock = make();
        walker_step_fighter(&mut stock, &w, &player, params, 0.4, 8.0);
        assert_eq!(stock.despawn_timer, 10, "stock day `:58057`");
        assert_eq!(stock.ai[0], 1.0, "the wander counter advances");
        // Remix day: `Main.IsItDay()` is false (`:64541-64544`) — no despawn.
        w.seeds.insert(tr_core::seeds::SeedFlags::REMIX);
        let mut remix = make();
        walker_step_fighter(&mut remix, &w, &player, params, 0.4, 8.0);
        assert_eq!(remix.despawn_timer, -1, "remixWorld is never day");
        assert_eq!(remix.ai[0], 1.0, "the wander arm still runs");
        assert_eq!(remix.target, 255, "no selection ran");
        // The ladder entry shares the same arm.
        let mut ladder = make();
        walker_step_ladder(
            &mut ladder,
            &w,
            60.0 * 16.0,
            119.0 * 16.0,
            params,
            0.4,
            8.0,
            false,
        );
        assert_eq!(ladder.despawn_timer, -1);
        assert_eq!(ladder.ai[0], 1.0);
        // Night (stock world) fails the day term too.
        let mut wn = ground();
        wn.day_time = false;
        wn.world_surface = 130.0;
        let mut night = make();
        walker_step_fighter(&mut night, &wn, &player, params, 0.4, 8.0);
        assert_eq!(night.despawn_timer, -1);
        assert_eq!(night.ai[0], 1.0);
    }

    // a04-s003-2 — 1.4.6.2 re-base: `AI_005_EaterOfSouls` is
    // `NPC.cs:50841-51521`; the pre-1.4.6.2 numbers used in this section
    // are ~+598 off. Mapping: num/num2 table 50899-50980, 8-px snap
    // 51019-51024, 8-px grid read 51025, num8/flag4 sets 51043-51047,
    // <150 blend 51072-51076, flee/rise 51078-51086, approach 51147-51178,
    // rotation 51180-51256, bounce 51258-51308, 619 dust 51292-51296,
    // dust gate 51297-51315, wet 51316-51355, dawn/flip 51512-51520.
    // The 619 `SetDefaults` box is `:16980-16981` → `:16980-16981`.
    #[test]
    fn the_hover_presets_match_the_csharp_table() {
        // The per-kind `num`/`num2` pairs, re-read from `NPC.cs` (1.4.6.2).
        // The pre-audit bug shipped type 205's pair under the Hornet, so pin
        // every row against its own C# branch (`surface_damped` = the
        // type-42/231-235 arm at `NPC.cs:50938-50959`).
        let table: [(HoverParams, f32, f32, bool, &str); 7] = [
            (
                HoverParams::EATER_OF_SOULS,
                4.0,
                0.02,
                false,
                "NPC.cs:50901-50914 (type 6)",
            ),
            // W4-d36 hover batch — the census trio's pairs (the in-flight
            // stash's presets, pinned).
            (
                HoverParams::CRIMERA,
                4.0,
                0.02,
                false,
                "NPC.cs:50901-50914 (type 173 shares the 6 arm)",
            ),
            (
                HoverParams::MOSS_HORNET,
                4.0,
                0.017,
                false,
                "NPC.cs:50966-50969 (type 176)",
            ),
            (
                HoverParams::MOTH,
                3.25,
                0.018,
                false,
                "NPC.cs:50961-50964 (type 205)",
            ),
            (
                HoverParams::HORNET,
                3.5,
                0.021,
                true,
                "NPC.cs:50938-50941 (type 42)",
            ),
            (
                HoverParams::SERVANT_OF_CTHULHU,
                5.0,
                0.03,
                false,
                "NPC.cs:50976-50979 (type 5)",
            ),
            (
                HoverParams::METEOR_HEAD,
                1.0,
                0.03,
                false,
                "NPC.cs:50971-50974 (type 23)",
            ),
        ];
        for (p, num, num2, flap, src) in table {
            assert_eq!(p.max_speed, num, "{src}: num");
            assert_eq!(p.accel, num2, "{src}: num2");
            assert_eq!(p.surface_damped, flap, "{src}: the family arm");
        }
        // The regression the DONE-row re-verification caught: the Hornet
        // carried type 205's pair (3.25/0.018, `NPC.cs:50961-50964`).
        assert_ne!(
            (HoverParams::HORNET.max_speed, HoverParams::HORNET.accel),
            (3.25, 0.018),
            "the Hornet must not ship type 205's constants"
        );
        // W4-d36 hover batch — the flag5/bounce/collision gates the
        // in-flight stash got wrong twice, pinned against the C#:
        // `:51045` excludes {173, 6, 42, 231-235, 94, 139, 619} — 176/205
        // are OUTSIDE it (double add TRUE); case 173 writes noGravity
        // only (`:11208-11233`), so the Crimera collides and takes the
        // 6/173 ×0.4 restitution (`:51261-51263`).
        assert!(HoverParams::MOSS_HORNET.double_add, "176 is outside the :51045 exclusion set");
        assert!(HoverParams::MOTH.double_add, "205 is outside the :51045 exclusion set");
        assert!(!HoverParams::CRIMERA.double_add, "173 is IN the :51045 exclusion set");
        assert!(!HoverParams::CRIMERA.no_tile_collide, "case 173 has no noTileCollide row (:11208-11233)");
        assert_eq!(HoverParams::CRIMERA.bounce, 0.4, "the 6/173 restitution (:51261-51263)");
        assert_eq!(HoverParams::MOSS_HORNET.bounce, 0.7, "the family restitution (:51260)");
        assert_eq!(HoverParams::MOTH.bounce, 0.7, "the family restitution (:51260)");
        assert!(matches!(HoverParams::CRIMERA.rotation, HoverRotation::Aim), "the :51245 arm lists 173");
        assert!(matches!(HoverParams::MOSS_HORNET.rotation, HoverRotation::VelocityX), "the :51249 arm lists 176");
        assert!(matches!(HoverParams::MOTH.rotation, HoverRotation::VelocityX), "the :51249 arm lists 205");
    }

    /// a04-s003-1 — the type 6/173 world-mode overlay (`NPC.cs:50901-50913`):
    /// the base 4 / 0.02 pair is what the preset consts carry, but the C#
    /// rewrites `num2 = 0.035f` for the Eater of Souls under
    /// `Main.expertMode` and `num = 5f; num2 = 0.06f` for BOTH 6 and 173 in
    /// a Remix world. The Remix override wins over the expert one (the C#
    /// statement order). F119 c1047: `Main.expertMode` is `Difficulty >=
    /// Expert` (`Main.cs:2899`) and `Difficulty` adds one under
    /// `getGoodWorld` (`Main.cs:2905-2923`), so a Classic For The Worthy
    /// world counts as Expert (Classic 1 + 1 = 2). WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_d22_the_hover_world_overlay_pairs() {
        let mut w = ground();
        // Classic, no Remix: the preset pair passes through untouched.
        assert_eq!(
            eos_world_pair(6, &w, 4.0, 0.02),
            (4.0, 0.02),
            "classic keeps the base pair"
        );
        // Classic + For The Worthy: `Difficulty` bumps Classic→Expert, so
        // `Main.expertMode` holds (`Main.cs:2920-2923`).
        w.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        assert_eq!(
            eos_world_pair(6, &w, 4.0, 0.02),
            (4.0, 0.035),
            "For The Worthy classic EOS is expert (`:50905`)"
        );
        assert_eq!(
            eos_world_pair(173, &w, 4.0, 0.02),
            (4.0, 0.02),
            "the Crimera keeps 0.02 under FTW (type == 6 only)"
        );
        w.seeds = tr_core::seeds::SeedFlags::none();
        // Expert: only the Eater of Souls' accel moves (`:50905`).
        w.game_mode = 1;
        assert_eq!(eos_world_pair(6, &w, 4.0, 0.02), (4.0, 0.035), "expert EOS");
        assert_eq!(
            eos_world_pair(173, &w, 4.0, 0.02),
            (4.0, 0.02),
            "the Crimera keeps 0.02 on expert (type == 6 only)"
        );
        // Remix: both 6 and 173 take 5 / 0.06, overriding the expert 0.035.
        w.seeds.insert(tr_core::seeds::SeedFlags::REMIX);
        assert_eq!(eos_world_pair(6, &w, 4.0, 0.02), (5.0, 0.06), "remix EOS");
        assert_eq!(
            eos_world_pair(173, &w, 4.0, 0.02),
            (5.0, 0.06),
            "remix Crimera"
        );
        // Any other kind is untouched (the Hornet keeps its row).
        assert_eq!(eos_world_pair(42, &w, 3.5, 0.021), (3.5, 0.021));
    }

    /// W4-d42 rotation census (research/238 §7) — the BloodSquid's (619)
    /// hover step WRITES the Aim tilt (`HoverParams::BLOOD_SQUID`,
    /// `NPC.cs:51245-51248`: `rotation = atan2(num5, num4) - 1.57f`), the
    /// writer `render::entities::npc_rotation_allowed` admits. The aim is
    /// the 8-px-snapped target vector at the num=6 speed (`:51016-51024`).
    /// WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_d42_the_blood_squid_hover_writes_the_aim_tilt() {
        let w = World::new("t".into(), 200, 200);
        let mut n = Npc::new(NpcKind::BloodSquid, 160.0, 160.0, 1, 0.0);
        let target = HoverTarget {
            center_x: 400.0,
            center_y: 240.0,
            top_y: 220.0,
            valid: true,
        };
        hover_step(&mut n, &w, target, HoverParams::BLOOD_SQUID);
        // The aim: snap8(400) - snap8(160 + 44/2) = 400 - 176 = 224;
        // snap8(240) - snap8(160 + 44/2) = 240 - 176 = 64 (the 44x44 box
        // — `SetDefaults` 619, `NPC.cs:16980-16981`).
        let (ax, ay) = (224.0f32, 64.0f32);
        // The C# rounds through double (`:51025`/`:51247`): `(float)Math.Sqrt`
        // of the promoted f32 sum and `(float)Math.Atan2`.
        let len = (((ax * ax + ay * ay) as f64).sqrt()) as f32;
        let want = ((ay * 6.0 / len) as f64)
            .atan2((ax * 6.0 / len) as f64) as f32
            - 1.57;
        assert!(
            (n.rotation - want).abs() < 1e-5,
            "the Aim tilt: got {} want {want}",
            n.rotation
        );
        assert_ne!(n.rotation, 0.0);
    }

    /// W4-d42 FINAL — the BloodSquid's flag4 bob drift (`NPC.cs:51044-51071`):
    /// the `(num7 > 100f) | flag4` gate (`:51048`) is ALWAYS true for 619
    /// (flag4 lists it at `:51044`), so ai[0]++ + the ±0.023 drift run EVERY
    /// tick — Y by the ai[0] sign, X by the ±100 band, the >200 wrap to
    /// -200. The drift lands BEFORE the approach (`:51147`) and BEFORE the
    /// dead-flee/rise block (`:51078-51086`), exactly the C# order.
    /// a04-s003-5: the fixtures run `hover_step` IN ISOLATION with
    /// `alpha = 0`; the live wrapper's 619 head block (`:50851-50889`) fires
    /// first on a fresh `Npc::new` (alpha 255 → `vy = -6`, 35 dusts), so
    /// these are not the game's first tick.
    /// WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_d42_the_blood_squid_bob_drifts_every_tick_and_wraps() {
        let w = World::new("t".into(), 200, 200);
        // Far target (num7 > 150: no boost) level with the squid's centre
        // (cy == target.center_y > center_y - 200: the rise runs).
        let target = HoverTarget {
            center_x: 1200.0,
            center_y: 182.0,
            top_y: 160.0,
            valid: true,
        };
        let mut n = Npc::new(NpcKind::BloodSquid, 160.0, 160.0, 1, 0.0);
        n.alpha = 0; // past the wrapper's alpha-255 launch block
        hover_step(&mut n, &w, target, HoverParams::BLOOD_SQUID);
        // The first `hover_step`: ai[0] 0 -> 1 (> 0: vy += 0.023; in the
        // ±100 band: vx -= 0.023), then the rise (-0.3), then the approach.
        assert_eq!(n.ai[0], 1.0);
        // The snapped aim: x = snap8(1200) - snap8(182) = 1200 - 176 = 1024;
        // y = snap8(182) - snap8(182) = 0. num7 = 1024 (> 150, no boost).
        // aim = (6, 0). vx: -0.023 + 0.1 = 0.077; vy: 0.023 - 0.3 = -0.277
        // (< aim_y 0: + 0.1) = -0.177.
        assert!((n.vx - 0.077).abs() < 1e-6, "bob X then approach: {}", n.vx);
        assert!((n.vy - (-0.177)).abs() < 1e-6, "bob Y + rise then approach: {}", n.vy);
        // The wrap: pre-load ai[0] = 200 -> ++201 (> 100: vx += 0.023;
        // > 0: vy += 0.023) then the > 200 wrap to -200 (`:51067-51070`).
        let mut n = Npc::new(NpcKind::BloodSquid, 160.0, 160.0, 1, 0.0);
        n.ai[0] = 200.0;
        hover_step(&mut n, &w, target, HoverParams::BLOOD_SQUID);
        assert_eq!(n.ai[0], -200.0, "the > 200 wrap");
        // vx: +0.023 (outside band) + 0.1 = 0.123; vy: +0.023 - 0.3 + 0.1.
        assert!((n.vx - 0.123).abs() < 1e-6, "the wrap tick's +X drift: {}", n.vx);
        // The negative side: ai[0] = -101 -> ++-100 (<= 0: vy -= 0.023;
        // -100 is NOT < -100: vx -= 0.023), no wrap.
        let mut n = Npc::new(NpcKind::BloodSquid, 160.0, 160.0, 1, 0.0);
        n.ai[0] = -101.0;
        hover_step(&mut n, &w, target, HoverParams::BLOOD_SQUID);
        assert_eq!(n.ai[0], -100.0);
        assert!((n.vx - (-0.023 + 0.1)).abs() < 1e-6, "the -100 boundary stays in-band: {}", n.vx);
        assert!((n.vy - (-0.023 - 0.3 + 0.1)).abs() < 1e-6, "the <= 0 Y drift: {}", n.vy);
    }

    /// W4-d42 FINAL — the BloodSquid's <150px approach boost
    /// (`NPC.cs:51072-51076`: `velocity += num4/num5 * 0.007` on the
    /// NORMALIZED aim, the snapped num7 < 150 gate) and the -0.3 rise's
    /// 200px gate (`:51083-51086`: `Center.Y > targetData.Center.Y - 200f`,
    /// the dead-flee's ELSE-if). a04-s003-5: same in-isolation convention
    /// (`alpha = 0`; the live 619 head block precedes the first step).
    /// WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_d42_the_blood_squid_close_boost_and_rise_gates() {
        let w = World::new("t".into(), 200, 200);
        // Near target: snapped aim (96, 0), num7 = 96 < 150 -> the boost
        // adds aim * 0.007 AFTER the drift, BEFORE the approach.
        let near = HoverTarget {
            center_x: 278.0,
            center_y: 182.0,
            top_y: 160.0,
            valid: true,
        };
        let mut n = Npc::new(NpcKind::BloodSquid, 160.0, 160.0, 1, 0.0);
        n.alpha = 0; // past the wrapper's alpha-255 launch block
        hover_step(&mut n, &w, near, HoverParams::BLOOD_SQUID);
        // aim = (6, 0); vx: -0.023 (drift) + 6*0.007 (boost) + 0.1 = 0.119.
        assert!((n.vx - 0.119).abs() < 1e-6, "drift + boost + approach: {}", n.vx);
        // The 150 boundary: the snapped distance is an 8px multiple, so
        // the first step ABOVE 150 is 152 — NOT < 150 (no boost).
        let edge = HoverTarget { center_x: 328.0, center_y: 182.0, top_y: 160.0, valid: true };
        let mut n = Npc::new(NpcKind::BloodSquid, 160.0, 160.0, 1, 0.0);
        hover_step(&mut n, &w, edge, HoverParams::BLOOD_SQUID);
        assert!((n.vx - 0.077).abs() < 1e-6, "the strict < 150 gate: {}", n.vx);
        // The rise gate: the squid's centre 182 vs target centre 400 —
        // 182 > 400 - 200 = 200 is FALSE, no rise. num7 = 224 > 150.
        let high = HoverTarget { center_x: 182.0, center_y: 400.0, top_y: 380.0, valid: true };
        let mut n = Npc::new(NpcKind::BloodSquid, 160.0, 160.0, 1, 0.0);
        hover_step(&mut n, &w, high, HoverParams::BLOOD_SQUID);
        // vy: +0.023 (drift) then the approach towards aim_y = 6: +0.1.
        assert!((n.vy - 0.123).abs() < 1e-6, "the rise stays off above the gate: {}", n.vy);
        // an INVALID target (`GetTargetData` default: centre 0,0) — the C#
        // `flag` is unreachable-false, so there is NO dead-flee aim; the aim
        // snaps to world origin (0,0) and the rise fires (Center.Y = 0, so
        // 182 > -200). Aim = snap8(0) - snap8(182) = (-176, -176) normalized
        // at 6 -> (-4.2426, -4.2426), num7 = 248.9 > 150 (no boost).
        let invalid = HoverTarget { center_x: 0.0, center_y: 0.0, top_y: 0.0, valid: false };
        let mut n = Npc::new(NpcKind::BloodSquid, 160.0, 160.0, 1, 0.0);
        hover_step(&mut n, &w, invalid, HoverParams::BLOOD_SQUID);
        // vx: -0.023 (drift) then the approach toward -4.2426: -0.1 -> -0.123.
        // vy: +0.023 (drift) - 0.3 (rise) then toward -4.2426: -0.1 -> -0.377.
        assert!((n.vx - (-0.123)).abs() < 1e-6, "invalid target aim X: {}", n.vx);
        assert!((n.vy - (-0.377)).abs() < 1e-6, "invalid target aim Y: {}", n.vy);
    }

    /// W4-d42 FINAL — the three 619-only legacy bool flags (bob_drift /
    /// close_boost / hover_rise) are BloodSquid-ONLY: every other hover
    /// preset keeps them false. The shared C# drift (`NPC.cs:51043-51044`:
    /// num8 = 6/139/173/205, flag4 = 42/94/176/210/211/231-235/619) and the
    /// num7 < 150 ×0.007 near blend (`:51072`, {6, 94, 173, 619}) are
    /// modelled by the `drift: HoverDrift` field instead, pinned below and
    /// witnessed on the Eater of Souls.
    /// a04-s003-6: the loop now covers all eleven presets, not just the
    /// five the pre-audit witness checked.
    /// WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_d42_the_hover_bob_gates_are_blood_squid_only() {
        for p in [
            HoverParams::EATER_OF_SOULS,
            HoverParams::CRIMERA,
            HoverParams::HORNET,
            HoverParams::MOSS_HORNET,
            HoverParams::HORNET_FATTY,
            HoverParams::HORNET_VARIANT,
            HoverParams::MOTH,
            HoverParams::PARROT,
            HoverParams::CORRUPTOR,
            HoverParams::SERVANT_OF_CTHULHU,
            HoverParams::METEOR_HEAD,
        ] {
            assert!(!p.bob_drift, "the 619-only flag is off");
            assert!(!p.close_boost, "the 619-only flag is off");
            assert!(!p.hover_rise, "the 619-only flag is off");
        }
        let p = HoverParams::BLOOD_SQUID;
        assert!(p.bob_drift && p.close_boost && p.hover_rise);
        // The shared C# drift / near-blend rows (`:51043-51044`, `:51072`):
        assert_eq!(HoverParams::EATER_OF_SOULS.drift, HoverDrift::EaterOfSouls);
        assert_eq!(HoverParams::CRIMERA.drift, HoverDrift::EaterOfSouls);
        assert_eq!(HoverParams::MOTH.drift, HoverDrift::Num8);
        assert_eq!(HoverParams::HORNET.drift, HoverDrift::Flag4);
        assert_eq!(HoverParams::MOSS_HORNET.drift, HoverDrift::Flag4);
        assert_eq!(HoverParams::HORNET_FATTY.drift, HoverDrift::Flag4);
        assert_eq!(HoverParams::HORNET_VARIANT.drift, HoverDrift::Flag4);
        assert_eq!(HoverParams::CORRUPTOR.drift, HoverDrift::Flag4Near);
        assert_eq!(HoverParams::PARROT.drift, HoverDrift::None);
        // Behavioural witness of the `:51072` num7 < 150 blend on type 6.
        let w = ground();
        let mut n = Npc::new(NpcKind::EaterOfSouls, 160.0, 160.0, 1, 0.0);
        let (nw, nh) = n.size();
        let scx = snap8(160.0 + nw * 0.5);
        let scy = snap8(160.0 + nh * 0.5);
        let near = HoverTarget {
            center_x: scx + 120.0,
            center_y: scy,
            top_y: scy - 22.0,
            valid: true,
        };
        hover_step(&mut n, &w, near, HoverParams::EATER_OF_SOULS);
        // aim = (4, 0), num7 = 120 (> 100 so the drift runs, < 150 so the
        // blend runs): drift (-0.023, +0.023) + blend (+4 × 0.007 = +0.028)
        // then approach 0.02 → vx 0.025, vy 0.003.
        assert!((n.vx - 0.025).abs() < 1e-5, "6 gets the <150 blend: {}", n.vx);
        assert!((n.vy - 0.003).abs() < 1e-5, "drift + approach: {}", n.vy);
        let mut far = Npc::new(NpcKind::EaterOfSouls, 160.0, 160.0, 1, 0.0);
        let far_t = HoverTarget {
            center_x: scx + 160.0,
            center_y: scy,
            top_y: scy - 22.0,
            valid: true,
        };
        hover_step(&mut far, &w, far_t, HoverParams::EATER_OF_SOULS);
        // num7 = 160 (> 150): drift only, approach 0.02 → vx -0.003.
        assert!((far.vx - (-0.003)).abs() < 1e-5, "no blend at 160: {}", far.vx);
    }

    /// a04-s003-11 — the Parrot's (252) `Collision.CanHit` pair
    /// (`NPC.cs:50925-50936`): 6 / 0.1 while the tracked player box is
    /// hittable, else the 2 / 0.01 idle drift. The pre-audit section had no
    /// witness for either pair (only the `ai[0]` gate and the no-reflect
    /// bounce), so the swap could rot unnoticed.
    #[test]
    fn w4_d42_the_parrot_pair_swaps_on_the_can_hit_test() {
        let mut w = World::new("t".into(), 200, 200);
        // A solid 2×10 wall at tiles x 170-171, rows 5-14 (the line of
        // sight of both boxes runs at row ~10); the target beyond it is
        // not line-hittable, the near one is.
        for x in 170..172 {
            for y in 5..15 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut n = Npc::new(NpcKind::Parrot, 160.0, 160.0, 1, 0.0);
        let (pw, ph) = n.size();
        n.target_rect = (200, 150, 20, 42);
        assert_eq!(
            parrot_pair(&n, &w, pw, ph, true),
            (6.0, 0.1),
            "the CanHit chase pair (:50925-50936)"
        );
        // `:50927` — `targetData.Type != None` comes FIRST: an invalid target
        // (dead/ghost/stale) takes the idle pair even when the stored rect is
        // hittable.
        assert_eq!(
            parrot_pair(&n, &w, pw, ph, false),
            (2.0, 0.01),
            "the Type != None gate short-circuits CanHit"
        );
        n.target_rect = (2800, 150, 20, 42);
        assert_eq!(
            parrot_pair(&n, &w, pw, ph, true),
            (2.0, 0.01),
            "the blocked/idle pair"
        );
    }

    /// a04-s003-11 / audit c9692 — the flee tail the parrot/drift witnesses
    /// never reach: `:51512-51516`'s `velocity.Y -= num2 * 2` +
    /// `EncourageDespawn(10)`, which fires on a day tick only for a NON-exempt
    /// kind (6/23/42/210/211 are exempt). The C# `| flag` term is
    /// unreachable-false (a dead/ghost/invalid player yields `GetTargetData`
    /// default `Type None`, so the `:50893` guard never sets `flag = true`):
    /// an invalid target does not flee at night. The Servant (not exempt)
    /// climbs with `0.03 * 2`; the Eater of Souls holds at dawn.
    #[test]
    fn w4_d42_the_dawn_flee_doubles_the_accel_and_flags_despawn() {
        let live = HoverTarget {
            center_x: 0.0,
            center_y: 0.0,
            top_y: 0.0,
            valid: true,
        };
        let invalid = HoverTarget { valid: false, ..live };
        let mut w = ground();
        assert!(w.day_time, "the ground fixture is a day world");
        // Day + the Servant (not on the `:51512` exemption list): -0.06.
        let mut n = Npc::new(NpcKind::ServantOfCthulhu, 100.0, 60.0, 1, 0.0);
        n.vy = 0.0;
        hover_flee(&mut n, &w, live, HoverParams::SERVANT_OF_CTHULHU);
        assert!((n.vy - (-0.06)).abs() < 1e-6, "0.03 × 2 = 0.06 (`:51514`)");
        assert_eq!(n.despawn_timer, 10, "EncourageDespawn(10) (`:51515`)");
        // Day + the exempt Eater of Souls: nothing writes.
        let mut e = Npc::new(NpcKind::EaterOfSouls, 100.0, 60.0, 1, 0.0);
        e.vy = 1.0;
        hover_flee(&mut e, &w, live, HoverParams::EATER_OF_SOULS);
        assert_eq!(e.vy, 1.0, "6 is on the `:51512` exemption list");
        assert_eq!(e.despawn_timer, -1, "untouched (`Npc::new` seeds -1)");
        // Night + an invalid target (dead/ghost/stale -> Type None): the C#
        // `flag` stays false, so there is no flee and no EncourageDespawn.
        w.day_time = false;
        let mut d = Npc::new(NpcKind::EaterOfSouls, 100.0, 60.0, 1, 0.0);
        d.vy = 1.0;
        hover_flee(&mut d, &w, invalid, HoverParams::EATER_OF_SOULS);
        assert_eq!(d.vy, 1.0, "no dead-target flee (`:51512` `| flag` is unreachable)");
        assert_eq!(d.despawn_timer, -1);
        // The Parrot (252) is on the `:51512` exemption list: even at day it
        // never flees (a dead target previously dropped it by num2 * 2).
        w.day_time = true;
        let mut parrot = Npc::new(NpcKind::Parrot, 800.0, 600.0, 1, 0.0);
        parrot.target_rect = (810, 600, 20, 42);
        parrot.vy = 0.0;
        hover_flee(&mut parrot, &w, live, HoverParams::PARROT);
        assert_eq!(parrot.vy, 0.0, "252 is on the `:51512` exemption list");
        assert_eq!(parrot.despawn_timer, -1);
    }

    /// c1048 — `Main.IsItDay()` is `!Main.remixWorld && Main.dayTime`
    /// (`Main.cs:64539-64546`); the `:51512` day-flee reads it, so a Remix
    /// world at `day_time` is NOT "day" for the flee (and the `| flag` arm
    /// is unreachable, so an invalid target does not flee either).
    #[test]
    fn c1048_the_dawn_flee_uses_is_it_day_remix_rule() {
        let live = HoverTarget {
            center_x: 0.0,
            center_y: 0.0,
            top_y: 0.0,
            valid: true,
        };
        let invalid = HoverTarget { valid: false, ..live };
        let mut w = ground();
        assert!(w.day_time, "the ground fixture is a day world");
        w.seeds.insert(tr_core::seeds::SeedFlags::REMIX);
        let mut n = Npc::new(NpcKind::ServantOfCthulhu, 100.0, 60.0, 1, 0.0);
        n.vy = 1.0;
        hover_flee(&mut n, &w, live, HoverParams::SERVANT_OF_CTHULHU);
        assert_eq!(n.vy, 1.0, "remixWorld is never day (`Main.cs:64541-64544`)");
        assert_eq!(n.despawn_timer, -1, "no EncourageDespawn on a remix day");
        let mut d = Npc::new(NpcKind::ServantOfCthulhu, 100.0, 60.0, 1, 0.0);
        d.vy = 1.0;
        hover_flee(&mut d, &w, invalid, HoverParams::SERVANT_OF_CTHULHU);
        assert_eq!(
            d.vy, 1.0,
            "an invalid target does not flee (`flag` is unreachable-false)"
        );
        assert_eq!(d.despawn_timer, -1);
    }

    /// W4-d22: the per-kind drift / wet / dust-gate / dawn-exemption rows
    /// re-read from `NPC.cs:51043-51045` (the num8/flag4/flag5 sets),
    /// `:51297-51315` (the dust gate), `:51316-51355` (the wet rows) and
    /// `:51512` (the dawn-flee exemption list).
    #[test]
    fn w4_d22_the_hover_drift_wet_dust_dawn_rows_match_the_csharp() {
        // The num8 set (`:51043`) holds type 6; flag4 (`:51044`) holds
        // 42/210/211; the servant (5) and Meteor Head (23) are in neither.
        assert_eq!(HoverParams::EATER_OF_SOULS.drift, HoverDrift::EaterOfSouls);
        assert_eq!(HoverParams::HORNET.drift, HoverDrift::Flag4);
        assert_eq!(HoverParams::SERVANT_OF_CTHULHU.drift, HoverDrift::None);
        assert_eq!(HoverParams::METEOR_HEAD.drift, HoverDrift::None);
        // The wet rows: 6 → the −0.3/−2 row, 42 → the −0.5/−4 row.
        assert_eq!(HoverParams::EATER_OF_SOULS.wet, HoverWet::EaterOfSouls);
        assert_eq!(HoverParams::HORNET.wet, HoverWet::Hornet);
        assert_eq!(HoverParams::SERVANT_OF_CTHULHU.wet, HoverWet::None);
        assert_eq!(HoverParams::METEOR_HEAD.wet, HoverWet::None);
        // The dust gates: 6/23 → Next(20)/type 18/this.scale (the
        // bounce-list arm `:51297-51306`); 5 → Next(40)/type 5/stock 1.0
        // (the else arm `:51310-51314`); 42 → NONE (the `:51297` type list
        // excludes it).
        assert_eq!(
            HoverParams::EATER_OF_SOULS.dust,
            Some(HoverDust { gate: 20, dust_type: 18, use_npc_scale: true, alpha: 75 })
        );
        assert_eq!(
            HoverParams::METEOR_HEAD.dust,
            Some(HoverDust { gate: 20, dust_type: 18, use_npc_scale: true, alpha: 75 })
        );
        assert_eq!(
            HoverParams::SERVANT_OF_CTHULHU.dust,
            Some(HoverDust { gate: 40, dust_type: 5, use_npc_scale: false, alpha: 0 })
        );
        assert_eq!(HoverParams::HORNET.dust, None);
        // The dawn-flee exemption list (`:51512`) holds 6/23/42/210/211 —
        // every ported kind BUT the servant (5), which climbs away at dawn.
        assert!(HoverParams::EATER_OF_SOULS.dawn_exempt);
        assert!(HoverParams::HORNET.dawn_exempt);
        assert!(HoverParams::METEOR_HEAD.dawn_exempt);
        assert!(!HoverParams::SERVANT_OF_CTHULHU.dawn_exempt);
    }

    // ---- W4-f4 witnesses: the hover dust gate (sites 51304/51312) ----
    // WRITTEN NOT RUN (code-only). The mirror replays the gate draw +
    // the pool internals draw-for-draw; the colour census pins
    // `this.color` = default on every hover kind.

    /// W4-f4 — site 51304 (`NPC.cs:51297-51307`): the Eater of Souls /
    /// Meteor Head arm. The Next(20) gate draws EVERY tick; on 0 the
    /// type-18 dust spawns at (x, y+h*0.25) over width×(int)(h*0.5),
    /// velocity (vx, 2), alpha 75, default colour, this.scale, then the
    /// ×0.5/×0.1 velocity posts. Type 18 hits no per-type tweak.
    #[test]
    fn w4_f4_the_hover_bounce_arm_mirrors_site_51304() {
        let w = ground();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        let mut npc = Npc::new(NpcKind::EaterOfSouls, 100.0, 100.0, 1, 0.0);
        npc.vx = 1.5;
        npc.scale = 1.2;
        let (nw, nh) = npc.size();
        let mut rng = UnifiedRandom::new(42);
        let mut witness = rng.clone();
        let mut dust = tr_core::particles::DustPool::new();
        let mut mirror = tr_core::particles::DustPool::new();
        // Find a seed-42 tick where Next(20) == 0 (the gate fires), and
        // mirror the whole run: the gate draw every tick, the internals
        // on the hits.
        let mut fired = 0;
        for _ in 0..60 {
            let g = witness.next_max(20);
            if g == 0 {
                let idx = mirror.new_dust(
                    &mut witness, &dctx, &w,
                    glam::Vec2::new(npc.x, npc.y + nh * 0.25),
                    nw as i32, (nh * 0.5) as i32, 18,
                    npc.vx, 2.0, 75,
                    tr_core::particles::Color::default(), npc.scale,
                );
                // a04-s003-8: the live path guards the sentinel index
                // (`hover_dust_wet`), so the mirror must too.
                if idx != tr_core::particles::DUST_SENTINEL {
                    let dd = mirror.slot_mut(idx);
                    dd.velocity.x *= 0.5;
                    dd.velocity.y *= 0.1;
                    fired += 1;
                }
            }
            hover_dust_wet(
                &mut npc,
                &w,
                HoverParams::EATER_OF_SOULS,
                &mut rng,
                &mut dust,
                &dctx,
            );
            assert_eq!(rng, witness, "the gate ledger tick-by-tick");
        }
        assert!(fired > 0, "seed 42 fires the Next(20) gate within 60 ticks");
        let act: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        assert_eq!(act.len(), fired);
        for (j, &i) in act.iter().enumerate() {
            let d = dust.slot(i);
            let m = mirror.slot(j);
            assert_eq!(d.dust_type, 18);
            assert_eq!(d.position, m.position, "the y+h*0.25 box");
            assert_eq!(d.velocity, m.velocity, "the ×0.5/×0.1 posts");
            assert_eq!(d.scale, m.scale, "this.scale rides the spawn");
            assert_eq!(d.alpha, 75);
            assert_eq!(d.color, tr_core::particles::Color::default());
        }
    }

    /// W4-f4 — site 51312 (`NPC.cs:51310-51314`): the servant's else arm.
    /// The Next(40) gate, type 5, the DEFAULT alpha 0 / colour / scale 1f
    /// (the 7-arg overload — NOT the bounce arm's 75/this.scale).
    #[test]
    fn w4_f4_the_hover_else_arm_mirrors_site_51312() {
        let w = ground();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        let mut npc = Npc::new(NpcKind::ServantOfCthulhu, 100.0, 100.0, 1, 0.0);
        npc.vx = -2.0;
        npc.scale = 1.4; // the else arm ignores this.scale — the stock 1f
        let (nw, nh) = npc.size();
        let mut rng = UnifiedRandom::new(9);
        let mut witness = rng.clone();
        let mut dust = tr_core::particles::DustPool::new();
        let mut mirror = tr_core::particles::DustPool::new();
        let mut fired = 0;
        for _ in 0..120 {
            let g = witness.next_max(40);
            if g == 0 {
                let idx = mirror.new_dust(
                    &mut witness, &dctx, &w,
                    glam::Vec2::new(npc.x, npc.y + nh * 0.25),
                    nw as i32, (nh * 0.5) as i32, 5,
                    npc.vx, 2.0, 0,
                    tr_core::particles::Color::default(), 1.0,
                );
                // a04-s003-8: same sentinel guard as the live path.
                if idx != tr_core::particles::DUST_SENTINEL {
                    let dd = mirror.slot_mut(idx);
                    dd.velocity.x *= 0.5;
                    dd.velocity.y *= 0.1;
                    fired += 1;
                }
            }
            hover_dust_wet(
                &mut npc,
                &w,
                HoverParams::SERVANT_OF_CTHULHU,
                &mut rng,
                &mut dust,
                &dctx,
            );
            assert_eq!(rng, witness, "the else-arm ledger tick-by-tick");
        }
        assert!(fired > 0, "seed 9 fires the Next(40) gate within 120 ticks");
        let act: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        assert_eq!(act.len(), fired);
        for (j, &i) in act.iter().enumerate() {
            let d = dust.slot(i);
            let m = mirror.slot(j);
            assert_eq!(d.dust_type, 5);
            assert_eq!(d.position, m.position);
            assert_eq!(d.velocity, m.velocity);
            assert_eq!(d.alpha, 0, "the 7-arg overload's default alpha");
            // The scale is the stock 1f × the pool jitter — NOT ×1.4.
            assert_eq!(d.scale, m.scale);
            assert!(d.scale < 1.25, "the stock scale, not this.scale ({})", d.scale);
        }
    }

    /// W4-f4 — the `:51297` exclusion census, on the LIVE path
    /// ([`hover_dust_wet`]): the Hornet (42) is in the bounce list but
    /// EXCLUDED — its `params.dust` is `None`, so the gate draws NOTHING
    /// (the `&&` short-circuits before `Main.rand`). The Probe (139) never
    /// reaches the hover body here. The volley bees (210/211) run the C#
    /// AI_005 hover body (`NPC.cs:50981-51010`, flag4 `:51044`, the `:51297`
    /// exclusion) but Rust handles them kind-locally in `update_bee_hover`
    /// (`npc.rs`, `dust: None`), so this dust-gate census does not drive
    /// them. The non-excluded Eater of Souls is the positive control.
    #[test]
    fn w4_f4_the_excluded_hover_kinds_draw_nothing() {
        let w = ground();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        assert!(HoverParams::HORNET.dust.is_none(), "42 excluded (`:51297`)");
        // a04-s003-10: the other §50695 exclusions (176/205/231-235/252)
        // were unguarded — pin their `None` rows against the presets.
        assert!(HoverParams::MOSS_HORNET.dust.is_none(), "176 excluded");
        assert!(HoverParams::MOTH.dust.is_none(), "205 excluded");
        assert!(HoverParams::HORNET_FATTY.dust.is_none(), "231 excluded");
        assert!(HoverParams::HORNET_VARIANT.dust.is_none(), "235 excluded");
        assert!(HoverParams::PARROT.dust.is_none(), "252 excluded");
        assert!(
            HoverParams::EATER_OF_SOULS.dust.is_some(),
            "6 draws the `:51297` arm"
        );
        let mut rng = UnifiedRandom::new(42);
        let before = rng.peek();
        let mut dust = tr_core::particles::DustPool::new();
        let mut hornet = Npc::new(NpcKind::Hornet, 100.0, 100.0, 1, 0.0);
        for _ in 0..200 {
            hover_dust_wet(
                &mut hornet,
                &w,
                HoverParams::HORNET,
                &mut rng,
                &mut dust,
                &dctx,
            );
        }
        assert_eq!(rng.peek(), before, "the Hornet exclusion draws nothing");
        assert!((0..6000).all(|i| !dust.slot(i).active), "the Hornet: no dust");
        // The positive control: the same seed/stream DOES fire the 6 arm.
        let mut eos = Npc::new(NpcKind::EaterOfSouls, 100.0, 100.0, 1, 0.0);
        for _ in 0..200 {
            hover_dust_wet(
                &mut eos,
                &w,
                HoverParams::EATER_OF_SOULS,
                &mut rng,
                &mut dust,
                &dctx,
            );
        }
        assert!(
            (0..6000).any(|i| dust.slot(i).active),
            "the Eater of Souls (`:51297` arm) draws"
        );
    }

    /// a04-s003-10 — the Moth (205) wet arm the `:51297` exclusion census
    /// cannot reach: `:51328-51340` gives an in-water Moth its own buoyancy
    /// (`×0.95` on a fall, `−0.5`, the `−4` clamp) and a `TargetClosest()`
    /// re-pick. The arm lives in `npc_ai_style5::style5_tail`; this witness
    /// drives that real function on a wet Moth instead of mirroring it.
    #[test]
    fn w4_f4_the_wet_moth_lifts_and_re_aims() {
        let mut w = ground();
        let mut n = Npc::new(NpcKind::Moth, 800.0, 600.0, 1, 0.0);
        // `Entity.wet` is the same-tick liquid overlap (`npc.rs::is_wet`):
        // fill every cell the Moth's box covers.
        let (bw, bh) = n.size();
        let (x0, x1) = (
            (n.x / 16.0).floor() as i32,
            ((n.x + bw - 0.01) / 16.0).floor() as i32,
        );
        let (y0, y1) = (
            (n.y / 16.0).floor() as i32,
            ((n.y + bh - 0.01) / 16.0).floor() as i32,
        );
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let i = w.index(tx, ty);
                w.tiles[i].liquid = 255;
            }
        }
        let cand = crate::npc_target::TargetCandidate {
            active: true,
            dead: false,
            ghost: false,
            x: 780.0,
            y: 580.0,
            width: 20,
            height: 42,
            aggro: 0,
            item_animation: 0,
            npc_type_no_aggro: false,
            tank_pet: None,
        };
        let env = crate::npc_ai_style5::Style5TailEnv {
            world: &w,
            players: std::slice::from_ref(&cand),
            ticker: 0,
            get_good_world: false,
            target_is_player: true,
            target_center: (790.0, 601.0),
            target_stealth: 0.0,
            target_item_animation: 0,
            net_mode: 0,
            listener: None,
        };
        n.vy = 2.0;
        n.target = 255;
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        let out = crate::npc_ai_style5::style5_tail(&mut n, &env, &mut rng);
        assert!(n.wet, "the filled cells make the Moth wet");
        assert!(
            (n.vy - 1.4).abs() < 1e-6,
            "2 × 0.95 − 0.5 = 1.4 (`:51330-51333`)"
        );
        assert_eq!(n.target, 0, "the wet Moth re-picks the target (`:51339`)");
        assert_eq!(n.target_rect, (780, 580, 20, 42), "the re-picked rect");
        assert_eq!(rng, before, "the Moth wet arm draws NOTHING");
        assert!(
            out.shot.is_none() && out.sounds.is_empty(),
            "205 has no stinger arm (`:51341`'s family gate)"
        );
    }

    /// I2-2 review — the drift rows: `flag4` (176/231-235) and `num8`
    /// (205/173) must advance `ai[0]` on the C#'s gates; the Parrot (252,
    /// in neither set) never drifts.
    #[test]
    fn i2_2_the_review_hover_kinds_run_the_csharp_drift() {
        let w = ground();
        let far = |npc: &Npc| HoverTarget {
            center_x: npc.x + 400.0,
            center_y: npc.y + 400.0,
            top_y: npc.y + 400.0,
            valid: true,
        };
        // flag4: every tick.
        for (kind, params) in [
            (NpcKind::HornetFatty, HoverParams::HORNET_FATTY),
            (NpcKind::HornetHoney, HoverParams::HORNET_VARIANT),
            (NpcKind::HornetStingy, HoverParams::HORNET_VARIANT),
            (NpcKind::MossHornet, HoverParams::MOSS_HORNET),
        ] {
            let mut npc = Npc::new(kind, 100.0 * 16.0, 100.0 * 16.0, 1, 0.0);
            let target = far(&npc);
            hover_step(&mut npc, &w, target, params);
            assert_eq!(npc.ai[0], 1.0, "{kind:?} flag4 bob runs every tick");
        }
        // num8: >100 px only (205 and 173), no near-blend for 205.
        for (kind, params) in [
            (NpcKind::Moth, HoverParams::MOTH),
            (NpcKind::Crimera, HoverParams::CRIMERA),
        ] {
            let mut far_npc = Npc::new(kind, 100.0 * 16.0, 100.0 * 16.0, 1, 0.0);
            let target = far(&far_npc);
            hover_step(&mut far_npc, &w, target, params);
            assert_eq!(far_npc.ai[0], 1.0, "{kind:?} num8 bob past 100 px");
            let mut near_npc = Npc::new(kind, 100.0 * 16.0, 100.0 * 16.0, 1, 0.0);
            let (cx, cy) = near_npc.center();
            let near = HoverTarget {
                center_x: cx,
                center_y: cy,
                top_y: near_npc.y,
                valid: true,
            };
            hover_step(&mut near_npc, &w, near, params);
            assert_eq!(near_npc.ai[0], 0.0, "{kind:?} num8 bob gated at <100 px");
        }
        // The Parrot is in neither set.
        let mut parrot = Npc::new(NpcKind::Parrot, 100.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        let target = far(&parrot);
        hover_step(&mut parrot, &w, target, HoverParams::PARROT);
        assert_eq!(parrot.ai[0], 0.0, "the Parrot (252) never drifts");
    }

    /// I2-2 review — the `:51316` wet row (6/94/173/619) applies to the
    /// Crimera and the BloodSquid, and the Parrot (252, absent from
    /// `:51258`) never takes the tile bounce.
    #[test]
    fn i2_2_the_review_wet_rows_and_parrot_bounce() {
        let w = ground();
        let dctx = crate::npc::permissive_dust_ctx(&w);
        for (kind, params) in [
            (NpcKind::Crimera, HoverParams::CRIMERA),
            (NpcKind::BloodSquid, HoverParams::BLOOD_SQUID),
        ] {
            let mut npc = Npc::new(kind, 100.0 * 16.0, 100.0 * 16.0, 1, 0.0);
            npc.wet = true;
            npc.vy = 5.0;
            let mut rng = UnifiedRandom::new(3);
            let mut dust = tr_core::particles::DustPool::new();
            hover_dust_wet(&mut npc, &w, params, &mut rng, &mut dust, &dctx);
            assert!(
                (npc.vy - (5.0 * 0.95 - 0.3)).abs() < 1e-4,
                "{kind:?} wet lift (got {})",
                npc.vy
            );
        }
        // The bounce gate: Hornet (42) reflects, Parrot (252) does not.
        let bounce = |kind: NpcKind, params: HoverParams| {
            let mut npc = Npc::new(kind, 100.0 * 16.0, 100.0 * 16.0, 1, 0.0);
            npc.vx = 10.0;
            npc.old_vx = 10.0;
            npc.collide_x = true;
            npc.facing = 1;
            let (cx, cy) = npc.center();
            let target = HoverTarget {
                center_x: cx,
                center_y: cy,
                top_y: npc.y,
                valid: true,
            };
            hover_step(&mut npc, &w, target, params);
            npc.vx
        };
        assert!(bounce(NpcKind::Hornet, HoverParams::HORNET) < 0.0, "42 bounces");
        assert!(bounce(NpcKind::Parrot, HoverParams::PARROT) > 0.0, "252 does not bounce");
    }

    /// audit c9684 / c9693-c9695 — the Corruptor (94) preset rows
    /// (`NPC.cs:50915-50919` num 4.2 / num2 0.022, `:51044` flag4 drift every
    /// tick, `:51072` <150 near blend, `:51245` aim rotation, `:51258` 0.7
    /// bounce, `:51316` wet row, `:51297` Next(20)/type-18 dust,
    /// `:51512` dawn exemption) and the invalid-target default
    /// (`GetTargetData` default -> snapped (0,0) aim, no dead-flee).
    #[test]
    fn audit_c9684_corruptor_preset_and_invalid_target_aim() {
        let p = HoverParams::CORRUPTOR;
        assert_eq!((p.max_speed, p.accel), (4.2, 0.022));
        assert!(!p.surface_damped && !p.double_add && !p.no_tile_collide);
        assert_eq!(p.bounce, 0.7);
        assert!(matches!(p.rotation, HoverRotation::Aim));
        assert_eq!(p.drift, HoverDrift::Flag4Near);
        assert_eq!(p.wet, HoverWet::EaterOfSouls);
        assert_eq!(
            p.dust,
            Some(HoverDust { gate: 20, dust_type: 18, use_npc_scale: true, alpha: 75 })
        );
        assert!(p.dawn_exempt && !p.bob_drift && !p.close_boost && !p.hover_rise);
        // The every-tick flag4 drift + the <150 near blend for type 94.
        let w = ground();
        let mut n = Npc::new(NpcKind::Corruptor, 160.0, 160.0, 1, 0.0);
        let (cx, cy) = n.center();
        let near = HoverTarget {
            center_x: cx + 96.0,
            center_y: cy,
            top_y: n.y,
            valid: true,
        };
        hover_step(&mut n, &w, near, p);
        // aim = (4.2, 0); drift: ai[0] 1 -> vy += 0.023, vx -= 0.023; near
        // blend: vx += 4.2 * 0.007 = 0.0294; approach: vx += 0.022 -> 0.0284.
        assert_eq!(n.ai[0], 1.0, "flag4 drift runs every tick");
        assert!(
            (n.vx - (-0.023 + 4.2 * 0.007 + 0.022)).abs() < 1e-5,
            "near blend + approach vx {}",
            n.vx
        );
        // Invalid target: default centre (0,0) -> the snapped-origin aim
        // (-176, -176) normalized at 4.2, no dead-flee replacement.
        let mut m = Npc::new(NpcKind::Corruptor, 160.0, 160.0, 1, 0.0);
        let invalid = HoverTarget { center_x: 0.0, center_y: 0.0, top_y: 0.0, valid: false };
        hover_step(&mut m, &w, invalid, p);
        // vx: -0.023 (drift) then the approach toward -2.9696: -0.022 -> -0.045.
        assert!(
            (m.vx - (-0.045)).abs() < 1e-6,
            "invalid target aims at the snapped origin: {}",
            m.vx
        );
    }

    /// c1049 — `TownWeaponParams::attack_time` carries C# `num79`
    /// (`NPC.cs:55630`, the idle/cooldown base), NOT `NPCID.Sets.AttackTime`
    /// (`NPCID.cs:4851`): e.g. Dye Trader 207 is num79 = 12 (`:55655`) vs
    /// AttackTime[207] = 15, Tax Collector 441 is 9 (`:55663`) vs 15, Stylist
    /// 353 is 15 (`:55676`) vs 12, a town pet is 15 (`:55684`) vs -1.
    #[test]
    fn c1049_town_weapon_params_num79_is_not_attack_time() {
        assert_eq!(TownWeaponParams::DYE_TRADER.attack_time, 12);
        assert_eq!(crate::npc_ai_town::attack_time(207), 15);
        assert_eq!(TownWeaponParams::TAX_COLLECTOR.attack_time, 9);
        assert_eq!(crate::npc_ai_town::attack_time(441), 15);
        assert_eq!(TownWeaponParams::STYLIST.attack_time, 15);
        assert_eq!(crate::npc_ai_town::attack_time(353), 12);
        assert_eq!(TownWeaponParams::TOWN_PET.attack_time, 15);
        assert_eq!(crate::npc_ai_town::attack_time(637), -1);
    }

    /// A02-0010 / `NPC.cs:18209,18222,58266,58310` — the charge family's
    /// `LadderCtx.def_damage` is the POST-ScaleStats `defDamage`
    /// (`difficulty_damage`, None = the Classic row): the walk restore
    /// (`:58266`) and the ×1.5 charge write (`:58310`) start from it.
    #[test]
    fn a02_0010_ladder_def_damage_uses_the_scaled_npc_damage() {
        let w = ground();
        // ArmedZombie 430: Classic row 14 (`NPC.cs:8657`); Expert-scaled
        // defDamage 28 (`:18222/:18209`).
        let mut npc = Npc::new(NpcKind::ArmedZombie, 90.0 * 16.0, 118.0 * 16.0 - 40.0, 1, 0.0);
        npc.difficulty_damage = Some(28);
        npc.ai[2] = 0.0;
        let ran = run_ai3_ladder(&mut npc, &w, 60.0 * 16.0, 119.0 * 16.0, 0.4, false);
        assert!(ran.is_some(), "the charge family rides the ladder");
        assert_eq!(npc.damage_override, Some(28), "walk: damage = defDamage (:58266)");
        npc.ai[2] = 1.0;
        let _ = run_ai3_ladder(&mut npc, &w, 60.0 * 16.0, 119.0 * 16.0, 0.4, false);
        assert_eq!(npc.damage_override, Some(42), "(int)(28·1.5) (:58310)");
    }

    /// A02-0049 / `NPC.cs:93828-93850`, `:94075-94090` — `walker_integrate`
    /// picks `Collision_MoveWhileWet` when `wet` (shimmer 0.375 / honey 0.25 /
    /// lava & water 0.5) instead of the dry tail: the unclipped X moves at
    /// the slowed speed, the clipped Y keeps the unscaled clipped velocity and
    /// raises `collide_y`; `stamp_wet` resolves the latch before the move.
    #[test]
    fn a02_0049_walker_integrate_uses_move_while_wet() {
        use tr_core::tile::LiquidKind;
        let run = |liquid: Option<LiquidKind>| -> (f32, bool, bool, bool, bool) {
            let mut w = ground();
            if let Some(kind) = liquid {
                for tx in 88..93 {
                    let i = w.index(tx, 119);
                    w.tiles[i].liquid = 255;
                    w.tiles[i].set_liquid_kind(kind);
                }
            }
            let mut npc =
                Npc::new(NpcKind::Zombie, 90.0 * 16.0 - 9.0, 120.0 * 16.0 - 40.0, 1, 0.0);
            npc.on_ground = true;
            npc.vx = 2.0;
            let x0 = npc.x;
            walker_integrate(&mut npc, &w, WalkerParams::ZOMBIE, 0.4, 10.0);
            (npc.x - x0, npc.collide_x, npc.collide_y, npc.wet, npc.honey_wet || npc.shimmer_wet)
        };
        // Dry: full 2.0 px, no X clip.
        let (dx, cx, cy, wet, flavored) = run(None);
        assert!((dx - 2.0).abs() < 1e-4, "dry dx {dx}");
        assert!(!cx && cy && !wet && !flavored, "dry flags");
        // Water & lava: x0.5 (both `waterMovementSpeed`/`lavaMovementSpeed`).
        let (dx, _, cy, wet, flavored) = run(Some(LiquidKind::Water));
        assert!(wet && !flavored && cy, "water latch");
        assert!((dx - 1.0).abs() < 1e-4, "water dx {dx}");
        let (dx, _, _, wet, _) = run(Some(LiquidKind::Lava));
        assert!(wet, "lava is wet");
        assert!((dx - 2.0 * 0.5).abs() < 1e-4, "lava dx {dx}");
        // Honey: x0.25, honey latched.
        let (dx, _, cy, wet, flavored) = run(Some(LiquidKind::Honey));
        assert!(wet && flavored && cy, "honey latch");
        assert!((dx - 2.0 * 0.25).abs() < 1e-4, "honey dx {dx}");
        // Shimmer: x0.375, shimmer latched (wins over honey).
        let (dx, _, _, wet, flavored) = run(Some(LiquidKind::Shimmer));
        assert!(wet && flavored, "shimmer latch");
        assert!((dx - 2.0 * 0.375).abs() < 1e-4, "shimmer dx {dx}");
    }

    /// C0305 / `Main.cs:2899-2911` — the Journey enemy-difficulty override is
    /// part of `Main.expertMode`, so the AI_003 gates (Eater of Souls 6 accel,
    /// the 489 ladder row and the 586 re-hop) must read `npc_expert_mode`
    /// instead of `game_mode | FOR_THE_WORTHY`.
    #[test]
    fn a5_c0305_journey_override_drives_ai3_expert_gates() {
        let mut w = ground();
        w.game_mode = 3; // Journey
        w.difficulty_override = Some(2.0); // slider >= Expert
        assert_eq!(eos_world_pair(6, &w, 4.0, 0.02), (4.0, 0.035));
        w.difficulty_override = Some(1.0);
        assert_eq!(eos_world_pair(6, &w, 4.0, 0.02), (4.0, 0.02));
        // The ladder context carries the same truth.
        let mut npc = Npc::new(NpcKind::Zombie, 90.0 * 16.0, 118.0 * 16.0 - 40.0, 1, 0.0);
        let _ = run_ai3_ladder(&mut npc, &w, 60.0 * 16.0, 119.0 * 16.0, 0.4, false);
        let src = include_str!("npc_ai.rs");
        let stale = ["matches!(world.game_mode, 1", " | 2)"].concat();
        assert!(!src.contains(&stale), "stale expert gate");
        assert!(src.matches("crate::npc::npc_expert_mode(world)").count() >= 3);
    }
}

/// `AI_007_TownEntities`'s melee weapon presets (`NPC.cs:55628-55688`, the
/// `ai[0] == 15f` swing arm). The SINGLE source for the swing table: the live
/// arm `npc_ai_town.rs::town_attack_melee` consumes these consts.
///
/// The C# locals are `num80` (the swing damage, later scaled by
/// `GetAttackDamage_ForTownNPC((float)num80 * num2)`, `:55688`), `num81`
/// (the swing knockback), `num82`/`num83` (the swing's item width and
/// height, which `NPC.GetSwingStats` takes), `num79` (declared `:55630`,
/// the idle/cooldown base set at `:55655`/`:55663`/`:55676`/`:55684` and
/// used ONLY as the cooldown base at `:55750`
/// `ai[1] = num79 + Main.rand.Next(maxValue4)` and `:55752`
/// `num79 / 2 + Main.rand.Next(maxValue4)`) and `maxValue4` (the cooldown
/// roll width).
///
/// `num79` is NOT `NPCID.Sets.AttackTime[type]` (`NPCID.cs:4851`): that is
/// a separate table (207->15, 441->15, 353->12) read for the head-state
/// reset `:55632`, the swing length `:55693-55700` and the re-arm `:55725`
/// — ported separately as `npc_ai_town.rs::attack_time(net_id)`.
/// a04-s003-4: the pre-audit doc named num78/num79 for damage/knockback and
/// num80/num81 for the size — corrected; the Tax Collector's
/// `GivenName == "Andrew"` ×2 damage/knockback easter egg (`:55666-55670`)
/// lives in `town_attack_melee` (`npc_ai_town.rs`).
#[derive(Clone, Copy, Debug)]
pub struct TownWeaponParams {
    /// `num80` — the swing damage before the town-NPC damage bonus `num2`
    /// (combat books / boss-progression / hardMode additions,
    /// `NPC.cs:53612-53767`) applied via `GetAttackDamage_ForTownNPC` at
    /// `NPC.cs:55688`.
    pub damage: i32,
    /// `num81` — the swing knockback.
    pub knockback: f32,
    /// `num82` — the swing's item width (`GetSwingStats`'s `itemWidth`).
    pub width: i32,
    /// `num83` — the swing's item height (`GetSwingStats`'s `itemHeight`).
    pub height: i32,
    /// `num79` — the idle/cooldown base (`NPC.cs:55630`, values at
    /// `:55655`/`:55663`/`:55676`/`:55684`); NOT `NPCID.Sets.AttackTime`.
    /// The historical field name `attack_time` is kept for the cross-module
    /// reads (`npc_ai_town.rs::town_attack_melee`).
    pub attack_time: i32,
    /// `maxValue4` — the idle/cooldown roll width (`Next(maxValue4)`).
    pub cd_rand: i32,
}

impl TownWeaponParams {
    /// The Dye Trader's exotic scimitar (`NPC.cs:55651-55658`): the damage 11,
    /// the knockback 4.25 and the 32x32 scimitar, `num79` cooldown base 12
    /// (`:55655`) / `maxValue4` roll 6 (`:55656`).
    pub const DYE_TRADER: Self = Self {
        damage: 11,
        knockback: 4.25,
        width: 32,
        height: 32,
        attack_time: 12,
        cd_rand: 6,
    };
    /// The Tax Collector's cane (`NPC.cs:55659-55671`): the damage 9, the
    /// knockback 3.5 and the 28x28 cane, `num79` cooldown base 9 (`:55663`)
    /// / `maxValue4` roll 3 (`:55664`).
    pub const TAX_COLLECTOR: Self = Self {
        damage: 9,
        knockback: 3.5,
        width: 28,
        height: 28,
        attack_time: 9,
        cd_rand: 3,
    };
    /// The Stylist's scissors (`NPC.cs:55672-55679`): the damage 10, the
    /// knockback 5 and the 32x32 scissors, `num79` cooldown base 15
    /// (`:55676`) / `maxValue4` roll 8 (`:55677`).
    pub const STYLIST: Self = Self {
        damage: 10,
        knockback: 5.0,
        width: 32,
        height: 32,
        attack_time: 15,
        cd_rand: 8,
    };
    /// The town pets' shared row (`NPC.cs:55680-55687`): the damage 10, the
    /// knockback 3 and the 32x32 claw, `num79` cooldown base 15 (`:55684`) /
    /// `maxValue4` roll 8 (`:55685`).
    pub const TOWN_PET: Self = Self {
        damage: 10,
        knockback: 3.0,
        width: 32,
        height: 32,
        attack_time: 15,
        cd_rand: 8,
    };
}
