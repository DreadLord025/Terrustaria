//! S1-P-i42 — the torch/glowstick/flare LIGHT-ITEM projectile family:
//! the aiStyle-14 glowsticks (50/53/473/515/870/1089) and the aiStyle-33
//! flares (163/310/1008-1011), plus the fairy glowstick's aiStyle-170 hover.
//!
//! Census verdicts (the C# the port now matches):
//!
//! * **aiStyle 14** (`AI()`'s `else if (this.aiStyle == 14)`,
//!   `Projectile.cs:25063-25566`): the thrown-light flight. The generic
//!   default tail (`:25389-25404`) is the 5-tick gravity delay
//!   (`ai[0]++`, clamp 5, `velocity.Y += 0.2f`, the `×0.97` ground friction
//!   with the ±0.01 snap) + `rotation += velocity.X * 0.1f`; the ±16 Y clamp
//!   closes the branch (`:25562-25565`). The per-type heads:
//!   - 870 flips `aiStyle = 170` once `ai[1] > 0` (`:25065-25068`);
//!   - 473's spelunker spot helper (`:25069-25081`) — the 10-tick
//!     `localAI[0]` counter is kept, the `SpelunkerProjectileHelper` call
//!     runs behind the netMode gate with the dispatch's [`SpelunkerSpot`]
//!     (the aiStyle-14 arm passes the pool helper + player/screen snapshot);
//!   - 53's stick scan (`:25150-25201`): the box-vs-solid overlap zeroes X
//!     and pins `velocity.Y = -0.2f` (the hover), the `BreaksFromToyBreaker`
//!     kill on a `BreaksToys` tile (740, the rainbow boulder) included.
//! * **The bounce** lives in `HandleMovement`'s blocked-move chain, NOT the
//!   AI. The outer type/style chain (`:18414-18651`) is checked before the
//!   aiStyle chain: 515 rides the 515-517 arm (`:18496-18506`, both axes `×-0.9`
//!   gated `|last| > 1`). Inside the aiStyle-14 arm (`:19646-19766`): 870's
//!   pre-flip (`:19683-19690`, the full `-lastVelocity` + `ai[1] = 1`), 50
//!   (`:19691-19701`, X `×-0.2`, Y `×-0.2` only when `lastVelocity.Y > 1.5`),
//!   `type >= 1089` (`:19702-19722`, the `×0.99` reverse with the <1 snap to
//!   ±1 / −1), and the generic tail (`:19745-19765`, X `×-0.5`, Y `×-0.5`
//!   only when `lastVelocity.Y > 1`) which takes the spelunker (473). Once
//!   the fairy flips to aiStyle 170, the later `type == 870` arm
//!   (`:19807-19817`) takes its blocked moves (X `×-0.2`, Y `×-0.2` when
//!   `lastVelocity.Y > 0`). [`light_bounce`] ports those arms; the movement
//!   half ([`light_movement`]) runs the dry `TileCollision` + the blocked-move
//!   `Next(3)` roll (`:17964`) + the bounce + `UpdatePosition`'s integrate.
//! * **aiStyle 33** (`AI()`'s `else if (this.aiStyle == 33)`,
//!   `Projectile.cs:27364-27457`): the flare. The alpha −50 fade
//!   (`:27366-27373`), the aim-normalized-to-4 dust vector
//!   (`:27374-27384`), the `alpha < 70` dust trail (`:27385-27423` — the
//!   per-type dust ids 127/187/169/75/66/310, the 1010 rainbow hsl), the
//!   flight/stick state machine (`:27424-27451` — `localAI[0] == 0` snapshots
//!   the velocity into `ai[0]/ai[1]` and counts `localAI[1]` to 30 then adds
//!   `+0.09f` gravity; stuck, a `SolidCollision` miss un-sticks, the damage
//!   zeroes), the ±16 Y clamp and the `atan2(ai[1], ai[0]) + 1.57f` rotation
//!   (`:27452-27456`). The stick itself is `HandleMovement`'s aiStyle-33
//!   block (`:18636-18651`): wet → `position += lastVelocity / 2`, dry →
//!   `+= lastVelocity`, `velocity *= 0`, `localAI[0] = 1`.
//! * **aiStyle 170** (`AI_170_FairyGlowstick`, `Projectile.cs:46478-46534`):
//!   the fairy's post-bounce hover — the Item28 one-shot + X-zero
//!   (`:46486-46491`), the 4-frame animation (`:46492-46501`), the 10-tick
//!   solid-tile repulsion field (`:46502-46526`, the edge cells non-solid via
//!   `WorldGen.SolidTile`'s try/catch), the `×0.95` drag and the
//!   <1 snap-to-zero (`:46527-46533`).
//!
//! RNG by construction (ANALYSIS "The light-item projectile family"):
//! - The AI arms draw ZERO `Main.rand` on the UNWIRED path (the dust spawns
//!   are skipped — the pool has no dust layer, the frostmoon/ai026 precedent;
//!   the flare trail's `Dust.NewDust` internal rolls go with them). With a
//!   [`SpelunkerSpot`] attached (W4-g78, research/77 §1) the 473 head's
//!   counter-wrap and the 1008 stuck arm draw the helper's `Next(4)` per
//!   newly-checked spelunkable tile on the caller's UpdateProjectiles
//!   stream — the `_tilesChecked.Add && Next(4)` short-circuit rolls
//!   NOTHING for a repeat tile.
//! - The movement's blocked-move prologue consumes exactly ONE `Next(3)`
//!   (`:17964`, the FIRST operand of the `&&` — the ai026_c precedent): C#'s
//!   left-to-right evaluation rolls it on EVERY blocked move even when the
//!   trailing gates (`owner == myPlayer && CanCutTiles() && (friendly ||
//!   hostile) && damage > 0`) fail — the glowsticks' damage −1 skips only
//!   the cut BODY (`:17965-18001`), never the roll. The flares (damage 2)
//!   pass the gates too. The cut bodies skip with the unported layer. Before
//!   the roll the `:17922-17925` toy-breaker kill (`BreaksFromToyBreaker`
//!   + tile 740, `TileID.Sets.BreaksToys`) fires and does not return — the
//!   dead slot still spends the draw and the bounce. The
//!   fairy's post-flip movement folds the same draw (the aiStyle-170 arm
//!   keeps `tileCollide`, so its blocked moves roll too).
//! - The flare's `StatusNPC` OnFire roll (`Next(3)`, `:11680`) is a HIT-time
//!   draw wired in `projectile.rs::damage_pve` (the whip-debuff site).
//!
//! CODE-ONLY MODE (S1-P-i42): the witness tests at the bottom are WRITTEN NOT
//! RUN (no compiler invoked on this branch); verified by re-reading the cited
//! C# blocks and hand arithmetic.
//!
//! Deliberate skips (ANALYSIS): dust (the flare trail + the fairy's), sound
//! (the fairy's Item28 `:46488`), `netUpdate`,
//! the inner `SlopeCollision` passes (`correctSlopeCollision` is false for
//! these kinds but the port's `tile_collision` already resolves the ground
//! ramps the throw lands on — the slope refinement is the recorded stand-in
//! gap, the `pirate_movement` precedent).
//! The wet movement half is ported (S1-P-i57): [`light_movement`] integrates
//! `wet_velocity` (`:20439-20446`, the `:17612-17655` post-collision factor),
//! and [`flare_movement`]'s stuck branch halves `lastVelocity` when wet
//! (`:18640-18643`) and adds the drag step (`:20439-20445`).

use glam::Vec2;
use tr_core::World;

use crate::projectile::{
    safe_normalize, Projectile, BLUE_FLARE, BOUNCY_GLOWSTICK, CURSED_FLARE, FAIRY_GLOWSTICK,
    FLARE, GLOWSTICK, RAINBOW_FLARE, RAINBOW_GLOWSTICK, SHIMMER_FLARE, SPELUNKER_FLARE,
    SPELUNKER_GLOWSTICK, STICKY_GLOWSTICK,
};

/// The aiStyle-14 glowstick kinds this module owns (the bounce + flight).
pub(crate) const GLOWSTICK_KINDS: [u16; 6] = [
    GLOWSTICK,
    STICKY_GLOWSTICK,
    SPELUNKER_GLOWSTICK,
    BOUNCY_GLOWSTICK,
    FAIRY_GLOWSTICK,
    RAINBOW_GLOWSTICK,
];

/// The aiStyle-33 flare kinds.
pub(crate) const FLARE_KINDS: [u16; 6] = [
    FLARE,
    BLUE_FLARE,
    SPELUNKER_FLARE,
    CURSED_FLARE,
    RAINBOW_FLARE,
    SHIMMER_FLARE,
];

/// The effective C# `aiStyle` a generic style-keyed pass must read.
///
/// The fairy glowstick's `aiStyle = 170` flip (`Projectile.cs:25065-25068`)
/// is latched in `local_ai[2]` while the row keeps aiStyle 14 for the pool's
/// style dispatch (the C# mutates `aiStyle` itself):
/// `if (type == 870 && this.ai[1] > 0f) { aiStyle = 170; }`. Once flipped,
/// generic aiStyle-keyed code such as `Projectile.Shimmer()` must see 170 —
/// C#'s `else if (aiStyle == 14 || aiStyle == 16)` arm (`:22633-22640`:
/// `if (timeLeft > 3000) timeLeft -= 60; velocity.Y -= 0.5f;`) no longer
/// matches the fairy. The live `Projectile::shimmer` in `projectile.rs`
/// reads the style through this helper.
pub(crate) fn effective_ai_style(p: &Projectile) -> u8 {
    if p.kind == FAIRY_GLOWSTICK && p.local_ai[2] > 0.0 {
        170
    } else {
        crate::projectile::proj_data(p.kind).map_or(255, |d| d.ai_style)
    }
}

/// The aiStyle-14 flight tail (`Projectile.cs:25389-25404` + the ±16 clamp
/// `:25562-25565`): the 5-tick gravity delay, the ground friction with the
/// ±0.01 snap, the `rotation += velocity.X * 0.1f`. The per-type heads run
/// before it ([`glowstick_head`]); the bounce + integrate are
/// [`light_movement`]'s (the C# runs them in `HandleMovement`, after the AI).
fn glowstick_flight(p: &mut Projectile) {
    // `:25389-25404` — the generic default arm (none of 50/53/473/515/870/
    // 1089 matches the 261/277/378/483/538 per-type tails above it).
    p.ai[0] += 1.0;
    if p.ai[0] > 5.0 {
        p.ai[0] = 5.0;
        if p.vel.y == 0.0 && p.vel.x != 0.0 {
            p.vel.x *= 0.97;
            // `:25396` — `(double)velocity.X > -0.01 && < 0.01`.
            if p.vel.x > -0.01 && p.vel.x < 0.01 {
                p.vel.x = 0.0;
            }
        }
        p.vel.y += 0.2;
    }
    // `:25404` — `rotation += velocity.X * 0.1f`.
    p.rot += p.vel.x * 0.1;
    // `:25562-25565` — the branch's closing Y clamp.
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
}

/// The aiStyle-14 per-type heads (`Projectile.cs:25065-25201`): the fairy's
/// style flip, the spelunker counter, the sticky stick scan.
///
/// The fairy's flip (`:25065-25068`) is observed on the tick AFTER the bounce
/// set `ai[1] = 1` (HandleMovement runs after AI()). On the flip tick the C#
/// sets `aiStyle = 170` but stays INSIDE the already-entered aiStyle-14 arm —
/// the 14 tail still runs (`:25389-25404`); the 170 hover arm
/// (`:37256-37259`) is a separate `else if` first reached NEXT tick. The port
/// models the persistent style in `local_ai[2]` (a spare slot — the C# 870
/// never reads localAI[2]; the row keeps aiStyle 14 for the dispatch).
fn glowstick_head(p: &mut Projectile, world: &World) {
    glowstick_head_inner(p, world, None, &mut NoSpelunkerRng);
}

/// The W4-g78 spelunker attach context (research/77 §1): the pool-owned
/// helper + the per-tick player/screen snapshot + the dust-request sink.
/// `net_mode_ok` is the C# `Main.netMode != 2` gate (`Projectile.cs:25069` /
/// `:27442`) — the WHOLE 473 counter block (not just the helper call) is
/// server-skipped in C#; the `None` path keeps the S1-P-i42 unconditional
/// counter (the legacy/unit-test form).
pub(crate) struct SpelunkerSpot<'a> {
    pub helper: &'a mut crate::spelunker_helper::SpelunkerProjectileHelper,
    pub player_center: Option<Vec2>,
    pub screen_width: f32,
    pub net_mode_ok: bool,
    /// A10-0005: the pass's dust pool + `SpawnCtx` — the helper spawns the
    /// 204 dust inline through `DustPool::new_dust_direct` (the C#
    /// `Dust.NewDustDirect` guard/cull/pressure-band chain, `Dust.cs:76-200`).
    pub dust: &'a mut tr_core::particles::DustPool,
    pub dust_ctx: &'a tr_core::particles::SpawnCtx,
}

/// The `None`-attach head draws NOTHING through the helper (the 473 arm's
/// counter is RNG-free), so the legacy path needs no stream — this zero
/// type stands in without touching the callers' signatures.
struct NoSpelunkerRng;
impl tr_core::loot::DropRng for NoSpelunkerRng {
    fn next_range(&mut self, _: i32, _: i32) -> i32 {
        unreachable!("the unwired head draws no helper rolls")
    }
    fn next_float(&mut self) -> f32 {
        unreachable!("the unwired head draws no helper rolls")
    }
}

fn glowstick_head_inner(
    p: &mut Projectile,
    world: &World,
    mut spot: Option<SpelunkerSpot<'_>>,
    rng: &mut dyn tr_core::loot::DropRng,
) {
    // `:25065-25068` — 870: `ai[1] > 0` flips the style to 170. The bounce
    // that SETS `ai[1] = 1` runs in HandleMovement AFTER the AI, so the flip
    // is observed on the NEXT tick's head — exactly the C#'s order.
    if p.kind == FAIRY_GLOWSTICK && p.ai[1] > 0.0 && p.local_ai[2] == 0.0 {
        p.local_ai[2] = 1.0;
        // NOT an early return: the flip tick still runs the 14 tail below
        // (and the 14 per-type heads — none of 473/53 matches 870 anyway).
    }
    // `:25069-25081` — 473: the 10-tick spelunker counter. W4-g78 wiring:
    // with a `SpelunkerSpot` attached the counter-wrap runs the C# distance
    // gate + `AddSpotToCheck` (the helper's Next(4) draws ride the caller's
    // UpdateProjectiles stream); the C# `Main.netMode != 2` gate wraps the
    // WHOLE block (`:25069`). The `None` path keeps the S1-P-i42
    // unconditional counter (the legacy/unit-test form; the live dispatch
    // passes `Some(SpelunkerSpot { … })`).
    if p.kind == SPELUNKER_GLOWSTICK && spot.as_ref().is_none_or(|s| s.net_mode_ok) {
        p.local_ai[0] += 1.0;
        if p.local_ai[0] >= 10.0 {
            p.local_ai[0] = 0.0;
            if let Some(s) = spot.as_mut() {
                let (cx, cy) = p.center();
                let center = Vec2::new(cx, cy);
                if crate::spelunker_helper::SpelunkerProjectileHelper::spot_in_range(
                    center,
                    s.player_center,
                    s.screen_width,
                ) {
                    s.helper.add_spot_to_check(world, center, rng, &mut *s.dust, s.dust_ctx);
                }
            }
        }
    }
    // `:25150-25201` — 53: the stick scan. The box (`position`, 6x6) against
    // every solid non-solidTop tile in the ±1/+2 cell window; an overlap
    // zeroes X and pins `velocity.Y = -0.2f` (the hover). The
    // `BreaksFromToyBreaker[53]` kill on a `BreaksToys` tile (740) is kept.
    if p.kind == STICKY_GLOWSTICK {
        let x0 = ((p.pos.x / 16.0) as i32 - 1).max(0);
        let x1 = (((p.pos.x + p.w) / 16.0) as i32 + 2).min(world.width);
        let y0 = ((p.pos.y / 16.0) as i32 - 1).max(0);
        let y1 = (((p.pos.y + p.h) / 16.0) as i32 + 2).min(world.height);
        for ty in y0..y1 {
            for tx in x0..x1 {
                let Some(t) = world.tile(tx, ty) else {
                    continue;
                };
                // `:25180` — `!nactive() || !tileSolid || tileSolidTop` skip.
                if !tr_core::tileobject::nactive(t)
                    || !tr_core::tiledata::TILE_SOLID.has(t.kind)
                    || tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
                {
                    continue;
                }
                let rx = tx as f32 * 16.0;
                let ry = ty as f32 * 16.0;
                // `:25186` — the box overlap.
                if p.pos.x + p.w > rx
                    && p.pos.x < rx + 16.0
                    && p.pos.y + p.h > ry
                    && p.pos.y < ry + 16.0
                {
                    p.vel.x = 0.0;
                    p.vel.y = -0.2;
                    // `:25190-25193` — `BreaksFromToyBreaker[53]` (true,
                    // `ProjectileID.cs:189`) && `BreaksToys[tile.type]` (740,
                    // `TileID.cs:479`) → Kill.
                    if t.kind == 740 {
                        // `Kill()` does not return: latch the death and let
                        // the scan / aiStyle-14 tail / movement finish.
                        p.kill_time_left = p.time_left;
                        p.active = false;
                        p.time_left = 0;
                    }
                }
            }
        }
    }
}

/// One glowstick tick: the head, the flight (or the fairy hover once the
/// style flip has been OBSERVED — the flip tick itself still flies, the C#'s
/// aiStyle-14 arm body), then the movement ([`light_movement`]). The C# order
/// is AI() → HandleMovement(); the port folds both here so the dispatch arm
/// is a single call (the frostmoon precedent).
pub(crate) fn glowstick_step(p: &mut Projectile, world: &World, rng: &mut dyn tr_core::loot::DropRng) {
    glowstick_step_with_spot(p, world, rng, None);
}

/// The W4-g78 attach form (research/77 §1.1): the same tick with the
/// pool-owned spelunker helper threaded to the 473 head. The dispatch
/// swap (`projectile.rs`'s aiStyle-14 arm passes `Some(SpelunkerSpot { … })`
/// from the pool fields the pass head fills) is the contested hunk — this
/// variant is the landing target, compiled + witnessed here.
pub(crate) fn glowstick_step_with_spot(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn tr_core::loot::DropRng,
    spot: Option<SpelunkerSpot<'_>>,
) {
    glowstick_step_inner(p, world, rng, spot, 0);
}

/// The owner-aware attach form: `local_owner` is `Main.myPlayer` (the
/// pool's `app.local_id`), read by the `SwitchTiles` owner gate
/// (`:17803`/`:19879`).
pub(crate) fn glowstick_step_with_spot_owner(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn tr_core::loot::DropRng,
    spot: Option<SpelunkerSpot<'_>>,
    local_owner: u8,
) {
    glowstick_step_inner(p, world, rng, spot, local_owner);
}

fn glowstick_step_inner(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn tr_core::loot::DropRng,
    spot: Option<SpelunkerSpot<'_>>,
    local_owner: u8,
) {
    // `:16775` — the pre-AI `wetVelocity` capture (`Vector2 wetVelocity =
    // velocity;` before `AI()`).
    let pre_ai_vel = p.vel;
    // The flip is observed at the head; the tick it happens on still runs
    // the 14 tail (the C# stays inside the entered arm).
    let flipped_this_tick =
        p.kind == FAIRY_GLOWSTICK && p.ai[1] > 0.0 && p.local_ai[2] == 0.0;
    glowstick_head_inner(p, world, spot, rng);
    if !p.active {
        // A04-0079 / `Projectile.cs:19869-19873, 20460-20467` — the
        // BreaksFromToyBreaker kill in AI() still runs HandleMovement /
        // UpdatePosition on the death tick (`if (!active) return;` sits
        // after `:19878`); the sticky 53 (tileCollide=false) integrates the
        // pre-AI wetVelocity capture (or the head's (0,-0.2) velocity).
        // C0901: the tile-740 Kill inside the sticky scan is also followed
        // by the generic aiStyle-14 flight tail before HandleMovement.
        if p.kind == STICKY_GLOWSTICK {
            glowstick_flight(p);
        }
        light_movement_pre(p, world, rng, pre_ai_vel, local_owner);
        return;
    }
    if p.kind == FAIRY_GLOWSTICK && p.local_ai[2] > 0.0 && !flipped_this_tick {
        // aiStyle 170 (`:36643-36645` → `AI_170_FairyGlowstick`) — the hover.
        fairy_glowstick_hover(p, world);
    } else {
        glowstick_flight(p);
    }
    light_movement_pre(p, world, rng, pre_ai_vel, local_owner);
}

/// `HandleMovement` for the glowsticks (`Projectile.cs:17469-19985`): the
/// `TileCollision` (the >16 px/tick hoik step loop else the single pass),
/// the slope pass (`SlopeCollision`), the blocked-move `Next(3)` roll + the
/// per-type bounce, the `UpdatePosition` integrate and the `SwitchTiles`
/// (objType 4) passes. The sticky (53) has `tileCollide = false` (`:1364`) —
/// it skips the tile pass but still integrates `wet ? pre-AI wetVelocity :
/// velocity` (`:20460-20467`) and runs the `:19879` tail switch scan.
#[allow(dead_code)] // direct-call witnesses; production passes the pre-AI capture via `light_movement_pre`
fn light_movement(p: &mut Projectile, world: &World, rng: &mut dyn tr_core::loot::DropRng) {
    light_movement_pre(p, world, rng, p.vel, 0);
}

/// [`light_movement`] with the `:16775` pre-AI `wetVelocity` capture passed
/// in: the `!tileCollide` path integrates that capture while wet (the wet
/// arm never runs to overwrite it, `:17490`).
fn light_movement_pre(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn tr_core::loot::DropRng,
    pre_ai_vel: Vec2,
    local_owner: u8,
) {
    // `:17023` — `oldPosition` latched right before `HandleMovement` (the
    // light-item AIs never move `pos`, so the entry position is that latch).
    let old_pos = p.pos;
    // `:19887-20042` — `GetCollisionParams`: every glowstick/flare row is
    // the default (`colW = width`, `colH = height`, anchor 0.5), so the
    // collision box `vector = Center - (colW,colH) * anchor` is `p.pos`.
    let col_w = p.w;
    let col_h = p.h;
    let mut vector = p.pos;
    // `:17485-17489` — `flag` (blocked), `flag2` (hoik ran), `flag4/5`
    // from `ForcePlateDetection`: only 53 maps true (`flag5`), the rest are
    // null, so `flag4` is false for every light kind.
    let mut blocked = false;
    let mut hoik_ran = false;
    let last_velocity = p.vel;
    // The `:16775` pre-AI capture; overwritten by the wet arm below.
    let mut wet_vel = pre_ai_vel;
    if p.tile_collide {
        if p.wet {
            // `:17626-17712` — the wet arm: one `TileCollision` on the box,
            // the scaled `wetVelocity` with the blocked-axis restore, then
            // the slope post-pass. It runs BEFORE the blocked/bounce chain
            // (`:17920-19765`) can rewrite `velocity`.
            let before = p.vel;
            let tc = crate::collision::tile_collision(
                world,
                [vector.x, vector.y],
                [p.vel.x, p.vel.y],
                col_w,
                col_h,
                true,
                true,
            );
            p.vel = Vec2::new(tc.vel[0], tc.vel[1]);
            // `:17628-17668` — 0.375 shimmer / 0.25 honey / 0.5 else; a
            // blocked axis keeps the resolved velocity.
            let f = if p.shimmer_wet {
                0.375
            } else if p.honey_wet {
                0.25
            } else {
                0.5
            };
            wet_vel = p.vel * f;
            if p.vel.x != before.x {
                wet_vel.x = p.vel.x;
            }
            if p.vel.y != before.y {
                wet_vel.y = p.vel.y;
            }
            // `:17670-17712` — `!correctSlopeCollision` (no light kind is
            // `projPet`): the slope post-pass, the `flag` writes, the box
            // delta offset and the velocity update.
            let sc = crate::collision::slope_collision(
                world,
                [vector.x, vector.y],
                [p.vel.x, p.vel.y],
                col_w,
                col_h,
                true,
            );
            if vector.x != sc.pos[0]
                || vector.y != sc.pos[1]
                || p.vel.x != sc.vel[0]
                || p.vel.y != sc.vel[1]
            {
                blocked = true;
            }
            let delta = p.pos - vector;
            vector = Vec2::new(sc.pos[0], sc.pos[1]);
            p.pos = vector + delta;
            p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
        } else {
            // `:17716-17724` — the step size clamp (min(w,h) clamped 3..16).
            let num2 = (col_w.min(col_h) as i32).clamp(3, 16) as f32;
            if p.vel.length() > num2 {
                // `:17725-17862` — the hoik step loop. C# moves only the
                // temporary probe `vector`; `position` stays put (the
                // `position = vector + (position - vector)` cancellation)
                // and `UpdatePosition` integrates the summed velocity once.
                let probe = crate::collision::tile_collision(
                    world,
                    [vector.x, vector.y],
                    [p.vel.x, p.vel.y],
                    col_w,
                    col_h,
                    true,
                    true,
                );
                let mut num3 = p.vel.length();
                let mut vector8 = safe_normalize(p.vel);
                if probe.vel[1] == 0.0 {
                    vector8.y = 0.0;
                }
                let mut zero = Vec2::ZERO;
                let mut num5 = 0;
                while num3 > 0.0 {
                    num5 += 1;
                    if num5 > 300 {
                        break;
                    }
                    // `:17748` — `vector9` snapshots the step's box top-left.
                    let vector9 = vector;
                    let num6 = num3.min(num2);
                    num3 -= num6;
                    let step_vel = vector8 * num6;
                    let tc = crate::collision::tile_collision(
                        world,
                        [vector.x, vector.y],
                        [step_vel.x, step_vel.y],
                        col_w,
                        col_h,
                        true,
                        true,
                    );
                    vector += Vec2::new(tc.vel[0], tc.vel[1]);
                    p.vel = Vec2::new(tc.vel[0], tc.vel[1]);
                    // `:17759-17801` — the per-step slope pass.
                    let sc = crate::collision::slope_collision(
                        world,
                        [vector.x, vector.y],
                        [p.vel.x, p.vel.y],
                        col_w,
                        col_h,
                        true,
                    );
                    if vector.x != sc.pos[0]
                        || vector.y != sc.pos[1]
                        || p.vel.x != sc.vel[0]
                        || p.vel.y != sc.vel[1]
                    {
                        blocked = true;
                    }
                    let delta = p.pos - vector;
                    vector = Vec2::new(sc.pos[0], sc.pos[1]);
                    p.pos = vector + delta;
                    p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
                    // `:17802` — `flag2`: the hoik loop ran.
                    hoik_ran = true;
                    // `:17803-17806` — the per-step `SwitchTiles` (objType
                    // 4): local owner, moved box, `!flag4` (always true).
                    // Parked for the world-sim drain (the kite/boulder
                    // precedent). `owner == Main.myPlayer` = `local_owner`.
                    if p.owner == local_owner && vector != vector9 {
                        p.wants_boulder_switches.push((
                            vector.x,
                            vector.y,
                            vector9.x,
                            vector9.y,
                            col_w as i32,
                            col_h as i32,
                            4,
                        ));
                    }
                    zero += p.vel;
                }
                p.vel = zero;
                // `:17811-17818` — the last-velocity snap.
                if (p.vel.x - last_velocity.x).abs() < 0.0001 {
                    p.vel.x = last_velocity.x;
                }
                if (p.vel.y - last_velocity.y).abs() < 0.0001 {
                    p.vel.y = last_velocity.y;
                }
                // `:17819-17861` — the post-loop slope pass.
                let sc = crate::collision::slope_collision(
                    world,
                    [vector.x, vector.y],
                    [p.vel.x, p.vel.y],
                    col_w,
                    col_h,
                    true,
                );
                if vector.x != sc.pos[0]
                    || vector.y != sc.pos[1]
                    || p.vel.x != sc.vel[0]
                    || p.vel.y != sc.vel[1]
                {
                    blocked = true;
                }
                let delta = p.pos - vector;
                vector = Vec2::new(sc.pos[0], sc.pos[1]);
                p.pos = vector + delta;
                p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
            } else {
                // `:17863-17909` — the single collision + slope pass.
                let tc = crate::collision::tile_collision(
                    world,
                    [vector.x, vector.y],
                    [p.vel.x, p.vel.y],
                    col_w,
                    col_h,
                    true,
                    true,
                );
                p.vel = Vec2::new(tc.vel[0], tc.vel[1]);
                let sc = crate::collision::slope_collision(
                    world,
                    [vector.x, vector.y],
                    [p.vel.x, p.vel.y],
                    col_w,
                    col_h,
                    true,
                );
                if vector.x != sc.pos[0]
                    || vector.y != sc.pos[1]
                    || p.vel.x != sc.vel[0]
                    || p.vel.y != sc.vel[1]
                {
                    blocked = true;
                }
                let delta = p.pos - vector;
                vector = Vec2::new(sc.pos[0], sc.pos[1]);
                p.pos = vector + delta;
                p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
            }
        }
        // `:17912-17915` — a changed velocity marks the move blocked.
        if p.vel != last_velocity {
            blocked = true;
        }
        if blocked {
            // `:17922-17925` — the blocked branch's FIRST statement:
            // `if (ProjectileID.Sets.BreaksFromToyBreaker[type] &&
            // Collision.AnyCollisionWithSpecificTiles(vector, lastVelocity,
            // colWidth, colHeight, TileID.Sets.BreaksToys) != lastVelocity)
            // { Kill(); }`. `BreaksFromToyBreaker` holds 50/515/473/870/1089
            // (`ProjectileID.cs:27`; 53 never reaches here — `tileCollide`
            // false), `BreaksToys` = {740} (`TileID.cs:145`), `vector` is the
            // row box (`GetCollisionParams` anchor 0.5), `evenActuated`
            // defaults false. Kill() does NOT return: the `:17964` Next(3)
            // roll and the bounce arm below still run on the dead slot.
            if crate::collision::any_collision_with_specific_tiles(
                world,
                [vector.x, vector.y],
                [last_velocity.x, last_velocity.y],
                col_w,
                col_h,
                |kind| kind == 740,
                false,
            ) != [last_velocity.x, last_velocity.y]
            {
                p.kill_time_left = p.time_left;
                p.active = false;
                p.time_left = 0;
            }
            // `:17964` — `Main.rand.Next(3) == 0 && owner == Main.myPlayer &&
            // CanCutTiles() && (friendly || hostile) && damage > 0`: the draw
            // is the FIRST operand of the `&&`, so C#'s left-to-right
            // evaluation CONSUMES it on every blocked move regardless of the
            // trailing gates (the ai026_c precedent — "even when the owner is
            // dead or the damage is 0"). The glowsticks' damage −1 only skips
            // the cut BODY, never the roll. The locally-simulated slots fold
            // the owner gate; the glowsticks pass `CanCutTiles()`
            // (`:15323-15334` — none is on a refusal list). The cut bodies
            // skip with the unported layer (module doc).
            let _ = rng.next_range(0, 3);
            // The per-type bounce arms (the blocked-move chain) — they
            // rewrite `p.vel`; `wet_vel` was already captured above.
            light_bounce(p, last_velocity);
        }
    }
    // `UpdatePosition` (`:20460-20467`) — `wet ? wetVelocity : velocity`.
    p.pos += if p.wet { wet_vel } else { p.vel };
    // `:19879-19884` — the tail `SwitchTiles` (objType 4): `!flag2`
    // (`hoik_ran`), `!flag4` (true for every light kind), the local owner,
    // `(tileCollide | flag5)` (flag5 holds only 53) and a moved box. The
    // scan's top-left is `position + Size/2 - (colW,colH) * anchor`.
    // Parked for the world-sim drain (the kite/boulder precedent).
    if !hoik_ran
        && p.owner == local_owner
        && (p.tile_collide || p.kind == STICKY_GLOWSTICK)
        && p.pos != old_pos
    {
        let v25 = Vec2::new(
            p.w * 0.5 - col_w * 0.5,
            p.h * 0.5 - col_h * 0.5,
        );
        p.wants_boulder_switches.push((
            p.pos.x + v25.x,
            p.pos.y + v25.y,
            old_pos.x + v25.x,
            old_pos.y + v25.y,
            col_w as i32,
            col_h as i32,
            4,
        ));
    }
}

/// `HandleMovement`'s blocked-move bounce arms for the glowsticks. The
/// chain order is load-bearing: the outer type chain
/// (`Projectile.cs:18398-18618`) is checked BEFORE the aiStyle chain, so
/// the 515-517 arm (`:18479-18489`, both axes `×-0.9` gated `|last| > 1`)
/// takes the bouncy glowstick before the aiStyle-14 arm is ever reached.
/// Inside the aiStyle-14 arm (`:19626-19745`): 870 pre-flip
/// (`:19663-19669`, the full `-lastVelocity` + `ai[1] = 1`), 50
/// (`:19671-19681`, X `×-0.2`, Y `×-0.2` only when `lastVelocity.Y > 1.5`),
/// `type >= 1089` (`:19682-19702`, the `×0.99` reverse with the <1 snaps),
/// and the generic tail (`:19725-19744`, X `×-0.5`, Y `×-0.5` only when
/// `lastVelocity.Y > 1`) which takes the SPELUNKER (473) — 53 never
/// collides (`tileCollide = false`). Once the fairy has flipped to
/// aiStyle 170 (`ai[1] > 0`), the aiStyle-14 arm no longer matches and the
/// later `type == 870` arm (`:19787-19797`) takes its blocked moves
/// (X `×-0.2`, Y `×-0.2` when `lastVelocity.Y > 0`).
fn light_bounce(p: &mut Projectile, last: Vec2) {
    match p.kind {
        BOUNCY_GLOWSTICK => {
            // `:18481-18488` — the outer 515-517 arm, both axes `×-0.9`,
            // gated `|last| > 1`.
            if p.vel.x != last.x && last.x.abs() > 1.0 {
                p.vel.x = last.x * -0.9;
            }
            if p.vel.y != last.y && last.y.abs() > 1.0 {
                p.vel.y = last.y * -0.9;
            }
        }
        FAIRY_GLOWSTICK if p.ai[1] > 0.0 => {
            // `:19789-19796` — the post-flip arm (aiStyle 170 skipped the
            // aiStyle-14 arm above it).
            if p.vel.x != last.x {
                p.vel.x = last.x * -0.2;
            }
            if p.vel.y != last.y && last.y > 0.0 {
                p.vel.y = last.y * -0.2;
            }
        }
        FAIRY_GLOWSTICK => {
            // `:19663-19669` — `ai[1] == 0`: the full reverse + the flip flag.
            if p.vel.x != last.x || p.vel.y != last.y {
                p.vel = -last;
                p.ai[1] = 1.0;
            }
        }
        GLOWSTICK => {
            // `:19673-19680` — X `×-0.2` on any X change; Y `×-0.2` only when
            // `lastVelocity.Y > 1.5`.
            if p.vel.x != last.x {
                p.vel.x = last.x * -0.2;
            }
            if p.vel.y != last.y && last.y > 1.5 {
                p.vel.y = last.y * -0.2;
            }
        }
        RAINBOW_GLOWSTICK => {
            // `:19684-19701` — the `type >= 1089` arm: the `×0.99` reverse
            // with the <1 snaps.
            if p.vel.x != last.x {
                let small = (p.vel.x - last.x).abs() < 1.0;
                p.vel.x = (0.0 - last.x) * 0.99;
                if small {
                    p.vel.x = if p.vel.x < 0.0 { -1.0 } else { 1.0 };
                }
            }
            if p.vel.y != last.y {
                let small = last.y > 0.0 && last.y < 1.0;
                p.vel.y = (0.0 - last.y) * 0.99;
                if small {
                    p.vel.y = -1.0;
                }
            }
        }
        SPELUNKER_GLOWSTICK => {
            // `:19736-19743` — the aiStyle-14 generic tail (473 matches none
            // of the per-type arms above it): X `×-0.5` on any X change;
            // Y `×-0.5` only when `lastVelocity.Y > 1`.
            if p.vel.x != last.x {
                p.vel.x = last.x * -0.5;
            }
            if p.vel.y != last.y && last.y > 1.0 {
                p.vel.y = last.y * -0.5;
            }
        }
        _ => {}
    }
}

/// `AI_170_FairyGlowstick` (`Projectile.cs:46478-46534`): the post-bounce
/// hover. The Item28 sound (`:46488`) is the documented skip; the X-zero +
/// `ai[1] = 2` latch, the 4-frame animation, the 10-tick solid-tile repulsion
/// field, the `×0.95` drag and the <1 snap-to-zero are 1:1. The movement
/// half stays [`light_movement`]'s (the C# runs HandleMovement after AI()
/// regardless of style — the post-flip blocked moves take the `type == 870`
/// bounce arm `:19787-19797`).
fn fairy_glowstick_hover(p: &mut Projectile, world: &World) {
    let cx = p.pos.x + p.w * 0.5;
    let cy = p.pos.y + p.h * 0.5;
    // `Center.ToTileCoordinates()` (`Projectile.cs:46480`; `Utils.cs:1891-
    // 1894`) = `(int)vec.X >> 4` — truncate to int, then arithmetic shift
    // (floor for negative coordinates), not a float divide.
    let px = (cx as i32) >> 4;
    let py = (cy as i32) >> 4;
    // `:46486-46491` — the one-shot: `ai[1] == 1` plays SoundID.Item28 at
    // base.position (S1-E-21h d76, `:46488` — BEFORE the X-zero/latch), then
    // zeroes X and latches 2.
    if p.ai[1] == 1.0 {
        p.wants_sound = Some((2, 28, p.pos.x, p.pos.y, 0.0, 1.0));
        p.vel.x = 0.0;
        p.ai[1] = 2.0;
    }
    // `:46492-46501` — the 4-frame animation (`Main.projFrames[870] = 4`,
    // `Main.cs:8953`).
    p.frame_counter += 1;
    if p.frame_counter > 4 {
        p.frame_counter = 0;
        p.frame += 1;
        if p.frame >= 4 {
            p.frame = 0;
        }
    }
    // `:46502-46526` — the repulsion field: every 10th tick while moving
    // (`velocity.Length() > 1`), the ±10-cell solid scan sums the
    // away-from-tile vectors weighted `(10 - dist) * 3`, averaged over the
    // count; a sum longer than 1 becomes the new velocity.
    if p.vel.length() > 1.0 && p.time_left % 10 == 0 {
        let mut sum = Vec2::ZERO;
        let mut count = 0;
        for i in px - 10..=px + 10 {
            for j in py - 10..=py + 10 {
                // `WorldGen.SolidTile(i, j)` (`:46508`; `WorldGen.cs:70872-70892`)
                // — the C# try/catch answers `false` for an out-of-world index,
                // hence the `in_bounds` guard (the shared `solid_tile` reads a
                // missing tile as solid for its other callers).
                if world.in_bounds(i, j) && crate::projectile::solid_tile(world, i, j) {
                    let v = Vec2::new(px as f32 - i as f32, py as f32 - j as f32);
                    let len = v.length();
                    let dir = if len > 0.0 { v / len } else { Vec2::ZERO };
                    sum += dir * (10.0 - len).max(0.0) * 3.0;
                    count += 1;
                }
            }
        }
        if count > 0 {
            sum /= count as f32;
        }
        if sum.length() > 1.0 {
            p.vel = sum;
        }
    }
    // `:46527-46533` — the drag, the rotation reset, the <1 snap-to-zero.
    p.vel *= 0.95;
    p.rot = 0.0;
    if p.vel != Vec2::ZERO && p.vel.length() < 1.0 {
        p.vel = Vec2::ZERO;
    }
}

/// One flare tick (aiStyle 33, `Projectile.cs:27364-27457`): the alpha fade,
/// the `alpha < 70` dust trail (the empty-pool draw mirror on this legacy
/// path; [`flare_step_dust`] carries the live DustPool seam), the
/// flight/stick state machine, the rotation, then the movement
/// ([`flare_movement`]).
pub(crate) fn flare_step(p: &mut Projectile, world: &mut World, rng: &mut dyn tr_core::loot::DropRng) {
    flare_step_inner(p, world, rng, None, 0.0, 0);
}

/// The live-dust form of the aiStyle-33 tick: the `alpha < 70` trail
/// (`Projectile.cs:27385-27423`) emitted through `Dust.NewDust` on the pass's
/// pool/ctx (`ProjDustRng3`, the light-pets `light_pet_step_dust` pattern).
/// `global_time` is `Main.GlobalTimeWrappedHourly` (the 1010 rainbow hsl
/// colour, `:27417`); `spot` carries the optional W4-g78 SpelunkerSpot (the
/// 1008 stuck arm) — A10-0005: the spot also carries the pass's dust pool +
/// `SpawnCtx`, which is the SAME pool/ctx the trail uses. Wired from
/// `projectile.rs`'s aiStyle-33 arm (`self.visual_scene.3` is the wrapped
/// hourly clock).
pub(crate) fn flare_step_dust(
    p: &mut Projectile,
    world: &mut World,
    rng: &mut dyn tr_core::loot::DropRng,
    spot: Option<SpelunkerSpot<'_>>,
    global_time: f32,
) {
    flare_step_dust_owner(p, world, rng, spot, global_time, 0);
}

/// C0411 — the owner-aware dispatch target: `local_owner` is `Main.myPlayer`
/// (the pool's `local_owner`), read by the flare `HandleMovement` owner gates
/// (`:17803` SwitchTiles, `:17926`/`:17964` cuts, `:19879` tail SwitchTiles).
/// The pool's aiStyle-33 arm in `projectile.rs` should call this form with
/// `local_owner` instead of [`flare_step_dust`] (the wrapper above keeps the
/// legacy default 0 for existing callers/tests).
pub(crate) fn flare_step_dust_owner(
    p: &mut Projectile,
    world: &mut World,
    rng: &mut dyn tr_core::loot::DropRng,
    spot: Option<SpelunkerSpot<'_>>,
    global_time: f32,
    local_owner: u8,
) {
    flare_step_inner(p, world, rng, spot, global_time, local_owner);
}

/// The W4-g78 attach form (research/77 §1.2): the 1008 Spelunker Flare's
/// STUCK arm calls `AddSpotToCheck(base.Center)` EVERY stuck tick (no
/// counter — `Projectile.cs:27442-27449`), gated `Main.netMode != 2` + the
/// same `screenWidth + 480` distance gate as the 473 head.
pub(crate) fn flare_step_with_spot(
    p: &mut Projectile,
    world: &mut World,
    rng: &mut dyn tr_core::loot::DropRng,
    spot: Option<SpelunkerSpot<'_>>,
) {
    flare_step_inner(p, world, rng, spot, 0.0, 0);
}

fn flare_step_inner(
    p: &mut Projectile,
    world: &mut World,
    rng: &mut dyn tr_core::loot::DropRng,
    mut spot: Option<SpelunkerSpot<'_>>,
    global_time: f32,
    local_owner: u8,
) {
    // `:27366-27373` — the alpha −50 fade (the AI_001 head `:55592-55602`
    // also fades −25, but that is the aiStyle-1 path; the flare's own arm
    // here is −50).
    if p.alpha > 0 {
        p.alpha -= 50;
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }
    // `:27374-27384` — the aim vector normalized to 4 (the dust trail's
    // direction; `ai[0]/ai[1]` snapshot the launch velocity once stuck).
    let mut ax = p.ai[0];
    let mut ay = p.ai[1];
    if ax == 0.0 && ay == 0.0 {
        ax = 1.0;
    }
    let scale = 4.0 / (ax * ax + ay * ay).sqrt();
    let dust_dir = Vec2::new(ax * scale, ay * scale);
    // `:27385-27423` — the `alpha < 70` dust trail. Per-type dust id
    // (`:27387-27408`), `Dust.NewDust((pos.x, pos.y - 2), 6, 6, id, vel.x,
    // vel.y, 100, default, 1.6)` (`:27409`), then noGravity + the aim-vector
    // position/velocity subtract (`:27410-27414`); type 1010 recolours via
    // `hslToRgb((GlobalTimeWrappedHourly * 0.6f) % 1f, 1f, 0.5f)` and scales
    // `scale *= 0.5`, `velocity *= 0.75` (`:27415-27422`).
    if p.alpha < 70 {
        let dust_type: i32 = match p.kind {
            BLUE_FLARE => 187,      // 310
            SPELUNKER_FLARE => 169, // 1008
            CURSED_FLARE => 75,     // 1009
            RAINBOW_FLARE => 66,    // 1010
            SHIMMER_FLARE => 310,   // 1011
            _ => 127,               // 163 (and the default)
        };
        match spot.as_mut() {
            Some(s) => {
                let ctx: &tr_core::particles::SpawnCtx = s.dust_ctx;
                let dust: &mut tr_core::particles::DustPool = &mut *s.dust;
                let mut proj_rng = crate::projectile_dust3::ProjDustRng3(rng);
                let idx = dust.new_dust(
                    &mut proj_rng,
                    ctx,
                    world,
                    Vec2::new(p.pos.x, p.pos.y - 2.0),
                    6,
                    6,
                    dust_type,
                    p.vel.x,
                    p.vel.y,
                    100,
                    tr_core::particles::Color::default(),
                    1.6,
                );
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.position -= dust_dir;
                d.velocity -= dust_dir;
                if p.kind == RAINBOW_FLARE {
                    let hue = ((global_time * 0.6) % 1.0) as f64;
                    let rgb = crate::ui::color::hsl_to_rgb(hue, 1.0, 0.5, 255);
                    d.color = tr_core::particles::Color::new(rgb[0], rgb[1], rgb[2], rgb[3]);
                    d.scale *= 0.5;
                    d.velocity *= 0.75;
                }
            }
            // Unwired path (no DustPool): mirror the `NewDust` internal rolls
            // so the shared UpdateProjectiles stream stays aligned (`Dust.cs:
            // 177-182`, `:197`; the type tweak at `:221-226` for 75/169/310),
            // assuming the empty-pool/low-pressure case (the light-pets
            // `new_dust_draws` precedent).
            None => {
                let _ = rng.next_range(0, 2); // `Dust.cs:177` position.X (6 - 4)
                let _ = rng.next_range(0, 2); // `:178` position.Y
                let _ = rng.next_range(-20, 21); // `:179` velocity.X
                let _ = rng.next_range(-20, 21); // `:180` velocity.Y
                let _ = rng.next_range(0, 3); // `:182` frame.Y
                let _ = rng.next_range(-20, 21); // `:197` scale
                if matches!(dust_type, 75 | 169 | 310) {
                    let _ = rng.next_range(-10, 6); // `:223`
                }
            }
        }
    }
    // `:27424-27451` — the flight/stick state machine.
    if p.local_ai[0] == 0.0 {
        // In flight: snapshot the velocity into the aim, count to 30 then
        // add the +0.09 gravity.
        p.ai[0] = p.vel.x;
        p.ai[1] = p.vel.y;
        p.local_ai[1] += 1.0;
        if p.local_ai[1] >= 30.0 {
            p.vel.y += 0.09;
            p.local_ai[1] = 30.0;
        }
    } else {
        // `:27435-27450` — Stuck: a SolidCollision miss un-sticks (back to
        // flight); the 1008 spot check runs AFTER it and REGARDLESS of the
        // un-stick (the C# `if` is a sibling, not an else — a flare that
        // just un-stuck still checks its centre this tick); the damage
        // zeroes. W4-g78 wiring: with a SpelunkerSpot attached the call is
        // live behind the netMode + distance gates (the unwired `None`
        // path keeps the S1-P-i42 skip — research/77 §1.2).
        if !flare_solid_collision(world, p.pos.x, p.pos.y, p.w, p.h) {
            p.local_ai[0] = 0.0;
            p.local_ai[1] = 30.0;
        }
        if p.kind == SPELUNKER_FLARE {
            if let Some(s) = spot.as_mut() {
                if s.net_mode_ok {
                    let (cx, cy) = p.center();
                    let center = Vec2::new(cx, cy);
                    if crate::spelunker_helper::SpelunkerProjectileHelper::spot_in_range(
                        center,
                        s.player_center,
                        s.screen_width,
                    ) {
                        s.helper.add_spot_to_check(world, center, rng, &mut *s.dust, s.dust_ctx);
                    }
                }
            }
        }
        p.damage = 0;
    }
    // `:27452-27455` — the ±16 Y clamp.
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    // `:27456` — `rotation = atan2(ai[1], ai[0]) + 1.57f`.
    p.rot = p.ai[1].atan2(p.ai[0]) + 1.57;
    flare_movement(p, world, rng, local_owner);
}

/// `Collision.SolidCollision(pos, w, h)` (`Collision.cs:2713-2746`): the
/// box-vs-solid overlap the flare's un-stick test reads — active, not
/// actuated, solid, NOT solidTop, the half-brick shrink. The scan window is
/// the ±1/+2 cell box clamped to the world (the `maxTilesY - 40` cap).
fn flare_solid_collision(world: &World, x: f32, y: f32, w: f32, h: f32) -> bool {
    let x0 = ((x / 16.0) as i32 - 1).clamp(0, world.width - 1);
    let x1 = (((x + w) / 16.0) as i32 + 2).clamp(0, world.width - 1);
    let bottom = (world.height - 40).max(0);
    let y0 = ((y / 16.0) as i32 - 1).clamp(0, bottom);
    let y1 = (((y + h) / 16.0) as i32 + 2).clamp(0, bottom);
    for ty in y0..y1 {
        for tx in x0..x1 {
            let Some(t) = world.tile(tx, ty) else {
                continue;
            };
            if !t.active()
                || t.inactive()
                || !tr_core::tiledata::TILE_SOLID.has(t.kind)
                || tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
            {
                continue;
            }
            let rx = tx as f32 * 16.0;
            let mut ry = ty as f32 * 16.0;
            let mut rh = 16.0;
            if t.half_brick() {
                ry += 8.0;
                rh -= 8.0;
            }
            if x + w > rx && x < rx + 16.0 && y + h > ry && y < ry + rh {
                return true;
            }
        }
    }
    false
}

/// `HandleMovement`'s flare half: the `TileCollision` + slope pass (wet:
/// the single `:17626-17712` arm; dry: the `:17725-17862` hoik loop or the
/// `:17863-17909` single pass), then the blocked-move chain on the aiStyle-33
/// stick (`Projectile.cs:18636-18651`) — the `:17926-17963` 484 cut, the
/// `:17964-18001` `Next(3)`-gated cracked-brick cut, `position +=
/// lastVelocity` (`/2` when wet), `velocity *= 0`, `localAI[0] = 1`, then
/// `UpdatePosition`'s `wetVelocity` add on a wet stick (`:20460-20467`).
fn flare_movement(
    p: &mut Projectile,
    world: &mut World,
    rng: &mut dyn tr_core::loot::DropRng,
    local_owner: u8,
) {
    // `:17023` — `oldPosition` latched right before `HandleMovement` (the
    // flare AI never moves `pos`, so the entry position is that latch).
    let old_pos = p.pos;
    if !p.tile_collide {
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        return;
    }
    // `:19887-20042` — `GetCollisionParams`: every flare row is the default
    // (`colW = width`, `colH = height`, anchor 0.5), so the box `vector =
    // Center - (colW,colH) * anchor` is `p.pos`. No flare kind is `projPet`
    // (or 1098/1105/1123), so `correctSlopeCollision` is false: every
    // `TileCollision` takes the `SlopeCollision` pass (`:17761`, `:17821`,
    // `:17868`, `:17672`).
    let col_w = p.w;
    let col_h = p.h;
    let mut vector = p.pos;
    let mut blocked = false;
    // `:17486` — `flag2` (the hoik step loop ran; gates the tail switch).
    let mut hoik_ran = false;
    let last_velocity = p.vel;
    // `:16775` — the pre-AI `wetVelocity` capture; the wet arm overwrites it.
    let mut wet_vel = p.vel;
    if p.wet {
        // `:17626-17712` — the wet arm: ONE `TileCollision` on the box (no
        // hoik sub-stepping), the scaled `wetVelocity` with the blocked-axis
        // restore, then the slope post-pass.
        let before = p.vel;
        let tc = crate::collision::tile_collision(
            world,
            [vector.x, vector.y],
            [p.vel.x, p.vel.y],
            col_w,
            col_h,
            true,
            true,
        );
        p.vel = Vec2::new(tc.vel[0], tc.vel[1]);
        // `:17628-17668` — 0.375 shimmer / 0.25 honey / 0.5 else; a blocked
        // axis keeps the resolved velocity.
        let f = if p.shimmer_wet {
            0.375
        } else if p.honey_wet {
            0.25
        } else {
            0.5
        };
        wet_vel = p.vel * f;
        if p.vel.x != before.x {
            wet_vel.x = p.vel.x;
        }
        if p.vel.y != before.y {
            wet_vel.y = p.vel.y;
        }
        let sc = crate::collision::slope_collision(
            world,
            [vector.x, vector.y],
            [p.vel.x, p.vel.y],
            col_w,
            col_h,
            true,
        );
        if vector.x != sc.pos[0]
            || vector.y != sc.pos[1]
            || p.vel.x != sc.vel[0]
            || p.vel.y != sc.vel[1]
        {
            blocked = true;
        }
        let delta = p.pos - vector;
        vector = Vec2::new(sc.pos[0], sc.pos[1]);
        p.pos = vector + delta;
        p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
    } else {
        // `:17716-17724` — the step size clamp (min(w,h) clamped 3..16).
        let num2 = (col_w.min(col_h) as i32).clamp(3, 16) as f32;
        if p.vel.length() > num2 {
            // `:17725-17862` — the hoik step loop. C# moves only the local
            // probe `vector`; `position` stays put (the `position = vector +
            // (position - vector)` cancellation), so `p.pos` is NOT advanced
            // per chunk — `UpdatePosition` integrates `velocity` once.
            let probe = crate::collision::tile_collision(
                world,
                [vector.x, vector.y],
                [p.vel.x, p.vel.y],
                col_w,
                col_h,
                true,
                true,
            );
            let mut num3 = p.vel.length();
            let mut vector8 = safe_normalize(p.vel);
            if probe.vel[1] == 0.0 {
                vector8.y = 0.0;
            }
            let mut zero = Vec2::ZERO;
            let mut num5 = 0;
            while num3 > 0.0 {
                num5 += 1;
                if num5 > 300 {
                    break;
                }
                let num6 = num3.min(num2);
                num3 -= num6;
                // `:17748` — the per-step box snapshot (the switch scan's
                // old position).
                let vector9 = vector;
                let step_vel = vector8 * num6;
                let tc = crate::collision::tile_collision(
                    world,
                    [vector.x, vector.y],
                    [step_vel.x, step_vel.y],
                    col_w,
                    col_h,
                    true,
                    true,
                );
                vector += Vec2::new(tc.vel[0], tc.vel[1]);
                p.vel = Vec2::new(tc.vel[0], tc.vel[1]);
                // `:17759-17801` — the per-step slope pass.
                let sc = crate::collision::slope_collision(
                    world,
                    [vector.x, vector.y],
                    [p.vel.x, p.vel.y],
                    col_w,
                    col_h,
                    true,
                );
                if vector.x != sc.pos[0]
                    || vector.y != sc.pos[1]
                    || p.vel.x != sc.vel[0]
                    || p.vel.y != sc.vel[1]
                {
                    blocked = true;
                }
                let delta = p.pos - vector;
                vector = Vec2::new(sc.pos[0], sc.pos[1]);
                p.pos = vector + delta;
                p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
                // `:17802` — `flag2`: the hoik loop ran.
                hoik_ran = true;
                // `:17803-17806` — the per-step `SwitchTiles` (objType 4):
                // local owner (`owner == Main.myPlayer` = `local_owner`),
                // moved box. Parked for the world-sim drain (C0411).
                if p.owner == local_owner && vector != vector9 {
                    p.wants_boulder_switches.push((
                        vector.x,
                        vector.y,
                        vector9.x,
                        vector9.y,
                        col_w as i32,
                        col_h as i32,
                        4,
                    ));
                }
                zero += p.vel;
            }
            p.vel = zero;
            // `:17811-17818` — the last-velocity snap.
            if (p.vel.x - last_velocity.x).abs() < 0.0001 {
                p.vel.x = last_velocity.x;
            }
            if (p.vel.y - last_velocity.y).abs() < 0.0001 {
                p.vel.y = last_velocity.y;
            }
            // `:17819-17861` — the post-loop slope pass.
            let sc = crate::collision::slope_collision(
                world,
                [vector.x, vector.y],
                [p.vel.x, p.vel.y],
                col_w,
                col_h,
                true,
            );
            if vector.x != sc.pos[0]
                || vector.y != sc.pos[1]
                || p.vel.x != sc.vel[0]
                || p.vel.y != sc.vel[1]
            {
                blocked = true;
            }
            let delta = p.pos - vector;
            vector = Vec2::new(sc.pos[0], sc.pos[1]);
            p.pos = vector + delta;
            p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
        } else {
            // `:17863-17909` — the single collision + slope pass.
            let tc = crate::collision::tile_collision(
                world,
                [vector.x, vector.y],
                [p.vel.x, p.vel.y],
                col_w,
                col_h,
                true,
                true,
            );
            p.vel = Vec2::new(tc.vel[0], tc.vel[1]);
            let sc = crate::collision::slope_collision(
                world,
                [vector.x, vector.y],
                [p.vel.x, p.vel.y],
                col_w,
                col_h,
                true,
            );
            if vector.x != sc.pos[0]
                || vector.y != sc.pos[1]
                || p.vel.x != sc.vel[0]
                || p.vel.y != sc.vel[1]
            {
                blocked = true;
            }
            let delta = p.pos - vector;
            vector = Vec2::new(sc.pos[0], sc.pos[1]);
            p.pos = vector + delta;
            p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
        }
    }
    // `:17912-17915` — a changed velocity marks the move blocked.
    if p.vel != last_velocity {
        blocked = true;
    }
    if blocked {
        // `:17926-17963` — the 484 cut runs on EVERY blocked move first
        // (`owner == Main.myPlayer` = `local_owner`; the shared walk gates on
        // `owner == local_owner`, friendly/hostile and damage > 0 — flares
        // are friendly, `CanCutTiles()` passes). C0411.
        crate::projectile_ai_falling::cut_tiles_in_flight_box(
            p,
            world,
            local_owner,
            rng,
            false,
        );
        // `:17964-18001` — `Main.rand.Next(3) == 0` is the FIRST operand of
        // the `&&` (drawn on every blocked move); the `== 0` roll runs the
        // `TileID.Sets.CrackedBricks` (481-483) box.
        let cut_roll = rng.next_range(0, 3);
        if cut_roll == 0 {
            crate::projectile_ai_falling::cut_tiles_in_flight_box(
                p,
                world,
                local_owner,
                rng,
                true,
            );
        }
        // `:18636-18651` — the aiStyle-33 stick: only while still in flight
        // (`localAI[0] == 0`). S1-P-i57 — the wet half ports VERBATIM:
        // `base.wet ? lastVelocity / 2f : lastVelocity` (`:18640-18647`,
        // the stick's own halving — NOT the `wetVelocity` factor pick).
        if p.local_ai[0] == 0.0 {
            p.pos += if p.wet { last_velocity / 2.0 } else { last_velocity };
            p.vel = Vec2::ZERO;
            p.local_ai[0] = 1.0;
        }
    }
    // `:20460-20467` — `UpdatePosition`: `wet ? wetVelocity : velocity`,
    // integrated EXACTLY ONCE here (the stick's zeroed dry `velocity` adds
    // nothing; the wet stuck tick adds `wetVelocity`).
    p.pos += if p.wet { wet_vel } else { p.vel };
    // `:19879-19884` — the tail `SwitchTiles` (objType 4): `!flag2`
    // (`hoik_ran`), `!flag4` (true for every flare kind), the local owner
    // (`owner == Main.myPlayer` = `local_owner`, C0411) and `(tileCollide |
    // flag5)` (flag5 holds no flare kind). The scan's top-left is
    // `position + Size/2 - (colW,colH) * anchor`. Parked for the world-sim
    // drain (the `wants_boulder_switches` / kite/boulder precedent).
    if !hoik_ran && p.owner == local_owner && p.tile_collide && p.pos != old_pos {
        let v25 = Vec2::new(p.w * 0.5 - col_w * 0.5, p.h * 0.5 - col_h * 0.5);
        p.wants_boulder_switches.push((
            p.pos.x + v25.x,
            p.pos.y + v25.y,
            old_pos.x + v25.x,
            old_pos.y + v25.y,
            col_w as i32,
            col_h as i32,
            4,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;

    fn air() -> World {
        World::new("t".into(), 64, 64)
    }

    /// A recording stream: every `next_range`/`next_float` push lands here so
    /// the witnesses pin the exact draw count + order (the ai026_c pattern).
    struct Recorder {
        draws: Vec<(i32, i32)>,
    }
    impl tr_core::loot::DropRng for Recorder {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            min
        }
        fn next_float(&mut self) -> f32 {
            0.0
        }
    }

    fn glow(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("a glowstick row");
        // The struct-literal/update forms cannot span the pool-private
        // fields from a sibling module (E0451) — mutate the public surface.
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(320.0, 320.0);
        p.vel = Vec2::new(6.0, 0.0);
        p.w = d.w;
        p.h = d.h;
        p.tile_collide = d.tile_collide;
        p.time_left = d.time_left;
        p.alpha = d.alpha;
        p.light = d.light;
        p
    }

    #[test]
    fn the_glowstick_rows_carry_the_csharp_defaults() {
        // `Projectile.cs:1326-1336` — 50: 6x6, aiStyle 14, pen −1, alpha 75,
        // light 1, timeLeft 18000, tileCollide true.
        let d = proj_data(GLOWSTICK).unwrap();
        assert_eq!((d.w, d.h, d.ai_style, d.penetrate), (6.0, 6.0, 14, -1));
        assert_eq!((d.alpha, d.time_left, d.tile_collide), (75, 18000, true));
        assert_eq!(d.light, 1.0);
        assert!(d.net_important);
        // 53 adds tileCollide false (`:1364`).
        assert!(!proj_data(STICKY_GLOWSTICK).unwrap().tile_collide);
        // 473: 8x8, timeLeft 7200 (`:5488`/`:5494`).
        let s = proj_data(SPELUNKER_GLOWSTICK).unwrap();
        assert_eq!((s.w, s.h, s.time_left), (8.0, 8.0, 7200));
        // 1089: no alpha override (`:10153-10162`), light 1.
        let r = proj_data(RAINBOW_GLOWSTICK).unwrap();
        assert_eq!((r.alpha, r.light, r.time_left), (0, 1.0, 18000));
    }

    #[test]
    fn the_flare_rows_carry_the_csharp_defaults() {
        // `Projectile.cs:2515-2525` — 163: 6x6, aiStyle 33, friendly, pen −1,
        // alpha 255, timeLeft 36000, NO light (the dust trail glows).
        let d = proj_data(FLARE).unwrap();
        assert_eq!((d.w, d.h, d.ai_style, d.penetrate), (6.0, 6.0, 33, -1));
        assert_eq!((d.alpha, d.time_left), (255, 36000));
        assert_eq!(d.light, 0.0);
        for k in FLARE_KINDS {
            assert_eq!(proj_data(k).unwrap().ai_style, 33, "kind {k}");
        }
    }

    #[test]
    fn the_glowstick_flight_waits_five_ticks_then_adds_gravity() {
        // `:25144-25158` — ai[0] counts to 5; the gravity waits for >5.
        let mut p = glow(GLOWSTICK);
        let w = air();
        let mut rng = Recorder { draws: vec![] };
        // Tick 1..5: no gravity yet (ai[0] reaches 5 on tick 5, the `>5`
        // gate is still false), the rotation rides velocity.X * 0.1.
        for _ in 0..5 {
            glowstick_step(&mut p, &w, &mut rng);
        }
        assert_eq!(p.ai[0], 5.0);
        // The flight is horizontal (vel.y starts 0) — no Y gravity until the
        // 6th tick opens the `>5` gate.
        assert_eq!(p.vel.y, 0.0);
        // Tick 6: gravity +0.2.
        glowstick_step(&mut p, &w, &mut rng);
        assert!((p.vel.y - 0.2).abs() < 1e-6);
        // No blocked move in open air → no Next(3) draw.
        assert!(rng.draws.is_empty());
    }

    #[test]
    fn the_plain_glowstick_bounces_x_at_minus_02_and_y_only_above_15() {
        // `:19691-19701` — the 50 bounce.
        let mut p = glow(GLOWSTICK);
        // X change → ×-0.2.
        p.vel = Vec2::new(0.0, 0.0);
        light_bounce(&mut p, Vec2::new(5.0, 0.0));
        assert!((p.vel.x - (-1.0)).abs() < 1e-6);
        // Y change with last.Y = 1.0 (≤1.5) → NO Y bounce.
        p.vel = Vec2::new(0.0, 0.0);
        light_bounce(&mut p, Vec2::new(0.0, 1.0));
        assert_eq!(p.vel.y, 0.0);
        // Y change with last.Y = 2.0 (>1.5) → ×-0.2.
        p.vel = Vec2::new(0.0, 0.0);
        light_bounce(&mut p, Vec2::new(0.0, 2.0));
        assert!((p.vel.y - (-0.4)).abs() < 1e-6);
    }

    #[test]
    fn the_bouncy_glowstick_bounces_both_axes_at_minus_09_above_1() {
        // `:18496-18505` — the 515-517 arm.
        let mut p = glow(BOUNCY_GLOWSTICK);
        p.vel = Vec2::new(0.0, 0.0);
        light_bounce(&mut p, Vec2::new(3.0, 3.0));
        assert!((p.vel.x - (-2.7)).abs() < 1e-6);
        assert!((p.vel.y - (-2.7)).abs() < 1e-6);
        // |last| ≤ 1 → no bounce.
        p.vel = Vec2::new(0.0, 0.0);
        light_bounce(&mut p, Vec2::new(0.5, 0.5));
        assert_eq!(p.vel, Vec2::ZERO);
    }

    #[test]
    fn the_rainbow_glowstick_reverses_at_099_with_the_small_snaps() {
        // `:19702-19722` — the 1089 bounce.
        let mut p = glow(RAINBOW_GLOWSTICK);
        // A large X change → ×0.99 reverse, no snap.
        p.vel = Vec2::new(0.0, 0.0);
        light_bounce(&mut p, Vec2::new(5.0, 0.0));
        assert!((p.vel.x - (-4.95)).abs() < 1e-5);
        // A small X change (|Δ| < 1) → snap to ±1 by the new sign.
        p.vel = Vec2::new(4.5, 0.0);
        light_bounce(&mut p, Vec2::new(5.0, 0.0));
        assert_eq!(p.vel.x, -1.0);
        // A small positive Y (0 < last.Y < 1) → snap to −1.
        p.vel = Vec2::new(0.0, 0.0);
        light_bounce(&mut p, Vec2::new(0.0, 0.5));
        assert_eq!(p.vel.y, -1.0);
    }

    #[test]
    fn the_fairy_glowstick_flips_to_the_hover_on_its_first_bounce() {
        // `:19683-19689` — the full reverse + ai[1] = 1.
        let mut p = glow(FAIRY_GLOWSTICK);
        p.vel = Vec2::new(0.0, 0.0);
        light_bounce(&mut p, Vec2::new(4.0, -2.0));
        assert_eq!(p.vel, Vec2::new(-4.0, 2.0));
        assert_eq!(p.ai[1], 1.0);
        // The next head tick routes to the hover: ai[1] == 1 zeroes X and
        // latches 2 (`:46486-46491`).
        let w = air();
        fairy_glowstick_hover(&mut p, &w);
        assert_eq!(p.vel.x, 0.0);
        assert_eq!(p.ai[1], 2.0);
        // S1-E-21h d76 (`:46488`): the one-shot queues Item28 at base.position.
        assert_eq!(
            p.wants_sound,
            Some((2, 28, p.pos.x, p.pos.y, 0.0, 1.0)),
            "the fairy's hover cue"
        );
    }

    #[test]
    fn the_sticky_glowstick_sticks_to_a_solid_tile() {
        // `:25150-25201` — the stick scan zeroes X, pins Y = −0.2.
        let mut w = air();
        // A stone block at tile (20, 20) = px (320, 320).
        let i = w.index(20, 20);
        w.tiles[i] = tr_core::tile::Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = glow(STICKY_GLOWSTICK);
        p.pos = Vec2::new(322.0, 322.0); // overlapping the block
        p.vel = Vec2::new(3.0, 3.0);
        glowstick_head(&mut p, &w);
        assert_eq!(p.vel.x, 0.0);
        assert_eq!(p.vel.y, -0.2);
        assert!(p.active);
    }

    #[test]
    fn the_sticky_glowstick_dies_on_a_rainbow_boulder() {
        // `:25190-25193` — BreaksToys[740] → Kill.
        let mut w = air();
        let i = w.index(20, 20);
        w.tiles[i] = tr_core::tile::Tile {
            kind: 740,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = glow(STICKY_GLOWSTICK);
        p.pos = Vec2::new(322.0, 322.0);
        glowstick_head(&mut p, &w);
        assert!(!p.active);
    }

    /// C0901 — `:25190-25193` `Kill()` does not return: the sticky glowstick
    /// still runs the remaining scan, latches `kill_time_left`, and runs the
    /// generic aiStyle-14 flight tail (`:25389-25404`) before movement.
    #[test]
    fn a5_c0901_sticky_toy_kill_runs_flight_tail() {
        let mut w = air();
        let i = w.index(20, 20);
        w.tiles[i] = tr_core::tile::Tile {
            kind: 740,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = glow(STICKY_GLOWSTICK);
        p.pos = Vec2::new(322.0, 322.0);
        p.vel = Vec2::new(3.0, 3.0);
        p.ai[0] = 5.0;
        p.time_left = 1234;
        let mut rng = Recorder { draws: vec![] };
        glowstick_step(&mut p, &w, &mut rng);
        assert!(!p.active, "the tile-740 Kill");
        assert_eq!(p.time_left, 0, "Kill() zeroes timeLeft");
        assert_eq!(p.kill_time_left, 1234, "pre-zero lifetime latch");
        assert_eq!(p.ai[0], 5.0, "the aiStyle-14 tail increments/caps ai[0]");
        assert_eq!(p.vel.x, 0.0, "the head zeroed velocity.X");
        assert_eq!(p.vel.y, 0.0, "the tail adds +0.2 to the head's -0.2 pin");
    }

    #[test]
    fn the_blocked_move_consumes_exactly_one_next_3() {
        // `:17964` — the cut roll is the first operand, consumed on every
        // blocked move (the ai026_c precedent).
        let mut w = air();
        // A wall of stone at tile x = 21 (px 336) — the glowstick at px 330
        // moving +6 X blocks against it.
        for y in 0..64 {
            let i = w.index(21, y);
            w.tiles[i] = tr_core::tile::Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = glow(GLOWSTICK);
        p.pos = Vec2::new(330.0, 320.0);
        p.vel = Vec2::new(6.0, 0.0);
        let mut rng = Recorder { draws: vec![] };
        light_movement(&mut p, &w, &mut rng);
        assert_eq!(rng.draws, vec![(0, 3)], "exactly the :17964 Next(3)");
        assert!(p.active, "a plain stone block does not break a toy");
    }

    #[test]
    fn the_blocked_move_dying_on_a_rainbow_boulder_kills_and_still_rolls() {
        // `:17922-17925` — `if (ProjectileID.Sets.BreaksFromToyBreaker[type]
        // && Collision.AnyCollisionWithSpecificTiles(vector, lastVelocity,
        // colWidth, colHeight, TileID.Sets.BreaksToys) != lastVelocity)
        // { Kill(); }`. Kill() does not return: the `:17964` Next(3) roll
        // and the type-50 bounce still execute.
        let mut w = air();
        // One tile-740 cell (`TileID.Sets.BreaksToys` = {740},
        // `TileID.cs:145`) in the path of the 6×6 glowstick at (330, 320).
        let i = w.index(21, 20);
        w.tiles[i] = tr_core::tile::Tile {
            kind: 740,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = glow(GLOWSTICK);
        p.pos = Vec2::new(330.0, 320.0);
        p.vel = Vec2::new(6.0, 0.0);
        let mut rng = Recorder { draws: vec![] };
        light_movement(&mut p, &w, &mut rng);
        assert!(!p.active, "the toy-breaker kill (`:17924`)");
        assert_eq!(p.time_left, 0, "Kill() zeroes timeLeft (`:71767-71799`)");
        assert_eq!(
            rng.draws,
            vec![(0, 3)],
            "Kill() does not return — the Next(3) roll still runs"
        );
        assert!(
            (p.vel.x - (-1.2)).abs() < 1e-6,
            "the 50 bounce still runs: 6 × -0.2, got {}",
            p.vel.x
        );
    }

    #[test]
    fn the_fairy_flip_resolves_the_effective_ai_style_170() {
        // `Projectile.cs:25065-25068` — `if (type == 870 && this.ai[1] > 0f)
        // { aiStyle = 170; }`: once flipped, the `Shimmer()` arm
        // `else if (aiStyle == 14 || aiStyle == 16)` (`:22633-22640`) must
        // no longer match the fairy.
        let mut p = glow(FAIRY_GLOWSTICK);
        assert_eq!(effective_ai_style(&p), 14, "pre-flip: the row style");
        p.ai[1] = 1.0;
        let w = air();
        let mut rng = Recorder { draws: vec![] };
        glowstick_step(&mut p, &w, &mut rng);
        assert!(p.local_ai[2] > 0.0, "the flip latch");
        assert_eq!(effective_ai_style(&p), 170, "post-flip: C# aiStyle 170");
        for k in [GLOWSTICK, STICKY_GLOWSTICK, SPELUNKER_GLOWSTICK, BOUNCY_GLOWSTICK, RAINBOW_GLOWSTICK] {
            let q = glow(k);
            assert_eq!(effective_ai_style(&q), 14, "kind {k} keeps 14");
        }
        assert_eq!(effective_ai_style(&glow(FLARE)), 33, "flares keep 33");
    }

    #[test]
    fn the_flare_fades_alpha_by_50_and_snapshots_its_velocity() {
        // `:27366-27373` + `:27424-27434`.
        let mut p = glow(FLARE);
        p.alpha = 255;
        p.vel = Vec2::new(6.0, 0.0);
        let mut w = air();
        let mut rng = Recorder { draws: vec![] };
        flare_step(&mut p, &mut w, &mut rng);
        assert_eq!(p.alpha, 205);
        // In flight: ai[0]/ai[1] snapshot the velocity, localAI[1] counts.
        assert_eq!(p.ai[0], 6.0);
        assert_eq!(p.ai[1], 0.0);
        assert_eq!(p.local_ai[1], 1.0);
        // The rotation is atan2(ai[1], ai[0]) + 1.57 = 0 + 1.57.
        assert!((p.rot - 1.57).abs() < 1e-6);
    }

    #[test]
    fn the_flare_sticks_on_a_blocked_move_and_zeroes_damage() {
        // `:18636-18651` (the stick) + `:27450` (damage = 0 once stuck).
        let mut w = air();
        for y in 0..64 {
            let i = w.index(21, y);
            w.tiles[i] = tr_core::tile::Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = glow(FLARE);
        p.pos = Vec2::new(330.0, 320.0);
        p.vel = Vec2::new(6.0, 0.0);
        p.damage = 5;
        let mut rng = Recorder { draws: vec![] };
        flare_movement(&mut p, &mut w, &mut rng, 0);
        // Stuck: localAI[0] = 1, velocity zero, position advanced by the
        // last velocity (the dry stick branch).
        assert_eq!(p.local_ai[0], 1.0);
        assert_eq!(p.vel, Vec2::ZERO);
        assert_eq!(rng.draws, vec![(0, 3)]);
        // The next AI tick sees the stuck state and zeroes the damage.
        flare_step(&mut p, &mut w, &mut rng);
        assert_eq!(p.damage, 0);
    }

    /// c18279 — the blocked flare cuts tile 484 unconditionally and the
    /// `TileID.Sets.CrackedBricks` (481-483) cells on the `Next(3) == 0`
    /// roll (`Projectile.cs:17926-18001`); both cuts sit ahead of the
    /// aiStyle-33 stick.
    #[test]
    fn the_blocked_flare_cuts_tile_484_and_cracked_bricks() {
        let mut w = air();
        for y in 0..64 {
            let i = w.index(21, y);
            w.tiles[i] = tr_core::tile::Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        // (21, 19) is inside the cut box ((pos + vel ± 1) box) but outside the
        // 6x6 collision box at (330, 320): 484 there, a cracked brick at
        // (20, 19); both rows 19..21 of the box.
        for (tx, ty, kind) in [(21, 19, 484u16), (20, 19, 481u16)] {
            let i = w.index(tx, ty);
            w.tiles[i] = tr_core::tile::Tile {
                kind,
                ..Default::default()
            };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut p = glow(FLARE);
        p.pos = Vec2::new(330.0, 320.0);
        p.vel = Vec2::new(6.0, 0.0);
        p.damage = 5;
        let mut rng = Recorder { draws: vec![] };
        flare_movement(&mut p, &mut w, &mut rng, 0);
        assert_eq!(rng.draws, vec![(0, 3)], "the :17964 Next(3) roll");
        assert!(
            !w.tile(21, 19).unwrap().active(),
            "the 484 sword cut (`:17926-17963`)"
        );
        assert!(
            !w.tile(20, 19).unwrap().active(),
            "the cracked brick cut on the 0 roll (`:17964-18001`)"
        );
        assert_eq!(p.local_ai[0], 1.0, "the flare still sticks");
    }

    /// c18277/c18278 — C# keeps the moving collision probe in the local
    /// `vector`: `position` is untouched in the `> num2` hoik loop and
    /// UpdatePosition integrates `velocity` once (`Projectile.cs:17725-17862`,
    /// `:20460-20467`). A 6x6 flare at 10 px/tick in open air ends at 330+10.
    #[test]
    fn the_fast_dry_flare_integrates_its_position_once() {
        let mut w = air();
        let mut p = glow(FLARE);
        p.pos = Vec2::new(330.0, 320.0);
        p.vel = Vec2::new(10.0, 0.0);
        let mut rng = Recorder { draws: vec![] };
        flare_movement(&mut p, &mut w, &mut rng, 0);
        assert!((p.pos.x - 340.0).abs() < 1e-4, "moved once, got {}", p.pos.x);
        assert_eq!(p.pos.y, 320.0);
        assert!((p.vel.x - 10.0).abs() < 1e-6);
        assert!(rng.draws.is_empty(), "open air draws nothing");
    }

    /// c18274 — a fast WET flare takes the single wet `TileCollision` arm
    /// (`Projectile.cs:17626-17713`), never the dry `> num2` hoik loop: the
    /// box collides once and `UpdatePosition` adds `wetVelocity` (velocity x
    /// 0.5) once.
    #[test]
    fn the_fast_wet_flare_takes_the_single_wet_collision() {
        let mut w = air();
        let mut p = glow(FLARE);
        p.pos = Vec2::new(330.0, 320.0);
        p.vel = Vec2::new(10.0, 0.0);
        p.wet = true;
        let mut rng = Recorder { draws: vec![] };
        flare_movement(&mut p, &mut w, &mut rng, 0);
        assert!(
            (p.pos.x - 335.0).abs() < 1e-4,
            "one wet half-step (10 x 0.5), got {}",
            p.pos.x
        );
        assert!((p.vel.x - 10.0).abs() < 1e-6, "the post-collision velocity");
        assert!(rng.draws.is_empty(), "open air draws nothing");
    }

    #[test]
    fn the_light_item_arms_draw_no_rand_in_open_air() {
        // The AI arms are RNG-free (the dust skips); only a blocked move
        // rolls. A full flight tick in open air consumes nothing.
        let mut w = air();
        for k in GLOWSTICK_KINDS {
            let mut p = glow(k);
            let mut rng = Recorder { draws: vec![] };
            glowstick_step(&mut p, &w, &mut rng);
            assert!(rng.draws.is_empty(), "kind {k} drew in open air");
        }
        for k in FLARE_KINDS {
            let mut p = glow(k);
            let mut rng = Recorder { draws: vec![] };
            flare_step(&mut p, &mut w, &mut rng);
            assert!(rng.draws.is_empty(), "kind {k} drew in open air");
        }
    }

    // ---- the W4-g78 spelunker attach witnesses (research/77 §1) ----

    /// A scripted stream handing back the Next(4) gate draws in order (the
    /// spelunker_helper Scripted precedent) — the attach path's roll count
    /// is pinned without a seed hunt.
    struct SpotRng {
        draws: Vec<i32>,
        pos: usize,
        ranges: Vec<(i32, i32)>,
    }
    impl tr_core::loot::DropRng for SpotRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            let d = self.draws[self.pos];
            self.pos += 1;
            d
        }
        fn next_float(&mut self) -> f32 {
            unreachable!("the spot path draws no floats")
        }
    }

    fn ore_world() -> World {
        let mut w = World::new("t".into(), 80, 80);
        let i = w.index(40, 40);
        w.tiles[i].kind = 6; // copper ore — spelunkable
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        w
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

    /// `Projectile.cs:25069-25081` — the 473 counter-wrap calls
    /// AddSpotToCheck on the 10th tick ONLY, behind the distance gate; the
    /// helper's Next(4) rides the caller's stream. Ticks 1-9 draw nothing.
    #[test]
    fn w4_g78_the_473_head_attaches_on_the_counter_wrap() {
        let w = ore_world();
        let mut p = glow(SPELUNKER_GLOWSTICK);
        p.pos = Vec2::new(40.0 * 16.0, 40.0 * 16.0); // centre tile (40, 40)
        p.vel = Vec2::ZERO;
        let mut helper = crate::spelunker_helper::SpelunkerProjectileHelper::default();
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = spawn_ctx(&w);
        let mut rng = SpotRng { draws: vec![0; 7], pos: 0, ranges: vec![] };
        for _ in 0..9 {
            let spot = SpelunkerSpot {
                helper: &mut helper,
                player_center: Some(p.pos),
                screen_width: 1280.0,
                net_mode_ok: true,
                dust: &mut dust,
                dust_ctx: &ctx,
            };
            glowstick_head_inner(&mut p, &w, Some(spot), &mut rng);
        }
        assert_eq!(rng.pos, 0, "ticks 1-9: no wrap, no rolls");
        assert!(!dust.slots().iter().any(|d| d.active));
        let spot = SpelunkerSpot {
            helper: &mut helper,
            player_center: Some(p.pos),
            screen_width: 1280.0,
            net_mode_ok: true,
            dust: &mut dust,
            dust_ctx: &ctx,
        };
        glowstick_head_inner(&mut p, &w, Some(spot), &mut rng);
        assert_eq!(p.local_ai[0], 0.0, "the counter wrapped");
        assert_eq!(
            rng.ranges,
            vec![
                (0, 4),
                (0, 12),
                (0, 12),
                (-20, 21),
                (-20, 21),
                (0, 3),
                (-20, 21)
            ],
            "the Next(4) gate + the six inline NewDust draws"
        );
        assert_eq!(
            dust.slots().iter().filter(|d| d.active).count(),
            1,
            "the 0-roll spawned the 204 dust into the pool"
        );
        assert_eq!(dust.slot(0).dust_type, 204);
        assert_eq!(dust.slot(0).fade_in, 0.75);
    }

    /// `:25069` — `Main.netMode != 2` gates the WHOLE 473 block: on the
    /// server the counter does not even tick (the C# skips the increment).
    #[test]
    fn w4_g78_the_server_skips_the_whole_473_block() {
        let w = ore_world();
        let mut p = glow(SPELUNKER_GLOWSTICK);
        let mut helper = crate::spelunker_helper::SpelunkerProjectileHelper::default();
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = spawn_ctx(&w);
        let mut rng = SpotRng { draws: vec![], pos: 0, ranges: vec![] };
        for _ in 0..12 {
            let spot = SpelunkerSpot {
                helper: &mut helper,
                player_center: Some(p.pos),
                screen_width: 1280.0,
                net_mode_ok: false,
                dust: &mut dust,
                dust_ctx: &ctx,
            };
            glowstick_head_inner(&mut p, &w, Some(spot), &mut rng);
        }
        assert_eq!(p.local_ai[0], 0.0, "the counter never ticks on the server");
        assert_eq!(rng.pos, 0);
        assert!(!dust.slots().iter().any(|d| d.active));
    }

    /// `:27442-27449` — the 1008 stuck arm calls AddSpotToCheck EVERY stuck
    /// tick (no counter); the position dedupe means the SECOND tick rolls
    /// nothing (the helper's `_positionsChecked`), and the damage zeroes.
    #[test]
    fn w4_g78_the_1008_stuck_arm_checks_every_tick_deduped() {
        // A 200-row world: `Collision.SolidCollision` clamps its scan to
        // `maxTilesY - 40` (`Collision.cs:2700-2710`), so an 80-row fixture
        // (cap 40) can never see row 40 and the flare always "un-sticks".
        let mut w = World::new("t".into(), 80, 200);
        // The flare's 6x6 box at px (640, 640) sits INSIDE tile (40, 40):
        // make that cell stone so SolidCollision keeps it stuck; move the
        // ore to (41, 40) — still inside the ±30 window + radius.
        let i = w.index(40, 40);
        w.tiles[i].kind = 1;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let i = w.index(41, 40);
        w.tiles[i].kind = 6;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = glow(SPELUNKER_FLARE);
        p.pos = Vec2::new(40.0 * 16.0, 40.0 * 16.0);
        p.vel = Vec2::ZERO;
        p.local_ai[0] = 1.0; // stuck
        p.local_ai[1] = 30.0;
        let mut helper = crate::spelunker_helper::SpelunkerProjectileHelper::default();
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = spawn_ctx(&w);
        let mut rng = SpotRng { draws: vec![0; 7], pos: 0, ranges: vec![] };
        let spot = SpelunkerSpot {
            helper: &mut helper,
            player_center: Some(Vec2::new(40.0 * 16.0, 40.0 * 16.0)),
            screen_width: 1280.0,
            net_mode_ok: true,
            dust: &mut dust,
            dust_ctx: &ctx,
        };
        flare_step_with_spot(&mut p, &mut w, &mut rng, Some(spot));
        assert_eq!(p.local_ai[0], 1.0, "the flare stays stuck on the stone");
        assert_eq!(rng.pos, 7, "the first stuck tick scans (gate + six dust draws)");
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 1);
        assert_eq!(dust.slot(0).dust_type, 204);
        assert_eq!(p.damage, 0, "the stuck arm zeroes the damage");
        // The second stuck tick: the SAME centre is deduped — no rolls.
        let spot = SpelunkerSpot {
            helper: &mut helper,
            player_center: Some(Vec2::new(40.0 * 16.0, 40.0 * 16.0)),
            screen_width: 1280.0,
            net_mode_ok: true,
            dust: &mut dust,
            dust_ctx: &ctx,
        };
        flare_step_with_spot(&mut p, &mut w, &mut rng, Some(spot));
        assert_eq!(rng.pos, 7, "the repeat position rolls nothing");
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 1);
    }

    /// The distance gate at the attach seam: a player beyond
    /// screenWidth + 480 px refuses the scan (no rolls, no dust) even on
    /// the counter wrap.
    #[test]
    fn w4_g78_the_attach_distance_gate_refuses_far_players() {
        let w = ore_world();
        let mut p = glow(SPELUNKER_GLOWSTICK);
        p.pos = Vec2::new(40.0 * 16.0, 40.0 * 16.0);
        p.local_ai[0] = 9.0; // wraps this tick
        let mut helper = crate::spelunker_helper::SpelunkerProjectileHelper::default();
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = spawn_ctx(&w);
        let mut rng = SpotRng { draws: vec![], pos: 0, ranges: vec![] };
        let spot = SpelunkerSpot {
            helper: &mut helper,
            // 2000 px away > 1280 + 480 = 1760.
            player_center: Some(Vec2::new(40.0 * 16.0 + 2000.0, 40.0 * 16.0)),
            screen_width: 1280.0,
            net_mode_ok: true,
            dust: &mut dust,
            dust_ctx: &ctx,
        };
        glowstick_head_inner(&mut p, &w, Some(spot), &mut rng);
        assert_eq!(p.local_ai[0], 0.0, "the counter still wraps");
        assert_eq!(rng.pos, 0, "the gate refused the scan");
        assert!(!dust.slots().iter().any(|d| d.active));
    }

    /// c18281 — the pass-level wiring: `ProjectilePool::update_dust`'s real
    /// aiStyle-14 arm supplies the pool-owned `SpelunkerSpot` to the 473 head,
    /// so the counter wrap draws the helper's `Next(4)` on the pass stream
    /// (`Projectile.cs:25069-25081`) and the `== 0` roll spawns the 204
    /// spelunker dust into the pass's `DustPool` (`SpelunkerProjectileHelper.cs:58-61`).
    struct ZeroRng {
        ranges: Vec<(i32, i32)>,
    }
    impl tr_core::loot::DropRng for ZeroRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            min
        }
        fn next_float(&mut self) -> f32 {
            0.0
        }
    }

    #[test]
    fn w4_g78_the_live_dispatch_supplies_the_spelunker_spot() {
        let mut w = World::new("t".into(), 80, 200);
        let i = w.index(40, 40);
        w.tiles[i].kind = 6; // copper ore — spelunkable
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut pool = crate::projectile::ProjectilePool::new();
        let slot = pool
            .spawn_with_data(SPELUNKER_GLOWSTICK, 40.0 * 16.0, 40.0 * 16.0, 0.0, 0.0, 0, 0.0)
            .unwrap();
        pool.slots_mut()[slot].local_ai[0] = 9.0; // wraps this tick
        let mut pl = crate::player::Player::spawn(&w);
        pl.x = 40.0 * 16.0;
        pl.y = 40.0 * 16.0;
        let mut npcs: Vec<crate::npc::Npc> = Vec::new();
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        };
        let mut rng = ZeroRng { ranges: vec![] };
        pool.update_dust(
            &mut w,
            &mut npcs,
            None,
            None,
            Some(&mut pl),
            crate::projectile::YoyoInputs::default(),
            crate::projectile::FlailInputs::default(),
            &mut rng,
            0,
            true,
            &mut dust,
            &ctx,
        );
        assert!(
            rng.ranges.contains(&(0, 4)),
            "the live 473 head drew the helper's Next(4); draws: {:?}",
            rng.ranges
        );
        assert!(
            dust.slots().iter().any(|d| d.active && d.dust_type == 204),
            "the 0-roll spawned the 204 spelunker dust into the pass pool"
        );
    }

    /// C0411 — `Projectile.cs:17803`/`:17926`/`:17964`/`:19879`: the flare's
    /// `SwitchTiles` and cut gates compare `p.owner` with `Main.myPlayer`
    /// (`local_owner`), not a hardcoded 0. With `local_owner == 1`, an
    /// owner-1 flare queues its tail/per-step switches and cuts its blocked
    /// 484/cracked tiles; an owner-0 flare is treated as remote.
    #[test]
    fn a5_c0411_flare_owner_gates_use_local_owner() {
        // Tail SwitchTiles (`:19879`): open air, moved box.
        let w = air();
        for (owner, local, expect) in [(1u8, 1u8, true), (0, 1, false), (1, 0, false)] {
            let mut p = glow(FLARE);
            p.owner = owner;
            p.pos = Vec2::new(330.0, 320.0);
            p.vel = Vec2::new(6.0, 0.0);
            let mut rng = Recorder { draws: vec![] };
            flare_movement(&mut p, &mut w.clone(), &mut rng, local);
            assert_eq!(
                !p.wants_boulder_switches.is_empty(),
                expect,
                "tail SwitchTiles owner {owner} local_owner {local}"
            );
        }
        // Blocked-move cuts (`:17926`/`:17964`): owner == local_owner cuts.
        let build = || {
            let mut w = air();
            for y in 0..64 {
                let i = w.index(21, y);
                w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
            for (tx, ty, kind) in [(21, 19, 484u16), (20, 19, 481u16)] {
                let i = w.index(tx, ty);
                w.tiles[i] = tr_core::tile::Tile { kind, ..Default::default() };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
            w
        };
        let mut cut = glow(FLARE);
        cut.owner = 1;
        cut.friendly = true;
        cut.damage = 5;
        cut.pos = Vec2::new(330.0, 320.0);
        cut.vel = Vec2::new(6.0, 0.0);
        let mut w_cut = build();
        let mut rng = Recorder { draws: vec![] };
        flare_movement(&mut cut, &mut w_cut, &mut rng, 1);
        assert!(!w_cut.tile(21, 19).unwrap().active(), "owner-1 flare cuts 484 locally");
        assert!(!w_cut.tile(20, 19).unwrap().active(), "owner-1 flare cuts cracked brick");
        assert_eq!(rng.draws, vec![(0, 3)], "the cut roll still runs");

        let mut remote = glow(FLARE);
        remote.owner = 1;
        remote.friendly = true;
        remote.damage = 5;
        remote.pos = Vec2::new(330.0, 320.0);
        remote.vel = Vec2::new(6.0, 0.0);
        let mut w_remote = build();
        let mut rng_r = Recorder { draws: vec![] };
        flare_movement(&mut remote, &mut w_remote, &mut rng_r, 0);
        assert!(w_remote.tile(21, 19).unwrap().active(), "remote flare cuts no tiles");
        assert!(w_remote.tile(20, 19).unwrap().active(), "remote flare cuts no bricks");
        assert!(
            remote.wants_cut_kill_drops.is_empty(),
            "remote flare queues no cut drops"
        );
        assert_eq!(rng_r.draws, vec![(0, 3)], "the Next(3) roll is still consumed");
    }
}