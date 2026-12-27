//! `Sandstorm.EmitDust`: the flying sand particles.
//!
//! The storm's most visible face: `Sandstorm.EmitDust`
//! (`GameContent/Events/Sandstorm.cs:141-249`, called from `Main.cs:17522`)
//! throws budgeted `Dust` type 268 specks across the screen, weighted by the
//! sand-family tile counts, and the per-tick `Dust.UpdateDust` AI
//! (`Dust.cs:1864-1893`) rides them on the wind with a sinusoidal fall.
//!
//! Port notes:
//! * the RNG is the shared bare-`Main.rand` stand-in, `app.rngs.global()`
//!   (`App::scene_scan` passes it, the `snow.rs` precedent): vanilla's
//!   `Sandstorm.EmitDust` rolls `Main.rand` (`Sandstorm.cs:141-249`, called
//!   from `Main.cs:17522` before every `SwapRandom` scope) and the pool's own
//!   `NewDust` rolls ride the same `UnifiedRandom` (`DustRng`);
//! * `Main.gfxQuality` is passed in live (`Main.cs:17056-17101`): the emit
//!   budget scales with `gfxQuality * 0.5 + 0.5` (`Sandstorm.cs:171`);
//! * the budget subtracts `Dust.SandStormCount` (`Sandstorm.cs:171`), the
//!   counter the shared tick maintains as `pool.sand_storm_count`;
//! * the sheet cell: the pool's per-100 frame shift maps type 268 into the
//!   shared `Dust` sheet's second band (`Dust.cs:177-182`: x = 10*268 - 2000,
//!   y = 60 + 10*rand(3)), which is the sheet the atlas already loads.

use glam::Vec2;
use tr_core::World;
use tr_core::particles::{Color, DUST_SENTINEL, DustPool, SpawnCtx};
use tr_core::scene::SceneMetrics;
use tr_render::sprite::SpriteRenderer;

use crate::assets;
use crate::rain::light_at;
use tr_core::lighting::LightMap;

/// `Main.maxScreenW` (`Main.cs:3706-3713`): `GraphicsProfile.HiDef` sets
/// 4096 (the PC default), so the spawn density normalises to 4096, matching
/// `snow.rs`'s constant. E3-6: the old 1920 doubled the budget on HiDef.
const MAX_SCREEN_W: f32 = 4096.0;

pub struct Sand {
    /// The colour sampler's own generator. `WeightedRandom<Color>` owns a
    /// private `UnifiedRandom` (`WeightedRandom.cs:17-20`), so vanilla's
    /// `Get()` draw never advances `Main.rand`; a second stream keeps that
    /// separation (and the module stream's length) while staying
    /// deterministic.
    color_rng: u64,
}

impl Sand {
    pub fn new(seed: u64) -> Self {
        Self {
            color_rng: (seed ^ 0xA076_1D64_78BD_642F).wrapping_mul(0xE703_7ED1_A0B4_28DB) | 1,
        }
    }

    fn next_u64_at(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A `NextDouble`-style roll in `[0, 1)` at double precision (53 bits),
    /// matching `WeightedRandom.Get`'s `double` maths (`WeightedRandom.cs:62`).
    fn rand01_at(state: &mut u64) -> f64 {
        (Self::next_u64_at(state) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// `Sandstorm.EmitDust` (`Sandstorm.cs:141-249`). `rng` is the bare
    /// `Main.rand` stream (`app.rngs.global()`, the C# `:17522` pre-swap
    /// call site); `severity` is
    /// `Sandstorm.Severity`; `show_visuals` is `ShowSandstormVisuals()`; `ctx`
    /// carries the `Main` statics the pool's spawn reads (`Main.screenPosition`
    /// world px and the UI `screenWidth/Height` — the C# passes the same
    /// screen rect to `NewDust`'s cull, `Dust.cs:97-101`); `pool` is the App's
    /// `Main.dust`. `metrics` is the stored `Main.SceneMetrics` (vanilla reads
    /// the last scan).
    pub fn emit_dust(
        &mut self,
        rng: &mut tr_core::UnifiedRandom,
        metrics: &SceneMetrics,
        severity: f32,
        show_visuals: bool,
        wind_speed_current: f32,
        gfx_quality: f32,
        ctx: &SpawnCtx,
        world: &World,
        pool: &mut DustPool,
    ) {
        // `:143-146`: a paused tick returns before computing anything (and
        // before any draw).
        if ctx.game_paused {
            return;
        }
        if !show_visuals {
            return;
        }
        // `:147-151`: the desert-sand gate.
        let desert_sand = metrics.desert_sand_tile_count;
        if desert_sand < 100 {
            return;
        }
        // `:152-156`: the tail of the C# gate — `Main.rand.Next(1)` is always 0,
        // so it never returns, but it still advances the generator
        // (`UnifiedRandom.cs:134-141`); keep the draw for stream fidelity.
        rng.next_max(1);
        // `:157-162`: the wind carries the sand; dead calm returns.
        let num = wind_speed_current.signum();
        let num2 = wind_speed_current.abs();
        if num2 < 0.01 {
            return;
        }
        let num3 = num * (0.9 + 0.1 * num2);
        // `:164-167`: the denser the sand, the bigger the clusters.
        let num4 = 2000.0 / desert_sand as f32;
        let num5 = (3.0 / num4).clamp(0.77, 1.0);
        let num6 = num4 as i32;
        // `:168-175`: the budget — `num7 = (int)(1000 * screenWidth /
        // maxScreenW)` (the C# truncates to int, E3-6), `gfxQuality` live,
        // and the C# line subtracts `Dust.SandStormCount` (`:171`), the
        // shared tick's counter (`pool.sand_storm_count`).
        let screen = ctx.screen_size;
        let num7 = (1000.0 * (screen.x / MAX_SCREEN_W)) as i32 as f32;
        let num8 = 20.0 * severity;
        let mut num9 = num7 * (gfx_quality * 0.5 + 0.5) + num7 * 0.1
            - pool.sand_storm_count as f32;
        if num9 <= 0.0 {
            return;
        }
        let num10 = screen.x + 1000.0;
        let num11 = screen.y;
        // `:178-182`: the four sand families' weighted colours (desert /
        // crimson / jungle / snow tile counts; `WeightedRandom` returns the
        // first entry on a zero total, transparent on fallthrough; weights are
        // C# `double`). XNA byte colours, as spawned.
        let weights: [(Color, f64); 4] = [
            (
                Color::new(200, 160, 20, 180),
                (metrics.tile_counts[53] + metrics.tile_counts[396] + metrics.tile_counts[397])
                    as f64,
            ),
            (
                Color::new(103, 98, 122, 180),
                (metrics.tile_counts[112] + metrics.tile_counts[400] + metrics.tile_counts[398])
                    as f64,
            ),
            (
                Color::new(135, 43, 34, 180),
                (metrics.tile_counts[234] + metrics.tile_counts[401] + metrics.tile_counts[399])
                    as f64,
            ),
            (
                Color::new(213, 196, 197, 180),
                (metrics.tile_counts[116] + metrics.tile_counts[403] + metrics.tile_counts[402])
                    as f64,
            ),
        ];
        let num12 = 0.2 + 0.15 * severity;
        let num13 = 0.5 + 0.2 * severity;
        // `:185-186`: the cluster shuffle odds.
        let max_value = (1.0 + 9.0 * ((num5 - 0.77) / 0.23000002)) as u32;
        // `Main.screenPosition` — the world px of the screen's top-left; the
        // spawn positions are pre-offset UI px, scaled into the world view.
        let screen_pos = ctx.screen_position;

        let mut attempts = 0;
        while (attempts as f32) < num8 {
            attempts += 1;
            // `:189-192`: the per-attempt gate (`Next(0)` rolls 0 — XNA).
            if rng.next_max((num6 / 4).max(0)) != 0 {
                continue;
            }
            let mut pos = Vec2::new(rng.next_float() * num10 - 500.0, rng.next_float() * -50.0);
            // `:193-205`: the screen-edge cases push spawns behind the
            // windward edge (both rolls always evaluate, C# `&&` order).
            if rng.next_max(3) == 0 && num == 1.0 {
                pos.x = rng.next_max(500) as f32 - 500.0;
            } else if rng.next_max(3) == 0 && num == -1.0 {
                pos.x = rng.next_max(500) as f32 + screen.x;
            }
            // `:202-205`: off-screen x spreads the y over the view.
            if pos.x < 0.0 || pos.x > screen.x {
                pos.y += rng.next_float() * num11 * 0.9;
            }
            // `:206`: `position += Main.screenPosition` — verbatim: the UI-px
            // spawn offsets meet the world-px view top-left directly (at
            // zoom 1 the two spaces coincide; the stand-in's `/ zoom` scaling
            // retires with the pool migration).
            let mut pos = screen_pos + pos;
            // `:207-212`: the wall gate — no sand behind walls; E3-11: the
            // C# `(int)position.X / 16` truncates toward zero (Rust's i32
            // division does too; the old `floor` differed below x=0) and
            // `WorldGen.InWorld(..., fluff: 10)` rejects the 10-tile border.
            let tx = (pos.x as i32) / 16;
            let ty = (pos.y as i32) / 16;
            if tx < 10 || ty < 10 || tx >= world.width - 10 || ty >= world.height - 10 {
                continue;
            }
            let Some(t) = world.tile(tx, ty) else {
                continue;
            };
            if t.wall != 0 {
                continue;
            }
            // The cluster shuffler (`:213-243`): each iteration spawns one
            // dust, then either stops or nudges the position and repeats.
            loop {
                // `:215`: `Dust.NewDust(position, 10, 10, 268)` — the pool's
                // verbatim spawn; its rolls (and the band rolls) ride the sand
                // stream. A refused slot still burns budget and feeds the
                // shuffle its velocity — the recipe below sets the properties
                // on the returned index blindly (`Main.dust[6000]`,
                // `Dust.cs:79`).
                let idx = pool.new_dust(
                    rng,
                    ctx,
                    world,
                    pos,
                    10,
                    10,
                    268,
                    0.0,
                    0.0,
                    0,
                    Color::default(),
                    1.0,
                );
                let slot = pool.slot_mut(idx);
                // `:216-218`: the y recipe — the rolled scale is consumed
                // (`dust.velocity.Y *= dust.scale`), then ×0.35.
                slot.velocity.y = 2.0 + rng.next_float() * 0.2;
                slot.velocity.y *= slot.scale;
                slot.velocity.y *= 0.35;
                // `:219-221`: the wind recipe and the spawn fadeIn (NewDust's
                // is 0, so this is `num13 * 0.2`).
                slot.velocity.x = num3 * 5.0 + rng.next_float() + num3 * num13 * 20.0;
                slot.fade_in += num13 * 0.2;
                // `:222-226`: the severity scaling, the weighted colour (the
                // sampler's `Get()` draws from its own generator, not this
                // stream — `WeightedRandom.cs:62`), and `dust.scale = 0.9f`
                // overwriting the pool's rolled scale.
                slot.velocity *= 1.0 + num12 * 0.5;
                slot.color = self.pick_weighted(&weights);
                slot.velocity *= 1.0 + num12;
                slot.velocity *= num5;
                slot.scale = 0.9;
                num9 -= 1.0;
                if num9 <= 0.0 {
                    return;
                }
                // `:232-242`: the shuffle — `RandomVector2(-10, 10)` plus the
                // velocity's mirror; the tile re-read discards.
                if rng.next_max(max_value as i32) != 0 {
                    pos += Vec2::new(rng.next_float() * 20.0 - 10.0, rng.next_float() * 20.0 - 10.0)
                        + slot.velocity * -1.1;
                } else {
                    break;
                }
            }
        }
    }

    /// `WeightedRandom<Color>`'s draw (`WeightedRandom.cs:56-73`): one
    /// `NextDouble` roll over the summed `double` weights, first entry on a
    /// zero total, `default(Color)` (transparent) on loop fallthrough.
    /// The roll comes from the sampler's private stream (`color_rng`), as the
    /// C# `WeightedRandom` ctor constructs its own `UnifiedRandom`
    /// (`WeightedRandom.cs:17-20`) — it does not touch the sand stream.
    fn pick_weighted(&mut self, weights: &[(Color, f64); 4]) -> Color {
        let total: f64 = weights.iter().map(|w| w.1).sum();
        let mut r = Self::rand01_at(&mut self.color_rng) * total;
        for w in weights {
            r -= w.1;
            // C# tests `num > element.Item2` (`WeightedRandom.cs:66`), so an
            // exact hit (`r == 0` after the subtract) returns the current
            // entry, not the next.
            if r <= 0.0 {
                return w.0;
            }
        }
        // C# `return default;` (`WeightedRandom.cs:73`): `default(Color)` is
        // `(0, 0, 0, 0)`, not the first sand colour.
        Color::default()
    }
}

// The former `type_268_arm` hand-dispatch RETIRED at the W4-d50 wiring
// (research/69 §4-6+8): its body WAS the chain's 268 arm
// (`tr_core::dust_physics::type_chain`, `Dust.cs:1864-1893` + the generic
// tails) — the shared tick (`minecart::tick`) now dispatches the whole chain,
// including the `SandStormCount++` (`:1866`) env delta, the `!noLight` push
// gate (`:1879`) and the `Collision.SolidCollision` probe the stand-in
// approximated. The `solid_at` box helper retired with it.

/// `Main.DrawDust`'s generic path (`Main.cs:39877-40095`) over the pool's
/// type-268 slots: the light-tinted base pass, then the `GetColor` overlay
/// with the weighted spawn colour (`Dust.cs:2716-2728`), skipped when the sum
/// stays dark. Full-dark dusts draw their (black) base quad, then die
/// (`Main.cs:40082-40085`).
pub fn draw(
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
    // `Main.cs:39885` walks `i < Main.maxDustToDraw` (6000 -> 1000 by gfx
    // quality, `:17341-17348`), never the whole pool.
    let limit = (max_dust_to_draw.max(0) as usize).min(DUST_SENTINEL);
    // `Main.cs:64357-64358`: `Main.screenPosition` is the truncated view
    // top-left, the origin of the `:39881` cull rect (A10-0067).
    let screen_pos = (camera - screen * 0.5).trunc();
    for i in 0..limit {
        draw_slot(pool, i, r, lookups, light, brightness, camera, zoom, screen, screen_pos);
    }
}

/// One slot of the type-268 pass (the `Main.DrawDust` loop body,
/// `Main.cs:39896-40090`): `draw.rs` calls this from the single slot-ordered
/// `DrawDust` walk so the sand shares the C# slot order with the other
/// families. Inactive / non-268 slots are a no-op.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_slot(
    pool: &mut DustPool,
    i: usize,
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    light: &LightMap,
    brightness: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    screen_pos: Vec2,
) {
    let to_screen = |p: Vec2| {
        [
            (p.x - camera.x) * zoom + screen.x * 0.5,
            (p.y - camera.y) * zoom + screen.y * 0.5,
        ]
    };
    // `Main.cs:39880-39881`: every DrawDust type shares the wide cull
    // rect and the else-kill (`:40087-40090`). The sand pass had skipped
    // both (PP5). The rect starts at `Main.screenPosition` — the integer
    // `(camera_center - screen * 0.5).trunc()` (`Main.cs:64357-64358`),
    // NOT the zoom-adjusted `draw_cam` (its residual lands 1 px low at
    // snapped zooms; A10-0067, the `snow.rs` c21314/c21315 precedent).
    let cull = cull_rect(screen_pos, screen);
    if !pool.slot(i).active || pool.slot(i).dust_type != 268 {
        return;
    }
    let pos = pool.slot(i).position;
    if !crate::rain::dust_in_cull_rect(pos, cull) {
        pool.slot_mut(i).active = false;
        return;
    }
        // `Main.cs:40035`: the light at `(int)((pos + 4) / 16)` per axis.
        // `Lighting.GetColor` quantises each channel to a byte:
        // `(int)(color * (GlobalBrightness * 255))`, capped at 255
        // (`Lighting.cs:230-248`), and `dust.GetAlpha` runs on those bytes
        // (`Main.cs:40040`).
        let raw = light_at(light, pos + Vec2::splat(4.0));
        let light_color = light_bytes(raw, brightness);
        let d = pool.slot(i);
        let new_color = tr_core::dust_table::get_alpha(d, light_color);
        // `Main.cs:40082-40085`: `newColor == Color.Black` (`(0, 0, 0, 255)`)
        // deactivates — but only after the C# draws the (black) base/overlay
        // quad below, so the death frame still emits one dark sprite.
        let black = new_color == Color::new(0, 0, 0, 255);
        // The 268 sheet cell (`Dust.cs:174-188`): the pool's per-100 shift
        // gives x = 680, y = 60 + 10*row; the source cell is 8×8 (`:187-188`).
        let Some(uv) = lookups.dust_uv(680, d.frame_y, 8, 8) else {
            return;
        };
        let size = 8.0 * d.scale * zoom;
        // `Main.cs:40072`/`:40078` draw the Dust 268 cell with the XNA
        // origin `(4f, 4f)` — centred on `dust.position` (type 268 pins its
        // rotation to 0, `Dust.cs:1873`); `push_fx_sprite_rot` takes the
        // top-left corner, so the origin shifts the quad back by
        // `4 * scale * zoom`.
        let pos = dust_draw_pos(to_screen(d.position), d.scale, zoom);
        // The base pass (`Main.cs:40040-40072`): `GetAlpha(newColor)` with
        // alpha 0 is the light itself (`Dust.cs:2508,2789-2801`).
        r.push_fx_sprite_rot(
            pos,
            [size, size],
            uv,
            [
                new_color.r as f32 / 255.0,
                new_color.g as f32 / 255.0,
                new_color.b as f32 / 255.0,
                new_color.a as f32 / 255.0,
            ],
            0.0,
        );
        // The overlay pass (`Main.cs:40073-40079`): `Dust.GetColor(newColor)`
        // (`Dust.cs:2806-2850`) = colour − (255 − light) per channel, clamped
        // 0..255 on the bytes; skipped when `dust.color` or the result is the
        // packed-zero colour. The XNA bytes normalise to the /255 floats.
        if d.color != Color::TRANSPARENT {
            let overlay = tr_core::dust_table::get_color(d, new_color);
            if overlay != Color::TRANSPARENT {
                r.push_fx_sprite_rot(
                    pos,
                    [size, size],
                    uv,
                    [
                        overlay.r as f32 / 255.0,
                        overlay.g as f32 / 255.0,
                        overlay.b as f32 / 255.0,
                        overlay.a as f32 / 255.0,
                    ],
                    0.0,
                );
            }
        }
        // `Main.cs:40082-40085`: the black check runs after both draws.
        if black {
            pool.slot_mut(i).active = false;
        }
}
/// XNA's `(4f, 4f)` sprite origin on the 8×8 Dust 268 cell (`Main.cs:40072`,
/// `:40078`): the drawn top-left sits `4 * scale * zoom` screen pixels up-left
/// of the dust's screen position. Type 268 pins `rotation = 0`
/// (`Dust.cs:1873`), so the origin offset needs no rotation.
fn dust_draw_pos(anchor: [f32; 2], scale: f32, zoom: f32) -> [f32; 2] {
    let origin = 4.0 * scale * zoom;
    [anchor[0] - origin, anchor[1] - origin]
}

/// The `Main.cs:39881` cull rect for this pass: the ±1000/±1050 box off the
/// integer `Main.screenPosition` (`Main.cs:64357-64358`), the truncated
/// UNSCALED view top-left (`Camera.cs:8-10` / `Main.cs:64280`
/// `PlayerFocusedScreenPosition = … - Camera.UnscaledSize * 0.5f`), so the
/// box is the same world rect at every zoom — the earlier
/// `camera - screen * 0.5 / zoom` argument drifted with zoom (a20-s19-2) and
/// the `draw_cam` one carried the zoom-snap rounding residual (A10-0067).
fn cull_rect(screen_pos: Vec2, screen: Vec2) -> (i32, i32, i32, i32) {
    crate::rain::splash_cull_rect(screen_pos, screen)
}

/// `Lighting.GetColor`'s byte quantisation (`Lighting.cs:230-248`): each
/// channel is `(int)(color * (GlobalBrightness * 255))`, capped at 255, with
/// alpha 255.
fn light_bytes(raw: [f32; 3], brightness: f32) -> Color {
    let num = brightness * 255.0;
    let byte = |v: f32| ((v * num) as i32).min(255).max(0) as u8;
    Color::new(byte(raw[0]), byte(raw[1]), byte(raw[2]), 255)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A deterministic stream for the shared tick's ChildSafety arm
    /// (S1-E-3): a fixed seed, no production stream touched.
    fn tr7() -> tr_core::unified_random::UnifiedRandom {
        tr_core::unified_random::UnifiedRandom::new(7)
    }
    use crate::minecart::live_type;
    use tr_core::particles::DustPool;
    use tr_core::tile::FLAG_ACTIVE;

    /// The shared tick under the tests' default snapshot: no player
    /// (`DustPlayerSnap::default` — vy 0, the (10,21) fallback centre), the
    /// wide-open `sand_ctx` for the child drain (W4-d50 wiring shape).
    fn tick(
        pool: &mut DustPool,
        rng: &mut tr_core::unified_random::UnifiedRandom,
        max: i32,
        camera: Vec2,
        screen: Vec2,
        zoom: f32,
        world: &World,
        player_vy: f32,
        show: bool,
    ) {
        crate::minecart::tick(
            pool,
            rng,
            max,
            camera,
            screen,
            zoom,
            world,
            crate::minecart::DustPlayerSnap { vy: player_vy, ..Default::default() },
            show,
            &sand_ctx(),
        );
    }

    /// A flat sand world: rows 95-99 sand (53) on dirt, no walls — the emit
    /// gate reads the metrics, not the tiles, so the shapes stay simple.
    fn sand_world() -> World {
        let mut w = World::new("sand".into(), 200, 120);
        for x in 0..200 {
            for y in 95..99 {
                let i = w.index(x, y);
                w.tiles[i].kind = 53;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
            for y in 99..120 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w
    }

    fn metrics_with(counts: &[(u16, u32)], desert: i32) -> SceneMetrics {
        let mut m = SceneMetrics::new();
        for &(id, n) in counts {
            m.tile_counts[id as usize] = n;
        }
        m.desert_sand_tile_count = desert;
        m
    }

    const SCREEN: Vec2 = Vec2::new(1600.0, 900.0);
    const CAMERA: Vec2 = Vec2::new(100.0 * 16.0, 95.0 * 16.0);

    /// The spawn ctx the tests run under: zoom 1, the view's top-left at
    /// `CAMERA − SCREEN/2`, the quality cap wide open.
    fn sand_ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: CAMERA - SCREEN * 0.5,
            screen_size: SCREEN,
            max_dust_to_draw: 6000,
        }
    }

    fn emit(
        sand: &mut Sand,
        pool: &mut DustPool,
        metrics: &SceneMetrics,
        world: &World,
        severity: f32,
    ) {
        let mut rng = tr_core::UnifiedRandom::new(1);
        sand.emit_dust(&mut rng, metrics, severity, true, 1.0, 1.0, &sand_ctx(), world, pool);
    }

    fn live_268(pool: &DustPool) -> usize {
        live_type(pool, 268)
    }

    #[test]
    fn the_spawn_gate_needs_visuals_sand_and_wind() {
        // `Sandstorm.cs:146-153`: the three early returns.
        let w = sand_world();
        let m = metrics_with(&[], 500);
        let mut s = Sand::new(7);
        let mut pool = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(7);
        s.emit_dust(&mut rng, &m, 1.0, false, 1.0, 1.0, &sand_ctx(), &w, &mut pool);
        assert_eq!(live_268(&pool), 0, "visuals off — no dust");
        s.emit_dust(&mut rng, &m, 1.0, true, 0.005, 1.0, &sand_ctx(), &w, &mut pool);
        assert_eq!(live_268(&pool), 0, "dead calm — no dust");
        let thin = metrics_with(&[], 99);
        s.emit_dust(&mut rng, &thin, 1.0, true, 1.0, 1.0, &sand_ctx(), &w, &mut pool);
        assert_eq!(live_268(&pool), 0, "under 100 sand tiles — no dust");
    }

    #[test]
    fn the_budget_caps_the_population() {
        // `Sandstorm.cs:168-171`: `num9` bounds the population; the same seed
        // never exceeds it.
        let w = sand_world();
        let m = metrics_with(&[(53, 4000)], 5000);
        let mut s = Sand::new(7);
        let mut pool = DustPool::new();
        emit(&mut s, &mut pool, &m, &w, 1.0);
        let budget = ((1000.0 * (SCREEN.x / 4096.0)) as i32) as f32 * 1.1;
        assert!(live_268(&pool) > 0, "the storm throws sand");
        assert!(
            (live_268(&pool) as f32) <= budget,
            "population {} exceeds the budget {}",
            live_268(&pool),
            budget
        );
    }

    /// DW-2.2 — the emit's budget subtracts `Dust.SandStormCount`
    /// (`Sandstorm.cs:171`), the shared tick's `pool.sand_storm_count`: a
    /// pool already at budget spawns nothing more.
    #[test]
    fn s1_e_1_the_sand_budget_subtracts_the_live_pool_population() {
        let w = sand_world();
        let m = metrics_with(&[(53, 4000)], 5000);
        let mut s = Sand::new(7);
        let mut pool = DustPool::new();
        // Fill every slot the budget could spend: `num9` goes ≤ 0.
        let budget = (((1000.0 * (SCREEN.x / 4096.0)) as i32) as f32 * 1.1).ceil() as usize;
        for i in 0..budget {
            let d = pool.slot_mut(i);
            d.active = true;
            d.dust_type = 268;
        }
        // `Dust.SandStormCount` — the shared tick's head reset + `++` per
        // live 268 slot — so the budget sees the population the emit does.
        pool.sand_storm_count = budget as i32;
        emit(&mut s, &mut pool, &m, &w, 1.0);
        assert_eq!(live_268(&pool), budget, "the saturated budget spawns none");
    }

    /// DW-2.2 — the sandstorm spawns through the pool: the emit's dusts are
    /// active type-268 slots carrying the C# EmitDust recipe's final shape
    /// (`Sandstorm.cs:218-234`): the overwritten 0.9 scale, the weighted XNA
    /// byte colour and the per-100 frame band.
    #[test]
    fn s1_e_1_the_sand_emit_spawns_type_268_through_the_pool() {
        let w = sand_world();
        let m = metrics_with(&[(53, 2000)], 500);
        let mut s = Sand::new(7);
        let mut pool = DustPool::new();
        emit(&mut s, &mut pool, &m, &w, 1.0);
        let n = live_268(&pool);
        assert!(n > 0, "the storm threw sand");
        for d in &pool.slots()[..DUST_SENTINEL] {
            if !d.active {
                continue;
            }
            assert_eq!(d.dust_type, 268);
            assert_eq!(d.scale, 0.9, "the recipe pins the scale");
            assert_eq!(d.frame_x, 680, "10*268 − 2×1000");
            assert!((60..=80).contains(&d.frame_y), "60 + 10*row");
            assert_eq!(d.color.a, 180, "the weighted colour's alpha");
            assert!(
                d.fade_in > 0.0,
                "the spawn fadeIn = num13 * 0.2 stands for one tick"
            );
        }
    }

    #[test]
    fn the_weighted_colour_follows_the_tile_counts() {
        // `Sandstorm.cs:185-190`: with only the desert family counted, every
        // spawn takes its (200,160,20) entry.
        let w = sand_world();
        let m = metrics_with(&[(53, 2000)], 500);
        let mut s = Sand::new(7);
        let mut pool = DustPool::new();
        emit(&mut s, &mut pool, &m, &w, 1.0);
        assert!(live_268(&pool) > 0);
        let want = Color::new(200, 160, 20, 180);
        for d in &pool.slots()[..DUST_SENTINEL] {
            if d.active && d.dust_type == 268 {
                assert_eq!(d.color, want, "all desert yellow");
            }
        }
    }

    /// One type-268 slot in the open air (well above the surface, off any
    /// solid) — the AI tests' fixture (the old `SandP` push, now the pool's).
    fn sand_slot(
        pool: &mut DustPool,
        slot: usize,
        pos: Vec2,
        set: impl FnOnce(&mut tr_core::particles::Dust),
    ) {
        let d = pool.slot_mut(slot);
        d.active = true;
        d.dust_type = 268;
        d.position = pos;
        d.velocity = Vec2::new(5.0, 3.0);
        d.scale = 0.9;
        d.fade_in = 0.1;
        d.frame_x = 680;
        d.frame_y = 60;
        d.color = Color::new(200, 160, 20, 180);
        set(d);
    }

    /// DW-2.2/2.3 — the sandstorm tick is the shared `Dust.UpdateDust` loop
    /// with the 268 chain arms as the hook: the shared head moves the slot
    /// (`Dust.cs:485`), the 268 arm runs (the speed-up, the scale drift, the
    /// sine fall), the matched arm excludes the generic gravity tail, and
    /// `dCount` lands at 0.
    #[test]
    fn s1_e_3_the_sand_storm_tick_rides_the_shared_update_dust_loop() {
        let w = sand_world();
        let mut pool = DustPool::new();
        sand_slot(&mut pool, 0, Vec2::new(CAMERA.x, CAMERA.y - 200.0), |d| {
            d.velocity = Vec2::new(2.0, 0.0);
            d.fade_in = 0.0;
            d.scale = 0.0;
        });
        let pos0 = pool.slot(0).position;
        let vel0 = pool.slot(0).velocity;
        tick(
            &mut pool,
            &mut tr7(),
            6000,
            CAMERA,
            SCREEN,
            1.0,
            &w,
            0.0,
            true,
        );
        let d = pool.slot(0);
        assert_eq!(d.position, pos0 + vel0, "the shared move precedes the arm");
        // The chain's 268 arm speeds up (`:1792`), then the GENERIC air drag
        // (`:2071-2073`, the `else if (type != 304)` arm — 268 is not exempt)
        // takes vx ×0.99; the noGravity tail needs the flag (off here).
        assert_eq!(
            d.velocity.x,
            2.0 * 1.0050251 * 0.99,
            "the 268 speed-up then the generic :2073 drag (W4-d50 chain)"
        );
        // The sine reads the post-move position (the shared head's `:477`
        // precedes the arm).
        assert_eq!(
            d.velocity.y,
            ((pos0.x + vel0.x) * 0.0043982295).sin() * 2.0 + 3.0,
            "the sine fall reads the moved position"
        );
        // fadeIn 0 at the tick head: the drift +0.01 and the ramp's generic
        // −0.01 cancel (the C# note at `Dust.cs:2158-2204`).
        assert!((d.scale - 0.0).abs() < 1e-6, "the storm drift and the fade-done −0.01 cancel");
        assert_eq!(pool.d_count, 0.0, "one active slot, then the dead recompute");
        // The bottom kill rides the shared loop (the shared `else` and tail).
        let mut pool = DustPool::new();
        sand_slot(&mut pool, 0, Vec2::new(CAMERA.x, CAMERA.y + SCREEN.y * 0.5 + 100.0), |d| {
            d.velocity = Vec2::new(1.0, 1.0);
            d.fade_in = 0.0;
        });
        tick(
            &mut pool,
            &mut tr7(),
            6000,
            CAMERA,
            SCREEN,
            1.0,
            &w,
            0.0,
            true,
        );
        assert_eq!(live_268(&pool), 0, "below the view bottom it dies (shared loop)");
    }

    #[test]
    fn the_ai_holds_scale_with_visuals_and_fades_without() {
        // `Dust.cs:1864-1872` + `:2158-2204`: with the storm on, the +0.01
        // drift, the fadeIn's one-off +0.03 and the generic −0.01 cancel —
        // the scale holds at ~0.94. Without, the net −0.05/tick fades the
        // orphaned dust out inside ~20 ticks.
        let w = sand_world();
        let mut on = DustPool::new();
        sand_slot(&mut on, 0, Vec2::new(CAMERA.x, CAMERA.y - 200.0), |_| {});
        tick(&mut on, &mut tr7(), 6000, CAMERA, SCREEN, 1.0, &w, 0.0, true);
        assert!(
            (on.slot(0).scale - 0.94).abs() < 1e-3,
            "tick 1 settles at 0.94"
        );
        tick(&mut on, &mut tr7(), 6000, CAMERA, SCREEN, 1.0, &w, 0.0, true);
        assert!(
            (on.slot(0).scale - 0.94).abs() < 1e-3,
            "the storm's dust holds the stable scale, got {}",
            on.slot(0).scale
        );
        let mut off = DustPool::new();
        sand_slot(&mut off, 0, Vec2::new(CAMERA.x, CAMERA.y - 200.0), |_| {});
        let mut ticks = 0;
        while live_268(&off) > 0 && ticks < 40 {
            tick(&mut off, &mut tr7(), 6000, CAMERA, SCREEN, 1.0, &w, 0.0, false);
            ticks += 1;
        }
        assert_eq!(live_268(&off), 0, "the orphaned dust fades out");
        assert!(ticks <= 25, "died in {} ticks", ticks);
    }

    #[test]
    fn the_open_sand_rides_the_sine() {
        // `Dust.cs:1890-1891`: the vertical velocity is the sine of the x
        // position once the dust is in the open.
        let mut w = World::new("open".into(), 200, 120);
        w.compute_column_surface();
        let m = metrics_with(&[(53, 2000)], 500);
        let mut s = Sand::new(7);
        let mut pool = DustPool::new();
        emit(&mut s, &mut pool, &m, &w, 1.0);
        tick(&mut pool, &mut tr7(), 6000, CAMERA, SCREEN, 1.0, &w, 0.0, true);
        for d in &pool.slots()[..DUST_SENTINEL] {
            if !d.active || d.dust_type != 268 {
                continue;
            }
            let want = (d.position.x * 0.0043982295).sin() * 2.0 + 3.0;
            assert!(
                (d.velocity.y - want).abs() < 1e-4,
                "vel.y {} != sine {}",
                d.velocity.y,
                want
            );
        }
    }

    #[test]
    fn the_bottom_death_clears_the_view() {
        // `Dust.cs:2420-2423`: below the screen the dust deactivates.
        let mut pool = DustPool::new();
        sand_slot(
            &mut pool,
            0,
            Vec2::new(CAMERA.x, CAMERA.y + SCREEN.y * 0.5 + 100.0),
            |d| {
                d.velocity = Vec2::new(1.0, 1.0);
                d.fade_in = 0.0;
            },
        );
        tick(
            &mut pool,
            &mut tr7(),
            6000,
            CAMERA,
            SCREEN,
            1.0,
            &World::new("t".into(), 8, 8),
            0.0,
            true,
        );
        assert_eq!(live_268(&pool), 0, "below the view it dies");
    }

    #[test]
    fn the_stream_is_seed_deterministic() {
        // The port's per-consumer streams: the same seed and inputs give the
        // same spawn sequence (the screenshot recipe's baseline).
        let w = sand_world();
        let m = metrics_with(&[(53, 2000), (112, 800), (234, 400), (116, 200)], 500);
        let mut a = Sand::new(42);
        let mut b = Sand::new(42);
        let mut pa = DustPool::new();
        let mut pb = DustPool::new();
        for _ in 0..30 {
            emit(&mut a, &mut pa, &m, &w, 0.8);
            emit(&mut b, &mut pb, &m, &w, 0.8);
            tick(&mut pa, &mut tr7(), 6000, CAMERA, SCREEN, 1.0, &w, 0.0, true);
            tick(&mut pb, &mut tr7(), 6000, CAMERA, SCREEN, 1.0, &w, 0.0, true);
        }
        for i in 0..DUST_SENTINEL {
            let (da, db) = (pa.slot(i), pb.slot(i));
            assert_eq!(da.active, db.active);
            assert_eq!(da.position, db.position);
            assert_eq!(da.velocity, db.velocity);
            assert_eq!(da.scale, db.scale);
            assert_eq!(da.color, db.color);
        }
    }

    /// DW-2.3 (the sand half) — a paused or menu ctx refuses every spawn:
    /// the pool's guard chain (`Dust.cs:77-96`) gates the emit; the recipe
    /// arms still roll onto the refused sentinel (`Main.dust[6000]`), which
    /// never becomes a live slot.
    #[test]
    fn s1_e_1_the_ctx_gates_stop_the_sand_emit() {
        let w = sand_world();
        let m = metrics_with(&[(53, 4000)], 5000);
        for paused in [true, false] {
            let mut s = Sand::new(7);
            let mut pool = DustPool::new();
            let mut rng = tr_core::UnifiedRandom::new(7);
            let ctx = SpawnCtx {
                game_menu: !paused,
                game_paused: paused,
                ..sand_ctx()
            };
            s.emit_dust(&mut rng, &m, 1.0, true, 1.0, 1.0, &ctx, &w, &mut pool);
            assert_eq!(live_268(&pool), 0, "the ctx gate refused the emit");
            assert!(!pool.slot(DUST_SENTINEL).active, "the sentinel stays dead");
        }
    }

    /// W4-g68 (the desert-debris wind coupling) — the flying sand's X
    /// velocity is the wind recipe (`Sandstorm.cs:226-228`):
    /// `num3 = sign(wind) * Lerp(0.9, 1, |wind|)`, then
    /// `vel.X = (num3*5 + NextFloat()) + num3*num13*20`, scaled by
    /// `(1 + num12*0.5) * (1 + num12) * num5` with
    /// `num12 = Lerp(0.2, 0.35, severity)`, `num13 = Lerp(0.5, 0.7, severity)`.
    /// The sign flip mirrors the drift; dead calm spawns nothing (`:153`).
    #[test]
    fn w4_g68_the_desert_debris_rides_the_wind_sign_and_strength() {
        let w = sand_world();
        let m = metrics_with(&[(53, 2000)], 500);
        let severity = 0.8_f32;
        let num12 = 0.2 + 0.15 * severity;
        let num13 = 0.5 + 0.2 * severity;
        // desert_sand 500 → num4 = 4, num5 = clamp(3/4, 0.77, 1) = 0.77.
        let num5 = (3.0_f32 / 4.0).clamp(0.77, 1.0);
        for wind in [0.6_f32, -0.6] {
            let mut s = Sand::new(11);
            let mut pool = DustPool::new();
            let mut rng = tr_core::UnifiedRandom::new(11);
            s.emit_dust(&mut rng, &m, severity, true, wind, 1.0, &sand_ctx(), &w, &mut pool);
            let n = live_268(&pool);
            assert!(n > 0, "the storm threw sand at wind {wind}");
            let num3 = wind.signum() * (0.9 + 0.1 * wind.abs());
            for d in &pool.slots()[..DUST_SENTINEL] {
                if !d.active || d.dust_type != 268 {
                    continue;
                }
                // The NextFloat() jitter is [0, 1); bound the recipe.
                let base = num3 * 5.0 + num3 * num13 * 20.0;
                let lo = base * (1.0 + num12 * 0.5) * (1.0 + num12) * num5;
                let hi = (base + 1.0) * (1.0 + num12 * 0.5) * (1.0 + num12) * num5;
                assert!(
                    d.velocity.x >= lo.min(hi) - 1e-3 && d.velocity.x <= lo.max(hi) + 1e-3,
                    "vel.x {} outside the wind recipe [{lo}, {hi}] at wind {wind}",
                    d.velocity.x
                );
                assert_eq!(d.velocity.x.signum(), wind.signum(), "the drift mirrors the wind");
            }
        }
        // Dead calm: the :153 gate refuses every spawn.
        let mut s = Sand::new(11);
        let mut pool = DustPool::new();
        let mut rng = tr_core::UnifiedRandom::new(11);
        s.emit_dust(&mut rng, &m, severity, true, 0.005, 1.0, &sand_ctx(), &w, &mut pool);
        assert_eq!(live_268(&pool), 0, "dead calm throws no debris");
    }

    /// DW-2.5 (the sand site) — the recorded enumeration, pinned by stream
    /// step count: one minimal emit (one attempt — `20 × 0.025` — one
    /// dust, the shuffle stopping on its first gate roll) consumes exactly 15
    /// draws: the `Next(1)` gate 1 + the attempt gate 1 + position 2 + the
    /// edge-case pair 2 + the pool's 6 `NewDust` rolls + the y/x recipes 2 +
    /// the stopping shuffle gate 1 = 15 (6 pre-dust + 6 pool + 2 recipes +
    /// 1 shuffle). The weighted colour pick rides `color_rng`, not the
    /// shared stream (`WeightedRandom.cs:62`), so it is not one of the draws.
    /// The severity 0.025 keeps `num8 = 20*severity` strictly under one
    /// attempt: `20f * 0.05f` is exactly `1.0f`, so even severity 0.05 runs
    /// one attempt (`i < num8`, `Sandstorm.cs:187`) and a second attempt needs
    /// severity > 0.05.
    #[test]
    fn s1_e_1_the_sand_stream_gains_only_the_recorded_pool_rolls() {
        let w = sand_world();
        let m = metrics_with(&[(53, 2000)], 500);
        // The search runs whole emits on a fresh `UnifiedRandom` stream until
        // one lands on the minimal 15-draw path with a single live dust, then
        // pins the exact stream position against a twin advanced by the
        // documented C# draw sequence (UnifiedRandom.Next/NextRange/NextFloat,
        // `Sandstorm.cs:152-235` + `Dust.cs:177-197`).
        for seed in 1..200i32 {
            let mut s = Sand::new(seed as u64);
            let mut rng = tr_core::UnifiedRandom::new(seed);
            let mut pool = DustPool::new();
            s.emit_dust(&mut rng, &m, 0.025, true, 1.0, 1.0, &sand_ctx(), &w, &mut pool);
            let mut twin = tr_core::UnifiedRandom::new(seed);
            let _ = twin.next_max(1); // `:152` gate `Next(1)`
            let _ = twin.next_max(1); // `:189` attempt gate (`num5/4` = 1 at 500 sand)
            let _ = twin.next_float(); // `:193` position X
            let _ = twin.next_float(); // `:193` position Y
            let _ = twin.next_max(3); // `:194` edge-case roll (evaluated)
            let _ = twin.next_max(3); // `:198` `else if` roll (evaluated)
            // Pool `NewDust` default block (`Dust.cs:177-197`): 6 draws.
            let _ = twin.next_max(1); // position X
            let _ = twin.next_max(1); // position Y
            let _ = twin.next_range(-20, 21); // velocity X
            let _ = twin.next_range(-20, 21); // velocity Y
            let _ = twin.next_max(3); // frame row
            let _ = twin.next_range(-20, 21); // scale
            let _ = twin.next_float(); // `:216` velocity.Y recipe
            let _ = twin.next_float(); // `:219` velocity.X recipe
            let _ = twin.next_max(1); // `:232` shuffle gate (`maxValue2` = 1)
            let n = live_268(&pool);
            if rng == twin && n == 1 {
                let d = pool
                    .slots()
                    .iter()
                    .find(|d| d.active && d.dust_type == 268)
                    .unwrap();
                assert_eq!(d.scale, 0.9);
                return;
            }
            assert!(n <= 1, "the minimal severity throws at most one cluster");
        }
        panic!("no minimal-path seed found in 1..200");
    }

    /// a20-s19-2: the draw pass's cull rect starts at the UNSCALED view
    /// top-left — `Camera.cs:8-10`/`Main.cs:64280`
    /// (`PlayerFocusedScreenPosition = … - Camera.UnscaledSize * 0.5f`) — so
    /// it is the same box at every zoom and lands on the point the spawn path
    /// already uses (`sand_ctx().screen_position`). The old
    /// `camera - screen * 0.5 / zoom` argument drifted with zoom and culled
    /// live dust away from the view edge.
    #[test]
    fn the_draw_cull_uses_the_unscaled_view_top_left() {
        let screen_pos = (CAMERA - SCREEN * 0.5).trunc();
        let cull = cull_rect(screen_pos, SCREEN);
        assert_eq!(
            cull,
            crate::rain::splash_cull_rect(sand_ctx().screen_position, SCREEN),
            "the draw cull must start where the spawn cull does"
        );
        // The zoom-divided form at zoom 2 starts at `camera - screen/4`
        // (x 800 -> 1200, i.e. 400 px RIGHT of the true top-left), so its
        // ±1000 box starts at x 200 instead of -200 and the left slack band
        // `[-200, 200)` — the strip just left of the view edge that the true
        // rect keeps alive — falls outside it. A dust at world x 0 is inside
        // the unscaled rect and outside the zoom-divided one (`Main.cs:39881`
        // has no zoom term: the rect is `screenPosition ± slack`).
        let zoom_two = crate::rain::splash_cull_rect(CAMERA - SCREEN * 0.5 / 2.0, SCREEN);
        let probe = Vec2::new(CAMERA.x - SCREEN.x, CAMERA.y);
        assert!(crate::rain::dust_in_cull_rect(probe, cull));
        assert!(!crate::rain::dust_in_cull_rect(probe, zoom_two));
    }

    /// A10-0067 / `Main.cs:39881`, `:64357-64358`: the sand draw cull reads
    /// the integer `Main.screenPosition = (camera_center - screen/2).trunc()`,
    /// not `draw_cam - screen/2` — at 1920x1080 zoom 1.1 the snapped-zoom
    /// translation leaves negative residuals on both axes, so the old
    /// `draw_cam` derivation truncates 1 px low and its ±1000/±1050 box sits
    /// 1 px up-left of the C# rect. `draw_slot` needs a `SpriteRenderer`; test
    /// `cull_rect` and that `draw.rs` threads the integer
    /// `dust_snow_screen_pos` into `sand::draw_slot`.
    #[test]
    fn a10_0067_sand_cull_uses_the_integer_screen_position() {
        let screen = Vec2::new(1920.0, 1080.0);
        let half = screen * 0.5;
        let camera_center = Vec2::new(5000.0, 3000.0);
        let screen_pos = (camera_center - half).trunc();
        assert_eq!(screen_pos, Vec2::new(4040.0, 2460.0));
        // `Main.cs:39881`: `(screenX-1000, screenY-1050, W+2000, H+2100)`.
        let cull = cull_rect(screen_pos, screen);
        assert_eq!(cull, (3040, 1410, 3920, 3180));
        let zoom = 1.1f32;
        let translation = Vec2::new(
            (half.x - half.x / zoom).round_ties_even(),
            (half.y - half.y / zoom).round_ties_even(),
        );
        let draw_cam = screen_pos + translation + half / zoom;
        let drifted = (draw_cam - half).trunc();
        assert_eq!(
            drifted,
            Vec2::new(screen_pos.x - 1.0, screen_pos.y - 1.0),
            "the zoom residual drops 1 px on both axes"
        );
        let old_rect = crate::rain::splash_cull_rect(drifted, screen);
        // Right/bottom edges: inside the C# rect (x < 6960, y < 4590), outside
        // the drifted one (x < 6959, y < 4589) — the old code killed them.
        for probe in [Vec2::new(6959.0, 3000.0), Vec2::new(5000.0, 4589.0)] {
            assert!(crate::rain::dust_in_cull_rect(probe, cull), "kept at {probe:?}");
            assert!(!crate::rain::dust_in_cull_rect(probe, old_rect), "old rect drops {probe:?}");
        }
        // Left/top edges: outside the C# rect (x >= 3036, y >= 1406 fails
        // `rx < (int)pos + 4`), inside the drifted one — the old code kept them.
        for probe in [Vec2::new(3036.0, 3000.0), Vec2::new(5000.0, 1406.0)] {
            assert!(!crate::rain::dust_in_cull_rect(probe, cull), "dropped at {probe:?}");
            assert!(crate::rain::dust_in_cull_rect(probe, old_rect), "old rect keeps {probe:?}");
        }
        let draw_src = include_str!("app/frame/draw.rs");
        let call = draw_src
            .find("crate::sand::draw_slot(")
            .expect("draw.rs calls sand::draw_slot");
        assert!(
            draw_src[call..call + 600].contains("dust_snow_screen_pos"),
            "the main draw pass threads the integer Main.screenPosition to the sand cull"
        );
    }

    /// a17-029: the sand draw quantises the light to `Lighting.GetColor`
    /// bytes before `GetAlpha`/`GetColor`/`Color.Black`
    /// (`Lighting.cs:230-248`, `Main.cs:40035,40040,40073-40085`).
    #[test]
    fn the_draw_light_is_quantised_to_lighting_get_color_bytes() {
        // `(int)(color * 255)` truncates: 0.001 -> 0, 0.5 -> 127, 2.0 -> cap
        // 255; alpha is 255.
        assert_eq!(
            light_bytes([0.001, 0.5, 2.0], 1.0),
            Color::new(0, 127, 255, 255)
        );
        // `GlobalBrightness` scales before the truncation: 1.0 * 127.5 -> 127.
        assert_eq!(
            light_bytes([1.0, 1.0, 1.0], 0.5),
            Color::new(127, 127, 127, 255)
        );
        // Channels below 1/255 truncate to 0: `newColor == Color.Black` after
        // `GetAlpha` (default alpha-0 dust), so the dust dies in C# while the
        // old float test kept it alive.
        let dark = light_bytes([0.001, 0.002, 0.003], 1.0);
        assert_eq!(dark, Color::new(0, 0, 0, 255));
        let d = tr_core::particles::Dust {
            dust_type: 268,
            ..Default::default()
        };
        assert_eq!(
            tr_core::dust_table::get_alpha(&d, dark),
            Color::new(0, 0, 0, 255)
        );
        // The overlay runs the byte `GetColor` formula: colour − (255 −
        // light) per channel, clamped 0..255 (`Dust.cs:2813-2849`). With
        // light 127: R 200-128=72, G 160-128=32, B 20-128 -> 0, A 180.
        let colour = tr_core::particles::Dust {
            dust_type: 268,
            color: Color::new(200, 160, 20, 180),
            ..Default::default()
        };
        let mid = light_bytes([0.5, 0.5, 0.5], 1.0);
        assert_eq!(
            tr_core::dust_table::get_color(&colour, mid),
            Color::new(72, 32, 0, 180)
        );
    }

    /// a17-028 (c2277): the sand draw subtracts the XNA `(4f, 4f)` origin
    /// from the screen anchor (`Main.cs:40072`/`:40078`) — at scale 1,
    /// zoom 1 an 8x8 cell at screen `(100, 200)` draws at `(96, 196)`, so
    /// its centre lands back on the dust position.
    #[test]
    fn the_draw_centers_the_cell_with_the_xna_origin() {
        assert_eq!(dust_draw_pos([100.0, 200.0], 1.0, 1.0), [96.0, 196.0]);
        // 4 * 1.5 * 2 = 12 px up-left at zoom 2, scale 1.5.
        assert_eq!(dust_draw_pos([100.0, 200.0], 1.5, 2.0), [88.0, 188.0]);
        // The 8*scale*zoom cell is centred on the anchor.
        let pos = dust_draw_pos([50.0, 70.0], 2.0, 1.0);
        assert_eq!(pos[0] + 4.0 * 2.0, 50.0);
        assert_eq!(pos[1] + 4.0 * 2.0, 70.0);
    }
}
