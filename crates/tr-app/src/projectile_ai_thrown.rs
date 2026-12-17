//! S1-P-i28 — the thrown-consumable projectile family's missing flight arms
//! and death hooks. The census (ANALYSIS "The thrown consumables (S1-P-i28)")
//! found the twelve thrown weapons' item rows already faithful, the throwing
//! arm's consumable/spawn defects fixed in `world_sim/editing.rs`, and the
//! aiStyle-2 knives/waters + aiStyle-14 beenade already riding the ported
//! `ai_style2`/`ai_spear` arms once their `proj_data` rows land. What was
//! MISSING on the projectile side:
//!
//! * **aiStyle 68 — the Molotov cocktail (399)** (`Projectile.cs:30166-30239`):
//!   the spin, the 3-tick alpha fade-in, the 15-tick gravity, the `timeLeft<=3`
//!   resize-to-80 prime and the wet prime; the `HandleMovement`-68 collision
//!   (`:19780-19786`) stops the bottle and primes it instead of killing it.
//!   The death burst (`Kill()` `:73921-73951`) spawns the three greek fires.
//! * **aiStyle 113 — the target-sticker census (W4-d12 F1)**
//!   (`AI_113_TargetSticker` `Projectile.cs:40562-40899`): the SIX
//!   SetDefaults kinds — the Bone javelin (598), the Stardust Cell's shot
//!   (614, the chase branch), the Daybreak (636), the Tentacle Spike (971),
//!   the Blood Butcherer (975) and the Killing Deck card (1024, the
//!   three-state tile-stick/return machine). The flying arc (45-tick then
//!   0.98/0.35 gravity; the 636's 0.995/0.15, the card's 60-tick + sine
//!   flutter), the stick state (`ai[0]==1`) that pins to its NPC for
//!   60·num11 ticks, and the kill on expiry / dead target. The stick pin,
//!   the per-kind debuffs and the 6/8/10-javelin caps ride the pool's
//!   on-hit seam ([`crate::projectile::ProjectilePool`]).
//! * **aiStyle 36 — the bees (181/566)** (`Projectile.cs:27292-27471`): the
//!   beenade's children. The alpha fade-in, the `extraUpdates` collapse, the
//!   3-frame flutter, the 30-tick then 800-Manhattan homing scan and the
//!   per-axis accel steering (the giant bee's 6.8/0.14 vs the bee's 6/0.1).
//! * **aiStyle 1 — the Javelin (507)** (`AI_001`'s `:57471-57478` gravity arm,
//!   the 507/508/662/680/685 group): the 60-tick then 0.98/0.3 fall, the
//!   default rotation and the +16 clamp. Kind-disjoint from the ai001 A/B/C
//!   slices, the riders and the frostmoon/moonlord sets.
//! * **The death hooks**: the water bottles' splash conversion
//!   (`Kill()` `:77629-77645` → `WorldGen.Convert`), the beenade's bee burst
//!   (`Kill()` `:76431-76463`), the molotov's greek-fire burst.
//! * **The on-hit debuffs** (`StatusNPC`): the poisoned knife's 1/2 Poisoned
//!   (`:11628-11634`), the molotov + greek fires' OnFire (`:11506-11509`), the
//!   bone javelin's Daybroken (`:11335-11338`).
//!
//! Movement is the port's documented `HandleMovement` stand-in: the bees and
//! the flying javelin ride the kill-on-tile default arm (`:19849-19853`, the
//! `kill_step` shape); the molotov rides its own stop-and-prime arm; the stuck
//! javelin has `tileCollide=false` so it integrates freely.
//!
//! RNG by construction (ANALYSIS "The thrown consumables (S1-P-i28)"):
//! - The flight arms (68/36/507) and the 113 census' 598/636 draw ZERO
//!   `Main.rand` — their only rand riders are dust/sound (the molotov's
//!   `alpha==0` dust `:30191-30220`, the bee's frame flutter rolls nothing),
//!   skipped whole with their draws (the `ai_style2`/frostmoon precedent).
//!   The W4-d12 F1 census round KEEPS the explicit dust-argument draws the
//!   614/971/975/1024 arms make (the explosions-module census standard):
//!   the card's frame roll + 6/12/6-dust fans, the 971 pulse jitter, the
//!   975 pulse's rotation chains + clone gate + 10-unit latch ring.
//! - The on-hit debuffs KEEP their explicit rolls in C# order: the poisoned
//!   knife's `Next(2)` (`:11630`), the molotov/fire's `Next(3,7)` (`:11508`).
//!   The sticker debuffs (169/189/337/344/183) are unconditional (no roll).
//! - The beenade death burst KEEPS its draws: the `Next(15,25)` bee count
//!   (`:76457`) then, per bee, the velocity `Next(-35,36)` X-then-Y pair
//!   (`:76460`), the `beeType()` coin flip, `beeDamage` and `beeKB` (the
//!   `hurt_modifiers` order). The four gore type picks `Next(61,64)` +
//!   `NewGore` kicks are the G3 draw-census (kept, bodies skipped).
//! - The molotov death burst KEEPS its draws: per fire the X offset
//!   `Next(20,50)` + `Next(-20,21)`, the Y offset `Next(30,50)` +
//!   `Next(-20,5)`, then the fire-type `Next(3)` (`:73946-73948`), six fires.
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
/// reading `:54002-55945`); 507 is NOT on the `flag3` skip list
/// (`:55947-56032`) so the counter runs; the gravity arm is the shared
/// 507/508/662/680/685 group (`:57471-57478`); the rotation tail is the
/// default (`:57748-57751`, 507 is not 344/498); the clamp is the +16 bound
/// (`:57758-57768`, `flag4` false). Movement is the kill-on-tile stand-in.
pub(crate) fn javelin_friendly_step(p: &mut Projectile, world: &World) {
    // `:56038-56041` — `if (flag3) ai[0]++`.
    p.ai[0] += 1.0;
    // `:57473-57477` — from `ai[0] > 60`: `velocity.X *= 0.98; Y += 0.3`.
    if p.ai[0] > 60.0 {
        p.vel.x *= 0.98;
        p.vel.y += 0.3;
    }
    // `:57750` — the default rotation (the literal 1.57).
    p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
    // `:57764-57767` — the +16 Y bound.
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    kill_step(p, world);
}

/// The kill-on-tile movement stand-in (`HandleMovement`'s default arm
/// `Projectile.cs:19849-19853`, the `ai_style1_flight`/`kill_step` shape):
/// integrate one step, die on a solid tile. `tileCollide=false` slots
/// integrate freely (the stuck javelin). S1-P-i57 swap point 4 — the 3
/// callers (`javelin_friendly_step`, `bone_javelin_step`, `bee_step`) funnel
/// through this ONE integrate: the unblocked
/// step swaps to `wet ? wetVelocity : velocity` (`:20441` via
/// `projectile_wet::wet_velocity` — the `:17612-17655` drag while wet, the
/// full velocity dry; the free branch stays un-scaled, the `:17476` gate).
fn kill_step(p: &mut Projectile, world: &World) {
    if !p.tile_collide {
        p.pos += p.vel;
        return;
    }
    let nx = p.pos.x + p.vel.x;
    let ny = p.pos.y + p.vel.y;
    // `:19989-19992` — `GetCollisionParams`' `width - 12` arm (the
    // 247/248/507/508/662/680/685/757/928/1038/1116 kinds, the 507 javelin
    // among them): the probe box shrinks to `w-12 × h-12` and its origin is
    // the CENTRE minus half the collision size (`:17602-17603`, the default
    // `resizeAnchor` 0.5). The other kill_step kinds keep the full row box.
    let shrink = matches!(
        p.kind,
        247 | 248 | 507 | 508 | 662 | 680 | 685 | 757 | 928 | 1038 | 1116
    );
    let (cw, ch) = if shrink {
        ((p.w - 12.0).max(1.0), (p.h - 12.0).max(1.0))
    } else {
        (p.w, p.h)
    };
    let ox = (p.w - cw) * 0.5;
    let oy = (p.h - ch) * 0.5;
    let hit_x = crate::player::collides_rect(world, nx + ox, p.pos.y + oy, cw, ch);
    let hit_y = crate::player::collides_rect(world, p.pos.x + ox, ny + oy, cw, ch);
    if hit_x || hit_y {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
    } else {
        p.pos += crate::projectile_wet::wet_velocity(p, world);
    }
}

/// `AI()`'s aiStyle-68 arm (`Projectile.cs:30166-30239`) for the molotov
/// cocktail (399) AND the Ale (669, W4-d7 F4), then the `HandleMovement`-68
/// collision (`:19780-19786`). The two kinds share the spin/fade/gravity/prime
/// flight; only the `alpha == 0` dust window differs, and both arms are wired
/// on the live pool: the 399's single fire dust (`flag34`, `:30191-30207`)
/// rides `projectile_trail_dust::molotov_fire_dust` (ONE type-6 NewDust = 6
/// internals + the type-6 tweak = 7 draws), and the 669's `flag35` branch
/// (`:30209-30220`) rides `proj_trail_dust::trail_669` (2 dusts x (offset
/// NextFloat + 6 NewDust internals + scale NextFloat + colour Next(2)) = 18
/// draws). The wet prime (`:30235-30238`) folds dry (no liquid-wet flag).
pub(crate) fn molotov_step(
    p: &mut Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:30168` — `rotation += 0.25 * direction`.
    p.rot += 0.25 * p.direction as f32;
    // `:30169-30170` — the kind flags.
    let flag35 = p.kind == ALE;
    // `:30171` — `ai[0]++`.
    p.ai[0] += 1.0;
    // `:30172-30179` — from `ai[0] >= 3`: `alpha -= 40`, clamp 0.
    if p.ai[0] >= 3.0 {
        p.alpha -= 40;
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }
    // `:30180-30188` — from `ai[0] >= 15`: `Y += 0.2` (clamp 16), `X *= 0.99`.
    if p.ai[0] >= 15.0 {
        p.vel.y += 0.2;
        if p.vel.y > 16.0 {
            p.vel.y = 16.0;
        }
        p.vel.x *= 0.99;
    }
    // `:30189-30221` — the `alpha == 0` dust window. The 399's fire dust
    // (`flag34`, `:30191-30207`) draws nothing at the call site — skipped.
    if p.alpha == 0 && flag35 {
        // `:30209-30220` — the Ale's ember pair re-armed on the live pool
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
    // `:30189-30207` — W4-g63: the 399's `alpha == 0` fire dust RE-ARMED
    // (flag34; the 669's flag35 block is kind > 400, W4-g64's).
    if p.alpha == 0 && p.kind == MOLOTOV_COCKTAIL {
        crate::projectile_trail_dust::molotov_fire_dust(
            &crate::projectile_trail_dust::TrailSlot::of(p),
            p.rot, rng, dust, dust_ctx, world,
        );
    }
    // `:30222` — `spriteDirection = direction`.
    p.sprite_direction = p.direction;
    // `:30223-30234` — `timeLeft <= 3`: the prime — `tileCollide=false`,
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
    // `:30235-30238` — `wet && timeLeft > 3`: prime early.
    if p.wet && p.time_left > 3 {
        p.time_left = 3;
    }
    // The `HandleMovement`-68 collision (`:19780-19786`): on a solid tile the
    // bottle stops (`velocity *= 0`), goes opaque and primes (`timeLeft=3`).
    // It does NOT die on the tile — the primed bottle bursts via the AI above.
    if p.tile_collide {
        let nx = p.pos.x + p.vel.x;
        let ny = p.pos.y + p.vel.y;
        let hit_x = crate::player::collides_rect(world, nx, p.pos.y, p.w, p.h);
        let hit_y = crate::player::collides_rect(world, p.pos.x, ny, p.w, p.h);
        if hit_x || hit_y {
            p.vel = Vec2::ZERO;
            p.alpha = 255;
            p.time_left = 3;
        } else {
            // S1-P-i57 — `:20441`'s wet swap on the unblocked aiStyle-68
            // move (`wet_velocity`: the `:17612-17655` drag while wet).
            p.pos += crate::projectile_wet::wet_velocity(p, world);
        }
    } else {
        p.pos += p.vel;
    }
}

/// W4-d12 F1 — the aiStyle-113 census: the six `SetDefaults` kinds that ride
/// `AI_113_TargetSticker` (`Projectile.cs:6474`/`:6615`/`:6842`/`:9201`/
/// `:9291`/`:9697`). The shadowflame family is NOT on the style (495 is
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
/// `Projectile.cs:40856-40862`): the centre, the dead flag and the hitbox.
/// `None` = an inactive player (a foreign owner reads the inactive zeros —
/// the 116 arm's precedent), which kills the returning card.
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

/// The 1024 card's 4-tick frame machine (`Projectile.cs:40579-40589` /
/// `:40851-40861`): `frameCounter++`, `> 3` wraps the frame at `projFrames`.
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

/// `AI_113_TargetSticker` (`Projectile.cs:40562-40899`) — the WHOLE six-kind
/// family (W4-d12 F1; the S1-P-i28 slice ported the 598 arm only). `npcs` is
/// the pool's NPC slice (the stick pin's `ai[1]` is the stable index,
/// ANALYSIS); `owner` feeds the 1024 return state. Returns `true` when the
/// 1024's stuck→return transition armed its inline `Damage()` (`:40784`) —
/// the dispatch runs the full PVE walk for it (the 117 burst precedent).
///
/// RNG census (explicit draws stay, dust bodies skipped — the module
/// contract): the 1024 flight tick-1 `Next(projFrames)` + 6×2 `NextFloat`
/// (`:40634-40644`); the 1024 stick-entry 12×2 `NextFloat` (`:40690-40699`);
/// the 971 pulse's `NextFloatDirection` (`:40795`); the 975 pulse's two
/// `RotatedByRandom`/`RotatedBy` chains + the `Next(3)` clone gate
/// (`:40812-40826`) and the latch's 10 `NextVector2CircularEdge` unit draws
/// (`:40838-40845`); the 1024 return-latch 6×4 `NextFloat` (`:41555-41565`).
/// The 598/636 arms draw ZERO.
///
/// The movement stand-in (ANALYSIS): the flying stickers ride the
/// kill-on-tile default arm at the FULL 16×16 box — the C#'s
/// `GetCollisionParams` 10×10 collision box (`:19957-19961`, the card 4×4
/// `:19962-19966`) is the port's documented `kill_step` deviation. The card
/// sticks to tiles instead (`HandleMovement`'s 1024 arm `:18287-18302`);
/// the `Shimmer()` bounce arm (`:22424`, the card is in the type list) is
/// the shimmer layer's documented skip.
pub(crate) fn target_sticker_step(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    rng: &mut dyn DropRng,
    owner: Option<StickerOwner>,
) -> bool {
    use crate::projectile::{
        DAYBREAK, DEAD_CELLS_KILLING_DECK_CARD, STARDUST_CELL_MINION_SHOT, TENTACLE_SPIKE,
        BLOOD_BUTCHERER,
    };
    let card = p.kind == DEAD_CELLS_KILLING_DECK_CARD;
    // `:40564-40576` — the alpha fade: `num = 25`, the 614 reads 63.
    let num = if p.kind == STARDUST_CELL_MINION_SHOT { 63 } else { 25 };
    if p.alpha > 0 {
        p.alpha -= num;
    }
    if p.alpha < 0 {
        p.alpha = 0;
    }
    if p.ai[0] == 0.0 {
        if card {
            // `:40579-40589` — the flight frame machine.
            card_frame_machine(p);
        }
        if p.kind == STARDUST_CELL_MINION_SHOT {
            // `:40592-40607` — the chase branch: `ai[1]` is the target index.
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
            // `:40610-40664` — the flying arc.
            p.ai[1] += 1.0;
            let num4 = if card { 60.0 } else { 45.0 };
            if p.ai[1] >= num4 {
                // `:40619-40628` — the 636's softer fall (0.995 / 0.15).
                let (num5, num6) = if p.kind == DAYBREAK { (0.995, 0.15) } else { (0.98, 0.35) };
                p.vel.x *= num5;
                p.vel.y += num6;
            }
            if card {
                // `:40630-40645` — the Y clamp + the tick-1 frame roll and
                // the six-dust spawn (bodies skipped, draws kept).
                if p.vel.y > 12.0 {
                    p.vel.y = 12.0;
                }
                if p.ai[1] == 1.0 {
                    p.frame = rng.next_range(0, crate::projectile::proj_frames(p.kind) as i32);
                    for _ in 0..6 {
                        let _ = rng.next_float(); // scale 0.8 + NextFloat * 1.7
                        let _ = rng.next_float(); // velocity 0.1 + NextFloat * 1.2
                    }
                }
            }
            // `:40648-40652` — the rotation (the card cancels the +π/2).
            p.rot = p.vel.y.atan2(p.vel.x) + std::f32::consts::FRAC_PI_2;
            if card {
                p.rot -= std::f32::consts::FRAC_PI_2;
            }
            if card {
                // `:40653-40663` — the sine flutter (double maths, the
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
    let mut inline_damage = false;
    if p.ai[0] == 1.0 {
        // `:40666-40848` — the stick state.
        p.frame = 0;
        // `:40669` — `center` captured BEFORE the pin (the dust anchors).
        let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        p.ignore_water = true;
        p.tile_collide = false;
        // `:40673-40689` — the stick lifetime: 15 s stock; the 636/1024 read
        // 5·MaxUpdates, the 971/975 read 9·MaxUpdates.
        let max_updates = p.extra_updates as f32 + 1.0;
        let num11 = match p.kind {
            DAYBREAK | DEAD_CELLS_KILLING_DECK_CARD => 5.0 * max_updates,
            TENTACLE_SPIKE | BLOOD_BUTCHERER => 9.0 * max_updates,
            _ => 15.0,
        };
        if card && p.local_ai[0] == 0.0 {
            // `:40690-40699` — the 12-dust stick-entry ring (draws kept).
            for _ in 0..12 {
                let _ = rng.next_float(); // scale
                let _ = rng.next_float(); // velocity magnitude
            }
        }
        // `:40701-40709` — the age + the 30-tick HitEffect pulse flag (the
        // pulse body is a visual skip; the card never pulses).
        p.local_ai[0] += 1.0;
        let _flag2 = p.local_ai[0] % 30.0 == 0.0 && !card;
        let num12 = p.ai[1] as i32;
        let mut kill = false;
        if card && num12 == -1 {
            // `:40714-40752` — the tile-stuck scan: a solid (non-platform)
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
                    // `:40728` — `nactive()`: active and not in the framed-off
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
                // `:40763-40764` — the pin: `Center = npc.Center - vel * 2`.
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
                // `:40776-40786` — the return transition: velocity zero,
                // ai[0]=2, the local-immunity reset + the inline Damage().
                p.vel = Vec2::ZERO;
                p.ai[0] = 2.0;
                inline_damage = true; // the dispatch resets immunity + walks
            } else {
                p.kill_time_left = p.time_left;
                p.active = false;
                p.time_left = 0;
                return false;
            }
        }
        if !kill && p.kind == TENTACLE_SPIKE {
            // `:40792-40808` — the every-other-tick blood pulse (the dust
            // body skips; the NextFloatDirection draw stays) + the rotation
            // latch. The C# gate is `num12 > 0` (index 0 draws nothing).
            if num12 > 0
                && (num12 as usize) < npcs.len()
                && p.time_left % 2 == 0
            {
                let _ = nfd(rng); // the velocity jitter X
            }
            if p.local_ai[1] == 0.0 {
                p.local_ai[1] = 1.0;
                p.rot = p.vel.y.atan2(p.vel.x) + std::f32::consts::FRAC_PI_2;
            }
        }
        if !kill && p.kind == BLOOD_BUTCHERER {
            // `:40810-40847` — the every-other-tick gore pulse + the latch's
            // 10-dust ring. Draw order: the RotatedByRandom pair, the two
            // NextFloatDirection spins, the Next(3) clone gate (on 0: one
            // more RotatedByRandom pair), then the ring's 10 unit draws.
            if num12 > 0
                && (num12 as usize) < npcs.len()
                && p.time_left % 2 == 0
            {
                let _ = rbr_draws(rng, 0.19634954631328583);
                let _ = nfd(rng); // the first clone's spin
                let _ = nfd(rng); // the second clone's spin
                if rng.next_range(0, 3) == 0 {
                    let _ = rbr_draws(rng, 0.39269909262657166);
                }
            }
            if p.local_ai[1] == 0.0 {
                p.local_ai[1] = 1.0;
                p.rot = p.vel.y.atan2(p.vel.x) + std::f32::consts::FRAC_PI_2;
                for _ in 0..10 {
                    let _ = rng.next_float(); // NextVector2CircularEdge unit
                }
            }
        }
        let _ = center; // the dust anchors feed only skipped bodies
    }
    if p.ai[0] == 2.0 {
        // `:40849-40889` — the card's return-to-owner state (1024 only).
        if card {
            card_frame_machine(p);
        }
        p.tile_collide = false;
        let Some(pl) = owner else {
            // `!player.active` — the inactive player kills the card. The
            // transition's inline Damage() already ran in C# order
            // (`:40784` precedes this block), so the request survives.
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            return inline_damage;
        };
        let proj_rect = tr_core::whip::Rect::new(
            p.pos.x as i32, p.pos.y as i32, p.w as i32, p.h as i32,
        );
        if pl.dead || pl.hitbox.intersects(proj_rect) {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            return inline_damage;
        }
        let dir = (pl.center - Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5))
            .normalize_or_zero();
        p.vel = dir * 16.0;
        // `:40869-40874` — the rotation (+π/2 then the card's −π/2).
        p.rot = p.vel.y.atan2(p.vel.x);
        if card && p.local_ai[1] == 0.0 {
            // `:41555-41565` - the return-latch six-dust fan: per dust the
            // scale argument's NextFloat (`0.8 + NextFloat * 1.7`), the
            // velocity's NextFloat (`-1 + NextFloat * 2`) then
            // NextVector2Circular(1,1)'s unit + radius (two more).
            p.local_ai[1] += 1.0;
            for _ in 0..6 {
                let _ = rng.next_float(); // the scale argument
                let _ = rng.next_float(); // the −1..1 spread
                let _ = rng.next_float(); // the circular unit
                let _ = rng.next_float(); // the circular radius
            }
        }
    }
    // `:40890-40897` — the 614/636 light casts: SKIPPED (no light layer).
    // `AI_113_UpdateDrawLayer` (`:40901-40919`): draw-only, the F3 skip.
    // Movement: the kill-on-tile stand-in; the card sticks to tiles instead
    // (`HandleMovement`'s 1024 arm `:18287-18302`).
    if card && p.tile_collide && p.ai[0] < 2.0 {
        // `GetCollisionParams` (`:19962-19966`): the card's collision box is
        // 4×4 centred (`Center - (4,4) * 0.5`).
        let (cw, ch) = (4.0f32, 4.0f32);
        let ox = p.pos.x + p.w * 0.5 - cw * 0.5;
        let oy = p.pos.y + p.h * 0.5 - ch * 0.5;
        let nx = ox + p.vel.x;
        let ny = oy + p.vel.y;
        let hit = crate::player::collides_rect(world, nx, oy, cw, ch)
            || crate::player::collides_rect(world, ox, ny, cw, ch);
        if hit {
            if p.ai[0] == 0.0 {
                // `:18291-18293` — HitTiles (skip) + the Item10 cue.
                p.wants_sound = Some((2, 10, p.pos.x, p.pos.y, 0.0, 1.0));
            }
            // `:18295-18301` — the tile pin: ai[0]=1, ai[1]=-1, the velocity
            // collapses to its unit heading. The stand-in does not integrate
            // the post-collision step (the kill_step convention, ANALYSIS).
            p.ai[0] = 1.0;
            p.ai[1] = -1.0;
            p.vel = p.vel.normalize_or_zero();
            return inline_damage;
        }
        // No contact: integrate the full step (the collision box is centred,
        // so the slot moves by the same velocity).
        p.pos += p.vel;
        return inline_damage;
    }
    kill_step(p, world);
    inline_damage
}

/// `AI()`'s aiStyle-36 arm (`Projectile.cs:27292-27471`) for the bees
/// (181/566). `npcs` feeds the homing scan. Zero RNG (the arm's only rand
/// riders are the 307/316 dust, other kinds).
pub(crate) fn bee_step(p: &mut Projectile, world: &World, npcs: &[Npc]) {
    // `:27294-27297` — a bee drowns on contact with water (not honey or
    // shimmer); the 307/316 siblings are the other aiStyle-36 kinds.
    if p.kind != 307 && p.wet && !p.honey_wet && !p.shimmer_wet {
        p.kill_now();
        return;
    }
    // `:27298-27309` — the alpha fade-in: `alpha>0` → `alpha-=50`, else
    // `extraUpdates=0`; clamp 0.
    if p.alpha > 0 {
        p.alpha -= 50;
    } else {
        p.extra_updates = 0;
    }
    if p.alpha < 0 {
        p.alpha = 0;
    }
    // `:27334-27366` — the non-307 branch (181/566 are not 307/316): the
    // sprite direction off the velocity sign, `rotation = velocity.X * 0.1`,
    // the 3-tick frame flutter wrapping at 3.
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
    // `:27367-27391` — the homing scan: `ai[0]++`, pin at 30, then the
    // closest chaseable NPC within 800 Manhattan with a clear line.
    let mut tx = p.pos.x;
    let mut ty = p.pos.y;
    let mut best = 100000.0f32;
    let mut found = false;
    p.ai[0] += 1.0;
    if p.ai[0] > 30.0 {
        p.ai[0] = 30.0;
        let cx = p.pos.x + p.w * 0.5;
        let cy = p.pos.y + p.h * 0.5;
        for n in npcs {
            // `CanBeChasedBy(this) && (!npc.wet || npc.type==370 || this.type==307)`
            // (`:27377`) — the bees are not 307, so a wet NPC is refused
            // UNLESS it is Duke Fishron (370), which the bees may chase while
            // wet (the port's `Npc.wet` carries the flag, `NpcKind::DukeFishron`
            // the type).
            if !chaseable(n) || (n.wet && n.kind != crate::npc::NpcKind::DukeFishron) {
                continue;
            }
            let (nw, nh) = n.size();
            let (nx, ny) = (n.x + nw * 0.5, n.y + nh * 0.5);
            let d = (cx - nx).abs() + (cy - ny).abs();
            if d < 800.0 && d < best && can_hit(world, p.pos.x, p.pos.y, p.w, p.h, n.x, n.y, nw, nh) {
                best = d;
                tx = nx;
                ty = ny;
                found = true;
            }
        }
    }
    // `:27392-27396` — no target: aim 100 velocity-steps ahead.
    if !found {
        tx = p.pos.x + p.w * 0.5 + p.vel.x * 100.0;
        ty = p.pos.y + p.h * 0.5 + p.vel.y * 100.0;
    }
    // `:27401-27430` — the per-kind speed/accel: the bee 6/0.1, the giant bee
    // 6.8/0.14 (`:27426-27430`); 189/307/316 are other kinds.
    let (speed, accel) = if p.kind == GIANT_BEE { (6.8, 0.14) } else { (6.0, 0.1) };
    // `:27431-27438` — the aim vector normalized to `speed`.
    let cx = p.pos.x + p.w * 0.5;
    let cy = p.pos.y + p.h * 0.5;
    let mut dx = tx - cx;
    let mut dy = ty - cy;
    let len = (dx * dx + dy * dy).sqrt();
    let scale = speed / len;
    dx *= scale;
    dy *= scale;
    // `:27439-27470` — the per-axis accel steering with the crossing boost.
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
    // Movement: the kill-on-tile default arm (no aiStyle-36 movement arm).
    kill_step(p, world);
}

/// `StatusNPC`'s thrown-consumable debuffs, called on a landed hit
/// (`Projectile.cs:13580`). The explicit rolls stay in C# order on the pass's
/// stream. The bone javelin's Daybroken is gated on `ai[1] == npc_idx` (the
/// stick pin, `:11335`) — the pool sets the pin BEFORE this call (the
/// `:13210-13217` stick runs ahead of `StatusNPC`).
pub(crate) fn thrown_on_hit(p: &Projectile, npc: &mut Npc, npc_idx: u16, rng: &mut dyn DropRng) {
    // `:11251-11253` - the Ale (669): 1/20 Confused (31) for `60 * Next(2,6)`
    // ticks (W4-d7 F4). The `Next(20)` gate draws FIRST; the duration draw
    // only on a hit.
    if p.kind == ALE && rng.next_range(0, 20) == 0 {
        npc.buffs.add_buff(31, 60 * rng.next_range(2, 6));
    }
    // `:11628-11634` — the poisoned knife (54): 1/2 Poisoned 600.
    if p.kind == POISONED_KNIFE && rng.next_range(0, 2) == 0 {
        npc.buffs.add_buff(20, 600);
    }
    // `:11506-11509` — the molotov (399) + the greek fires (400-402):
    // OnFire `60 * Next(3,7)`.
    if matches!(p.kind, MOLOTOV_COCKTAIL | MOLOTOV_FIRE_1 | MOLOTOV_FIRE_2 | MOLOTOV_FIRE_3) {
        npc.buffs.add_buff(24, 60 * rng.next_range(3, 7));
    }
    // `:11335-11338` — the bone javelin (598): Daybroken 900 when pinned to
    // this NPC (`ai[1] == i`).
    if p.kind == BONE_JAVELIN && p.ai[1] == npc_idx as f32 {
        npc.buffs.add_buff(169, 900);
    }
    // W4-d12 F1 — the rest of the 113 census' pin-gated debuffs, in the C#
    // StatusNPC order: the Daybreak's Daybreak 300 (`:11339-11342`), the
    // Tentacle Spike's TentacleSpike 540 (`:11343-11346`), the Blood
    // Butcherer's BloodButcherer 540 (`:11347-11350`), the Stardust Cell's
    // StardustMinionBleed 900 (`:11375-11378`). All unconditional (no roll).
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

/// `StatusPlayer`'s Ale arm (`Projectile.cs:11738-11741` / `:12088-12091`,
/// W4-d7 F4): the 669's player-contact hit rolls 1/20 Confused (31) for
/// `60 * Next(2,6)` ticks — the `Next(20)` gate draws FIRST, the duration only
/// on a hit. Wired at `ProjectilePool::damage_player` on the landed EVP hit
/// (`Projectile.cs:14872-14874`: `Hurt(..) > 0 && !dead` → `StatusPlayer`).
pub(crate) fn ale_status_player(p: &Projectile, player: &mut crate::player::Player, rng: &mut dyn DropRng) {
    if p.kind == ALE && rng.next_range(0, 20) == 0 {
        player.buffs.add_buff(31, 60 * rng.next_range(2, 6));
    }
}

/// The water bottles' splash conversion — `Kill()`'s `:77629-77645` arm:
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
    // `:77631-77632` — the centre tile (`(position + width/2) / 16`).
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
        // `:77635` — `WorldGen.Convert(i2, j, 2, 4)`: the C3 walk + cell.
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
pub(crate) fn beenade_death_no_gores(
    p: &Projectile,
    strong_bees: bool,
    rng: &mut dyn DropRng,
) -> Vec<BeeSpawn> {
    let mut out = Vec::new();
    // `:76455-76462` — the owner-gated bee burst. The pool only dispatches
    // locally-owned slots, so the gate folds true (the saucer precedent).
    // `:76457` — `num832 = Next(15,25)`.
    let count = rng.next_range(15, 25);
    for _ in 0..count {
        // `:76460` — SpeedX then SpeedY: `Next(-35,36) * 0.02` each.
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

/// `Kill()`'s molotov arm (`Projectile.cs:73921-73951`): the six greek fires.
/// The dust bodies are skipped (their `Dust.NewDust` internal rolls go with
/// the dust pool); the owner-gated fire loop's explicit draws stay. Per fire
/// (`:73946-73948`): the X offset `(-velocity.X) * Next(20,50) * 0.01 +
/// Next(-20,21) * 0.4`, the Y offset `(-|velocity.Y|) * Next(30,50) * 0.01 +
/// Next(-20,5) * 0.4`, the spawn at `Center + (offX, offY)` with velocity
/// `(offX, offY)`, type `400 + Next(3)`, damage `(int)(damage * 0.5)`, kb 0.
pub(crate) fn molotov_death(p: &Projectile, rng: &mut dyn DropRng) -> Vec<FireSpawn> {
    let mut out = Vec::new();
    let cx = p.pos.x + p.w * 0.5;
    let cy = p.pos.y + p.h * 0.5;
    // `:73942-73950` — the owner-gated six-fire loop (folds true, the pool
    // dispatches locally-owned slots).
    for _ in 0..6 {
        // `:73946` — the X offset: two draws, `Next(20,50)` then `Next(-20,21)`.
        let off_x = (-p.vel.x) * rng.next_range(20, 50) as f32 * 0.01
            + rng.next_range(-20, 21) as f32 * 0.4;
        // `:73947` — the Y offset: `Next(30,50)` then `Next(-20,5)`.
        let off_y = (-p.vel.y.abs()) * rng.next_range(30, 50) as f32 * 0.01
            + rng.next_range(-20, 5) as f32 * 0.4;
        // `:73948` — the fire type `400 + Next(3)` (the THIRD draw of the row).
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
/// at the spear's centre (`Projectile.cs:72143`), damage carried, kb 10,
/// `ai1 = 0.85 + NextFloat * 1.15` (the explosion's scale seed).
pub(crate) struct DaybreakBlast {
    pub x: f32,
    pub y: f32,
    pub damage: i32,
    pub ai1: f32,
}

/// W4-d12 F1 — the target-sticker census' `Kill()` arms, in C# body order:
/// the Daybreak's 953 spawn (`Projectile.cs:73408-73430`), the Stardust
/// Cell shot's 10-dust puff (`:72146-72154`, ZERO explicit draws), the
/// Tentacle Spike's 6-dust trail (`:73996-74010`, ZERO explicit draws) and
/// the Killing Deck card's Item8 + 12-dust ring (`:74817-74829`).
/// `local` is the C#'s `Main.myPlayer == this.owner` spawn gate (`:73426`).
/// Returns the 953 spawn request (the pool resolves it) and parks the
/// card's Item8 cue on `wants_sound`. The 636 dust census — 2 trail points
/// (`oldPos[0]`/`oldPos[3]`, `:73411`) × 5 dust, each a `SelectRandom`
/// `Next(3)` type pick + a `NextFloat` scale bump (`:73417-73423`) — is owned
/// by the death-dust lane's `636` arm (`projectile_death_dust.rs`, bodies +
/// draws on the same `UpdateProjectiles` stream); this hook keeps only the
/// spawn's `NextFloat` scale seed INSIDE the owner gate (`:73428`).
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
            // `:72148-72153` — 10× dust-229: the NewDust internal rolls go
            // with the dust layer (the module contract). ZERO draws.
            None
        }
        TENTACLE_SPIKE => {
            // `:73998-74009` — 6× dust-4: same skip. ZERO draws.
            None
        }
        DEAD_CELLS_KILLING_DECK_CARD => {
            // `:74819` — the Item8 cue (the pool drains `wants_sound`).
            p.wants_sound = Some((2, 8, p.pos.x, p.pos.y, 0.0, 1.0));
            // `:74820-74827` — the 12-dust ring: per dust the scale
            // argument's NextFloat + the velocity magnitude's NextFloat.
            for _ in 0..12 {
                let _ = rng.next_float();
                let _ = rng.next_float();
            }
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
    /// (`Projectile.cs:30172-30188`).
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
    /// (`Projectile.cs:30223-30234`).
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

    /// The bone javelin's flying arc falls FROM age 45 (`Projectile.cs:40618`
    /// `if (this.ai[1] >= (float)num4)` with `num4 = 45`): `ai[1]++` runs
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
    /// (`Projectile.cs:40753`).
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
        bee_step(&mut p, &w, &[n]);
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

    /// The molotov's OnFire `60 * Next(3,7)` (`Projectile.cs:11508`).
    #[test]
    fn s1_p_i28_molotov_onfire_roll() {
        let p = proj(MOLOTOV_COCKTAIL);
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
        let mut rng = ScriptRng::with_rolls(&[5]);
        thrown_on_hit(&p, &mut n, 0, &mut rng);
        assert_eq!(rng.draws, vec![(3, 7)]);
        assert!(n.buffs.find_buff_index(24).is_some(), "OnFire applied");
    }

    /// The bone javelin's Daybroken gates on the stick pin
    /// (`Projectile.cs:11335`).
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
    /// (`Projectile.cs:73946-73948`), six fires.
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
    /// The Ale (669) `flag35` branch (`Projectile.cs:30209-30220`) spawns two
    /// dusts × (offset NextFloat + 6 NewDust internals + scale NextFloat +
    /// colour Next(2)) = **18** draws; the cocktail (399) `flag34` branch
    /// (`:30191-30207`) spawns ONE type-6 dust = 6 internals + the type-6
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
    /// only on a hit (`Projectile.cs:11251-11253`).
    #[test]
    fn w4_d7_f4_ale_confused_roll() {
        let p = proj(ALE);
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
        // gate 0 → Confused, duration Next(2,6)=3 → 180 ticks.
        let mut rng = ScriptRng::with_rolls(&[0, 3]);
        thrown_on_hit(&p, &mut n, 0, &mut rng);
        assert_eq!(rng.draws, vec![(0, 20), (2, 6)]);
        assert!(n.buffs.find_buff_index(31).is_some(), "gate 0 applies Confused");
        // gate 1 → no Confused, no duration draw.
        let mut n2 = Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
        let mut rng2 = ScriptRng::with_rolls(&[1]);
        thrown_on_hit(&p, &mut n2, 0, &mut rng2);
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

    /// The Daybreak's softer fall (`:40622-40628`): 0.995 / 0.15 FROM age 45,
    /// and the 614 alpha fade reads 63 (`:40565-40567`).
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
        assert!((p.vel.y - 0.15).abs() < 1e-6, "the 636 adds 0.15 (:40626)");
        assert!((p.vel.x - 9.95).abs() < 1e-6, "the 636 decays 0.995 (:40625)");
        assert_eq!(p.alpha, 0, "the 636 fades 25/tick, clamped at 0");
        assert_eq!(rng.floats + rng.doubles + rng.ints, 0, "the 636 draws ZERO");
        let mut c = proj(crate::projectile::STARDUST_CELL_MINION_SHOT);
        c.pos = Vec2::new(500.0, 500.0);
        c.ai[1] = 0.0;
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, 600.0, 500.0, 0, 0.0);
        n.hp = 100;
        n.max_hp = 100;
        target_sticker_step(&mut c, &w, std::slice::from_ref(&n), &mut rng, None);
        assert_eq!(c.alpha, 255 - 63, "the 614 fades 63 (:40566)");
        // The chase lerp: (0*4 + normalize(delta)*14)/5 → length 2.8.
        assert!((c.vel.length() - 2.8).abs() < 1e-4, "the 14-speed /5 lerp (:40600-40606)");
        assert!(c.vel.x > 0.0, "the target is to the +X side");
        assert_eq!(c.ai[1], 0.0, "the chase branch does NOT age ai[1]");
    }

    /// The 614 chase kills on a dead/invalid target (`:40594-40597`).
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
    /// (`Projectile.cs:40594` `int num2 = (int)this.ai[1]`). The DOC-SWEEP
    /// item-1 fix seats the Cell fire's target in ai1 (`:66088` ai0=0/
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
        p.ai[0] = 0.0; // the fire passes ai0 = 0 (:66088)
        p.ai[1] = 1.0; // the target index rides ai1 (:66088)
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

    /// The stick lifetimes (`:40673-40689`): the Daybreak 5·MaxUpdates = 10 s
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
        assert!(!day.active, "600 >= 5 * 2 * 60 (:40674-40677)");
        let mut spike = proj(crate::projectile::TENTACLE_SPIKE);
        spike.active = true;
        spike.ai[0] = 1.0;
        spike.ai[1] = 0.0;
        spike.local_ai[0] = 538.0;
        target_sticker_step(&mut spike, &w, std::slice::from_ref(&n), &mut rng, None);
        assert!(spike.active, "539 < 540");
        target_sticker_step(&mut spike, &w, std::slice::from_ref(&n), &mut rng, None);
        assert!(!spike.active, "540 >= 9 * 1 * 60 (:40678-40685)");
    }

    /// The card's flight tick-1 census (`:40632-40644`): one Next(projFrames)
    /// frame roll + 6 dust × 2 NextFloat = 12 floats; the Y clamp at 12; the
    /// stick-entry ring adds 12 × 2 = 24 floats (`:40690-40699`).
    #[test]
    fn w4_d12_f1_card_flight_and_stick_entry_census() {
        let w = empty_world();
        let mut rng = census();
        let mut p = proj(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD);
        p.active = true;
        p.pos = Vec2::new(500.0, 500.0);
        p.vel = Vec2::new(3.0, 20.0);
        target_sticker_step(&mut p, &w, &[], &mut rng, None);
        assert_eq!(p.vel.y, 12.0, "the Y clamp (:40632-40635)");
        assert_eq!(rng.ints, 1, "the frame roll Next(8)");
        assert_eq!(p.frame, 7, "max-1 scripted roll");
        assert_eq!(rng.floats, 12, "6 dust × (scale + velocity)");
        assert_eq!(rng.doubles, 0);
        // The stick entry (pinned to a tile, ai[1] = -1).
        p.ai[0] = 1.0;
        p.ai[1] = -1.0;
        p.local_ai[0] = 0.0;
        let mut rng2 = census();
        target_sticker_step(&mut p, &w, &[], &mut rng2, None);
        assert_eq!(rng2.floats, 24, "the 12-dust ring (:40690-40699)");
        assert_eq!(rng2.ints, 0);
    }

    /// The card's tile-stuck → return transition (`:40776-40786`): no solid
    /// tile in the ±7 scan → ai[0]=2, velocity zero, the inline Damage()
    /// request; the return state flies at the owner at 16 (`:40866`).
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
        assert!(dmg, "the transition arms the inline Damage() (:40784)");
        assert_eq!(p.ai[0], 2.0, "the return state");
        // The return block ran the same call: velocity aims at the owner.
        assert!((p.vel.length() - 16.0).abs() < 1e-4, "the 16-speed return");
        assert!(p.vel.y < 0.0, "the owner is above");
        assert_eq!(p.local_ai[1], 1.0, "the return latch fired");
        assert_eq!(rng.floats, 24 + 24, "the stick ring + the 6×4 latch fan");
        // A dead owner kills the returning card (`:40858-40862`).
        let dead_owner = StickerOwner {
            center: Vec2::new(508.0, 400.0),
            dead: true,
            hitbox: tr_core::whip::Rect::new(498, 379, 20, 42),
        };
        target_sticker_step(&mut p, &w, &[], &mut rng, Some(dead_owner));
        assert!(!p.active, "the dead owner kills the card");
    }

    /// The 975 pulse census (`:40810-40847`): the every-other-tick pulse is
    /// one RotatedByRandom pair (2 doubles) + 2 NextFloatDirection (2
    /// doubles) + the Next(3) clone gate; on 0 one more pair (2 doubles).
    /// The latch adds 10 CircularEdge unit floats.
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
        let mut rng = ScriptRng::with_rolls(&[1]); // the clone gate rolls 1 (no clone)
        target_sticker_step(&mut p, &w, &[n.clone(), n], &mut rng, None);
        assert_eq!(rng.draws, vec![(0, 3)], "only the clone gate is an int");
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
        let mut rng2 = ScriptRng::with_rolls(&[]);
        target_sticker_step(&mut p2, &w, &[n2.clone(), n2], &mut rng2, None);
        assert!(rng2.draws.is_empty(), "odd timeLeft: no pulse, no gate");
        assert!((p2.rot - std::f32::consts::FRAC_PI_2).abs() < 1e-5, "the latch rotation");
    }

    /// The F1 census' pin-gated debuffs (`:11339-11350`, `:11375-11378`):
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

    /// W4-d12 F1 — the card's Kill census (`:74817-74829`): the Item8 cue +
    /// 12×2 NextFloat; the 614/971 puffs draw ZERO.
    #[test]
    fn w4_d12_f1_card_and_puff_death_censuses() {
        let mut p = proj(crate::projectile::DEAD_CELLS_KILLING_DECK_CARD);
        p.pos = Vec2::new(500.0, 300.0);
        let mut rng = census();
        assert!(sticker_death(&mut p, true, &mut rng).is_none());
        assert_eq!(rng.floats, 24, "the 12-dust ring × 2");
        assert_eq!(p.wants_sound, Some((2, 8, 500.0, 300.0, 0.0, 1.0)), "the Item8 cue");
        for kind in [crate::projectile::STARDUST_CELL_MINION_SHOT, crate::projectile::TENTACLE_SPIKE] {
            let mut q = proj(kind);
            let mut r = census();
            assert!(sticker_death(&mut q, true, &mut r).is_none());
            assert_eq!(r.ints + r.floats + r.doubles, 0, "kind {kind}: zero draws");
        }
    }

    /// W4-d12 F1 — the spawn-time rotation latch (`FinalizeProjectile`
    /// `:22049-22056`): a fresh sticker reads velocity-heading + π/2 (the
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
                assert_eq!(p.ai[1], steps, "kind {kind}: the arm ran (:40612)");
            } else {
                assert!(!p.active, "the 614 chase kills on the empty NPC list");
            }
            pool.kill(slot);
        }
    }
}
