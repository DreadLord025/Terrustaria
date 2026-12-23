//! `Main.snowing()` — the ambient snowfall (`Main.cs:13297-13385`, called
//! from `Main.Update` at `:17513`, right before `Sandstorm.EmitDust` at
//! `:17522`). W4-d130: this replaces the rain rig's biome-gated flake
//! approximation — vanilla snow is NOT a rain mode: it spawns `Dust` type 76
//! into the shared `Main.dust` pool wherever the scene metrics count snow
//! tiles at the surface, storm or no storm.
//!
//! Port notes:
//! * the RNG is the bare-`Main.rand` stand-in, `NamedRngs::global()` (g11
//!   research/83-addendum F1, adjudicated W4-d130): `:17513` sits in
//!   `Main.Update` BEFORE `DoUpdateInWorld` (`:17555`; the `SwapRandom`
//!   wrapper at `:18012`) — every swap scope in the game is nested inside
//!   that block, so no swap is live at the call and `RandomSwap.Dispose`
//!   (`Main.cs:117-120`) has restored the bare instance seeded at
//!   `Initialize` (`:6746`). The
//!   earlier private splitmix (the WEATHER-2 per-consumer convention) was
//!   WRONG for this site — snowing's draws must interleave with the global
//!   stream's other pre-swap consumers (the ambience scheduler, the
//!   chest-eat cues). The pool's `NewDust` rolls ride the same
//!   `UnifiedRandom` (`DustRng`);
//! * `Main.Camera.ScaledSize`/`ScaledPosition` are the world-space view
//!   (`screen / zoom`, the view's top-left) — the same fold the scene scan
//!   uses (`scene_scan.rs`'s `visual_area`);
//! * `Main.maxScreenW` is the HiDef 4096 (`Main.cs:3922` — the port runs
//!   HiDef, `app/frame/draw.rs`; g11 `13a1c48e`'s pin, folded). The earlier
//!   Reach-1920 pin (`:66715`/`:3715`) retired with the g11 census —
//!   `sand.rs`'s 1920 emit-budget pin stays its own recorded deviation;
//! * `NPC.IsADeerclopsNearScreen()` (`NPC.cs:44534-44537`) folds to the
//!   active-Deerclops scan (`npcsFoundForCheckActive[668]` — the per-frame
//!   found-active table, `NPC.cs:7229-7239`);
//! * `Main.snowDust` (`Main.cs:702`) is reset per `UpdateDust` head
//!   (`Dust.cs:436`) and incremented per live type-76 slot (`Dust.cs:1822`);
//!   the shared tick's arm maintains [`SnowDust`], the spawn budget reads it
//!   (`Main.cs:13326`);
//! * the flakes' AI is the type-76 arm of `Dust.UpdateDust`
//!   (`Dust.cs:1820-1838`) plus the shared standalone tails (the `!= 304`
//!   velocity drag `:2146-2149`, the rotation `:2154-2157`, the fadeIn ramp
//!   `:2158-2205`); the draw is `Main.DrawDust`'s generic path
//!   (`Main.cs:40005-40085`) with the 8×8 frame at `(4,4)` origin.

use glam::Vec2;
use tr_core::particles::{Color, DUST_SENTINEL, DustPool};
use tr_render::sprite::SpriteRenderer;

use crate::assets;
use crate::rain::light_at;
use tr_core::lighting::LightMap;

/// `Main.DrawDust`'s generic path (`Main.cs:39881-40095`) over the pool's
/// type-76 slots: the ±1000/±1050 cull rect + else-kill
/// (`:39881`/`:39896`/`:40087-40090` — g67b `2c452eddb`'s fix applies to
/// EVERY DrawDust type, 76 included; the geometry helpers live in
/// `crate::rain`), the `maxDustToDraw` loop bound (`:39885`; 6000 scaled by
/// gfx quality to 1000 at `:17341-17348`, passed by the callers as the live
/// `gfx_quality.max_dust_to_draw` — c21310/c21311), the light
/// sampled at `(pos + 4) / 16` (`:40005`), the `GetAlpha` default formula
/// (76 has no per-type arm — the light itself at alpha 0), the 8×8 frame at
/// `(4,4)` origin with `GetVisualRotation`/`GetVisualScale` (`:40012`), and
/// the full-dark byte test AFTER the draw (`:40082-40085`).
/// The `GetColor` overlay never fires (the spawn colour is default-black).
pub(crate) fn draw_capped(
    pool: &mut DustPool,
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    light: &LightMap,
    brightness: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    max_dust_to_draw: i32,
) {
    let to_screen = |p: Vec2| {
        [
            (p.x - camera.x) * zoom + screen.x * 0.5,
            (p.y - camera.y) * zoom + screen.y * 0.5,
        ]
    };
    // `Main.cs:39881`: the cull rect off `Main.screenPosition` — the UNSCALED
    // view top-left (`Camera.cs:8-10`, `Main.cs:64280`: `Center - UnscaledSize *
    // 0.5f`), so the box is the same world rect at every zoom (a20-s19-2).
    let cull = cull_rect(camera, screen);
    for i in 0..loop_limit(max_dust_to_draw) {
        if !pool.slot(i).active || pool.slot(i).dust_type != 76 {
            continue;
        }
        let d = *pool.slot(i);
        // `:39896` + `:40087-40090`: outside the rect → deactivate, no draw.
        if !crate::rain::dust_in_cull_rect(d.position, cull) {
            pool.slot_mut(i).active = false;
            continue;
        }
        // `:40005`: the light at `(int)(pos + 4.0) / 16` per axis.
        // `Lighting.GetColor` quantises each channel to a byte:
        // `(int)(color * (GlobalBrightness * 255))`, clamped to 255
        // (`Lighting.cs:224-240`); the tint is that colour after
        // `dust.GetAlpha` (`:40006`).
        let raw = light_at(light, d.position + Vec2::splat(4.0));
        let num = brightness * 255.0;
        let byte = |v: f32| ((v * num) as i32).min(255).max(0) as u8;
        let new_color = Color::new(byte(raw[0]), byte(raw[1]), byte(raw[2]), 255);
        let tint = tr_core::dust_table::get_alpha(&d, new_color);
        // The 76 sheet cell (`Dust.cs:181-195`): x = 760, y = 10*row, 8×8.
        let Some(uv) = lookups.dust_uv(d.frame_x, d.frame_y, d.frame_w as u32, d.frame_h as u32)
        else {
            continue;
        };
        let scale = tr_core::dust_table::get_visual_scale(&d);
        let size = 8.0 * scale * zoom;
        // The `(4,4)` origin: the renderer rotates about the top-left, so
        // the draw position shifts by the rotated origin offset.
        let rot = tr_core::dust_table::get_visual_rotation(&d);
        let (sn, cs) = rot.sin_cos();
        let ox = 4.0 * scale * zoom;
        let origin = [ox * cs - ox * sn, ox * sn + ox * cs];
        let p = to_screen(d.position);
        r.push_fx_sprite_rot(
            [p[0] - origin[0], p[1] - origin[1]],
            [size, size],
            uv,
            [
                tint.r as f32 / 255.0,
                tint.g as f32 / 255.0,
                tint.b as f32 / 255.0,
                tint.a as f32 / 255.0,
            ],
            rot,
        );
        // `:39015-39018`: the black test runs AFTER the draw, so a
        // full-dark flake paints one frame and then dies. XNA's Black is
        // `(0, 0, 0, 255)` (packed 0xFF000000), i.e. every quantised
        // channel zero and alpha full.
        if tint == Color::new(0, 0, 0, 255) {
            pool.slot_mut(i).active = false;
        }
    }
}

/// `Main.cs:39885`: the loop bound `Main.maxDustToDraw` clamped to the pool
/// sentinel (the C# loops `i < maxDustToDraw`, `:17341-17348`).
fn loop_limit(max_dust_to_draw: i32) -> usize {
    (max_dust_to_draw.max(0) as usize).min(DUST_SENTINEL)
}

/// The `Main.cs:39881` cull rect for this pass: the ±1000/±1050 box off the
/// UNSCALED view top-left. `Camera.cs:8-10` / `Main.cs:64280`
/// (`PlayerFocusedScreenPosition = … - Camera.UnscaledSize * 0.5f`) put that
/// top-left at `camera - screen * 0.5` at every zoom, so the box is the same
/// world rect whether the view is at zoom 1 or 2 — the earlier
/// `camera - screen * 0.5 / zoom` argument drifted with zoom (a20-s19-2).
fn cull_rect(camera: Vec2, screen: Vec2) -> (i32, i32, i32, i32) {
    crate::rain::splash_cull_rect(camera - screen * 0.5, screen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minecart::live_type;
    use tr_core::tile::FLAG_ACTIVE;

    const SCREEN: Vec2 = Vec2::new(1600.0, 900.0);
    const CAMERA: Vec2 = Vec2::new(100.0 * 16.0, 95.0 * 16.0);

    /// A flat snow world: rows 95+ snow (147) on dirt, no walls.
    fn snow_world() -> World {
        // 200x200: `solid_collision` clamps its bottom scan to `height - 40`
        // (`Collision.cs:2700-2734`), so the 95-row ground needs a world tall
        // enough for the row to sit inside the scanned band.
        let mut w = World::new("snow".into(), 200, 200);
        for x in 0..200 {
            for y in 95..200 {
                let i = w.index(x, y);
                w.tiles[i].kind = 147;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w
    }

    fn metrics(count: i32, surface: bool) -> SceneMetrics {
        let mut m = SceneMetrics::new();
        m.snow_tile_count = count;
        m.surface_atmospherics = surface;
        m
    }

    fn inputs() -> SnowInputs {
        SnowInputs {
            game_paused: false,
            scaled_position: CAMERA - SCREEN * 0.5,
            scaled_size: SCREEN,
            cloud_alpha: 0.0,
            raining: false,
            wind_speed_current: 0.0,
            player_vy: 0.0,
            gfx_quality: 1.0,
            deerclops_near: false,
            remix_world: false,
        }
    }

    fn ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: CAMERA - SCREEN * 0.5,
            screen_size: SCREEN,
            max_dust_to_draw: 6000,
        }
    }

    #[test]
    fn the_gates_need_snow_tiles_at_the_surface_and_no_remix() {
        // `Main.cs:13299-13308`: the four early returns — remix, then the
        // `gamePaused || SnowTileCount <= 0 || !SurfaceAtmospherics` triple
        // (the pause disjunct is g11's env field, folded in-body). F7
        // re-pin (g11 `w4_g11_snowing_gates_before_any_draw`): every gate
        // draws NOTHING on the global stream.
        let w = snow_world();
        let mut rng = UnifiedRandom::new(7);
        let mut pool = DustPool::new();
        let mut i = inputs();
        snowing(&metrics(0, true), &i, 0, &mut rng, &ctx(), &w, &mut pool);
        assert_eq!(live_type(&pool, 76), 0, "no snow tiles");
        snowing(&metrics(3000, false), &i, 0, &mut rng, &ctx(), &w, &mut pool);
        assert_eq!(live_type(&pool, 76), 0, "below the surface");
        i.remix_world = true;
        snowing(&metrics(3000, true), &i, 0, &mut rng, &ctx(), &w, &mut pool);
        assert_eq!(live_type(&pool, 76), 0, "the remix world");
        i.remix_world = false;
        i.game_paused = true;
        snowing(&metrics(3000, true), &i, 0, &mut rng, &ctx(), &w, &mut pool);
        assert_eq!(live_type(&pool, 76), 0, "the pause gate");
        assert_eq!(rng, UnifiedRandom::new(7), "the gates precede any draw");
    }

    #[test]
    fn the_intensity_power_tracks_the_cloud_alpha() {
        // `Main.cs:13309-13311`: `pow(count/6000, 4 - 3*cloudAlpha)` — at count
        // 3000 the dry intensity is 0.5^4 = 0.0625, a full storm 0.5^1 = 0.5.
        // The attempt count (`:13315`) climbs 1 → 51 with the same alpha.
        let w = snow_world();
        let m = metrics(3000, true);
        let mut dry = UnifiedRandom::new(11);
        let mut dry_pool = DustPool::new();
        let mut i = inputs();
        for _ in 0..600 {
            snowing(&m, &i, 0, &mut dry, &ctx(), &w, &mut dry_pool);
        }
        let mut storm = UnifiedRandom::new(11);
        let mut storm_pool = DustPool::new();
        i.cloud_alpha = 1.0;
        i.raining = true;
        for _ in 0..600 {
            snowing(&m, &i, 0, &mut storm, &ctx(), &w, &mut storm_pool);
        }
        let dry_n = live_type(&dry_pool, 76);
        let storm_n = live_type(&storm_pool, 76);
        assert!(dry_n > 0, "the dry snowfall still flakes");
        assert!(
            storm_n > dry_n * 4,
            "the storm flakes far denser: dry {dry_n}, storm {storm_n}"
        );
    }

    #[test]
    fn the_budget_gate_breaks_the_loop() {
        // `Main.cs:13326`: at quality 1 the budget is num2 * 1.1; the dry
        // 1600-px num2 at the HiDef maxScreenW 4096 is
        // `(int)(500*1600/4096) = 195` → 214.5. A snowDust already at 215
        // spawns NOTHING (the break, not a skip).
        let w = snow_world();
        let m = metrics(6000, true); // intensity 1: every attempt passes
        let mut s = UnifiedRandom::new(13);
        let mut pool = DustPool::new();
        let i = inputs();
        snowing(&m, &i, 215, &mut s, &ctx(), &w, &mut pool);
        assert_eq!(live_type(&pool, 76), 0, "the budget break");
        assert_eq!(s, UnifiedRandom::new(13), "the break precedes any draw");
        // One under the budget the loop runs (and the pool fills).
        for _ in 0..30 {
            snowing(&m, &i, 214, &mut s, &ctx(), &w, &mut pool);
        }
        assert!(live_type(&pool, 76) > 0);
        // The gfxQuality scale: at 0.5 the budget is 195*0.75 + 19.5 = 165.75.
        let mut q = UnifiedRandom::new(13);
        let mut q_pool = DustPool::new();
        let mut qi = inputs();
        qi.gfx_quality = 0.5;
        snowing(&m, &qi, 166, &mut q, &ctx(), &w, &mut q_pool);
        assert_eq!(live_type(&q_pool, 76), 0, "the quality-scaled budget");
        assert_eq!(q, UnifiedRandom::new(13), "the quality break draws nothing");
    }

    #[test]
    fn the_deerclops_fades_the_intensity_and_budget() {
        // `Main.cs:13316-13321`: num /= 20, num2 /= 3 — at count 6000 the
        // dry intensity 1 → 0.05 and the budget 214.5 → 65*1.1 = 71.5.
        // The per-flake scale also drops 0.5 (`:13373-13376`).
        let w = snow_world();
        let m = metrics(6000, true);
        let mut near = UnifiedRandom::new(17);
        let mut near_pool = DustPool::new();
        let mut i = inputs();
        i.deerclops_near = true;
        for _ in 0..600 {
            snowing(&m, &i, 0, &mut near, &ctx(), &w, &mut near_pool);
        }
        let mut far = UnifiedRandom::new(17);
        let mut far_pool = DustPool::new();
        i.deerclops_near = false;
        for _ in 0..600 {
            snowing(&m, &i, 0, &mut far, &ctx(), &w, &mut far_pool);
        }
        let near_n = live_type(&near_pool, 76);
        let far_n = live_type(&far_pool, 76);
        assert!(near_n > 0);
        assert!(
            near_n * 5 < far_n,
            "the /20 intensity thins the snowfall: near {near_n}, far {far_n}"
        );
        // The scale fade: every near flake's spawn scale lost 0.5.
        for d in &near_pool.slots()[..DUST_SENTINEL] {
            if d.active && d.dust_type == 76 {
                assert!(d.scale < 1.0, "the -0.5 fade: {}", d.scale);
            }
        }
    }

    #[test]
    fn the_velocity_recipes_branch_on_raining() {
        // `Main.cs:13361-13369`: dry = wind + Next(-10,10)*0.1 + wind*15;
        // storm = sqrt(|wind|)*sign(wind)*(alpha+0.5)*10 + NextFloat()*0.2
        // - 0.1, and the fall halves. At wind 0.4, alpha 0: dry vx starts
        // 0.4 + jitter + 6.0; storm vx starts 0.632*0.5*10 = 3.162 + jitter.
        let w = snow_world();
        let m = metrics(6000, true);
        let mut i = inputs();
        i.wind_speed_current = 0.4;
        let mut dry = UnifiedRandom::new(19);
        let mut dry_pool = DustPool::new();
        for _ in 0..30 {
            snowing(&m, &i, 0, &mut dry, &ctx(), &w, &mut dry_pool);
        }
        i.raining = true;
        let mut storm = UnifiedRandom::new(19);
        let mut storm_pool = DustPool::new();
        for _ in 0..30 {
            snowing(&m, &i, 0, &mut storm, &ctx(), &w, &mut storm_pool);
        }
        let dry_d = dry_pool
            .slots()
            .iter()
            .find(|d| d.active && d.dust_type == 76)
            .expect("a dry flake");
        let storm_d = storm_pool
            .slots()
            .iter()
            .find(|d| d.active && d.dust_type == 76)
            .expect("a storm flake");
        // The final `*= 1 + alpha*0.5` is 1 at alpha 0 — the recipes hold.
        assert!(
            (dry_d.velocity.x - (0.4 + 6.0)).abs() <= 1.0,
            "dry vx {}",
            dry_d.velocity.x
        );
        let want = (0.4_f64).sqrt() as f32 * 0.5 * 10.0;
        assert!(
            (storm_d.velocity.x - want).abs() <= 0.1,
            "storm vx {} vs {}",
            storm_d.velocity.x,
            want
        );
        // The fall: dry vy = (3 + Next(30)*0.1) * scale; storm halves it.
        assert!(dry_d.velocity.y >= 3.0 * dry_d.scale - 1e-4);
        assert!(storm_d.velocity.y <= (3.0 + 2.9) * storm_d.scale * 0.5 + 1e-4);
    }

    #[test]
    fn the_spawn_is_deterministic_per_seed() {
        let w = snow_world();
        let m = metrics(4000, true);
        let i = inputs();
        let play = || {
            let mut s = UnifiedRandom::new(23);
            let mut pool = DustPool::new();
            for _ in 0..30 {
                snowing(&m, &i, 0, &mut s, &ctx(), &w, &mut pool);
            }
            pool.slots()[..DUST_SENTINEL]
                .iter()
                .filter(|d| d.active && d.dust_type == 76)
                .map(|d| (d.position, d.velocity, d.scale, d.frame_y))
                .collect::<Vec<_>>()
        };
        assert_eq!(play(), play());
    }

    #[test]
    fn the_76_arm_counts_grows_and_dampens() {
        // `Dust.cs:1820-1838`: the counter++, the +0.009 growth, the
        // player-fall lerp/push and the solid-box dampen.
        let w = snow_world();
        let mut d = Dust {
            active: true,
            dust_type: 76,
            scale: 1.0,
            velocity: Vec2::new(1.0, 2.0),
            position: Vec2::new(100.0 * 16.0, 50.0 * 16.0), // open air
            ..Dust::default()
        };
        let mut count = 0;
        type_76_arm(&mut d, 0.0, &w, &mut count);
        assert_eq!(count, 1);
        assert!((d.scale - 1.009).abs() < 1e-6);
        assert_eq!(d.velocity, Vec2::new(1.0, 2.0), "no fall, no dampen");
        // A falling player: vy 2 < 8 lerps up 0.04 and pushes y by 8*0.2.
        let y0 = d.position.y;
        type_76_arm(&mut d, 8.0, &w, &mut count);
        assert_eq!(count, 2);
        assert!((d.velocity.y - (2.0 + 6.0 * 0.04)).abs() < 1e-5);
        assert!((d.position.y - (y0 + 1.6)).abs() < 1e-4);
        // Over solid ground (row 95+): the 10×10 box hits, scale *0.9,
        // velocity *0.25.
        d.position = Vec2::new(100.0 * 16.0, 95.0 * 16.0);
        let s0 = d.scale;
        let v0 = d.velocity;
        type_76_arm(&mut d, 0.0, &w, &mut count);
        assert!((d.scale - (s0 + 0.009) * 0.9).abs() < 1e-5);
        assert_eq!(d.velocity, v0 * 0.25);
        // The tails: the second chain's drag (:2073), the rotation rebuild
        // from the DRAGGED velocity (:2081) and the -0.01 fade (:2127).
        let vx = d.velocity.x * 0.99;
        let r0 = d.rotation;
        let s1 = d.scale;
        type_76_tails(&mut d);
        assert!((d.velocity.x - vx).abs() < 1e-6);
        assert!((d.rotation - (r0 + vx * 0.5)).abs() < 1e-6);
        assert!((d.scale - (s1 - 0.01)).abs() < 1e-6);
    }

    #[test]
    fn the_spawn_recipe_matches_the_csharp_order() {
        // One pinned spawn: intensity 1 (count 6000, alpha 0) — every
        // attempt passes the NextFloat gate, so the first attempt's roll
        // order is x window, y window, the two edge Next(5)s, NewDust's
        // default block, then the recipe's Next(30) fall + Next(-10,10)
        // drift. The recipe invariants hold on every live flake.
        let w = snow_world();
        let m = metrics(6000, true);
        let i = inputs();
        let mut s = UnifiedRandom::new(29);
        let mut pool = DustPool::new();
        for _ in 0..30 {
            snowing(&m, &i, 0, &mut s, &ctx(), &w, &mut pool);
        }
        let n = live_type(&pool, 76);
        assert!(n > 0, "the pinned spawn flakes");
        for d in &pool.slots()[..DUST_SENTINEL] {
            if d.active && d.dust_type == 76 {
                assert_eq!(d.frame_x, 760, "10*76");
                assert!((0..=20).contains(&d.frame_y), "10*Next(3)");
                assert_eq!(d.alpha, 0);
                assert!(!d.no_gravity);
                // The dry recipe at wind 0: vx = Next(-10,10)*0.1, the f32
                // product ∈ [-1, 0.90000004] (the +9 edge is the C# f32 value).
                assert!(
                    (-1.0000001..=0.9000001).contains(&d.velocity.x),
                    "vx {}",
                    d.velocity.x
                );
                // vy = (3 + Next(30)*0.1) * scale ∈ [3,5.9]*scale.
                assert!(d.velocity.y >= 3.0 * d.scale - 1e-4);
                assert!(d.velocity.y <= 5.9 * d.scale + 1e-4);
            }
        }
    }

    // --- F7: the g11 draw-sequence mirrors, re-pinned to the global
    // `UnifiedRandom` stream (research/83-addendum; the `Snow` splitmix
    // retired). The rig mirrors g11's `snow_rig`: a big open world, the view
    // parked far inside it, the stream pinned to the seed.

    /// The g11 snow rig's inputs: view (4096,4096)-(5376,4816) inside a
    /// 512×512 all-air world, full snow count, gfx 0, player falling 5.
    fn g11_env() -> SnowInputs {
        SnowInputs {
            game_paused: false,
            scaled_position: Vec2::new(4096.0, 4096.0),
            scaled_size: Vec2::new(1280.0, 720.0),
            cloud_alpha: 0.0,
            raining: false,
            wind_speed_current: 0.3,
            player_vy: 5.0,
            gfx_quality: 0.0,
            deerclops_near: false,
            remix_world: false,
        }
    }

    fn g11_world() -> World {
        let w = World::new("snow".into(), 512, 512);
        w
    }

    fn g11_ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::new(4096.0, 4096.0),
            screen_size: Vec2::new(1280.0, 720.0),
            max_dust_to_draw: 6000,
        }
    }

    /// The six `NewDust` default-block draws (`Dust.cs:160-197`) for the
    /// 10×10 box — type 76 rolls no per-type tweak draw.
    fn default_block(rng: &mut UnifiedRandom, pos: Vec2) -> (Vec2, Vec2, f32) {
        let px = pos.x + rng.next_max(10 - 4) as f32 + 4.0;
        let py = pos.y + rng.next_max(10 - 4) as f32 + 4.0;
        let vx = rng.next_range(-20, 21) as f32 * 0.1;
        let vy = rng.next_range(-20, 21) as f32 * 0.1;
        let _ = rng.next_max(3); // frame row
        let scale = 1.0 + rng.next_range(-20, 21) as f32 * 0.01;
        (Vec2::new(px, py), Vec2::new(vx, vy), scale)
    }

    /// The `NewDust` off-screen cull (`Dust.cs:98-108`) for the g11 rig:
    /// screen_position (4096,4096), screen 1280×720, dCount 0 → margin 400,
    /// rect (3696,3696,2080,1520); XNA `Intersects` is strict `<`.
    fn snow_cull_passes(x: i32, y: i32) -> bool {
        3696 < x + 10 && x < 3696 + 2080 && 3696 < y + 10 && y < 3696 + 1520
    }

    /// F7 mirror 1 (g11 `w4_g11_snowing_mirrors_the_dry_arm_draw_sequence`):
    /// cloudAlpha 0 → ONE attempt, full snow count → the NextFloat gate
    /// always passes; the mirror walks every draw in C# order on the global
    /// stream and pins position/velocity/scale — including the `wind*15`
    /// dry tail. A culled spawn draws NO internals but the post-writes
    /// still roll onto the sentinel.
    #[test]
    fn w4_g11_snowing_mirrors_the_dry_arm_draw_sequence() {
        let w = g11_world();
        let m = metrics(6000, true);
        let i = g11_env();
        let mut pool = DustPool::new();
        let mut global = UnifiedRandom::new(0x5EED);
        snowing(&m, &i, 0, &mut global, &g11_ctx(), &w, &mut pool);
        let mut rng = UnifiedRandom::new(0x5EED);
        let _ = rng.next_float(); // the spawn gate (`:13330`)
        let mut num4 = rng.next_max(1280 + 1500) - 750;
        let mut num5 = 4096 - rng.next_max(50);
        num5 -= 5; // player_vy > 0 (`:13336-13339`)
        if rng.next_max(5) == 0 {
            num4 = rng.next_max(500) - 500;
        } else if rng.next_max(5) == 0 {
            num4 = rng.next_max(500) + 1280;
        }
        if num4 < 0 || num4 as f32 > 1280.0 {
            num5 += rng.next_max((720.0f64 * 0.8) as i32) + (720.0f64 * 0.1) as i32;
        }
        num4 += 4096;
        let passes = snow_cull_passes(num4, num5);
        let mut v = Vec2::ZERO;
        let mut s = 0.0;
        if passes {
            let (p, vel, scale) = default_block(&mut rng, Vec2::new(num4 as f32, num5 as f32));
            let d = pool.slot(0);
            assert!(d.active);
            assert_eq!(d.dust_type, 76);
            assert_eq!(d.position, p);
            v = vel;
            s = scale;
        } else {
            assert_eq!(live_type(&pool, 76), 0, "the cull refuses the spawn");
        }
        // `:13358-13360`: scale += 0 (cloudAlpha 0), the vy re-roll.
        v.y = 3.0 + rng.next_max(30) as f32 * 0.1;
        v.y *= s;
        // `:13363-13364`: the dry wind arm.
        v.x = 0.3 + rng.next_range(-10, 10) as f32 * 0.1;
        v.x += 0.3 * 15.0;
        // `:13371-13377`: the shared tail at cloudAlpha 0.
        v.y *= 1.0;
        if passes {
            let d = pool.slot(0);
            assert_eq!(d.velocity, v);
            assert_eq!(d.scale, s);
        } else {
            // The sentinel took the writes; its scale is the pool default
            // (0), so only the scale-independent x write is pinned.
            assert_eq!(pool.slot(DUST_SENTINEL).velocity.x, v.x);
        }
        assert_eq!(global, rng, "the whole sequence rides the global stream");
    }

    /// F7 mirror 2 (g11 `…_the_storm_arm_with_deerclops`): the sqrt/sign
    /// wind formula (negative wind → negative carry), the vy ×0.5, the
    /// cloudAlpha double scale bump + the ×(1+0.3a)/×(1+0.5a) tails, and
    /// the Deerclops −0.5 scale cut. cloudAlpha 0.5 → num3 = 26 attempts;
    /// the mirror walks them with the FROZEN counter input (F4 — the
    /// budget reads the call's snapshot, so the mirror's local spawned
    /// count only tracks the pool slots, not the gate). The 0.05 gate is
    /// seed-swept to guarantee at least one spawn.
    #[test]
    fn w4_g11_snowing_mirrors_the_storm_arm_with_deerclops() {
        let mut any_spawn = false;
        for seed in [99i32, 7, 0x5EED, 12345] {
            let w = g11_world();
            let m = metrics(6000, true);
            let mut i = g11_env();
            i.cloud_alpha = 0.5;
            i.raining = true;
            i.wind_speed_current = -0.4;
            i.deerclops_near = true;
            let mut pool = DustPool::new();
            let mut global = UnifiedRandom::new(seed);
            // F4: the counter is frozen per call — the budget never breaks
            // in this rig (cap 104*0.6 = 62.4 > 26 attempts).
            snowing(&m, &i, 0, &mut global, &g11_ctx(), &w, &mut pool);
            let mut rng = UnifiedRandom::new(seed);
            // num = 1/20 = 0.05; num2 = (int)(156*2)/3 = 104.
            let num = 1.0f32 / 20.0;
            let mut spawned = 0usize;
            let mut attempt = 0;
            while (attempt as f32) < 1.0 + 50.0 * 0.5 {
                attempt += 1;
                if !(rng.next_float() < num) {
                    continue;
                }
                let mut num4 = rng.next_max(1280 + 1500) - 750;
                let mut num5 = 4096 - rng.next_max(50) - 5;
                if rng.next_max(5) == 0 {
                    num4 = rng.next_max(500) - 500;
                } else if rng.next_max(5) == 0 {
                    num4 = rng.next_max(500) + 1280;
                }
                if num4 < 0 || num4 as f32 > 1280.0 {
                    num5 += rng.next_max((720.0f64 * 0.8) as i32) + (720.0f64 * 0.1) as i32;
                }
                num4 += 4096;
                let mut v = Vec2::ZERO;
                let mut s = 0.0;
                let in_view = snow_cull_passes(num4, num5);
                if in_view {
                    let (p, vel, scale) =
                        default_block(&mut rng, Vec2::new(num4 as f32, num5 as f32));
                    let d = pool.slot(spawned);
                    assert!(d.active);
                    assert_eq!(d.dust_type, 76);
                    assert_eq!(d.position, p);
                    v = vel;
                    s = scale;
                    spawned += 1;
                }
                s += 0.5 * 0.2;
                v.y = 3.0 + rng.next_max(30) as f32 * 0.1;
                v.y *= s;
                v.x = (0.4f64.sqrt() as f32) * -1.0 * (0.5 + 0.5) * 10.0
                    + rng.next_float() * 0.2
                    - 0.1;
                v.y *= 0.5;
                v.y *= 1.0 + 0.3 * 0.5;
                s += 0.5 * 0.2;
                s -= 0.5; // the Deerclops cut
                v *= 1.0 + 0.5 * 0.5;
                if in_view {
                    let d = pool.slot(spawned - 1);
                    assert_eq!(d.velocity, v);
                    assert_eq!(d.scale, s);
                }
            }
            assert_eq!(live_type(&pool, 76), spawned);
            assert_eq!(global, rng, "the storm sequence rides the global stream");
            any_spawn |= spawned > 0;
        }
        assert!(any_spawn, "the seed sweep must pass the 0.05 gate");
    }

    /// F7 mirror 3 (g11 `…_breaks_on_the_live_76_budget`, re-pinned to the
    /// counter input per F4): with the Deerclops throttle at cloudAlpha 0,
    /// num2 = 156/3 = 52 → cap 52×0.5 + 52×0.1 = 31.2; a `snowDust` counter
    /// of 40 breaks before any draw. The 4096 HiDef pin (F2) is what makes
    /// the 1280-px fixture's num2 156.
    #[test]
    fn w4_g11_snowing_breaks_on_the_counter_budget() {
        let w = g11_world();
        let m = metrics(6000, true);
        let mut i = g11_env();
        i.deerclops_near = true; // num2 = 156/3 = 52 → cap 31.2
        let mut pool = DustPool::new();
        let mut global = UnifiedRandom::new(1);
        snowing(&m, &i, 40, &mut global, &g11_ctx(), &w, &mut pool);
        assert_eq!(live_type(&pool, 76), 0);
        assert_eq!(global, UnifiedRandom::new(1), "the budget break draws nothing");
    }

    /// a20-s19-2: the draw pass's cull rect starts at the UNSCALED view
    /// top-left — `Camera.cs:8-10`/`Main.cs:64280`
    /// (`PlayerFocusedScreenPosition = … - Camera.UnscaledSize * 0.5f`) — so
    /// it is the same box at every zoom and lands on the point the spawn path
    /// already uses (`ctx().screen_position`). The old
    /// `camera - screen * 0.5 / zoom` argument drifted with zoom and culled
    /// live flakes away from the view edge.
    #[test]
    fn the_draw_cull_uses_the_unscaled_view_top_left() {
        let cull = cull_rect(CAMERA, SCREEN);
        assert_eq!(
            cull,
            crate::rain::splash_cull_rect(ctx().screen_position, SCREEN),
            "the draw cull must start where the spawn cull does"
        );
        // The old `camera - screen * 0.5 / zoom` argument at zoom 2 starts at
        // `camera - screen/4` = 1200, while the true unscaled top-left is 800:
        // the whole box sits 400 px RIGHT of the C# one, so its left edge is
        // 400 px short. A dust 1500 px LEFT of the camera (x 100) is inside
        // the unscaled rect and outside that one.
        let zoom_two = crate::rain::splash_cull_rect(CAMERA - SCREEN * 0.5 / 2.0, SCREEN);
        let probe = Vec2::new(CAMERA.x - 1500.0, CAMERA.y);
        assert!(crate::rain::dust_in_cull_rect(probe, cull));
        assert!(!crate::rain::dust_in_cull_rect(probe, zoom_two));
    }

    /// a17-034: `Main.DrawDust` walks `i < Main.maxDustToDraw` (`Main.cs:39885`,
    /// 6000 scaled by gfx quality to 1000 at `:17341-17348`), like the sibling
    /// `sand::draw`/`dust_draw::draw` passes; the loop is capped by it.
    #[test]
    fn the_draw_loop_honours_max_dust_to_draw() {
        assert_eq!(loop_limit(1000), 1000);
        assert_eq!(loop_limit(6000), DUST_SENTINEL);
        assert_eq!(loop_limit(9000), DUST_SENTINEL);
        assert_eq!(loop_limit(-1), 0);
    }
}
