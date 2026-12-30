//! S1-P-i28 — the thrown-consumable projectile family's missing flight arms
//! and death hooks. The census (ANALYSIS "The thrown consumables (S1-P-i28)")
//! found the twelve thrown weapons' item rows already faithful, the throwing
//! arm's consumable/spawn defects fixed in `world_sim/editing.rs`, and the
//! aiStyle-2 knives/waters + aiStyle-14 beenade already riding the ported
//! `ai_style2`/`ai_spear` arms once their `proj_data` rows land. What was
//! MISSING on the projectile side:
//!
//! * **aiStyle 68 — the Molotov cocktail (399)** (`Projectile.cs:30595-30670`):
//!   the spin, the 3-tick alpha fade-in, the 15-tick gravity, the `timeLeft<=3`
//!   resize-to-80 prime and the wet prime; the `HandleMovement`-68 collision
//!   (`:19800-19806`) stops the bottle and primes it instead of killing it.
//!   The death burst (`Kill()` `:75385-75393`) spawns the three greek fires.
//! * **aiStyle 113 — the target-sticker census (W4-d12 F1)**
//!   (`AI_113_TargetSticker` `Projectile.cs:41238-41577`): the SIX
//!   SetDefaults kinds — the Bone javelin (598), the Stardust Cell's shot
//!   (614, the chase branch), the Daybreak (636), the Tentacle Spike (971),
//!   the Blood Butcherer (975) and the Killing Deck card (1024, the
//!   three-state tile-stick/return machine). The flying arc (45-tick then
//!   0.98/0.35 gravity; the 636's 0.995/0.15, the card's 60-tick + sine
//!   flutter), the stick state (`ai[0]==1`) that pins to its NPC for
//!   60·num11 ticks, and the kill on expiry / dead target. The stick pin,
//!   the per-kind debuffs and the 6/8/10-javelin caps ride the pool's
//!   on-hit seam ([`crate::projectile::ProjectilePool`]).
//! * **aiStyle 36 — the bees (181/566)** (`Projectile.cs:27622-27802`): the
//!   beenade's children. The alpha fade-in, the `extraUpdates` collapse, the
//!   3-frame flutter, the 30-tick then 800-Manhattan homing scan and the
//!   per-axis accel steering (the giant bee's 6.8/0.14 vs the bee's 6/0.1).
//! * **aiStyle 1 — the Javelin (507)** (`AI_001`'s `:58436-58443` gravity arm,
//!   the 507/508/662/680/685 group): the 60-tick then 0.98/0.3 fall, the
//!   default rotation and the +16 clamp. Kind-disjoint from the ai001 A/B/C
//!   slices, the riders and the frostmoon/moonlord sets.
//! * **The death hooks**: the water bottles' splash conversion
//!   (`Kill()` `:79368-79384` → `WorldGen.Convert`), the beenade's bee burst
//!   (`Kill()` `:78098-78136`), the molotov's greek-fire burst.
//! * **The on-hit debuffs** (`StatusNPC`): the poisoned knife's 1/2 Poisoned
//!   (`:11566-11572`), the molotov + greek fires' OnFire (`:11444-11447`), the
//!   bone javelin's Daybroken (`:11272-11275`).
//!
//! Movement is the port's documented `HandleMovement` stand-in: the bees and
//! the flying javelin ride the `kill_step` shape — the bee family
//! (181/189/357/566) takes the bounce arm (`:18924-18939`: `penetrate--`,
//! reverse the blocked axes from `lastVelocity`, integrate) while
//! `penetrate > 0` and only falls to the kill-on-tile default arm
//! (`:19869-19873`) once it is spent; the molotov rides its own
//! stop-and-prime arm; the stuck javelin has `tileCollide=false` so it
//! integrates freely.
//!
//! RNG by construction (ANALYSIS "The thrown consumables (S1-P-i28)"):
//! - The flight arms (68/36/507) and the 113 census' 598/636 draw ZERO
//!   `Main.rand` — their only rand riders are dust/sound (the molotov's
//!   `alpha==0` dust `:30618-30651`, the bee's frame flutter rolls nothing),
//!   skipped whole with their draws (the `ai_style2`/frostmoon precedent).
//!   The W4-d12 F1 census round KEEPS the explicit dust draws the
//!   614/971/975/1024 arms make IN C# ORDER (c1989): every `Dust.NewDust*`
//!   replays its six `Main.rand` internals (`Dust.cs:177-180,182,197`)
//!   between the call-site argument `NextFloat`s — the card's frame roll +
//!   tick-1 / stick-entry / return-latch fans, the 971 pulse jitter +
//!   `NewDustPerfect`, the 975 pulse's `RotatedByRandom` / `NewDustPerfect`
//!   / `CloneDust`→`NewDust` chain + clone gate + 10-dust latch ring. The
//!   bodies ride the live `DustPool` through `target_sticker_step_dusted`
//!   (the aiStyle-113 dispatch passes it the dispatch `dust`/`dust_ctx`);
//!   the legacy `target_sticker_step` entry (witness tests) replays the
//!   draws only. The 1024 `Kill()` ring (`:76348-76354`) is
//!   owned once by the death-dust lane's `1024` arm.
//! - The on-hit debuffs KEEP their explicit rolls in C# order: the poisoned
//!   knife's `Next(2)` (`:11568`), the molotov/fire's `Next(3,7)` (`:11446`).
//!   The sticker debuffs (169/189/337/344/183) are unconditional (no roll).
//! - The beenade death burst KEEPS its draws behind the `owner ==
//!   Main.myPlayer` gate (`:78127-78136`): the `Next(15,25)` bee count
//!   (`:78129`) then, per bee, the velocity `Next(-35,36)` X-then-Y pair
//!   (`:78132-78133`), the `beeType()` coin flip, `beeDamage` and `beeKB`
//!   (the `hurt_modifiers` order). The four gore type picks `Next(61,64)` +
//!   `NewGore` kicks are the G3 draw-census (kept, bodies skipped, not
//!   owner-gated).
//! - The molotov death burst KEEPS its draws behind the `Main.myPlayer ==
//!   owner` gate (`:75385-75393`): per fire the X offset `Next(20,50)` +
//!   `Next(-20,21)`, the Y offset `Next(30,50)` + `Next(-20,5)`, then the
//!   fire-type `Next(3)` (`:75389-75391`), six fires.
//!
//! CODE-ONLY MODE (S1-P-i28): the witness tests at the bottom are WRITTEN NOT
//! RUN (no compiler invoked on this branch); verified by re-reading the cited
//! C# blocks and hand arithmetic.
//!
//! Deliberate skips (ANALYSIS): dust, gore bodies, `Lighting.AddLight`, sound
//! bodies (the cues ride `wants_sound` where the pool drains them),
//! `netUpdate`/`NetMessage.SendData`, the `HitEffect` visual on the stuck
//! javelin's 30-tick pulse. The bee group-static immunity identity (both 181
//! and 566 use `UseGroupStaticImmunity(181)`, `Projectile.cs:2684`/`:6183`)
//! folds to the port's kind-keyed `id_static` map — a recorded deviation (the
//! two bee kinds do not share one immunity clock in the port).

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::World;

use crate::npc::Npc;
use crate::projectile::{
    can_hit, chaseable, Projectile, ALE, BEE, BEENADE, BLOOD_WATER, BONE_JAVELIN, GIANT_BEE,
    GRENADE, HOLY_WATER, MOLOTOV_COCKTAIL, MOLOTOV_FIRE_1, MOLOTOV_FIRE_2, MOLOTOV_FIRE_3,
    POISONED_KNIFE, STICKY_GRENADE, UNHOLY_WATER,
};

/// The aiStyle-1 kind this module owns (the javelin 507). Kind-disjoint from
/// `projectile_ai001_a/b/c`, the riders, the Book of Skulls and the
/// frostmoon/moonlord sets by construction (507 is in none of them).
pub(crate) fn covers_ai001(kind: u16) -> bool {
    kind == 507
}

/// `AI_001`'s javelin (507) body. No head hook references 507 (verified by
/// reading `:54933-58760`); 507 is NOT on the `flag3` skip list
/// (`:56908-57000`) so the counter runs; the gravity arm is the shared
/// 507/508/662/680/685 group (`:58436-58443`); the rotation tail is the
/// default (`:58713-58716`, 507 is not 344/498); the clamp is the +16 bound
/// (`:58718-58734`, `flag4` false). Movement is the kill-on-tile stand-in.
pub(crate) fn javelin_friendly_step(p: &mut Projectile, world: &World) {
    // `:57001-57004` — `if (flag3) ai[0]++`.
    p.ai[0] += 1.0;
    // `:58438-58442` — from `ai[0] > 60`: `velocity.X *= 0.98; Y += 0.3`.
    if p.ai[0] > 60.0 {
        p.vel.x *= 0.98;
        p.vel.y += 0.3;
    }
    // `:58715` — the default rotation (the literal 1.57).
    p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
    // `:58730-58733` — the +16 Y bound.
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    kill_step(p, world);
}

/// `Collision.TileCollision`'s axis-aligned resolution (`Collision.cs:2303-2459`)
/// for the movement stand-ins: the swept box (`Position + Velocity`) must
/// overlap a solid tile AND the PRE-move box (`vector3 = Position`) must sit
/// outside one tile face — down `:2388`, right `:2406`, left `:2426`, up
/// `:2446` — otherwise `result` stays `Velocity` (a static or already
/// overlapping box changes nothing, so `lastVelocity == velocity` and
/// `HandleMovement`'s `flag` at `:17912` stays false). Returns the resolved
/// velocity. Slopes / platforms / hoiks are not modelled (the previous probe
/// did not model them either; the tiles are full solid blocks here).
/// c18750.
fn tile_collision_vel(
    world: &World,
    px: f32,
    py: f32,
    cw: f32,
    ch: f32,
    vel: Vec2,
) -> Vec2 {
    let mut result = vel;
    let sx = px + vel.x;
    let sy = py + vel.y;
    let x0 = ((px / 16.0) as i32 - 1).clamp(0, world.width);
    let x1 = (((px + cw) / 16.0) as i32 + 2).clamp(0, world.width);
    let y0 = ((py / 16.0) as i32 - 1).clamp(0, world.height);
    let y1 = (((py + ch) / 16.0) as i32 + 2).clamp(0, world.height);
    // `num6` (`:2319`) — the highest down-collision tile row accepted so far.
    let mut num6 = (y1 + 3) as f32 * 16.0;
    let (mut num, mut num2, mut num3, mut num4) = (-1i32, -1i32, -1i32, -1i32);
    for i in x0..x1 {
        for j in y0..y1 {
            let Some(t) = world.tile(i, j) else { continue };
            if !t.active() || t.inactive() {
                continue;
            }
            let solid_top = tr_core::tiledata::TILE_SOLID_TOP.has(t.kind);
            let solid = tr_core::tiledata::TILE_SOLID.has(t.kind)
                || (solid_top && t.frame_y == 0);
            if !solid {
                continue;
            }
            let tx = i as f32 * 16.0;
            let ty = j as f32 * 16.0;
            // `:2355` — the swept box must overlap the tile.
            if !(sx + cw > tx && sx < tx + 16.0 && sy + ch > ty && sy < ty + 16.0) {
                continue;
            }
            if py + ch <= ty {
                // `:2388-2404` — came from above (`result.Y = tileY - (pos.Y + H)`).
                // A04-0160: HandleMovement calls `TileCollision(..., flag6, flag6)`
                // (`Projectile.cs:17610`, `fallThrough = fall2 = true`), so the C#
                // gate `(!(tileSolidTop & fallThrough) || !(Velocity.Y <= 1f | fall2))`
                // reduces to `!tileSolidTop`: a solid-top platform never enters the
                // down branch (no result.Y, no num3/num4 write). Slopes (`flag2`)
                // are not modelled, so the inner `!flag2` is always true.
                if !solid_top && num6 > ty {
                    num3 = i;
                    num4 = j;
                    if num3 != num {
                        result.y = ty - (py + ch);
                        num6 = ty;
                    }
                }
            } else if px + cw <= tx && !solid_top {
                // `:2406` — came from the left (`result.X = tileX - (pos.X + W)`).
                num = i;
                num2 = j;
                if num2 != num4 {
                    result.x = tx - (px + cw);
                }
                if num3 == num {
                    result.y = vel.y;
                }
            } else if px >= tx + 16.0 && !solid_top {
                // `:2426` — came from the right (`result.X = tileX + 16 - pos.X`).
                num = i;
                num2 = j;
                if num2 != num4 {
                    result.x = tx + 16.0 - px;
                }
                if num3 == num {
                    result.y = vel.y;
                }
            } else if py >= ty + 16.0 && !solid_top {
                // `:2446-2451` — came from below (`+0.01` for gravDir 1).
                num3 = i;
                num4 = j;
                result.y = ty + 16.0 - py + 0.01;
                if num4 == num2 {
                    result.x = vel.x;
                }
            }
        }
    }
    result
}

/// The kill-on-tile movement stand-in (`HandleMovement`'s default arm
/// `Projectile.cs:19869-19873`, the `ai_style1_flight`/`kill_step` shape):
/// integrate one step, die on a solid tile. `tileCollide=false` slots
/// integrate freely (the stuck javelin). S1-P-i57 swap point 4 — the 3
/// callers (`javelin_friendly_step`, `bone_javelin_step`, `bee_step`) funnel
/// through this ONE integrate: the unblocked
/// step swaps to `wet ? wetVelocity : velocity` (`:20460-20467` via
/// `projectile_wet::wet_velocity` — the `:17612-17655` drag while wet, the
/// full velocity dry; the free branch stays un-scaled, the `:17476` gate).
///
/// c1992 — the bee family (181 Bee, 189, 357 Pulse Bolt, 566 Giant Bee)
/// takes `HandleMovement`'s earlier arm (`Projectile.cs:18924-18939`):
/// `else if ((type == 181 || type == 189 || type == 357 || type == 566) &&
/// penetrate > 0) { if (type == 357) damage = (int)((double)damage * 0.9);
/// penetrate--; if (velocity.X != lastVelocity.X) velocity.X = 0f -
/// lastVelocity.X; if (velocity.Y != lastVelocity.Y) velocity.Y = 0f -
/// lastVelocity.Y; }` BEFORE the final else kill (`:19869-19873`). The
/// blocked axes (`TileCollision` zeroes them, so `velocity != lastVelocity`
/// is the blocked-and-nonzero test) reverse from `lastVelocity` and
/// `UpdatePosition` (`:20466`) integrates the bounced step; only a spent
/// `penetrate <= 0` falls through to the kill. The 307 (aiStyle 36) takes
/// its own arm (`:18948-18959`): while `ai[1] < 5` it increments `ai[1]`,
/// reverses the blocked axes (no penetrate decrement, no damage change) and
/// dies on contact only once `ai[1] >= 5`.
fn kill_step(p: &mut Projectile, world: &World) {
    if !p.tile_collide {
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        return;
    }
    // `GetCollisionParams` (`:19887-19991`): the 247/248/507/508/662/680/685/
    // 757/928/1038/1116 kinds shrink to `w-12 × h-12` (`:19987-19991`, the 507
    // javelin among them); the flying target stickers 598/599/636/971/975 take
    // the shared 10×10 box (`:19977-19981`; the 614 stays its full 16×16 row
    // box — c1987); every other kill_step kind keeps the full row box. The
    // `resizeAnchor` is the default 0.5 (`:19889`), so the probe origin is the
    // CENTRE minus half the collision size (`:17602-17603`).
    let (cw, ch) = if matches!(
        p.kind,
        247 | 248 | 507 | 508 | 662 | 680 | 685 | 757 | 928 | 1038 | 1116
    ) {
        ((p.w - 12.0).max(1.0), (p.h - 12.0).max(1.0))
    } else if matches!(p.kind, 598 | 599 | 636 | 971 | 975) {
        (10.0, 10.0)
    } else {
        (p.w, p.h)
    };
    let ox = (p.w - cw) * 0.5;
    let oy = (p.h - ch) * 0.5;
    // c18750 — `Collision.TileCollision` (`Collision.cs:2303-2459`): the
    // directional entry rule, not a plain overlap probe. `lastVelocity !=
    // velocity` (`:17912`) is what arms `flag` (the kill / bounce / prime);
    // a static or pre-overlapping box resolves to the unchanged velocity.
    let last = p.vel;
    let resolved = tile_collision_vel(world, p.pos.x + ox, p.pos.y + oy, cw, ch, last);
    if resolved != last {
        let hit_x = resolved.x != last.x;
        let hit_y = resolved.y != last.y;
        if matches!(p.kind, 181 | 189 | 357 | 566) && p.penetrate > 0 {
            // `:18924-18939` — the bounce arm: `TileCollision` resolved the
            // blocked axes, so `velocity.X/Y != lastVelocity.X/Y` holds
            // exactly for a blocked axis (`lastVelocity` is `last`).
            let blocked_x = hit_x;
            let blocked_y = hit_y;
            if blocked_x || blocked_y {
                if p.kind == 357 {
                    // `:18926-18929` — `damage = (int)((double)damage * 0.9)`.
                    p.damage = (p.damage as f64 * 0.9) as i32;
                }
                p.penetrate -= 1;
                if blocked_x {
                    p.vel.x = -last.x;
                }
                if blocked_y {
                    p.vel.y = -last.y;
                }
            }
            // `UpdatePosition` `:20466` (`position += velocity`; the bee
            // kinds that reach here are dry — the water drown at `:27624-
            // 27627` kills them first).
            p.pos += p.vel;
        } else if p.kind == 307 && p.ai[1] < 5.0 {
            // `:18948-18959` — the 307 (aiStyle 36) bounce arm: `ai[1]++`,
            // reverse the blocked axes from `lastVelocity`, no penetrate
            // decrement or damage change; `UpdatePosition` `:20466`
            // integrates the bounced step.
            p.ai[1] += 1.0;
            if hit_x && last.x != 0.0 {
                p.vel.x = -last.x;
            }
            if hit_y && last.y != 0.0 {
                p.vel.y = -last.y;
            }
            p.pos += p.vel;
        } else {
            // The final else arm `:19869-19873` (`position += velocity;
            // Kill();`): advance by the `TileCollision`-resolved velocity
            // (the clipped gap on a blocked axis) before the kill latches.
            p.pos += resolved;
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
        }
    } else {
        let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
        p.pos += wet_disp;
    }
}

/// `AI()`'s aiStyle-68 arm (`Projectile.cs:30595-30670`) for the molotov
/// cocktail (399) AND the Ale (669, W4-d7 F4), then the `HandleMovement`-68
/// collision (`:19800-19806`). The two kinds share the spin/fade/gravity/prime
/// flight; only the `alpha == 0` dust window differs, and both arms are wired
/// on the live pool: the 399's single fire dust (`flag34`, `:30620-30637`)
/// rides `projectile_trail_dust::molotov_fire_dust` (ONE type-6 NewDust = 6
/// internals + the type-6 tweak = 7 draws), and the 669's `flag35` branch
/// (`:30638-30651`) rides `proj_trail_dust::trail_669` (2 dusts x (offset
/// NextFloat + 6 NewDust internals + scale NextFloat + colour Next(2)) = 18
/// draws). The wet prime (`:30666-30669`) folds dry (no liquid-wet flag).
pub(crate) fn molotov_step(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:30597` — `rotation += 0.25 * direction`.
    p.rot += 0.25 * p.direction as f32;
    // `:30598-30599` — the kind flags.
    let flag35 = p.kind == ALE;
    // `:30600` — `ai[0]++`.
    p.ai[0] += 1.0;
    // `:30601-30608` — from `ai[0] >= 3`: `alpha -= 40`, clamp 0.
    if p.ai[0] >= 3.0 {
        p.alpha -= 40;
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }
    // `:30609-30617` — from `ai[0] >= 15`: `Y += 0.2` (clamp 16), `X *= 0.99`.
    if p.ai[0] >= 15.0 {
        p.vel.y += 0.2;
        if p.vel.y > 16.0 {
            p.vel.y = 16.0;
        }
        p.vel.x *= 0.99;
    }
    // `:30618-30652` — the `alpha == 0` dust window. The 399's fire dust
    // (`flag34`, `:30620-30637`) draws nothing at the call site — skipped.
    if p.alpha == 0 && flag35 {
        // `:30638-30651` — the Ale's ember pair re-armed on the live pool
        // (F8-1); the emitter owns the 3-draw order per dust.
        let c = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        crate::proj_trail_dust::trail_669(
            c,
            p.rot,
            p.direction,
            rng,
            dust,
            dust_ctx,
            world,
        );
    }
    // `:30618-30637` — W4-g63: the 399's `alpha == 0` fire dust RE-ARMED
    // (flag34; the 669's flag35 block is kind > 400, W4-g64's).
    if p.alpha == 0 && p.kind == MOLOTOV_COCKTAIL {
        crate::projectile_trail_dust::molotov_fire_dust(
            &crate::projectile_trail_dust::TrailSlot::of(p),
            p.rot, rng, dust, dust_ctx, world,
        );
    }
    // `:30653` — `spriteDirection = direction`.
    p.sprite_direction = p.direction;
    // `:30654-30665` — `timeLeft <= 3`: the prime — `tileCollide=false`,
    // `alpha=255`, resize to 80x80 about the centre, `knockBack=8`.
    if p.time_left <= 3 {
        p.tile_collide = false;
        p.alpha = 255;
        let cx = p.pos.x + p.w * 0.5;
        let cy = p.pos.y + p.h * 0.5;
        p.w = 80.0;
        p.h = 80.0;
        p.pos = Vec2::new(cx - 40.0, cy - 40.0);
        p.knock_back = 8.0;
    }
    // `:30666-30669` — `wet && timeLeft > 3`: prime early.
    if p.wet && p.time_left > 3 {
        p.time_left = 3;
    }
    // The `HandleMovement`-68 collision (`:19800-19806`): on a solid tile the
    // bottle stops (`velocity *= 0`), goes opaque and primes (`timeLeft=3`).
    // It does NOT die on the tile — the primed bottle bursts via the AI above.
    if p.tile_collide {
        // `GetCollisionParams` (`:19967-19971`, c1988): the Ale (669) probes
        // the 10×10 box (`colWidth = 10; colHeight = 10`) at
        // `Center - (colWidth, colHeight) * 0.5` (`:17602-17603`, resizeAnchor
        // 0.5) — `pos + (w-10)*0.5`; the 399 keeps the default full row box
        // (`:19889-19891`).
        let (cw, ch) = if p.kind == ALE {
            (10.0f32, 10.0f32)
        } else {
            (p.w, p.h)
        };
        let ox = p.pos.x + (p.w - cw) * 0.5;
        let oy = p.pos.y + (p.h - ch) * 0.5;
        // c18750 — `Collision.TileCollision` (`Collision.cs:2303-2459`)
        // directional entry: only a pre-move box outside one tile face
        // resolves; a static / pre-overlapping box keeps velocity, so
        // `lastVelocity == velocity` (`:17912`) and the 68 prime does not fire.
        let last = p.vel;
        let resolved = tile_collision_vel(world, ox, oy, cw, ch, last);
        if resolved != last {
            p.vel = Vec2::ZERO;
            p.alpha = 255;
            p.time_left = 3;
        } else {
            // S1-P-i57 — `:20460-20467`'s wet swap on the unblocked aiStyle-68
            // move (`wet_velocity`: the `:17612-17655` drag while wet).
            let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
            p.pos += wet_disp;
        }
    } else {
        p.pos += p.vel;
    }
}

/// W4-d12 F1 — the aiStyle-113 census: the six `SetDefaults` kinds that ride
/// `AI_113_TargetSticker` (`Projectile.cs:6511`/`:6652`/`:6879`/`:9251`/
/// `:9341`/`:9747`). The shadowflame family is NOT on the style (495 is
/// aiStyle 1, 496 is 91, 659 is 129).
pub(crate) const TARGET_STICKERS: [u16; 6] = [
    BONE_JAVELIN,
    crate::projectile::STARDUST_CELL_MINION_SHOT,
    crate::projectile::DAYBREAK,
    crate::projectile::TENTACLE_SPIKE,
    crate::projectile::BLOOD_BUTCHERER,
    crate::projectile::DEAD_CELLS_KILLING_DECK_CARD,
];

/// The 1024 return-state's owner snapshot (`Main.player[this.owner]`,
/// `Projectile.cs:41543-41547`): the centre, the dead flag and the hitbox.
/// `None` = an inactive player (a foreign owner reads the inactive zeros —
/// the 116 arm's precedent), which kills the returning card.
#[derive(Clone, Copy)]
pub(crate) struct StickerOwner {
    pub center: Vec2,
    pub dead: bool,
    pub hitbox: tr_core::whip::Rect,
}

/// `Utils.RotatedByRandom(max)` (`Utils.cs:1697-1700`): TWO `NextDouble`
/// draws, left operand first (the explosions module's census shape).
fn rbr_draws(rng: &mut dyn DropRng, max: f64) -> f32 {
    (rng.next_double() * max - rng.next_double() * max) as f32
}

/// `Utils.NextFloatDirection` (`Utils.cs:1203-1206`): `NextDouble * 2 - 1`.
fn nfd(rng: &mut dyn DropRng) -> f32 {
    rng.next_double() as f32 * 2.0 - 1.0
}

/// XNA `Color.Lerp(Color.White, new Color(140, 234, 180), t)` — the
/// aiStyle-113 card dust tint (`Projectile.cs:41319`, `:41372`, `:41562`;
/// `t = i / 10f`).
fn sticker_dust_color(i: i32) -> Color {
    // XNA/MonoGame `Color.Lerp` extrapolates for t > 1 (no clamp): the
    // stick-entry ring's 12th dust passes `11 / 10f = 1.1f` and yields
    // (128, 231, 172) rather than the clamped (140, 234, 180).
    let t = i as f32 / 10.0;
    let l = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
    Color::new(l(255, 140), l(255, 234), l(255, 180), 255)
}

/// The aiStyle-113 dust sink (c1989). `AI_113_TargetSticker`'s six
/// `Dust.NewDust*` sites each spend six `Dust.NewDust` internal `Main.rand`
/// draws (`Dust.cs:177-180,182,197`) between the call-site argument
/// `NextFloat`s (`Projectile.cs:41317-41318`, `:41370-41371`, `:41473-41474`,
/// `:41492-41505`, `:41516-41523`, `:41560-41561`):
/// - [`StickerDust::Pool`] spawns the bodies through the live pool (the
///   `DustPool::new_dust*`/`clone_dust` internals own the six draws — plus
///   the Dust.cs screen-rectangle cull and maxDustToDraw pressure gates) via
///   [`target_sticker_step_dusted`], which the live aiStyle-113 dispatch in
///   `projectile.rs` calls with its `dust`/`dust_ctx`;
/// - [`StickerDust::DrawsOnly`] replays the six draws on the caller's stream
///   at the same positions (slot-0 / on-screen / no pressure draw, the
///   common case) while keeping the dust bodies skipped — the legacy
///   [`target_sticker_step`] entry, kept for the witness tests.
enum StickerDust<'a> {
    Pool {
        dust: &'a mut DustPool,
        ctx: &'a SpawnCtx,
    },
    DrawsOnly,
}

impl<'a> StickerDust<'a> {
    /// `Dust.NewDust` (`Dust.cs:76-263`) default block's six draws at a free
    /// slot (`:177-180` the position/velocity jitters, `:182` the frame row,
    /// `:197` the scale): `Next(num2-4)`, `Next(num3-4)`, `Next(-20,21)`,
    /// `Next(-20,21)`, `Next(3)`, `Next(-20,21)` with the `num2`/`num3`
    /// min-5 clamp (`:160-169`).
    fn replay_new_dust(rng: &mut dyn DropRng, width: i32, height: i32) {
        let num2 = width.max(5);
        let num3 = height.max(5);
        let _ = rng.next_max(num2 - 4);
        let _ = rng.next_max(num3 - 4);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_max(3);
        let _ = rng.next_range(-20, 21);
    }

    /// `Dust.NewDustDirect` (`Dust.cs:66-74`). The caller evaluates the
    /// `Scale` argument's `NextFloat` BEFORE this call (C# evaluates the
    /// arguments before the callee, so `Projectile.cs:41317`'s `NextFloat`
    /// precedes the six internals).
    #[allow(clippy::too_many_arguments)]
    fn new_dust_direct(
        &mut self,
        rng: &mut dyn DropRng,
        world: &World,
        pos: Vec2,
        w: i32,
        h: i32,
        dust_type: i32,
        speed_x: f32,
        speed_y: f32,
        alpha: i32,
        color: Color,
        scale: f32,
    ) -> usize {
        match self {
            StickerDust::Pool { dust, ctx } => (**dust).new_dust_direct(
                &mut crate::projectile_trail_dust::DustDraw(rng),
                &**ctx,
                world,
                pos,
                w,
                h,
                dust_type,
                speed_x,
                speed_y,
                alpha,
                color,
                scale,
            ),
            StickerDust::DrawsOnly => {
                Self::replay_new_dust(rng, w, h);
                // A synthetic allocated slot (never the 6000 sentinel): the
                // draw-only sink models the normal pool state so a later
                // `CloneDust` takes its `NewDust` six-draw branch.
                0
            }
        }
    }

    /// `Dust.NewDustPerfect` (`Dust.cs:55-64`): `NewDust(Position, 0, 0,
    /// Type, 0, 0, Alpha, newColor, Scale)` then the position/velocity
    /// overwrite. The six internals use the 0×0 box (`num2 = num3 = 5` →
    /// `Next(1)` twice).
    #[allow(clippy::too_many_arguments)]
    fn new_dust_perfect(
        &mut self,
        rng: &mut dyn DropRng,
        world: &World,
        pos: Vec2,
        dust_type: i32,
        velocity: Option<Vec2>,
        alpha: i32,
        color: Color,
        scale: f32,
    ) -> usize {
        match self {
            StickerDust::Pool { dust, ctx } => (**dust).new_dust_perfect(
                &mut crate::projectile_trail_dust::DustDraw(rng),
                &**ctx,
                world,
                pos,
                dust_type,
                velocity,
                alpha,
                color,
                scale,
            ),
            StickerDust::DrawsOnly => {
                Self::replay_new_dust(rng, 0, 0);
                0
            }
        }
    }

    /// `Dust.CloneDust(int)` (`Dust.cs:265-268`) → `CloneDust(Dust)`
    /// (`:270-291`): the `rf.dustIndex >= Main.maxDustToDraw` early return
    /// (no draws), else `NewDust(rf.position, 0, 0, rf.type)` (six 0×0
    /// internals) and the field copy.
    fn clone_dust(&mut self, rng: &mut dyn DropRng, world: &World, index: usize) -> usize {
        match self {
            StickerDust::Pool { dust, ctx } => (**dust).clone_dust(
                &mut crate::projectile_trail_dust::DustDraw(rng),
                &**ctx,
                world,
                index,
            ),
            StickerDust::DrawsOnly => {
                // `Dust.cs:272` — a refused/sentinel source skips `NewDust`.
                if index >= tr_core::particles::DUST_SENTINEL {
                    return index;
                }
                Self::replay_new_dust(rng, 0, 0);
                0
            }
        }
    }

    /// The post-spawn write target (`Main.dust[idx]`). The draw-only sink
    /// keeps every body write skipped.
    fn slot_mut(&mut self, index: usize) -> Option<&mut tr_core::particles::Dust> {
        match self {
            StickerDust::Pool { dust, .. } => Some((**dust).slot_mut(index)),
            StickerDust::DrawsOnly => None,
        }
    }
}

/// The 1024 card's 4-tick frame machine (`Projectile.cs:41255-41267` /
/// `:41529-41541`): `frameCounter++`, `> 3` wraps the frame at `projFrames`.
fn card_frame_machine(p: &mut Projectile) {
    p.frame_counter += 1;
    if p.frame_counter > 3 {
        p.frame_counter = 0;
        p.frame += 1;
        if p.frame >= crate::projectile::proj_frames(p.kind) as i32 {
            p.frame = 0;
        }
    }
}

/// The phase selector of [`target_sticker_step_core`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum StickerStage {
    /// Run the whole `AI_113_TargetSticker` body in one call (tests).
    Full,
    /// Stop right after the 1024 stuck→return transition (`ai[0] = 2f`,
    /// `velocity = Zero`, `:41450-41462`) so the caller can run the inline
    /// `Damage()` (`:41460`) on the stuck rect before the return block.
    StopBeforeReturn,
    /// Run only the `ai[0] == 2f` block (`:41527-41567`) and the movement
    /// tail (the second half of that same tick; no alpha fade, no `ai[0]`
    /// 0/1 blocks).
    ResumeReturn,
}

/// `AI_113_TargetSticker` (`Projectile.cs:41238-41577`) — the WHOLE six-kind
/// family (W4-d12 F1; the S1-P-i28 slice ported the 598 arm only). `npcs` is
/// the pool's NPC slice (the stick pin's `ai[1]` is the stable index,
/// ANALYSIS); `owner` feeds the 1024 return state. Returns `true` when the
/// 1024's stuck→return transition armed its inline `Damage()` (`:41460`) —
/// the dispatch runs the full PVE walk for it (the 117 burst precedent).
/// The transition does NOT run the `ai[0] == 2f` block on the same call when
/// the dispatch drives it: C#'s `Damage()` (`:41460`) precedes the
/// `ai[0] == 2f` block (`:41527-41567`) and `UpdatePosition` (`:20466`), so
/// the live dispatch runs the recall walk on the stuck rect (the `true`
/// return) and then calls [`target_sticker_step_dusted_return`] in the same
/// tick for the return block (16-speed velocity, latch fan, step integrate;
/// the Damage rolls stay before the latch-fan dust draws). The single-call
/// entries ([`target_sticker_step`] / [`target_sticker_step_dusted`], the
/// witness tests) continue straight into the return block in that one call.
///
/// RNG census (c1989 — the six `Dust.NewDust*` sites spend their C# draws in
/// C# order; `StickerDust::DrawsOnly` replays the internals, the dust bodies
/// stay skipped):
/// - 1024 flight tick-1 (`:41312-41321`): `Next(projFrames)` (1 int), then
///   per dust 6×: scale `NextFloat`, the six `Dust.NewDust` internals
///   (`Dust.cs:177-180,182,197`), velocity `NextFloat` → 37 ints + 12 floats.
/// - 1024 stick-entry (`:41366-41375`): 12× (scale `NextFloat`, six
///   internals, velocity `NextFloat`) → 72 ints + 24 floats.
/// - 971 pulse (`:41472-41476`): `NextFloatDirection` (1 double) then
///   `NewDustPerfect` (six internals) → 6 ints.
/// - 975 pulse (`:41492-41505`): `RotatedByRandom` (2 doubles),
///   `NewDustPerfect` (six internals), `NextFloatDirection` (1 double),
///   `CloneDust`→`NewDust` (six internals), `NextFloatDirection` (1 double),
///   `Next(3)` gate, and on 0 a second `CloneDust` (six internals) +
///   `RotatedByRandom` (2 doubles).
/// - 975 latch ring (`:41516-41523`): 10× (`NextVector2CircularEdge` unit
///   `NextFloat` + `NewDustPerfect` six internals) → 10 floats + 60 ints.
/// - 1024 return latch (`:41555-41565`): 6× (scale `NextFloat`, six
///   internals, spread `NextFloat`, `NextVector2Circular` unit + radius
///   `NextFloat`s) → 36 ints + 24 floats.
/// - The 598/636 arms draw ZERO.
///
/// The movement stand-in (ANALYSIS): the flying stickers ride the
/// kill-on-tile default arm with their `GetCollisionParams` box — the 598/
/// 599/636/971/975 10×10 centred box (`:19977-19981`, c1987; the 614 stays
/// its full 16×16 row box) — implemented in `kill_step`; the card's 4×4
/// (`:19982-19986`) is the inline tile arm below. The card sticks to tiles
/// instead (`HandleMovement`'s 1024 arm `:18303-18318`); the `Shimmer()`
/// bounce arm (`:22424`, the card is in the type list) is the shimmer
/// layer's documented skip.
#[allow(dead_code)] // witness-test entry; the live dispatch calls target_sticker_step_dusted
pub(crate) fn target_sticker_step(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    rng: &mut dyn DropRng,
    owner: Option<StickerOwner>,
) -> bool {
    let mut sink = StickerDust::DrawsOnly;
    target_sticker_step_core(p, world, npcs, rng, owner, &mut sink, StickerStage::Full)
}

/// The `DustPool`-wired entry of [`target_sticker_step`] (c1989): identical
/// behaviour, but the aiStyle-113 dust bodies are emitted through `dust` (the
/// six `Dust.NewDust` internals land inside `DustPool::new_dust*`, C# order,
/// with the Dust.cs screen-rectangle cull and maxDustToDraw gates).
#[allow(dead_code)] // Full single-call entry; the live dispatch uses target_sticker_step_dusted_to_return
pub(crate) fn target_sticker_step_dusted(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    rng: &mut dyn DropRng,
    owner: Option<StickerOwner>,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) -> bool {
    let mut sink = StickerDust::Pool {
        dust,
        ctx: dust_ctx,
    };
    target_sticker_step_core(p, world, npcs, rng, owner, &mut sink, StickerStage::Full)
}

/// The live aiStyle-113 dispatch's entry: the `AI_113_TargetSticker` body up
/// to and including the 1024 stuck→return transition (`ai[0] = 2f`,
/// `velocity = Zero`; `:41450-41462`), stopping BEFORE the `ai[0] == 2f`
/// block. Returns `true` when the transition armed the inline `Damage()`
/// (`:41460`) — the caller runs that walk on the stuck rect and then calls
/// [`target_sticker_step_dusted_return`] for the rest of the same tick (C#
/// order: `Damage()` before the return block's latch-fan dust draws).
pub(crate) fn target_sticker_step_dusted_to_return(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    rng: &mut dyn DropRng,
    owner: Option<StickerOwner>,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) -> bool {
    let mut sink = StickerDust::Pool {
        dust,
        ctx: dust_ctx,
    };
    target_sticker_step_core(
        p,
        world,
        npcs,
        rng,
        owner,
        &mut sink,
        StickerStage::StopBeforeReturn,
    )
}

/// The second half of the 1024 transition tick: the `ai[0] == 2f` return
/// block (`:41527-41567`: frame machine, owner kill check, the 16-speed
/// velocity toward the owner, the return-latch dust fan) then the movement
/// tail (`UpdatePosition` `:20466` via `kill_step`). The alpha fade and the
/// `ai[0] == 0/1` blocks are NOT re-run.
pub(crate) fn target_sticker_step_dusted_return(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    rng: &mut dyn DropRng,
    owner: Option<StickerOwner>,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    let mut sink = StickerDust::Pool {
        dust,
        ctx: dust_ctx,
    };
    let _ = target_sticker_step_core(
        p,
        world,
        npcs,
        rng,
        owner,
        &mut sink,
        StickerStage::ResumeReturn,
    );
}

fn target_sticker_step_core(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    rng: &mut dyn DropRng,
    owner: Option<StickerOwner>,
    sink: &mut StickerDust<'_>,
    stage: StickerStage,
) -> bool {
    let transitioned = target_sticker_step_body(p, world, npcs, rng, owner, sink, stage);
    // `Projectile.cs:41576` — the AI body's last statement is
    // `AI_113_UpdateDrawLayer()` (`:41579-41599`). The split transition tick
    // (`StopBeforeReturn` then `ResumeReturn`) runs the C#-end update once,
    // on the ResumeReturn half (the AI call ends after the return block).
    // A04-0086: when `StopBeforeReturn` did NOT transition, that call is the
    // whole AI body (the dispatch only appends the ResumeReturn half when the
    // transition fired), so the update must run here — otherwise `draw_layer`
    // is never set while a sticker is pinned (`ai[0] == 1`).
    if !matches!(stage, StickerStage::StopBeforeReturn) || !transitioned {
        update_113_draw_layer(p, npcs);
    }
    transitioned
}

/// `AI_113_UpdateDrawLayer` (`Projectile.cs:41579-41599`): every aiStyle-113
/// projectile draws in cache layer 3, or behind (1) / in front of (2) the NPC
/// it is pinned to (`ai[0] == 1`, `ai[1]` the `Main.npc` slot, whose
/// `behindTiles` picks the side). Kinds 614 (`STARDUST_CELL_MINION_SHOT`)
/// and 975 (`BLOOD_BUTCHERER`) return before any write (`:41581-41584`).
/// A slot outside the pool or an inactive / 492 (`FlyingDutchmanCannon`) NPC
/// leaves layer 3; the port's `hp > 0` is the C# `nPC.active` stand-in.
fn update_113_draw_layer(p: &mut Projectile, npcs: &[Npc]) {
    use crate::npc::NpcKind;
    if p.kind == crate::projectile::STARDUST_CELL_MINION_SHOT
        || p.kind == crate::projectile::BLOOD_BUTCHERER
    {
        return;
    }
    p.draw_layer = 3;
    if p.ai[0] != 1.0 {
        return;
    }
    let num = p.ai[1] as i32;
    if num < 0 || num as usize >= npcs.len() {
        return;
    }
    let n = &npcs[num as usize];
    if n.hp > 0 && n.kind != NpcKind::FlyingDutchmanCannon {
        p.draw_layer = if n.behind_tiles { 1 } else { 2 };
    }
}

/// `Collision.HitTiles(position, lastVelocity, width, height)`
/// (`Collision.cs:3076-3121`) as called by the 1024 card's tile-stick arm
/// (`Projectile.cs:18307`): the swept-box solid scan
/// ([`crate::collision::hit_tiles`]) then, per hit cell,
/// `WorldGen.KillTile(i, j, fail: true, effectOnly: true)` — the
/// `CheckTileBreakability == 2` refusal (`WorldGen.cs:64165-64173`) and the
/// 470/475 `| fail` refusal (`:64324-64327`) return before the dust loop
/// (`:64328-64336`), which runs `KillTile_GetTileDustAmount(fail: true)` ×
/// `KillTile_MakeTileDust` on `Main.rand` (= `genRand`). Production streams
/// (a concrete `UnifiedRandom` + the live pool) run the full
/// `world_dust_tile::tile_break_burst` port; the draw-only sink / scripted
/// streams replay the ladder picks + the `Dust.NewDust` six-draw body.
/// A04-0031 / Projectile.cs:18307.
fn card_hit_tiles_dust(
    p: &Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    sink: &mut StickerDust<'_>,
) {
    // `HitTiles` reads the pre-collision velocity (`lastVelocity`) and the
    // full projectile box at the pre-move position.
    let hits = crate::collision::hit_tiles(
        world,
        [p.pos.x, p.pos.y],
        [p.vel.x, p.vel.y],
        p.w as i32,
        p.h as i32,
    );
    for (x, y) in hits {
        // `:64165-64173` — the unbreakable refusal returns before the dust.
        if tr_core::edit::check_tile_breakability(world, x, y) == 2 {
            continue;
        }
        let Some(tile) = world.tile(x, y).copied() else {
            continue;
        };
        // `:64324-64327` — `CheckTileBreakability2_ShouldTileSurvive | fail`
        // holds for `fail = true`: 470/475 return without dust.
        if matches!(tile.kind, 470 | 475) {
            continue;
        }
        let amount = crate::collision::tile_dust_amount(tile.kind, true, tile.frame_x);
        // The full `tile_break_burst` port already runs the amount loop
        // (`tile_dust_amount` calls of `KillTile_MakeTileDust`), so call it
        // ONCE per hit cell — the draw-only fallback replays `amount` bodies.
        if let StickerDust::Pool { dust, ctx } = sink {
            if let Some(ur) = rng.as_unified_random() {
                // The pool's initial `Main.DiscoR/G/B` (no disco access on
                // this entry; the disco arms only colour the dust).
                crate::world_dust_tile::tile_break_burst(
                    ur,
                    [255, 0, 0],
                    &mut **dust,
                    &**ctx,
                    world,
                    x,
                    y,
                    &tile,
                    true,
                );
                continue;
            }
        }
        for _ in 0..amount {
            let dust_type = crate::projectile_ai_misc::kill_tile_make_tile_dust_replay(
                tile.kind,
                tile.frame_x,
                rng,
            );
            crate::projectile_ai_201_210::new_dust_direct_draws(rng, dust_type, 16, 16);
        }
    }
}

fn target_sticker_step_body(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    rng: &mut dyn DropRng,
    owner: Option<StickerOwner>,
    sink: &mut StickerDust<'_>,
    stage: StickerStage,
) -> bool {
    use crate::projectile::{
        DAYBREAK, DEAD_CELLS_KILLING_DECK_CARD, STARDUST_CELL_MINION_SHOT, TENTACLE_SPIKE,
        BLOOD_BUTCHERER,
    };
    let card = p.kind == DEAD_CELLS_KILLING_DECK_CARD;
    let resume = matches!(stage, StickerStage::ResumeReturn);
    let mut transitioned = false;
    // `:41240-41252` — the alpha fade: `num = 25`, the 614 reads 63.
    // Skipped on the `ResumeReturn` half of the transition tick (it already
    // ran in the first half of the same `AI()` call).
    if !resume {
        let num = if p.kind == STARDUST_CELL_MINION_SHOT { 63 } else { 25 };
        if p.alpha > 0 {
            p.alpha -= num;
        }
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }
    if p.ai[0] == 0.0 {
        if card {
            // `:41255-41267` — the flight frame machine.
            card_frame_machine(p);
        }
        if p.kind == STARDUST_CELL_MINION_SHOT {
            // `:41268-41285` — the chase branch: `ai[1]` is the target index.
            let num2 = p.ai[1] as i32;
            if num2 < 0 || num2 as usize >= npcs.len() || !chaseable(&npcs[num2 as usize]) {
                p.kill_time_left = p.time_left;
                p.active = false;
                p.time_left = 0;
                return false;
            }
            let n = &npcs[num2 as usize];
            let (ncx, ncy) = n.center();
            let mut vector = Vec2::new(
                ncx - (p.pos.x + p.w * 0.5),
                ncy - (p.pos.y + p.h * 0.5),
            );
            if vector != Vec2::ZERO {
                vector = vector.normalize_or_zero() * 14.0;
            }
            // `velocity = (velocity * (5 - 1) + vector) / 5`.
            p.vel = (p.vel * 4.0 + vector) / 5.0;
        } else {
            // `:41286-41340` — the flying arc.
            p.ai[1] += 1.0;
            let num4 = if card { 60.0 } else { 45.0 };
            if p.ai[1] >= num4 {
                // `:41294-41305` — the 636's softer fall (0.995 / 0.15).
                let (num5, num6) = if p.kind == DAYBREAK { (0.995, 0.15) } else { (0.98, 0.35) };
                p.vel.x *= num5;
                p.vel.y += num6;
            }
            if card {
                // `:41306-41323` — the Y clamp + the tick-1 frame roll and
                // the six-dust fan: per dust the scale argument
                // `0.8 + NextFloat * 1.7` is evaluated BEFORE the
                // `Dust.NewDustDirect(position, width, height, 306, 0, 0,
                // 0, Color.Transparent, scale)` call (its six internals),
                // then the velocity argument `0.1 + NextFloat * 1.2` AFTER
                // it (`:41317` then `:41318`).
                if p.vel.y > 12.0 {
                    p.vel.y = 12.0;
                }
                if p.ai[1] == 1.0 {
                    p.frame = rng.next_range(0, crate::projectile::proj_frames(p.kind) as i32);
                    let heading = p.vel.normalize_or_zero();
                    let ai_angle =
                        (p.ai[2] as f64) * std::f64::consts::PI * 0.10000000149011612;
                    for i in 0..6 {
                        let scale = 0.8 + rng.next_float() * 1.7;
                        let idx = sink.new_dust_direct(
                            rng,
                            world,
                            p.pos,
                            p.w as i32,
                            p.h as i32,
                            306,
                            0.0,
                            0.0,
                            0,
                            Color::TRANSPARENT,
                            scale,
                        );
                        let speed = 0.1 + rng.next_float() * 1.2;
                        if let Some(d) = sink.slot_mut(idx) {
                            d.velocity = crate::projectile::rotate(heading, ai_angle as f32)
                                * 8.0
                                * speed;
                            d.color = sticker_dust_color(i);
                            d.no_gravity = true;
                        }
                    }
                }
            }
            // `:41324-41328` — the rotation (the card cancels the +π/2).
            p.rot = p.vel.y.atan2(p.vel.x) + std::f32::consts::FRAC_PI_2;
            if card {
                p.rot -= std::f32::consts::FRAC_PI_2;
            }
            if card {
                // `:41329-41339` — the sine flutter (double maths, the
                // `0.10000000149011612` float literal is π·0.1's f32 cast).
                let num7 = std::f32::consts::PI / 30.0;
                let num8 = 40.0 * p.ai[2];
                let mut num9 =
                    (num8 * num7 * num7) as f64 * (0.0 - ((p.ai[1] * num7) as f64).sin());
                if p.ai[1] == 1.0 {
                    num9 += (num8 * num7) as f64;
                }
                p.vel += crate::projectile::rotate(Vec2::Y, p.rot) * num9 as f32;
            }
        }
    }
    if p.ai[0] == 1.0 {
        // `:41342-41526` — the stick state.
        p.frame = 0;
        // `:41346` — `center` captured BEFORE the pin (the dust anchors).
        let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        p.ignore_water = true;
        p.tile_collide = false;
        // `:41349-41365` — the stick lifetime: 15 s stock; the 636/1024 read
        // 5·MaxUpdates, the 971/975 read 9·MaxUpdates.
        let max_updates = p.extra_updates as f32 + 1.0;
        let num11 = match p.kind {
            DAYBREAK | DEAD_CELLS_KILLING_DECK_CARD => 5.0 * max_updates,
            TENTACLE_SPIKE | BLOOD_BUTCHERER => 9.0 * max_updates,
            _ => 15.0,
        };
        if card && p.local_ai[0] == 0.0 {
            // `:41366-41375` — the 12-dust stick-entry ring: per dust the
            // scale argument NextFloat, the `Dust.NewDustDirect` six
            // internals, then the velocity argument NextFloat.
            let heading = p.vel.normalize_or_zero();
            for j in 0..12 {
                let scale = 0.8 + rng.next_float() * 1.7;
                let idx = sink.new_dust_direct(
                    rng,
                    world,
                    p.pos,
                    p.w as i32,
                    p.h as i32,
                    306,
                    0.0,
                    0.0,
                    0,
                    Color::TRANSPARENT,
                    scale,
                );
                let speed = 0.1 + rng.next_float() * 1.2;
                if let Some(d) = sink.slot_mut(idx) {
                    let angle = std::f32::consts::TAU * j as f32 / 12.0;
                    d.velocity = crate::projectile::rotate(heading, angle) * 8.0 * speed;
                    d.color = sticker_dust_color(j);
                    d.no_gravity = true;
                }
            }
        }
        // `:41376-41386` — the age + the 30-tick HitEffect pulse flag (the
        // pulse body is a visual skip; the card never pulses).
        p.local_ai[0] += 1.0;
        let _flag2 = p.local_ai[0] % 30.0 == 0.0 && !card;
        let num12 = p.ai[1] as i32;
        let mut kill = false;
        if card && num12 == -1 {
            // `:41387-41449` — the tile-stuck scan: a solid (non-platform)
            // tile within the ±7-padded box zeroes the velocity; no tile
            // found means the card returns to the owner.
            let x0 = ((p.pos.x / 16.0) as i32 - 1).clamp(0, world.width);
            let x1 = (((p.pos.x + p.w) / 16.0) as i32 + 2).clamp(0, world.width);
            let y0 = ((p.pos.y / 16.0) as i32 - 1).clamp(0, world.height);
            let y1 = (((p.pos.y + p.h) / 16.0) as i32 + 2).clamp(0, world.height);
            let mut found = false;
            for k in x0..x1 {
                for l in y0..y1 {
                    let Some(t) = world.tile(k, l) else { continue };
                    // `:41404` — `nactive()`: active and not in the framed-off
                    // (`inActive`) state (the actuator's inert state).
                    if t.active()
                        && !t.inactive()
                        && tr_core::tiledata::TILE_SOLID.has(t.kind)
                        && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
                    {
                        let (vx, vy) = (k as f32 * 16.0, l as f32 * 16.0);
                        if p.pos.x + p.w + 7.0 > vx
                            && p.pos.x - 7.0 < vx + 16.0
                            && p.pos.y + p.h + 7.0 > vy
                            && p.pos.y - 7.0 < vy + 16.0
                        {
                            p.vel = Vec2::ZERO;
                            found = true;
                        }
                    }
                }
            }
            if !found {
                kill = true;
            }
            if p.local_ai[0] >= 60.0 * num11 {
                kill = true;
            }
        } else if p.local_ai[0] >= 60.0 * num11 {
            kill = true;
        } else if num12 < 0 || num12 as usize >= npcs.len() {
            kill = true;
        } else {
            let n = &npcs[num12 as usize];
            if n.hp > 0 && !n.dont_take_damage {
                // `:41439-41440` — the pin: `Center = npc.Center - vel * 2`.
                let (ncx, ncy) = n.center();
                let cx = ncx - p.vel.x * 2.0;
                let cy = ncy - p.vel.y * 2.0;
                p.pos = Vec2::new(cx - p.w * 0.5, cy - p.h * 0.5);
                p.gfx_off_y = n.gfx_off_y;
            } else {
                kill = true;
            }
        }
        if kill {
            if card {
                // `:41450-41462` — the return transition:
                // velocity zero, ai[0]=2, `ResetLocalNPCHitImmunity();
                // Damage();` — the Damage() reads `Damage_GetHitbox` at the
                // STUCK position, BEFORE the `ai[0] == 2f` block
                // (`:41527-41567`: the return velocity + latch fan) and
                // `UpdatePosition` (`:20466`) integrate the return step.
                // The live dispatch drives the split: this call stops here
                // (`StopBeforeReturn`) so its recall walk sees the stuck
                // rect, then `target_sticker_step_dusted_return` runs the
                // `ai[0] == 2` block in the SAME tick (C# falls straight into
                // it); the single-call witness entries run it here.
                p.vel = Vec2::ZERO;
                p.ai[0] = 2.0;
                p.net_update = true;
                transitioned = true;
                if matches!(stage, StickerStage::StopBeforeReturn) {
                    return true;
                }
            } else {
                p.kill_time_left = p.time_left;
                p.active = false;
                p.time_left = 0;
                return false;
            }
        }
        if !kill && p.kind == TENTACLE_SPIKE {
            // `:41468-41487` — the every-other-tick blood pulse + the
            // rotation latch. The C# gate is `num12 > 0` (index 0 draws
            // nothing). Draw order: the `NextFloatDirection` velocity jitter
            // (one `NextDouble`, `:41473`), then `Dust.NewDustPerfect(
            // vector3, 4, value, 0, new Color(120, 50, 120), 0.65f)` (six
            // 0×0 internals, `:41474`), then the fadeIn/noGravity writes.
            if num12 > 0
                && (num12 as usize) < npcs.len()
                && p.time_left % 2 == 0
            {
                let n = &npcs[num12 as usize];
                let vector3 = center - p.vel.normalize_or_zero() * 8.0;
                let jitter = nfd(rng);
                let value = Vec2::new(n.vx, n.vy) + Vec2::new(jitter * 0.35, 2.5);
                let idx = sink.new_dust_perfect(
                    rng,
                    world,
                    vector3,
                    4,
                    Some(value),
                    0,
                    Color::new(120, 50, 120, 255),
                    0.65,
                );
                if let Some(d) = sink.slot_mut(idx) {
                    d.fade_in = 0.25;
                    d.no_gravity = true;
                }
            }
            if p.local_ai[1] == 0.0 {
                p.local_ai[1] = 1.0;
                p.rot = p.vel.y.atan2(p.vel.x) + std::f32::consts::FRAC_PI_2;
            }
        }
        if !kill && p.kind == BLOOD_BUTCHERER {
            // `:41488-41525` — the every-other-tick gore pulse + the latch's
            // 10-dust ring. Pulse draw order: the `RotatedByRandom` pair
            // (two `NextDouble`s, `:41492`), `Dust.NewDustPerfect(center, 5,
            // Vector2.Zero, 0, default, 1.5f)` (six 0×0 internals, `:41493`),
            // the first `NextFloatDirection` (`:41497`), `CloneDust` →
            // `NewDust(rf.position, 0, 0, rf.type)` (six 0×0 internals,
            // `:41498`), the second `NextFloatDirection` (`:41499`), the
            // `Next(3)` clone gate (`:41501`) and on 0 a second `CloneDust`
            // (six internals) + one `RotatedByRandom` pair (`:41504`).
            if num12 > 0
                && (num12 as usize) < npcs.len()
                && p.time_left % 2 == 0
            {
                let dir = p.vel.normalize_or_zero();
                let r1 = rbr_draws(rng, 0.19634954631328583);
                let vector4 = dir * -7.0 + crate::projectile::rotate(dir, r1);
                let idx = sink.new_dust_perfect(
                    rng,
                    world,
                    center,
                    5,
                    Some(Vec2::ZERO),
                    0,
                    Color::default(),
                    1.5,
                );
                let spinning = vector4 * 0.85 + Vec2::new(0.0, 0.85);
                let tau = std::f32::consts::TAU;
                let a1 = tau * nfd(rng) * 0.025;
                let mut vel = crate::projectile::rotate(spinning, a1);
                if let Some(d) = sink.slot_mut(idx) {
                    d.scale = 1.1;
                    d.velocity = vel;
                }
                let idx2 = sink.clone_dust(rng, world, idx);
                let a2 = tau * nfd(rng) * 0.025;
                vel = crate::projectile::rotate(spinning, a2);
                if let Some(d) = sink.slot_mut(idx2) {
                    d.velocity = vel;
                    d.position += vel;
                }
                if rng.next_range(0, 3) == 0 {
                    let idx3 = sink.clone_dust(rng, world, idx2);
                    let r2 = rbr_draws(rng, 0.39269909262657166);
                    if let Some(d) = sink.slot_mut(idx3) {
                        d.velocity = crate::projectile::rotate(vel, r2) * 0.9;
                    }
                }
            }
            if p.local_ai[1] == 0.0 {
                p.local_ai[1] = 1.0;
                p.rot = p.vel.y.atan2(p.vel.x) + std::f32::consts::FRAC_PI_2;
                // `:41515-41523` — the latch's 10-dust ring: per m
                // `NextVector2CircularEdge(4f, 4f)` (`NextVector2Unit()`: one
                // `NextFloat` angle, `Utils.cs:1288-1300`) then
                // `Dust.NewDustPerfect(vector5, 5, Vector2.Zero, 0, default,
                // 1.5f)` (six 0×0 internals).
                for _ in 0..10 {
                    let angle = rng.next_float() * std::f32::consts::TAU;
                    let vector6 = Vec2::new(angle.cos(), angle.sin()) * 4.0;
                    let idx = sink.new_dust_perfect(
                        rng,
                        world,
                        center,
                        5,
                        Some(Vec2::ZERO),
                        0,
                        Color::default(),
                        1.5,
                    );
                    if let Some(d) = sink.slot_mut(idx) {
                        d.scale = 1.5;
                        d.velocity = vector6;
                        d.no_gravity = true;
                    }
                }
            }
        }
        let _ = center; // the 971/975 dust anchors read it above
    }
    if p.ai[0] == 2.0 {
        // `:41527-41567` — the card's return-to-owner state (1024 only).
        if card {
            card_frame_machine(p);
        }
        p.tile_collide = false;
        let Some(pl) = owner else {
            // `!player.active` — the inactive player kills the card (the
            // transition's inline Damage() ran before this block in the same
            // tick's first half).
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            return transitioned;
        };
        let proj_rect = tr_core::whip::Rect::new(
            p.pos.x as i32, p.pos.y as i32, p.w as i32, p.h as i32,
        );
        if pl.dead || pl.hitbox.intersects(proj_rect) {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            return transitioned;
        }
        let dir = (pl.center - Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5))
            .normalize_or_zero();
        p.vel = dir * 16.0;
        // `:41549-41554` — the rotation (+π/2 then the card's −π/2).
        p.rot = p.vel.y.atan2(p.vel.x);
        if card && p.local_ai[1] == 0.0 {
            // `:41555-41566` — the return-latch six-dust fan: per dust the
            // scale argument NextFloat (`0.8 + NextFloat * 1.7`), then the
            // `Dust.NewDustDirect(position, width, height, 306, 0, 0, 0,
            // Color.Transparent, scale)` six internals, then the velocity
            // expression `SafeNormalize(velocity) * 3 * (-1 + NextFloat * 2)
            // + NextVector2Circular(1, 1)` (one spread NextFloat, then the
            // circular unit + radius NextFloats); colour + noGravity + the
            // `position = Center` overwrite follow.
            p.local_ai[1] += 1.0;
            let heading = p.vel.normalize_or_zero();
            let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            for n in 0..6 {
                let scale = 0.8 + rng.next_float() * 1.7;
                let idx = sink.new_dust_direct(
                    rng,
                    world,
                    p.pos,
                    p.w as i32,
                    p.h as i32,
                    306,
                    0.0,
                    0.0,
                    0,
                    Color::TRANSPARENT,
                    scale,
                );
                let spread = -1.0 + rng.next_float() * 2.0;
                let angle = rng.next_float() * std::f32::consts::TAU;
                let unit = Vec2::new(angle.cos(), angle.sin());
                let radius = rng.next_float();
                if let Some(d) = sink.slot_mut(idx) {
                    d.velocity = heading * 3.0 * spread + unit * radius;
                    d.color = sticker_dust_color(n);
                    d.no_gravity = true;
                    d.position = center;
                }
            }
        }
    }
    // `:41568-41575` — the 614/636 light casts: SKIPPED (no light layer).
    // `AI_113_UpdateDrawLayer` (`:41576` -> `:41579-41599`) runs in the
    // `target_sticker_step_core` wrapper after the body returns.
    // Movement: the kill-on-tile stand-in; the card sticks to tiles instead
    // (`HandleMovement`'s 1024 arm `:18303-18318`).
    if card && p.tile_collide && p.ai[0] < 2.0 {
        // `GetCollisionParams` (`:19982-19986`): the card's collision box is
        // 4×4 centred (`Center - (4,4) * 0.5`).
        let (cw, ch) = (4.0f32, 4.0f32);
        let ox = p.pos.x + p.w * 0.5 - cw * 0.5;
        let oy = p.pos.y + p.h * 0.5 - ch * 0.5;
        let nx = ox + p.vel.x;
        let ny = oy + p.vel.y;
        let hit_x = crate::player::collides_rect(world, nx, oy, cw, ch);
        let hit_y = crate::player::collides_rect(world, ox, ny, cw, ch);
        if hit_x || hit_y {
            if p.ai[0] == 0.0 {
                // `:18307` — Collision.HitTiles(position, lastVelocity,
                // width, height): the KillTile effectOnly dust draws on the
                // same Main.rand stream BEFORE the Item10 cue (A04-0031).
                card_hit_tiles_dust(p, world, rng, sink);
                // `:18308-18309` — the Item10 cue, then
                // `position += velocity` with the TileCollision-resolved
                // velocity (the blocked axis zeroed).
                p.wants_sound = Some((2, 10, p.pos.x, p.pos.y, 0.0, 1.0));
                p.pos += Vec2::new(
                    if hit_x { 0.0 } else { p.vel.x },
                    if hit_y { 0.0 } else { p.vel.y },
                );
            }
            // `:18311-18317` — the tile pin: ai[0]=1, ai[1]=-1, the velocity
            // collapses to its unit heading (`lastVelocity.SafeNormalize`).
            p.ai[0] = 1.0;
            p.ai[1] = -1.0;
            p.vel = p.vel.normalize_or_zero();
            // `UpdatePosition` (`:20466`) integrates the unit latch step in
            // the same tick.
            p.pos += crate::projectile_wet::free_move_velocity(p);
            return false;
        }
        // No contact: integrate the full step (the collision box is centred,
        // so the slot moves by the same velocity).
        p.pos += p.vel;
        return false;
    }
    kill_step(p, world);
    transitioned
}

/// `AI()`'s aiStyle-36 arm (`Projectile.cs:27622-27802`) for the bees
/// (181/566), the 189 and the 307 (c1991; the 316 is the pool-side
/// `ai_bat`). `npcs` feeds the homing scan. The 307's three type-184 dusts
/// (`:27653-27663`) ride `projectile_trail_dust::tiny_eater_trail` on the
/// live pool (the single-source emitter); the other kinds draw nothing
/// from `Main.rand` here.
pub(crate) fn bee_step(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:27624-27627` — a bee drowns on contact with water (not honey or
    // shimmer); `type != 307` is the exemption (`:27624`).
    if p.kind != 307 && p.wet && !p.honey_wet && !p.shimmer_wet {
        // `Kill()` does not return: C# still runs the alpha/rotation/homing
        // AI tail and `HandleMovement` on the dead slot this tick
        // (`Projectile.cs:27624-27627`, `:17025-17040`).
        p.kill_now();
    }
    // `:27628-27639` — the alpha fade-in: `alpha>0` → `alpha-=50`, else
    // `extraUpdates=0`; clamp 0.
    if p.alpha > 0 {
        p.alpha -= 50;
    } else {
        p.extra_updates = 0;
    }
    if p.alpha < 0 {
        p.alpha = 0;
    }
    // `:27640-27697` — the 307 branch vs the non-307 branch.
    if p.kind == 307 {
        // `:27640-27652` — `rotation = Atan2(velocity.Y, velocity.X) - 1.57f`,
        // 6-tick frameCounter, 2-frame wrap.
        p.rot = p.vel.y.atan2(p.vel.x) - 1.57;
        p.frame_counter += 1;
        if p.frame_counter >= 6 {
            p.frame += 1;
            p.frame_counter = 0;
        }
        if p.frame >= 2 {
            p.frame = 0;
        }
        // `:27653-27663` — the three type-184 dusts at `Center − v/3·i`,
        // box w×h, position pinned, velocity zeroed, scale 0.5 (WIRED).
        {
            let slot = crate::projectile_trail_dust::TrailSlot::of(&*p);
            crate::projectile_trail_dust::tiny_eater_trail(&slot, rng, dust, dust_ctx, world);
        }
    } else {
        // `:27667-27696` — the sprite direction off the velocity sign,
        // `rotation = velocity.X * 0.1`, the 3-tick frame flutter wrapping
        // at 3 (the 316's flipped sprite is the pool-side `ai_bat`).
        if p.vel.x > 0.0 {
            p.sprite_direction = 1;
        } else if p.vel.x < 0.0 {
            p.sprite_direction = -1;
        }
        p.rot = p.vel.x * 0.1;
        p.frame_counter += 1;
        if p.frame_counter >= 3 {
            p.frame += 1;
            p.frame_counter = 0;
        }
        if p.frame >= 3 {
            p.frame = 0;
        }
    }
    // `:27698-27722` — the homing scan: `ai[0]++`, pin at 30, then the
    // closest chaseable NPC within 800 Manhattan with a clear line.
    let mut tx = p.pos.x;
    let mut ty = p.pos.y;
    let mut best = 100000.0f32;
    let mut found = false;
    p.ai[0] += 1.0;
    if p.ai[0] > 30.0 {
        p.ai[0] = 30.0;
        let cx = p.pos.x + ((p.w as i32) / 2) as f32;
        let cy = p.pos.y + ((p.h as i32) / 2) as f32;
        for n in npcs {
            // `CanBeChasedBy(this) && (!npc.wet || npc.type == 370 || type == 307)`
            // (`:27708`) — the bees (181/566) refuse a wet NPC UNLESS it is
            // Duke Fishron (370), which the bees may chase while wet; the
            // 307 chases wet NPCs too (c1991). The port's `Npc.wet` carries
            // the flag, `NpcKind::DukeFishron` the type.
            if !chaseable(n)
                || (n.wet && n.kind != crate::npc::NpcKind::DukeFishron && p.kind != 307)
            {
                continue;
            }
            let (nw, nh) = n.size();
            let (nx, ny) = (
                n.x + ((nw as i32) / 2) as f32,
                n.y + ((nh as i32) / 2) as f32,
            );
            let d = (cx - nx).abs() + (cy - ny).abs();
            if d < 800.0 && d < best && can_hit(world, p.pos.x, p.pos.y, p.w, p.h, n.x, n.y, nw, nh) {
                best = d;
                tx = nx;
                ty = ny;
                found = true;
            }
        }
    }
    // `:27723-27731` — no target: aim 100 velocity-steps ahead; otherwise the
    // 307 turns friendly (`:27728-27731`).
    if !found {
        tx = p.pos.x + p.w * 0.5 + p.vel.x * 100.0;
        ty = p.pos.y + p.h * 0.5 + p.vel.y * 100.0;
    } else if p.kind == 307 {
        p.friendly = true;
    }
    // `:27732-27761` — the per-kind speed/accel: the bee 6/0.1, the 189
    // 9/0.2 (`:27734-27738`), the 307 13/0.35 (`:27739-27743`), the giant
    // bee 6.8/0.14 (`:27757-27761`).
    let (speed, accel) = if p.kind == GIANT_BEE {
        (6.8, 0.14)
    } else if p.kind == 307 {
        (13.0, 0.35)
    } else if p.kind == 189 {
        (9.0, 0.2)
    } else {
        (6.0, 0.1)
    };
    // `:27762-27769` — the aim vector normalized to `speed`.
    let cx = p.pos.x + p.w * 0.5;
    let cy = p.pos.y + p.h * 0.5;
    let mut dx = tx - cx;
    let mut dy = ty - cy;
    let len = (dx * dx + dy * dy).sqrt();
    let scale = speed / len;
    dx *= scale;
    dy *= scale;
    // `:27770-27801` — the per-axis accel steering with the crossing boost.
    if p.vel.x < dx {
        p.vel.x += accel;
        if p.vel.x < 0.0 && dx > 0.0 {
            p.vel.x += accel * 2.0;
        }
    } else if p.vel.x > dx {
        p.vel.x -= accel;
        if p.vel.x > 0.0 && dx < 0.0 {
            p.vel.x -= accel * 2.0;
        }
    }
    if p.vel.y < dy {
        p.vel.y += accel;
        if p.vel.y < 0.0 && dy > 0.0 {
            p.vel.y += accel * 2.0;
        }
    } else if p.vel.y > dy {
        p.vel.y -= accel;
        if p.vel.y > 0.0 && dy < 0.0 {
            p.vel.y -= accel * 2.0;
        }
    }
    // Movement: `HandleMovement`'s bee bounce arm while `penetrate > 0`
    // (`:18924-18939`), else the default kill arm (`:19869-19873`) — both
    // inside `kill_step` (c1992).
    kill_step(p, world);
}

/// `StatusNPC`'s thrown-consumable debuffs, called on a landed hit
/// (`Projectile.cs:13580`). The explicit rolls stay in C# order on the pass's
/// stream. The bone javelin's Daybroken is gated on `ai[1] == npc_idx` (the
/// stick pin, `:11272`) - the pool sets the pin BEFORE this call (the
/// `:13210-13217` stick runs ahead of `StatusNPC`).
pub(crate) fn thrown_on_hit(p: &Projectile, npc: &mut Npc, npc_idx: u16, rng: &mut dyn DropRng) {
    // A04-0059: the Ale 669 (`:11251-11254`) and Molotov/Greek fire
    // 399-402 (`:11444-11447`) rolls moved into `special_arrows::status_npc_flags`
    // at their C# positions ABOVE the frostBurn arm (`:11456-11458`); only the
    // post-frostBurn arms stay in this helper.
    // `:11566-11572` - the poisoned knife (54): 1/2 Poisoned 600.
    if p.kind == POISONED_KNIFE && rng.next_range(0, 2) == 0 {
        npc.buffs.add_buff(20, 600);
    }
    // `:11272-11275` - the bone javelin (598): Daybroken 900 when pinned to
    // this NPC (`ai[1] == i`).
    if p.kind == BONE_JAVELIN && p.ai[1] == npc_idx as f32 {
        npc.buffs.add_buff(169, 900);
    }
    // W4-d12 F1 — the rest of the 113 census' pin-gated debuffs, in the C#
    // StatusNPC order: the Daybreak's Daybreak 300 (`:11276-11279`), the
    // Tentacle Spike's TentacleSpike 540 (`:11280-11283`), the Blood
    // Butcherer's BloodButcherer 540 (`:11284-11287`), the Stardust Cell's
    // StardustMinionBleed 900 (`:11312-11315`). All unconditional (no roll).
    use crate::projectile::{
        BLOOD_BUTCHERER, DAYBREAK, STARDUST_CELL_MINION_SHOT, TENTACLE_SPIKE,
    };
    if p.kind == DAYBREAK && p.ai[1] == npc_idx as f32 {
        npc.buffs.add_buff(189, 300);
    }
    if p.kind == TENTACLE_SPIKE && p.ai[1] == npc_idx as f32 {
        npc.buffs.add_buff(337, 540);
    }
    if p.kind == BLOOD_BUTCHERER && p.ai[1] == npc_idx as f32 {
        npc.buffs.add_buff(344, 540);
    }
    if p.kind == STARDUST_CELL_MINION_SHOT && p.ai[1] == npc_idx as f32 {
        npc.buffs.add_buff(183, 900);
    }
}

/// The water bottles' splash conversion - `Kill()`'s `:79368-79384` arm:
/// `WorldGen.Convert(centerTile, conversionType, 4)` (the size-4 overload
/// `WorldGen.cs:55067-55083`, the Manhattan<6 diamond). The holy water
/// hallow (type 2), the unholy water corruption (type 1), the blood water
/// crimson (type 4). W4-f25 wiring: the hallow arm rides the C3 cell
/// (`spread::convert_sized_hallow`, the full type-2 ladder incl. the
/// torch/golf/mud-adjacency rows); the two evil arms keep the
/// `convert_cell_flavor` per-cell map until d1's type-1/4 cells land (the
/// `convert_cleanse` precedent); the reframe rides its documented
/// `reframe_area` superset. The conversion's tree cross-kill / frame rolls
/// ride the caller's `genRand` (`WorldGen.cs:56317`), so `rng` is the same
/// live stream the projectile update already advances (a03-P1-2).
pub(crate) fn water_death(
    p: &Projectile,
    world: &mut World,
    rng: &mut dyn tr_core::loot::DropRng,
) {
    // `:79370-79371` - the centre tile (`(position + width/2) / 16`).
    let i = (p.pos.x + p.w * 0.5) as i32 / 16;
    let j = (p.pos.y + p.h * 0.5) as i32 / 16;
    // The live `UpdateProjectiles` stream IS `WorldGen.genRand`
    // (`WorldGen.cs:4445`, the `SwapRandom`); a scripted test stream has no
    // concrete `UnifiedRandom`, so the scratch generator keeps the tests
    // deterministic (projectile_ai_misc's `ai_spray` precedent).
    let mut scratch;
    let gen_rng: &mut tr_core::UnifiedRandom = match rng.as_unified_random() {
        Some(r) => r,
        None => {
            scratch = tr_core::UnifiedRandom::default();
            &mut scratch
        }
    };
    if p.kind == HOLY_WATER {
        // `:79374` - `WorldGen.Convert(i2, j, 2, 4)`: the C3 walk + cell.
        tr_core::spread::convert_sized_hallow_rng(world, i, j, 4, gen_rng);
        return;
    }
    let flavor = match p.kind {
        UNHOLY_WATER => tr_core::spread::ConversionFlavor::Corruption,
        BLOOD_WATER => tr_core::spread::ConversionFlavor::Crimson,
        _ => return,
    };
    // `WorldGen.Convert(i, j, type, 4)` (`:55073-55082`): the size-4 box with
    // the `|k-i| + |l-j| < 6` diamond and the `InWorld(k, l, 1)` guard.
    for k in (i - 4)..=(i + 4) {
        for l in (j - 4)..=(j + 4) {
            if (k - i).abs() + (l - j).abs() < 6
                && k >= 1
                && l >= 1
                && k < world.width - 1
                && l < world.height - 1
            {
                tr_core::spread::convert_cell_flavor_rng(world, k, l, flavor, true, gen_rng);
            }
        }
    }
}

/// The beenade's bee-burst spawn request — one bee's resolved stats. The pool
/// resolves it through `spawn_with_data_ai_owned` (the beenade's owner). The
/// draws that produced it are consumed by [`beenade_death_no_gores`] in C#
/// order.
pub(crate) struct BeeSpawn {
    pub kind: u16,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
    pub knock_back: f32,
}

/// `Kill()`'s beenade arm (`Projectile.cs:78098-78137`), the owner-gated bee
/// burst (`:78127-78136`): the `Next(15,25)` bee count and, per bee, the
/// velocity pair + `beeType`/`beeDamage`/`beeKB`. Returns the resolved bee
/// spawns. In C# the four gores precede the burst (`:78107-78126`); they are
/// owned by the pool's `gore_death_arms` 183 arm (`projectile_gore_k::bee_gores`,
/// the same 4×3 draws) — spending them here as well would double the
/// `UpdateProjectiles` stream (a07-122). `strong_bees` mirrors
/// `Player.strongBees` (the Hive Pack accessory, `Player.cs:12417-12426`);
/// `base_damage` is the beenade's `this.damage`.
///
/// The C# named-argument evaluation order (`:78134`): SpeedX, SpeedY, then
/// Type (`beeType()`), Damage (`beeDamage`), KnockBack (`beeKB(0f)`) — the
/// velocity rolls precede the bee-type coin flip (the `hurt_modifiers` order).
/// The bee burst is owner-gated (`if (owner == Main.myPlayer)` at `:78127`) —
/// see [`beenade_death_no_gores_gated`] (c1994).
#[cfg(test)]
pub(crate) fn beenade_death(
    p: &Projectile,
    strong_bees: bool,
    rng: &mut dyn DropRng,
) -> Vec<BeeSpawn> {
    beenade_death_no_gores(p, strong_bees, rng)
}

/// W4-g16 wiring — the beenade's bee burst WITHOUT the four-gore census
/// row: the pool's death hook spawns the gores for real
/// (`projectile_gore_k::bee_gores`, the same 4×3 draws) before calling
/// this, so the bee-count/velocity/type/damage rolls keep their C# order
/// (`Projectile.cs:78107-78136`: the four gore rows once, then
/// `int num864 = Main.rand.Next(15, 25);` at `:78129`).
///
/// This legacy entry keeps the pre-c1994 folding of the owner gate to true;
/// the live death hook and the owner-aware tests use
/// [`beenade_death_no_gores_gated`] with `local = self.slots[slot].owner ==
/// local_owner`.
#[cfg(test)]
pub(crate) fn beenade_death_no_gores(
    p: &Projectile,
    strong_bees: bool,
    rng: &mut dyn DropRng,
) -> Vec<BeeSpawn> {
    beenade_death_no_gores_gated(p, strong_bees, true, rng)
}

/// c1994 — the beenade's `Kill()` bee burst behind the C# owner gate
/// (`Projectile.cs:78127-78136`):
/// `if (owner == Main.myPlayer) { int num864 = Main.rand.Next(15, 25); for
/// (...) { float speedX = (float)Main.rand.Next(-35, 36) * 0.02f; float
/// speedY = ...; NewProjectile(..., Main.player[owner].beeType(),
/// Main.player[owner].beeDamage(damage), Main.player[owner].beeKB(0f),
/// Main.myPlayer); } }`.
/// A foreign owner (`local == false`) spends ZERO draws and spawns nothing;
/// the four gore rows (`:78107-78126`) stay unconditional in `bee_gores`.
pub(crate) fn beenade_death_no_gores_gated(
    p: &Projectile,
    strong_bees: bool,
    local: bool,
    rng: &mut dyn DropRng,
) -> Vec<BeeSpawn> {
    let mut out = Vec::new();
    if !local {
        return out;
    }
    // `:78129` — `int num864 = Main.rand.Next(15, 25);`.
    let count = rng.next_range(15, 25);
    for _ in 0..count {
        // `:78132-78133` — SpeedX then SpeedY: `Next(-35,36) * 0.02` each.
        let vx = rng.next_range(-35, 36) as f32 * 0.02;
        let vy = rng.next_range(-35, 36) as f32 * 0.02;
        // `beeType()` (`Player.cs:12417-12426`): the strong-bee coin flip.
        let (kind, strong) = if strong_bees && rng.next_range(0, 2) == 0 {
            (GIANT_BEE, true)
        } else {
            (BEE, false)
        };
        // `beeDamage(this.damage)` (`Player.cs:12428-12435`).
        let damage = if strong {
            p.damage + rng.next_range(1, 4)
        } else {
            p.damage + rng.next_range(0, 2)
        };
        // `beeKB(0f)` (`Player.cs:12437-12444`): strong `0.5 + 0*1.1 = 0.5`.
        let knock_back = if strong { 0.5 } else { 0.0 };
        out.push(BeeSpawn {
            kind,
            x: p.pos.x,
            y: p.pos.y,
            vx,
            vy,
            damage,
            knock_back,
        });
    }
    out
}

/// The molotov's greek-fire spawn request — one fire's resolved stats.
pub(crate) struct FireSpawn {
    pub kind: u16,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
}

/// `Kill()`'s molotov arm (`Projectile.cs:75361-75394`): the six greek fires.
/// The dust bodies are skipped (their `Dust.NewDust` internal rolls go with
/// the dust pool); the owner-gated fire loop's explicit draws stay. Per fire
/// (`:75389-75391`): the X offset `(-velocity.X) * Next(20,50) * 0.01 +
/// Next(-20,21) * 0.4`, the Y offset `(-|velocity.Y|) * Next(30,50) * 0.01 +
/// Next(-20,5) * 0.4`, the spawn at `Center + (offX, offY)` with velocity
/// `(offX, offY)`, type `400 + Next(3)`, damage `(int)(damage * 0.5)`, kb 0.
/// Legacy entry: folds the owner gate to true — use [`molotov_death_gated`]
/// (c1994).
#[cfg(test)]
pub(crate) fn molotov_death(p: &Projectile, rng: &mut dyn DropRng) -> Vec<FireSpawn> {
    molotov_death_gated(p, true, rng)
}

/// c1994 — the molotov's `Kill()` greek-fire burst behind the C# owner gate
/// (`Projectile.cs:75385-75393`):
/// `if (Main.myPlayer == owner) { for (int num483 = 0; num483 < 6;
/// num483++) { float num484 = (0f - velocity.X) * (float)Main.rand.Next(20,
/// 50) * 0.01f + (float)Main.rand.Next(-20, 21) * 0.4f; float num485 = (0f
/// - Math.Abs(velocity.Y)) * (float)Main.rand.Next(30, 50) * 0.01f + (float)
/// Main.rand.Next(-20, 5) * 0.4f; NewProjectile(..., 400 + Main.rand.Next(3),
/// (int)((double)damage * 0.5), 0f, owner); } }`.
/// A foreign owner (`local == false`) spends ZERO draws and spawns nothing
/// (the dust loops `:75365-75384` are unconditional but their bodies live in
/// the dust lane). The live death hook passes
/// `self.slots[slot].owner == local_owner`.
pub(crate) fn molotov_death_gated(
    p: &Projectile,
    local: bool,
    rng: &mut dyn DropRng,
) -> Vec<FireSpawn> {
    let mut out = Vec::new();
    if !local {
        return out;
    }
    let cx = p.pos.x + p.w * 0.5;
    let cy = p.pos.y + p.h * 0.5;
    // `:75387-75392` — the owner-gated six-fire loop.
    for _ in 0..6 {
        // `:75389` — the X offset: two draws, `Next(20,50)` then `Next(-20,21)`.
        let off_x = (-p.vel.x) * rng.next_range(20, 50) as f32 * 0.01
            + rng.next_range(-20, 21) as f32 * 0.4;
        // `:75390` — the Y offset: `Next(30,50)` then `Next(-20,5)`.
        let off_y = (-p.vel.y.abs()) * rng.next_range(30, 50) as f32 * 0.01
            + rng.next_range(-20, 5) as f32 * 0.4;
        // `:75391` — the fire type `400 + Next(3)` (the THIRD draw of the row).
        let kind = 400 + rng.next_range(0, 3) as u16;
        out.push(FireSpawn {
            kind,
            x: cx + off_x,
            y: cy + off_y,
            vx: off_x,
            vy: off_y,
            damage: (p.damage as f64 * 0.5) as i32,
        });
    }
    out
}

/// `Kill()`'s Ale arm (`Projectile.cs:73219-73254`) — the 669 dust census
/// (12× dust 4 at `:73223-73228`, then 80 pairs at `:73229-73238`, each pair
/// drawing `Next(10,71)` at `:73234` + `Next(10,41)` at `:73237`) is owned by
/// the death-dust lane's `669` arm (`projectile_death_dust.rs`), which spends
/// the draws with the `NewDustDirect` internals on the same
/// `UpdateProjectiles` stream. This hook must spend NOTHING; it stays as the
/// call-site seam until the `projectile.rs` `ale_death` call is dropped
/// (a07-123). The sound 13 cue, the `Resize(144,144)`, the Tipsy grants and
/// the `Damage()` walk ride the pool's death hook ([`ProjectilePool`]).
pub(crate) fn ale_death_draws(_rng: &mut dyn DropRng) {}

/// W4-d12 F1 — the 636 Daybreak's `Kill()` spawn request: the 953 explosion
/// at the spear's centre (`Projectile.cs:73428`), damage carried, kb 10,
/// `ai1 = 0.85 + NextFloat * 1.15` (the explosion's scale seed).
pub(crate) struct DaybreakBlast {
    pub x: f32,
    pub y: f32,
    pub damage: i32,
    pub ai1: f32,
}

/// W4-d12 F1 — the target-sticker census' `Kill()` arms, in C# body order:
/// the Daybreak's 953 spawn (`Projectile.cs:73408-73430`), the Stardust
/// Cell shot's 10-dust puff (`:73431-73440`, ZERO explicit draws), the
/// Tentacle Spike's 6-dust trail (`:75443-75460`, ZERO explicit draws) and
/// the Killing Deck card's Item8 + 12-dust ring (`:76345-76355`; the Item8
/// cue at `:76347`, the 12-dust ring at `:76348-76354`).
/// `local` is the C#'s `Main.myPlayer == this.owner` spawn gate (`:73426`).
/// Returns the 953 spawn request (the pool resolves it) and parks the
/// card's Item8 cue on `wants_sound`. The dust censuses are owned once by
/// the death-dust lane on the same `UpdateProjectiles` stream: the 636 arm
/// (`projectile_death_dust.rs`, 2 trail points `oldPos[0]`/`oldPos[3]` × 5
/// dust, `:73411-73425`) and the 1024 arm (the 12-dust-306 ring,
/// `:76348-76354`, `NewDustDirect` six-internal draws included) — this hook
/// keeps only the 636 spawn's `NextFloat` scale seed INSIDE the owner gate
/// (`:73428`); for the card it spends ZERO draws (c1989, the same single-
/// owner rule as c1996).
pub(crate) fn sticker_death(
    p: &mut Projectile,
    local: bool,
    rng: &mut dyn DropRng,
) -> Option<DaybreakBlast> {
    use crate::projectile::{
        DAYBREAK, DEAD_CELLS_KILLING_DECK_CARD, STARDUST_CELL_MINION_SHOT, TENTACLE_SPIKE,
    };
    match p.kind {
        DAYBREAK => {
            // The 636 dust census (`:73411-73425`) rides the death-dust
            // lane's `636` arm; spending the 2×5×2 draws here as well would
            // double the `UpdateProjectiles` stream (a07-124).
            if !local {
                return None;
            }
            // `:73428` — the 953 spawn: ai0 = 0, ai1 = 0.85 + NextFloat * 1.15.
            let ai1 = 0.85 + rng.next_float() * 1.15;
            Some(DaybreakBlast {
                x: p.pos.x + p.w * 0.5,
                y: p.pos.y + p.h * 0.5,
                damage: p.damage,
                ai1,
            })
        }
        STARDUST_CELL_MINION_SHOT => {
            // `:73431-73439` — 10× dust-229: the NewDust internal rolls go
            // with the death-dust lane (the module contract). ZERO draws.
            None
        }
        TENTACLE_SPIKE => {
            // `:75443-75459` — 6× dust-4: same skip. ZERO draws.
            None
        }
        DEAD_CELLS_KILLING_DECK_CARD => {
            // `:76347` — the Item8 cue (the pool drains `wants_sound`).
            p.wants_sound = Some((2, 8, p.pos.x, p.pos.y, 0.0, 1.0));
            // `:76348-76354` — the 12-dust ring (12 × `Dust.NewDustDirect(
            // position, width, height, 306, 0, 0, 0, Color.Transparent,
            // 0.8 + NextFloat * 1.7)` with the velocity NextFloat after) is
            // owned by the death-dust lane's `1024` arm
            // (`projectile_death_dust.rs`), which spends the 12×(2 floats +
            // 6 internals) in C# order; spending them here as well would
            // double the stream (c1989).
            None
        }
        _ => None,
    }
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value below is hand-derived from the cited C# lines.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;

    /// A scripted `DropRng` recording every `(min,max)` draw — the draw-order
    /// contract mirror (the `hurt_modifiers`/`buff_effects_accessory` pattern).
    struct ScriptRng {
        rolls: Vec<i32>,
        draws: Vec<(i32, i32)>,
    }
    impl ScriptRng {
        fn with_rolls(rolls: &[i32]) -> Self {
            Self { rolls: rolls.to_vec(), draws: Vec::new() }
        }
    }
    impl DropRng for ScriptRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            self.rolls.remove(0)
        }
        fn next_float(&mut self) -> f32 {
            0.0
        }
    }

    fn proj(kind: u16) -> Projectile {
        let mut p = Projectile { kind, ..Default::default() };
        if let Some(d) = proj_data(kind) {
            p.w = d.w;
            p.h = d.h;
            p.alpha = d.alpha;
            p.time_left = d.time_left;
            p.penetrate = d.penetrate;
            p.max_penetrate = d.penetrate;
            p.extra_updates = d.extra_updates;
            p.tile_collide = d.tile_collide;
        }
        p
    }

    fn empty_world() -> World {
        World::new("t".into(), 64, 800)
    }

    /// W4-g63 — the scratch dust seam (the `Npc::update_rng` convention):
    /// a fresh pool + the permissive ctx, so the re-armed molotov fire
    /// dust always lands. The state censuses below are unchanged.
    fn scratch_dust(w: &World) -> (tr_core::particles::DustPool, tr_core::particles::SpawnCtx) {
        (
            tr_core::particles::DustPool::new(),
            tr_core::particles::SpawnCtx {
                game_menu: false,
                game_paused: false,
                generating: false,
                screen_position: Vec2::ZERO,
                screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
                max_dust_to_draw: 6000,
            },
        )
    }

    /// W4-g63 wiring — the live `bee_step` (rng + dust seams) over the
    /// scratch pool: the 307's dust-184 trail lands on the permissive ctx.
    fn call_bee_step(p: &mut Projectile, w: &World, npcs: &[Npc]) {
        let (mut dust, dctx) = scratch_dust(w);
        let mut rng = tr_core::UnifiedRandom::default();
        bee_step(p, w, npcs, &mut rng, &mut dust, &dctx);
    }

    /// The javelin (507) flies straight for 60 ticks, then falls 0.3/tick with
    /// the 0.98 X decay (`Projectile.cs:57473-57477`).
    #[test]
    fn s1_p_i28_javelin_falls_after_sixty_ticks() {
        let w = empty_world();
        let mut p = proj(507);
        p.vel = Vec2::new(10.0, 0.0);
        p.pos = Vec2::new(500.0, 500.0);
        for _ in 0..60 {
            javelin_friendly_step(&mut p, &w);
        }
        assert_eq!(p.ai[0], 60.0, "the counter runs every tick");
        assert_eq!(p.vel.y, 0.0, "no gravity through tick 60");
        javelin_friendly_step(&mut p, &w);
        assert_eq!(p.ai[0], 61.0);
        assert!((p.vel.y - 0.3).abs() < 1e-6, "tick 61 adds 0.3");
        assert!((p.vel.x - 9.8).abs() < 1e-6, "tick 61 decays X by 0.98");
    }

    /// The molotov fades in over 3 ticks then falls after 15
    /// (`Projectile.cs:30595-30617`, `aiStyle == 68`).
    #[test]
    fn s1_p_i28_molotov_fade_and_gravity() {
        let w = empty_world();
        let mut rng = tr_core::UnifiedRandom::new(68);
        let mut p = proj(MOLOTOV_COCKTAIL);
        p.pos = Vec2::new(500.0, 500.0);
        p.vel = Vec2::new(4.0, 0.0);
        p.direction = 1;
        let (mut dust, dctx) = scratch_dust(&w);
        let mut rng = tr_core::tile_light::FastRandom::new(7);
        // alpha starts 255; tick 1/2 no fade (ai[0] < 3), tick 3 fades 40.
        molotov_step(&mut p, &w, &mut rng, &mut dust, &dctx);
        assert_eq!(p.alpha, 255, "ai[0]=1 < 3, no fade");
        molotov_step(&mut p, &w, &mut rng, &mut dust, &dctx);
        assert_eq!(p.alpha, 255, "ai[0]=2 < 3, no fade");
        molotov_step(&mut p, &w, &mut rng, &mut dust, &dctx);
        assert_eq!(p.alpha, 215, "ai[0]=3 fades 40");
        assert!((p.rot - 0.75).abs() < 1e-6, "3 ticks of 0.25 spin");
        for _ in 0..12 {
            molotov_step(&mut p, &w, &mut rng, &mut dust, &dctx);
        }
        // ai[0]=15 now: gravity armed.
        assert!(p.vel.y > 0.0, "tick 15 adds 0.2 gravity");
    }

    /// The molotov primes (resize 80, kb 8, alpha 255) at timeLeft<=3
    /// (`Projectile.cs:30654-30665`).
    #[test]
    fn s1_p_i28_molotov_primes_at_low_timeleft() {
        let w = empty_world();
        let mut rng = tr_core::UnifiedRandom::new(68);
        let mut p = proj(MOLOTOV_COCKTAIL);
        p.pos = Vec2::new(500.0, 500.0);
        p.time_left = 3;
        let (mut dust, dctx) = scratch_dust(&w);
        let mut rng = tr_core::tile_light::FastRandom::new(7);
        molotov_step(&mut p, &w, &mut rng, &mut dust, &dctx);
        assert_eq!(p.w, 80.0);
        assert_eq!(p.h, 80.0);
        assert_eq!(p.knock_back, 8.0);
        assert_eq!(p.alpha, 255);
        assert!(!p.tile_collide);
        // The centre is preserved: 500 + 7 = 507 → 507 - 40 = 467.
        assert!((p.pos.x - 467.0).abs() < 1e-6);
    }

    /// The bone javelin's flying arc falls FROM age 45 (`Projectile.cs:41288-41295`
    /// `if (ai[1] >= (float)num4)` with `num4 = 45`): `ai[1]++` runs
    /// first, so the 45th tick already reaches 45 and applies the gravity.
    #[test]
    fn s1_p_i28_bone_javelin_flying_arc() {
        let w = empty_world();
        let mut p = proj(BONE_JAVELIN);
        p.pos = Vec2::new(500.0, 500.0);
        p.vel = Vec2::new(10.0, 0.0);
        p.ai[0] = 0.0;
        let mut rng = ScriptRng::with_rolls(&[]);
        for _ in 0..44 {
            target_sticker_step(&mut p, &w, &[], &mut rng, None);
        }
        assert_eq!(p.ai[1], 44.0, "the flight-age counter");
        assert_eq!(p.vel.y, 0.0, "no gravity through age 44");
        target_sticker_step(&mut p, &w, &[], &mut rng, None);
        assert_eq!(p.ai[1], 45.0);
        assert!((p.vel.y - 0.35).abs() < 1e-6, "age 45 adds 0.35 (>= 45)");
        assert!((p.vel.x - 9.8).abs() < 1e-6, "age 45 decays X by 0.98");
        assert!(rng.draws.is_empty(), "the 598 flight draws ZERO");
    }

    /// The stuck javelin expires at localAI[0] >= 900 (60*15)
    /// (`Projectile.cs:41429-41432`, `num11 = 15` at `:41349`).
    #[test]
    fn s1_p_i28_bone_javelin_stick_expires() {
        let w = empty_world();
        let mut p = proj(BONE_JAVELIN);
        // Gate fix: the `proj()` fixture leaves `active` at the Default
        // (false); the stick state only runs on a LIVE slot. Arm it.
        p.active = true;
        p.ai[0] = 1.0;
        p.ai[1] = 0.0; // pinned to NPC 0
        p.vel = Vec2::new(2.0, 0.0);
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 600.0, 500.0, 0, 0.0);
        n.hp = n.max_hp;
        p.local_ai[0] = 898.0;
        let mut rng = ScriptRng::with_rolls(&[]);
        target_sticker_step(&mut p, &w, std::slice::from_ref(&n), &mut rng, None);
        assert!(p.active, "899 < 900 still stuck");
        target_sticker_step(&mut p, &w, std::slice::from_ref(&n), &mut rng, None);
        assert!(!p.active, "900 >= 900 expires");
    }

    /// The bee's homing steering accelerates toward the target
    /// (`Projectile.cs:27439-27470`); the giant bee uses 6.8/0.14.
    #[test]
    fn s1_p_i28_bee_steers_toward_target() {
        let w = empty_world();
        let mut p = proj(BEE);
        p.pos = Vec2::new(500.0, 500.0);
        p.vel = Vec2::ZERO;
        p.alpha = 0;
        p.ai[0] = 30.0; // the scan is armed
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 600.0, 500.0, 0, 0.0);
        n.hp = n.max_hp;
        n.max_hp = 100;
        call_bee_step(&mut p, &w, &[n]);
        // The target is to the right (+X): the bee accelerates +0.1.
        assert!(p.vel.x > 0.0, "the bee steers toward the NPC");
        assert_eq!(p.extra_updates, 0, "alpha 0 collapses extraUpdates");
    }

    /// The poisoned knife's 1/2 Poisoned roll (`Projectile.cs:11630-11632`).
    #[test]
    fn s1_p_i28_poisoned_knife_half_roll() {
        let p = proj(POISONED_KNIFE);
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
        // roll 0 → Poisoned 600.
        let mut rng = ScriptRng::with_rolls(&[0]);
        thrown_on_hit(&p, &mut n, 0, &mut rng);
        assert_eq!(rng.draws, vec![(0, 2)]);
        assert!(n.buffs.find_buff_index(20).is_some(), "roll 0 applies Poisoned");
        // roll 1 → no debuff.
        let mut n2 = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
        let mut rng2 = ScriptRng::with_rolls(&[1]);
        thrown_on_hit(&p, &mut n2, 0, &mut rng2);
        assert!(n2.buffs.find_buff_index(20).is_none(), "roll 1 saves");
    }

    /// The molotov's OnFire `60 * Next(3,7)` (`Projectile.cs:11444-11447`,
    /// A04-0059: the arm moved into `special_arrows::status_npc_flags`).
    #[test]
    fn s1_p_i28_molotov_onfire_roll() {
        let p = proj(MOLOTOV_COCKTAIL);
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
        let mut rng = ScriptRng::with_rolls(&[5]);
        crate::special_arrows::status_npc(p.kind, &mut n, &mut rng);
        assert_eq!(rng.draws, vec![(3, 7)]);
        assert!(n.buffs.find_buff_index(24).is_some(), "OnFire applied");
    }

    /// The bone javelin's Daybroken gates on the stick pin
    /// (`Projectile.cs:11272-11275`).
    #[test]
    fn s1_p_i28_bone_javelin_daybroken_pin_gate() {
        let mut p = proj(BONE_JAVELIN);
        p.ai[1] = 3.0; // pinned to NPC 3
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
        let mut rng = ScriptRng::with_rolls(&[]);
        thrown_on_hit(&p, &mut n, 3, &mut rng);
        assert!(n.buffs.find_buff_index(169).is_some(), "pin matches → Daybroken");
        assert!(rng.draws.is_empty(), "Daybroken is unconditional");
        // A different NPC index → no Daybroken.
        let mut n2 = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
        thrown_on_hit(&p, &mut n2, 4, &mut rng);
        assert!(n2.buffs.find_buff_index(169).is_none(), "pin mismatch → none");
    }

    /// The beenade death burst's draw order: the four gores are spawned once
    /// by the pool's `gore_death_arms` 183 arm (`projectile_gore_k::bee_gores`,
    /// `Projectile.cs:78107-78126`: `Main.rand.Next(61,64)` + the two NewGore
    /// kicks per gore), so this hook starts at the owner-gated
    /// `int num864 = Main.rand.Next(15, 25);` (`:78129`), then per bee the
    /// velocity pair (`:78132-78133`) + beeType flip + beeDamage (`:78134`,
    /// `Player.cs:12417-12435`). With `strongBees` OFF the `beeType()`
    /// coin flip short-circuits (`strongBees && Next(2)==0`, `Player.cs:12419`)
    /// — it draws NOTHING, so each plain bee is only vx + vy + beeDamage = 3
    /// draws (the `hurt_modifiers` bee_type order).
    #[test]
    fn s1_p_i28_beenade_death_draw_order() {
        let mut p = proj(BEENADE);
        p.damage = 12;
        // The gores ride bee_gores; this hook's first draw is count=15.
        let mut rolls = vec![15]; // Next(15,25) → 15 bees
        // Each plain bee (strongBees off): vx=0, vy=0, NO coin flip, beeDamage=0.
        for _ in 0..15 {
            rolls.extend_from_slice(&[0, 0, 0]);
        }
        let mut rng = ScriptRng::with_rolls(&rolls);
        let bees = beenade_death(&p, false, &mut rng);
        assert_eq!(bees.len(), 15, "Next(15,25) rolled 15");
        // No gore rows here: the first draw is the bee count (one owner).
        assert_eq!(rng.draws[0], (15, 25), "the bee count draw");
        assert_eq!(rng.draws[1], (-35, 36), "first bee SpeedX");
        assert_eq!(rng.draws[2], (-35, 36), "first bee SpeedY");
        // strongBees off → the coin flip short-circuits, the next draw is beeDamage.
        assert_eq!(rng.draws[3], (0, 2), "first bee beeDamage (plain, no flip draw)");
        assert_eq!(rng.draws.len(), 1 + 15 * 3, "3 draws per plain bee");
        assert_eq!(bees[0].kind, BEE, "no strong bees → plain bee");
        assert_eq!(bees[0].damage, 12, "12 + Next(0,2)=0");
        assert_eq!(bees[0].knock_back, 0.0, "beeKB(0) plain");
    }

    /// The strong-bee beenade burst (`strongBees` ON, the Hive Pack): each bee
    /// now draws the coin flip (`Next(2)`), and a flip of 0 makes a giant bee
    /// (566) with `beeDamage = damage + Next(1,4)` and `beeKB(0) = 0.5`
    /// (`Player.cs:12417-12444`). Per bee: vx, vy, flip, beeDamage = 4 draws.
    /// The gores ride `bee_gores` once (`Projectile.cs:78107-78126`), so the
    /// hook still starts at `Next(15,25)` (`:78129`).
    #[test]
    fn s1_p_i28_beenade_death_strong_bee_draw_order() {
        let mut p = proj(BEENADE);
        p.damage = 12;
        let mut rolls = vec![15]; // count = 15 bees (the gores ride bee_gores)
        // Each strong bee: vx=0, vy=0, flip=0 (→ giant), beeDamage=2.
        for _ in 0..15 {
            rolls.extend_from_slice(&[0, 0, 0, 2]);
        }
        let mut rng = ScriptRng::with_rolls(&rolls);
        let bees = beenade_death(&p, true, &mut rng);
        assert_eq!(bees.len(), 15);
        assert_eq!(rng.draws[0], (15, 25), "the bee count draw (no gore rows here)");
        assert_eq!(rng.draws[1], (-35, 36), "first bee SpeedX");
        assert_eq!(rng.draws[2], (-35, 36), "first bee SpeedY");
        assert_eq!(rng.draws[3], (0, 2), "first bee beeType flip (strongBees on)");
        assert_eq!(rng.draws[4], (1, 4), "first bee beeDamage (strong)");
        assert_eq!(rng.draws.len(), 1 + 15 * 4, "4 draws per strong bee");
        assert_eq!(bees[0].kind, GIANT_BEE, "flip 0 → giant bee");
        assert_eq!(bees[0].damage, 14, "12 + Next(1,4)=2");
        assert_eq!(bees[0].knock_back, 0.5, "beeKB(0) strong = 0.5");
    }

    /// The molotov death burst's per-fire draw order: X pair, Y pair, type
    /// (`Projectile.cs:75385-75393`), six fires.
    #[test]
    fn s1_p_i28_molotov_death_draw_order() {
        let mut p = proj(MOLOTOV_COCKTAIL);
        p.damage = 23;
        p.vel = Vec2::new(2.0, -3.0);
        // Per fire: Next(20,50), Next(-20,21), Next(30,50), Next(-20,5),
        // Next(0,3). Script 6 fires' worth.
        let mut rolls = Vec::new();
        for _ in 0..6 {
            rolls.extend_from_slice(&[20, 0, 30, 0, 0]);
        }
        let mut rng = ScriptRng::with_rolls(&rolls);
        let fires = molotov_death(&p, &mut rng);
        assert_eq!(fires.len(), 6);
        assert_eq!(&rng.draws[..5], &[
            (20, 50), (-20, 21), (30, 50), (-20, 5), (0, 3),
        ]);
        assert_eq!(fires[0].kind, 400, "400 + Next(0,3)=0");
        assert_eq!(fires[0].damage, 11, "(int)(23 * 0.5) = 11");
        // off_x = (-2)*20*0.01 + 0*0.4 = -0.4; off_y = (-3)*30*0.01 + 0 = -0.9.
        assert!((fires[0].vx - (-0.4)).abs() < 1e-6);
        assert!((fires[0].vy - (-0.9)).abs() < 1e-6);
    }

    /// The water splash converts the Manhattan<6 diamond
    /// (`WorldGen.cs:55073-55082`).
    #[test]
    fn s1_p_i28_holy_water_splash_hallows() {
        let mut w = empty_world();
        // A dirt tile (kind 0) at the centre and a stone (1) nearby.
        let i = w.index(30, 300);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = proj(HOLY_WATER);
        p.pos = Vec2::new(30.0 * 16.0, 300.0 * 16.0);
        water_death(&p, &mut w, &mut tr_core::UnifiedRandom::default());
        // The stone at the centre hallow-converts (1 → 117 pearlstone).
        let t = w.tile(30, 300).unwrap();
        assert_eq!(t.kind, 117, "the centre stone hallow-converts");
    }

    /// W4-f25 wiring: the holy-water arm rides the C3 type-2 cell — the
    /// torch → style 20 and the golf grass → 492 rows the flavor map lacked
    /// (`WorldGen.cs:55216-55227`), and the independent mud-59 arm with a
    /// live 109 neighbour → dirt 0 (`:55256-55259`). WRITTEN NOT RUN.
    #[test]
    fn w4_f25_holy_water_splash_rides_the_c3_ladder() {
        let mut w = empty_world();
        // Torches are frame-important (`Main.tileFrameImportant[4]`, the
        // `Framing`/`torch` seam): without the table the trailing
        // `SquareTileFrame` reframes the torch as an 18-grid block instead of
        // running `CheckTorch` (`WorldGen.cs:56287-56310`).
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        w.frame_important[4] = true;
        // The torch (4) at the centre, style 0 — the default-set row. The
        // floor below keeps `CheckTorch` from killing it (`:86160-86175`).
        let i = w.index(30, 300);
        w.tiles[i] = tr_core::tile::Tile { kind: 4, frame_y: 0, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let floor = w.index(30, 301);
        w.tiles[floor] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[floor].flags |= tr_core::tile::FLAG_ACTIVE;
        // The golf grass 477 one cell right (Manhattan 1 < 6).
        let g = w.index(31, 300);
        w.tiles[g] = tr_core::tile::Tile { kind: 477, ..Default::default() };
        w.tiles[g].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = proj(HOLY_WATER);
        p.pos = Vec2::new(30.0 * 16.0, 300.0 * 16.0);
        water_death(&p, &mut w, &mut tr_core::UnifiedRandom::default());
        assert_eq!(w.tile(30, 300).unwrap().frame_y, 20 * 22, "the torch → style 20");
        assert_eq!(w.tile(31, 300).unwrap().kind, 492, "the golf grass → 492");
        // The mud arm: a mud 59 with a hallow-grass 109 neighbour → dirt 0.
        let mut w2 = empty_world();
        let m = w2.index(30, 300);
        w2.tiles[m] = tr_core::tile::Tile { kind: 59, ..Default::default() };
        w2.tiles[m].flags |= tr_core::tile::FLAG_ACTIVE;
        let h = w2.index(31, 300);
        w2.tiles[h] = tr_core::tile::Tile { kind: 109, ..Default::default() };
        w2.tiles[h].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p2 = proj(HOLY_WATER);
        p2.pos = Vec2::new(30.0 * 16.0, 300.0 * 16.0);
        water_death(&p2, &mut w2, &mut tr_core::UnifiedRandom::default());
        assert_eq!(w2.tile(30, 300).unwrap().kind, 0, "the mud beside the 109 → dirt");
    }

    /// The data rows land with the C# SetDefaults values.
    #[test]
    fn s1_p_i28_thrown_rows_match_setdefaults() {
        assert_eq!(proj_data(POISONED_KNIFE).unwrap().ai_style, 2);
        assert_eq!(proj_data(GRENADE).unwrap().time_left, 180);
        assert_eq!(proj_data(STICKY_GRENADE).unwrap().tile_collide, false);
        assert_eq!(proj_data(MOLOTOV_COCKTAIL).unwrap().ai_style, 68);
        assert_eq!(proj_data(MOLOTOV_COCKTAIL).unwrap().alpha, 255);
        assert_eq!(proj_data(BEENADE).unwrap().ai_style, 14);
        assert_eq!(proj_data(BEENADE).unwrap().time_left, 180);
        assert_eq!(proj_data(BONE_JAVELIN).unwrap().ai_style, 113);
        assert_eq!(proj_data(BEE).unwrap().ai_style, 36);
        assert_eq!(proj_data(BEE).unwrap().extra_updates, 3);
        assert_eq!(proj_data(GIANT_BEE).unwrap().penetrate, 4);
        assert_eq!(proj_data(MOLOTOV_FIRE_1).unwrap().penetrate, 3);
        // The Javelin (507) row — the Javelin item's (3094) shot. Without it
        // `spawn_with_data_ai` no-ops and the javelin never spawns; the flight
        // arm (`covers_ai001`) only runs once the row lands.
        let jav = proj_data(crate::projectile::JAVELIN).expect("the javelin row");
        assert_eq!(jav.ai_style, 1);
        assert_eq!(jav.penetrate, 3);
        assert_eq!((jav.w, jav.h), (16.0, 16.0));
        assert!(crate::projectile_ai_thrown::covers_ai001(507));
    }

    /// W4-d7 F4 — the two `alpha == 0` dust windows are now live emitters.
    /// The Ale (669) `flag35` branch (`Projectile.cs:30638-30651`, flags at
    /// `:30598-30599`) spawns two
    /// dusts × (offset NextFloat + 6 NewDust internals + scale NextFloat +
    /// colour Next(2)) = **18** draws; the cocktail (399) `flag34` branch
    /// (`:30620-30637`) spawns ONE type-6 dust = 6 internals + the type-6
    /// tweak = **7** draws. A counting rng pins both censuses (the old
    /// `next_range(0,1)` probe was vacuously 0).
    #[test]
    fn w4_d7_f4_ale_and_molotov_dust_window_census() {
        let w = empty_world();
        let mut p = proj(ALE);
        p.pos = Vec2::new(500.0, 500.0);
        p.alpha = 0; // the dust window is open
        p.ai[0] = 20.0; // past the fade, no further alpha change
        let (mut dust, dctx) = scratch_dust(&w);
        let mut rng = census();
        molotov_step(&mut p, &w, &mut rng, &mut dust, &dctx);
        // 2 dusts × (7 ints: 6 NewDust + the Next(2) colour; 2 floats: the
        // offset + the scale).
        assert_eq!(
            (rng.ints, rng.floats, rng.doubles),
            (14, 4, 0),
            "the 669 ember pair is 18 draws"
        );
        let types: Vec<i32> = (0..tr_core::particles::DUST_SENTINEL)
            .filter(|&i| dust.slot(i).active)
            .map(|i| dust.slot(i).dust_type)
            .collect();
        assert_eq!(types, vec![4, 4], "the two type-4 embers");
        // The 399's fire dust: ONE type-6 NewDust (6 internals) + the type-6
        // per-type tweak (`Next(-10, 6)`) = 7 draws, no floats.
        let mut m = proj(MOLOTOV_COCKTAIL);
        m.pos = Vec2::new(500.0, 500.0);
        m.alpha = 0;
        m.ai[0] = 20.0;
        let (mut dust2, dctx2) = scratch_dust(&w);
        let mut rng2 = census();
        molotov_step(&mut m, &w, &mut rng2, &mut dust2, &dctx2);
        assert_eq!(
            (rng2.ints, rng2.floats, rng2.doubles),
            (7, 0, 0),
            "the 399 fire dust is 7 draws"
        );
        let types2: Vec<i32> = (0..tr_core::particles::DUST_SENTINEL)
            .filter(|&i| dust2.slot(i).active)
            .map(|i| dust2.slot(i).dust_type)
            .collect();
        assert_eq!(types2, vec![6], "the single type-6 fire dust");
    }

    /// W4-d7 F4 - the Ale's Confused roll: Next(20) gate FIRST, then 60*Next(2,6)
    /// only on a hit (`Projectile.cs:11251-11253`; A04-0059: the arm moved
    /// into `special_arrows::status_npc_flags`).
    #[test]
    fn w4_d7_f4_ale_confused_roll() {
        let p = proj(ALE);
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
        // gate 0 → Confused, duration Next(2,6)=3 → 180 ticks.
        let mut rng = ScriptRng::with_rolls(&[0, 3]);
        crate::special_arrows::status_npc(p.kind, &mut n, &mut rng);
        assert_eq!(rng.draws, vec![(0, 20), (2, 6)]);
        assert!(n.buffs.find_buff_index(31).is_some(), "gate 0 applies Confused");
        // gate 1 → no Confused, no duration draw.
        let mut n2 = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
        let mut rng2 = ScriptRng::with_rolls(&[1]);
        crate::special_arrows::status_npc(p.kind, &mut n2, &mut rng2);
        assert_eq!(rng2.draws, vec![(0, 20)]);
        assert!(n2.buffs.find_buff_index(31).is_none(), "gate 1 saves");
    }

    /// W4-d7 F4 — the Ale death hook spends ZERO draws: the 669 dust census
    /// (`Projectile.cs:73229-73238`: 80× `Next(10,71)` at `:73234` +
    /// `Next(10,41)` at `:73237`) belongs to the death-dust lane's `669` arm
    /// (`projectile_death_dust.rs`), which owns the dust bodies and the
    /// `NewDustDirect` internals on the same `UpdateProjectiles` stream.
    /// Spending the velocity draws here as well doubled the stream (a07-123).
    #[test]
    fn w4_d7_f4_ale_death_draw_census() {
        let mut rng = census();
        ale_death_draws(&mut rng);
        assert_eq!(
            (rng.ints, rng.floats, rng.doubles),
            (0, 0, 0),
            "the 669 dust draws are the death-dust lane's (one owner)"
        );
    }

    /// W4-d7 F4 — the Ale row matches SetDefaults (`Projectile.cs:7205-7215`).
    #[test]
    fn w4_d7_f4_ale_row_matches_setdefaults() {
        let ale = proj_data(ALE).expect("the Ale row");
        assert_eq!(ale.ai_style, 68);
        assert_eq!((ale.w, ale.h), (14.0, 14.0));
        assert_eq!(ale.penetrate, -1);
        assert_eq!(ale.alpha, 255);
        assert!(ale.ranged && !ale.melee, "the 669 arm sets ranged, never melee (:7212)");
        assert_eq!(ale.time_left, 3600);
        assert!(ale.tile_collide);
    }

    // ===== W4-d12 census F1 — the full aiStyle-113 family =====

    /// A census RNG: `next_range` returns `max - 1`, floats/doubles 0.5;
    /// counts every draw class (the explosions module's CensusRng shape).
    struct CensusRng {
        ints: usize,
        floats: usize,
        doubles: usize,
    }
    impl DropRng for CensusRng {
        fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
            self.ints += 1;
            _max - 1
        }
        fn next_float(&mut self) -> f32 {
            self.floats += 1;
            0.5
        }
        fn next_double(&mut self) -> f64 {
            self.doubles += 1;
            0.5
        }
    }
    fn census() -> CensusRng {
        CensusRng { ints: 0, floats: 0, doubles: 0 }
    }

    /// c1989 — a draw-class tracer: `I` = `Next`/`NextRange` (int), `f` =
    /// `NextFloat`, `d` = `NextDouble`. Pins the C# interleaving between the
    /// call-site `NextFloat`s and the `Dust.NewDust` six-draw internals.
    struct TraceRng {
        trace: String,
    }
    impl DropRng for TraceRng {
        fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
            self.trace.push('I');
            _max - 1
        }
        fn next_float(&mut self) -> f32 {
            self.trace.push('f');
            0.5
        }
        fn next_double(&mut self) -> f64 {
            self.trace.push('d');
            0.5
        }
    }
    fn trace() -> TraceRng {
        TraceRng { trace: String::new() }
    }

    /// The Daybreak's softer fall (`:41294-41305`): 0.995 / 0.15 FROM age 45,
    /// and the 614 alpha fade reads 63 (`:41240-41244`).
    #[test]
    fn w4_d12_f1_daybreak_fall_and_cell_fade() {
        let w = empty_world();
        let mut rng = census();
        let mut p = proj(crate::projectile::DAYBREAK);
        p.pos = Vec2::new(500.0, 500.0);
        p.vel = Vec2::new(10.0, 0.0);
        for _ in 0..44 {
            target_sticker_step(&mut p, &w, &[], &mut rng, None);
        }
        assert_eq!(p.vel.y, 0.0, "no gravity through age 44");
        target_sticker_step(&mut p, &w, &[], &mut rng, None);
        assert!((p.vel.y - 0.15).abs() < 1e-6, "the 636 adds 0.15 (:41301)");
        assert!((p.vel.x - 9.95).abs() < 1e-6, "the 636 decays 0.995 (:41300)");
        assert_eq!(p.alpha, 0, "the 636 fades 25/tick, clamped at 0");
        assert_eq!(rng.floats + rng.doubles + rng.ints, 0, "the 636 draws ZERO");
        let mut c = proj(crate::projectile::STARDUST_CELL_MINION_SHOT);
        c.pos = Vec2::new(500.0, 500.0);
        c.ai[1] = 0.0;
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 600.0, 500.0, 0, 0.0);
        n.hp = 100;
        n.max_hp = 100;
        target_sticker_step(&mut c, &w, std::slice::from_ref(&n), &mut rng, None);
        assert_eq!(c.alpha, 255 - 63, "the 614 fades 63 (:41243)");
        // The chase lerp: (0*4 + normalize(delta)*14)/5 → length 2.8.
        assert!((c.vel.length() - 2.8).abs() < 1e-4, "the 14-speed /5 lerp (:41276-41285)");
        assert!(c.vel.x > 0.0, "the target is to the +X side");
        assert_eq!(c.ai[1], 0.0, "the chase branch does NOT age ai[1]");
    }

    /// The 614 chase kills on a dead/invalid target (`:41270-41275`).
    #[test]
    fn w4_d12_f1_cell_chase_kills_on_dead_target() {
        let w = empty_world();
        let mut rng = census();
        let mut p = proj(crate::projectile::STARDUST_CELL_MINION_SHOT);
        p.active = true;
        p.pos = Vec2::new(500.0, 500.0);
        p.ai[1] = 0.0;
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 600.0, 500.0, 0, 0.0);
        n.hp = 0; // dead → not chaseable
        target_sticker_step(&mut p, &w, std::slice::from_ref(&n), &mut rng, None);
        assert!(!p.active, "the dead target kills the shot");
        // An out-of-range index kills too.
        let mut p2 = proj(crate::projectile::STARDUST_CELL_MINION_SHOT);
        p2.active = true;
        p2.ai[1] = 5.0;
        target_sticker_step(&mut p2, &w, &[], &mut rng, None);
        assert!(!p2.active);
    }

    /// W4-d12 FINAL item 4 — the 614 chase reads `ai[1]`, NOT `ai[0]`
    /// (`Projectile.cs:41270` `int num2 = (int)ai[1]`). The DOC-SWEEP
    /// item-1 fix seats the Cell fire's target in ai1 (`Player.cs:6949` ai0=0/
    /// ai1=num13); this witness pins the CONSEQUENCE at the chase machine:
    /// with the target at index 1 (to the −X side) and a dead NPC at index
    /// 0 (to the +X side), a correctly-seated shot (ai1=1) chases −X toward
    /// the live target — the OLD mis-seating (ai0=target, ai1=0) would read
    /// NPC 0 and kill (the negative case below runs that same chase branch
    /// at ai1=0). The a9-side
    /// compose-contract: the cell→614 spawn passes the scan's NPC index as
    /// the target (the `MinionShot.target` field), the dispatch seats it in
    /// ai1 for the 614 only — a9's four machines (156/164/169/206) spawn
    /// their OWN shots (755/946/831/970/864/1119/1120) with ai0=features/
    /// ai1=0 and never touch the 62-arm/614, so the seating composes.
    #[test]
    fn w4_d12_final_the_614_chase_reads_ai1_not_ai0() {
        let w = empty_world();
        let mut rng = census();
        // Index 0: a DEAD NPC to the +X side (the old ai0=target mis-read).
        let mut dead = Npc::new(crate::npc::NpcKind::Zombie, 700.0, 500.0, 0, 0.0);
        dead.hp = 0;
        dead.max_hp = 100;
        // Index 1: the LIVE target to the −X side.
        let mut live = Npc::new(crate::npc::NpcKind::Zombie, 300.0, 500.0, 0, 0.0);
        live.hp = 100;
        live.max_hp = 100;
        let npcs = vec![dead, live];
        let mut p = proj(crate::projectile::STARDUST_CELL_MINION_SHOT);
        p.active = true;
        p.pos = Vec2::new(500.0, 500.0);
        p.ai[0] = 0.0; // the fire passes ai0 = 0 (Player.cs:6949)
        p.ai[1] = 1.0; // the target index rides ai1 (Player.cs:6949)
        target_sticker_step(&mut p, &w, &npcs, &mut rng, None);
        assert!(p.active, "the live target at ai1=1 keeps the shot alive");
        assert!(p.vel.x < 0.0, "the chase aims at NPC 1 (−X), not NPC 0 (+X)");
        // The mis-seating contrast on the SAME 614 chase branch (ai[0]=0):
        // ai[1]=0 reads the DEAD NPC 0, which is not chaseable -> kill.
        let mut mis = proj(crate::projectile::STARDUST_CELL_MINION_SHOT);
        mis.active = true;
        mis.pos = Vec2::new(500.0, 500.0);
        mis.ai[0] = 0.0; // the chase state, not the ai[0]==1 stick block
        mis.ai[1] = 0.0; // ai1 = 0 -> the dead NPC 0
        target_sticker_step(&mut mis, &w, &npcs, &mut rng, None);
        assert!(!mis.active, "the chase reads ai1: index 0 is the dead NPC");
    }

    /// The stick lifetimes (`:41349-41365`): the Daybreak 5·MaxUpdates = 10 s
    /// (600 ticks), the Tentacle Spike / Blood Butcherer 9·MaxUpdates = 540.
    #[test]
    fn w4_d12_f1_stick_lifetimes() {
        let w = empty_world();
        let mut rng = census();
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 600.0, 500.0, 0, 0.0);
        n.hp = 100;
        n.max_hp = 100;
        let mut day = proj(crate::projectile::DAYBREAK);
        day.active = true;
        day.ai[0] = 1.0;
        day.ai[1] = 0.0;
        day.local_ai[0] = 598.0;
        target_sticker_step(&mut day, &w, std::slice::from_ref(&n), &mut rng, None);
        assert!(day.active, "599 < 600");
        target_sticker_step(&mut day, &w, std::slice::from_ref(&n), &mut rng, None);
        assert!(!day.active, "600 >= 5 * 2 * 60 (:41350-41353)");
        let mut spike = proj(crate::projectile::TENTACLE_SPIKE);
        spike.active = true;
        spike.ai[0] = 1.0;
        spike.ai[1] = 0.0;
        spike.local_ai[0] = 538.0;
        target_sticker_step(&mut spike, &w, std::slice::from_ref(&n), &mut rng, None);
        assert!(spike.active, "539 < 540");
        target_sticker_step(&mut spike, &w, std::slice::from_ref(&n), &mut rng, None);
        assert!(!spike.active, "540 >= 9 * 1 * 60 (:41354-41361)");
    }

    /// The card's 1024 flight tick-1 census (c1989, `:41312-41322`):
    /// `frame = Main.rand.Next(projFrames)` (1 int), then per dust 6×:
    /// `Dust.NewDustDirect(position, width, height, 306, 0f, 0f, 0,
    /// Color.Transparent, 0.8f + Main.rand.NextFloat() * 1.7f)` — the scale
    /// `NextFloat` BEFORE the call, the six `Dust.NewDust` internals
    /// (`Dust.cs:177-180,182,197`) inside it, the velocity
    /// `0.1f + Main.rand.NextFloat() * 1.2f` AFTER — so 1 + 36 ints + 12
    /// floats; the Y clamp at 12. The stick-entry ring (`:41366-41375`) adds
    /// 12 × (scale NextFloat + six internals + velocity NextFloat) = 72 ints
    /// + 24 floats.
    #[test]
    fn w4_d12_f1_card_flight_and_stick_entry_census() {
        let w = empty_world();
        let mut rng = census();
        let mut p = proj(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD);
        p.active = true;
        p.pos = Vec2::new(500.0, 500.0);
        p.vel = Vec2::new(3.0, 20.0);
        target_sticker_step(&mut p, &w, &[], &mut rng, None);
        assert_eq!(p.vel.y, 12.0, "the Y clamp (:41308-41311)");
        assert_eq!(rng.ints, 1 + 6 * 6, "the frame roll Next(8) + 6 × six NewDust internals");
        assert_eq!(p.frame, 7, "max-1 scripted roll");
        assert_eq!(rng.floats, 12, "6 dust × (scale + velocity)");
        assert_eq!(rng.doubles, 0);
        // The stick entry (pinned to a tile, ai[1] = -1).
        p.ai[0] = 1.0;
        p.ai[1] = -1.0;
        p.local_ai[0] = 0.0;
        let mut rng2 = census();
        target_sticker_step(&mut p, &w, &[], &mut rng2, None);
        assert_eq!(rng2.floats, 24, "the 12-dust ring: 12 × 2 call-site floats (:41370-41371)");
        assert_eq!(rng2.ints, 72, "12 × six NewDust internals (:41370; Dust.cs:177-180,182,197)");
        assert_eq!(rng2.doubles, 0);
    }

    /// The card's tile-stuck → return transition (`:41450-41462`): no solid
    /// tile in the ±7 scan → ai[0]=2, velocity
    /// zero, and the inline Damage() request — the C# `ResetLocalNPCHitImmunity();
    /// Damage();` reads the hitbox at the STUCK position BEFORE the
    /// `ai[0] == 2f` return block (`:41527-41567`), which then runs in the
    /// SAME `AI_113_TargetSticker` call (the card flies at the owner at 16,
    /// the latch fan fires and `UpdatePosition` `:20466` integrates the step
    /// on the transition tick).
    #[test]
    fn w4_d12_f1_card_returns_to_owner() {
        let w = empty_world();
        let mut rng = census();
        let mut p = proj(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD);
        p.active = true;
        p.pos = Vec2::new(500.0, 500.0);
        p.ai[0] = 1.0;
        p.ai[1] = -1.0; // tile-stuck, no tile in the empty world
        p.local_ai[0] = 0.0; // the stick-entry ring fires this tick
        let owner = StickerOwner {
            center: Vec2::new(508.0, 400.0),
            dead: false,
            hitbox: tr_core::whip::Rect::new(498, 379, 20, 42),
        };
        let dmg = target_sticker_step(&mut p, &w, &[], &mut rng, Some(owner));
        assert!(dmg, "the transition arms the inline Damage() (:41460)");
        assert_eq!(p.ai[0], 2.0, "the return state");
        // Same call falls into the ai[0] == 2f block (:41527-41567): the
        // 16-speed return velocity + the latch fan + the UpdatePosition step.
        assert!((p.vel.length() - 16.0).abs() < 1e-4, "the 16-speed return");
        assert!(p.vel.y < 0.0, "the owner is above");
        assert_eq!(p.local_ai[1], 1.0, "the return latch fired this tick");
        assert_eq!(p.pos, Vec2::new(500.0, 484.0), "the return step integrates (:20466)");
        assert_eq!(rng.floats, 24 + 24, "the stick ring + the 6×4 latch fan");
        assert_eq!(
            rng.ints,
            72 + 36,
            "c1989: stick ring 12×6 + return latch 6×6 NewDust internals"
        );
        assert_eq!(rng.doubles, 0);
        // The next sub-step re-aims at the owner (no second Damage request,
        // the latch is spent).
        let dmg2 = target_sticker_step(&mut p, &w, &[], &mut rng, Some(owner));
        assert!(!dmg2, "no second inline Damage()");
        assert!((p.vel.length() - 16.0).abs() < 1e-4, "the 16-speed return");
        assert_eq!(p.local_ai[1], 1.0, "the return latch stays spent");
        assert_eq!(p.pos, Vec2::new(500.0, 468.0), "the return step integrates (:20466)");
        assert_eq!(rng.floats, 48, "no new dust draws after the latch");
        assert_eq!(rng.ints, 108, "no new dust draws after the latch");
        // A dead owner kills the returning card (`:41543-41548`).
        let dead_owner = StickerOwner {
            center: Vec2::new(508.0, 400.0),
            dead: true,
            hitbox: tr_core::whip::Rect::new(498, 379, 20, 42),
        };
        target_sticker_step(&mut p, &w, &[], &mut rng, Some(dead_owner));
        assert!(!p.active, "the dead owner kills the card");
    }

    /// The 975 pulse + latch census (c1989, `:41488-41525`): the pulse is
    /// `RotatedByRandom` pair (2 doubles), `NewDustPerfect` 0×0 (six ints),
    /// `NextFloatDirection` (1 double), `CloneDust`→`NewDust` 0×0 (six
    /// ints), `NextFloatDirection` (1 double), `Next(3)` clone gate (1 int;
    /// the census rolls max-1 = 2 → no second clone); the latch adds 10 ×
    /// (`NextVector2CircularEdge` unit `NextFloat` + `NewDustPerfect` six
    /// ints) = 10 floats + 60 ints.
    #[test]
    fn w4_d12_f1_butcherer_pulse_census() {
        let w = empty_world();
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 600.0, 500.0, 1, 0.0);
        n.hp = 100;
        n.max_hp = 100;
        let mut p = proj(crate::projectile::BLOOD_BUTCHERER);
        p.active = true;
        p.ai[0] = 1.0;
        p.ai[1] = 1.0; // pinned to NPC 1 (> 0, the pulse gate)
        p.time_left = 100; // even → the pulse fires
        let mut rng = census();
        target_sticker_step(&mut p, &w, &[n.clone(), n], &mut rng, None);
        assert_eq!(
            (rng.ints, rng.floats, rng.doubles),
            (13 + 60, 10, 4),
            "pulse: 6+6+1 ints, 2 rbr + 2 NFD doubles; latch: 10 floats + 60 ints"
        );
        assert_eq!(p.local_ai[1], 1.0, "the rotation latch fired");
        // The latch's rotation: velocity (2,0) → π/2.
        let mut p2 = proj(crate::projectile::BLOOD_BUTCHERER);
        p2.active = true;
        p2.ai[0] = 1.0;
        p2.ai[1] = 1.0;
        p2.time_left = 101; // odd → no pulse
        p2.vel = Vec2::new(2.0, 0.0);
        let mut n2 = Npc::new(crate::npc::NpcKind::Zombie, 600.0, 500.0, 1, 0.0);
        n2.hp = 100;
        n2.max_hp = 100;
        let mut rng2 = census();
        target_sticker_step(&mut p2, &w, &[n2.clone(), n2], &mut rng2, None);
        assert_eq!(
            (rng2.ints, rng2.floats, rng2.doubles),
            (60, 10, 0),
            "odd timeLeft: no pulse, only the latch's 10 × (NextFloat + six internals)"
        );
        assert!((p2.rot - std::f32::consts::FRAC_PI_2).abs() < 1e-5, "the latch rotation");
    }

    /// The F1 census' pin-gated debuffs (`:11276-11287`, `:11312-11315`):
    /// Daybreak 189/300, TentacleSpike 337/540, BloodButcherer 344/540,
    /// StardustMinionBleed 183/900 — all gated on `ai[1] == i`, no rolls.
    #[test]
    fn w4_d12_f1_sticker_debuff_pin_gates() {
        for (kind, buff) in [
            (crate::projectile::DAYBREAK, 189),
            (crate::projectile::TENTACLE_SPIKE, 337),
            (crate::projectile::BLOOD_BUTCHERER, 344),
            (crate::projectile::STARDUST_CELL_MINION_SHOT, 183),
        ] {
            let mut p = proj(kind);
            p.ai[1] = 2.0;
            let mut n = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
            let mut rng = ScriptRng::with_rolls(&[]);
            thrown_on_hit(&p, &mut n, 2, &mut rng);
            assert!(n.buffs.find_buff_index(buff).is_some(), "kind {kind}: pin → buff {buff}");
            assert!(rng.draws.is_empty(), "kind {kind}: unconditional");
            let mut n2 = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
            thrown_on_hit(&p, &mut n2, 3, &mut rng);
            assert!(n2.buffs.find_buff_index(buff).is_none(), "kind {kind}: mismatch → none");
        }
    }

    /// W4-d12 F1 — the Daybreak's Kill census (`:73408-73430`): the 2×5 dust
    /// census (`Next(3)` type + `NextFloat` scale each) belongs to the
    /// death-dust lane's `636` arm (`projectile_death_dust.rs`), so this hook
    /// spends only the owner-gated spawn's `NextFloat` scale seed; ai1 =
    /// 0.85 + 0.5·1.15.
    #[test]
    fn w4_d12_f1_daybreak_death_spawns_the_953() {
        let mut p = proj(crate::projectile::DAYBREAK);
        p.damage = 40;
        p.pos = Vec2::new(500.0, 300.0);
        let mut rng = census();
        let blast = sticker_death(&mut p, true, &mut rng).expect("the 953 request");
        assert_eq!(rng.ints, 0, "the 636 dust draws are the death-dust lane's");
        assert_eq!(rng.floats, 1, "the spawn seed only (2×5 scale bumps live in death_dust)");
        assert_eq!(blast.damage, 40, "the damage carries");
        assert!((blast.ai1 - (0.85 + 0.5 * 1.15)).abs() < 1e-6, ":73428");
        assert!((blast.x - 508.0).abs() < 1e-6, "the centre X");
        assert!((blast.y - 308.0).abs() < 1e-6, "the centre Y");
        // A foreign owner: the dust lane still runs, NO spawn (`:73426`).
        let mut p2 = proj(crate::projectile::DAYBREAK);
        let mut rng2 = census();
        assert!(sticker_death(&mut p2, false, &mut rng2).is_none());
        assert_eq!(rng2.ints, 0);
        assert_eq!(rng2.floats, 0, "no spawn seed for a foreign owner");
    }

    /// W4-d12 F1 — the card's Kill census (`:76345-76355`, c1989): the
    /// Item8 cue (`:76347`) only — the 12-dust-306 ring (`:76348-76354`) is
    /// owned once by the death-dust lane's `1024` arm
    /// (`projectile_death_dust.rs`, `NewDustDirect` six-internal draws
    /// included); the 614/971 puffs draw ZERO.
    #[test]
    fn w4_d12_f1_card_and_puff_death_censuses() {
        let mut p = proj(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD);
        p.pos = Vec2::new(500.0, 300.0);
        let mut rng = census();
        assert!(sticker_death(&mut p, true, &mut rng).is_none());
        assert_eq!(
            (rng.ints, rng.floats, rng.doubles),
            (0, 0, 0),
            "the 1024 Kill ring is the death-dust lane's (one owner; Projectile.cs:76348-76354)"
        );
        assert_eq!(p.wants_sound, Some((2, 8, 500.0, 300.0, 0.0, 1.0)), "the Item8 cue");
        for kind in [crate::projectile::STARDUST_CELL_MINION_SHOT, crate::projectile::TENTACLE_SPIKE] {
            let mut q = proj(kind);
            let mut r = census();
            assert!(sticker_death(&mut q, true, &mut r).is_none());
            assert_eq!(r.ints + r.floats + r.doubles, 0, "kind {kind}: zero draws");
        }
    }

    /// W4-d12 F1 — the spawn-time rotation latch (`FinalizeProjectile`
    /// `:22149-22156`): a fresh sticker reads velocity-heading + π/2 (the
    /// card cancels it); the 614 chase keeps it for its whole flight.
    #[test]
    fn w4_d12_f1_spawn_rotation_latch() {
        use crate::projectile::ProjectilePool;
        let mut pool = ProjectilePool::new();
        let slot = pool
            .spawn_with_data_ai_owned(crate::projectile::DAYBREAK, 0, 400.0, 300.0, 4.0, 0.0, 10, 2.0, 0.0, 0.0)
            .unwrap();
        assert!(
            (pool.slots()[slot].rot - std::f32::consts::FRAC_PI_2).abs() < 1e-5,
            "the +X heading latches +π/2"
        );
        let card = pool
            .spawn_with_data_ai_owned(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD, 0, 400.0, 300.0, 4.0, 0.0, 10, 2.0, 0.0, 0.0)
            .unwrap();
        assert!(pool.slots()[card].rot.abs() < 1e-5, "the card cancels the +π/2");
    }

    /// The dispatch serves the WHOLE census: a pool-spawned 636 runs the
    /// arm through `match data.ai_style` 113 (the age counter advances),
    /// and the rowless-decline is gone for every census kind.
    #[test]
    fn w4_d12_f1_the_dispatch_serves_the_census() {
        use crate::projectile::{ProjectilePool, FlailInputs, YoyoInputs};
        let mut pool = ProjectilePool::new();
        let mut w = World::new("t".into(), 128, 128);
        let mut rng = census();
        let mut npcs: [Npc; 0] = [];
        for kind in TARGET_STICKERS {
            let slot = pool
                .spawn_with_data_ai_owned(kind, 0, 400.0, 300.0, 4.0, 0.0, 10, 2.0, 0.0, 0.0)
                .unwrap_or_else(|| panic!("kind {kind} declines (rowless?)"));
            pool.update(
                &mut w, &mut npcs, None, None, None,
                YoyoInputs::default(), FlailInputs::default(), &mut rng, 0, false,
            );
            let p = &pool.slots()[slot];
            // The flight-age counter advanced once per sub-step (the 636/
            // 1024 carry extraUpdates 1 → two sub-steps). The 614 chase
            // branch keeps ai[1] as the target index — it kills on the
            // empty NPC list.
            if kind != crate::projectile::STARDUST_CELL_MINION_SHOT {
                assert!(p.active, "kind {kind} survives tick 1");
                let steps = 1.0 + p.extra_updates as f32;
                assert_eq!(p.ai[1], steps, "kind {kind}: the arm ran (:41288)");
            } else {
                assert!(!p.active, "the 614 chase kills on the empty NPC list");
            }
            pool.kill(slot);
        }
    }

    /// c1992 — the bee family's tile bounce (`Projectile.cs:18924-18939`):
    /// `else if ((type == 181 || type == 189 || type == 357 || type == 566)
    /// && penetrate > 0) { if (type == 357) damage = (int)((double)damage *
    /// 0.9); penetrate--; if (velocity.X != lastVelocity.X) velocity.X = 0f
    /// - lastVelocity.X; if (velocity.Y != lastVelocity.Y) velocity.Y = 0f -
    /// lastVelocity.Y; }` runs BEFORE the final else kill (`:19869-19873`):
    /// the blocked axis reverses from `lastVelocity`, `UpdatePosition`
    /// (`:20466`) integrates the bounced step, and the bee dies only once
    /// `penetrate <= 0` (181 row: penetrate 3, `:2713`).
    #[test]
    fn c1992_bee_bounces_on_tile_while_penetrate_positive() {
        let mut w = empty_world();
        // Tile (31,30) spans px 496..512 × 480..496. The 8×8 bee at
        // (480,482) = x 480..488, y 482..490 is clear; velocity (10,0)
        // steps x to 490..498 → blocked on X only.
        let i = w.index(31, 30);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = proj(BEE);
        p.active = true;
        p.pos = Vec2::new(480.0, 482.0);
        p.vel = Vec2::new(10.0, 0.0);
        assert_eq!(p.penetrate, 3, "the 181 row's SetDefaults (:2713)");
        kill_step(&mut p, &w);
        assert!(p.active, "penetrate 3 > 0 → bounce, not kill");
        assert_eq!(p.penetrate, 2, "penetrate-- (:18930)");
        assert_eq!(p.vel, Vec2::new(-10.0, 0.0), "blocked X reverses (:18933)");
        assert_eq!(p.pos, Vec2::new(470.0, 482.0), "UpdatePosition adds the bounced step (:20466)");
        // One more hit with penetrate 1 → 0 still bounces; penetrate 0 dies.
        p.pos = Vec2::new(480.0, 482.0);
        p.vel = Vec2::new(10.0, 0.0);
        p.penetrate = 1;
        kill_step(&mut p, &w);
        assert!(p.active, "penetrate 1 → decrements to 0 and bounces");
        assert_eq!(p.penetrate, 0);
        assert_eq!(p.vel, Vec2::new(-10.0, 0.0));
        p.pos = Vec2::new(480.0, 482.0);
        p.vel = Vec2::new(10.0, 0.0);
        kill_step(&mut p, &w);
        assert!(!p.active, "spent penetrate → the default kill arm (:19869-19873)");
        assert_eq!(p.time_left, 0);
    }

    /// c1992 — the Y-axis bounce on the Giant Bee (566 row: penetrate 4,
    /// `:6218`) and the 357 Pulse Bolt's `damage = (int)((double)damage *
    /// 0.9)` before the bounce (`:18926-18929`).
    #[test]
    fn c1992_giant_bee_and_pulse_bolt_bounce_axes() {
        let mut w = empty_world();
        // Ceiling (30,29) spans px 480..496 × 464..480; hit wall (31,30).
        let c = w.index(30, 29);
        w.tiles[c] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[c].flags |= tr_core::tile::FLAG_ACTIVE;
        let i = w.index(31, 30);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        // 16×16 giant bee at (480,494) moving (0,-20): top 474..490 hits
        // the ceiling on Y only → Y negates, X stays 0.
        let mut g = proj(GIANT_BEE);
        g.active = true;
        g.pos = Vec2::new(480.0, 494.0);
        g.vel = Vec2::new(0.0, -20.0);
        assert_eq!(g.penetrate, 4, "the 566 row's SetDefaults (:6218)");
        kill_step(&mut g, &w);
        assert!(g.active);
        assert_eq!(g.penetrate, 3);
        assert_eq!(g.vel, Vec2::new(0.0, 20.0), "blocked Y reverses (:18937)");
        assert_eq!(g.pos, Vec2::new(480.0, 514.0));
        // 357 Pulse Bolt (4×4): damage 100 → 90, penetrate 6 → 5, X bounce.
        let mut b = proj(357);
        b.active = true;
        b.damage = 100;
        b.penetrate = 6;
        b.pos = Vec2::new(488.0, 484.0);
        b.vel = Vec2::new(10.0, 0.0);
        kill_step(&mut b, &w);
        assert!(b.active);
        assert_eq!(b.penetrate, 5);
        assert_eq!(b.damage, 90, "(int)((double)100 * 0.9) = 90 (:18928)");
        assert_eq!(b.vel, Vec2::new(-10.0, 0.0));
        assert_eq!(b.pos, Vec2::new(478.0, 484.0));
    }

    /// c1994 — the owner gates: Beenade 183 (`Projectile.cs:78127` `if
    /// (owner == Main.myPlayer) { ... int num864 = Main.rand.Next(15, 25);
    /// ... }`) and Molotov 399 (`:75385` `if (Main.myPlayer == owner) { for
    /// (int num483 = 0; num483 < 6; num483++) ... }`): a foreign owner
    /// (`local == false`) spends ZERO draws and spawns nothing; the local
    /// owner keeps the C# burst.
    #[test]
    fn c1994_beenade_and_molotov_death_owner_gate() {
        let mut p = proj(BEENADE);
        p.damage = 12;
        // Foreign owner: zero draws, empty burst.
        let mut rng = census();
        assert!(beenade_death_no_gores_gated(&p, true, false, &mut rng).is_empty());
        assert_eq!(
            (rng.ints, rng.floats, rng.doubles),
            (0, 0, 0),
            "foreign owner: the :78127 gate skips count + velocity + beeType/beeDamage"
        );
        // Local owner: the existing C# burst (count 15, plain bees: 3 draws each).
        let mut rolls = vec![15];
        for _ in 0..15 {
            rolls.extend_from_slice(&[0, 0, 0]);
        }
        let mut rng2 = ScriptRng::with_rolls(&rolls);
        let bees = beenade_death_no_gores_gated(&p, false, true, &mut rng2);
        assert_eq!(bees.len(), 15, "local owner: Next(15,25) rolled 15");
        assert_eq!(rng2.draws.len(), 1 + 15 * 3, "local owner: count + 3 per plain bee");
        assert_eq!(rng2.draws[0], (15, 25));
        // Molotov: foreign owner zero draws; local owner six fires × 5 draws.
        let mut m = proj(MOLOTOV_COCKTAIL);
        m.damage = 23;
        m.vel = Vec2::new(2.0, -3.0);
        let mut rm = census();
        assert!(molotov_death_gated(&m, false, &mut rm).is_empty());
        assert_eq!(
            (rm.ints, rm.floats, rm.doubles),
            (0, 0, 0),
            "foreign owner: the :75385 gate skips all six fire rows"
        );
        let mut rl = ScriptRng::with_rolls(&[0; 30]);
        let fires = molotov_death_gated(&m, true, &mut rl);
        assert_eq!(fires.len(), 6);
        assert_eq!(rl.draws.len(), 30, "local owner: 6 fires × 5 draws");
        assert_eq!(&rl.draws[..5], &[(20, 50), (-20, 21), (30, 50), (-20, 5), (0, 3)]);
        assert_eq!(fires[0].kind, 400, "400 + Next(0,3)=0");
    }

    /// c1989 — the aiStyle-113 dust draw interleaving by draw class:
    /// `Dust.NewDustDirect` is scale `NextFloat` → six internals → velocity
    /// `NextFloat` (`Projectile.cs:41317-41318`); the 975 pulse is the
    /// `RotatedByRandom` pair, `NewDustPerfect` six, `NextFloatDirection`,
    /// `CloneDust`→`NewDust` six, `NextFloatDirection`, `Next(3)`
    /// (`:41492-41505`); the 971 pulse is `NextFloatDirection` then
    /// `NewDustPerfect` six (`:41473-41474`).
    #[test]
    fn c1989_sticker_dust_draw_order_trace() {
        let w = empty_world();
        let mut p = proj(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD);
        p.active = true;
        p.pos = Vec2::new(500.0, 500.0);
        p.vel = Vec2::new(3.0, 20.0);
        let mut rng = trace();
        target_sticker_step(&mut p, &w, &[], &mut rng, None);
        assert_eq!(
            rng.trace,
            format!("I{}", "fIIIIIIf".repeat(6)),
            "frame int + 6 × (scale float, six NewDust internals, velocity float)"
        );
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 600.0, 500.0, 1, 0.0);
        n.hp = 100;
        n.max_hp = 100;
        n.vx = 0.5;
        let mut b = proj(crate::projectile::BLOOD_BUTCHERER);
        b.active = true;
        b.ai[0] = 1.0;
        b.ai[1] = 1.0;
        b.time_left = 100;
        b.local_ai[1] = 1.0; // the latch is already spent
        let mut rng2 = trace();
        target_sticker_step(&mut b, &w, &[n.clone(), n.clone()], &mut rng2, None);
        assert_eq!(
            rng2.trace, "ddIIIIIIdIIIIIIdI",
            "975 pulse: rbr pair, NewDustPerfect six, NFD, CloneDust six, NFD, Next(3)"
        );
        let mut s = proj(crate::projectile::TENTACLE_SPIKE);
        s.active = true;
        s.ai[0] = 1.0;
        s.ai[1] = 1.0;
        s.time_left = 100;
        s.local_ai[1] = 1.0;
        let mut rng3 = trace();
        target_sticker_step(&mut s, &w, &[n.clone(), n], &mut rng3, None);
        assert_eq!(
            rng3.trace, "dIIIIII",
            "971 pulse: NextFloatDirection then the six NewDustPerfect internals"
        );
    }

    /// c1989 — the LIVE `DustPool`-wired aiStyle-113 entry
    /// (`target_sticker_step_dusted_to_return`, the one the dispatch calls)
    /// emits the real bodies with the same C# draw census: the card tick-1
    /// fan spawns 6 type-306 dusts (37 ints / 12 floats), the 975 pulse
    /// spawns the `NewDustPerfect` type-5 dust + its `CloneDust` copy (13
    /// ints / 4 doubles). c18749.
    #[test]
    fn c1989_sticker_dusted_spawns_through_the_pool() {
        let w = empty_world();
        let (mut dust, dctx) = scratch_dust(&w);
        let mut p = proj(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD);
        p.active = true;
        p.pos = Vec2::new(500.0, 500.0);
        p.vel = Vec2::new(3.0, 20.0);
        let mut rng = census();
        target_sticker_step_dusted_to_return(&mut p, &w, &[], &mut rng, None, &mut dust, &dctx);
        assert_eq!((rng.ints, rng.floats, rng.doubles), (37, 12, 0));
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 6, "the six tick-1 dusts");
        assert!(live.iter().all(|d| d.dust_type == 306 && d.no_gravity));
        assert_eq!(live[0].color, Color::WHITE, "Lerp(White, (140,234,180), 0)");
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 600.0, 500.0, 1, 0.0);
        n.hp = 100;
        n.max_hp = 100;
        let mut b = proj(crate::projectile::BLOOD_BUTCHERER);
        b.active = true;
        b.ai[0] = 1.0;
        b.ai[1] = 1.0;
        b.time_left = 100;
        b.local_ai[1] = 1.0;
        let mut dust2 = DustPool::new();
        let mut rng2 = census();
        target_sticker_step_dusted_to_return(
            &mut b,
            &w,
            &[n.clone(), n],
            &mut rng2,
            None,
            &mut dust2,
            &dctx,
        );
        assert_eq!((rng2.ints, rng2.floats, rng2.doubles), (13, 0, 4));
        let live2: Vec<_> = dust2.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live2.len(), 2, "NewDustPerfect + the first CloneDust copy");
        assert!(live2.iter().all(|d| d.dust_type == 5));
        assert_eq!(live2[0].scale, 1.1, "dust4.scale = 1.1f (:41494)");
    }

    /// c1987 — `GetCollisionParams`' shared 10×10 arm
    /// (`Projectile.cs:19977-19981`): the flying target stickers 598/599/
    /// 636/971/975 collide with a 10×10 box at `Center - (10,10)*0.5`
    /// (`:17602-17603`), NOT the full 16×16 row box; the 614 keeps its full
    /// 16×16 box (not in the list). Tile (31,30) spans px 496..512 × 480..496.
    /// c18750 — `Collision.TileCollision` (`Collision.cs:2303-2459`) resolves
    /// only a directional entry from OUTSIDE the tile: the probes enter from
    /// the left; a static or pre-overlapping box keeps `lastVelocity ==
    /// velocity` (`:17912`) and is NOT a hit.
    #[test]
    fn c1987_flying_stickers_use_the_10x10_collision_box() {
        let mut w = empty_world();
        let i = w.index(31, 30);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        // A 16×16 sticker at (481,480): the 10×10 box spans x 484..494
        // (tile 30 only) → misses tile (31,30).
        for kind in [598u16, 636, 971, 975] {
            let mut p = proj(kind);
            p.active = true;
            p.pos = Vec2::new(481.0, 480.0);
            p.vel = Vec2::ZERO;
            kill_step(&mut p, &w);
            assert!(p.active, "kind {kind}: the 10×10 box misses tile (31,30)");
            // c18750 negative: at (488,482) the 10×10 box spans 491..501 ×
            // 485..495 (overlaps tile 31) but a zero-velocity probe is not a
            // directional entry → stays live.
            p.pos = Vec2::new(488.0, 482.0);
            kill_step(&mut p, &w);
            assert!(p.active, "kind {kind}: a static overlapping box is not a hit");
            // Enter tile (31,30) from the left: at (480,480) the 10×10 box is
            // 483..493 pre-move (right edge 493 <= 496) and 487..497 after
            // vel (4,0) → directional entry → the default kill arm.
            p.pos = Vec2::new(480.0, 480.0);
            p.vel = Vec2::new(4.0, 0.0);
            kill_step(&mut p, &w);
            assert!(!p.active, "kind {kind}: the 10×10 box enters tile (31,30) and dies");
            // c18750 negative: the same box already overlapping tile 31 pre-move
            // (pos (488,482), vel (4,0)) → `TileCollision` returns velocity
            // unchanged → not killed.
            p.active = true;
            p.pos = Vec2::new(488.0, 482.0);
            p.vel = Vec2::new(4.0, 0.0);
            kill_step(&mut p, &w);
            assert!(p.active, "kind {kind}: a pre-overlapping box is not a directional hit");
        }
        // The 614 (not in the 10×10 list) keeps the full 16×16 box: at
        // (480,480) its right edge is 496 (flush with the tile face) and
        // 500 after vel (4,0) → from the left → dies.
        let mut c = proj(crate::projectile::STARDUST_CELL_MINION_SHOT);
        c.active = true;
        c.pos = Vec2::new(480.0, 480.0);
        c.vel = Vec2::new(4.0, 0.0);
        kill_step(&mut c, &w);
        assert!(!c.active, "the 614 keeps the full 16×16 box and dies on entry");
        // c18750 negative: at (481,480) the 16×16 box already overlaps tile 31
        // (right edge 497) and is static → no hit.
        let mut c0 = proj(crate::projectile::STARDUST_CELL_MINION_SHOT);
        c0.active = true;
        c0.pos = Vec2::new(481.0, 480.0);
        c0.vel = Vec2::ZERO;
        kill_step(&mut c0, &w);
        assert!(c0.active, "the 614 static pre-overlapping box is not a hit");
        // The box is CENTRED: at (494,480) the 10×10 box spans x 497..507
        // (tile 31+), while a top-left 10×10 box would touch tile (30,30).
        let mut w2 = empty_world();
        let j = w2.index(30, 30);
        w2.tiles[j] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w2.tiles[j].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut k = proj(BONE_JAVELIN);
        k.active = true;
        k.pos = Vec2::new(494.0, 480.0);
        k.vel = Vec2::ZERO;
        kill_step(&mut k, &w2);
        assert!(k.active, "the centred 10×10 box does not reach tile (30,30)");
    }

    /// c1988 — `GetCollisionParams` (`Projectile.cs:19967-19971`): the Ale
    /// (669, 14×14) collides with a 10×10 box at `Center - (10,10)*0.5`
    /// (`:17602-17603`) = `pos + (2,2)`; the 399 keeps its full row box
    /// (`:19889-19891`). The HandleMovement-68 arm (`:19800-19806`) primes
    /// the bottle on the blocked step. c18750 — `Collision.TileCollision`
    /// (`Collision.cs:2303-2459`) directional entry only: a static or
    /// pre-overlapping box keeps `lastVelocity == velocity` (`:17912`) and
    /// does NOT prime.
    #[test]
    fn c1988_ale_collides_with_the_10x10_box() {
        let mut w = empty_world();
        let i = w.index(31, 30);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let (mut dust, dctx) = scratch_dust(&w);
        let mut rng = census();
        // ALE at (483,480) static: the 10×10 box spans x 485..495 (tile 30
        // only) → unblocked, timeLeft untouched.
        let mut a = proj(ALE);
        a.pos = Vec2::new(483.0, 480.0);
        a.vel = Vec2::ZERO;
        molotov_step(&mut a, &w, &mut rng, &mut dust, &dctx);
        assert_eq!(a.time_left, 3600, "the 10×10 box misses tile (31,30)");
        assert_eq!(a.alpha, 255, "no prime");
        // ALE at (484,480) moving (4,0): the 10×10 box is 486..496 pre-move
        // (right edge flush with the tile's left face) and 490..500 after
        // the step → directional entry from the left → blocked → primed.
        let mut b = proj(ALE);
        b.pos = Vec2::new(484.0, 480.0);
        b.vel = Vec2::new(4.0, 0.0);
        molotov_step(&mut b, &w, &mut rng, &mut dust, &dctx);
        assert_eq!(b.time_left, 3, "the blocked step primes the Ale (:19804)");
        assert_eq!(b.vel, Vec2::ZERO, "velocity *= 0 (:19802)");
        assert_eq!(b.alpha, 255);
        // c18750 negatives: a static Ale just beside the tile (495,480 →
        // 10×10 box 497..507, no overlap) and a PRE-OVERLAPPING Ale at
        // (493,480) moving (4,0) (box 495..505 already overlaps tile 31) are
        // not primed — `TileCollision` returns velocity unchanged (`:2459`).
        let mut a0 = proj(ALE);
        a0.pos = Vec2::new(495.0, 480.0);
        a0.vel = Vec2::ZERO;
        molotov_step(&mut a0, &w, &mut rng, &mut dust, &dctx);
        assert_eq!(a0.time_left, 3600, "a static Ale beside the tile is not primed");
        let mut a1 = proj(ALE);
        a1.pos = Vec2::new(493.0, 480.0);
        a1.vel = Vec2::new(4.0, 0.0);
        molotov_step(&mut a1, &w, &mut rng, &mut dust, &dctx);
        assert_eq!(a1.time_left, 3600, "a pre-overlapping Ale is not primed");
        assert_eq!(a1.vel, Vec2::new(4.0, 0.0), "velocity unchanged (:2459)");
        // The 399 (14×14 row) at (482,480) moving (4,0): full box 482..496
        // pre-move (right edge flush) → 486..500 after → from the left → primed.
        let mut m = proj(MOLOTOV_COCKTAIL);
        m.pos = Vec2::new(482.0, 480.0);
        m.vel = Vec2::new(4.0, 0.0);
        m.alpha = 100; // avoid the dust window draws
        molotov_step(&mut m, &w, &mut rng, &mut dust, &dctx);
        assert_eq!(m.time_left, 3, "the 399 keeps the full row box");
        // c18750 negative: the 399 at (483,480) moving (4,0) has its full box
        // at 483..497 — already overlapping tile 31 pre-move → not primed.
        let mut m1 = proj(MOLOTOV_COCKTAIL);
        m1.pos = Vec2::new(483.0, 480.0);
        m1.vel = Vec2::new(4.0, 0.0);
        m1.alpha = 100;
        molotov_step(&mut m1, &w, &mut rng, &mut dust, &dctx);
        assert_eq!(m1.time_left, 3600, "a pre-overlapping 399 is not primed");
        assert_eq!(m1.vel, Vec2::new(4.0, 0.0));
        // The box is CENTRED: ALE at (494,480) has its 10×10 box at x
        // 496..506, which misses a tile (30,30) (spans 480..496).
        let mut w2 = empty_world();
        let j = w2.index(30, 30);
        w2.tiles[j] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w2.tiles[j].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut c = proj(ALE);
        c.pos = Vec2::new(494.0, 480.0);
        c.vel = Vec2::ZERO;
        molotov_step(&mut c, &w2, &mut rng, &mut dust, &dctx);
        assert_eq!(c.time_left, 3600, "the centred box does not reach tile (30,30)");
    }

    /// c1991 — the aiStyle-36 307 branch (`Projectile.cs:27640-27652`):
    /// `rotation = Atan2(velocity.Y, velocity.X) - 1.57f`, the 6-tick
    /// frameCounter and the 2-frame wrap, no sprite-direction flip; the 189
    /// and 307 speed/accel pairs (`:27732-27761`: 189 = 9/0.2, 307 = 13/0.35)
    /// and the 307 `friendly = true` on a found target (`:27728-27731`) with
    /// the wet-NPC clause `|| type == 307` (`:27708`).
    #[test]
    fn c1991_bee_step_307_and_189_arms() {
        let w = empty_world();
        // c18751 — `proj_data` now carries the 189/307 `SetDefaults` rows
        // (`Projectile.cs:2798-2812` / `:4020-4030`); before this the test ran
        // `Projectile::default()` stats (rowless kinds).
        let d189 = crate::projectile::proj_data(189).expect("the 189 row");
        assert_eq!(
            (
                d189.w,
                d189.h,
                d189.ai_style,
                d189.penetrate,
                d189.time_left,
                d189.extra_updates,
                d189.alpha
            ),
            (8.0, 8.0, 36, 3, 600, 3, 255),
            "189: 8x8, aiStyle 36, penetrate 3, alpha 255, timeLeft 600, extraUpdates 3"
        );
        assert!(
            d189.magic && d189.uses_id_static_immunity && d189.id_static_hit_cooldown == 10,
            "189: magic + idStatic 10 (`:2807-2810`)"
        );
        let d307 = crate::projectile::proj_data(307).expect("the 307 row");
        assert_eq!(
            (
                d307.w,
                d307.h,
                d307.ai_style,
                d307.penetrate,
                d307.time_left,
                d307.extra_updates,
                d307.alpha
            ),
            (16.0, 16.0, 36, 1, 600, 3, 255),
            "307: 16x16, aiStyle 36, penetrate 1, alpha 255, timeLeft 600, extraUpdates 3"
        );
        assert!(d307.melee, "307: melee (`:4028`)");
        // 307 rotation: vel (0,10) → atan2(10,0) - 1.57.
        let mut p = proj(307);
        p.pos = Vec2::new(500.0, 500.0);
        p.vel = Vec2::new(0.0, 10.0);
        p.sprite_direction = 1;
        p.frame_counter = 5;
        p.frame = 1;
        p.ai[0] = 1.0; // below the scan pin: no target yet
        call_bee_step(&mut p, &w, &[]);
        assert!(
            (p.rot - (std::f32::consts::FRAC_PI_2 - 1.57)).abs() < 1e-5,
            "307 rotation = atan2(vy,vx) - 1.57 (:27642)"
        );
        assert_eq!(p.frame_counter, 0, "frameCounter 6 → 0 (:27644-27648)");
        assert_eq!(p.frame, 0, "frame 2 wraps to 0 (:27649-27652)");
        assert_eq!(p.sprite_direction, 1, "307 skips the sprite flip");
        // No NPC: the aim is 100 velocity-steps ahead → desired vy = 13;
        // vel (0,10) < 13 → += 0.35.
        assert!(
            (p.vel.y - 10.35).abs() < 1e-5,
            "307 speed 13 / accel 0.35 (:27739-27743)"
        );
        // 307 with +X velocity keeps its sprite direction (no flip arm).
        let mut sf = proj(307);
        sf.pos = Vec2::new(500.0, 500.0);
        sf.vel = Vec2::new(5.0, 0.0);
        sf.sprite_direction = -1;
        sf.ai[0] = 1.0;
        call_bee_step(&mut sf, &w, &[]);
        assert_eq!(sf.sprite_direction, -1, "307 does not run the sprite flip (:27667)");
        assert!(
            (sf.rot - (-1.57)).abs() < 1e-5,
            "307 rotation is atan2-based, not velocity.X * 0.1"
        );
        // 189: desired 9 along +X; vel.x 10 > 9 → -= 0.2.
        let mut q = proj(189);
        q.pos = Vec2::new(500.0, 500.0);
        q.vel = Vec2::new(10.0, 0.0);
        q.ai[0] = 1.0;
        call_bee_step(&mut q, &w, &[]);
        assert!(
            (q.vel.x - 9.8).abs() < 1e-5,
            "189 speed 9 / accel 0.2 (:27734-27738)"
        );
        assert!((q.rot - 1.0).abs() < 1e-5, "189 keeps rotation = velocity.X * 0.1");
        // 307 chases a WET NPC (behind, −X) and turns friendly; the 181
        // refuses the wet NPC and keeps aiming ahead (+X).
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 300.0, 500.0, 0, 0.0);
        n.hp = 100;
        n.max_hp = 100;
        n.wet = true;
        let mut s = proj(307);
        s.pos = Vec2::new(500.0, 500.0);
        s.vel = Vec2::ZERO;
        s.ai[0] = 30.0;
        s.friendly = false;
        call_bee_step(&mut s, &w, std::slice::from_ref(&n));
        assert!(s.friendly, "the 307 turns friendly on a found target (:27730)");
        assert!(s.vel.x < 0.0, "the 307 chases the wet NPC (:27708)");
        let mut b = proj(BEE);
        b.pos = Vec2::new(500.0, 500.0);
        b.vel = Vec2::new(10.0, 0.0);
        b.ai[0] = 30.0;
        b.friendly = false;
        call_bee_step(&mut b, &w, std::slice::from_ref(&n));
        assert!(!b.friendly, "the 181 does not turn friendly");
        assert!(
            (b.vel.x - 9.9).abs() < 1e-5,
            "the 181 refuses the wet NPC and steers to the ahead aim (:27708)"
        );
    }

    /// A04-0031 — the 1024 card's tile-stick arm (`Projectile.cs:18303-18318`)
    /// calls `Collision.HitTiles(position, lastVelocity, width, height)`
    /// (`:18307`) BEFORE the Item10 cue: per hit solid cell
    /// `WorldGen.KillTile(i, j, fail: true, effectOnly: true)`
    /// (`Collision.cs:3116`) runs the `KillTile_GetTileDustAmount(fail: true)`
    /// × `KillTile_MakeTileDust` loop (`WorldGen.cs:64328-64332`) on the same
    /// `Main.rand` stream. Stone (kind 1) = 3 dusts × the six
    /// `Dust.NewDust(..., 16, 16, 1)` internals (`Dust.cs:177-197`) = 18 ints
    /// spent before the sound; a non-colliding step spends none, and the live
    /// pool path spawns the three type-1 dusts.
    #[test]
    fn a04_0031_card_hit_tiles_draws_kill_tile_dust() {
        let mut w = empty_world();
        let i = w.index(31, 30); // px 496..512 × 480..496
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        // 16×16 card at (480, 482) moving (10, 0): the 4×4 centred collision
        // box (486..490 × 488..492) enters tile (31, 30); HitTiles scans the
        // full 16×16 row box at position + lastVelocity.
        let mut p = proj(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD);
        p.active = true;
        p.ai[0] = 0.0;
        p.ai[1] = 10.0; // past tick 1: no tick-1 frame/dust fan
        p.ai[2] = 0.0; // no sine flutter
        p.pos = Vec2::new(480.0, 482.0);
        p.vel = Vec2::new(10.0, 0.0);
        let mut rng = census();
        target_sticker_step(&mut p, &w, &[], &mut rng, None);
        assert_eq!(p.ai[0], 1.0, "the card pins to the tile (:18311-18315)");
        assert_eq!(p.ai[1], -1.0);
        assert_eq!(p.wants_sound, Some((2, 10, 480.0, 482.0, 0.0, 1.0)));
        // Fail amount 3 (`:67239-67244`), the stone ladder draws no genRand
        // pick, type 1 has no NewDust tweak: 3 × 6 = 18 int draws.
        assert_eq!(
            (rng.ints, rng.floats, rng.doubles),
            (18, 0, 0),
            "3 KillTile dusts × 6 Dust.NewDust internals before the Item10 cue"
        );
        // A miss (card left of the tile, slow step) draws nothing.
        let mut m = proj(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD);
        m.active = true;
        m.ai[0] = 0.0;
        m.ai[1] = 10.0;
        m.pos = Vec2::new(400.0, 482.0);
        m.vel = Vec2::new(1.0, 0.0);
        let mut rng_m = census();
        target_sticker_step(&mut m, &w, &[], &mut rng_m, None);
        assert_eq!(m.ai[0], 0.0, "no contact: the card keeps flying");
        assert_eq!((rng_m.ints, rng_m.floats, rng_m.doubles), (0, 0, 0));
        // Live pool + concrete stream: the full KillTile_MakeTileDust port
        // lands the three type-1 dusts on the pool stream.
        let (mut dust, dctx) = scratch_dust(&w);
        let mut p2 = proj(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD);
        p2.active = true;
        p2.ai[0] = 0.0;
        p2.ai[1] = 10.0;
        p2.pos = Vec2::new(480.0, 482.0);
        p2.vel = Vec2::new(10.0, 0.0);
        let mut ur = tr_core::UnifiedRandom::new(12345);
        target_sticker_step_dusted_to_return(&mut p2, &w, &[], &mut ur, None, &mut dust, &dctx);
        assert_eq!(p2.ai[0], 1.0);
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 3, "3 stone dusts from the tile hit");
        assert!(live.iter().all(|d| d.dust_type == 1), "stone dust type 1");
    }

    /// A04-0086 — `AI_113_TargetSticker`'s last statement is
    /// `AI_113_UpdateDrawLayer()` (`Projectile.cs:41576-41599`) every tick;
    /// the live dispatch entry (`target_sticker_step_dusted_to_return`, the
    /// `StopBeforeReturn` half) must run it on a non-transition tick too, so
    /// a sticker pinned to an NPC (`ai[0] == 1`) lands in drawLayer 1
    /// (`behindTiles`) or 2, the same as the single-call witness entry.
    #[test]
    fn a04_0086_pinned_sticker_sets_draw_layer_on_live_path() {
        let w = empty_world();
        let (mut dust, dctx) = scratch_dust(&w);
        let mut rng = ScriptRng::with_rolls(&[]);
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 600.0, 500.0, 0, 0.0);
        n.hp = n.max_hp;
        for (behind, want) in [(true, 1u8), (false, 2u8)] {
            n.behind_tiles = behind;
            let mut p = proj(BONE_JAVELIN);
            p.active = true;
            p.draw_layer = 3;
            p.ai[0] = 1.0;
            p.ai[1] = 0.0;
            p.pos = Vec2::new(590.0, 500.0);
            p.vel = Vec2::new(2.0, 0.0);
            p.time_left = 300;
            let transitioned = target_sticker_step_dusted_to_return(
                &mut p,
                &w,
                std::slice::from_ref(&n),
                &mut rng,
                None,
                &mut dust,
                &dctx,
            );
            assert!(!transitioned, "a pinned javelin does not transition");
            assert_eq!(p.ai[0], 1.0, "still pinned");
            assert_eq!(p.draw_layer, want, "ai[0]==1 pinned to NPC 0 (behind_tiles={behind})");
        }
        // The 614 returns before any write (`:41581-41584`): draw_layer untouched.
        let mut c = proj(crate::projectile::STARDUST_CELL_MINION_SHOT);
        c.active = true;
        c.draw_layer = 2;
        c.ai[0] = 1.0;
        c.ai[1] = 0.0;
        c.time_left = 300;
        c.pos = Vec2::new(590.0, 500.0);
        target_sticker_step_dusted_to_return(
            &mut c,
            &w,
            std::slice::from_ref(&n),
            &mut rng,
            None,
            &mut dust,
            &dctx,
        );
        assert_eq!(c.draw_layer, 2, "kind 614 returns before any draw_layer write (:41581)");
    }

    /// A04-0160 — `Collision.TileCollision`'s down branch
    /// (`Collision.cs:2388-2404`): HandleMovement passes
    /// `fallThrough = fall2 = flag6 = true` (`Projectile.cs:17492,17610`), so
    /// the C# gate `(!(tileSolidTop & fallThrough) || !(Velocity.Y <= 1f | fall2))`
    /// reduces to `!tileSolidTop`: a solid-top platform (kind 14, frame_y 0)
    /// never enters the down branch and never writes num3/num4. A platform in
    /// the same column as a wall must not poison the wall's `num3 == num`
    /// check and suppress a lower solid floor's `result.Y`.
    #[test]
    fn a04_0160_solid_top_platform_skips_down_branch() {
        // Platform alone: a projectile falling from above passes through.
        let mut w = empty_world();
        let plat = w.index(31, 30); // px 496..512 × 480..496
        w.tiles[plat] = tr_core::tile::Tile { kind: 14, ..Default::default() };
        w.tiles[plat].flags |= tr_core::tile::FLAG_ACTIVE;
        let v = tile_collision_vel(&w, 500.0, 470.0, 8.0, 8.0, Vec2::new(0.0, 10.0));
        assert_eq!(v, Vec2::new(0.0, 10.0), "a solid-top platform does not stop from above");

        // Wall (30,30) in column 30, platform (31,31) one column right, solid
        // floor (31,32) below it. Tall 8x40 box: pre-move 472..480 x 456..496,
        // swept 492..500 x 486..526 with vel (20,30). The wall sets num = 30
        // and result.x = 0 (480 - 480); the platform must NOT enter the down
        // branch (else it writes result.y = 496 - 496 = 0 and lowers num6 to
        // 496, suppressing the lower floor's 512 > num6 check); the floor in
        // column 31 != num resolves result.y = 512 - 496 = 16.
        let wall = w.index(30, 30); // wall px 480..496 x 480..496
        w.tiles[wall] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[wall].flags |= tr_core::tile::FLAG_ACTIVE;
        let plat2 = w.index(31, 31); // platform px 496..512 x 496..512
        w.tiles[plat2] = tr_core::tile::Tile { kind: 14, ..Default::default() };
        w.tiles[plat2].flags |= tr_core::tile::FLAG_ACTIVE;
        let solid = w.index(31, 32); // floor px 496..512 x 512..528
        w.tiles[solid] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[solid].flags |= tr_core::tile::FLAG_ACTIVE;
        let v = tile_collision_vel(&w, 472.0, 456.0, 8.0, 40.0, Vec2::new(20.0, 30.0));
        assert_eq!(v.x, 0.0, "the wall left face stops X (480 - 480)");
        assert_eq!(v.y, 16.0, "the floor resolves Y: 512 - 496 (not poisoned by the platform)");
    }

    /// C0909 — `Projectile.cs:41450-41457`: the Killing Deck card's
    /// stuck→return transition sets `netUpdate = true` alongside
    /// `velocity = Zero; ai[0] = 2f`. The live split entry stops before the
    /// return block, so the flag must already be set on that call.
    #[test]
    fn a5_c0909_card_return_transition_sets_net_update() {
        let w = empty_world();
        let (mut dust, dctx) = scratch_dust(&w);
        let mut rng = census();
        let mut p = proj(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD);
        p.active = true;
        p.ai[0] = 1.0;
        p.ai[1] = -1.0; // tile-stuck scan: no tile found → return transition
        p.local_ai[0] = 100.0; // past the stick-entry ring dust
        p.time_left = 300;
        p.pos = Vec2::new(520.0, 520.0);
        p.vel = Vec2::new(2.0, 0.0);
        p.net_update = false;
        let transitioned = target_sticker_step_dusted_to_return(
            &mut p, &w, &[], &mut rng, None, &mut dust, &dctx,
        );
        assert!(transitioned, "no tile → the card arms its return");
        assert_eq!(p.ai[0], 2.0);
        assert_eq!(p.vel, Vec2::ZERO);
        assert!(p.net_update, "transition flags the card for network sync (:41453)");
    }

    /// C0910/C0911 — `Projectile.cs:27624-27627`: `Kill()` on water contact
    /// does not return; C# still runs the alpha fade (255 → 205), the
    /// frame/rotation update and the steering/movement tail on the dead slot.
    #[test]
    fn a5_c0910_bee_drown_continues_ai() {
        let w = empty_world();
        let mut p = proj(BEE);
        p.active = true;
        p.alpha = 255;
        p.wet = true;
        p.pos = Vec2::new(500.0, 500.0);
        p.vel = Vec2::new(10.0, 0.0);
        p.ai[0] = 1.0; // below the homing pin: no NPC scan
        p.frame_counter = 0;
        p.frame = 0;
        call_bee_step(&mut p, &w, &[]);
        assert!(!p.active, "water contact kills the bee");
        assert_eq!(p.alpha, 205, "alpha fade ran after Kill() (:27628-27639)");
        assert_eq!(p.frame_counter, 1, "the 3-tick frame flutter ran");
        assert!((p.rot - 1.0).abs() < 1e-5, "rotation = velocity.X * 0.1 ran");
        assert!(
            (p.vel.x - 9.9).abs() < 1e-4,
            "steering ran on the dead slot: vel.x {}",
            p.vel.x
        );
    }

    /// C0912 — `Projectile.cs:41319`/`:41372`/`:41562`: XNA `Color.Lerp`
    /// extrapolates for the stick-entry ring's 12th dust (`j = 11`,
    /// `t = 1.1f`): (128, 231, 172) instead of the clamped (140, 234, 180).
    #[test]
    fn a5_c0912_sticker_dust_color_extrapolates() {
        assert_eq!(sticker_dust_color(0), Color::new(255, 255, 255, 255));
        assert_eq!(sticker_dust_color(10), Color::new(140, 234, 180, 255));
        assert_eq!(
            sticker_dust_color(11),
            Color::new(128, 231, 172, 255),
            "j=11 lerps past the endpoint (no clamp)"
        );
    }
}
