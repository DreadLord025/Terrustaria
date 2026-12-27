//! The Sand Elemental (541) — `NPC.AI()`'s `else if (this.aiStyle == 102)`
//! arm (`NPC.cs:40588-40984`), the 541-only machine. a04-s042-11: the
//! pre-audit arm anchor `:40147-40542` was 441 lines low, so every inline
//! `:4xxxx` cite below now carries the re-based (`+441`) line — the
//! section heads and the single-line anchors were spot-verified against
//! the decompile; the FindFrame group is re-cited to its true
//! `:70649-70687`. W4-c40, CODE-ONLY
//! MODE (no compiler invoked; the witness tests below are written, not
//! run).
//!
//! **RETIREMENT PENDING (a04-s049-4)**: this module is the dead duplicate
//! of the live arm — `npc_ai_style102::style102_step` is dispatched from
//! `npc.rs:9082` (`102 => self.axis_style102`, called at `:14890`) via
//! `Npc::axis_style102` (`npc.rs:14865`);
//! nothing calls [`sand_elemental_step`] or [`sand_elemental_find_frame`]
//! outside this file's own witnesses (grep over `crates/` — the only
//! cross-file use is `npc_ai_style102.rs:118`'s
//! `use crate::npc_ai_sand_elemental::catmull_rom`). The deletion cannot
//! land from this file: `anchors.txt:1117` pins the `sand_elemental_step`
//! marker for this path and `crates/tr-core/build.rs` (the anchors scan)
//! fails the build
//! when a marker disappears, and `docs/ANALYSIS.md:62656-62768` still
//! documents the machine. Flip those two first, then delete the two fns,
//! their `#[cfg(test)]` witnesses and the machine-only helpers
//! (`SandElemental*`, `SandnadoSpawn`, `random_vector2`,
//! `sandnado_column_ok`, the probe helpers), keeping `catmull_rom` as the
//! shared helper (`NPC.cs:40726-40727`).
//!
//! ## Census
//!
//! The aiStyle-102 family has exactly ONE vanilla member: the Sand
//! Elemental 541 (`NPCID.SandElemental`, `ID/NPCID.cs:11759`,
//! `SetDefaults` row `NPC.cs:15938-15951`). The census of
//! `this.aiStyle = 102;` across the decompiled tree returns exactly one
//! hit (`NPC.cs:15942`); no projectile-space user, no dynamic
//! reassignment. The port's roster has no `NpcKind::SandElemental` (the
//! d41 roster lane owns the row) — the module lands UNWIRED (the
//! `npc_ai_style73.rs` precedent), keyed on the vanilla type until the
//! roster wave. **MERGER KEEP-ONE**: the d33 census claims styles 99-104
//! as unwired modules; `npc_ai_style102.rs` already ships the full generic
//! arm (`style102_step`, incl. the non-541 ceiling probe) and disagrees
//! with this module (its foot column is `(x + w/2)`, this one's is too
//! since a04-s042-1) — retiring one machine is a `main.rs` dispatch change
//! (BLOCKED-CROSSFILE for a04-s042-11; the citation half of that finding is
//! fixed in this file, see the header: every anchor is re-based); this
//! module is the kind-scoped 541 port.
//!
//! ## The machine (`NPC.cs:40588-40984`)
//!
//! The generic locals (`:40590-40608`) set the hover/step constants; the
//! 541 block (`:40609-40646`) overrides them: `flag116 = false` (no
//! ceiling-jump probe), `rotation = velocity.X * 0.04`,
//! `spriteDirection = direction > 0 ? 1 : -1`, the floor probe 3 rows
//! (`num1380 = 3`), the rise −0.1 / gravity 0.1, and the hp-scaled chase
//! speed/accel (`num1466 += (1 - life/lifeMax) * 2`, `num1467 += … *
//! 0.02`); below half life `knockBackResist = 0`.
//!
//! The attack cycle (`ai[0]`): a negative counter climbs to 0
//! (`Min(ai0 + 1, 0)`); a positive counter increments every tick and at
//! 135 resets to −300 + netUpdate. At `ai[0] == 54` on a non-client the
//! sandnado volley fires: the target point is the player's centre +
//! `velocity.X * 30` (x only); inside 900 px, up to 1000 rolls of
//! `Next(point.X - 30, point.X + 31)` pick columns ≥10 apart (the
//! already-picked list check), each validated by
//! `Collision.ExpandVertically(col, point.Y - 20, 1, 51)` +
//! `StrayMethods.CanSpawnSandstormHostile((col, bottomY - 15) * 16, 15,
//! 15)`; three picks stop the scan; each pick spawns a type-658
//! Sandnado at `(col * 16, row * 16)` with zero velocity/damage. Outside
//! 900 px the cycle aborts to −200 + netUpdate. While `0 < ai[0] < 114`
//! the dust-269 arc trails every live 658 projectile along the
//! CatmullRom arc from the elemental's muzzle to the tornado (spawned
//! in-step through the dust pool, `:40744-40747`). `ai[0] == 0` arms the
//! cycle to 1 + netUpdate.
//!
//! The stuck window (`:40761-40816`): `justHit` zeroes `localAI[2]`;
//! while `localAI[2] >= 0` the position within ±16 of the latched
//! `(localAI[0], localAI[1])` (the x-window widened +24 when moving
//! against the facing) increments the counter — at 30 with the narrow
//! window `flag110` (the ceiling-jump request), at 60 the counter resets
//! to −180 and the facing/velocity mirror; outside the window the latch
//! re-anchors. `flag116` (false while the attack cycle runs) gates
//! `TargetClosest`. A negative counter increments and faces the player.
//!
//! The movement core (`:40817-40983`): the ahead-column floor probe
//! (`num1401 = centre-tile + direction * 2`, 4 rows from the feet) and
//! the under-body probe (3 rows for 541) set `flag113` (step-up) /
//! `flag112` (gravity); `flag115` (the arm-tick) damps velocity ×0.96
//! and returns early. Gravity 0.1 capped 2, rise −0.1 capped −4; the
//! collideX/Y bounce (−0.4 / −0.25 with the ±1 snap); the facing accel
//! toward ±num1385 at num1386 (the double-add past the cap, the
//! half-add braking); the directionY vertical chase at 0.04 toward ±1
//! (the 1.25×/0.75× arms — note the C#'s `:40965` typo: the up-chase
//! floor clamps to `-num1385`, the HORIZONTAL cap, verbatim).
//!
//! ## RNG order (by construction)
//!
//! The arm-level draws, in C# order on the caller's `UpdateNPCs` stream:
//! 1. the two-iteration foot-dust gate (`:40630-40645`): per iteration
//!    `Next(2)`; on a hit `NewDust(Bottom, 0, 0, 268)` — spawned through
//!    the caller's `DustPool` IN-STEP, so the pool's own draws
//!    (`Dust.cs:160-197`: `Next(num - 4)` ×2, `Next(-20, 21)` ×2,
//!    `Next(3)`, `Next(-20, 21)`) land on this tick's stream (a04-s042-3)
//!    — then TWO `NextFloat` (the BottomLeft→BottomRight lerp X then Y),
//!    and on iteration 1 a `RandomVector2(-6, 6)` (TWO `NextDouble`, X
//!    then Y) replacing the position.
//! 2. the sandnado column scan (`:40671-40695`): one
//!    `Next(point.X - 30, point.X + 31)` per iteration, up to 1000,
//!    stopping at 3 picks. The duplicate check and the tile gates draw
//!    nothing.
//! 3. the trail arc (`:40741-40747`): per dust `NewDust(vector214, 0, 0,
//!    269)` IN-STEP (the same default block plus the type-269 tweak's
//!    `Next(-10, 6)`), then a `RandomVector2(-2, 2)` (TWO `NextDouble`).
//!
//! ORDERING (a02-0116 / c1070, a09-031): the C# `list2` is rebuilt from the
//! live `Main.projectile[0..1000]` in SLOT order after the volley
//! (`Projectile.NewProjectile` fills the first free slot, `:40699`, then
//! `:40712-40719` scans) — a pre-existing 658 in a lower free slot precedes
//! the fresh marks. The step takes the pre-existing centres with their slot
//! indices (`sandnado_slots`) and the first FREE slots the volley's fresh
//! marks take (`free_slots`) and merges pre-existing + fresh by ascending
//! slot (the live `npc_ai_style102::style102_step` shape; see the
//! `:40711-40718` note in [`sand_elemental_step`]).
//!
//! `TargetClosest` draws nothing. The 658 projectile's own AI is the
//! projectile family's obligation (out of scope — the spawn request
//! rides [`SandElementalOutcome::sandnados`]).
//!
//! a04-s042-3 FIXED: both `Dust.NewDust` sites (the 268 foot dust and the
//! 269 trail) spawn in-step through the caller's `DustPool` + `SpawnCtx`,
//! so the tick's stream carries the pool's own rolls (pressure bands /
//! default block / type tweaks) in the C# order; the sibling
//! `npc_ai_style102.rs:430-463` has the identical shape.
//!
//! ## FindFrame case 541 (`NPC.cs:70649-70687`)
//!
//! While `ai[0] > 0` the attack strip: <6 → row 4, <105 → row
//! `(int)(ai0 / 8 % 4 + 5)`, <114 → row 9, <135 → row
//! `(int)((ai0 - 99 - 15) / 7 + 10)`, else row 1. Otherwise the walk
//! cycle: `frameCounter += velocity.Length() * 0.1 + 1`, at ≥8 advance
//! the row and reset, wrap at row 4. `Main.npcFrameCount[541] = 13`
//! (`Main.cs:2047-2119` array, index 541). [`sand_elemental_find_frame`]
//! ports it as a pure pair function (the turret precedent).
//!
//! See docs/ANALYSIS.md "The Sand Elemental (W4-c40, code-only)".
#![allow(dead_code)] // wiring deferred — the kind + dispatch arm land with the roster wave (d41)

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate};
use crate::player::Player;
use glam::Vec2;
use tr_core::particles::{Color, DustPool, SpawnCtx, DUST_SENTINEL};
use tr_core::tiledata as td;
use tr_core::{Tile, UnifiedRandom, World};

/// The type-541 `SetDefaults` row (`NPC.cs:15938-15951`), verbatim.
pub struct SandElementalDefaults {
    pub width: i32,
    pub height: i32,
    pub ai_style: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    /// `(SoundType, Style)` — `SoundID.NPCHit23` (`ID/SoundID.cs:1279`).
    pub hit_sound: (i32, i32),
    /// `(SoundType, Style)` — `SoundID.NPCDeath39` (`ID/SoundID.cs:1353`).
    pub death_sound: (i32, i32),
    pub knock_back_resist: f32,
    /// `Item.buyPrice(0, 1, 50)` = 15000 copper (`Item.cs`'s buyPrice).
    pub value: f32,
    pub rarity: i32,
}

/// `NPC.cs:15938-15951` — `else if (this.type == 541)`.
pub const SAND_ELEMENTAL: SandElementalDefaults = SandElementalDefaults {
    width: 30,
    height: 76,
    ai_style: 102,
    damage: 40,
    defense: 30,
    life_max: 5000,
    hit_sound: (3, 23),
    death_sound: (4, 39),
    knock_back_resist: 0.05,
    value: 15000.0,
    rarity: 2,
};

/// `Main.npcFrameCount[541]` = 13 (`Main.cs:2047-2119` array, index 541).
pub const SAND_ELEMENTAL_FRAME_COUNT: u32 = 13;

/// `ProjectileID.SandnadoHostileMark` (`ID/ProjectileID.cs:1768`, 658 — the
/// `NPC.cs:40699` spawn's type).
const SANDNADO: u16 = 658;

/// One sandnado spawn request (`NPC.cs:40696-40699`): the type-658
/// projectile at `(col * 16, row * 16)`, zero velocity, damage 0,
/// knockback 0, owner `Main.myPlayer`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SandnadoSpawn {
    pub x: f32,
    pub y: f32,
}

/// The machine's per-tick side effects beyond the NPC state — the
/// wiring seams (module docs). The dust spawns are NOT here: they go
/// straight into the caller's `DustPool` in-step (a04-s042-3), so the
/// tick's RNG stream matches the C# draw order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SandElementalOutcome {
    /// The sandnado volley (`:40696-40699`), 0-3 on the ai[0]==54 tick.
    pub sandnados: Vec<SandnadoSpawn>,
}

/// `Tile.nactive()` (`Tile.cs:240-248`): active and NOT actuated.
fn nactive(t: &Tile) -> bool {
    t.active() && !t.inactive()
}

/// `Main.tileSolid[t.type]` — the generated table.
fn solid_kind(kind: u16) -> bool {
    (kind as usize) < td::TILE_COUNT && td::TILE_SOLID.has(kind)
}

/// A missing tile reads as the C#'s `new Tile()` (`NPC.cs:40828-40831`):
/// inactive, type 0 — every probe on it is false.
fn tile_or_blank(world: &World, x: i32, y: i32) -> Tile {
    world.tile(x, y).copied().unwrap_or_default()
}

/// The probe cell's block test (`NPC.cs:40832`): `(nactive() &&
/// tileSolid[type]) || liquid > 0`.
fn probe_blocks(world: &World, x: i32, y: i32) -> bool {
    let t = tile_or_blank(world, x, y);
    (nactive(&t) && solid_kind(t.kind)) || t.liquid > 0
}

/// `Utils.RandomVector2(random, min, max)` (`Utils.cs:2591-2594`): TWO
/// NextDouble, X then Y, `(max - min) * (float)NextDouble() + min` — the
/// whole expression is f32 in the C# (`(float)random.NextDouble()`), so
/// the cast happens to the sample, not to the sum.
fn random_vector2(rng: &mut UnifiedRandom, min: f32, max: f32) -> (f32, f32) {
    let x = (max - min) * (rng.next_double() as f32) + min;
    let y = (max - min) * (rng.next_double() as f32) + min;
    (x, y)
}

/// XNA `Vector2.Distance(a, b)` — the f32 squared sum widened to f64
/// for the root, cast back to f32 (the `npc_ai_style102.rs` `distance`
/// shape; C# `Math.Sqrt` is double).
fn distance(a: Vec2, b: Vec2) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}

/// XNA's `Vector2.CatmullRom` (the `projectile.rs::catmull_rom`
/// coefficients, verbatim) — the trail arc's interpolation.
pub(crate) fn catmull_rom(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

/// The sandnado column validation (`NPC.cs:40689-40693`): the C# derives
/// `bottomY` FIRST (`Collision.ExpandVertically(col, point.Y - 20, 1,
/// 51)`) then validates at `(col, bottomY - 15)` through
/// `CanSpawnSandstormHostile(…, 15, 15)`. The bottom find is
/// `tr_core::stray::expand_vertically` — the shared `pub` helper whose own
/// doc names this caller (a04-s042-5), so the module-private re-derivation
/// is gone. The 1-up/51-down expansion stops ON the first SolidTile3 cell
/// (inclusive); the public `can_spawn_sandstorm_hostile` gate then runs at
/// the candidate point. Returns the spawn row (`bottomY - 15`) on a pass.
///
/// a04-s042-4: an out-of-bounds `ExpandVertically` returns the UNCHANGED
/// `(startY, startY)` pair without signalling failure
/// (`Collision.cs:4403-4410`), and the C# still runs the hostile gate at
/// `(col, bottomY - 15)` (`:40690-40693`) — the old `return None` dropped
/// the pick instead. The helper carries the same `InWorld(…, 10)` border
/// gate, so the hostile gate below still runs at the unchanged start row.
fn sandnado_column_ok(world: &World, col: i32, point_y: i32) -> Option<i32> {
    // `Collision.ExpandVertically(col, point.Y - 20, out _, out bottomY,
    // 1, 51)` (`Collision.cs:4403-4451`).
    let (_, bottom_y) =
        tr_core::stray::expand_vertically(world, col, point_y - 20, 1, 51);
    let row = bottom_y - 15;
    // `CanSpawnSandstormHostile((col, row) * 16, 15, 15)`.
    if tr_core::stray::can_spawn_sandstorm_hostile(
        world,
        (col as f32 * 16.0, row as f32 * 16.0),
        15,
        15,
    ) {
        Some(row)
    } else {
        None
    }
}

/// The Sand Elemental's aiStyle-102 machine, one fixed step
/// (`NPC.cs:40588-40984`, the 541 arm). Called from the wiring step
/// with the caller's `UpdateNPCs` stream; `sandnado_centers` carries
/// the live type-658 projectile centres (the C#'s `Main.projectile`
/// scan, `:40711-40718` — the pool read the wiring caller supplies)
/// with their `Main.projectile` slot indices in `sandnado_slots`
/// (parallel; missing data falls back to `u32::MAX`), and `free_slots`
/// carries the first FREE `Main.projectile` slots the volley's fresh
/// marks take (`:40699` `Projectile.GetNextSlot`), so the trail merge is
/// the C# post-spawn slot order (a02-0116).
/// `dust`/`dust_ctx` are the live `Main.dust` + its statics: both
/// `Dust.NewDust` sites spawn in-step (a04-s042-3).
///
/// DEAD DUPLICATE — see the module header's "RETIREMENT PENDING"
/// (a04-s049-4): no caller outside this file's `#[cfg(test)]` module;
/// the live arm is `npc_ai_style102::style102_step`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sand_elemental_step(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    sandnado_centers: &[(f32, f32)],
    sandnado_slots: &[u32],
    free_slots: &[u32],
    ticker: u64,
) -> SandElementalOutcome {
    let mut out = SandElementalOutcome::default();
    let (w, h) = (SAND_ELEMENTAL.width as f32, SAND_ELEMENTAL.height as f32);
    // `:40590-40608`: the generic locals, then the 541 overrides.
    let mut flag110 = false; // the ceiling-jump request
    let flag111 = false; // never set in the 541 path
    let mut flag112 = true; // gravity
    let mut flag113 = false; // step-up
    let num1378 = 4; // the ahead-column probe rows
    let num1380 = 3; // the under-body probe rows (541)
    let mut num1381 = 0.1f32; // gravity (541)
    let num1382 = 2.0f32; // fall cap
    let num1383 = -0.1f32; // rise (541)
    let num1384 = -4.0f32; // rise cap
    let mut num1385 = 2.0f32; // chase speed
    let mut num1386 = 0.1f32; // chase accel
    let num1387 = 1.0f32; // vertical chase speed
    let num1388 = 0.04f32; // vertical chase accel
    let mut flag115 = false; // the arm-tick damp
    let num1389 = 0.96f32;
    let mut flag116 = true; // TargetClosest gate
    // `:40611-40613`: the 541 head.
    npc.rotation = npc.vx * 0.04;
    npc.sprite_dir = if npc.facing > 0 { 1 } else { -1 };
    // `:40617-40623`: the hp-scaled chase + the half-life kb zero.
    let num1390 = npc.hp as f32 / npc.max_hp as f32;
    num1385 += (1.0 - num1390) * 2.0;
    num1386 += (1.0 - num1390) * 0.02;
    if num1390 < 0.5 {
        // `knockBackResist = 0f` — the live override (the style-39
        // precedent, `Npc::kb_resist_override`).
        npc.kb_resist_override = Some(0.0);
    }
    // `:40624-40646`: the foot dust — the netOffset round trip is a
    // no-op on the position (add then subtract), the C#'s own shape.
    npc.x += npc.net_offset.x;
    npc.y += npc.net_offset.y;
    let bottom_left = Vec2::new(npc.x, npc.y + h) + Vec2::new(0.0, -12.0);
    let bottom_right = Vec2::new(npc.x + w, npc.y + h);
    let offset = Vec2::new(-npc.sprite_dir as f32 * 10.0, -4.0);
    let num1391 = -0.3 + (npc.vy * 2.0).max(0.0);
    // `new Color(222, 108, 48) * 0.7f` — the XNA truncating byte multiply
    // (`ui::color::mul`): (155, 75, 33, 178).
    let c = crate::ui::color::mul([222, 108, 48, 255], 0.7);
    let color = Color::new(c[0], c[1], c[2], c[3]);
    let bottom = Vec2::new(npc.x + w * 0.5, npc.y + h);
    for i in 0..2 {
        // `:40632`: the gate draw ALWAYS fires.
        if rng.next_max(2) != 0 {
            // `:40634`: `Dust.NewDust(Bottom, 0, 0, 268)` — spawned IN-STEP
            // through the caller's pool, so the pool's own draws
            // (`Dust.cs:160-197`) land on this tick's stream before the two
            // position lerps (a04-s042-3; the old code recorded a `FootDust`
            // request and left these draws to a later drain).
            let idx = dust.new_dust(
                rng,
                dust_ctx,
                world,
                bottom,
                0,
                0,
                268,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0,
            );
            // `:40635`: the two NextFloat lerps (X then Y) — drawn on BOTH
            // iterations, even when iteration 1's overwrite discards them.
            let lx = rng.next_float();
            let ly = rng.next_float();
            // `:40638`: Bottom + RandomVector2(-6, 6) — two NextDouble.
            let jitter = if i == 1 {
                random_vector2(rng, -6.0, 6.0)
            } else {
                (0.0, 0.0)
            };
            if idx != DUST_SENTINEL {
                let d = dust.slot_mut(idx);
                d.position = Vec2::new(
                    bottom_left.x + (bottom_right.x - bottom_left.x) * lx,
                    bottom_left.y + (bottom_right.y - bottom_left.y) * ly,
                ) + offset;
                if i == 1 {
                    d.position = bottom + Vec2::new(jitter.0, jitter.1);
                }
                d.color = color;
                d.scale = 0.8;
                d.velocity.y += num1391;
                d.velocity.x += npc.sprite_dir as f32 * 0.2;
            }
        }
    }
    npc.x -= npc.net_offset.x;
    npc.y -= npc.net_offset.y;
    // `:40647`: localAI[2] = 0 every tick (the stuck counter re-arms).
    npc.local_ai[2] = 0.0;
    // `:40648-40651`: the negative counter climbs to 0.
    if npc.ai[0] < 0.0 {
        npc.ai[0] = (npc.ai[0] + 1.0).min(0.0);
    }
    // `:40652-40753`: the attack cycle.
    if npc.ai[0] > 0.0 {
        flag116 = false;
        flag115 = true;
        npc.ai[0] += 1.0;
        if npc.ai[0] >= 135.0 {
            npc.ai[0] = -300.0;
            npc.net_update = true;
        }
        let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
        // `:40662-40663`: the two muzzle points.
        let _vector216 = Vec2::new(cx + npc.facing as f32 * 200.0, cy);
        let vector217 = Vec2::new(cx + npc.facing as f32 * 50.0, cy - 6.0);
        // `:40664-40706`: the ai[0]==54 volley (netMode != 1 — the port
        // is the host).
        if npc.ai[0] == 54.0 {
            let pcx = player.x + player.width * 0.5;
            let pcy = player.y + player.height * 0.5;
            let target = Vec2::new(pcx + player.vx * 30.0, pcy);
            let dist = distance(Vec2::new(cx, cy), target);
            if dist < 900.0 {
                let point = (
                    (target.x as i32) >> 4,
                    (target.y as i32) >> 4,
                );
                let mut list: Vec<(i32, i32)> = Vec::new();
                for _ in 0..1000 {
                    if list.len() >= 3 {
                        break;
                    }
                    // `:40678`: the column roll.
                    let col = rng.next_range(point.0 - 30, point.0 + 30 + 1);
                    // `:40679-40686`: the ≥10-apart check.
                    let mut duplicate = false;
                    for &(px, _) in &list {
                        if (px - col).abs() < 10 {
                            duplicate = true;
                            break;
                        }
                    }
                    if !duplicate {
                        // `:40689-40693`: the bottom find + the hostile
                        // span gate.
                        if let Some(row) = sandnado_column_ok(world, col, point.1) {
                            list.push((col, row));
                        }
                    }
                }
                // `:40696-40699`: one 658 per pick.
                for &(col, row) in &list {
                    out.sandnados.push(SandnadoSpawn {
                        x: col as f32 * 16.0,
                        y: row as f32 * 16.0,
                    });
                }
            } else {
                // `:40701-40705`: the out-of-range abort.
                npc.ai[0] = -200.0;
                npc.net_update = true;
            }
        }
        // `:40707-40750`: the trail arcs while 0 < ai[0] < 114.
        if npc.ai[0] < 114.0 && npc.ai[0] > 0.0 {
            let num1396 = (npc.ai[0] - 54.0) / 30.0;
            if num1396 < 0.95 && num1396 >= 0.0 {
                let down = Vec2::new(0.0, 1500.0);
                // `:40711-40718`: the C# rebuilds `list2` from the LIVE
                // projectile pool AFTER the volley, so the 658s spawned
                // this very tick are already in the trail list. C# spawns
                // via `Projectile.NewProjectile` into the first FREE
                // `Main.projectile` slots (`:40699`) and then scans slots
                // 0..999 in slot order (`:40712-40718`), so a pre-existing
                // 658 in a lower free slot precedes the fresh marks.
                // a02-0116: the caller passes each pre-existing centre's
                // slot (`sandnado_slots`, parallel) and the first FREE
                // slots the volley's fresh marks take (`free_slots`); the
                // merge sorts pre-existing + fresh marks by ascending slot
                // — the C# post-spawn slot order (the live
                // `npc_ai_style102::style102_step` shape). Missing slot
                // data falls back to `u32::MAX`, keeping the pre-existing
                // marks first and the volley after (the tests / solo path).
                // The per-tornado count `num1479` (2/3/4, `:40733-40741`)
                // is geometry-dependent, so the order decides which arc
                // takes which jitter draws (the draw COUNT is unchanged).
                let mut merged: Vec<(u32, (f32, f32))> =
                    Vec::with_capacity(sandnado_centers.len() + out.sandnados.len());
                for (j, &center) in sandnado_centers.iter().enumerate() {
                    merged.push((
                        sandnado_slots.get(j).copied().unwrap_or(u32::MAX),
                        center,
                    ));
                }
                for (i, s) in out.sandnados.iter().enumerate() {
                    merged.push((
                        free_slots.get(i).copied().unwrap_or(u32::MAX),
                        (s.x, s.y),
                    ));
                }
                merged.sort_by_key(|&(slot, _)| slot);
                for &(_, (tx, ty)) in &merged {
                    let tornado = Vec2::new(tx, ty);
                    let p0 = vector217 + down;
                    let p1 = vector217;
                    let p2 = tornado;
                    let p3 = tornado + down;
                    let value3 = catmull_rom(p0, p1, p2, p3, num1396);
                    let value4 = catmull_rom(p0, p1, p2, p3, num1396 + 0.05);
                    let step = distance(value3, value4);
                    // `:40732-40740`: the count ladder.
                    let mut num1398 = 2.0f32;
                    if step > 5.0 {
                        num1398 = 3.0;
                    }
                    if step > 10.0 {
                        num1398 = 4.0;
                    }
                    let count = num1398 as u32;
                    for k in 0..count {
                        // `:40744`: `Dust.NewDust(vector214, 0, 0, 269)` —
                        // IN-STEP (its default block plus the type-269
                        // tweak's `Next(-10, 6)`, `Dust.cs:221-226`), then
                        // `:40745`'s jitter, in the C# order (a04-s042-3).
                        let idx = dust.new_dust(
                            rng,
                            dust_ctx,
                            world,
                            vector217,
                            0,
                            0,
                            269,
                            0.0,
                            0.0,
                            0,
                            Color::default(),
                            1.0,
                        );
                        // `:40745`: Lerp(value4, value5, k / num1479) +
                        // RandomVector2(-2, 2).
                        let jitter = random_vector2(rng, -2.0, 2.0);
                        if idx != DUST_SENTINEL {
                            let t = k as f32 / num1398;
                            let d = dust.slot_mut(idx);
                            d.position = Vec2::new(
                                value3.x + (value4.x - value3.x) * t,
                                value3.y + (value4.y - value3.y) * t,
                            ) + Vec2::new(jitter.0, jitter.1);
                            d.no_light = true;
                            d.scale = 0.3 + num1396;
                        }
                    }
                }
            }
        }
        // `:40752-40753`: the C#'s dead discards (`_ = ai[0]; _ = 100f`).
    }
    // `:40755-40760`: the arm-tick.
    if npc.ai[0] == 0.0 {
        npc.ai[0] = 1.0;
        npc.net_update = true;
        flag115 = true;
    }
    // `:40762-40765`: justHit zeroes the stuck counter.
    if npc.just_hit {
        npc.local_ai[2] = 0.0;
    }
    // `:40766-40817`: the stuck window (flag111 is always false here).
    if !flag111 {
        if npc.local_ai[2] >= 0.0 {
            let mut num1400 = 16.0f32;
            let mut flag118 = false;
            let mut flag119 = false;
            if npc.x > npc.local_ai[0] - num1400 && npc.x < npc.local_ai[0] + num1400 {
                flag118 = true;
            } else if (npc.vx < 0.0 && npc.facing > 0) || (npc.vx > 0.0 && npc.facing < 0) {
                flag118 = true;
                num1400 += 24.0;
            }
            if npc.y > npc.local_ai[1] - num1400 && npc.y < npc.local_ai[1] + num1400 {
                flag119 = true;
            }
            // `:40786`: the C#'s non-short-circuit `&` — both operands
            // are side-effect-free, the `&&` is behaviour-identical.
            if flag118 && flag119 {
                npc.local_ai[2] += 1.0;
                if npc.local_ai[2] >= 30.0 && num1400 == 16.0 {
                    flag110 = true;
                }
                if npc.local_ai[2] >= 60.0 {
                    npc.local_ai[2] = -180.0;
                    npc.facing *= -1;
                    npc.vx *= -1.0;
                    npc.collide_x = false;
                }
            } else {
                npc.local_ai[0] = npc.x;
                npc.local_ai[1] = npc.y;
                npc.local_ai[2] = 0.0;
            }
            if flag116 {
                // `TargetClosest()` (`NPC.cs:78605`, call `:40809`) — the
                // session candidate convention (`npc_target::session_candidate`):
                // live `aggro`, `swing_active`, `npcTypeNoAggro[541]`.
                let mut cand: TargetCandidate = crate::npc_target::session_candidate(player);
                cand.npc_type_no_aggro = player
                    .npc_type_no_aggro
                    .get(541)
                    .copied()
                    .unwrap_or(false);
                target_closest(npc, world, &[cand], true, 102, ticker);
            }
        } else {
            npc.local_ai[2] += 1.0;
            let pcx = player.x + player.width * 0.5;
            let cx = npc.x + w * 0.5;
            npc.facing = if pcx > cx { 1 } else { -1 };
        }
    }
    // `:40818-40821`: the probe coordinates.
    let num1401 = ((npc.x + (w as i32 / 2) as f32) / 16.0) as i32 + npc.facing * 2;
    let num1402 = ((npc.y + h) / 16.0) as i32;
    let num1403 = ((npc.y + h) as i32) / 16;
    // `:40821`: `(int)Bottom.X / 16` — `Bottom.X = position.X + width / 2`
    // (`Entity.cs:126`), NOT the right edge (`position.X + width`).
    let num1404 = ((npc.x + w * 0.5) as i32) / 16;
    // `:40822-40826`: the arm-tick damp + early return.
    if flag115 {
        npc.vx *= num1389;
        npc.vy *= num1389;
        return out;
    }
    // `:40827-40842`: the ahead-column probe (4 rows from the feet).
    for row in num1402..num1402 + num1378 {
        if probe_blocks(world, num1401, row) {
            if row <= num1402 + 1 {
                flag113 = true;
            }
            flag112 = false;
            break;
        }
    }
    // `:40843-40854`: the under-body probe (3 rows for 541).
    for row in num1403..num1403 + num1380 {
        if probe_blocks(world, num1404, row) {
            flag113 = true;
            flag112 = false;
            break;
        }
    }
    // `:40856-40871`: the ceiling probe — its gate is C#'s `flag116`
    // (`:40856`), which is FALSE for type 541 (`:40611`), so the whole
    // block is dead (the C#'s own shape; kept as the comment). `flag114`
    // is the gravity flag (true at `:40592`), not this gate.
    // `:40872-40876`: the ceiling-jump request overrides.
    if flag110 {
        flag113 = false;
        flag112 = true;
    }
    // `:40877-40895`: gravity / rise.
    if flag112 {
        npc.vy += num1381;
        if npc.vy > num1382 {
            npc.vy = num1382;
        }
    } else {
        // `:40887`: the C#'s non-short-circuit `|`.
        if (npc.direction_y < 0 && npc.vy > 0.0) || flag113 {
            npc.vy += num1383;
        }
        if npc.vy < num1384 {
            npc.vy = num1384;
        }
    }
    // `:40896-40907`: the collideX bounce.
    if npc.collide_x {
        npc.vx = npc.old_vx * -0.4;
        if npc.facing == -1 && npc.vx > 0.0 && npc.vx < 1.0 {
            npc.vx = 1.0;
        }
        if npc.facing == 1 && npc.vx < 0.0 && npc.vx > -1.0 {
            npc.vx = -1.0;
        }
    }
    // `:40908-40919`: the collideY bounce.
    if npc.collide_y {
        npc.vy = npc.old_vy * -0.25;
        if npc.vy > 0.0 && npc.vy < 1.0 {
            npc.vy = 1.0;
        }
        if npc.vy < 0.0 && npc.vy > -1.0 {
            npc.vy = -1.0;
        }
    }
    // `:40920-40951`: the facing accel.
    if npc.facing == -1 && npc.vx > 0.0 - num1385 {
        npc.vx -= num1386;
        if npc.vx > num1385 {
            npc.vx -= num1386;
        } else if npc.vx > 0.0 {
            npc.vx += num1386 / 2.0;
        }
        if npc.vx < 0.0 - num1385 {
            npc.vx = 0.0 - num1385;
        }
    } else if npc.facing == 1 && npc.vx < num1385 {
        npc.vx += num1386;
        if npc.vx < 0.0 - num1385 {
            npc.vx += num1386;
        } else if npc.vx < 0.0 {
            npc.vx -= num1386 / 2.0;
        }
        if npc.vx > num1385 {
            npc.vx = num1385;
        }
    }
    // `:40952-40983`: the directionY vertical chase.
    if npc.direction_y == -1 && npc.vy > 0.0 - num1387 {
        npc.vy -= num1388;
        if npc.vy > num1387 {
            npc.vy -= num1388 * 1.25;
        } else if npc.vy > 0.0 {
            npc.vy += num1388 * 0.75;
        }
        if npc.vy < 0.0 - num1387 {
            // `:40965`: the C# clamps to `-num1385` (the HORIZONTAL
            // cap) — a verbatim typo, kept (module docs).
            npc.vy = 0.0 - num1385;
        }
    } else if npc.direction_y == 1 && npc.vy < num1387 {
        npc.vy += num1388;
        if npc.vy < 0.0 - num1387 {
            npc.vy += num1388 * 1.25;
        } else if npc.vy < 0.0 {
            npc.vy -= num1388 * 0.75;
        }
        if npc.vy > num1387 {
            npc.vy = num1387;
        }
    }
    out
}

/// `NPC.FindFrame` case 541 (`NPC.cs:70649-70687`) — one tick, as a pure
/// pair function over `(frame_row, frameCounter)` (the turret
/// precedent). `speed` is `velocity.Length()` (the caller computes it
/// from the live velocity).
pub fn sand_elemental_find_frame(
    frame_row: u32,
    frame_counter: f64,
    ai0: f32,
    speed: f32,
) -> (u32, f64) {
    if ai0 > 0.0 {
        // `:70650-70673`: the attack strip.
        let row = if ai0 < 6.0 {
            4
        } else if ai0 < 105.0 {
            // `(int)(ai0 / 8f % 4f + 5f)` — the f32 modulo then trunc.
            ((ai0 / 8.0) % 4.0 + 5.0) as u32
        } else if ai0 < 114.0 {
            9
        } else if ai0 < 135.0 {
            // `(int)((ai0 - 99f - 15f) / 7f + 10f)`.
            ((ai0 - 99.0 - 15.0) / 7.0 + 10.0) as u32
        } else {
            1
        };
        (row, frame_counter)
    } else {
        // `:70674-70686`: the walk cycle.
        // `:70676-70677`: the C# widens `velocity.Length() * 0.1f` to
        // double and accumulates/compares `frameCounter` (double) with 8.0.
        let mut counter = frame_counter + (speed * 0.1f32) as f64 + 1.0;
        let mut row = frame_row;
        if counter >= 8.0 {
            row += 1;
            counter = 0.0;
        }
        if row >= 4 {
            row = 0;
        }
        (row, counter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// `Main`'s dust statics for the step: a 1920x1080 frame at the origin
    /// (the sibling `npc_ai_style102` test shape) and the full pool budget.
    fn spawn_ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: 6000,
        }
    }

    /// One step on a scratch pool (the dust spawns are side effects the
    /// stream/behaviour witnesses do not inspect).
    fn step(n: &mut Npc, w: &World, p: &Player, rng: &mut UnifiedRandom) -> SandElementalOutcome {
        let mut pool = DustPool::new();
        sand_elemental_step(n, w, p, rng, &mut pool, &spawn_ctx(), &[], &[], &[], 7)
    }

    /// A 300x200 world with a flat sand floor at row 120 (the stray
    /// tests' shape, kind 53 so the sandnado gates pass).
    fn desert() -> World {
        let mut w = World::new("t".into(), 300, 200);
        for x in 0..w.width {
            for y in 120..w.height {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 53, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w
    }

    fn elemental(w: &World) -> Npc {
        // The kind row is unported (d41) — the machine keys on the
        // vanilla type, so the shell rides a stand-in kind with the
        // 541 box/hp pinned through the overrides (the module's
        // constants are the source of truth either way).
        let mut n = Npc::new(NpcKind::Slime, 100.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        n.size_override = Some((SAND_ELEMENTAL.width as f32, SAND_ELEMENTAL.height as f32));
        n.hp = SAND_ELEMENTAL.life_max;
        n.max_hp = SAND_ELEMENTAL.life_max;
        let _ = w;
        n
    }

    fn player_at(x: f32, y: f32) -> Player {
        let w = World::new("t".into(), 300, 200);
        let mut p = Player::spawn(&w);
        p.x = x;
        p.y = y;
        p
    }

    /// The SetDefaults row is verbatim (`NPC.cs:15938-15951`).
    #[test]
    fn w4_c40_the_sand_elemental_defaults_are_verbatim() {
        assert_eq!((SAND_ELEMENTAL.width, SAND_ELEMENTAL.height), (30, 76));
        assert_eq!(SAND_ELEMENTAL.ai_style, 102);
        assert_eq!(SAND_ELEMENTAL.damage, 40);
        assert_eq!(SAND_ELEMENTAL.defense, 30);
        assert_eq!(SAND_ELEMENTAL.life_max, 5000);
        assert_eq!(SAND_ELEMENTAL.hit_sound, (3, 23));
        assert_eq!(SAND_ELEMENTAL.death_sound, (4, 39));
        assert_eq!(SAND_ELEMENTAL.knock_back_resist, 0.05);
        // `:15949` — `value = Item.buyPrice(0, 1, 50)`
        // (`Item.cs:2455-2465`: platinum ×1e6 + gold ×1e4 + silver ×100),
        // so 1 gold + 50 silver = 15000 copper (not 10150).
        assert_eq!(SAND_ELEMENTAL.value, 15000.0); // buyPrice(0,1,50)
        assert_eq!(SAND_ELEMENTAL.rarity, 2);
        assert_eq!(SAND_ELEMENTAL_FRAME_COUNT, 13);
    }

    /// The hp-scaled chase: full life → accel 0.1, cap 2; half life
    /// → accel 0.11, cap 3 (`NPC.cs:40617-40619`); the kb zero is strict
    /// (`< 0.5`); the rotation/sprite writes (`:40611-40613`).
    #[test]
    fn w4_c40_the_chase_scales_with_missing_life() {
        let w = desert();
        let p = player_at(200.0 * 16.0, 100.0 * 16.0);
        let mut rng = UnifiedRandom::new(1);
        // Full life: one tick from vx=0 adds the base accel 0.1.
        let mut n = elemental(&w);
        n.ai[0] = -300.0; // the cooldown — no attack cycle
        n.vx = 0.0;
        n.facing = 1;
        let _ = step(&mut n, &w, &p, &mut rng);
        assert!((n.vx - 0.1).abs() < 1e-6, "full life accel 0.1, got {}", n.vx);
        assert_eq!(n.kb_resist_override, None);
        // The cap holds at the base speed 2.0 (0.1 × 20 ticks, then clamped).
        for _ in 0..19 {
            let _ = step(&mut n, &w, &p, &mut rng);
        }
        assert!((n.vx - 2.0).abs() < 1e-6, "full life cap 2.0, got {}", n.vx);
        // Half life: accel 0.1 + 0.5 × 0.02 = 0.11, cap 2 + 0.5 × 2 = 3.0;
        // the kb zero is STRICT (`num1471 < 0.5`), so exactly half keeps it.
        let mut n = elemental(&w);
        n.ai[0] = -300.0;
        n.hp = n.max_hp / 2;
        n.vx = 0.0;
        n.facing = 1;
        let _ = step(&mut n, &w, &p, &mut rng);
        assert!((n.vx - 0.11).abs() < 1e-6, "half life accel 0.11, got {}", n.vx);
        assert_eq!(n.kb_resist_override, None, "num1471 < 0.5 is strict");
        for _ in 0..29 {
            let _ = step(&mut n, &w, &p, &mut rng);
        }
        assert!((n.vx - 3.0).abs() < 1e-6, "half life cap 3.0, got {}", n.vx);
        // Below half life the kb override zeroes.
        n.hp = n.max_hp / 2 - 1;
        // `:40611` — rotation = velocity.X * 0.04 runs at the TOP of the
        // step, from the PRE-step velocity (the movement lands after it).
        let vx_before = n.vx;
        let _ = step(&mut n, &w, &p, &mut rng);
        assert_eq!(n.kb_resist_override, Some(0.0));
        assert_eq!(n.rotation, vx_before * 0.04);
    }

    /// The attack cycle: ai[0]==0 arms to 1; the positive counter
    /// increments; at 135 it resets to −300; the negative counter
    /// climbs to 0. The arm-tick damps ×0.96 and returns early.
    #[test]
    fn w4_c40_the_attack_cycle_counters() {
        let w = desert();
        let p = player_at(200.0 * 16.0, 100.0 * 16.0);
        let mut n = elemental(&w);
        let mut rng = UnifiedRandom::new(1);
        // ai[0] == 0 → 1 + the damp.
        n.ai[0] = 0.0;
        n.vx = 10.0;
        n.vy = 5.0;
        let _ = step(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[0], 1.0);
        assert!(n.net_update);
        assert_eq!(n.vx, 10.0 * 0.96);
        assert_eq!(n.vy, 5.0 * 0.96);
        // The positive counter increments (ai[0]=1 → 2).
        let _ = step(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[0], 2.0);
        // At 134 → 135 → −300.
        n.ai[0] = 134.0;
        let _ = step(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[0], -300.0);
        // The negative climb: −300 → −299.
        let _ = step(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[0], -299.0);
        // −1 → 0 (the Min clamp) and the SAME tick's `:40754-40759` arm
        // lifts it straight to 1 (the arm is a sibling of the `>0` block,
        // not a next-tick step).
        n.ai[0] = -1.0;
        let _ = step(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[0], 1.0);
    }

    /// The ai[0]==54 volley's SHAPE: at most 3 spawns, columns ≥10 tiles
    /// apart, every spawn on the C#'s (col*16, row*16) grid. (The exact
    /// stream replay is the foot-dust witness's job — the volley's draw
    /// count depends on the span-gate hits, which the shape pins cover.)
    #[test]
    fn w4_c40_the_sandnado_volley_shape() {
        let w = desert();
        // The target in the open air above the sand (row 100) — the
        // span gate passes on the flat floor.
        let p = player_at(150.0 * 16.0, 100.0 * 16.0);
        let mut n = elemental(&w);
        n.x = 140.0 * 16.0;
        n.y = 100.0 * 16.0;
        n.ai[0] = 53.0; // increments to 54 this tick
        let mut rng = UnifiedRandom::new(42);
        let out = step(&mut n, &w, &p, &mut rng);
        // The flat floor accepts every non-duplicate column, so the scan
        // always fills its three picks (the old `<= 3` passed vacuously).
        assert_eq!(out.sandnados.len(), 3, "three picks on the flat floor");
        for i in 0..out.sandnados.len() {
            for j in i + 1..out.sandnados.len() {
                let dx = (out.sandnados[i].x - out.sandnados[j].x).abs();
                assert!(dx >= 10.0 * 16.0, "the picks are ≥10 tiles apart");
            }
        }
        // Every spawn sits on the C#'s (col*16, row*16) grid.
        for s in &out.sandnados {
            assert_eq!(s.x % 16.0, 0.0);
            assert_eq!(s.y % 16.0, 0.0);
        }
    }

    /// The out-of-range abort: the player beyond 900 px at ai[0]==54
    /// sets −200, no volley, no column draws.
    #[test]
    fn w4_c40_the_volley_aborts_out_of_range() {
        let w = desert();
        let p = player_at(290.0 * 16.0, 100.0 * 16.0); // ~150 tiles away
        let mut n = elemental(&w);
        n.x = 100.0 * 16.0;
        n.y = 100.0 * 16.0;
        n.ai[0] = 53.0;
        let mut rng = UnifiedRandom::new(7);
        let out = step(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[0], -200.0);
        assert!(out.sandnados.is_empty());
    }

    /// The stuck window's DEAD thresholds (a C# finding): `:40647`
    /// zeroes `localAI[2]` EVERY tick inside the 541 block, so the
    /// window check (`:40766-40816`) only ever increments 0→1 — the
    /// 30-tick ceiling-jump (`flag110`) and the 60-tick mirror are
    /// unreachable for 541 (they serve the generic aiStyle-102 shape,
    /// which has no other user). The port keeps the arms verbatim; this
    /// witness pins the counter cap and the re-anchor.
    #[test]
    fn w4_c40_the_stuck_counter_is_capped_by_the_head_zero() {
        let w = desert();
        let p = player_at(200.0 * 16.0, 100.0 * 16.0);
        let mut n = elemental(&w);
        n.ai[0] = -300.0;
        n.local_ai[0] = n.x;
        n.local_ai[1] = n.y;
        n.local_ai[2] = 59.0; // would mirror at 60 — but the head zeroes
        n.facing = 1;
        n.vx = 3.0;
        let mut rng = UnifiedRandom::new(1);
        let _ = step(&mut n, &w, &p, &mut rng);
        // The :40647 zero precedes the window; inside the latch the
        // counter increments 0→1, never reaching 30/60.
        assert_eq!(n.local_ai[2], 1.0, "the head zero caps the counter at 1");
        assert_eq!(
            n.target_set_frame, 7,
            "TargetClosest stamps Main.EverLastingTicker (NPC.cs:78736)"
        );
        assert_eq!(n.facing, 1, "no mirror — the 60-arm is dead for 541");
        assert_eq!(n.vx, 3.0, "the velocity is not mirrored");
        // Outside the latch: the re-anchor zeroes and re-latches.
        n.local_ai[0] = n.x + 1000.0;
        n.local_ai[2] = 5.0;
        let _ = step(&mut n, &w, &p, &mut rng);
        assert_eq!(n.local_ai[2], 0.0);
        assert_eq!(n.local_ai[0], n.x, "the latch re-anchors");
    }

    /// FindFrame: the attack strip's rows and the walk cycle's wrap.
    #[test]
    fn w4_c40_the_find_frame_strips() {
        // The attack strip (ai0 > 0).
        assert_eq!(sand_elemental_find_frame(0, 0.0, 1.0, 0.0).0, 4);
        assert_eq!(sand_elemental_find_frame(0, 0.0, 5.9, 0.0).0, 4);
        // ai0=8: 8/8%4+5 = 1+5 = 6.
        assert_eq!(sand_elemental_find_frame(0, 0.0, 8.0, 0.0).0, 6);
        // ai0=40: 40/8%4+5 = 5%4+5 = 1+5 = 6.
        assert_eq!(sand_elemental_find_frame(0, 0.0, 40.0, 0.0).0, 6);
        // ai0=105..113 → row 9.
        assert_eq!(sand_elemental_find_frame(0, 0.0, 110.0, 0.0).0, 9);
        // ai0=120: (120-114)/7+10 = 6/7+10 = 10.
        assert_eq!(sand_elemental_find_frame(0, 0.0, 120.0, 0.0).0, 10);
        // ai0=135+ → row 1.
        assert_eq!(sand_elemental_find_frame(0, 0.0, 135.0, 0.0).0, 1);
        // The walk cycle: counter += speed*0.1 + 1; at >=8 advance+reset.
        let (row, counter) = sand_elemental_find_frame(0, 7.5, 0.0, 0.0);
        assert_eq!(row, 1);
        assert_eq!(counter, 0.0);
        // The wrap at row 4.
        let (row, _) = sand_elemental_find_frame(3, 7.5, 0.0, 0.0);
        assert_eq!(row, 0);
        // Below 8: the counter accrues, the row holds.
        let (row, counter) = sand_elemental_find_frame(2, 3.0, 0.0, 10.0);
        assert_eq!(row, 2);
        assert_eq!(counter, 3.0f64 + (10.0f32 * 0.1) as f64 + 1.0);
    }

    /// The foot-dust draws, in the C# order: per iteration `Next(2)`; on a
    /// hit `Dust.NewDust(Bottom, 0, 0, 268)` and ITS OWN default-block rolls
    /// (`Dust.cs:177-193`), then two `NextFloat` (+ iteration 1's two
    /// `NextDouble`). a04-s042-3: the spawn is IN-STEP, so the six pool
    /// rolls sit between the gate and the lerps.
    #[test]
    fn w4_c40_the_foot_dust_draws_in_order() {
        let w = desert();
        let p = player_at(200.0 * 16.0, 100.0 * 16.0);
        let mut n = elemental(&w);
        n.ai[0] = -300.0;
        // `Dust.cs:177-193` with `Width = Height = 0` → `num2 = num3 = 5`:
        // the six rolls `Dust.NewDust` makes before the caller touches the
        // body (no pressure band on an empty pool, no child-safety gate).
        fn default_block(r: &mut UnifiedRandom) {
            let _ = r.next_max(1); // Next(num2 - 4)
            let _ = r.next_max(1); // Next(num3 - 4)
            let _ = r.next_range(-20, 21); // velocity.X
            let _ = r.next_range(-20, 21); // velocity.Y
            let _ = r.next_max(3); // frame.Y
            let _ = r.next_range(-20, 21); // scale
        }
        // A seed whose two Next(2) gates both hit (the maximal-draw path).
        // The second gate comes AFTER the first hit's NewDust and its floats
        // — the finder must replay `:40632-40643` in order, not just draw
        // twice: the gate (`:40632`), then `Dust.NewDust`'s own six rolls
        // (`:40634` → `Dust.cs:177-193`), then the two lerp `NextFloat`s
        // (`:40635`), and only THEN the iteration-1 gate (`:40632`). Both
        // gates must be tested — the old predicate only checked the last.
        let seed = (1..=200u64)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s as i32);
                if r.next_max(2) == 0 {
                    return false;
                }
                default_block(&mut r);
                let _ = r.next_float();
                let _ = r.next_float();
                r.next_max(2) != 0
            })
            .unwrap();
        let mut rng = UnifiedRandom::new(seed as i32);
        // The NPC's `Bottom` sits at (1615, 1676), off the default 1920x1080
        // frame — offset the camera so `Dust.NewDust`'s cull passes.
        let ctx = SpawnCtx {
            screen_position: Vec2::new(1000.0, 1200.0),
            ..spawn_ctx()
        };
        let mut pool = DustPool::new();
        let _ = sand_elemental_step(&mut n, &w, &p, &mut rng, &mut pool, &ctx, &[], &[], &[], 7);
        // Both gate hits spawned a type-268 body in-step.
        let spawned: Vec<usize> = (0..pool.slots().len())
            .filter(|&i| pool.slots()[i].active && pool.slots()[i].dust_type == 268)
            .collect();
        assert_eq!(spawned.len(), 2, "both gates hit");
        for &i in &spawned {
            let d = &pool.slots()[i];
            assert_eq!(d.scale, 0.8, "`:40641`");
            assert_eq!(d.color, Color::new(155, 75, 33, 178), "`:40640` + `:40628`");
        }
        // The reference stream: Next(2), NewDust's six rolls, NextFloat×2,
        // Next(2), NewDust's six rolls, NextFloat×2, NextDouble×2.
        let mut r#ref = UnifiedRandom::new(seed as i32);
        let _ = r#ref.next_max(2);
        default_block(&mut r#ref);
        let _ = r#ref.next_float();
        let _ = r#ref.next_float();
        let _ = r#ref.next_max(2);
        default_block(&mut r#ref);
        let _ = r#ref.next_float();
        let _ = r#ref.next_float();
        let _ = r#ref.next_double();
        let _ = r#ref.next_double();
        assert_eq!(rng.peek(), r#ref.peek(), "the C# draw order");
    }

    /// a02-0116 / `NPC.cs:40711-40719`: the trail list is rebuilt from the
    /// live `Main.projectile[0..1000]` scan AFTER the volley, so pre-existing
    /// 658s and the fresh marks interleave by ascending slot. The step used
    /// to append the volley after the caller's snapshot; it now takes the
    /// pre-existing slot indices (`sandnado_slots`) and the fresh marks'
    /// first-free slots (`free_slots`) and sorts by slot, like the live
    /// `npc_ai_style102::style102_step` (a09-040).
    #[test]
    fn a02_0116_sand_elemental_trail_merges_by_slot() {
        let w = desert();
        let p = player_at(150.0 * 16.0, 100.0 * 16.0);
        // The camera covers the mouth at (2255±50, 1632) so the trail
        // `Dust.NewDust` calls pass the off-screen cull and write positions.
        let ctx = SpawnCtx {
            screen_position: Vec2::new(1000.0, 1200.0),
            ..spawn_ctx()
        };
        fn trail_positions(
            w: &World,
            p: &Player,
            ctx: &SpawnCtx,
            ai0: f32,
            centers: &[(f32, f32)],
            slots: &[u32],
            free_slots: &[u32],
        ) -> Vec<(f32, f32)> {
            let mut n = elemental(w);
            n.x = 140.0 * 16.0;
            n.y = 100.0 * 16.0;
            n.facing = 1;
            n.vx = 0.0;
            n.vy = 0.0;
            n.ai[0] = ai0;
            let mut rng = UnifiedRandom::new(42);
            let mut pool = DustPool::new();
            let _ = sand_elemental_step(
                &mut n, w, p, &mut rng, &mut pool, ctx, centers, slots, free_slots, 7,
            );
            (0..pool.slots().len())
                .filter(|&i| pool.slots()[i].active && pool.slots()[i].dust_type == 269)
                .map(|i| {
                    let d = &pool.slots()[i];
                    (d.position.x, d.position.y)
                })
                .collect()
        }
        // Pre-existing marks only (ai[0] = 54 → 55, no volley this tick):
        // the slot order, not the caller's input order, picks the arcs.
        let c1 = (2280.0f32, 1690.0f32);
        let c2 = (2350.0f32, 1700.0f32);
        let sorted = trail_positions(&w, &p, &ctx, 54.0, &[c1, c2], &[10, 2], &[]);
        let swapped = trail_positions(&w, &p, &ctx, 54.0, &[c2, c1], &[2, 10], &[]);
        let ascending = trail_positions(&w, &p, &ctx, 54.0, &[c1, c2], &[2, 10], &[]);
        assert!(!sorted.is_empty(), "the trail dusts spawned");
        assert_eq!(sorted, swapped, "slot 2 precedes slot 10 regardless of input order");
        assert_ne!(sorted, ascending, "the input order is not the slot order");
        // Volley tick (ai[0] = 53 → 54, t = 0): the fresh marks take the
        // first FREE slots and precede a pre-existing mark in a higher
        // slot (0,1,2 before 50); with the pre-existing mark in slot 0 and
        // the fresh marks in 1,2,3 (or 50,51,52) the pre-existing mark is
        // first. Missing slot data falls back to `u32::MAX` → the
        // pre-existing mark first, then the volley (snapshot-then-new).
        let pre = (2100.0f32, 1650.0f32);
        let fresh_first = trail_positions(&w, &p, &ctx, 53.0, &[pre], &[50], &[0, 1, 2]);
        let pre_first = trail_positions(&w, &p, &ctx, 53.0, &[pre], &[0], &[1, 2, 3]);
        let pre_high = trail_positions(&w, &p, &ctx, 53.0, &[pre], &[0], &[50, 51, 52]);
        let fallback = trail_positions(&w, &p, &ctx, 53.0, &[pre], &[], &[]);
        assert!(!fresh_first.is_empty(), "the volley trail dusts spawned");
        assert_eq!(pre_first, pre_high, "the fresh marks after slot 0");
        assert_ne!(
            fresh_first, pre_first,
            "the fresh marks in slots 0,1,2 precede the pre-existing slot 50"
        );
        assert_eq!(fallback, pre_first, "missing slot data keeps the volley last");
    }
}
