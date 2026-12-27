//! W4-d16 — projectile aiStyle 160, the kites (`AI_160_Kites`
//! `Projectile.cs:49286-49330` + `KiteLogic` `:49332-49561`, the dispatch
//! `:37216-37218`). The 24 `DefaultToKite` kinds (`:10800-10807`): 4x4,
//! penetrate −1, `extraUpdates = 60` — the FIRST tick runs 61 sub-steps
//! (the `numUpdates` while `:16709-16712`), the `numUpdates == 1`
//! sub-step zeroes `extraUpdates` (`:49382-49385`) and every later tick
//! is a single sub-step. The early sub-steps' `KiteLogic` returns at
//! `:49409-49413` (`position -= velocity` — the dry move's net-zero
//! rewind); the reel counter (`:49339-49360`) runs only while
//! `extraUpdates == 0`.
//!
//! RNG contract (the `projectile_ai_misc` W4-d16 precedent): the frame
//! machine's 824/839/840/853 roll `Next(4)` (`:49538`) is state-bearing
//! (it pins the sheet row); the blocked move rolls `Next(3)` (`:17964`,
//! the FIRST `&&` operand, so it is consumed on every blocked move even
//! when the kite's `damage == -1` skips the cut body). Both stay on the
//! pass's `UpdateProjectiles` stream. No dust/gore bodies.
//!
//! Skips (ANALYSIS): the `player.afkCounter`/`afkCounterForKiting`
//! resets (`:49465-49466`) have no port field (the `hotbar.rs:67`
//! precedent); `ChangeDir` runs through `Player::change_dir`
//! (`Player.cs:42491-42516`) so the composite-arm / itemRotation / itemLocation
//! mirror (`:42512-42515`) lands with the facing write; its pulley-2
//! snap is unreachable (the pulley gate kills the kite first,
//! `:49300-49303`); the anchor is `player.GetArmPosition()`
//! (`Player.cs:51298-51318`, 1.4.6.2 — the `OffsetsPlayerOnhand` row, the
//! 40x56 `bodyFrame` terms, the mount-52 hitbox shift and the mount-54
//! kite nudge); the wet velocity scale branches on the latched
//! `shimmer_wet` / `honey_wet` flags (`Projectile.cs:17628-17668`,
//! 1.4.6.2); the blocked move runs the `BreaksFromToyBreaker` sweep
//! against tile 740 (`:17922`, 1.4.6.2); `ApplyBuffTo`'s trap +
//! deadMansSweater halving (`:12393-12396`) is moot (kites are not
//! traps). The Item192 cue's `Projectile.kiteSoundPitch` static
//! (`:49371`, `LegacySoundPlayer.cs:628-630`) rides the `wants_sound`
//! pitchOffset — the case-2 192 arm draws NOTHING and returns pitch 0
//! (`sound.rs`), so the final `pitch + pitchOffset` is the kite pitch
//! exactly.
//!
//! CODE-ONLY MODE (W4-d16): the witness tests are WRITTEN NOT RUN.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::projectile::{Projectile, get_lerp_value, safe_normalize};

/// Every kind `DefaultToKite` rows (`Projectile.cs:7933-7936`/
/// `:8090-8094`/`:8105-8109`/`:8186-8190`/`:8199-8203`/`:8218-8222`/
/// `:8232-8236`): 766-771, 822-824, 826-830, 838-840, 843-846, 850,
/// 852-853.
pub const KITE_KINDS: [u16; 24] = [
    766, 767, 768, 769, 770, 771, 822, 823, 824, 826, 827, 828, 829, 830, 838,
    839, 840, 843, 844, 845, 846, 850, 852, 853,
];

/// `Main.OffsetsPlayerOnhand` (`Main.cs:510-531`, 1.4.6.2) — the 20-row
/// hand offset table `Player.GetArmPosition` reads (`bodyFrame.Y / 56`;
/// the port's `body_frame` IS the row, the aiStyle-100 precedent).
const OFFSETS_PLAYER_ONHAND: [(f32, f32); 20] = [
    (6.0, 19.0), (5.0, 10.0), (12.0, 10.0), (13.0, 17.0), (12.0, 19.0),
    (5.0, 10.0), (7.0, 17.0), (6.0, 16.0), (6.0, 16.0), (6.0, 16.0),
    (6.0, 17.0), (7.0, 17.0), (7.0, 17.0), (7.0, 17.0), (8.0, 17.0),
    (9.0, 16.0), (9.0, 12.0), (8.0, 17.0), (7.0, 17.0), (7.0, 17.0),
];

/// `ItemID.Sets.IsAKite` (`ItemID.cs:155`, 1.4.6.2) — the 24 kite item ids
/// the mount-54 `ApplyItemPositionOffsetFromMount` arm checks.
const IS_A_KITE_ITEMS: [u16; 24] = [
    4367, 4368, 4369, 4370, 4371, 4379, 4610, 4611, 4612, 4613, 4648, 4649,
    4650, 4651, 4669, 4670, 4671, 4674, 4675, 4676, 4677, 4681, 4683, 4684,
];

/// `Player.GetArmPosition` (`Player.cs:51298-51318`, 1.4.6.2) — the kite
/// anchor (`AI_160_Kites` `:49325`). `bodyFrame` is the 40x56 sheet
/// (`body_frame` is the `bodyFrame.Y / 56` row) and `gravDir` stays 1 in
/// the port (the flip at `:51305-51308` never fires). `item_animation` is
/// the raw `player.itemAnimation > 0` state the mount-54
/// `ApplyItemPositionOffsetFromMount` (`:52109-52278`) kite arm
/// (`:52192-52195`) reads.
pub(crate) fn get_arm_position(pl: &crate::player::Player, item_animation: i32) -> Vec2 {
    let row = OFFSETS_PLAYER_ONHAND[(pl.body_frame as usize).min(19)];
    let mut vector = Vec2::new(row.0, row.1) * 2.0;
    // `:51301-51304` — the facing mirror to `bodyFrame.Width` (40).
    if pl.facing != 1 {
        vector.x = 40.0 - vector.x;
    }
    // `:51305-51308` — the gravDir flip never fires (gravDir = 1).
    // `:51309` — the body frame vs hitbox delta (`bodyFrame.Height` = 56).
    vector -= Vec2::new(40.0 - pl.width, 56.0 - pl.base_height()) / 2.0;
    // `:51310` — MountedCenter - (width, BaseHeight)/2 + vector.
    let (mcx, mcy) = pl.mounted_center();
    let mut pos = Vec2::new(mcx, mcy) - Vec2::new(pl.width, pl.base_height()) / 2.0 + vector;
    if pl.mount.is_active() && pl.mount.kind() == 52 {
        // `:51311-51315` — the mount-52 hitbox shift + the (12*dir, -12) nudge.
        pos.y -= pl.mount.player_offset_hitbox() as f32;
        pos += Vec2::new(12.0 * pl.facing as f32, -12.0);
    }
    // `:51316` — `ApplyItemPositionOffsetFromMount(ref pos)`: only mount 54
    // shifts the point. A kite item is useStyle 1 / holdStyle 0 / IsAKite,
    // so it falls to the `:52192-52195` arm: (4, -4) * Directions when the
    // swing is active (`itemAnimation > 0`; a holdStyle row would also arm
    // `flag2`).
    let hold = item_animation <= 0
        && crate::registry::get(pl.held_item_kind).map_or(0, |d| d.hold_style) > 0;
    if pl.mount.is_active()
        && pl.mount.kind() == 54
        && (item_animation > 0 || hold)
        && IS_A_KITE_ITEMS.contains(&pl.held_item_kind)
    {
        pos += Vec2::new(4.0 * pl.facing as f32, -4.0);
    }
    // `:51317` — RotatedRelativePoint(pos).
    pl.rotated_relative_point(pos, 0)
}

/// The app-level per-tick reads `AI_160_Kites`/`KiteLogic` take from
/// `Main.player[owner]`'s item state (the pool cannot borrow the App).
/// The world-sim pass feeds it through `set_kite_context` (the
/// `set_spear_owner` pattern); the live player fields (channel, facing,
/// buffs, heldProj) ride the dispatch's `&mut Player` directly (the
/// baby-bird precedent).
#[derive(Clone, Copy, Debug)]
pub struct KiteContext {
    /// `player.inventory[player.selectedItem].shoot` (`:49296`) — 0
    /// when the held slot is empty or shoots nothing.
    pub selected_shoot: u16,
    /// `player.itemAnimation` (`:49351`) — the port's swing timer in
    /// ticks (the `ticks_of` convention, `world_sim/editing.rs`).
    pub item_animation: i32,
    /// `player.controlUseItem` (`:49351`) — the raw use button (the
    /// flail `control_use_item` precedent, NOT the channel latch).
    pub control_use_item: bool,
}

/// `WorldGen.InAPlaceWithWind(position, width, height)`
/// (`WorldGen.cs:88437-88442` → `:88454-88479`): the tile rect the box
/// covers, the wind-blown height gate (`DoesWindBlowAtThisHeight`
/// `:88444-88452`, the REMIX flip) and the per-cell liquid/wall refusal.
/// The pool holds no `Wind` struct — the world's `world_surface` +
/// seed flags carry the same state (`tr_core::wind::Wind`'s fields).
/// Residual 7 fix: the C# `InWorld` guard (`:88464`) SKIPS out-of-world
/// cells — only an in-world null tile refuses (`:88471-88474`, never
/// occurs with the `Main.tile` allocation); the port's `World::tile`
/// answers `None` out of bounds, so `None` continues (the old
/// refuse-on-`None` folded every edge-of-map kite calm).
fn in_a_place_with_wind(world: &World, pos: Vec2, w: f32, h: f32) -> bool {
    // `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`): `(int)vec.X >> 4`
    // — truncate toward zero, then arithmetic shift (floor), so a
    // negative coordinate stays on its floor tile (-17 -> -2, not -1).
    let x = (pos.x as i32) >> 4;
    let y = (pos.y as i32) >> 4;
    let x2 = ((pos.x + w) as i32) >> 4;
    let y2 = ((pos.y + h) as i32) >> 4;
    let (ww, hh) = (1 + x2 - x, 1 + y2 - y);
    let mut blows = (y as f64) < world.world_surface;
    if world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
        blows = !blows;
    }
    if !blows {
        return false;
    }
    for i in 0..ww {
        for j in 0..hh {
            // `:88464` — `if (WorldGen.InWorld(x + i, y + j))`: the
            // out-of-world cell is SKIPPED, not a refusal.
            let Some(t) = world.tile(x + i, y + j) else {
                continue;
            };
            if t.liquid > 0 || (t.wall > 0 && !tr_core::wind::wall_allows_wind(t.wall)) {
                return false;
            }
        }
    }
    true
}

/// `GetCollisionParams`' kite arms (`Projectile.cs:19912-19935`): the
/// tall collision boxes (34/58/38/22 px) anchored at 0.75 — the rest
/// keep the stock box at 0.5.
fn collision_params(kind: u16, w: f32, h: f32) -> (f32, f32, Vec2) {
    match kind {
        771 | 822 | 823 | 843 | 845 | 846 | 852 => (w, 34.0, Vec2::splat(0.75)),
        824 | 839 | 840 | 850 | 853 => (w, 58.0, Vec2::splat(0.75)),
        826 | 830 | 838 => (w, 38.0, Vec2::splat(0.75)),
        827 | 828 | 829 | 844 => (w, 22.0, Vec2::splat(0.75)),
        _ => (w, h, Vec2::splat(0.5)),
    }
}

/// The port's death convention (`Projectile::kill`, the aiStyle-155
/// precedent): latch `kill_time_left`, deactivate, zero the life.
/// `Projectile.cs:71767-71772` — `Kill()` returns at once when `!active`,
/// so a second kill in the same tick (a reel/gate kill followed by the
/// blocked-move toy-breaker `Kill()`, `:17922-17925`) is a no-op instead
/// of overwriting the latched `kill_time_left`.
fn kill(p: &mut Projectile) {
    if !p.active {
        return;
    }
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `AI_160_Kites` (`Projectile.cs:49286-49330`) + `KiteLogic`
/// (`:49332-49561`) on one slot, ONE sub-step. `num_updates` is the C#
/// `numUpdates` the sub-step body sees (`sub_steps - 2 - sub`, the
/// ai001_c precedent — the decrement at `:16712` runs BEFORE `AI()`).
/// `who_am_i` is the pool slot index (`base.whoAmI`, the dragon
/// precedent). `scene` is the pool's `(WindForVisuals,
/// timeForVisualEffects, cloudAlpha, GlobalTimeWrappedHourly)`.
///
/// Movement: the arm owns its `HandleMovement` half (the flail
/// precedent — the slot never integrates twice). The blocked-move
/// chain EXCLUDES aiStyle 160 (`:18414`), so a kite slides on tiles
/// (the `TileCollision` axis zeroing) and never dies on contact except
/// the `BreaksFromToyBreaker` tile-740 arm (`:17922`, 1.4.6.2).
pub(crate) fn kite_step(
    p: &mut Projectile,
    world: &World,
    player: Option<&mut crate::player::Player>,
    ctx: &KiteContext,
    scene: (f32, f64, f32, f32),
    rng: &mut dyn DropRng,
    local_owner: u8,
    num_updates: i32,
    who_am_i: i32,
) {
    // `Projectile.cs:49288` (1.4.6.2) — `Player player = Main.player[owner]`.
    // The pool's `&mut Player` link is the LOCAL player (`app.player`), so it
    // is the owner's player ONLY for a locally owned slot
    // (`p.owner == local_owner`). A foreign owner's state lives in
    // `App::remote_players` and is not threaded here (the out-of-world
    // guard's BLOCKED-CROSSFILE note in `projectile.rs`), so the owner is
    // unresolved (the medusa-ray `player.filter` precedent). The local
    // inventory snapshot `ctx` (`selected_shoot`/`control_use_item`/
    // `item_animation`) is `Main.player[owner]`'s for the same reason and
    // is only consulted on the resolved path below.
    let local = p.owner == local_owner;
    let owner_pl = player.filter(|_| local);
    // `:49290` — the life refresh runs for EVERY owner ahead of the kill
    // gates and ahead of the generic owner-inactive kill (`:16792`, which
    // in the C# runs AFTER `AI()`). The unresolved-owner kill below thus
    // latches `kill_time_left = 60` (the C# `Kill_Inner` captures
    // `timeLeft` after this pin).
    p.time_left = 60;
    let Some(pl) = owner_pl else {
        // Unresolved owner: the generic owner-inactive kill (`:16792`).
        // `HandleMovement` still runs (`:17025` precedes the `!active`
        // return `:17037`) — the dying kite integrates one final step.
        kill(p);
        kite_move(p, world, rng, local_owner);
        return;
    };
    // `:49289` — the held-proj pin (the resolved owner's player only).
    pl.held_proj = who_am_i;
    // `:49291-49316` — the kill gates (the else-if chain all set the
    // same flag — the OR form is equivalent; the distance gate runs
    // only when none fired).
    let mut flag = pl.cced() || pl.no_items;
    if !flag {
        flag = ctx.selected_shoot != p.kind;
    }
    if !flag {
        flag = pl.pulley;
    }
    if !flag {
        flag = pl.dead;
    }
    if !flag {
        let (pcx, pcy) = pl.center();
        flag = Vec2::new(pcx, pcy).distance(Vec2::from(p.center())) > 2000.0;
    }
    if flag {
        kill(p);
        // The C# `return` lands in `Update`, which still runs
        // `HandleMovement` (`:17025`) before the `!active` return
        // (`:17037`) — the dying kite integrates one final step.
        kite_move(p, world, rng, local_owner);
        return;
    }
    // `:49317-49325` (1.4.6.2) — the KiteFlyingInfo: BobOffset 0,
    // WindInWorld, CloudAlpha, GlobalTimeWrappedHourly, CanReelThroughBlocks
    // true; the anchor is `player.GetArmPosition()` (`:51298-51318`), not
    // the bare `MountedCenter`.
    let anchor = get_arm_position(pl, ctx.item_animation);
    kite_logic(p, world, pl, ctx, scene, anchor, rng, local, num_updates);
    // `:49326-49329` — the kite-luck buff gate (runs even on the
    // early-return sub-steps — the C# `return` is KiteLogic's, not
    // AI_160's). `ApplyBuffTo` → `player.AddBuff(383, 12)`.
    if local && p.local_ai[1] < 1.0 && p.pos.y + p.h < pl.y {
        pl.buffs.add_buff(383, 12);
    }
    // `HandleMovement` (`:17025`) — the kite's slide half. The C# runs it
    // BEFORE the `!active` return (`:17037`), so a slot the reel kill just
    // ended still integrates one final step (the `kill_step` convention).
    kite_move(p, world, rng, local_owner);
}

/// `KiteLogic` (`Projectile.cs:49332-49561`) — the reel counter, the
/// length-change cue latch, the wind hover, the anchor reel and the
/// frame machine. See the module doc for the sub-step contract.
fn kite_logic(
    p: &mut Projectile,
    world: &World,
    pl: &mut crate::player::Player,
    ctx: &KiteContext,
    scene: (f32, f64, f32, f32),
    anchor: Vec2,
    rng: &mut dyn DropRng,
    local: bool,
    num_updates: i32,
) {
    let (wind_visual, _visual_time, cloud_alpha, global_time) = scene;
    // `:49335-49338` — the parameter ladder.
    let flag = p.owner == 255;
    let num = 4.0f32;
    let num2 = 500.0f32;
    let num3 = num2 / 2.0;
    // `:49339-49360` — the reel counter (local owner, settled extra
    // updates only). The channel reels IN (−5), the use button with no
    // item animation reels OUT (+5); the 4..500 clamp; the length
    // change flags the net sync.
    if local && p.extra_updates == 0 {
        let num4 = p.ai[0];
        if p.ai[0] == 0.0 {
            p.ai[0] = num3;
        }
        let mut num5 = p.ai[0];
        if pl.channel {
            num5 -= 5.0;
        }
        if ctx.control_use_item && ctx.item_animation == 0 {
            num5 += 5.0;
        }
        p.ai[0] = num5.clamp(num, num2);
        if num4 != p.ai[0] {
            p.net_update = true;
        }
    }
    // `:49361-49377` — the length-change cue latch: the first sight
    // pins localAI[2] silently; every later change re-arms the 30-tick
    // cooldown and plays Item192 at the kite pitch (the static
    // `Projectile.kiteSoundPitch` — the port rides the pitchOffset,
    // the module doc). The owner-255 flag refuses the play.
    if p.local_ai[2] == 0.0 {
        p.local_ai[2] = p.ai[0];
    } else if p.local_ai[2] != p.ai[0] {
        p.local_ai[2] = p.ai[0];
        if p.sound_delay == 0 {
            p.sound_delay = 30;
            let pitch = (p.local_ai[2] - num) / (num2 - num) * -0.12 + 0.06;
            if !flag {
                p.wants_sound = Some((2, 192, pl.x, pl.y, pitch, 1.0));
            }
        }
    }
    // `:49378-49381` — the per-sub-step cooldown tick (the pool's
    // once-per-update decrement at `:16778-16781` runs IN ADDITION — the C#
    // has both).
    if p.sound_delay > 0 {
        p.sound_delay -= 1;
    }
    // `:49382-49385` — the first tick's 60th sub-step settles the
    // extra updates; every later tick is a single sub-step.
    if num_updates == 1 {
        p.extra_updates = 0;
    }
    // `:49387-49394` — the wind read + the 300-cap wind counter.
    let mut num6 = 0.0f32;
    if in_a_place_with_wind(world, p.pos, p.w, p.h) {
        num6 = wind_visual;
    }
    let value = num6.abs() >= 0.2;
    p.local_ai[0] = (p.local_ai[0] - if value { 1.0 } else { -1.0 }).clamp(0.0, 300.0);
    // `:49395-49408` — the hover target: the wind X + the global-time
    // sine bob (the cloud lift), the storm squash, the 3+7·cloud pull.
    let num7 = get_lerp_value(0.2, 0.5, num6.abs()) * 0.5;
    let center0 = Vec2::from(p.center());
    // BobOffset is 0 (`:49319`); `Math.Sin` widens the float sum to double.
    let bob = (global_time as f64).sin() as f32;
    let mut vector = Vec2::new(num6, bob + cloud_alpha * 5.0) * 25.0;
    if cloud_alpha > 0.0 && num6.abs() >= cloud_alpha / 2.0 && vector.y > 0.0 {
        vector.y *= 1.0 - num6.abs() * 2.0;
    }
    let center = center0 + vector;
    let mut value2 = safe_normalize(center - center0) * (3.0 + cloud_alpha * 7.0);
    if num7 == 0.0 {
        value2 = Vec2::ZERO;
    }
    // `:49409-49413` — the unsettled sub-steps rewind the move and
    // return (KiteLogic's return — AI_160's buff gate still runs).
    if p.extra_updates > 0 {
        p.pos -= p.vel;
        return;
    }
    // `:49414-49432` — the hover steer: the 5..10 eased blend toward
    // the wind pull (the Y restore keeps the gravity lane separate),
    // the lift/gravity pair, the ±2 clamp, the below-target catch-up.
    let num8 = center0.distance(center);
    let lerp_value = get_lerp_value(5.0, 10.0, num8);
    let y = p.vel.y;
    if num8 > 10.0 {
        // A04-0157 / `:49419` — XNA `Vector2.Lerp` is `a + (b - a) * t`, not
        // glam's `Vec2::lerp` (`a*(1-t) + b*t`, differs by up to 1 ULP).
        p.vel = p.vel + (value2 - p.vel) * (0.075 * lerp_value);
    }
    p.vel.y = y;
    p.vel.y -= num7;
    p.vel.y += 0.02 + num7 * 0.25;
    p.vel.y = p.vel.y.clamp(-2.0, 2.0);
    if center0.y + p.vel.y < center.y {
        // `Lerp(vy, vy + num7 + 0.01, 0.75)` — the below-target catch-up.
        p.vel.y = p.vel.y + (p.vel.y + num7 + 0.01 - p.vel.y) * 0.75;
    }
    if p.vel.x.abs() > 0.02 {
        p.vel.x *= 0.98;
    }
    // `:49433-49470` — the anchor reel: past the string length the
    // kite snaps the overflow toward the arm (through blocks — the
    // KiteFlyingInfo flag), the sway adds, and the fully-reeled local
    // kite dies (the afk resets are the module-doc skip).
    let num9 = center0.distance(anchor);
    let num10 = p.ai[0];
    let flag2 = num9 > num10;
    let flag3 = num9 > num10 - 2.0;
    if flag2 {
        let vector2 = (anchor - center0).normalize();
        let vector3 = vector2 * (num9 - num10);
        // CanReelThroughBlocks true — the centre snap, no collision.
        let c = center0 + vector3;
        p.pos = c - Vec2::new(p.w * 0.5, p.h * 0.5);
        let mut flag4 = vector2.y < 0.8 || num7 > 0.0;
        if num7 == 0.0 && p.vel.x.abs() < 0.05 {
            flag4 = false;
        }
        p.vel.y += vector2.y * 0.05;
        if flag4 {
            p.vel.y -= 0.15;
        }
        p.vel.x += vector2.x * 0.2;
        if num10 == num && local {
            // `:49465-49466` — the fully-reeled kill zeroes BOTH afk
            // counters (W4-d16 residual 8 — the auto-kite re-arms after
            // another afk minute, not instantly).
            pl.afk_counter = 0;
            pl.afk_counter_for_kiting = 0;
            kill(p);
            return;
        }
    }
    // `:49471-49477` — the life pin + the facing turn (the wide-side gate
    // calls `player.ChangeDir(dir)`; the port routes it through the shared
    // helper so the composite-arm / itemRotation / itemLocation mirror
    // `:42512-42515` (`Player.cs`) runs too — a bare `facing` write would drop it; the
    // helper's pulley-2 snap is unreachable, the pulley gate killed above).
    p.time_left = 2;
    let vector5 = Vec2::from(p.center()) - anchor;
    let dir = if vector5.x > 0.0 { 1 } else { -1 };
    if vector5.x.abs() > vector5.y.abs() / 2.0 {
        pl.change_dir(world, dir);
    }
    // `:49478-49492` — the rotation: the calm-rest damp vs the
    // anchor-facing + π/4 (the left-facing −π/2·direction flip) + the
    // velocity-X lean.
    let vector6 = safe_normalize(anchor - Vec2::from(p.center()));
    let flag5 = num7 == 0.0 && p.vel.y >= 0.02 && !flag3;
    if flag5 {
        p.rot *= 0.95;
    } else {
        let mut num11 = (-vector6).y.atan2((-vector6).x) + std::f32::consts::FRAC_PI_4;
        if p.sprite_direction == -1 {
            num11 -= std::f32::consts::FRAC_PI_2 * pl.facing as f32;
        }
        p.rot = num11 + p.vel.x * 0.05;
    }
    // `:49493` — the rest accumulator (the buff gate's < 1 read).
    p.local_ai[1] = (p.local_ai[1] + if flag5 { 1.0 } else { -1.0 } * 0.005).clamp(0.0, 1.0);
    // `:49494-49559` — the per-kind frame machine. The 824/839/840/853
    // wind-flap is the machine's ONLY RNG draw (`Next(4)`, `:49538`).
    let num12 = p.vel.length();
    match p.kind {
        771 | 822 | 823 | 827 | 830 | 838 | 843 | 844 | 845 | 846 | 850 | 852 => {
            p.frame = 0;
        }
        828 | 829 => {
            p.frame = if num12 < 6.0 { 1 } else { 0 };
        }
        826 => {
            p.frame = p.ai[1] as i32;
        }
        824 | 839 | 840 | 853 => {
            if num7 < 0.15 {
                p.frame = 0;
            } else {
                p.frame_counter += 1;
                if p.frame_counter as f32 > (1.0 - num7) * 10.0 {
                    p.frame_counter = 0;
                    p.frame = rng.next_range(0, 4);
                }
            }
        }
        _ => {
            p.frame = if num12 < 3.0 {
                0
            } else if num12 < 5.0 {
                1
            } else if num12 < 7.0 {
                2
            } else {
                3
            };
        }
    }
    // `:49560` — the sprite facing follows the owner (post-ChangeDir).
    p.sprite_direction = pl.facing;
}

/// The kite's `HandleMovement` half (`Projectile.cs:17483-19885` +
/// `UpdatePosition` `:20454-20467`): the resized collision box
/// (`GetCollisionParams`), the `TileCollision` slide (fallThrough true
/// — kites are not pets), the wet velocity scale (the blocked axes
/// keep their full value, `:17642-17655`), the slope follow-up, then
/// the wet/dry integrate. The dry arm splits a move longer than
/// `min(colW,colH).clamp(3,16)` (= 4 px for a 4x4 kite) into <=4 px hoik
/// sub-steps plus a final slope pass (`:17702-17845`), else one pass
/// (`:17849`). A blocked move — the post-move velocity differs from
/// `lastVelocity` (`:17888-17900`) OR any slope pass shifted the box or the
/// velocity (`flag`, `:17485`) — first runs the `BreaksFromToyBreaker`
/// sweep against `TileID.Sets.BreaksToys` (tile 740) and kills on a changed
/// result (`Projectile.cs:17922-17925`, 1.4.6.2), then consumes the
/// `Next(3)` cut roll (`:17964`, 1.4.6.2) — the FIRST `&&` operand, so it
/// is drawn even when the toy kill just fired or the kite's `damage == -1`
/// skips the cut body. The `Collision.SwitchTiles` pair
/// (objType 4: `:17805` per hoik step, `:19883` the tail) parks on the
/// boulder slot for the world-sim drain (the boulder precedent). The
/// per-type bounce chain
/// EXCLUDES aiStyle 160 (`:18414`) — no bounce; the toy-breaker arm is the
/// only blocked-move kill. The wet velocity scale branches on the latched
/// `shimmer_wet` / `honey_wet` flags (`:17628-17668`, 1.4.6.2:
/// 0.375 / 0.25 / 0.5).
fn kite_move(p: &mut Projectile, world: &World, rng: &mut dyn DropRng, local_owner: u8) {
    let last = p.vel;
    // `:17023-17025` — `oldPosition` latches immediately before
    // `HandleMovement`; the `:19879` tail pad scan compares against it.
    let old_pos = p.pos;
    let (col_w, col_h, anchor) = collision_params(p.kind, p.w, p.h);
    let center = Vec2::from(p.center());
    let mut vector = center - Vec2::new(col_w, col_h) * anchor;
    let mut wet_vel = p.vel;
    // `:17485` — the `flag` accumulator: EVERY slope pass that shifts the box
    // position or the velocity marks the move blocked, not only the final
    // `lastVelocity` compare (`:17912`). `:17964` draws the `Next(3)` on
    // `flag`, so a slope that snaps the box without touching the velocity
    // still rolls it (the wet arm `:17690-17705`, the hoik steps
    // `:17779-17794`, the post-loop pass `:17839-17853`, the single pass
    // `:17886-17900`). `flag2` (`:17486`) = the hoik loop ran — it
    // suppresses the tail `:19879` pad scan.
    let mut blocked = false;
    let mut hoik_ran = false;
    if p.tile_collide {
        if p.wet {
            // `:17612-17655` — the wet arm: one `TileCollision` pass,
            // then the scaled `wetVelocity` (the blocked axes keep their
            // full value), then the slope follow-up (`:17656-17698`).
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
            // `:17628-17668` (1.4.6.2) — the wet scale branches on the
            // LATCHED `shimmerWet` / `honeyWet` flags (the projectile_wet
            // writer): 0.375 / 0.25 / else 0.5. The blocked axes keep the
            // resolved velocity (`:17633-17640`, `:17647-17654`,
            // `:17661-17668`).
            let f = if p.shimmer_wet {
                0.375
            } else if p.honey_wet {
                0.25
            } else {
                0.5
            };
            wet_vel = p.vel * f;
            if p.vel.x != last.x {
                wet_vel.x = p.vel.x;
            }
            if p.vel.y != last.y {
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
            // `:17690-17705` — the wet arm's `flag` writes.
            if vector.x != sc.pos[0]
                || vector.y != sc.pos[1]
                || p.vel.x != sc.vel[0]
                || p.vel.y != sc.vel[1]
            {
                blocked = true;
            }
            // `:17706-17710` — the box snaps to the slope result; the delta
            // keeps the position offset. `vector` carries the post-pass box
            // for the `:17922` toy-breaker sweep.
            let delta = p.pos - vector;
            vector = Vec2::new(sc.pos[0], sc.pos[1]);
            p.pos = vector + delta;
            p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
        } else {
            // `:17702-17710` — the sub-step size: min(colW,colH) clamped
            // to 3..16 (4 for every kite).
            let num2 = (col_w.min(col_h) as i32).clamp(3, 16) as f32;
            if p.vel.length() > num2 {
                // `:17711-17846` — the hoik step loop (`light_movement`):
                // the probe fixes the axis, each step resolves <=num2 px,
                // and the per-step slope pass keeps the position's offset
                // from the collision box.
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
                    // `:17748` — `vector9` snapshots the box top-left for the
                    // step's SwitchTiles compare (`:17803`).
                    let vector9 = vector;
                    let num6 = num3.min(num2);
                    num3 -= num6;
                    let tc = crate::collision::tile_collision(
                        world,
                        [vector.x, vector.y],
                        [vector8.x * num6, vector8.y * num6],
                        col_w,
                        col_h,
                        true,
                        true,
                    );
                    let v10 = Vec2::new(tc.vel[0], tc.vel[1]);
                    vector += v10;
                    p.vel = v10;
                    // `:17744-17786` — the per-step slope pass.
                    let sc = crate::collision::slope_collision(
                        world,
                        [vector.x, vector.y],
                        [p.vel.x, p.vel.y],
                        col_w,
                        col_h,
                        true,
                    );
                    // `:17779-17794` — the step's `flag` writes.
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
                    // `:17803-17806` — the per-step `SwitchTiles` (objType 4)
                    // when the box moved and the owner is local. Every kite is
                    // `null` in `ProjectileID.Sets.ForcePlateDetection`
                    // (`ProjectileID.cs:297-364`), so `flag4` is false. Parked
                    // for the world-sim drain (the boulder precedent).
                    if p.owner == local_owner && vector != vector9 {
                        p.wants_boulder_switches.push((
                            vector.x, vector.y, vector9.x, vector9.y,
                            col_w as i32, col_h as i32, 4,
                        ));
                    }
                    // `:17802` — `flag2`: the hoik loop ran.
                    hoik_ran = true;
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
                // `:17803-17845` — the final slope pass.
                let sc = crate::collision::slope_collision(
                    world,
                    [vector.x, vector.y],
                    [p.vel.x, p.vel.y],
                    col_w,
                    col_h,
                    true,
                );
                // `:17839-17853` — the post-loop `flag` writes.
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
                // `:17849-17892` — the single collision + slope pass.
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
                // `:17886-17900` — the single pass's `flag` writes.
                if vector.x != sc.pos[0]
                    || vector.y != sc.pos[1]
                    || p.vel.x != sc.vel[0]
                    || p.vel.y != sc.vel[1]
                {
                    blocked = true;
                }
                // `:17902-17906` — the box snaps to the slope result; the
                // delta keeps the position offset. `vector` carries the
                // post-pass box for the `:17922` toy-breaker sweep.
                let delta = p.pos - vector;
                vector = Vec2::new(sc.pos[0], sc.pos[1]);
                p.pos = vector + delta;
                p.vel = Vec2::new(sc.vel[0], sc.vel[1]);
            }
        }
    }
    // `:17912-17919` — a changed post-move velocity marks the move blocked;
    // so does any slope pass that shifted the box or the velocity (`flag`,
    // `:17485`). `:17922-17925` (1.4.6.2) kills a toy-breaking projectile
    // whose swept box meets `TileID.Sets.BreaksToys` (`TileID.cs:145` —
    // tile 740); every kite kind is in `ProjectileID.Sets.BreaksFromToyBreaker`
    // (`ProjectileID.cs:27`). `:17964` then draws the `Next(3)` cut roll
    // (the FIRST `&&` operand — consumed even when the toy kill just fired
    // or the trailing owner/damage gates skip the cut body, which stays
    // unported).
    if blocked || p.vel != last {
        if KITE_KINDS.contains(&p.kind) {
            let toy_hit = crate::collision::any_collision_with_specific_tiles(
                world,
                [vector.x, vector.y],
                [last.x, last.y],
                col_w,
                col_h,
                |kind| kind == 740,
                false,
            );
            if toy_hit != [last.x, last.y] {
                kill(p);
            }
        }
        let _ = rng.next_range(0, 3);
    }
    // `UpdatePosition` (`:20460-20467`): wet integrates the scaled
    // velocity, dry the full velocity.
    p.pos += if p.wet { wet_vel } else { p.vel };
    // `:19879-19884` — the tail `SwitchTiles` (objType 4): `!flag2`
    // (`hoik_ran`), a moved box, the local owner and `tileCollide | flag5`
    // (flag5 = false for every kite). The scan box's top-left is
    // `position + Size/2 - (colW,colH) * anchor` (`:19882-19883`). Parked for
    // the world-sim drain (the boulder precedent).
    if !hoik_ran && p.owner == local_owner && p.tile_collide && p.pos != old_pos {
        let v25 = Vec2::new(
            p.w * 0.5 - col_w * anchor.x,
            p.h * 0.5 - col_h * anchor.y,
        );
        p.wants_boulder_switches.push((
            p.pos.x + v25.x, p.pos.y + v25.y, old_pos.x + v25.x, old_pos.y + v25.y,
            col_w as i32, col_h as i32, 4,
        ));
    }
}

#[cfg(test)]
mod w4_d16_160_tests {
    //! W4-d16 — aiStyle 160 (`AI_160_Kites` `Projectile.cs:49286-49330` +
    //! `KiteLogic` `:49332-49561`, the dispatch `:37216-37219`, the
    //! `DefaultToKite` row `:10800-10807`). WRITTEN NOT RUN (code-only
    //! mode). The row, the kill gates, the reel counter + the Item192
    //! pitch latch, the sub-step settle + rewind, the frame machine's
    //! `Next(4)` census, the buff gate, the dispatch wiring.
    use super::*;
    use crate::npc::Npc;
    use crate::projectile::{FlailInputs, ProjectilePool, YoyoInputs, proj_data, proj_frames};

    struct CensusRng {
        ranges: Vec<(i32, i32)>,
        floats: usize,
    }
    impl DropRng for CensusRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            min
        }
        fn next_float(&mut self) -> f32 {
            self.floats += 1;
            0.0
        }
    }
    fn census() -> CensusRng {
        CensusRng { ranges: Vec::new(), floats: 0 }
    }

    fn world() -> World {
        // The player spawns high (row 20) so the hovering kite sits
        // ABOVE worldSurface (row 50) — the wind-blown height gate
        // (`DoesWindBlowAtThisHeight`) the flap census needs.
        let mut w = World::new("t".into(), 300, 200);
        w.spawn_y = 20;
        w
    }

    /// A settled kite (extraUpdates 0, the string at the 250 default)
    /// hovering 100 px above the player's centre.
    fn kite(w: &World, pl: &crate::player::Player) -> Projectile {
        let d = proj_data(766).unwrap();
        let mut p = Projectile::default();
        p.active = true;
        p.kind = 766;
        p.owner = 0;
        p.w = d.w;
        p.h = d.h;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.max_penetrate = d.penetrate;
        p.tile_collide = d.tile_collide;
        p.extra_updates = 0;
        p.ai[0] = 250.0;
        p.local_ai[2] = 250.0;
        let (pcx, pcy) = pl.center();
        p.pos = Vec2::new(pcx - p.w * 0.5, pcy - 100.0 - p.h * 0.5);
        p
    }

    fn ctx() -> KiteContext {
        KiteContext { selected_shoot: 766, item_animation: 0, control_use_item: false }
    }

    /// The row (`DefaultToKite`, `Projectile.cs:10800-10807`).
    #[test]
    fn w4_d16_160_the_row_matches_default_to_kite() {
        for &kind in KITE_KINDS.iter() {
            let d = proj_data(kind).unwrap();
            assert_eq!((d.w, d.h, d.ai_style), (4.0, 4.0, 160), "kind {kind}");
            assert_eq!(d.penetrate, -1);
            assert_eq!(d.extra_updates, 60, "the first tick's 61 sub-steps");
            assert!(d.tile_collide);
            assert_eq!(d.time_left, 3600);
        }
        // The sheets (`Main.cs:8918-8944`).
        assert_eq!(proj_frames(766), 4);
        assert_eq!(proj_frames(826), 3);
        assert_eq!(proj_frames(828), 2);
        assert_eq!(proj_frames(853), 4);
        assert_eq!(proj_frames(771), 1, "the wyvern keeps the stock 1");
        // The 822+ netImportant (`:8042` etc.); the 766-771 keep false.
        assert!(proj_data(822).unwrap().net_important);
        assert!(!proj_data(766).unwrap().net_important);
    }

    /// The kill gates (`:49291-49315`): a mismatched held shoot, the
    /// pulley, the death and the 2000-px leash each kill; the heldProj
    /// pin + the timeLeft refresh run ahead of them.
    #[test]
    fn w4_d16_160_the_kill_gates() {
        let w = world();
        let mut pl = crate::player::Player::spawn(&w);
        let mut p = kite(&w, &pl);
        // The held-shoot mismatch.
        let mut c = ctx();
        c.selected_shoot = 767;
        kite_step(&mut p, &w, Some(&mut pl), &c, (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert!(!p.active, "the shoot mismatch kills");
        assert_eq!(pl.held_proj, 3, "the heldProj pin precedes the gate");
        // The pulley.
        let mut p2 = kite(&w, &pl);
        pl.pulley = true;
        kite_step(&mut p2, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert!(!p2.active, "the pulley kills");
        pl.pulley = false;
        // The death.
        let mut p3 = kite(&w, &pl);
        pl.dead = true;
        kite_step(&mut p3, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert!(!p3.active, "the death kills");
        pl.dead = false;
        // The 2000-px leash.
        let mut p4 = kite(&w, &pl);
        p4.pos.x += 3000.0;
        kite_step(&mut p4, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert!(!p4.active, "the leash kills");
        // The unresolved owner folds the generic kill (`:16792`).
        let mut p5 = kite(&w, &pl);
        kite_step(&mut p5, &w, None, &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert!(!p5.active, "the orphan kill");
    }

    /// The reel counter (`:49339-49359`): the channel reels in −5, the
    /// use button (no item animation) reels out +5, the 4..500 clamp;
    /// the length change re-arms the 30-tick cooldown and queues Item192
    /// at the kite pitch (`:49361-49377`).
    #[test]
    fn w4_d16_160_the_reel_counter_and_cue() {
        let w = world();
        let mut pl = crate::player::Player::spawn(&w);
        let mut p = kite(&w, &pl);
        pl.channel = true;
        let mut rng = census();
        kite_step(&mut p, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut rng, 0, 3, 3);
        assert_eq!(p.ai[0], 245.0, "the channel reels in −5");
        assert_eq!(p.local_ai[2], 245.0, "the length latch follows");
        // The cue: soundDelay was 0 → 30, then the per-sub-step tick → 29.
        assert_eq!(p.sound_delay, 29);
        let (id, style, _, _, pitch, _vol) = p.wants_sound.expect("the Item192 cue");
        assert_eq!((id, style), (2, 192));
        let want = (245.0 - 4.0) / (500.0 - 4.0) * -0.12 + 0.06;
        assert!((pitch - want).abs() < 1e-6, "the kite pitch: {pitch} vs {want}");
        assert!(p.net_update, "the length change flags the sync");
        assert_eq!(rng.ranges, Vec::new(), "the reel draws nothing");
        // The use button reels out (the item animation must be 0).
        pl.channel = false;
        let mut c = ctx();
        c.control_use_item = true;
        let mut p2 = kite(&w, &pl);
        kite_step(&mut p2, &w, Some(&mut pl), &c, (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert_eq!(p2.ai[0], 255.0, "the use button reels out +5");
        // The 4 floor: a fully-reeled string clamps.
        let mut p3 = kite(&w, &pl);
        p3.ai[0] = 6.0;
        p3.local_ai[2] = 6.0;
        pl.channel = true;
        kite_step(&mut p3, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert_eq!(p3.ai[0], 4.0, "the 4 floor");
    }

    /// The first tick's sub-step contract (`:49382-49385`/`:49409-49413`):
    /// the numUpdates==1 sub-step settles extraUpdates to 0; the
    /// unsettled sub-steps rewind the move (`position -= velocity`) and
    /// skip the hover/reel body.
    #[test]
    fn w4_d16_160_the_substep_settle_and_rewind() {
        let w = world();
        let mut pl = crate::player::Player::spawn(&w);
        let mut p = kite(&w, &pl);
        p.extra_updates = 60;
        p.vel = Vec2::new(2.0, -1.0);
        let pos0 = p.pos;
        // numUpdates 59 (the FIRST sub-step): the rewind, no settle.
        kite_step(&mut p, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 59, 3);
        assert_eq!(p.extra_updates, 60, "only numUpdates==1 settles");
        // `:49409-49413` rewinds (`position -= velocity`) and the SAME
        // sub-step's `HandleMovement` integrates `position += velocity`
        // (`:17025`/`:20466`, which the arm always runs), so the dry move is
        // NET-ZERO.
        assert_eq!(p.pos, pos0, "the rewind is canceled by the same sub-step's integrate");
        assert_eq!(p.ai[0], 250.0, "the reel counter is gated on extraUpdates==0");
        // numUpdates 1: the settle.
        let mut p2 = kite(&w, &pl);
        p2.extra_updates = 60;
        kite_step(&mut p2, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 1, 3);
        assert_eq!(p2.extra_updates, 0, "the numUpdates==1 settle");
    }

    /// The frame machine's ONLY RNG draw (`:49525-49540`): the
    /// 824/839/840/853 wind-flap rolls `Next(4)` when the wind lift
    /// num7 ≥ 0.15 and the counter passes the (1−num7)·10 threshold.
    #[test]
    fn w4_d16_160_the_wind_flap_frame_census() {
        let w = world();
        let mut pl = crate::player::Player::spawn(&w);
        let mut p = kite(&w, &pl);
        p.kind = 824;
        // Wind 0.5 → num7 = GetLerpValue(0.2,0.5,0.5)*0.5 = 0.5; the
        // threshold (1−0.5)*10 = 5 — the counter must exceed 5.
        p.frame_counter = 5;
        let mut rng = census();
        // The held-shoot kill gate compares `selectedItem.shoot` to the
        // projectile kind (`:49296`), so the 824 kite needs its own ctx.
        let ctx824 = KiteContext { selected_shoot: 824, ..ctx() };
        // The kite must be in a wind-blown place: above worldSurface
        // (the test world's surface is height*0.25 = 50 rows = 800 px;
        // the kite hovers at pcy−100, well above).
        kite_step(&mut p, &w, Some(&mut pl), &ctx824, (0.5, 0.0, 0.0, 0.0), &mut rng, 0, 3, 3);
        assert_eq!(rng.ranges, vec![(0, 4)], "the Next(4) frame roll");
        assert_eq!(p.frame, 0, "census min 0");
        assert_eq!(p.frame_counter, 0, "the wrap resets the counter");
        // The calm wind (num7 0) pins frame 0 with NO draw.
        let mut p2 = kite(&w, &pl);
        p2.kind = 824;
        let mut rng2 = census();
        kite_step(&mut p2, &w, Some(&mut pl), &ctx824, (0.0, 0.0, 0.0, 0.0), &mut rng2, 0, 3, 3);
        assert_eq!(p2.frame, 0);
        assert_eq!(rng2.ranges, Vec::new(), "the calm flap draws nothing");
        // The default ladder: speed < 3 → frame 0 (the 766 kite).
        let mut p3 = kite(&w, &pl);
        p3.vel = Vec2::new(4.0, 0.0); // speed 4 → frame 1
        kite_step(&mut p3, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert_eq!(p3.frame, 1, "the 3..5 speed band");
    }

    /// The kite-luck buff gate (`:49326-49329`): the local owner's kite
    /// above the player's top with localAI[1] < 1 grants buff 383 for
    /// 12 ticks.
    #[test]
    fn w4_d16_160_the_luck_buff_gate() {
        let w = world();
        let mut pl = crate::player::Player::spawn(&w);
        let mut p = kite(&w, &pl);
        p.local_ai[1] = 0.0;
        kite_step(&mut p, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert!(pl.buffs.find_buff_index(383).is_some(), "the kite luck buff");
        // The foreign owner's kite grants nothing.
        let mut pl2 = crate::player::Player::spawn(&w);
        let mut p2 = kite(&w, &pl2);
        p2.owner = 1;
        kite_step(&mut p2, &w, Some(&mut pl2), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert!(pl2.buffs.find_buff_index(383).is_none(), "the owner gate");
    }

    /// Residual 7 — the aiStyle census: 155 is the mystic snake coil,
    /// 156 the Bat of Light (`AI_156_BatOfLight`, `Projectile.cs:52408`),
    /// the KITES are 160 (`AI_160_Kites`, the dispatch `:37216-37219`).
    /// The generic wind-physics tail (`ShouldUseWindPhysics`,
    /// `:22224-22259`) never serves aiStyle 160 — its case list stops at
    /// 106 — AND `Main.windPhysics` is false for the whole 1.4.5.8 tree
    /// (`Main.cs:1370`, no `= true` write anywhere): the kite's ONLY
    /// wind is `KiteLogic`'s `WindForVisuals` hover (`:49386-49395`).
    #[test]
    fn w4_d16_160_the_aistyle_census_and_the_wind_gate() {
        assert_eq!(proj_data(754).unwrap().ai_style, 155, "the coil");
        assert_eq!(proj_data(766).unwrap().ai_style, 160, "the kites");
        for &k in KITE_KINDS.iter() {
            assert_eq!(proj_data(k).unwrap().ai_style, 160, "kind {k}");
        }
    }

    /// Residual 7 — the wind-lift arm (`KiteLogic` `:49386-49432`): the
    /// 300-cap wind counter, the num7 lift vs the calm gravity, the
    /// storm squash and the ±2 clamp. Wind 0.5 → num7 = 0.5: the lift
    /// beats the 0.02 + num7·0.25 gravity and the kite climbs; calm →
    /// num7 = 0 and the +0.02 gravity sinks it.
    #[test]
    fn w4_d16_160_the_wind_lift_arm() {
        let w = world();
        let mut pl = crate::player::Player::spawn(&w);
        // Windy: the counter DRAINS (`localAI[0] - value.ToDirectionInt()`,
        // `:49394`), the velocity leans toward the wind target and the Y
        // lifts. GlobalTime −π/2 → sin = −1: the bob target sits 25 px
        // ABOVE the kite, so the below-target catch-up (`:49425-49428`)
        // does not fire and the raw lift/gravity pair shows
        // (−num7 + 0.02 + num7·0.25).
        let mut p = kite(&w, &pl);
        p.vel = Vec2::ZERO;
        p.local_ai[0] = 10.0;
        kite_step(
            &mut p, &w, Some(&mut pl), &ctx(),
            (0.5, 0.0, 0.0, -std::f32::consts::FRAC_PI_2), &mut census(), 0, 3, 3,
        );
        assert_eq!(p.local_ai[0], 9.0, "the |wind| >= 0.2 counter -1 (`:49394`)");
        assert!(p.vel.x > 0.0, "the wind steers +X: {}", p.vel.x);
        assert!(p.vel.y < 0.0, "the num7 lift beats gravity: {}", p.vel.y);
        // The counter caps at 300: CALM increments it (`-(-1)`), so 300
        // stays clamped at the cap.
        p.local_ai[0] = 300.0;
        kite_step(
            &mut p, &w, Some(&mut pl), &ctx(),
            (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3,
        );
        assert_eq!(p.local_ai[0], 300.0, "the 300 cap");
        // Calm: the counter RISES, num7 = 0 zeroes the steer, the +0.02
        // gravity sinks the kite (the below-target catch-up may add
        // num7 + 0.01 = 0.01 × 0.75 — still positive).
        let mut p2 = kite(&w, &pl);
        p2.vel = Vec2::ZERO;
        p2.local_ai[0] = 10.0;
        kite_step(&mut p2, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert_eq!(p2.local_ai[0], 11.0, "the calm counter +1");
        assert_eq!(p2.vel.x, 0.0, "num7 == 0 zeroes the wind steer (`:49405-49408`)");
        assert!(p2.vel.y > 0.0, "the calm gravity: {}", p2.vel.y);
        // The ±2 clamp: a fast-falling calm kite clamps to +2.
        let mut p3 = kite(&w, &pl);
        p3.vel = Vec2::new(0.0, 5.0);
        kite_step(&mut p3, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert!(p3.vel.y <= 2.0 + 0.01, "the ±2 clamp (`:49424`): {}", p3.vel.y);
        // The storm squash (`:49398-49401`): cloudAlpha 0.8 with
        // |wind| 0.5 >= 0.4 flips the bob's positive Y toward negative
        // (1 − 0.5·2 = 0) — the target Y loses the cloud lift.
        let mut p4 = kite(&w, &pl);
        p4.vel = Vec2::ZERO;
        // GlobalTime π/2 → sin = 1: vector.y = (1 + 0.8·5)·25 = 125
        // before the squash; the squash zeroes it (×(1 − 1) = 0).
        kite_step(
            &mut p4, &w, Some(&mut pl), &ctx(),
            (0.5, 0.0, 0.8, std::f32::consts::FRAC_PI_2), &mut census(), 0, 3, 3,
        );
        // With the Y target squashed to the kite's own Y the steer is
        // pure +X — the velocity's Y stays on the lift/gravity lane.
        assert!(p4.vel.x > 0.0, "the wind X survives the squash");
    }

    /// Residual 7 — `InAPlaceWithWind`'s refusals (`WorldGen.cs:88437-88479`):
    /// a liquid cell or a wind-blocking wall in the box kills the wind
    /// read (num6 = 0 → the calm lane); a WallID.Sets.AllowsWind wall passes;
    /// the below-surface height gate refuses; the out-of-world cells are
    /// SKIPPED (`:88464`'s InWorld guard — the residual-7 fix, the old
    /// port refused every edge-of-map kite).
    #[test]
    fn w4_d16_160_the_wind_place_gate() {
        let mut w = world();
        let mut pl = crate::player::Player::spawn(&w);
        // Near the LEFT edge so the out-of-world arm's kite stays inside
        // the 2000-px leash (the kill gate runs ahead of the wind read).
        pl.x = 30.0;
        let p0 = kite(&w, &pl);
        let (tx, ty) = ((p0.pos.x / 16.0) as i32, (p0.pos.y / 16.0) as i32);
        // The counter witness: `localAI[0] - value.ToDirectionInt()` (`:49394`)
        // DECREMENTS under a successful wind read and INCREMENTS on the calm
        // lane, so seed 10 and read 9 (wind) / 11 (refused).
        // The baseline: open air above the surface — the wind reads.
        let mut p = kite(&w, &pl);
        p.local_ai[0] = 10.0;
        kite_step(&mut p, &w, Some(&mut pl), &ctx(), (0.5, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert_eq!(p.local_ai[0], 9.0, "the open-air wind");
        // A liquid cell refuses (`:88471`).
        let i = w.index(tx, ty);
        w.tiles[i].liquid = 100;
        let mut p2 = kite(&w, &pl);
        p2.local_ai[0] = 10.0;
        kite_step(&mut p2, &w, Some(&mut pl), &ctx(), (0.5, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert_eq!(p2.local_ai[0], 11.0, "the liquid refusal");
        w.tiles[i].liquid = 0;
        // A wind-blocking wall refuses; wall 150 is BorealWoodFence
        // (`WallID.cs:369`), the first non-zero entry of
        // `WallID.Sets.AllowsWind` (`WallID.cs:54`).
        w.tiles[i].wall = 1;
        let mut p3 = kite(&w, &pl);
        p3.local_ai[0] = 10.0;
        kite_step(&mut p3, &w, Some(&mut pl), &ctx(), (0.5, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert_eq!(p3.local_ai[0], 11.0, "the wall refusal");
        w.tiles[i].wall = 150;
        let mut p4 = kite(&w, &pl);
        p4.local_ai[0] = 10.0;
        kite_step(&mut p4, &w, Some(&mut pl), &ctx(), (0.5, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert_eq!(p4.local_ai[0], 9.0, "the AllowsWind wall passes (`WallID.cs:54`)");
        w.tiles[i].wall = 0;
        // Below the surface: DoesWindBlowAtThisHeight refuses.
        let mut p5 = kite(&w, &pl);
        p5.local_ai[0] = 10.0;
        p5.pos.y = (w.world_surface as f32 + 10.0) * 16.0;
        kite_step(&mut p5, &w, Some(&mut pl), &ctx(), (0.5, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert_eq!(p5.local_ai[0], 11.0, "the height gate");
        // The out-of-world skip: a kite whose box [-17, -13] lies past the
        // left edge — Utils.ToTileCoordinates is `(int)x >> 4`, so the C#
        // box is tiles x ∈ {-2, -1} (WorldGen.cs:88439-88441) — still reads
        // the wind: the InWorld guard (`:88464`) skips both outside cells
        // instead of refusing. Tile 0 (in world) is NOT in that box, so a
        // wind-blocking wall there must not refuse either. The player
        // stands near the edge (pl.x = 30) so the kite stays inside the
        // 2000-px leash (the kill gate runs ahead of the wind read).
        let i0 = w.index(0, ty);
        w.tiles[i0].wall = 1;
        let mut p6 = kite(&w, &pl);
        p6.local_ai[0] = 10.0;
        p6.pos.x = -17.0;
        kite_step(&mut p6, &w, Some(&mut pl), &ctx(), (0.5, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert_eq!(p6.local_ai[0], 9.0, "the out-of-world cells skip (`:88464`)");
    }

    /// The dispatch wiring: a spawned kite with the context fed runs the
    /// machine (the heldProj pin + the life refresh); without the
    /// context the arm is inert (the pool-only no-op).
    #[test]
    fn w4_d16_160_the_dispatch_arms_the_kite() {
        let mut w = world();
        let mut pl = crate::player::Player::spawn(&w);
        let mut pool = ProjectilePool::new();
        let mut npcs: Vec<Npc> = Vec::new();
        let (pcx, pcy) = pl.center();
        let slot = pool
            .spawn_with_data_ai(766, pcx - 2.0, pcy - 100.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0)
            .unwrap();
        pool.set_kite_context(Some(ctx()));
        let mut rng = census();
        pool.update(
            &mut w, &mut npcs, None, None, Some(&mut pl),
            YoyoInputs::default(), FlailInputs::default(), &mut rng, 0, false,
        );
        // The first tick's 61 sub-steps settle extraUpdates to 0; the
        // kite survives (the held shoot matches) and pins heldProj.
        assert!(pool.slots()[slot].active, "the kite survives");
        assert_eq!(pool.slots()[slot].extra_updates, 0, "the settle");
        assert_eq!(pl.held_proj, slot as i32, "the heldProj pin");
        // The reel counter ran on the settled sub-steps: ai[0] 0 → 250.
        assert_eq!(pool.slots()[slot].ai[0], 250.0, "the 250 default string");
    }

    /// c1942 — owner resolution (`Projectile.cs:49288-49329`, 1.4.6.2):
    /// `AI_160_Kites` reads `Main.player[owner]` for EVERY owner (a remote
    /// owner resolves against its own synced state, so only the
    /// `Main.myPlayer == owner` reel/buff lanes are local — c18228-32);
    /// an unresolved owner takes the generic owner-inactive kill
    /// (`:16792`), which in the C# runs AFTER `AI()` — the `:49290`
    /// `timeLeft = 60` pin therefore lands first (the C# `Kill_Inner`
    /// captures `timeLeft` = 60), and `HandleMovement` (`:17025`) still
    /// integrates that tick (it precedes the `!active` return `:17037`).
    #[test]
    fn w4_d16_160_owner_resolution_and_unresolved_time_pin() {
        let w = world();
        // Unresolved owner (no player link): the timeLeft=60 pin precedes
        // the kill, so kill_time_left latches 60.
        let pl = crate::player::Player::spawn(&w);
        let mut p = kite(&w, &pl);
        p.time_left = 3600;
        kite_step(&mut p, &w, None, &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert!(!p.active, "the unresolved-owner kill");
        assert_eq!(
            p.kill_time_left, 60,
            "the timeLeft=60 pin precedes the kill (`:49290` -> `:16792`)"
        );

        // A foreign owner (p.owner != local_owner) must NOT write the LOCAL
        // player's heldProj / facing / buffs: C# resolves `Main.player[1]`
        // against that owner's own state (`:49288-49329`) and gates only the
        // reel/buff lanes on `Main.myPlayer == owner` (`:49326`). The
        // foreign-owner survival path belongs to the owner-resolution fix
        // (c18228-32); this case pins that no local-player write leaks.
        let mut pl2 = crate::player::Player::spawn(&w);
        pl2.held_proj = -1;
        pl2.facing = 1;
        let mut pf = kite(&w, &pl2);
        pf.owner = 1;
        pf.time_left = 3600;
        kite_step(&mut pf, &w, Some(&mut pl2), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert_eq!(pl2.held_proj, -1, "no local heldProj write for a foreign kite");
        assert_eq!(pl2.facing, 1, "no local ChangeDir for a foreign kite");
        assert!(pl2.buffs.find_buff_index(383).is_none(), "no local buff for a foreign kite");

        // The local owner still resolves: the heldProj pin lands.
        let mut pl3 = crate::player::Player::spawn(&w);
        pl3.held_proj = -1;
        let mut p3 = kite(&w, &pl3);
        kite_step(&mut p3, &w, Some(&mut pl3), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert!(p3.active, "the local kite survives");
        assert_eq!(pl3.held_proj, 3, "the heldProj pin (who_am_i)");
    }

    /// c1943 — the anchor is `Player.GetArmPosition()`
    /// (`Player.cs:51298-51318`, 1.4.6.2), not the bare `MountedCenter`:
    /// `OffsetsPlayerOnhand[bodyFrame.Y/56] * 2`, the facing mirror to
    /// `bodyFrame.Width` 40, minus `(40 - width, 56 - BaseHeight)/2`, then
    /// `MountedCenter - (width, BaseHeight)/2 + vector` through
    /// `RotatedRelativePoint`. Standing row 0 = (6, 19): 20x42 facing right
    /// → `MountedCenter + (-8, +10)`, facing left → `(+8, +10)`.
    #[test]
    fn w4_d16_160_the_anchor_is_get_arm_position() {
        let w = world();
        let mut pl = crate::player::Player::spawn(&w);
        assert_eq!((pl.width, pl.base_height()), (20.0, 42.0));
        assert_eq!((pl.body_frame, pl.facing), (0, 1));
        let (mcx, mcy) = pl.mounted_center();
        let mc = Vec2::new(mcx, mcy);
        assert_eq!(
            get_arm_position(&pl, 0),
            mc + Vec2::new(-8.0, 10.0),
            "standing, facing right (`:51300-51310`)"
        );
        pl.facing = -1;
        assert_eq!(
            get_arm_position(&pl, 0),
            mc + Vec2::new(8.0, 10.0),
            "standing, facing left (the `:51303` mirror)"
        );
        pl.facing = 1;
        // Row 3 = (13, 17) → (26, 34) - (10, 7) = (16, 27);
        // MC - (10, 21) + (16, 27) = MC + (6, 6).
        pl.body_frame = 3;
        assert_eq!(
            get_arm_position(&pl, 0),
            mc + Vec2::new(6.0, 6.0),
            "body-frame row 3 (`bodyFrame.Y / 56`)"
        );
        pl.body_frame = 0;

        // The reel measures to the arm anchor: a 105-px string exceeds the
        // 100-px MountedCenter distance but not the ~110.3-px hand-anchor
        // distance, so the reel fires toward the hand (the old MC anchor
        // would not reel).
        let mut p = kite(&w, &pl);
        p.ai[0] = 105.0;
        p.local_ai[2] = 105.0;
        let (pcx, pcy) = pl.center();
        let anchor = get_arm_position(&pl, 0);
        let center0 = Vec2::new(pcx, pcy - 100.0);
        assert_eq!(p.center(), (center0.x, center0.y));
        assert!(center0.distance(Vec2::new(pcx, pcy)) < 105.0);
        assert!(center0.distance(anchor) > 105.0, "the arm anchor is past the string");
        let pos0 = p.pos;
        kite_step(&mut p, &w, Some(&mut pl), &ctx(), (0.0, 0.0, 0.0, 0.0), &mut census(), 0, 3, 3);
        assert!(p.active, "a reel (not the full-reel kill)");
        let (cx, cy) = p.center();
        let c = Vec2::new(cx, cy);
        assert!(
            (c.distance(anchor) - 105.0).abs() < 0.2,
            "the reel snapped the string to the arm anchor: {}",
            c.distance(anchor)
        );
        assert!(c.y > center0.y + 5.0, "the kite moved toward the hand (+Y)");
        assert!(c.x < center0.x - 0.3, "the kite moved toward the hand (-X)");
        assert!(p.pos != pos0);
    }

    /// c1944 — the wet velocity scale follows the latched `shimmerWet` /
    /// `honeyWet` flags (`Projectile.cs:17628-17668`, 1.4.6.2): 0.375 /
    /// 0.25 / else 0.5 — NOT the centre cell's liquid kind.
    #[test]
    fn w4_d16_160_the_wet_scale_uses_the_latched_flags() {
        let mut w = world();
        let pl = crate::player::Player::spawn(&w);
        let run = |p: &mut Projectile, w: &World| {
            let x0 = p.pos.x;
            let mut rng = census();
            kite_move(p, w, &mut rng, 0);
            assert_eq!(rng.ranges, Vec::new(), "the open-air wet move draws nothing");
            p.pos.x - x0
        };
        let base = |w: &World, flags: (bool, bool)| {
            let mut p = kite(w, &pl);
            p.pos = Vec2::new(100.0, 40.0);
            p.vel = Vec2::new(2.0, 0.0);
            p.wet = true;
            p.shimmer_wet = flags.0;
            p.honey_wet = flags.1;
            p
        };
        let mut p = base(&w, (false, false));
        assert_eq!(run(&mut p, &w), 1.0, "plain 0.5 (`:17660`)");
        let mut ps = base(&w, (true, false));
        assert_eq!(run(&mut ps, &w), 0.75, "shimmer 0.375 (`:17632`)");
        let mut ph = base(&w, (false, true));
        assert_eq!(run(&mut ph, &w), 0.5, "honey 0.25 (`:17646`)");
        let mut psh = base(&w, (true, true));
        assert_eq!(run(&mut psh, &w), 0.75, "shimmer wins over honey (if/else-if)");
        // The centre-cell probe is gone: a shimmer cell under the centre
        // with no latched flag keeps the plain 0.5 scale.
        let (tx, ty) = ((100.0 + 2.0) as i32 / 16, (40.0 + 2.0) as i32 / 16);
        let i = w.index(tx, ty);
        w.tiles[i].liquid = 255;
        w.tiles[i].set_liquid_kind(tr_core::tile::LiquidKind::Shimmer);
        let mut pc = base(&w, (false, false));
        assert_eq!(run(&mut pc, &w), 1.0, "the latched flag wins over the cell");
    }

    /// c1945 — `BreaksFromToyBreaker` (`Projectile.cs:17922-17925`, 1.4.6.2):
    /// a blocked kite move sweeps the collision box with `lastVelocity`
    /// against `TileID.Sets.BreaksToys` (tile 740, `TileID.cs:145`; every
    /// kite kind is in `ProjectileID.Sets.BreaksFromToyBreaker`,
    /// `ProjectileID.cs:27`); a changed result kills the kite. The `Next(3)`
    /// cut roll (`:17964`) is still consumed, kill or not.
    #[test]
    fn w4_d16_160_the_toy_breaker_kill_on_blocked_move() {
        let mut w = world();
        let pl = crate::player::Player::spawn(&w);
        fn place(w: &mut World, x: i32, y: i32, kind: u16) {
            let i = w.index(x, y);
            w.tiles[i] = tr_core::tile::Tile { kind, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        // The 4x4 kite (766, stock collision box) at (27, 100) moving +2 px
        // into the solid cell (2, 6) [32..48 x 96..112]: TileCollision
        // resolves the x velocity to 1.0, so `p.vel != last` opens the
        // blocked arm.
        let setup = |w: &World| {
            let mut p = kite(w, &pl);
            p.pos = Vec2::new(27.0, 100.0);
            p.vel = Vec2::new(2.0, 0.0);
            p
        };
        // Tile 740 (ToyBreakerBlock, solid): the toy-breaker kill, then the
        // Next(3) roll is still consumed.
        place(&mut w, 2, 6, 740);
        let mut p = setup(&w);
        let mut rng = census();
        kite_move(&mut p, &w, &mut rng, 0);
        assert!(!p.active, "the toy-breaker kill (`:17922`)");
        assert_eq!(p.time_left, 0, "the kill zeroes the life");
        assert_eq!(rng.ranges, vec![(0, 3)], "the Next(3) roll (`:17964`)");

        // A plain solid tile blocks the same way without the toy set: the
        // kite survives, integrates the resolved 1-px move, and still rolls.
        let mut w2 = world();
        place(&mut w2, 2, 6, 1);
        let mut p2 = setup(&w2);
        let mut rng2 = census();
        kite_move(&mut p2, &w2, &mut rng2, 0);
        assert!(p2.active, "a non-toy block does not kill the kite");
        assert_eq!(p2.pos.x, 28.0, "the resolved 1-px x move");
        assert_eq!(rng2.ranges, vec![(0, 3)], "the blocked move's Next(3) roll");
    }

    /// A04-0157 — the hover steer (`Projectile.cs:49417-49420`, 1.4.6.2)
    /// uses XNA `Vector2.Lerp` = `a + (b - a) * t`, not glam's
    /// `Vec2::lerp` (`a*(1-t) + b*t`, up to 1 ULP off).
    #[test]
    fn a04_0157_kite_hover_steer_uses_xna_lerp() {
        let src = include_str!("projectile_ai_kites.rs").replace("\r\n", "\n");
        let start = src
            .find("if num8 > 10.0 {")
            .expect("the hover steer branch exists");
        let body = &src[start..];
        let body = &body[..body.find('}').expect("the branch closes")];
        assert!(
            body.contains("p.vel + (value2 - p.vel) * (0.075 * lerp_value)"),
            "the hover steer must expand XNA Lerp: a + (b - a) * t"
        );
        assert!(
            !body.contains("Vec2::lerp("),
            "glam Vec2::lerp is not XNA Vector2.Lerp"
        );
    }
}