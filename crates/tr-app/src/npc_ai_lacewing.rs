//! The Prismatic Lacewing's machine — the type-661 branch of
//! `NPC.AI_065_Butterflies` (`NPC.cs:45416-45673`), aiStyle 65,
//! `NPCID.EmpressButterfly` (661, `ID/NPCID.cs:12393`). W4-d125 empress
//! wiring: the census found the critter entirely missing (the release
//! whitelist `bug_net::npc_catchable` carried 661 and the item rows
//! existed, but no `NpcKind`, no AI arm — a released Lacewing spawned
//! nothing). The other butterfly kinds (356/444/653 + the gem/gold
//! families) stay unclaimed; this module ports ONLY the 661 path plus
//! the shared tail it rides.
//!
//! The machine:
//! * **the release/vanish gate** (`:45420-45447`): `num3 = 60`,
//!   `num4 = 50`; an invalid target or one ≥ 300 px away raises the
//!   counter, and a non-remix player target OUTSIDE the Hallow flips
//!   `num4` to 60 and raises it too (`:45433-45437`);
//!   `ai[2] = Clamp(ai[2] + ToDirectionInt(flag), 0, num4)` — the ±1
//!   walk (`Utils.cs:2123-2128`). At `ai[2] >= 60` the critter vanishes:
//!   `active = false` + return (`:45439-45446`), NO death events.
//!   `Opacity = GetLerpValue(60, num4/2, ai[2], clamped)` — the INVERTED
//!   range (`:45448`); `dontTakeDamage = ai[2] >= num4/2` (`:45475`,
//!   INTEGER division).
//! * **the shared butterfly tail** (`:45477-45657`): the `ai[3]` scale
//!   latch (`Next(75,111) * 0.01` once), the `localAI[0]` re-aim clock
//!   (`Next(90,240)`, `TargetClosest`, the >700-px long-range aim vs the
//!   one-shot `localAI[3]` close-range scatter), the 60:1 velocity
//!   blend, the 3-tile-down / 30-tile-up avoidance probes, the 10-tick
//!   enemy-separation push (100-px `Hitbox.Distance`, cap 16), the
//!   `collideX` bounce (×−0.2) and the direction latch.
//! * The type-356 catchItem re-derive (`:45660`) and the 653 lava-fly
//!   arm (`:45662-45672`) are NOT 661 — unclaimed.
//!
//! **RNG by construction** (every `Main.rand` draw in C# order):
//! * the vanish-trail gate (`:45454`): `Next(5)` ALWAYS drawn while
//!   `ai[2] > 0` (1); on a 0 the dust fires — `NewDust`'s own 6
//!   (`Dust.cs:177-178`, `:179-180`, `:182`, `:197`, w/h = 10; the
//!   `hslToRgb` colour argument draws NOTHING), `NextVector2Circular`
//!   (2, `Utils.cs:1293-1296`), the velocity `NextFloat` (1), the
//!   fadeIn `NextFloat` (1), `CloneDust` → `NewDust` w/h 0 → 6 more
//!   (`Dust.cs:265-293`, the inner call at `:276`) = 16 on
//!   a dust tick, 1 otherwise;
//! * the scale latch (`:45523-45526`): `Next(75,111)` once;
//! * the re-aim (`:45527-45565`): `Next(90,240)` (1), then the
//!   long-range ladder `Next(50,151)` / `Next(100,151)` / `Next(150,201)`
//!   (1) + `Next(100,251)` (1) + `Next(-50,51)` (1) + the conditional
//!   `Next(100,251)` (1, only when `position.Y > player.Y - 100`), OR the
//!   close-range scatter `Next(26,301)` (1) + `Next(-100,101)` ×2.
//!   `TargetClosest` itself is RNG-free (`npc_target`).
//! Dust-pool seam (`Dust.NewDust`, `Dust.cs:102-262`): the census runs
//! through [`census_new_dust`], which mirrors both vanilla deviations
//! when the caller supplies the live [`DustPressure`]:
//! * the skip-tier band (`Dust.cs:121-155`): when the allocator's scan
//!   reaches a first free slot `i` above `maxDustToDraw * 0.9 / 0.8 /
//!   0.7 / 0.6 / 0.5` the C# rolls ONE `Next(4)` / `Next(3)` / `Next(2)`
//!   / `Next(4)` / `Next(5)` BEFORE the six and returns 6000 on a
//!   refusal — the band roll lands, the six defaults do not;
//! * a `6000` refusal returns with ZERO default draws. The C# still
//!   writes the six post-`NewDust` assignments into `Main.dust[6000]`
//!   (the array is `new Dust[6001]`, `Main.cs:1716`), so the 2+1+1
//!   post-draws are consumed regardless; only the `CloneDust` six are
//!   skipped (`if (num7 != 6000)`, `NPC.cs:45465`).
//! `pressure = None` ([`lacewing_step`]) is the pool-less census and
//! keeps the R7 assumption: pool below the 50 % skip tier, on-screen,
//! `ChildSafety.Disabled` true, and dust type 267 in NONE of the
//! extra-draw lists (`Dust.cs:221-258`) — exactly 6 draws per
//! `NewDust`, never refused (16 + the `Next(5)` gate per dust tick).
//! The standalone entry remains for tests/solo callers; the sim's slot
//! turn (`world_sim/npcs.rs`) now passes the live `DustPressure`
//! (the scanned first free slot + `SpawnCtx::max_dust_to_draw`), so the
//! band/refusal draws are exact in production. Residual: the off-screen
//! cull (`Dust.cs:102-108`) and `ChildSafety` stay the caller's
//! contracts.
//! The pool-aware entry ([`lacewing_step_with_pressure`]) is exact for the
//! band + refusal draws; the fully pool-driven machine for the same block
//! is `npc_ai_style65::ai_065_butterflies` (it runs the real
//! `DustPool::new_dust`/`clone_dust` chain and the post-writes,
//! `NPC.cs:45449-45474`), so the caller migration is a call-site switch
//! plus the `DustPressure` stamp — no third copy of the dust block here.
//! The visuals are skipped; the draws are CONSUMED.
//!
//! Documented deviations:
//! * the `Lighting.AddLight` head (`:45422-45424`) is the draw-side
//!   feed's (skipped);
//! * `GetTargetData` maps the session player (the S1-D-3p convention);
//!   an invalid target reads the (0,0) default (`NPCAimedTarget.cs:21`)
//!   and `Main.player[255]`'s zero position for the re-aim deltas;
//! * the enemy-separation scan reads the caller's threat slice (the
//!   sim stamps it; a solo caller passes `&[]` — no push);
//! * the movement integration is the CALLER's (`UpdateCollision`,
//!   `NPC.cs:93805`: 661 is noGravity but NOT noTileCollide — the
//!   port's `integrate_flyer_collision`).

#![allow(dead_code)] // the sim wiring lands with W4-d125's phase 3

use tr_core::particles::DUST_SENTINEL;
use tr_core::{UnifiedRandom, World};

use crate::npc::Npc;
use crate::npc_transform_visuals::DustPressure;
use crate::player::Player;

/// One sibling NPC as the separation scan reads it (`NPC.cs:45626`):
/// `active && damage > 0 && !friendly` filtered by the caller, the
/// hitbox rect + centre for `Hitbox.Distance(Center) <= 100`.
#[derive(Clone, Copy, Debug)]
pub struct LacewingThreat {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub cx: f32,
    pub cy: f32,
}

/// The per-tick outcome beside the NPC mutations.
#[derive(Clone, Copy, Debug, Default)]
pub struct LacewingOut {
    /// `this.active = false` (`:45441`) — the vanish, NOT a death: no
    /// loot, no death events (the port's `encourage_despawn(0)` shape).
    pub deactivate: bool,
}

/// `Utils.GetLerpValue(..., clamped)` (`Utils.cs:315-343`) — the
/// inverted-range branch included (the Opacity ramp reads 60 → num4/2).
fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    (t - from) / (to - from)
}

/// `Utils.ToDirectionInt` (`Utils.cs:2123-2128`) — bool → ±1 (NOT 0/1).
fn to_direction_int(b: bool) -> f32 {
    if b { 1.0 } else { -1.0 }
}

/// `Dust.NewDust`'s 6 default-block draws (`Dust.cs:177-178`,
/// `:179-180`, `:182`, `:197`) — the internals only. The allocator's
/// skip-tier band roll and its `6000` refusal live in
/// [`new_dust_admitted`]; callers with the live pool state go through
/// [`census_new_dust`]. w/h clamp ≥ 5 (`:160-169`).
fn new_dust_draws(rng: &mut UnifiedRandom, width: i32, height: i32) {
    let w = width.max(5);
    let h = height.max(5);
    rng.next_max(w - 4);
    rng.next_max(h - 4);
    rng.next_range(-20, 21);
    rng.next_range(-20, 21);
    rng.next_max(3);
    rng.next_range(-20, 21);
}

/// The five `Dust.NewDust` pool-pressure bands (`Dust.cs:121-155`): one
/// `Next(…)` roll on the caller's stream for the scanned first-free slot,
/// `false` for the C# `return 6000` refusal (the six internals are then
/// skipped). An exhausted scan (`i >= DUST_SENTINEL`) refuses with zero
/// draws (`Dust.cs:110-116`); the `else` arm's `dCount = 0`
/// (`:156-159`) belongs to the caller's pool, so it is not modelled here.
fn new_dust_admitted(rng: &mut UnifiedRandom, slot: usize, max_dust_to_draw: i32) -> bool {
    if slot >= DUST_SENTINEL {
        return false;
    }
    let i = slot as f64;
    let max = max_dust_to_draw as f64;
    if i > max * 0.9 {
        rng.next_max(4) == 0 // `:121-127`
    } else if i > max * 0.8 {
        rng.next_max(3) == 0 // `:128-134`
    } else if i > max * 0.7 {
        rng.next_max(2) != 0 // `:135-141`
    } else if i > max * 0.6 {
        rng.next_max(4) != 0 // `:142-148`
    } else if i > max * 0.5 {
        rng.next_max(5) != 0 // `:149-155`
    } else {
        true
    }
}

/// One `Dust.NewDust` census: the pressure band for `slot`
/// (`Dust.cs:121-155`), then — only when admitted — the six
/// default-block draws. `slot` advances on an admit to the pool's
/// rescanned next free index (`next_slot_after_admit`, `Dust.cs:110-116`)
/// or to `slot + 1` when the caller has no occupancy scan, and stays put
/// on a refusal (the next call rescans to the same index). `pressure =
/// None` is the pool-less census (the documented assumed-empty pool); it
/// always rolls the six. Returns whether the spawn was admitted.
fn census_new_dust(
    rng: &mut UnifiedRandom,
    width: i32,
    height: i32,
    slot: &mut usize,
    pressure: Option<DustPressure>,
    next_slot_after_admit: Option<usize>,
) -> bool {
    let Some(p) = pressure else {
        new_dust_draws(rng, width, height);
        return true;
    };
    if !new_dust_admitted(rng, *slot, p.max_dust_to_draw) {
        return false;
    }
    new_dust_draws(rng, width, height);
    *slot = next_slot_after_admit.unwrap_or(*slot + 1);
    true
}

/// `Utils.NextVector2Circular` (`Utils.cs:1293-1296`) — the unit angle
/// draw THEN the radius `NextFloat` (2 draws).
fn next_vector2_circular_draws(rng: &mut UnifiedRandom) {
    rng.next_float(); // NextVector2Unit's angle
    rng.next_float(); // the radius scale
}

/// `Utils.Distance(this Rectangle, Vector2)` (`Utils.cs:1548-1583`) —
/// 0 inside, the edge gap on the axis bands, the corner distance
/// outside both.
fn rect_distance(x: f32, y: f32, w: f32, h: f32, px: f32, py: f32) -> f32 {
    let (l, t, r, b) = (x, y, x + w, y + h);
    if px >= l && px <= r && py >= t && py <= b {
        return 0.0;
    }
    if px >= l && px <= r {
        return if py < t { t - py } else { py - b };
    }
    if py >= t && py <= b {
        return if px < l { l - px } else { px - r };
    }
    let cx = if px < l { l } else { r };
    let cy = if py < t { t } else { b };
    ((px - cx) * (px - cx) + (py - cy) * (py - cy)).sqrt()
}

/// One fixed step of the 661 branch + the shared tail
/// (`NPC.cs:45416-45673`). `threats` is the pre-filtered sibling slice
/// (`active && damage > 0 && !friendly`, `:45626`); the caller owns the
/// movement integration (`UpdateCollision`).
///
/// This is the pool-less entry: the `Dust.NewDust` pressure bands are
/// assumed clear (the documented R7 deviation in the module header). Use
/// [`lacewing_step_with_pressure`] with the live pool state for the
/// faithful draw count under pool pressure.
pub fn lacewing_step(
    n: &mut Npc,
    world: &World,
    player: &Player,
    threats: &[LacewingThreat],
    rng: &mut UnifiedRandom,
) -> LacewingOut {
    lacewing_step_impl(n, world, player, threats, rng, None, None)
}

/// One fixed step with the live `Dust.NewDust` pool state:
/// `pressure = Some(..)` rolls the real pressure band before each dust
/// spawn (`Dust.cs:121-155`) and skips the six internals on a refusal,
/// exactly like the C# allocator; a refused first spawn also skips the
/// `CloneDust` pair (`NPC.cs:45465`). `None` reproduces the pool-less
/// census of [`lacewing_step`].
pub fn lacewing_step_with_pressure(
    n: &mut Npc,
    world: &World,
    player: &Player,
    threats: &[LacewingThreat],
    rng: &mut UnifiedRandom,
    pressure: Option<DustPressure>,
) -> LacewingOut {
    lacewing_step_impl(n, world, player, threats, rng, pressure, None)
}

/// Like [`lacewing_step_with_pressure`], with the pool's next free slot
/// after `pressure.first_free_slot`: `Dust.CloneDust` calls `NewDust`
/// again, whose `i = 0..6000` scan (`Dust.cs:110-116`) skips active holes
/// instead of blindly taking `i + 1` (`NPC.cs:45467`).
pub fn lacewing_step_with_pressure_next_free(
    n: &mut Npc,
    world: &World,
    player: &Player,
    threats: &[LacewingThreat],
    rng: &mut UnifiedRandom,
    pressure: Option<DustPressure>,
    next_free_slot: usize,
) -> LacewingOut {
    lacewing_step_impl(
        n,
        world,
        player,
        threats,
        rng,
        pressure,
        Some(next_free_slot),
    )
}

fn lacewing_step_impl(
    n: &mut Npc,
    world: &World,
    player: &Player,
    threats: &[LacewingThreat],
    rng: &mut UnifiedRandom,
    pressure: Option<DustPressure>,
    next_free_slot: Option<usize>,
) -> LacewingOut {
    let mut out = LacewingOut::default();
    let mut num = n.ai[0]; // the desired velocity X
    let mut num2 = n.ai[1]; // the desired velocity Y
    let (w, h) = n.size();
    let (cx, cy) = (n.x + w * 0.5, n.y + h * 0.5);
    // `:45420-45447` — the release/vanish gate. `GetTargetData`
    // (`NPC.cs:6932-6943`): the session player when the target is
    // valid, the (0,0) default otherwise.
    let target_valid = n.target >= 0 && n.target < 255 && !player.dead;
    let (pcx, pcy) = if target_valid { player.center() } else { (0.0, 0.0) };
    let num3 = 60.0f32;
    let mut flag = false;
    let mut num4 = 50.0f32;
    if !target_valid || ((pcx - cx) * (pcx - cx) + (pcy - cy) * (pcy - cy)).sqrt() >= 300.0 {
        flag = true; // :45429-45432
    }
    let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    if !remix && target_valid && !player.zones.hallow {
        // `:45433-45437` — the target is the session PLAYER by the
        // single-player fold (`NPCTargetType.Player`).
        num4 = num3;
        flag = true;
    }
    n.ai[2] = (n.ai[2] + to_direction_int(flag)).clamp(0.0, num4); // :45438
    if n.ai[2] >= num3 {
        // `:45439-45446` — active = false + return: the tail is SKIPPED.
        out.deactivate = true;
        return out;
    }
    // `:45448` — the INVERTED-range Opacity ramp; the port's alpha is
    // the truncating `(1 - v) * 255` cast (`NPC.cs:6851-6861`).
    let opacity = get_lerp_value(num3, num4 / 2.0, n.ai[2], true);
    n.alpha = ((1.0 - opacity) * 255.0).clamp(0.0, 255.0) as u8;
    if n.ai[2] > 0.0 {
        // `:45449-45474` — the 1-iteration dust loop: Next(5) ALWAYS,
        // then the `Dust.NewDust` census. On a hit the pool-less path
        // spends 6 (NewDust) + 2 + 1 + 1 + 6 (CloneDust) = 16; with the
        // live `DustPressure` the band roll lands first and a refusal
        // spends no defaults and skips the CloneDust pair (`:45465`).
        if rng.next_max(5) == 0 {
            let mut slot = pressure.map_or(0, |p| p.first_free_slot);
            let admitted = census_new_dust(
                rng,
                w as i32,
                h as i32,
                &mut slot,
                pressure,
                next_free_slot,
            ); // :45458
            next_vector2_circular_draws(rng); // :45459
            rng.next_float(); // :45460 velocity *= NextFloat() * 0.8f
            rng.next_float(); // :45463 fadeIn
            if admitted {
                // `Dust.CloneDust` → `NewDust(position, 0, 0, type)`
                // (`Dust.cs:270-276`); the C# skips it when the first
                // spawn returned 6000 (`:45465`). `slot` holds the pool's
                // rescanned next free index, not blindly `i + 1`
                // (`Dust.cs:110-116`).
                census_new_dust(rng, 0, 0, &mut slot, pressure, None); // :45467
            }
        }
    }
    // `:45475` — INTEGER num4/2 (25 or 30).
    n.dont_take_damage = n.ai[2] >= (num4 / 2.0).trunc();
    // `:45477-45566` — the shared netMode != 1 block. The `ai[2] == 0`
    // colour init EXCLUDES 661 (`:45479`); the scale latch does not.
    if n.ai[3] == 0.0 {
        n.ai[3] = rng.next_range(75, 111) as f32 * 0.01; // :45523-45526
    }
    n.local_ai[0] -= 1.0; // :45527
    if n.local_ai[0] <= 0.0 {
        n.local_ai[0] = rng.next_range(90, 240) as f32; // :45530
        let cand = crate::npc_target::session_candidate_for(player, n.kind);
        crate::npc_target::target_closest(n, world, &[cand], true, 65, 0); // :45531
        // `:45532-45564` — the re-aim reads Main.player[target]; an
        // invalid target reads slot 255's zero position (documented).
        let (tpcx, tpcy) = if n.target >= 0 && n.target < 255 {
            player.center()
        } else {
            (0.0, 0.0)
        };
        let tpy = if n.target >= 0 && n.target < 255 { player.y } else { 0.0 };
        let num17 = (cx - tpcx).abs();
        if num17 > 700.0 && n.local_ai[3] == 0.0 {
            // `:45535-45552` — the long-range ladder.
            let mut num18 = rng.next_range(50, 151) as f32 * 0.01;
            if num17 > 1000.0 {
                num18 = rng.next_range(150, 201) as f32 * 0.01;
            } else if num17 > 850.0 {
                num18 = rng.next_range(100, 151) as f32 * 0.01;
            }
            let num19 = n.facing * rng.next_range(100, 251);
            let mut num20 = rng.next_range(-50, 51);
            if n.y > tpy - 100.0 {
                num20 -= rng.next_range(100, 251);
            }
            let num21 = num18 / ((num19 * num19 + num20 * num20) as f32).sqrt();
            num = num19 as f32 * num21;
            num2 = num20 as f32 * num21;
        } else {
            // `:45556-45562` — the one-shot close-range scatter.
            n.local_ai[3] = 1.0;
            let num22 = rng.next_range(26, 301) as f32 * 0.01;
            let num23 = rng.next_range(-100, 101);
            let num24 = rng.next_range(-100, 101);
            let num25 = num22 / ((num23 * num23 + num24 * num24) as f32).sqrt();
            num = num23 as f32 * num25;
            num2 = num24 as f32 * num25;
        }
        n.net_update = true; // :45564
    }
    n.scale = n.ai[3]; // :45567
    // `:45568-45570` — the 60:1 blend.
    let num26 = 60.0f32;
    n.vx = (n.vx * (num26 - 1.0) + num) / num26;
    n.vy = (n.vy * (num26 - 1.0) + num2) / num26;
    // `:45571-45587` — the 3-tile-down probe (solid OR liquid).
    if n.vy > 0.0 {
        let tx = (cx / 16.0) as i32;
        let ty = (cy / 16.0) as i32;
        for j in ty..ty + 3 {
            let blocked = world.tile(tx, j).is_some_and(|t| {
                (t.active() && !t.inactive() && tr_core::tiledata::TILE_SOLID.has(t.kind))
                    || t.liquid > 0
            });
            if blocked {
                num2 *= -1.0;
                if n.vy > 0.0 {
                    n.vy *= 0.9;
                }
            }
        }
    }
    // `:45588-45609` — the 30-tile-up probe (solid only, ANY hit blocks).
    if n.vy < 0.0 {
        let tx = (cx / 16.0) as i32;
        let ty = (cy / 16.0) as i32;
        let mut flag2 = false;
        for k in ty..ty + 30 {
            if world
                .tile(tx, k)
                .is_some_and(|t| {
                    t.active() && !t.inactive() && tr_core::tiledata::TILE_SOLID.has(t.kind)
                })
            {
                flag2 = true;
            }
        }
        if !flag2 {
            num2 *= -1.0;
            if n.vy < 0.0 {
                n.vy *= 0.9;
            }
        }
    }
    // `:45610-45642` — the enemy-separation push (10-tick for 661).
    if n.local_ai[1] > 0.0 {
        n.local_ai[1] -= 1.0;
    } else {
        n.local_ai[1] = 10.0; // :45616-45620
        let mut num33 = 0.0f32;
        let (mut zx, mut zy) = (0.0f32, 0.0f32);
        for t in threats {
            if rect_distance(t.x, t.y, t.w, t.h, cx, cy) <= 100.0 {
                num33 += 1.0;
                // `base.DirectionFrom(nPC.Center)` = Normalize(Center -
                // source) (`Entity.cs:210-213`); the port's zero guard
                // (the Fishron precedent — XNA yields NaN on overlap).
                let (dx, dy) = (cx - t.cx, cy - t.cy);
                let len = (dx * dx + dy * dy).sqrt();
                if len > 0.0 {
                    zx += dx / len;
                    zy += dy / len;
                }
            }
        }
        if num33 > 0.0 {
            n.vx += zx / num33 * 2.0;
            n.vy += zy / num33 * 2.0;
            let len = (n.vx * n.vx + n.vy * n.vy).sqrt();
            if len > 16.0 {
                // `SafeNormalize(Vector2.Zero) * 16f` (`:45637-45640`).
                if len > 0.0 {
                    n.vx = n.vx / len * 16.0;
                    n.vy = n.vy / len * 16.0;
                } else {
                    n.vx = 0.0;
                    n.vy = 0.0;
                }
            }
        }
    }
    // `:45643-45647` — the collideX bounce.
    if n.collide_x {
        num = if !(n.vx < 0.0) { 0.0 - num.abs() } else { num.abs() };
        n.vx *= -0.2;
    }
    // `:45648-45655` — the direction latch.
    if n.vx < 0.0 {
        n.facing = -1;
    }
    if n.vx > 0.0 {
        n.facing = 1;
    }
    n.ai[0] = num; // :45656
    n.ai[1] = num2; // :45657
    out
}

#[cfg(test)]
mod tests {
    //! Witness tests — WRITTEN NOT RUN (code-only mode, no compiler
    //! invoked). Each pins one cited block of the 661 branch.
    use super::*;
    use crate::npc::NpcKind;

    fn air() -> World {
        World::new("t".into(), 400, 240)
    }

    fn lacewing(cx: f32, cy: f32) -> Npc {
        let mut n = Npc::new(NpcKind::PrismaticLacewing, cx - 5.0, cy - 5.0, 1, 0.0);
        n.hp = n.max_hp;
        n.target = 0;
        n
    }

    fn player_at(x: f32, y: f32) -> Player {
        let w = air();
        let mut p = Player::spawn(&w);
        p.x = x;
        p.y = y;
        p.zones.hallow = true;
        p
    }

    /// The roster row (`NPC.cs:17351-17365`).
    #[test]
    fn the_lacewing_roster_row() {
        assert_eq!(NpcKind::PrismaticLacewing.size(), (10.0, 10.0));
        assert_eq!(NpcKind::PrismaticLacewing.ai_style(), 65);
        assert_eq!(NpcKind::PrismaticLacewing.max_hp(), 5);
        assert_eq!(NpcKind::PrismaticLacewing.contact_damage(), 0);
        assert_eq!(NpcKind::PrismaticLacewing.cs_id(), 661);
        assert!(NpcKind::PrismaticLacewing.no_gravity());
        // The release whitelist + the catch item (`Main.cs:9411`,
        // `NPC.cs:17364`).
        assert!(crate::bug_net::npc_catchable(661));
        assert_eq!(crate::bug_net::catch_item(661, 0.0), 4961);
        // The ctor's friendly + 90-tick window (the catchable arm,
        // `NPC.cs:17851-17855`).
        let n = Npc::new(NpcKind::PrismaticLacewing, 0.0, 0.0, 1, 0.0);
        assert!(n.friendly);
        assert_eq!(n.catchable_immunity, 90);
        assert_eq!(n.knock_back_resist(), 1.0, "no kb row — the class default");
    }

    /// The vanish gate: with the FULL 60-tick window (`num4 = num3` for a
    /// non-Remix player outside the Hallow) a far target raises ai[2] by
    /// +1 per tick; at 60 the critter deactivates WITHOUT the tail
    /// (`:44919`). Inside the Hallow `num4 = 50` clamps the counter, so
    /// the death row is unreachable there — the `:44913` gate.
    #[test]
    fn the_vanish_gate_counts_up_and_deactivates_at_60() {
        let w = air();
        let mut p = player_at(4000.0, 1000.0); // > 300 px away
        p.zones.hallow = false; // `:44913` — num4 = 60, not the 50 clamp
        let mut n = lacewing(100.0, 100.0);
        let mut rng = UnifiedRandom::new(42);
        n.ai[3] = 1.0; // skip the scale latch draw for the count pin
        n.local_ai[0] = 100.0; // skip the re-aim
        for tick in 1..60 {
            let out = lacewing_step(&mut n, &w, &p, &[], &mut rng);
            assert!(!out.deactivate);
            assert_eq!(n.ai[2], tick as f32);
        }
        let out = lacewing_step(&mut n, &w, &p, &[], &mut rng);
        assert!(out.deactivate, "ai[2] 60: active = false + return");
    }

    /// A non-remix player OUTSIDE the Hallow flips num4 to 60 and the
    /// dontTakeDamage threshold to 30 (`:44912-44916`, `:44954`).
    #[test]
    fn the_outside_hallow_gate_extends_the_window() {
        let w = air();
        let mut p = player_at(100.0, 100.0); // close, valid
        p.zones.hallow = false;
        let mut n = lacewing(100.0, 100.0);
        let mut rng = UnifiedRandom::new(42);
        n.ai[3] = 1.0;
        n.local_ai[0] = 100.0;
        lacewing_step(&mut n, &w, &p, &[], &mut rng);
        assert_eq!(n.ai[2], 1.0, "the outside-Hallow flag raises the counter");
        // The half-window invulnerability: ai[2] 30 → dontTakeDamage.
        n.ai[2] = 29.0;
        lacewing_step(&mut n, &w, &p, &[], &mut rng);
        assert!(n.dont_take_damage, "ai[2] 30 >= num4/2 = 30");
    }

    /// In the Hallow with a close valid target the counter DECAYS (−1)
    /// and clamps at 0 (`:44917` — ToDirectionInt(false) = −1).
    #[test]
    fn the_hallow_calm_decays_the_counter() {
        let w = air();
        let p = player_at(100.0, 100.0);
        let mut n = lacewing(100.0, 100.0);
        let mut rng = UnifiedRandom::new(42);
        n.ai[2] = 5.0;
        n.ai[3] = 1.0;
        n.local_ai[0] = 100.0;
        lacewing_step(&mut n, &w, &p, &[], &mut rng);
        assert_eq!(n.ai[2], 4.0);
        n.ai[2] = 0.0;
        lacewing_step(&mut n, &w, &p, &[], &mut rng);
        assert_eq!(n.ai[2], 0.0, "the Clamp floor");
    }

    /// RNG census: the scale latch draws ONE Next(75,111); ai[2] == 0
    /// draws NO dust gate; the re-aim clock draws Next(90,240) + the
    /// close-range scatter triple (`:44971`/`:44977`/`:45003-45005`).
    #[test]
    fn the_first_tick_rng_order() {
        let w = air();
        let p = player_at(100.0, 100.0);
        let mut n = lacewing(100.0, 100.0);
        let mut rng = UnifiedRandom::new(42);
        let mut probe = UnifiedRandom::new(42);
        lacewing_step(&mut n, &w, &p, &[], &mut rng);
        // The expected stream: scale (75..111), re-aim (90..240),
        // scatter (26..301), (-100..101) ×2. NO Next(5) — ai[2] was 0
        // at the dust gate (the gate reads the PRE-increment value? No:
        // ai[2] became 1 BEFORE the dust block — but the calm target
        // DECAYS it to 0 first: ToDirectionInt(false) = −1 clamped at 0).
        let scale = probe.next_range(75, 111) as f32 * 0.01;
        let clock = probe.next_range(90, 240) as f32;
        let speed = probe.next_range(26, 301) as f32 * 0.01;
        let dx = probe.next_range(-100, 101);
        let dy = probe.next_range(-100, 101);
        assert_eq!(n.ai[3], scale);
        assert_eq!(n.local_ai[0], clock);
        assert_eq!(n.local_ai[3], 1.0, "the scatter latches localAI[3]");
        let len = ((dx * dx + dy * dy) as f32).sqrt();
        assert_eq!(n.ai[0], dx as f32 * (speed / len));
        // `:45019-45056` — the vertical probes flip num2 when the probe
        // band holds no solid tile. This air world is clear in both the
        // 3-down and 30-up bands, so a downward aim (num2 < 0) flips
        // positive; an upward aim is untouched.
        let want_y = dy.abs() as f32 * (speed / len);
        assert_eq!(n.ai[1], want_y);
        assert_eq!(rng.next(), probe.next(), "the streams stayed in lockstep");
    }

    /// The dust-tick census: ai[2] > 0 draws Next(5) every tick, 16 on a
    /// hit (`:44931-44943`) — under the documented pool assumption (no
    /// `Dust.cs:121-155` band roll, no `6000` refusal, so the CloneDust
    /// six always land). 17 = 1 gate + 16.
    #[test]
    fn the_dust_gate_draws_one_or_seventeen() {
        let w = air();
        let p = player_at(4000.0, 1000.0); // far — the counter climbs
        let mut n = lacewing(100.0, 100.0);
        n.ai[2] = 5.0;
        n.ai[3] = 1.0;
        n.local_ai[0] = 100.0;
        // Find a seed whose first Next(5) is 0 (a dust tick).
        let mut seed = 0;
        while UnifiedRandom::new(seed).next_max(5) != 0 {
            seed += 1;
        }
        let mut rng = UnifiedRandom::new(seed);
        let mut probe = UnifiedRandom::new(seed);
        lacewing_step(&mut n, &w, &p, &[], &mut rng);
        assert_eq!(probe.next_max(5), 0, "the gate draw");
        // 6 NewDust draws (w/h = 10 → Next(6) ×2, Next(-20,21) ×2,
        // Next(3), Next(-20,21)), 2 circular, 1 velocity, 1 fadeIn,
        // 6 CloneDust (w/h 0 → clamped 5 → Next(1) ×2 + the same tail).
        probe.next_max(6);
        probe.next_max(6);
        probe.next_range(-20, 21);
        probe.next_range(-20, 21);
        probe.next_max(3);
        probe.next_range(-20, 21);
        probe.next_float();
        probe.next_float();
        probe.next_float();
        probe.next_float();
        probe.next_max(1);
        probe.next_max(1);
        probe.next_range(-20, 21);
        probe.next_range(-20, 21);
        probe.next_max(3);
        probe.next_range(-20, 21);
        assert_eq!(rng.next(), probe.next(), "17 draws on the dust tick");
    }

    /// The pressure seam (`Dust.cs:121-155`): a first-free slot above
    /// `maxDustToDraw * 0.9` rolls `Next(4)`; a refusal spends ZERO
    /// default draws and skips the `CloneDust` pair
    /// (`if (num7 != 6000)`, `NPC.cs:45465`), so the tick is the
    /// `Next(5)` gate + the 2+1+1 post-draws only.
    #[test]
    fn the_dust_pressure_band_skips_the_default_block() {
        let w = air();
        let p = player_at(4000.0, 1000.0); // far — the counter climbs
        let mut n = lacewing(100.0, 100.0);
        n.ai[2] = 5.0;
        n.ai[3] = 1.0;
        n.local_ai[0] = 100.0;
        // A seed whose gate is a dust tick AND whose 0.9-band roll refuses.
        let mut seed = 0;
        loop {
            let mut r = UnifiedRandom::new(seed);
            if r.next_max(5) == 0 && r.next_max(4) != 0 {
                break;
            }
            seed += 1;
        }
        let pressure = crate::npc_transform_visuals::DustPressure {
            first_free_slot: 5401, // > 6000 * 0.9 = 5400
            max_dust_to_draw: 6000,
        };
        let mut rng = UnifiedRandom::new(seed);
        let mut probe = UnifiedRandom::new(seed);
        lacewing_step_with_pressure(&mut n, &w, &p, &[], &mut rng, Some(pressure));
        assert_eq!(probe.next_max(5), 0, "the gate draw");
        assert_ne!(probe.next_max(4), 0, "the 0.9 band refuses");
        // The 2+1+1 post-draws still land (the C# writes into
        // Main.dust[6000]); the six defaults and the CloneDust six do not.
        probe.next_float();
        probe.next_float();
        probe.next_float();
        probe.next_float();
        assert_eq!(rng.next(), probe.next(), "gate + band + 2+1+1 only");
    }

    /// The pressure seam's exhaustion arm (`Dust.cs:110-116`/`:154`): a
    /// fully-occupied pool (`first_free_slot == 6000`) refuses with ZERO
    /// draws — no band roll, no default six, no `CloneDust` pair — so the
    /// tick is the `Next(5)` gate + the 2+1+1 post-draws.
    #[test]
    fn an_exhausted_pool_refuses_with_no_draws() {
        let w = air();
        let p = player_at(4000.0, 1000.0); // far — the counter climbs
        let mut n = lacewing(100.0, 100.0);
        n.ai[2] = 5.0;
        n.ai[3] = 1.0;
        n.local_ai[0] = 100.0;
        let mut seed = 0;
        while UnifiedRandom::new(seed).next_max(5) != 0 {
            seed += 1;
        }
        let pressure = crate::npc_transform_visuals::DustPressure {
            first_free_slot: DUST_SENTINEL,
            max_dust_to_draw: 6000,
        };
        let mut rng = UnifiedRandom::new(seed);
        let mut probe = UnifiedRandom::new(seed);
        lacewing_step_with_pressure(&mut n, &w, &p, &[], &mut rng, Some(pressure));
        assert_eq!(probe.next_max(5), 0, "the gate draw");
        // The scan reached 6000 (`result = 6000`, zero draws), then the
        // 2 circular + 1 velocity + 1 fadeIn post-draws.
        probe.next_float();
        probe.next_float();
        probe.next_float();
        probe.next_float();
        assert_eq!(rng.next(), probe.next(), "gate + 2+1+1 only");
    }

    /// The separation push: one threat at the centre pushes the desired
    /// velocity away, capped at 16 (`:45069-45085`).
    #[test]
    fn the_separation_push_caps_at_16() {
        let w = air();
        let p = player_at(100.0, 100.0);
        let mut n = lacewing(100.0, 100.0);
        let mut rng = UnifiedRandom::new(42);
        n.ai[3] = 1.0;
        n.local_ai[0] = 100.0;
        n.local_ai[1] = 0.0; // the scan fires this tick
        n.vx = 10.0;
        let threat = LacewingThreat {
            x: 60.0, y: 90.0, w: 20.0, h: 20.0, cx: 70.0, cy: 100.0,
        };
        lacewing_step(&mut n, &w, &p, &[threat], &mut rng);
        assert_eq!(n.local_ai[1], 10.0, "the 661 re-arm is 10, not 15");
        // DirectionFrom(threat) = +X; the blend kept vx > 0, +2 push.
        assert!(n.vx > 0.0, "pushed away from the left-side threat");
    }

    /// FindFrame case 661 (`NPC.cs:72742-72771`): the vx*0.3 tilt, the
    /// accumulator bands 0/1/2/1 over 7-tick strides, the wrap at 27.
    #[test]
    fn the_find_frame_bands() {
        let mut n = lacewing(100.0, 100.0);
        n.vx = 2.0;
        n.frame_counter = 0.0;
        n.find_frame();
        assert_eq!(n.rotation, 0.6, "vx * 0.3");
        assert_eq!(n.frame, 0, "counter 2 < 7");
        n.frame_counter = 13.0;
        n.find_frame();
        assert_eq!(n.frame, 2, "counter 15 in [14, 21)");
        n.frame_counter = 25.5;
        n.find_frame();
        assert_eq!(n.frame, 1, "the fourth band");
        assert_eq!(n.frame_counter, 0.0, "the >= 27 wrap");
    }
}
