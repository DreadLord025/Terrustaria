//! World-item `Dust.NewDust*` sites (W4-g15) — the item-entity dust lane.
//!
//! **Census correction (the lane's claim doc, research/190):** `Item.cs`
//! carries ZERO `Dust.NewDust*` call sites (verified by direct-file scan,
//! 42 151 lines). The item USE / PICKUP / SPAWN dust lives in
//! `WorldItem.cs` — the world-drop entity — exactly as research/15's
//! per-file table records (`WorldItem.cs | 17 | 1 | none | MISSING`).
//! This module ports the eight live production `Dust.NewDust*` sites this
//! lane owns (sparkle, star burn, 4143 expiry, 3822 despawn, meteorite,
//! pixie, star `% 12`, bag `% 12`) + the one `Gore.NewGore` sibling
//! (`:662-665`).
//!
//! **Pool contract (W4-d50):** every spawn rides the verbatim
//! `tr_core::particles::DustPool::new_dust` / `new_dust_perfect`
//! (`Dust.cs:75-256` / `:54-63`) on the App's shared `Main.dust` pool —
//! the guards, the off-screen cull, the pressure bands, the default block,
//! the ChildSafety re-type and the per-type tweaks all ride it. The sentinel
//! (6000) is written through exactly like the C# (`Main.dust[6000]`).
//!
//! **RNG contract (S1-A-10):** one slot per C# call-pass — every draw here
//! rides the `UpdateItems` stream (`Main.SwapRandom("UpdateItems")` wraps
//! `WorldItem.UpdateItem`, `Main.cs:18059-18062`), in `Main.item` slot order.
//! No new streams are created. The `ShimmerEffect` burst is the one site the
//! C# runs from `GetShimmered` — still inside the same `UpdateItems` swap.
//!
//! **The seam:** the functions take a [`DustSink`] (disjoint field borrows),
//! NOT the whole `App`, so they run inside the items-pass closure where
//! `items = &mut app.items` is held (the `world_sim/npcs.rs` dust convention).
//! The caller captures `app.spawn_ctx()` once per tick before the borrow.
//!
//! Site map (line-ordered, the eight live production dust sites this file
//! owns — the entry/exit liquid splash pairs now live in `world_sim/items.rs`):
//! * `:464-490` — `UpdateShimmer`'s shimmered sparkle (309), 1/30 gate.
//! * `:656-667` — `DespawnIfMeetingConditions` fallen-star (75) daytime burn (15 ×10).
//! * `:668-675` — the 4143 mana-cloak-star expiry (15 ×20, CornflowerBlue→Indigo lerp).
//! * `:676-689` — the 3822 DD2-energy despawn (61, Next(18,24) count).
//! * the four entry/exit liquid splash pairs (`:904`/`:983` shimmer 308,
//!   `:931`/`:1010` honey 152, `:944`/`:1023` water, `:958`/`:1037` lava 35) are
//!   RETIRED here (347 §2.1): the keeper is `world_sim/items.rs::item_splash`.
//! * `:1229-1241` — `UpdateItem_VisualEffects` meteorite (116) 1/250 gate (6).
//! * `:1324-1332` — pixie dust (501) 1/6 gate (55, `this.color`).
//! * `:1656-1667` — fallen-star (75) `% 12` sparkle (`NewDustPerfect` 228).
//! * `:1668-1680` — boss-bag `% 12` sparkle (`NewDustPerfect` 279).
//! * `:1693-1721` — `ShimmerEffect` transform burst (309 ×20, colour Next(6)) —
//!   WITNESS-ONLY here: production runs `shimmer.rs::shimmer_effect`.
//!
//! The `Gore.NewGore` sibling (`:662-665`, the fallen-star burn's 16/17 gore
//! ×3) spawns into the App's `GorePool` carried by [`DustSink`] (wired from
//! `world_sim/items.rs`): the three `Next(16, 18)` type draws plus, inside
//! `GorePool::new_gore`, the two kick draws per spawned body
//! (`Gore.cs:1401-1402`; 16/17 are `ChildSafety.SafeGore`, so the `:1334-1340`
//! re-roll does not fire, and a refused spawn — pool full / paused /
//! generating (`Gore.cs:1366-1394`) — spends only the type draw).

use glam::Vec2;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::world::World;
use tr_core::UnifiedRandom;

use crate::item::{ItemDrop, SIZE};

/// `Color.CornflowerBlue` (MonoGame): `(100, 149, 237, 255)`.
const CORNFLOWER_BLUE: Color = Color::new(100, 149, 237, 255);
/// `Color.Indigo` (MonoGame): `(75, 0, 130, 255)`.
const INDIGO: Color = Color::new(75, 0, 130, 255);

/// The disjoint field borrows a world-item dust site needs (the
/// `world_sim/npcs.rs` dust convention). `rng` is the `UpdateItems` stream,
/// `dust` the shared `Main.dust` pool, `world` the tile grid (the type-34 wet
/// probe + the cull read it), `ctx` the spawn inputs captured once per tick.
/// `audio` carries the splash / shimmer plays.
pub(crate) struct DustSink<'a> {
    pub rng: &'a mut UnifiedRandom,
    pub dust: &'a mut DustPool,
    pub world: &'a World,
    pub ctx: &'a SpawnCtx,
    pub audio: &'a mut crate::audio::Audio,
    /// The shared `Main.gore` pool (the fallen-star burn's `Gore.NewGore` ×3).
    pub gore: &'a mut tr_core::gore::GorePool,
}

/// The four shimmer-palette colours the `Next(6)` switch picks
/// (`WorldItem.cs:468-489`, `:902-921`, `:981-1000`, `:1701-1720`): cases
/// 0/1/2 are the three bright tints, the default (3/4/5) the lavender.
fn shimmer_palette(roll: i32) -> Color {
    match roll {
        0 => Color::new(255, 255, 210, 255),
        1 => Color::new(190, 245, 255, 255),
        2 => Color::new(255, 150, 255, 255),
        _ => Color::new(190, 175, 255, 255),
    }
}

/// XNA `Color.Lerp` per channel (`MonoGame Color.cs`): `MathHelper.Lerp`
/// then the ctor's truncating `(int)` cast. Shared shape with
/// `dust_table::lerp_color` (that one is module-private).
fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let ch = |x: u8, y: u8| {
        let (x, y) = (x as f32, y as f32);
        (x + (y - x) * t) as i32 as u8
    };
    Color::new(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b), ch(a.a, b.a))
}

/// `Utils.NextVector2Unit` (`Utils.cs:1288-1291`) — one `NextFloat`; the
/// angle is FLOAT arithmetic (`rotationRange * NextFloat()`, default range
/// `(float)Math.PI * 2f`), then `ToRotationVector2` (`Utils.cs:1733-1736`)
/// cos/sin in double of the widened float, cast back to f32. The
/// `npc_ai_empress::next_vector2_unit` precedent.
fn next_vector2_unit(rng: &mut UnifiedRandom) -> Vec2 {
    let angle = std::f32::consts::PI * 2.0 * rng.next_float();
    Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32)
}

/// `Utils.NextVector2CircularEdge` (`Utils.cs:1298-1301`) — the unit draw
/// times the half-extents, NO radius `NextFloat` (unlike `Circular`).
fn next_vector2_circular_edge(rng: &mut UnifiedRandom, half_w: f32, half_h: f32) -> Vec2 {
    let unit = next_vector2_unit(rng);
    Vec2::new(unit.x * half_w, unit.y * half_h)
}

// ---------------------------------------------------------------------------
// The `UpdateShimmer` sparkle (runs before the movement half's draws).
// ---------------------------------------------------------------------------

/// `WorldItem.UpdateShimmer`'s shimmered sparkle (`WorldItem.cs:464-490`):
/// a 1/30 `Next(30) == 0` gate, then one type-309 `NewDust` over the drop box,
/// the position jitter `Next(-8,5)` ×2, `scale *= 1.1`, `velocity *= 0.3` and
/// the `Next(6)` colour pick. Runs inside `UpdateShimmer` (the non-grabbed
/// branch), so the draw rides `UpdateItems` BEFORE the movement half's draws.
///
/// `shimmered` is the gate; a dry transformed drop still sparkles (the C#
/// arm is not liquid-gated). Returns `true` when the 1/30 gate passed — also
/// `true` when `NewDust` refused at the menu (the sentinel write still lands).
pub(crate) fn shimmered_sparkle(s: &mut DustSink, drop: &ItemDrop) -> bool {
    if !drop.shimmered {
        return false;
    }
    // `:468` — the gate draws even when it refuses.
    if s.rng.next_max(30) != 0 {
        return false;
    }
    let pos = drop.pos;
    let (w, h) = (SIZE as i32, SIZE as i32);
    let idx = s.dust.new_dust(
        s.rng, s.ctx, s.world, pos, w, h, 309, 0.0, 0.0, 0, Color::default(), 1.0,
    );
    // `:470-474` — the post-writes (the sentinel included).
    let d = s.dust.slot_mut(idx);
    d.position.x += s.rng.next_range(-8, 5) as f32;
    d.position.y += s.rng.next_range(-8, 5) as f32;
    d.scale *= 1.1;
    d.velocity *= 0.3;
    // `:475-489` — the colour switch.
    let roll = s.rng.next_max(6);
    s.dust.slot_mut(idx).color = shimmer_palette(roll);
    true
}

// ---------------------------------------------------------------------------
// The `UpdateItem_VisualEffects` dust arms (meteorite / pixie dust).
// ---------------------------------------------------------------------------

/// `WorldItem.UpdateItem_VisualEffects`'s meteorite arm (`WorldItem.cs:1229-1241`,
/// type 116): the flicker light `Next(95,106)` (the `item_lights` head), then a
/// `Next(250) == 0` gate whose `NewDust(6, …, scale = Next(3))` chain spawns one
/// dust; `noGravity` when the resulting `scale > 1`. This is the dust half that
/// `item_lights::rand_light` deferred (it returned `None` for 116).
///
/// Returns the flicker light to add (the caller adds it to `entity_lights`).
/// The draws are ordered exactly as the C#: flicker, gate, then the `Next(3)`
/// scale argument, THEN the `NewDust` internals.
pub(crate) fn meteorite_visual(s: &mut DustSink, drop: &ItemDrop) -> Option<(i32, i32, [f32; 3])> {
    if drop.kind != 116 {
        return None;
    }
    // `:1231` — the flicker (no essScale term for 116).
    let num2 = s.rng.next_range(95, 106) as f32 * 0.01;
    let light = (
        crate::entity_lights::tile_x(drop.pos, SIZE, crate::entity_lights::XAnchor::Center),
        crate::entity_lights::tile_y(drop.pos, SIZE, crate::entity_lights::XAnchor::Center),
        [0.56 * num2, 0.43 * num2, 0.15 * num2],
    );
    // `:1233` — the 1/250 gate.
    if s.rng.next_max(250) != 0 {
        return Some(light);
    }
    // `:1235` — the scale argument `Main.rand.Next(3)` draws BEFORE NewDust.
    let scale = s.rng.next_max(3) as f32;
    let pos = drop.pos;
    let (w, h) = (SIZE as i32, SIZE as i32);
    let idx = s.dust.new_dust(
        s.rng, s.ctx, s.world, pos, w, h, 6, 0.0, 0.0, 0, Color::default(), scale,
    );
    // `:1236-1239` — noGravity when the landed scale > 1.
    if s.dust.slot(idx).scale > 1.0 {
        s.dust.slot_mut(idx).no_gravity = true;
    }
    Some(light)
}

/// `WorldItem.UpdateItem_VisualEffects`'s pixie-dust arm (`WorldItem.cs:1324-1332`,
/// type 501): a `Next(6) == 0` gate, then `NewDust(55, …, alpha 200, this.color)`,
/// `velocity *= 0.3`, `scale *= 0.5`. No `AddLight` — dust only.
///
/// `this.color` is the item's `inner.color` (`WorldItem.cs:84-94`); the C# 501
/// row sets no colour (`Item.cs:6360-6363`), so `SetDefaults`' `this.color =
/// default` (`Item.cs:41195`, the `Item.cs:188` field, all-zero) stands —
/// `Color::default()` is exact.
/// Returns whether a dust spawned.
pub(crate) fn pixie_dust_visual(s: &mut DustSink, drop: &ItemDrop) -> bool {
    if drop.kind != 501 {
        return false;
    }
    if s.rng.next_max(6) != 0 {
        return false;
    }
    let pos = drop.pos;
    let (w, h) = (SIZE as i32, SIZE as i32);
    let idx = s.dust.new_dust(
        s.rng, s.ctx, s.world, pos, w, h, 55, 0.0, 0.0, 200, Color::default(), 1.0,
    );
    let d = s.dust.slot_mut(idx);
    d.velocity *= 0.3;
    d.scale *= 0.5;
    true
}

// ---------------------------------------------------------------------------
// The `% 12` sparkles (fallen star / boss bag).
// ---------------------------------------------------------------------------

/// The shared `% 12` sparkle body (`WorldItem.cs:1656-1667` fallen star /
/// `:1668-1680` boss bag): a `NewDustPerfect` at
/// `Center + (0, height*y_off) + CircularEdge(w*edge_w, height*0.6) *
/// (0.3 + NextFloat*0.5)`, velocity `(0, -NextFloat*0.3 - 1.5)`, alpha 127,
/// then `scale = 0.5`, `fadeIn = 1.1`, `noGravity`, `noLight` (the boss bag
/// also `alpha = 0`).
///
/// Argument draw order (the C# evaluates the `NewDustPerfect` arguments
/// first): `CircularEdge` (one `NextFloat`), the position-scale `NextFloat`,
/// the velocity `NextFloat`, THEN the `NewDust` internals. `y_off` is `0.2`
/// (star) / `-0.1` (bag); `edge_w` is `1.0` (star) / `0.6` (bag).
fn sparkle_perfect(
    s: &mut DustSink,
    drop: &ItemDrop,
    dust_type: i32,
    y_off: f32,
    edge_w: f32,
    bag_alpha_zero: bool,
) {
    let center = drop.center();
    let (w, h) = (SIZE, SIZE);
    // The CircularEdge draw (one NextFloat) — arguments evaluate first.
    let edge = next_vector2_circular_edge(s.rng, w * edge_w, h * 0.6);
    let pos_scale = 0.3 + s.rng.next_float() * 0.5;
    let pos = center + Vec2::new(0.0, h * y_off) + edge * pos_scale;
    let vy = (0.0 - s.rng.next_float()) * 0.3 - 1.5;
    let idx = s.dust.new_dust_perfect(
        s.rng,
        s.ctx,
        s.world,
        pos,
        dust_type,
        Some(Vec2::new(0.0, vy)),
        127,
        Color::default(),
        1.0,
    );
    let d = s.dust.slot_mut(idx);
    d.scale = 0.5;
    d.fade_in = 1.1;
    d.no_gravity = true;
    d.no_light = true;
    if bag_alpha_zero {
        d.alpha = 0;
    }
}

/// The fallen-star (75) `% 12` sparkle (`WorldItem.cs:1656-1667`). The light
/// half is already in `entity_lights::item_light`; this is the dust half.
/// Returns whether a dust spawned (the `% 12` gate is checked here).
pub(crate) fn fallen_star_sparkle(s: &mut DustSink, drop: &ItemDrop) -> bool {
    if drop.kind != 75 || drop.age_ticks % 12 != 0 {
        return false;
    }
    sparkle_perfect(s, drop, 228, 0.2, 1.0, false);
    true
}

/// The boss-bag `% 12` sparkle (`WorldItem.cs:1668-1680`). `BOSS_BAG` is the
/// `entity_lights` set (`ItemID.cs:1383`). The dust also zeroes `alpha`.
pub(crate) fn boss_bag_sparkle(s: &mut DustSink, drop: &ItemDrop) -> bool {
    if !crate::entity_lights::BOSS_BAG.contains(&drop.kind) || drop.age_ticks % 12 != 0 {
        return false;
    }
    sparkle_perfect(s, drop, 279, -0.1, 0.6, true);
    true
}

// ---------------------------------------------------------------------------
// The liquid entry/exit splash bursts — 347 §2.1 RETIRED at the e19 fold.
// The g15 `splash_edge` free fn (the THIRD form) is dropped: the keeper is
// e19's `world_sim/items.rs::item_splash` over `ItemSplash`/`take_splash`
// (research/144 SHIMMER SEAL — the local-lava entry read + the truncated
// sound-position ints). The three g15 splash witnesses retired with it;
// e19's `w4_e19_the_*_splash_*` family covers the same window at the 16-box.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// The despawn burns (the caller airs the drop out on a `true` return).
// ---------------------------------------------------------------------------

/// `WorldItem.DespawnIfMeetingConditions`'s fallen-star daytime burn
/// (`WorldItem.cs:656-667`, type 75): 10 × `NewDust(15, velocity, alpha 150,
/// scale 1.2)`, then 3 × `Gore.NewGore(position, velocity, Main.rand.Next(16,
/// 18))` (`:662-665`), then `TurnToAirAndSync`. The caller gates on the
/// local-player reservation (`:652`) and removes the drop. Returns `true` when
/// the burn fired (the drop should air out).
///
/// The 3 gore bodies spawn via `s.gore.new_gore` (`Gore.NewGore`): the type
/// draw `Next(16, 18)` (`:664`) runs first, then `new_gore` applies its guards
/// and 600-slot scan before spending `Next(10, 31)` (Y) and `Next(-20, 21)`
/// (X) (`Gore.cs:1391-1402`; 16/17 are `ChildSafety.SafeGore`, so the
/// `:1334-1340` re-roll does not fire). A refused spawn (pool full / paused /
/// generating) therefore spends only the type draw, as the C#.
pub(crate) fn fallen_star_burn(s: &mut DustSink, drop: &ItemDrop, day_time: bool, remix: bool, was_grabbed: bool) -> bool {
    // `was_grabbed` duplicates the caller's `!was_grabbed` gate, exactly as C# `:656` duplicates `:406`.
    if drop.kind != 75 || !day_time || remix || drop.shimmered || was_grabbed {
        return false;
    }
    let pos = drop.pos;
    let (w, h) = (SIZE as i32, SIZE as i32);
    for _ in 0..10 {
        s.dust.new_dust(
            s.rng, s.ctx, s.world, pos, w, h, 15, drop.vel.x, drop.vel.y, 150,
            Color::default(), 1.2,
        );
    }
    // `WorldItem.cs:662-665`:
    //   for (int j = 0; j < 3; j++)
    //       Gore.NewGore(position, new Vector2(velocity.X, velocity.Y), Main.rand.Next(16, 18));
    // The type argument draws first; `Gore.NewGore` itself applies its guards
    // and 600-slot scan before the two kick draws (`Gore.cs:1391-1402`), so a
    // refused spawn (pool full / paused / generating) spends only the type
    // draw, exactly as the C#.
    let vel = Vec2::new(drop.vel.x, drop.vel.y);
    for _ in 0..3 {
        let gore_type = s.rng.next_range(16, 18);
        s.gore.new_gore(s.rng, s.world, pos, vel, gore_type, 1.0);
    }
    true
}

/// `WorldItem.DespawnIfMeetingConditions`'s 4143 mana-cloak-star expiry
/// (`WorldItem.cs:668-675`): after 300 ticks, 20 × `NewDust(15, velocity,
/// alpha 150, Color.Lerp(CornflowerBlue, Indigo, NextFloat), scale 1.2)`,
/// then `TurnToAirAndSync`. The per-dust `NextFloat` colour draw rides the
/// stream BEFORE the `NewDust` internals (the argument evaluates first).
pub(crate) fn mana_cloak_star_expiry(s: &mut DustSink, drop: &ItemDrop) -> bool {
    if drop.kind != 4143 || drop.age_ticks <= 300 {
        return false;
    }
    let pos = drop.pos;
    let (w, h) = (SIZE as i32, SIZE as i32);
    for _ in 0..20 {
        // `:672` — the colour argument draws first.
        let t = s.rng.next_float();
        let color = lerp_color(CORNFLOWER_BLUE, INDIGO, t);
        s.dust.new_dust(
            s.rng, s.ctx, s.world, pos, w, h, 15, drop.vel.x, drop.vel.y, 150, color, 1.2,
        );
    }
    true
}

/// `WorldItem.DespawnIfMeetingConditions`'s 3822 DD2-energy despawn
/// (`WorldItem.cs:676-689`): when no DD2 event is ongoing, `Next(18,24)`
/// dust at `Center` (0×0 box, type 61, scale 1.7), each `velocity *= 8`,
/// `velocity.Y--`, `position = Lerp(position, Center, 0.5)`, `noGravity`,
/// `noLight`, then `TurnToAirAndSync`.
pub(crate) fn dd2_energy_despawn(s: &mut DustSink, drop: &ItemDrop, dd2_ongoing: bool) -> bool {
    if drop.kind != 3822 || dd2_ongoing {
        return false;
    }
    let count = s.rng.next_range(18, 24);
    let center = drop.center();
    for _ in 0..count {
        let idx = s.dust.new_dust(
            s.rng, s.ctx, s.world, center, 0, 0, 61, 0.0, 0.0, 0, Color::default(), 1.7,
        );
        let d = s.dust.slot_mut(idx);
        d.velocity *= 8.0;
        d.velocity.y -= 1.0;
        // `Vector2.Lerp(position, Center, 0.5)` — the midpoint.
        d.position = d.position + (center - d.position) * 0.5;
        d.no_gravity = true;
        d.no_light = true;
    }
    true
}

// `WorldItem.ShimmerEffect` (`WorldItem.cs:1693-1721`) — the Item176 play +
// 20 × type-309 burst (each `scale *= 1.2`, `Next(6)` colour pick) — is shipped
// by `crate::shimmer::shimmer_effect` (`shimmer.rs:358`). There is no test-only
// copy here: `w4_g15_shimmer_effect_burst` drives that production function so
// the witness cannot drift from the shipped burst.

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::particles::DUST_SENTINEL;

    /// A 400×300 air world (the `npc_ai_style74` fixture) — no liquid, so the
    /// type-34 wet probe never fires and the cull sees the whole screen.
    fn air() -> World {
        World::new("t".into(), 400, 300)
    }

    /// On-screen ctx, low pressure band (the style56/74 fixture): every slot
    /// is below `max * 0.5`, so the pressure bands reset `dCount` and draw
    /// nothing — the witnesses isolate the sites' EXPLICIT draws.
    fn ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: 6000,
        }
    }

    /// The menu ctx: `NewDust` refuses BEFORE any draw (`Dust.cs:78`) —
    /// isolates a site's explicit argument draws for the stream witnesses.
    fn menu_ctx() -> SpawnCtx {
        SpawnCtx { game_menu: true, ..ctx() }
    }

    fn drop_at(kind: u16, x: f32, y: f32) -> ItemDrop {
        ItemDrop::new(kind, 1, 0, x, y, 0.0, 0.0, 0.0)
    }

    /// `Dust.NewDust`'s default-block draw mirror (`Dust.cs:177-197`):
    /// six draws under the no-pressure / no-ChildSafety assumption.
    fn nd_draws(rng: &mut UnifiedRandom, w: i32, h: i32) {
        let w = w.max(5);
        let h = h.max(5);
        rng.next_max(w - 4);
        rng.next_max(h - 4);
        rng.next_range(-20, 21);
        rng.next_range(-20, 21);
        rng.next_max(3);
        rng.next_range(-20, 21);
    }

    /// The per-type tweak chain's draw (`Dust.cs:221-226`): the types in the
    /// first `if` (228/279/6/61/…) draw one `Next(-10,6)` for velocity.y. The
    /// 308/33/35/152 arms draw nothing. Appended to `nd_draws` for those types.
    fn tweak_draw(rng: &mut UnifiedRandom, dust_type: i32) {
        if matches!(
            dust_type,
            228 | 279 | 269 | 135 | 6 | 242 | 75 | 169 | 29 | 59..=65 | 158
                | 293..=298 | 302 | 307 | 310
        ) {
            rng.next_range(-10, 6);
        }
    }

    // --- The shimmered sparkle (`:464-490`). ------------------------------

    /// A non-shimmered drop never draws (the gate is `shimmered`).
    #[test]
    fn w4_g15_sparkle_gates_on_shimmered() {
        let w = air();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let witness = UnifiedRandom::new(7);
        let d = drop_at(2, 100.0, 100.0); // not shimmered
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            shimmered_sparkle(&mut s, &d)
        };
        assert!(!fired);
        assert_eq!(rng, witness, "no draw for a plain drop");
    }

    /// The 1/30 gate draws even when it refuses; a refusal spawns nothing.
    #[test]
    fn w4_g15_sparkle_gate_draws_on_refusal() {
        let w = air();
        let c = menu_ctx(); // NewDust would refuse, but the gate draws first
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let mut d = drop_at(2, 100.0, 100.0);
        d.shimmered = true;
        let gate = witness.next_max(30);
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            shimmered_sparkle(&mut s, &d)
        };
        // Seed 7 draws 11 at the 1/30 gate, so this witness always exercises the
        // refusal arm (asserted below — never a vacuous pass); the fired arm is
        // w4_g15_sparkle_full_draw_sequence.
        assert_ne!(gate, 0, "seed 7 refuses at the gate");
        assert!(!fired);
        assert_eq!(rng, witness, "exactly the one gate draw");
        assert!(pool.slots().iter().all(|p| !p.active), "the refusal spawns no dust");
    }

    /// A fired sparkle spends the gate + NewDust's six + the two position
    /// jitters + the colour pick, in C# order, and writes the post-arms.
    #[test]
    fn w4_g15_sparkle_full_draw_sequence() {
        let w = air();
        let c = ctx();
        // Find a seed whose first Next(30) == 0 so the gate fires.
        let mut seed = 0;
        while UnifiedRandom::new(seed).next_max(30) != 0 {
            seed += 1;
        }
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(seed);
        let mut witness = UnifiedRandom::new(seed);
        let mut d = drop_at(2, 100.0, 100.0);
        d.shimmered = true;
        witness.next_max(30); // the gate
        nd_draws(&mut witness, SIZE as i32, SIZE as i32);
        witness.next_range(-8, 5);
        witness.next_range(-8, 5);
        witness.next_max(6);
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            shimmered_sparkle(&mut s, &d)
        };
        assert!(fired);
        assert_eq!(rng, witness, "gate + NewDust + jitter×2 + colour");
        // The spawned dust is type 309 with the post-arms applied.
        let slot = pool.slots().iter().find(|p| p.active).expect("a dust spawned");
        assert_eq!(slot.dust_type, 309);
        assert!(!slot.no_gravity, "309 keeps gravity");
    }

    // --- The meteorite arm (`:1229-1241`). --------------------------------

    /// The flicker draws `Next(95,106)` then the 1/250 gate; a menu refusal
    /// still returns the light and spends flicker + gate + the `Next(3)` scale
    /// argument (and no `NewDust` draws, which refuse before their roll).
    #[test]
    fn w4_g15_meteorite_flicker_and_gate() {
        let w = air();
        let c = menu_ctx();
        // Find a seed whose 1/250 gate fires so the firing refusal branch is
        // really exercised (seed 7 never reached it).
        let mut seed = 0;
        let flicker = loop {
            let mut probe = UnifiedRandom::new(seed);
            let flicker = probe.next_range(95, 106);
            if probe.next_max(250) == 0 {
                break flicker;
            }
            seed += 1;
        };
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(seed);
        let mut witness = UnifiedRandom::new(seed);
        assert_eq!(witness.next_range(95, 106), flicker);
        assert_eq!(witness.next_max(250), 0, "the gate fires for this seed");
        // The gate fired, so the `Next(3)` scale argument draws BEFORE NewDust
        // (which then refuses on menu — no default-block draws).
        witness.next_max(3);
        let d = drop_at(116, 160.0, 176.0);
        let light = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            meteorite_visual(&mut s, &d).expect("116 lights")
        };
        assert_eq!(rng, witness, "flicker + gate + scale arg, no NewDust draws");
        let num = flicker as f32 * 0.01;
        assert_eq!(light.2, [0.56 * num, 0.43 * num, 0.15 * num]);
        // center (168, 184) -> tile (10, 11).
        assert_eq!((light.0, light.1), (10, 11));
        // Menu ctx: NewDust refuses, so no dust ever spawns here.
        assert!(pool.slots().iter().all(|p| !p.active), "menu refusal: no dust");
    }

    /// A fired 1/250 gate spends the `Next(3)` scale argument, then all six
    /// `NewDust` default-block draws (`Dust.cs:177-197`) and the type-6 tweak
    /// draw (`Dust.cs:221-226`), spawning one type-6 dust; `scale > 1` arms
    /// `noGravity` (`WorldItem.cs:1236-1239`).
    #[test]
    fn w4_g15_meteorite_fired_spawns_type_6_dust() {
        let w = air();
        let c = ctx();
        // Pick a seed whose gate fires with the scale argument 2: the
        // default-block 0.8..1.2 jitter × 2 × the type-6 0.7 stays > 1, so the
        // `noGravity` arm runs deterministically.
        let mut seed = 0;
        let (flicker, scale_arg) = loop {
            let mut probe = UnifiedRandom::new(seed);
            let flicker = probe.next_range(95, 106);
            if probe.next_max(250) == 0 {
                let scale_arg = probe.next_max(3);
                if scale_arg == 2 {
                    break (flicker, scale_arg);
                }
            }
            seed += 1;
        };
        let mut witness = UnifiedRandom::new(seed);
        assert_eq!(witness.next_range(95, 106), flicker);
        assert_eq!(witness.next_max(250), 0);
        assert_eq!(witness.next_max(3), scale_arg);
        // The default block's six draws (`nd_draws`) in `Dust.cs:177-197`
        // order; the last is the scale jitter.
        let _px = witness.next_max(SIZE as i32 - 4);
        let _py = witness.next_max(SIZE as i32 - 4);
        let vx_draw = witness.next_range(-20, 21);
        let _vy = witness.next_range(-20, 21);
        let _frame_y = witness.next_max(3);
        let scale_jitter = witness.next_range(-20, 21);
        // The type-6 tweak (`Dust.cs:223`): the velocity.y redraw.
        let tweak_vy = witness.next_range(-10, 6);
        let mut expected_scale = 1.0f32 + scale_jitter as f32 * 0.01;
        expected_scale *= scale_arg as f32;
        expected_scale *= 0.7;
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(seed);
        let d = drop_at(116, 160.0, 176.0);
        let light = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            meteorite_visual(&mut s, &d).expect("116 lights")
        };
        assert_eq!(rng, witness, "flicker + gate + scale arg + NewDust six + type-6 tweak");
        let num = flicker as f32 * 0.01;
        assert_eq!(light.2, [0.56 * num, 0.43 * num, 0.15 * num]);
        assert_eq!((light.0, light.1), (10, 11));
        let active: Vec<_> = pool.slots().iter().filter(|p| p.active).collect();
        assert_eq!(active.len(), 1, "one type-6 dust");
        let slot = active[0];
        assert_eq!(slot.dust_type, 6);
        assert_eq!(slot.alpha, 0);
        assert_eq!(slot.scale, expected_scale, "1 + jitter, × Next(3), × 0.7");
        assert!(slot.scale > 1.0, "the seed picks a scale above 1");
        assert!(slot.no_gravity, "scale > 1 arms noGravity (WorldItem.cs:1236-1239)");
        assert_eq!(slot.velocity.x, vx_draw as f32 * 0.1 * 0.3, "type-6 velocity.x *= 0.3");
        assert_eq!(slot.velocity.y, tweak_vy as f32 * 0.1, "type-6 velocity.y redraw");
    }

    /// A non-116 kind returns None without drawing.
    #[test]
    fn w4_g15_meteorite_other_kinds_draw_nothing() {
        let w = air();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let witness = UnifiedRandom::new(7);
        let d = drop_at(2, 100.0, 100.0);
        let none = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            meteorite_visual(&mut s, &d).is_none()
        };
        assert!(none);
        assert_eq!(rng, witness);
    }

    // --- The pixie-dust arm (`:1324-1332`). -------------------------------

    /// The 1/6 gate draws even on refusal; a fired dust is type 55, alpha 200.
    #[test]
    fn w4_g15_pixie_dust_gate_and_type() {
        let w = air();
        let c = ctx();
        // Find a seed whose first Next(6) is 0 so the fired branch really runs
        // (seed 1's gate draw is non-zero and only reaches the refusal arm below).
        let mut seed = 0;
        while UnifiedRandom::new(seed).next_max(6) != 0 {
            seed += 1;
        }
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(seed);
        let mut witness = UnifiedRandom::new(seed);
        assert_eq!(witness.next_max(6), 0, "the gate fires for this seed");
        let d = drop_at(501, 100.0, 100.0);
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            pixie_dust_visual(&mut s, &d)
        };
        assert!(fired);
        nd_draws(&mut witness, SIZE as i32, SIZE as i32);
        assert_eq!(rng, witness, "gate + NewDust's six");
        let slot = pool.slots().iter().find(|p| p.active).expect("a dust");
        assert_eq!(slot.dust_type, 55);
        assert_eq!(slot.alpha, 200);
        // Refusal: a non-zero gate spends the one gate draw and spawns nothing.
        let mut rng1 = UnifiedRandom::new(1);
        let mut witness1 = UnifiedRandom::new(1);
        let mut pool1 = DustPool::new();
        assert_ne!(witness1.next_max(6), 0, "seed 1 refuses at the gate");
        let refused = {
            let mut s = DustSink { rng: &mut rng1, dust: &mut pool1, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            pixie_dust_visual(&mut s, &d)
        };
        assert!(!refused);
        assert_eq!(rng1, witness1, "just the gate draw");
        assert!(pool1.slots().iter().all(|p| !p.active), "the refusal spawns no dust");
    }

    /// A fired 1/6 gate spends `NewDust`'s six draws (type 55 has no per-type
    /// tweak draw, `Dust.cs:221-226`), spawns one type-55 dust at alpha 200 in
    /// `this.color` (default transparent) and applies the post multipliers
    /// `velocity *= 0.3`, `scale *= 0.5` (`WorldItem.cs:1326-1331`).
    #[test]
    fn w4_g15_pixie_dust_fired_spawns_type_55() {
        let w = air();
        let c = ctx();
        // Find a seed whose first Next(6) is 0 (the gate fires).
        let mut seed = 0;
        while UnifiedRandom::new(seed).next_max(6) != 0 {
            seed += 1;
        }
        let mut witness = UnifiedRandom::new(seed);
        assert_eq!(witness.next_max(6), 0, "the gate fires for this seed");
        let _px = witness.next_max(SIZE as i32 - 4);
        let _py = witness.next_max(SIZE as i32 - 4);
        let vx_draw = witness.next_range(-20, 21);
        let vy_draw = witness.next_range(-20, 21);
        let _frame_y = witness.next_max(3);
        let scale_jitter = witness.next_range(-20, 21);
        let expected_scale = (1.0f32 + scale_jitter as f32 * 0.01) * 0.5;
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(seed);
        let d = drop_at(501, 100.0, 100.0);
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            pixie_dust_visual(&mut s, &d)
        };
        assert!(fired);
        assert_eq!(rng, witness, "gate + NewDust's six (type 55 has no tweak draw)");
        let active: Vec<_> = pool.slots().iter().filter(|p| p.active).collect();
        assert_eq!(active.len(), 1, "one type-55 dust");
        let slot = active[0];
        assert_eq!(slot.dust_type, 55);
        assert_eq!(slot.alpha, 200);
        assert_eq!(slot.color, Color::default(), "this.color is default (SetDefaults color = default, Item.cs:41195; case 501 sets no colour, Item.cs:6360-6363)");
        assert_eq!(slot.velocity.x, vx_draw as f32 * 0.1 * 0.3);
        assert_eq!(slot.velocity.y, vy_draw as f32 * 0.1 * 0.3);
        assert_eq!(slot.scale, expected_scale, "default scale × 0.5");
    }

    // --- The `% 12` sparkles (`WorldItem.cs:1656-1680`). -------------------

    /// The fallen-star sparkle gates on kind 75 AND `age_ticks % 12 == 0`.
    #[test]
    fn w4_g15_fallen_star_sparkle_gate() {
        let w = air();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let witness = UnifiedRandom::new(7);
        let mut d = drop_at(75, 100.0, 100.0);
        d.age_ticks = 5; // not a multiple of 12
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            fallen_star_sparkle(&mut s, &d)
        };
        assert!(!fired);
        assert_eq!(rng, witness, "the % 12 gate draws nothing");
        // A non-75 kind also refuses.
        let d2 = drop_at(2, 100.0, 100.0);
        let fired2 = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            fallen_star_sparkle(&mut s, &d2)
        };
        assert!(!fired2);
        assert_eq!(rng, witness);
    }

    /// A fired star sparkle spends CircularEdge (1 float) + the position-scale
    /// float + the velocity float + NewDustPerfect's six, and writes the
    /// post-arms (scale 0.5, fadeIn 1.1, noGravity, noLight).
    #[test]
    fn w4_g15_fallen_star_sparkle_draw_sequence() {
        let w = air();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        // Arguments first: CircularEdge (1 NextFloat), pos-scale, velocity.
        witness.next_float();
        witness.next_float();
        witness.next_float();
        nd_draws(&mut witness, 0, 0); // NewDustPerfect forwards 0×0 -> clamp 5
        tweak_draw(&mut witness, 228); // the per-type velocity.y draw
        let mut d = drop_at(75, 100.0, 100.0);
        d.age_ticks = 12;
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            fallen_star_sparkle(&mut s, &d)
        };
        assert!(fired);
        assert_eq!(rng, witness, "edge + 2 floats + NewDust's six");
        let slot = pool.slots().iter().find(|p| p.active).expect("a dust");
        assert_eq!(slot.dust_type, 228);
        assert_eq!(slot.scale, 0.5);
        assert_eq!(slot.fade_in, 1.1);
        assert!(slot.no_gravity);
        assert!(slot.no_light);
    }

    /// The boss-bag sparkle gates on the BOSS_BAG set + `% 12`, and zeroes
    /// alpha (the bag's extra post-write).
    #[test]
    fn w4_g15_boss_bag_sparkle_zeroes_alpha() {
        let w = air();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        witness.next_float();
        witness.next_float();
        witness.next_float();
        nd_draws(&mut witness, 0, 0);
        tweak_draw(&mut witness, 279); // the per-type velocity.y draw
        let mut d = drop_at(3318, 100.0, 100.0); // King Slime Boss Bag (ItemID.cs:8180; Eye of Cthulhu is 3319)
        d.age_ticks = 24;
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            boss_bag_sparkle(&mut s, &d)
        };
        assert!(fired);
        assert_eq!(rng, witness);
        let slot = pool.slots().iter().find(|p| p.active).expect("a dust");
        assert_eq!(slot.dust_type, 279);
        assert_eq!(slot.alpha, 0, "the bag zeroes alpha");
        assert!(slot.no_gravity && slot.no_light);
    }

    // --- The splash bursts (`:879-1035`) — the three g15 splash witnesses
    // RETIRED with the `splash_edge` third form (347 §2.1); e19's
    // `w4_e19_the_*_splash_*` family in `world_sim/items.rs` covers the
    // window at the 16-box with the keeper drain.

    // --- The despawn burns (`WorldItem.cs:650-690`). ----------------------

    /// The fallen-star burn gates on kind 75 / dayTime / !remix / !shimmered /
    /// !beingGrabbed (WorldItem.cs:656); a refusal draws nothing, a fired
    /// control spawns the 10 dust + 3 gore bodies.
    #[test]
    fn w4_g15_fallen_star_burn_gates() {
        let w = air();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let witness = UnifiedRandom::new(7);
        let d = drop_at(75, 100.0, 100.0);
        let mut d_shimmered = drop_at(75, 100.0, 100.0);
        d_shimmered.shimmered = true;
        // Night: refuses.
        let night = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            fallen_star_burn(&mut s, &d, false, false, false)
        };
        assert!(!night);
        // Remix: refuses.
        let remix = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            fallen_star_burn(&mut s, &d, true, true, false)
        };
        assert!(!remix);
        // Shimmered: refuses (`!shimmered`, WorldItem.cs:656).
        let shimmered = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            fallen_star_burn(&mut s, &d_shimmered, true, false, false)
        };
        assert!(!shimmered);
        // Being grabbed: refuses (`!beingGrabbed`, WorldItem.cs:656).
        let grabbed = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            fallen_star_burn(&mut s, &d, true, false, true)
        };
        assert!(!grabbed);
        assert_eq!(rng, witness, "the four gates draw nothing");
        assert!(pool.slots().iter().all(|p| !p.active), "no dust on refusal");
        // Fired control: day, not remix, not shimmered, not grabbed.
        let mut control_gore = tr_core::gore::GorePool::new();
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut control_gore };
            fallen_star_burn(&mut s, &d, true, false, false)
        };
        assert!(fired);
        assert_eq!(pool.slots().iter().filter(|p| p.active).count(), 10, "10 burn dust");
        assert_eq!(control_gore.slots().iter().filter(|g| g.active).count(), 3, "3 gore bodies");
    }

    /// A fired burn spawns 10 type-15 dust at the drop's velocity
    /// (`WorldItem.cs:660`: `NewDust(position, width, height, 15, velocity.X,
    /// velocity.Y, 150, default, 1.2f)`): each dust's velocity is
    /// `drop.vel + Next(-20,21)*0.1` per axis, its position the 16-box default
    /// offset from `drop.pos`, then the 3 gore bodies' 9 draws.
    #[test]
    fn w4_g15_fallen_star_burn_spawns_ten() {
        let w = air();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let mut d = drop_at(75, 100.0, 100.0);
        d.vel = Vec2::new(1.0, 2.0);
        // The 10 dust default-block draws (16-box: `Next(12)`, `Next(12)`, two
        // `Next(-20,21)` jitters, frame `Next(3)`, scale `Next(-20,21)`).
        let mut expected = Vec::new();
        for _ in 0..10 {
            let jx = witness.next_max(SIZE as i32 - 4) as f32;
            let jy = witness.next_max(SIZE as i32 - 4) as f32;
            let vx = witness.next_range(-20, 21) as f32 * 0.1 + d.vel.x;
            let vy = witness.next_range(-20, 21) as f32 * 0.1 + d.vel.y;
            let _frame = witness.next_max(3);
            let _scale = witness.next_range(-20, 21);
            expected.push((
                Vec2::new(d.pos.x + jx + 4.0, d.pos.y + jy + 4.0),
                Vec2::new(vx, vy),
            ));
        }
        // The 3 gore bodies: `Next(16,18)` + the two kick rolls (`Gore.cs:1401-1402`).
        for _ in 0..3 {
            witness.next_range(16, 18);
            witness.next_range(10, 31);
            witness.next_range(-20, 21);
        }
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            fallen_star_burn(&mut s, &d, true, false, false)
        };
        assert!(fired);
        assert_eq!(rng, witness, "10 × NewDust six + 3 × (Next(16,18) + two gore kicks)");
        let active: Vec<_> = pool.slots().iter().filter(|p| p.active).collect();
        assert_eq!(active.len(), 10);
        for (p, (pos, vel)) in active.iter().zip(expected.iter()) {
            assert_eq!(p.dust_type, 15);
            assert_eq!(p.alpha, 150);
            assert_eq!(p.position, *pos, "16-box default offset from drop.position");
            assert_eq!(p.velocity, *vel, "velocity.X/Y passed to NewDust (WorldItem.cs:660)");
        }
    }

    /// The burn's gore siblings (`WorldItem.cs:662-665`): 3 × `Gore.NewGore(pos,
    /// velocity, Next(16, 18))` — the type roll then the two kick rolls
    /// (`Next(10, 31)` Y, `Next(-20, 21)` X, `Gore.cs:1401-1402`) per body, 9
    /// draws after the 10 dust, spawning three active type-16/17 gore bodies
    /// (alpha 100, scale 0.7, `Gore.cs:1435-1438`).
    #[test]
    fn w4_g15_fallen_star_burn_consumes_the_gore_draws() {
        let w = air();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut gore = tr_core::gore::GorePool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        for _ in 0..10 {
            nd_draws(&mut witness, SIZE as i32, SIZE as i32);
        }
        let mut expected = Vec::new();
        for _ in 0..3 {
            let ty = witness.next_range(16, 18); // `Main.rand.Next(16, 18)` (`:664`)
            let kick_y = witness.next_range(10, 31); // `Gore.cs:1401`
            let kick_x = witness.next_range(-20, 21); // `Gore.cs:1402`
            expected.push((ty, kick_y, kick_x));
        }
        let mut d = drop_at(75, 100.0, 100.0);
        d.vel = Vec2::new(1.0, 2.0);
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut gore };
            fallen_star_burn(&mut s, &d, true, false, false)
        };
        assert!(fired);
        assert_eq!(rng, witness, "10 × NewDust six + 3 × (Next(16,18) + two gore kicks)");
        let active: Vec<_> = gore.slots().iter().filter(|g| g.active).collect();
        assert_eq!(active.len(), 3, "three gore bodies spawned");
        for (g, (ty, kick_y, kick_x)) in active.iter().zip(expected.iter()) {
            assert_eq!(g.gore_type, *ty);
            assert!((16..18).contains(&g.gore_type), "gore type 16/17");
            assert_eq!(g.position, d.pos, "position = drop position");
            assert_eq!(g.velocity.y, d.vel.y - *kick_y as f32 * 0.1, "Y kick");
            assert_eq!(g.velocity.x, d.vel.x + *kick_x as f32 * 0.1, "X kick");
            assert_eq!(g.alpha, 100, "type 16/17 alpha 100 (Gore.cs:1435-1438)");
            assert_eq!(g.scale, 0.7, "type 16/17 scale 0.7");
        }
    }

    /// The 4143 expiry gates on `age_ticks > 300`; a fired expiry spawns 20
    /// type-15 dust with the CornflowerBlue→Indigo lerp colour
    /// (`WorldItem.cs:668-675`): per dust one `NextFloat` colour draw BEFORE
    /// the six `NewDust` draws, alpha 150, scale ×1.2 and
    /// `drop.vel + Next(-20,21)*0.1` velocity.
    #[test]
    fn w4_g15_mana_cloak_star_expiry() {
        let w = air();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let mut d = drop_at(4143, 100.0, 100.0);
        d.vel = Vec2::new(1.0, 2.0);
        d.age_ticks = 300; // not > 300: refuses
        let refused = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            mana_cloak_star_expiry(&mut s, &d)
        };
        assert!(!refused);
        assert_eq!(rng, witness);
        d.age_ticks = 301;
        // Fired witness: 20 × (`NextFloat` colour argument first, then
        // NewDust's six draws on the 16-box).
        let mut expected = Vec::new();
        for _ in 0..20 {
            let t = witness.next_float();
            let color = lerp_color(CORNFLOWER_BLUE, INDIGO, t);
            let jx = witness.next_max(SIZE as i32 - 4) as f32;
            let jy = witness.next_max(SIZE as i32 - 4) as f32;
            let vx = witness.next_range(-20, 21) as f32 * 0.1 + d.vel.x;
            let vy = witness.next_range(-20, 21) as f32 * 0.1 + d.vel.y;
            let _frame = witness.next_max(3);
            let scale = (1.0 + witness.next_range(-20, 21) as f32 * 0.01) * 1.2;
            expected.push((
                color,
                Vec2::new(d.pos.x + jx + 4.0, d.pos.y + jy + 4.0),
                Vec2::new(vx, vy),
                scale,
            ));
        }
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            mana_cloak_star_expiry(&mut s, &d)
        };
        assert!(fired);
        assert_eq!(rng, witness, "20 × (NextFloat colour + NewDust six)");
        let active: Vec<_> = pool.slots().iter().filter(|p| p.active).collect();
        assert_eq!(active.len(), 20);
        for (p, (color, pos, vel, scale)) in active.iter().zip(expected.iter()) {
            assert_eq!(p.dust_type, 15);
            assert_eq!(p.alpha, 150);
            assert_eq!(p.color, *color, "CornflowerBlue→Indigo lerp colour");
            assert_eq!(p.scale, *scale, "scale ×1.2");
            assert_eq!(p.position, *pos);
            assert_eq!(p.velocity, *vel);
        }
    }

    /// The 3822 despawn gates on !DD2; a fired despawn spawns `Next(18,24)`
    /// type-61 dust at `Center` (0×0 box, scale 1.7) with noGravity + noLight,
    /// then the post-arms `velocity *= 8f`, `velocity.Y--` and
    /// `position = Lerp(position, Center, 0.5)` (`WorldItem.cs:676-689`).
    #[test]
    fn w4_g15_dd2_energy_despawn() {
        let w = air();
        let c = ctx();
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        let d = drop_at(3822, 100.0, 100.0);
        // DD2 ongoing: refuses, no draw.
        let refused = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            dd2_energy_despawn(&mut s, &d, true)
        };
        assert!(!refused);
        assert_eq!(rng, witness);
        // Fired witness: the `Next(18,24)` count first, then per dust NewDust's
        // six draws on the 0×0 box (clamped to 5×5) + the type-61 tweak draw
        // (`Next(-10,6)` velocity.y, `velocity.x *= 0.3`, `scale *= 0.7`).
        let center = d.center();
        let count = witness.next_range(18, 24);
        let mut expected = Vec::new();
        for _ in 0..count {
            let jx = witness.next_max(1) as f32 + 4.0; // 5×5 box → Next(1) + 4
            let jy = witness.next_max(1) as f32 + 4.0;
            let vx = witness.next_range(-20, 21) as f32 * 0.1;
            let _vy = witness.next_range(-20, 21) as f32 * 0.1;
            let _frame = witness.next_max(3);
            let scale = (1.0 + witness.next_range(-20, 21) as f32 * 0.01) * 1.7;
            let tweak_y = witness.next_range(-10, 6) as f32 * 0.1;
            // The type-61 tweak: `velocity.y = tweak_y`, `velocity.x *= 0.3`,
            // `scale *= 0.7`; then the post-arms (`WorldItem.cs:682-684`).
            let pos = Vec2::new(center.x + jx, center.y + jy);
            let vel = Vec2::new(
                (vx * 0.3) * 8.0,
                tweak_y * 8.0 - 1.0,
            );
            let post_pos = pos + (center - pos) * 0.5;
            expected.push((post_pos, vel, scale * 0.7));
        }
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            dd2_energy_despawn(&mut s, &d, false)
        };
        assert!(fired);
        assert_eq!(rng, witness, "Next(18,24) + per dust (NewDust six + type-61 tweak draw)");
        let active: Vec<_> = pool.slots().iter().filter(|p| p.active).collect();
        assert_eq!(active.len(), count as usize, "Next(18,24) dust, got {count}");
        for (p, (pos, vel, scale)) in active.iter().zip(expected.iter()) {
            assert_eq!(p.dust_type, 61);
            assert_eq!(p.alpha, 0);
            assert_eq!(p.position, *pos, "Vector2.Lerp(position, Center, 0.5)");
            assert_eq!(p.velocity, *vel, "velocity *= 8f; velocity.Y--");
            assert_eq!(p.scale, *scale, "scale 1.7 with the type-61 ×0.7 tweak");
            assert!(p.no_gravity && p.no_light);
        }
    }

    // --- The shimmer-transform burst (`WorldItem.cs:1693-1721`). ----------

    /// The ShimmerEffect burst spawns 20 type-309 dust, each scale ×1.2 and a
    /// colour pick; the Item176 play precedes the loop. Drives the SHIPPED
    /// `crate::shimmer::shimmer_effect` (`shimmer.rs:358`) on the `UpdateItems`
    /// stream (no test-only copy), so the witness covers production.
    #[test]
    fn w4_g15_shimmer_effect_burst() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = air();
        // The full dust budget: the default 0 hits the >90% pressure band's
        // `Next(4)` refusal on every spawn.
        app.gfx_quality.max_dust_to_draw = 6000;
        app.camera = Vec2::new(100.0, 100.0);
        let mut witness = app.rngs.stream(crate::app::RngKey::UpdateItems).clone();
        // The Item176 play spends the private `GetRandomPitch` float on
        // `sound_style_random` (not this stream) PLUS one `Next(-6, 7)` on the
        // caller stream (the case-2 default pitch arm, `sound.rs:422`), then
        // each of the 20 dust spends NewDust's six + the colour pick.
        witness.next_range(-6, 7);
        let mut expected = Vec::new();
        for _ in 0..20 {
            let _jx = witness.next_max(1); // 1×1 box clamped to 5 → Next(1)
            let _jy = witness.next_max(1);
            let _vx = witness.next_range(-20, 21);
            let _vy = witness.next_range(-20, 21);
            let _frame = witness.next_max(3);
            let scale = (1.0 + witness.next_range(-20, 21) as f32 * 0.01) * 1.2;
            expected.push((shimmer_palette(witness.next_max(6)), scale));
        }
        crate::shimmer::shimmer_effect(
            &mut app,
            Vec2::new(100.0, 100.0),
            crate::app::RngKey::UpdateItems,
        );
        assert_eq!(*app.rngs.stream(crate::app::RngKey::UpdateItems), witness, "Item176 pitch + 20 × (NewDust six + colour)");
        let active: Vec<_> = app.dust.slots().iter().filter(|p| p.active).collect();
        assert_eq!(active.len(), 20);
        for (p, (color, scale)) in active.iter().zip(expected.iter()) {
            assert_eq!(p.dust_type, 309);
            assert_eq!(p.scale, *scale, "the burst's scale *= 1.2");
            assert_eq!(p.color, *color, "the Next(6) colour pick");
        }
    }

    /// The palette switch: cases 0/1/2 the bright tints, default the lavender.
    #[test]
    fn w4_g15_shimmer_palette_rows() {
        assert_eq!(shimmer_palette(0), Color::new(255, 255, 210, 255));
        assert_eq!(shimmer_palette(1), Color::new(190, 245, 255, 255));
        assert_eq!(shimmer_palette(2), Color::new(255, 150, 255, 255));
        for r in 3..6 {
            assert_eq!(shimmer_palette(r), Color::new(190, 175, 255, 255));
        }
    }

    /// The CornflowerBlue→Indigo lerp at the endpoints (the 4143 colour).
    #[test]
    fn w4_g15_lerp_endpoints() {
        assert_eq!(lerp_color(CORNFLOWER_BLUE, INDIGO, 0.0), CORNFLOWER_BLUE);
        assert_eq!(lerp_color(CORNFLOWER_BLUE, INDIGO, 1.0), INDIGO);
    }

    /// The sentinel is written through on a menu refusal (the C# writes
    /// `Main.dust[6000]`); the sparkle's post-arms land on the sentinel slot.
    /// `NewDust` returns BEFORE the default block on menu (`Dust.cs:78`), so
    /// only the gate + the post-arm draws ride the stream.
    #[test]
    fn w4_g15_menu_refusal_writes_sentinel() {
        let w = air();
        let c = menu_ctx();
        // Find a seed whose first Next(30) == 0 so the gate fires.
        let mut seed = 0;
        while UnifiedRandom::new(seed).next_max(30) != 0 {
            seed += 1;
        }
        let mut pool = DustPool::new();
        let mut audio = crate::audio::Audio::new(None);
        let mut rng = UnifiedRandom::new(seed);
        let mut witness = UnifiedRandom::new(seed);
        witness.next_max(30); // the gate
        // NewDust refused (menu): no default-block draws. The post-arms draw.
        let jx = witness.next_range(-8, 5);
        let jy = witness.next_range(-8, 5);
        let roll = witness.next_max(6);
        let mut d = drop_at(2, 100.0, 100.0);
        d.shimmered = true;
        let fired = {
            let mut s = DustSink { rng: &mut rng, dust: &mut pool, world: &w, ctx: &c, audio: &mut audio, gore: &mut tr_core::gore::GorePool::new() };
            shimmered_sparkle(&mut s, &d)
        };
        assert!(fired, "the slot index is returned even on refusal");
        assert_eq!(rng, witness, "menu refusal: gate + post-arms only");
        // The post-arms must land on slot 6000 (the C# writes `Main.dust[6000]`,
        // `Dust.cs:80`) — a regression that wrote them to a scanned slot would
        // leave the never-drawn sentinel at its defaults instead.
        let sentinel = pool.slot(DUST_SENTINEL);
        assert!(!sentinel.active, "the sentinel stays inactive");
        assert_eq!(
            (sentinel.position.x, sentinel.position.y),
            (jx as f32, jy as f32),
            "the two Next(-8,5) jitters land on the zero-initialised sentinel"
        );
        assert_eq!(sentinel.velocity, Vec2::ZERO, "velocity stays zero (0 × 0.3)");
        assert_eq!(sentinel.color, shimmer_palette(roll), "the Next(6) colour lands");
        // The slot default scale is 0.0, so `*= 1.1` stays 0.0 — a live spawn's
        // NewDust write would have set it near 1.0 before the post-arms.
        assert_eq!(sentinel.scale, 0.0, "the refused NewDust never set scale");
        assert!(
            pool.slots()
                .iter()
                .enumerate()
                .all(|(i, p)| i == DUST_SENTINEL || !p.active),
            "no other slot is written on a menu refusal"
        );
    }
}