//! AI_026 slice A (S1-D-4b-10) — the 14 early-return flyer pets of the
//! aiStyle-26 mega-family (`Projectile.cs:59077-66045`, 6 969 lines over
//! 68 types).
//!
//! # The slice boundary
//!
//! `AI_026`'s head (`:59077-60095`) runs the owner-inactive kill
//! (`:59079-59083`), the per-type pet keep-alive blocks (death clears the
//! player flag, a live flag pins `timeLeft = 2`), the `flag11`
//! (`ai[0] == -1 || -2`, `:59175`) pin (`:59919-59922`) and the head
//! direction flags `flag2`/`flag3` (`:59984-60002`). Then five flight arms return early:
//!
//! * the 175 BabyEater (`:60096-60222`),
//! * the 197 BabySkeletronHead (`:60223-60389`),
//! * the ten-type flyer group 198/380/774/815/817/886/892/894/901/1046
//!   (`:60390-60765`),
//! * the 211 Wisp (`:60766-60932`),
//! * the 199 TikiSpirit (`:60933-61079`).
//!
//! Every one of the 14 returns before the idle/walk/jump/attack machine
//! (`:61080+`), so slice A needs none of it — and the head's `flag2`/
//! `flag3`/`flag9` (petting) / `flag12`/`flag13` direction forcing are
//! consumed only by that machine: they have **no observable effect** on
//! these types and are not ported (the `flag11` pin IS observable — it
//! writes `timeLeft`). Everything else in `AI_026` (the ground pets, the
//! pygmies/spiders, the Pal summons, the 266 slime minion's hop machine)
//! is slice B (`task/S1-D-4b-11-melee-b`) — the two slices are disjoint by
//! construction.
//!
//! # RNG order (the golden rule)
//!
//! Per tick, in the C#'s evaluation order:
//!
//! * flyer group except 892/894: `Next(-10, 21)` for the Y jitter, THEN
//!   the X jitter (`:60428-60429`), before the `60 * -direction` / `-60`
//!   offsets;
//! * 197: `localAI[0] += Next(10)` (`:60339`) every tick, after the
//!   steering, before the spin/ease branch;
//! * teleports (175 `:60154`, 197 `:60289`, flyer group `:60620`, 199
//!   `:60977`): 12 dusts × (`NextFloat` for SpeedX, then `NextFloat` for
//!   SpeedY — the named arguments evaluate left-to-right) followed by the
//!   `Dust.NewDust(position, width, height, type, speedX, speedY)` call
//!   (`:60159-60161` etc.), ported through the shared pooled
//!   `crate::projectile_dust::ProjDust::new_dust` (`tr_core::particles::
//!   DustPool::new_dust`, `Dust.cs:76-263`): the off-screen cull
//!   (`Dust.cs:102-108`) returns 6000 before any internal draw, the
//!   pool-pressure bands (`:121-155`) may roll/refuse, and a placed body
//!   pays the six internals (`Dust.cs:177-180,182,197`). A >2000-px
//!   teleport spawns at the pet's old position, so in the normal
//!   off-screen case each dust spends only the 2 `NextFloat` draws
//!   (24 per teleport); a visible dust spends 8 (2 floats + 6 ints).
//! * The wisp's flight dust (`:60848`, two `Dust.NewDust(new Vector2(
//!   position.X + 3, position.Y + 4), 14, 14, 156)` with default speeds)
//!   likewise rides the pooled `new_dust` gate (cull/pressure/internals) —
//!   the returned slot gets `velocity *= 0.2`, `noGravity`, `scale = 1.25`
//!   (`:60849-60851`).
//! * No head rand fires for these types (the pygmy `Next(2, 10)`
//!   `:59894` is slice B).
//!
//! # Documented stand-ins
//!
//! * `Collision.SolidCollision` → [`crate::projectile::box_solid`] (the
//!   5-point approximation, ANALYSIS-documented since M4-PROJ-8).
//! * `Main.myPlayer == owner → netUpdate = true` → no-op (single-player
//!   port, the pool's standing convention).
//! * `base.wet` → the slot's `p.wet_latch` for the 774/1046 frame offsets
//!   (`:60708`/`:60726`): the lagged wet value the C# AI reads (the
//!   previous tick's post-AI `WetCollision` probe, latched at the tail of
//!   `ai026_a_tick`, the A04-0145 `wet_latch` pattern). The fused
//!   `UpdatePosition` integrate reads the FRESH post-AI probe
//!   (`projectile_wet::fresh_wet`, A04-0082; `:16807` → `:20460`).
//! * `Player.mount.Active && mount.CanFly` → `mount.is_active() &&
//!   mount.can_fly()` (the port's `CanFly(player)` overload folds to the
//!   table check, `mount.rs:2450`).
//! * A04-0026: the pet keep-alive flags' grant/clear store is
//!   `Player.pet_flags[kind]` — the buff pass grants it (`buff_effects_accessory`
//!   `PET_BUFF_ARMS`, `buff_frame_wiring` `apply_status_slot`) and the
//!   keep-alive below clears/pins on it (the C# per-type bools are not the
//!   port's live store).

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::player::Player;
use crate::projectile::{
    BABY_EATER, BABY_HORNET, BABY_SKELETRON_HEAD, DD2_BETSY_PET, DUKE_FISHRON_PET,
    GLITTERY_BUTTERFLY, LIL_HARPY, MOON_LORD_PET, PUFFERFISH, Projectile, QUEEN_BEE_PET,
    SHARK_PUP, TIKI_SPIRIT, WISP, ZEPHYR_FISH, box_solid, proj_frames,
};

/// The slice-A type set — the 14 early-return flyers. The dispatch gate
/// (`projectile.rs`'s `26 =>` arm) routes ONLY these; every other
/// aiStyle-26 kind (the 266 slime minion today, slice B's types tomorrow)
/// keeps the pre-existing no-arm fall-through, byte-identical.
pub(crate) const AI_026_A_KINDS: [u16; 14] = [
    BABY_EATER,
    BABY_SKELETRON_HEAD,
    BABY_HORNET,
    TIKI_SPIRIT,
    WISP,
    ZEPHYR_FISH,
    SHARK_PUP,
    LIL_HARPY,
    GLITTERY_BUTTERFLY,
    QUEEN_BEE_PET,
    DUKE_FISHRON_PET,
    MOON_LORD_PET,
    DD2_BETSY_PET,
    PUFFERFISH,
];

/// The owner reads the five arms share — a snapshot of
/// `Main.player[this.owner]` taken once per tick (the C# re-reads the
/// fields, but nothing in the slice writes them mid-arm except the
/// keep-alive flag clear, which no arm reads back).
struct OwnerView {
    center: Vec2,
    /// `position.Y + height` — the grounded-reset bottom comparison.
    bottom: f32,
    vel: Vec2,
    /// `Player.direction` (the port's `facing`).
    dir: f32,
    /// `Player.miscCounter` — the 774/1046 sine hover phase.
    misc_counter: u32,
    gfx_off_y: f32,
    control_left: bool,
    control_right: bool,
    control_up: bool,
    control_down: bool,
    /// `mount.Active && mount.CanFly(player)` — the wisp's flight-exit
    /// alternative (`:60805`).
    mount_flying: bool,
}

impl OwnerView {
    fn capture(p: &Player) -> Self {
        let (cx, cy) = p.center();
        Self {
            center: Vec2::new(cx, cy),
            bottom: p.y + p.height,
            vel: Vec2::new(p.vx, p.vy),
            dir: p.facing as f32,
            misc_counter: p.misc_counter,
            gfx_off_y: p.gfx_off_y,
            control_left: p.control_left,
            control_right: p.control_right,
            control_up: p.control_up, // `p.controlUp` (`Projectile.cs:60788`); the port's live `Player.control_up` is fed by `Action::Up` (`player.rs:12720`), distinct from `control_jump`
            control_down: p.control_down,
            mount_flying: p.mount.is_active() && p.mount.can_fly(),
        }
    }
}

/// The dispatch seam: `AI()`'s `else if (this.aiStyle == 26) this.AI_026();`
/// (`Projectile.cs:26703-26706`), gated to the slice-A kinds. Returns
/// `false` for every other kind — the caller keeps its `_ => {}`
/// fall-through, so non-slice routing is byte-identical.
///
/// On a slice-A tick this runs the observable head (the owner-inactive
/// kill, the keep-alive pin, the `flag11` pin), the type's flight arm,
/// and `UpdatePosition`'s integrate (`:20460-20467` — the aiStyle-26 kinds
/// are not in the skip list and the arms set `tileCollide = false`, so
/// `HandleMovement`'s collision half never runs and the wet branch keeps
/// the `:16775` pre-AI `wetVelocity` capture).
pub(crate) fn ai026_a_tick(
    p: &mut Projectile,
    world: &World,
    player: Option<&mut Player>,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) -> bool {
    if !AI_026_A_KINDS.contains(&p.kind) {
        return false;
    }
    // `:59079-59083` — `if (!Main.player[this.owner].active) { this.active
    // = false; return; }`. The port's `None` player is the unresolved /
    // inactive owner (the `ai_hook` dead-owner precedent).
    let Some(player) = player else {
        p.active = false;
        return true;
    };
    keep_alive(p, player);
    // `:59175` + `:59919-59922` — `flag11 = ai[0] == -1 || -2` pins
    // `timeLeft = 2` (the despawn request the buff pass writes).
    if p.ai[0] == -1.0 || p.ai[0] == -2.0 {
        p.time_left = 2;
    }
    // The head's `flag2`/`flag3` direction band (`:59984-60002`, num = 85
    // for every slice-A type — none of the `num` overrides `:59095-59174`
    // matches) and the `flag12`/`flag13` forcing (`:59992-60002`) feed
    // only the idle machine the 14 types never reach — not ported.
    // `:16775` — `Vector2 wetVelocity = velocity;` is captured BEFORE
    // `AI()` (`:16785`), so a wet slot integrates the PRE-AI velocity;
    // `UpdatePosition` reads it at `:20460-20462`. The arms below set
    // `tileCollide = false`, which closes `HandleMovement`'s `:17490`
    // block — the `:17626-17669` drag never rewrites the capture.
    let wet_capture = p.vel;
    let owner = OwnerView::capture(player);
    match p.kind {
        BABY_EATER => eater_arm(p, world, &owner, rng, dust, dust_ctx),
        BABY_SKELETRON_HEAD => skeletron_head_arm(p, world, &owner, rng, dust, dust_ctx),
        WISP => wisp_arm(p, world, &owner, rng, dust, dust_ctx),
        TIKI_SPIRIT => tiki_arm(p, world, &owner, rng, dust, dust_ctx),
        _ => flyer_group_arm(p, world, &owner, rng, dust, dust_ctx),
    }
    // A04-0145 / `:16807`: the C# wet machine probes `WetCollision` AFTER
    // `AI()` on this pre-movement box; the NEXT tick's AI reads (`:60708`
    // / `:60726`) see that value. The port's `wet_block` runs post-move
    // at the tick tail, so latch the post-AI probe here for next tick's AI
    // read (the p00472 `wet_latch` pattern).
    let wet_now = crate::projectile_wet::fresh_wet(p, world);
    p.wet_latch = wet_now;
    // `UpdatePosition` (`:19878` → `:20454-20467`): the `wet ? wetVelocity :
    // velocity` integrate rides every tick — the arms' early returns leave
    // `AI_026`, not `Update`, so the integration still runs (the tiki's
    // `frameCounter <= 6` return `:61033` included). A04-0082: the `wet`
    // gate is the FRESH post-AI probe (`:16807` → `:17025`), not the
    // tick-tail `p.wet` field. The wet branch integrates the `:16775`
    // pre-AI capture (every arm clears `tileCollide` — `:60099`/`:60226`/
    // `:60401`/`:60770`/`:60936` — so `HandleMovement`'s `:17626` drag
    // never rewrites wetVelocity); the dry branch integrates the post-AI
    // velocity (`:20466`).
    let wet_disp = if wet_now { wet_capture } else { p.vel };
    p.pos += wet_disp;
    true
}

/// The per-type pet keep-alive block — death clears the player flag, a
/// live flag pins `timeLeft = 2`. The C# clears the flag *first*, then a
/// second `if` re-reads it (`Projectile.cs:59259-59885`), so a flag
/// standing on the death tick is already false and does **not** pin.
/// A04-0026: the flags live in `Player::pet_flags`, indexed by the pet
/// projectile id (the buff pass grants `pet_flags[kind]`; the C# per-type
/// bools were never set in the port) — the slice-B shape
/// (`projectile_ai026_b.rs:180-188`).
fn keep_alive(p: &mut Projectile, player: &mut Player) {
    let idx = usize::from(p.kind);
    if player.dead {
        player.pet_flags[idx] = false;
    }
    // The flag is re-read *after* the death clear (the C# reads it in the
    // second `if`), so a standing flag on the death tick sees the cleared
    // value and does not pin.
    if player.pet_flags[idx] {
        p.time_left = 2;
    }
}

/// The grounded-reset shared by the 175/197/flyer-group/199 arms
/// (`:60112-60119`, `:60247-60254`, `:60470-60477`, `:60952-60959`):
/// close (`dist < range`), the owner stands (`velocity.Y == 0`), the
/// flyer's bottom is at or above the owner's bottom and its box is clear
/// of solids → `ai[0] = 0` and the upward velocity floors at -6.
fn grounded_reset(p: &mut Projectile, world: &World, owner: &OwnerView, dist: f32, range: f32) {
    if dist < range
        && owner.vel.y == 0.0
        && p.pos.y + p.h <= owner.bottom
        && !box_solid(world, p.pos, p.w, p.h)
    {
        p.ai[0] = 0.0;
        if p.vel.y < -6.0 {
            p.vel.y = -6.0;
        }
    }
}

/// The >2000-px teleport shared by the 175/197/flyer-group/199 arms
/// (`:60154-60171`, `:60289-60306`, `:60620-60649`, `:60977-60994`):
/// 12 dusts, each `Dust.NewDust(position, width, height, dust_type,
/// 1 - NextFloat() * 2, 1 - NextFloat() * 2)` (`:60157-60164`): the two
/// `NextFloat` draws in order (X then Y), then the shared `Dust.NewDust`
/// port (`tr_core::particles::DustPool::new_dust`, `Dust.cs:75-256`): the
/// off-screen cull (`Dust.cs:102-108`, margin `400*(1-dCount)`) refuses
/// before any internal draw, the pool-pressure bands (`:121-155`) may
/// roll/refuse, and a placed body pays the six internals
/// (`Dust.cs:177-180,182,197`) — 8 draws per visible dust, 2 per culled
/// one. The returned slot gets `noLightEmittance` / `noGravity`
/// (`:60162-60163`). Then `Center = player.Center`, `velocity = Zero`; the
/// `netUpdate` write is the single-player no-op.
fn teleport_to_owner(
    p: &mut Projectile,
    world: &World,
    owner: &OwnerView,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    dust_type: i32,
) {
    let width = p.w as i32;
    let height = p.h as i32;
    let mut d = crate::projectile_dust::ProjDust { pool: dust, ctx: dust_ctx, rng };
    for _ in 0..12 {
        let speed_x = 1.0 - d.rng.next_float() * 2.0;
        let speed_y = 1.0 - d.rng.next_float() * 2.0;
        let idx = d.new_dust(
            world,
            p.pos,
            width,
            height,
            dust_type,
            speed_x,
            speed_y,
            0,
            tr_core::particles::Color::default(),
            1.0,
        );
        if let Some(slot) = d.pool.slots_mut().get_mut(idx) {
            slot.no_light_emittance = true;
            slot.no_gravity = true;
        }
    }
    p.pos = owner.center - Vec2::new(p.w * 0.5, p.h * 0.5);
    p.vel = Vec2::ZERO;
}

/// The 175 BabyEater arm (`Projectile.cs:60096-60222`): speed 7, accel
/// 0.1 (0.01 inside 150 with the ±2 target clamp, 0.2 beyond 300), the
/// dominant-axis steering gate, `rotation = atan2(vy, vx) - 1.57`, the
/// 7-tick 2-frame cycle.
fn eater_arm(
    p: &mut Projectile,
    world: &World,
    owner: &OwnerView,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    let mut accel = 0.1f32; // num20
    p.tile_collide = false; // :60099
    let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5); // vector4
    let mut dx = owner.center.x - center.x; // num22
    let mut dy = owner.center.y - center.y; // num23
    let mut dist = (dx * dx + dy * dy).sqrt(); // num24
    let speed = 7.0f32; // num25
    let teleport = dist > 2000.0; // flag14
    grounded_reset(p, world, owner, dist, 300.0); // num21
    if dist < 150.0 {
        // `:60120-60143` — the close damp + the ±2 clamp.
        if p.vel.x.abs() > 2.0 || p.vel.y.abs() > 2.0 {
            p.vel *= 0.99;
        }
        accel = 0.01;
        dx = dx.clamp(-2.0, 2.0);
        dy = dy.clamp(-2.0, 2.0);
    } else {
        // `:60144-60153` — the far accel + the speed normalization.
        if dist > 300.0 {
            accel = 0.2;
        }
        let scale = speed / dist;
        dx *= scale;
        dy *= scale;
    }
    if teleport {
        teleport_to_owner(p, world, owner, rng, dust, dust_ctx, 17); // dust type 17 (:60156)
    }
    // `:60172-60209` — the dominant-axis gate. The `num20 == 0.05f`
    // disjunct is dead for this arm (accel ∈ {0.01, 0.1, 0.2}); both
    // branches' double-step fires only when accel > 0.05.
    if dx.abs() > dy.abs() {
        if p.vel.x < dx {
            p.vel.x += accel;
            if accel > 0.05 && p.vel.x < 0.0 {
                p.vel.x += accel;
            }
        }
        if p.vel.x > dx {
            p.vel.x -= accel;
            if accel > 0.05 && p.vel.x > 0.0 {
                p.vel.x -= accel;
            }
        }
    }
    if dx.abs() <= dy.abs() {
        if p.vel.y < dy {
            p.vel.y += accel;
            if accel > 0.05 && p.vel.y < 0.0 {
                p.vel.y += accel;
            }
        }
        if p.vel.y > dy {
            p.vel.y -= accel;
            if accel > 0.05 && p.vel.y > 0.0 {
                p.vel.y -= accel;
            }
        }
    }
    // `:60210-60220` — the rotation + the 2-frame cycle.
    p.rot = p.vel.y.atan2(p.vel.x) - 1.57;
    p.frame_counter += 1;
    if p.frame_counter > 6 {
        p.frame += 1;
        p.frame_counter = 0;
    }
    if p.frame > 1 {
        p.frame = 0;
    }
}

/// The 197 BabySkeletronHead arm (`Projectile.cs:60223-60389`): speed 3
/// (14 once `localAI[0] >= 10000`, latched at dist > 500), both-axis
/// steering, the `localAI[0] += Next(10)` accumulator with the
/// 0.25-rad/tick spin above 10000 (reset above 12000) and the
/// `vx * 0.1` rotation ease below, the ±6.28 wrap.
fn skeletron_head_arm(
    p: &mut Projectile,
    world: &World,
    owner: &OwnerView,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    let mut accel = 0.1f32; // num28
    p.tile_collide = false; // :60226
    let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5); // vector5
    let mut dx = owner.center.x - center.x; // num30
    let mut dy = owner.center.y - center.y; // num31
    let mut dist = (dx * dx + dy * dy).sqrt(); // num32
    let mut speed = 3.0f32; // num33
    if dist > 500.0 {
        p.local_ai[0] = 10000.0; // :60237-60240
    }
    if p.local_ai[0] >= 10000.0 {
        speed = 14.0;
    }
    let teleport = dist > 2000.0; // flag15
    grounded_reset(p, world, owner, dist, 300.0); // num29
    if dist < 150.0 {
        // `:60255-60277` — the close damp + the ±2 clamp.
        if p.vel.x.abs() > 2.0 || p.vel.y.abs() > 2.0 {
            p.vel *= 0.99;
        }
        accel = 0.01;
        dx = dx.clamp(-2.0, 2.0);
        dy = dy.clamp(-2.0, 2.0);
    } else {
        // `:60279-60288`.
        if dist > 300.0 {
            accel = 0.2;
        }
        let scale = speed / dist;
        dx *= scale;
        dy *= scale;
    }
    if teleport {
        teleport_to_owner(p, world, owner, rng, dust, dust_ctx, 26); // dust type 26 (:60291)
    }
    // `:60307-60338` — both axes steer, no dominant-axis gate.
    if p.vel.x < dx {
        p.vel.x += accel;
        if accel > 0.05 && p.vel.x < 0.0 {
            p.vel.x += accel;
        }
    }
    if p.vel.x > dx {
        p.vel.x -= accel;
        if accel > 0.05 && p.vel.x > 0.0 {
            p.vel.x -= accel;
        }
    }
    if p.vel.y < dy {
        p.vel.y += accel;
        if accel > 0.05 && p.vel.y < 0.0 {
            p.vel.y += accel;
        }
    }
    if p.vel.y > dy {
        p.vel.y -= accel;
        if accel > 0.05 && p.vel.y > 0.0 {
            p.vel.y -= accel;
        }
    }
    // `:60339-60378` — the spin accumulator (the arm's only rand draw).
    p.local_ai[0] += rng.next_range(0, 10) as f32;
    if p.local_ai[0] > 10000.0 {
        if p.local_ai[1] == 0.0 {
            p.local_ai[1] = if p.vel.x < 0.0 { -1.0 } else { 1.0 };
        }
        p.rot += 0.25 * p.local_ai[1];
        if p.local_ai[0] > 12000.0 {
            p.local_ai[0] = 0.0;
        }
    } else {
        p.local_ai[1] = 0.0;
        let target = p.vel.x * 0.1; // num36
        if p.rot > target {
            p.rot -= (p.vel.x.abs() + p.vel.y.abs()) * 0.01;
            if p.rot < target {
                p.rot = target;
            }
        }
        if p.rot < target {
            p.rot += (p.vel.x.abs() + p.vel.y.abs()) * 0.01;
            if p.rot > target {
                p.rot = target;
            }
        }
    }
    // `:60380-60387` — the ±6.28 wrap (single-step, as the C#): the
    // comparison widens `rotation` to double against the double literal
    // 6.28, so `rotation == 6.28f` still wraps.
    if (p.rot as f64) > 6.28 {
        p.rot -= 6.28;
    }
    if (p.rot as f64) < -6.28 {
        p.rot += 6.28;
    }
}

/// The ten-type flyer group (`Projectile.cs:60390-60765`): the 198
/// BabyHornet, 380 ZephyrFish, 774 SharkPup, 815 LilHarpy, 817
/// GlitteryButterfly, 886 QueenBeePet, 892 DukeFishronPet, 894
/// MoonLordPet, 901 DD2BetsyPet, 1046 Pufferfish.
fn flyer_group_arm(
    p: &mut Projectile,
    world: &World,
    owner: &OwnerView,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    let kind = p.kind;
    // `:60392-60400` — num37.
    let mut accel = if kind == ZEPHYR_FISH || kind == SHARK_PUP || kind == PUFFERFISH {
        0.3
    } else {
        0.4
    };
    p.tile_collide = false; // :60401
    // `:60402-60406` — num38/num39/num40/num41/num42.
    let close_range = if kind == SHARK_PUP || kind == PUFFERFISH { 2.0 } else { 50.0 };
    let far_speed_dist = 400.0f32;
    let half_dist = 200.0f32;
    let teleport_dist = 2000.0f32;
    let mut teleport = false; // flag16
    let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5); // vector6
    let mut dx = owner.center.x - center.x; // num43
    let mut dy = owner.center.y - center.y; // num44
    if kind == SHARK_PUP || kind == PUFFERFISH {
        // `:60411-60423` — the sine hover. `sin(2π * miscCounter / 60)`
        // and its clamped `GetLerpValue(0.5, 1, ·)` (`Utils.cs:315-343`);
        // both zero when the PRE-offset target is more than 50 px away.
        let phase = std::f32::consts::PI * 2.0 * (owner.misc_counter as f32 / 60.0);
        let mut sine = phase.sin(); // num45
        let mut lerp = ((sine - 0.5) / 0.5).clamp(0.0, 1.0); // num46
        if Vec2::new(dx - 70.0 * owner.dir, dy - 60.0).length() > 50.0 {
            sine = 0.0;
            lerp = 0.0;
        }
        dy += -60.0 + lerp * -8.0 + sine * 8.0;
        dx += 70.0 * -owner.dir;
    } else {
        // `:60424-60433` — the jitter (Y first, then X — the C#'s line
        // order) for every group type except the 892/894 pair, then the
        // `60 * -direction` / `-60` offsets.
        if kind != DUKE_FISHRON_PET && kind != MOON_LORD_PET {
            dy += rng.next_range(-10, 21) as f32;
            dx += rng.next_range(-10, 21) as f32;
        }
        dx += 60.0 * -owner.dir;
        dy -= 60.0;
    }
    let target = Vec2::new(dx, dy); // vector7 (the idle-flip length read)
    let mut dist = (dx * dx + dy * dy).sqrt(); // num47
    let original_dist = dist; // num48
    // `:60441-60469` — the speed ladder (num51).
    let mut speed = 14.0f32;
    if kind == ZEPHYR_FISH {
        speed = 6.0;
    }
    if kind == LIL_HARPY || kind == GLITTERY_BUTTERFLY {
        speed = if dist < far_speed_dist { 6.0 } else { 10.0 };
    }
    if kind == DUKE_FISHRON_PET || kind == MOON_LORD_PET || kind == DD2_BETSY_PET {
        if dist < half_dist {
            speed = 6.0;
        }
        // The C# writes `num49 = 6f` above and then UNCONDITIONALLY
        // overwrites it (`:60456`) — the 6 is dead. Ported verbatim (both
        // assignments run; only the second survives).
        speed = if dist < far_speed_dist { 9.0 } else { 12.0 };
    }
    if kind == SHARK_PUP {
        speed = 5.0;
    }
    if kind == PUFFERFISH {
        speed = 5.0;
        if dist >= far_speed_dist {
            speed = 8.0;
        }
    }
    grounded_reset(p, world, owner, dist, 100.0); // num38 (:60470-60477)
    if dist < close_range {
        // `:60478-60492` — the close damp. The C#'s `type == 892 || type
        // == 892` (`:60482`) is a source typo — only the 892 damps 0.95.
        if p.vel.x.abs() > 2.0 || p.vel.y.abs() > 2.0 {
            if kind == DUKE_FISHRON_PET {
                p.vel *= 0.95;
            } else {
                p.vel *= 0.99;
            }
        }
        accel = 0.01;
    } else {
        // `:60493-60577` — the per-type far accel ladder.
        if kind == DUKE_FISHRON_PET || kind == MOON_LORD_PET || kind == DD2_BETSY_PET {
            if dist < 100.0 {
                accel = 0.1;
            }
            if dist > teleport_dist {
                teleport = true;
            } else if dist > far_speed_dist {
                accel = 0.7;
            } else if dist > half_dist {
                accel = 0.5;
            }
        } else if kind == LIL_HARPY || kind == GLITTERY_BUTTERFLY {
            if dist < 100.0 {
                accel = 0.1;
            }
            if dist > teleport_dist {
                teleport = true;
            } else if kind != LIL_HARPY && dist > far_speed_dist {
                accel = 0.5;
            }
        } else if kind == ZEPHYR_FISH {
            if dist < 100.0 {
                accel = 0.1;
            }
            if dist > 300.0 {
                accel = 0.4;
            }
            if dist > teleport_dist {
                teleport = true;
            }
        } else if kind == BABY_HORNET || kind == QUEEN_BEE_PET {
            if dist < 100.0 {
                accel = 0.1;
            }
            if dist > 300.0 {
                accel = 0.6;
            }
            if dist > teleport_dist {
                teleport = true;
            }
        } else if kind == SHARK_PUP || kind == PUFFERFISH {
            if dist < 40.0 {
                accel = 0.1;
            }
            if dist > 300.0 {
                accel = 0.6;
            }
            if dist > teleport_dist {
                teleport = true;
            }
        }
        let scale = speed / dist;
        dx *= scale;
        dy *= scale;
    }
    // `:60578-60609` — both axes steer; the Y double-step is ×2
    // (`:60599`/`:60607`), the X one plain.
    if p.vel.x < dx {
        p.vel.x += accel;
        if accel > 0.05 && p.vel.x < 0.0 {
            p.vel.x += accel;
        }
    }
    if p.vel.x > dx {
        p.vel.x -= accel;
        if accel > 0.05 && p.vel.x > 0.0 {
            p.vel.x -= accel;
        }
    }
    if p.vel.y < dy {
        p.vel.y += accel;
        if accel > 0.05 && p.vel.y < 0.0 {
            p.vel.y += accel * 2.0;
        }
    }
    if p.vel.y > dy {
        p.vel.y -= accel;
        if accel > 0.05 && p.vel.y > 0.0 {
            p.vel.y -= accel * 2.0;
        }
    }
    // `:60610-60619` — the facing + the base rotation.
    if p.vel.x > 0.25 {
        p.direction = -1;
    } else if p.vel.x < -0.25 {
        p.direction = 1;
    }
    p.sprite_direction = p.direction;
    p.rot = p.vel.x * 0.05;
    if teleport {
        // `:60620-60649` — dust type 33 (147 for the 198/886, 31 for the
        // 815, 21 for the 817 — `:60622-60634`; the rolls are type-free).
        let dust_type: i32 = if kind == BABY_HORNET || kind == QUEEN_BEE_PET {
            147
        } else if kind == LIL_HARPY {
            31
        } else if kind == GLITTERY_BUTTERFLY {
            21
        } else {
            33
        };
        teleport_to_owner(p, world, owner, rng, dust, dust_ctx, dust_type);
    }
    // `:60650-60739` — the frame parameters (num52 tick rate, num53/num54
    // the frame range, flag17 the 817's ping-pong).
    let mut rate = 3;
    let mut first = 0;
    let mut last = 3;
    let mut ping_pong = false;
    if kind == ZEPHYR_FISH {
        rate = 6;
    }
    if kind == LIL_HARPY {
        rate = 5;
        first = 0;
        last = 5;
        if original_dist > far_speed_dist {
            first = 6;
            last = 9;
        }
    }
    if kind == GLITTERY_BUTTERFLY {
        rate = 5;
        first = 0;
        last = 2;
        ping_pong = true;
    }
    if kind == DD2_BETSY_PET {
        rate = 4;
        first = 0;
        last = 5;
        if original_dist > far_speed_dist / 2.0 {
            rate = 3;
            first = 6;
            last = 11;
        }
    }
    if kind == DUKE_FISHRON_PET {
        rate = 6;
        first = 0;
        last = proj_frames(kind) as i32 - 1;
    }
    if kind == QUEEN_BEE_PET || kind == MOON_LORD_PET {
        rate = 4;
        first = 0;
        last = proj_frames(kind) as i32 - 1;
    }
    if kind == SHARK_PUP {
        // `:60700-60714` — the idle direction flip + the dry-frame offset.
        if owner.vel.length() < 2.0 && target.length() < 10.0 {
            p.direction = -(owner.dir as i32);
            p.sprite_direction = p.direction;
        }
        rate = 6;
        // `:60708-60712` — the +4 offset applies only when dry
        // (`if (!base.wet)`); A04-0145: the lagged previous-tick probe
        // (`p.wet_latch`), the same state the C# AI reads.
        if !p.wet_latch {
            first += 4;
            last += 4;
        }
        p.rot = p.vel.x * 0.05 + (p.vel.y * -0.05).abs();
    }
    if kind == PUFFERFISH {
        // `:60715-60739`.
        first = 0;
        last = 3;
        if owner.vel.length() < 2.0 && target.length() < 10.0 {
            p.direction = -(owner.dir as i32);
            p.sprite_direction = p.direction;
        }
        rate = 7;
        if original_dist >= far_speed_dist {
            first = 4;
            last = 5;
            rate = 6;
        }
        // `:60725-60737` — the +6 offset applies only when dry
        // (`flag19 = !base.wet`), after the far-range 4/5 override; the
        // lagged previous-tick probe (A04-0145).
        if !p.wet_latch {
            first += 6;
            last += 6;
        }
        p.rot = p.vel.x * 0.05 + (p.vel.y * -0.05).abs();
    }
    // `:60740-60763` — the frame machines.
    if ping_pong {
        let cycle = rate * (last - first) * 2;
        p.frame_counter += 1;
        if p.frame_counter >= cycle {
            p.frame_counter = 0;
        }
        p.frame = p.frame_counter / rate;
        if p.frame > last {
            p.frame = last + (last - p.frame);
        }
        p.frame = p.frame.clamp(first, last);
    } else if rate > 0 {
        p.frame_counter += 1;
        if p.frame_counter >= rate {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame < first || p.frame > last {
                p.frame = first;
            }
        }
    }
}

/// The 211 Wisp arm (`Projectile.cs:60766-60932`): the control-offset
/// target (±120 horizontal, +120 down / -120-60 up), the >1000-px
/// position jump (no dust, no rand), the `localAI[0]` flight latch
/// (enter at dist > 200, exit at dist < 10 with the owner slow and
/// grounded-or-flying), flight speed 12 / idle speed 5, the idle snap
/// and the 0.99 cross-zero damp.
fn wisp_arm(
    p: &mut Projectile,
    world: &World,
    owner: &OwnerView,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    let mut accel = 0.2f32; // num58
    let mut speed = 5.0f32; // num59
    p.tile_collide = false; // :60770
    let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5); // vector8
    // `:60772-60773` — the target rides the owner's gfxOffY.
    let mut dx = owner.center.x - center.x; // num60
    let mut dy = owner.center.y + owner.gfx_off_y - center.y; // num61
    // `:60774-60793` — the control offsets.
    if owner.control_left {
        dx -= 120.0;
    } else if owner.control_right {
        dx += 120.0;
    }
    if owner.control_down {
        dy += 120.0;
    } else {
        if owner.control_up {
            dy -= 120.0;
        }
        dy -= 60.0;
    }
    let mut dist = (dx * dx + dy * dy).sqrt(); // num62
    // `:60795-60799` — the long-range jump (no dust in the C#).
    if dist > 1000.0 {
        p.pos.x += dx;
        p.pos.y += dy;
    }
    if p.local_ai[0] == 1.0 {
        // `:60800-60855` — the flight state.
        if dist < 10.0
            && owner.vel.x.abs() + owner.vel.y.abs() < speed
            && (owner.vel.y == 0.0 || owner.mount_flying)
        {
            p.local_ai[0] = 0.0;
        }
        speed = 12.0;
        if dist < speed {
            p.vel.x = dx;
            p.vel.y = dy;
        } else {
            let scale = speed / dist;
            p.vel.x = dx * scale;
            p.vel.y = dy * scale;
        }
        if p.vel.x > 0.5 {
            p.direction = -1;
        } else if p.vel.x < -0.5 {
            p.direction = 1;
        }
        p.sprite_direction = p.direction;
        p.rot -= (0.2 + p.vel.x.abs() * 0.025) * p.direction as f32;
        p.frame_counter += 1;
        if p.frame_counter > 3 {
            p.frame += 1;
            p.frame_counter = 0;
        }
        if p.frame < 5 {
            p.frame = 5;
        }
        if p.frame > 9 {
            p.frame = 5;
        }
        // `:60846-60853` — the two flight dusts
        // `Dust.NewDust(new Vector2(position.X + 3, position.Y + 4), 14, 14,
        // 156)` (default speeds): each rides the shared pooled `NewDust`
        // port (`Dust.cs:76-263`) — the off-screen cull (`:102-108`), the
        // pool-pressure bands (`:121-155`) and the six internals
        // (`:177-180,182,197`) on the live pool; the returned slot gets
        // `velocity *= 0.2`, `noGravity = true`, `scale = 1.25`
        // (`:60849-60851`; the `shader` write is the pool's dropped field),
        // sentinel slot 6000 mirroring `Main.dust[6000]`.
        let mut d = crate::projectile_dust::ProjDust { pool: dust, ctx: dust_ctx, rng };
        for _ in 0..2 {
            let idx = d.new_dust(
                world,
                Vec2::new(p.pos.x + 3.0, p.pos.y + 4.0),
                14,
                14,
                156,
                0.0,
                0.0,
                0,
                tr_core::particles::Color::default(),
                1.0,
            );
            if let Some(slot) = d.pool.slots_mut().get_mut(idx) {
                slot.velocity *= 0.2;
                slot.no_gravity = true;
                slot.scale = 1.25;
            }
        }
        return;
    }
    // `:60856-60931` — the idle state.
    if dist > 200.0 {
        p.local_ai[0] = 1.0;
    }
    if p.vel.x > 0.5 {
        p.direction = -1;
    } else if p.vel.x < -0.5 {
        p.direction = 1;
    }
    p.sprite_direction = p.direction;
    if dist < 10.0 {
        // `:60869-60881` — the snap. The `:60876` `position += velocity` is
        // AI-internal (the wisp arm runs inside `AI()`, BEFORE the wet
        // machine) — it keeps the full velocity; only `UpdatePosition`'s
        // integrate reads `wetVelocity` (S1-P-i57: not a swap site).
        p.vel.x = dx;
        p.vel.y = dy;
        p.rot = p.vel.x * 0.05;
        if dist < speed {
            p.pos += p.vel;
            p.vel *= 0.0;
            accel = 0.0;
        }
        p.direction = -(owner.dir as i32);
    }
    // `:60882-60884` — the normalization runs UNCONDITIONALLY, even at
    // dist == 0 (the C# divides by zero → IEEE NaN/inf; the port keeps
    // the same f32 semantics, golden rule).
    let scale = speed / dist;
    dx *= scale;
    dy *= scale;
    // `:60885-60916` — the steering with the 0.99 cross-zero damp.
    if p.vel.x < dx {
        p.vel.x += accel;
        if p.vel.x < 0.0 {
            p.vel.x *= 0.99;
        }
    }
    if p.vel.x > dx {
        p.vel.x -= accel;
        if p.vel.x > 0.0 {
            p.vel.x *= 0.99;
        }
    }
    if p.vel.y < dy {
        p.vel.y += accel;
        if p.vel.y < 0.0 {
            p.vel.y *= 0.99;
        }
    }
    if p.vel.y > dy {
        p.vel.y -= accel;
        if p.vel.y > 0.0 {
            p.vel.y *= 0.99;
        }
    }
    if p.vel.x != 0.0 || p.vel.y != 0.0 {
        p.rot = p.vel.x * 0.05;
    }
    p.frame_counter += 1;
    if p.frame_counter > 3 {
        p.frame += 1;
        p.frame_counter = 0;
    }
    if p.frame > 4 {
        p.frame = 0;
    }
}

/// The 199 TikiSpirit arm (`Projectile.cs:60933-61079`): the (-2, -60)
/// target offset, speed 4 → 10 / accel 0.1 → 0.2 beyond 350, the <4-px
/// snap, the UNCONDITIONAL double-step (no accel gate), the facing pin
/// (`direction = -owner.direction`, `spriteDirection = 1`), the
/// dist ≥ 50 frame convergence (2 left / 6 right) vs the 0-7 direction
/// cycle.
fn tiki_arm(
    p: &mut Projectile,
    world: &World,
    owner: &OwnerView,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    let mut accel = 0.1f32; // num64
    p.tile_collide = false; // :60936
    let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5); // vector9
    let mut dx = owner.center.x - center.x; // num66
    let mut dy = owner.center.y - center.y - 60.0; // num67
    dx -= 2.0; // :60942
    let mut dist = (dx * dx + dy * dy).sqrt(); // num68
    let mut speed = 4.0f32; // num69
    let original_dist = dist; // num70
    let teleport = dist > 2000.0; // flag21
    grounded_reset(p, world, owner, dist, 200.0); // num65
    if dist < 4.0 {
        // `:60960-60965` — the snap.
        p.vel.x = dx;
        p.vel.y = dy;
        accel = 0.0;
    } else {
        // `:60966-60976`.
        if dist > 350.0 {
            accel = 0.2;
            speed = 10.0;
        }
        let scale = speed / dist;
        dx *= scale;
        dy *= scale;
    }
    if teleport {
        teleport_to_owner(p, world, owner, rng, dust, dust_ctx, 2); // dust type 2 (:60979)
    }
    // `:60995-61026` — the double-step is unconditional (no `num64 >
    // 0.05` gate — the tiki doubles even at the 0.1 accel).
    if p.vel.x < dx {
        p.vel.x += accel;
        if p.vel.x < 0.0 {
            p.vel.x += accel;
        }
    }
    if p.vel.x > dx {
        p.vel.x -= accel;
        if p.vel.x > 0.0 {
            p.vel.x -= accel;
        }
    }
    if p.vel.y < dy {
        p.vel.y += accel;
        if p.vel.y < 0.0 {
            p.vel.y += accel;
        }
    }
    if p.vel.y > dy {
        p.vel.y -= accel;
        if p.vel.y > 0.0 {
            p.vel.y -= accel;
        }
    }
    // `:61027-61029` — the facing pin + the rotation.
    p.direction = -(owner.dir as i32);
    p.sprite_direction = 1;
    p.rot = p.vel.y * 0.05 * -(p.direction as f32);
    // `:61030-61077` — the two frame machines.
    if original_dist >= 50.0 {
        p.frame_counter += 1;
        if p.frame_counter <= 6 {
            return;
        }
        p.frame_counter = 0;
        if p.vel.x < 0.0 {
            if p.frame < 2 {
                p.frame += 1;
            }
            if p.frame > 2 {
                p.frame -= 1;
            }
        } else {
            if p.frame < 6 {
                p.frame += 1;
            }
            if p.frame > 6 {
                p.frame -= 1;
            }
        }
    } else {
        p.frame_counter += 1;
        if p.frame_counter > 6 {
            p.frame += p.direction;
            p.frame_counter = 0;
        }
        if p.frame > 7 {
            p.frame = 0;
        }
        if p.frame < 0 {
            p.frame = 7;
        }
    }
}

#[cfg(test)]
mod tests {
    //! Witness tests-as-code (S1-D-4b-10, code-only mode — written, NOT
    //! run this round). Each pins a C# behaviour with its citation; the
    //! RNG-order witnesses record the draw sequence on a counting stream.

    use super::*;
    use crate::projectile::{ProjectilePool, SLIME_MINION, proj_data};
    use tr_core::tile_light::FastRandom;

    /// A recording `DropRng` — the draw log pins the C#'s `Main.rand`
    /// order (the golden rule's RNG witness).
    #[derive(Default)]
    struct RecordRng {
        draws: Vec<String>,
    }
    impl DropRng for RecordRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push(format!("range({min},{max})"));
            min
        }
        fn next_float(&mut self) -> f32 {
            self.draws.push("float".into());
            0.5
        }
    }

    /// One placed `Dust.NewDust`'s six internals (`Dust.cs:177-180,
    /// 182,197`): `Next(w-4)`, `Next(h-4)`, `Next(-20,21)` twice,
    /// `Next(3)`, `Next(-20,21)` (width/height clamp to 5 first) — reached
    /// only after the screen-rect cull (`:102-108`) and pressure bands
    /// (`:121-155`) pass.
    fn new_dust_expected(width: i32, height: i32) -> Vec<String> {
        let w = width.max(5);
        let h = height.max(5);
        vec![
            format!("range(0,{})", w - 4),
            format!("range(0,{})", h - 4),
            "range(-20,21)".to_string(),
            "range(-20,21)".to_string(),
            "range(0,3)".to_string(),
            "range(-20,21)".to_string(),
        ]
    }

    /// The 12-dust teleport stream for an OFF-SCREEN pet — the normal
    /// >2000-px case (`:60159-60161` etc.): `Dust.NewDust`'s screen-rect cull
    /// (`Dust.cs:102-108`) returns 6000 BEFORE any internal draw, so per dust
    /// only the two `NextFloat` speed arguments are consumed — 2 × 12 = 24.
    /// A visible dust adds the six internals (`new_dust_expected`) -> 12 × 8 = 96.
    fn teleport_expected(_width: i32, _height: i32) -> Vec<String> {
        let mut out = Vec::with_capacity(12 * 2);
        for _ in 0..12 {
            out.push("float".to_string());
            out.push("float".to_string());
        }
        out
    }

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn owner(w: &World) -> Player {
        let mut p = Player::spawn(w);
        p.x = 500.0;
        p.y = 500.0;
        p.vx = 0.0;
        p.vy = 0.0;
        p.facing = 1;
        p
    }

    fn pet(kind: u16, x: f32, y: f32) -> Projectile {
        let data = proj_data(kind).expect("slice-A row");
        // Field-by-field on `Default` (the struct has private bookkeeping
        // fields — a struct literal with `..Default::default()` cannot be
        // written outside projectile.rs, E0451).
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(x, y);
        p.w = data.w;
        p.h = data.h;
        p.friendly = true;
        p.time_left = data.time_left;
        p.penetrate = data.penetrate;
        p.max_penetrate = data.penetrate;
        p.tile_collide = data.tile_collide;
        p
    }

    /// The dust ctx for the pet witnesses: the 64×64 test world's own box
    /// (0,0)-(1024,1024) is the screen, so in-world pets are on-screen for
    /// `Dust.NewDust`'s cull (`Dust.cs:102-108`); a pet past it (the
    /// >2000-px teleport at x=3000) is culled — 2 `NextFloat` per dust,
    /// 24 per teleport.
    fn pet_dust_ctx(w: &World) -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
            ..Default::default()
        }
    }

    /// The 6-arg [`ai026_a_tick`] on a scratch pool + [`pet_dust_ctx`].
    fn pet_tick(
        p: &mut Projectile,
        w: &World,
        pl: Option<&mut Player>,
        rng: &mut dyn DropRng,
    ) -> bool {
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = pet_dust_ctx(w);
        ai026_a_tick(p, w, pl, rng, &mut dust, &ctx)
    }

    /// The 14 rows carry the C# `SetDefaults` slice (the box, aiStyle 26,
    /// penetrate -1, timeLeft 18000, the stock tileCollide, the
    /// netImportant/ignoreWater overlays).
    #[test]
    fn the_fourteen_rows_carry_the_csharp_set_defaults() {
        let cases = [
            (BABY_EATER, 34.0, false, false),
            (BABY_SKELETRON_HEAD, 42.0, true, false),
            (BABY_HORNET, 26.0, true, false),
            (TIKI_SPIRIT, 28.0, true, true),
            (WISP, 24.0, true, true),
            (ZEPHYR_FISH, 26.0, true, false),
            (SHARK_PUP, 26.0, true, false),
            (LIL_HARPY, 26.0, true, false),
            (GLITTERY_BUTTERFLY, 26.0, true, false),
            (QUEEN_BEE_PET, 20.0, true, false),
            (DUKE_FISHRON_PET, 20.0, true, false),
            (MOON_LORD_PET, 20.0, true, false),
            (DD2_BETSY_PET, 20.0, true, false),
            (PUFFERFISH, 26.0, true, false),
        ];
        for (kind, size, net_important, ignore_water) in cases {
            let d = proj_data(kind).expect("row");
            assert_eq!((d.w, d.h), (size, size), "kind {kind} box");
            assert_eq!(d.ai_style, 26, "kind {kind} aiStyle");
            assert_eq!(d.penetrate, -1, "kind {kind} penetrate");
            assert_eq!(d.time_left, 18000, "kind {kind} timeLeft *= 5");
            assert!(d.tile_collide, "kind {kind} stock tileCollide");
            assert!(!d.minion && !d.sentry, "kind {kind} is a pet");
            assert_eq!(d.net_important, net_important, "kind {kind} netImportant");
            assert_eq!(d.ignore_water, ignore_water, "kind {kind} ignoreWater");
        }
        // The frame table (`Main.cs` citations in `proj_frames`); the 197
        // keeps the init loop's 1.
        let frames = [
            (BABY_EATER, 2),
            (BABY_SKELETRON_HEAD, 1),
            (BABY_HORNET, 4),
            (TIKI_SPIRIT, 8),
            (WISP, 10),
            (ZEPHYR_FISH, 4),
            (SHARK_PUP, 8),
            (LIL_HARPY, 10),
            (GLITTERY_BUTTERFLY, 18),
            (QUEEN_BEE_PET, 8),
            (DUKE_FISHRON_PET, 6),
            (MOON_LORD_PET, 8),
            (DD2_BETSY_PET, 12),
            (PUFFERFISH, 12),
        ];
        for (kind, n) in frames {
            assert_eq!(proj_frames(kind), n, "kind {kind} projFrames");
        }
    }

    /// The gate routes ONLY the 14 — the 266 slime minion (slice B)
    /// returns false and nothing mutates, RNG untouched.
    #[test]
    fn the_gate_leaves_non_slice_kinds_byte_identical() {
        let w = world();
        let mut p = owner(&w);
        let mut slime = pet(SLIME_MINION, 480.0, 480.0);
        let before = slime.clone();
        let mut rng = RecordRng::default();
        assert!(!pet_tick(&mut slime, &w, Some(&mut p), &mut rng));
        assert_eq!(slime.pos, before.pos);
        assert_eq!(slime.vel, before.vel);
        assert_eq!(slime.time_left, before.time_left);
        assert!(rng.draws.is_empty(), "no rand for a non-slice kind");
    }

    /// `:59079-59083` — the unresolved owner kills the slot.
    #[test]
    fn the_ownerless_pet_dies() {
        let w = world();
        let mut p = pet(BABY_EATER, 480.0, 480.0);
        let mut rng = RecordRng::default();
        assert!(pet_tick(&mut p, &w, None, &mut rng));
        assert!(!p.active);
    }

    /// The keep-alive blocks (`:59259-59269` etc.): a live flag pins
    /// timeLeft = 2; on the death tick the C# CLEARS the flag first
    /// (`:59261-59264`) and only then reads it (`:59265`), so the death
    /// tick no longer pins.
    #[test]
    fn the_keep_alive_flag_pins_and_death_clears() {
        let w = world();
        let mut p = owner(&w);
        p.pet_flags[usize::from(BABY_EATER)] = true;
        let mut pet = pet(BABY_EATER, 480.0, 480.0);
        pet.time_left = 500;
        let mut rng = RecordRng::default();
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        assert_eq!(pet.time_left, 2, "the live flag pins");
        p.dead = true;
        pet.time_left = 500;
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        assert!(
            !p.pet_flags[usize::from(BABY_EATER)],
            "death clears the flag"
        );
        assert_eq!(pet.time_left, 500, "the cleared flag does not pin (`:59261-59267`)");
        pet.time_left = 500;
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        assert_eq!(pet.time_left, 500, "the cleared flag no longer pins");
    }

    /// A04-0026 / `Projectile.cs:59259-59885` — every slice-A keep-alive
    /// block reads the live `pet_flags[kind]` map (the grant side writes
    /// `pet_flags[usize::from(proj)]`), not the dead C#-named bool fields:
    /// a live flag pins `timeLeft = 2`, death clears it first and the
    /// cleared flag does not pin; another pet's flag never pins.
    #[test]
    fn a04_0026_keep_alive_blocks_ride_pet_flags() {
        let w = world();
        for kind in AI_026_A_KINDS {
            let mut pl = owner(&w);
            pl.pet_flags[usize::from(kind)] = true;
            let mut p = pet(kind, 480.0, 480.0);
            p.time_left = 500;
            let mut rng = RecordRng::default();
            assert!(pet_tick(&mut p, &w, Some(&mut pl), &mut rng));
            assert_eq!(p.time_left, 2, "kind {kind}: live pet flag pins");
            pl.dead = true;
            p.time_left = 500;
            pet_tick(&mut p, &w, Some(&mut pl), &mut rng);
            assert!(
                !pl.pet_flags[usize::from(kind)],
                "kind {kind}: death clears the pet flag"
            );
            assert_eq!(
                p.time_left, 500,
                "kind {kind}: cleared flag does not pin"
            );
        }
        // A different pet's flag does not pin this one.
        let mut pl = owner(&w);
        pl.pet_flags[usize::from(BABY_EATER)] = true;
        let mut p = pet(BABY_HORNET, 480.0, 480.0);
        p.time_left = 500;
        let mut rng = RecordRng::default();
        pet_tick(&mut p, &w, Some(&mut pl), &mut rng);
        assert_eq!(p.time_left, 500, "BABY_EATER flag does not pin the hornet");
    }

    /// `:59919-59922` — `ai[0] == -1/-2` (flag11, `:59175`) pins timeLeft = 2.
    #[test]
    fn the_despawn_ai_pins_the_lifetime() {
        let w = world();
        let mut p = owner(&w);
        for ai0 in [-1.0f32, -2.0] {
            let mut pet = pet(WISP, 480.0, 480.0);
            pet.ai[0] = ai0;
            pet.time_left = 900;
            let mut rng = RecordRng::default();
            pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
            assert_eq!(pet.time_left, 2, "ai[0] = {ai0}");
        }
    }

    /// The flyer group's jitter order (`:60428-60429`): Y first, then X,
    /// both `Next(-10, 21)`; the 892/894 pair draws NOTHING.
    #[test]
    fn the_flyer_jitter_draws_y_then_x_and_the_892_894_skip() {
        let w = world();
        let mut p = owner(&w);
        // Far enough that no teleport fires (dist < 2000).
        let mut hornet = pet(BABY_HORNET, 800.0, 500.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut hornet, &w, Some(&mut p), &mut rng);
        assert_eq!(
            rng.draws,
            vec!["range(-10,21)".to_string(), "range(-10,21)".to_string()],
            "Y then X, nothing else"
        );
        for kind in [DUKE_FISHRON_PET, MOON_LORD_PET] {
            let mut pet = pet(kind, 800.0, 500.0);
            let mut rng = RecordRng::default();
            pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
            assert!(rng.draws.is_empty(), "kind {kind} draws no jitter");
        }
    }

    /// The off-screen teleport consumes 24 draws: per dust (`:60157-60164`,
    /// `:60292-60299`, `:60635-60642`, `:60980-60987`) two `NextFloat`
    /// (SpeedX then SpeedY) and `Dust.NewDust`'s screen-rect cull
    /// (`Dust.cs:102-108`) refuses before the six internals
    /// (`Dust.cs:177-180,182,197`) — 12 × 2 = 24 — and snaps the
    /// center onto the owner with zero velocity. The 175/197/199 teleport
    /// BEFORE their steering (`:60154`/`:60289`/`:60977` precede
    /// `:60172`/`:60307`/`:60995`), so the snapped-zero velocity takes one
    /// steering step from the PRE-teleport normalized target; the flyer
    /// group teleports AFTER its steering (`:60620`), so its velocity stays
    /// zero.
    #[test]
    fn the_teleport_consumes_24_draws_and_snaps() {
        let w = world();
        let mut p = owner(&w);
        for kind in [BABY_EATER, BABY_SKELETRON_HEAD, BABY_HORNET, TIKI_SPIRIT] {
            // 2500 px away — past every arm's 2000 gate.
            let mut pet = pet(kind, 3000.0, 500.0);
            let data = proj_data(kind).expect("slice-A row");
            let expected =
                teleport_expected(data.w as i32, data.h as i32);
            let mut rng = RecordRng::default();
            pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
            // The flyer group draws its Y-then-X jitter BEFORE the
            // teleport; the 197 draws its Next(10) AFTER its steering
            // (`:60339`); the 175/199 draw only the teleport dusts.
            if kind == BABY_HORNET {
                let mut full = vec!["range(-10,21)".to_string(), "range(-10,21)".to_string()];
                full.extend(expected);
                assert_eq!(rng.draws, full, "2 jitter + 24 off-screen teleport draws");
            } else if kind == BABY_SKELETRON_HEAD {
                let mut full = expected;
                full.push("range(0,10)".to_string());
                assert_eq!(rng.draws, full, "24 off-screen teleport draws + Next(10)");
            } else {
                assert_eq!(rng.draws, expected, "kind {kind}: 12 dusts × 2 floats (culled)");
            }
            let (cx, cy) = p.center();
            let snapped = Vec2::new(cx - pet.w * 0.5, cy - pet.h * 0.5);
            let stepped = match kind {
                // The owner is LEFT of the 3000-px spawn: the pre-teleport
                // targets are (-7, ~0) / (-14, 0) / (-10, -0.21), accel
                // 0.2 / 0.2 / 0.2 (the tiki's dist > 350 raises it). The
                // decrease branch's double-step only fires while the
                // stepped velocity is still > 0 — off zero it goes
                // negative at once, so one step each.
                BABY_EATER => Vec2::new(-0.2, 0.0),
                BABY_SKELETRON_HEAD => Vec2::new(-0.2, 0.0),
                TIKI_SPIRIT => Vec2::new(-0.2, -0.2),
                _ => Vec2::ZERO,
            };
            assert_eq!(pet.pos, snapped + stepped, "kind {kind} snap + step");
            assert_eq!(pet.vel, stepped, "kind {kind} post-snap velocity");
        }
    }

    /// The 175's dominant-axis gate (`:60172-60209`): at (300, 500) the
    /// eater center (317, 517) vs the owner center (510, 521) is delta
    /// (193, 4) — normalized to (7, 0.145), accel 0.1, only X steers;
    /// `rotation = atan2(vy, vx) - 1.57` (`:60210`).
    #[test]
    fn the_eater_steers_the_dominant_axis() {
        let w = world();
        let mut p = owner(&w);
        let mut pet = pet(BABY_EATER, 300.0, 500.0);
        pet.vel = Vec2::new(0.0, 5.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        assert!((pet.vel.x - 0.1).abs() < 1e-6, "X accelerates");
        assert_eq!(pet.vel.y, 5.0, "Y untouched (|dx| > |dy|)");
        assert!((pet.rot - (5.0f32.atan2(0.1) - 1.57)).abs() < 1e-6);
        assert!(rng.draws.is_empty(), "the 175 draws no jitter");
    }

    /// The 175's close band (`:60120-60143`): inside 150 the target
    /// clamps to ±2 and the accel drops to 0.01; a fast velocity damps
    /// 0.99 first.
    #[test]
    fn the_eater_close_band_clamps_and_damps() {
        let w = world();
        let mut p = owner(&w);
        let (cx, cy) = p.center();
        // The eater's center 100 px left of the owner's → dist ≈ 100.
        let mut pet = pet(BABY_EATER, cx - 17.0 - 100.0, cy - 17.0);
        pet.vel = Vec2::new(3.0, 0.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        // dist 100 < 150: damp 3 → 2.97, the target clamps 100 → 2,
        // vel 2.97 > 2 → -0.01 (the double-step is off at accel 0.01).
        assert!((pet.vel.x - 2.96).abs() < 1e-4, "damp then steer: {}", pet.vel.x);
    }

    /// The 197's spin latch (`:60235-60240`, `:60339-60358`): dist > 500
    /// sets localAI[0] = 10000, the per-tick `Next(10)` pushes it past
    /// 10000, localAI[1] latches the velocity sign and the rotation spins
    /// 0.25/tick. RecordRng's `Next(10)` returns the min (0), so the
    /// accumulator stays exactly 10000 + 0 — the > 10000 spin branch does
    /// NOT fire on the latch tick itself (the C#'s strict >).
    #[test]
    fn the_skeletron_head_latches_the_spin() {
        let w = world();
        let mut p = owner(&w);
        let mut pet = pet(BABY_SKELETRON_HEAD, 1100.0, 500.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        assert_eq!(pet.local_ai[0], 10000.0, "the dist > 500 latch + Next(10)=0");
        assert_eq!(pet.local_ai[1], 0.0, "10000 is not > 10000 — no spin yet");
        assert_eq!(rng.draws, vec!["range(0,10)".to_string()], "one Next(10)");
        // Seed past the latch via a close placement: the pet center is
        // 100 px LEFT of the owner's (the owner is to the RIGHT: dx =
        // +100, clamped to +2, `:60262-60269`), so the close-band accel
        // 0.01 (`:60307-60314`) steers velocity.X UP from the explicit
        // -0.2 to -0.19 — still < 0, so the sign latch (`:60342-60352`)
        // gives -1 and the rotation spins -0.25. The placement is inside
        // 500, so the dist > 500 re-latch stays off and 10001 survives.
        let (cx, cy) = p.center();
        pet.pos = Vec2::new(cx - 21.0 - 100.0, cy - 21.0);
        pet.vel = Vec2::new(-0.2, 0.0);
        pet.local_ai[0] = 10001.0;
        pet.local_ai[1] = 0.0;
        pet.rot = 0.0;
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        assert!((pet.vel.x - -0.19).abs() < 1e-6, "steers toward the owner (+2): {}", pet.vel.x);
        assert_eq!(pet.local_ai[1], -1.0, "the velocity sign latch");
        assert!((pet.rot - -0.25).abs() < 1e-6, "the spin step");
        // The accumulator resets past 12000 (`:60354-60357`): 12001 + 0 >
        // 12000 → reset to 0 (the close placement keeps the re-latch off).
        pet.local_ai[0] = 12001.0;
        pet.local_ai[1] = 1.0;
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        assert_eq!(pet.local_ai[0], 0.0, "the >12000 reset");
    }

    /// The 197's rotation ease (`:60359-60379`): below the spin latch the
    /// rotation eases toward `vx * 0.1` at `(|vx| + |vy|) * 0.01`/tick.
    #[test]
    fn the_skeletron_head_eases_toward_the_velocity_tilt() {
        let w = world();
        let mut p = owner(&w);
        let (cx, cy) = p.center();
        // The head's center 100 px left of the owner's → dist ≈ 100 <
        // 150 (the close band: damp off at |v| ≤ 2, accel 0.01).
        let mut pet = pet(BABY_SKELETRON_HEAD, cx - 21.0 - 100.0, cy - 21.0);
        pet.vel = Vec2::new(1.0, 2.0);
        pet.rot = 0.5;
        let mut rng = RecordRng::default();
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        // vx steers 1 → 1.01 (target clamps to 2); vy 2 > dy 0 → 1.99
        // (accel 0.01, no double-step). Ease target 0.101, step
        // (1.01 + 1.99) * 0.01 = 0.03 → rot 0.47; the second `rot <
        // target` check is false (0.47 > 0.101).
        assert!((pet.rot - 0.47).abs() < 1e-3, "the ease step: {}", pet.rot);
        assert_eq!(pet.local_ai[1], 0.0, "the spin sign clears");
    }

    /// The 892/894/901 speed quirk (`:60450-60457`): the `6 if < 200`
    /// write is dead — the unconditional overwrite gives 9 below 400 and
    /// 12 at/above. The steering witness pins the far-accel ladder (0.4
    /// in the 100-200 band, 0.7 beyond 400); the speed itself is pinned
    /// by the frame-band tests (the 901's > 200 band reads the same
    /// pre-normalization dist).
    #[test]
    fn the_boss_pets_speed_quirk_overwrites_the_six() {
        let w = world();
        let mut p = owner(&w);
        let (cx, cy) = p.center();
        // Center 80 px right of the owner: dx = -80 - 60 = -140 (the 892
        // draws no jitter), dy = -60 → dist ≈ 152.3. The 100-200 band
        // keeps accel 0.4; both axes steer one step off zero.
        let mut duke = pet(DUKE_FISHRON_PET, cx - 10.0 + 80.0, cy - 10.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut duke, &w, Some(&mut p), &mut rng);
        assert!((duke.vel.x - -0.4).abs() < 1e-6, "accel 0.4: {}", duke.vel.x);
        assert!((duke.vel.y - -0.4).abs() < 1e-6);
        assert!(rng.draws.is_empty(), "the 892 draws no jitter");
        // Beyond 400: dx = -560, dy = -60 → dist ≈ 563 → accel 0.7.
        let mut far = pet(DUKE_FISHRON_PET, cx - 10.0 + 500.0, cy - 10.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut far, &w, Some(&mut p), &mut rng);
        assert!((far.vel.x - -0.7).abs() < 1e-6, "the > 400 accel: {}", far.vel.x);
    }

    /// The grounded reset (`:60470-60477`): dist < 100, owner vy == 0,
    /// the flyer's bottom ≤ the owner's bottom and a clear box → ai[0]
    /// resets and vy floors at -6.
    #[test]
    fn the_grounded_reset_floors_the_rise() {
        let w = world();
        let mut p = owner(&w);
        let (cx, cy) = p.center();
        // Center 25 px up-left of the owner: the pre-offset delta (25, 25)
        // + RecordRng's min jitter (-10, -10) + the (-60, -60) offset →
        // (-45, -45), dist ≈ 63.6 — inside the 100 reset, outside the 50
        // close band. Bottom: cy - 25 - 13 + 26 = cy - 12 ≤ owner bottom.
        let mut hornet = pet(BABY_HORNET, cx - 13.0 - 25.0, cy - 13.0 - 25.0);
        hornet.ai[0] = 3.0;
        hornet.vel = Vec2::new(0.0, -10.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut hornet, &w, Some(&mut p), &mut rng);
        assert_eq!(hornet.ai[0], 0.0, "the reset fires");
        // vy floors at -6; the far branch (dist ≥ 50) keeps accel 0.1
        // (dist < 100) and normalizes to 14 → target (-9.9, -9.9). Both
        // axes sit ABOVE their targets → the decrease branches: Y
        // -6 - 0.1 = -6.1 (not > 0, no double-step); X 0 - 0.1 = -0.1.
        assert!((hornet.vel.y - -6.1).abs() < 1e-4, "floor then steer: {}", hornet.vel.y);
        assert!((hornet.vel.x - -0.1).abs() < 1e-4, "the X step: {}", hornet.vel.x);
        // A falling owner blocks the reset.
        let mut p2 = owner(&w);
        p2.vy = 1.0;
        let mut pet2 = pet(BABY_HORNET, cx - 13.0 - 25.0, cy - 13.0 - 25.0);
        pet2.ai[0] = 3.0;
        pet_tick(&mut pet2, &w, Some(&mut p2), &mut rng);
        assert_eq!(pet2.ai[0], 3.0, "the owner must stand");
    }

    /// The 892's close damp is 0.95 (the C# typo `892 || 892`,
    /// `:60482-60489`); every other group type damps 0.99.
    #[test]
    fn the_duke_fishron_pet_damps_095() {
        let w = world();
        let mut p = owner(&w);
        let (cx, cy) = p.center();
        // The 892 draws no jitter: center at (cx - 60, cy - 60) → the
        // pre-offset delta (60, 60) + the (-60, -60) offset → target
        // (0, 0), dist 0 < 50 — the close band.
        let mut pet = pet(DUKE_FISHRON_PET, cx - 10.0 - 60.0, cy - 10.0 - 60.0);
        pet.vel = Vec2::new(4.0, 0.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        // Damp 4 → 3.8 first; the target (0, 0) steers X down 0.01 → 3.79
        // (accel 0.01, no double-step off a positive velocity... 3.79 > 0
        // and accel 0.01 ≤ 0.05 → no double). The witness is the 0.95.
        assert!((pet.vel.x - 3.79).abs() < 0.02, "0.95 damp: {}", pet.vel.x);
    }

    /// The wisp's flight latch (`:60856-60859`, `:60811-60821`): idle at
    /// dist > 200 sets localAI[0] = 1 (no draws); the next tick flies at
    /// speed 12 with frames clamped into 5-9 and emits the two type-156
    /// flight dusts (`:60846-60853`) through the pooled `Dust.NewDust` port —
    /// on-screen on the empty pool each pays its six internals
    /// (`Dust.cs:177-180,182,197`) — 12 draws.
    #[test]
    fn the_wisp_latches_flight_at_200_and_flies_at_12() {
        let w = world();
        let mut p = owner(&w);
        let mut pet = pet(WISP, 800.0, 500.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        assert_eq!(pet.local_ai[0], 1.0, "the latch");
        assert!(rng.draws.is_empty(), "the idle tick draws nothing");
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        assert!(pet.vel.length() <= 12.0 + 1e-3, "speed 12 cap");
        assert!(pet.vel.length() > 11.0, "still far — full speed");
        assert!((5..=9).contains(&pet.frame), "flight frames: {}", pet.frame);
        let mut expected = new_dust_expected(14, 14);
        expected.extend(new_dust_expected(14, 14));
        assert_eq!(
            rng.draws, expected,
            "two Dust.NewDust(14,14,156) internals = 12 draws"
        );
    }

    /// The wisp's flight exit (`:60802-60809`): dist < 10 with the owner
    /// slow (|vx| + |vy| < 5) and grounded clears the latch.
    #[test]
    fn the_wisp_exits_flight_when_the_owner_stands() {
        let w = world();
        let mut p = owner(&w);
        // Target = owner center + (0, -60) - wisp center; place the wisp
        // so the target delta is (0, -5) → dist 5 < 10.
        let (cx, cy) = p.center();
        let mut pet = pet(WISP, cx - 12.0, cy - 60.0 + 5.0 - 12.0);
        pet.local_ai[0] = 1.0;
        let mut rng = RecordRng::default();
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        assert_eq!(pet.local_ai[0], 0.0, "the exit");
    }

    /// The wisp's idle snap (`:60869-60881`): dist < 10 sets the velocity
    /// to the delta, and dist < 5 integrates it immediately and zeroes
    /// the velocity (the accel drops to 0).
    #[test]
    fn the_wisp_idle_snap_integrates_and_zeroes() {
        let w = world();
        let mut p = owner(&w);
        let (cx, cy) = p.center();
        // Delta (0, -3): dist 3 < 5.
        let mut pet = pet(WISP, cx - 12.0, cy - 60.0 + 3.0 - 12.0);
        let start = pet.pos;
        let mut rng = RecordRng::default();
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        // The snap integrates (0, -3) inside the arm, zeroes vel, then
        // UpdatePosition adds the zero velocity.
        assert_eq!(pet.pos, start + Vec2::new(0.0, -3.0));
        assert_eq!(pet.vel, Vec2::ZERO);
        assert_eq!(pet.direction, -1, "the idle facing flip");
    }

    /// The wisp's control offsets (`:60774-60793`): controlRight shifts
    /// the target +120 X, controlDown +120 Y (else up -120 and the -60).
    #[test]
    fn the_wisp_target_rides_the_controls() {
        let w = world();
        let mut p = owner(&w);
        p.control_right = true;
        p.control_down = true;
        let (cx, cy) = p.center();
        // Wisp center at the owner center → delta (120, 120), dist ≈ 170
        // (< 200, no latch; > 10, no snap).
        let mut pet = pet(WISP, cx - 12.0, cy - 12.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        // Steering toward (120, 120) * 5/170: both axes accelerate +0.2.
        assert!(pet.vel.x > 0.0 && pet.vel.y > 0.0, "down-right target");
    }

    /// The tiki's frame convergence (`:61030-61060`): at dist ≥ 50 the
    /// counter gates 7 ticks, then the frame steps toward 2 (moving
    /// left) or 6 (moving right).
    #[test]
    fn the_tiki_converges_its_frames_when_far() {
        let w = world();
        let mut p = owner(&w);
        let mut pet = pet(TIKI_SPIRIT, 300.0, 500.0);
        pet.frame = 0;
        let mut rng = RecordRng::default();
        for _ in 0..7 {
            pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        }
        assert_eq!(pet.frame, 1, "the 7th tick steps once");
        // Moving right (the owner is to the right) → converge to 6: five
        // more 7-tick gates (the pet keeps closing, but stays ≥ 50 px for
        // all 42 ticks — the snap at < 4 never fires inside the window).
        for _ in 0..35 {
            pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        }
        assert_eq!(pet.frame, 6, "the right convergence");
        assert_eq!(pet.sprite_direction, 1, "the tiki's sprite pin");
        assert_eq!(pet.direction, -1, "direction = -owner.direction");
    }

    /// The tiki's idle cycle (`:61061-61077`): below 50 the frame steps
    /// by `direction` every 7 ticks and wraps 0-7.
    #[test]
    fn the_tiki_idle_cycle_wraps_by_direction() {
        let w = world();
        let mut p = owner(&w);
        let (cx, cy) = p.center();
        // Delta ≈ (0, 0): the tiki center at (cx - 2, cy - 60).
        let mut pet = pet(TIKI_SPIRIT, cx - 2.0 - 14.0, cy - 60.0 - 14.0);
        pet.frame = 0;
        let mut rng = RecordRng::default();
        for _ in 0..7 {
            pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        }
        // direction = -1 → frame 0 - 1 = -1 → wraps to 7.
        assert_eq!(pet.frame, 7, "the negative wrap");
    }

    /// The 774's sine hover (`:60411-60423`): at miscCounter = 15 the
    /// sine is 1, the lerp 1. The zero-gate reads the PRE-offset delta
    /// MINUS the (70·dir, 60) offset — a pet at the owner center sees
    /// |(-70, -60)| ≈ 92 > 50 → sine zeroed; a pet 60 left / 60 up sees
    /// |(-10, 0)| ≤ 50 → the sine survives and its -8/+8 Y terms cancel
    /// (target (-10, 0)). At miscCounter = 45 (sine = -1, lerp = 0) the
    /// gate is actually witnessed: gate-on gives dy = -8 (vel.y < 0),
    /// whereas the ungated sine (+0.5) would give dy = +4 (vel.y > 0).
    #[test]
    fn the_shark_pup_hovers_on_the_sine() {
        let w = world();
        let mut p = owner(&w);
        p.misc_counter = 15; // sin(2π * 15/60) = sin(π/2) = 1
        let (cx, cy) = p.center();
        // Pet center AT the owner center: gate |(-70, -60)| > 50 → sine
        // zeroed → target (-70, -60): the pup steers up and left.
        let mut far = pet(SHARK_PUP, cx - 13.0, cy - 13.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut far, &w, Some(&mut p), &mut rng);
        assert!(far.vel.y < 0.0, "the zeroed-sine target");
        assert!(far.vel.x < 0.0);
        // Pet center 60 left / 60 up: gate |(60 - 70, 60 - 60)| =
        // |(-10, 0)| ≤ 50 → sine = lerp = 1 survives; the Y offset
        // -60 + 1*-8 + 1*8 = -60 cancels the 60 delta → target (-10, 0):
        // X steers left, Y untouched.
        let mut near = pet(SHARK_PUP, cx - 60.0 - 13.0, cy - 60.0 - 13.0);
        let mut rng = RecordRng::default();
        pet_tick(&mut near, &w, Some(&mut p), &mut rng);
        assert!(near.vel.x < 0.0, "target x = 60 - 70 = -10 steers left");
        assert_eq!(near.vel.y, 0.0, "the -8/+8 cancellation");
        // Gate witness: miscCounter = 45 → sine = -1, lerp = 0 → the
        // gate-on Y offset is -60 - 8 = -68 → dy = 60 - 68 = -8; the
        // same fixture without the gate would keep sine = +0.5 → dy =
        // 60 - 60 + 4 = +4 (vel.y up), so vel.y < 0 pins the gate.
        p.misc_counter = 45;
        let mut gated = pet(SHARK_PUP, cx - 60.0 - 13.0, cy - 60.0 - 13.0);
        pet_tick(&mut gated, &w, Some(&mut p), &mut rng);
        assert!(gated.vel.x < 0.0, "gated target x = -10");
        assert!(
            gated.vel.y < 0.0,
            "gate-on dy = -8 steers down (ungated +4 would steer up)"
        );
    }

    /// The 774/1046 idle direction flip (`:60700-60706`, `:60715-60723`):
    /// owner speed < 2 and target length < 10 → direction =
    /// -owner.direction. The sine hover's target is (dx - 70·dir, dy - 60
    /// + lerp·-8 + sine·8); at miscCounter = 15 (sine = lerp = 1) the Y
    /// offset cancels to -60, so the pet center at (cx - 70, cy - 60)
    /// gives the post-offset target (0, 0) — length 0 < 10.
    #[test]
    fn the_fish_pets_flip_when_the_owner_idles() {
        let w = world();
        let mut p = owner(&w);
        p.misc_counter = 15; // sine = 1, lerp = 1 → the Y offset cancels
        let (cx, cy) = p.center();
        for kind in [SHARK_PUP, PUFFERFISH] {
            // Pet center 70 left / 60 up: the pre-offset delta (70, 60)
            // minus the (70, 60) gate offset → length 0 ≤ 50 (sine
            // survives, but its -8/+8 Y terms cancel either way); the
            // post-offset target is (0, 0) → length 0 < 10, the owner
            // stands still → the flip fires.
            let mut pet = pet(kind, cx - 70.0 - 13.0, cy - 60.0 - 13.0);
            let mut rng = RecordRng::default();
            pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
            assert_eq!(pet.direction, -1, "kind {kind} flips to -owner.dir");
            assert_eq!(pet.sprite_direction, -1);
        }
    }

    /// The 817's ping-pong frame machine (`:60669-60675`, `:60740-60754`):
    /// rate 5, range 0-2, cycle 20 — the counter sawtooths and the frame
    /// reflects.
    #[test]
    fn the_butterfly_ping_pongs_its_frames() {
        let w = world();
        let mut p = owner(&w);
        let mut pet = pet(GLITTERY_BUTTERFLY, 800.0, 500.0);
        let mut rng = RecordRng::default();
        let mut frames = Vec::new();
        for _ in 0..20 {
            pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
            frames.push(pet.frame);
        }
        // The counter sawtooths 1..19 then wraps to 0 at tick 20; frame =
        // counter / 5, reflected past 2 (frame = 2 + (2 - frame)):
        // ticks 1-4 → 0, 5-9 → 1, 10-14 → 2, 15-19 → 3 → 1, tick 20 → 0.
        assert_eq!(frames[3], 0);
        assert_eq!(frames[4], 1);
        assert_eq!(frames[8], 1);
        assert_eq!(frames[9], 2);
        assert_eq!(frames[13], 2);
        assert_eq!(frames[14], 1, "the reflection");
        assert_eq!(frames[18], 1);
        assert_eq!(frames[19], 0, "the cycle wrap");
    }

    /// The 815's far frames (`:60658-60668`): original dist > 400 →
    /// frames 6-9; the 901's (`:60676-60687`): > 200 → rate 3, frames
    /// 6-11. The band switch resets the frame to the band's FIRST on the
    /// entry tick (the `frame < num55` reset, `:60759-60762`).
    #[test]
    fn the_harpy_and_betsy_switch_frame_bands_when_far() {
        let w = world();
        let mut p = owner(&w);
        let mut harpy = pet(LIL_HARPY, 1000.0, 500.0);
        let mut rng = RecordRng::default();
        for _ in 0..5 {
            pet_tick(&mut harpy, &w, Some(&mut p), &mut rng);
        }
        // The 5th tick is the band entry: frame 0 + 1 = 1 < 6 → reset 6.
        assert_eq!(harpy.frame, 6, "harpy far band entry");
        for _ in 0..5 {
            pet_tick(&mut harpy, &w, Some(&mut p), &mut rng);
        }
        assert_eq!(harpy.frame, 7, "harpy far band step");
        let mut betsy = pet(DD2_BETSY_PET, 800.0, 500.0);
        for _ in 0..3 {
            pet_tick(&mut betsy, &w, Some(&mut p), &mut rng);
        }
        assert_eq!(betsy.frame, 6, "betsy far band entry");
    }

    /// The 1046's far band (`:60715-60727`): dist ≥ 400 → frames 4-5
    /// (+6 dry offset → 10-11), rate 6.
    #[test]
    fn the_pufferfish_far_band_rides_the_dry_offset() {
        let w = world();
        let mut p = owner(&w);
        let mut pet = pet(PUFFERFISH, 1000.0, 500.0);
        let mut rng = RecordRng::default();
        for _ in 0..6 {
            pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        }
        assert!((10..=11).contains(&pet.frame), "far + dry: {}", pet.frame);
    }

    /// `UpdatePosition` (`:20454`): the dispatch integrates the velocity
    /// after the arm — the 175 at rest far from the owner moves by its
    /// steered velocity.
    #[test]
    fn the_dispatch_integrates_the_position() {
        let w = world();
        let mut p = owner(&w);
        let mut pet = pet(BABY_EATER, 300.0, 500.0);
        let start = pet.pos;
        let mut rng = RecordRng::default();
        pet_tick(&mut pet, &w, Some(&mut p), &mut rng);
        assert_eq!(pet.pos, start + pet.vel, "position += velocity");
        assert!(!pet.tile_collide, "the arm cleared tileCollide");
    }

    /// `:16775` + `:20460-20462`: a WET slot integrates the PRE-AI
    /// `wetVelocity` capture, not the steered velocity — the same eater
    /// tick moves by its entry velocity while wet and by the steered one
    /// when dry (`tileCollide = false` closes the `:17490` drag block, so
    /// the capture is never rewritten). A04-0082: the wet flag is the
    /// fresh post-AI `Collision.WetCollision` probe (`:16807`), so the
    /// fixture ponds liquid under the pet instead of writing `p.wet` by
    /// hand.
    #[test]
    fn the_wet_pet_integrates_the_pre_ai_capture() {
        let mut pond = World::new("t".into(), 64, 100);
        for x in 16..24 {
            for y in 28..36 {
                let i = pond.index(x, y);
                pond.tiles[i] = tr_core::tile::Tile {
                    kind: 0,
                    ..Default::default()
                };
                pond.tiles[i].liquid = 255;
                pond.tiles[i].set_liquid_kind(tr_core::tile::LiquidKind::Water);
            }
        }
        let mut p = owner(&pond);
        let mut wet = pet(BABY_EATER, 300.0, 500.0);
        wet.vel = Vec2::new(0.0, 5.0);
        let wet_start = wet.pos;
        let mut rng = RecordRng::default();
        pet_tick(&mut wet, &pond, Some(&mut p), &mut rng);
        assert!((wet.vel.x - 0.1).abs() < 1e-6, "X steers: {}", wet.vel.x);
        assert_eq!(wet.pos, wet_start + Vec2::new(0.0, 5.0), "the pre-AI capture");
        let w = world();
        let mut p = owner(&w);
        let mut dry = pet(BABY_EATER, 300.0, 500.0);
        dry.vel = Vec2::new(0.0, 5.0);
        let dry_start = dry.pos;
        pet_tick(&mut dry, &w, Some(&mut p), &mut rng);
        assert_eq!(dry.pos, dry_start + Vec2::new(0.1, 5.0), "dry: post-AI velocity");
    }

    /// The pool seam: the `26 =>` gate routes the 14 through
    /// `ai026_a_tick`; the 266 slime minion falls through A's gate to
    /// slice C's ground machine (`ai026_c_tick`, S1-D-4b-16 — it walks
    /// now; A's own arm still never touches it). The 64×64 test world's
    /// bounds are 1024 px — the owner stands at (400, 400) so both spawns
    /// stay inside (the out-of-world guard kills non-minions there).
    #[test]
    fn the_pool_dispatch_gates_slice_a_only() {
        let mut w = world();
        let mut p = owner(&w);
        p.x = 400.0;
        p.y = 400.0;
        let (cx, cy) = p.center();
        let mut pool = ProjectilePool::new();
        let eater = pool
            .spawn_with_data_ai_owned(BABY_EATER, 0, cx + 200.0, cy, 0.0, 0.0, 0, 0.0, 0.0, 0.0)
            .expect("eater slot");
        let slime = pool
            .spawn_with_data_ai_owned(SLIME_MINION, 0, cx + 50.0, cy, 0.0, 0.0, 0, 0.0, 0.0, 0.0)
            .expect("slime slot");
        pool.update(
            &mut w,
            &mut [],
            Some((cx, cy)),
            None,
            Some(&mut p),
            crate::projectile::YoyoInputs::default(),
            crate::projectile::FlailInputs::default(),
            &mut FastRandom::new(7),
            0,
            true,
        );
        assert!(pool.slots()[eater].vel.x < 0.0, "the eater steers home");
        // Slice C arms the 266: the band walks it left toward the
        // formation slot behind the owner (the pre-C fall-through froze
        // it — the slice C module's own pool witness pins the move).
        assert!(
            pool.slots()[slime].vel.x < 0.0,
            "slice C's ground machine walks the slime"
        );
        // A's arm never ran on it: no flyer keep-alive pin, no flight
        // frame (the ground machine's frames stay in 0-7).
        assert_eq!(pool.slots()[slime].time_left, 18000 - 1);
        assert!(pool.slots()[slime].frame < 8, "no flyer frame");
    }
}
