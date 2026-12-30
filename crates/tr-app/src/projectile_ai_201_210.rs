//! W4-d21 — projectile aiStyles 201-210, the missing machines (census:
//! `docs/research/26d-projectile-ai-201-210-census.md`). On `a725acb0` the
//! dispatch (`projectile.rs`'s `match data.ai_style`) carried ONLY 210
//! (`ai_yoyo_shot`, M4-PROJ-4b); 206 landed on the sibling a9 branch
//! (`8c4fded8`, `forbidden_minion_step` — verify-only here, NOT re-ported);
//! 207 is the C#'s EMPTY `AI_207_SnappingStone` (`Projectile.cs:38115-38118`)
//! and NO `SetDefaults` arm ever writes `aiStyle = 207` (the Snapping Stone
//! accessory's strike effects 1121/1131/1132 carry aiStyle 0 — the accessory
//! proc itself, `TryMakingSnappingStoneStrike` `:14283-14395`, is the
//! on-hit seam's follow-up, not an AI machine). This module ports the seven
//! MISSING styles: 201, 202, 203, 204, 205, 208, 209.
//!
//! C# sources read WHOLE (the golden rule):
//! - aiStyle 201: `AI_201_ThrownMelee` (`Projectile.cs:40623-40652`) + the
//!   `HandleMovement`-201 collision arm (`:19818-19822`: `ai[1] = 1`,
//!   velocity restored — the bounce-back that arms the fade) + the rows
//!   1082/1083 (`:10149-10168`).
//! - aiStyle 202: `AI_202_TorchGodHelper` (`:40581-40621`) + the 1084 row
//!   (`:10169-10178`) + `TorchID.Dust` (`ID/TorchID.cs:75-80`).
//! - aiStyle 203: `AI_203_StormLightning` (`:40308-40524`) +
//!   `AI_203_GetLightningColor`/`GetLightningColor` (`:40526-40548`) +
//!   `AI_203_TooFar` (`:40549-40553`) + `PackTargetIndex`/`UnpackTargetIndex`
//!   (`:40554-40579`) + `Colliding`'s 203 arm (`:15878-15892`) +
//!   `StormLightningCollisionCheck` (`:16134-16159`) + the `Kill()` bolt
//!   arms (`:71924-72008`) + the rows 1091/1117/1122 (`:10230-10240`,
//!   `:10483-10504`).
//! - aiStyle 204: `AI_204_Digtoise` (`:39117-39456`) + `DoPalAppearEffect`
//!   (`:39457-39492`) + the rows 1098/1123 (`:10296-10305`, `:10560-10569`)
//!   + `Collision.WalkDownSlope` is NOT this arm's (the 205's); the digtoise
//!   rides `correctSlopeCollision` (`:20468-20495`).
//! - aiStyle 205: `AI_205_RemoteControlCar` (`:38715-39116`) + the 1105 row
//!   (`:10349-10357`) + `Collision.WalkDownSlope` (`Collision.cs:1686-1789`)
//!   + `Tile.blockType` (`Tile.cs:202-214`) + the `Kill()` 1105 arm
//!   (`:72009-72062`).
//! - aiStyle 208: `AI_208_GlacierFangShot` (`:37518-37665`) + the 1115 row
//!   (`:10457-10468`) + `Colliding`'s 1115 arm (`:15410-15419`).
//! - aiStyle 209: `AI_209_ChlorophyteClaymoreBladeSlam` (`:70694-70703`) +
//!   the 1129 row (`:10636-10652`).
//!
//! RNG contract (the `UpdateProjectiles` stream, `Main.cs:17775-17777`):
//! every EXPLICIT `Main.rand` draw at the call sites stays, in the C#'s
//! order; the dust/gore BODIES are skipped (no draw layer wired here) and
//! the `Dust.NewDust*` internal rolls go with the dust pool (ANALYSIS
//! "Dust & gore", the `ai_style2`/`projectile_ai_misc` precedent). The
//! `Gore.NewGore` internal kicks DO stay — `Next(10, 31)` on Y first, then
//! `Next(-20, 21)` on X (`Gore.cs:1401-1402`, the G3 standard). Per style:
//! - 201: ONE `NextFloat` on the first tick (`:40627`, the random spin).
//! - 202: the 4-dust loop's per-dust `Next(3)` noGravity pick (`:40607`).
//! - 203: the acquire scans draw nothing; the windup/dust gates draw per
//!   the cited lines (kept inline in [`ai_storm_lightning`]).
//! - 204: the appear-effect dust loop draws nothing explicit (the
//!   `NextVector2Circular` pair per particle at `num3 >= 0.9`, `:39482-39490`);
//!   the dig dust's per-dust six `NewDust` internals then the explicit
//!   `Next(3)` scale pick (`:39362-39376`, c1902); the idle PalDigtoise /
//!   PalSummon cues and the dig Item199 cue ride `wants_sound` (c1901).
//! - 205: the jump toggle's `PlaySound(22)` cue + 2×six type-226 `NewDust`
//!   internals (`:38753-38764`, c1899; the live 205 arm is the
//!   `projectile_ai_rc_drone` rewrite), the drive dust's two
//!   `Next(num6)` gates + `NextVector2Circular` pairs (`:38239-38246`)
//!   plus, per taken puff, the six `NewDust` internals of the type-31
//!   `NewDustPerfect` body (`:38889`/`:38893`, `Dust.cs:177-197`),
//!   the landing dust's `NextFloat` gate + `NextVector2CircularEdge`
//!   plus, per taken puff, the six `NewDust` internals of the same
//!   type-31 `Dust.NewDustPerfect` body (`:39101`, a07-003).
//! - 208: the release jitter `NextVector2Circular(1,1)` (`:37583`), the
//!   release burst's 15×(`Next(2)` + `NextVector2Circular(4,2)` +
//!   `NextFloat`) (`:37600-37610`), the trail's `Next(num11)` gate +
//!   `NextVector2Circular(4,2)` (`:37646-37664`).
//! - 209: ZERO draws (the whole arm is the box resize + the counter).
//!
//! Movement is the dispatch's per-style seam, run AFTER the AI exactly as
//! the C# runs `HandleMovement` after `AI()` (`:17015`):
//! - 201/209: `tileCollide` gates the `kill_step` default (`:19849-19853`);
//!   the 201's own collision arm (`:19818-19822`) restores the velocity and
//!   arms the fade instead of killing.
//! - 202/203/208(fly)/209: `tileCollide = false` — the free integrate
//!   (`UpdatePosition` `:20454-20467`).
//! - 204/205: `correctSlopeCollision` — the `TileCollision` slide then the
//!   `UpdatePosition` slope pass (`:20468-20495`); the 205's AI moves the
//!   position itself (`WalkDownSlope` `:38416-38418`).
//!
//! Deliberate folds (ANALYSIS "The projectile aiStyles 201-210 (W4-d21)"):
//! - `gravDir == -1` (the 205's flipped-gravity input XOR, `:38098`): the
//!   port is upright-only (`gravDir = 1`), so `flag4` is false. CENSUS
//!   (fold 1): `Player.grav_dir` is NOT landed — only the `grav_control`
//!   buff-18 flag (`player.rs`); the i40 wings lane ported the flight
//!   budget, not the gravity flip. The fold stays until the flip lands.
//! - `player.petting` (the 204's state-5 joy, `:38508-38526`): UNFOLDED
//!   (W4-d21 fold 2) — the petting machine landed (`Player.pet_animal` /
//!   `update_petting_animal` / `PettingInfo`, the `TryPetting` right-click
//!   seam); the state-5 joy is LIVE.
//! - `Main.Difficulty >= Legendary` (the 203's `num3`/`num4`, `:40313-
//!   40314`): LIVE (c17782) — `npc::npc_difficulty` (the e25 row) picks
//!   32/0 on Master + For the Worthy, else 14/5.
//! - the `LightningGenerator` bolt paths + `MultiPointHitbox` (the 203's
//!   `Kill()` damage, `:70790-70840`): UNFOLDED (W4-d21 folds 3+4) — the
//!   census proved the generator is NOT render-only (the tile truncation
//!   re-centers the bolt and picks `localAI[0]`; the positions ARE the
//!   damage hitbox). Ported verbatim in `lightning_generator.rs`; the
//!   `CalcRotations` draw-angle tail stays the render-only skip.
//! - `SoundEngine.PlayTrackedLoopedSound` (the 205's engine loop,
//!   `:38904-38917`/`:38938-38951`): UNFOLDED (a07-rc-01-1) — the
//!   `localAI[0]`/`localAI[1]` engine state feeds
//!   [`engine_loop_envelope`], and the arm queues the tracked
//!   `EngineLoop{RCCar}` cue (`ProjTrackedCue`) the pool's tracked-sound
//!   layer owns; the C#'s `GetActiveSound(localAI[2])` handle dance folds
//!   into that layer.
//! - `Main.DroneCameraTracker.Track` (`:38125`), `CheckSectionsInCaseOwner
//!   IsWatching` (`:38460`), `RemoteClient.CheckSection`/`ActiveSections`
//!   (`:38497-38505`): MP/camera bookkeeping, no ported layer.
//! - `NetMessage.SendTileSquare`/`SendData` — the pool has no tile-square
//!   queue: AI_202 applies the local torch frame write only and does NOT
//!   set `net_update` (the slot dies on the same tick, c1898); the
//!   `Kill()` `SendData(29)` relays stay net-only.
//! - the dust/gore bodies, `Lighting.AddLight`, the `ParticleOrchestrator`
//!   requests — no ported layers; their EXPLICIT `Main.rand` gates stay.
//!
//! CODE-ONLY MODE (W4-d21): the witness tests at the bottom are WRITTEN NOT
//! RUN (no compiler invoked on this branch); verified by re-reading the
//! cited C# blocks and hand arithmetic.

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::World;

use crate::npc::Npc;
use crate::projectile::{
    move_towards, npc_center, remap, safe_normalize, wrap_angle, Projectile,
};

/// `AI_209_ChlorophyteClaymoreBladeSlam` (`Projectile.cs:70694-70703`) —
/// the Chlorophyte Claymore's blade slam (1129). The whole machine: the
/// box resize from `ai[1]`/`ai[2]` (the swing's reach the shoot path
/// stamps), the `ai[0]++` age and the >20 kill. ZERO `Main.rand` draws.
/// `tileCollide = false` (the row), so the dispatch's free integrate runs.
pub(crate) fn ai_claymore_blade_slam(p: &mut Projectile) {
    // `:70696-70697` — `width = (int)ai[1]`, `height = (int)ai[2]`.
    p.w = p.ai[1] as i32 as f32;
    p.h = p.ai[2] as i32 as f32;
    // `:70698` — the age counter.
    p.ai[0] += 1.0;
    // `:70699-70702` — the >20 kill (the port's death convention zeroes
    // time_left too, the `kill()` shape).
    if p.ai[0] > 20.0 {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
    }
}

/// `AI_201_ThrownMelee` (`Projectile.cs:40623-40652`) — the thrown melee
/// weapons (1082 Antlion Claw, 1083 Stylist scissors). The first-tick
/// random spin, the 15-tick straight flight then the 0.95 X drag + 0.4 Y
/// gravity; the `ai[1] == 1` return state (armed by the HandleMovement-201
/// collision, [`thrown_melee_collision`]) fades the weapon out.
/// ONE `NextFloat` on the first tick (`:40627`).
pub(crate) fn ai_thrown_melee(p: &mut Projectile, rng: &mut dyn DropRng) {
    // `:40625-40629` — the first-tick random rotation latch.
    if p.local_ai[0] == 0.0 {
        // `:40627` — `(float)((double)NextFloat() * Math.PI * 2.0)`: the
        // float is widened to double, multiplied by the double 2π, then
        // narrowed back (the C#'s own cast order).
        p.rot = (rng.next_float() as f64 * std::f64::consts::PI * 2.0) as f32;
        p.local_ai[0] = 1.0;
    }
    // `:40630-40643` — the flying state.
    if p.ai[1] == 0.0 {
        // `:40632` — `rotation += direction * 0.45`.
        p.rot += p.direction as f32 * 0.45;
        // `:40633-40641` — past 15 ticks the drag + gravity, else the count.
        if p.ai[0] > 15.0 {
            p.vel.x *= 0.95;
            p.vel.y += 0.4;
        } else {
            p.ai[0] += 1.0;
        }
        return;
    }
    // `:40644-40651` — the return state: no collision, no damage, the 0.6
    // velocity damp and the +7 alpha fade that kills at 255.
    p.tile_collide = false;
    p.damage = 0;
    p.vel *= 0.6;
    p.alpha += 7;
    if p.alpha >= 255 {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
    }
}

/// `HandleMovement`'s aiStyle-201 collision arm (`Projectile.cs:19818-19822`):
/// the move runs through `Collision.TileCollision` (`:17865`/`:17756`, the
/// shared [`crate::projectile_ai_91_100::handle_movement_slice`] slice with
/// `flag6 = true`, `:17492`) + the slope pass; on the flagged move `ai[1] = 1`
/// and the velocity is RESTORED to `lastVelocity` (the weapon bounces back,
/// then the AI's return state fades it).
pub(crate) fn thrown_melee_collision(p: &mut Projectile, world: &World) {
    let old_pos = p.pos; // A04-0005 — the `:17023` latch before HandleMovement
    if !p.tile_collide {
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        p.park_tail_switch(old_pos, false);
        return;
    }
    let last_velocity = p.vel;
    let (flag, wet_vel, hoik_ran) =
        crate::projectile_ai_91_100::handle_movement_slice(p, world, true);
    if flag {
        // `:19820-19821` — arm the return, restore the velocity.
        p.ai[1] = 1.0;
        p.vel = last_velocity;
    }
    // `UpdatePosition` (`:20454-20467`) integrates the post-arm velocity
    // (wet integrates `wetVelocity`, the boomerang precedent).
    p.pos += if p.wet {
        wet_vel.unwrap_or(p.vel)
    } else {
        p.vel
    };
    p.park_tail_switch(old_pos, hoik_ran);
}

/// `AI_202_TorchGodHelper` (`Projectile.cs:40581-40621`) — the Torch God's
/// favour helper (1084): flies to the torch tile `ai[1]`/`ai[2]`, snaps the
/// torch's frame to the favour style `ai[0]` on arrival and dies. The
/// 4-dust trail's `Dust.NewDust` internals + per-dust `Next(3)` noGravity pick
/// stay on the stream (`:40604-40610`, c17770); the Item8 cue queues through
/// `wants_sound` (c17769).
/// A04-0148 — the arrival `Kill()` at `:40595` runs `Kill_Inner` synchronously
/// (`:72115-72136`, the 1084 40-dust burst): the burst is emitted inline HERE
/// (`dust`/`dust_ctx`/`disco`), BEFORE the tail's 4-dust loop, and sets
/// `kill_dust_emitted` so the death hook skips the deferred 1084 snapshot for
/// this death (non-arrival 1084 deaths still drain through the death-dust lane).
/// The torch reframe also sends `NetMessage.SendTileSquare(owner, num, num2,
/// 1)` (`:40593`); the pool has no tile-square queue, so only the local
/// `frameY` write runs and `net_update` stays untouched (no false `27` sync).
/// `tileCollide = false` + `extraUpdates = 2` (the row) — the free integrate
/// runs per sub-step.
///
/// Compatibility wrapper: the live dispatch still calls this 6-arg form;
/// [`ai_torch_god_helper_owned`] is the `owner == Main.myPlayer` form.
pub(crate) fn ai_torch_god_helper(
    p: &mut Projectile,
    world: &mut World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    disco: [u8; 3],
) {
    ai_torch_god_helper_owned(p, world, rng, dust, dust_ctx, disco, 0);
}

/// C0406 — `owner == Main.myPlayer` (`:40590`) compares `p.owner` against
/// the local slot (`local_owner`), not the literal 0.
pub(crate) fn ai_torch_god_helper_owned(
    p: &mut Projectile,
    world: &mut World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    disco: [u8; 3],
    local_owner: u8,
) {
    // `:40583-40585` — the target torch tile → world coordinates (the
    // tile's centre, `Point.ToWorldCoordinates()` = `(x*16+8, y*16+8)`).
    let tx = p.ai[1] as i32;
    let ty = p.ai[2] as i32;
    let target = Vec2::new(tx as f32 * 16.0 + 8.0, ty as f32 * 16.0 + 8.0);
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    // `:40586-40595` — the arrival: snap, reframe the torch, kill.
    if target.distance(center) < 16.0 {
        p.pos = target - Vec2::new(p.w * 0.5, p.h * 0.5);
        p.vel = Vec2::ZERO;
        // `:40590-40594` — the owner-gated torch reframe
        // (tile type 4, the torch): `frameY = (short)(ai[0] * 22)` then
        // `NetMessage.SendTileSquare(owner, num, num2, 1)`. The projectile's
        // `netUpdate` is NOT touched and the slot is killed right after, so
        // the old `p.net_update = true` here was a false Sync producer; the
        // tile-square sync is net-only and the pool has no tile queue (c1898).
        if p.owner == local_owner && world.in_bounds(tx, ty) {
            if let Some(t) = world.tile_mut(tx, ty) {
                if t.active() && t.kind == 4 {
                    t.frame_y = (p.ai[0] * 22.0) as i16;
                }
            }
        }
        // `:40595` — `Kill()` (no return in the C# — the trail below runs
        // on the dead slot, a nothing-reads write, the flamethrower shape).
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        // A04-0148 / `Projectile.cs:40595` → `Kill_Inner` `:72115-72136`:
        // the 1084 burst (40× `Dust.NewDust(position, 4, 4, TorchID.Dust[(int)ai[0]],
        // 0, 0, 100)`, the per-dust `Next(3) != 0` noGravity pick, `velocity
        // *= 2.5`, the id-66 disco colour + noGravity) spends its draws
        // BEFORE the tail's 4-dust loop (`:40602-40620`).
        let kill_dust = TORCH_DUST[(p.ai[0] as usize).min(TORCH_DUST.len() - 1)];
        for _ in 0..40 {
            let idx = dust.new_dust(
                &mut crate::projectile_trail_dust::DustDraw(&mut *rng),
                dust_ctx,
                world,
                p.pos,
                4,
                4,
                kill_dust,
                0.0,
                0.0,
                100,
                tr_core::particles::Color::default(),
                1.0,
            );
            let no_gravity = rng.next_range(0, 3) != 0; // `:72124`
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                if no_gravity {
                    d.no_gravity = true;
                }
                d.velocity *= 2.5;
                if kill_dust == 66 {
                    d.color = tr_core::particles::Color::new(disco[0], disco[1], disco[2], 255);
                    d.no_gravity = true;
                }
            }
        }
        // A04-0147's death-hook flag: the deferred 1084 snapshot must not
        // drain this death's burst a second time (reset per spawn/type set).
        p.kill_dust_emitted = true;
    }
    // `:40597-40601` — the one-shot Item8 cue latch.
    if p.local_ai[0] == 0.0 {
        p.local_ai[0] = 1.0;
        let c = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        p.wants_sound = Some((2, 8, c.x, c.y, 0.0, 1.0));
    }
    // `:40602-40620` — the 4-dust trail: `TorchID.Dust[ai[0]]` picks the
    // dust type; each `Dust.NewDust(position + velocity / 4 * num5, 4, 4,
    // num3, 0, 0, 100)` (C0405) passes the pool's guards/cull/pressure,
    // spends its six internals + per-type tweak, then the unconditional
    // `Next(3)` noGravity pick and the post-writes (velocity *= 0.3,
    // scale *= 1.1, noLightEmittance/fullBright, the type-66 disco colour).
    let dust_type = TORCH_DUST[(p.ai[0] as usize).min(TORCH_DUST.len() - 1)];
    let num4 = 4.0f32;
    let vel = p.vel;
    let base = p.pos;
    for num5 in 0..4 {
        let idx = dust.new_dust(
            &mut crate::projectile_trail_dust::DustDraw(&mut *rng),
            dust_ctx,
            world,
            base + vel / num4 * num5 as f32,
            4,
            4,
            dust_type,
            0.0,
            0.0,
            100,
            tr_core::particles::Color::default(),
            1.0,
        );
        let no_gravity = rng.next_range(0, 3) != 0; // `:40607`
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            if no_gravity {
                d.no_gravity = true;
            }
            d.velocity *= 0.3;
            d.scale *= 1.1;
            d.no_light_emittance = true;
            d.full_bright = true;
            if dust_type == 66 {
                d.color = tr_core::particles::Color::new(disco[0], disco[1], disco[2], 255);
                d.no_gravity = true;
            }
        }
    }
}

/// `TorchID.Dust` (`ID/TorchID.cs:75-80`) — the 24 torch styles' dust ids.
pub(crate) const TORCH_DUST: [i32; 24] = [
    6, 59, 60, 61, 62, 63, 64, 65, 75, 135, 158, 169, 156, 234, 66, 242, 293, 294, 295, 296, 297,
    298, 307, 310,
];

/// `AI_207_SnappingStone` (`Projectile.cs:38115-38118`) — the C# body is
/// EMPTY and no `SetDefaults` arm writes aiStyle 207 (the Snapping Stone
/// accessory's strike effects carry aiStyle 0). The dispatch arm is the
/// faithful no-op; this function documents the census verdict so a future
/// row cannot silently mis-route. ZERO draws, ZERO state.
pub(crate) fn ai_snapping_stone(_p: &mut Projectile) {
    // `:38115-38118` — `{ }`.
}

/// `AI_208_GlacierFangShot` (`Projectile.cs:37518-37666`) — the Glacier
/// Fang's shot (1115): a held-channel charge (the `ai[1] == 0` state) that
/// hangs off the owner's hand and aims at the cursor, then a release
/// (`ai[1] = 1`) that scales the damage/knockback/penetration by the charge
/// and flies with a charge-scaled gravity. The owner reads ride the mutable
/// player channel (the `ai_last_prism`/`charged_blaster_step` seam); the aim
/// is the latched `channel_target` (the port's `Main.MouseWorld` stand-in).
///
/// RNG: the release jitter `NextVector2Circular(1,1)` (`:36968`, two
/// floats), the release burst's 15×(`Next(2)` + taken-branch
/// `NextVector2Circular(4,2)` pair + `NextFloat`) (`:36984-36994`), the
/// trail's per-tick `Next(num11)` gate + taken-branch
/// `NextVector2Circular(4,2)` pair (`:37030-37048`). The dust bodies are the
/// skip; the explicit gates stay.
///
/// Compatibility wrapper for the 5-arg dispatch call (uses `local_owner = 0`);
/// [`ai_glacier_fang_shot_pre_owned`] is the `owner == Main.myPlayer` form.
pub(crate) fn ai_glacier_fang_shot_pre(
    p: &mut Projectile,
    who_am_i: usize,
    owner: Option<(f32, f32)>,
    player: Option<&mut crate::player::Player>,
    rng: &mut dyn DropRng,
) -> (Option<i32>, bool, bool, bool) {
    ai_glacier_fang_shot_pre_owned(p, who_am_i, owner, player, rng, 0)
}

/// C0406 — `owner == Main.myPlayer` compares against `local_owner` at the
/// aim refresh (`:37535`), the full-charge channel drop (`:37566`) and the
/// release damage scale (`:37584`).
pub(crate) fn ai_glacier_fang_shot_pre_owned(
    p: &mut Projectile,
    who_am_i: usize,
    owner: Option<(f32, f32)>,
    mut player: Option<&mut crate::player::Player>,
    rng: &mut dyn DropRng,
    local_owner: u8,
) -> (Option<i32>, bool, bool, bool) {
    // `:37594` — the release-state `Damage()`: C# calls it inside the
    // `ai[1] != 1` transition, ahead of `Update`'s per-sub-step `Damage()`
    // (`:17089`). It runs between this pre-phase and
    // [`ai_glacier_fang_shot_post`] (the dispatch owns the NPC slice), ahead
    // of the CanHit kill and the release burst/trail dust draws (c17775).
    let mut release_damage = false;
    // `:36948` — `SetDummyItemTime(slowMagicUseTime)` every charge tick. The
    // pool cannot write the App's swing/item timers from here, so the value
    // rides the return (the dispatch forwards it through the golf
    // `PlayerWrites` queue); `None` outside the charge state.
    let mut dummy_item_time: Option<i32> = None;
    let channel = player.as_deref().is_some_and(|pl| pl.channel);
    let mut just_released = false;
    let release_branch;
    // `:36907-36955` — the charge state.
    if channel && p.ai[1] == 0.0 {
        release_branch = false;
        let num2 = std::f32::consts::FRAC_PI_2;
        // `:36910-36914` — the hand anchor + the position snap.
        let vector = match player.as_deref() {
            Some(pl) => {
                let (mx, my) = pl.mounted_center();
                let mc = Vec2::new(mx, my);
                pl.rotated_relative_point(mc, 0)
            }
            None => owner.map(|(x, y)| Vec2::new(x, y)).unwrap_or(Vec2::ZERO),
        };
        // `GetSlowMagicUseTime(10)` (`Player.cs:47512-47519`): 25 while the
        // slow cast is armed, else 10.
        let slow_magic_use_time = match player.as_deref() {
            Some(pl) if pl.slow_magic_use => {
                (crate::regen::SLOW_MAGIC_MULTIPLIER * 10.0) as i32
            }
            _ => 10,
        };
        let num3 = 0.0f32;
        p.pos = vector - Vec2::new(p.w * 0.5, p.h * 0.5);
        // `:37530` — `velocity.ToRotation()`: double Atan2 narrowed to f32
        // (`orchestrator_dust::to_rotation`, Utils.cs:1655-1658, c17802).
        p.rot = crate::orchestrator_dust::to_rotation(p.vel) + num2;
        p.direction = if p.vel.x >= 0.0 { 1 } else { -1 };
        p.sprite_direction = p.direction;
        p.time_left = 300;
        p.tile_collide = false;
        // `:36920-36935` — the owner-gated aim refresh (every 3rd charge
        // tick): the cursor direction at the charge-scaled speed.
        let no_items = player.as_deref().is_some_and(|pl| pl.no_items);
        let cced = player.as_deref().is_some_and(|pl| pl.cced());
        if p.owner == local_owner && channel && !no_items && !cced && (p.ai[0] as i32) % 3 == 0 {
            let num4 = remap(p.ai[0], 0.0, 60.0, 4.0, 15.0);
            let target = player
                .as_deref()
                .map(|pl| pl.channel_target)
                .unwrap_or(Vec2::ZERO);
            let mut vec = target - vector;
            vec = safe_normalize(vec);
            if vec.is_nan() || vec == Vec2::ZERO {
                let dir = player.as_deref().map_or(1, |pl| pl.facing);
                vec = Vec2::new(dir as f32, 0.0);
            }
            vec *= num4;
            if vec.x != p.vel.x || vec.y != p.vel.y {
                p.net_update = true;
            }
            p.vel = vec;
        }
        // `:36936` — the hang offset: back along the velocity then out along
        // its heading by `34 + ai[0]/10`.
        let heading = if p.vel == Vec2::ZERO || p.vel.is_nan() {
            Vec2::new(0.0, 1.0)
        } else {
            p.vel.normalize()
        };
        p.pos += -p.vel + heading * (34.0 + p.ai[0] / 10.0);
        // `:36937-36945` — the every-20-tick charge cue + the mana pay
        // (<=60). The GlacierFang_Charging cue queues through `wants_sound`
        // (`:37555`, c17773); the pay rides check_mana.
        if (p.ai[0] as i32) % 20 == 0 && p.sound_delay == 0 && p.ai[0] != 0.0 {
            p.sound_delay = 2;
            let c = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            p.wants_sound = Some((2, 210, c.x, c.y, 0.0, 1.0));
            if (p.ai[0] as i32) <= 60 {
                if let Some(pl) = player.as_deref_mut() {
                    let mana = crate::registry::item(pl.channel_item).map_or(0, |it| it.mana);
                    // `Player.cs:53237-53270`: a short pay with the Mana
                    // Flower runs `QuickMana()` FIRST (`:53253`) and pays from
                    // the refilled bar; the pool keeps the remaining mana and
                    // parks the pass-tail drink intent (the Medusa Head / Last
                    // Prism lane — `world_sim/projectiles.rs` re-runs the full
                    // `check_mana_with_flower_on`), c19576.
                    let scaled = (mana as f32 * pl.mana_cost) as i32;
                    if pl.mana < scaled && pl.mana_flower {
                        pl.slow_magic_use = false; // `:53239`
                        p.wants_prism_flower_drink = Some(mana);
                    } else {
                        let _ = crate::regen::check_mana(
                            &mut pl.mana,
                            &mut pl.slow_magic_use,
                            mana,
                            pl.mana_cost,
                            true,
                        );
                    }
                }
            }
        }
        // `:36946-36949` — the owner writes: ChangeDir, heldProj,
        // SetDummyItemTime, itemRotation.
        if let Some(pl) = player.as_deref_mut() {
            pl.facing = p.direction;
            pl.held_proj = who_am_i as i32;
            // `:37564` — `(float)Math.Atan2(velocity.Y * direction,
            // velocity.X * direction)`: double Atan2 narrowed to f32 (c17802).
            pl.item_rotation = wrap_angle(
                crate::orchestrator_dust::to_rotation(p.vel * p.direction as f32) + num3,
            );
        }
        // `:36948` — `SetDummyItemTime(slowMagicUseTime)`: the value rides
        // the return so the dispatch applies it via the golf `PlayerWrites`
        // write-back (the App owns `swing`/`item_time`). This re-arms the
        // channel's use animation (`itemAnimation = itemTime = frames`).
        dummy_item_time = Some(slow_magic_use_time);
        // `:36950` — `ai[0] += GetSlowMagicUseRate()` (0.4 slow, else 1).
        let rate = match player.as_deref() {
            Some(pl) if pl.slow_magic_use => 1.0 / crate::regen::SLOW_MAGIC_MULTIPLIER,
            _ => 1.0,
        };
        p.ai[0] += rate;
        // `:36951-36954` — full charge drops the channel (owner only).
        if p.ai[0] >= 60.0 && p.owner == local_owner {
            if let Some(pl) = player.as_deref_mut() {
                pl.channel = false;
            }
        }
    } else {
        // `:36956-37008` — the release state: the transition up to the
        // `Damage()` point (`:37594`); the CanHit kill, the 15-dust burst and
        // the flight updates follow in [`ai_glacier_fang_shot_post`].
        release_branch = true;
        if p.ai[1] != 1.0 {
            just_released = true;
            p.ai[1] = 1.0;
            let c = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            // `:37576` — `PlaySound(SoundID.GlacierFang_Muzzle, Center, 0.2f)`:
            // 0.2 is the pitch offset (`SoundEngine.cs:88`), volume 1 (c17773).
            p.wants_sound = Some((2, 201, c.x, c.y, 0.2, 1.0));
            p.net_update = true;
            // `:36963-36968` — the charge fraction + the release jitter.
            let mut num5 = remap(p.ai[0], 0.0, 60.0, 0.0, 1.0);
            if p.ai[0] < 10.0 {
                num5 = 0.0;
            }
            // `NextVector2Circular(1,1)` — two floats (the unit angle + the
            // radius, `Utils.cs:1266-1269`).
            let jitter = next_vector2_circular(rng, 1.0, 1.0);
            p.vel += jitter * (1.0 - num5);
            // `:37584-37594` — the owner-gated damage/knockback/penetrate
            // scale + `Damage()` (`:37594`). The pool arm runs the extra
            // damage once (the release latch), in addition to `Update`'s
            // per-sub-step `Damage()` at `:17089`.
            if p.owner == local_owner {
                let num6 = remap(num5, 0.0, 1.0, 1.0, 3.0) as i32;
                p.damage = (p.damage as f32 * remap(num5, 0.0, 1.0, 1.0, 4.0)) as i32;
                p.knock_back *= remap(num5, 0.0, 1.0, 1.0, 4.0);
                p.max_penetrate = num6;
                p.penetrate = num6;
                release_damage = true;
            }
        }
    }
    (dummy_item_time, release_damage, just_released, release_branch)
}
/// The post-`Damage()` half of `AI_208_GlacierFangShot`
/// (`Projectile.cs:37596-37666`), run after the dispatch's boxed `Damage()`
/// call so the damage walk's crit/DamageVar draws stay ahead of the burst and
/// trail dust draws (c17775/c17776). `num` is the pre-increment `ai[0]`
/// snapshot the charge-tick trail gate reads (`:37641`).
/// A04-0149 — the `CanHit` `Kill()` at `:37598` runs `Kill_Inner` synchronously
/// (`:77084-77098`, the 1115 dust burst): the burst is emitted inline HERE
/// (`dust`/`dust_ctx`), BEFORE the 15-dust release burst (`:37600-37610`) and
/// the trail, and sets `kill_dust_emitted` so the death hook skips the
/// deferred 1115 snapshot for this death only (other 1115 deaths still drain
/// through the death-dust lane).
#[allow(clippy::too_many_arguments)]
pub(crate) fn ai_glacier_fang_shot_post(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    num: f32,
    just_released: bool,
    release_branch: bool,
    player_center: Vec2,
) {
    if release_branch {
        if just_released {
            // `:37596-37599` — the blocked line to the owner kills the shot.
            let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            if !crate::projectile::can_hit(
                world,
                player_center.x,
                player_center.y,
                0.0,
                0.0,
                center.x,
                center.y,
                0.0,
                0.0,
            ) {
                p.kill_time_left = p.time_left;
                p.active = false;
                p.time_left = 0;
                // A04-0149 / `Projectile.cs:37598` → `Kill_Inner`
                // `:77084-77098`: `num717 = Remap(ai[0], 0, 60, 0, 1)`,
                // `num718 = 10 + (int)(20 * num717)`, each dust-197
                // `Dust.NewDust(position, width, height, 197)` then
                // `velocity *= 1 + num717 * 2`, `velocity += vel * NextFloat()
                // * num717`, noGravity. Spends its draws ahead of the
                // release burst below.
                let t = remap(p.ai[0], 0.0, 60.0, 0.0, 1.0);
                let count = 10 + (20.0 * t) as i32;
                for _ in 0..count {
                    let idx = dust.new_dust(
                        &mut crate::projectile_trail_dust::DustDraw(&mut *rng),
                        dust_ctx,
                        world,
                        p.pos,
                        p.w as i32,
                        p.h as i32,
                        197,
                        0.0,
                        0.0,
                        0,
                        tr_core::particles::Color::default(),
                        1.0,
                    );
                    let roll = rng.next_float();
                    if let Some(d) = dust.slots_mut().get_mut(idx) {
                        d.velocity *= 1.0 + t * 2.0;
                        d.velocity += p.vel * roll * t;
                        d.no_gravity = true;
                    }
                }
                // A04-0147's death-hook flag: skip the deferred 1115 snapshot
                // for this inline death (reset per spawn/type set).
                p.kill_dust_emitted = true;
            }
            // `:37600-37610` — the 15-dust release burst: each rolls
            // `Next(2)`; the taken branch spawns a type-197
            // `Dust.NewDust(position, width, height, 197)` (six internals,
            // c17772) then rolls the `NextVector2Circular(4,2)` pair + one
            // `NextFloat` (the velocity blend).
            for _ in 0..15 {
                if rng.next_range(0, 2) == 0 {
                    new_dust_direct_draws(rng, 197, p.w as i32, p.h as i32);
                    let _ = next_vector2_circular(rng, 4.0, 2.0);
                    let _ = rng.next_float();
                }
            }
        }
        // `:37612-37623` — the flight: extraUpdates 1 (2 past full charge),
        // tileCollide on, the charge-scaled gravity + the 16 clamp.
        p.extra_updates = 1;
        if p.ai[0] >= 60.0 {
            p.extra_updates = 2;
        }
        p.tile_collide = true;
        let num8 = remap(p.ai[0], 0.0, 45.0, 0.15, 0.025);
        p.vel.y += num8;
        if p.vel.y > 16.0 {
            p.vel.y = 16.0;
        }
    }
    // `:37009-37021` (`:37625-37638`) — the frame ladder + the scale/rotation tail.
    if p.ai[0] >= 20.0 {
        p.frame = 1;
    }
    if p.ai[0] >= 40.0 {
        p.frame = 2;
    }
    p.scale = 1.0;
    // `:37637` — `velocity.ToRotation() + (float)Math.PI / 2f`: double Atan2
    // narrowed to f32 (c17802).
    p.rot = crate::orchestrator_dust::to_rotation(p.vel) + std::f32::consts::FRAC_PI_2;
    // `:37022` (`:37638`) — the light cast is the skip.
    // `:37023-37048` (`:37639-37664`) — the trail dust: the charge-tick gate
    // widens the count to 20 / the odds to 1; each dust rolls `Next(num11)`;
    // the taken branch spawns a type-197 `Dust.NewDust(position, width,
    // height, 197)` (six internals, c17772) and then, while charging, rolls
    // the `NextVector2Circular(4,2)` pair.
    let (mut num10, mut num11) = (1, 3);
    if (num as i32) != (p.ai[0] as i32)
        && (p.ai[0] as i32) % 20 == 0
        && p.ai[1] == 0.0
        && p.ai[0] < 50.0
    {
        num10 = 20;
        num11 = 1;
    }
    for _ in 0..num10 {
        if rng.next_range(0, num11) != 0 {
            continue;
        }
        new_dust_direct_draws(rng, 197, p.w as i32, p.h as i32);
        if p.ai[1] == 0.0 {
            let _ = next_vector2_circular(rng, 4.0, 2.0);
        }
    }
}

/// `Utils.NextVector2Circular(hw, hh)` (`Utils.cs:1293-1296`):
/// `NextVector2Unit() * (hw, hh) * NextFloat()` — the unit-angle float
/// (`:1288-1291`, one `NextFloat` → `rotationRange * NextFloat()` →
/// `ToRotationVector2`) then the radius float. TWO draws, in order.
/// `ToRotationVector2` (`Utils.cs:1733-1736`) is
/// `new Vector2((float)Math.Cos(f), (float)Math.Sin(f))`: double-precision
/// trig narrowed to f32 (c1903/a07-043).
fn next_vector2_circular(rng: &mut dyn DropRng, hw: f32, hh: f32) -> Vec2 {
    let angle = std::f32::consts::TAU * rng.next_float();
    let unit = Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32);
    unit * Vec2::new(hw, hh) * rng.next_float()
}

/// C0407 — `ParticleOrchestrator.Spawn_StormLightningWindup`
/// (`ParticleOrchestrator.cs:975-1024`) draw-only replay: phase `NextFloat`
/// (`:977`), `num2 = Next(1, 3)` (`:978`), then `num2` iterations of
/// `Next(7, 11)` (`:990`), `NextFloatDirection` (`:991`), `NextFloat` (`:992`),
/// `NextVector2Circular(6, 6)` (two floats, `:993`) and `Next(3)` (`:1006`).
fn storm_lightning_windup_draws(rng: &mut dyn DropRng) {
    let _phase = rng.next_float(); // `:977`
    let num2 = rng.next_range(1, 3); // `:978`
    for _ in 0..num2 {
        let _num6 = rng.next_range(7, 11); // `:990`
        let _f = rng.next_float_direction(); // `:991`
        let _num7 = rng.next_float(); // `:992`
        let _vector = next_vector2_circular(rng, 6.0, 6.0); // `:993`
        let _flip = rng.next_max(3); // `:1006`
    }
}

/// `Projectile.GetLightningColor(type)` (`Projectile.cs:40531-40548`) — the
/// storm-lightning family's colour: 1117 blue (60,120,255), 1122 red
/// (255,60,60), 1091 green (80,220,80) ONLY under both lightning micro-seeds
/// (`moreLightning && noLightning`), else the default teal (80,220,220).
/// The colour feeds the skipped light/dust/particles; the port keeps the
/// helper for the census + the future draw seam.
pub(crate) fn get_lightning_color(kind: u16, more_lightning: bool, no_lightning: bool) -> [u8; 3] {
    match kind {
        1117 => [60, 120, 255],
        1122 => [255, 60, 60],
        1091 if more_lightning && no_lightning => [80, 220, 80],
        _ => [80, 220, 220],
    }
}

/// `AI_203_TooFar` (`Projectile.cs:40549-40553`): the target's centre is
/// more than 600 px from the bolt's centre.
fn storm_lightning_too_far(center: Vec2, target_center: Vec2) -> bool {
    center.distance(target_center) > 600.0
}

/// `Projectile.PackTargetIndex` (`Projectile.cs:40554-40566`): the NPC target
/// rides as-is, the player index as `-2 - playerIndex`, none as -1. The C#'s
/// value is `NPC.whoAmI` (the fixed array slot); the port stores the stable
/// [`Npc::uid`] instead — its NPC vec compacts, so the Vec index is not a
/// stable identity (`npc.rs:4784-4788`).
fn pack_target_index(npc_index: i32, player_index: i32) -> f32 {
    if npc_index != -1 {
        return npc_index as f32;
    }
    if player_index != -1 {
        return (-2 - player_index) as f32;
    }
    -1.0
}

/// `Projectile.UnpackTargetIndex` (`Projectile.cs:40567-40580`): `ai[0] >= 0`
/// is an NPC uid (the C#'s `whoAmI`), `<= -2` is `-ai[0] - 2` as a player
/// index, else none.
fn unpack_target_index(ai_value: f32) -> (i32, i32) {
    let mut npc_index = -1;
    let mut player_index = -1;
    if ai_value >= 0.0 {
        npc_index = ai_value as i32;
    }
    if ai_value <= -2.0 {
        player_index = -(ai_value as i32) - 2;
    }
    (npc_index, player_index)
}

/// `AI_203_StormLightning` (`Projectile.cs:40308-40525`) — the storm
/// lightning (1091 trap, 1117 Lightning Strike weapon, 1122 Arc Surge).
/// The bolt locks a target (NPC or player) packed in `ai[0]`, flies its
/// centre toward the target at 32 px/tick and dies at the age cap (240, or
/// 30 for the 1117). The acquire scans, the validity re-checks and the
/// MoveTowards are the state; the windup/dust/particle gates' explicit
/// `Main.rand` draws stay (the bodies are the skip).
///
/// The single-player port maps `Main.player[0]` to the local player; the
/// 255-player scan folds to that one slot (the empress precedent). The
/// `Kill()` bolt-path damage (`:71924-72008`) rides the pool's death hook
/// ([`storm_lightning_kill`]) — the `LightningGenerator`/`MultiPointHitbox`
/// are ported for real (W4-d21 folds 3+4, `lightning_generator.rs`).
///
/// Compatibility wrapper for the 6-arg dispatch call (uses `local_owner = 0`);
/// [`ai_storm_lightning_owned`] is the `owner == Main.myPlayer` form.
pub(crate) fn ai_storm_lightning(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    player: Option<&crate::player::Player>,
    mouse_world: Option<Vec2>,
    rng: &mut dyn DropRng,
) -> StormLightningKill {
    ai_storm_lightning_owned(p, world, npcs, player, mouse_world, rng, 0)
}

/// C0406 — the 1117 no-target cursor steer (`owner == Main.myPlayer`,
/// `:40409-40422`) compares against `local_owner`, not the literal 0.
pub(crate) fn ai_storm_lightning_owned(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    player: Option<&crate::player::Player>,
    mouse_world: Option<Vec2>,
    rng: &mut dyn DropRng,
    local_owner: u8,
) -> StormLightningKill {
    // `:40310-40320` — the per-kind constants.
    // `Main.Difficulty < Legendary` (`:40313-40314`): 14 / 5 below
    // Legendary, 32 / 0 on Master + For the Worthy (`npc::npc_difficulty`).
    // `flag` (the 1117's chaseable-only gate) is `p.kind == 1117`.
    let (mut num, mut num2) = (240.0f32, 32.0f32);
    let legendary = crate::npc::npc_difficulty(world) >= crate::npc_scaling::LEGENDARY;
    let num3 = if legendary { 32.0f32 } else { 14.0f32 };
    let num4 = if legendary { 0.0f32 } else { 5.0f32 };
    if p.kind == 1117 {
        num = 30.0;
        num2 = 12.0;
    }
    let flag = p.kind == 1117;
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    // `:40321-40343` — unpack + re-validate the locked target.
    let (mut npc_index, mut player_index) = unpack_target_index(p.ai[0]);
    let had_target = npc_index != -1 || player_index != -1;
    if npc_index != -1 {
        // The packed value is `NPC.whoAmI`; the port stores the stable
        // `Npc::uid` (the vec compacts, so a raw index re-targets after a
        // despawn). `nPC.active` is the port's `hp > 0` proxy (`Npc` has no
        // `active` field — `npc.rs:4784-4788`).
        let valid = npcs
            .iter()
            .find(|n| n.uid as i32 == npc_index)
            .is_some_and(|n| {
                n.hp > 0 && !n.dont_take_damage && !storm_lightning_too_far(center, npc_center(n))
            });
        if !valid {
            npc_index = -1;
        }
    }
    if player_index != -1 {
        // The single-player fold: only index 0 maps to the local player.
        // `player2.active` is implied by the `Some` slot (the absent player
        // is `None`); `!dead` is the C#'s second conjunct (`:40334`).
        let valid = player_index == 0
            && player.is_some_and(|pl| {
                !pl.dead
                    && !storm_lightning_too_far(center, Vec2::from(pl.center()))
                    && pl.dash_delay >= 0
            });
        if !valid {
            player_index = -1;
        }
    }
    if had_target && npc_index == -1 && player_index == -1 {
        // `:40339-40343` — `Kill(); return;`: the dispatch runs the kill hook
        // synchronously and skips the tail (c17786).
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return StormLightningKill::TargetLost;
    }
    // `:40345-40393` — the acquire scan (no lock yet).
    if npc_index == -1 && player_index == -1 {
        // `:40347-40360` — the first NPC within num2 of the bolt's centre
        // (the hitbox-closest-point distance), chaseable for the 1117. The
        // lock is the stable `uid`, not the (compacting) vec index.
        let mut found = false;
        for n in npcs.iter() {
            if found {
                break;
            }
            if n.hp <= 0 || n.dont_take_damage {
                continue;
            }
            let (nw, nh) = n.size();
            // `Entity.Hitbox` (`Entity.cs:171-176`) truncates the origin
            // (`(int)position.X/Y`), c17783.
            let closest = closest_point_in_rect(
                center,
                Vec2::new(n.x as i32 as f32, n.y as i32 as f32),
                nw,
                nh,
            );
            if center.distance(closest) > num2 {
                continue;
            }
            if flag && !n.can_be_chased_by() {
                continue;
            }
            found = true;
            npc_index = n.uid as i32;
        }
        // `:40361-40387` — the player scan (not the 1117): the first live
        // player within num3, gated by the localAI[2] skip counter.
        let flag2 = p.kind != 1117;
        let flag3 = p.local_ai[2] >= num4;
        if flag2 && !found {
            if let Some(pl) = player {
                if !pl.dead {
                    let pc = Vec2::from(pl.center());
                    let closest = closest_point_in_rect(
                        center,
                        // `Entity.Hitbox` (`Entity.cs:171-176`) truncates the
                        // origin (`(int)position.X/Y`), c17783.
                        Vec2::new(pl.x as i32 as f32, pl.y as i32 as f32),
                        crate::player::WIDTH,
                        pl.height,
                    );
                    if center.distance(closest) <= num3 {
                        if !flag3 {
                            p.local_ai[2] += 1.0;
                        } else {
                            player_index = 0;
                            found = true;
                        }
                    }
                }
            }
        }
        if found {
            p.ai[0] = pack_target_index(npc_index, player_index);
            p.net_update = true;
        }
    }
    // `:40394-40405` — the target centre/velocity the MoveTowards seeks.
    let mut target_center = center;
    if npc_index != -1 {
        if let Some(n) = npcs.iter().find(|n| n.uid as i32 == npc_index) {
            target_center = npc_center(n);
        }
    }
    if player_index != -1 {
        if let Some(pl) = player {
            target_center = Vec2::from(pl.center());
        }
    }
    // `:40407-40440` — the 1117's no-target cursor steer (owner only): the
    // velocity points at the live cursor (`Main.MouseWorld`), clamped to 16,
    // zeroed into a solid tile (c17784: `Player.channel_target` stays ZERO for
    // the non-channel Lightning Strike). The centre dust pair (NewDustPerfect(Center, 306) + CloneDust)
    // runs for every owner: six NewDust internals each (`Dust.cs:57,160-197,276`).
    if p.kind == 1117 && npc_index == -1 && player_index == -1 {
        if p.owner == local_owner {
            if let Some(mouse) = mouse_world {
                let mut v = mouse - center;
                if v.length() > 16.0 {
                    v *= 16.0 / v.length();
                }
                let probe = center + v;
                let (tx, ty) = tile_of(probe);
                if solid_tile_no_platforms(world, tx, ty) {
                    v = Vec2::ZERO;
                }
                p.vel = v;
                p.net_update = true;
            }
        }
        // `:40423` — `Dust.NewDustPerfect(Center, 306)` -> NewDust(Position,0,0,306).
        new_dust_direct_draws(rng, 306, 0, 0);
        // `:40437` — `Dust.CloneDust(dust)` -> NewDust(rf.position,0,0,306).
        new_dust_direct_draws(rng, 306, 0, 0);
    }
    // `:40441-40446` — the MoveTowards + the age kill. The
    // C# `Kill()` at `:40445` runs `Kill_Inner` synchronously, so the dispatch
    // runs the kill hook on `Age` BEFORE the tail's draws (c17786).
    let new_center = move_towards(center, target_center, 32.0);
    p.pos = new_center - Vec2::new(p.w * 0.5, p.h * 0.5);
    p.ai[1] += 1.0;
    if p.ai[1] >= num {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return StormLightningKill::Age;
    }
    StormLightningKill::None
}

/// What [`ai_storm_lightning`] left for the dispatch before the post-kill
/// tail (`c17786`): the C# `Kill()` runs `Kill_Inner` synchronously, so the
/// bolt-path work (`:71971-72007`: re-centre, liquid electrification draws,
/// `Damage()`, leafy-top spawns) lands BEFORE the AI tail's `:40466-40523`
/// draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StormLightningKill {
    /// Alive: run the tail, no synchronous kill.
    None,
    /// Age kill (`:40445`): run the kill hook, then the AI tail.
    Age,
    /// Lost target (`:40341` `Kill(); return;`): run the kill hook, no tail.
    TargetLost,
}

/// The post-kill half of `AI_203_StormLightning` (`Projectile.cs:40447-40525`):
/// the light ramp's `num7`/`num8`, the 15% NPCHit34 cue, the per-tick windup
/// NextFloat gate and the three dust loops' explicit `Main.rand` draws. The
/// dispatch calls it AFTER the synchronous kill hook (c17786) and skips it on
/// the `:40341` lost-target return.
pub(crate) fn ai_storm_lightning_tail(p: &mut Projectile, rng: &mut dyn DropRng) {
    let num = if p.kind == 1117 { 30.0f32 } else { 240.0f32 };
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    // `:40447-40451` — the light ramp (the skip). num7/num8 feed the gates.
    let num7 = p.ai[1] / num;
    let num8 = remap(num7, 0.0, 0.5, 0.0, 1.0);
    // `:40452-40465` — the 15% windup tick: the NPCHit34 cue
    // (queued via `wants_sound`, c17769) + 5× `RequestParticleSpawn(
    // StormlightningWindup)` (`:40458-40463`), each running
    // `Spawn_StormLightningWindup` synchronously on `Main.rand` (C0407).
    // The C# volumeScale is
    // `Lerp(0.4, 1, outsideWeatherEffectIntensity)` for the non-1117 kinds (1
    // for 1117); the pool AI has no SceneState, so the clear-weather value 1.0
    // rides the queue (`Center` is read after the kill re-centre).
    if p.ai[1] == (num * 0.15) as i32 as f32 {
        p.wants_sound = Some((3, 34, center.x, center.y, 0.0, 1.0));
        for _ in 0..5 {
            storm_lightning_windup_draws(rng);
        }
    }
    // `:40466-40474` — the per-tick windup particle gate: ONE NextFloat, then
    // the taken branch's Spawn_StormLightningWindup draws (C0407).
    if rng.next_float() <= num7 * 0.2 {
        storm_lightning_windup_draws(rng);
    }
    // `:40475-40489` — the 3-dust windup loop: each rolls
    // Next(4); the taken branch spawns a type-306 `Dust.NewDustDirect(position,
    // width, height, 306, ...)` (six internals, c17772), then rolls the dust's
    // RotatedByRandom pair + NextFloatDirection + Next(3) noGravity pick,
    // then `Dust.CloneDust(dust3)` (six more NewDust internals, `:40485`).
    for _ in 0..3 {
        if rng.next_range(0, 4) == 0 && rng.next_float() <= num8 * num8 * 0.13 {
            new_dust_direct_draws(rng, 306, p.w as i32, p.h as i32);
            let _ = (rng.next_float(), rng.next_float()); // RotatedByRandom
            let _ = rng.next_float(); // NextFloatDirection
            let _ = rng.next_range(0, 3); // noGravity pick
            // `:40485` — `Dust.CloneDust(dust3)` -> NewDust(rf.position,0,0,306).
            new_dust_direct_draws(rng, 306, 0, 0);
        }
    }
    // `:40490-40505` — the 2-dust release loop: each rolls
    // Next(4) + NextFloat (the num10 gate); the taken branch spawns a type-306
    // `Dust.NewDustPerfect(Center, 306, ...)` (six internals, c17772), rolls
    // Next(3), then `Dust.CloneDust(dust5)` (six more internals, `:40501`).
    let num10 = remap(num7, 0.7, 1.0, 0.0, 1.0);
    for _ in 0..2 {
        if rng.next_range(0, 4) == 0 && rng.next_float() <= num10 * 0.2 {
            new_dust_direct_draws(rng, 306, 0, 0);
            let _ = rng.next_range(0, 3); // noGravity pick
            // `:40501` — `Dust.CloneDust(dust5)` -> NewDust(rf.position,0,0,306).
            new_dust_direct_draws(rng, 306, 0, 0);
        }
    }
    // `:40506-40523` — the 2-dust spark loop: each rolls
    // Next(4) + NextFloat (the 0.2 gate); the taken branch spawns a type-226
    // `Dust.NewDustPerfect(Center, 226)` (six internals, c17772), rolls the
    // `HackFrame(278)` Next(3) (`:40511`), then NextFloat (the velocity scale)
    // + NextFloat (the scale) + the NextVector2Circular(3,2) pair.
    for _ in 0..2 {
        if rng.next_range(0, 4) == 0 && rng.next_float() <= 0.2 {
            new_dust_direct_draws(rng, 226, 0, 0);
            // `:40511` — `dust7.HackFrame(278)`: frame.Y = 10 * Next(3)
            // (`Dust.cs:308`).
            let _ = rng.next_range(0, 3);
            let _ = rng.next_float(); // the velocity scale (`:40514`)
            // `:40517` — the body's OWN `NextFloat` scale draw
            // (`scale = 0.4f + NextFloat() * 0.5f`); the first pass omitted it.
            let _ = rng.next_float(); // the scale (`:40517`)
            // C# `:40506-40523` spends ELEVEN draws on the taken branch:
            // NewDustPerfect six + HackFrame Next(3) + two NextFloat +
            // NextVector2Circular(3,2) two.
            let _ = next_vector2_circular(rng, 3.0, 2.0);
        }
    }
}

/// `Projectile.IsInteractable` (`Projectile.cs:80583-80601`, W4-d21 fold 2)
/// — the right-click-interactable projectile set. The three non-pet rows
/// (525 the Money Trough, 734 the Void Lens, 960 Chester) ride their own
/// interaction machines (`TryInteractingWithMoneyTrough` `Main.cs:37770+`,
/// `TryInteractingWithVoidLens` `:37680+` — unported); the seven pet rows
/// feed [`try_petting`].
pub(crate) fn is_interactable(kind: u16) -> bool {
    matches!(kind, 525 | 734 | 960 | 1093 | 1094 | 1098 | 1112 | 1113 | 1118 | 1123)
}

/// `Projectile.GetPettingInfo` (`Projectile.cs:39493-39518`, W4-d21 fold 2)
/// — the pet-interaction record: `num` is +1 when the pet's centre is right
/// of the player's, the offset is `-num * num2` on X (the player snaps to
/// the pet's NEAR side), `num2` per type: 1098/1123 → 48 (the small pets),
/// 1093/1112/1118 → 24, 1094/1113 → 32, default 36. `center` is the pet's
/// `base.Center`, `player_center_x` the local player's `Center.X`. The
/// `TryPetting` seam itself lives in `world_sim/editing.rs` (it borrows the
/// App — the AI module stays App-free).
pub(crate) fn get_petting_info(
    who_am_i: usize,
    kind: u16,
    center: Vec2,
    player_center_x: f32,
) -> crate::player_petting::PettingInfo {
    let num = if center.x > player_center_x { 1 } else { -1 };
    let (num2, is_pet_small) = match kind {
        1098 | 1123 => (48, true),
        1093 | 1112 | 1118 => (24, false),
        1094 | 1113 => (32, false),
        _ => (36, false),
    };
    crate::player_petting::PettingInfo::from_projectile(
        who_am_i as i32,
        kind,
        ((-num * num2) as f32, 0.0),
        is_pet_small,
    )
}

/// `Rectangle.ClosestPointInRect` (XNA) — the point clamped into the rect.
pub(crate) fn closest_point_in_rect(point: Vec2, rect_pos: Vec2, w: f32, h: f32) -> Vec2 {
    Vec2::new(
        point.x.clamp(rect_pos.x, rect_pos.x + w),
        point.y.clamp(rect_pos.y, rect_pos.y + h),
    )
}

/// `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`):
/// `((int)vec.X >> 4, (int)vec.Y >> 4)` — the arithmetic shift floors a
/// negative coordinate, while `(v / 16.0) as i32` truncates toward zero
/// (`a07-s201-02-4`).
#[inline]
fn tile_of(v: Vec2) -> (i32, i32) {
    ((v.x as i32) >> 4, (v.y as i32) >> 4)
}

/// `Framing.GetTileSafely(Vector2)` (`Framing.cs:410-414`):
/// `position /= 16f; GetTileSafely((int)position.X, (int)position.Y)` — the
/// float division truncates toward zero, unlike the `>> 4` arithmetic-shift
/// floor of `ToTileCoordinates` (`Utils.cs:1891-1894`). The storm kill's
/// centre probe (`Projectile.cs:71977`) uses this form (c1904).
#[inline]
fn tile_safely_of(v: Vec2) -> (i32, i32) {
    ((v.x / 16.0) as i32, (v.y / 16.0) as i32)
}

/// `WorldGen.SolidTileNoPlatforms` (`WorldGen.cs:70952-70979`): an
/// out-of-world / missing tile reads solid; an active, non-platform,
/// solid-or-solidTop, non-actuated tile reads solid.
fn solid_tile_no_platforms(world: &World, x: i32, y: i32) -> bool {
    if !world.in_bounds(x, y) {
        return true;
    }
    match world.tile(x, y) {
        None => true,
        Some(t) => {
            t.active()
                && !tr_core::tiledata::SET_PLATFORMS.has(t.kind)
                && (tr_core::tiledata::TILE_SOLID.has(t.kind)
                    || tr_core::tiledata::TILE_SOLID_TOP.has(t.kind))
                && !t.inactive()
        }
    }
}

/// `Tile.blockType()` (`Tile.cs:202-214`): 0 = full block, 1 = half brick,
/// 2-5 = the four slopes. The 205's ground-tilt reads it.
fn block_type(t: &tr_core::tile::Tile) -> u8 {
    if t.half_brick() {
        return 1;
    }
    let s = t.slope();
    if s > 0 {
        s + 1
    } else {
        0
    }
}

/// `AI_205_RemoteControlCar` (`Projectile.cs:38715-39116`) — the RC car
/// (1105): the owner's input bits pack into `ai[0]`, the car drives on the
/// ground (the slope-tilt + the left/right accel + the jump) or flies on a
/// wall (the up/down thrust + the left/right turn) while the "fly" bit is
/// set. The `localAI[0]` fly-time counter, the `localAI[1]` engine-speed
/// lerp and the `localAI[2]` tracked-sound slot are the state; the sound
/// rides the tracked `EngineLoop{RCCar}` cue (a07-rc-01-1,
/// [`engine_loop_envelope`]), not the C#'s inline handle dance.
///
/// Dust: the wall exhaust's type-31 pair stays a skipped BODY, but each
/// taken puff spends its six `NewDust` internals on this stream
/// (`Dust.cs:177-197`). The jump toggle's legacy `SoundEngine.PlaySound(22)`
/// cue + 2× type-226 `Dust.NewDustDirect(position, width, height, 226)`
/// bodies (`:38753-38764`) queue the int-overload sound intent and spend
/// 2×6 internals (c1899). NOTE: the live aiStyle-205 dispatch now routes to
/// `projectile_ai_rc_drone::ai_remote_control_car`; this copy stays as the
/// census port (`projectile_ai_rc_drone` already consumes the 2×6 internals;
/// its sound intent stays a cross-file follow-up).
///
/// The owner-input gate compares `p.owner` against `local_owner`
/// (`Main.myPlayer == owner`); the 4-arg wrapper passes 0.
/// `gravDir == -1` is unreachable (upright-only). The input bits read the
/// live player's control flags (the `LocalInputCache` stand-in).
/// Compatibility wrapper for the 4-arg census call (uses `local_owner = 0`);
/// [`ai_remote_control_car_owned`] is the `owner == Main.myPlayer` form.
pub(crate) fn ai_remote_control_car(
    p: &mut Projectile,
    world: &World,
    player: Option<&crate::player::Player>,
    rng: &mut dyn DropRng,
) {
    ai_remote_control_car_owned(p, world, player, rng, 0);
}

/// C0406 — the input-pack gate (`owner == Main.myPlayer`, `:38731`) compares
/// against `local_owner`, not the literal 0.
pub(crate) fn ai_remote_control_car_owned(
    p: &mut Projectile,
    world: &World,
    player: Option<&crate::player::Player>,
    rng: &mut dyn DropRng,
    local_owner: u8,
) {
    // `:38725-38730` — the dead-owner kill flag.
    let mut kill = player.is_some_and(|pl| pl.dead);
    // `:38731-38772` — the owner-gated input pack.
    if p.owner == local_owner {
        // `:38733-38737` — the space-height kill.
        if p.pos.y - p.h <= 640.0 {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            return;
        }
        // `:38738-38741` — the held-item gate (5738 = the RC Car item). The
        // C# reads `Main.player[owner]` unconditionally; an absent player is
        // the inactive slot (held type 0 → the gate fails → kill).
        let held = player.map_or(0, |pl| pl.held_item_kind);
        if held != 5738 {
            kill = true;
        }
        // `:38742-38771` — the input bit pack. gravDir is 1 (flag4 false).
        // An absent player's control flags are all false (the inactive slot).
        let bits = p.ai[0] as u8;
        let flag2 = bits & (1 << 4) != 0; // the jump latch
        let mut flag3 = bits & (1 << 5) != 0; // the fly mode
        let mut out: u8 = 0;
        // A05-0075 / `Projectile.cs:38747` — `LocalInputCache` via
        // `sync_input` (the raw snapshot before the operating-entity zeroing).
        let (cl, cr, cu, cd, cj) = match player {
            Some(pl) => {
                let c = pl.sync_input();
                (
                    c.control_left,
                    c.control_right,
                    c.control_up,
                    c.control_down,
                    c.control_jump,
                )
            }
            None => (false, false, false, false, false),
        };
        if cl {
            out |= 1 << 0;
        }
        if cr {
            out |= 1 << 1;
        }
        if cu {
            out |= 1 << 2;
        }
        if cd {
            out |= 1 << 3;
        }
        if cj {
            out |= 1 << 4;
        }
        // `:38753-38764` — the jump press toggles fly:
        // `SoundEngine.PlaySound(22)` (legacy int overload, default Style 1,
        // case 22 "Unlock", no draws) then 2×
        // `Dust.NewDustDirect(position, width, height, 226)` (`Dust.cs:177-197`).
        if !flag2 && cj && p.vel.y != 0.0 {
            // `:38755` — the unpositioned int-overload cue (x/y sentinel -1,
            // `SoundEngine.cs:102`); the drain route for id 22 is still
            // missing in the audio drain (cross-file follow-up).
            p.wants_sound = Some((22, 1, -1.0, -1.0, 0.0, 1.0));
            flag3 = !flag3;
            for _ in 0..2 {
                new_dust_direct_draws(rng, 226, p.w as i32, p.h as i32);
            }
        }
        if flag3 {
            out |= 1 << 5;
        }
        let num = out as f32;
        if p.ai[0] != num {
            p.ai[0] = num;
            p.net_update = true;
        }
        // `:38772` — DroneCameraTracker.Track is the camera skip.
    }
    // `:38774-38778` — the dead-owner / wrong-item kill.
    if kill {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return;
    }
    // `:38779-38787` — unpack the input bits.
    let bits = p.ai[0] as u8;
    p.rot = p.ai[1];
    let flag5 = bits & (1 << 0) != 0; // left
    let flag6 = bits & (1 << 1) != 0; // right
    let flag7 = bits & (1 << 2) != 0; // up
    let flag8 = bits & (1 << 3) != 0; // down
    let flag9 = bits & (1 << 4) != 0; // jump
    let flag10 = bits & (1 << 5) != 0; // fly
    let flag11 = flag5 | flag6 | flag7 | flag8; // any direction
    // `:38788-38795` — the fly-time counter and the wall probes
    // (`oldPosition`/`Center` + half-size, `ToTileCoordinates`).
    p.local_ai[0] += 1.0;
    if !flag7 && !flag8 {
        p.local_ai[0] = 0.0;
    }
    // `:38793-38794` — the wall probes (oldPosition + centre).
    let old_center = p.old_position + Vec2::new(p.w * 0.5, p.h * 0.5);
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let wall_at = |v: Vec2| -> bool {
        let (tx, ty) = tile_of(v);
        world.tile(tx, ty).is_some_and(|t| t.wall > 0)
    };
    let flag12 = wall_at(old_center) & flag10;
    let flag13 = wall_at(center) & flag10;
    let flag14 = !flag13;
    // `:38797-38922` — the wall-flight branch.
    if flag13 {
        let num2 = if flag7 | flag8 { 0.037699115 } else { 0.07539823 };
        let num3 = (flag7 as i32 - flag8 as i32) as f32 * 0.275;
        p.rot += (flag6 as i32 - flag5 as i32) as f32 * num2;
        // `:38806` — `rotation.ToRotationVector2()`: double cos/sin narrowed
        // to f32 (`Utils.cs:1733-1736`, c17802/c17803).
        p.vel += crate::orchestrator_dust::to_rotation_vector2(p.rot) * num3;
        p.vel *= 0.96;
        if p.frame < 4 {
            p.vel *= 0.5;
            p.frame = 4;
            if p.direction == -1 {
                p.rot += std::f32::consts::PI;
            }
            p.direction = 1;
            p.sprite_direction = 1;
        }
        // `:38818-38863` — the speed-scaled frame machine.
        let num5 = p.vel.length();
        let mut num4 = frame_delay(num5, 999999);
        if flag11 {
            num4 = 1;
        }
        p.frame_counter += 1;
        if p.frame_counter >= num4 {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame >= 7 {
                p.frame = 4;
            }
        }
        p.sprite_direction = 1;
        p.direction = 1;
        // `:38865-38895` — the exhaust dust gates.
        let num6 = if num3 != 0.0 {
            3
        } else if num5 > 0.2 {
            6
        } else if flag11 {
            2
        } else {
            0
        };
        if num6 != 0 {
            // a07-rc-01-1 — each taken puff is a type-31
            // `Dust.NewDustPerfect(Center + ..., 31, ..., 127)`
            // (`:38889` / `:38893`): the BODY stays the skip, but its
            // `NewDust(Position, 0, 0, ...)` spends six internals on this
            // stream (`Dust.cs:177-197`): position `Next(1)`×2, velocity
            // `Next(-20,21)`×2, frame `Next(3)`, scale `Next(-20,21)`.
            for _ in 0..2 {
                if rng.next_range(0, num6) == 0 {
                    let _ = next_vector2_circular(rng, 0.3, 0.3);
                    let _ = rng.next_range(0, 1); // position X (`Dust.cs:177`)
                    let _ = rng.next_range(0, 1); // position Y (`Dust.cs:178`)
                    let _ = rng.next_range(-20, 21); // velocity X (`Dust.cs:179`)
                    let _ = rng.next_range(-20, 21); // velocity Y (`Dust.cs:180`)
                    let _ = rng.next_range(0, 3); // frame Y (`Dust.cs:182`)
                    let _ = rng.next_range(-20, 21); // scale (`Dust.cs:197`)
                }
            }
        }
        // `:38896-38917` — the engine-speed lerp + the tracked loop.
        let num9 = if flag11 { 100.0 } else { 0.0 };
        p.local_ai[1] = math_helper_lerp(p.local_ai[1], num9, 0.2);
        // a07-rc-01-1 — `:38248-38267`: the `SoundID.RCCar` engine loop.
        // The C# `PlayTrackedLoopedSound(SoundID.RCCar, Center, tracker)`
        // (`:38908` here, `:38942` in the ground arm) stores the handle in
        // `localAI[2]` and follows it; the port queues the tracked
        // `EngineLoop{RCCar}` cue and the pool's tracked-sound layer
        // (W4-d80) owns the ensure/follow. ZERO gameplay draws.
        let (vol, pitch) = engine_loop_envelope(p.local_ai[0], p.local_ai[1]);
        p.wants_tracked = Some(crate::projectile::ProjTrackedCue::EngineLoop {
            style: "RCCar",
            vol,
            pitch,
        });
        // `:38918-38921` — the zero-Y nudge.
        if p.vel.y == 0.0 {
            p.vel.y = 0.0001;
        }
    }
    // `:38923-39106` — the ground branch.
    if flag14 {
        let flag17 = p.vel.y == 0.0; // on the ground
        // `:38925-38951` — the engine-speed lerp + the tracked loop.
        let num12 = if flag11 {
            if flag17 {
                100.0
            } else {
                10.0
            }
        } else {
            0.0
        };
        p.local_ai[1] = math_helper_lerp(p.local_ai[1], num12, 0.2);
        // a07-rc-01-1 — `:38286-38299`: the same `SoundID.RCCar` engine
        // loop as the wall arm, off this arm's volume/pitch envelope
        // (`PlayTrackedLoopedSound`, `:38942`). ZERO gameplay draws.
        let (vol, pitch) = engine_loop_envelope(p.local_ai[0], p.local_ai[1]);
        p.wants_tracked = Some(crate::projectile::ProjTrackedCue::EngineLoop {
            style: "RCCar",
            vol,
            pitch,
        });
        // `:38952-38990` — the ground tilt / air turn.
        let mut num15 = 0.3f32;
        if flag17 {
            // `:38955-38967` — the slope tilt from the two foot probes.
            let mut value3 = 0.0f32;
            let foot_l = p.pos + Vec2::new(0.0, p.h + 0.02);
            let foot_r = p.pos + Vec2::new(p.w, p.h + 0.02);
            let (flx, fly) = tile_of(foot_l);
            let (frx, fry) = tile_of(foot_r);
            let tl = world.tile(flx, fly);
            let tr = world.tile(frx, fry);
            if tl.is_some_and(|t| block_type(t) == 2) {
                value3 = std::f32::consts::FRAC_PI_4;
            }
            if tr.is_some_and(|t| block_type(t) == 3) {
                value3 = -std::f32::consts::FRAC_PI_4;
            }
            p.rot = math_helper_lerp(wrap_angle(p.rot), value3, 0.3);
            p.vel.x *= 0.97;
            // `:38968-38984` — the facing from the input: the C# runs two
            // INDEPENDENT ifs (`if (flag5) num16 = -1;` then
            // `if (flag6) num16 = 1;`, `Projectile.cs:38968-38976`), so
            // holding both keys faces RIGHT (a07-rc-01-2).
            let mut num16 = 0;
            if flag5 {
                num16 = -1;
            }
            if flag6 {
                num16 = 1;
            }
            if num16 != 0 {
                if p.sprite_direction != num16 {
                    p.local_ai[1] = 0.0;
                }
                p.sprite_direction = num16;
                p.direction = num16;
            }
            // `:38985-38990` — the jump: `(rotation - PI/2).ToRotationVector2()`
            // double cos/sin narrowed to f32 (`Utils.cs:1733-1736`, c17805).
            if flag9 {
                p.vel += crate::orchestrator_dust::to_rotation_vector2(
                    p.rot - std::f32::consts::FRAC_PI_2,
                ) * 6.0;
                num15 = 0.0;
            }
        } else if !flag10 {
            // `:38992-38998` — the air turn.
            let num17 = std::f32::consts::PI / 15.0;
            let num17 = remap(p.local_ai[0], 0.0, 10.0, num17 * 0.1, num17);
            p.rot += (flag7 as i32 - flag8 as i32) as f32 * num17 * p.sprite_direction as f32;
        }
        // `:38999-39003` — the wall-exit boost.
        if flag12 && !flag13 {
            p.vel *= 1.5;
            p.rot = wrap_angle(p.rot);
        }
        // `:39004-39013` — the frame reset on landing.
        let flag18 = (!flag17 && p.frame >= 4) & flag10;
        if (flag17 || !flag10) && p.frame >= 4 {
            if !flag17 && p.vel.x < 0.0 {
                p.direction = -1;
                p.sprite_direction = -1;
                p.rot += std::f32::consts::PI;
            }
            p.frame = 0;
        }
        // `:39014-39059` — the |X|-speed frame machine.
        let num18 = p.vel.x.abs();
        let mut num19 = frame_delay(num18, 99999999);
        if flag11 {
            num19 = 1;
        }
        if !flag18 {
            p.frame_counter += 1;
            if p.frame_counter >= num19 {
                p.frame_counter = 0;
                p.frame += 1;
                if p.frame >= 4 {
                    p.frame = 0;
                }
            }
        }
        // `:39060-39069` — the gravity + the left/right accel.
        p.vel.y += num15;
        let num20 = if flag17 { 0.3 } else { 0.1 };
        if flag5 {
            p.vel.x -= num20;
        }
        if flag6 {
            p.vel.x += num20;
        }
        // `:39070-39072` — WalkDownSlope moves the position + velocity.
        let wd = walk_down_slope(world, p.pos, p.vel, p.w as i32, p.h as i32, num15);
        p.pos = wd.0;
        p.vel = wd.1;
        // `:39073-39105` — the landing dust (the ground + any-direction
        // gate): the 3-tile drop probe, then 2×(NextFloat gate + the
        // NextVector2CircularEdge draw).
        if flag17 & flag11 {
            let mut num21 = 0.0f32;
            let num23 = 16.0 * 3.0;
            for j in 0..3 {
                let step = Vec2::new(0.0, 16.0);
                let tc = crate::collision::tile_collision(
                    world,
                    [p.pos.x + step.x * j as f32, p.pos.y + step.y * j as f32],
                    [step.x, step.y],
                    p.w,
                    p.h,
                    false,
                    false,
                );
                num21 += tc.vel[1];
                if tc.vel != [step.x, step.y] {
                    break;
                }
            }
            if num21 != num23 {
                for _ in 0..2 {
                    if rng.next_float() < 0.66 {
                        continue;
                    }
                    let _ = next_vector2_circular_edge(rng, 2.5, 1.0);
                    // a07-003 — `Dust.NewDustPerfect(vector7, 31, value4, 127)`
                    // (`Projectile.cs:39101`) -> `NewDust` spends the same six
                    // internals as the wall branch (`Dust.cs:177-197`):
                    // position `Next(1)`×2, velocity `Next(-20,21)`×2, frame
                    // `Next(3)`, scale `Next(-20,21)`.
                    let _ = rng.next_range(0, 1); // position X (`Dust.cs:177`)
                    let _ = rng.next_range(0, 1); // position Y (`Dust.cs:178`)
                    let _ = rng.next_range(-20, 21); // velocity X (`Dust.cs:179`)
                    let _ = rng.next_range(-20, 21); // velocity Y (`Dust.cs:180`)
                    let _ = rng.next_range(0, 3); // frame Y (`Dust.cs:182`)
                    let _ = rng.next_range(-20, 21); // scale (`Dust.cs:197`)
                }
            }
        }
    }
    // `:39107-39114` — the rotation latch, the 16-speed clamp, the light
    // (skip), the timeLeft refresh and the section check (skip).
    p.ai[1] = p.rot;
    if p.vel.length() > 16.0 {
        p.vel *= 16.0 / p.vel.length();
    }
    p.time_left = 2;
}

/// The 205's speed→frame-delay ladder (`:38818-38851` / `:39014-39051`):
/// `fallback` below 0.02 (the wall ladder starts at 999999, `:38818`; the
/// ground ladder at 99999999, `:39015`), then 16/12/10/8/6/3/2/1 at the
/// cited thresholds.
fn frame_delay(speed: f32, fallback: i32) -> i32 {
    let mut d = fallback;
    if speed >= 0.02 {
        d = 16;
    }
    if speed >= 0.2 {
        d = 12;
    }
    if speed >= 0.5 {
        d = 10;
    }
    if speed >= 0.8 {
        d = 8;
    }
    if speed >= 1.5 {
        d = 6;
    }
    if speed >= 3.0 {
        d = 3;
    }
    if speed >= 6.0 {
        d = 2;
    }
    if speed >= 9.0 {
        d = 1;
    }
    d
}

/// `MathHelper.Lerp` (XNA): `value1 + (value2 - value1) * amount`. The
/// 205's engine-speed lerp + the ground tilt read it (NOT `Utils.GetLerpValue`,
/// which is the clamped 0..1 ramp the `remap` helper wraps).
fn math_helper_lerp(value1: f32, value2: f32, amount: f32) -> f32 {
    value1 + (value2 - value1) * amount
}

/// The 205's engine-loop envelope (`Projectile.cs:38902-38903` /
/// `:38936-38937`, a07-rc-01-1): the fly-start ramp
/// `num10 = Remap(localAI[0],0,5,0,1) * Remap(localAI[0],5,15,1,0)`, then
/// `vol = Clamp(Max(Remap(localAI[1],0,100,0,25), num10*12), 0, 100)` and
/// `pitch = Clamp(Remap(localAI[1],0,100,-1,1) + num10, -1, 1)` — the
/// volume/pitch the C# feeds the tracked `SoundID.RCCar` loop. Draw-free.
fn engine_loop_envelope(lai0: f32, lai1: f32) -> (f32, f32) {
    let num = remap(lai0, 0.0, 5.0, 0.0, 1.0) * remap(lai0, 5.0, 15.0, 1.0, 0.0);
    let vol = remap(lai1, 0.0, 100.0, 0.0, 25.0).max(num * 12.0).clamp(0.0, 100.0);
    let pitch = (remap(lai1, 0.0, 100.0, -1.0, 1.0) + num).clamp(-1.0, 1.0);
    (vol, pitch)
}

/// `Utils.NextVector2CircularEdge(hw, hh)` (`Utils.cs:1298-1301`):
/// `NextVector2Unit() * (hw, hh)` — ONE float (the unit angle), no radius.
/// `ToRotationVector2` (`Utils.cs:1733-1736`): double cos/sin narrowed to f32.
fn next_vector2_circular_edge(rng: &mut dyn DropRng, hw: f32, hh: f32) -> Vec2 {
    let angle = std::f32::consts::TAU * rng.next_float();
    Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32) * Vec2::new(hw, hh)
}

/// One `Dust.NewDustDirect` -> `Dust.NewDust` body's internal `Main.rand`
/// draws (`Dust.cs:160-197`): the box clamps to >= 5 (`:160-169`), then
/// position X `Next(w-4)`, Y `Next(h-4)` (`:177-178`), velocity
/// `Next(-20,21)`×2 (`:179-180`), frame Y `Next(3)` (`:182`) and scale
/// `Next(-20,21)` (`:197`). The per-type tweak (`Dust.cs:221-226`) adds one
/// `Next(-10,6)` for the 6/228 family (the 31/213/226 arms add nothing).
/// ChildSafety is disabled (`ChildSafety.cs:15`) and the pool pressure
/// bands (`Dust.cs:121-155`) stay unmodelled on this body-less seam (the
/// `projectile_ai_rc_drone` / `npc_ai_golem` convention, on-screen cull
/// assumed). c1902/c1905/c1899.
pub(crate) fn new_dust_direct_draws(rng: &mut dyn DropRng, dust_type: i32, width: i32, height: i32) {
    let w = width.max(5);
    let h = height.max(5);
    let _ = rng.next_max(w - 4); // position X (`Dust.cs:177`)
    let _ = rng.next_max(h - 4); // position Y (`Dust.cs:178`)
    let _ = rng.next_range(-20, 21); // velocity X (`Dust.cs:179`)
    let _ = rng.next_range(-20, 21); // velocity Y (`Dust.cs:180`)
    let _ = rng.next_max(3); // frame Y (`Dust.cs:182`)
    let _ = rng.next_range(-20, 21); // scale (`Dust.cs:197`)
    if matches!(
        dust_type,
        228 | 279 | 269 | 135 | 6 | 242 | 75 | 169 | 29 | 59..=65 | 158
            | 293..=298 | 302 | 307 | 310
    ) {
        let _ = rng.next_range(-10, 6); // the per-type vy re-roll (`Dust.cs:221-226`)
    }
}

/// `Collision.WalkDownSlope` (`Collision.cs:1686-1789`): when the velocity's
/// Y equals the gravity, scan the two rows below the box for the nearest
/// slope tile and add |X| to Y when the box rides it (the down-slope walk).
/// Returns the (position, velocity) pair — the position is unchanged (the
/// C# returns `Position` verbatim); only Y of the velocity may grow.
fn walk_down_slope(
    world: &World,
    position: Vec2,
    velocity: Vec2,
    width: i32,
    height: i32,
    gravity: f32,
) -> (Vec2, Vec2) {
    if velocity.y != gravity {
        return (position, velocity);
    }
    let mut vel = velocity;
    let value = (position.x / 16.0) as i32;
    let value2 = ((position.x + width as f32) / 16.0) as i32;
    let value3 = ((position.y + height as f32 + 4.0) / 16.0) as i32;
    let value = value.clamp(0, world.width - 1);
    let value2 = value2.clamp(0, world.width - 1);
    let value3 = value3.clamp(0, (world.height - 2 - 40).max(0));
    let mut num = (value3 + 3) as f32 * 16.0;
    let mut num2 = -1i32;
    let mut num3 = -1i32;
    let num4 = if velocity.x < 0.0 { 2 } else { 1 };
    for i in value..=value2 {
        for j in value3..=value3 + 1 {
            let Some(t) = world.tile(i, j) else { continue };
            // `Collision.cs:1715` — `!nactive()`: active AND NOT actuated.
            if !t.active()
                || t.inactive()
                || (!tr_core::tiledata::TILE_SOLID.has(t.kind)
                    && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind))
            {
                continue;
            }
            let mut num5 = j as f32 * 16.0;
            if t.half_brick() {
                num5 += 8.0;
            }
            // The 16×16 probe rect at (i*16, j*16-17) vs the box.
            let probe = tr_core::whip::Rect::new(i * 16, j * 16 - 17, 16, 16);
            let box_r = tr_core::whip::Rect::new(
                position.x as i32,
                position.y as i32,
                width,
                height,
            );
            if !probe.intersects(box_r) || !(num5 <= num) {
                continue;
            }
            if num == num5 {
                if t.slope() == 0 {
                    continue;
                }
                if num2 != -1 && num3 != -1 {
                    if let Some(prev) = world.tile(num2, num3) {
                        if prev.slope() != 0 {
                            if t.slope() == num4 {
                                num = num5;
                                num2 = i;
                                num3 = j;
                            }
                            continue;
                        }
                    }
                }
                num = num5;
                num2 = i;
                num3 = j;
            } else {
                num = num5;
                num2 = i;
                num3 = j;
            }
        }
    }
    if num2 != -1 && num3 != -1 {
        if let Some(t) = world.tile(num2, num3) {
            let num8 = t.slope();
            if num8 > 0 {
                let vx = num2 as f32 * 16.0;
                let vy = num3 as f32 * 16.0;
                match num8 {
                    2 => {
                        let num9 = vx + 16.0 - (position.x + width as f32);
                        if position.y + height as f32 >= vy + num9 && velocity.x < 0.0 {
                            vel.y += velocity.x.abs();
                        }
                    }
                    1 => {
                        let num9 = position.x - vx;
                        if position.y + height as f32 >= vy + num9 && velocity.x > 0.0 {
                            vel.y += velocity.x.abs();
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    (position, vel)
}

/// `AI_204_Digtoise` (`Projectile.cs:39117-39456`) — the Digtoise / Trusty
/// Digtoise (1098/1123): the mining turtle pet. The `ai[0]` states: 0 the
/// idle appear (180 ticks), 1 the dig-down, 2/3 the dig-left/right, 4 the
/// walk, 5 the petted joy (W4-d21 fold 2 — LIVE: `player.petting` landed).
/// The dig breaks the tiles ahead via the owner's pick (`PickTile`, the
/// `pick_tile_hit` seam rides the App drain); the appear effect fades the
/// alpha in. The `correctSlopeCollision` row rides the dispatch's slope
/// pass. The idle PalDigtoise (`soundDelay == -20`) / PalSummon (`== -1`)
/// cues and the dig Item199 cue (`soundDelay <= 0`, `:39333-39337`) queue
/// through `wants_sound` (c1901); the dig dust's 3× type-213 `NewDustDirect`
/// bodies spend their six `NewDust` internals then the explicit `Next(3)`
/// (`:39362-39376`, c1902).
///
/// The owner gates compare `p.owner` against `local_owner`
/// (`Main.myPlayer == owner`); the 6-arg wrapper passes 0.
/// `who_am_i` is the slot index (the C#'s `base.whoAmI` — the petting
/// target match `player.petting.proj == base.whoAmI`, `:39162`). The dig's
/// `PickTile` calls ride the [`DigtoiseDig`] intent out to the App drain
/// (the pool cannot borrow the hit-tile book). `update_count` is the pool's
/// `Main.GameUpdateCount` stand-in for the 60-tick net cadence (`:39142`,
/// A04-0150).
/// Compatibility wrapper for the 6-arg dispatch call (uses `local_owner = 0`);
/// [`ai_digtoise_owned`] is the `owner == Main.myPlayer` form.
pub(crate) fn ai_digtoise(
    p: &mut Projectile,
    who_am_i: usize,
    world: &World,
    player: Option<&crate::player::Player>,
    rng: &mut dyn DropRng,
    update_count: u64,
) -> Vec<(i32, i32)> {
    ai_digtoise_owned(p, who_am_i, world, player, rng, update_count, 0)
}

/// C0406 — the dead/mismatched-staff kill (`:39204-39207`), the walk-timeout
/// kill (`:39220-39223`) and the mining gate (`:39398-39401`) compare
/// `p.owner` against `local_owner`, not the literal 0.
pub(crate) fn ai_digtoise_owned(
    p: &mut Projectile,
    who_am_i: usize,
    world: &World,
    player: Option<&crate::player::Player>,
    rng: &mut dyn DropRng,
    update_count: u64,
    local_owner: u8,
) -> Vec<(i32, i32)> {
    let mut digs = Vec::new();
    // `:39119` — the out-of-world kill (20-tile fluff).
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let (cx, cy) = tile_of(center);
    if !in_world_fluff(world, cx, cy, 20) {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return digs;
    }
    // `:39124-39129` — the state flags.
    let mut flag = p.ai[0] == 0.0; // idle
    let flag2 = p.ai[0] == 1.0; // dig down
    let flag3 = p.ai[0] == 2.0; // dig right
    let flag4 = p.ai[0] == 3.0; // dig left
    let flag5 = p.ai[0] == 4.0; // walk
    let mut flag6 = p.ai[0] == 5.0; // joy
    // `:39131-39135` — the gravity + clamp.
    p.vel.y += 2.0 / 15.0;
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    p.time_left = 2;
    // `:39137-39141` — the dead / no-building owner kill. `Player.noBuilding`
    // is a DD2-event field (`Player.cs:25966-25969`) the port does not track
    // (DD2Event is unported; see editing.rs's noBuilding note) — it is
    // vacuously false today, so only the `dead` arm is observable.
    let pl = match player {
        Some(pl) => pl,
        None => {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            return digs;
        }
    };
    if pl.dead {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return digs;
    }
    // A04-0150 / `:39142-39145` — `if ((Main.GameUpdateCount + whoAmI) % 60 * 10 == 0L)
    // netUpdate = true;`. `update_count` is the pool's `ProjectilePool::update_count`
    // (`Main.GameUpdateCount` stand-in) threaded by the dispatch.
    if (update_count.wrapping_add(who_am_i as u64) % 60) * 10 == 0 {
        p.net_update = true;
    }
    // `:39146` — the section-load probe: the client's `IsTileLoaded` gate is
    // replaced by the host `RemoteClient.CheckSection(owner, point, 0)` queue
    // in the pool dispatch (`pending_section_checks`, A09-0188).
    let point = {
        let bottom = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h);
        let probe = bottom + Vec2::new(0.0, -15.0);
        tile_of(probe)
    };
    // `:39162-39173` — the petting joy (W4-d21 fold 2, LIVE). The owner
    // is petting THIS slot: face the player, enter state 5, reset the
    // counter, play the joy cue. The else-if flag6 reset keeps a stray
    // state-5 from sticking once the petting drops: it returns to idle.
    if pl.petting.is_petting && pl.petting.proj == who_am_i as i32 {
        if !flag6 {
            let pc = Vec2::from(pl.center());
            let dir = if center.x > pc.x { -1 } else { 1 };
            p.sprite_direction = dir;
            p.direction = dir;
            flag = false;
            flag6 = true;
            p.ai[0] = 5.0;
            p.ai[1] = 0.0;
            // `:39171` — SoundID.PalDigtoiseJoy at base.Center: the
            // trackable case-42 cue (style 289, no gameplay draw — the
            // audio-only GetRandomPitch rides the sound device's stream).
            p.wants_sound = Some((42, 289, center.x, center.y, 0.0, 1.0));
        }
    } else if flag6 {
        flag = true;
        flag6 = false;
        p.ai[0] = 0.0;
        p.ai[1] = 0.0;
    }
    // `:39181-39191` — the idle sound cues:
    // `if (--soundDelay == -20) PlaySound(SoundID.PalDigtoise, Center)`;
    // `if (soundDelay == -1) PlaySound(SoundID.PalSummon, Center)`.
    // `SoundID.PalDigtoise` = (42, 288) (`SoundID.cs:1094`),
    // `SoundID.PalSummon` = (42, 277) (`SoundID.cs:1072`).
    if flag {
        p.sound_delay -= 1;
        if p.sound_delay == -20 {
            p.wants_sound = Some((42, 288, center.x, center.y, 0.0, 1.0));
        }
        if p.sound_delay == -1 {
            p.wants_sound = Some((42, 277, center.x, center.y, 0.0, 1.0));
        }
    }
    // `:39192-39238` — the appear / walk / joy branch.
    if flag | flag5 | flag6 {
        // `DoPalAppearEffect(player, withParticles: true)` (`:39194`).
        do_pal_appear_effect(p, pl, true, rng);
        // `:39195-39207` — the held-item gate: the matching staff keeps the
        // pet alive; a mismatch (owner only) kills it.
        let mut flag7 = false;
        if p.kind == 1123 && pl.held_item_kind == 6174 {
            flag7 = true;
        }
        if p.kind == 1098 && pl.held_item_kind == 5667 {
            flag7 = true;
        }
        // `:39204-39207` — `(!player.active || !flag7) && owner == myPlayer`.
        // The port reaches here with the owner slot present, so `!active` is
        // false (the `None`/dead slot already returned).
        if !flag7 && p.owner == local_owner {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
        }
        p.vel.x *= 0.7;
        // `:39209-39212` — the idle facing (first tick only).
        let pc = Vec2::from(pl.center());
        if p.ai[1] == 0.0 && flag {
            let dir = if center.x > pc.x { 1 } else { -1 };
            p.sprite_direction = dir;
            p.direction = dir;
        }
        p.ai[1] += 1.0;
        // `:39214-39219` — idle → dig-down at 180.
        if flag && p.ai[1] >= 180.0 {
            p.ai[1] = 0.0;
            p.ai[0] = 1.0;
            p.net_update = true;
        }
        // `:39220-39223` — walk → kill at 600 (owner only).
        if flag5 && p.ai[1] >= 600.0 && p.owner == local_owner {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
        }
        // `:39224-39237` — the appear frame machine (count down to 0).
        if p.frame > 2 {
            p.frame = 2;
        }
        let num = if p.frame == 1 { 60 } else { 4 };
        p.frame_counter += 1;
        if p.frame_counter >= num {
            p.frame_counter = 0;
            p.frame -= 1;
            if p.frame < 0 {
                p.frame = 0;
            }
        }
    }
    // `:39239-39243` — the dig/walk gate.
    let mut flag8 = flag2 | flag4 | flag3;
    if !flag8 {
        return digs;
    }
    p.alpha = 0;
    // `:39245-39262` — the dig direction.
    let mut num2 = 0i32; // horizontal
    let mut num3 = 0i32; // vertical (down)
    if flag2 {
        num3 = 1;
    }
    if flag4 {
        num2 = -1;
    }
    if flag3 {
        num2 = 1;
    }
    if num2 != 0 {
        p.sprite_direction = num2;
        p.direction = num2;
    }
    // `:39263-39272` — the accel past the 40-tick windup.
    let num4 = 40.0f32;
    if p.ai[1] > num4 {
        p.vel.x += (num2 * 8) as f32 / 60.0;
        let num5 = 8.0;
        if p.vel.x.abs() >= num5 {
            p.vel.x = if p.vel.x >= 0.0 { num5 } else { -num5 };
        }
    }
    // `:39273-39278` — the edge probe: no solid ahead → walk state.
    if num2 != 0 && p.ai[1] > num4 {
        let bottom = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h);
        let probe = bottom
            + Vec2::new((p.w * num2 as f32) / 2.0 + (num2 * 2) as f32, 2.0);
        let point2 = tile_of(probe);
        let point3 = (point2.0 + num2, point2.1);
        let point4 = (point2.0 + num2, point2.1);
        if !solid_tile3(world, point2.0, point2.1)
            && !solid_tile3(world, point3.0, point3.1)
            && !solid_tile3(world, point4.0, point4.1)
        {
            flag8 = false;
            p.ai[1] = 0.0;
            p.ai[0] = 4.0;
            p.vel.x *= 0.5;
            p.net_update = true;
        }
    }
    // `:39287-39309` — the wall clamp.
    if flag8 && num2 != 0 {
        let num6 = point.0 + num2 * 2;
        let mut flag9 = false;
        for k in point.1 - 2..=point.1 {
            if solid_tile3(world, num6, k) {
                flag9 = true;
            }
        }
        if flag9 {
            if num2 > 0 {
                p.vel.x = p.vel.x.min(num6 as f32 * 16.0 - (p.pos.x + p.w));
            } else {
                p.vel.x = p.vel.x.max(num6 as f32 * 16.0 + 16.0 - p.pos.x);
            }
        }
    }
    // `:39310-39377` — the dig animation + dust past the windup.
    if flag8 && p.ai[1] > num4 {
        if p.frame < 2 {
            p.frame = 2;
            p.local_ai[1] = 0.0;
            p.frame_counter = 0;
        }
        let mut num7 = 4 - (p.local_ai[1] / 4.0) as i32;
        if num7 < 1 {
            num7 = 1;
        }
        let num8 = if p.frame == 2 { 5 } else { num7 };
        p.frame_counter += 1;
        if p.frame_counter >= num8 {
            p.local_ai[1] += 1.0;
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame >= 10 {
                p.frame = 3;
            }
        }
        // `:39333-39337` — the dig sound cooldown:
        // `soundDelay = 10; PlaySound(SoundID.Item199, Center)`.
        if p.sound_delay <= 0 {
            p.sound_delay = 10;
            p.wants_sound = Some((2, 199, center.x, center.y, 0.0, 1.0));
        }
        // `:39338-39360` — the solid-ahead probe (down or horizontal).
        let mut flag10 = false;
        if num3 != 0 {
            let j2 = point.1 + 1;
            for l in point.0 - 1..=point.0 + 1 {
                if solid_tile3(world, l, j2) {
                    flag10 = true;
                }
            }
        }
        if num2 != 0 {
            let i2 = point.0 + num2 * 2;
            for m in point.1 - 2..=point.1 {
                if solid_tile3(world, i2, m) {
                    flag10 = true;
                }
            }
        }
        // `:39361` — the light cast (skip).
        // `:39362-39376` — the 3-dust dig burst:
        // `Dust.NewDustDirect(position + new Vector2(num2 * 20, height / 2),
        // width, height / 2, 213, -num2 * 3, -2f)` spends the six `NewDust`
        // internals per dust (`Dust.cs:177-197`) before the explicit
        // `if (Main.rand.Next(3) == 0)` scale/fadeIn pick (`:39367`).
        // `width`/`height` are the int row box; `height / 2` is integer
        // division (`:39366`).
        if flag10 {
            let width = p.w as i32;
            let height = (p.h as i32) / 2;
            for _ in 0..3 {
                new_dust_direct_draws(rng, 213, width, height);
                let _ = rng.next_range(0, 3); // the scale/fadeIn pick (`:39367`)
            }
        }
    }
    // `:39379-39383` — the windup count.
    if flag8 && p.ai[1] <= num4 {
        p.ai[1] += 1.0;
        p.frame = 0;
    }
    // `:39384-39387` — the dig-tick gate.
    if !flag8 || !(p.ai[1] > num4) {
        return digs;
    }
    p.ai[1] += 1.0;
    if !(p.ai[1] >= num4 + 30.0) {
        return digs;
    }
    // `:39393-39397` — the dig cadence reset (the 1123 digs slower).
    p.ai[1] = num4 + 10.0;
    if p.kind == 1123 {
        p.ai[1] = num4 + 20.0;
    }
    if p.owner != local_owner {
        return digs;
    }
    // `:39402-39412` — the pick power + the damage-base (the 1123 reads the
    // best pickaxe and uses base 36). The slot arm cannot see the inventory;
    // the App drain resolves `GetBestPickaxe` and applies the
    // `PickTile_DetermineDamage` gate + the `dealDamageAsIfBaseNumberIs`
    // clamp (the `pick_tile_hit` seam). The cells ride out in the C#'s scan
    // order (down 3-wide first, then horizontal 3-tall).
    // `:39413-39448` — the dig cells: down (3-wide) or horizontal (3-tall).
    if num3 != 0 {
        let num12 = point.1 + 1;
        for num13 in point.0 - 1..=point.0 + 1 {
            if solid_tile3(world, num13, num12) {
                digs.push((num13, num12));
            }
        }
    }
    if num2 != 0 {
        let num15 = point.0 + num2 * 2;
        for num16 in point.1 - 2..=point.1 {
            if solid_tile3(world, num15, num16) {
                digs.push((num15, num16));
            }
        }
    }
    // `:39449-39454` — a partially-blocked dig (num10 < num11) returns to
    // walk. The drain counts the actual breakable cells (the
    // PickTile_DetermineDamage > 0 gate) and applies the walk transition
    // (ai[1] = 0, ai[0] = 4, netUpdate) when not every solid cell broke.
    digs
}

/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs:9688-9695`).
fn in_world_fluff(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `WorldGen.SolidTile3` (`WorldGen.cs:70465-70485`): in-world (1-tile
/// fluff), `nactive` (`Tile.cs:240-246` — active AND NOT actuated), solid,
/// non-solidTop.
fn solid_tile3(world: &World, x: i32, y: i32) -> bool {
    if !in_world_fluff(world, x, y, 1) {
        return false;
    }
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && !t.inactive()
            && tr_core::tiledata::TILE_SOLID.has(t.kind)
            && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
    })
}

/// `DoPalAppearEffect` (`Projectile.cs:39457-39491`): the alpha fade-in
/// (−15/tick, floor 0) + the Hermite-arc dust trail (the dust bodies are the
/// skip; each particle's `Dust.NewDustPerfect(..., 306, ...)` -> `NewDust`
/// 6 internals and the per-particle `NextVector2Circular(3,3)` at
/// `num3 >= 0.9` stay).
/// `withParticles` (`:39473`) gates only the dust loop — the alpha fade still
/// runs before the early return (c1903/a07-042).
pub(crate) fn do_pal_appear_effect(
    p: &mut Projectile,
    _master: &crate::player::Player,
    with_particles: bool,
    rng: &mut dyn DropRng,
) {
    if p.alpha <= 0 {
        return;
    }
    let num = p.alpha;
    p.alpha -= 15;
    if p.alpha < 0 {
        p.alpha = 0;
    }
    let mut num2 = 1.0 - num as f32 / 255.0;
    let mut num3 = 1.0 - p.alpha as f32 / 255.0;
    num2 *= 2.0;
    num3 *= 2.0;
    // `:39473` — `if (!((num2 < 1f) & withParticles)) return;`
    if !(num2 < 1.0 && with_particles) {
        return;
    }
    // `:39482-39490` — the 0..1 step-0.1 dust loop (10 particles: the f32
    // accumulation stops above 1.0, the C#'s own iteration count). Each
    // particle calls `Dust.NewDustPerfect(..., 306, ...)` -> `NewDust(Position,
    // 0, 0, 306, ...)` first (6 internals: 0x0 clamps to 5x5, type 306 has no
    // per-type tweak, `Dust.cs:57, 160-197, 221-226`), then at num3 >= 0.9
    // rolls the NextVector2Circular(3,3) pair.
    let mut num4 = 0.0f32;
    while num4 <= 1.0 {
        new_dust_direct_draws(rng, 306, 0, 0);
        if num3 >= 0.9 {
            let _ = next_vector2_circular(rng, 3.0, 3.0);
        }
        num4 += 0.1;
    }
}

/// `Kill()`'s storm-lightning bolt arms (`Projectile.cs:71924-72008`) —
/// the 1122 Arc Surge (`:71924-71951`) and the 1091/1117 (`:71952-72008`).
/// W4-d21 folds 3+4 UNFOLDED: the `LightningGenerator` bolt path is
/// generated for real ([`crate::lightning_generator`]) and its positions
/// ride out as the `MultiPointHitbox` the pool's boxed `Damage()` reads
/// (the census proved the generator is NOT render-only — the tile
/// truncation re-centers the 1091/1117 and picks `localAI[0]`).
///
/// `arc_surge_start` is the 1122's `player.RotatedRelativePoint(pos)`
/// hand anchor (`:70775-70788` — the caller resolves it off the owner
/// snapshot; `None` = no owner link, the bolt starts at the centre).
/// The particle/orchestrator bodies are the skip. The 1091/1117's leafy-
/// tree-top greek-fire spawn (`:71999-72007`) is NOT rolled here: A04-0132
/// moved it to [`storm_lightning_leafy_spawns`] (local-owner-gated, called by
/// `projectile.rs::storm_lightning_death` after `Damage()` in the C# order).
///
/// Returns `(hitbox, spawns)`: the bolt's `MultiPointHitbox` (the boxed
/// `Damage()` seam reads it through `damage_pve_boxed`'s 203 arm) and an
/// always-empty spawn list kept for the existing callers/tests.
///
/// The liquid self-hurt (`Projectile.cs:71989-71992`, the 1117's
/// `localAI[0] == 3 && owner == Main.myPlayer` -> `SelfHurtPlayers()`)
/// rides the caller `projectile.rs::storm_lightning_death` right after
/// `damage_pve_boxed_world` (the C# calls it after `Damage()`); this helper
/// only sets `localAI[0] == 3` for that caller seam.
pub(crate) fn storm_lightning_kill(
    p: &mut Projectile,
    world: &World,
    arc_surge_start: Option<Vec2>,
    rng: &mut dyn DropRng,
) -> (crate::lightning_generator::MultiPointHitbox, Vec<(u16, f32, f32, f32, f32)>) {
    use crate::lightning_generator::{LightningGenerator, MultiPointHitbox};
    let spawns = Vec::new();
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    if p.kind == 1122 {
        // `:70788-70797` — the Arc Surge: the hand→centre bolt, then
        // localAI[0] = 2, the penetration open, the bolt-path Damage().
        // `GetArcSurgeWeaponGenerator(vector2, center)` seeds the config
        // off the hand distance; `GenerateMainBoltPath((uint)ai[2],
        // center, center - vector2)` walks it. No owner link → the hand
        // IS the centre (the zero-length bolt, the documented fold).
        let start = arc_surge_start.unwrap_or(center);
        let bolt = LightningGenerator::arc_surge_weapon(start, center)
            .generate_main_bolt_path(p.ai[2] as u32, center, Some(center - start), world);
        p.local_ai[0] = 2.0;
        p.max_penetrate = -1;
        p.penetrate = -1;
        // `:70794` — `_lightningLastHitChainPos = null`: the chain anchor
        // resets; the 1122 never reads it (the liquid arm is 1091-only),
        // so the reset is the caller's local-chain clear (no field).
        return (MultiPointHitbox::new((16, 16), bolt.positions), spawns);
    }
    // `:71971-71982` — the 1091/1117 bolt: StormLightning vs
    // LightningStrikeWeapon, the tile truncation re-centers the projectile
    // (`flag8 = !bolt.collidedWithTile`; a collided bolt moves `Center` to
    // its LAST position, `:71973-71976`), then localAI[0] = 1 (no tile hit)
    // / 2 (tile hit) / 3 (the centre tile carries liquid).
    let generator = if p.kind == 1117 {
        LightningGenerator::lightning_strike_weapon()
    } else {
        LightningGenerator::storm_lightning()
    };
    let bolt = generator.generate_main_bolt_path(p.ai[2] as u32, center, None, world);
    let flag6 = !bolt.collided_with_tile;
    if !flag6 {
        // `:71975` — the re-centre on the bolt's last position.
        let last = *bolt.positions.last().expect("the bolt has >= 1 position");
        p.pos = last - Vec2::new(p.w * 0.5, p.h * 0.5);
    }
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    // `:71977` — `Framing.GetTileSafely(Center)`: the Vector2 overload divides
    // by 16f and truncates toward zero (`Framing.cs:410-414`), not the `>> 4`
    // floor of `ToTileCoordinates` (c1904).
    let (tx, ty) = tile_safely_of(center);
    let tile = world.tile(tx, ty);
    let liquid = tile.is_some_and(|t| t.liquid != 0);
    p.local_ai[0] = if liquid {
        3.0
    } else if flag6 {
        1.0
    } else {
        2.0
    };
    if liquid {
        // `:71982` — SpawnLightningLiquidElectrificationParticles
        // (`:80284-80310`): the 39 radial PlotLine walks; every liquid
        // cell plots `Next(4)` (the particle/light bodies are the skip,
        // the draw stays — the G3 explicit-gate rule).
        spawn_lightning_liquid_electrification_draws(p, world, rng);
    }
    p.max_penetrate = -1;
    p.penetrate = -1;
    // `:71989-71992` — `if (localAI[0] == 3f && type == 1117 && owner ==
    // Main.myPlayer) SelfHurtPlayers();` is invoked by the caller
    // (`projectile.rs::storm_lightning_death`) right after
    // `damage_pve_boxed_world` (the C# order: `Damage()` then the self-hurt).
    // `:71999-72007` (`:72001-72006`) — the leafy-tree-top greek-fire spawn
    // (NOT the 1117) runs AFTER `Damage()` in the C# order and is gated on
    // `owner == Main.myPlayer`; it lives in [`storm_lightning_leafy_spawns`],
    // called by `projectile.rs::storm_lightning_death` after the boxed walk
    // (A04-0132: the old `p.owner == 0` gate here was a local-slot-0 hack).
    (MultiPointHitbox::new((16, 16), bolt.positions), spawns)
}

/// A04-0132 / `Projectile.cs:71999-72007` — the 1091 Storm Lightning's
/// leafy-tree-top greek-fire spawn (`:72001-72006`; NOT the 1117, `flag9`):
/// gated on `owner == Main.myPlayer` (`local_owner`) and rolled AFTER
/// `Damage()` (the caller runs it after `damage_pve_boxed_world`). Next(2, 6)
/// fires, each NextVector2Circular(5, 3) + Next(3) kind pick; the C# passes
/// `Center` to `NewProjectile`, which centres the new 400-402 row by half its
/// size (`:10943-10944`), so the TOP-LEFT is returned (c1904).
pub(crate) fn storm_lightning_leafy_spawns(
    p: &Projectile,
    local_owner: u8,
    world: &World,
    rng: &mut dyn DropRng,
) -> Vec<(u16, f32, f32, f32, f32)> {
    let mut spawns = Vec::new();
    // `flag9 = type != 1117`; the surviving type is 1091 StormLightning.
    if p.kind == 1091 && p.owner == local_owner {
        let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        // `Framing.GetTileSafely(Vector2)` (`:71977`): divide by 16f,
        // truncate toward zero (c1904).
        let (tx, ty) = tile_safely_of(center);
        if world.tile(tx, ty).is_some_and(is_tile_a_leafy_tree_top) {
            let count = rng.next_range(2, 6);
            for _ in 0..count {
                let v = next_vector2_circular(rng, 5.0, 3.0);
                let kind = 400 + rng.next_range(0, 3) as u16;
                let (half_w, half_h) = crate::projectile::proj_data(kind)
                    .map_or((0.0, 0.0), |d| (d.w * 0.5, d.h * 0.5));
                spawns.push((kind, center.x - half_w, center.y - half_h, v.x, v.y));
            }
        }
    }
    spawns
}

/// `SpawnLightningLiquidElectrificationParticles` (`Projectile.cs:80284-80309`):
/// 39 radial `Utils.PlotLine` walks (i = 1..39, the endpoint at
/// `centre + UnitX.RotatedBy(PI * i / 20) * 500`); each plotted cell that
/// is in-world AND carries liquid rolls `Next(4)` (the particle request +
/// `Lighting.AddLight` bodies are the skip — no ported layers; the
/// explicit draw stays on the `UpdateProjectiles` stream). The plot
/// returns false on a dry/out-of-world cell, aborting that walk.
fn spawn_lightning_liquid_electrification_draws(p: &mut Projectile, world: &World, rng: &mut dyn DropRng) {
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    // `Utils.cs:1807-1810` — `ToTileCoordinates` = `(int)v >> 4`
    // (arithmetic shift, floors negatives), not `/ 16` (truncates toward 0).
    let (x0, y0) = ((center.x as i32) >> 4, (center.y as i32) >> 4);
    for i in 1..40 {
        let angle = std::f32::consts::PI * i as f32 / 20.0;
        let end = center + crate::bow_launch::rotated_by(Vec2::X, angle as f64) * 500.0;
        let (x1, y1) = ((end.x as i32) >> 4, (end.y as i32) >> 4);
        // `Utils.PlotLine(p0, p1, plot)` — jump defaults true (`Utils.cs:2351`).
        plot_line(x0, y0, x1, y1, true, &mut |x, y| {
            // `:80295-80297` — the in-world + liquid gate.
            if !world.in_bounds(x, y) {
                return false;
            }
            let Some(t) = world.tile(x, y) else {
                return false;
            };
            if t.liquid == 0 {
                return false;
            }
            // `:80299-80306` — the Next(4) gate; on 0 the C# requests the
            // StormlightningWindup particle (draw-only replay, C0407) and
            // calls `Lighting.AddLight(x, y, 1, 1, 1)`.
            if rng.next_range(0, 4) == 0 {
                storm_lightning_windup_draws(rng);
                p.wants_ai_lights.push((x, y, [1.0, 1.0, 1.0]));
            }
            true
        });
    }
}

/// `Utils.PlotLine` (`Utils.cs:2351-2405`) — the Bresenham walk with the
/// `jump: false` double-plot on the minor-axis step; `plot` returns false
/// to abort (the `TileActionAttempt` convention). The `npc_ai_town` twin
/// is private; this copy serves the lightning walks (the third-copy
/// precedent: the town module's own is byte-identical). `pub(crate)`:
/// the pool's `storm_lightning_collision_check` shares it.
pub(crate) fn plot_line(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    jump: bool,
    plot: &mut dyn FnMut(i32, i32) -> bool,
) -> bool {
    if x0 == x1 && y0 == y1 {
        return plot(x0, y0);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (x0, y0, x1, y1);
    let flag = (y1 - y0).abs() > (x1 - x0).abs();
    if flag {
        std::mem::swap(&mut x0, &mut y0);
        std::mem::swap(&mut x1, &mut y1);
    }
    let num = (x1 - x0).abs();
    let num2 = (y1 - y0).abs();
    let mut num3 = num / 2;
    let mut num4 = y0;
    let num5 = if x0 < x1 { 1 } else { -1 };
    let num6 = if y0 < y1 { 1 } else { -1 };
    let mut i = x0;
    while i != x1 {
        if flag {
            if !plot(num4, i) {
                return false;
            }
        } else if !plot(i, num4) {
            return false;
        }
        num3 -= num2;
        if num3 >= 0 {
            i += num5;
            continue;
        }
        num4 += num6;
        if !jump {
            if flag {
                if !plot(num4, i) {
                    return false;
                }
            } else if !plot(i, num4) {
                return false;
            }
        }
        num3 += num;
        i += num5;
    }
    true
}

/// `WorldGen.IsTileALeafyTreeTop` (`WorldGen.cs:29981-29995`): an active
/// `GetsCheckedForLeaves` tile whose frame marks a leafy top (323 frameX>=88,
/// or frameX 22 + frameY 198..242).
fn is_tile_a_leafy_tree_top(t: &tr_core::tile::Tile) -> bool {
    if t.active() && tr_core::tiledata::SET_GETS_CHECKED_FOR_LEAVES.has(t.kind) {
        if t.kind == 323 && t.frame_x >= 88 {
            return true;
        }
        if t.frame_x == 22 && (198..=242).contains(&t.frame_y) {
            return true;
        }
    }
    false
}

/// `Kill()`'s Torch God helper dust arm (`Projectile.cs:72115-72136`, the
/// `type == 1084` arm): `num17 = TorchID.Dust[(int)ai[0]]`, 40 dust, each
/// `Dust.NewDust(..., 4, 4, num17, 0, 0, 100)` spending its six `NewDust`
/// internals + the per-type `Next(-10, 6)` tweak (`Dust.cs:177-197`,
/// `:221-226`) before the `Next(3)` noGravity pick (`:72124`). The LIVE arrival
/// arm (bodies + draws) runs inline in [`ai_torch_god_helper`] ahead of the
/// 4-dust trail (A04-0148); non-arrival 1084 deaths still run through the
/// death-dust lane (`projectile_death_dust.rs`, `1084`). This draw-only helper
/// is kept as the c17827/c17831/c17832 witness of the NewDust-internals +
/// Next(3) sequence and is not called from the Kill hook. The 1098/1123
/// (`:71901-71910`) and 1020/1105 (`:72009-72062`) and 1115 (`:77084-77098`)
/// bursts are owned by the death-dust lane (1115's occluded-release kill is
/// inline in [`ai_glacier_fang_shot_post`], A04-0149).
#[allow(dead_code)] // test-only witness: the live 1084 arm is death_bursts' 1084
pub(crate) fn torch_god_helper_kill_draws(p: &Projectile, rng: &mut dyn DropRng) {
    let dust_type = TORCH_DUST[(p.ai[0] as usize).min(TORCH_DUST.len() - 1)];
    for _ in 0..40 {
        new_dust_direct_draws(rng, dust_type, 4, 4);
        let _ = rng.next_range(0, 3);
    }
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value below is hand-derived from the cited C# lines.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::{proj_data, ANTLION_CLAW, STYLIST_SCISSORS, TORCH_GOD_HELPER, STORM_LIGHTNING, LIGHTNING_STRIKE_SHOT, ARC_SURGE, DIGTOISE, TRUSTY_DIGTOISE, REMOTE_CONTROL_CAR, GLACIER_FANG_SHOT, CHLOROPHYTE_CLAYMORE_BLADE_SLAM};
    use tr_core::tile_light::FastRandom;
    use tr_core::World;

    fn air() -> World {
        World::new("t".into(), 200, 200)
    }

    fn spawn_ctx(w: &World) -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        }
    }

    /// A bare slot carrying its SetDefaults row slice (the special-bullets
    /// `proj` helper shape — the struct has private bookkeeping fields).
    fn slot(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("the W4-d21 row");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(160.0, 160.0);
        p.w = d.w;
        p.h = d.h;
        p.tile_collide = d.tile_collide;
        p.alpha = d.alpha;
        p.scale = d.scale;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.max_penetrate = d.penetrate;
        p.extra_updates = d.extra_updates;
        p.uses_local_immunity = d.uses_local_immunity;
        p.local_hit_cooldown = d.local_hit_cooldown;
        p.uses_id_static_immunity = d.uses_id_static_immunity;
        p.id_static_hit_cooldown = d.id_static_hit_cooldown;
        p.melee = d.melee;
        p.magic = d.magic;
        p
    }

    /// The rows are the verbatim SetDefaults slices (the cited arms).
    #[test]
    fn w4_d21_the_rows_are_verbatim() {
        let claw = proj_data(ANTLION_CLAW).unwrap();
        assert_eq!((claw.w, claw.h, claw.ai_style, claw.penetrate), (26.0, 26.0, 201, 1));
        assert!(claw.melee, ":10102");
        let scissors = proj_data(STYLIST_SCISSORS).unwrap();
        assert_eq!((scissors.w, scissors.h, scissors.ai_style, scissors.penetrate), (28.0, 28.0, 201, 2));
        let torch = proj_data(TORCH_GOD_HELPER).unwrap();
        assert_eq!((torch.w, torch.h, torch.ai_style, torch.extra_updates, torch.time_left), (4.0, 4.0, 202, 2, 300));
        assert!(!torch.tile_collide, ":10123");
        let storm = proj_data(STORM_LIGHTNING).unwrap();
        assert_eq!((storm.w, storm.h, storm.ai_style), (16.0, 16.0, 203));
        assert!(storm.trap && storm.ignore_water && storm.net_important, ":10178-10182");
        let strike = proj_data(LIGHTNING_STRIKE_SHOT).unwrap();
        assert!(!strike.tile_collide && strike.magic && strike.ignore_water, ":10431-10435");
        let surge = proj_data(ARC_SURGE).unwrap();
        assert_eq!(surge.time_left, 1, ":10445");
        assert!(surge.uses_id_static_immunity && surge.id_static_hit_cooldown == 10, ":10447-10448");
        let dig = proj_data(DIGTOISE).unwrap();
        assert_eq!((dig.w, dig.h, dig.ai_style, dig.alpha), (34.0, 34.0, 204, 255));
        assert!(dig.net_important, ":10248");
        let car = proj_data(REMOTE_CONTROL_CAR).unwrap();
        assert_eq!((car.w, car.h, car.ai_style), (26.0, 26.0, 205));
        assert!(car.tile_collide, ":10300");
        let fang = proj_data(GLACIER_FANG_SHOT).unwrap();
        assert_eq!((fang.w, fang.h, fang.ai_style), (10.0, 10.0, 208));
        assert!(fang.magic && fang.ignore_water && fang.uses_local_immunity, ":10407-10411");
        assert_eq!(fang.local_hit_cooldown, -1, ":10411");
        let slam = proj_data(CHLOROPHYTE_CLAYMORE_BLADE_SLAM).unwrap();
        assert_eq!((slam.w, slam.h, slam.ai_style, slam.penetrate, slam.time_left), (16.0, 16.0, 209, -1, 5));
        assert!(!slam.tile_collide && slam.melee && slam.alpha == 255, ":10585-10593");
    }

    /// AI_209: the box resize from ai[1]/ai[2], the age counter, the >20 kill.
    #[test]
    fn w4_d21_the_blade_slam_resizes_and_ages() {
        let mut p = slot(CHLOROPHYTE_CLAYMORE_BLADE_SLAM);
        p.ai[1] = 40.0;
        p.ai[2] = 24.0;
        ai_claymore_blade_slam(&mut p);
        assert_eq!((p.w, p.h), (40.0, 24.0), ":70696-70697");
        assert_eq!(p.ai[0], 1.0, ":70698");
        assert!(p.active);
        // 20 more ticks: ai[0] reaches 21 → the kill.
        for _ in 0..20 {
            ai_claymore_blade_slam(&mut p);
        }
        assert_eq!(p.ai[0], 21.0);
        assert!(!p.active, ":70699-70702");
        assert_eq!(p.time_left, 0);
    }

    /// AI_201: the first-tick spin latch, the 15-tick straight flight then
    /// the drag/gravity, the return-state fade.
    #[test]
    fn w4_d21_the_thrown_melee_spins_flies_and_fades() {
        let mut p = slot(ANTLION_CLAW);
        p.vel = Vec2::new(6.0, -2.0);
        p.direction = 1;
        let mut rng = FastRandom::new(7);
        // Tick 1: the spin latch + the rotation += 0.45, ai[0] → 1.
        ai_thrown_melee(&mut p, &mut rng);
        assert_eq!(p.local_ai[0], 1.0, ":40628");
        assert_eq!(p.ai[0], 1.0, ":40640");
        // The spin: rot = NextFloat*2π + 0.45 (the latch set it first).
        // 15 more ticks: ai[0] reaches 16, still flying (no drag yet at 15).
        for _ in 0..15 {
            ai_thrown_melee(&mut p, &mut rng);
        }
        assert_eq!(p.ai[0], 16.0);
        // Tick 17: ai[0] > 15 → the drag + gravity, ai[0] stays 16.
        let vx_before = p.vel.x;
        ai_thrown_melee(&mut p, &mut rng);
        assert!((p.vel.x - vx_before * 0.95).abs() < 1e-5, ":40635");
        assert_eq!(p.ai[0], 16.0, "the count freezes past 15");
        // The return state: ai[1] = 1 → the fade.
        p.ai[1] = 1.0;
        p.alpha = 250;
        ai_thrown_melee(&mut p, &mut rng);
        assert!(!p.tile_collide && p.damage == 0, ":40644-40645");
        assert_eq!(p.alpha, 257, ":40647");
        assert!(!p.active, ":40648-40651");
    }

    /// AI_202: the torch-tile seek + reframe + kill on arrival.
    #[test]
    fn w4_d21_the_torch_helper_seeks_and_reframes() {
        let mut w = air();
        // A torch (type 4) at tile (20, 20).
        let i = w.index(20, 20);
        w.tiles[i].kind = 4;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = slot(TORCH_GOD_HELPER);
        p.ai[0] = 3.0; // the favour style
        p.ai[1] = 20.0;
        p.ai[2] = 20.0;
        // Place the helper within 16 px of the torch centre (328, 328).
        p.pos = Vec2::new(326.0, 326.0);
        let mut rng = FastRandom::new(7);
        let ctx = spawn_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        ai_torch_god_helper(&mut p, &mut w, &mut rng, &mut dust, &ctx, [0, 0, 0]);
        assert!(p.kill_dust_emitted, "A04-0148: the arrival kill ran inline");
        assert!(!p.active, ":39926");
        assert_eq!(p.vel, Vec2::ZERO, ":39920");
        assert_eq!(w.tiles[i].frame_y, 66, "ai[0]*22 = 3*22 (:39923)");
        // `:40590-40594` — the reframe never touches `netUpdate` (the C#
        // sends `NetMessage.SendTileSquare` instead; c1898).
        assert!(!p.net_update, "C# AI_202 never sets netUpdate");
        let active = dust.slots().iter().filter(|d| d.active).count();
        assert_eq!(active, 44, "A04-0148: 40 kill burst + C0405: 4 trail bodies");
    }

    /// A04-0148 / `Projectile.cs:40595` → `:72115-72136` — on the arrival
    /// tick the 1084 `Kill()` 40-dust burst spends its draws BEFORE the AI
    /// tail's 4-dust trail (`:40602-40620`), not after it.
    #[test]
    fn a04_0148_torch_helper_kill_burst_draws_precede_the_trail() {
        let mut w = air();
        let i = w.index(20, 20);
        w.tiles[i].kind = 4;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = slot(TORCH_GOD_HELPER);
        p.ai[0] = 3.0; // TorchID.Dust[3] = 61 (per-type tweak: Next(-10, 6))
        p.ai[1] = 20.0;
        p.ai[2] = 20.0;
        p.pos = Vec2::new(326.0, 326.0);
        let mut rng = FastRandom::new(7);
        let ctx = spawn_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        ai_torch_god_helper(&mut p, &mut w, &mut rng, &mut dust, &ctx, [0, 0, 0]);
        assert!(p.kill_dust_emitted);
        // Expected stream: 40× (six NewDust internals + the type-61 tweak +
        // Next(3)), THEN 4× (the same six + tweak + Next(3)) trail.
        let mut exp = FastRandom::new(7);
        let mut spend = |count: usize| {
            for _ in 0..count {
                exp.next_range(0, 1); // position X: max(4, 5) - 4
                exp.next_range(0, 1); // position Y
                exp.next_range(-20, 21); // velocity X
                exp.next_range(-20, 21); // velocity Y
                exp.next_range(0, 3); // frame Y
                exp.next_range(-20, 21); // scale
                exp.next_range(-10, 6); // Dust.cs:221-226 tweak (id 61)
                exp.next_range(0, 3); // noGravity pick
            }
        };
        spend(40); // Kill_Inner 1084 burst first
        spend(4); // AI tail trail second
        assert_eq!(rng.seed, exp.seed, ":40595 bursts before :40602 trail");
    }

    /// AI_203: the target lock + the MoveTowards + the age kill.
    #[test]
    fn w4_d21_the_storm_lightning_locks_and_seeks() {
        let mut p = slot(LIGHTNING_STRIKE_SHOT);
        p.pos = Vec2::new(160.0, 160.0); // centre (168, 168)
        // An NPC whose box contains the bolt centre → closest-point dist 0.
        let mut n = crate::npc::Npc::spawn_slime_sky(168.0, 168.0, crate::npc::SlimeVariant::Blue);
        n.max_hp = 40;
        n.hp = 40;
        n.x = 160.0;
        n.y = 160.0;
        let mut rng = FastRandom::new(7);
        let _ = ai_storm_lightning(&mut p, &air(), &[n], None, None, &mut rng);
        // The acquire locked the NPC (ai[0] = its index 0).
        assert_eq!(p.ai[0], 0.0, ":40390");
        assert_eq!(p.ai[1], 1.0, ":40442");
        assert!(p.active);
    }

    /// AI_203: the age cap kills the bolt (240 for the trap, 30 for 1117).
    #[test]
    fn w4_d21_the_storm_lightning_dies_at_the_age_cap() {
        let mut p = slot(LIGHTNING_STRIKE_SHOT);
        // The no-lock sentinel: `UnpackTargetIndex` (`:40567-40579`) reads
        // ai[0] = -1 as "no target yet"; the row's spawn default carries it
        // (the `Projectile.NewProjectile` ai0 default), so the acquire scan
        // (empty here) falls through to the age tick instead of the
        // lost-target `Kill()`.
        p.ai[0] = -1.0;
        p.ai[1] = 29.0; // one tick from the 30 cap
        let mut rng = FastRandom::new(7);
        let kill = ai_storm_lightning(&mut p, &air(), &[], None, None, &mut rng);
        assert!(matches!(kill, StormLightningKill::Age), "c17786: synchronous kill hook");
        assert_eq!(p.ai[1], 30.0);
        assert!(!p.active, ":40443-40446");
    }

    /// c17782 — AI_203's acquire radius/localAI[2] skip counter read
    /// `Main.Difficulty < Legendary` (`:40313-40314`): 14 / 5 below, 32 / 0
    /// on Master (game_mode 2) + For the Worthy.
    #[test]
    fn c17782_the_storm_lightning_uses_the_legendary_row() {
        // The player's hitbox left edge sits 20 px right of the bolt centre
        // (between the 14 and 32 radii).
        let mut pl = crate::player::Player::spawn(&air());
        pl.x = 188.0;
        pl.y = 168.0 - pl.height * 0.5;
        pl.dead = false;
        let mut classic = slot(STORM_LIGHTNING);
        classic.ai[0] = -1.0;
        let mut rng = FastRandom::new(7);
        let _ = ai_storm_lightning(&mut classic, &air(), &[], Some(&pl), None, &mut rng);
        assert_eq!(classic.ai[0], -1.0, "14 px radius: not acquired");
        assert_eq!(classic.local_ai[2], 0.0, "outside 14 px: no skip-counter tick");
        let mut w = air();
        w.game_mode = 2;
        w.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let mut legendary = slot(STORM_LIGHTNING);
        legendary.ai[0] = -1.0;
        let mut rng = FastRandom::new(7);
        let _ = ai_storm_lightning(&mut legendary, &w, &[], Some(&pl), None, &mut rng);
        assert_eq!(legendary.ai[0], -2.0, "32 px radius + num4 0: player 0 locked");
        assert!(legendary.net_update);
    }

    /// c17784 — the 1117 no-target steer aims at the live `Main.MouseWorld`
    /// (`:40411`), not `Player.channel_target` (ZERO for the Lightning Strike).
    #[test]
    fn c17784_the_lightning_strike_steers_to_mouse_world() {
        let mut p = slot(LIGHTNING_STRIKE_SHOT);
        p.ai[0] = -1.0;
        // centre (168, 168); cursor 100 px right -> clamped to 16 px/tick.
        let mut rng = FastRandom::new(7);
        let kill = ai_storm_lightning(
            &mut p,
            &air(),
            &[],
            None,
            Some(Vec2::new(268.0, 168.0)),
            &mut rng,
        );
        assert!(matches!(kill, StormLightningKill::None));
        assert!((p.vel.x - 16.0).abs() < 1e-4 && p.vel.y.abs() < 1e-4, "{:?}", p.vel);
        assert!(p.net_update);
    }

    /// c17783 — the acquire scan uses the int-truncated `Entity.Hitbox`
    /// origin (`Entity.cs:171-176`): left edge 182.4 truncates to 182 -> the
    /// closest point is exactly 14 px from the bolt centre (the float origin
    /// would read 14.4 and miss the `<= 14` gate).
    #[test]
    fn c17783_the_acquire_scan_truncates_the_hitbox_origin() {
        let mut pl = crate::player::Player::spawn(&air());
        pl.x = 182.4;
        pl.y = 150.0;
        pl.dead = false;
        let mut p = slot(STORM_LIGHTNING);
        p.ai[0] = -1.0;
        let mut rng = FastRandom::new(7);
        let _ = ai_storm_lightning(&mut p, &air(), &[], Some(&pl), None, &mut rng);
        assert_eq!(p.local_ai[2], 1.0, "truncated origin hits the <= 14 gate");
    }

    /// c17789/c17790/c17793/c17796 — AI_203 dust internals: the 1117
    /// no-target branch spends NewDustPerfect(306) + CloneDust (12 draws,
    /// `:40423`/`:40437`); each taken dust puff spends C# 16 (windup) / 13
    /// (release) / 11 (spark) draws including the NewDust/CloneDust/HackFrame
    /// internals (`:40479-40523`).
    #[test]
    fn c17789_the_storm_lightning_dust_spends_the_new_dust_and_clone_internals() {
        struct ScriptRng {
            calls: Vec<(&'static str, i32, i32)>,
        }
        impl DropRng for ScriptRng {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.calls.push(("range", min, max));
                0
            }
            fn next_float(&mut self) -> f32 {
                self.calls.push(("float", 0, 0));
                0.0
            }
        }
        // The 0x0 NewDust box (clamped to 5x5): Next(1), Next(1), Next(-20,21),
        // Next(-20,21), Next(3), Next(-20,21) (`Dust.cs:160-197`).
        let dust0 = [
            ("range", 0, 1),
            ("range", 0, 1),
            ("range", -20, 21),
            ("range", -20, 21),
            ("range", 0, 3),
            ("range", -20, 21),
        ];
        // The 16x16 NewDustDirect box (p.w/p.h): Next(12) twice on the axes.
        let dust16 = [
            ("range", 0, 12),
            ("range", 0, 12),
            ("range", -20, 21),
            ("range", -20, 21),
            ("range", 0, 3),
            ("range", -20, 21),
        ];
        let mut p = slot(LIGHTNING_STRIKE_SHOT);
        p.ai[0] = -1.0;
        p.ai[1] = 0.0;
        let mut rng = ScriptRng { calls: Vec::new() };
        let kill = ai_storm_lightning(&mut p, &air(), &[], None, None, &mut rng);
        assert!(matches!(kill, StormLightningKill::None));
        ai_storm_lightning_tail(&mut p, &mut rng);
        assert_eq!(&rng.calls[..6], &dust0, ":40423 NewDustPerfect(306)");
        assert_eq!(&rng.calls[6..12], &dust0, ":40437 CloneDust");
        assert_eq!(rng.calls[12], ("float", 0, 0), ":40466 particle gate");
        // C0407 — the taken windup gate runs Spawn_StormLightningWindup:
        // call 13 = phase NextFloat (:977), call 14 = Next(1, 3) (:978).
        // ScriptRng returns 0 for Next(1, 3), so the loop body runs 0 times.
        assert_eq!(rng.calls[13], ("float", 0, 0), ":977 windup phase");
        assert_eq!(rng.calls[14], ("range", 1, 3), ":978 windup count");
        // Windup puff 1 (calls 15..=32): gate 2 + NewDustDirect 6 +
        // RotatedByRandom pair 2 + NextFloatDirection 1 + Next(3) 1 + CloneDust 6.
        assert_eq!(rng.calls[15], ("range", 0, 4));
        assert_eq!(rng.calls[16], ("float", 0, 0));
        assert_eq!(&rng.calls[17..23], &dust16, ":40479 NewDustDirect(306)");
        assert_eq!(rng.calls[26], ("range", 0, 3), ":40483 noGravity");
        assert_eq!(&rng.calls[27..33], &dust0, ":40485 CloneDust");
        // Release puff 1 (calls 71..=85): gate 2 + NewDustPerfect 6 +
        // Next(3) 1 + CloneDust 6.
        assert_eq!(&rng.calls[71..77], &dust0, ":40495 NewDustPerfect(306)");
        assert_eq!(rng.calls[77], ("range", 0, 3), ":40499 noGravity");
        assert_eq!(&rng.calls[78..84], &dust0, ":40501 CloneDust");
        // Spark puff 1 (calls 101..=113): gate 2 + NewDustPerfect(226) 6 +
        // HackFrame(278) Next(3) 1 + 2 NextFloat + NextVector2Circular 2.
        assert_eq!(&rng.calls[101..107], &dust0, ":40510 NewDustPerfect(226)");
        assert_eq!(rng.calls[107], ("range", 0, 3), ":40511 HackFrame(278)");
        assert_eq!(rng.calls.len(), 125, ":40423-40523 taken-branch draw total (+2 windup C0407)");
    }

    /// AI_205: the input-bit pack + the ground drive.
    #[test]
    fn w4_d21_the_rc_car_packs_input_and_drives() {
        let mut p = slot(REMOTE_CONTROL_CAR);
        p.pos = Vec2::new(160.0, 800.0); // below the 640 space-kill
        p.vel = Vec2::new(0.0, 0.0);
        let mut pl = crate::player::Player::spawn(&air());
        pl.held_item_kind = 5738;
        pl.control_right = true;
        let mut rng = FastRandom::new(7);
        ai_remote_control_car(&mut p, &air(), Some(&pl), &mut rng);
        // The right bit (1<<1) packed into ai[0].
        assert_eq!(p.ai[0], 2.0, ":38766-38769");
        assert!(p.active);
        assert_eq!(p.time_left, 2, ":39113");
        // a07-rc-01-1 — the ground arm queues the tracked `SoundID.RCCar`
        // engine loop (`PlayTrackedLoopedSound`, `:38942`); the pool's
        // tracked layer owns the ensure/follow.
        assert!(matches!(
            p.wants_tracked,
            Some(crate::projectile::ProjTrackedCue::EngineLoop { style: "RCCar", .. })
        ));
    }

    /// AI_205 landing dust (a07-003): `Projectile.cs:39091-39101` — on the
    /// ground with a direction bit held, a drop probe that hits a tile enters
    /// the 2-puff loop; each puff draws `NextFloat` and, when taken, the
    /// `NextVector2CircularEdge(2.5, 1)` pair plus the six
    /// `Dust.NewDustPerfect -> NewDust` internals (`Dust.cs:177-197`). A clear
    /// drop leaves the stream untouched.
    #[test]
    fn w4_d21_the_rc_car_landing_dust_consumes_the_new_dust_internals() {
        let mut pl = crate::player::Player::spawn(&air());
        pl.held_item_kind = 5738;
        pl.control_right = true;
        let empty = air();
        let mut w = air();
        // A solid row under the third drop probe: the probe at pos.y 832
        // spans 832..858 and crosses row 53 (y 848) -> num21 < 48 -> the
        // 2-puff landing loop runs.
        for tx in 8..14 {
            let i = w.index(tx, 53);
            w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut took = false;
        for seed in 0..64u64 {
            // Clear air: the 3 probes are free (num21 == 48) -> no draws.
            let mut p = slot(REMOTE_CONTROL_CAR);
            p.pos = Vec2::new(160.0, 800.0);
            let mut rng = FastRandom::new(seed);
            let seed0 = rng.seed;
            ai_remote_control_car(&mut p, &empty, Some(&pl), &mut rng);
            assert_eq!(rng.seed, seed0, "no drop hit -> no landing dust draws");
            // The tile floor: the loop draws the two NextFloat gates, then
            // per taken puff the NextVector2CircularEdge NextFloat + the six
            // `Dust.cs:177-197` internals (`:39101` `NewDustPerfect`).
            let mut q = slot(REMOTE_CONTROL_CAR);
            q.pos = Vec2::new(160.0, 800.0);
            let mut rng = FastRandom::new(seed);
            ai_remote_control_car(&mut q, &w, Some(&pl), &mut rng);
            let mut exp = FastRandom::new(seed);
            for _ in 0..2 {
                if exp.next_float() < 0.66 {
                    continue;
                }
                took = true;
                let _ = exp.next_float(); // NextVector2CircularEdge(2.5, 1)
                let _ = exp.next_range(0, 1); // position X (`Dust.cs:177`)
                let _ = exp.next_range(0, 1); // position Y (`Dust.cs:178`)
                let _ = exp.next_range(-20, 21); // velocity X (`Dust.cs:179`)
                let _ = exp.next_range(-20, 21); // velocity Y (`Dust.cs:180`)
                let _ = exp.next_range(0, 3); // frame Y (`Dust.cs:182`)
                let _ = exp.next_range(-20, 21); // scale (`Dust.cs:197`)
            }
            assert_eq!(rng.seed, exp.seed, "seed {seed}: the landing draw stream");
        }
        assert!(took, "at least one probe seed takes a landing puff");
    }

    /// AI_205: the space-height kill + the wrong-item kill.
    #[test]
    fn w4_d21_the_rc_car_dies_in_space_and_on_wrong_item() {
        let mut p = slot(REMOTE_CONTROL_CAR);
        p.pos = Vec2::new(160.0, 100.0); // above 640
        let mut rng = FastRandom::new(7);
        ai_remote_control_car(&mut p, &air(), None, &mut rng);
        assert!(!p.active, ":38733-38737");
        // The wrong-item kill.
        let mut p2 = slot(REMOTE_CONTROL_CAR);
        p2.pos = Vec2::new(160.0, 800.0);
        let mut pl = crate::player::Player::spawn(&air());
        pl.held_item_kind = 1; // not the RC Car item
        ai_remote_control_car(&mut p2, &air(), Some(&pl), &mut rng);
        assert!(!p2.active, ":38738-38740 + :38774-38777");
    }

    /// c1899 — `Projectile.cs:38753-38764`: on `!flag2 && controlJump &&
    /// velocity.Y != 0` the fly toggle plays the legacy `PlaySound(22)`
    /// (int overload, default Style 1, no draws) and spawns 2× type-226
    /// `Dust.NewDustDirect(position, width, height, 226)`, each spending its
    /// six `NewDust` internals (`Dust.cs:177-197`).
    #[test]
    fn w4_d21_the_rc_car_fly_toggle_spends_two_new_dust_calls_and_queues_22() {
        let mut p = slot(REMOTE_CONTROL_CAR);
        p.pos = Vec2::new(160.0, 800.0);
        p.vel = Vec2::new(0.0, 5.0); // velocity.Y != 0 -> the toggle branch
        let mut pl = crate::player::Player::spawn(&air());
        pl.held_item_kind = 5738;
        pl.control_jump = true;
        let mut rng = FastRandom::new(7);
        ai_remote_control_car(&mut p, &air(), Some(&pl), &mut rng);
        assert_eq!(p.ai[0] as u8 & (1 << 5), 1 << 5, "the fly bit toggled on");
        assert_eq!(
            p.wants_sound,
            Some((22, 1, -1.0, -1.0, 0.0, 1.0)),
            ":38755 — the unpositioned legacy cue (default Style 1)"
        );
        // Two type-226 boxes at the 26×26 row: 2 × six internals.
        let mut exp = FastRandom::new(7);
        for _ in 0..2 {
            exp.next_range(0, 22); // position X (`Dust.cs:177`, 26 - 4)
            exp.next_range(0, 22); // position Y (`:178`)
            exp.next_range(-20, 21); // velocity X (`:179`)
            exp.next_range(-20, 21); // velocity Y (`:180`)
            exp.next_range(0, 3); // frame Y (`:182`)
            exp.next_range(-20, 21); // scale (`:197`)
        }
        assert_eq!(rng.seed, exp.seed, "2 type-226 NewDust internals");
    }

    /// AI_208: the release scales the damage/knockback/penetrate.
    #[test]
    fn w4_d21_the_glacier_fang_release_scales() {
        let w = air();
        let mut p = slot(GLACIER_FANG_SHOT);
        p.ai[0] = 60.0; // full charge
        p.ai[1] = 0.0;
        p.damage = 10;
        p.knock_back = 2.0;
        p.vel = Vec2::new(8.0, 0.0);
        let mut pl = crate::player::Player::spawn(&w);
        // The owner centre coincides with the shot centre → can_hit true.
        pl.x = p.pos.x + p.w * 0.5 - crate::player::WIDTH * 0.5;
        pl.y = p.pos.y + p.h * 0.5 - pl.height * 0.5;
        let mut rng = FastRandom::new(7);
        // No channel → the release state. The owner-0 scale fires; the boxed
        // Damage() sits between the pre and post phases (c17775).
        let pre_ai0 = p.ai[0];
        let (dummy, release_damage, just_released, release_branch) =
            ai_glacier_fang_shot_pre(&mut p, 0, Some((160.0, 160.0)), Some(&mut pl), &mut rng);
        assert!(dummy.is_none());
        assert!(release_damage, ":37594");
        assert!(just_released && release_branch, ":37573");
        assert_eq!(p.wants_sound, Some((2, 201, 165.0, 165.0, 0.2, 1.0)), ":37576");
        let (px, py) = pl.center();
        let ctx = spawn_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        ai_glacier_fang_shot_post(
            &mut p,
            &w,
            &mut rng,
            &mut dust,
            &ctx,
            pre_ai0,
            just_released,
            release_branch,
            Vec2::new(px, py),
        );
        assert!(!p.kill_dust_emitted, "can_hit true → no inline 1115 kill burst");
        assert_eq!(p.ai[1], 1.0, ":37575");
        // num5 = Remap(60, 0, 60, 0, 1) = 1 → damage ×4, kb ×4, penetrate 3.
        assert_eq!(p.damage, 40, ":37590");
        assert!((p.knock_back - 8.0).abs() < 1e-4, ":37591");
        assert_eq!(p.penetrate, 3, ":37592-37593");
        assert_eq!(p.extra_updates, 2, ":37612-37616");
        assert!(p.tile_collide, ":37617");
        assert!(p.active, "the clear line to the owner keeps the shot");
    }

    /// A04-0149 / `Projectile.cs:37598` → `Kill_Inner` `:77084-77098` — on the
    /// release tick with the owner occluded (`can_hit` false) the 1115 dust
    /// burst spends its draws BEFORE the 15-dust release burst and the trail.
    #[test]
    fn a04_0149_glacier_fang_kill_burst_draws_precede_the_release_burst() {
        let mut w = air();
        // One solid tile between the owner centre and the shot centre makes
        // Collision.CanHit false (the tile walk steps onto (6, 10)).
        let i = w.index(6, 10);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = slot(GLACIER_FANG_SHOT); // 10×10 row box
        p.ai[0] = 60.0; // full charge → t = 1, count = 30
        p.ai[1] = 1.0; // already released
        p.vel = Vec2::new(8.0, 0.0);
        p.pos = Vec2::new(160.0, 160.0); // centre (165, 165) = tile (10, 10)
        let mut rng = FastRandom::new(7);
        let ctx = spawn_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        ai_glacier_fang_shot_post(
            &mut p,
            &w,
            &mut rng,
            &mut dust,
            &ctx,
            60.0,
            true,
            true,
            Vec2::new(48.0, 165.0), // tile (3, 10), solid tile (6, 10) between
        );
        assert!(p.kill_dust_emitted, "the occluded release kills inline");
        assert!(!p.active, ":37598");
        let active = dust.slots().iter().filter(|d| d.active).count();
        assert_eq!(active, 30, "10 + (int)(20 * 1) = 30 dust-197 bodies");
        // Expected stream: 30× (six NewDust internals for type 197 + the
        // velocity NextFloat), then the 15-dust release loop (Next(2), taken
        // branch: six internals + 2 + 1), then the trail gate Next(3) with
        // its taken branch (six internals; ai[1] == 1 → no circular pair).
        let mut exp = FastRandom::new(7);
        for _ in 0..30 {
            exp.next_range(0, 6); // position X: w=10 → Next(6)
            exp.next_range(0, 6); // position Y
            exp.next_range(-20, 21); // velocity X
            exp.next_range(-20, 21); // velocity Y
            exp.next_range(0, 3); // frame Y
            exp.next_range(-20, 21); // scale
            exp.next_float(); // `:77095` velocity blend
        }
        for _ in 0..15 {
            if exp.next_range(0, 2) == 0 {
                exp.next_range(0, 6);
                exp.next_range(0, 6);
                exp.next_range(-20, 21);
                exp.next_range(-20, 21);
                exp.next_range(0, 3);
                exp.next_range(-20, 21);
                exp.next_float(); // NextVector2Unit angle `:1290`
                exp.next_float(); // radius
                exp.next_float(); // `:37608` velocity blend
            }
        }
        if exp.next_range(0, 3) == 0 {
            exp.next_range(0, 6);
            exp.next_range(0, 6);
            exp.next_range(-20, 21);
            exp.next_range(-20, 21);
            exp.next_range(0, 3);
            exp.next_range(-20, 21);
        }
        assert_eq!(rng.seed, exp.seed, ":37598 Kill burst before :37600 release burst");
    }

    /// AI_204: the idle appear fades the alpha in and counts to the dig.
    #[test]
    fn w4_d21_the_digtoise_appears_then_digs() {
        let mut p = slot(DIGTOISE);
        // `WorldGen.InWorld(center, fluff: 20)` (`:39119`): the arm kills a
        // slot inside the 20-tile border, so the witness sits clear of it
        // (tile 21 of the 200x200 test world).
        p.pos = Vec2::new(320.0, 320.0);
        p.alpha = 255;
        let mut pl = crate::player::Player::spawn(&air());
        pl.held_item_kind = 5667; // the matching staff keeps it alive
        let mut rng = FastRandom::new(7);
        let digs = ai_digtoise(&mut p, 0, &air(), Some(&pl), &mut rng, 0);
        assert!(digs.is_empty(), "the idle state digs nothing");
        assert_eq!(p.alpha, 240, "DoPalAppearEffect -15 (:39464)");
        assert_eq!(p.ai[1], 1.0, ":39213");
        assert_eq!(p.time_left, 2, ":39136");
        // 180 ticks: the idle → dig-down transition.
        for _ in 0..179 {
            ai_digtoise(&mut p, 0, &air(), Some(&pl), &mut rng, 0);
        }
        assert_eq!(p.ai[0], 1.0, ":39214-39218");
    }

    /// A04-0150 / `Projectile.cs:39142-39145` — the Digtoise's 60-tick network
    /// sync cadence: `(Main.GameUpdateCount + whoAmI) % 60 * 10 == 0` sets
    /// `netUpdate = true`; off-cadence ticks leave it untouched.
    #[test]
    fn a04_0150_digtoise_net_sync_cadence() {
        let w = air();
        let mut pl = crate::player::Player::spawn(&w);
        pl.held_item_kind = 5667;
        // whoAmI = 7 fires at GameUpdateCount ≡ 53 (mod 60); whoAmI = 0 at ≡ 0.
        for (who, update_count, want) in [
            (7usize, 53u64, true),
            (7, 113, true),
            (7, 54, false),
            (0, 0, true),
            (0, 60, true),
            (0, 1, false),
        ] {
            let mut p = slot(DIGTOISE);
            p.pos = Vec2::new(320.0, 320.0);
            p.alpha = 255;
            p.net_update = false;
            let mut rng = FastRandom::new(7);
            ai_digtoise(&mut p, who, &w, Some(&pl), &mut rng, update_count);
            assert_eq!(p.net_update, want, "who {who} count {update_count}");
        }
    }

    /// W4-d21 fold 2 — `Projectile.IsInteractable` (`Projectile.cs:80583-
    /// 80601`): the ten right-click-interactable rows. The seven pet rows
    /// feed `try_petting`; the Money Trough/Void Lens/Chester ride their own
    /// machines. WRITTEN NOT RUN.
    #[test]
    fn w4_d21_is_interactable_is_the_ten_row_set() {
        for k in [525u16, 734, 960, 1093, 1094, 1098, 1112, 1113, 1118, 1123] {
            assert!(is_interactable(k), "{k} is interactable");
        }
        for k in [0u16, 1, 266, 1091, 1092, 1117, 1122, 1129] {
            assert!(!is_interactable(k), "{k} is not interactable");
        }
    }

    /// W4-d21 fold 2 — `Projectile.GetPettingInfo` (`Projectile.cs:39493-
    /// 39518`): the offset is `-num * num2` on X where num is +1 when the
    /// pet's centre is right of the player's; num2 per type 1098/1123→48
    /// (small), 1093/1112/1118→24, 1094/1113→32, default 36. WRITTEN NOT RUN.
    #[test]
    fn w4_d21_get_petting_info_offset_table() {
        // Pet centre right of the player (200 > 100) → num = +1.
        let right = Vec2::new(200.0, 100.0);
        // 1098 digtoise: num2 48, small → offset (-48, 0).
        let i = get_petting_info(3, 1098, right, 100.0);
        assert_eq!(i.proj, 3);
        assert_eq!(i.kind, 1098);
        assert_eq!(i.offset_from_pet, (-48.0, 0.0));
        assert!(i.is_pet_small);
        assert!(!i.is_petting, "the ctor arms isPetting false (:34)");
        // 1123 trusty digtoise: same 48/small.
        assert_eq!(get_petting_info(0, 1123, right, 100.0).offset_from_pet, (-48.0, 0.0));
        // 1093/1112/1118: num2 24, not small.
        for k in [1093u16, 1112, 1118] {
            let i = get_petting_info(0, k, right, 100.0);
            assert_eq!(i.offset_from_pet, (-24.0, 0.0), "{k}");
            assert!(!i.is_pet_small, "{k}");
        }
        // 1094/1113 foxsparks: num2 32, not small.
        for k in [1094u16, 1113] {
            assert_eq!(get_petting_info(0, k, right, 100.0).offset_from_pet, (-32.0, 0.0), "{k}");
        }
        // Pet centre LEFT of the player (50 < 100) → num = -1 → offset +num2.
        let left = Vec2::new(50.0, 100.0);
        assert_eq!(get_petting_info(0, 1098, left, 100.0).offset_from_pet, (48.0, 0.0));
        // A non-pet type falls to the default num2 36.
        assert_eq!(get_petting_info(0, 999, right, 100.0).offset_from_pet, (-36.0, 0.0));
    }

    /// W4-d21 fold 2 — `AI_204`'s state-5 joy entry (`Projectile.cs:39162-
    /// 39172`): the owner petting THIS slot faces the player, sets ai[0]=5,
    /// ai[1]=0 and queues the joy cue. The else-if reset (`:39174-39180`)
    /// returns a stray state-5 to idle once the petting drops. WRITTEN NOT RUN.
    #[test]
    fn w4_d21_the_digtoise_joy_enters_state_five_and_resets() {
        let mut p = slot(DIGTOISE);
        // Clear of the `InWorld(..., 20)` kill border (`:39119`); the pet
        // centre (tile 21) sits right of the player at x=100.
        p.pos = Vec2::new(320.0, 320.0); // centre right of the player
        p.alpha = 0;
        let mut pl = crate::player::Player::spawn(&air());
        pl.held_item_kind = 5667;
        pl.x = 100.0; // player centre ~110, left of the pet centre ~217
        // Arm the petting on slot 0.
        pl.petting.is_petting = true;
        pl.petting.proj = 0;
        let mut rng = FastRandom::new(7);
        ai_digtoise(&mut p, 0, &air(), Some(&pl), &mut rng, 0);
        assert_eq!(p.ai[0], 5.0, ":39169");
        assert_eq!(p.ai[1], 1.0, "the appear branch increments (:39213)");
        // The pet faces the player: pet centre right → direction -1 (:39166).
        assert_eq!(p.direction, -1);
        assert_eq!(p.sprite_direction, -1);
        assert_eq!(p.wants_sound, Some((42, 289, p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5, 0.0, 1.0)), ":39171");
        // Drop the petting → the else-if reset returns to idle (:39174-39180).
        pl.petting.is_petting = false;
        p.wants_sound = None;
        ai_digtoise(&mut p, 0, &air(), Some(&pl), &mut rng, 0);
        assert_eq!(p.ai[0], 0.0, "the reset (:39178)");
    }

    /// c1901 — `AI_204_Digtoise`'s idle cues (`Projectile.cs:39181-39191`):
    /// `--soundDelay == -1` plays `SoundID.PalSummon` (42, 277), `-20` plays
    /// `SoundID.PalDigtoise` (42, 288), both at `Center`.
    #[test]
    fn w4_d21_the_digtoise_idle_sounds_queue_at_minus_one_and_minus_twenty() {
        let mut p = slot(DIGTOISE);
        p.pos = Vec2::new(320.0, 320.0); // centre (337, 337)
        p.alpha = 0;
        let mut pl = crate::player::Player::spawn(&air());
        pl.held_item_kind = 5667;
        let mut rng = FastRandom::new(7);
        // 0 -> -1: PalSummon (`:39187-39190`).
        ai_digtoise(&mut p, 0, &air(), Some(&pl), &mut rng, 0);
        assert_eq!(p.sound_delay, -1);
        assert_eq!(
            p.wants_sound,
            Some((42, 277, 337.0, 337.0, 0.0, 1.0)),
            ":39187-39190 — PalSummon at Center"
        );
        // -19 -> -20: PalDigtoise (`:39183-39186`).
        p.wants_sound = None;
        p.sound_delay = -19;
        ai_digtoise(&mut p, 0, &air(), Some(&pl), &mut rng, 0);
        assert_eq!(p.sound_delay, -20);
        assert_eq!(
            p.wants_sound,
            Some((42, 288, 337.0, 337.0, 0.0, 1.0)),
            ":39183-39186 — PalDigtoise at Center"
        );
        // Any other value stays silent.
        p.wants_sound = None;
        p.sound_delay = -5;
        ai_digtoise(&mut p, 0, &air(), Some(&pl), &mut rng, 0);
        assert_eq!(p.sound_delay, -6);
        assert_eq!(p.wants_sound, None);
    }

    /// c1902/c1901 — the dig's type-213 `Dust.NewDustDirect` burst
    /// (`Projectile.cs:39362-39376`): each of the 3 dust spends the six
    /// `NewDust` internals (`Dust.cs:177-197`) then the explicit `Next(3)`
    /// scale/fadeIn pick; the same tick's dig-cooldown gate plays
    /// `SoundID.Item199` (`:39333-39337`).
    #[test]
    fn w4_d21_the_digtoise_dig_dust_spends_new_dust_internals_and_queues_item199() {
        let mut w = air();
        // The dig-down probe: bottom (337, 354) - 15 -> tile (21, 21)
        // (`:39146`); the solid-ahead scan reads row 22, columns 20..=22
        // (`:39339-39348`).
        for tx in 20..=22 {
            let i = w.index(tx, 22);
            w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = slot(DIGTOISE);
        p.pos = Vec2::new(320.0, 320.0); // centre (337, 337)
        p.alpha = 0;
        p.ai[0] = 1.0; // dig down (`flag2`)
        p.ai[1] = 41.0; // past the 40-tick windup
        p.sound_delay = 0; // `<= 0` fires Item199 and re-arms to 10
        let mut pl = crate::player::Player::spawn(&air());
        pl.held_item_kind = 5667;
        let mut rng = FastRandom::new(7);
        let digs = ai_digtoise(&mut p, 0, &w, Some(&pl), &mut rng, 0);
        assert!(digs.is_empty(), "ai[1] = 42 < 70 returns before the cell scan");
        assert_eq!(p.sound_delay, 10, ":39335 — the cooldown re-arm");
        assert_eq!(
            p.wants_sound,
            Some((2, 199, 337.0, 337.0, 0.0, 1.0)),
            ":39336 — Item199 at Center"
        );
        // Replay the 3 dust: width 34 -> Next(30), height/2 17 -> Next(13),
        // then the velocity pair, frame Next(3), scale Next(-20,21) and the
        // explicit Next(3).
        let mut exp = FastRandom::new(7);
        for _ in 0..3 {
            exp.next_range(0, 30); // `Dust.cs:177` (34.max(5) - 4)
            exp.next_range(0, 13); // `Dust.cs:178` (17.max(5) - 4)
            exp.next_range(-20, 21); // `:179`
            exp.next_range(-20, 21); // `:180`
            exp.next_range(0, 3); // `:182`
            exp.next_range(-20, 21); // `:197`
            exp.next_range(0, 3); // `:39367`
        }
        assert_eq!(rng.seed, exp.seed, "3 dust x (6 internals + Next(3))");
        assert_eq!(p.ai[1], 42.0);
    }

    /// Folds 3+4 — the 1091 kill in AIR: the storm bolt reaches the
    /// centre untruncated (flag6 true → localAI[0] = 1, `:71978`), the
    /// penetration opens, and the hitbox's points close on the centre.
    /// The slot does NOT resize (the C# never resizes in this arm).
    #[test]
    fn w4_d21_the_storm_kill_generates_the_bolt_and_opens_penetration() {
        let w = air();
        let mut p = slot(STORM_LIGHTNING);
        p.pos = Vec2::new(160.0, 160.0); // centre (168, 168)
        p.ai[2] = 42.0; // the bolt seed
        let mut rng = FastRandom::new(7);
        let (hb, spawns) = storm_lightning_kill(&mut p, &w, None, &mut rng);
        assert_eq!(p.local_ai[0], 1.0, ":71978 — no tile hit, no liquid");
        assert_eq!((p.max_penetrate, p.penetrate), (-1, -1), ":71984-71985");
        assert_eq!((p.w, p.h), (16.0, 16.0), "no resize in the C# arm");
        assert!(spawns.is_empty(), "no leafy tree top under the centre");
        assert_eq!(hb.point_size, (16, 16), ":71987");
        assert!(!hb.points.is_empty());
        let last = *hb.points.last().unwrap();
        assert!(last.distance(Vec2::new(168.0, 168.0)) < 16.0);
        // The same seed re-generates the same path (the LCG determinism).
        let mut p2 = slot(STORM_LIGHTNING);
        p2.pos = Vec2::new(160.0, 160.0);
        p2.ai[2] = 42.0;
        let (hb2, _) = storm_lightning_kill(&mut p2, &w, None, &mut rng);
        assert_eq!(hb.points, hb2.points);
    }

    /// Folds 3+4 — the 1091 kill through a SOLID row: the bolt truncates
    /// (flag6 false), the slot RE-CENTERS on the bolt's last position
    /// (`:71975`), localAI[0] = 2 (`:71978`). The 1117's generator phases
    /// through the same row (SolidTileCollision false) — localAI[0] = 1.
    #[test]
    fn w4_d21_the_storm_kill_recenters_on_the_truncated_bolt() {
        let mut w = air();
        for x in 0..w.width {
            let i = w.index(x, 5);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = slot(STORM_LIGHTNING);
        p.pos = Vec2::new(160.0, 160.0);
        p.ai[2] = 42.0;
        let mut rng = FastRandom::new(7);
        let (hb, _) = storm_lightning_kill(&mut p, &w, None, &mut rng);
        assert_eq!(p.local_ai[0], 2.0, ":71978 — the tile hit");
        let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        let last = *hb.points.last().unwrap();
        assert_eq!(center, last, ":71975 — base.Center = the last position");
        assert!((64.0..112.0).contains(&center.y), "the re-centre sits at/above the row");
        // The 1117 phases through (its generator has no tile collision).
        let mut q = slot(LIGHTNING_STRIKE_SHOT);
        q.pos = Vec2::new(160.0, 160.0);
        q.ai[2] = 42.0;
        let (hb2, _) = storm_lightning_kill(&mut q, &w, None, &mut rng);
        assert_eq!(q.local_ai[0], 1.0, ":323 — the 1117 keeps the no-hit state");
        let qc = Vec2::new(q.pos.x + q.w * 0.5, q.pos.y + q.h * 0.5);
        assert_eq!(qc, Vec2::new(168.0, 168.0), "no re-centre for the 1117");
        // `SolidTileCollision = false` (`:305-324`) is the witness: the
        // 1117's walk crosses the row the 1091 stops at. Its configured
        // Length is SHORTER (750 vs 1000), so the point COUNT is smaller
        // even untruncated — the faithful check is that the phased bolt
        // passes BELOW the 1091's truncated last point (the re-centred row).
        assert!(
            hb2.points.iter().any(|q| q.y > last.y + 16.0),
            "the phased bolt walks past the solid row the 1091 stops at"
        );
    }

    /// Folds 3+4 — the liquid centre: localAI[0] = 3 (`:71981-71982`)
    /// and the electrification walks consume their Next(4) draws on the
    /// stream (one per liquid cell plotted, `:80299`), plus the conditional
    /// windup particle draws when the gate hits 0 (C0407). The witness
    /// mirrors the 39 radial walks over the same single-liquid-cell world
    /// and replays one Next(4) per plotted liquid cell and the taken-branch
    /// windup draws.
    #[test]
    fn w4_d21_the_liquid_kill_sets_state_three_and_draws_per_cell() {
        let mut w = air();
        let i = w.index(10, 10); // the centre cell (168/16 = 10)
        w.tiles[i].liquid = 255;
        // A second wet cell away from the origin so the walk's non-first
        // cells (and the `>> 4` floor of ToTileCoordinates) are exercised.
        let wet_idx = w.index(20, 10);
        w.tiles[wet_idx].liquid = 255;
        let mut p = slot(STORM_LIGHTNING);
        p.pos = Vec2::new(160.0, 160.0);
        p.ai[2] = 42.0;
        let mut rng = FastRandom::new(7);
        let mut witness = FastRandom::new(7);
        let (_, _) = storm_lightning_kill(&mut p, &w, None, &mut rng);
        assert_eq!(p.local_ai[0], 3.0, ":71981");
        // Mirror the walks (`:80286-80289`): the centre is (168, 168),
        // each endpoint at centre + UnitX.RotatedBy(PI*i/20)*500.
        let center = Vec2::new(168.0, 168.0);
        let (x0, y0) = (10, 10);
        let mut draws = 0;
        for i in 1..40 {
            let angle = std::f32::consts::PI * i as f32 / 20.0;
            let end = center
                + crate::bow_launch::rotated_by(Vec2::X, angle as f64) * 500.0;
            let (x1, y1) = ((end.x as i32) >> 4, (end.y as i32) >> 4);
            plot_line(x0, y0, x1, y1, true, &mut |x, y| {
                let wet = w.in_bounds(x, y) && w.tile(x, y).is_some_and(|t| t.liquid != 0);
                if wet {
                    draws += 1;
                    if witness.next_range(0, 4) == 0 {
                        storm_lightning_windup_draws(&mut witness);
                    }
                }
                wet
            });
        }
        assert!(draws >= 39, "every walk plots the liquid centre cell");
        assert_eq!(rng.seed, witness.seed, "one Next(4) per liquid cell, in walk order");
    }

    /// c1904 — `Framing.GetTileSafely(Vector2)` (`Framing.cs:410-414`)
    /// divides by 16f and truncates toward zero, unlike the `>> 4` floor of
    /// `ToTileCoordinates` (`Utils.cs:1891-1894`).
    #[test]
    fn w4_d21_tile_safely_truncates_toward_zero() {
        assert_eq!(tile_safely_of(Vec2::new(168.0, 168.0)), (10, 10));
        assert_eq!(tile_safely_of(Vec2::new(15.9, 16.0)), (0, 1));
        assert_eq!(tile_safely_of(Vec2::new(-1.0, -17.0)), (0, -1));
        assert_eq!(tile_of(Vec2::new(-1.0, -17.0)), (-1, -2));
        assert_ne!(
            tile_safely_of(Vec2::new(-1.0, -1.0)),
            tile_of(Vec2::new(-1.0, -1.0))
        );
    }

    /// c1904 — the 1091 leafy-tree-top greek-fire spawn (`Projectile.cs:
    /// 72001-72006`): `NewProjectile(..., Center, ...)` centres the spawned
    /// row by half its size (`:10943-10944`), while the pool's
    /// `spawn_with_data_owned` takes the top-left — the returned spawn
    /// coordinates are already offset.
    #[test]
    fn w4_d21_the_storm_leafy_spawns_are_top_left_coords() {
        let mut w = air();
        let i = w.index(10, 10); // centre (168, 168) -> tile (10, 10)
        w.tiles[i] = tr_core::tile::Tile { kind: 323, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        w.tiles[i].frame_x = 88; // WorldGen.IsTileALeafyTreeTop (`:29981-29995`)
        let mut p = slot(STORM_LIGHTNING);
        p.pos = Vec2::new(160.0, 160.0);
        p.ai[2] = 42.0;
        let mut rng = FastRandom::new(7);
        // A04-0132: the leafy roll moved to `storm_lightning_leafy_spawns`
        // (local-owner-gated, run after Damage by the caller).
        let spawns = storm_lightning_leafy_spawns(&p, 0, &w, &mut rng);
        assert!(!spawns.is_empty(), "the leafy-tree-top arm fired");
        let mut exp = FastRandom::new(7);
        let count = exp.next_range(2, 6);
        assert_eq!(spawns.len(), count as usize, ":72001 — Next(2, 6)");
        for (k, x, y, _vx, _vy) in &spawns {
            let row = crate::projectile::proj_data(*k).expect("the 400-402 row");
            assert_eq!(*x, 168.0 - row.w * 0.5, "kind {k}: top-left X");
            assert_eq!(*y, 168.0 - row.h * 0.5, "kind {k}: top-left Y");
            let _ = (exp.next_float(), exp.next_float()); // NextVector2Circular(5, 3)
            let kind = 400 + exp.next_range(0, 3) as u16;
            assert_eq!(*k, kind, "the Next(3) kind pick");
        }
        assert_eq!(rng.seed, exp.seed, "the spawn loop's draw order");
    }

    /// Folds 3+4 — the 1122 Arc Surge kill: localAI[0] = 2 (`:70791`),
    /// the bolt walks from the hand anchor to the centre. The hand at
    /// (168, 100) → the bolt's first position sits near the hand, the
    /// last near the centre.
    #[test]
    fn w4_d21_the_arc_surge_kill_walks_hand_to_centre() {
        let w = air();
        let mut p = slot(ARC_SURGE);
        p.pos = Vec2::new(160.0, 160.0);
        p.ai[2] = 42.0;
        let mut rng = FastRandom::new(7);
        let hand = Vec2::new(168.0, 100.0);
        let (hb, spawns) = storm_lightning_kill(&mut p, &w, Some(hand), &mut rng);
        assert_eq!(p.local_ai[0], 2.0, ":70791");
        assert_eq!((p.max_penetrate, p.penetrate), (-1, -1), ":70792-70793");
        assert!(spawns.is_empty(), "the 1122 has no greek-fire arm");
        let first = hb.points[0];
        let last = *hb.points.last().unwrap();
        assert!(first.distance(hand) < 16.0, "the bolt starts at the hand");
        assert!(last.distance(Vec2::new(168.0, 168.0)) < 16.0);
    }

    /// c17827/c17831/c17832 — `Kill()`'s 1084 arm (`Projectile.cs:72115-72136`):
    /// 40× `Dust.NewDust(..., 4, 4, TorchID.Dust[ai[0]], ...)` (6 internals +
    /// the per-type `Next(-10, 6)` tweak, `Dust.cs:221-226`) then the `Next(3)`
    /// noGravity gate (`:72124`). The 1020/1105 and 1115 bursts are owned by
    /// the death-dust lane (`projectile_death_dust.rs`), not inline here.
    #[test]
    fn w4_d21_the_torch_god_kill_draws_spend_the_dust_internals() {
        for (ai0, tweak) in [(0usize, true), (14, false)] {
            let mut p = slot(TORCH_GOD_HELPER);
            p.ai[0] = ai0 as f32;
            let mut rng = FastRandom::new(7);
            torch_god_helper_kill_draws(&p, &mut rng);
            let mut exp = FastRandom::new(7);
            for _ in 0..40 {
                exp.next_range(0, 5 - 4); // position X: max(4, 5)
                exp.next_range(0, 5 - 4); // position Y
                exp.next_range(-20, 21); // velocity X
                exp.next_range(-20, 21); // velocity Y
                exp.next_range(0, 3); // frame Y
                exp.next_range(-20, 21); // scale
                if tweak {
                    exp.next_range(-10, 6); // Dust.cs:221-226
                }
                exp.next_range(0, 3); // :72124 noGravity gate
            }
            assert_eq!(
                rng.seed, exp.seed,
                "ai0 {ai0} (dust {}, tweak {tweak})", TORCH_DUST[ai0]
            );
        }
    }

    /// The dispatch census: every new rowed style has exactly one live arm.
    /// c17842 — the scan is indentation-agnostic: it derives the top-level
    /// arm indent from the first dispatch arm (`<digit>... =>`) and breaks on
    /// a `_ =>` at that same indent, so a reindent does not empty the census.
    #[test]
    fn w4_d21_every_new_style_has_one_live_arm() {
        let src = include_str!("projectile.rs");
        let start = src.find("match data.ai_style {").expect("the dispatch");
        let body = &src[start..];
        let arm_indent = body
            .lines()
            .skip(1)
            .find_map(|line| {
                let t = line.trim_start();
                if t.starts_with(|c: char| c.is_ascii_digit()) && t.contains("=>") {
                    Some(line.len() - t.len())
                } else {
                    None
                }
            })
            .expect("the first dispatch arm");
        let mut counts = std::collections::BTreeMap::new();
        for line in body.lines().skip(1) {
            let indent = line.len() - line.trim_start().len();
            let t = line.trim_start();
            if indent != arm_indent {
                continue;
            }
            if t.starts_with("_ =>") {
                break;
            }
            let digits: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() && t[digits.len()..].trim_start().starts_with("=>") {
                *counts.entry(digits.parse::<u8>().unwrap()).or_insert(0u32) += 1;
            }
        }
        assert!(!counts.is_empty(), "the arm scan found nothing — the dispatch shape moved");
        for style in [201u8, 202, 203, 204, 205, 208, 209] {
            assert_eq!(counts.get(&style), Some(&1), "aiStyle {style} has one live arm");
        }
        // 210 was already ported; 206 lands a9 (not on this base); 207 has
        // no rowed kinds (the empty AI).
        assert_eq!(counts.get(&210), Some(&1), "aiStyle 210 keeps its arm");
    }

    /// c1903/a07-042 — `DoPalAppearEffect` (`Projectile.cs:39457-39491`):
    /// `:39473` `if (!((num2 < 1f) & withParticles)) return;` — the alpha
    /// fade (`:39463-39468`) runs regardless, `withParticles = false` skips
    /// the Hermite dust loop and its `NextVector2Circular(3,3)` draws.
    #[test]
    fn c1903_pal_appear_effect_with_particles_gate() {
        let w = air();
        let pl = crate::player::Player::spawn(&w);
        // alpha 150: num = 150 -> alpha 135; num2 = (1 - 150/255)*2 = 0.8235
        // (< 1) and num3 = (1 - 135/255)*2 = 0.9412 (>= 0.9, dust rolls).
        let mut p = slot(DIGTOISE);
        p.alpha = 150;
        let mut rng = FastRandom::new(99);
        let seed0 = rng.seed;
        do_pal_appear_effect(&mut p, &pl, false, &mut rng);
        assert_eq!(p.alpha, 135, "the fade still runs (:39463-39468)");
        assert_eq!(rng.seed, seed0, "withParticles=false returns before the dust loop (:39473)");

        // withParticles = true: the f32 0..=1 step-0.1 loop spends the six
        // `NewDust` internals per dust (0x0 -> 5x5; type 306 has no tweak),
        // then the NextVector2Circular(3,3) pair at num3 = 0.9412 >= 0.9.
        let mut p2 = slot(DIGTOISE);
        p2.alpha = 150;
        let mut rng2 = FastRandom::new(99);
        let mut exp = FastRandom::new(99);
        do_pal_appear_effect(&mut p2, &pl, true, &mut rng2);
        assert_eq!(p2.alpha, 135);
        let num3 = (1.0 - 135.0f32 / 255.0) * 2.0;
        let mut num4 = 0.0f32;
        while num4 <= 1.0 {
            let _ = exp.next(1); // position X (`Dust.cs:177`; w 0 -> 5 -> Next(1))
            let _ = exp.next(1); // position Y (`Dust.cs:178`)
            let _ = exp.next_range(-20, 21); // velocity X (`Dust.cs:179`)
            let _ = exp.next_range(-20, 21); // velocity Y (`Dust.cs:180`)
            let _ = exp.next(3); // frame Y (`Dust.cs:182`)
            let _ = exp.next_range(-20, 21); // scale (`Dust.cs:197`)
            if num3 >= 0.9 {
                let _ = exp.next_float(); // the unit angle
                let _ = exp.next_float(); // the NextVector2Circular(3,3) radius
            }
            num4 += 0.1;
        }
        assert_eq!(rng2.seed, exp.seed, "withParticles=true runs the dust loop");
        assert_ne!(rng2.seed, seed0);
    }

    /// c1903/a07-043 — `Utils.ToRotationVector2` (`Utils.cs:1733-1736`) is
    /// `new Vector2((float)Math.Cos(f), (float)Math.Sin(f))`: the trig runs
    /// in double and is narrowed to f32. `NextVector2Circular`/`Edge`
    /// (`Utils.cs:1293-1301`) both ride `NextVector2Unit` (`:1288-1291`).
    #[test]
    fn c1903_next_vector2_circular_uses_double_trig() {
        // The implementation's f64 cos/sin narrowed to f32 is the oracle here:
        // every seed must match it bit-for-bit. (The old trailing "f32 cos
        // differs from the narrowed f64 cos on some seed" witness was
        // platform-libm dependent — on MSVCRT the f32 trig agrees with the
        // narrowed f64 value on all 64 seeds — and is not an invariant.)
        for seed in 0..64u64 {
            let mut rng = FastRandom::new(seed);
            let v = next_vector2_circular(&mut rng, 1.0, 1.0);
            let mut exp = FastRandom::new(seed);
            let angle = std::f32::consts::TAU * exp.next_float();
            let unit = Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32);
            let expected = unit * Vec2::new(1.0, 1.0) * exp.next_float();
            assert_eq!(v.x.to_bits(), expected.x.to_bits(), "seed {seed} x");
            assert_eq!(v.y.to_bits(), expected.y.to_bits(), "seed {seed} y");
            let mut rng_e = FastRandom::new(seed);
            let e = next_vector2_circular_edge(&mut rng_e, 1.0, 1.0);
            assert_eq!(e.x.to_bits(), unit.x.to_bits(), "seed {seed} edge x");
            assert_eq!(e.y.to_bits(), unit.y.to_bits(), "seed {seed} edge y");
        }
    }

    /// C0405 — `Projectile.cs:40602-40620`: the Torch God helper's 4-dust
    /// trail spawns REAL bodies at `position + velocity / 4 * num5` through
    /// `Dust.NewDust` (six internals + type tweak, then `Next(3)`, velocity
    /// *= 0.3, scale *= 1.1, noLightEmittance/fullBright; type 66 gets the
    /// disco colour + noGravity). Off-screen the cull skips the NewDust
    /// internals but the `Next(3)` still draws (C# writes dust[6000]).
    #[test]
    fn a5_c0405_torch_helper_trail_spawns_real_dust_and_respects_cull() {
        let mut w = air();
        let mut p = slot(TORCH_GOD_HELPER);
        p.ai[0] = 14.0; // TorchID.Dust[14] = 66 (disco arm)
        p.ai[1] = 20.0;
        p.ai[2] = 20.0;
        p.pos = Vec2::new(64.0, 64.0);
        p.vel = Vec2::new(8.0, 0.0);
        let mut rng = FastRandom::new(7);
        let ctx = spawn_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        ai_torch_god_helper(&mut p, &mut w, &mut rng, &mut dust, &ctx, [10, 20, 30]);
        let act: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(act.len(), 4, "4 trail bodies through the live pool");
        for (i, d) in act.iter().enumerate() {
            assert_eq!(d.dust_type, 66);
            assert_eq!(
                d.position,
                Vec2::new(68.0 + 2.0 * i as f32, 68.0),
                "position + velocity / 4 * num5 + box offset 4, slot {i}"
            );
            assert!(d.no_gravity, "type 66 disco forces noGravity (:40618)");
            assert!(d.no_light_emittance && d.full_bright, ":40614-40615");
            assert_eq!(d.color, tr_core::particles::Color::new(10, 20, 30, 255));
            assert!((d.scale - 1.1 * 1.0).abs() < 0.25, "scale *= 1.1 (:40613)");
        }
        // Stream mirror: 4 × (six type-66 NewDust internals + Next(3)).
        let mut exp = FastRandom::new(7);
        for _ in 0..4 {
            exp.next_range(0, 1); // position X (max(4,5) - 4)
            exp.next_range(0, 1); // position Y
            exp.next_range(-20, 21); // velocity X
            exp.next_range(-20, 21); // velocity Y
            exp.next_range(0, 3); // frame Y
            exp.next_range(-20, 21); // scale
            exp.next_range(0, 3); // noGravity pick (:40607)
        }
        assert_eq!(rng.seed, exp.seed, "on-screen trail spends internals + Next(3)");

        // Off-screen cull: screen at (2000, 2000)..(5200, 5200), the helper at
        // (64, 64) is outside the 400-px margin → no internals, only the 4
        // unconditional Next(3) draws (C# writes the sentinel dust[6000]).
        let mut off_ctx = spawn_ctx(&w);
        off_ctx.screen_position = Vec2::new(2000.0, 2000.0);
        let mut p2 = slot(TORCH_GOD_HELPER);
        p2.ai[0] = 3.0; // TorchID.Dust[3] = 61 (tweak type)
        p2.pos = Vec2::new(64.0, 64.0);
        let mut rng2 = FastRandom::new(7);
        let mut dust2 = tr_core::particles::DustPool::new();
        ai_torch_god_helper(&mut p2, &mut w, &mut rng2, &mut dust2, &off_ctx, [0, 0, 0]);
        assert_eq!(dust2.slots().iter().filter(|d| d.active).count(), 0, "culled trail spawns nothing");
        let mut exp2 = FastRandom::new(7);
        for _ in 0..4 {
            exp2.next_range(0, 3);
        }
        assert_eq!(rng2.seed, exp2.seed, "culled trail draws only Next(3)");
    }

    /// C0406 — `AI_202` reframe gate (`:40590`): `owner == Main.myPlayer`
    /// compares `p.owner` against `local_owner`, not the literal 0.
    #[test]
    fn a5_c0406_torch_god_reframe_uses_local_owner() {
        for (local, expect) in [(2u8, true), (0u8, false)] {
            let mut w = air();
            let i = w.index(20, 20);
            w.tiles[i].kind = 4;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            let mut p = slot(TORCH_GOD_HELPER);
            p.owner = 2;
            p.ai[0] = 3.0;
            p.ai[1] = 20.0;
            p.ai[2] = 20.0;
            p.pos = Vec2::new(326.0, 326.0);
            let mut rng = FastRandom::new(7);
            let ctx = spawn_ctx(&w);
            let mut dust = tr_core::particles::DustPool::new();
            ai_torch_god_helper_owned(&mut p, &mut w, &mut rng, &mut dust, &ctx, [0, 0, 0], local);
            assert_eq!(
                w.tiles[i].frame_y,
                if expect { 66 } else { 0 },
                "owner 2 reframe under local_owner {local}"
            );
        }
    }

    /// C0406 — `AI_208` Glacier Fang: the aim refresh (`:37535`), the
    /// full-charge channel drop (`:37566`) and the release scale (`:37584`)
    /// compare `p.owner` against `local_owner`.
    #[test]
    fn a5_c0406_glacier_fang_owner_gates_use_local_owner() {
        let w = air();
        for (local, expect_release) in [(2u8, true), (0u8, false)] {
            let mut p = slot(GLACIER_FANG_SHOT);
            p.owner = 2;
            p.ai[0] = 60.0;
            p.ai[1] = 0.0;
            p.damage = 10;
            p.knock_back = 2.0;
            let mut pl = crate::player::Player::spawn(&w);
            pl.channel = false;
            let mut rng = FastRandom::new(7);
            let (_, release_damage, just_released, release_branch) = ai_glacier_fang_shot_pre_owned(
                &mut p,
                0,
                Some((160.0, 160.0)),
                Some(&mut pl),
                &mut rng,
                local,
            );
            assert_eq!(release_damage, expect_release, "local_owner {local}");
            assert!(just_released && release_branch);
            assert_eq!(p.damage, if expect_release { 40 } else { 10 }, ":37590");
        }
        for (local, expect_aim) in [(2u8, true), (0u8, false)] {
            let mut p = slot(GLACIER_FANG_SHOT);
            p.owner = 2;
            p.ai[0] = 0.0;
            p.ai[1] = 0.0;
            p.pos = Vec2::new(160.0, 160.0);
            let mut pl = crate::player::Player::spawn(&w);
            pl.channel = true;
            let (cx, cy) = pl.center();
            pl.channel_target = Vec2::new(cx + 60.0, cy);
            let mut rng = FastRandom::new(7);
            let _ = ai_glacier_fang_shot_pre_owned(
                &mut p,
                0,
                Some((cx, cy)),
                Some(&mut pl),
                &mut rng,
                local,
            );
            if expect_aim {
                assert!(
                    (p.vel.length() - 4.0).abs() < 1e-4,
                    "local {local}: owner 2 aims at charge speed 4 (got {:?})",
                    p.vel
                );
            } else {
                assert_eq!(p.vel, Vec2::ZERO, "local {local}: foreign owner does not aim");
            }
        }
        for (local, expect_drop) in [(2u8, true), (0u8, false)] {
            let mut p = slot(GLACIER_FANG_SHOT);
            p.owner = 2;
            p.ai[0] = 59.0; // +1 → 60 this tick
            p.ai[1] = 0.0;
            p.pos = Vec2::new(160.0, 160.0);
            let mut pl = crate::player::Player::spawn(&w);
            pl.channel = true;
            let (cx, cy) = pl.center();
            let mut rng = FastRandom::new(7);
            let _ = ai_glacier_fang_shot_pre_owned(
                &mut p,
                0,
                Some((cx, cy)),
                Some(&mut pl),
                &mut rng,
                local,
            );
            assert_eq!(p.ai[0], 60.0);
            assert_eq!(!pl.channel, expect_drop, "local {local}: full-charge channel drop :37566");
        }
    }

    /// C0406 — `AI_203` 1117 cursor steer (`:40409-40422`) compares
    /// `p.owner` against `local_owner`.
    #[test]
    fn a5_c0406_storm_lightning_steer_uses_local_owner() {
        for (local, expect_steer) in [(2u8, true), (0u8, false)] {
            let mut p = slot(LIGHTNING_STRIKE_SHOT);
            p.owner = 2;
            p.ai[0] = -1.0;
            p.ai[1] = 0.0;
            let mut rng = FastRandom::new(7);
            let kill = ai_storm_lightning_owned(
                &mut p,
                &air(),
                &[],
                None,
                Some(Vec2::new(268.0, 168.0)),
                &mut rng,
                local,
            );
            assert!(matches!(kill, StormLightningKill::None));
            if expect_steer {
                assert!(
                    (p.vel.x - 16.0).abs() < 1e-4 && p.vel.y.abs() < 1e-4,
                    "local {local}: owner 2 steers {:?}",
                    p.vel
                );
                assert!(p.net_update);
            } else {
                assert_eq!(p.vel, Vec2::ZERO, "local {local}: foreign owner does not steer");
            }
        }
    }

    /// C0406 — `AI_204` Digtoise: the staff kill (`:39204-39207`), the walk
    /// timeout kill (`:39220-39223`) and the mining gate (`:39398-39401`)
    /// compare `p.owner` against `local_owner`.
    #[test]
    fn a5_c0406_digtoise_owner_gates_use_local_owner() {
        let w = air();
        for (local, expect_dead) in [(2u8, true), (0u8, false)] {
            let mut p = slot(DIGTOISE);
            p.owner = 2;
            p.pos = Vec2::new(320.0, 320.0);
            p.ai[0] = 4.0; // walk
            p.ai[1] = 599.0;
            let mut pl = crate::player::Player::spawn(&w);
            pl.held_item_kind = 5667;
            let mut rng = FastRandom::new(7);
            ai_digtoise_owned(&mut p, 0, &w, Some(&pl), &mut rng, 0, local);
            assert_eq!(!p.active, expect_dead, "local {local}: walk timeout :39220");
        }
        for (local, expect_dead) in [(2u8, true), (0u8, false)] {
            let mut p = slot(DIGTOISE);
            p.owner = 2;
            p.pos = Vec2::new(320.0, 320.0);
            p.ai[0] = 0.0; // idle
            let mut pl = crate::player::Player::spawn(&w);
            pl.held_item_kind = 0; // mismatched staff
            let mut rng = FastRandom::new(7);
            ai_digtoise_owned(&mut p, 0, &w, Some(&pl), &mut rng, 0, local);
            assert_eq!(!p.active, expect_dead, "local {local}: staff kill :39204");
        }
        // Mining gate: owner 2 digs only under local_owner == 2; owner 0
        // digs under local_owner == 0.
        for (owner, local, expect_digs) in [(2u8, 2u8, true), (2u8, 0u8, false), (0u8, 0u8, true)] {
            let mut wm = air();
            for (tx, ty) in [(23, 19), (23, 20), (23, 21), (22, 22)] {
                let i = wm.index(tx, ty);
                wm.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
                wm.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
            let mut p = slot(DIGTOISE);
            p.owner = owner;
            p.pos = Vec2::new(320.0, 320.0);
            p.ai[0] = 2.0; // dig right
            p.ai[1] = 69.0; // +1 → 70, past the windup + 30 gate
            let mut pl = crate::player::Player::spawn(&wm);
            pl.held_item_kind = 5667;
            let mut rng = FastRandom::new(7);
            let digs = ai_digtoise_owned(&mut p, 0, &wm, Some(&pl), &mut rng, 0, local);
            assert_eq!(
                !digs.is_empty(),
                expect_digs,
                "owner {owner} local_owner {local}: mining gate :39398 digs={digs:?}"
            );
        }
    }

    /// C0406 — `AI_205` RC car input pack (`:38731`): the 4-arg census
    /// wrapper defaults local_owner=0; the owned form compares p.owner.
    #[test]
    fn a5_c0406_rc_car_input_gate_uses_local_owner() {
        let w = air();
        for (local, expect_input) in [(2u8, true), (0u8, false)] {
            let mut p = slot(REMOTE_CONTROL_CAR);
            p.owner = 2;
            p.pos = Vec2::new(160.0, 800.0);
            let mut pl = crate::player::Player::spawn(&w);
            pl.held_item_kind = 5738;
            pl.control_right = true;
            let mut rng = FastRandom::new(7);
            ai_remote_control_car_owned(&mut p, &w, Some(&pl), &mut rng, local);
            assert_eq!(
                p.ai[0],
                if expect_input { 2.0 } else { 0.0 },
                "owner 2 input under local_owner {local}"
            );
        }
    }

    /// C0407 — `Spawn_StormLightningWindup` (`ParticleOrchestrator.cs:975-1024`)
    /// draw-only replay: NextFloat + Next(1,3), then per iteration Next(7,11),
    /// NextFloatDirection, NextFloat, NextVector2Circular(6,6) and Next(3).
    /// The mirror calls `next_float_direction` exactly like the helper does.
    #[test]
    fn a5_c0407_windup_particle_draws_match_orchestrator() {
        for seed in 0..64u64 {
            let mut rng = FastRandom::new(seed);
            storm_lightning_windup_draws(&mut rng);
            let mut exp = FastRandom::new(seed);
            let _phase = exp.next_float();
            let num2 = exp.next_range(1, 3);
            for _ in 0..num2 {
                let _num6 = exp.next_range(7, 11);
                let _ = exp.next_float_direction();
                let _ = exp.next_float();
                let _ = exp.next_float();
                let _ = exp.next_float();
                let _ = exp.next_range(0, 3);
            }
            assert_eq!(rng.seed, exp.seed, "seed {seed}: windup draw count/order");
        }
        // 15% tick (`ai[1] == num * 0.15` = 36 for the 240-tick Storm
        // Lightning): five windup requests before the per-tick gate.
        struct ScriptRng {
            calls: Vec<(&'static str, i32, i32)>,
        }
        impl DropRng for ScriptRng {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.calls.push(("range", min, max));
                0
            }
            fn next_float(&mut self) -> f32 {
                self.calls.push(("float", 0, 0));
                1.0 // gate `1.0 <= num7 * 0.2` fails, dust gates fail
            }
        }
        let mut p = slot(STORM_LIGHTNING); // num = 240 -> 15% tick at ai[1] = 36
        p.ai[1] = 36.0;
        let mut rng = ScriptRng { calls: Vec::new() };
        ai_storm_lightning_tail(&mut p, &mut rng);
        // Each windup: NextFloat phase + Next(1,3) count (ScriptRng range -> 0).
        for k in 0..5 {
            assert_eq!(rng.calls[2 * k], ("float", 0, 0), "windup {k} phase :977");
            assert_eq!(rng.calls[2 * k + 1], ("range", 1, 3), "windup {k} count :978");
        }
        assert_eq!(rng.calls[10], ("float", 0, 0), "per-tick gate :40466");
        // 3 windup-dust gates + 2 release-dust gates + 2 spark-dust gates.
        let rest = &rng.calls[11..];
        assert_eq!(rest.len(), 14, "each gate pair: Next(4) then the NextFloat threshold");
        for pair in rest.chunks(2) {
            assert_eq!(pair[0], ("range", 0, 4));
            assert_eq!(pair[1], ("float", 0, 0));
        }
    }
}
