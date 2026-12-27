//! `Main.cs` `Dust.NewDust*` draw-site batch 2 (the research/64 census
//! sites 12-16).
//!
//! Batch ledger (C# `Dust.NewDust*` line = site id):
//! - 23174 — `DrawNPCDirect`'s `type == 36` bone-arm chain, the j == 1
//!   hand-tip puff (type 5, `Main.cs:23129-23178`).
//! - 23257 — `DrawNPCDirect`'s `aiStyle >= 33 && <= 36` bone-arm chain,
//!   the k == 1 hand-tip puff (type 6, `Main.cs:23219-23261`).
//! - 25302 / 25314 / 25318 — `DrawNPCDirect`'s `type == 398` Moon Lord
//!   core arm, three of the four `flag8`-gated type-6 puffs
//!   (`Main.cs:25267-25330`; the fourth, `:25322`, is g13's site 17).
//!
//! PP4: the old batch also duplicated `TeleportEffect` cases 10/11/13,
//! which had already landed canonically in `teleport_dust.rs` (g11) —
//! those copies were dead (zero callers) and are removed here. The two
//! bone-arm chains are now WIRED from the `render/tiles.rs` NPC pass via
//! [`spawn_bone_arm_dust`], so the Skeletron hand / Prime limb tip puffs
//! actually spawn; the Moon Lord core arm stays dead-gated.
//!
//! ## RNG contract
//!
//! * The two bone-arm sites are DRAW-path (`DrawNPCs`, called at
//!   `Main.cs:65108`/`:65124` — outside every `SwapRandom`). [`spawn_bone_arm_dust`] is
//!   called from `render/tiles.rs` with the frame's `main_rand` (the
//!   `Main.rand` stand-in): never a simulation stream. The `NewDust`
//!   internals therefore roll on `main_rand`, exactly like the C#.
//!   The C# gate `FocusHelper.AllowMiscDustEffects` (`FocusHelper.cs:39`,
//!   read at `Main.cs:23170`/`:23253` = `!WorldUpdateStepper.DrawnThisUpdate`)
//!   is the `allow_misc_dust` parameter; `render/tiles.rs` passes
//!   `allow_misc_dust` (fed in `app/frame/draw.rs` as
//!   `!stepper.drawn_this_update`), NOT its `emit_effects` flag (the
//!   `_isActiveAndNotPaused` stand-in).
//! * The Moon Lord puffs are draw-path too; the dead `flag8` gate means
//!   no stream ever moves on the live path.
//! * Known ordering deviation (A05-0113): in C# the bone-arm puffs
//!   (`DrawNPCDirect`, `Main.cs:23174`/`:23257`) and the Tavernkeep ale-toss
//!   burst (`DrawNPCExtras`, `:28069`/`:28072`) run per NPC inside ONE
//!   descending-slot `DrawNPCs` walk (`:22748`). The port calls
//!   [`spawn_bone_arm_dust`] from the tile pass (`render/tiles.rs`) and
//!   lifts `main_dust::tavernkeep_ale_feed` to the per-frame feed
//!   (`app/frame/draw.rs`), so every bone-arm puff rolls before every ale
//!   burst. Accepted deviation until the DrawNPCs/DrawNPCExtras feeds are
//!   unified (a cross-file per-NPC interleave over `&mut [Npc]`).
//!
//! The bone-arm SPRITE draws (`TextureAssets.BoneArm`/`BoneArm2`/
//! `BoneArm3`, the `localAI[3]` pick) remain the staged geometry plan
//! [`bone_arm_sprites`]; `render/entities.rs` draws the Prime arm bones.
//! WRITTEN NOT RUN (code-only mode): the witnesses below are compiled by
//! the merge-verify wave, not executed here.
#![allow(dead_code)]

use glam::Vec2;
use tr_core::particles::{Color, DustPool, DustRng, SpawnCtx};
use tr_core::unified_random::UnifiedRandom;
use tr_core::World;

/// One leg of the shared two-hop bone-arm walk
/// (`Main.cs:23131-23154` / `:23221-23244`, identical in both arms):
/// advances `v` by the normalised hop toward the head and returns
/// `(draw_pos, dx, dy, norm)`. `draw_pos` is the arm sprite's anchor
/// (the post-hop `vector5`/`vector7`); `dx`/`dy` are the PRE-normalisation
/// deltas (the puff's speeds are these × 0.02) and `norm` the reach
/// factor. The HEAD halves are INTEGER (`(float)(width / 2)`); the sqrt
/// runs in f64 over the f32 sum of squares, the divide in f32.
fn bone_arm_leg(
    v: &mut Vec2,
    j: usize,
    side: f32,
    head_x: f32,
    head_y: f32,
    head_width: i32,
    head_height: i32,
) -> (Vec2, f32, f32, f32) {
    let mut dx = head_x + (head_width / 2) as f32 - v.x;
    let mut dy = head_y + (head_height / 2) as f32 - v.y;
    // `:23134-23154`/`:23224-23244` — the per-leg pull + reach.
    let reach = if j == 0 {
        dx -= 200.0 * side;
        dy += 130.0;
        92.0f32
    } else {
        dx -= 50.0 * side;
        dy += 80.0;
        60.0f32
    };
    let norm = reach / ((dx * dx + dy * dy) as f64).sqrt() as f32;
    v.x += dx * norm;
    v.y += dy * norm;
    (*v, dx, dy, norm)
}

/// The bone-arm chain's SPRITE half (sites 12/13's render twin,
/// `Main.cs:23155-23164` / `:23245-23247`): one rotated arm quad per leg at
/// the post-hop anchor, `rotation = atan2(dy, dx) - 1.57`, origin the
/// BoneArm frame centre, scale 1, no flip. STAGED like the dust half —
/// the wiring wave resolves the head snapshot (`Main.npc[(int)ai[1]]`)
/// and the sheet, then pushes these. Returns `(anchor, rotation)` per
/// leg; the caller maps the sheet + tint (`Lighting.GetColor` at the
/// anchor's tile, `:23156`/`:23246`) and the sheet pick — the type-36
/// arm reads `localAI[3] == 1` → BoneArm3, else BoneArm
/// (`:23157-23164`); the Prime-limb arm always draws BoneArm2
/// (`:23247`), both at BoneArm's frame size/origin. Draw-only, no RNG
/// — the geometry is the SAME walk the dust rides ([`bone_arm_leg`]),
/// so the two halves never diverge.
pub fn bone_arm_sprites(
    hand_x: f32,
    hand_y: f32,
    hand_width: f32,
    side: f32,
    head_x: f32,
    head_y: f32,
    head_width: i32,
    head_height: i32,
) -> [(Vec2, f32); 2] {
    let mut v = Vec2::new(hand_x + hand_width * 0.5 - 5.0 * side, hand_y + 20.0);
    let mut out = [(Vec2::ZERO, 0.0f32); 2];
    for j in 0..2 {
        let (pos, dx, dy, norm) =
            bone_arm_leg(&mut v, j, side, head_x, head_y, head_width, head_height);
        // `:23155`/`:23245` — the arm's rotation about its centre;
        // C# `(float)Math.Atan2(num15, num14) - 1.57f` (`Main.cs:23155`)
        // is a DOUBLE atan2 narrowed to f32, not an f32 atan2.
        out[j] = (pos, (dy as f64).atan2(dx as f64) as f32 - 1.57);
        // `:23165-23168`/`:23248-23251` — the j == 0 midpoint advance
        // (the second leg's anchor starts half a hop further along).
        if j == 0 {
            v.x += dx * norm / 2.0;
            v.y += dy * norm / 2.0;
        }
    }
    out
}

/// Sites 12/13 — the shared bone-arm chain geometry
/// (`Main.cs:23129-23178` / `:23219-23261`, identical walks): the
/// two-hop tether from the hand's shoulder toward the head, then the
/// j/k == 1 tip puff. `side` is `ai[0]` (±1), the head snapshot is
/// `Main.npc[(int)ai[1]]` (the caller resolves the slot). The C#'s
/// `width / 2` / `height / 2` on the HEAD are INTEGER halves
/// (`(float)(Main.npc[..].width / 2)`); the hand's `width * 0.5f` is
/// float. The normaliser is `reach / (float)Math.Sqrt(dx*dx + dy*dy)`
/// — the sum of squares in f32, the sqrt in f64, the divide in f32.
/// The j == 0 leg advances the anchor by HALF the hop (the draw rides
/// the midpoint); the j == 1 leg advances by the FULL hop minus
/// (16, 6) and spawns — gated by `FocusHelper.AllowMiscDustEffects`.
/// The speeds are the PRE-normalisation deltas × 0.02. The sprite
/// draws are ported as the staged geometry plan [`bone_arm_sprites`]
/// (W4-g12 render-sweep-2) — the wiring wave pushes the quads.
fn bone_arm_chain<R: DustRng>(
    hand_x: f32,
    hand_y: f32,
    hand_width: f32,
    side: f32,
    head_x: f32,
    head_y: f32,
    head_width: i32,
    head_height: i32,
    allow_misc_dust: bool,
    dust_type: i32,
    scale: f32,
    rng: &mut R,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    // `:23131`/`:23221` — the shoulder anchor.
    let mut v = Vec2::new(hand_x + hand_width * 0.5 - 5.0 * side, hand_y + 20.0);
    for j in 0..2 {
        let (_, dx, dy, norm) = bone_arm_leg(&mut v, j, side, head_x, head_y, head_width, head_height);
        // The arm sprite draw sits here ([`bone_arm_sprites`], no RNG).
        if j == 0 {
            // `:23165-23168`/`:23248-23251` — the midpoint advance.
            v.x += dx * norm / 2.0;
            v.y += dy * norm / 2.0;
        } else if allow_misc_dust {
            // `:23171-23176`/`:23254-23259` — the tip puff.
            v.x += dx * norm - 16.0;
            v.y += dy * norm - 6.0;
            let idx = dust.new_dust(
                rng,
                ctx,
                world,
                v,
                30,
                10,
                dust_type,
                dx * 0.02,
                dy * 0.02,
                0,
                Color::default(),
                scale,
            );
            dust.slot_mut(idx).no_gravity = true;
        }
    }
}

/// Site 12 — `DrawNPCDirect`'s `type == 36` arm (`Main.cs:23129-23178`):
/// the Skeletron hand's BoneArm chain, the j == 1 type-5 puff (30×10
/// box, scale 2). Draw-path: the wiring feeds the draw thread's stream
/// (the leaf/TrySparkling precedent), never a stage stream. Type 5 is
/// `DangerousDust` — the pool's ChildSafety arm rides verbatim.
pub fn skeletron_hand_bone_dust<R: DustRng>(
    hand_x: f32,
    hand_y: f32,
    hand_width: f32,
    side: f32,
    head_x: f32,
    head_y: f32,
    head_width: i32,
    head_height: i32,
    allow_misc_dust: bool,
    rng: &mut R,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    bone_arm_chain(
        hand_x, hand_y, hand_width, side, head_x, head_y, head_width, head_height,
        allow_misc_dust, 5, 2.0, rng, dust, ctx, world,
    );
}

/// Site 13 — `DrawNPCDirect`'s `aiStyle >= 33 && <= 36` arm
/// (`Main.cs:23219-23261`): the four Prime limbs' BoneArm2 chain, the
/// k == 1 type-6 puff (30×10 box, scale 2.5). Same geometry as site 12;
/// no `localAI[3]` texture branch (BoneArm2 always). The caller gates
/// on the limb's aiStyle (the port's `NpcKind::ai_style()`,
/// `npc/data.rs:2334-2340`); the type-36 hand rides aiStyle 12
/// (`npc/data.rs:2305`), so the two arms never double-spawn for one NPC.
pub fn prime_limb_bone_dust<R: DustRng>(
    hand_x: f32,
    hand_y: f32,
    hand_width: f32,
    side: f32,
    head_x: f32,
    head_y: f32,
    head_width: i32,
    head_height: i32,
    allow_misc_dust: bool,
    rng: &mut R,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    bone_arm_chain(
        hand_x, hand_y, hand_width, side, head_x, head_y, head_width, head_height,
        allow_misc_dust, 6, 2.5, rng, dust, ctx, world,
    );
}

/// PP4 wiring — resolve the Skeletron hand / Prime limb head and run the
/// bone-arm dust chain for every live NPC. Called from `render/tiles.rs`'
/// NPC pass with the frame's `Main.rand` stream and the draw-side
/// `FocusHelper.AllowMiscDustEffects` stand-in (`allow_misc_dust`).
/// No-op when the gate is closed (zero draws, zero RNG).
pub(crate) fn spawn_bone_arm_dust<R: DustRng>(
    npcs: &[crate::npc::Npc],
    rng: &mut R,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    allow_misc_dust: bool,
) {
    if !allow_misc_dust {
        return;
    }
    // `Main.cs:22748` — `for (num = maxNPCs - 1; num >= 0; num--)`: C#
    // walks slot order DESCENDING, so the per-puff `Next()` deals go to the
    // highest slots first (the render/entities.rs R-23 convention).
    for n in npcs.iter().rev() {
        // `Main.cs:22752-22755` — `active && type > 0 && type < NPCID.Count
        // && !hide` (the port's dense roster uses `hp > 0` for `active`;
        // `behindTiles` only routes which of the two C# DrawNPCs passes draws
        // the NPC, and this port emits the chain once per frame, so it stays
        // pass-neutral here).
        if n.hp <= 0 || n.hide {
            continue;
        }
        // `Main.cs:22754` — `npc[num].position += npc[num].netOffset`
        // wraps the DrawNPC call; the head read inside the chain stays raw.
        let (limb_x, limb_y) = (n.x + n.net_offset.x, n.y + n.net_offset.y);
        match n.kind {
            crate::npc::NpcKind::SkeletronHand
            | crate::npc::NpcKind::PrimeCannon
            | crate::npc::NpcKind::PrimeSaw
            | crate::npc::NpcKind::PrimeVice
            | crate::npc::NpcKind::PrimeLaser => {}
            _ => continue,
        }
        // `Main.cs:22747,22866` — the DrawNPCs screen-rect cull: the
        // ±800px-inflated screen box must intersect the NPC's integer rect
        // (`MustAlwaysDraw` = 113,114,115,116,125,126 holds no bone-arm
        // type, so the rect test is the gate).
        let (cw, ch) = n.size();
        let (nx, ny) = (limb_x as i32, limb_y as i32);
        let (rx, ry) = (
            ctx.screen_position.x as i32 - 800,
            ctx.screen_position.y as i32 - 800,
        );
        let (rw, rh) = (
            ctx.screen_size.x as i32 + 1600,
            ctx.screen_size.y as i32 + 1600,
        );
        if !(nx < rx + rw && rx < nx + cw as i32 && ny < ry + rh && ry < ny + ch as i32) {
            continue;
        }
        // `Main.cs:23134-23135`/`:23224-23225` — `Main.npc[(int)ai[1]]`.
        // The port's hand spawn writes the head's stable `uid + 1` into
        // `ai[1]` (`world_sim/npcs.rs`), so the hand resolves by uid; an
        // unresolved id keeps the C# empty-slot (0, 0, 0, 0) read (the
        // `render/entities.rs` `skeletron_hand_head` convention, c19761).
        // A05-0023: a Prime limb's spawn writes the head's roster index
        // (`world_sim/npcs.rs` `limb.ai[1] = i as f32`), but the dense
        // roster compacts on death (`retain`), so that raw index can go
        // stale or point at another NPC. Resolve like the Prime arm-bone
        // sprites (`render/entities.rs`): the slot only counts when it is a
        // live `SkeletronPrime`, else fall back to the live head.
        let head = if n.kind == crate::npc::NpcKind::SkeletronHand {
            if n.ai[1] < 0.0 {
                None
            } else {
                let id = n.ai[1] as u32;
                npcs.iter().find(|c| c.uid != 0 && c.uid + 1 == id)
            }
        } else {
            let slot = if n.ai[1] >= 0.0 {
                npcs.get(n.ai[1] as usize)
                    .filter(|c| c.kind == crate::npc::NpcKind::SkeletronPrime && c.hp > 0)
            } else {
                None
            };
            slot.or_else(|| {
                npcs.iter()
                    .find(|c| c.kind == crate::npc::NpcKind::SkeletronPrime && c.hp > 0)
            })
        };
        let (hw, _hh) = n.size();
        let (head_x, head_y, head_w, head_h) = head.map_or((0.0f32, 0.0f32, 0i32, 0i32), |c| {
            let (w, h) = c.size();
            (c.x, c.y, w as i32, h as i32)
        });
        // `Main.cs:23134-23135`/`:23224-23225` — the C# delta is the head's
        // POSITION plus ONE integer half; `bone_arm_leg` adds that half, so
        // pass the top-left here (do not pre-add it).
        if n.kind == crate::npc::NpcKind::SkeletronHand {
            skeletron_hand_bone_dust(
                limb_x, limb_y, hw, n.ai[0], head_x, head_y, head_w, head_h,
                allow_misc_dust, rng, dust, ctx, world,
            );
        } else {
            prime_limb_bone_dust(
                limb_x, limb_y, hw, n.ai[0], head_x, head_y, head_w, head_h,
                allow_misc_dust, rng, dust, ctx, world,
            );
        }
    }
}

/// Sites 14/15/16 — `DrawNPCDirect`'s `type == 398` Moon Lord core arm
/// (`Main.cs:25267-25330`), the first three of the four `flag8`-gated
/// type-6 puffs (the fourth, `:25322`, is g13's). The caller resolves
/// the arm geometry (the 397-hand scan + `vector32`/`vector33`, the
/// shared enclosing-arm context cited in both batches): `anchor` =
/// `vector32` (`center2 + (220,-60) * side`), `pull` = `vector33`
/// (`(hand.Center + (0,76) - vector32) * 0.5`), `center` = `center2`.
/// C# order: site 14 at `anchor + pull` BEFORE the arm sprite draw,
/// sites 15 (`anchor`) and 16 (`center`) AFTER it — no RNG between
/// them but the pool internals, so the dust-stream order is 14/15/16.
/// **`flag8` is dead** (`Main.cs:25269`, never set true): the live
/// caller passes `false` and nothing spawns or draws.
pub fn moon_lord_core_dust(
    flag8: bool,
    anchor: Vec2,
    pull: Vec2,
    center: Vec2,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) {
    if !flag8 {
        return;
    }
    // `:25302` — before the arm draw.
    let idx = dust.new_dust(rng, ctx, world, anchor + pull, 0, 0, 6, 0.0, 0.0, 0, Color::default(), 1.0);
    dust.slot_mut(idx).no_gravity = true;
    // The arm sprite draw sits here (unported, no RNG).
    // `:25314` — after the arm draw.
    let idx = dust.new_dust(rng, ctx, world, anchor, 0, 0, 6, 0.0, 0.0, 0, Color::default(), 1.0);
    dust.slot_mut(idx).no_gravity = true;
    // `:25318`.
    let idx = dust.new_dust(rng, ctx, world, center, 0, 0, 6, 0.0, 0.0, 0, Color::default(), 1.0);
    dust.slot_mut(idx).no_gravity = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World::new("g12".into(), 200, 200)
    }

    /// A permissive ctx: the whole world on-screen, the full budget —
    /// the pool never culls (the e2 scratch convention).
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

    fn active(pool: &DustPool) -> Vec<usize> {
        (0..6000).filter(|&i| pool.slot(i).active).collect()
    }

    /// W4-g12 site 12: the bone-arm chain's two-hop geometry pins the
    /// tip puff's position/speeds; the AllowMiscDustEffects gate blocks
    /// the spawn AND every draw when false.
    #[test]
    fn w4_g12_site12_bone_arm_geometry_and_gate() {
        let w = world();
        let c = ctx();
        // Hand at (600,500), 52 wide, side +1; head at (800,400), 60×60.
        let (hx, hy, hw, side) = (600.0f32, 500.0f32, 52.0f32, 1.0f32);
        let (tx, ty, tw, th) = (800.0f32, 400.0f32, 60i32, 60i32);
        // Hard-coded C#-derived chain for this fixture (Main.cs:23131-23176,
        // f32 ops with a f64 Math.Sqrt/Atan2): leg-0 anchor
        // (641.19513, 609.75610), leg-1 anchor (691.17932, 609.81171);
        // leg-1 pre-normalisation deltas (128.70734, -144.63416) → speeds
        // × 0.02 = (2.5741467, -2.892683); post-hop tip after the (16,6)
        // nudge (715.06604, 558.98926). Pinned, NOT re-derived from
        // `bone_arm_leg`, so a shared formula error cannot slip through.
        let tip = Vec2::new(715.06604, 558.98926);
        let (ddx, ddy) = (128.70734f32, -144.63416f32);
        assert_eq!((ddx * 0.02f32, ddy * 0.02f32), (2.5741467f32, -2.892683f32));
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(23);
        skeletron_hand_bone_dust(hx, hy, hw, side, tx, ty, tw, th, true, &mut rng, &mut pool, &c, &w);
        let act = active(&pool);
        assert_eq!(act.len(), 1, "only the j==1 leg spawns");
        let d = pool.slot(act[0]);
        // The C# spawn tuple: 30×10 box at `tip`, speeds (ddx, ddy) × 0.02;
        // `Dust.NewDust` jitters the position by +4..+29 / +4..+9
        // (`Dust.cs:177-178`) and the velocity by ±2.
        assert!(d.position.x >= tip.x + 4.0 && d.position.x <= tip.x + 29.0);
        assert!(d.position.y >= tip.y + 4.0 && d.position.y <= tip.y + 9.0);
        assert!((d.velocity.x - 2.5741467).abs() <= 2.0);
        assert!((d.velocity.y + 2.892683).abs() <= 2.0);
        // Mirror the single spawn's internals at the pinned position.
        let mut mp = DustPool::new();
        let mut mr = UnifiedRandom::new(23);
        let mi = mp.new_dust(&mut mr, &c, &w, tip, 30, 10, 5, ddx * 0.02, ddy * 0.02, 0, Color::default(), 2.0);
        let m = mp.slot(mi);
        // Type 5 is DangerousDust: the pool's ChildSafety arm may re-type
        // to 16 — both pools ride the same stream, so the records agree.
        assert_eq!(d.dust_type, m.dust_type);
        assert_eq!(d.position, m.position);
        assert_eq!(d.velocity, m.velocity);
        assert_eq!(d.scale, m.scale);
        assert!(d.no_gravity);
        assert_eq!(rng, mr, "one spawn's internals, nothing else");
        // The closed gate: zero spawns, zero draws.
        let mut pool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(23);
        skeletron_hand_bone_dust(hx, hy, hw, side, tx, ty, tw, th, false, &mut rng2, &mut pool2, &c, &w);
        assert!(active(&pool2).is_empty());
        assert_eq!(rng2, UnifiedRandom::new(23), "the gate blocks every draw");
    }

    /// W4-g12 site 13: the Prime-limb twin — type 6, scale 2.5, the same
    /// geometry; type 6 rides the pool's per-type tweak arm (the extra
    /// Next(-10,6) + the ×0.3/×0.7 folds) on the same stream.
    #[test]
    fn w4_g12_site13_prime_limb_type6_scale25() {
        let w = world();
        let c = ctx();
        let (hx, hy, hw, side) = (700.0f32, 450.0f32, 52.0f32, -1.0f32);
        let (tx, ty, tw, th) = (600.0f32, 350.0f32, 70i32, 80i32);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(29);
        prime_limb_bone_dust(hx, hy, hw, side, tx, ty, tw, th, true, &mut rng, &mut pool, &c, &w);
        let act = active(&pool);
        assert_eq!(act.len(), 1);
        let d = pool.slot(act[0]);
        assert_eq!(d.dust_type, 6, "type 6 is not DangerousDust");
        assert!(d.no_gravity);
        // The tweak arm's scale fold: rolled scale × 2.5 × 0.7.
        assert!(d.scale > 0.0 && d.scale <= 1.21 * 2.5 * 0.7 + 1e-4);
        // Hard-coded C#-derived chain for this fixture (Main.cs:23221-23261):
        // leg-0 anchor (813.91522, 509.86310), leg-1 anchor
        // (798.75830, 509.92502); leg-1 pre-normalisation deltas
        // (-170.37280, -59.794617) → speeds × 0.02 = (-3.4074559,
        // -1.1958923); post-hop tip after the (16,6) nudge
        // (726.14380, 484.05542). Pinned, not re-derived.
        let tip = Vec2::new(726.14380, 484.05542);
        let (ddx, ddy) = (-170.37280f32, -59.794617f32);
        assert_eq!((ddx * 0.02f32, ddy * 0.02f32), (-3.4074559f32, -1.1958923f32));
        assert!(d.position.x >= tip.x + 4.0 && d.position.x <= tip.x + 29.0);
        assert!(d.position.y >= tip.y + 4.0 && d.position.y <= tip.y + 9.0);
        // Mirror the internals + the type-6 arm at the pinned tuple.
        let mut mp = DustPool::new();
        let mut mr = UnifiedRandom::new(29);
        let mi = mp.new_dust(&mut mr, &c, &w, tip, 30, 10, 6, ddx * 0.02, ddy * 0.02, 0, Color::default(), 2.5);
        assert_eq!(d.position, mp.slot(mi).position);
        assert_eq!(d.velocity, mp.slot(mi).velocity);
        assert_eq!(d.scale, mp.slot(mi).scale);
        assert_eq!(rng, mr);
    }

    /// PP4 — the render-pass helper resolves the head and runs the bone
    /// chain for both the Skeletron hand and a Prime limb; the closed gate
    /// spawns nothing and draws no RNG.
    #[test]
    fn pp4_spawn_bone_arm_dust_wires_the_hand_and_the_prime_limb() {
        use crate::npc::{Npc, NpcKind};
        let w = world();
        let c = ctx();
        let mut head = Npc::new(NpcKind::SkeletronHead, 800.0, 400.0, 0, 0.0);
        head.hp = 100;
        let mut hand = Npc::new(NpcKind::SkeletronHand, 600.0, 500.0, 1, 0.0);
        hand.hp = 100;
        hand.ai[0] = 1.0;
        hand.ai[1] = 1.0;
        let mut prime = Npc::new(NpcKind::PrimeSaw, 600.0, 500.0, 2, 0.0);
        prime.hp = 100;
        prime.ai[0] = -1.0;
        prime.ai[1] = 3.0;
        let mut prime_head = Npc::new(NpcKind::SkeletronPrime, 800.0, 400.0, 3, 0.0);
        prime_head.hp = 100;
        // The head lives at the limb's `ai[1]` slot (`Main.npc[(int)ai[1]]`).
        let list = [hand, head, prime, prime_head];
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(23);
        let mut closed = UnifiedRandom::new(23);
        spawn_bone_arm_dust(&list, &mut closed, &mut pool, &c, &w, false);
        assert!(active(&pool).is_empty(), "closed gate: no puffs");
        assert_eq!(closed, UnifiedRandom::new(23), "closed gate: no draws");
        spawn_bone_arm_dust(&list, &mut rng, &mut pool, &c, &w, true);
        let live = active(&pool);
        assert_eq!(live.len(), 2, "one hand puff + one Prime limb puff");
        for &i in &live {
            let d = pool.slot(i);
            assert!(d.no_gravity);
            assert!(matches!(d.dust_type, 5 | 6));
        }
    }

    /// W4-g12 sites 14/15/16: the dead flag8 gate spawns nothing and
    /// draws nothing; the open gate (never live in 1.4.6.2) spawns the
    /// three type-6 noGravity puffs at the cited positions in order.
    #[test]
    fn w4_g12_ml_core_dead_gate_and_open_shape() {
        let w = world();
        let c = ctx();
        let anchor = Vec2::new(1000.0, 600.0);
        let pull = Vec2::new(40.0, -30.0);
        let center = Vec2::new(900.0, 650.0);
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(31);
        moon_lord_core_dust(false, anchor, pull, center, &mut rng, &mut pool, &c, &w);
        assert!(active(&pool).is_empty(), "flag8 is dead — no spawns");
        assert_eq!(rng, UnifiedRandom::new(31), "flag8 is dead — no draws");
        moon_lord_core_dust(true, anchor, pull, center, &mut rng, &mut pool, &c, &w);
        let act = active(&pool);
        assert_eq!(act.len(), 3);
        for &i in &act {
            let d = pool.slot(i);
            assert_eq!(d.dust_type, 6);
            assert!(d.no_gravity);
        }
        // The 0×0 box still rolls the default block: position = arg +
        // Next(1) + 4 (`Dust.cs:177-178`) — mirror each spawn exactly.
        let mut mp = DustPool::new();
        let mut mr = UnifiedRandom::new(31);
        for (k, pos) in [anchor + pull, anchor, center].iter().enumerate() {
            let mi = mp.new_dust(&mut mr, &c, &w, *pos, 0, 0, 6, 0.0, 0.0, 0, Color::default(), 1.0);
            assert_eq!(pool.slot(act[k]).position, mp.slot(mi).position);
            assert_eq!(pool.slot(act[k]).velocity, mp.slot(mi).velocity);
            assert_eq!(pool.slot(act[k]).scale, mp.slot(mi).scale);
        }
        assert_eq!(rng, mr, "three spawns' internals, nothing else");
    }

    /// W4-g12 render-sweep-2: the bone-arm SPRITE half's anchors and
    /// rotations match the C# walk (`Main.cs:23155-23168`), and the
    /// second leg's anchor is the dust tip's anchor BEFORE the (16,6)
    /// nudge — the two halves ride the same `bone_arm_leg` geometry.
    #[test]
    fn w4_g12_sweep2_bone_arm_sprite_anchors_and_rotations() {
        let (hx, hy, hw, side) = (600.0f32, 500.0f32, 52.0f32, 1.0f32);
        let (tx, ty, tw, th) = (800.0f32, 400.0f32, 60i32, 60i32);
        let sprites = bone_arm_sprites(hx, hy, hw, side, tx, ty, tw, th);
        // Hard-coded C#-derived walk for the 600,500/800,400 fixture
        // (Main.cs:23131-23168, f32 ops with a f64 Math.Sqrt/Atan2):
        // leg-0 anchor (641.19513, 609.75610), rot -0.22051811;
        // leg-1 anchor (691.17932, 609.81171), rot -2.41359949. Pinned,
        // not re-derived from `bone_arm_leg`.
        let want = [
            (Vec2::new(641.19513, 609.75610), -0.22051811f32),
            (Vec2::new(691.17932, 609.81171), -2.4135995f32),
        ];
        for j in 0..2 {
            assert!(
                (sprites[j].0 - want[j].0).length() < 1e-3,
                "leg {j} anchor {:?} vs C# {:?}",
                sprites[j].0,
                want[j].0
            );
            assert!(
                (sprites[j].1 - want[j].1).abs() < 1e-5,
                "leg {j} rotation {} vs C# {}",
                sprites[j].1,
                want[j].1
            );
        }
        // The second sprite anchor + the (16,6) nudge IS the dust tip
        // position the site-12 witness pins (the shared walk).
        let w = world();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(23);
        skeletron_hand_bone_dust(hx, hy, hw, side, tx, ty, tw, th, true, &mut rng, &mut pool, &c, &w);
        let act = active(&pool);
        assert_eq!(act.len(), 1);
        // The C# advances the j==1 anchor by the leg hop for the sprite
        // (691.17932, 609.81171 + hop (39.88669, -44.82244)), then advances
        // by the SAME hop again before the -16/-6 puff
        // (`Main.cs:23131-23176`) — hard-coded tip (715.06604, 558.98926).
        let tip_base = Vec2::new(715.06604, 558.98926);
        // The pool's NewDust jitters the position by Next(30-4)+4 /
        // Next(10-4)+4 (`Dust.cs:177-178`) — the tip is within the box.
        let p = pool.slot(act[0]).position;
        assert!(p.x >= tip_base.x + 4.0 && p.x <= tip_base.x + 29.0, "tip x in the 30-box");
        assert!(p.y >= tip_base.y + 4.0 && p.y <= tip_base.y + 9.0, "tip y in the 10-box");
    }

    /// c6366/c6367/c6368 — the DrawNPCs cull (`Main.cs:22747,22752,22866`):
    /// hidden or offscreen limbs spawn nothing and consume zero `main_rand`;
    /// `net_offset` shifts the limb position (`:22754`), the head stays raw.
    #[test]
    fn bone_arm_dust_draw_npcs_cull_hide_and_net_offset() {
        use crate::npc::{Npc, NpcKind};
        let w = world();
        let c = ctx();
        let head = {
            let mut h = Npc::new(NpcKind::SkeletronHead, 800.0, 400.0, 0, 0.0);
            h.hp = 100;
            h
        };
        let mut hidden = Npc::new(NpcKind::SkeletronHand, 600.0, 500.0, 1, 0.0);
        hidden.hp = 100;
        hidden.ai[0] = 1.0;
        hidden.ai[1] = 0.0;
        hidden.hide = true;
        let mut off = Npc::new(NpcKind::SkeletronHand, 5000.0, 500.0, 2, 0.0);
        off.hp = 100;
        off.ai[0] = 1.0;
        off.ai[1] = 0.0;
        let list = [head.clone(), hidden, off];
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(23);
        spawn_bone_arm_dust(&list, &mut rng, &mut pool, &c, &w, true);
        assert!(active(&pool).is_empty(), "hidden/offscreen limbs spawn nothing");
        assert_eq!(rng, UnifiedRandom::new(23), "the cull consumes no RNG");

        let mut a = Npc::new(NpcKind::SkeletronHand, 600.0, 500.0, 3, 0.0);
        a.hp = 100;
        a.ai[0] = 1.0;
        a.ai[1] = 0.0;
        a.net_offset = Vec2::new(37.0, -11.0);
        let mut b = a.clone();
        b.net_offset = Vec2::ZERO;
        b.x += 37.0;
        b.y -= 11.0;
        let mut pa = DustPool::new();
        let mut ra = UnifiedRandom::new(23);
        spawn_bone_arm_dust(&[head.clone(), a], &mut ra, &mut pa, &c, &w, true);
        let mut pb = DustPool::new();
        let mut rb = UnifiedRandom::new(23);
        spawn_bone_arm_dust(&[head, b], &mut rb, &mut pb, &c, &w, true);
        let (aa, ab) = (active(&pa), active(&pb));
        assert_eq!(aa.len(), 1);
        assert_eq!(ab.len(), 1);
        assert_eq!(pa.slot(aa[0]).position, pb.slot(ab[0]).position);
        assert_eq!(pa.slot(aa[0]).velocity, pb.slot(ab[0]).velocity);
        assert_eq!(ra, rb);
    }

    /// A05-0023 — a Prime limb's `ai[1]` is a dense-roster index from spawn
    /// time, which goes stale once the roster compacts (`retain`). The dust
    /// head resolve must filter by a live `SkeletronPrime` and fall back to
    /// the live head, matching `render/entities.rs`'s arm-bone sprite path.
    #[test]
    fn a05_0023_prime_limb_head_resolves_after_roster_compaction() {
        use crate::npc::{Npc, NpcKind};
        let w = world();
        let c = ctx();
        let mut head = Npc::new(NpcKind::SkeletronPrime, 800.0, 400.0, 0, 0.0);
        head.hp = 100;
        // After compaction the head sits at slot 0 and the limb at slot 1,
        // but the limb's spawn-time `ai[1]` still says 1 (its own slot — a
        // non-head NPC the old raw `npcs.get(1)` read would aim the chain at).
        let mut limb = Npc::new(NpcKind::PrimeSaw, 600.0, 500.0, 1, 0.0);
        limb.hp = 100;
        limb.ai[0] = -1.0;
        limb.ai[1] = 1.0;
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(23);
        spawn_bone_arm_dust(&[head.clone(), limb.clone()], &mut rng, &mut pool, &c, &w, true);
        let live = active(&pool);
        assert_eq!(live.len(), 1, "the stale slot must fall back to the live head");
        // Mirror the chain aimed at the real head (the sprite path's head).
        let (hw, hh) = head.size();
        let (lw, _lh) = limb.size();
        let mut mp = DustPool::new();
        let mut mr = UnifiedRandom::new(23);
        prime_limb_bone_dust(
            600.0, 500.0, lw, -1.0,
            head.x, head.y, hw as i32, hh as i32,
            true, &mut mr, &mut mp, &c, &w,
        );
        let mact = active(&mp);
        assert_eq!(mact.len(), 1);
        let (d, m) = (pool.slot(live[0]), mp.slot(mact[0]));
        assert_eq!(d.position, m.position);
        assert_eq!(d.velocity, m.velocity);
        assert_eq!(d.scale, m.scale);
        assert_eq!(rng, mr);

        // The slot branch itself still resolves directly when `ai[1]` points
        // at the live head.
        let mut direct = limb;
        direct.ai[1] = 0.0;
        let mut pool2 = DustPool::new();
        let mut rng2 = UnifiedRandom::new(23);
        spawn_bone_arm_dust(&[head, direct], &mut rng2, &mut pool2, &c, &w, true);
        let live2 = active(&pool2);
        assert_eq!(live2.len(), 1);
        assert_eq!(pool2.slot(live2[0]).position, m.position);
        assert_eq!(pool2.slot(live2[0]).velocity, m.velocity);
        assert_eq!(rng2, mr);
    }
}
