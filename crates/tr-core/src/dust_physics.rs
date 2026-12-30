//! The per-type **physics** half of `Dust.UpdateDust` — the if-chain between
//! the `:485` move and the `:2420` screen-bottom kill (`Dust.cs:475-2419`).
//!
//! This is the sibling of [`crate::dust_table`] (the colour/fade half, S1-E-2)
//! and the body the [`crate::particles::DustPool::update_dust`] `type_arm` hook
//! dispatches (S1-E-3's skeleton). The pool owns the generic head/move/kills;
//! this module owns the per-type velocity / scale / alpha / rotation / active /
//! position / `noGravity` / `noLight` mutations, in the C#'s exact statement
//! order, with every `Main.rand` draw preserved on the caller's stream.
//!
//! # Scope (W4-d50, the dust foundation)
//!
//! The ROADMAP S1-E-2/E-3 remainder is "E-2's if-chain arms / light arms at
//! `:475-2419`". This module ports the **physics** column. The other columns
//! are not duplicated here:
//!
//! - **light** — every `Lighting.AddLight` in the chain is the S1-E-5 column
//!   (`tr-app::dust_lights`, which already feeds the 42 RNG-free FIRST-ladder
//!   arms). Each skipped `AddLight` is cited at its arm below so the light feed
//!   can reconcile timing. Where the C# computes a light from a POST-mutation
//!   scale (206 `:815`, 174 `:880`, 230 `:658`, 309 `:497`, 261 `:719-724`), the
//!   mutation lands HERE and the feed reads the post-update record — the
//!   feed's local-decrement compensations for 206/174/230/309/261 were RETIRED
//!   at the W4-d50 wiring (research/69 §5 — see ANALYSIS "The dust physics
//!   chain (W4-d50)" + its wiring-resume section).
//! - **`customData`** — `particles.rs`'s `Dust` record carries the `Color` /
//!   `NPC` / `Vector2` / `int` / `float` / `Player` / `Projectile` tag kinds.
//!   The Player / Projectile / float follower halves run in the chain from
//!   [`DustPhysicsEnv::player_delta`] / [`DustPhysicsEnv::projectile_delta`]
//!   (`minecart::tick` injects both); the 31 NPC follower (`:1352-1371`) reads
//!   `Dust::custom_npc` and gates the `else if (noGravity)` arm (`:1372`),
//!   which is reachable for untagged dust. The 228/229/279 NPC half
//!   (`:903-906`, `npc.oldPos[1]`) is not carried.
//! - **`Main.snowDust`** (`:1822`) — a `Main` static (`Main.cs:621`), not a
//!   `Dust` one; the 76 arm feeds it through [`DustPhysicsEnv::snow_dust`]
//!   (the `sand_storm_count` env-delta pattern — the d54 ONE-EDIT hunk
//!   `84eb739b`, research/131 §7.2a), and the caller lands the delta on
//!   `DustPool::snow_dust` after the pass (the head reset `:436` rides
//!   `update_dust`, so the post-pass write lands the exact count).
//!
//! # Wiring (W4-d50 resume — WIRED, research/69 §4-6+8)
//!
//! The generic loop (`particles.rs::update_dust`) calls [`pre_move`] BEFORE
//! `position += velocity` (`Dust.cs:475-480` precedes `:485`) — the `:481-484`
//! lava-bubble increment stays INLINE in the skeleton (g13's canonical,
//! landed + witnessed; the `pre_move` 35 arm is stripped, research/69 §4) —
//! and the live tick (`tr-app::minecart::tick`, the `dust_phase` slot) passes
//! [`type_chain`] as the `type_arm` hook AFTER the move (`:486-2419`); the
//! hook's `bool` is [`type_chain`]'s return — `true` exactly when a SECOND-chain
//! arm matched (`:2207-2411`), so the skeleton's final `else if (type != 304 &&
//! noGravity)` gravity tail (`:2412-2419`) is suppressed, exactly as the C#'s else-if
//! structure does. The FIRST ladder's standalone arms (213/268 included) return
//! `false` and take the tail alongside, the corrected S1-E-3 chain reading.
//! The minecart 213 / sand 268 hand-dispatches retired into the chain (their
//! bodies WERE the chain's arms).
//! Child `NewDust` spawns (159/164/173/160/162) are recorded in
//! [`DustPhysicsEnv::spawns`] and allocated **inline** by the pool's
//! [`crate::particles::DustPool::update_dust_spawning`] right after this
//! chain returns for the triggering slot — the C# position
//! (`Dust.cs:1158-1163` and siblings). The live tick uses that entry point, so the child's
//! own `NewDust` draws stay at the triggering stream position, its `:102` cull
//! reads the running `Dust.dCount` (`:448`), and a child that lands after the
//! current slot is revisited by the same pass (the `for i` scan, `:439`).
//!
//! # RNG census — every `Main.rand` draw in the chain, in per-slot C# order
//!
//! The chain rolls the caller's stream (the C#'s single `Main.rand`). One draw
//! = one stream step; no new streams. In source order, per active slot:
//!
//! | arm | C# | draws (in order) | gate |
//! | --- | --- | --- | --- |
//! | 235 | `:890` | `Next(-100,101)` ×2 | always (the `vector3` is DEAD — computed, never used; the draws are kept) |
//! | 159 noGravity | `:1142` | `Next(2)` | `scale >= 0.7` (the `< 0.7` branch draws nothing) |
//! | 159 gravity | `:1156-1158` | `Next(-10,11)` ×2, `Next(5)` | always; `Next(5)==0` → child `NewDust` (`:1160`) |
//! | 164 noGravity | `:1180` | `Next(2)` | `scale >= 0.7` |
//! | 164 gravity | `:1194-1196` | `Next(-10,11)` ×2, `Next(5)` | always; `==0` → child (`:1198`) |
//! | 173 noGravity | `:1215-1216` | `Next(-20,21)` ×2 | always |
//! | 173 gravity | `:1223-1225` | `Next(-10,11)` ×2, `Next(10)` | always; `==10` → child (`:1227`) |
//! | 160/162 noGravity | `:1292-1293` | `Next(-20,21)` ×2 | always |
//! | 160/162 gravity | `:1299-1301` | `Next(-10,11)` ×2, `Next(50)` | always; `scale>0.3 && ==0` → child (`:1303`) |
//! | 168 | `:1318-1319` | `Next(-10,11)` ×2 | always |
//! | 34/35/152 wet | `:2036`,`:2052` | `Next(2)`, `Next(-10,10)` | only the WET else-branch (dry sets `scale=0`, draws nothing) |
//! | 41 | `:2092-2093` | `Next(-10,11)` ×2 | always |
//! | 44 | `:2120-2121` | `Next(-10,11)` ×2 | always |
//!
//! Each child `NewDust` then rolls the spawn family's OWN draws (the pressure
//! bands + the default block, `particles.rs::new_dust`, `Dust.cs:121-200`) on
//! the SAME stream, in the C#'s mid-pass position. The skeleton's ChildSafety
//! head re-type (`:453-473`, `Next(2)`/`NextFloat`/`Next(3)`) precedes all of
//! these and is already ported in `update_dust`. No OTHER arm draws: the torch
//! family, the gem dusts, 304, 139-142, the bubble family's dry path, 27/45,
//! 76/268/270/271, the second chain and the generic tails are RNG-free.
//!
//! # Numeric conventions
//!
//! `MathHelper.Lerp(a,b,t) = a + (b-a)*t` (`:1827`,`:1877`). XNA
//! `Vector2.Normalize` uses `inv = 1f / (float)Math.Sqrt(X*X+Y*Y)` then
//! reciprocal multiplies, with NO zero guard (`:891`,`:918`,`:2173`); the port
//! mirrors that (`xna_normalize`), not glam's `normalize_or_zero`.
//! `rotation++`/`--` are `+= 1.0`/`-= 1.0` (the C# `float` field). The
//! `1.0050251f` / `0.0043982295f` literals are transcribed verbatim.

use crate::edit::solid_tile;
use crate::particles::{Color, Dust, DustRng};
use crate::world::World;
use glam::Vec2;

/// A child `NewDust` the chain requests mid-pass (159/164/173/160/162). The C#
/// calls `Dust.NewDust(pos, w, h, type)` (default Speed/Alpha/Color, Scale=1)
/// then writes `noGravity = true` and `scale = dust.scale * mul`
/// (`Dust.cs:1161-1162`, `:1199-1200`, `:1228-1229`, `:1304-1305`), where
/// `dust` aliases `Main.dust[i]` (the parent slot; if `NewDust` reuses that
/// slot the read is the fresh child's own scale). The pool's
/// [`crate::particles::DustPool::update_dust_spawning`] allocates each request
/// inline, at the triggering slot: `new_dust(..., scale = 1.0)` then
/// `slot.no_gravity = true; slot.scale = parent.scale * scale_mul` (or
/// `fresh.scale * scale_mul` on self-reuse).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DustChildSpawn {
    pub position: Vec2,
    pub width: i32,
    pub height: i32,
    pub dust_type: i32,
    /// The emitter's `dust.scale` at the C# `NewDust` call
    /// (`Dust.cs:1162`/`:1200`/`:1229`/`:1305` read `dust.scale * 2.5f` /
    /// `* 1.5f` BEFORE the later burn-out tail `:2196-2206` steps the parent).
    pub parent_scale: f32,
    /// The post-write scale multiplier (`2.5` / `1.5` / `1.0`).
    pub scale_mul: f32,
}

/// The per-tick inputs the chain reads as `Main`/`Collision`/`Lighting` statics.
/// The probes are injected (tr-core cannot depend on tr-app's `Player`
/// collision port — the same seam shape as the pool's `WetProbe`).
pub struct DustPhysicsEnv<'a> {
    /// `WorldGen.SolidTile(Framing.GetTileSafely(pos))` for the 278 arm
    /// (`:2274`); the indexed `solid_tile` port (`edit/kill.rs`).
    pub world: &'a World,
    /// `Sandstorm.ShowSandstormVisuals()` (`Dust.cs:438`, read by 268 `:1869`).
    pub show_sandstorm_visuals: bool,
    /// `Main.player[Main.myPlayer].velocity.X` (27/45 `:1756`,`:1760`).
    pub player_vx: f32,
    /// `Main.player[Main.myPlayer].velocity.Y` (76 `:1824`, 268 `:1874`).
    pub player_vy: f32,
    /// `Main.player[Main.myPlayer].wet` (27/45 `:1754`).
    pub player_wet: bool,
    /// `Main.player[i].Center` for the 235 fadeIn homing (`Dust.cs:2166`),
    /// indexed by the C# slot `num108 = (int)fadeIn - 1`: the 235 spawn sites
    /// (NPC.cs:92221-92238 soul drain) write `fadeIn = i + 1` for ANY active
    /// player `i`, so `num108` is the drained player's own slot. An index past
    /// the slice reads the default-constructed `Player.Center` `(10, 21)`
    /// (width 20 / height 42 at the origin, `Player.cs` ctor) — the value an
    /// inactive C# slot carries.
    pub player_centers: &'a [Vec2],
    /// `Main.player[Main.myPlayer].position - oldPosition` — the
    /// `customData is Player` follower delta (`Dust.cs:519`,`:581`,`:640`,
    /// `:711`,`:739`,`:911`,`:1521`,`:1678`,`:2319`,`:2345`,`:2403`).
    pub player_delta: Vec2,
    /// `Main.projectile[i].position - oldPosition` while slot `i` is active,
    /// `None` when inactive — the `customData is Projectile` follower
    /// (`Dust.cs:521-528`,`:583-590`,`:597-604`,`:643-647`).
    pub projectile_delta: &'a dyn Fn(usize) -> Option<Vec2>,
    /// `Collision.SolidCollision(position, width, height)` (`Collision.cs`).
    pub solid_collision: &'a dyn Fn(Vec2, f32, f32) -> bool,
    /// `Collision.WetCollision(position, width, height)` (`Collision.cs:1572`).
    pub wet_collision: &'a dyn Fn(Vec2, f32, f32) -> bool,
    /// `Lighting.GetColor(tileX, tileY)` as sRGB bytes (43 `:1480`, 244-247
    /// `:1412` — the latter only feeds the skipped light, so the probe is read
    /// solely by 43's death check). The real sample rides the light pass
    /// (S1-E-5); until that seam is wired the caller passes the bright default.
    pub light_color: &'a dyn Fn(i32, i32) -> Color,
    /// The child-spawn sink (the census's `NewDust` requests); the pool's
    /// [`crate::particles::DustPool::update_dust_spawning`] drains it inline,
    /// at the triggering slot.
    pub spawns: &'a mut Vec<DustChildSpawn>,
    /// `Dust.SandStormCount++` (268 `:1866`) accumulated as a delta; the caller
    /// adds it to the pool after the pass (the skeleton resets the counter to 0
    /// at the head, `:437`, so the post-pass add lands the exact count).
    pub sand_storm_count: &'a mut i32,
    /// `Main.snowDust++` (76 `:1822`) accumulated as a delta; the caller
    /// lands it on `pool.snow_dust` after the pass (the head reset `:436`
    /// rides `update_dust`, so the post-pass write lands the exact count).
    pub snow_dust: &'a mut i32,
}

/// `MathHelper.Lerp(value1, value2, amount)` = `value1 + (value2 - value1) *
/// amount` (the 76/268 fall-lerp, `:1827`/`:1877`).
#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// XNA `Vector2.Normalize` — `inv = 1f / (float)Math.Sqrt(X*X + Y*Y)`, then
/// `X *= inv; Y *= inv`; NO zero guard (`:2173`).
#[inline]
fn xna_normalize(v: Vec2) -> Vec2 {
    let inv = 1.0 / xna_length(v);
    Vec2::new(v.x * inv, v.y * inv)
}

/// XNA `Vector2.Length`: `X*X + Y*Y` in f32, `Math.Sqrt` in double, cast to
/// f32 (`Vector2.cs`).
#[inline]
fn xna_length(v: Vec2) -> f32 {
    ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32
}

/// The pre-move per-type statements (`Dust.cs:475-480`), which the C# runs
/// BEFORE `position += velocity` (`:485`). The generic loop runs this inside
/// `update_dust` ahead of the move (the W4-d50 wiring). The `:481-484`
/// lava-bubble counter is STRIPPED from here (research/69 §4 strip-contract):
/// the skeleton's inline increment is CANONICAL — exactly one `+= 1` per live
/// 35 per pass, at the C#'s exact pre-move position — and the now-unused
/// `lava_bubbles` parameter is dropped with it (§4: "d50's to drop").
pub fn pre_move(d: &mut Dust) {
    // `:475-480` — the 299/300/301 (`(uint)(type-299) <= 2`) + 305 family.
    // C#'s `int` subtraction is unchecked: `type < 299` wraps and fails the
    // `uint` range test; `wrapping_sub` matches that (no debug overflow panic).
    let num3 = d.dust_type;
    if (num3.wrapping_sub(299) as u32) <= 2 || num3 == 305 {
        d.scale *= 0.96;
        d.velocity.y -= 0.01;
    }
}

#[cfg(test)]
mod pre_move_tests {
    use super::*;

    /// `Dust.cs:475-480`: types below 299 must not overflow (`num3 - 299` is
    /// unchecked in C#); only 299..=301 and 305 take the shrink/lift.
    #[test]
    fn pre_move_handles_types_outside_the_299_family_without_overflow() {
        for ty in [0, 1, 2, 298, 302, 303, 304, 306, 331] {
            let mut d = Dust {
                dust_type: ty,
                scale: 1.0,
                ..Default::default()
            };
            pre_move(&mut d);
            assert_eq!(d.scale, 1.0, "type {ty}");
            assert_eq!(d.velocity.y, 0.0, "type {ty}");
        }
        for ty in [299, 300, 301, 305] {
            let mut d = Dust {
                dust_type: ty,
                scale: 1.0,
                ..Default::default()
            };
            pre_move(&mut d);
            assert_eq!(d.scale, 0.96, "type {ty}");
            assert_eq!(d.velocity.y, -0.01, "type {ty}");
        }
    }
}

#[cfg(test)]
mod custom_data_follower_tests {
    use super::*;
    use crate::particles::Dust;

    struct NoRng;
    impl DustRng for NoRng {
        fn next_max(&mut self, _max: i32) -> i32 {
            0
        }
        fn next_range(&mut self, min: i32, _max: i32) -> i32 {
            min
        }
        fn next_float(&mut self) -> f32 {
            0.0
        }
    }

    fn with_env(
        d: &mut Dust,
        player_delta: Vec2,
        player_centers: &[Vec2],
        player_v: (f32, f32),
        proj: &dyn Fn(usize) -> Option<Vec2>,
    ) -> bool {
        let w = World::new("dust".into(), 16, 16);
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        let mut env = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: player_v.0,
            player_vy: player_v.1,
            player_wet: false,
            player_centers,
            player_delta,
            projectile_delta: proj,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(d, &mut NoRng, &mut env)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    /// `Dust.cs:1250-1264` — type 304 Player homing.
    #[test]
    fn type_304_follows_player_velocity_and_center() {
        let mut d = Dust {
            dust_type: 304,
            active: true,
            scale: 1.0,
            alpha: 255,
            position: Vec2::new(60.0, 80.0),
            custom_player: true,
            ..Default::default()
        };
        let centers = [Vec2::new(100.0, 21.0)];
        let _ = with_env(&mut d, Vec2::ZERO, &centers, (2.0, 0.0), &|_: usize| None::<Vec2>);
        // remap(1.0015, 1, 1.05, 1, 0) = 0.97 → position.x += 2 * 0.97.
        assert!(close(d.position.x, 61.94), "{}", d.position.x);
        // (100 - 61.94) * 0.01 = 0.3806; lerp(0, 0.3806, 0.97 * 0.2).
        assert!(close(d.velocity.x, 0.3806 * 0.194), "{}", d.velocity.x);
    }

    /// `Dust.cs:1347-1351` — type 31 float customData velocity sink.
    #[test]
    fn type_31_adds_float_custom_data_to_vy() {
        let mut d = Dust {
            dust_type: 31,
            active: true,
            scale: 1.0,
            velocity: Vec2::new(1.0, 2.0),
            custom_float: Some(0.5),
            ..Default::default()
        };
        let _ = with_env(&mut d, Vec2::ZERO, &[], (0.0, 0.0), &|_: usize| None::<Vec2>);
        assert!(close(d.velocity.y, 2.0 * 0.98 + 0.5), "{}", d.velocity.y);
    }

    /// `Dust.cs:637-641` — 263/264 Player follow then `customData = null`.
    #[test]
    fn type_263_follows_then_clears_player_tag() {
        let mut d = Dust {
            dust_type: 263,
            active: true,
            scale: 1.0,
            position: Vec2::new(10.0, 10.0),
            custom_player: true,
            ..Default::default()
        };
        let _ = with_env(&mut d, Vec2::new(0.5, 0.25), &[], (0.0, 0.0), &|_: usize| None::<Vec2>);
        assert_eq!(d.position, Vec2::new(10.5, 10.25));
        assert!(!d.custom_player, "customData = null at :641");
    }

    /// `Dust.cs:576-590` — 86-92/286 Projectile follow via the active probe.
    #[test]
    fn type_86_follows_active_projectile_only() {
        let probe = |i: usize| if i == 2 { Some(Vec2::new(1.5, -0.5)) } else { None::<Vec2> };
        let mut d = Dust {
            dust_type: 86,
            active: true,
            scale: 1.0,
            position: Vec2::new(10.0, 10.0),
            custom_projectile: Some(2),
            ..Default::default()
        };
        let _ = with_env(&mut d, Vec2::ZERO, &[], (0.0, 0.0), &probe);
        assert_eq!(d.position, Vec2::new(11.5, 9.5));
        let mut d2 = Dust {
            dust_type: 86,
            active: true,
            scale: 1.0,
            position: Vec2::new(10.0, 10.0),
            custom_projectile: Some(2),
            ..Default::default()
        };
        let _ = with_env(&mut d2, Vec2::ZERO, &[], (0.0, 0.0), &|_: usize| None::<Vec2>);
        assert_eq!(d2.position, Vec2::new(10.0, 10.0), "inactive projectile");
    }

    /// `Dust.cs:660-668` — type 230 Player homing (scale bound + velocity).
    #[test]
    fn type_230_homes_on_player_center() {
        let mut d = Dust {
            dust_type: 230,
            active: true,
            no_gravity: true,
            scale: 1.0,
            position: Vec2::new(90.0, 80.0),
            custom_player: true,
            ..Default::default()
        };
        let centers = [Vec2::new(80.0, 80.0)];
        let _ = with_env(&mut d, Vec2::ZERO, &centers, (0.0, 0.0), &|_: usize| None::<Vec2>);
        assert!(close(d.scale, 10.0 / 24.0 - 1.0 - 0.01), "{}", d.scale);
        assert!(close(d.velocity.x, -2.0 * 0.99), "{}", d.velocity.x);
        assert_eq!(d.velocity.y, 0.0);
    }

    /// `Dust.cs:516-528` / `:908-912` — 325 and 228 Player position deltas.
    #[test]
    fn type_325_and_228_follow_player_position_delta() {
        for ty in [325, 228, 267, 43, 219, 226, 272] {
            let mut d = Dust {
                dust_type: ty,
                active: true,
                scale: 1.0,
                position: Vec2::new(10.0, 10.0),
                custom_player: true,
                color: Color::WHITE,
                ..Default::default()
            };
            let _ = with_env(&mut d, Vec2::new(0.5, 0.25), &[], (0.0, 0.0), &|_: usize| None::<Vec2>);
            assert_eq!(d.position, Vec2::new(10.5, 10.25), "type {ty}");
        }
    }
}

/// The per-type physics chain (`Dust.cs:486-2419`), post-move. Returns `true`
/// exactly when a SECOND-chain arm matched (`:2207-2411`), so the caller's
/// generic gravity tail (`:2412-2419`, the skeleton's final `else if`) is suppressed.
/// Every `Lighting.AddLight` is the S1-E-5 column (cited, skipped); the
/// `customData` follower halves run in C# statement order (the int / Vector2 /
/// NPC / float / Player / Projectile kinds). RNG draws ride `rng` in the
/// census order.
pub fn type_chain<R: DustRng>(d: &mut Dust, rng: &mut R, env: &mut DustPhysicsEnv<'_>) -> bool {
    let ty = d.dust_type;
    // AddLight-time scale snapshot (`Dust.cs:1130-2382`): arms with no
    // pre-light scale write read the entry scale verbatim; the grow arms
    // re-stamp right after their pre-light grow, before any post-AddLight
    // write and before the generic fadeIn/burn-out tail (`:2158-2206`).
    d.light_scale_sample = d.scale;
    // First-ladder `AddLight` scale (`Dust.cs:491-1121`, `dust_lights.rs`):
    // the entry scale is the exact scale every first-ladder light arm reads
    // (the light precedes the arm's own post-light writes: 309 `*= 0.97`
    // `:497`, 230 `+= 0.02` `:658`, 261 drift `:726-735`), so it captures the
    // PRE-`fadeIn` branch the C# takes at `:2158` even on the ramp-crossing
    // tick (206/174 re-stamp after their pre-light decrement below).
    d.arm_light_scale = Some(d.scale);
    // AddLight-time position snapshot (`Dust.cs:514`, `:574`, `:635`, `:706`,
    // `:724`, `:1516`, `:2291-2303`, `:2331`, `:2389`): those lights precede
    // the arm's Player/Projectile/NPC follower (`:516-528`, `:576-591`,
    // `:637-647`, `:708-713`, `:736-740`, `:1518-1522`, `:2316-2320`,
    // `:2342-2346`, `:2400-2409`), so the light feeds anchor on this stamp
    // instead of the post-follower record.
    d.arm_light_pos = Some(d.position);

    // ---- FIRST ladder: the standalone ifs `:486-887` (post-move) ----

    // `:486-490` — type 258.
    if ty == 258 {
        d.no_gravity = true;
        d.scale += 0.015;
    }
    // `:491-498` — ShimmerSpark 309: AddLight (`:496`, S1-E-5) then the shrink.
    if ty == 309 {
        d.scale *= 0.97;
    }
    // `:499-529` — PinkPhaseblade 325: AddLight (`:514`, S1-E-5) then the
    // Player / Projectile customData follower (`:516-528`).
    if ty == 325 {
        if d.custom_player {
            d.position += env.player_delta;
        } else if let Some(i) = d.custom_projectile {
            if let Some(delta) = (env.projectile_delta)(i) {
                d.position += delta;
            }
        }
    }
    // `:530-575` — the gem dusts 86-92/286: AddLight (`:574`) only — S1-E-5.
    // `:576-591` — the gem dusts' Player / Projectile customData follower.
    if (86..=92).contains(&ty) || ty == 286 {
        if d.custom_player {
            d.position += env.player_delta;
        } else if let Some(i) = d.custom_projectile {
            if let Some(delta) = (env.projectile_delta)(i) {
                d.position += delta;
            }
        }
    }
    // `:592-596` — AmberBolt 262: AddLight (`:595`) only — S1-E-5.
    // `:597-604` — type 240's Projectile customData follower.
    if ty == 240 {
        if let Some(i) = d.custom_projectile {
            if let Some(delta) = (env.projectile_delta)(i) {
                d.position += delta;
            }
        }
    }
    // `:605-608` — type 329: the solid-contact shrink.
    if ty == 329 && (env.solid_collision)(d.position, 4.0, 4.0) {
        d.scale *= 0.8;
    }
    // `:609-629` — 259/6/158/135's `customData is int` arm (0/1 solid-contact
    // damp: 0 → solid && fadeIn == 0 → scale*=0.9, velocity*=0.25; 1 → the
    // unconditional scale*=0.98 + velocity.Y*=0.98 first, then the same
    // solid damp).
    if matches!(ty, 259 | 6 | 158 | 135) {
        if let Some(cv) = d.custom_int {
            if cv == 0 {
                if (env.solid_collision)(d.position - Vec2::ONE * 5.0, 10.0, 10.0)
                    && d.fade_in == 0.0
                {
                    d.scale *= 0.9;
                    d.velocity *= 0.25;
                }
            } else if cv == 1 {
                d.scale *= 0.98;
                d.velocity.y *= 0.98;
                if (env.solid_collision)(d.position - Vec2::ONE * 5.0, 10.0, 10.0)
                    && d.fade_in == 0.0
                {
                    d.scale *= 0.9;
                    d.velocity *= 0.25;
                }
            }
        }
        // A05-0107 / `Dust.cs:609-628`: the damp above precedes the
        // torch-family light (`:925`), so the light reads the post-damp scale.
        d.arm_light_scale = Some(d.scale);
    }
    // `:630-648` — PortalBolt/Trail 263/264: AddLight (`:635`, S1-E-5) + the
    // Player / Projectile customData follower (`:637-647`); the Player tag is
    // cleared after the follow (`dust.customData = null`, `:641`).
    if ty == 263 || ty == 264 {
        if d.custom_player {
            d.position += env.player_delta;
            d.custom_player = false;
        } else if let Some(i) = d.custom_projectile {
            if let Some(delta) = (env.projectile_delta)(i) {
                d.position += delta;
            }
        }
    }
    // `:649-669` — type 230: AddLight (`:659`) reads the PRE-increment scale,
    // then `scale += 0.02f` (`:658`); the Player customData homing (`:660-668`)
    // follows. The light feed must recover the pre-increment scale.
    if ty == 230 {
        d.scale += 0.02;
        if d.custom_player {
            // `:662` `((Player)dust.customData).Center` — the local slot.
            let center = env
                .player_centers
                .first()
                .copied()
                .unwrap_or(Vec2::new(10.0, 21.0));
            let mut vector = d.position - center;
            let num17 = xna_length(vector);
            vector /= num17; // XNA `vector /= num17` — no zero guard
            // `Math.Min(dust.scale, num17 / 24f - 1f)` — NaN when num17 == 0.
            let bound = num17 / 24.0 - 1.0;
            d.scale = if bound.is_nan() {
                bound
            } else {
                d.scale.min(bound)
            };
            d.velocity -= vector * (100.0 / 50.0f32.max(num17));
        }
    }
    // `:670-674` — 154/218: the spin + shrink.
    if ty == 154 || ty == 218 {
        d.rotation += d.velocity.x * 0.3;
        d.scale -= 0.03;
    }
    // `:675-689` — type 172: AddLight (`:688`) only — S1-E-5.
    // `:690-714` — type 182: `rotation++` (`:692`), AddLight (`:706`, S1-E-5),
    // the Player customData follower (`:708-713`): follow, then clear the tag.
    if ty == 182 {
        d.rotation += 1.0;
        if d.custom_player {
            d.position += env.player_delta;
            d.custom_player = false;
        }
    }
    // `:715-741` — AncientLight 261: AddLight (`:724`, S1-E-5), the noGravity
    // drift, the per-axis damp + shrink, the Player customData follower
    // (`:736-740`).
    if ty == 261 {
        if d.no_gravity {
            d.velocity *= 0.93;
            if d.fade_in == 0.0 {
                d.scale += 0.0025;
            }
        }
        d.velocity *= Vec2::new(0.97, 0.99);
        d.scale -= 0.0025;
        if d.custom_player {
            d.position += env.player_delta;
        }
    }
    // `:742-756` — CrystalPulse 254: AddLight (`:755`) only — S1-E-5.
    // `:757-771` — CrystalPulse2 255: AddLight (`:770`) only — S1-E-5.
    // `:772-775` — type 211: the noLight solid-contact kill.
    if ty == 211 && d.no_light && (env.solid_collision)(d.position, 4.0, 4.0) {
        d.active = false;
    }
    // `:776-779` — type 284: the solid-contact damp (fadeIn-gated).
    if ty == 284
        && (env.solid_collision)(d.position - Vec2::ONE * 4.0, 8.0, 8.0)
        && d.fade_in == 0.0
    {
        d.velocity *= 0.25;
    }
    // `:780-801` — the Sparks 213/260: `rotation = 0f` (`:782`) + AddLight
    // (`:800`, S1-E-5). The rotation rebuild at `:2154-2157` follows.
    if ty == 213 || ty == 260 {
        d.rotation = 0.0;
    }
    // `:802-812` — Chlorophyte 157: AddLight (`:811`) only — S1-E-5.
    // `:813-824` — type 206: `scale -= 0.1f` (`:815`) THEN AddLight (`:823`)
    // from the new scale — the feed reads the post-decrement record.
    if ty == 206 {
        d.scale -= 0.1;
        d.arm_light_scale = Some(d.scale); // `:815` decrement precedes the light
    }
    // `:825-835` — type 163: AddLight (`:834`) only — S1-E-5.
    // `:836-846` — type 205: AddLight (`:845`) only — S1-E-5.
    // `:847-857` — IchorSplash 170: AddLight (`:856`) only — S1-E-5.
    // `:858-867` — UltraBrightTorch 156: AddLight (`:866`) only — S1-E-5.
    // `:868-873` — BoneTorch 234: AddLight (`:872`) only — S1-E-5.
    // `:874-877` — type 175: the shrink.
    if ty == 175 {
        d.scale -= 0.05;
    }
    // `:878-887` — InfernoFlame 174: `scale -= 0.01f` (`:880`) THEN AddLight
    // (`:886`) from the new scale — the feed reads the post-decrement record.
    if ty == 174 {
        d.scale -= 0.01;
        d.arm_light_scale = Some(d.scale); // `:880` decrement precedes the light
    }

    // ---- FIRST ladder: the big else-if chain `:888-1904` ----

    if ty == 235 {
        // `:888-894` — `vector3` is computed (two Next(-100,101), Normalize,
        // *15) and NEVER used — dead. The two draws are kept (stream fidelity).
        let _ = rng.next_range(-100, 101);
        let _ = rng.next_range(-100, 101);
        // `:893`.
        d.scale -= 0.01;
    } else if matches!(
        ty,
        228 | 279
            | 229
            | 6
            | 242
            | 135
            | 127
            | 187
            | 75
            | 169
            | 29
            | 59..=65
            | 158
            | 293
            | 294
            | 295
            | 296
            | 297
            | 298
            | 302
            | 307
            | 310
    ) {
        // `:895-1097` — the torch/fire family. `:897-900` the gravity half.
        if !d.no_gravity {
            d.velocity.y += 0.05;
        }
        // `:901-921` — the 229/228/279 customData follower: Player (position +=
        // player.position - oldPosition) else Vector2: `vector4 = customData -
        // position`; if non-zero XNA-normalize; then
        // `velocity = (velocity * 4 + vector4 * velocity.Length()) / 5`.
        // (The NPC half `:903-906` reads `npc.oldPos[1]`, not carried.)
        if matches!(ty, 229 | 228 | 279) {
            if d.custom_player {
                d.position += env.player_delta;
            } else if let Some(cd) = d.custom_vec {
                let mut v = cd - d.position;
                if v != Vec2::ZERO {
                    let inv = 1.0 / xna_length(v);
                    v = Vec2::new(v.x * inv, v.y * inv);
                }
                let len = xna_length(d.velocity);
                d.velocity = (d.velocity * 4.0 + v * len) / 5.0;
            }
        }
        // `:923-1096` — the family AddLight chain (the per-type caps + torch
        // ids) — S1-E-5 (`dust_lights::torch_family_light`).
    } else if ty == 306 {
        // `:1098-1110`.
        if !d.no_gravity {
            d.velocity.y += 0.05;
        }
        d.scale -= 0.04;
        if (env.solid_collision)(d.position - Vec2::ONE * 5.0, 10.0, 10.0) && d.fade_in == 0.0 {
            d.scale *= 0.9;
            d.velocity *= 0.25;
        }
    } else if ty == 269 {
        // `:1111-1127` — Sandnado: AddLight (`:1120`, S1-E-5) + the Vector2
        // customData velocity half (`:1122-1126`):
        // `velocity.X += 1f * Sign(customData.X - position.X) * scale`
        // (`Math.Sign` returns 0 at zero).
        if let Some(cd) = d.custom_vec {
            let dx = cd.x - d.position.x;
            let sign = if dx > 0.0 {
                1.0
            } else if dx < 0.0 {
                -1.0
            } else {
                0.0
            };
            d.velocity.x += 1.0 * sign * d.scale;
        }
    } else if ty == 159 {
        // `:1128-1165` — AddLight (`:1135`, S1-E-5) then the motion split.
        if d.no_gravity {
            if d.scale < 0.7 {
                d.velocity *= 1.075;
            } else if rng.next_max(2) == 0 {
                d.velocity *= -0.95;
            } else {
                d.velocity *= 1.05;
            }
            d.scale -= 0.03;
        } else {
            d.scale += 0.005;
            d.velocity *= 0.9;
            d.velocity.x += rng.next_range(-10, 11) as f32 * 0.02;
            d.velocity.y += rng.next_range(-10, 11) as f32 * 0.02;
            if rng.next_max(5) == 0 {
                // `:1160-1162` — the child NewDust (noGravity, scale*2.5).
                env.spawns.push(DustChildSpawn {
                    position: d.position,
                    width: 4,
                    height: 4,
                    dust_type: ty,
                    parent_scale: d.scale,
                    scale_mul: 2.5,
                });
            }
        }
    } else if ty == 164 {
        // `:1166-1203` — AddLight (`:1173`, S1-E-5); the 159 shape with the
        // gravity scale sign flipped (`-= 0.005f`, `:1192`).
        if d.no_gravity {
            if d.scale < 0.7 {
                d.velocity *= 1.075;
            } else if rng.next_max(2) == 0 {
                d.velocity *= -0.95;
            } else {
                d.velocity *= 1.05;
            }
            d.scale -= 0.03;
        } else {
            d.scale -= 0.005;
            d.velocity *= 0.9;
            d.velocity.x += rng.next_range(-10, 11) as f32 * 0.02;
            d.velocity.y += rng.next_range(-10, 11) as f32 * 0.02;
            if rng.next_max(5) == 0 {
                // `:1198-1200`.
                env.spawns.push(DustChildSpawn {
                    position: d.position,
                    width: 4,
                    height: 4,
                    dust_type: ty,
                    parent_scale: d.scale,
                    scale_mul: 2.5,
                });
            }
        }
    } else if ty == 173 {
        // `:1204-1232` — AddLight (`:1211`, S1-E-5).
        if d.no_gravity {
            d.velocity *= 0.8;
            d.velocity.x += rng.next_range(-20, 21) as f32 * 0.01;
            d.velocity.y += rng.next_range(-20, 21) as f32 * 0.01;
            d.scale -= 0.01;
        } else {
            d.scale -= 0.015;
            d.velocity *= 0.8;
            d.velocity.x += rng.next_range(-10, 11) as f32 * 0.005;
            d.velocity.y += rng.next_range(-10, 11) as f32 * 0.005;
            if rng.next_max(10) == 10 {
                // `:1225-1230` — the child carries the parent's scale (no fold).
                env.spawns.push(DustChildSpawn {
                    position: d.position,
                    width: 4,
                    height: 4,
                    dust_type: ty,
                    parent_scale: d.scale,
                    scale_mul: 1.0,
                });
            }
        }
    } else if ty == 304 {
        // `:1233-1265` — the shimmer sine + the alpha ladder + the Player
        // customData homing (`:1250-1264`).
        // `Dust.cs:1235` is `(float)Math.Sin(dust.rotation) / 5f`: the float arg is
        // promoted to double, so compute the sine in f64 and round back to f32.
        d.velocity.y = (d.rotation as f64).sin() as f32 / 5.0;
        d.rotation += 0.015;
        if d.scale < 1.15 {
            d.alpha = (d.alpha - 20).max(0);
            d.scale += 0.0015;
        } else {
            d.alpha += 6;
            if d.alpha >= 255 {
                d.active = false;
            }
        }
        if d.custom_player {
            // `:1252-1263` — `Utils.Remap(scale, 1, 1.05, 1, 0)` (clamped); the
            // player is the local slot (`player_vx/vy`, `player_centers[0]`).
            let t = ((d.scale - 1.0) / (1.05 - 1.0)).clamp(0.0, 1.0);
            let num68 = lerp(1.0, 0.0, t);
            if num68 > 0.0 {
                d.position += Vec2::new(env.player_vx, env.player_vy) * num68;
            }
            let center_x = env
                .player_centers
                .first()
                .copied()
                .unwrap_or(Vec2::new(10.0, 21.0))
                .x;
            let num69 = center_x - d.position.x;
            if num69.abs() > 20.0 {
                let value = num69 * 0.01;
                d.velocity.x = lerp(d.velocity.x, value, num68 * 0.2);
            }
        }
    } else if ty == 184 {
        // `:1266-1273`.
        if !d.no_gravity {
            d.velocity *= 0.0;
            d.scale -= 0.01;
        }
    } else if ty == 160 || ty == 162 {
        // `:1274-1308` — AddLight (`:1283`/`:1287`, S1-E-5).
        if d.no_gravity {
            d.velocity *= 0.8;
            d.velocity.x += rng.next_range(-20, 21) as f32 * 0.04;
            d.velocity.y += rng.next_range(-20, 21) as f32 * 0.04;
            d.scale -= 0.1;
        } else {
            d.scale -= 0.1;
            d.velocity.x += rng.next_range(-10, 11) as f32 * 0.02;
            d.velocity.y += rng.next_range(-10, 11) as f32 * 0.02;
            if d.scale as f64 > 0.3 && rng.next_max(50) == 0 {
                // `:1303-1305` — the child at pos-4, 1x1, scale*1.5.
                env.spawns.push(DustChildSpawn {
                    position: Vec2::new(d.position.x - 4.0, d.position.y - 4.0),
                    width: 1,
                    height: 1,
                    dust_type: ty,
                    parent_scale: d.scale,
                    scale_mul: 1.5,
                });
            }
        }
    } else if ty == 168 {
        // `:1309-1321` — AddLight (`:1316`, S1-E-5).
        d.scale += 0.03;
        d.velocity.x += rng.next_range(-10, 11) as f32 * 0.02;
        d.velocity.y += rng.next_range(-10, 11) as f32 * 0.02;
        d.velocity *= 0.99;
    } else if (139..143).contains(&ty) {
        // `:1322-1340`.
        d.velocity.x *= 0.98;
        d.velocity.y *= 0.98;
        if d.velocity.y < 1.0 {
            d.velocity.y += 0.05;
        }
        d.scale += 0.009;
        d.rotation -= d.velocity.x * 0.4;
        if d.velocity.x > 0.0 {
            d.rotation += 0.005;
        } else {
            d.rotation -= 0.005;
        }
    } else if matches!(ty, 326 | 327 | 328 | 14 | 16 | 31 | 46 | 124 | 186 | 188 | 303) {
        // `:1341-1399`.
        d.velocity.y *= 0.98;
        d.velocity.x *= 0.98;
        if ty == 31 {
            // `:1347-1351` the float customData velocity add.
            if let Some(f) = d.custom_float {
                d.velocity.y += f;
            }
            // `:1352-1371` the NPC customData
            // follower: `Dust::custom_npc` carries the `Main.npc` slot; the
            // `position - oldPosition` displacement is applied at the draft of
            // the tick (`minecart.rs`, mirroring the type-272 follower), and
            // the rest of the branch runs here ahead of the `noGravity`
            // `else if` (`:1372`).
            if d.custom_npc.is_some() {
                if d.no_gravity {
                    d.velocity *= 1.02;
                }
                d.alpha -= 70;
                if d.alpha < 0 {
                    d.alpha = 0;
                }
                d.scale *= 0.97;
                if d.scale <= 0.01 {
                    d.scale = 0.0001;
                    d.alpha = 255;
                }
            } else if d.no_gravity {
                d.velocity *= 1.02;
                d.scale += 0.02;
                d.alpha += 4;
                if d.alpha > 255 {
                    d.scale = 0.0001;
                    d.alpha = 255;
                }
            }
        }
        if ty == 303 && d.no_gravity {
            // `:1384-1398`.
            d.velocity *= 1.02;
            d.scale += 0.03;
            if d.alpha < 90 {
                d.alpha = 90;
            }
            d.alpha += 4;
            if d.alpha > 255 {
                d.scale = 0.0001;
                d.alpha = 255;
            }
        }
    } else if ty == 32 {
        // `:1400-1408`.
        d.scale -= 0.01;
        d.velocity.x *= 0.96;
        if !d.no_gravity {
            d.velocity.y += 0.1;
        }
    } else if (244..=247).contains(&ty) {
        // `:1409-1476` — the spin + the alpha/scale ramp; the GetColor-fed
        // AddLight (`:1412-1414`,`:1474`) is S1-E-5 (the colour multipliers feed only
        // the light, so no physics reads them).
        d.rotation += 0.1 * d.scale;
        if d.alpha < 255 {
            d.scale += 0.09;
            if d.scale >= 1.0 {
                d.scale = 1.0;
                d.alpha = 255;
            }
        } else {
            if (d.scale as f64) < 0.8 {
                d.scale -= 0.01;
            }
            if (d.scale as f64) < 0.5 {
                d.scale -= 0.01;
            }
        }
    } else if ty == 43 {
        // `:1477-1523` — the spin, the GetColor-fed light terms, the ramp, the
        // death check, the AddLight (`:1516`, S1-E-5), the Player customData
        // follower (`:1518-1522`).
        d.rotation += 0.1 * d.scale;
        // `:1480-1489` — num48/49/50 = light/270 * scale*1.07 * dust.color/255,
        // computed from the PRE-ramp scale (the C# reads them before `:1490`).
        let c = (env.light_color)(
            (d.position.x / 16.0) as i32,
            (d.position.y / 16.0) as i32,
        );
        // `Dust.cs:1487-1489` groups the RHS as `num48 *= (scale * 1.07f) * colorMul`,
        // so the products associate as `(light/270) * ((scale*1.07) * color/255)`.
        let num48 = c.r as f32 / 270.0 * (d.scale * 1.07 * (d.color.r as f32 / 255.0));
        let num49 = c.g as f32 / 270.0 * (d.scale * 1.07 * (d.color.g as f32 / 255.0));
        let num50 = c.b as f32 / 270.0 * (d.scale * 1.07 * (d.color.b as f32 / 255.0));
        // `:1490-1509` — the alpha/scale ramp.
        if d.alpha < 255 {
            d.scale += 0.09;
            if d.scale >= 1.0 {
                d.scale = 1.0;
                d.alpha = 255;
            }
        } else {
            if (d.scale as f64) < 0.8 {
                d.scale -= 0.01;
            }
            if (d.scale as f64) < 0.5 {
                d.scale -= 0.01;
            }
        }
        // `:1510-1513` — the full-dark kill reads the PRE-ramp terms (the else
        // AddLight is S1-E-5).
        if (num48 as f64) < 0.05 && (num49 as f64) < 0.05 && (num50 as f64) < 0.05 {
            d.active = false;
        }
        if d.custom_player {
            d.position += env.player_delta;
        }
    } else if matches!(ty, 15 | 57 | 58 | 274 | 292) {
        // `:1524-1556` — the per-axis damp; inside `!noLightEmittance` the
        // noLight damp (`:1535-1537`) then AddLight (`:1545`/`:1549`/`:1553`,
        // S1-E-5).
        d.velocity.y *= 0.98;
        d.velocity.x *= 0.98;
        if !d.no_light_emittance && d.no_light {
            d.velocity *= 0.95;
        }
    } else if ty == 204 {
        // `:1557-1568`.
        if d.fade_in > d.scale {
            d.scale += 0.02;
        } else {
            d.scale -= 0.02;
        }
        d.velocity *= 0.95;
    } else if matches!(ty, 110 | 111 | 112 | 113 | 114 | 311 | 312 | 313) {
        // `:1569-1640` — AddLight only (the per-type torch/colour arms) — S1-E-5.
    } else if ty == 66 {
        // `:1641-1664` — the spin, the damp, the grow; AddLight (`:1663`, S1-E-5).
        if d.velocity.x < 0.0 {
            d.rotation -= 1.0;
        } else {
            d.rotation += 1.0;
        }
        d.velocity.y *= 0.98;
        d.velocity.x *= 0.98;
        d.scale += 0.02;
        d.light_scale_sample = d.scale; // `:1653-1663` — AddLight reads the post-grow scale
    } else if ty == 267 {
        // `:1665-1696` — the spin, the Player customData follower (`:1675-1679`),
        // the damp/grow, the `noLight = false` lift (`:1688-1691`), AddLight
        // (`:1694`, S1-E-5).
        if d.velocity.x < 0.0 {
            d.rotation -= 1.0;
        } else {
            d.rotation += 1.0;
        }
        if d.custom_player {
            d.position += env.player_delta;
        }
        d.velocity.y *= 0.98;
        d.velocity.x *= 0.98;
        d.scale += 0.02;
        d.light_scale_sample = d.scale; // `:1683-1694` — AddLight reads the post-grow scale
        if d.no_light {
            d.no_light = false;
        }
    } else if ty == 20 || ty == 21 || ty == 231 {
        // `:1697-1721` — the grow + damp; AddLight (`:1710`/`:1715`/`:1719`,
        // S1-E-5).
        d.scale += 0.005;
        d.light_scale_sample = d.scale; // `:1699-1719` — AddLight reads the post-grow scale
        d.velocity.y *= 0.94;
        d.velocity.x *= 0.94;
    } else if ty == 27 || ty == 45 {
        // `:1722-1768` — the 27 fadeIn burn-down, the damp/grow, the noLight
        // player-push, AddLight (`:1767`, S1-E-5).
        if ty == 27 && d.fade_in >= 100.0 {
            if (d.scale as f64) >= 1.5 {
                d.scale -= 0.01;
            } else {
                d.scale -= 0.05;
            }
            if (d.scale as f64) <= 0.5 {
                d.scale -= 0.05;
            }
            if (d.scale as f64) <= 0.25 {
                d.scale -= 0.05;
            }
        }
        d.velocity *= 0.94;
        d.scale += 0.002;
        // `:1745` — num96 = dust.scale, snapshotted BEFORE the noLight ×0.1
        // and the two `-= 0.06` scale writes (`:1746-1753`).
        d.light_scale_sample = d.scale;
        if d.no_light {
            // `:1748` num66 *= 0.1 feeds only the light (S1-E-5).
            d.scale -= 0.06;
            if d.scale < 1.0 {
                d.scale -= 0.06;
            }
            // `:1754-1761` — the wet half-push vs the full push.
            if env.player_wet {
                d.position += Vec2::new(env.player_vx, env.player_vy) * 0.5;
            } else {
                d.position += Vec2::new(env.player_vx, env.player_vy);
            }
        }
    } else if matches!(ty, 55 | 56 | 73 | 74) {
        // `:1769-1809` — the damp; AddLight (`:1781`/`:1789`/`:1797`/`:1806`,
        // S1-E-5).
        d.velocity *= 0.98;
    } else if ty == 71 || ty == 72 {
        // `:1810-1819` — the damp; AddLight (`:1818`, S1-E-5).
        d.velocity *= 0.98;
    } else if ty == 76 {
        // `:1820-1838` — `Main.snowDust++` (`:1822`) feeds the env delta
        // (the sand_storm_count pattern; the caller lands pool.snow_dust).
        *env.snow_dust += 1;
        // The grow, the player-fall lerp + push, the solid damp.
        d.scale += 0.009;
        let y = env.player_vy;
        if y > 0.0 && d.fade_in == 0.0 && d.velocity.y < y {
            d.velocity.y = lerp(d.velocity.y, y, 0.04);
        }
        if !d.no_light && y > 0.0 {
            d.position.y += env.player_vy * 0.2;
        }
        if (env.solid_collision)(d.position - Vec2::ONE * 5.0, 10.0, 10.0) && d.fade_in == 0.0 {
            d.scale *= 0.9;
            d.velocity *= 0.25;
        }
    } else if ty == 270 {
        // `:1839-1855`.
        d.velocity *= 1.0050251;
        d.scale += 0.01;
        d.rotation = 0.0;
        if (env.solid_collision)(d.position - Vec2::ONE * 5.0, 10.0, 10.0) && d.fade_in == 0.0 {
            d.scale *= 0.95;
            d.velocity *= 0.25;
        } else {
            // `Dust.cs:1851/1890` is `(float)Math.Sin(pos.X * 0.0043982295f) * 2f`: the
            // f32 product is promoted to double for the sine, then rounded back to f32.
            d.velocity.y = ((d.position.x * 0.0043982295) as f64).sin() as f32 * 2.0;
            d.velocity.y -= 3.0;
            d.velocity.y /= 20.0;
        }
    } else if ty == 271 {
        // `:1856-1863`.
        d.velocity *= 1.0050251;
        d.scale += 0.003;
        d.rotation = 0.0;
        d.velocity.y -= 4.0;
        d.velocity.y /= 6.0;
    } else if ty == 268 {
        // `:1864-1893` — the flying sand. `SandStormCount++` (`:1866`).
        *env.sand_storm_count += 1;
        d.velocity *= 1.0050251;
        d.scale += 0.01;
        if !env.show_sandstorm_visuals {
            d.scale -= 0.05;
        }
        d.rotation = 0.0;
        let y2 = env.player_vy;
        if y2 > 0.0 && d.fade_in == 0.0 && d.velocity.y < y2 {
            d.velocity.y = lerp(d.velocity.y, y2, 0.04);
        }
        if !d.no_light && y2 > 0.0 {
            d.position.y += y2 * 0.2;
        }
        if (env.solid_collision)(d.position - Vec2::ONE * 5.0, 10.0, 10.0) && d.fade_in == 0.0 {
            d.scale *= 0.9;
            d.velocity *= 0.25;
        } else {
            // `Dust.cs:1851/1890` is `(float)Math.Sin(pos.X * 0.0043982295f) * 2f`: the
            // f32 product is promoted to double for the sine, then rounded back to f32.
            d.velocity.y = ((d.position.x * 0.0043982295) as f64).sin() as f32 * 2.0;
            d.velocity.y += 3.0;
        }
    } else if !d.no_gravity && ty != 41 && ty != 44 && ty != 309 {
        // `:1894-1904` — the generic gravity fall (the chain's final else-if).
        if ty == 107 {
            d.velocity *= 0.9;
        } else {
            d.velocity.y += 0.1;
        }
    }

    // ---- Standalone ifs `:1905-2071` ----

    // `:1905-1908` — the blood family 5/273 noGravity shrink.
    if (ty == 5 || ty == 273) && d.no_gravity {
        d.scale -= 0.04;
    }
    // `:1909-1949` — the bubble/drip family.
    if matches!(
        ty,
        308 | 33 | 52 | 266 | 98 | 99 | 100 | 101 | 102 | 103 | 104 | 105 | 123 | 288
    ) {
        if d.velocity.x == 0.0 {
            if (env.solid_collision)(d.position, 2.0, 2.0) {
                d.scale = 0.0;
            }
            d.rotation += 0.5;
            d.scale -= 0.01;
        }
        if (env.wet_collision)(Vec2::new(d.position.x, d.position.y), 4.0, 4.0) {
            d.alpha += 20;
            d.scale -= 0.1;
        }
        d.alpha += 2;
        d.scale -= 0.005;
        if d.alpha > 255 {
            d.scale = 0.0;
        }
        if d.velocity.y > 4.0 {
            d.velocity.y = 4.0;
        }
        if d.no_gravity {
            if d.velocity.x < 0.0 {
                d.rotation -= 0.2;
            } else {
                d.rotation += 0.2;
            }
            d.scale += 0.03;
            d.velocity.x *= 1.05;
            d.velocity.y += 0.15;
        }
    }
    // `:1950-2071` — the else-if sub-chain (35/152 noGravity, then the light
    // arms, then the 34/35/152 wet arm).
    if ty == 35 && d.no_gravity {
        // `:1950-1972` — AddLight (`:1971`, S1-E-5).
        d.scale += 0.03;
        d.light_scale_sample = d.scale; // `:1966-1971` — AddLight reads the post-grow scale
        if d.scale < 1.0 {
            d.velocity.y += 0.075;
        }
        d.velocity.x *= 1.08;
        if d.velocity.x > 0.0 {
            d.rotation += 0.01;
        } else {
            d.rotation -= 0.01;
        }
    } else if ty == 152 && d.no_gravity {
        // `:1973-1989`.
        d.scale += 0.03;
        if d.scale < 1.0 {
            d.velocity.y += 0.075;
        }
        d.velocity.x *= 1.08;
        if d.velocity.x > 0.0 {
            d.rotation += 0.01;
        } else {
            d.rotation -= 0.01;
        }
    } else if ty == 67 || ty == 92 {
        // `:1990-2002` — AddLight (`:2001`, S1-E-5) only.
    } else if ty == 185 {
        // `:2003-2015` — AddLight (`:2014`, S1-E-5) only.
    } else if ty == 107 {
        // `:2016-2027` — AddLight (`:2025`, S1-E-5) only.
    } else if ty == 34 || ty == 35 || ty == 152 {
        // `:2028-2071` — the wet bubble arm.
        if !(env.wet_collision)(Vec2::new(d.position.x, d.position.y - 8.0), 4.0, 4.0) {
            d.scale = 0.0;
        } else {
            d.alpha += rng.next_max(2);
            if d.alpha > 255 {
                d.scale = 0.0;
            }
            d.velocity.y = -0.5;
            if ty == 34 {
                d.scale += 0.005;
            } else {
                d.alpha += 1;
                d.scale -= 0.01;
                d.velocity.y = -0.2;
            }
            d.velocity.x += rng.next_range(-10, 10) as f32 * 0.002;
            if (d.velocity.x as f64) < -0.25 {
                d.velocity.x = -0.25;
            }
            if (d.velocity.x as f64) > 0.25 {
                d.velocity.x = 0.25;
            }
        }
        // `:2062-2070` — the 35 AddLight (`:2069`, S1-E-5) reads the post-wet
        // scale (0 when dry / alpha-killed) BEFORE the fade tail below.
        if ty == 35 {
            d.light_scale_sample = d.scale;
        }
    }

    // ---- Standalone ifs `:2072-2149` ----

    // `:2072-2080` — type 68: AddLight (`:2079`, S1-E-5) only.
    // `:2081-2089` — type 70: AddLight (`:2088`, S1-E-5) only.
    // `:2090-2149` — the 41/44/else else-if chain.
    if ty == 41 {
        // `:2090-2117` — the jitter + clamp + grow; AddLight (`:2116`, S1-E-5).
        d.velocity.x += rng.next_range(-10, 11) as f32 * 0.01;
        d.velocity.y += rng.next_range(-10, 11) as f32 * 0.01;
        if (d.velocity.x as f64) > 0.75 {
            d.velocity.x = 0.75;
        }
        if (d.velocity.x as f64) < -0.75 {
            d.velocity.x = -0.75;
        }
        if (d.velocity.y as f64) > 0.75 {
            d.velocity.y = 0.75;
        }
        if (d.velocity.y as f64) < -0.75 {
            d.velocity.y = -0.75;
        }
        d.scale += 0.007;
        d.light_scale_sample = d.scale; // `:2111-2116` — AddLight reads the post-grow scale
    } else if ty == 44 {
        // `:2118-2145` — the jitter + clamp + grow; AddLight (`:2144`, S1-E-5).
        d.velocity.x += rng.next_range(-10, 11) as f32 * 0.003;
        d.velocity.y += rng.next_range(-10, 11) as f32 * 0.003;
        if (d.velocity.x as f64) > 0.35 {
            d.velocity.x = 0.35;
        }
        if (d.velocity.x as f64) < -0.35 {
            d.velocity.x = -0.35;
        }
        if (d.velocity.y as f64) > 0.35 {
            d.velocity.y = 0.35;
        }
        if (d.velocity.y as f64) < -0.35 {
            d.velocity.y = -0.35;
        }
        d.scale += 0.0085;
        d.light_scale_sample = d.scale; // `:2139-2144` — AddLight reads the post-grow scale
    } else if ty != 304 {
        // `:2146-2149` — the generic air drag.
        d.velocity.x *= 0.99;
    }

    // ---- `:2150-2206` ----

    // `:2150-2153` — type 322 gravity shrink.
    if ty == 322 && !d.no_gravity {
        d.scale *= 0.98;
    }
    // `:2154-2157` — the generic rotation rebuild (79/268/304 exempt).
    if ty != 79 && ty != 268 && ty != 304 {
        d.rotation += d.velocity.x * 0.5;
    }
    // `:2158-2206` — the fadeIn ramp.
    if d.fade_in > 0.0 && d.fade_in < 100.0 {
        if ty == 235 {
            // `:2160-2177` — the homing ramp.
            d.scale += 0.007;
            let num78 = d.fade_in as i32 - 1;
            if (0..=255).contains(&num78) {
                // `Dust.cs:2166` — `Main.player[num108].Center`: the slot's
                // Center, default `(10, 21)` when the slot is absent.
                let center = env
                    .player_centers
                    .get(num78 as usize)
                    .copied()
                    .unwrap_or(Vec2::new(10.0, 21.0));
                let mut vector6 = d.position - center;
                let num79 = 100.0 - xna_length(vector6);
                if num79 > 0.0 {
                    d.scale -= num79 * 0.0015;
                }
                vector6 = xna_normalize(vector6);
                vector6 *= 0.0 - (1.0 - d.scale) * 20.0;
                d.velocity = (d.velocity * 4.0 + vector6) / 5.0;
            }
        } else if ty == 46 {
            d.scale += 0.1;
        } else if ty == 213 || ty == 260 {
            d.scale += 0.1;
        } else {
            d.scale += 0.03;
        }
        if d.scale > d.fade_in {
            d.fade_in = 0.0;
        }
    } else if ty != 304 {
        // `:2196-2206` — the burn-out tail.
        if ty == 213 || ty == 260 {
            d.scale -= 0.2;
        } else {
            d.scale -= 0.01;
        }
    }

    // ---- SECOND chain `:2207-2411` (the matched arms suppress the tail) ----

    if (130..=134).contains(&ty) {
        // `:2207-2249` — AddLight (`:2216`/`:2220`/`:2224`/`:2228`, S1-E-5).
        d.light_scale_sample = d.scale; // `:2209` num111 — before the post-AddLight writes
        if d.no_gravity {
            d.velocity *= 0.93;
            if d.fade_in == 0.0 {
                d.scale += 0.0025;
            }
        } else if ty == 131 {
            d.velocity *= 0.98;
            d.velocity.y -= 0.1;
            d.scale += 0.0025;
        } else {
            d.velocity *= 0.95;
            d.scale -= 0.0025;
        }
        true
    } else if ty == 278 {
        // `:2250-2279` — AddLight (`:2259`, S1-E-5).
        d.light_scale_sample = d.scale; // `:2252` num112 — before the post-AddLight writes and `*= 0.9`
        if d.no_gravity {
            d.velocity *= 0.93;
            if d.fade_in == 0.0 {
                d.scale += 0.0025;
            }
        } else {
            d.velocity *= 0.95;
            d.scale -= 0.0025;
        }
        // `:2274-2278` — WorldGen.SolidTile(Framing.GetTileSafely(pos)).
        if solid_tile(env.world, (d.position.x / 16.0) as i32, (d.position.y / 16.0) as i32)
            && d.fade_in == 0.0
            && !d.no_gravity
        {
            d.scale *= 0.9;
            d.velocity *= 0.25;
        }
        true
    } else if (219..=223).contains(&ty) {
        // `:2280-2321` — AddLight (`:2291`/`:2295`/`:2299`/`:2303`, S1-E-5);
        // the Player customData follower (`:2316-2320`).
        d.light_scale_sample = d.scale; // `:2282` num113 — before the post-AddLight writes
        if d.no_gravity {
            d.velocity *= 0.93;
            if d.fade_in == 0.0 {
                d.scale += 0.0025;
            }
        }
        d.velocity *= Vec2::new(0.97, 0.99);
        d.scale -= 0.0025;
        if d.custom_player {
            d.position += env.player_delta;
        }
        true
    } else if ty == 226 {
        // `:2322-2356` — AddLight (`:2331`, S1-E-5); the Player (`:2342-2346`)
        // follower; the Color (`:2347-2354`) half is AddLight only (S1-E-5).
        d.light_scale_sample = d.scale; // `:2324` num114 — shared by `:2331` and `:2352`
        if d.no_gravity {
            d.velocity *= 0.93;
            if d.fade_in == 0.0 {
                d.scale += 0.0025;
            }
        }
        d.velocity *= Vec2::new(0.97, 0.99);
        if d.custom_player {
            d.position += env.player_delta;
        }
        d.scale -= 0.01;
        true
    } else if ty == 331 {
        // `:2357-2379` — AddLight (`:2376`, S1-E-5).
        d.light_scale_sample = d.scale; // `:2359` num115 — before the post-AddLight writes
        if d.no_gravity {
            d.velocity *= 0.93;
            if d.fade_in == 0.0 {
                d.scale += 0.0025;
            }
        }
        d.velocity *= Vec2::new(0.97, 0.99);
        d.scale -= 0.01;
        true
    } else if ty == 272 {
        // `:2380-2411` — AddLight (`:2389`, S1-E-5); the Player (`:2400-2404`)
        // follower; the NPC (`:2405-2409`) half runs in the tick hook
        // (`minecart.rs`, `Dust::custom_npc`).
        d.light_scale_sample = d.scale; // `:2382` num116 — before the post-AddLight writes
        if d.no_gravity {
            d.velocity *= 0.93;
            if d.fade_in == 0.0 {
                d.scale += 0.0025;
            }
        }
        d.velocity *= Vec2::new(0.97, 0.99);
        if d.custom_player {
            d.position += env.player_delta;
        }
        d.scale -= 0.01;
        true
    } else {
        // `:2412-2419` — the final `else if (type != 304 && noGravity)` gravity
        // tail is the SKELETON's (the hook returns false → the caller applies
        // it). No arm matched here.
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::particles::{DustPool, SpawnCtx, UpdateCtx};
    use crate::tile::{FLAG_ACTIVE, Tile};
    use crate::UnifiedRandom;

    /// A scripted `DustRng`: replays a fixed draw script and records every call
    /// (kind + args) so the census order is pinned exactly. `next_float` pulls
    /// the next script entry too (the ChildSafety head's `NextFloat`).
    struct ScriptRng {
        script: std::collections::VecDeque<i32>,
        calls: Vec<String>,
    }

    impl ScriptRng {
        fn new(script: &[i32]) -> Self {
            Self {
                script: script.iter().copied().collect(),
                calls: Vec::new(),
            }
        }
        fn pull(&mut self, kind: &str) -> i32 {
            let v = self.script.pop_front().expect("script exhausted");
            self.calls.push(format!("{kind}={v}"));
            v
        }
    }

    impl DustRng for ScriptRng {
        fn next_max(&mut self, max: i32) -> i32 {
            let v = self.pull(&format!("max{max}"));
            v.rem_euclid(max.max(1))
        }
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            let v = self.pull(&format!("rng{min}..{max}"));
            min + v.rem_euclid((max - min).max(1))
        }
        fn next_float(&mut self) -> f32 {
            self.pull("float") as f32 / 255.0
        }
    }

    /// An empty world (no tiles) — the collision probes are injected, so the
    /// world only matters for the 278 `solid_tile` arm.
    fn empty_world() -> World {
        World::new("dust".into(), 16, 16)
    }

    /// A world with one solid stone tile at (5, 5) for the 278 arm.
    fn solid_world() -> World {
        let mut w = World::new("dust".into(), 16, 16);
        let i = w.index(5, 5);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w
    }

    /// A dust record with the given type/scale at the origin, active.
    fn dust(ty: i32, scale: f32) -> Dust {
        Dust {
            active: true,
            dust_type: ty,
            scale,
            position: Vec2::new(80.0, 80.0),
            ..Default::default()
        }
    }

    /// Run `type_chain` with default (dry, non-solid, bright) probes and a
    /// counting stream; returns the matched flag, the draws and the spawns.
    fn run(
        d: &mut Dust,
        rng: &mut impl DustRng,
    ) -> (bool, Vec<DustChildSpawn>, i32) {
        let w = empty_world();
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        let mut env = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        let matched = type_chain(d, rng, &mut env);
        (matched, spawns, sand)
    }

    /// Run `type_chain` with RECORDING collision probes: returns the matched
    /// flag, the `(position, width, height)` every `solid`/`wet` probe was
    /// called with, and the spawns. `solid_hit`/`wet_hit` are the answers.
    /// The plain [`run`] helper discards the probe arguments, so the offsets and
    /// sizes type_chain hands `Collision.SolidCollision`/`WetCollision`
    /// (`Dust.cs:605`/`:776`/`:1105`/`:1833`/`:1844`) go untested there.
    #[allow(clippy::type_complexity)]
    fn run_probes(
        d: &mut Dust,
        rng: &mut impl DustRng,
        solid_hit: bool,
        wet_hit: bool,
    ) -> (
        bool,
        Vec<(Vec2, f32, f32)>,
        Vec<(Vec2, f32, f32)>,
        Vec<DustChildSpawn>,
    ) {
        let w = empty_world();
        let solid_calls: std::cell::RefCell<Vec<(Vec2, f32, f32)>> =
            std::cell::RefCell::new(Vec::new());
        let wet_calls: std::cell::RefCell<Vec<(Vec2, f32, f32)>> =
            std::cell::RefCell::new(Vec::new());
        let solid = |p: Vec2, ww: f32, hh: f32| {
            solid_calls.borrow_mut().push((p, ww, hh));
            solid_hit
        };
        let wet = |p: Vec2, ww: f32, hh: f32| {
            wet_calls.borrow_mut().push((p, ww, hh));
            wet_hit
        };
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        let mut env = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        let matched = type_chain(d, rng, &mut env);
        let solid = solid_calls.borrow().clone();
        let wet = wet_calls.borrow().clone();
        (matched, solid, wet, spawns)
    }

    // ---- pre-move (`:475-480`, the 35 arm stripped — research/69 §4) ----

    #[test]
    fn w4_d50_pre_move_the_299_family_shrink_lift_and_the_stripped_35_arm() {
        for ty in [299, 300, 301, 305] {
            let mut d = dust(ty, 1.0);
            d.velocity = Vec2::new(2.0, 3.0);
            pre_move(&mut d);
            assert_eq!(d.scale, 0.96, "type {ty} shrinks");
            assert_eq!(d.velocity.y, 3.0 - 0.01, "type {ty} lifts");
        }
        // 302/304 are NOT in the `(uint)(type-299) <= 2` band nor 305.
        for ty in [298, 302, 304] {
            let mut d = dust(ty, 1.0);
            pre_move(&mut d);
            assert_eq!(d.scale, 1.0, "type {ty} untouched");
        }
        // The strip-contract (research/69 §4): pre_move no longer touches the
        // lava counter — the skeleton's inline increment is canonical (the
        // `w4_g13_lava_bubbles_*` witness in particles.rs pins it). A 35
        // passes through pre_move completely untouched.
        let mut d = dust(35, 1.0);
        d.velocity = Vec2::new(2.0, 3.0);
        pre_move(&mut d);
        assert_eq!(d.scale, 1.0, "the stripped 35 arm mutates nothing");
        assert_eq!(d.velocity, Vec2::new(2.0, 3.0));
    }

    // ---- the standalone FIRST-ladder physics ----

    #[test]
    fn w4_d50_the_standalone_arms_mutate_in_source_order() {
        let mut rng = UnifiedRandom::new(7);
        // Each pin carries the chain's generic burn-out −0.01 (`:2204`,
        // fadeIn 0) — the tails run INSIDE type_chain (the compile-window
        // re-derivation; the RNG census pins are unaffected).
        // 258 (`:486`): noGravity lift + grow.
        let mut d = dust(258, 1.0);
        run(&mut d, &mut rng);
        assert!(d.no_gravity);
        assert_eq!(d.scale, 1.0 + 0.015 - 0.01);
        // 309 (`:491`): the shrink (light skipped).
        let mut d = dust(309, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 0.97 - 0.01);
        // 230 (`:649`): the grow AFTER the (skipped) light.
        let mut d = dust(230, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 1.0 + 0.02 - 0.01);
        // 154/218 (`:670`): spin + shrink; the `:2146` drag takes vx ×0.99
        // BEFORE the `:2154` rebuild adds vx*0.5.
        let mut d = dust(154, 1.0);
        d.velocity = Vec2::new(2.0, 0.0);
        run(&mut d, &mut rng);
        assert_eq!(d.rotation, 2.0 * 0.3 + (2.0 * 0.99) * 0.5);
        assert_eq!(d.scale, 1.0 - 0.03 - 0.01);
        // 182 (`:690`): rotation++ (vx 0 → the rebuild adds 0).
        let mut d = dust(182, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.rotation, 1.0);
        // 206 (`:813`): the decrement.
        let mut d = dust(206, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 0.9 - 0.01);
        // 174 (`:878`): the decrement.
        let mut d = dust(174, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 0.99 - 0.01);
        // 175 (`:874`): the shrink.
        let mut d = dust(175, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 0.95 - 0.01);
        // 213/260 (`:780`): rotation reset; the `:2146` drag takes vx ×0.99
        // then the `:2154` rebuild adds the dragged vx*0.5.
        let mut d = dust(213, 1.0);
        d.rotation = 5.0;
        d.velocity = Vec2::new(2.0, 0.0);
        run(&mut d, &mut rng);
        assert_eq!(d.rotation, (2.0 * 0.99) * 0.5, "reset to 0 then rebuilt from the dragged vx");
    }

    #[test]
    fn w4_d50_the_261_ancient_light_drift_and_damp() {
        let mut rng = UnifiedRandom::new(7);
        // noGravity, fadeIn 0 (`:726-735`).
        let mut d = dust(261, 1.0);
        d.no_gravity = true;
        d.fade_in = 0.0;
        d.velocity = Vec2::new(1.0, 1.0);
        run(&mut d, &mut rng);
        // velocity *= 0.93 then *= (0.97, 0.99), then the generic `:2146`
        // air drag takes vx ×0.99 (261 is not 41/44/304-exempt).
        assert_eq!(d.velocity, Vec2::new(0.93 * 0.97 * 0.99, 0.93 * 0.99));
        // scale += 0.0025 (fadeIn 0) then -= 0.0025 → net 0, then the
        // generic burn-out −0.01 (`:2204`, fadeIn 0).
        assert_eq!(d.scale, 1.0 - 0.01);
        // fadeIn != 0: no grow, only the shrink; the ramp's +0.03 (`:2189`,
        // 1.0275 < 5 keeps the fadeIn live) then no burn-out.
        let mut d = dust(261, 1.0);
        d.no_gravity = true;
        d.fade_in = 5.0;
        d.velocity = Vec2::new(1.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 1.0 - 0.0025 + 0.03);
    }

    #[test]
    fn w4_d50_the_solid_contact_arms_329_211_284() {
        let mut rng = UnifiedRandom::new(7);
        let w = empty_world();
        let solid = |_: Vec2, _: f32, _: f32| true;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        fn mk<'a>(
            w: &'a World,
            solid: &'a dyn Fn(Vec2, f32, f32) -> bool,
            wet: &'a dyn Fn(Vec2, f32, f32) -> bool,
            light: &'a dyn Fn(i32, i32) -> Color,
            spawns: &'a mut Vec<DustChildSpawn>,
            sand: &'a mut i32,
            snow: &'a mut i32,
        ) -> DustPhysicsEnv<'a> {
            DustPhysicsEnv {
                world: w,
                show_sandstorm_visuals: true,
                player_vx: 0.0,
                player_vy: 0.0,
                player_wet: false,
                player_centers: &[],
                player_delta: Vec2::ZERO,
                projectile_delta: &|_: usize| None::<Vec2>,
                solid_collision: solid,
                wet_collision: wet,
                light_color: light,
                spawns,
                sand_storm_count: sand,
                snow_dust: snow,
            }
        }
        // 329 (`:605`): scale *= 0.8, then the generic burn-out −0.01.
        let mut d = dust(329, 1.0);
        let mut e = mk(&w, &solid, &wet, &light, &mut spawns, &mut sand, &mut snow);
        type_chain(&mut d, &mut rng, &mut e);
        assert_eq!(d.scale, 0.8 - 0.01);
        // 211 (`:772`): noLight + solid → kill.
        let mut d = dust(211, 1.0);
        d.no_light = true;
        let mut e = mk(&w, &solid, &wet, &light, &mut spawns, &mut sand, &mut snow);
        type_chain(&mut d, &mut rng, &mut e);
        assert!(!d.active);
        // 284 (`:776`): fadeIn 0 + solid → velocity *= 0.25, then the
        // generic `:1894` gravity fall (284 is not 41/44/309 and carries no
        // chain arm) adds 0.1 to vy, then the `:2146` drag on vx.
        let mut d = dust(284, 1.0);
        d.fade_in = 0.0;
        d.velocity = Vec2::new(4.0, 4.0);
        let mut e = mk(&w, &solid, &wet, &light, &mut spawns, &mut sand, &mut snow);
        type_chain(&mut d, &mut rng, &mut e);
        assert_eq!(d.velocity, Vec2::new(1.0 * 0.99, 1.0 + 0.1));
    }

    #[test]
    fn w4_d50_the_solid_gated_arms_pass_their_offset_and_size() {
        // `Collision.SolidCollision(pos, w, h)` (`Dust.cs:605`/`:776`/`:1105`/
        // `:1833`/`:1844`) reads the offset and the size type_chain hands it,
        // so pin both per arm (the plain `run` swallows them).
        let mut rng = UnifiedRandom::new(7);
        // 284 (`:776`): `position - One*4`, 8x8.
        let mut d = dust(284, 1.0);
        d.fade_in = 0.0;
        d.velocity = Vec2::new(4.0, 4.0);
        let (_, solid, wet, _) = run_probes(&mut d, &mut rng, true, false);
        assert_eq!(solid, vec![(Vec2::new(76.0, 76.0), 8.0, 8.0)]);
        assert!(wet.is_empty(), "284 probes only solid");
        // The hit: velocity *= 0.25, then the chain's `:1894` gravity tail
        // (+0.1) and the `:2146` drag / `:2204` burn-out.
        assert_eq!(d.velocity, Vec2::new(1.0 * 0.99, 1.0 + 0.1));
        assert_eq!(d.scale, 1.0 - 0.01);
        // 306/76/268/270 (`:1098`/`:1820`/`:1864`/`:1839`): `- One*5`, 10x10.
        for ty in [306, 76, 268, 270] {
            let mut d = dust(ty, 1.0);
            d.fade_in = 0.0;
            let (_, solid, _, _) = run_probes(&mut d, &mut rng, true, false);
            assert_eq!(solid, vec![(Vec2::new(75.0, 75.0), 10.0, 10.0)], "type {ty}");
        }
        // 329/211 (`:605`/`:772`): the bare position, 4x4.
        let mut d = dust(329, 1.0);
        let (_, solid, _, _) = run_probes(&mut d, &mut rng, true, false);
        assert_eq!(solid, vec![(Vec2::new(80.0, 80.0), 4.0, 4.0)]);
        assert_eq!(d.scale, 1.0 * 0.8 - 0.01, "the 329 shrink + the burn-out");
        assert_eq!(d.velocity, Vec2::new(0.0, 0.1), "the gravity tail applied");
        let mut d = dust(211, 1.0);
        d.no_light = true;
        let (_, solid, _, _) = run_probes(&mut d, &mut rng, true, false);
        assert_eq!(solid, vec![(Vec2::new(80.0, 80.0), 4.0, 4.0)]);
        assert!(!d.active, "the 211 solid kill");
        // A clean probe still runs and leaves 329 alone.
        let mut d = dust(329, 1.0);
        let (_, solid, _, _) = run_probes(&mut d, &mut rng, false, false);
        assert_eq!(solid, vec![(Vec2::new(80.0, 80.0), 4.0, 4.0)]);
        assert_eq!(d.scale, 1.0 - 0.01);
        // The bubble family's probes: the `vx == 0` 2x2 solid probe (`:1913`)
        // and the wet 4x4 probe (`:1920`), then the 34/35/152 arm's `pos.Y - 8`.
        let mut d = dust(33, 1.0);
        let (_, solid, wet, _) = run_probes(&mut d, &mut rng, false, true);
        assert_eq!(
            solid,
            vec![(Vec2::new(80.0, 80.0), 2.0, 2.0)],
            "the bubble family's vx == 0 solid probe"
        );
        assert_eq!(wet, vec![(Vec2::new(80.0, 80.0), 4.0, 4.0)]);
        let mut d = dust(34, 1.0);
        let (_, _, wet, _) = run_probes(&mut d, &mut rng, false, true);
        assert_eq!(wet, vec![(Vec2::new(80.0, 72.0), 4.0, 4.0)], "pos.Y - 8");
    }

    #[test]
    fn w4_d50_the_remaining_mutation_arms_census() {
        let mut rng = UnifiedRandom::new(7);
        // 244-247 (`:1409`): rotation += 0.1*scale; alpha < 255 → the grow
        // ladder (+0.09, clamp 1.0 + alpha 255), then the burn-out −0.01.
        for ty in [244, 247] {
            let mut d = dust(ty, 1.0);
            d.alpha = 0;
            run(&mut d, &mut rng);
            assert_eq!(d.rotation, 0.1 * 1.0, "type {ty} spins from the pre-ramp scale");
            assert_eq!(d.scale, 1.0 - 0.01, "type {ty} clamped to 1 then burn-out");
            assert_eq!(d.alpha, 255, "type {ty} the ramp saturates alpha");
        }
        // The alpha == 255 ladder (`:1431-1438`): < 0.8 → −0.01, < 0.5 → −0.01.
        let mut d = dust(245, 0.7);
        d.alpha = 255;
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 0.7 - 0.01 - 0.01);
        // 32 (`:1400`): scale -= 0.01, vx *= 0.96, gravity vy += 0.1.
        let mut d = dust(32, 1.0);
        d.velocity = Vec2::new(2.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 1.0 - 0.01 - 0.01);
        assert_eq!(d.velocity, Vec2::new(2.0 * 0.96 * 0.99, 1.0 + 0.1));
        // 184 (`:1266`): gravity only — velocity *= 0, scale -= 0.01.
        let mut d = dust(184, 1.0);
        d.velocity = Vec2::new(2.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.velocity, Vec2::ZERO);
        assert_eq!(d.scale, 1.0 - 0.01 - 0.01);
        // 306 (`:1098`): +0.05 lift, scale -= 0.04 (dry probe: no damp).
        let mut d = dust(306, 1.0);
        d.velocity = Vec2::new(2.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.velocity, Vec2::new(2.0 * 0.99, 1.0 + 0.05));
        assert_eq!(d.scale, 1.0 - 0.04 - 0.01);
        // 204 (`:1557`): fadeIn > scale → +0.02 else −0.02; velocity *= 0.95.
        let mut d = dust(204, 1.0);
        d.fade_in = 0.0;
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 1.0 - 0.02 - 0.01);
        let mut d = dust(204, 1.0);
        d.fade_in = 5.0;
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 1.0 + 0.02 + 0.03, "the grow then the fadeIn ramp");
        // 66 (`:1641`): rotation ±1 by vx sign, both axes *= 0.98, scale += 0.02.
        let mut d = dust(66, 1.0);
        d.velocity = Vec2::new(2.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.velocity, Vec2::new(2.0 * 0.98 * 0.99, 1.0 * 0.98));
        assert_eq!(d.rotation, 1.0 + (2.0 * 0.98 * 0.99) * 0.5);
        assert_eq!(d.scale, 1.0 + 0.02 - 0.01);
        let mut d = dust(66, 1.0);
        d.velocity = Vec2::new(-2.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.rotation, -1.0 + (-2.0 * 0.98 * 0.99) * 0.5);
        // 267 (`:1665`): the 66 shape plus the `noLight = false` lift.
        let mut d = dust(267, 1.0);
        d.velocity = Vec2::new(2.0, 1.0);
        d.no_light = true;
        run(&mut d, &mut rng);
        assert_eq!(d.velocity, Vec2::new(2.0 * 0.98 * 0.99, 1.0 * 0.98));
        assert_eq!(d.rotation, 1.0 + (2.0 * 0.98 * 0.99) * 0.5);
        assert_eq!(d.scale, 1.0 + 0.02 - 0.01);
        assert!(!d.no_light, "267 clears noLight");
        // 20/21/231 (`:1697`): scale += 0.005, both axes *= 0.94.
        for ty in [20, 21, 231] {
            let mut d = dust(ty, 1.0);
            d.velocity = Vec2::new(2.0, 1.0);
            run(&mut d, &mut rng);
            assert_eq!(d.scale, 1.0 + 0.005 - 0.01, "type {ty}");
            assert_eq!(d.velocity, Vec2::new(2.0 * 0.94 * 0.99, 1.0 * 0.94), "type {ty}");
        }
        // 15/57/58/274/292 (`:1524`): both axes *= 0.98; the noLight damp 0.95.
        for ty in [15, 57, 58, 274, 292] {
            let mut d = dust(ty, 1.0);
            d.velocity = Vec2::new(2.0, 1.0);
            run(&mut d, &mut rng);
            assert_eq!(d.velocity, Vec2::new(2.0 * 0.98 * 0.99, 1.0 * 0.98), "type {ty}");
            assert_eq!(d.scale, 1.0 - 0.01, "type {ty}");
        }
        let mut d = dust(15, 1.0);
        d.velocity = Vec2::new(2.0, 1.0);
        d.no_light = true;
        run(&mut d, &mut rng);
        assert_eq!(d.velocity, Vec2::new(2.0 * 0.98 * 0.95 * 0.99, 1.0 * 0.98 * 0.95));
        // 322 (`:2150`): the gravity shrink — the chain's `:1894` fall still
        // runs (322 carries no chain arm), then the drag and the burn-out.
        let mut d = dust(322, 1.0);
        d.velocity = Vec2::new(2.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 1.0 * 0.98 - 0.01);
        assert_eq!(d.velocity, Vec2::new(2.0 * 0.99, 1.0 + 0.1));
        // 5/273 (`:1905`): the noGravity shrink.
        for ty in [5, 273] {
            let mut d = dust(ty, 1.0);
            d.no_gravity = true;
            run(&mut d, &mut rng);
            assert_eq!(d.scale, 1.0 - 0.04 - 0.01, "type {ty}");
        }
        // 35/152 noGravity bubble body (`:1950`/`:1973`): scale += 0.03, the
        // sub-1.0 lift, vx *= 1.08 and the ±0.01 spin.
        let mut d = dust(35, 1.0);
        d.no_gravity = true;
        d.velocity = Vec2::new(2.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 1.0 + 0.03 - 0.01);
        assert_eq!(d.velocity, Vec2::new(2.0 * 1.08 * 0.99, 1.0));
        assert_eq!(d.rotation, 0.01 + (2.0 * 1.08 * 0.99) * 0.5);
        let mut d = dust(35, 1.0);
        d.no_gravity = true;
        d.velocity = Vec2::new(-2.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.rotation, -0.01 + (-2.0 * 1.08 * 0.99) * 0.5);
        let mut d = dust(152, 0.9);
        d.no_gravity = true;
        d.velocity = Vec2::new(2.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.velocity.y, 1.0 + 0.075, "the sub-1.0 lift");
        assert_eq!(d.scale, 0.9 + 0.03 - 0.01);
    }

    // ---- the big else-if chain ----

    #[test]
    fn w4_d50_the_235_dead_vector_keeps_its_two_draws() {
        // `:888-893`: two Next(-100,101) (the dead vector3) then scale -= 0.01.
        let mut d = dust(235, 1.0);
        let mut rng = ScriptRng::new(&[50, -50]);
        let (matched, spawns, _) = run(&mut d, &mut rng);
        assert!(!matched);
        assert!(spawns.is_empty());
        // −0.01 (`:893`) then the generic burn-out −0.01 (`:2204`).
        assert_eq!(d.scale, 0.99 - 0.01);
        assert_eq!(
            rng.calls,
            vec!["rng-100..101=50", "rng-100..101=-50"],
            "the dead vector's two draws are kept, in order"
        );
    }

    #[test]
    fn w4_d50_the_torch_family_gravity_half() {
        let mut rng = UnifiedRandom::new(7);
        // gravity torch dust (`:897-900`): velocity.Y += 0.05.
        let mut d = dust(6, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(1.0, 1.0);
        run(&mut d, &mut rng);
        // The family is in the big chain; the generic rotation rebuild
        // (`:2154-2157`) adds vx*0.5 and the burn-out (`:2204`) -= 0.01.
        assert_eq!(d.velocity.y, 1.05);
        // noGravity torch: no lift.
        let mut d = dust(6, 1.0);
        d.no_gravity = true;
        d.velocity = Vec2::new(1.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.velocity.y, 1.0);
    }

    #[test]
    fn w4_d50_the_304_shimmer_sine_and_alpha_ladder() {
        let mut rng = UnifiedRandom::new(7);
        // scale < 1.15 (`:1237-1241`): alpha -= 20 (floor 0), scale += 0.0015.
        // The non-zero rotation makes the sine witness able to catch a port
        // that ignores `rotation` (sin(0) == 0 let anything pass).
        let mut d = dust(304, 1.0);
        d.rotation = 1.0;
        d.alpha = 100;
        run(&mut d, &mut rng);
        assert_eq!(d.velocity.y, (1.0f64).sin() as f32 / 5.0);
        assert_eq!(d.rotation, 1.015);
        assert_eq!(d.alpha, 80);
        assert_eq!(d.scale, 1.0015);
        // scale >= 1.15 (`:1242-1248`): alpha += 6; >= 255 kills.
        let mut d = dust(304, 1.2);
        d.alpha = 250;
        run(&mut d, &mut rng);
        assert_eq!(d.alpha, 256);
        assert!(!d.active, "alpha >= 255 deactivates");
        // 304 is exempt from the rotation rebuild and the burn-out tail.
        let mut d = dust(304, 1.0);
        d.fade_in = 0.0;
        let s0 = d.scale;
        run(&mut d, &mut rng);
        assert_eq!(d.scale, s0 + 0.0015, "no generic -0.01 burn-out for 304");
    }

    #[test]
    fn w4_d50_the_139_family_spin_and_lift() {
        let mut rng = UnifiedRandom::new(7);
        let mut d = dust(140, 1.0);
        d.velocity = Vec2::new(2.0, 0.5);
        run(&mut d, &mut rng);
        // vx *= 0.98 → 1.96; vy *= 0.98 → 0.49 then += 0.05 (vy < 1) → 0.54;
        // the generic `:2146` drag then takes vx ×0.99.
        assert_eq!(d.velocity.x, 2.0 * 0.98 * 0.99);
        assert_eq!(d.velocity.y, 0.5 * 0.98 + 0.05);
        // +0.009 then the generic burn-out −0.01 (`:2204`).
        assert_eq!(d.scale, 1.009 - 0.01);
        // rotation -= vx*0.4 then += 0.005 (vx > 0), then the generic
        // rebuild += the DRAGGED vx*0.5 (`:2146` precedes `:2154`).
        let vx = 2.0 * 0.98;
        assert_eq!(d.rotation, -vx * 0.4 + 0.005 + (vx * 0.99) * 0.5);
    }

    #[test]
    fn w4_d50_the_31_npc_follower_branch() {
        // `Dust.cs:1352-1371` — `customData is NPC` (`Dust::custom_npc`):
        // velocity *= 1.02 (noGravity), alpha -= 70 (clamped 0), scale *= 0.97,
        // and scale <= 0.01 collapses to (0.0001, alpha 255) — the `else if`
        // noGravity ramp is NOT taken.
        let mut rng = UnifiedRandom::new(7);
        let mut d = dust(31, 1.0);
        d.no_gravity = true;
        d.alpha = 250;
        d.velocity = Vec2::new(1.0, 1.0);
        d.custom_npc = Some(3);
        run(&mut d, &mut rng);
        // *0.98 then *1.02; the generic `:2146` drag on vx.
        assert_eq!(d.velocity, Vec2::new(0.98 * 1.02 * 0.99, 0.98 * 1.02));
        assert_eq!(d.alpha, 180, "250 - 70");
        // *0.97 then the generic burn-out −0.01.
        assert_eq!(d.scale, 0.97 - 0.01);
        // Floor clamp: alpha 30 → 0; scale 0.05 → 0.0485 (still > 0.01).
        let mut d = dust(31, 1.0);
        d.no_gravity = true;
        d.alpha = 30;
        d.scale = 0.05;
        d.custom_npc = Some(0);
        run(&mut d, &mut rng);
        assert_eq!(d.alpha, 0);
        assert_eq!(d.scale, 0.05 * 0.97 - 0.01);
        // scale <= 0.01 → 0.0001 / alpha 255.
        let mut d = dust(31, 1.0);
        d.no_gravity = true;
        d.alpha = 100;
        d.scale = 0.01;
        d.custom_npc = Some(0);
        run(&mut d, &mut rng);
        assert_eq!(d.alpha, 255);
        assert_eq!(d.scale, 0.0001 - 0.01);
    }

    #[test]
    fn w4_d50_the_31_no_gravity_arm_is_reachable_without_custom_data() {
        // `:1372` — untagged type 31 (no `custom_npc`) takes the else-if.
        let mut rng = UnifiedRandom::new(7);
        let mut d = dust(31, 1.0);
        d.no_gravity = true;
        d.velocity = Vec2::new(1.0, 1.0);
        d.alpha = 0;
        run(&mut d, &mut rng);
        // vy *= 0.98, vx *= 0.98 (`:1343-1344`) then *= 1.02 (`:1374`);
        // the generic `:2146` drag then takes vx ×0.99.
        assert_eq!(d.velocity, Vec2::new(0.98 * 1.02 * 0.99, 0.98 * 1.02));
        // +0.02 then the generic burn-out −0.01.
        assert_eq!(d.scale, 1.02 - 0.01);
        assert_eq!(d.alpha, 4);
        // alpha > 255 collapses the scale (the burn-out still runs).
        let mut d = dust(31, 1.0);
        d.no_gravity = true;
        d.alpha = 254;
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 0.0001 - 0.01);
        assert_eq!(d.alpha, 255);
    }

    #[test]
    fn w4_d50_the_303_no_gravity_alpha_floor() {
        let mut rng = UnifiedRandom::new(7);
        let mut d = dust(303, 1.0);
        d.no_gravity = true;
        d.alpha = 10;
        d.velocity = Vec2::new(1.0, 1.0);
        run(&mut d, &mut rng);
        // alpha floor 90 (`:1388-1391`) then += 4 → 94.
        assert_eq!(d.alpha, 94);
        // +0.03 then the generic burn-out −0.01; the `:2146` drag on vx.
        assert_eq!(d.scale, 1.03 - 0.01);
        assert_eq!(d.velocity, Vec2::new(0.98 * 1.02 * 0.99, 0.98 * 1.02));
    }

    #[test]
    fn w4_d50_the_27_no_light_player_push_wet_half() {
        let w = empty_world();
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        let mut rng = UnifiedRandom::new(7);
        // noLight + wet → half push (`:1754-1757`).
        let mut d = dust(27, 1.0);
        d.no_light = true;
        d.position = Vec2::new(80.0, 80.0);
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 2.0,
            player_vy: 4.0,
            player_wet: true,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        assert_eq!(d.position, Vec2::new(81.0, 82.0), "the wet half-push");
        // noLight + dry → full push (`:1760`).
        let mut d = dust(45, 1.0);
        d.no_light = true;
        d.position = Vec2::new(80.0, 80.0);
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 2.0,
            player_vy: 4.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        assert_eq!(d.position, Vec2::new(82.0, 84.0), "the dry full push");
    }

    #[test]
    fn w4_d50_the_27_fade_in_burn_down_ladder() {
        let mut rng = UnifiedRandom::new(7);
        // 27, fadeIn >= 100, scale 1.6 (`:1724-1742`): >= 1.5 → -= 0.01.
        let mut d = dust(27, 1.6);
        d.fade_in = 100.0;
        run(&mut d, &mut rng);
        // 1.6 - 0.01 = 1.59; not <= 0.5/0.25; then *= 0.94 vel, += 0.002;
        // fadeIn 100 skips the ramp (`< 100` is strict) so the `:2204`
        // burn-out −0.01 lands after.
        assert!((d.scale - (1.59 + 0.002 - 0.01)).abs() < 1e-5);
        // scale 0.3: < 1.5 → -= 0.05 → 0.25; <= 0.5 → -= 0.05 → 0.20;
        // <= 0.25 → -= 0.05 → 0.15; then += 0.002 and the burn-out −0.01.
        let mut d = dust(27, 0.3);
        d.fade_in = 100.0;
        run(&mut d, &mut rng);
        assert!((d.scale - (0.15 + 0.002 - 0.01)).abs() < 1e-5);
    }

    #[test]
    fn w4_d50_the_76_snow_fall_lerp_and_push() {
        let w = empty_world();
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        let mut rng = UnifiedRandom::new(7);
        let mut d = dust(76, 1.0);
        d.fade_in = 0.0;
        d.velocity = Vec2::new(0.0, 1.0);
        d.position = Vec2::new(80.0, 80.0);
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 5.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        // lerp(1, 5, 0.04) = 1.16; push y += 5*0.2 = 1.
        assert_eq!(d.velocity.y, 1.0 + (5.0 - 1.0) * 0.04);
        assert_eq!(d.position.y, 81.0);
        // +0.009 then the generic burn-out −0.01 (`:2202-2205`).
        assert_eq!(d.scale, 1.009 - 0.01);
        // The G2 ONE-EDIT hunk (d54 `84eb739b`, research/131 §7.2a): the 76
        // arm feeds `Main.snowDust++` (`:1822`) through the env delta.
        assert_eq!(snow, 1, "snowDust++ rides the env delta");
    }

    #[test]
    fn w4_d50_the_268_sand_count_and_sine_and_no_visuals_fade() {
        let mut rng = UnifiedRandom::new(7);
        let mut d = dust(268, 1.0);
        d.velocity = Vec2::new(2.0, 0.0);
        d.fade_in = 0.0;
        let (matched, _, sand) = run(&mut d, &mut rng);
        assert!(!matched, "268 is a FIRST-ladder arm");
        assert_eq!(sand, 1, "SandStormCount++");
        // velocity *= 1.0050251, the sine overwrites vy, then the GENERIC
        // air drag (`:2146-2149`, the `else if (type != 304)` — 268 is not
        // exempt) takes vx ×0.99.
        assert_eq!(d.velocity.x, 2.0 * 1.0050251 * 0.99);
        assert_eq!(
            d.velocity.y,
            ((80.0f32 * 0.0043982295) as f64).sin() as f32 * 2.0 + 3.0
        );
        // 268 is exempt from the rotation rebuild (`:2154-2157`).
        assert_eq!(d.rotation, 0.0);
        // Without visuals the scale fades (`:1869-1872`).
        let w = empty_world();
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns = Vec::new();
        let mut sand2 = 0;
        let mut snow = 0;
        let mut d = dust(268, 1.0);
        d.fade_in = 0.0;
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: false,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand2,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        // +0.01 - 0.05 (no visuals) - 0.01 (burn-out) = -0.05.
        assert!((d.scale - 0.95).abs() < 1e-5);
    }

    #[test]
    fn w4_d50_the_270_271_sine_rise_and_fall() {
        let mut rng = UnifiedRandom::new(7);
        // 270 (`:1839-1854`): sine - 3 then / 20.
        let mut d = dust(270, 1.0);
        d.velocity = Vec2::new(2.0, 9.0);
        d.fade_in = 0.0;
        run(&mut d, &mut rng);
        // `Math.Sin` promotes the f32 product to double and rounds back
        // (`Dust.cs:1890`/`:1851`) — the oracle must do the same.
        let sine = ((80.0f32 * 0.0043982295) as f64).sin() as f32 * 2.0;
        assert_eq!(d.velocity.y, (sine - 3.0) / 20.0);
        // The generic `:2146-2149` drag applies to 270 too (not 41/44/304).
        assert_eq!(d.velocity.x, 2.0 * 1.0050251 * 0.99);
        // 271 (`:1856-1862`): (vy*1.0050251 - 4) / 6.
        let mut d = dust(271, 1.0);
        d.velocity = Vec2::new(2.0, 9.0);
        run(&mut d, &mut rng);
        assert_eq!(d.velocity.y, (9.0 * 1.0050251 - 4.0) / 6.0);
    }

    #[test]
    fn w4_d50_the_generic_gravity_fall_and_the_107_exception() {
        let mut rng = UnifiedRandom::new(7);
        // A plain gravity dust with NO chain arm (`:1902`): vy += 0.1.
        // Type 0 is unarmed — type 60 used to stand here, but it is in the
        // torch family's `59..=65` matches arm (`:895-900`, +0.05), so it
        // never reaches the generic fall.
        let mut d = dust(0, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(1.0, 1.0);
        run(&mut d, &mut rng);
        // vy += 0.1 then the generic drag vx *= 0.99 (`:2146-2149`).
        assert_eq!(d.velocity.y, 1.1);
        assert_eq!(d.velocity.x, 0.99);
        // 107 (`:1896-1899`): velocity *= 0.9 instead.
        let mut d = dust(107, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(1.0, 1.0);
        run(&mut d, &mut rng);
        assert_eq!(d.velocity, Vec2::new(0.9 * 0.99, 0.9));
        // 41/44/309 are exempt from the generic fall (their own arms run).
        let mut d = dust(41, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(0.0, 0.0);
        run(&mut d, &mut rng);
        // 41 jitters (rng) but no +0.1 fall; scale += 0.007 then the
        // generic burn-out −0.01.
        assert_eq!(d.scale, 1.007 - 0.01);
    }

    // ---- the standalone bubble / wet arms ----

    #[test]
    fn w4_d50_the_bubble_family_alpha_and_cap() {
        let mut rng = UnifiedRandom::new(7);
        // 308 (`:1909-1918`): vx == 0 → rotation += 0.5, scale -= 0.01; then the
        // dry tail alpha += 2, scale -= 0.005.
        let mut d = dust(308, 1.0);
        d.velocity = Vec2::new(0.0, 5.0);
        d.alpha = 0;
        run(&mut d, &mut rng);
        assert_eq!(d.rotation, 0.5);
        assert_eq!(d.alpha, 2);
        // scale 1 - 0.01 - 0.005 = 0.985, then the burn-out −0.01; vy
        // capped at 4 (the generic fall `:1902` adds 0.1 first: 5.0 → 5.1 → cap 4.0).
        assert!((d.scale - (0.985 - 0.01)).abs() < 1e-5);
        assert_eq!(d.velocity.y, 4.0);
        // alpha > 255 → scale 0 (the burn-out still runs).
        let mut d = dust(33, 1.0);
        d.velocity = Vec2::new(1.0, 0.0);
        d.alpha = 254;
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 0.0 - 0.01);
        // The solid kill: a vx == 0 bubble over a solid tile sets scale 0
        // (`:1913-1916`) — the probe fires at pos/2x2.
        let mut d = dust(308, 1.0);
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[]);
        let (_, solid_calls, _, _) = run_probes(&mut d, &mut rng, true, false);
        assert_eq!(solid_calls.first(), Some(&(Vec2::new(80.0, 80.0), 2.0, 2.0)));
        // 1.0 → 0 (kill) → -0.01 (the vx==0 tail) → -0.005 → burn-out -0.01.
        assert!((d.scale - (0.0 - 0.01 - 0.005 - 0.01)).abs() < 1e-6);
        // A moving bubble is NOT killed by solid contact (only vx == 0).
        let mut d = dust(308, 1.0);
        d.velocity = Vec2::new(1.0, 0.0);
        let mut rng = ScriptRng::new(&[]);
        let _ = run_probes(&mut d, &mut rng, true, false);
        assert!((d.scale - (1.0 - 0.005 - 0.01)).abs() < 1e-6);
    }

    #[test]
    fn w4_d50_the_34_wet_arm_draws_and_clamps() {
        let w = empty_world();
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| true;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        // 34 wet (`:2028-2061`): Next(2) then Next(-10,10), vx clamp ±0.25.
        let mut d = dust(34, 1.0);
        d.velocity = Vec2::new(0.0, 0.0);
        d.alpha = 0;
        let mut rng = ScriptRng::new(&[1, 100]);
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        assert_eq!(rng.calls, vec!["max2=1", "rng-10..10=100"]);
        assert_eq!(d.alpha, 1, "Next(2)=1");
        // The 34 grow +0.005 then the generic burn-out −0.01.
        assert_eq!(d.scale, 1.005 - 0.01, "the 34 grow");
        assert_eq!(d.velocity.y, -0.5);
        // Next(-10,10)=100 → -10 → vx += -0.02; the clamp (±0.25) leaves it,
        // then the generic `:2146-2149` drag takes vx ×0.99.
        assert!((d.velocity.x - (-0.02 * 0.99)).abs() < 1e-6);
        // Dry 34 (`:2030-2033`): scale 0, NO draws.
        let dry = |_: Vec2, _: f32, _: f32| false;
        let mut d = dust(34, 1.0);
        let mut rng = ScriptRng::new(&[]);
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &dry,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        // The dry kill sets scale 0; the generic burn-out −0.01 still runs.
        assert_eq!(d.scale, 0.0 - 0.01);
        assert!(rng.calls.is_empty(), "the dry path draws nothing");
        // 35 wet (`:2028-2061`): the same draw order as 34, but the `else`
        // arm — alpha += Next(2) + 1, scale -= 0.01, vy = -0.2 (no grow).
        let mut e_wet = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        let mut d = dust(35, 1.0);
        d.velocity = Vec2::new(0.0, 0.0);
        d.alpha = 0;
        let mut rng = ScriptRng::new(&[1, 100]);
        type_chain(&mut d, &mut rng, &mut e_wet);
        assert_eq!(rng.calls, vec!["max2=1", "rng-10..10=100"]);
        assert_eq!(d.alpha, 2, "Next(2)=1 then the +1");
        assert!((d.scale - (1.0 - 0.01 - 0.01)).abs() < 1e-6);
        assert_eq!(d.velocity.y, -0.2);
        assert!((d.velocity.x - (-0.02 * 0.99)).abs() < 1e-6);
        // 152 wet (`:2028-2061`) shares the 35 arm exactly.
        let mut d = dust(152, 1.0);
        d.velocity = Vec2::new(0.0, 0.0);
        d.alpha = 0;
        let mut rng = ScriptRng::new(&[1, 100]);
        type_chain(&mut d, &mut rng, &mut e_wet);
        assert_eq!(rng.calls, vec!["max2=1", "rng-10..10=100"]);
        assert_eq!(d.alpha, 2, "Next(2)=1 then the +1");
        assert!((d.scale - (1.0 - 0.01 - 0.01)).abs() < 1e-6);
        assert_eq!(d.velocity.y, -0.2);
        assert!((d.velocity.x - (-0.02 * 0.99)).abs() < 1e-6);
        // Boundary: start past the ±0.25 clamp (`Dust.cs:2052-2060`) —
        // 0.3 - 0.02 = 0.28 → clamped to 0.25, then the generic
        // `:2146-2149` drag takes vx ×0.99.
        let mut d = dust(34, 1.0);
        d.velocity = Vec2::new(0.3, 0.0);
        d.alpha = 0;
        let mut rng = ScriptRng::new(&[1, 100]);
        type_chain(&mut d, &mut rng, &mut e_wet);
        assert!((d.velocity.x - 0.25 * 0.99).abs() < 1e-6, "34 upper clamp");
        // The negative side: -0.3 - 0.02 = -0.32 → clamped to -0.25.
        let mut d = dust(34, 1.0);
        d.velocity = Vec2::new(-0.3, 0.0);
        d.alpha = 0;
        let mut rng = ScriptRng::new(&[1, 100]);
        type_chain(&mut d, &mut rng, &mut e_wet);
        assert!((d.velocity.x - (-0.25 * 0.99)).abs() < 1e-6, "34 lower clamp");
    }

    #[test]
    fn w4_d50_the_41_44_jitter_clamps() {
        // 41 (`:2090-2116`): two Next(-10,11) * 0.01, clamp ±0.75, scale += 0.007.
        let mut d = dust(41, 1.0);
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[100, -100]);
        run(&mut d, &mut rng);
        assert_eq!(rng.calls, vec!["rng-10..11=100", "rng-10..11=-100"]);
        // 100 % 21 - 10 = 16 - 10 = 6 → vx += 0.06; -100 % 21 = 5 → -5 → vy -= 0.05.
        assert!((d.velocity.x - 0.06).abs() < 1e-6);
        assert!((d.velocity.y - (-0.05)).abs() < 1e-6);
        // +0.007 then the generic burn-out −0.01.
        assert_eq!(d.scale, 1.007 - 0.01);
        // Boundary 41: a start past ±0.75 (`Dust.cs:2094-2109`) —
        // 0.8 + 0.06 = 0.86 → 0.75; -0.8 - 0.05 = -0.85 → -0.75.
        // 41 is not in the generic-drag `else`, so no ×0.99 here.
        let mut d = dust(41, 1.0);
        d.velocity = Vec2::new(0.8, -0.8);
        let mut rng = ScriptRng::new(&[100, -100]);
        run(&mut d, &mut rng);
        assert!((d.velocity.x - 0.75).abs() < 1e-6, "41 upper clamp");
        assert!((d.velocity.y - (-0.75)).abs() < 1e-6, "41 lower clamp");
        // 44 (`:2118-2145`): * 0.003, clamp ±0.35, scale += 0.0085 − burn-out.
        let mut d = dust(44, 1.0);
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[0, 0]);
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 1.0085 - 0.01);
        // 44 raw 0 → -10 → vx/vy = -0.03 (inside ±0.35).
        assert!((d.velocity.x - (-0.03)).abs() < 1e-6);
        assert!((d.velocity.y - (-0.03)).abs() < 1e-6);
        // Boundary 44: 0.4 + 0.018 = 0.418 → 0.35; -0.4 - 0.015 = -0.415 → -0.35
        // (`Dust.cs:2122-2137`), also without the generic drag.
        let mut d = dust(44, 1.0);
        d.velocity = Vec2::new(0.4, -0.4);
        let mut rng = ScriptRng::new(&[100, -100]);
        run(&mut d, &mut rng);
        assert!((d.velocity.x - 0.35).abs() < 1e-6, "44 upper clamp");
        assert!((d.velocity.y - (-0.35)).abs() < 1e-6, "44 lower clamp");
    }

    // ---- the fadeIn ramp + the generic tails ----

    #[test]
    fn w4_d50_the_fade_in_ramp_per_type_and_burn_out() {
        let mut rng = UnifiedRandom::new(7);
        // 46 fadeIn ramp (`:2179-2182`): scale += 0.1. With fadeIn 5 the 1.1
        // stays BELOW the live fadeIn, so the `:2191-2194` zero does not
        // fire.
        let mut d = dust(46, 1.0);
        d.fade_in = 5.0;
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 1.1);
        assert_eq!(d.fade_in, 5.0, "scale (1.1) < fadeIn (5) keeps it live");
        // A live fadeIn the ramp CROSSES zeroes (`:2191-2194`).
        let mut d = dust(46, 1.0);
        d.fade_in = 0.5;
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 1.1);
        assert_eq!(d.fade_in, 0.0, "scale (1.1) > fadeIn (0.5) zeroes it");
        // generic fadeIn ramp (`:2187-2190`): scale += 0.03.
        let mut d = dust(60, 1.0);
        d.fade_in = 5.0;
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 1.03);
        // 213 burn-out (`:2198-2201`): scale -= 0.2 when fadeIn stands at 0.
        let mut d = dust(213, 1.0);
        d.fade_in = 0.0;
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 0.8);
        // generic burn-out (`:2202-2205`): scale -= 0.01.
        let mut d = dust(60, 1.0);
        d.fade_in = 0.0;
        run(&mut d, &mut rng);
        assert_eq!(d.scale, 0.99);
    }

    #[test]
    fn w4_d50_the_235_fade_in_homing_uses_the_player_center() {
        let w = empty_world();
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        // fadeIn = 1 → num78 = 0 → the player center (`Dust.cs:2166`). The
        // center is (30, 21) — deliberately DIFFERENT from the Rust
        // absent-slot default `(10, 21)`, so the read is provable.
        let mut d = dust(235, 1.0);
        d.fade_in = 1.0;
        d.position = Vec2::new(110.0, 21.0);
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = UnifiedRandom::new(7);
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[Vec2::new(30.0, 21.0)],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        // The FIRST-ladder 235 arm (`:888-894`) runs scale -= 0.01 → 0.99, then
        // the fadeIn ramp (`:2162`) += 0.007 → 0.997. vector6 = (80, 0),
        // length 80 → num79 = 20 → scale -= 20*0.0015 → 0.967;
        // normalize → (1, 0); *= -(1-0.967)*20 = -0.66 → vector6 = (-0.66, 0);
        // velocity = (0*4 + (-0.66))/5 = -0.132.
        assert!((d.velocity.x - (-0.132)).abs() < 1e-5);
        assert_eq!(d.fade_in, 1.0, "scale (0.967) < fadeIn (1) — NOT zeroed");
        // A non-zero slot: fadeIn = 3 → num108 = 2 reads
        // `Main.player[2].Center` (`Dust.cs:2166`) — (50, 21) here — not a
        // hard-coded default center.
        let centers = [
            Vec2::new(30.0, 21.0),
            Vec2::new(10.0, 21.0),
            Vec2::new(50.0, 21.0),
        ];
        let mut d = dust(235, 1.0);
        d.fade_in = 3.0;
        d.position = Vec2::new(110.0, 21.0);
        d.velocity = Vec2::new(0.0, 0.0);
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &centers,
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        // vector6 = (60, 0) → num79 = 40 → scale 0.997 - 0.06 = 0.937;
        // vector6 *= -(1 - 0.937) * 20 = -1.26; velocity = -1.26 / 5 = -0.252.
        assert!(
            (d.velocity.x - (-0.252)).abs() < 1e-5,
            "slot 2 homes on Main.player[2].Center"
        );
        assert_eq!(d.fade_in, 3.0);
        // An absent slot (fadeIn 5 → num108 = 4) falls back to the default
        // Player.Center (10, 21): vector6 = (100, 0) → num79 = 0 → -0.012.
        let mut d = dust(235, 1.0);
        d.fade_in = 5.0;
        d.position = Vec2::new(110.0, 21.0);
        d.velocity = Vec2::new(0.0, 0.0);
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &centers,
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        assert!(
            (d.velocity.x - (-0.012)).abs() < 1e-5,
            "an absent slot falls back to (10, 21)"
        );
        assert_eq!(d.fade_in, 5.0);
    }

    // ---- the SECOND chain (matched → tail suppressed) ----

    #[test]
    fn w4_d50_the_second_chain_arms_match_and_suppress_the_tail() {
        let mut rng = UnifiedRandom::new(7);
        // The composite products are compared with a tolerance so a correct
        // reassociation/FMA/constant reorder cannot flip a bit (the arms are
        // f32 products of three or more factors).
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        let near_v = |a: Vec2, b: Vec2| near(a.x, b.x) && near(a.y, b.y);
        // 130 noGravity (`:2207`, `:2230-2237`): velocity *= 0.93, fadeIn 0 → scale += 0.0025.
        let mut d = dust(130, 1.0);
        d.no_gravity = true;
        d.fade_in = 0.0;
        d.velocity = Vec2::new(1.0, 1.0);
        let (matched, _, _) = run(&mut d, &mut rng);
        assert!(matched, "130 is a SECOND-chain arm");
        // The generic `:2146-2149` drag + burn-out (`:2202-2205`) run BEFORE the second chain
        // (they are `:2146-2205` statements, not the suppressed `:2412-2419` tail).
        assert!(near_v(d.velocity, Vec2::new(0.99 * 0.93, 0.93)));
        assert!(near(d.scale, 1.0 - 0.01 + 0.0025));
        // 131 gravity (`:2238-2243`): velocity *= 0.98, vy -= 0.1, scale += 0.0025.
        // The generic `:1902` fall (+0.1) runs first: 131 has no big-chain
        // arm of its own.
        let mut d = dust(131, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(1.0, 1.0);
        let (matched, _, _) = run(&mut d, &mut rng);
        assert!(matched);
        assert!(near_v(
            d.velocity,
            Vec2::new(0.99 * 0.98, (1.0 + 0.1) * 0.98 - 0.1)
        ));
        // 132 gravity (`:2244-2248`): velocity *= 0.95, scale -= 0.0025.
        // The generic `:1902` fall (+0.1) precedes it (132 is unarmed).
        let mut d = dust(132, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(1.0, 1.0);
        let (matched, _, _) = run(&mut d, &mut rng);
        assert!(matched);
        assert!(near_v(d.velocity, Vec2::new(0.99 * 0.95, (1.0 + 0.1) * 0.95)));
        assert!(near(d.scale, 1.0 - 0.01 - 0.0025));
        // 219 noGravity (`:2280-2321`): *= 0.93 then *= (0.97, 0.99), scale -= 0.0025.
        let mut d = dust(219, 1.0);
        d.no_gravity = true;
        d.fade_in = 0.0;
        d.velocity = Vec2::new(1.0, 1.0);
        let (matched, _, _) = run(&mut d, &mut rng);
        assert!(matched);
        assert!(near_v(d.velocity, Vec2::new(0.99 * 0.93 * 0.97, 0.93 * 0.99)));
        // 226/331/272 (`:2322`/`:2357`/`:2380`): *= (0.97,0.99), scale -= 0.01.
        // Gravity kinds take the generic `:1902` fall (+0.1) first.
        for ty in [226, 331, 272] {
            let mut d = dust(ty, 1.0);
            d.no_gravity = false;
            d.velocity = Vec2::new(1.0, 1.0);
            let (matched, _, _) = run(&mut d, &mut rng);
            assert!(matched, "type {ty} matches");
            assert!(near_v(d.velocity, Vec2::new(0.99 * 0.97, (1.0 + 0.1) * 0.99)));
            assert!(near(d.scale, 1.0 - 0.01 - 0.01));
        }
    }

    #[test]
    fn w4_d50_the_278_solid_tile_damp() {
        let w = solid_world();
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        let mut rng = UnifiedRandom::new(7);
        // 278 gravity over the solid tile (5,5) = px (80,80) (`:2250-2279`).
        let mut d = dust(278, 1.0);
        d.no_gravity = false;
        d.fade_in = 0.0;
        d.position = Vec2::new(80.0, 80.0);
        d.velocity = Vec2::new(1.0, 1.0);
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &light,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        let matched = type_chain(&mut d, &mut rng, &mut e);
        assert!(matched);
        // The generic fall +0.1 (`:1902`), drag ×0.99 (`:2146-2149`), burn-out
        // −0.01 (`:2202-2205`) precede the second chain: the gravity arm
        // scales velocity *= 0.95 AND scale -= 0.0025 (`:2271-2272`),
        // then *= 0.9 / *= 0.25 (solid, `:2274-2278`).
        assert!((d.scale - ((1.0 - 0.01) - 0.0025) * 0.9).abs() < 1e-5);
        assert_eq!(
            d.velocity,
            Vec2::new(0.99 * 0.95 * 0.25, (1.0 + 0.1) * 0.95 * 0.25)
        );
    }

    #[test]
    fn w4_d50_the_43_dark_kill_reads_the_pre_ramp_scale() {
        let w = empty_world();
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let mut spawns = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        let mut rng = UnifiedRandom::new(7);
        // Black light + black dust colour → num48/49/50 = 0 → kill (`:1510-1513`).
        let dark = |_: i32, _: i32| Color::new(0, 0, 0, 255);
        let mut d = dust(43, 1.0);
        d.color = Color::new(0, 0, 0, 255);
        d.alpha = 255;
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &dark,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        assert!(!d.active, "the full-dark 43 dies");
        // alpha 255 leaves scale 1.0 (`:1499-1509`), then the burn-out −0.01.
        assert!((d.scale - (1.0 - 0.01)).abs() < 1e-6);
        // Bright light + bright colour → survives.
        let bright = |_: i32, _: i32| Color::WHITE;
        let mut d = dust(43, 1.0);
        d.color = Color::WHITE;
        d.alpha = 255;
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &bright,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        assert!(d.active);
        assert!((d.scale - (1.0 - 0.01)).abs() < 1e-6);
        // PRE-ramp scale: gray light (27), white colour, scale 0.45, alpha 0.
        // Pre-ramp num = 27/270 * (0.45*1.07) ≈ 0.048 < 0.05 → kill
        // (`:1487-1489`, `:1510-1513`); a post-ramp read would see scale
        // 0.45 + 0.09 = 0.54 → 0.058 > 0.05 and survive (`:1490-1497`).
        let gray = |_: i32, _: i32| Color::new(27, 27, 27, 255);
        let mut d = dust(43, 0.45);
        d.color = Color::WHITE;
        d.alpha = 0;
        let mut e = DustPhysicsEnv {
            world: &w,
            show_sandstorm_visuals: true,
            player_vx: 0.0,
            player_vy: 0.0,
            player_wet: false,
            player_centers: &[],
            player_delta: Vec2::ZERO,
            projectile_delta: &|_: usize| None::<Vec2>,
            solid_collision: &solid,
            wet_collision: &wet,
            light_color: &gray,
            spawns: &mut spawns,
            sand_storm_count: &mut sand,
            snow_dust: &mut snow,
        };
        type_chain(&mut d, &mut rng, &mut e);
        assert!(!d.active, "the pre-ramp scale kills the 43");
        // The alpha ramp added 0.09 (0.54), then the burn-out −0.01.
        assert!((d.scale - 0.53).abs() < 1e-6);
    }

    // ---- the RNG NewDust census: the child-spawn arms ----

    #[test]
    fn w4_d50_census_the_159_gravity_child_spawn_draw_order() {
        // `:1154-1163`: scale += 0.005, vel *= 0.9, Next(-10,11) x2, Next(5);
        // ==0 → child NewDust(pos, 4, 4, 159), noGravity, scale*2.5.
        let mut d = dust(159, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(0.0, 0.0);
        // Script: the two jitters then Next(5)=0 (the child gate).
        let mut rng = ScriptRng::new(&[0, 0, 0]);
        let (matched, spawns, _) = run(&mut d, &mut rng);
        assert!(!matched);
        assert_eq!(
            rng.calls,
            vec!["rng-10..11=0", "rng-10..11=0", "max5=0"],
            "the 159 gravity census: two jitters then the Next(5) gate"
        );
        assert_eq!(spawns.len(), 1);
        assert_eq!(spawns[0].dust_type, 159);
        assert_eq!((spawns[0].width, spawns[0].height), (4, 4));
        assert_eq!(spawns[0].position, Vec2::new(80.0, 80.0));
        // scale after += 0.005 = 1.005; child scale = 1.005 * 2.5.
        assert_eq!(spawns[0].scale_mul, 2.5);
        // The NEGATIVE branch: the gate still spends the Next(5) draw but a
        // non-zero result spawns no child (`Dust.cs:1158`).
        let mut d = dust(159, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[0, 0, 1]);
        let (_, spawns, _) = run(&mut d, &mut rng);
        assert_eq!(
            rng.calls,
            vec!["rng-10..11=0", "rng-10..11=0", "max5=1"],
            "the gate still spends the Next(5) draw"
        );
        assert!(spawns.is_empty(), "Next(5) != 0 spawns no 159 child");
    }

    #[test]
    fn w4_d50_census_the_159_no_gravity_scale_gate() {
        // scale < 0.7 (`:1138`): vel *= 1.075, NO Next(2) draw.
        let mut d = dust(159, 0.5);
        d.no_gravity = true;
        d.velocity = Vec2::new(1.0, 1.0);
        let mut rng = ScriptRng::new(&[]);
        run(&mut d, &mut rng);
        assert!(rng.calls.is_empty(), "the < 0.7 branch draws nothing");
        // The generic `:2146-2149` drag takes vx ×0.99; the burn-out −0.01.
        assert_eq!(d.velocity, Vec2::new(1.075 * 0.99, 1.075));
        assert_eq!(d.scale, 0.5 - 0.03 - 0.01);
        // scale >= 0.7 (`:1142`): Next(2) decides -0.95 vs 1.05.
        let mut d = dust(159, 0.8);
        d.no_gravity = true;
        d.velocity = Vec2::new(1.0, 1.0);
        let mut rng = ScriptRng::new(&[0]);
        run(&mut d, &mut rng);
        assert_eq!(rng.calls, vec!["max2=0"]);
        assert_eq!(d.velocity, Vec2::new(-0.95 * 0.99, -0.95));
        let mut d = dust(159, 0.8);
        d.no_gravity = true;
        d.velocity = Vec2::new(1.0, 1.0);
        let mut rng = ScriptRng::new(&[1]);
        run(&mut d, &mut rng);
        assert_eq!(d.velocity, Vec2::new(1.05 * 0.99, 1.05));
    }

    #[test]
    fn w4_d50_census_the_164_gravity_child_spawn_draw_order() {
        // `:1166-1203` — the 159 shape with the gravity scale sign FLIPPED
        // (`scale -= 0.005f`, `:1192`). Gravity: vel *= 0.9, Next(-10,11) x2,
        // Next(5); ==0 → child NewDust(pos, 4, 4, 164), noGravity, scale*2.5.
        let mut d = dust(164, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[0, 0, 0]);
        let (matched, spawns, _) = run(&mut d, &mut rng);
        assert!(!matched);
        assert_eq!(
            rng.calls,
            vec!["rng-10..11=0", "rng-10..11=0", "max5=0"],
            "the 164 gravity census: two jitters then the Next(5) gate"
        );
        assert_eq!(spawns.len(), 1);
        assert_eq!(spawns[0].dust_type, 164);
        assert_eq!((spawns[0].width, spawns[0].height), (4, 4));
        assert_eq!(spawns[0].position, Vec2::new(80.0, 80.0));
        // scale after -= 0.005 = 0.995; child scale = 0.995 * 2.5.
        assert_eq!(spawns[0].scale_mul, 2.5);
        // The noGravity Next(2) split (`:1174-1189`) mirrors 159: -0.95/1.05.
        let mut d = dust(164, 0.8);
        d.no_gravity = true;
        d.velocity = Vec2::new(1.0, 1.0);
        let mut rng = ScriptRng::new(&[0]);
        run(&mut d, &mut rng);
        assert_eq!(rng.calls, vec!["max2=0"]);
        assert_eq!(d.velocity, Vec2::new(-0.95 * 0.99, -0.95));
        assert_eq!(d.scale, 0.8 - 0.03 - 0.01);
        let mut d = dust(164, 0.8);
        d.no_gravity = true;
        d.velocity = Vec2::new(1.0, 1.0);
        let mut rng = ScriptRng::new(&[1]);
        run(&mut d, &mut rng);
        assert_eq!(rng.calls, vec!["max2=1"]);
        assert_eq!(d.velocity, Vec2::new(1.05 * 0.99, 1.05));
        // scale < 0.7 (`:1176`): vel *= 1.075, NO Next(2) draw.
        let mut d = dust(164, 0.5);
        d.no_gravity = true;
        d.velocity = Vec2::new(1.0, 1.0);
        let mut rng = ScriptRng::new(&[]);
        run(&mut d, &mut rng);
        assert!(rng.calls.is_empty(), "the < 0.7 branch draws nothing");
        assert_eq!(d.velocity, Vec2::new(1.075 * 0.99, 1.075));
    }

    #[test]
    fn w4_d50_census_the_173_gravity_next10_gate() {
        // `Dust.cs:1225`: scale -= 0.015, vel *= 0.8, Next(-10,11) x2 * 0.005,
        // Next(10). The C# gate is the literal `Next(10) == 10` — a
        // NEVER-true comparison (Next(10) yields 0..=9), so NO child is ever
        // spawned. The draw still spends.
        let mut d = dust(173, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[0, 0, 10]);
        let (_, spawns, _) = run(&mut d, &mut rng);
        assert_eq!(
            rng.calls,
            vec!["rng-10..11=0", "rng-10..11=0", "max10=10"]
        );
        assert!(
            spawns.is_empty(),
            "the vanilla Next(10) == 10 gate is dead — no 173 child"
        );
        // The gate's deadness is a property of the REAL stream's contract
        // (`Next(max)` yields 0..=max-1), not of the scripted replay above:
        // ScriptRng returns `10.rem_euclid(10) == 0` while recording `10`.
        let mut real = UnifiedRandom::new(12345);
        for _ in 0..2000 {
            assert!(real.next_max(10) < 10, "Next(10) can never return 10");
        }
        // A non-10 draw is just as dead (the gate can never fire).
        let mut d = dust(173, 1.0);
        d.no_gravity = false;
        let mut rng = ScriptRng::new(&[0, 0, 3]);
        let (_, spawns, _) = run(&mut d, &mut rng);
        assert!(spawns.is_empty());
    }

    #[test]
    fn w4_d50_census_the_160_gravity_next50_scale_gate() {
        // `:1296-1307`: scale -= 0.1, Next(-10,11) x2 * 0.02, then
        // scale > 0.3 && Next(50)==0 → child at pos-4, 1x1, scale*1.5.
        let mut d = dust(160, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[0, 0, 0]);
        let (_, spawns, _) = run(&mut d, &mut rng);
        assert_eq!(
            rng.calls,
            vec!["rng-10..11=0", "rng-10..11=0", "max50=0"]
        );
        assert_eq!(spawns.len(), 1);
        assert_eq!(spawns[0].position, Vec2::new(76.0, 76.0), "pos - 4");
        assert_eq!((spawns[0].width, spawns[0].height), (1, 1));
        assert_eq!(spawns[0].scale_mul, 1.5);
        // The NEGATIVE branch: scale > 0.3 but Next(50) != 0 → no child
        // (`Dust.cs:1301`).
        let mut d = dust(160, 1.0);
        d.no_gravity = false;
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[0, 0, 1]);
        let (_, spawns, _) = run(&mut d, &mut rng);
        assert_eq!(
            rng.calls,
            vec!["rng-10..11=0", "rng-10..11=0", "max50=1"]
        );
        assert!(spawns.is_empty(), "Next(50) != 0 spawns no 160 child");
        // scale <= 0.3 (`:1301`): the Next(50) is NOT drawn (short-circuit).
        let mut d = dust(162, 0.35);
        d.no_gravity = false;
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[0, 0]);
        let (_, spawns, _) = run(&mut d, &mut rng);
        // scale 0.35 - 0.1 = 0.25 <= 0.3 → no Next(50).
        assert_eq!(rng.calls, vec!["rng-10..11=0", "rng-10..11=0"]);
        assert!(spawns.is_empty());
    }

    #[test]
    fn w4_d50_census_the_168_two_jitters_no_child() {
        // `:1309-1321`: scale += 0.03, Next(-10,11) x2 * 0.02, vel *= 0.99.
        let mut d = dust(168, 1.0);
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[0, 0]);
        let (_, spawns, _) = run(&mut d, &mut rng);
        assert_eq!(rng.calls, vec!["rng-10..11=0", "rng-10..11=0"]);
        assert!(spawns.is_empty());
        // +0.03 then the generic burn-out −0.01.
        assert_eq!(d.scale, 1.03 - 0.01);
    }

    #[test]
    fn w4_d50_census_the_173_no_gravity_two_jitters() {
        // `:1212-1218`: vel *= 0.8, Next(-20,21) x2 * 0.01, scale -= 0.01.
        let mut d = dust(173, 1.0);
        d.no_gravity = true;
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[0, 0]);
        let (_, spawns, _) = run(&mut d, &mut rng);
        assert_eq!(rng.calls, vec!["rng-20..21=0", "rng-20..21=0"]);
        assert!(spawns.is_empty(), "the noGravity 173 spawns no child");
        // −0.01 then the generic burn-out −0.01.
        assert_eq!(d.scale, 0.99 - 0.01);
    }

    #[test]
    fn w4_d50_census_the_160_no_gravity_two_jitters() {
        // `:1289-1295`: vel *= 0.8, Next(-20,21) x2 * 0.04, scale -= 0.1.
        let mut d = dust(160, 1.0);
        d.no_gravity = true;
        d.velocity = Vec2::new(0.0, 0.0);
        let mut rng = ScriptRng::new(&[0, 0]);
        let (_, spawns, _) = run(&mut d, &mut rng);
        assert_eq!(rng.calls, vec!["rng-20..21=0", "rng-20..21=0"]);
        assert!(spawns.is_empty());
        // −0.1 then the generic burn-out −0.01.
        assert_eq!(d.scale, 0.9 - 0.01);
    }

    // ---- the no-draw witness: the RNG-free arms leave the stream untouched ----

    #[test]
    fn w4_d50_the_rng_free_arms_draw_nothing() {
        // The torch family, the gem dusts, 304, 139-142, the second chain and
        // the generic tails draw NO rand. A scripted rng with an empty script
        // must survive them (any draw would panic on exhaustion).
        let mut rng = ScriptRng::new(&[]);
        for ty in [6, 29, 75, 86, 92, 286, 304, 140, 130, 219, 226, 278, 331, 272, 60] {
            let mut d = dust(ty, 1.0);
            d.no_gravity = false;
            let _ = run(&mut d, &mut rng);
        }
        assert!(rng.calls.is_empty(), "no RNG-free arm drew");
    }

    // ---- the full-pool integration: pre_move + move + type_chain + tail ----

    /// Drive the generic loop with the physics hook, mirroring the wiring:
    /// the skeleton runs `pre_move` + the canonical inline 35 increment
    /// before the move (`:468-476`, W4-d50 wiring — research/69 §4), the
    /// hook is `type_chain`, the skeleton's gravity tail when it returns
    /// false, and the sand/snow deltas land after the pass.
    fn tick_physics(pool: &mut DustPool, rng: &mut UnifiedRandom, ctx: &UpdateCtx) {
        let w = empty_world();
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns = Vec::new();
        let mut sand = 0;
        let mut snow = 0;
        pool.update_dust(ctx, rng, |d, rng| {
            let mut env = DustPhysicsEnv {
                world: &w,
                show_sandstorm_visuals: true,
                player_vx: 0.0,
                player_vy: 0.0,
                player_wet: false,
                player_centers: &[],
                player_delta: Vec2::ZERO,
                projectile_delta: &|_: usize| None::<Vec2>,
                solid_collision: &solid,
                wet_collision: &wet,
                light_color: &light,
                spawns: &mut spawns,
                sand_storm_count: &mut sand,
                snow_dust: &mut snow,
            };
            type_chain(d, rng, &mut env)
        });
        pool.sand_storm_count += sand;
        pool.snow_dust = snow;
        // Drain the child spawns (the census's NewDust requests).
        let sc = SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(10000.0, 10000.0),
            max_dust_to_draw: 6000,
        };
        for s in spawns {
            let idx = pool.new_dust(
                rng, &sc, &w, s.position, s.width, s.height, s.dust_type, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            let d = pool.slot_mut(idx);
            d.no_gravity = true;
            d.scale = s.parent_scale * s.scale_mul;
        }
    }

    #[test]
    fn w4_d50_the_full_pool_tick_integrates_the_physics_chain() {
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(42);
        let ctx = UpdateCtx {
            max_dust_to_draw: 6000,
            screen_position: Vec2::ZERO,
            screen_height: 10000.0,
        };
        // A gravity torch dust (6): pre_move no-op, move, family lift +0.05,
        // generic drag, burn-out -0.01, NO tail (gravity dust).
        {
            let d = pool.slot_mut(0);
            d.active = true;
            d.dust_type = 6;
            d.no_gravity = false;
            d.fade_in = 0.0;
            d.scale = 1.0;
            d.position = Vec2::new(100.0, 100.0);
            d.velocity = Vec2::new(2.0, 1.0);
        }
        // A no-gravity 130 (SECOND chain): tail suppressed.
        {
            let d = pool.slot_mut(1);
            d.active = true;
            d.dust_type = 130;
            d.no_gravity = true;
            d.fade_in = 0.0;
            d.scale = 1.0;
            d.position = Vec2::new(100.0, 100.0);
            d.velocity = Vec2::new(2.0, 1.0);
        }
        // A no-gravity plain dust (type 0, a genuinely unarmed type): no
        // FIRST- or SECOND-chain arm matches → the skeleton tail.
        {
            let d = pool.slot_mut(2);
            d.active = true;
            d.dust_type = 0;
            d.no_gravity = true;
            d.fade_in = 0.0;
            d.scale = 1.0;
            d.position = Vec2::new(100.0, 100.0);
            d.velocity = Vec2::new(2.0, 1.0);
        }
        tick_physics(&mut pool, &mut rng, &ctx);
        // Slot 0 (6): move by (2,1) → (102,101); family lift vy 1→1.05; drag
        // vx 2→1.98; burn-out scale 1→0.99.
        let d0 = pool.slot(0);
        assert_eq!(d0.position, Vec2::new(102.0, 101.0));
        assert_eq!(d0.velocity, Vec2::new(1.98, 1.05));
        assert_eq!(d0.scale, 0.99);
        // Slot 1 (130): move → (102,101); the generic drag/burn-out precede
        // the SECOND chain (*= 0.93, fadeIn 0 → scale += 0.0025); the
        // skeleton's `:2412-2419` tail is SUPPRESSED (matched).
        let d1 = pool.slot(1);
        assert_eq!(d1.velocity, Vec2::new(2.0 * 0.99 * 0.93, 1.0 * 0.93));
        assert_eq!(d1.scale, 1.0 - 0.01 + 0.0025);
        // Slot 2 (0): move → (102,101); no FIRST/SECOND-chain arm matches →
        // the chain's drag ×0.99 + burn-out −0.01, THEN the skeleton tail
        // *= 0.92 with the fadeIn-gated −0.04.
        let d2 = pool.slot(2);
        assert_eq!(d2.velocity, Vec2::new(2.0 * 0.99 * 0.92, 1.0 * 0.92));
        assert_eq!(d2.scale, 1.0 - 0.01 - 0.04);
    }

    #[test]
    fn w4_d50_the_child_spawn_drains_through_the_real_allocator() {
        let mut pool = DustPool::new();
        let mut rng = UnifiedRandom::new(42);
        let ctx = UpdateCtx {
            max_dust_to_draw: 6000,
            screen_position: Vec2::ZERO,
            screen_height: 10000.0,
        };
        // A gravity 159 at scale 1: the Next(5) gate fires a child on most
        // seeds; drive several ticks and confirm a noGravity 159 child lands.
        {
            let d = pool.slot_mut(0);
            d.active = true;
            d.dust_type = 159;
            d.no_gravity = false;
            d.fade_in = 0.0;
            d.scale = 1.0;
            d.position = Vec2::new(100.0, 100.0);
            d.velocity = Vec2::new(0.0, 0.0);
        }
        let mut saw_child = false;
        for _ in 0..40 {
            tick_physics(&mut pool, &mut rng, &ctx);
            // The FIRST tick that shows a 159 noGravity child is the tick it
            // was spawned on (the drain writes the record right after the
            // pass), so its scale/position are the un-mutated allocator write.
            let mut fresh = None;
            for i in 1..crate::particles::DUST_SENTINEL {
                let d = pool.slot(i);
                if d.active && d.dust_type == 159 && d.no_gravity {
                    fresh = Some((d.scale, d.position));
                    break;
                }
            }
            if let Some((scale, position)) = fresh {
                saw_child = true;
                // The drain writes `child.scale = s.scale`; the parent's
                // post-arm scale is 1.0 + 0.005 and the 159 arm folds `* 2.5`
                // (`Dust.cs:1160-1162`).
                assert!(
                    (scale - (1.0 + 0.005) * 2.5).abs() < 1e-5,
                    "the *2.5 scale fold, got {scale}"
                );
                assert_eq!(
                    position,
                    Vec2::new(104.0, 104.0),
                    "the NewDust offset: pos + 4 (w/h 4 clamp up to 5, Next(1) = 0)"
                );
                break;
            }
            // Keep slot 0 alive for the next tick.
            let d = pool.slot_mut(0);
            d.active = true;
            d.scale = 1.0;
            d.fade_in = 0.0;
        }
        assert!(saw_child, "a 159 gravity child spawned and drained noGravity");
    }

    /// C1069 — Dust 235's homing radius reads XNA `Vector2.Length`
    /// (`Dust.cs:2167`): `(float)Math.Sqrt(X*X + Y*Y)` in double, not glam's
    /// f32 `Vec2::length`.
    #[test]
    fn a5_c1069_type_235_radius_uses_xna_double_sqrt_length() {
        let samples = [
            Vec2::new(-177.379_455_566_406_25, -166.051_208_496_093_75),
            Vec2::new(80.0, 0.0),
            Vec2::new(3.0, 4.0),
            Vec2::new(-12.5, 7.25),
        ];
        for v in samples {
            let expected = ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
            assert_eq!(xna_length(v).to_bits(), expected.to_bits(), "v={v:?}");
        }
    }

    /// C1070 — XNA `Vector2.Normalize` (`Dust.cs:2173`) is reciprocal multiply
    /// by `1f / (float)Math.Sqrt(X*X + Y*Y)`, not component division.
    #[test]
    fn a5_c1070_xna_normalize_uses_reciprocal_multiply() {
        let v = Vec2::new(-177.379_455_566_406_25, -166.051_208_496_093_75);
        let len = xna_length(v);
        let inv = 1.0 / len;
        let expected = Vec2::new(v.x * inv, v.y * inv);
        let got = xna_normalize(v);
        assert_eq!(got.x.to_bits(), expected.x.to_bits());
        assert_eq!(got.y.to_bits(), expected.y.to_bits());
        // Pin the vector where component division differs by 1 ulp in Y.
        assert_eq!(got.y.to_bits(), 0xbf2e_f403_u32);
        // Zero passes through without a guard (NaN), matching XNA.
        assert!(xna_normalize(Vec2::ZERO).x.is_nan());
    }
}