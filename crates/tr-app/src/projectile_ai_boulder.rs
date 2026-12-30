//! W4-d3 — the aiStyle-25 boulder family (`AI()`'s inline block
//! `Projectile.cs:26297-26702`, census `docs/research/26b`).
//!
//! The 13 kinds (`SetDefaults` `Projectile.cs:1864-1901`, `:7080-7089`,
//! `:9971-9990`): 99 Boulder / 727 RollingCactus / 1013 BouncyBoulder /
//! 1014 LifeCrystalBoulder / 1053 LavaBoulder / 1054 SpiderBoulder /
//! 1055 Ghoulder / 1057 BoulderThatSpawnsPet / 1005 MiniBoulder /
//! 1021 MoonBoulder / 655 BeeHive / 1047 RainbowBoulder / 1048 Poulder.
//! The 727's bounce children (763 RollingCactusSpike, aiStyle 1,
//! `:7899-7909`) ride the generic arrow flight — their row lands in
//! `projectile/data.rs` with this module.
//!
//! Ported here, in the C#'s own order:
//! * the AI arm ([`boulder_step`]'s head half, `:26297-26702`): the
//!   `localAI[2]` tick, the 1013/1048 age, the 1014 `Main.tileFrame[665]`
//!   frame pin, the 1053 ember trail + the 1048 flight speck (the dust
//!   BODIES, the g64 seam), the 1054 cobweb trail (`WorldGen.PlaceTile(51)`),
//!   the 1047 frame machine + `tileCollide` pin + smart-bounce gates, the
//!   1055 rotation wrap + player-chase flight, the wall-nudge ladder
//!   (`:26534-26617`), the rotation/gravity/accel tail and the wet kills
//!   (`:26687-26701`);
//! * the Shimmer anti-gravity arm (`Shimmer()` `:22641-22652`, called from
//!   `Update` `:17009-17012` — the style-25/17 exemption at `:22500` means
//!   even the hostile boulders float);
//! * `HandleMovement`'s collision + per-kind bounce ladder
//!   (`:18960-19296`) with the slope pass (`:17656-17698`/`:17744-17845`/
//!   `:17850-17892`) and the blocked-move tile-cut prologue
//!   (`:17926-18001`, the 484 cut + the `Next(3)` cracked-brick cut). The
//!   two movement-dust sites THIS task owns: the 1053 bounce 10×2 burst
//!   (`:18964-18976`) and the 1048 bounce 10-dust ring (`:19261-19265`);
//! * the RainbowBoulder smart-bounce machine (`:20044-20336`):
//!   PreventSpam (the pool precomputes the sibling count — the
//!   `snowflake_sibling_push` pattern), HighlightNearbyTreasure, the
//!   enemy/treasure/player target pick and the intercept-solve jump
//!   (`Utils.GetChaseResults` + `FactorAcceleration`);
//! * the `Kill()` death hooks ([`boulder_kill`], pool-side): the getGood
//!   BoulderExplosion (`:71662-71675`), the 1047 rainbow burst
//!   (`:72380-72450`), the family arm (`:76369-76504`, the item drops, the
//!   Poulder poop pyramid and the LavaBoulderExplosion `:71637-71651`), the
//!   1005 arm (`:76505-76610`), the 763 spike arm (`:76611-76624`) and the
//!   655 bee/honey arm (`:76625-76670`). The dust/gore BODIES spawn through the
//!   verbatim `DustPool`/`GorePool` (the g64/g16 seams);
//! * the 763 spike's `AI_001` spawn-latch 5-dust burst (`:56467-56479`,
//!   wired kind-gated in the style-1 dispatch ahead of the generic flight).
//!
//! RNG (the `UpdateProjectiles` stream): every EXPLICIT `Main.rand` call in
//! the ported C# blocks stays, in order — the dust gates, the spike-burst
//! count/seed, the smart-bounce `Next(4)`/`Next(180)` gates, the particle
//! settings' `NextVector2*` draws, the kill-arm `Next(2)` scale gates, the
//! gore type picks, the bee count/velocity rolls. The dust/gore BODIES now
//! spawn through the verbatim pools on the SAME stream (the g64 `DustDraw`
//! seam + the g16 `GoreRng for dyn DropRng`): the `NewDust`/`CloneDust`/
//! `NewGore` internal rolls land at their C# positions inside the pool
//! calls. SKIPPED with their layers: the
//! `ParticleOrchestrator.RequestParticleSpawn` bodies (the shadowbeam
//! precedent `projectile.rs:8543` — the port has no particle orchestration,
//! `app/netmodules.rs:448`; their SETTINGS draws stay — EXCEPT the
//! RainbowBoulder1/4 bodies, which `orch_dust_boulder` replays inline on this
//! stream at their `:20199`/`:20253` sites, A04-0029), `Lighting.AddLight`/
//! `CastLightOpen` and the sounds (parked on `wants_sound`; the death cues
//! push straight into `pending_proj_sounds`). `Collision.HitTiles`
//! (`Collision.cs:3076-3121`) is ported as [`hit_tiles_dust`] at its bounce
//! sites (`Projectile.cs:18977`/`:18996`/`:19012`/`:19085`/`:19108`/`:19196`/
//! `:19259`/`:19288`/`:20123`): the `KillTile(fail: true, effectOnly: true)`
//! dust loop (`WorldGen.cs:64328-64336`) draws/spawns on the passed stream +
//! `frame_rng` mirror. SOUND LAYER (the W4-d3 SEAL, research/331
//! §2): the id-3 `(3,29)` / id-4 `(4,6)` / id-42 `(42,274)` routes are
//! SIBLING-CUED — d75 (`task/W4-d75-proj-sounds-1` `20b2cea61`) lands the
//! drain arms (`play_npc_hit_sound`/`play_npc_death_style` + the
//! `rainbow_boulder` trackable in `ITEM_CUSTOM_CUES`); on THIS branch
//! alone they drop at the `play_proj_sound` façade. The 655's `(4,1)` is
//! the int overload (`:76627` has no style arg) — d77's int route serves
//! it at the union.
//!
//! GORE CENSUS (the directive's "rainbow-boulder gore"): the 1047 Kill arm
//! (`:72380-72450`) spawns **zero** `Gore.NewGore` — the "rainbow shards"
//! are dust 267/66 + RainbowRodHit particles, NOT gore. The boulder
//! family's ONLY gore is the 1053 lava death's four gibs (`:76429-76444`,
//! type `Next(61, 64)`, [`lava_death_gore`]).
//!
//! G65 COMPOSE (the W4-d3 SEAL, research/331 §3): g65's snapshot→drain
//! death-dust lane (`projectile_death_dust.rs`, tip `b0842907c`) carries
//! the SAME boulder-kind arms (the 99-family default incl. 1048, the
//! 1053/1054/1055/1005/763 bursts, the 1047 half of its `1047 | 79`
//! trail-ring). KEEP-ONE = THIS module at the union: these bodies run on
//! the LIVE slot (the ×1.9/×1.6 corpse compounds, the 1053 resize/restore,
//! the gore pool, the parks) which the snapshot cannot mutate; the draw
//! orders agree, so the fold is RNG-neutral. g65's arms + their witnesses
//! drop/re-pin; its 79 half stays.
//!
//! Documented deviations (ANALYSIS "The boulder family (W4-d3)"):
//! * the wet machine runs inside [`boulder_step`] at the C# `Update` point
//!   (`AI → wet probe/latch/edges → Shimmer → oldPosition → HandleMovement`,
//!   `:16785-17025`), and the pool skips its post-arm `wet_block` for the
//!   boulder kinds; the particle renderer (`ParticleSystem_World_OverPlayers`,
//!   the `_poolFlies` PooFly pool) stays unported — the PooFly request's
//!   `LittleFlyingCritterParticle.Prepare` draws are spent inline;
//! * the 1047 trail ring is `p.trail_len = trail_cache_length(1047)` = 25
//!   entries — the C# `TrailCacheLength[1047] = 25`
//!   (`ProjectileID.cs:387`), the kill-arm draw census walks the same ring;
//! * the 1054 spider spawn (`Kill_SpiderBoulder_SpawnSpider`
//!   `:71718-71740`) parks a WallCreeper 164 / WallCreeperWall 165 on the bee
//!   channel ([`spider_boulder_spawn`]); the arm's own reads are RNG-free;
//! * the bee-hive slot cap folds `GetAvailableAmountOfNPCsToSpawnUpToSlot`
//!   (`NPC.cs:81614-81633`) onto `100 - npcs.len()` (the port's Vec roster
//!   has no 200-slot array);
//! * the hostile boulders (every kind but the friendly-only 1047, plus the
//!   763 spike) ride the shared `damage_player` Damage_EVP lane
//!   (`Projectile.cs:14775-14904`): `spawn_with_data_ai_owned` stamps
//!   `hostile` from [`hurts_player`], so the Damage_CanDealDamage aiStyle-25
//!   grace, CanParryAgainst, DamageVar(-owner.luck), banner/resistCold,
//!   difficulty scaling, ×2, Dead Man's Sweater and StatusPlayer all run;
//!   the EVP arm never kills the shot (penetrate −1);
//! * the 1057/1014/655 item drops park on the pool and drain on the
//!   `UpdateItems` stream (the bobber-catch precedent); the C# rolls them
//!   inline under `UpdateProjectiles` — the stack rolls themselves stay on
//!   this arm's stream.
//!
//! CODE-ONLY MODE: the witnesses below are WRITTEN NOT RUN (no compiler
//! invoked on this branch); every expected value is hand-derived from the
//! cited C# lines.

use crate::npc::Npc;
use crate::player::Player;
use crate::projectile::{
    can_hit, chaseable, full_solid, get_chase_results, npc_center, proj_data, remap,
    safe_normalize_default, solid_collision, Projectile, BEE_HIVE, BOUNCY_BOULDER, BOULDER,
    BOULDER_THAT_SPAWNS_PET, GHOULDER, LIFE_CRYSTAL_BOULDER, LAVA_BOULDER, MINI_BOULDER,
    MOON_BOULDER, POULDER, RAINBOW_BOULDER, ROLLING_CACTUS, ROLLING_CACTUS_SPIKE, SPIDER_BOULDER,
};
use glam::Vec2;
use tr_core::gore::GorePool;
use tr_core::loot::DropRng;
use tr_core::particles::{Color, DustPool, DustRng, SpawnCtx};
use tr_core::tiledata as td;
use tr_core::world::World;

/// The machines' `DropRng` stream seen as the pool's [`DustRng`] seam (the
/// W4-g63/g64 `DustDraw` shape, replicated here for a clean merge keep-one):
/// `Next(max)` delegates to `Next(0, max)` — both are one `Sample()` draw
/// (`UnifiedRandom.cs:120-141`), so the interleaving with the machine's own
/// behaviour rolls stays byte-identical.
pub(crate) struct DustDraw<'a>(pub &'a mut dyn DropRng);

impl DustRng for DustDraw<'_> {
    fn next_max(&mut self, max: i32) -> i32 {
        self.0.next_range(0, max)
    }
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        self.0.next_range(min, max)
    }
    fn next_float(&mut self) -> f32 {
        self.0.next_float()
    }
}

/// The PreventSpam death-body latch (a07-bld-01-1): `rainbow_smart_bounce`
/// runs the 1047 kill arm's dust at its C# `Kill()` point (inline, BEFORE the
/// rest of the AI tick's draws) and stamps `ai[2]` with this value so the
/// pool's later `boulder_kill` 1047 arm skips the duplicate body. The 1047
/// uses only `ai[0]` (the `:26622` first-tick latch) and `ai[1]` (the flight
/// time), so `ai[2]` is free for the corpse flag.
pub(crate) const RAINBOW_DEATH_CONSUMED: f32 = -1.0;

/// `Utils.NextVector2Unit` (`Utils.cs:1288-1291`): one `NextFloat` angle,
/// `ToRotationVector2` = the double-angle float cos/sin.
fn next_vector2_unit(rng: &mut dyn DropRng) -> Vec2 {
    let angle = (std::f64::consts::PI * 2.0) as f32 * rng.next_float();
    Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32)
}

/// `Utils.NextVector2Circular` (`Utils.cs:1293-1296`): the unit draw THEN a
/// second `NextFloat` radius scale — `unit * (halfW, halfH) * r`.
fn next_vector2_circular(rng: &mut dyn DropRng, half_w: f32, half_h: f32) -> Vec2 {
    let unit = next_vector2_unit(rng);
    let r = rng.next_float();
    Vec2::new(unit.x * half_w * r, unit.y * half_h * r)
}

/// `Utils.NextVector2FromRectangle` (`Utils.cs:1283-1286`): TWO `NextFloat`
/// draws, X then Y — `(rect.X + r*rect.Width, rect.Y + r*rect.Height)` on the
/// int-truncated `Hitbox` (`(int)position.X` etc.).
fn next_vector2_from_rect(rng: &mut dyn DropRng, x: f32, y: f32, w: f32, h: f32) -> Vec2 {
    // `Entity.Hitbox` truncates with `(int)`; the C# seed reads that box.
    let x = (x as i32) as f32;
    let y = (y as i32) as f32;
    let w = (w as i32) as f32;
    let h = (h as i32) as f32;
    Vec2::new(x + rng.next_float() * w, y + rng.next_float() * h)
}

/// `Main.hslToRgb` → the pool's sRGB-byte [`Color`] (the `trail_644` shape:
/// the byte-quantised palette `tr_core::tile_light::hsl_to_rgb`, alpha 255).
fn hsl_color(hue: f32, sat: f32, lum: f32) -> Color {
    let rgb = tr_core::tile_light::hsl_to_rgb(hue, sat, lum);
    Color::new(
        (rgb[0] * 255.0) as u8,
        (rgb[1] * 255.0) as u8,
        (rgb[2] * 255.0) as u8,
        255,
    )
}

/// The 13 aiStyle-25 kinds (the census 26b row set).
pub(crate) const BOULDER_KINDS: [u16; 13] = [
    BOULDER,
    ROLLING_CACTUS,
    BOUNCY_BOULDER,
    LIFE_CRYSTAL_BOULDER,
    LAVA_BOULDER,
    SPIDER_BOULDER,
    GHOULDER,
    BOULDER_THAT_SPAWNS_PET,
    MINI_BOULDER,
    MOON_BOULDER,
    BEE_HIVE,
    RAINBOW_BOULDER,
    POULDER,
];

/// The kinds whose `SetDefaults` sets `hostile = true` (`Projectile.cs:
/// 1864-1901`/`:7080-7089`/`:9971-9990`) — every boulder EXCEPT the
/// friendly-only 1047 (`:9971-9980`), plus the 727's spike child
/// (`:7899-7909`). The pool's `spawn_with_data_ai_owned` stamps `hostile`
/// from this set (the `Damage_EVP` `hostile` gate `:14777`), so the
/// friendly+hostile boulders ride the shared `damage_player` lane (the
/// dungeon-debris precedent, inverted).
pub(crate) fn hurts_player(kind: u16) -> bool {
    (BOULDER_KINDS.contains(&kind) && kind != RAINBOW_BOULDER)
        || kind == ROLLING_CACTUS_SPIKE
}

/// One 727 bounce spike (`Projectile.cs:19122`/`:19140`): the resolved
/// `NewProjectile(Center, vector, 763, 30, 2f, myPlayer)` payload. The pool
/// spawns it through `spawn_with_data_ai_owned` with the corpse-flag lift
/// (the electrosphere precedent — the X-block arm kills BEFORE the burst).
pub(crate) struct SpikeSpawn {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

/// One `Collision.SwitchTiles` request the arm parks (the pool cannot borrow
/// the wiring): `(pos_x, pos_y, old_x, old_y, w, h, obj_type)` — the
/// `:17098` objType-3 plate scan and the `:19883` objType-4 pad call. The
/// world sim drains them through `crate::collision::switch_tiles` (the
/// `world_sim/npcs.rs:4654` precedent).
pub(crate) type SwitchRequest = (f32, f32, f32, f32, i32, i32, i32);

/// The 12 kinds the `:17098` objType-3 `SwitchTiles` gate names (every
/// boulder EXCEPT the 1005 MiniBoulder; the 763 spike is aiStyle 1).
fn plate_scan_kind(kind: u16) -> bool {
    BOULDER_KINDS.contains(&kind) && kind != MINI_BOULDER
}

/// `ProjectileID.Sets.ForcePlateDetection` (`ProjectileID.cs:297-383`): the
/// 11 boulder kinds carry an explicit `false` — `flag4 = true` suppresses
/// the `:19879` pad call for them. The 1005 (and the 763) are unlisted
/// (`null`): `flag4 = false`, the pad call may fire.
pub(crate) fn force_plate_detection_false(kind: u16) -> bool {
    matches!(
        kind,
        BOULDER | ROLLING_CACTUS | BEE_HIVE | BOUNCY_BOULDER | LIFE_CRYSTAL_BOULDER
            | RAINBOW_BOULDER | POULDER | LAVA_BOULDER | SPIDER_BOULDER | GHOULDER
            | BOULDER_THAT_SPAWNS_PET
    )
}

/// A04-0005 — the `true` rows of `ProjectileID.Sets.ForcePlateDetection`
/// (`ProjectileID.cs:297-383`): `flag5` lets the `:19879-19884` tail
/// `SwitchTiles` run even when `tileCollide` is false (the rope coils, the
/// sticky glowstick 53, the falling-block family, ...).
pub(crate) fn force_plate_detection_true(kind: u16) -> bool {
    matches!(
        kind,
        397 | 37 | 470 | 53 | 911 | 1087 | 773 | 519 | 171 | 505 | 475 | 506 | 186 | 80
            | 40 | 241 | 411 | 56 | 413 | 67 | 414 | 31 | 412 | 812 | 17 | 166 | 109 | 354
            | 65 | 68 | 42
    )
}

/// `Entity.Center` for the slot.
fn center(p: &Projectile) -> Vec2 {
    Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5)
}

/// `Utils.CenteredRectangle(center, size)` (`Utils.cs:961-964`) as the
/// `(left, top, right, bottom)` inclusive-exclusive box the scans walk.
fn centered_rect(c: Vec2, size: Vec2) -> (i32, i32, i32, i32) {
    let x = (c.x - size.x / 2.0) as i32;
    let y = (c.y - size.y / 2.0) as i32;
    (x, y, x + size.x as i32, y + size.y as i32)
}

/// `Rectangle.Intersects` — the strict XNA overlap (touching edges do not
/// intersect), on the `(left, top, right, bottom)` form above. The entity
/// box is int-truncated (`Entity.Hitbox` = `(int)position.X`, width, height).
fn rect_hits_box(r: (i32, i32, i32, i32), x: f32, y: f32, w: f32, h: f32) -> bool {
    let x = (x as i32) as f32;
    let y = (y as i32) as f32;
    let w = (w as i32) as f32;
    let h = (h as i32) as f32;
    (r.0 as f32) < x + w && (r.2 as f32) > x && (r.1 as f32) < y + h && (r.3 as f32) > y
}

/// The single-player `Player.FindClosest` fold (`Player.cs:4937-4962`): the
/// port has one player, so the scan resolves to it. `None` reads the C#'s
/// inactive-player-0 stand-in (position 0, the stock 20×42 box, direction 0
/// — the orphan read the pool-only tests exercise).
struct ClosestPlayer {
    center: Vec2,
    left: f32,
    right: f32,
    direction: i32,
}

fn closest_player(player: Option<&Player>) -> ClosestPlayer {
    match player {
        Some(pl) => {
            let (cx, cy) = pl.center();
            ClosestPlayer {
                center: Vec2::new(cx, cy),
                left: pl.x,
                right: pl.x + pl.width,
                direction: pl.facing,
            }
        }
        None => ClosestPlayer {
            center: Vec2::new(10.0, 21.0),
            left: 0.0,
            right: 20.0,
            direction: 0,
        },
    }
}

/// `RainbowBoulder_GetAreas` (`Projectile.cs:20214-20220`): the closest
/// player, the 1920×1200 play area (`Main.MaxWorldViewSize`,
/// `Main.cs:758-762`) and the 300×150 close-to-me box.
fn rainbow_areas(
    p: &Projectile,
    player: Option<&Player>,
) -> (ClosestPlayer, (i32, i32, i32, i32), (i32, i32, i32, i32)) {
    let cp = closest_player(player);
    let play = centered_rect(cp.center, Vec2::new(1920.0, 1200.0));
    let close = centered_rect(center(p), Vec2::new(300.0, 150.0));
    (cp, play, close)
}

/// `Utils.FactorAcceleration` (`Utils.cs:714-719`):
/// `velocity - descend * max(0, t - lenience)^2 / 2 / t`.
fn factor_acceleration(vel: Vec2, time: f32, descend: Vec2, lenience: i32) -> Vec2 {
    let num = (time - lenience as f32).max(0.0);
    vel - descend * (num * num) / 2.0 / time
}

/// `RainbowBoulder_PreventSpam` (`Projectile.cs:20044-20068`): `>= 7`
/// same-owner same-kind boulders inside the 6000×6000 centre box kills the
/// shot. Returns `true` when the slot survives (`i == me` excluded). The
/// production path is [`rainbow_spam_survives_live`]: the pool snapshots the
/// sibling slots at the tick head and the box centre is read at CALL time
/// (`Projectile.cs:20048`), matching C#'s per-call `Center` from the AI gates
/// (`:26389`/`:26394`) and from `RainbowBoulder_CheckBounce` after
/// `HandleMovement`'s collision (`:19099`/`:20128`/`:20134`).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn rainbow_spam_survives(siblings: &[Projectile], me: usize) -> bool {
    let p = &siblings[me];
    let (l, t, r, b) = centered_rect(center(p), Vec2::new(6000.0, 6000.0));
    let mut count = 0;
    for (i, q) in siblings.iter().enumerate() {
        if count >= 7 {
            break;
        }
        if i != me
            && q.active
            && q.owner == p.owner
            && q.kind == p.kind
            && rect_hits_box((l, t, r, b), q.pos.x, q.pos.y, q.w, q.h)
        {
            count += 1;
        }
    }
    count < 7
}

/// One sibling slot's `RainbowBoulder_PreventSpam` inputs, copied by the pool
/// at the tick head ([`snapshot_spam_siblings`]). Sibling slots do NOT move
/// during THIS slot's sub-step (C# `Main.projectile[0..1000]` is walked
/// sequentially), so the snapshot is the live sibling state; only the box
/// CENTRE must be the slot's current `Center` (`:20048`).
#[derive(Clone, Copy)]
struct SpamSibling {
    active: bool,
    owner: u8,
    kind: u16,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

thread_local! {
    /// ponytail: per-tick sibling snapshot for the deep `rainbow_smart_bounce`
    /// calls; replace with an explicit `&[Projectile]` view if `boulder_step`
    /// is ever driven outside the pool tick.
    static SPAM_SIBLINGS: std::cell::RefCell<Vec<SpamSibling>> =
        std::cell::RefCell::new(Vec::new());
}

/// Snapshot the sibling slots for [`rainbow_spam_survives_live`] (the pool
/// calls this before `boulder_step` for a 1047; `me` is excluded like the C#
/// `i != whoAmI` at `:20055`).
pub(crate) fn snapshot_spam_siblings(slots: &[Projectile], me: usize) {
    SPAM_SIBLINGS.with(|cell| {
        let mut out = cell.borrow_mut();
        out.clear();
        for (i, q) in slots.iter().enumerate() {
            if i == me {
                continue;
            }
            out.push(SpamSibling {
                active: q.active,
                owner: q.owner,
                kind: q.kind,
                x: q.pos.x,
                y: q.pos.y,
                w: q.w,
                h: q.h,
            });
        }
    });
}

/// `RainbowBoulder_PreventSpam` at call time (`Projectile.cs:20044-20068`):
/// the 6000×6000 box is built around the slot's CURRENT `center(p)` (`:20048`
/// — `Center` at each call, so the post-move/post-collision centre from
/// `CheckBounce` `:20128`/`:20134` is used), scanned over the tick's sibling
/// snapshot. Returns `true` when the slot survives.
pub(crate) fn rainbow_spam_survives_live(p: &Projectile) -> bool {
    let (l, t, r, b) = centered_rect(center(p), Vec2::new(6000.0, 6000.0));
    SPAM_SIBLINGS.with(|cell| {
        let siblings = cell.borrow();
        let mut count = 0;
        for q in siblings.iter() {
            if count >= 7 {
                break;
            }
            if q.active
                && q.owner == p.owner
                && q.kind == p.kind
                && rect_hits_box((l, t, r, b), q.x, q.y, q.w, q.h)
            {
                count += 1;
            }
        }
        count < 7
    })
}

/// `RainbowBoulder_HighlightNearbyTreasure` (`Projectile.cs:20185-20212`):
/// the 5×5 tile box around the centre tile; every lure-able ore-finder tile
/// draws the particle settings' `NextVector2Circular(16, 16)` pair, runs the
/// synchronous `Spawn_RainbowBoulder1` body (`ParticleOrchestrator.cs:1506-
/// 1560`) inline on the same stream and skips the next row (`j++`).
fn rainbow_highlight_treasure(
    p: &Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    let c = center(p);
    // `:20187` + `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`):
    // `new Point((int)vec.X >> 4, (int)vec.Y >> 4)` — truncate to int THEN
    // arithmetic-shift (floors negatives), not `(c.x / 16.0) as i32`.
    let (l, t, r, b) = centered_rect(
        Vec2::new(((c.x as i32) >> 4) as f32, ((c.y as i32) >> 4) as f32),
        Vec2::new(5.0, 5.0),
    );
    // The C# loops are `i <= rectangle.Right` INCLUSIVE (Right = X + Width
    // — a 6-column walk for the 5-wide box, a verbatim quirk).
    for i in l..=r {
        let mut j = t;
        while j <= b {
            // `WorldGen.InWorld(i, j, 2)`.
            if i < 2 || j < 2 || i >= world.width - 2 || j >= world.height - 2 {
                j += 1;
                continue;
            }
            let lure = world.tile(i, j).is_some_and(|tile| {
                tile.active()
                    && td::SET_FRIENDLY_FAIRY_CAN_LURE_TO.has(tile.kind)
                    && tr_core::scene::is_valid_for_ore_finder(tile)
            });
            if lure {
                // `:20199` — the settings' `NextVector2Circular(16, 16)`
                // pair; the `for (num = 0; num < 0.5; num++)` request runs
                // ONCE with MovementVector = UnitX.RotatedBy(0) * 16 (no
                // draws), and its synchronous Spawn_RainbowBoulder1 body
                // (`ParticleOrchestrator.cs:1506-1560`) drains inline on the
                // same stream (A04-0029).
                let pos = Vec2::new(i as f32 * 16.0 + 8.0, j as f32 * 16.0 + 8.0)
                    + next_vector2_circular(rng, 16.0, 16.0);
                if let Some(ur) = rng.as_unified_random() {
                    crate::orch_dust_boulder::rainbow_boulder1(
                        &mut *ur, dust, dust_ctx, world, pos,
                    );
                }
                j += 1; // `:20187`
            }
            j += 1;
        }
    }
}

/// `RainbowBoulder_GetTreasureCoords` (`Projectile.cs:20279-20336`): the
/// play-area tile scan (the 40-tile world-margin clamp), the ore-finder
/// priority pick with the 7×7 same-kind `>= 40` ore-cluster gate; ties go
/// to the strictly closer tile. Returns the treasure tile.
fn rainbow_treasure_coords(
    p: &Projectile,
    world: &World,
    play: (i32, i32, i32, i32),
) -> Option<(i32, i32)> {
    // `:20170-20174` — the play area /16 divides the Rectangle's origin
    // and size SEPARATELY (`X /= 16`, `Width /= 16`), then
    // `Right = X + Width` (`:20291`); `(right) / 16` truncates the sum
    // instead and is off by one when the origin is negative.
    let mut l = play.0 / 16;
    let mut t = play.1 / 16;
    let mut r = play.0 / 16 + (play.2 - play.0) / 16;
    let mut b = play.1 / 16 + (play.3 - play.1) / 16;
    l = l.max(40);
    t = t.max(40);
    r = r.min(world.width - 40);
    b = b.min(world.height - 40);
    let c = center(p);
    let mut best_priority: i16 = -1;
    let mut best_dist = -1.0f32;
    let mut coords = None;
    // The C# scan is `i <= rectangle.Right` inclusive (the highlight quirk).
    for i in l..=r {
        for j in t..=b {
            let Some(tile) = world.tile(i, j) else { continue };
            if !tile.active()
                || !td::SET_FRIENDLY_FAIRY_CAN_LURE_TO.has(tile.kind)
                || !tr_core::scene::is_valid_for_ore_finder(tile)
            {
                continue;
            }
            let mut priority = td::ORE_FINDER_PRIORITY[tile.kind as usize];
            if td::SET_ORE.has(tile.kind) {
                // `:20282-20299` — the 7×7 same-kind count; < 40 demotes.
                let mut count = 0;
                for k in (i - 3)..=(i + 3) {
                    for m in (j - 3)..=(j + 3) {
                        if world
                            .tile(k, m)
                            .is_some_and(|q| q.active() && q.kind == tile.kind)
                        {
                            count += 1;
                        }
                    }
                }
                if count < 40 {
                    priority = -1;
                }
            }
            if best_priority <= priority {
                let dist = c.distance(Vec2::new(i as f32 * 16.0 + 8.0, j as f32 * 16.0 + 8.0));
                if best_priority != priority || dist < best_dist {
                    best_priority = priority;
                    best_dist = dist;
                    coords = Some((i, j));
                }
            }
        }
    }
    // `:20314` — `num2 != -1`.
    if best_priority != -1 {
        coords
    } else {
        None
    }
}

/// `RainbowBoulder_JumpToPosition` (`Projectile.cs:20243-20277`): the
/// distance-remapped launch speed, the owner-gated synchronous
/// `Spawn_RainbowBoulder4` body (`:20251-20258`), the 8..32 intercept-solve
/// sweep (the LAST successful solve wins — the C# loop has no break) and the
/// `FactorAcceleration` gravity lead; `ai[1]` carries the flight time.
#[allow(clippy::too_many_arguments)]
fn rainbow_jump_to(
    p: &mut Projectile,
    target: Vec2,
    target_vel: Vec2,
    local_owner: u8,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
) {
    let c = center(p);
    let v = target - c;
    let speed = remap(v.length(), 0.0, 200.0, 4.0, 32.0);
    let mut flight = v.length() / speed;
    let descend = Vec2::new(0.0, 0.6);
    p.vel = safe_normalize_default(v, Vec2::new(0.0, -1.0)) * speed;
    // `:20251-20258` — the owner-gated RainbowBoulder4 request: the settings
    // (Center, velocity) draw nothing; the synchronous Spawn_RainbowBoulder4
    // body (`ParticleOrchestrator.cs:1435-1504`, non-pet) runs inline on the
    // same stream (14 hue type-66 dust + 20 sparkle draw sets), and its
    // non-pet `SoundID.RainbowBoulder` cue (`:1439`) parks on `wants_sound`
    // (A04-0029).
    if p.owner == local_owner {
        if let Some(ur) = rng.as_unified_random() {
            crate::orch_dust_boulder::rainbow_boulder4(
                &mut *ur, dust, dust_ctx, world, c, p.vel, false, None,
            );
        }
        p.wants_sound = Some((42, 274, c.x, c.y, 0.0, 1.0));
    }
    let mut solved = false;
    let mut s = 8.0f32;
    while s <= 32.0 {
        if let Some(chase) = get_chase_results(c, s, target, target_vel) {
            p.vel = factor_acceleration(chase.chaser_velocity, chase.interception_time, descend, 0);
            flight = (chase.interception_time - 2.0) as i32 as f32;
            solved = true;
        }
        s += 2.0;
    }
    if !solved {
        p.vel = factor_acceleration(p.vel, flight.min(120.0), descend, 0);
    }
    p.ai[1] = flight;
    p.net_update = true;
}

/// `RainbowBoulder_PerformSmartBounce` (`Projectile.cs:20132-20183`): the
/// spam guard, the treasure highlight, then the target pick — the NEAREST
/// chaseable NPC in the play area (the C#'s `!(num <= num3)` replaces only
/// on a strictly smaller distance), else the treasure tile, else the player
/// within 3000 px.
fn rainbow_smart_bounce(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    player: Option<&Player>,
    rng: &mut dyn DropRng,
    local_owner: u8,
    _spam_survives: bool,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // `Projectile.cs:20044-20068` — PreventSpam recomputed at call time
    // (`Center` is read at each call, `:20048`).
    // `:20134-20138` — PreventSpam kills and the `!active` return. The C#
    // `PreventSpam()` calls `Kill()` inline, so the 1047 death arm's draws
    // (`:72382-72407`) land HERE, ahead of the caller's remaining tick draws
    // (`:26394` Next(180) / the ShimmerBlock edge) — not at the pool's later
    // `boulder_kill`. `Kill()`'s `!active` head (`:71767-71772`) makes a
    // second gate's PreventSpam a no-op; the `ai[2]` latch suppresses the
    // pool arm's duplicate body.
    if !rainbow_spam_survives_live(p) {
        if p.active {
            rainbow_boulder_death(p, rng, dust, dust_ctx, world);
            p.ai[2] = RAINBOW_DEATH_CONSUMED;
            p.kill_now();
        }
        return;
    }
    rainbow_highlight_treasure(p, world, rng, dust, dust_ctx);
    let (cp, play, close) = rainbow_areas(p, player);
    // `:20156`/`:20164-20167` — the C# keeps the chosen `NPC nPC` reference
    // and `RainbowBoulder_JumpToEnemy` (`:20206-20209`) reads that NPC's
    // `Center` AND `velocity`: carry the centre + velocity pair together
    // (never re-resolve the velocity by centre equality — an earlier NPC
    // with a coincident centre that failed `CanBeChasedBy`/the play-area
    // gate must not supply the lead).
    let mut nearest: Option<(Vec2, Vec2)> = None;
    let mut best_dist = f32::INFINITY;
    let mut near_outside_dist = f32::INFINITY;
    let mut near_outside = false;
    for n in npcs {
        if !chaseable(n) {
            continue;
        }
        let (nw, nh) = n.size();
        if !rect_hits_box(play, n.x, n.y, nw, nh) {
            continue;
        }
        let nc = npc_center(n);
        let dist = cp.center.distance(nc);
        // `:20153` — `if (!(num <= num3))`: strictly smaller replaces.
        if best_dist <= dist {
            continue;
        }
        best_dist = dist;
        nearest = Some((nc, Vec2::new(n.vx, n.vy)));
        if !rect_hits_box(close, n.x, n.y, nw, nh) && near_outside_dist > dist {
            near_outside_dist = dist;
            near_outside = true;
        }
    }
    let _ = near_outside; // nPC2 only gates the branch; the jump reads nPC.
    if let Some((nc, lead)) = nearest {
        // `RainbowBoulder_JumpToEnemy` (`:20206-20209`): the chosen NPC's
        // velocity is the intercept lead (`npcProj.velocity`, `:20208`).
        rainbow_jump_to(p, nc, lead, local_owner, rng, dust, dust_ctx, world);
        return;
    }
    if let Some((tx, ty)) = rainbow_treasure_coords(p, world, play) {
        // `Point.ToWorldCoordinates()` = (x*16+8, y*16+8).
        rainbow_jump_to(
            p,
            Vec2::new(tx as f32 * 16.0 + 8.0, ty as f32 * 16.0 + 8.0),
            Vec2::ZERO,
            local_owner,
            rng,
            dust,
            dust_ctx,
            world,
        );
    } else if center(p).distance(cp.center) < 3000.0 {
        // `RainbowBoulder_JumpToPlayer` (`:20201-20204`): the player's
        // POSITION (not velocity) is the C# lead argument — a verbatim
        // quirk (`player.position` passed as targetVelocity).
        let lead = player
            .map(|pl| Vec2::new(pl.x, pl.y))
            .unwrap_or(Vec2::ZERO);
        rainbow_jump_to(p, cp.center, lead, local_owner, rng, dust, dust_ctx, world);
    }
}

/// `RainbowBoulder_CheckBounce` (`Projectile.cs:20070-20130`): the
/// 0.95/0.5/0.25/0.1 speed-band bounce, the `localAI[1]` hard-hit counter
/// and the smart bounce on ANY blocked axis.
fn rainbow_check_bounce(
    p: &mut Projectile,
    last: Vec2,
    world: &World,
    npcs: &[Npc],
    player: Option<&Player>,
    rng: &mut dyn DropRng,
    gen_rng: &mut tr_core::UnifiedRandom,
    local_owner: u8,
    spam_survives: bool,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    let mut fx = 0.95f32;
    let mut fy = 0.95f32;
    if last.x.abs() < 0.5 {
        fx = 0.1;
    } else if last.x.abs() < 0.75 {
        fx = 0.25;
    } else if last.x.abs() < 1.0 {
        fx = 0.5;
    }
    if last.y.abs() < 0.5 {
        fy = 0.1;
    } else if last.y.abs() < 0.75 {
        fy = 0.25;
    } else if last.y.abs() < 1.0 {
        fy = 0.5;
    }
    let mut hard = false;
    let mut bounced = false;
    if p.vel.y != last.y {
        if last.y.abs() > 5.0 {
            hard = true;
        }
        p.vel.y = -last.y * fy;
        bounced = true;
    }
    if p.vel.x != last.x {
        if last.x.abs() > 5.0 {
            hard = true;
        }
        p.vel.x = -last.x * fx;
        bounced = true;
    }
    if hard {
        p.local_ai[1] += 1.0;
        // `Projectile.cs:20123` — `Collision.HitTiles(position, velocity,
        // width, height)` then `SoundEngine.PlaySound(SoundID.RainbowBoulder,
        // ...)`: the HitTiles dust loop runs on the post-bounce velocity.
        hit_tiles_dust(
            world, p.pos, p.vel, p.w as i32, p.h as i32, rng, gen_rng, dust, dust_ctx,
        );
        // `:20124` — the hard-hit cue; `wants_sounds` drains ahead of the
        // single `wants_sound` slot so a same-tick smart-bounce jump's
        // RainbowBoulder4 cue (`:20253` -> `ParticleOrchestrator.cs:1439`)
        // follows it in C# order (A04-0029).
        p.wants_sounds.push((42, 274, p.pos.x, p.pos.y, 0.0, 1.0));
    }
    if bounced {
        rainbow_smart_bounce(
            p, world, npcs, player, rng, local_owner, spam_survives, dust, dust_ctx,
        );
    }
}

/// The 727's spike burst (`Projectile.cs:19092-19105`/`:19110-19123`): the
/// owner-gated `Next(3, 6)` count + `NextFloat` seed, then the even ring —
/// downward halves flip ×−0.7. The C# float-step loop (`num50 += 1/count`)
/// keeps its own accumulation.
fn cactus_spike_burst(p: &Projectile, rng: &mut dyn DropRng, local_owner: u8) -> Vec<SpikeSpawn> {
    if p.owner != local_owner {
        return Vec::new();
    }
    let count = rng.next_range(3, 6);
    let seed = rng.next_float();
    let c = center(p);
    let mut out = Vec::new();
    let mut t = 0.0f32;
    while t < 1.0 {
        let angle = (seed + t) * std::f32::consts::TAU;
        // `:19117` + `Utils.ToRotationVector2` (`Utils.cs:1733-1736`): the
        // double-precision Cos/Sin cast to f32 (not glam's f32 `from_angle`).
        let mut v = Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32) * 2.0;
        if v.y > 0.0 {
            v *= -0.7;
        }
        out.push(SpikeSpawn { x: c.x, y: c.y, vx: v.x, vy: v.y });
        t += 1.0 / count as f32;
    }
    out
}

/// The `:16740-16764` StepUp draw-lift decay (the C# runs it at the
/// sub-step head, ahead of the AI — the AI_026 slice-C order).
fn gfx_decay(p: &mut Projectile) {
    let num = 1.0 + p.vel.x.abs() / 3.0;
    if p.gfx_off_y > 0.0 {
        p.gfx_off_y -= num * p.step_speed;
        if p.gfx_off_y < 0.0 {
            p.gfx_off_y = 0.0;
        }
    } else if p.gfx_off_y < 0.0 {
        p.gfx_off_y += num * p.step_speed;
        if p.gfx_off_y > 0.0 {
            p.gfx_off_y = 0.0;
        }
    }
    p.gfx_off_y = p.gfx_off_y.clamp(-16.0, 16.0);
}

/// `Shimmer()`'s aiStyle-25/17 arm (`Projectile.cs:22641-22652`): the
/// anti-gravity float. The `:22500` head gate exempts styles 25/17 from the
/// hostile refusal, so EVERY boulder floats in shimmer.
fn shimmer_step(p: &mut Projectile) {
    if p.vel.y > 10.0 {
        p.vel.y *= 0.97;
    }
    p.vel.y -= 0.7;
    if p.vel.y < -10.0 {
        p.vel.y = -10.0;
    }
}

/// The wall-nudge ladder (`Projectile.cs:26534-26617`): a resting boulder
/// (`ai[0] != 0`, `vel.Y <= 0`, `!flag9`, `vel.X == 0`) probes ±8/±24/±40 px
/// walls and rolls away at 0.5; with no wall the centre-tile parity picks
/// the direction.
fn wall_nudge(p: &mut Projectile, world: &World) {
    let speed = 0.5f32;
    for margin in [8.0f32, 24.0, 40.0] {
        let mut ty = (p.pos.y / 16.0) as i32;
        let left_x = ((p.pos.x - margin) / 16.0) as i32;
        // `WorldGen.SolidTile(int, int)` (`WorldGen.cs:70872-70893`) throws
        // out of world and the catch returns false: `world.tile` None is
        // non-solid here (unlike the shared `solid_tile`'s in-bounds null true).
        let left = world.tile(left_x, ty).is_some_and(full_solid)
            || world.tile(left_x, ty + 1).is_some_and(full_solid);
        let right_x = ((p.pos.x + p.w + margin) / 16.0) as i32;
        ty = (p.pos.y / 16.0) as i32;
        let right = world.tile(right_x, ty).is_some_and(full_solid)
            || world.tile(right_x, ty + 1).is_some_and(full_solid);
        if left {
            p.vel.x = speed;
            return;
        }
        if right {
            p.vel.x = -speed;
            return;
        }
        // The third rung's no-wall fallback (`:26596-26606`).
        if margin == 40.0 {
            if ((center(p).x / 16.0) as i32) % 2 == 0 {
                p.vel.x = speed;
            } else {
                p.vel.x = -speed;
            }
            return;
        }
    }
}

/// The AI arm (`Projectile.cs:26297-26702`). `tile_frame_665` is the app's
/// `Main.tileFrame[665]` (the pool setter feeds it — the `set_disco`
/// pattern); `spam_survives` is the 1047's tick-head sibling snapshot flag
/// (`snapshot_spam_siblings` + the call-time `rainbow_spam_survives_live` in
/// `rainbow_smart_bounce`).
/// `dust`/`dust_ctx` are the live dust layer (the g64 seam): the 1053/1048
/// trail bodies spawn through the verbatim `DustPool::new_dust` on the SAME
/// `UpdateProjectiles` stream the gate draws ride.
#[allow(clippy::too_many_arguments)]
fn ai_boulder(
    p: &mut Projectile,
    world: &mut World,
    npcs: &[Npc],
    player: Option<&Player>,
    rng: &mut dyn DropRng,
    local_owner: u8,
    tile_frame_665: i32,
    spam_survives: bool,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // `:26299` — the localAI[2] tick. The `:26300-26303` netMode-2 netUpdate
    // cadence is the MP layer (the port simulates netMode 0) — skipped.
    p.local_ai[2] += 1.0;
    // `:26304-26307` — the 1013/1048 age.
    if p.kind == BOUNCY_BOULDER || p.kind == POULDER {
        p.local_ai[0] += 1.0;
    }
    // `:26308-26311` — the 1014 frame rides the life-crystal tile animation.
    if p.kind == LIFE_CRYSTAL_BOULDER {
        p.frame = tile_frame_665;
    }
    let mut flag9 = false;
    // `:26313-26331` — the 1053 ember dust: THREE independent `Next(3)` gates,
    // each drawing every tick; the taken gates spawn through the verbatim
    // `DustPool::new_dust` (the g64 `trail_1053` body, inlined at its C# site).
    if p.kind == LAVA_BOULDER {
        crate::proj_trail_dust::trail_1053(
            p.pos,
            p.w as i32,
            p.h as i32,
            rng,
            dust,
            dust_ctx,
            world,
        );
    }
    // `:26333-26349` — the 1054 cobweb trail (netMode != 1 folds true): the
    // box's tile walk, `!active && liquid == 0` then the `Next(7)` gate,
    // `WorldGen.PlaceTile(51, mute)`.
    if p.kind == SPIDER_BOULDER {
        let x0 = ((p.pos.x + 1.0) / 16.0) as i32;
        let x1 = ((p.pos.x + p.w) / 16.0) as i32;
        let y0 = ((p.pos.y + 1.0) / 16.0) as i32;
        let y1 = ((p.pos.y + p.h) / 16.0) as i32;
        for tx in x0..=x1 {
            for ty in y0..=y1 {
                let empty = world
                    .tile(tx, ty)
                    .is_some_and(|t| !t.active() && t.liquid == 0);
                if empty && rng.next_range(0, 7) == 0 {
                    let _ = tr_core::edit::place_tile(world, tx, ty, 51);
                }
            }
        }
    }
    // `:26350-26402` — the 1047 RainbowBoulder block.
    if p.kind == RAINBOW_BOULDER {
        // `:26352` — the hslToRgb hue: no draw. `:26353-26360` — the
        // 2-tick 100-frame wrap.
        p.frame_counter += 1;
        if p.frame_counter >= 2 {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame >= 100 {
                p.frame = 0;
            }
        }
        // `:26362-26372` — the oldPos light cast: the lighting layer, no
        // draws — skipped.
        // `:26373` — the tileCollide pin.
        p.tile_collide = p.ai[1] == 0.0 && !solid_collision(world, p.pos, p.w, p.h);
        if p.ai[1] > 0.0 {
            // `:26374-26381` — the flight countdown; flag9 = !tileCollide.
            flag9 = !p.tile_collide;
            p.ai[1] -= 1.0;
        } else {
            // `:26384-26391` — the Next(4) out-of-play-area gate.
            if rng.next_range(0, 4) == 0 {
                let (_, play, _) = rainbow_areas(p, player);
                if !rect_hits_box(play, p.pos.x, p.pos.y, p.w, p.h) {
                    rainbow_smart_bounce(
                        p, world, npcs, player, rng, local_owner, spam_survives, dust, dust_ctx,
                    );
                }
            }
            // `:26392-26395` — the owner-gated Next(180) wander (the C#
            // `&&` draws only for the local owner).
            if p.owner == local_owner && rng.next_range(0, 180) == 0 {
                rainbow_smart_bounce(
                    p, world, npcs, player, rng, local_owner, spam_survives, dust, dust_ctx,
                );
            }
        }
        // `:26397-26401` — the ShimmerBlock particle settings'
        // `NextVector2CircularEdge(w/2, h/2)` (1 float), then the synchronous
        // `Spawn_ShimmerBlock` body rolls (`ParticleOrchestrator.cs:2370/2374/
        // 2375`: hue, rotation, scale — 3 `NextFloat`); the particle itself
        // stays skipped.
        let _ = rng.next_float();
        let _ = (rng.next_float(), rng.next_float(), rng.next_float());
    }
    // `:26403-26533` — the 1055 Ghoulder block.
    if p.kind == GHOULDER {
        // `:26405-26412` — the ±2π rotation wrap: C# widens `rotation` to
        // double and compares with `Math.PI * 2.0`, so the f32 TAU
        // (6.2831855f > 6.283185307…) wraps to 0 while the f32 compare did not.
        let r = p.rot as f64;
        if r < -std::f64::consts::PI * 2.0 {
            p.rot += std::f32::consts::TAU;
        } else if r > std::f64::consts::PI * 2.0 {
            p.rot -= std::f32::consts::TAU;
        }
        if p.ai[1] == 1.0 {
            flag9 = true;
            let cp = closest_player(player);
            // `:26416-26433` — the overlap-or-facing chase gate.
            let mut chase = false;
            if p.pos.x + p.w > cp.left && p.pos.x < cp.right {
                chase = true;
            } else if center(p).x < cp.center.x {
                if cp.direction > 0 {
                    chase = true;
                }
            } else if cp.direction < 0 {
                chase = true;
            }
            if chase {
                // `:26435-26442` — the localAI[0] ramp to 84.
                if p.local_ai[0] < 84.0 {
                    p.local_ai[0] += 3.0;
                } else {
                    p.local_ai[0] = 84.0;
                }
                // `:26443-26465` — the frame walk toward 7 at >3 cadence.
                if p.frame < 7 {
                    p.frame_counter += 1;
                    if p.frame_counter > 3 {
                        p.frame += 1;
                        p.frame_counter = 0;
                    }
                } else if p.frame > 7 {
                    p.frame_counter += 1;
                    if p.frame_counter > 3 {
                        p.frame -= 1;
                        p.frame_counter = 0;
                    }
                } else {
                    p.frame = 7;
                    p.frame_counter = 0;
                }
                // `:26466-26481` — the flight: no tiles, the rotation
                // decay, the facing, the (vel*35 + toward*6)/36 blend.
                p.tile_collide = false;
                p.rot *= 0.6;
                if p.vel.x < 0.0 {
                    p.sprite_direction = -1;
                } else if p.vel.x > 0.0 {
                    p.sprite_direction = 1;
                }
                let mut toward = cp.center - center(p);
                // `Vector2.Normalize()` on a zero vector leaves NaN in XNA;
                // the port's normalize_or_zero is the safe stand-in (the
                // coincident-centre case never steers).
                toward = toward.normalize_or_zero();
                toward *= 6.0;
                p.vel = (p.vel * 35.0 + toward) / 36.0;
            } else {
                // `:26483-26526` — the rest: the ramp down, the frame walk
                // (the >= 9 wrap to 4), tiles on, the 0.92 drag + 0.3 fall.
                if p.local_ai[0] > 0.0 {
                    p.local_ai[0] -= 3.0;
                } else {
                    p.local_ai[0] = 0.0;
                }
                if p.frame >= 7 {
                    p.frame_counter += 1;
                    if p.frame_counter > 3 {
                        if p.frame >= 9 {
                            p.frame = 4;
                        } else {
                            p.frame += 1;
                        }
                        p.frame_counter = 0;
                    }
                } else if p.frame > 0 {
                    p.frame_counter += 1;
                    if p.frame_counter > 3 {
                        p.frame -= 1;
                        p.frame_counter = 0;
                    }
                } else {
                    p.frame = 0;
                    p.frame_counter = 0;
                }
                p.tile_collide = true;
                p.vel.x *= 0.92;
                p.vel.y += 0.3;
            }
        } else {
            // `:26528-26532` — the rolling rest.
            p.rot += p.vel.x * 0.06;
            p.frame = 0;
        }
    }
    // `:26534-26617` — the wall-nudge ladder.
    if p.ai[0] != 0.0 && p.vel.y <= 0.0 && !flag9 && p.vel.x == 0.0 {
        wall_nudge(p, world);
    }
    // `:26618-26621` — the shared roll (the 1055 owns its rotation above).
    if p.kind != GHOULDER {
        p.rot += p.vel.x * 0.06;
    }
    // `:26622` — the first-tick latch.
    p.ai[0] = 1.0;
    // `:26623-26626` — the 16 px/tick fall cap.
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    // `:26627-26665` — the per-kind X accel.
    if p.kind == GHOULDER {
        if p.ai[1] == 0.0 {
            if p.vel.x > 0.0 && p.vel.x < 7.0 {
                p.vel.x += 0.05;
            }
            if p.vel.x < 0.0 && p.vel.x > -7.0 {
                p.vel.x -= 0.05;
            }
        }
    } else if p.kind == MOON_BOULDER {
        if p.vel.y.abs() <= 1.0 {
            if p.vel.x > 0.0 && p.vel.x < 3.5 {
                p.vel.x += 0.025;
            }
            if p.vel.x < 0.0 && p.vel.x > -3.5 {
                p.vel.x -= 0.025;
            }
        }
    } else if p.vel.y <= 6.0 {
        if p.vel.x > 0.0 && p.vel.x < 7.0 {
            p.vel.x += 0.05;
        }
        if p.vel.x < 0.0 && p.vel.x > -7.0 {
            p.vel.x -= 0.05;
        }
    }
    // `:26666-26680` — the per-kind gravity.
    if p.kind == MOON_BOULDER {
        p.vel.y += 0.06;
    } else if p.kind == GHOULDER {
        if p.ai[1] == 0.0 {
            p.vel.y += 0.3;
        }
    } else {
        p.vel.y += 0.3;
    }
    // `:26681-26686` — the 1048 poo-fly dust (netMode != 2 folds true): the
    // circular pair + the scale float, then the type-322 body (the g64
    // `trail_1048`, inlined). The only post-write is noGravity.
    if p.kind == POULDER && p.vel.length() > 1.0 {
        crate::proj_trail_dust::trail_1048(
            center(p),
            p.w as i32,
            p.h as i32,
            p.vel,
            rng,
            dust,
            dust_ctx,
            world,
        );
    }
    // `:26687-26701` — the wet kills (netMode != 1 folds true). `AnyWet`
    // (`Entity.cs:36-46`) = wet || lavaWet || honeyWet || shimmerWet.
    let any_wet = p.wet || p.lava_wet || p.honey_wet || p.shimmer_wet;
    if any_wet {
        if p.kind == LAVA_BOULDER {
            p.kill_now();
        } else if p.wet && p.kind == BEE_HIVE {
            p.kill_now();
        } else if p.lava_wet && (p.kind == ROLLING_CACTUS || p.kind == SPIDER_BOULDER) {
            p.kill_now();
        }
    }
}

/// `WorldGen.CanCutTile` (`WorldGen.cs:88424-88435`) — the below-tile
/// planter/rope refusal (the 254 frame arm never fires for the cut kinds).
pub(crate) fn can_cut_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(below) = world.tile(x, y + 1) else {
        return false;
    };
    let Some(tile) = world.tile(x, y) else {
        return false;
    };
    let wall_ok = tile.wall != 350;
    let planter_ok = !matches!(below.kind, 78 | 380 | 579);
    if !wall_ok || !planter_ok {
        return false;
    }
    // `WorldGen.cs:88428-88431` — the 254 Lihzahrd altar cuts only once its
    // frameX reaches 144 (the powered state).
    if tile.kind == 254 {
        return tile.frame_x >= 144;
    }
    true
}

/// The `app.disco` stand-in for the tile-cut dust (`WorldGen.KillTile`'s
/// `MakeTileDust` disco arms, `WorldGen.cs:69840-69871`): the module has no
/// `ProjectilePool::disco` access, so the pool's initial `Main.Initialize`
/// value (`[255, 0, 0]`, `projectile.rs`'s `disco` default) is used. The cut
/// kinds (484/481-483) and the SpreadTile plant/slope kinds never reach a
/// disco arm; the value only colours a rare sloped 627/628/184/160/692/4
/// cell.
const BOULDER_DISCO: [u8; 3] = [255, 0, 0];

/// `WorldGen.KillTile`'s dust loop (`WorldGen.cs:64328-64332`):
/// `KillTile_GetTileDustAmount(fail, tile)` calls of
/// `KillTile_MakeTileDust` on the passed tile snapshot. Production streams
/// (a concrete `UnifiedRandom`, `DropRng::as_unified_random`) run the full
/// body through [`crate::world_dust_tile::tile_break_burst`] on the one
/// `UpdateProjectiles` stream — `WorldGen.genRand` IS `Main.rand`
/// (`WorldGen.cs:4349`, A05-0001), so both the ladder arms and the spawn
/// block draw there and `gen_rng` is no longer consumed.
/// Scripted test streams replay the `genRand` type-pick draws only.
#[allow(clippy::too_many_arguments)]
pub(crate) fn kill_tile_dust(
    x: i32,
    y: i32,
    tile: &tr_core::tile::Tile,
    fail: bool,
    rng: &mut dyn DropRng,
    _gen_rng: &mut tr_core::UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
) {
    if let Some(ur) = rng.as_unified_random() {
        crate::world_dust_tile::tile_break_burst(
            ur, BOULDER_DISCO, dust, dust_ctx, world, x, y, tile, fail,
        );
    } else {
        let amount = crate::collision::tile_dust_amount(tile.kind, fail, tile.frame_x);
        for _ in 0..amount {
            crate::projectile_ai_misc::kill_tile_make_tile_dust_draws(tile.kind, rng);
        }
    }
}

/// `Collision.HitTiles(position, velocity, width, height)`
/// (`Collision.cs:3076-3121`): the swept-box solid scan
/// ([`crate::collision::hit_tiles`]) then, per hit cell,
/// `WorldGen.KillTile(i, j, fail: true, effectOnly: true)`
/// (`Collision.cs:3116`). `KillTile`'s `CheckTileBreakability == 2` refusal
/// returns before the dust loop (`WorldGen.cs:64165-64173`); otherwise the
/// effectOnly path is the dust loop (`:64328-64336`) on the `fail: true`
/// amount — the draws (`Main.rand` internals + the `genRand` type ladder)
/// and the dust bodies run through [`kill_tile_dust`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn hit_tiles_dust(
    world: &World,
    pos: Vec2,
    vel: Vec2,
    width: i32,
    height: i32,
    rng: &mut dyn DropRng,
    gen_rng: &mut tr_core::UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    for (x, y) in crate::collision::hit_tiles(world, [pos.x, pos.y], [vel.x, vel.y], width, height) {
        if tr_core::edit::check_tile_breakability(world, x, y) == 2 {
            continue;
        }
        let Some(tile) = world.tile(x, y).copied() else {
            continue;
        };
        kill_tile_dust(x, y, &tile, true, rng, gen_rng, dust, dust_ctx, world);
    }
}

/// The bounce ladder's `Collision.HitTiles(position, velocity, width,
/// height)` + `SoundEngine.PlaySound(0, (int)position.X, (int)position.Y)`
/// pair (`Projectile.cs:18977-18978`/`:18996-18997`/`:19012-19013`/
/// `:19085-19086`/`:19108-19109`/`:19196-19197`/`:19288-19289`): the
/// HitTiles dust loop runs BEFORE the caller rewrites velocity (so it reads
/// the collision-resolved `p.vel`). The 1048 Poulder's `:19259` HitTiles +
/// Item177 pair runs inline in its own arm (its sound id is not 0).
#[allow(clippy::too_many_arguments)]
fn dig(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    gen_rng: &mut tr_core::UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    hit_tiles_dust(world, p.pos, p.vel, p.w as i32, p.h as i32, rng, gen_rng, dust, dust_ctx);
    p.wants_sound = Some((0, 0, p.pos.x, p.pos.y, 0.0, 1.0));
}

/// Queue one `KillTile_PlaySounds` cue set (`WorldGen.cs:67064-67212`) on the
/// slot's cut-sound queue in C# play order: the primary cue, the extra cue
/// (231), then the `!fail` shatter tail. 147/224 roll `genRand.Next(2)` on
/// the active stream (cut kinds 481-484 never consume RNG in C#).
fn queue_kill_sounds(
    p: &mut Projectile,
    kind: u16,
    frame_x: i16,
    fail: bool,
    x: i32,
    y: i32,
    rng: Option<&mut tr_core::UnifiedRandom>,
) {
    let sounds = match rng {
        Some(r) => tr_core::edit::kill_tile_sound_with_rng(kind, frame_x, fail, r),
        None => {
            let mut scratch = tr_core::UnifiedRandom::new(0);
            tr_core::edit::kill_tile_sound_with_rng(kind, frame_x, fail, &mut scratch)
        }
    };
    let px = x as f32 * 16.0;
    let py = y as f32 * 16.0;
    for cue in [sounds.primary, sounds.extra, sounds.shatter].into_iter().flatten() {
        p.wants_sounds.push((cue.0, i32::from(cue.1), px, py, 0.0, 1.0));
    }
}

/// `WorldGen.KillTile(x, y)` (`WorldGen.cs:64145`) for one boulder-cut cell
/// (`Projectile.cs:17955`/`:17993`), in C# order: the `CheckTileBreakability`
/// gate (`:64165-64173` — `2` returns silent, `1` turns the hit into the
/// `fail = true` tick), `KillTile_PlaySounds` (`:64184-64187`), the dust loop
/// (`:64328-64332`, amount 0 for 484, 3 per 481-483 cell) and the full kill
/// on the active `genRand` stream (`WorldGen.genRand == Main.rand` during
/// `UpdateProjectiles`). Every cascaded 481-483 chain cell runs its own
/// `KillTile` in C# (`:64460-64461`): the core cascade hook emits that child's
/// sound + 3-dust loop at the child's entry, interleaved with the chain's
/// `genRand.Next` rolls. The debris spawns:
/// * 484 (2x2 boulder trap) -> the core `Check2x2` collapse records 727
///   RollingCactus in `boulder_projectiles` at the snapped origin
///   `(ox*16 + 15.5, oy*16 + 16)`, damage 35, knockback 10
///   (`WorldGen.cs:49228-49266`), spawned when the remaining 2x2 cells
///   collapse (`SquareTileFrame`), never from the cut cell unconditionally;
/// * 481-483 -> the 736-738 dungeon shards the port's `kill_tile` records
///   in `brick_debris` for the hit cell and every cascaded neighbour
///   (`WorldGen.cs:64418-64480`), at `(i*16+8, j*16+8)` velocity
///   `(0, 0.41)`, damage 20 (`40` = the 57-thorn shard, 15).
/// `Projectile.NewProjectile`'s `SetDefaults` half-box subtract
/// (`Projectile.cs:10943-10944`) is applied here because the port's spawn
/// seam takes the top-left. The requests park on the slot's generic
/// `wants_dart_spawns` queue, drained by the pool right after the slot's
/// sub-steps (`projectile.rs` `update_dust`). The kill's support-popped
/// objects / nested cells' `KillTile_DropItems` (`:64489-64493`) park on
/// `wants_cut_kill_drops`, resolved by the world sim via `break_drop_events`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cut_tile_kill(
    p: &mut Projectile,
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut dyn DropRng,
    gen_rng: &mut tr_core::UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    let Some(tile) = world.tile(x, y).copied() else {
        return;
    };
    if !tile.active() {
        return;
    }
    // `:64165-64173` — `CheckTileBreakability`: `2` is the silent refusal
    // (returns before the sound, dust and kill), `1` sets `fail = true`
    // (`:64166-64169`): the dust loop takes the fail amount and the tile
    // stays (`:64338-64365`).
    let breakability = tr_core::edit::check_tile_breakability(world, x, y);
    if breakability == 2 {
        return;
    }
    let fail = breakability == 1;
    // `:64184-64187` — `KillTile_PlaySounds` runs BEFORE the dust loop.
    queue_kill_sounds(p, tile.kind, tile.frame_x, fail, x, y, rng.as_unified_random());
    kill_tile_dust(x, y, &tile, fail, rng, gen_rng, dust, dust_ctx, &*world);
    let kill = if let Some(ur) = rng.as_unified_random() {
        // `:64460-64461` — the cascaded 481-483 child's own `KillTile`: its
        // sound + dust loop run at the child's entry, before its chain.
        let mut hook = |w: &World,
                        ur: &mut tr_core::UnifiedRandom,
                        nx: i32,
                        ny: i32,
                        nt: &tr_core::tile::Tile| {
            queue_kill_sounds(p, nt.kind, nt.frame_x, false, nx, ny, Some(&mut *ur));
            let dr: &mut dyn DropRng = ur;
            kill_tile_dust(nx, ny, nt, false, dr, gen_rng, dust, dust_ctx, w);
        };
        tr_core::edit::kill_tile_with_cascade_hook(world, x, y, false, ur, &mut hook)
    } else {
        tr_core::edit::kill_tile_legacy(world, x, y, false)
    };
    let Some(kill) = kill else {
        return;
    };
    // `:64418-64480`: the cracked-dungeon-brick debris shards (hit cell +
    // the 481-483 chain's cascaded neighbours).
    for (bx, by, ptype) in kill.brick_debris {
        let damage = if ptype == 40 { 15 } else { 20 };
        let (bw, bh) = proj_data(ptype).map_or((0.0, 0.0), |d| (d.w, d.h));
        p.wants_dart_spawns.push((
            ptype,
            bx as f32 * 16.0 + 8.0 - bw * 0.5,
            by as f32 * 16.0 + 8.0 - bh * 0.5,
            0.0,
            0.41,
            damage,
            0.0,
            0.0,
            0.0,
            0,
            0.0,
        ));
    }
    // `Check2x2`'s boulder-trap projectile tail (`WorldGen.cs:49228-49266`):
    // the snapped-origin projectile (484 -> 727 at `(ox*16+15.5, oy*16+16)`,
    // damage 35, knockback 10) the core records when the remaining 2x2 cells
    // collapse; the `NewProjectile` half-box subtract (`:10943-10944`) lands
    // the top-left.
    for (ptype, cx, cy, damage) in kill.boulder_projectiles {
        let (bw, bh) = proj_data(ptype).map_or((0.0, 0.0), |d| (d.w, d.h));
        p.wants_dart_spawns.push((
            ptype,
            cx - bw * 0.5,
            cy - bh * 0.5,
            0.0,
            0.0,
            damage,
            10.0,
            0.0,
            0.0,
            0,
            0.0,
        ));
    }
    // `:64184-64187` for the 484 cells the `Check2x2` kill loop removes
    // (`:49028-49038`): each nested `KillTile(484)` plays the legacy Dig cue
    // (the 484 dust amount is 0). The `cell_kills` bucket runs in kill order.
    for ck in &kill.cell_kills {
        if ck.kind == 484 {
            queue_kill_sounds(p, ck.kind, ck.frame_x, false, ck.x, ck.y, rng.as_unified_random());
        }
    }
    // `:64489-64493` — the kill's item/object drops (a support-popped torch
    // or furniture from the kill's 3x3 `SquareTileFrame` cascade, plus the
    // nested cells' `KillTile_DropItems`): park them for the world sim's
    // `break_drop_events` drain on the same tick.
    if !kill.object_drops.is_empty() || !kill.cell_kills.is_empty() {
        p.wants_cut_kill_drops.push(tr_core::edit::TileKill {
            object_drops: kill.object_drops,
            cell_kills: kill.cell_kills,
            ..Default::default()
        });
    }
}

/// The blocked-move tile-cut prologue (`Projectile.cs:17926-18001`): the
/// 484 enchanted-sword cut (unconditional) then the `Next(3)`-gated
/// cracked-brick cut. The boulder gate folds: `CanCutTiles()` true (no
/// boulder on the `:15329` refusal list), `friendly || hostile` true,
/// `GetTileCutIgnorance(allowRegrowth: false, trap)` (`Player.cs:45090-45102`)
/// = `TileCutIgnore.IgnoreDontHurtNature` when `!fromTrap && dontHurtNature`
/// (`TileID.cs:86`) else `TileCutIgnore.None`. It is built with
/// `Factory.CreateBoolSet(true, 654, 444, 485, 231, 484, 32, 352, 655, 69,
/// 51, 481, 482, 483)` (`SetFactory.cs:97-109`): every entry is `true`
/// EXCEPT the listed kinds, which are set `false` (= NOT ignored). 484 and
/// the cracked bricks 481-483 are in that false list, so the `!ignore[kind]`
/// scan never skips them: a non-trap 1021/1047 owner with dontHurtNature
/// still cuts 484 and 481-483 (the ignore set would only skip other kinds,
/// which neither scan targets). Trap projectiles get `None` as well.
/// The owner gate and `damage > 0` stay live. Each cut runs the C#
/// `WorldGen.KillTile` (`cut_tile_kill`): the breakability gate + sound +
/// dust loop + full kill on the passed stream, the 736-738 debris intent and
/// the `Check2x2` 727 intent.
fn tile_cut_prologue(
    p: &mut Projectile,
    world: &mut World,
    rng: &mut dyn DropRng,
    local_owner: u8,
    player: Option<&Player>,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    let x0 = (((p.pos.x + p.vel.x - 1.0) / 16.0) as i32).max(0);
    let x1 = ((((p.pos.x + p.w + p.vel.x + 1.0) / 16.0) as i32) + 1).min(world.width);
    let y0 = (((p.pos.y + p.vel.y - 1.0) / 16.0) as i32).max(0);
    let y1 = ((((p.pos.y + p.h + p.vel.y + 1.0) / 16.0) as i32) + 1).min(world.height);
    let gate = p.owner == local_owner && p.damage > 0;
    // `:17948`/`:17986` — `Main.player[owner].GetTileCutIgnorance(false, trap)`:
    // `!fromTrap && dontHurtNature` → `TileCutIgnore.IgnoreDontHurtNature`
    // (`CreateBoolSet(true, ...)`: 484 and 481-483 are the false/exempt
    // entries, so they are not skipped), otherwise `None`.
    let ignore_dont_hurt_nature = !p.trap && player.is_some_and(|pl| pl.dont_hurt_nature);
    // `WorldGen.genRand`'s port mirror (`World::frame_rng`): snapshot before
    // the cascade and write the advanced state back before every return
    // (the `editing::break_tile` convention).
    let mut gen_rng = world.frame_rng.clone();
    // `:17949-17962` — the 484 cut (the gate precedes the scan).
    if gate {
        for i in x0..x1 {
            for j in y0..y1 {
                let cut = world.tile(i, j).is_some_and(|t| {
                    !(ignore_dont_hurt_nature && td::SET_IGNORE_DONT_HURT_NATURE.has(t.kind))
                        && t.kind == 484
                        && can_cut_tile(world, i, j)
                });
                if cut {
                    cut_tile_kill(p, world, i, j, rng, &mut gen_rng, dust, dust_ctx);
                }
            }
        }
    }
    // `:17948` — the C# evaluates `Main.rand.Next(3) == 0` FIRST, then the
    // owner/CanCutTiles/friendly/damage gate: the draw fires on EVERY
    // blocked move, even for a non-local owner or a zero-damage boulder.
    let roll = rng.next_range(0, 3);
    if roll != 0 || p.owner != local_owner || p.damage <= 0 {
        world.frame_rng = gen_rng;
        return;
    }
    for i in x0..x1 {
        for j in y0..y1 {
            let cut = world.tile(i, j).is_some_and(|t| {
                t.active()
                    && !(ignore_dont_hurt_nature
                        && td::SET_IGNORE_DONT_HURT_NATURE.has(t.kind))
                    && td::SET_CRACKED_BRICKS.has(t.kind)
                    && can_cut_tile(world, i, j)
            });
            if cut {
                cut_tile_kill(p, world, i, j, rng, &mut gen_rng, dust, dust_ctx);
            }
        }
    }
    world.frame_rng = gen_rng;
}

/// The 727 RollingCactus X-bounce `Kill()` latch (the 1047
/// `RAINBOW_DEATH_CONSUMED` pattern): the C# `Kill()` at `Projectile.cs:19128`
/// runs `Kill_Inner`'s 727 family arm (`:76369-76482` switch: num623 = 40,
/// the 30× type-40 `Dust.NewDust` + `Next(2)` ×1.4 gate
/// + ×1.9 corpse compound) BEFORE the spike burst's `Next(3, 6)`/`NextFloat`.
/// `bounce_ladder` runs that loop inline at the `Kill()` point and stamps
/// `ai[2]` so the pool's later `boulder_kill` skips the duplicate body. The
/// 727 uses only `ai[0]` (the `:26622` first-tick latch), so `ai[2]` is free.
pub(crate) const ROLLING_DEATH_CONSUMED: f32 = -1.0;

/// `Spawn_PooFly`'s `LittleFlyingCritterParticle.Prepare(FlyType.RegularFly,
/// pos, 300)` draws (`LittleFlyingCritterParticle.cs:44-61`, the same order
/// `orch_dust::poo_fly` mirrors): Next(8) variant row, Next(5) variant
/// column, `NextVector2Circular(4f, 8f)` local position (unit angle + radius
/// = 2 floats), `RandomizeVelocity`'s `NextVector2Circular(1f, 1f)` (2
/// floats), Next(6) lifetime roll (`300 + Next(6) * 60`). The port has no
/// `_poolFlies` pool (`orch_dust::poo_fly` documents the particle renderer
/// skip), so `CountParticlesInUse()` is 0 <= 50: the `num <= 50`
/// short-circuit takes the spawn arm and the `> 50` gate's
/// `Main.rand.NextFloat()` never draws.
fn poo_fly_prepare_draws(rng: &mut dyn DropRng) {
    let _ = rng.next_range(0, 8);
    let _ = rng.next_range(0, 5);
    let _ = next_vector2_circular(rng, 4.0, 8.0);
    let _ = next_vector2_circular(rng, 1.0, 1.0);
    let _ = rng.next_range(0, 6);
}

/// The per-kind bounce ladder (`Projectile.cs:18960-19296`) — runs on a
/// blocked move (`flag`, the `:17896-17904` velocity/slope change). Returns
/// the 727's spike requests (the pool resolves them with the corpse lift).
/// `dust`/`dust_ctx` carry the movement-dust bodies (the 1053's `:18964-18976`
/// 10×2 burst and the 1048's `:19261-19265` 10-dust ring — this task's sites);
/// `gen_rng` is the `WorldGen.genRand` mirror (`world.frame_rng` snapshot)
/// for the `Collision.HitTiles` dust loop.
#[allow(clippy::too_many_arguments)]
fn bounce_ladder(
    p: &mut Projectile,
    last: Vec2,
    world: &World,
    npcs: &[Npc],
    player: Option<&Player>,
    rng: &mut dyn DropRng,
    gen_rng: &mut tr_core::UnifiedRandom,
    local_owner: u8,
    spam_survives: bool,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) -> Vec<SpikeSpawn> {
    let mut spikes = Vec::new();
    match p.kind {
        // `:18960-18986` — the 1055/99/1005/1014/1053/1057 group.
        GHOULDER | BOULDER | MINI_BOULDER | LIFE_CRYSTAL_BOULDER | LAVA_BOULDER
        | BOULDER_THAT_SPAWNS_PET => {
            if p.vel.y != last.y && last.y > 5.0 {
                // `:18964-18976` — the 1053's 10×2 bounce burst (this task's
                // movement site): per iteration a type-6 scale-2 dust (vel ×8,
                // noGravity) then a type-6 scale-1.25 dust (vel ×2, X ×1.5,
                // Y −2), both at `(pos.X, pos.Y + 8)` box `(w, h − 8)`. No
                // explicit argument draws — only the NewDust internals.
                if p.kind == LAVA_BOULDER {
                    for _ in 0..10 {
                        let anchor = Vec2::new(p.pos.x, p.pos.y + 8.0);
                        let idx = dust.new_dust(
                            &mut DustDraw(rng), dust_ctx, world,
                            anchor, p.w as i32, p.h as i32 - 8,
                            6, 0.0, 0.0, 100, Color::default(), 2.0,
                        );
                        let d = dust.slot_mut(idx);
                        d.velocity *= 8.0;
                        d.no_gravity = true;
                        let idx = dust.new_dust(
                            &mut DustDraw(rng), dust_ctx, world,
                            anchor, p.w as i32, p.h as i32 - 8,
                            6, 0.0, 0.0, 100, Color::default(), 1.25,
                        );
                        let d = dust.slot_mut(idx);
                        d.velocity *= 2.0;
                        d.velocity.x *= 1.5;
                        d.velocity.y -= 2.0;
                    }
                }
                dig(p, world, rng, gen_rng, dust, dust_ctx);
                p.vel.y = -last.y * 0.2;
                if p.kind == GHOULDER {
                    p.ai[1] = 1.0;
                } else if p.kind == BOULDER_THAT_SPAWNS_PET {
                    p.kill_now();
                }
            }
            if p.vel.x != last.x {
                if p.kind == GHOULDER {
                    if p.ai[1] != 1.0 {
                        p.ai[1] = 1.0;
                        dig(p, world, rng, gen_rng, dust, dust_ctx);
                    }
                } else {
                    p.kill_now();
                }
            }
        }
        // `:18987-19014` — the 1021 MoonBoulder.
        MOON_BOULDER => {
            if p.vel.y != last.y {
                if last.y > 4.0 {
                    dig(p, world, rng, gen_rng, dust, dust_ctx);
                    p.vel.y = -last.y * 0.9;
                } else if last.y > 0.0 {
                    p.local_ai[1] = 999.0;
                }
            }
            if p.vel.x != last.x {
                if p.local_ai[1] <= 3.0 {
                    p.vel.x = -last.x * 0.75;
                    p.local_ai[1] += 1.0;
                } else {
                    p.kill_now();
                }
            }
        }
        // `:19015-19077` — the 1013 BouncyBoulder.
        BOUNCY_BOULDER => {
            let (fx, fy) = bounce_factors(last, 0.95);
            let aged = p.local_ai[0] >= 500.0;
            let mut hard = false;
            if p.vel.y != last.y {
                if aged || last.y.abs() > 5.0 {
                    hard = true;
                }
                p.vel.y = -last.y * fy;
            }
            if p.vel.x != last.x {
                if aged || last.x.abs() > 5.0 {
                    hard = true;
                }
                p.vel.x = -last.x * fx;
            }
            if hard {
                p.local_ai[1] += 1.0;
                dig(p, world, rng, gen_rng, dust, dust_ctx);
            }
            if p.vel.length() < 0.1 && p.local_ai[0] > 50.0 {
                p.kill_now();
            }
            if p.local_ai[1] > 20.0 {
                p.kill_now();
            }
        }
        // `:19078-19081` — the 1047 smart bounce.
        RAINBOW_BOULDER => {
            rainbow_check_bounce(
                p, last, world, npcs, player, rng, gen_rng, local_owner, spam_survives, dust,
                dust_ctx,
            );
        }
        // `:19082-19125` — the 727 RollingCactus.
        ROLLING_CACTUS => {
            if p.vel.y != last.y && last.y > 5.0 {
                dig(p, world, rng, gen_rng, dust, dust_ctx);
                p.vel.y = -last.y * 0.65;
                spikes.extend(cactus_spike_burst(p, rng, local_owner));
            }
            if p.vel.x != last.x {
                if p.active {
                    // `:19128-19129` — the C# `Kill()` is inline here, so the
                    // 727 family arm's 30× type-40 dust loop (`:76369-76482`
                    // switch; sound 0, num623 = 40) spends
                    // its draws BEFORE the spike burst's `Next(3, 6)` /
                    // `NextFloat` (`:19129-19141`). The latch makes the pool's
                    // deferred `boulder_kill` skip the duplicate body.
                    family_dust_loop(p, 30, 1.9, 40, 1.4, rng, dust, dust_ctx, world);
                    p.ai[2] = ROLLING_DEATH_CONSUMED;
                    p.kill_now();
                }
                spikes.extend(cactus_spike_burst(p, rng, local_owner));
            }
        }
        // `:19126-19188` — the 1054 SpiderBoulder. The localAI[0] age never
        // advances for the 1054 (the `:26022` arm names only 1013/1048 — a
        // verbatim quirk: `flag20` and the rest-kill never fire).
        SPIDER_BOULDER => {
            let (fx, fy) = bounce_factors_custom(last, 0.8, 0.6);
            let aged = p.local_ai[0] >= 500.0;
            let mut hard = false;
            if p.vel.y != last.y {
                if aged || last.y.abs() > 5.0 {
                    hard = true;
                }
                p.vel.y = -last.y * fy;
            }
            if p.vel.x != last.x {
                if aged || last.x.abs() > 2.0 {
                    hard = true;
                    p.local_ai[1] += 1.0;
                }
                p.vel.x = -last.x * fx;
            }
            if hard {
                dig(p, world, rng, gen_rng, dust, dust_ctx);
            }
            if p.vel.length() < 0.1 && p.local_ai[0] > 50.0 {
                p.kill_now();
            }
            if p.local_ai[1] > 1.0 {
                p.kill_now();
            }
        }
        // `:19189-19264` — the 1048 Poulder. W5-PROJ-DEEP POULDER_BOUNCE_BAND:
        // the 1048's partial bands are 0.1/0.2/0.45 (`:19199-19208`), NOT the
        // generic 0.1/0.25/0.5.
        POULDER => {
            let (fx, fy) = bounce_factors_poulder(last);
            let aged = p.local_ai[0] >= 500.0;
            let mut hard = false;
            if p.vel.y != last.y {
                if aged || last.y.abs() > 4.0 {
                    hard = true;
                }
                p.vel.y = -last.y * fy;
            }
            if p.vel.x != last.x {
                if aged || last.x.abs() > 4.0 {
                    hard = true;
                }
                p.vel.x = -last.x * fx;
            }
            if hard {
                p.local_ai[1] += 3.0;
                // `:19259` — `Collision.HitTiles(position, velocity, width,
                // height)` before the Item177 cue and the 10-dust ring.
                hit_tiles_dust(
                    world, p.pos, p.vel, p.w as i32, p.h as i32, rng, gen_rng, dust, dust_ctx,
                );
                p.wants_sound = Some((2, 177, p.pos.x, p.pos.y, 0.0, 1.0));
                // `:19242-19246` — 10 dust (this task's movement site): each a
                // NextVector2FromRectangle(Hitbox) pair (2 floats) THEN the
                // type-322 body at `vector23 − One`, box 2×2, speeds −vel×0.5.
                // The C# reads the POST-bounce velocity (the writes above).
                for _ in 0..10 {
                    let v23 = next_vector2_from_rect(rng, p.pos.x, p.pos.y, p.w, p.h);
                    dust.new_dust(
                        &mut DustDraw(rng), dust_ctx, world,
                        v23 - Vec2::ONE, 2, 2, 322,
                        -p.vel.x * 0.5, -p.vel.y * 0.5, 0, Color::default(), 1.0,
                    );
                }
                // `:19266-19273` — the 2+Next(2) PooFly requests: the bound is
                // re-rolled on EVERY loop test (the C# puts `Main.rand.Next(2)`
                // in the for-condition), then per iteration the
                // `NextVector2FromRectangle(Hitbox)` pair (2 floats) and the
                // synchronous `RequestParticleSpawn(clientOnly: true, PooFly,
                // PositionInWorld = vector24 + velocity * -1f)` → `Spawn_PooFly`
                // (`ParticleOrchestrator.cs:2326-2335`). The port has no
                // `_poolFlies` pool, so the `num <= 50` short-circuit takes the
                // spawn arm without the `> 50` `NextFloat` gate, and
                // `LittleFlyingCritterParticle.Prepare` spends its 7 draws
                // (`poo_fly_prepare_draws`) INLINE before the next loop test's
                // `Next(2)` — the particle renderer itself is unported.
                let mut flies = 0i32;
                while flies < 2 + rng.next_range(0, 2) {
                    let v24 = next_vector2_from_rect(rng, p.pos.x, p.pos.y, p.w, p.h);
                    let _position_in_world = v24 - p.vel; // `vector24 + velocity * -1f`
                    poo_fly_prepare_draws(rng);
                    flies += 1;
                }
            }
            if p.vel.length() < 0.1 && p.local_ai[0] > 50.0 {
                p.kill_now();
            }
            if p.local_ai[1] > 20.0 {
                p.kill_now();
            }
        }
        // `:19265-19277` — the 655 BeeHive.
        BEE_HIVE => {
            if p.vel.y != last.y && last.y > 5.0 {
                dig(p, world, rng, gen_rng, dust, dust_ctx);
                p.vel.y = -last.y * 0.2;
            }
            if p.vel.x != last.x {
                p.kill_now();
            }
        }
        _ => {}
    }
    spikes
}

/// The shared 0.95-band bounce factors (`:19017-19044` and the 1047 twin
/// `:20052-20079`): `< 0.5 → 0.1`, `< 0.75 → 0.25`, `< 1 → 0.5`, else the
/// full factor.
fn bounce_factors(last: Vec2, full: f32) -> (f32, f32) {
    bounce_factors_custom(last, full, full)
}

/// The per-axis-full-factor form (the 1054's 0.8/0.6, the 1048's 0.75/0.75).
fn bounce_factors_custom(last: Vec2, full_x: f32, full_y: f32) -> (f32, f32) {
    let band = |v: f32, full: f32| {
        if v < 0.5 {
            0.1
        } else if v < 0.75 {
            0.25
        } else if v < 1.0 {
            0.5
        } else {
            full
        }
    };
    (band(last.x.abs(), full_x), band(last.y.abs(), full_y))
}

/// The 1048 Poulder's restitution bands (`Projectile.cs:19199-19208`):
/// partial `< 0.5 -> 0.1`, `< 0.75 -> 0.2`, `< 1 -> 0.45`, else `0.75` —
/// the 0.2/0.45 pair differs from the generic 0.1/0.25/0.5 band.
/// `W5-PROJ-DEEP POULDER_BOUNCE_BAND` (the anchor marker).
fn bounce_factors_poulder(last: Vec2) -> (f32, f32) {
    let band = |v: f32| {
        if v < 0.5 {
            0.1
        } else if v < 0.75 {
            0.2
        } else if v < 1.0 {
            0.45
        } else {
            0.75
        }
    };
    (band(last.x.abs()), band(last.y.abs()))
}

/// `HandleMovement`'s boulder half (`Projectile.cs:17469-19864`): the
/// `flag6 = true` collision (no boulder is projPet / on the fall-through
/// switch), the wet drag (`:17612-17655`), the 16-px hoik step loop
/// (`:17702-17845`) with the slope pass after every step, the blocked-move
/// tile-cut + bounce ladder, and `UpdatePosition`'s integrate
/// (`:20433-20446`). Returns the 727's spike requests.
#[allow(clippy::too_many_arguments)]
fn boulder_movement(
    p: &mut Projectile,
    world: &mut World,
    npcs: &[Npc],
    player: Option<&Player>,
    rng: &mut dyn DropRng,
    local_owner: u8,
    spam_survives: bool,
    wet_vel_start: Vec2,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) -> Vec<SpikeSpawn> {
    let mut spikes = Vec::new();
    // `:16765` — wetVelocity starts at the PRE-AI velocity snapshot. The
    // `tileCollide` wet branch below still rewrites it; a wet, non-colliding
    // boulder integrates this snapshot (`:20439-20445`).
    let mut wet_vel = wet_vel_start;
    let mut hoik_ran = false;
    if p.tile_collide {
        let last = p.vel;
        let mut blocked = false;
        if p.wet {
            // `:17612-17655` — the liquid factor: shimmer 0.375, honey
            // 0.25, water 0.5; a BLOCKED axis keeps its full value.
            let factor = if p.shimmer_wet {
                0.375
            } else if p.honey_wet {
                0.25
            } else {
                0.5
            };
            let before = p.vel;
            let tc = crate::collision::tile_collision(
                world,
                [p.pos.x, p.pos.y],
                [p.vel.x, p.vel.y],
                p.w,
                p.h,
                true,
                true,
            );
            p.vel = Vec2::new(tc.vel[0], tc.vel[1]);
            wet_vel = p.vel * factor;
            if p.vel.x != before.x {
                wet_vel.x = p.vel.x;
            }
            if p.vel.y != before.y {
                wet_vel.y = p.vel.y;
            }
            // `:17656-17698` — the wet slope pass (fall: true).
            let sc = crate::collision::slope_collision(
                world,
                [p.pos.x, p.pos.y],
                [p.vel.x, p.vel.y],
                p.w,
                p.h,
                true,
            );
            if p.pos.x != sc.pos[0] || p.pos.y != sc.pos[1]
                || p.vel.x != sc.vel[0] || p.vel.y != sc.vel[1]
            {
                blocked = true;
            }
            p.pos = Vec2::new(sc.pos[0], sc.pos[1]);
            p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
        } else {
            // `:17702-17710` — the step-size clamp.
            let step = (p.w.min(p.h) as i32).clamp(3, 16) as f32;
            if p.vel.length() > step {
                // `:17711-17845` — the hoik step loop. The C# accumulates
                // into the LOCAL `vector`; the slope pass's
                // `vector12 = base.position - vector` offset keeps
                // `base.position` stationary (only the slope's own push
                // lands) — `UpdatePosition` integrates ONCE at the tail.
                hoik_ran = true;
                let probe = crate::collision::tile_collision(
                    world,
                    [p.pos.x, p.pos.y],
                    [p.vel.x, p.vel.y],
                    p.w,
                    p.h,
                    true,
                    true,
                );
                let mut remaining = p.vel.length();
                let mut dir = crate::projectile::safe_normalize(p.vel);
                if probe.vel[1] == 0.0 {
                    dir.y = 0.0;
                }
                let mut vector = p.pos;
                let mut zero = Vec2::ZERO;
                let mut steps = 0;
                while remaining > 0.0 {
                    steps += 1;
                    if steps > 300 {
                        break;
                    }
                    let vector9 = vector;
                    let take = remaining.min(step);
                    remaining -= take;
                    let sv = dir * take;
                    let tc = crate::collision::tile_collision(
                        world,
                        [vector.x, vector.y],
                        [sv.x, sv.y],
                        p.w,
                        p.h,
                        true,
                        true,
                    );
                    let moved = Vec2::new(tc.vel[0], tc.vel[1]);
                    vector += moved;
                    p.vel = moved;
                    // `:17744-17786` — the per-step slope pass with the
                    // position-offset trick.
                    let sc = crate::collision::slope_collision(
                        world,
                        [vector.x, vector.y],
                        [p.vel.x, p.vel.y],
                        p.w,
                        p.h,
                        true,
                    );
                    if vector.x != sc.pos[0] || vector.y != sc.pos[1]
                        || p.vel.x != sc.vel[0] || p.vel.y != sc.vel[1]
                    {
                        blocked = true;
                    }
                    let offset = p.pos - vector;
                    vector = Vec2::new(sc.pos[0], sc.pos[1]);
                    p.pos = vector + offset;
                    p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
                    // `:17788-17791` — the owner-gated in-loop SwitchTiles
                    // (objType 4, `!flag4`): only the 1005 MiniBoulder is
                    // unlisted in ForcePlateDetection among the boulders.
                    // Parked for the world sim (the wiring borrow).
                    if p.owner == local_owner
                        && vector != vector9
                        && !force_plate_detection_false(p.kind)
                    {
                        p.wants_boulder_switches.push((
                            vector.x, vector.y, vector9.x, vector9.y,
                            p.w as i32, p.h as i32, 4,
                        ));
                    }
                    zero += p.vel;
                }
                p.vel = zero;
                // `:17795-17802` — the last-velocity snap.
                if (p.vel.x - last.x).abs() < 0.0001 {
                    p.vel.x = last.x;
                }
                if (p.vel.y - last.y).abs() < 0.0001 {
                    p.vel.y = last.y;
                }
                // `:17803-17845` — the post-loop slope pass (same offset).
                let sc = crate::collision::slope_collision(
                    world,
                    [vector.x, vector.y],
                    [p.vel.x, p.vel.y],
                    p.w,
                    p.h,
                    true,
                );
                if vector.x != sc.pos[0] || vector.y != sc.pos[1]
                    || p.vel.x != sc.vel[0] || p.vel.y != sc.vel[1]
                {
                    blocked = true;
                }
                let offset = p.pos - vector;
                p.pos = Vec2::new(sc.pos[0], sc.pos[1]) + offset;
                p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
            } else {
                // `:17849-17892` — the single collision + slope pass.
                let tc = crate::collision::tile_collision(
                    world,
                    [p.pos.x, p.pos.y],
                    [p.vel.x, p.vel.y],
                    p.w,
                    p.h,
                    true,
                    true,
                );
                p.vel = Vec2::new(tc.vel[0], tc.vel[1]);
                let sc = crate::collision::slope_collision(
                    world,
                    [p.pos.x, p.pos.y],
                    [p.vel.x, p.vel.y],
                    p.w,
                    p.h,
                    true,
                );
                if p.pos.x != sc.pos[0] || p.pos.y != sc.pos[1]
                    || p.vel.x != sc.vel[0] || p.vel.y != sc.vel[1]
                {
                    blocked = true;
                }
                p.pos = Vec2::new(sc.pos[0], sc.pos[1]);
                p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
            }
        }
        // `:17896-17899` — the velocity-change flag.
        if last != p.vel {
            blocked = true;
        }
        if blocked {
            // `:17926-18001` — the tile-cut prologue, then the ladder.
            tile_cut_prologue(p, world, rng, local_owner, player, dust, dust_ctx);
            // `Collision.HitTiles`'s `KillTile` dust loop reads the
            // `WorldGen.genRand` mirror: snapshot/write back like the
            // prologue above (the `editing::break_tile` convention).
            let mut gen_rng = world.frame_rng.clone();
            spikes = bounce_ladder(
                p, last, world, npcs, player, rng, &mut gen_rng, local_owner, spam_survives,
                dust, dust_ctx,
            );
            world.frame_rng = gen_rng;
        }
    }
    // `UpdatePosition` (`:20433-20446`) — the wet/dry integrate. The C#
    // hoik loop already integrated its steps; the port's loop mirrors that
    // (pos += moved per step), so the tail integrate double-steps the hoik
    // path in C# TOO (`UpdatePosition` runs unconditionally at `:19858`) —
    // verbatim.
    p.pos += if p.wet { wet_vel } else { p.vel };
    // `:19859-19863` — the objType-4 pad call: `!flag2 && !flag4 &&
    // owner == myPlayer && (tileCollide | flag5) && pos != oldPosition`.
    // flag5 = false for every boulder (ForcePlateDetection carries no
    // `true` row for them). The request parks for the world sim.
    if !hoik_ran
        && !force_plate_detection_false(p.kind)
        && p.owner == local_owner
        && p.tile_collide
        && p.pos != p.old_position
    {
        p.wants_boulder_switches.push((
            p.pos.x, p.pos.y, p.old_position.x, p.old_position.y,
            p.w as i32, p.h as i32, 4,
        ));
    }
    spikes
}

/// The full per-sub-step boulder tick: the gfx decay, the AI arm, the generic
/// wet machine (`AI → wet → Shimmer`, `Projectile.cs:16785-17018`), the
/// Shimmer float, the `:17087` objType-3 plate scan, the `:17013`
/// oldPosition latch, `HandleMovement` and the `:17016-17026` direction
/// write. Returns the 727's spike requests.
#[allow(clippy::too_many_arguments)]
pub(crate) fn boulder_step(
    p: &mut Projectile,
    world: &mut World,
    npcs: &[Npc],
    player: Option<&Player>,
    rng: &mut dyn DropRng,
    local_owner: u8,
    tile_frame_665: i32,
    spam_survives: bool,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) -> Vec<SpikeSpawn> {
    if !BOULDER_KINDS.contains(&p.kind) {
        return Vec::new();
    }
    // The 1021 is hostile-ONLY (`:1866` sets no friendly flag — the `:788`
    // stock false); the port's slot default is true, so the arm holds the
    // C# state (the dungeon-debris precedent). The PVE walk's kind gate
    // reads it.
    if p.kind == MOON_BOULDER {
        p.friendly = false;
    }
    gfx_decay(p);
    // `:16765` — wetVelocity is snapshotted BEFORE the AI; a wet,
    // non-colliding boulder integrates this pre-AI velocity (`:20439-20445`).
    let wet_vel_start = p.vel;
    ai_boulder(p, world, npcs, player, rng, local_owner, tile_frame_665, spam_survives, dust, dust_ctx);
    // `:16800-17018` — the generic wet machine at its C# `Update` position:
    // `AI()` (`:16785`) → wet probe/latch/edge machine (`:16800-17018`) →
    // `Shimmer()` (`:17019-17022`) → oldPosition (`:17023`) → `HandleMovement`
    // (`:17025`). The probe reads the PRE-move box AFTER the AI, so the next
    // tick's AI sees the previous tick's probe like C# (`:16785`), while this
    // tick's Shimmer/HandleMovement see the fresh probe. The pool's post-arm
    // `wet_block` is skipped for the boulder kinds (this arm owns the machine;
    // a post-move re-probe would overwrite the flags with the moved box).
    // `ignoreWater` (the 1047, `:9926`) skips the whole machine inside
    // `wet_block`.
    let wet_killed = crate::projectile_wet::wet_block(p, world);
    if wet_killed {
        p.kill_time_left = p.time_left;
        p.time_left = 0;
        p.active = false;
    }
    // `:17009-17012` — the Shimmer float (the AI may have killed the slot;
    // the C# runs Shimmer on the dead slot too — its writes land on a corpse
    // nothing reads, but the port keeps the order).
    if p.shimmer_wet {
        shimmer_step(p);
    }
    // `:17013` — the oldPosition latch between the AI and HandleMovement.
    p.old_position = p.pos;
    let spikes = boulder_movement(
        p, world, npcs, player, rng, local_owner, spam_survives, wet_vel_start, dust, dust_ctx,
    );
    // `:17087-17090` — the objType-3 plate scan (netMode != 1 folds true),
    // emitted AFTER the move with this tick's (position, oldPosition) pair;
    // the C# returns at `:17027` when the movement killed the slot. Parked
    // for the world sim.
    if p.active && plate_scan_kind(p.kind) {
        p.wants_boulder_switches.push((
            p.pos.x, p.pos.y, p.old_position.x, p.old_position.y,
            p.w as i32, p.h as i32, 3,
        ));
    }
    // `:17016-17026` + `AutomaticallyChangesDirection` (`:17281-17288`,
    // true for aiStyle 25): the direction follows velocity.X's sign.
    p.direction = if p.vel.x < 0.0 { -1 } else { 1 };
    spikes
}

// =====================================================================
// The Kill() death hooks (pool-side; the corpse-flag lift precedents).
// =====================================================================

/// One parked item drop (`Item.NewItem`, `:74952`/`:74956`/`:75096`):
/// `(item, stack, x, y)` — the world sim drains it on the `UpdateItems`
/// stream (the bobber-catch precedent).
pub(crate) type BoulderDrop = (u16, i32, f32, f32);

/// One parked bee/spider spawn (`:76660-76668`, `:71718-71740`):
/// `(kind 210/211/164/165, x, y, vx, vy)` — `NewNPC`'s Bottom placement, the
/// world sim resolves it (the Queen-Bee volley / WallCreeper precedent).
pub(crate) type BoulderBee = (u16, f32, f32, f32, f32);

/// `BoulderExplosion` (`Projectile.cs:71662-71675`, the getGoodWorld 99
/// death): the `Next(2, 5)` shard count, per shard the two-float direction
/// (normalized ×8) and the 1005 spawn at `(int)(damage * 0.75)` / kb 0 /
/// timeLeft 300. Returns the shard payloads `(x, y, vx, vy, damage)`.
pub(crate) fn boulder_explosion(p: &Projectile, rng: &mut dyn DropRng) -> Vec<(f32, f32, f32, f32, i32)> {
    let count = rng.next_range(2, 5);
    let c = center(p);
    let damage = (p.damage as f64 * 0.75) as i32;
    let mut out = Vec::new();
    for _ in 0..count {
        let v = Vec2::new(rng.next_float() - 0.5, -rng.next_float() / 2.0);
        // `:71669-71670` — `Vector2.Normalize()` scales by `1/length`, so the exact
        // zero vector yields NaN (not `(0,0)`); the reciprocal keeps the
        // non-degenerate shards bit-identical too.
        let inv = 1.0 / v.length();
        let v = Vec2::new(v.x * inv, v.y * inv) * 8.0;
        out.push((c.x, c.y, v.x, v.y, damage));
    }
    out
}

/// The 1047 rainbow death burst (`Projectile.cs:72380-72450`). The `NextFloat`
/// hue seed, then per filled oldPos entry the `Next(1, 4)` count (the
/// 0.3/0.65/0.85 threshold decrements), the hue colour, and per dust the
/// type-267 body + the 3 explicit floats (velocity scale / scale / fadeIn)
/// + the position lerp + the white CloneDust. Then the 14 type-66 hue dust.
/// The two RainbowRodHit particles (`:72435-72442`) carry no settings draws
/// and run inline through the orchestrator emitter (`Spawn_RainbowRodHit`,
/// `orchestrator_dust::rainbow_rod_hit`, 272 draws + 12 dust-267 each). The ring
/// depth is the C# `oldPos.Length` — `trail_cache_length(1047)` = 25
/// (`ProjectileID.cs:387`).
///
/// CENSUS: this arm spawns **zero** `Gore.NewGore` — the "rainbow shards" are
/// dust 267/66 + particles, NOT gore (the family's only gore is the 1053 lava
/// four, [`lava_death_gore`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn rainbow_boulder_death(
    p: &Projectile,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
) {
    // The PreventSpam path already ran the body at its C# `Kill()` point and
    // latched `ai[2]` (a07-bld-01-1); the pool arm then skips the duplicate.
    if p.ai[2] == RAINBOW_DEATH_CONSUMED {
        return;
    }
    let target_start = center(p);
    let hue_seed = rng.next_float(); // `:72384`
    // `:72384` — the C# loops `num56 < oldPos.Length`, the per-kind
    // `TrailCacheLength` depth (the port's `trail_len`), never the storage cap.
    let len = p.trail_len as f32;
    let mut target3 = target_start;
    for (i, &op) in p.old_pos[..p.trail_len.min(p.old_pos.len())].iter().enumerate() {
        if op == Vec2::ZERO {
            break;
        }
        let vector8 = op;
        let lerp_value = crate::projectile::get_lerp_value(len, 0.0, i as f32);
        let new_color2 = hsl_color((hue_seed + lerp_value) % 1.0, 1.0, 0.65);
        let mut count = rng.next_range(1, 4); // `:71205`
        let num57 = 0.3 + (1.0 - 0.3) * lerp_value; // `MathHelper.Lerp(0.3, 1, lv)`
        let step = i as f32;
        if step >= len * 0.3 {
            count -= 1;
        }
        if step >= len * 0.65 {
            count -= 2;
        }
        if step >= len * 0.85 {
            count -= 3;
        }
        // `:71220` — DirectionTo(target3).SafeNormalize(Zero); target3 = vector8.
        let vector9 = safe_normalize_default(target3 - vector8, Vec2::ZERO);
        target3 = vector8;
        let vector10 = Vec2::new(p.w * 0.5, p.h * 0.5); // `base.Size / 2`
        for _ in 0..count.max(0) {
            // `:71225-71232` — the type-267 body, then the explicit floats.
            let idx = dust.new_dust(
                &mut DustDraw(rng), dust_ctx, world,
                vector8, p.w as i32, p.h as i32, 267,
                0.0, 0.0, 0, new_color2, 1.0,
            );
            {
                let d = dust.slot_mut(idx);
                d.velocity *= rng.next_float() * 0.8; // `:71226`
                d.no_gravity = true; // `:71227`
                d.scale = 0.9 + rng.next_float() * 1.2; // `:71228`
                d.fade_in = rng.next_float() * 1.2 * num57; // `:71229`
                d.velocity += vector9 * 6.0; // `:71230`
                d.scale *= num57; // `:71231`
                // `:71232` — Vector2.Lerp(vector8 + vector10, dust.position, lv).
                let from = vector8 + vector10;
                d.position = from + (d.position - from) * lerp_value;
            }
            // `:71233-71239` — the white clone (the sentinel guard is the C#'s
            // `num59 != 6000`; clone_dust also guards internally).
            if idx != tr_core::particles::DUST_SENTINEL {
                let cidx = dust.clone_dust(&mut DustDraw(rng), dust_ctx, world, idx);
                let c = dust.slot_mut(cidx);
                c.scale /= 2.0;
                c.fade_in *= 0.85;
                c.color = Color::new(255, 255, 255, 255);
            }
        }
    }
    // `:72435-72442` — the two RainbowRodHit particles run INLINE at the
    // centre (num61 = 0, 0.25; movement = UnitX.RotatedBy(num61×2π)×16;
    // RequestParticleSpawn executes the 272-draw / 12-dust-267 body here).
    // The emitter ignores the settings' invoker.
    if let Some(ur) = rng.as_unified_random() {
        for step in 0..2 {
            let num = step as f32 * 0.25;
            let mov = crate::bow_launch::rotated_by(
                Vec2::new(1.0, 0.0),
                (num * (std::f32::consts::PI * 2.0)) as f64,
            ) * 16.0;
            let settings = crate::orchestrator_dust::OrchestraSettings {
                position: target_start,
                movement: mov,
                info: 0,
                invoker: p.owner,
            };
            crate::orchestrator_dust::rainbow_rod_hit(&settings, &mut *ur, dust, dust_ctx, world);
        }
    }
    // `:72443-72449` — the 14 type-66 hue dust.
    for _ in 0..14 {
        let hue = rng.next_float(); // `:71252` the hslToRgb hue argument
        let idx = dust.new_dust(
            &mut DustDraw(rng), dust_ctx, world,
            p.pos, p.w as i32, p.h as i32, 66,
            0.0, 0.0, 100, hsl_color(hue, 1.0, 0.5), 1.7,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 3.0;
    }
}

/// `WorldGen.PlaceLiquid`'s lava arm (`WorldGen.cs:4578-4629`) — the
/// LavaBoulderExplosion's flood. The full-box solid refusal, the
/// same-type/empty fill (saturating at 255) and the merge tiles (lava over
/// water → 56 obsidian, over honey → 230, over shimmer → 659 —
/// `Liquid.GetLiquidMergeTypes`, `Liquid.cs:1375`). The add branch calls the
/// `SquareTileFrame` equivalent itself (`:4602`); the merge branch frames via
/// `edit::place_tile`. The net sends skip.
fn place_lava(world: &mut World, x: i32, y: i32, entity_free: bool) {
    let Some(t) = world.tile(x, y).copied() else { return };
    if t.active()
        && !t.inactive()
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
    {
        return;
    }
    let existing = if t.flags & tr_core::tile::FLAG_LIQUID_LAVA != 0 {
        1
    } else if t.flags & tr_core::tile::FLAG_LIQUID_HONEY != 0 {
        2
    } else if t.flags & tr_core::tile::FLAG_LIQUID_SHIMMER != 0 {
        3
    } else {
        0
    };
    if t.liquid == 0 || existing == 1 {
        if let Some(tile) = world.tile_mut(x, y) {
            tile.set_liquid_kind(tr_core::tile::LiquidKind::Lava);
            tile.liquid = tile.liquid.saturating_add(255);
        }
        // `:4602` — `WorldGen.SquareTileFrame(x, y)` (resetFrame default true):
        // the 3×3 ring refresh the add branch owes the tile frame.
        let _ = tr_core::framing::reframe_tiles_area(world, x, y, 1, true);
        return;
    }
    // The merge: clear the liquid, place the merge tile.
    let merge = match existing {
        0 => 56,
        2 => 230,
        3 => 659,
        _ => return,
    };
    if let Some(tile) = world.tile_mut(x, y) {
        tile.liquid = 0;
        tile.set_liquid_kind(tr_core::tile::LiquidKind::Water);
    }
    // `WorldGen.PlaceTile(i, j, merge)` (`Liquid.cs:1375` → `WorldGen.cs:4524`)
    // runs with `forced = false`, so the `Collision.EmptyTile` entity veto
    // applies; thread the caller's overlap result through the entity-aware seam.
    let mut place_rng = tr_core::UnifiedRandom::new(world.seed as i32);
    let _ = tr_core::edit::place_tile_with_entities(
        world,
        x,
        y,
        merge,
        entity_free,
        &mut place_rng,
        false,
    );
}

/// `LavaBoulderExplosion` (`Projectile.cs:71637-71651`): the radius-4 lava
/// flood around `((int)Center.X / 16, (int)Center.Y / 16)` (the C# truncates
/// the centre BEFORE the tile divide), gated on `Distance < 4` +
/// `Collision.CanHit` from the shot's box to the tile.
pub(crate) fn lava_boulder_explosion(
    p: &Projectile,
    world: &mut World,
    entity_free: &dyn Fn(i32, i32) -> bool,
) {
    let c = center(p);
    let cx = c.x as i32 / 16;
    let cy = c.y as i32 / 16;
    let origin = Vec2::new(cx as f32, cy as f32);
    for i in (cx - 4)..=(cx + 4) {
        for j in (cy - 4)..=(cy + 4) {
            if origin.distance(Vec2::new(i as f32, j as f32)) < 4.0
                && can_hit(
                    world,
                    p.pos.x, p.pos.y, p.w, p.h,
                    i as f32 * 16.0, j as f32 * 16.0, 16.0, 16.0,
                )
            {
                place_lava(world, i, j, entity_free(i, j));
            }
        }
    }
}

/// `Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks`
/// (`Projectile.cs:71617-71635`) + `Utils.FloodFillTile`
/// (`Utils.cs:2380-2424`) + `DelegateMethods.SpreadPoopPyramid`/`SpreadTile`
/// (`DelegateMethods.cs:468-498`): the Poulder's death spreads the 666 poop
/// pyramid (size 2) from the centre tile (pushed up one row off a
/// half-brick). The BFS expands only through cells the pyramid plot accepts
/// (the C# flood-fill's `plot` gate). `TryKillingReplaceableTile`
/// (`WorldGen.cs:59312-59340`): the tileCut/breakable/drip cut with the
/// below-tile planter refusal (the 666 is not an alch soil, so the herb
/// exception never fires). This entry keeps the dust-free shape; the death
/// path's `SpreadTile` dust body (`DelegateMethods.cs:520-530`) rides
/// [`poulder_death_spread`].
#[allow(dead_code)] // the death path uses [`poulder_death_spread`]; this stays the dust-free witness entry
pub(crate) fn poulder_spread(p: &Projectile, world: &mut World) {
    let mut rng = tr_core::UnifiedRandom::new(world.seed as i32);
    let mut dust = DustPool::new();
    let dust_ctx = SpawnCtx::default();
    let mut drops = Vec::new();
    let mut sloped = Vec::new();
    poulder_spread_cells(
        p,
        world,
        &mut rng,
        &mut dust,
        &dust_ctx,
        &|_, _| true,
        |_, _, _, _, _, _| {},
        &mut drops,
        &mut sloped,
    );
}

/// [`poulder_spread`] with `SpreadTile`'s place-success dust body
/// (`DelegateMethods.cs:520-530`) and the post-PlaceTile tail
/// (`DelegateMethods.cs:531-578`): per placed 666 cell, three iterations of a
/// type-322 at scale 2.2 (`noGravity`, `velocity.y -= 1.2`, `velocity *= 4`)
/// followed by a type-322 at scale 1.3 (`velocity.y -= 1.2`,
/// `velocity *= 2`), then the y+1/y-1 slope flattens and the 3x3
/// embedded-plant `KillTile(fail: true)` loop. Each
/// `Dust.NewDustDirect(position, 16, 16, 322, 0, 0, 100, Transparent, scale)`
/// is six `Main.rand` draws (the g64 seam's box X/Y, the two velocity kicks,
/// `frame.Y` and the scale), so a visible death adds 36 draws per placed cell
/// at its C# position — between the family dust loop
/// (`Projectile.cs:76473-76482`) and the next kill arm. The pool's POULDER
/// arm (`Projectile.cs:76494-76497`) calls THIS entry, not
/// [`poulder_spread`].
pub(crate) fn poulder_death_spread(
    p: &Projectile,
    world: &mut World,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    entity_free: &dyn Fn(i32, i32) -> bool,
    drops: &mut Vec<tr_core::edit::TileKill>,
    sloped: &mut Vec<(i32, i32, bool)>,
) {
    poulder_spread_cells(
        p,
        world,
        rng,
        dust,
        dust_ctx,
        entity_free,
        |w, x, y, rng, dust, dust_ctx| {
            spread_tile_dust(w, x, y, rng, dust, dust_ctx);
        },
        drops,
        sloped,
    );
}

/// `SpreadTile`'s place-success dust block (`DelegateMethods.cs:520-530`): the
/// caller has just placed the tile at `(x, y)`. Two `NewDustDirect` calls per
/// iteration (scales 2.2 then 1.3), each post-written exactly as the C#
/// (`dust.noGravity = true` on the first only, the `-1.2` Y kick, the
/// `*4` / `*2` compound). The colour is `Color.Transparent` — all-zero in the
/// port (the `particles` convention, `Dust.cs:79`).
#[allow(dead_code)] // reached only through [`poulder_death_spread`]'s seam
fn spread_tile_dust(
    world: &World,
    x: i32,
    y: i32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    let position = Vec2::new((x * 16) as f32, (y * 16) as f32);
    for _ in 0..3 {
        let idx = dust.new_dust_direct(
            &mut DustDraw(rng), dust_ctx, world,
            position, 16, 16, 322,
            0.0, 0.0, 100, Color::default(), 2.2,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity.y -= 1.2;
        d.velocity *= 4.0;
        let idx = dust.new_dust_direct(
            &mut DustDraw(rng), dust_ctx, world,
            position, 16, 16, 322,
            0.0, 0.0, 100, Color::default(), 1.3,
        );
        let d = dust.slot_mut(idx);
        d.velocity.y -= 1.2;
        d.velocity *= 2.0;
    }
}

/// `WorldGen.SlopeTile(i, j, slope: 0)` (`WorldGen.cs:82277-82312`) at the
/// `SpreadTile` tail (`DelegateMethods.cs:531-544`): the `CanPoundTile` gate,
/// the `KillTile(fail: true, effectOnly: true)` fail-dust loop
/// (`WorldGen.cs:82286-82289` → `:64328-64336`) behind `KillTile`'s
/// `CheckTileBreakability == 2` head gate (`:64165-64173`), then the flatten
/// (`halfBrick(false); slope(0)`) + `SquareTileFrame(i, j)`. The Dig 0 sound
/// (`:82291`) and the `slope == 0` player push (`:82294-82305`) stay app-side:
/// each successful `slope_tile` call is reported in `sloped` as
/// `(x, y, final_slope == 0)` so the caller can play the cue and lift the
/// player. The reframe's object drops are discarded (the port's
/// `hammer::slope_tile` convention).
#[allow(clippy::too_many_arguments)]
fn spread_slope_flatten(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut dyn DropRng,
    gen_rng: &mut tr_core::UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    sloped: &mut Vec<(i32, i32, bool)>,
) {
    if !tr_core::edit::can_pound_tile(world, x, y, false, |_, _| false) {
        return;
    }
    // c17953 — `KillTile`'s `CheckTileBreakability(i, j) == 2` head
    // (`WorldGen.cs:64165-64173`) returns before the dust loop (locked door
    // below / refusing object above); the flatten + reframe still run.
    if tr_core::edit::check_tile_breakability(world, x, y) != 2 {
        let tile = world.tile(x, y).copied();
        if let Some(tile) = tile {
            kill_tile_dust(x, y, &tile, true, rng, gen_rng, dust, dust_ctx, &*world);
        }
    }
    if tr_core::edit::slope_tile(world, x, y, 0, false, |_, _| false, gen_rng) {
        // `:82293-82305` — the slope re-read after the reframe; a 0 is the
        // flatten push cell (`SoundEngine.PlaySound(0, i*16, j*16)` runs for
        // every successful call).
        let flat = world.tile(x, y).map_or(true, |t| t.slope() == 0);
        sloped.push((x, y, flat));
    }
}

/// The shared `FloodFillTile` BFS behind [`poulder_spread`] /
/// [`poulder_death_spread`]: `on_placed` fires per cell whose `PlaceTile(666)`
/// succeeded (the C# dust block's own gate, `DelegateMethods.cs:501`), then
/// the `SpreadTile` post-PlaceTile tail (`DelegateMethods.cs:531-578`) runs:
/// the y+1 / y-1 `SlopeTile` flattens for non-platform slopes, then the 3x3
/// embedded-plant `KillTile(fail: true)` loop (kinds 2/23/60/70/109/199/477/
/// 492 ringed by nine `WorldGen.SolidTile`s). `rng` / `dust` / `dust_ctx`
/// are the live `UpdateProjectiles` stream + dust pool; the `WorldGen.genRand`
/// type-pick draws ride the `frame_rng` mirror (`gen_rng` snapshot, written
/// back at the end — the `editing::break_tile` convention).
#[allow(clippy::too_many_arguments)]
fn poulder_spread_cells<F>(
    p: &Projectile,
    world: &mut World,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    entity_free: &dyn Fn(i32, i32) -> bool,
    mut on_placed: F,
    drops: &mut Vec<tr_core::edit::TileKill>,
    sloped: &mut Vec<(i32, i32, bool)>,
) where
    F: FnMut(&World, i32, i32, &mut dyn DropRng, &mut DustPool, &SpawnCtx),
{
    let c = center(p);
    // c17955 — `Center.ToTileCoordinates()` (`Utils.cs:1891-1893`) is
    // `((int)X >> 4, (int)Y >> 4)` (int truncation then floor) and
    // `Utils.FloodFillTile` (`Utils.cs:2542-2545`) returns immediately when
    // the start point is not `WorldGen.InWorld(point)`.
    let (px0, py0) = ((c.x as i32) >> 4, (c.y as i32) >> 4);
    if !world.in_bounds(px0, py0) {
        return;
    }
    let (mut px, mut py) = (px0, py0);
    // `:70524-70531` — the half-brick push-up.
    let half = world
        .tile(px, py)
        .is_some_and(|t| t.active() && t.half_brick());
    let above_solid = {
        let w: &World = world;
        w.tile(px, py - 1)
            .is_some_and(|t| crate::collision::solid_or_sloped_tile(w, t, false))
    };
    if half && py - 1 >= 0 && !above_solid {
        py -= 1;
    }
    let size = 2.0f32.max(0.1);
    let origin = Vec2::new(px as f32, py as f32);
    let plot = |world: &World, x: i32, y: i32| -> bool {
        // `SpreadTile`'s pyramid gate (`DelegateMethods.cs:476-484`).
        let dy = (y as f32 - (origin.y + size / 2.0)).abs() / size;
        if (x as f32 - origin.x).abs() > size * (1.0 - dy)
            || (y as f32 - origin.y).abs() > size
        {
            return false;
        }
        true
    };
    // The BFS (`Utils.FloodFillTile`): the visited set bounds to the
    // ceil(size)+1 box (`BitSet2D.Reset`), the four-neighbour expansion in
    // the C#'s left/right/up/down order.
    let radius = size.ceil() as i32 + 1;
    let mut visited = std::collections::HashSet::new();
    let mut queue = std::collections::VecDeque::new();
    let mut gen_rng = world.frame_rng.clone();
    visited.insert((px, py));
    queue.push_back((px, py));
    while let Some((x, y)) = queue.pop_front() {
        if !plot(world, x, y) {
            continue;
        }
        // `TryKillingReplaceableTile` + `PlaceTile(666)`.
        // c17956/c17957/c17959 — `WorldGen.TryKillingReplaceableTile`'s
        // `InWorld(x, y, 2)` head (`WorldGen.cs:59911-59914`): the 2-tile
        // world border is never cut.
        let in_world_2 = x >= 2 && y >= 2 && x < world.width - 2 && y < world.height - 2;
        let replaceable = in_world_2
            && world.tile(x, y).is_some_and(|t| {
                t.active()
                    && (tr_core::tileobject::tile_cut(t.kind)
                        || td::SET_BREAKABLE_WHEN_PLACING.has(t.kind)
                        || td::SET_IS_A_DRIP_TILE.has(t.kind))
                    && t.kind != 666
            });
        if replaceable {
            let below_ok = world
                .tile(x, y + 1)
                .is_some_and(|t| !matches!(t.kind, 78 | 380 | 579));
            if below_ok {
                // `WorldGen.TryKillingReplaceableTile` → `KillTile(x, y)`
                // (`WorldGen.cs:59925`): the fail: false dust loop then the
                // full kill on the active stream.
                let tile = world.tile(x, y).copied();
                if let Some(tile) = tile {
                    kill_tile_dust(
                        x, y, &tile, false, &mut *rng, &mut gen_rng, &mut *dust, &*dust_ctx,
                        &*world,
                    );
                }
                // c17958 — the replaceable cell's item drop
                // (`KillTile_DropItems`, `WorldGen.cs:64489-64493`) rides the
                // pool's `pending_cut_kills` -> `resolve_projectile_cut_kills`
                // (`break_drop_events`): park the kill record with the hit cell
                // as a `CellKillEvent` ahead of the cascade's nested cells (the
                // `KillTile_DropItems`-before-`SquareTileFrame` order; the
                // `hit_cells` vector stays empty so the already-run dust/sounds
                // are not replayed by the resolver).
                let kill = if let Some(ur) = rng.as_unified_random() {
                    tr_core::edit::kill_tile(world, x, y, false, ur)
                } else {
                    tr_core::edit::kill_tile_legacy(world, x, y, false)
                };
                if let Some(kill) = kill {
                    let mut cell_kills = Vec::with_capacity(kill.cell_kills.len() + 1);
                    if !kill.survived {
                        if let Some(t) = tile {
                            cell_kills.push(tr_core::edit::CellKillEvent {
                                x,
                                y,
                                kind: t.kind,
                                frame_x: t.frame_x,
                                frame_y: t.frame_y,
                            });
                        }
                    }
                    cell_kills.extend(kill.cell_kills);
                    drops.push(tr_core::edit::TileKill {
                        object_drops: kill.object_drops,
                        cell_kills,
                        ..Default::default()
                    });
                }
            }
        }
        // `DelegateMethods.cs:501-530` — the dust body sits inside the
        // `if (PlaceTile(...))` success arm. `PlaceTile` runs with
        // `forced = false`, so the `Collision.EmptyTile` entity veto applies.
        let mut place_rng = tr_core::UnifiedRandom::new(world.seed as i32);
        let placed = tr_core::edit::place_tile_with_entities(
            world,
            x,
            y,
            666,
            entity_free(x, y),
            &mut place_rng,
            false,
        );
        if placed {
            on_placed(&*world, x, y, &mut *rng, &mut *dust, &*dust_ctx);
            // `DelegateMethods.cs:531-578` — the SpreadTile tail.
            let below_slope = world.tile(x, y + 1).is_some_and(|t| {
                !td::SET_PLATFORMS.has(t.kind) && (t.top_slope() || t.half_brick())
            });
            if below_slope {
                spread_slope_flatten(
                    world, x, y + 1, &mut *rng, &mut gen_rng, &mut *dust, &*dust_ctx, sloped,
                );
            }
            let above_slope = world.tile(x, y - 1).is_some_and(|t| {
                !td::SET_PLATFORMS.has(t.kind) && t.bottom_slope()
            });
            if above_slope {
                spread_slope_flatten(
                    world, x, y - 1, &mut *rng, &mut gen_rng, &mut *dust, &*dust_ctx, sloped,
                );
            }
            for j in (x - 1)..=(x + 1) {
                for k in (y - 1)..=(y + 1) {
                    let Some(tile) = world.tile(j, k).copied() else {
                        continue;
                    };
                    if !tile.active()
                        || tile.kind == 666
                        || !matches!(tile.kind, 2 | 23 | 60 | 70 | 109 | 199 | 477 | 492)
                    {
                        continue;
                    }
                    let mut solid_ring = true;
                    for l in (j - 1)..=(j + 1) {
                        for m in (k - 1)..=(k + 1) {
                            if !tr_core::edit::solid_tile(world, l, m) {
                                solid_ring = false;
                            }
                        }
                    }
                    if !solid_ring {
                        continue;
                    }
                    // `WorldGen.KillTile(j, k, fail: true)` (`WorldGen.cs:64328-
                    // 64343`): the fail-dust loop (amount 3) BEFORE the fail
                    // branch's kind rewrite and `SquareTileFrame(j, k)`.
                    kill_tile_dust(
                        j, k, &tile, true, &mut *rng, &mut gen_rng, &mut *dust, &*dust_ctx,
                        &*world,
                    );
                    let fail_kind = match tile.kind {
                        60 | 70 => 59,
                        _ => 0,
                    };
                    if let Some(t) = world.tile_mut(j, k) {
                        t.kind = fail_kind;
                    }
                    let _ = tr_core::edit::square_tile_frame_default(world, j, k, &mut gen_rng);
                }
            }
        }
        // `DelegateMethods.cs:586-600` — SpreadTile's tail return value:
        // a failed placement on a solid non-platform tile refuses (380
        // expands); an empty / non-solid cell expands. `Utils.FloodFillTile`
        // (`Utils.cs:2559-2580`) only enqueues a cell's four neighbours when
        // `plot(...)` returned true, so this gates the BFS.
        let spread = if placed {
            true
        } else {
            // c17960 — `DelegateMethods.cs:594-598` tests
            // `Main.tileSolid[tile2.type] && !Platforms[tile2.type]` with no
            // `active()` gate.
            world.tile(x, y).is_some_and(|t| {
                if td::TILE_SOLID.has(t.kind) && !td::SET_PLATFORMS.has(t.kind) {
                    t.kind == 380
                } else {
                    true
                }
            })
        };
        if !spread {
            continue;
        }
        for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if (nx - px).abs() > radius || (ny - py).abs() > radius {
                continue;
            }
            if nx < 0 || ny < 0 || nx >= world.width || ny >= world.height {
                continue;
            }
            if visited.insert((nx, ny)) {
                queue.push_back((nx, ny));
            }
        }
    }
    world.frame_rng = gen_rng;
}

/// The 655 bee-hive death's bee payload (`Projectile.cs:76646-76668`): the
/// base-2 count + three `Next(3)` bump gates, the slot-cap fold
/// (`100 - npc_count`, the module-doc deviation), then per bee the
/// `Next(210, 212)` kind, `NPC.NewNPC`'s For-the-Worthy `Next(3)` gate
/// (`NPC.cs:81731`, between the kind and the velocity pair — c26840) and the
/// two `Next(-200, 201) * 0.002` velocity kicks. The wet arm's honey drop
/// (`:76642`, `Next(2, 6)` stack) is the caller's. Returns the bee spawns at
/// the truncated centre.
pub(crate) fn bee_hive_bees(
    p: &Projectile,
    npc_count: usize,
    ftw: bool,
    rng: &mut dyn DropRng,
) -> Vec<BoulderBee> {
    let mut want = 2;
    if rng.next_range(0, 3) == 0 {
        want += 1;
    }
    if rng.next_range(0, 3) == 0 {
        want += 1;
    }
    if rng.next_range(0, 3) == 0 {
        want += 1;
    }
    let available = (100usize.saturating_sub(npc_count)).min(want as usize);
    let c = center(p);
    let mut out = Vec::new();
    for _ in 0..available {
        let kind = rng.next_range(210, 212) as u16;
        // `NPC.NewNPC`'s FTW gate runs per bee between the kind roll and the
        // velocity pair (`Projectile.cs:76662-76665`, `NPC.cs:81731`).
        let kind = crate::world_sim::projectiles::new_npc_ftw_type(ftw, rng, kind);
        let vx = rng.next_range(-200, 201) as f32 * 0.002;
        let vy = rng.next_range(-200, 201) as f32 * 0.002;
        out.push((kind, c.x as i32 as f32, c.y as i32 as f32, vx, vy));
    }
    out
}

/// The family Kill arm's dust loop (`Projectile.cs:76473-76482` /
/// `:76508-76517` / `:76613-76623` / `:76628-76637`): `count` dust of `dust_type`, each a
/// `NewDust(pos, w, h, type)` (the default alpha 0 / scale 1) THEN the
/// explicit `Next(2)` scale gate (×`scale_bump` on a 0) and the ×`factor`
/// corpse-velocity compound (a verbatim C# quirk — the velocity compounds
/// per dust, but the dust's speed argument is the stock 0, so the compound
/// never reaches the dust). The g64 seam: the internals roll the caller's
/// stream inside `new_dust`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn family_dust_loop(
    p: &mut Projectile,
    count: i32,
    factor: f32,
    dust_type: i32,
    scale_bump: f32,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..count {
        let idx = dust.new_dust(
            &mut DustDraw(rng), dust_ctx, world,
            p.pos, p.w as i32, p.h as i32, dust_type,
            0.0, 0.0, 0, Color::default(), 1.0,
        );
        if rng.next_range(0, 2) == 0 {
            dust.slot_mut(idx).scale *= scale_bump;
        }
        p.vel *= factor;
    }
}

/// The 1053 lava death's gore body (`Projectile.cs:76429-76444`): four gores
/// at `pos + (w/2 − 24, h/2 − 24)` (INTEGER division — the caller resized to
/// 64×64 first), each the `Next(61, 64)` type pick THEN the `NewGore` kicks
/// (`Next(10, 31)` Y then `Next(-20, 21)` X, `Gore.cs:1401-1402` — the G3
/// order, inside `new_gore`), post `scale = 1.5` + the sign pairs ±1.5 in
/// order (+,+ / −,+ / +,− / −,−). The g16 `lava_boulder_gores` body.
pub(crate) fn lava_death_gore<R: tr_core::gore::GoreRng + ?Sized>(
    p: &Projectile,
    rng: &mut R,
    gore: &mut GorePool,
    world: &World,
) {
    let pos = Vec2::new(
        p.pos.x + (p.w as i32 / 2) as f32 - 24.0,
        p.pos.y + (p.h as i32 / 2) as f32 - 24.0,
    );
    let signs = [(1.5, 1.5), (-1.5, 1.5), (1.5, -1.5), (-1.5, -1.5)];
    for (sx, sy) in signs {
        let ty = rng.next_range(61, 64);
        let idx = gore.new_gore(rng, world, pos, Vec2::ZERO, ty, 1.0);
        let g = gore.slot_mut(idx);
        g.scale = 1.5;
        g.velocity.x += sx;
        g.velocity.y += sy;
    }
}

/// The 1053 lava death's dust body (`Projectile.cs:76407-76428`): the caller
/// recentred + resized to 64×64 first. 25× type-31 scale-2 dust (vel ×1.4),
/// then 40 iterations of a type-6 scale-3 dust (noGravity, vel ×5) + a type-6
/// scale-2 dust (vel ×3). No explicit argument draws — only the internals.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lava_death_dust(
    p: &Projectile,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
) {
    let (w, h) = (p.w as i32, p.h as i32);
    for _ in 0..25 {
        // `:76413-76418`
        let idx = dust.new_dust(
            &mut DustDraw(rng), dust_ctx, world, p.pos, w, h,
            31, 0.0, 0.0, 100, Color::default(), 2.0,
        );
        dust.slot_mut(idx).velocity *= 1.4;
    }
    for _ in 0..40 {
        // `:76419-76428`
        let idx = dust.new_dust(
            &mut DustDraw(rng), dust_ctx, world, p.pos, w, h,
            6, 0.0, 0.0, 100, Color::default(), 3.0,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 5.0;
        let idx = dust.new_dust(
            &mut DustDraw(rng), dust_ctx, world, p.pos, w, h,
            6, 0.0, 0.0, 100, Color::default(), 2.0,
        );
        dust.slot_mut(idx).velocity *= 3.0;
    }
}

/// `Projectile.Kill_SpiderBoulder_SpawnSpider` (`Projectile.cs:71718-71740`):
/// the 1054's death parks one WallCreeper (164 — no wall under the centre) or
/// WallCreeperWall (165 — a wall at `Center.X/Bottom.Y`), at the
/// bottom-centre shifted by `velocity * 2`, with the
/// `Collision.TryChangingSizeFromBottomCenter` geometry override
/// (`(50,20)` on open ground, `(36,36)` against a wall). Consumes no
/// `Main.rand`; the world sim drains the payload (the bee channel).
pub(crate) fn spider_boulder_spawn(p: &Projectile, world: &World) -> (u16, f32, f32) {
    let c = center(p);
    let bottom_y = p.pos.y + p.h;
    let mut x = (c.x - p.vel.x * 2.0) as i32;
    let mut y = (bottom_y - p.vel.y * 2.0) as i32;
    let wall = world
        .tile((c.x / 16.0) as i32, (bottom_y / 16.0) as i32)
        .is_some_and(|t| t.wall > 0);
    let (num, num2) = if wall { (36, 36) } else { (50, 20) };
    // `Entity.Hitbox` (`Entity.cs:171-176`) is `new Rectangle((int)position.X,
    // (int)position.Y, width, height)`; `Collision.TryChangingSizeFromBottomCenter`
    // (`Collision.cs:2486`) probes that integer box (`Projectile.cs:71727`).
    let hitbox_pos = [(p.pos.x as i32) as f32, (p.pos.y as i32) as f32];
    let hitbox_size = [p.w as i32 as f32, p.h as i32 as f32];
    if let Some(top_left) = crate::collision::try_changing_size_from_bottom_center(
        world,
        hitbox_pos,
        hitbox_size,
        [num as f32, num2 as f32],
    ) {
        x = top_left[0] as i32 + num / 2;
        y = top_left[1] as i32 + num2;
    }
    (if wall { 165 } else { 164 }, x as f32, y as f32)
}

/// The 1054 spider death's dust (`Projectile.cs:76454-76457`): 20× type-30
/// dust at the box, speed (0, −1). No explicit draws, no post-writes.
pub(crate) fn spider_death_dust(
    p: &Projectile,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..20 {
        dust.new_dust(
            &mut DustDraw(rng), dust_ctx, world, p.pos, p.w as i32, p.h as i32,
            30, 0.0, -1.0, 0, Color::default(), 1.0,
        );
    }
}

/// The 1055 Ghoulder death's dust (`Projectile.cs:76461-76468`): 50× type-192
/// dust at `pos + (4, 4)` box `(w − 8, h − 8)`, speed vel×0.5, alpha 100,
/// colour (100,100,100,100); post scale ×1.5, vel ×2, noGravity.
pub(crate) fn ghoulder_death_dust(
    p: &Projectile,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..50 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), dust_ctx, world,
            p.pos + Vec2::new(4.0, 4.0), p.w as i32 - 8, p.h as i32 - 8,
            192, p.vel.x * 0.5, p.vel.y * 0.5, 100, Color::new(100, 100, 100, 100), 1.0,
        );
        let d = dust.slot_mut(idx);
        d.scale *= 1.5;
        d.velocity *= 2.0;
        d.no_gravity = true;
    }
}

/// The 763 RollingCactusSpike's spawn-latch burst (`AI_001`
/// `Projectile.cs:56467-56479`): the `localAI[0] == 0` first-tick latch sets
/// 1, then 5× `NewDustDirect(pos − vel, w, h, 40, 0, 0, 0, default, 1.1)`,
/// noGravity + vel ×1.5. The latch write is the caller's (it gates the burst);
/// this fn runs only on the taken branch. No explicit argument draws.
pub(crate) fn spike_spawn_dust(
    p: &Projectile,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..5 {
        let idx = dust.new_dust_direct(
            &mut DustDraw(rng), dust_ctx, world,
            p.pos - p.vel, p.w as i32, p.h as i32,
            40, 0.0, 0.0, 0, Color::default(), 1.1,
        );
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 1.5;
    }
}

/// The 763 RollingCactusSpike's Kill dust (`Projectile.cs:76613-76623`): 4×
/// type-40 dust at the box, each the `Next(2)` scale gate (×0.8 on a 0),
/// noGravity, and the ×1.9 corpse-velocity compound (the family quirk — the
/// dust's speed argument is the stock 0, so the compound never reaches it).
pub(crate) fn spike_kill_dust(
    p: &mut Projectile,
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
) {
    for _ in 0..4 {
        let idx = dust.new_dust(
            &mut DustDraw(rng), dust_ctx, world,
            p.pos, p.w as i32, p.h as i32, 40,
            0.0, 0.0, 0, Color::default(), 1.0,
        );
        if rng.next_range(0, 2) == 0 {
            dust.slot_mut(idx).scale *= 0.8;
        }
        dust.slot_mut(idx).no_gravity = true;
        p.vel *= 1.9;
    }
}

// ---------------------------------------------------------------------------
// A04-0016 — `Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks`
// (`Projectile.cs:71617-71635`) for the liquid/dirt/frost bombs and rockets:
// `DelegateMethods.SpreadWater/Lava/Honey/Dry/Dirt/IceBlocksOverWater`
// (`DelegateMethods.cs:459-690`) over `Utils.FloodFillTile` (`Utils.cs:2540-2584`).
// ---------------------------------------------------------------------------

/// The spread delegate family (`DelegateMethods.cs:459-690`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FluidSpread {
    /// `SpreadWater` (`:601-624`) — `PlaceLiquid(0, 255)`, `dustWater()`.
    Water,
    /// `SpreadLava` (`:650-668`) — `PlaceLiquid(1, 255)`, dust 35.
    Lava,
    /// `SpreadHoney` (`:626-648`) — `PlaceLiquid(2, 255)`, dust 152.
    Honey,
    /// `SpreadDry` (`:670-690`) — `EmptyLiquid`, dust 31.
    Dry,
    /// `SpreadDirt` (`:464-467`) — `SpreadTile(0, 0)`.
    Dirt,
    /// `SpreadIceBlocksOverWater` (`:459-462`) — `SpreadTile(161, 80, overLiquid 0)`.
    Ice,
}

/// `Dust.dustWater()` (`Dust.cs:410-426`): the biome water-style dust id.
fn spread_dust_water(style: i32) -> i32 {
    tr_core::particles::dust_water(style)
}

fn spread_liquid_code(t: &tr_core::tile::Tile) -> u8 {
    if t.flags & tr_core::tile::FLAG_LIQUID_LAVA != 0 {
        1
    } else if t.flags & tr_core::tile::FLAG_LIQUID_HONEY != 0 {
        2
    } else if t.flags & tr_core::tile::FLAG_LIQUID_SHIMMER != 0 {
        3
    } else {
        0
    }
}

/// `WorldGen.PlaceLiquid(x, y, liquidType, 255)` (`WorldGen.cs:4482-4533`):
/// the empty/same-type fill (saturating at 255 + `SquareTileFrame`) and the
/// merge arm (`Liquid.GetLiquidMergeTypes`, `Liquid.cs:1386-1450`: obsidian
/// 56 / honey 229-230 / shimmer 659). Returns true when placed.
fn spread_place_liquid(
    world: &mut World,
    x: i32,
    y: i32,
    liquid_type: u8,
    entity_free: bool,
) -> bool {
    if !world.in_bounds(x, y) {
        return false;
    }
    let Some(t) = world.tile(x, y).copied() else {
        return false;
    };
    if t.active()
        && !t.inactive()
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
    {
        return false;
    }
    let existing = spread_liquid_code(&t);
    if t.liquid == 0 || existing == liquid_type {
        use tr_core::tile::LiquidKind;
        if let Some(tile) = world.tile_mut(x, y) {
            tile.set_liquid_kind(match liquid_type {
                0 => LiquidKind::Water,
                1 => LiquidKind::Lava,
                2 => LiquidKind::Honey,
                _ => LiquidKind::Shimmer,
            });
            tile.liquid = tile.liquid.saturating_add(255);
        }
        let _ = tr_core::framing::reframe_tiles_area(world, x, y, 1, true);
        return true;
    }
    let merge = match (liquid_type, existing) {
        (0, 1) | (1, 0) => 56,
        (0, 2) | (2, 0) => 229,
        (1, 2) | (2, 1) => 230,
        _ => 659,
    };
    if let Some(tile) = world.tile_mut(x, y) {
        tile.liquid = 0;
        tile.set_liquid_kind(tr_core::tile::LiquidKind::Water);
    }
    let mut place_rng = tr_core::UnifiedRandom::new(world.seed as i32);
    let _ = tr_core::edit::place_tile_with_entities(
        world, x, y, merge, entity_free, &mut place_rng, false,
    );
    let _ = tr_core::framing::reframe_tiles_area(world, x, y, 1, true);
    true
}

/// `WorldGen.EmptyLiquid(x, y)` (`WorldGen.cs:4453-4480`).
fn spread_empty_liquid(world: &mut World, x: i32, y: i32) -> bool {
    if !world.in_bounds(x, y) {
        return false;
    }
    let Some(t) = world.tile(x, y).copied() else {
        return false;
    };
    if t.active()
        && !t.inactive()
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
    {
        return false;
    }
    if let Some(tile) = world.tile_mut(x, y) {
        tile.liquid = 0;
        tile.clear_liquid_kind();
    }
    let _ = tr_core::framing::reframe_tiles_area(world, x, y, 1, false);
    true
}

/// One `Dust.NewDustDirect(position, 16, 16, type, 0, 0, 100, Transparent,
/// scale)` body (the type ids 0/31/33/35/80/152 carry no per-type tweak, so
/// the pool spends its six internals).
#[allow(clippy::too_many_arguments)]
fn spread_one_dust(
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
    pos: Vec2,
    dtype: i32,
    scale: f32,
) -> usize {
    dust.new_dust_direct(
        &mut DustDraw(rng),
        dust_ctx,
        world,
        pos,
        16,
        16,
        dtype,
        0.0,
        0.0,
        100,
        Color::default(),
        scale,
    )
}

/// The per-delegate 3-iteration dust pairs (`DelegateMethods.cs:520-530`,
/// `:609-620`, `:634-644`, `:657-664`, `:678-686`).
#[allow(clippy::too_many_arguments)]
fn spread_delegate_dust(
    rng: &mut dyn DropRng,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
    x: i32,
    y: i32,
    spread: FluidSpread,
    water_style: i32,
) {
    let pos = Vec2::new((x * 16) as f32, (y * 16) as f32);
    match spread {
        FluidSpread::Dirt | FluidSpread::Ice => {
            let dtype = if spread == FluidSpread::Ice { 80 } else { 0 };
            for _ in 0..3 {
                let i = spread_one_dust(rng, dust, dust_ctx, world, pos, dtype, 2.2);
                let d = dust.slot_mut(i);
                d.no_gravity = true;
                d.velocity.y -= 1.2;
                d.velocity *= 4.0;
                let i = spread_one_dust(rng, dust, dust_ctx, world, pos, dtype, 1.3);
                let d = dust.slot_mut(i);
                d.velocity.y -= 1.2;
                d.velocity *= 2.0;
            }
        }
        FluidSpread::Water => {
            let dtype = spread_dust_water(water_style);
            for _ in 0..3 {
                let i = spread_one_dust(rng, dust, dust_ctx, world, pos, dtype, 2.2);
                let d = dust.slot_mut(i);
                d.no_gravity = true;
                d.velocity.y -= 1.2;
                d.velocity *= 7.0;
                let i = spread_one_dust(rng, dust, dust_ctx, world, pos, dtype, 1.3);
                let d = dust.slot_mut(i);
                d.velocity.y -= 1.2;
                d.velocity *= 4.0;
            }
        }
        FluidSpread::Honey => {
            for _ in 0..3 {
                let i = spread_one_dust(rng, dust, dust_ctx, world, pos, 152, 2.2);
                let d = dust.slot_mut(i);
                d.velocity.y -= 1.2;
                d.velocity *= 7.0;
                let i = spread_one_dust(rng, dust, dust_ctx, world, pos, 152, 1.3);
                let d = dust.slot_mut(i);
                d.velocity.y -= 1.2;
                d.velocity *= 4.0;
            }
        }
        FluidSpread::Lava => {
            for _ in 0..3 {
                let i = spread_one_dust(rng, dust, dust_ctx, world, pos, 35, 1.2);
                dust.slot_mut(i).velocity *= 7.0;
                let i = spread_one_dust(rng, dust, dust_ctx, world, pos, 35, 0.8);
                dust.slot_mut(i).velocity *= 4.0;
            }
        }
        FluidSpread::Dry => {
            for _ in 0..3 {
                let i = spread_one_dust(rng, dust, dust_ctx, world, pos, 31, 1.2);
                let d = dust.slot_mut(i);
                d.no_gravity = true;
                d.velocity *= 7.0;
                let i = spread_one_dust(rng, dust, dust_ctx, world, pos, 31, 0.8);
                dust.slot_mut(i).velocity *= 4.0;
            }
        }
    }
}

/// One `DelegateMethods.SpreadTile(x, y, tileType, dustType, pyramidShape:
/// false, overLiquidType)` cell (`DelegateMethods.cs:474-599`): the
/// distance gate, the over-water no-place arm, `TryKillingReplaceableTile` +
/// `PlaceTile` (+ the dust pair, the y±1 slope flattens and the 3x3
/// embedded-plant kill), then the failed-place return value.
#[allow(clippy::too_many_arguments)]
fn spread_tile_cell(
    world: &mut World,
    x: i32,
    y: i32,
    tile_type: u16,
    over_liquid: Option<u8>,
    origin: Vec2,
    size: f32,
    rng: &mut dyn DropRng,
    gen_rng: &mut tr_core::UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    entity_free: bool,
    drops: &mut Vec<tr_core::edit::TileKill>,
    sloped: &mut Vec<(i32, i32, bool)>,
) -> bool {
    let num = size.max(0.1);
    if origin.distance(Vec2::new(x as f32, y as f32)) > num {
        return false;
    }
    let Some(tile) = world.tile(x, y).copied() else {
        return false;
    };
    if let Some(ov) = over_liquid {
        let lt = spread_liquid_code(&tile);
        if tile.liquid == 0 || lt != ov {
            if tr_core::edit::solid_tile(world, x, y) && tile.kind != tile_type {
                return false;
            }
            return true;
        }
    }
    // `WorldGen.TryKillingReplaceableTile(x, y, tileType)` (`WorldGen.cs:59909-59937`).
    let in_world_2 = x >= 2 && y >= 2 && x < world.width - 2 && y < world.height - 2;
    let replaceable = in_world_2
        && tile.active()
        && (tr_core::tileobject::tile_cut(tile.kind)
            || td::SET_BREAKABLE_WHEN_PLACING.has(tile.kind)
            || td::SET_IS_A_DRIP_TILE.has(tile.kind))
        && tile.kind != tile_type;
    if replaceable {
        let below_ok = world
            .tile(x, y + 1)
            .is_some_and(|t| !matches!(t.kind, 78 | 380 | 579));
        if below_ok {
            kill_tile_dust(
                x, y, &tile, false, &mut *rng, gen_rng, &mut *dust, &*dust_ctx, &*world,
            );
            let kill = if let Some(ur) = rng.as_unified_random() {
                tr_core::edit::kill_tile(world, x, y, false, ur)
            } else {
                tr_core::edit::kill_tile_legacy(world, x, y, false)
            };
            if let Some(kill) = kill {
                let mut cell_kills = Vec::with_capacity(kill.cell_kills.len() + 1);
                if !kill.survived {
                    cell_kills.push(tr_core::edit::CellKillEvent {
                        x,
                        y,
                        kind: tile.kind,
                        frame_x: tile.frame_x,
                        frame_y: tile.frame_y,
                    });
                }
                cell_kills.extend(kill.cell_kills);
                drops.push(tr_core::edit::TileKill {
                    object_drops: kill.object_drops,
                    cell_kills,
                    ..Default::default()
                });
            }
        }
    }
    let mut place_rng = tr_core::UnifiedRandom::new(world.seed as i32);
    let placed = tr_core::edit::place_tile_with_entities(
        world,
        x,
        y,
        tile_type,
        entity_free,
        &mut place_rng,
        false,
    );
    if placed {
        // `DelegateMethods.cs:503-513` — an over-liquid placement clears the
        // cell's liquid (`Tile.Clear(Liquid)`), re-frames the 3x3 with
        // `resetFrame: false` and then calls `Liquid.AddWater` (a no-op once
        // `tile.liquid == 0`, `Liquid.cs:1172`).
        if over_liquid.is_some() {
            if let Some(t) = world.tile_mut(x, y) {
                t.liquid = 0;
                t.clear_liquid_kind();
            }
            let _ = tr_core::framing::reframe_tiles_area(world, x, y, 1, false);
        }
        spread_delegate_dust(
            rng,
            dust,
            dust_ctx,
            world,
            x,
            y,
            if tile_type == 161 {
                FluidSpread::Ice
            } else {
                FluidSpread::Dirt
            },
            0,
        );
        // `DelegateMethods.cs:531-548` — the y+1 / y-1 slope flattens.
        let below_slope = world
            .tile(x, y + 1)
            .is_some_and(|t| !td::SET_PLATFORMS.has(t.kind) && (t.top_slope() || t.half_brick()));
        if below_slope {
            spread_slope_flatten(
                world,
                x,
                y + 1,
                &mut *rng,
                gen_rng,
                &mut *dust,
                &*dust_ctx,
                sloped,
            );
        }
        let above_slope = world
            .tile(x, y - 1)
            .is_some_and(|t| !td::SET_PLATFORMS.has(t.kind) && t.bottom_slope());
        if above_slope {
            spread_slope_flatten(
                world,
                x,
                y - 1,
                &mut *rng,
                gen_rng,
                &mut *dust,
                &*dust_ctx,
                sloped,
            );
        }
        // `DelegateMethods.cs:549-578` — the 3x3 embedded-plant kill loop.
        for j in (x - 1)..=(x + 1) {
            for k in (y - 1)..=(y + 1) {
                let Some(tile2) = world.tile(j, k).copied() else {
                    continue;
                };
                if !tile2.active()
                    || tile2.kind == tile_type
                    || !matches!(tile2.kind, 2 | 23 | 60 | 70 | 109 | 199 | 477 | 492)
                {
                    continue;
                }
                let mut solid_ring = true;
                for l in (j - 1)..=(j + 1) {
                    for m in (k - 1)..=(k + 1) {
                        if !tr_core::edit::solid_tile(world, l, m) {
                            solid_ring = false;
                        }
                    }
                }
                if !solid_ring {
                    continue;
                }
                kill_tile_dust(
                    j, k, &tile2, true, &mut *rng, gen_rng, &mut *dust, &*dust_ctx, &*world,
                );
                let fail_kind = match tile2.kind {
                    60 | 70 => 59,
                    _ => 0,
                };
                if let Some(t) = world.tile_mut(j, k) {
                    t.kind = fail_kind;
                }
                let _ = tr_core::edit::square_tile_frame_default(world, j, k, gen_rng);
            }
        }
        return true;
    }
    // `DelegateMethods.cs:581-598` — the failed-place tail.
    if over_liquid.is_some() && !entity_free {
        return true; // `!Collision.EmptyTile(x, y, ignoreTiles: true)`
    }
    let Some(tile2) = world.tile(x, y) else {
        return false;
    };
    if td::TILE_SOLID.has(tile2.kind) && !td::SET_PLATFORMS.has(tile2.kind) {
        return tile2.kind == 380;
    }
    true
}

/// A04-0016 — `Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks`
/// (`Projectile.cs:71617-71635`) + `Utils.FloodFillTile` (`Utils.cs:2540-2584`)
/// for the liquid/dirt/frost bomb families (784-792, 799-801, 805-807, 810,
/// 903-906, 910/911, 1077): the half-brick push-up then the BFS flood of
/// `spread` (radii 3 / 3.5 / 4.2 per `Projectile.cs:79432/79470/79515/79555/
/// 79595/79635`). `dust = None` runs the flood on a scratch pool so the
/// `Main.rand` draw ledger stays identical (the rocket census convention);
/// `entity_free` is the caller's `Collision.EmptyTile` entity half.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fluid_spread_death(
    p: &Projectile,
    world: &mut World,
    spread: FluidSpread,
    size: f32,
    rng: &mut dyn DropRng,
    mut dust: Option<(&mut DustPool, &SpawnCtx)>,
    water_style: i32,
    entity_free: &dyn Fn(i32, i32) -> bool,
    drops: &mut Vec<tr_core::edit::TileKill>,
    sloped: &mut Vec<(i32, i32, bool)>,
) {
    let c = center(p);
    // `Center.ToTileCoordinates()` (`Utils.cs:1891-1893`): `(int)X >> 4`.
    let (px0, py0) = ((c.x as i32) >> 4, (c.y as i32) >> 4);
    if !world.in_bounds(px0, py0) {
        return;
    }
    let (mut px, mut py) = (px0, py0);
    // `:71619-71631` — the half-brick push-up.
    let half = world.tile(px, py).is_some_and(|t| t.active() && t.half_brick());
    let above_solid = {
        let w: &World = world;
        w.tile(px, py - 1)
            .is_some_and(|t| crate::collision::solid_or_sloped_tile(w, t, false))
    };
    if half && py - 1 >= 0 && !above_solid {
        py -= 1;
    }
    let origin = Vec2::new(px as f32, py as f32);
    let radius = size.max(0.1).ceil() as i32 + 1;
    let mut scratch: Option<(DustPool, SpawnCtx)> = None;
    let (pool, ctx): (&mut DustPool, &SpawnCtx) = match dust.as_mut() {
        Some((d, c)) => (&mut **d, &**c),
        None => {
            let (sp, sc) = scratch.insert((
                DustPool::new(),
                SpawnCtx {
                    game_menu: false,
                    game_paused: false,
                    generating: false,
                    screen_position: Vec2::ZERO,
                    screen_size: Vec2::new(world.width as f32 * 16.0, world.height as f32 * 16.0),
                    max_dust_to_draw: 6000,
                },
            ));
            (&mut *sp, &*sc)
        }
    };
    let mut gen_rng = world.frame_rng.clone();
    let mut visited = std::collections::HashSet::new();
    let mut queue = std::collections::VecDeque::new();
    visited.insert((px, py));
    queue.push_back((px, py));
    while let Some((x, y)) = queue.pop_front() {
        let within = origin.distance(Vec2::new(x as f32, y as f32)) <= size.max(0.1);
        let ok = match spread {
            FluidSpread::Water | FluidSpread::Lava | FluidSpread::Honey => {
                if !within {
                    false
                } else {
                    let lt = match spread {
                        FluidSpread::Water => 0,
                        FluidSpread::Lava => 1,
                        _ => 2,
                    };
                    let placed = spread_place_liquid(world, x, y, lt, entity_free(x, y));
                    if placed {
                        spread_delegate_dust(
                            rng, pool, ctx, world, x, y, spread, water_style,
                        );
                    }
                    placed
                }
            }
            FluidSpread::Dry => {
                if !within {
                    false
                } else {
                    let emptied = spread_empty_liquid(world, x, y);
                    if emptied {
                        spread_delegate_dust(
                            rng, pool, ctx, world, x, y, spread, water_style,
                        );
                    }
                    emptied
                }
            }
            FluidSpread::Dirt | FluidSpread::Ice => {
                let (tile_type, over) = if spread == FluidSpread::Ice {
                    (161u16, Some(0u8))
                } else {
                    (0u16, None)
                };
                spread_tile_cell(
                    world,
                    x,
                    y,
                    tile_type,
                    over,
                    origin,
                    size,
                    rng,
                    &mut gen_rng,
                    pool,
                    ctx,
                    entity_free(x, y),
                    drops,
                    sloped,
                )
            }
        };
        if !ok {
            continue;
        }
        for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if (nx - px).abs() > radius || (ny - py).abs() > radius {
                continue;
            }
            if nx < 0 || ny < 0 || nx >= world.width || ny >= world.height {
                continue;
            }
            if visited.insert((nx, ny)) {
                queue.push_back((nx, ny));
            }
        }
    }
    world.frame_rng = gen_rng;
}

// =====================================================================
// Witnesses — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value is hand-derived from the cited C# lines.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;

    /// A scripted `DropRng` recording every draw (the `projectile_ai_thrown`
    /// ScriptRng pattern); floats come from a parallel script.
    struct ScriptRng {
        rolls: Vec<i32>,
        floats: Vec<f32>,
        draws: Vec<(i32, i32)>,
        float_draws: usize,
    }
    impl ScriptRng {
        fn new(rolls: &[i32], floats: &[f32]) -> Self {
            Self {
                rolls: rolls.to_vec(),
                floats: floats.to_vec(),
                draws: Vec::new(),
                float_draws: 0,
            }
        }
    }
    impl DropRng for ScriptRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            self.rolls.remove(0)
        }
        fn next_float(&mut self) -> f32 {
            self.float_draws += 1;
            if self.floats.is_empty() {
                0.0
            } else {
                self.floats.remove(0)
            }
        }
    }

    fn proj(kind: u16) -> Projectile {
        let mut p = Projectile { kind, active: true, owner: 0, ..Default::default() };
        if let Some(d) = proj_data(kind) {
            p.w = d.w;
            p.h = d.h;
            p.time_left = d.time_left;
            p.penetrate = d.penetrate;
            p.max_penetrate = d.penetrate;
            p.extra_updates = d.extra_updates;
            p.tile_collide = d.tile_collide;
            p.trap = d.trap;
            p.ignore_water = d.ignore_water;
        }
        p
    }

    fn world() -> World {
        World::new("t".into(), 200, 200)
    }

    /// A permissive ctx: the whole world on-screen, the full budget — the
    /// pool never culls (the g64 `ctx()` convention).
    fn ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(3200.0, 3200.0),
            max_dust_to_draw: 6000,
        }
    }

    /// The 13 rows + the 763 spike match `SetDefaults`
    /// (`Projectile.cs:1864-1901`, `:7080-7089`, `:9971-9990`, `:7899-7909`).
    #[test]
    fn w4_d3_the_boulder_rows_match_set_defaults() {
        // (kind, w, h, penetrate, timeLeft, extraUpdates, trap)
        let cases: [(u16, f32, f32, i32, i32, u32, bool); 14] = [
            (BOULDER, 31.0, 31.0, -1, 3600, 0, true),
            (ROLLING_CACTUS, 31.0, 31.0, -1, 3600, 0, true),
            (BOUNCY_BOULDER, 31.0, 31.0, -1, 3600, 0, true),
            (LIFE_CRYSTAL_BOULDER, 31.0, 31.0, -1, 3600, 0, true),
            (LAVA_BOULDER, 31.0, 31.0, -1, 3600, 0, true),
            (SPIDER_BOULDER, 31.0, 31.0, -1, 300, 0, true),
            (GHOULDER, 31.0, 31.0, -1, 900, 0, true),
            (BOULDER_THAT_SPAWNS_PET, 31.0, 31.0, -1, 3600, 0, true),
            (MINI_BOULDER, 15.0, 15.0, -1, 3600, 0, true),
            (MOON_BOULDER, 31.0, 31.0, -1, 10800, 1, false),
            (BEE_HIVE, 31.0, 31.0, -1, 3600, 0, true),
            (RAINBOW_BOULDER, 31.0, 31.0, -1, 3600, 0, false),
            (POULDER, 31.0, 31.0, -1, 3600, 0, true),
            (ROLLING_CACTUS_SPIKE, 10.0, 10.0, -1, 3600, 1, false),
        ];
        for (kind, w, h, pen, life, extra, trap) in cases {
            let d = proj_data(kind).unwrap_or_else(|| panic!("the {kind} row"));
            assert_eq!((d.w, d.h), (w, h), "kind {kind} box");
            assert_eq!(d.penetrate, pen, "kind {kind} penetrate");
            assert_eq!(d.time_left, life, "kind {kind} timeLeft");
            assert_eq!(d.extra_updates, extra, "kind {kind} extraUpdates");
            assert_eq!(d.trap, trap, "kind {kind} trap");
            assert!(d.tile_collide, "kind {kind} tileCollide");
            let style = if kind == ROLLING_CACTUS_SPIKE { 1 } else { 25 };
            assert_eq!(d.ai_style, style, "kind {kind} aiStyle");
        }
        // The 1047 alone ignores water (`:9979`).
        assert!(proj_data(RAINBOW_BOULDER).unwrap().ignore_water);
        assert!(!proj_data(BOULDER).unwrap().ignore_water);
        // The frame sheets (`Main.cs:8999-9000`).
        assert_eq!(crate::projectile::proj_frames(LIFE_CRYSTAL_BOULDER), 11);
        assert_eq!(crate::projectile::proj_frames(GHOULDER), 10);
        // The trailing modes (`ProjectileID.cs:387`: 1047 → 0, 1055 → 0).
        assert_eq!(crate::projectile::trailing_mode(RAINBOW_BOULDER), 0);
        assert_eq!(crate::projectile::trailing_mode(GHOULDER), 0);
    }

    /// The shared gravity/accel tail (`:26620-26680`): a resting 99 gains
    /// +0.3 Y per tick, the roll follows velocity.X ×0.06, ai[0] latches 1.
    #[test]
    fn w4_d3_the_boulder_gravity_and_roll() {
        let mut w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        let mut p = proj(BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::new(2.0, 0.0);
        p.ai[0] = 1.0; // vel.X != 0 skips the ladder (Projectile.cs:26534)
        let mut rng = ScriptRng::new(&[], &[]);
        ai_boulder(&mut p, &mut w, &[], None, &mut rng, 0, 0, true, &mut dust, &c);
        assert_eq!(p.ai[0], 1.0, ":26622");
        assert!((p.vel.y - 0.3).abs() < 1e-6, ":26679");
        assert!((p.vel.x - 2.05).abs() < 1e-6, ":26655-26664 the +0.05 accel");
        assert!((p.rot - 2.0 * 0.06).abs() < 1e-6, ":26620");
        assert_eq!(p.local_ai[2], 1.0, ":26299");
        // The 16 px/tick cap (`:26623-26626`).
        p.vel.y = 20.0;
        ai_boulder(&mut p, &mut w, &[], None, &mut rng, 0, 0, true, &mut dust, &c);
        assert!((p.vel.y - 16.3).abs() < 1e-6, "cap 16 then +0.3");
    }

    /// The wall-nudge ladder (`:26534-26617`): a left wall at the ±8 probe
    /// rolls the boulder right at 0.5; with no wall the parity fallback
    /// picks by `(int)(Center.X / 16) % 2`.
    #[test]
    fn w4_d3_the_wall_nudge_ladder() {
        let mut w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        // A solid column at tile x=99 (px 1584..1600), rows 100/101.
        for ty in [100, 101] {
            let idx = w.index(99, ty);
            w.tiles[idx].kind = 1;
            w.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = proj(BOULDER);
        // pos.x - 8 = 1592 → tile 99 (the left probe hits).
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::ZERO;
        p.ai[0] = 1.0;
        let mut rng = ScriptRng::new(&[], &[]);
        ai_boulder(&mut p, &mut w, &[], None, &mut rng, 0, 0, true, &mut dust, &c);
        // The nudge sets 0.5, then the shared +0.05 accel (`:26659`).
        assert!((p.vel.x - 0.55).abs() < 1e-6, "the left wall rolls right");
        // No walls: centre 1615.5 / 16 = 100 (even) → +0.5, then +0.05.
        let mut q = proj(BOULDER);
        q.pos = Vec2::new(1600.0, 1600.0);
        q.vel = Vec2::ZERO;
        q.ai[0] = 1.0;
        let empty = world();
        let mut w2 = empty;
        ai_boulder(&mut q, &mut w2, &[], None, &mut rng, 0, 0, true, &mut dust, &c);
        assert!((q.vel.x - 0.55).abs() < 1e-6, "the even-parity fallback");
    }

    /// The 1013 bounce factors (`:19034-19095`): a fast hit reverses ×0.95
    /// and bumps localAI[1]; a slow hit reverses ×0.1; >20 hard hits kill.
    #[test]
    fn w4_d3_the_bouncy_boulder_bounce() {
        let w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        let mut p = proj(BOUNCY_BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::new(0.0, 0.0); // the collision zeroed both axes
        let last = Vec2::new(6.0, 6.0);
        let mut rng = ScriptRng::new(&[], &[]);
        let mut gen_rng = tr_core::UnifiedRandom::new(0);
        let spikes = bounce_ladder(&mut p, last, &w, &[], None, &mut rng, &mut gen_rng, 0, true, &mut dust, &c);
        assert!(spikes.is_empty());
        assert!((p.vel.x + 5.7).abs() < 1e-6, "-6 × 0.95");
        assert!((p.vel.y + 5.7).abs() < 1e-6);
        assert_eq!(p.local_ai[1], 1.0, "the hard-hit counter");
        assert_eq!(p.wants_sound, Some((0, 0, 1600.0, 1600.0, 0.0, 1.0)));
        // The slow band: |0.4| < 0.5 → ×0.1, no hard hit.
        let mut q = proj(BOUNCY_BOULDER);
        q.vel = Vec2::ZERO;
        let mut rng2 = ScriptRng::new(&[], &[]);
        bounce_ladder(&mut q, Vec2::new(0.4, 0.4), &w, &[], None, &mut rng2, &mut gen_rng, 0, true, &mut dust, &c);
        assert!((q.vel.x + 0.04).abs() < 1e-6);
        assert_eq!(q.local_ai[1], 0.0);
        // The bounce budget (`:19092-19095`).
        let mut r = proj(BOUNCY_BOULDER);
        r.local_ai[1] = 21.0;
        r.vel = Vec2::ZERO;
        let mut rng3 = ScriptRng::new(&[], &[]);
        bounce_ladder(&mut r, Vec2::new(6.0, 0.0), &w, &[], None, &mut rng3, &mut gen_rng, 0, true, &mut dust, &c);
        assert!(!r.active, "localAI[1] > 20 kills");
    }

    /// The 1021 MoonBoulder ladder (`:19006-19033`): >4 falls bounce ×0.9,
    /// a soft landing pins localAI[1] = 999, the X bounce budget is 4.
    #[test]
    fn w4_d3_the_moon_boulder_ladder() {
        let w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        let mut p = proj(MOON_BOULDER);
        p.vel = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[], &[]);
        let mut gen_rng = tr_core::UnifiedRandom::new(0);
        bounce_ladder(&mut p, Vec2::new(0.0, 5.0), &w, &[], None, &mut rng, &mut gen_rng, 0, true, &mut dust, &c);
        assert!((p.vel.y + 4.5).abs() < 1e-6, "-5 × 0.9");
        let mut q = proj(MOON_BOULDER);
        q.vel = Vec2::new(0.0, 0.0);
        bounce_ladder(&mut q, Vec2::new(0.0, 2.0), &w, &[], None, &mut rng, &mut gen_rng, 0, true, &mut dust, &c);
        assert_eq!(q.local_ai[1], 999.0, "the soft-landing pin");
        // Four X bounces at ×−0.75, the fifth kills.
        let mut r = proj(MOON_BOULDER);
        r.vel = Vec2::new(0.0, 0.0);
        for i in 0..4 {
            r.vel.x = 0.0;
            bounce_ladder(&mut r, Vec2::new(4.0, 0.0), &w, &[], None, &mut rng, &mut gen_rng, 0, true, &mut dust, &c);
            assert!(r.active, "bounce {i}");
            assert_eq!(r.local_ai[1], (i + 1) as f32);
        }
        r.vel.x = 0.0;
        bounce_ladder(&mut r, Vec2::new(4.0, 0.0), &w, &[], None, &mut rng, &mut gen_rng, 0, true, &mut dust, &c);
        assert!(!r.active, "the fifth X hit kills");
    }

    /// `:20187` + `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`):
    /// `(int)Center >> 4` floors negative centres — Center = −5 → tile −1 →
    /// rect −3..=2; the old truncating `/16` gave tile 0 → rect −2..=3 and
    /// scanned the (3, 3) row/column the C# never sees.
    #[test]
    fn w4_d3_the_rainbow_highlight_negative_centre_tiles() {
        let mut w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        let mut p = proj(RAINBOW_BOULDER);
        p.pos = Vec2::new(-20.5, -20.5); // Centre = (−5, −5) (31×31 box)
        let kind = (0u16..=700)
            .find(|&k| td::SET_FRIENDLY_FAIRY_CAN_LURE_TO.has(k))
            .expect("a lure kind");
        // WorldGen.InWorld(i, j, 2) keeps only (2, 2) of the C# box (−3..=2).
        let idx = w.index(3, 3);
        w.tiles[idx].kind = kind;
        w.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut rng = ScriptRng::new(&[], &[]);
        rainbow_highlight_treasure(&p, &w, &mut rng, &mut dust, &c);
        assert_eq!(rng.float_draws, 0, "tile (3, 3) lies outside the C# box");
        let idx2 = w.index(2, 2);
        w.tiles[idx2].kind = kind;
        w.tiles[idx2].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut rng2 = ScriptRng::new(&[], &[]);
        rainbow_highlight_treasure(&p, &w, &mut rng2, &mut dust, &c);
        assert_eq!(rng2.float_draws, 2, "the (2, 2) lure tile's circular pair");
    }

    /// The 727 spike burst (`:19101-19125`): Next(3,6)=3 + NextFloat=0 →
    /// three spikes at t = 0, 1/3, 2/3; the downward halves flip ×−0.7.
    #[test]
    fn w4_d3_the_cactus_spike_burst_draw_order() {
        let mut p = proj(ROLLING_CACTUS);
        p.pos = Vec2::new(1600.0, 1600.0);
        let mut rng = ScriptRng::new(&[3], &[0.0]);
        let spikes = cactus_spike_burst(&p, &mut rng, 0);
        assert_eq!(rng.draws, vec![(3, 6)], "the count draw");
        assert_eq!(rng.float_draws, 1, "the seed draw");
        assert_eq!(spikes.len(), 3);
        // t=0: angle 0 → (2, 0); y == 0 is NOT > 0 — no flip.
        assert!((spikes[0].vx - 2.0).abs() < 1e-5);
        assert!(spikes[0].vy.abs() < 1e-5);
        // t=1/3: angle 2π/3 → (−1, √3); y > 0 → ×−0.7 = (0.7, −1.2124).
        assert!((spikes[1].vx - 0.7).abs() < 1e-4);
        assert!((spikes[1].vy + 3.0f32.sqrt() * 0.7).abs() < 1e-4);
        // t=2/3: angle 4π/3 → (−1, −√3); y < 0 keeps it.
        assert!((spikes[2].vx + 1.0).abs() < 1e-4);
        assert!((spikes[2].vy + 3.0f32.sqrt()).abs() < 1e-4);
        // The centre spawn point.
        assert_eq!((spikes[0].x, spikes[0].y), (1615.5, 1615.5));
        // The owner gate: a non-local owner draws NOTHING.
        p.owner = 1;
        let mut rng2 = ScriptRng::new(&[], &[]);
        assert!(cactus_spike_burst(&p, &mut rng2, 0).is_empty());
        assert!(rng2.draws.is_empty());
    }

    /// c17929 — the 727 X-bounce runs the inline `Kill_Inner` family arm
    /// (`Projectile.cs:19128` → `:76369-76482`: 30× type-40
    /// dust with the `Next(2)` ×1.4 gate and the ×1.9 corpse compound)
    /// BEFORE the spike burst's `Next(3, 6)`/`NextFloat` (`:19129-19141`),
    /// and latches `ai[2]` so the pool's later `boulder_kill` skips the
    /// duplicate dust body.
    #[test]
    fn c17929_the_rolling_cactus_x_bounce_kills_before_the_spike_burst() {
        let w = world();
        let c = ctx();
        let mut p = proj(ROLLING_CACTUS);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::new(1.0, 0.0);
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(29);
        let mut gen_rng = tr_core::UnifiedRandom::new(0);
        let spikes = bounce_ladder(
            &mut p, Vec2::new(6.0, 0.0), &w, &[], None, &mut rng, &mut gen_rng, 0, true,
            &mut dust, &c,
        );
        assert!(!p.active, "the X-block Kill closed the slot");
        assert_eq!(p.ai[2], ROLLING_DEATH_CONSUMED, "the boulder_kill duplicate latches");
        // Mirror: the 30× type-40 loop FIRST, then Next(3, 6) + NextFloat.
        let mut mp = proj(ROLLING_CACTUS);
        mp.pos = Vec2::new(1600.0, 1600.0);
        mp.vel = Vec2::new(1.0, 0.0);
        let mut mdust = DustPool::new();
        let mut mirror = tr_core::UnifiedRandom::new(29);
        family_dust_loop(&mut mp, 30, 1.9, 40, 1.4, &mut mirror, &mut mdust, &c, &w);
        let count = mirror.next_range(3, 6);
        let _seed = mirror.next_float();
        assert_eq!(spikes.len(), count.max(0) as usize, "the burst rolls after the death dust");
        assert_eq!(p.vel, mp.vel, "30 × the ×1.9 corpse compound");
        let active = (0..6000).filter(|&i| dust.slot(i).active).count();
        assert_eq!(active, 30, "the 30-dust 727 death body");
        for _ in 0..8 {
            assert_eq!(rng.next_range(0, 1000), mirror.next_max(1000));
        }
    }

    /// The 1055 ground bounce arms the chase (`:18962-18983`), and the
    /// chase blend (`:26478-26481`) steers (vel×35 + toward×6)/36.
    #[test]
    fn w4_d3_the_ghoulder_bounce_and_chase() {
        let w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        let mut p = proj(GHOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[], &[]);
        let mut gen_rng = tr_core::UnifiedRandom::new(0);
        bounce_ladder(&mut p, Vec2::new(0.0, 6.0), &w, &[], None, &mut rng, &mut gen_rng, 0, true, &mut dust, &c);
        assert_eq!(p.ai[1], 1.0, "the bounce arms the flight");
        assert!((p.vel.y + 1.2).abs() < 1e-6, "-6 × 0.2");
        // The chase: the player directly right, overlapping X → chase.
        let mut pl = Player::spawn(&w);
        pl.x = 1610.0;
        pl.y = 1600.0;
        pl.width = 20.0;
        pl.height = 42.0;
        pl.facing = 1;
        p.vel = Vec2::ZERO;
        p.tile_collide = true;
        let mut w2 = world();
        ai_boulder(&mut p, &mut w2, &[], Some(&pl), &mut rng, 0, 0, true, &mut dust, &c);
        assert!(!p.tile_collide, ":26466");
        assert_eq!(p.local_ai[0], 3.0, "the ramp");
        // toward = player.Center − boulder.Center, normalized ×6, /36.
        let pc = Vec2::new(pl.x + 10.0, pl.y + 21.0);
        let toward = (pc - Vec2::new(1615.5, 1615.5)).normalize() * 6.0;
        let expect = toward / 36.0;
        assert!((p.vel.x - expect.x).abs() < 1e-5);
        assert!((p.vel.y - expect.y).abs() < 1e-5, "the chase owns Y (no gravity)");
        // `:26405-26412` — the wrap compares in f64 (`Math.PI * 2.0`): the
        // exact f32 ±TAU (6.2831855f) exceeds it and wraps to 0.
        for start in [std::f32::consts::TAU, -std::f32::consts::TAU] {
            let mut r = proj(GHOULDER);
            r.pos = Vec2::new(1600.0, 1600.0);
            r.vel = Vec2::ZERO;
            r.rot = start;
            let mut rng_w = ScriptRng::new(&[], &[]);
            ai_boulder(&mut r, &mut w2, &[], None, &mut rng_w, 0, 0, true, &mut dust, &c);
            assert_eq!(r.rot, 0.0, "±f32 TAU wraps to 0 like the C# double compare");
        }
    }

    /// The Shimmer arm (`:22641-22652`): >10 decays ×0.97, −0.7 lift, −10
    /// floor.
    #[test]
    fn w4_d3_the_shimmer_float() {
        let mut p = proj(BOULDER);
        p.vel.y = 12.0;
        shimmer_step(&mut p);
        assert!((p.vel.y - (12.0 * 0.97 - 0.7)).abs() < 1e-6);
        p.vel.y = -9.8;
        shimmer_step(&mut p);
        assert_eq!(p.vel.y, -10.0, "the floor");
    }

    /// The RainbowBoulder jump (`:20243-20277`): a stationary target 100 px
    /// right solves at every speed 8..32; the LAST (32) wins —
    /// time = 100/32 = 3.125, ai[1] = (int)(3.125 − 2) = 1, and
    /// FactorAcceleration((32,0), 3.125, (0,0.6), 0) = (32, −0.9375).
    #[test]
    fn w4_d3_the_rainbow_boulder_jump_solve() {
        let w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        let mut p = proj(RAINBOW_BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        let target = Vec2::new(1715.5, 1615.5); // 100 px right of the centre
        let mut rng = ScriptRng::new(&[], &[]);
        rainbow_jump_to(&mut p, target, Vec2::ZERO, 0, &mut rng, &mut dust, &c, &w);
        assert!((p.vel.x - 32.0).abs() < 1e-4);
        assert!((p.vel.y + 0.9375).abs() < 1e-4, "0.6 × 3.125 / 2");
        assert_eq!(p.ai[1], 1.0);
        assert!(p.net_update);
    }

    /// A04-0029 — the synchronous `Spawn_RainbowBoulder4` body
    /// (`ParticleOrchestrator.cs:1435-1504`) drains on the jump stream at
    /// `Projectile.cs:20251-20258` (owner-gated) and its non-pet
    /// `SoundID.RainbowBoulder` cue parks on `wants_sound`; every lure tile
    /// in `HighlightNearbyTreasure` (`:20185-20212`) drains the
    /// `Spawn_RainbowBoulder1` body (`:1506-1560`) after the settings'
    /// `NextVector2Circular(16, 16)` pair.
    #[test]
    fn a04_0029_rainbow_boulder_particle_bodies_replay() {
        let w = world();
        let c = ctx();
        let mut dust = DustPool::new();

        // RB4 on a local-owner jump: 14×(hsl NextFloat + NewDust(0,0,66)
        // internals + circular(30,30) pair) then 20×(Next(20,40) + hsl 1 +
        // FromRectangle 2 + scale 2 + FromRectangle 2).
        let mut p = proj(RAINBOW_BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        let target = Vec2::new(1715.5, 1615.5);
        let mut rng = tr_core::UnifiedRandom::new(41);
        let mut probe = tr_core::UnifiedRandom::new(41);
        rainbow_jump_to(&mut p, target, Vec2::ZERO, 0, &mut rng, &mut dust, &c, &w);
        for _ in 0..14 {
            probe.next_float(); // hslToRgb hue argument
            probe.next_max(1); // NewDust width 0 → max(5) - 4
            probe.next_max(1); // NewDust height 0
            probe.next_range(-20, 21);
            probe.next_range(-20, 21);
            probe.next_max(3);
            probe.next_range(-20, 21);
            probe.next_float(); // NextVector2Circular(30, 30): angle + radius
            probe.next_float();
        }
        for _ in 0..20 {
            probe.next_range(20, 40); // num7
            for _ in 0..7 {
                // hsl hue (1) + from-rect (2) + scale (2) + from-rect (2).
                probe.next_float();
            }
        }
        assert_eq!(rng.peek(), probe.peek(), "the RB4 body drains on the jump stream");
        assert_eq!(
            p.wants_sound,
            Some((42, 274, 1615.5, 1615.5, 0.0, 1.0)),
            "the non-pet RB4 cue is queued at Center"
        );

        // Non-local owner: the particle gate skips the body AND the cue.
        let mut other = proj(RAINBOW_BOULDER);
        other.pos = Vec2::new(1600.0, 1600.0);
        other.owner = 1;
        let mut gated = tr_core::UnifiedRandom::new(41);
        let untouched = tr_core::UnifiedRandom::new(41);
        rainbow_jump_to(&mut other, target, Vec2::ZERO, 0, &mut gated, &mut dust, &c, &w);
        assert_eq!(gated.peek(), untouched.peek(), "owner != local_owner draws nothing");
        assert_eq!(other.wants_sound, None, "no RB4 cue for another owner");

        // RB1 on a lure tile inside the 5×5 box around tile (100, 100):
        // settings circular pair (2 floats), then the head 4 draws, the
        // dead-write sparkle loop and 21×(hsl + NewDustDirect 16×16 type-66
        // internals + circular-edge 1 + speed 1 + fadeIn 1).
        let mut w2 = world();
        let kind = (0u16..=700)
            .find(|&k| td::SET_FRIENDLY_FAIRY_CAN_LURE_TO.has(k))
            .expect("a lure kind");
        let idx = w2.index(100, 100);
        w2.tiles[idx].kind = kind;
        w2.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut hl = tr_core::UnifiedRandom::new(77);
        let mut hp = tr_core::UnifiedRandom::new(77);
        let mut hdust = DustPool::new();
        rainbow_highlight_treasure(&p, &w2, &mut hl, &mut hdust, &c);
        hp.next_float(); // NextVector2Circular(16, 16) angle
        hp.next_float(); // radius
        hp.next_float(); // Spawn_RainbowBoulder1 head: angle
        let num2 = 6 + hp.next_max(7); // count
        hp.next_float(); // num3 hue seed
        hp.next_max(2); // dead Next(2)
        let mut num4 = 0.0f32;
        while num4 < 1.0 {
            hp.next_float(); // vector
            hp.next_float(); // num5 (overwritten)
            hp.next_float(); // vector2
            hp.next_max(20); // num6
            hp.next_float(); // NextVector2Circular(16, 16) unit
            hp.next_float(); // radius
            hp.next_float(); // NextVector2CircularEdge(1.5, 1.5) unit
            hp.next_float(); // ColorTint hsl hue
            hp.next_float(); // ColorTint hsl lum
            num4 += 1.0 / num2 as f32;
        }
        for _ in 0..21 {
            hp.next_float(); // hslToRgb hue argument
            hp.next_max(16 - 4); // NewDustDirect width 16
            hp.next_max(16 - 4); // height 16
            hp.next_range(-20, 21);
            hp.next_range(-20, 21);
            hp.next_max(3);
            hp.next_range(-20, 21);
            hp.next_float(); // NextVector2CircularEdge(1, 1) unit
            hp.next_float(); // 8 + 2 × NextFloat
            hp.next_float(); // fadeIn = 1 + NextFloat
        }
        assert_eq!(hl.peek(), hp.peek(), "the RB1 body drains on the highlight stream");
        let spawned = (0..6000).filter(|&i| hdust.slot(i).active).count();
        assert_eq!(spawned, 21, "the 21 type-66 RB1 dust spawned");
    }

    /// PreventSpam (`:20044-20068`): seven same-owner same-kind siblings in
    /// the 6000-box kill; six survive; other owners/kinds do not count.
    #[test]
    fn w4_d3_the_rainbow_boulder_spam_cap() {
        let mut pool: Vec<Projectile> = (0..8)
            .map(|_| {
                let mut q = proj(RAINBOW_BOULDER);
                q.pos = Vec2::new(1600.0, 1600.0);
                q
            })
            .collect();
        // 7 siblings + me = 8 → the cap kills.
        assert!(!rainbow_spam_survives(&pool, 0));
        pool[7].active = false;
        assert!(rainbow_spam_survives(&pool, 0), "six siblings survive");
        pool[7].active = true;
        pool[7].owner = 1;
        assert!(rainbow_spam_survives(&pool, 0), "another owner's boulder");
    }

    /// `RainbowBoulder_PreventSpam` reads `Center` at CALL time
    /// (`Projectile.cs:20048`): the pool snapshots the siblings once and the
    /// live scan boxes them around the slot's CURRENT centre, so a 1047 that
    /// moved this tick (CheckBounce after HandleMovement) escapes a box it
    /// died in at the tick head.
    #[test]
    fn w4_d3_the_rainbow_prevent_spam_reads_center_at_call_time() {
        let mut pool: Vec<Projectile> = (0..8)
            .map(|_| {
                let mut q = proj(RAINBOW_BOULDER);
                q.pos = Vec2::new(1600.0, 1600.0);
                q
            })
            .collect();
        snapshot_spam_siblings(&pool, 0);
        assert!(!rainbow_spam_survives_live(&pool[0]), "tick-head centre: 7 siblings kill");
        pool[0].pos = Vec2::new(11600.0, 1600.0);
        assert!(rainbow_spam_survives_live(&pool[0]), "post-move centre: siblings out of the 6000-box");
    }

    /// `RainbowBoulder_PerformSmartBounce` / `RainbowBoulder_JumpToEnemy`
    /// (`:20132-20183`, `:20227-20230`): the chosen `NPC nPC` reference
    /// carries BOTH its `Center` and its `velocity` into `JumpToPosition`.
    /// An earlier same-centre NPC that fails `CanBeChasedBy` must not supply
    /// the intercept lead (the old centre-equality re-find returned its
    /// zero velocity instead of the chosen NPC's (8, 0)).
    #[test]
    fn w4_d3_the_rainbow_boulder_chosen_npc_identity() {
        let w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        let mut p = proj(RAINBOW_BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        let mut bad = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        bad.friendly = true; // `CanBeChasedBy` refuses (`NPC.cs:91294-91305`)
        let mut good = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        good.vx = 8.0;
        good.vy = 0.0;
        let npcs = [bad, good];
        // The oracle: the chosen (second) NPC's centre + velocity through
        // the same `rainbow_jump_to` solve.
        let nc = npc_center(&npcs[1]);
        let mut expected = proj(RAINBOW_BOULDER);
        expected.pos = p.pos;
        let mut rng = ScriptRng::new(&[], &[]);
        rainbow_jump_to(&mut expected, nc, Vec2::new(8.0, 0.0), 0, &mut rng, &mut dust, &c, &w);
        rainbow_smart_bounce(&mut p, &w, &npcs, None, &mut rng, 0, true, &mut dust, &c);
        assert_eq!(p.vel, expected.vel, "the chosen NPC's velocity is the lead");
        assert_eq!(p.ai[1], expected.ai[1]);
        assert!(p.net_update);
        // Sanity: the zero-velocity lead differs from the chosen one.
        let mut zero = proj(RAINBOW_BOULDER);
        zero.pos = p.pos;
        rainbow_jump_to(&mut zero, nc, Vec2::ZERO, 0, &mut rng, &mut dust, &c, &w);
        assert!(zero.ai[1] != expected.ai[1], "the lead actually changes the solve");
    }

    /// The 1047 AI gates (`:26373-26396`): ai[1] > 0 counts down and pins
    /// tileCollide false in solids; ai[1] == 0 draws Next(4) then the
    /// owner-gated Next(180).
    #[test]
    fn w4_d3_the_rainbow_boulder_ai_gates() {
        let mut w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        let mut p = proj(RAINBOW_BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.ai[1] = 5.0;
        let mut rng = ScriptRng::new(&[], &[]);
        ai_boulder(&mut p, &mut w, &[], None, &mut rng, 0, 0, true, &mut dust, &c);
        assert_eq!(p.ai[1], 4.0, "the countdown");
        assert!(rng.draws.is_empty(), "no gates during the flight");
        assert_eq!(
            rng.float_draws, 4,
            "the ShimmerBlock settings float + the 3 Spawn_ShimmerBlock NextFloat draws"
        );
        // ai[1] == 0: Next(4) = 1 (no bounce), Next(180) = 1 (no wander).
        p.ai[1] = 0.0;
        let mut rng2 = ScriptRng::new(&[1, 1], &[]);
        ai_boulder(&mut p, &mut w, &[], None, &mut rng2, 0, 0, true, &mut dust, &c);
        assert_eq!(rng2.draws, vec![(0, 4), (0, 180)]);
        // A non-local owner skips the Next(180) draw entirely.
        p.owner = 1;
        let mut rng3 = ScriptRng::new(&[1], &[]);
        ai_boulder(&mut p, &mut w, &[], None, &mut rng3, 0, 0, true, &mut dust, &c);
        assert_eq!(rng3.draws, vec![(0, 4)]);
    }

    /// The 1054 cobweb trail (`:26333-26349`): the Next(7) gate draws only
    /// for empty dry cells; a 0 places the cobweb (51).
    #[test]
    fn w4_d3_the_spider_boulder_cobweb_trail() {
        let mut w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        let mut p = proj(SPIDER_BOULDER);
        // A 31×31 box at (1600, 1600): tiles 100..101 both axes (4 cells).
        p.pos = Vec2::new(1600.0, 1600.0);
        p.ai[0] = 1.0;
        let mut rng = ScriptRng::new(&[0, 1, 1, 1], &[]);
        ai_boulder(&mut p, &mut w, &[], None, &mut rng, 0, 0, true, &mut dust, &c);
        assert_eq!(rng.draws, vec![(0, 7); 4], "one gate per empty cell");
        assert!(w.tile(100, 100).unwrap().active(), "the first cell webbed");
        assert_eq!(w.tile(100, 100).unwrap().kind, 51);
        assert!(!w.tile(101, 100).unwrap().active());
    }

    /// The family dust-loop body (`:76473-76482`): 30 type-1 dust, each the
    /// NewDust internals THEN the Next(2) ×1.4 scale gate, and the ×1.9
    /// corpse-velocity compound (the verbatim quirk). A mirrored stream
    /// through the same pool calls lands identical records + stream tail.
    #[test]
    fn w4_d3_the_family_dust_loop_body() {
        let w = world();
        let c = ctx();
        let mut p = proj(BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::new(1.0, 0.0);
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(11);
        let mut mpool = DustPool::new();
        let mut mirror = tr_core::UnifiedRandom::new(11);
        family_dust_loop(&mut p, 30, 1.9, 1, 1.4, &mut rng, &mut dust, &c, &w);
        // The mirror: the same pool calls in the same order.
        let mut mv = Vec2::new(1.0, 0.0);
        for _ in 0..30 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 31, 31, 1, 0.0, 0.0, 0, Color::default(), 1.0);
            if mirror.next_max(2) == 0 {
                mpool.slot_mut(idx).scale *= 1.4;
            }
            mv *= 1.9;
        }
        assert!((p.vel.x / 1.9f32.powi(30) - 1.0).abs() < 1e-3, "×1.9 per dust");
        let act: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        let mact: Vec<usize> = (0..6000).filter(|&i| mpool.slot(i).active).collect();
        assert_eq!(act, mact);
        for i in act {
            assert_eq!(dust.slot(i), mpool.slot(i), "slot {i}");
        }
        for _ in 0..8 {
            assert_eq!(rng.next_range(0, 1000), mirror.next_max(1000));
        }
    }

    /// The getGood BoulderExplosion (`:71662-71675`): Next(2,5) = 2 shards,
    /// each two floats; the damage is (int)(damage × 0.75).
    #[test]
    fn w4_d3_the_boulder_explosion_shards() {
        let mut p = proj(BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.damage = 70;
        let mut rng = ScriptRng::new(&[2], &[0.75, 0.5, 0.25, 0.25]);
        let shards = boulder_explosion(&p, &mut rng);
        assert_eq!(rng.draws, vec![(2, 5)]);
        assert_eq!(rng.float_draws, 4);
        assert_eq!(shards.len(), 2);
        assert_eq!(shards[0].4, 52, "(int)(70 × 0.75)");
        // Shard 0: v = (0.25, −0.25), normalized ×8 = (5.657, −5.657).
        assert!((shards[0].2 - 8.0 / 2.0f32.sqrt()).abs() < 1e-4);
        assert!((shards[0].3 + 8.0 / 2.0f32.sqrt()).abs() < 1e-4);
    }

    /// The 655 bee payload (`:76646-76668`): the three Next(3) bump gates
    /// (all 0 → 5 bees), the cap fold, then per bee the kind + velocity
    /// pair in order.
    #[test]
    fn w4_d3_the_bee_hive_bee_rolls() {
        let mut p = proj(BEE_HIVE);
        p.pos = Vec2::new(1600.0, 1600.0);
        let mut rng = ScriptRng::new(
            &[0, 0, 0, 210, 100, -100, 211, 0, 0, 210, 0, 0, 211, 0, 0, 210, 0, 0],
            &[],
        );
        let bees = bee_hive_bees(&p, 0, false, &mut rng);
        assert_eq!(bees.len(), 5);
        assert_eq!(
            rng.draws[..9],
            [(0, 3), (0, 3), (0, 3), (210, 212), (-200, 201), (-200, 201),
             (210, 212), (-200, 201), (-200, 201)],
        );
        assert_eq!(rng.draws.len(), 3 + 5 * 3);
        assert_eq!(bees[0].0, 210);
        assert!((bees[0].3 - 0.2).abs() < 1e-6, "100 × 0.002");
        assert!((bees[0].4 + 0.2).abs() < 1e-6);
        assert_eq!((bees[0].1, bees[0].2), (1615.0, 1615.0), "the truncated centre");
        // The cap: 98 live NPCs → only 2 of the 5 spawn.
        let mut rng2 = ScriptRng::new(&[0, 0, 0, 210, 0, 0, 211, 0, 0], &[]);
        assert_eq!(bee_hive_bees(&p, 98, false, &mut rng2).len(), 2);
        // FTW: the `Next(3)` gate runs per bee BETWEEN the kind and the
        // velocity pair (`NPC.cs:81731`, `:76662-76665`).
        let mut rng3 = ScriptRng::new(&[0, 0, 0, 210, 1, 100, -100, 211, 0, 0, 0], &[]);
        let bees3 = bee_hive_bees(&p, 98, true, &mut rng3);
        assert_eq!(bees3.len(), 2);
        assert_eq!(
            rng3.draws,
            [(0, 3), (0, 3), (0, 3), (210, 212), (0, 3), (-200, 201), (-200, 201),
             (210, 212), (0, 3), (-200, 201), (-200, 201)],
        );
        assert_eq!(bees3[0].0, 210);
        assert!((bees3[0].3 - 0.2).abs() < 1e-6);
    }

    /// The 1047 kill body (`:72380-72450`): the seed float, per filled ring
    /// entry the Next(1,4) count + the threshold decrements, the type-267
    /// body + 3 floats + the white clone, then the 14 type-66 hue dust. A
    /// mirrored stream through the same pool calls lands identical records.
    /// CENSUS: the arm spawns zero gore (the shards are dust + particles).
    #[test]
    fn w4_d3_the_rainbow_boulder_death_body() {
        let w = world();
        let c = ctx();
        let mut p = proj(RAINBOW_BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        // The live depth is the kind's `TrailCacheLength` row (a07-bld-04-1:
        // `ProjectileID.cs:387` `1047, 25`). Three filled entries: steps
        // 0, 1, 2 — all below the 0.3×25 = 7.5 threshold, so no decrements.
        p.trail_len = crate::projectile::trail_cache_length(RAINBOW_BOULDER);
        p.old_pos[0] = Vec2::new(1590.0, 1600.0);
        p.old_pos[1] = Vec2::new(1595.0, 1600.0);
        p.old_pos[2] = Vec2::new(1598.0, 1600.0);
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(23);
        let mut mpool = DustPool::new();
        let mut mirror = tr_core::UnifiedRandom::new(23);
        rainbow_boulder_death(&p, &mut rng, &mut dust, &c, &w);
        // The mirror: the same pool calls in the same order (the count draws
        // are read from the mirror so the branches match).
        let hue_seed = mirror.next_float();
        let len = p.trail_len as f32;
        let mut target3 = center(&p);
        for (i, &op) in p.old_pos[..p.trail_len.min(p.old_pos.len())].iter().enumerate() {
            if op == Vec2::ZERO {
                break;
            }
            let lv = crate::projectile::get_lerp_value(len, 0.0, i as f32);
            let col = hsl_color((hue_seed + lv) % 1.0, 1.0, 0.65);
            let mut count = mirror.next_range(1, 4);
            let num57 = 0.3 + 0.7 * lv;
            let step = i as f32;
            if step >= len * 0.3 { count -= 1; }
            if step >= len * 0.65 { count -= 2; }
            if step >= len * 0.85 { count -= 3; }
            let v9 = safe_normalize_default(target3 - op, Vec2::ZERO);
            target3 = op;
            let v10 = Vec2::new(p.w * 0.5, p.h * 0.5);
            for _ in 0..count.max(0) {
                let idx = mpool.new_dust(&mut mirror, &c, &w, op, 31, 31, 267, 0.0, 0.0, 0, col, 1.0);
                {
                    let d = mpool.slot_mut(idx);
                    d.velocity *= mirror.next_float() * 0.8;
                    d.no_gravity = true;
                    d.scale = 0.9 + mirror.next_float() * 1.2;
                    d.fade_in = mirror.next_float() * 1.2 * num57;
                    d.velocity += v9 * 6.0;
                    d.scale *= num57;
                    let from = op + v10;
                    d.position = from + (d.position - from) * lv;
                }
                if idx != tr_core::particles::DUST_SENTINEL {
                    let cidx = mpool.clone_dust(&mut mirror, &c, &w, idx);
                    let cc = mpool.slot_mut(cidx);
                    cc.scale /= 2.0;
                    cc.fade_in *= 0.85;
                    cc.color = Color::new(255, 255, 255, 255);
                }
            }
        }
        // `:72435-72442` — the two inline RainbowRodHit particles.
        for step in 0..2 {
            let num = step as f32 * 0.25;
            let mov = crate::bow_launch::rotated_by(
                Vec2::new(1.0, 0.0),
                (num * (std::f32::consts::PI * 2.0)) as f64,
            ) * 16.0;
            let settings = crate::orchestrator_dust::OrchestraSettings {
                position: center(&p),
                movement: mov,
                info: 0,
                invoker: p.owner,
            };
            crate::orchestrator_dust::rainbow_rod_hit(&settings, &mut mirror, &mut mpool, &c, &w);
        }
        for _ in 0..14 {
            let hue = mirror.next_float();
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 31, 31, 66, 0.0, 0.0, 100, hsl_color(hue, 1.0, 0.5), 1.7);
            let d = mpool.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 3.0;
        }
        let act: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        let mact: Vec<usize> = (0..6000).filter(|&i| mpool.slot(i).active).collect();
        assert_eq!(act, mact);
        for i in act {
            assert_eq!(dust.slot(i), mpool.slot(i), "slot {i}");
        }
        for _ in 0..8 {
            assert_eq!(rng.next_range(0, 1000), mirror.next_max(1000));
        }
    }

    /// The lava flood (`:71637-71651`): the radius-4 disk fills lava on
    /// the empty cells in line of sight; a solid block refuses.
    #[test]
    fn w4_d3_the_lava_boulder_explosion_flood() {
        let mut w = world();
        let mut p = proj(LAVA_BOULDER);
        // Centre (1615.5, 1615.5) → tile (100, 100).
        p.pos = Vec2::new(1600.0, 1600.0);
        lava_boulder_explosion(&p, &mut w, &|_, _| true);
        let t = w.tile(100, 100).unwrap();
        assert_eq!(t.liquid, 255);
        assert!(t.flags & tr_core::tile::FLAG_LIQUID_LAVA != 0);
        // The radius gate: (104, 100) is distance 4 — NOT < 4, no lava.
        assert_eq!(w.tile(104, 100).unwrap().liquid, 0);
        // (103, 100) is distance 3 — flooded.
        assert_eq!(w.tile(103, 100).unwrap().liquid, 255);
    }

    /// The Poulder pyramid (`DelegateMethods.cs:476-487`): the size-2
    /// pyramid places 666 at the centre and the narrowing rows; the
    /// |x−cx| > 2 cells stay empty.
    #[test]
    fn w4_d3_the_poulder_pyramid_spread() {
        let mut w = world();
        let mut p = proj(POULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        poulder_spread(&p, &mut w);
        assert!(w.tile(100, 100).unwrap().active(), "the apex");
        assert_eq!(w.tile(100, 100).unwrap().kind, 666);
        // Row +1: dy = |101 − 101| / 2 = 0 → the full ±2 width.
        assert!(w.tile(102, 101).unwrap().active());
        // Row −1: dy = |99 − 101| / 2 = 1 → width 0, only the centre column.
        assert!(w.tile(100, 99).unwrap().active());
        assert!(!w.tile(101, 99).unwrap().active());
        // Beyond the pyramid: (103, 100) — |3| > 2 × (1 − 0.5) = 1.
        assert!(!w.tile(103, 100).unwrap().active());
    }

    /// `SpreadTile`'s place-success dust block (`DelegateMethods.cs:520-530`,
    /// a07-bld-03-1): three iterations of the 2.2-scale + 1.3-scale type-322
    /// pair per placed 666 cell, each `NewDustDirect`
    /// `Dust.cs:177-182` six draws — so exactly 36 stream draws per placed
    /// cell (the count is the property; the cells are the witness's own).
    #[test]
    fn w4_d3_the_poulder_spread_dust_body_draws_thirty_six_per_cell() {
        struct CountRng {
            draws: usize,
        }
        impl DropRng for CountRng {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.draws += 1;
                (min + max) / 2
            }
            fn next_float(&mut self) -> f32 {
                self.draws += 1;
                0.0
            }
        }
        let mut w = world();
        let c = ctx();
        let mut dust = DustPool::new();
        let mut p = proj(POULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        let mut rng = CountRng { draws: 0 };
        poulder_death_spread(
            &p, &mut w, &mut rng, &mut dust, &c, &|_, _| true,
            &mut Vec::new(), &mut Vec::new(),
        );
        let placed = (0..200)
            .flat_map(|x| (0..200).map(move |y| (x, y)))
            .filter(|&(x, y)| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 666))
            .count();
        // The apex at least (the pyramid test above pins the shape).
        assert!(placed > 0);
        assert_eq!(rng.draws, 36 * placed);
    }

    /// The hostile-lane set: every boulder except the 1047 hurts the player
    /// (`:1870`/`:1888`/`:1897`/`:7086`/`:7903`/`:9987` hostile; `:9971-9980` friendly-only),
    /// and the 763 spike rides it too (`:7903`).
    #[test]
    fn w4_d3_the_hostile_lane_set() {
        for kind in BOULDER_KINDS {
            assert_eq!(
                hurts_player(kind),
                kind != RAINBOW_BOULDER,
                "kind {kind}",
            );
        }
        assert!(hurts_player(ROLLING_CACTUS_SPIKE));
        assert!(!hurts_player(1)); // a plain arrow stays on the generic lane
    }

    /// The 1053 ember trail (`:26313-26332`): three independent Next(3) gates
    /// draw every tick; the taken gates spawn their own shapes. A mirrored
    /// stream through the same pool calls lands identical records.
    #[test]
    fn w4_d3_the_lava_boulder_ember_trail_body() {
        let mut w = world();
        let c = ctx();
        let mut p = proj(LAVA_BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::ZERO;
        // `Projectile.cs:26534` — the wall-nudge ladder is gated on
        // `this.ai[0] != 0f`: a zero `ai[0]` skips it (a 1.0 would enter).
        p.ai[0] = 0.0;
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(31);
        let mut mpool = DustPool::new();
        let mut mirror = tr_core::UnifiedRandom::new(31);
        ai_boulder(&mut p, &mut w, &[], None, &mut rng, 0, 0, true, &mut dust, &c);
        // The skipped ladder leaves X at zero; only the `:26666-26680`
        // gravity (+0.3 Y) lands, and the `:26622` latch sets ai[0] = 1.
        assert_eq!(p.vel, Vec2::new(0.0, 0.3), "ai[0] == 0 skips the wall-nudge ladder");
        assert_eq!(p.ai[0], 1.0, "the first-tick latch");
        // The mirror: the three gates + their bodies (the 1053 arm draws
        // nothing else — the cobweb/rainbow blocks are other kinds).
        if mirror.next_max(3) == 0 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos + Vec2::new(6.0, 6.0), 19, 19, 31, 0.0, 0.0, 100, Color::default(), 1.5);
            let d = mpool.slot_mut(idx);
            d.velocity *= 0.3;
            d.velocity.y -= 2.0;
        }
        if mirror.next_max(3) == 0 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos + Vec2::new(4.0, 4.0), 23, 23, 6, 0.0, 0.0, 100, Color::default(), 1.5);
            mpool.slot_mut(idx).no_gravity = true;
        }
        if mirror.next_max(3) == 0 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 31, 31, 6, 0.0, 0.0, 100, Color::default(), 1.0);
            mpool.slot_mut(idx).velocity.y -= 1.0;
        }
        let act: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        let mact: Vec<usize> = (0..6000).filter(|&i| mpool.slot(i).active).collect();
        assert_eq!(act, mact);
        for i in act {
            assert_eq!(dust.slot(i), mpool.slot(i), "slot {i}");
        }
        for _ in 0..8 {
            assert_eq!(rng.next_range(0, 1000), mirror.next_max(1000));
        }
    }

    /// The 1053 bounce burst (`:18964-18976`, this task's movement site): a
    /// >5 Y-block spawns 10×2 type-6 dust (scale 2 vel×8 noGravity, then
    /// scale 1.25 vel×2 X×1.5 Y−2) at `(pos.X, pos.Y+8)` box `(w, h−8)`.
    #[test]
    fn w4_d3_the_lava_boulder_bounce_burst_body() {
        let w = world();
        let c = ctx();
        let mut p = proj(LAVA_BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::new(0.0, 0.0); // the collision zeroed Y
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(37);
        let mut mpool = DustPool::new();
        let mut mirror = tr_core::UnifiedRandom::new(37);
        let mut gen_rng = tr_core::UnifiedRandom::new(0);
        bounce_ladder(&mut p, Vec2::new(0.0, 6.0), &w, &[], None, &mut rng, &mut gen_rng, 0, true, &mut dust, &c);
        let anchor = Vec2::new(1600.0, 1608.0);
        for _ in 0..10 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, anchor, 31, 23, 6, 0.0, 0.0, 100, Color::default(), 2.0);
            let d = mpool.slot_mut(idx);
            d.velocity *= 8.0;
            d.no_gravity = true;
            let idx = mpool.new_dust(&mut mirror, &c, &w, anchor, 31, 23, 6, 0.0, 0.0, 100, Color::default(), 1.25);
            let d = mpool.slot_mut(idx);
            d.velocity *= 2.0;
            d.velocity.x *= 1.5;
            d.velocity.y -= 2.0;
        }
        let act: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        let mact: Vec<usize> = (0..6000).filter(|&i| mpool.slot(i).active).collect();
        assert_eq!(act.len(), 20, "10×2 dust");
        assert_eq!(act, mact);
        for i in act {
            assert_eq!(dust.slot(i), mpool.slot(i), "slot {i}");
        }
        for _ in 0..8 {
            assert_eq!(rng.next_range(0, 1000), mirror.next_max(1000));
        }
    }

    /// The 1048 bounce ring (`:19261-19273`, this task's movement site): a
    /// hard bounce spawns 10 type-322 dust, each a NextVector2FromRectangle
    /// pair (2 floats) then the body at `v23 − One` box 2×2 speeds −vel×0.5.
    /// The PooFly requests' count + rectangle pairs draw after, and each
    /// spawned fly spends `LittleFlyingCritterParticle.Prepare`'s 7 draws
    /// (Next(8), Next(5), 2+2 floats, Next(6)) inline before the next loop
    /// test's `Next(2)`.
    #[test]
    fn w4_d3_the_poulder_bounce_ring_body() {
        let w = world();
        let c = ctx();
        let mut p = proj(POULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::new(0.0, 0.0);
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(41);
        let mut mpool = DustPool::new();
        let mut mirror = tr_core::UnifiedRandom::new(41);
        let mut gen_rng = tr_core::UnifiedRandom::new(0);
        bounce_ladder(&mut p, Vec2::new(0.0, 6.0), &w, &[], None, &mut rng, &mut gen_rng, 0, true, &mut dust, &c);
        // The post-bounce velocity: −6 × 0.75 = −4.5 Y (the 0.75 band).
        let bv = Vec2::new(0.0, -4.5);
        for _ in 0..10 {
            let v23 = next_vector2_from_rect(&mut mirror, 1600.0, 1600.0, 31.0, 31.0);
            mpool.new_dust(&mut mirror, &c, &w, v23 - Vec2::ONE, 2, 2, 322, -bv.x * 0.5, -bv.y * 0.5, 0, Color::default(), 1.0);
        }
        // `:19266` — the C# bound is `2 + Main.rand.Next(2)` INSIDE the
        // for-condition, so the count is re-rolled on EVERY loop test; the
        // mirror must re-roll identically (the module's `while` form). Each
        // iteration also spends `Spawn_PooFly`'s `Prepare` draws (the port's
        // `_poolFlies` count is 0, so the `> 50` `NextFloat` gate short-
        // circuits and the 7 Prepare draws follow the rectangle pair).
        let mut flies = 0i32;
        while flies < 2 + mirror.next_max(2) {
            let _ = (mirror.next_float(), mirror.next_float());
            let _ = mirror.next_max(8);
            let _ = mirror.next_max(5);
            let _ = (mirror.next_float(), mirror.next_float());
            let _ = (mirror.next_float(), mirror.next_float());
            let _ = mirror.next_max(6);
            flies += 1;
        }
        let act: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        let mact: Vec<usize> = (0..6000).filter(|&i| mpool.slot(i).active).collect();
        assert_eq!(act.len(), 10, "the 10-dust ring");
        assert_eq!(act, mact);
        for i in act {
            assert_eq!(dust.slot(i), mpool.slot(i), "slot {i}");
        }
        for _ in 0..8 {
            assert_eq!(rng.next_range(0, 1000), mirror.next_max(1000));
        }
    }

    /// c1915/a07-104 — the bounce ladder's `Collision.HitTiles`
    /// (`Collision.cs:3076-3121`; called at `Projectile.cs:18977` etc.) runs
    /// `WorldGen.KillTile(i, j, fail: true, effectOnly: true)` per swept solid
    /// cell (`Collision.cs:3116`), whose dust loop (`WorldGen.cs:64328-64332`)
    /// spawns the `fail: true` amount (3, `WorldGen.cs:67239-67244`) of the
    /// tile's type-ladder dust (`WorldGen.cs:67424-67426` → type 1 for stone)
    /// on the passed stream. An empty world draws nothing; a solid cell
    /// outside the swept `position + velocity` box (`Collision.cs:3114`) is
    /// not hit.
    #[test]
    fn w4_d3_the_bounce_hit_tiles_dust_loop() {
        let c = ctx();
        let mut w = world();
        // The 99 Boulder at (1600, 1600), 31×31, with a zero bounce velocity:
        // HitTiles' vector = position + velocity = (1600, 1600), so the
        // inclusive overlap (`Collision.cs:3114`) reaches tile 100 (box
        // 1600..1616) but not tile 102 (1632 > 1631).
        for tx in [100i32, 102] {
            let idx = w.index(tx, 100);
            w.tiles[idx].kind = 1;
            w.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = proj(BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::new(0.0, 0.0);
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(53);
        let mut gen_rng = tr_core::UnifiedRandom::new(59);
        bounce_ladder(
            &mut p, Vec2::new(0.0, 6.0), &w, &[], None, &mut rng, &mut gen_rng, 0, true,
            &mut dust, &c,
        );
        assert!((p.vel.y + 1.2).abs() < 1e-6, "the bounce still runs");
        let act: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        assert_eq!(act.len(), 3, "3 fail-amount dust for the one swept cell");
        for &i in &act {
            assert_eq!(dust.slot(i).dust_type, 1, "kind-1 stone ladder type");
        }
        // The HitTiles dust internals advanced the UpdateProjectiles stream;
        // kind 1's ladder draws nothing from the genRand mirror.
        assert_ne!(rng, tr_core::UnifiedRandom::new(53), "rng advanced");
        assert_eq!(gen_rng, tr_core::UnifiedRandom::new(59), "no genRand draw for kind 1");
        // The empty-world control: no hit cell → no dust, no draw.
        let empty = world();
        let mut p2 = proj(BOULDER);
        p2.pos = Vec2::new(1600.0, 1600.0);
        p2.vel = Vec2::new(0.0, 0.0);
        let mut dust2 = DustPool::new();
        let mut rng2 = tr_core::UnifiedRandom::new(53);
        let mut gen2 = tr_core::UnifiedRandom::new(59);
        bounce_ladder(
            &mut p2, Vec2::new(0.0, 6.0), &empty, &[], None, &mut rng2, &mut gen2, 0, true,
            &mut dust2, &c,
        );
        assert_eq!(rng2, tr_core::UnifiedRandom::new(53), "no draw without a hit");
        assert_eq!((0..6000).filter(|&i| dust2.slot(i).active).count(), 0);
    }

    /// The 1053 lava death gore (`:76429-76444`): four gores, each the
    /// Next(61,64) type + the NewGore kicks (Y then X), post scale 1.5 + the
    /// sign pairs. A mirrored stream lands identical gore records.
    #[test]
    fn w4_d3_the_lava_death_gore_body() {
        let w = world();
        let mut p = proj(LAVA_BOULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.w = 64.0;
        p.h = 64.0;
        let mut gore = GorePool::new();
        let mut rng = tr_core::UnifiedRandom::new(43);
        let mut mgore = GorePool::new();
        let mut mirror = tr_core::UnifiedRandom::new(43);
        lava_death_gore(&p, &mut rng, &mut gore, &w);
        let pos = Vec2::new(1600.0 + 32.0 - 24.0, 1600.0 + 32.0 - 24.0);
        for (sx, sy) in [(1.5, 1.5), (-1.5, 1.5), (1.5, -1.5), (-1.5, -1.5)] {
            let ty = mirror.next_range(61, 64);
            let idx = mgore.new_gore(&mut mirror, &w, pos, Vec2::ZERO, ty, 1.0);
            let g = mgore.slot_mut(idx);
            g.scale = 1.5;
            g.velocity.x += sx;
            g.velocity.y += sy;
        }
        let act: Vec<usize> = (0..600).filter(|&i| gore.slot(i).active).collect();
        let mact: Vec<usize> = (0..600).filter(|&i| mgore.slot(i).active).collect();
        assert_eq!(act.len(), 4, "the four gores");
        assert_eq!(act, mact);
        for i in act {
            assert_eq!(gore.slot(i).gore_type, mgore.slot(i).gore_type);
            assert_eq!(gore.slot(i).scale, mgore.slot(i).scale);
            assert_eq!(gore.slot(i).velocity, mgore.slot(i).velocity);
        }
        for _ in 0..8 {
            assert_eq!(rng.next_range(0, 1000), mirror.next_max(1000));
        }
    }

    /// The 763 spawn-latch burst (`:56467-56479`): 5× NewDustDirect type-40
    /// at `pos − vel`, scale 1.1, noGravity + vel ×1.5. A mirrored stream
    /// lands identical records.
    #[test]
    fn w4_d3_the_spike_spawn_latch_body() {
        let w = world();
        let c = ctx();
        let mut p = proj(ROLLING_CACTUS_SPIKE);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::new(2.0, -1.0);
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(47);
        let mut mpool = DustPool::new();
        let mut mirror = tr_core::UnifiedRandom::new(47);
        spike_spawn_dust(&p, &mut rng, &mut dust, &c, &w);
        for _ in 0..5 {
            let idx = mpool.new_dust_direct(&mut mirror, &c, &w, p.pos - p.vel, 10, 10, 40, 0.0, 0.0, 0, Color::default(), 1.1);
            let d = mpool.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 1.5;
        }
        let act: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        let mact: Vec<usize> = (0..6000).filter(|&i| mpool.slot(i).active).collect();
        assert_eq!(act.len(), 5, "the 5-dust latch");
        assert_eq!(act, mact);
        for i in act {
            assert_eq!(dust.slot(i), mpool.slot(i), "slot {i}");
        }
        for _ in 0..8 {
            assert_eq!(rng.next_range(0, 1000), mirror.next_max(1000));
        }
    }

    /// The 763 Kill dust (`:76613-76623`): 4× type-40 dust, the Next(2) ×0.8
    /// scale gate, noGravity, the ×1.9 corpse compound. A mirrored stream
    /// lands identical records + the velocity compound.
    #[test]
    fn w4_d3_the_spike_kill_dust_body() {
        let w = world();
        let c = ctx();
        let mut p = proj(ROLLING_CACTUS_SPIKE);
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::new(1.0, 0.0);
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(53);
        let mut mpool = DustPool::new();
        let mut mirror = tr_core::UnifiedRandom::new(53);
        spike_kill_dust(&mut p, &mut rng, &mut dust, &c, &w);
        let mut mv = Vec2::new(1.0, 0.0);
        for _ in 0..4 {
            let idx = mpool.new_dust(&mut mirror, &c, &w, p.pos, 10, 10, 40, 0.0, 0.0, 0, Color::default(), 1.0);
            if mirror.next_max(2) == 0 {
                mpool.slot_mut(idx).scale *= 0.8;
            }
            mpool.slot_mut(idx).no_gravity = true;
            mv *= 1.9;
        }
        assert!((p.vel.x / 1.9f32.powi(4) - 1.0).abs() < 1e-4, "×1.9 per dust");
        let act: Vec<usize> = (0..6000).filter(|&i| dust.slot(i).active).collect();
        let mact: Vec<usize> = (0..6000).filter(|&i| mpool.slot(i).active).collect();
        assert_eq!(act.len(), 4, "the 4-dust kill");
        assert_eq!(act, mact);
        for i in act {
            assert_eq!(dust.slot(i), mpool.slot(i), "slot {i}");
        }
        for _ in 0..8 {
            assert_eq!(rng.next_range(0, 1000), mirror.next_max(1000));
        }
    }

    /// The blocked-move 484 cut (`Projectile.cs:17948-17956`): each cut
    /// cell runs the C# `WorldGen.KillTile(i, j)` — the 484 dust amount is
    /// 0 (`WorldGen.cs:67284-67301`) and `KillTile_DropItems`
    /// (`:49235-49237`) spawns the 727 RollingCactus at
    /// `(i*16 + 15.5, j*16 + 16)`, damage 35, knockback 10, owner
    /// `Main.myPlayer`. `NewProjectile` centres the 31×31 727 box
    /// (`Projectile.cs:10943-10944`), so the parked top-left spawn is
    /// `(1600.0, 1600.5)`.
    #[test]
    fn w4_d3_the_tile_cut_484_spawns_the_rolling_cactus() {
        let mut w = world();
        // 484 is a 2x2 frame-important boulder trap: the cut cell's
        // `SquareTileFrame` sees the remaining three cells and Check2x2
        // collapses the 2x2, spawning the 727 at the SNAPPED origin
        // `(ox*16 + 15.5, oy*16 + 16)` (`WorldGen.cs:49228-49266`).
        w.frame_important = vec![false; 700];
        w.frame_important[484] = true;
        for (tx, ty, fx, fy) in [(100, 100, 0, 0), (101, 100, 18, 0), (100, 101, 0, 18), (101, 101, 18, 18)] {
            let idx = w.index(tx, ty);
            w.tiles[idx].kind = 484;
            w.tiles[idx].frame_x = fx;
            w.tiles[idx].frame_y = fy;
            w.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = proj(BOULDER);
        p.damage = 10;
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::ZERO;
        let c = ctx();
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(3);
        tile_cut_prologue(&mut p, &mut w, &mut rng, 0, None, &mut dust, &c);
        assert!(!w.tile(100, 100).unwrap().active(), "the 484 cell is cut");
        for (tx, ty) in [(101, 100), (100, 101), (101, 101)] {
            assert!(!w.tile(tx, ty).unwrap().active(), "Check2x2 collapses ({tx},{ty})");
        }
        let dust_active = (0..6000).filter(|&i| dust.slot(i).active).count();
        assert_eq!(dust_active, 0, "484 KillTile_GetTileDustAmount is 0");
        assert_eq!(p.wants_dart_spawns.len(), 1, "one 727 spawn request");
        let (kind, x, y, vx, vy, damage, kb, ai0, ai1, tl, ai2) = p.wants_dart_spawns[0];
        assert_eq!(kind, ROLLING_CACTUS);
        assert_eq!((x, y), (1600.0, 1600.5));
        assert_eq!((vx, vy), (0.0, 0.0));
        assert_eq!(damage, 35);
        assert_eq!(kb, 10.0);
        assert_eq!((ai0, ai1, tl, ai2), (0.0, 0.0, 0, 0.0));
        // KillTile_PlaySounds: the hit cell + the 3 nested Check2x2 KillTile
        // (484) cells each play the legacy Dig cue (`WorldGen.cs:67182-67185`).
        assert_eq!(p.wants_sounds.len(), 4, "484 hit + 3 nested Dig cues");
        assert!(p.wants_sounds.iter().all(|s| (s.0, s.1) == (0, 1)));
    }

    /// The blocked-move cracked-brick cut (`Projectile.cs:17948-17993`):
    /// the `Next(3)` gate draws first, then each 481-483 cell runs its
    /// `WorldGen.KillTile` — the fail: false dust loop (amount 3,
    /// `WorldGen.cs:67256-67259` + `:64328-64332`, on the passed
    /// `UpdateProjectiles` stream / dust pool) and the 736-738 debris
    /// shard `(i*16 + 8, j*16 + 8)`, velocity `(0, 0.41)`, damage 20
    /// (`WorldGen.cs:64418-64479`), centred through the 10×10 box
    /// (`Projectile.cs:10943-10944`) -> top-left `(1603.0, 1603.0)`.
    #[test]
    fn w4_d3_the_tile_cut_cracked_brick_dust_and_shards() {
        let c = ctx();
        // The scripted draw order: the Next(3) gate only (the 481 dust's
        // explicit pick is the fallback draw-only path; the kill's cascade
        // has no active neighbour).
        let mut w = world();
        let idx = w.index(100, 100);
        w.tiles[idx].kind = 481;
        w.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = proj(BOULDER);
        p.damage = 10;
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::ZERO;
        let mut dust = DustPool::new();
        let mut rng = ScriptRng::new(&[0], &[]);
        tile_cut_prologue(&mut p, &mut w, &mut rng, 0, None, &mut dust, &c);
        assert_eq!(rng.draws, vec![(0, 3)], "the Next(3) gate");
        assert!(!w.tile(100, 100).unwrap().active(), "the 481 cell is cut");
        let reqs: Vec<_> = p
            .wants_dart_spawns
            .iter()
            .map(|r| (r.0, r.1, r.2, r.3, r.4, r.5, r.6))
            .collect();
        assert_eq!(reqs, vec![(736, 1603.0, 1603.0, 0.0, 0.41, 20, 0.0)]);
        // `KillTile_PlaySounds` (481-483 -> SoundID.Item127, `WorldGen.cs:67132-67136`).
        assert_eq!(p.wants_sounds.len(), 1, "one 481 cut cue");
        assert_eq!((p.wants_sounds[0].0, p.wants_sounds[0].1), (2, 127));
        // The concrete stream: the three 481 dust bodies land in the pool
        // and advance the passed rng before the kill.
        let mut w2 = world();
        let idx2 = w2.index(100, 100);
        w2.tiles[idx2].kind = 481;
        w2.tiles[idx2].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut q = proj(BOULDER);
        q.damage = 10;
        q.pos = Vec2::new(1600.0, 1600.0);
        q.vel = Vec2::ZERO;
        let mut dust2 = DustPool::new();
        // The gate draw is the first `UnifiedRandom` roll (`tile_cut_prologue`'s
        // `next_range(0, 3)`): seed 9 rolls 1 and skips the whole brick cut;
        // seed 1 rolls 0 (taken).
        let mut rng2 = tr_core::UnifiedRandom::new(1);
        tile_cut_prologue(&mut q, &mut w2, &mut rng2, 0, None, &mut dust2, &c);
        let dust_active = (0..6000).filter(|&i| dust2.slot(i).active).count();
        assert_eq!(dust_active, 3, "three 481 kill-dust bodies");
        assert_eq!(q.wants_dart_spawns.len(), 1, "the 736 shard request");
        assert_eq!(q.wants_dart_spawns[0].0, 736);
        assert_eq!((q.wants_dart_spawns[0].1, q.wants_dart_spawns[0].2), (1603.0, 1603.0));
    }

    /// c17927/c17928 — `GetTileCutIgnorance(allowRegrowth: false, trap)`
    /// (`Player.cs:45090-45102`): `!fromTrap && dontHurtNature` returns
    /// `IgnoreDontHurtNature` = `Factory.CreateBoolSet(true, 654, 444, 485,
    /// 231, 484, 32, 352, 655, 69, 51, 481, 482, 483)` (`TileID.cs:86`,
    /// `SetFactory.cs:97-109`): the listed kinds are `false` (= NOT ignored),
    /// so 484 and 481-483 remain cuttable under dontHurtNature; a trap
    /// projectile (`fromTrap`) gets `None` and cuts 484 too.
    #[test]
    fn c17927_the_tile_cut_honours_dont_hurt_nature_for_non_traps() {
        let c = ctx();
        let mut w = world();
        let mut pl = Player::spawn(&w);
        pl.dont_hurt_nature = true;
        for (tx, ty, kind) in [(100i32, 100i32, 484u16), (102, 100, 481)] {
            let idx = w.index(tx, ty);
            w.tiles[idx].kind = kind;
            w.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = proj(MOON_BOULDER);
        p.damage = 30;
        p.pos = Vec2::new(1600.0, 1600.0);
        p.vel = Vec2::ZERO;
        p.trap = false;
        let mut dust = DustPool::new();
        let mut rng = ScriptRng::new(&[0], &[]);
        tile_cut_prologue(&mut p, &mut w, &mut rng, 0, Some(&pl), &mut dust, &c);
        assert_eq!(rng.draws, vec![(0, 3)], "the Next(3) gate still draws");
        assert!(!w.tile(100, 100).unwrap().active(), "484 stays cut under dontHurtNature (false entry in IgnoreDontHurtNature)");
        assert!(!w.tile(102, 100).unwrap().active(), "481 stays cut under dontHurtNature (false entry in IgnoreDontHurtNature)");
        let reqs: Vec<_> = p
            .wants_dart_spawns
            .iter()
            .map(|r| (r.0, r.1, r.2, r.3, r.4, r.5, r.6))
            .collect();
        assert_eq!(
            reqs,
            vec![(736, 1635.0, 1603.0, 0.0, 0.41, 20, 0.0)],
            "the 481 shard (the isolated 484 has no remaining 2x2 cell to collapse)"
        );
        assert_eq!(
            p.wants_sounds.iter().map(|s| (s.0, s.1)).collect::<Vec<_>>(),
            vec![(0, 1), (2, 127)],
            "the 484 Dig cue + the 481 Item127 cue"
        );
        // Trap projectile: `fromTrap` also returns `None` -> cuts 484.
        let mut w2 = world();
        let idx = w2.index(100, 100);
        w2.tiles[idx].kind = 484;
        w2.tiles[idx].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut q = proj(MOON_BOULDER);
        q.damage = 30;
        q.pos = Vec2::new(1600.0, 1600.0);
        q.vel = Vec2::ZERO;
        q.trap = true;
        let mut dust2 = DustPool::new();
        let mut rng2 = tr_core::UnifiedRandom::new(1);
        tile_cut_prologue(&mut q, &mut w2, &mut rng2, 0, Some(&pl), &mut dust2, &c);
        assert!(!w2.tile(100, 100).unwrap().active(), "trap boulder still cuts 484");
    }

    /// `SpreadTile`'s post-PlaceTile tail (`DelegateMethods.cs:531-578`,
    /// c1916/a07-056): a successful 666 placement flattens the y+1
    /// top-slope / half-brick cell (`WorldGen.SlopeTile`, `WorldGen.cs:
    /// 82277-82312`, with its fail-dust loop) and runs the 3x3
    /// `KillTile(j, k, fail: true)` on the embedded 2/23/60/70/109/199/
    /// 477/492 plant ringed by nine `WorldGen.SolidTile`s (the fail branch
    /// rewrites 2/23/109/199/477/492 -> 0 and 60/70 -> 59 after its
    /// fail-dust loop, `WorldGen.cs:64328-64332`).
    #[test]
    fn w4_d3_the_poulder_spread_tile_tail() {
        let mut w = world();
        // Solid prefill outside the size-2 pyramid (rows 101..103 around the
        // plant at (102,102)), plus the plant and the y+1 slope at
        // (100,103) below the placed (100,102) cell.
        for (tx, ty) in [(103, 101), (103, 102), (101, 103), (102, 103), (103, 103)] {
            let i = w.index(tx, ty);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let plant = w.index(102, 102);
        w.tiles[plant].kind = 2;
        w.tiles[plant].flags |= tr_core::tile::FLAG_ACTIVE;
        let slope = w.index(100, 103);
        w.tiles[slope].kind = 1;
        w.tiles[slope].flags |= tr_core::tile::FLAG_ACTIVE;
        w.tiles[slope].set_slope(1); // topSlope

        let mut p = proj(POULDER);
        p.pos = Vec2::new(1600.0, 1600.0);
        let c = ctx();
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(61);
        poulder_death_spread(
            &p, &mut w, &mut rng, &mut dust, &c, &|_, _| true,
            &mut Vec::new(), &mut Vec::new(),
        );

        // 12 pyramid cells placed (1 + 3 + 5 + 3).
        let placed = (0..200)
            .flat_map(|x| (0..200).map(move |y| (x, y)))
            .filter(|&(x, y)| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 666))
            .count();
        assert_eq!(placed, 12);
        // The y+1 top-slope cell is flattened (kind kept, slope/half-brick
        // cleared).
        let sc = w.tile(100, 103).unwrap();
        assert_eq!(sc.kind, 1);
        assert_eq!(sc.slope(), 0, "SlopeTile flatten");
        assert!(!sc.half_brick());
        // The embedded plant at (102,102) in the nine-solid ring is
        // fail-killed: kind 2 -> 0.
        assert_eq!(w.tile(102, 102).unwrap().kind, 0, "fail branch type 0");
        // 12 placed × 6 spread dust + 3 slope fail-dust + 3 plant fail-dust.
        let dust_active = (0..6000).filter(|&i| dust.slot(i).active).count();
        assert_eq!(dust_active, 78);
    }

    /// `Kill_SpiderBoulder_SpawnSpider` (`Projectile.cs:71727`): the
    /// `Collision.TryChangingSizeFromBottomCenter` probe receives
    /// `Entity.Hitbox` (`Entity.cs:171-176` = `Rectangle((int)position.X,
    /// (int)position.Y, width, height)`), so a fractional death position
    /// spawns at the same pixel-snapped point as its truncated twin.
    #[test]
    fn w4_d3_the_spider_boulder_spawn_truncates_the_hitbox() {
        let w = world();
        let mut p = proj(SPIDER_BOULDER);
        p.pos = Vec2::new(1600.1, 1600.1);
        p.vel = Vec2::ZERO;
        let mut q = proj(SPIDER_BOULDER);
        q.pos = Vec2::new(1600.0, 1600.0);
        q.vel = Vec2::ZERO;
        let a = spider_boulder_spawn(&p, &w);
        let b = spider_boulder_spawn(&q, &w);
        assert_eq!(a, b, "Entity.Hitbox truncates the position");
        assert_eq!(a, (164, 1615.0, 1631.0), "open-ground 50x20 resize");
        // A wall cell at the centre/bottom tile flips the 36x36 branch.
        let mut ww = world();
        let idx = ww.index(100, 101);
        ww.tiles[idx].wall = 1;
        let c = spider_boulder_spawn(&p, &ww);
        let d = spider_boulder_spawn(&q, &ww);
        assert_eq!(c, d);
        assert_eq!(c, (165, 1615.0, 1631.0), "wall 36x36 resize");
    }

    /// C0409 — `DelegateMethods.cs:501-515`: the Ice Blocks Over Water
    /// delegate (`SpreadTile(161, 80, overLiquid 0)`) clears the placed
    /// cell's liquid and re-frames the 3x3 (`resetFrame: false`), so no
    /// water stays inside the active solid ice block.
    #[test]
    fn a5_c0409_ice_clears_liquid_after_place() {
        let mut w = world();
        let idx = w.index(100, 100);
        w.tiles[idx].liquid = 255;
        w.tiles[idx].set_liquid_kind(tr_core::tile::LiquidKind::Water);
        let mut p = proj(1077); // the Ice Bomb (FluidSpread::Ice)
        p.pos = Vec2::new(1600.0, 1600.0);
        let c = ctx();
        let mut dust = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(7);
        fluid_spread_death(
            &p,
            &mut w,
            FluidSpread::Ice,
            4.2,
            &mut rng,
            Some((&mut dust, &c)),
            0,
            &|_, _| true,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        let t = w.tile(100, 100).unwrap();
        assert!(t.active() && t.kind == 161, "the ice block was placed over the water");
        assert_eq!(t.liquid, 0, "Tile.Clear(TileDataType.Liquid)");
        // A dry neighbour is untouched by the over-water no-place arm.
        assert!(!w.tile(101, 100).unwrap().active(), "dry cells keep the no-place return");
        // The next tick's over-liquid guard sees an active solid 161, so a
        // second pass on the same cell cannot re-place or corrupt it.
        assert!(td::TILE_SOLID.has(t.kind) || t.kind == 161);
    }

    /// C0900 — `WorldGen.PlaceLiquid`'s merge arm calls `PlaceTile(...,
    /// forced: false)`, so `Collision.EmptyTile`'s entity half vetoes the
    /// obsidian/honey/crispy-honey/crystal placement under a player/NPC.
    #[test]
    fn a5_c0900_liquid_merge_respects_entity_veto() {
        let run = |entity_free: bool| {
            let mut w = world();
            let idx = w.index(100, 100);
            w.tiles[idx].liquid = 255;
            w.tiles[idx].set_liquid_kind(tr_core::tile::LiquidKind::Lava);
            let mut p = proj(903); // Water Bomb
            p.pos = Vec2::new(1600.0, 1600.0);
            let c = ctx();
            let mut dust = DustPool::new();
            let mut rng = tr_core::UnifiedRandom::new(7);
            fluid_spread_death(
                &p,
                &mut w,
                FluidSpread::Water,
                3.0,
                &mut rng,
                Some((&mut dust, &c)),
                0,
                &|_, _| entity_free,
                &mut Vec::new(),
                &mut Vec::new(),
            );
            *w.tile(100, 100).unwrap()
        };
        let blocked = run(false);
        assert!(!blocked.active(), "EmptyTile vetoes the merge PlaceTile");
        assert_eq!(blocked.liquid, 0, "merge arm clears the liquid before PlaceTile");
        let placed = run(true);
        assert!(placed.active() && placed.kind == 56, "water+lava merge -> obsidian 56");
    }
}
