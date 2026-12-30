//! Player-tick `Dust.NewDust` sites — the drain half of the queue convention
//! (`Player.StickyMovement`'s `StickyDust`, `recall_teleport::new_dust`). The
//! player tick only knows WHERE a burst goes and snapshots the box/velocity at
//! the C# moment; this module replays each `Dust.NewDust` on the shared
//! `UpdatePlayers` stream (`Main.SwapRandom`, `Main.cs:18034-18037`) in exact
//! C# draw order, then applies the per-site post-arms. One draw = one stream
//! step; no new streams (S1-A-10). The pool is the App's `particles::DustPool`
//! (`Main.dust`), so the pressure bands / default block / ChildSafety / per-type
//! tweaks all ride `DustPool::new_dust` verbatim (`Dust.cs:76-263`).
//!
//! W4-d51 scope: the extra-jump chain (`Player.JumpMovement`,
//! `Player.cs:20676-21192`), the `DashMovement` lane (`:21194-21701`) and the
//! fast-run trail (`SpawnFastRunParticles`, `:20336-20430`). The regen lanes
//! land in later batches of the same task. The `Gore.NewGore` bodies of the
//! Fart / Santank / Cloud arms (`:21015-21023`, `:21149-21153`, `:21173-21181`)
//! are the gore lane's (W4-d55) and live in `player_gore_a` (their duplicate
//! arms here were removed — keep-one); the Tabi dash-start pair
//! (`:21589-21596`) is the gore lane's too: `player_gore_b::dash_launch_gores`
//! replays its type roll and `NewGore`'s two velocity kicks (no-op on a refused
//! spawn), so the shared `UpdatePlayers` stream stays in sync.
//!
//! `gravDir` is the vanilla `1f` (the port has no gravity flip, the
//! `sticky_movement` convention, `Player.cs:1940`), so the `gravDir == -1`
//! height/offset folds collapse to their `+1` arms.
//!
//! W4-f3 scope (third batch, `Player.cs:21770-28134`): the `DoubleJumpVisuals`
//! per-tick trail (`:22057-22186`), the petrify-transition burst (`:25406-25413`)
//! and the `CheckDrowning` bubble (`:23454-23487`). The `Gore.NewGore` body of
//! the Sandstorm visual arm (`:22087`) is spawned in `dj_sandstorm` through
//! `GorePool::new_gore` (a08-pd02-1); its RNG argument draws are replayed here
//! like the other gore siblings.

use crate::app::App;
use crate::player::{DashDust, DoubleJumpDust, ExtraJump, FastRunArm, FastRunDust, FloorDust, JumpDust, SplashArm, SplashDust, StardustGuardianDust, StonedDust, VortexStealthDust, WallDust, WingGlideDust};
use glam::Vec2;
use tr_core::particles::Color;

/// F8-6 — `Player.cs:21417`'s `float num18 = base.height / 42;` is INT
/// division (both operands are `int`) widened to float. Float division shifts
/// the box/offset maths for non-standard (mount) heights (34 → C# 0 vs float
/// 0.81).
#[inline]
fn dash_num18(height: f32) -> f32 {
    (height as i32 / 42) as f32
}

/// F8-7 — the C# `(float)(base.width / 2)` / `(float)(base.height / 2)`
/// halves are INTEGER halves (`Player.cs:20383`, `:27233`, `:27247`); a
/// float half drifts 0.5 px on odd (mount) sizes.
#[inline]
fn int_half(v: f32) -> f32 {
    (v as i32 / 2) as f32
}

/// `Gore.cs:1360-1402` — `NewGore`'s early returns: `600` (no spawn) on a
/// server/host (`Main.netMode == 2`, `:1362-1365`; A05-0093), while the game
/// is paused (`:1366-1369`), the world generates/loads (`:1370-1373`) or the
/// 600-slot pool has no free slot (`:1391-1394`). The velocity kicks at
/// `:1401-1402` run only after the slot was found.
fn gore_refuses(app: &App) -> bool {
    app.gore.net_mode == 2
        || app.gore.game_paused
        || app.gore.generating
        || app.gore.slots()[..tr_core::gore::GORE_SLOTS]
            .iter()
            .all(|g| g.active)
}

/// Replay the `Main.rand` draws of a deferred `Gore.NewGore` (the gore BODY is
/// W4-d55's lane): the type ARGUMENT `Next(lo, hi)` is drawn at the call site,
/// then `NewGore` draws `Next(10, 31)` / `Next(-20, 21)` for its velocity kick
/// (`Gore.cs:1401-1402`) — but only when the pool accepts the gore: a pause /
/// worldgen / full pool returns 600 at `:1366-1373` / `:1391-1394` WITHOUT
/// those two draws. `ChildSafety.Disabled` is true by default
/// (`GameContent/ChildSafety.cs`), so it adds no draws; the gore body's own
/// position/velocity writes are RNG-free.
fn gore_type_draws(app: &mut App, lo: i32, hi: i32) {
    let refused = gore_refuses(app);
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    let _ = rng.next_range(lo, hi);
    if !refused {
        let _ = rng.next_range(10, 31);
        let _ = rng.next_range(-20, 21);
    }
}

/// One `Dust.NewDust` on the `UpdatePlayers` stream, returning the slot index
/// (the sentinel included — the C# writes `Main.dust[6000]` on a refusal).
pub(crate) fn nd(
    app: &mut App,
    pos: Vec2,
    w: i32,
    h: i32,
    ty: i32,
    sx: f32,
    sy: f32,
    alpha: i32,
    color: Color,
    scale: f32,
) -> usize {
    let ctx = app.spawn_ctx();
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    app.dust
        .new_dust(rng, &ctx, &app.world, pos, w, h, ty, sx, sy, alpha, color, scale)
}

/// Drain the extra-jump chain's dust burst (`Player.JumpMovement`,
/// `Player.cs:20676-21192`). Called right after the chain's `PlaySound(16)` /
/// Item-16 drain so the sound-then-dust order matches the source. Sandstorm /
/// Blizzard play no dust (sound only). The snapshot in [`JumpDust`] is taken
/// AFTER the ascent-velocity write, exactly as the C# reads `base.velocity`.
///
/// W4-d51 keep-one: the Fart / Santank / Cloud arms have their own live lane
/// (`player_gore_a::*_jump_gores`, wired at `world_sim/player.rs:3124-3175`,
/// `Player.cs:21009-21181`); their duplicate arms here were removed so the
/// witnesses cannot validate a dead copy.
pub(crate) fn drain_jump_dust(app: &mut App, b: JumpDust) {
    match b.kind {
        // `:20947-20966`: Sandstorm / Blizzard — sound only, no dust.
        ExtraJump::Sandstorm | ExtraJump::Blizzard => {}
        ExtraJump::Sail => sail(app, &b),
        ExtraJump::Unicorn => ring(app, &b, RingTy::Unicorn),
        ExtraJump::WallOfFleshGoat => ring(app, &b, RingTy::Goat),
        ExtraJump::Basilisk => ring(app, &b, RingTy::Basilisk),
        // The three gore arms are the `player_gore_a` lane (see the docblock):
        // their dust, gore-type draws and gore bodies all live there, so this
        // drain stays silent for them (the caller skips them too).
        ExtraJump::Fart | ExtraJump::Santank | ExtraJump::Cloud => {}
    }
}

/// `:20978-20996` — the Sail's 30 type-253 puffs. Per dust: the six default
/// draws, then `velocity.X ± Next(30,71)*0.1` (even/odd), `velocity.Y +=
/// Next(-10,31)*0.1`, `noGravity`, `scale += Next(-10,41)*0.01`,
/// `velocity *= scale*0.7`, then the DEAD `vector` draws `Next(-100,101)`×2 +
/// `Next(81)` (the C# normalises/scales a local it never reads — the draws still
/// ride the stream).
fn sail(app: &mut App, b: &JumpDust) {
    let pos = Vec2::new(b.x, b.y + b.height);
    for l in 0..30 {
        let idx = nd(
            app,
            pos,
            b.width as i32,
            12,
            253,
            b.vx * 0.3,
            b.vy * 0.3,
            100,
            Color::default(),
            1.5,
        );
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let d = app.dust.slot_mut(idx);
        if l % 2 == 0 {
            d.velocity.x += rng.next_range(30, 71) as f32 * 0.1;
        } else {
            d.velocity.x -= rng.next_range(30, 71) as f32 * 0.1;
        }
        d.velocity.y += rng.next_range(-10, 31) as f32 * 0.1;
        d.no_gravity = true;
        d.scale += rng.next_range(-10, 41) as f32 * 0.01;
        d.velocity *= d.scale * 0.7;
        // The dead `vector` local (`:20993-20995`): three draws, no effect.
        let _ = rng.next_range(-100, 101);
        let _ = rng.next_range(-100, 101);
        let _ = rng.next_max(81);
    }
}

/// The ring arms' dust type: Unicorn rolls `SelectRandom(176,177,179)` (a
/// `Next(3)` per dust), Goat is a fixed 6, Basilisk a fixed 31.
#[derive(Clone, Copy)]
enum RingTy {
    Unicorn,
    Goat,
    Basilisk,
}

/// `:21025-21052` (Unicorn) / `:21053-21080` (Goat) / `:21081-21108`
/// (Basilisk) — the 5×14 mount ring. One `NextFloat` for the ring phase
/// (`num12 = 2π*NextFloat`) BEFORE the loop, then per dust: the type roll
/// (Unicorn only), the six default draws, then `scale = 1 + NextFloat*0.8` and
/// `fadeIn = NextFloat*2`. Position/velocity are the deterministic rotated
/// ring (`UnitY.RotatedBy(num13*2π/14 + phase) * 0.2*n`), no RNG.
fn ring(app: &mut App, b: &JumpDust, ty: RingTy) {
    let center = Vec2::new(b.cx, b.cy);
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    let phase = std::f32::consts::PI * 2.0 * rng.next_float();
    for n in 0..5 {
        for num13 in 0..14 {
            let angle = (num13 as f32) * (std::f32::consts::PI * 2.0) / 14.0 + phase;
            let mut v3 = crate::bow_launch::rotated_by(Vec2::new(0.0, 1.0), angle as f64);
            v3 *= 0.2 * n as f32;
            let dust_ty = match ty {
                // `Utils.SelectRandom(Main.rand, 176, 177, 179)` — `Next(3)`.
                RingTy::Unicorn => {
                    let r = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    [176, 177, 179][r.next_max(3) as usize]
                }
                RingTy::Goat => 6,
                RingTy::Basilisk => 31,
            };
            let idx = nd(app, center, 0, 0, dust_ty, 0.0, 0.0, 0, Color::default(), 1.0);
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            let d = app.dust.slot_mut(idx);
            d.position = center + v3 * Vec2::new(50.0, 20.0);
            d.velocity = v3 + Vec2::new(0.0, 4.0); // gravDir 1
            d.no_gravity = true;
            d.scale = 1.0 + rng.next_float() * 0.8;
            d.fade_in = rng.next_float() * 2.0;
        }
    }
}

/// Drain the `DashMovement` dust burst (`Player.cs:21194-21701`). The active
/// trail (`dashDelay < 0`) runs the per-tick arms; the start branch runs the
/// launch burst. The dash-2 loops are `for (…; m < 0; …)` in the source —
/// dead, zero draws. The dash-4 (Ascents) arm has no granter in the port yet
/// (`dashType 4` is never armed), so it stays unqueued; its drain arm lands
/// with the granter.
pub(crate) fn drain_dash_dust(app: &mut App, b: DashDust) {
    if b.active {
        match b.dash {
            1 => dash_trail_tabi(app, &b),
            3 => dash_trail_solar(app, &b),
            5 => dash_trail_vortex(app, &b),
            6 => dash_trail_chillet(app, &b),
            _ => {}
        }
    } else {
        // W4-g17 keep-one: the dash==1 start burst is owned by
        // `player_gore_b::dash_launch_gores` (dust loops + gore bodies); the
        // player.rs drain runs that lane, so `dash_start_tabi` is not replayed
        // here (it would spend the draws twice).
        match b.dash {
            3 => dash_start_solar(app, &b),
            5 => dash_start_vortex(app, &b),
            _ => {}
        }
    }
}

/// `DelegateMethods.Mount.BatDashDust` / `PixieDashDust`
/// (`DelegateMethods.cs:151-189`, identical bodies; `Mount.cs:2427`/`:2490`
/// arm them on mounts 56/61): even iterations deactivate the slot, odd ones
/// re-roll the position inside the player hitbox
/// (`Utils.NextVector2FromRectangle`, `Utils.cs:1283-1286` — two NextFloat
/// draws) and shrink the scale ×0.75.
fn mount_dash_adjust(app: &mut App, b: &DashDust, idx: usize, i: i32) {
    if b.mount != 56 && b.mount != 61 {
        return;
    }
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    if i % 2 == 0 {
        app.dust.slot_mut(idx).active = false;
        return;
    }
    // `Entity.Hitbox` (`Entity.cs:175`) truncates the origin per axis
    // (`new Rectangle((int)position.X, (int)position.Y, width, height)`);
    // `NextVector2FromRectangle` (`Utils.cs:1285`) offsets from that origin.
    let px = (b.x as i32 as f32) + rng.next_float() * b.width;
    let py = (b.y as i32 as f32) + rng.next_float() * b.height;
    let d = app.dust.slot_mut(idx);
    d.position = Vec2::new(px, py);
    d.scale *= 0.75;
}

/// `:21419-21430` — the Tabi trail: 2 type-31 puffs. `num18 = height/42`
/// scales the box; airborne (`vy != 0`) spawns at the mid-body with the full
/// box height, grounded at the feet with half. Post: `velocity *= 0.1`,
/// `scale *= 1 + Next(20)*0.01`, then the mount delegate.
fn dash_trail_tabi(app: &mut App, b: &DashDust) {
    // `:21417` — `float num18 = base.height / 42;` is INT division (both
    // operands are ints) widened to float. F8-6.
    let num18 = dash_num18(b.height);
    let num19 = 4.0 * num18;
    let num20 = (16.0 * num18) as i32;
    for l in 0..2 {
        let (pos, h) = if b.vy != 0.0 {
            (Vec2::new(b.x, b.y + int_half(b.height) - num19 * 2.0), num20)
        } else {
            (Vec2::new(b.x, b.y + b.height - num19), num20 / 2)
        };
        let idx = nd(app, pos, b.width as i32, h, 31, 0.0, 0.0, 100, Color::default(), 1.4);
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let d = app.dust.slot_mut(idx);
        d.velocity *= 0.1;
        d.scale *= 1.0 + rng.next_max(20) as f32 * 0.01;
        mount_dash_adjust(app, b, idx, l);
    }
}

/// `:21446-21462` — the Solar trail: 4 type-6 puffs at `(x, y + 4*num18)`,
/// box `width × (height - 8*num18)`. Post: `velocity *= 0.1`, the scale roll,
/// `noGravity`, and a `Next(2) == 0` fadeIn 0.5. The type-6 tweak chain
/// (`Dust.cs:221-226`) rides inside `new_dust`.
fn dash_trail_solar(app: &mut App, b: &DashDust) {
    // `:21417` — INT `height / 42` (F8-6).
    let num18 = dash_num18(b.height);
    let num25 = 4.0 * num18;
    let num26 = (8.0 * num18) as i32;
    for n in 0..4 {
        let idx = nd(
            app,
            Vec2::new(b.x, b.y + num25),
            b.width as i32,
            b.height as i32 - num26,
            6,
            0.0,
            0.0,
            100,
            Color::default(),
            1.7,
        );
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let d = app.dust.slot_mut(idx);
        d.velocity *= 0.1;
        d.scale *= 1.0 + rng.next_max(20) as f32 * 0.01;
        d.no_gravity = true;
        if rng.next_max(2) == 0 {
            d.fade_in = 0.5;
        }
        mount_dash_adjust(app, b, idx, n);
    }
}

/// `:21488-21503` — the Vortex trail: 2 puffs, type rolled per puff from
/// `{68, 69, 70}` (`NextFromList`, `Utils.cs:1240`), the Tabi box shape,
/// scale 1. Post: `velocity *= 0.2`, the scale roll, `fadeIn = 0.5 +
/// Next(20)*0.01`, `noGravity`.
fn dash_trail_vortex(app: &mut App, b: &DashDust) {
    // `:21417` — INT `height / 42` (F8-6).
    let num18 = dash_num18(b.height);
    let num32 = 4.0 * num18;
    let num33 = (16.0 * num18) as i32;
    for num34 in 0..2 {
        let ty = {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            [68, 69, 70][rng.next_max(3) as usize]
        };
        let (pos, h) = if b.vy != 0.0 {
            (Vec2::new(b.x, b.y + int_half(b.height) - num32 * 2.0), num33)
        } else {
            (Vec2::new(b.x, b.y + b.height - num32), num33 / 2)
        };
        let idx = nd(app, pos, b.width as i32, h, ty, 0.0, 0.0, 100, Color::default(), 1.0);
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let d = app.dust.slot_mut(idx);
        d.velocity *= 0.2;
        d.scale *= 1.0 + rng.next_max(20) as f32 * 0.01;
        d.fade_in = 0.5 + rng.next_max(20) as f32 * 0.01;
        d.no_gravity = true;
        mount_dash_adjust(app, b, idx, num34);
    }
}

/// `Color.Lerp(value1, value2, amount)` — XNA's per-channel byte lerp,
/// truncated (the `render::pylons::lerp_bytes` shape, all four channels).
pub(crate) fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color::new(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b), ch(a.a, b.a))
}

/// FNA `Color(float, float, float)` ctor: `(uint)Math.Round(MathHelper.Clamp(
/// v, 0f, 1f) * 255f)` — banker's rounding, not truncation (A01-0056). The
/// Chillet dust bases (`Player.cs:21527-21530`, `:45512-45515`):
/// `(0.9, 0.7, 1.0)` → (230, 178, 255), `(1.0, 0.7, 0.5)` → (255, 178, 128).
pub(crate) fn chillet_base_color(warm: bool) -> Color {
    let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8;
    if warm {
        Color::new(f(1.0), f(0.7), f(0.5), 255)
    } else {
        Color::new(f(0.9), f(0.7), f(1.0), 255)
    }
}

/// `:21504-21532` — the Chillet trail: the direction-flip abort is the tick's
/// (it queues nothing); the surviving arm feeds the centre light
/// (`Lighting.AddLight`, no draws — the `entity_lights` convention) and spawns
/// 8 type-306 puffs at `(x + direction*80, y + 12)`, box `width × (height-20)`.
/// Post: `velocity *= 1.5`, `scale *= 1 + Next(40)*0.01`, `fadeIn = 0.5 +
/// Next(20)*0.01`, `noGravity`, `velocity.X += direction*1.5`, then the
/// `NextFloat` colour cube-lerp toward White (the warm base on mounts 63/65).
fn dash_trail_chillet(app: &mut App, b: &DashDust) {
    // `:21514` — the mount-type colour pick; `Lighting.AddLight(Vector2, …)`
    // truncates the centre per axis (`Lighting.cs:144-147`).
    let warm = b.mount == 63 || b.mount == 65;
    let rgb = if warm { [0.6, 0.3, 0.1] } else { [0.5, 0.1, 0.6] };
    let cx = b.x + b.width * 0.5;
    let cy = b.y + b.height * 0.5;
    app.entity_lights.add((cx / 16.0) as i32, (cy / 16.0) as i32, rgb);
    let base = chillet_base_color(warm); // A01-0056 — `new Color(1f, 0.7f, 0.5f)` / `(0.9f, 0.7f, 1f)`.
    for num36 in 0..8 {
        let idx = nd(
            app,
            Vec2::new(b.x + b.facing as f32 * 80.0, b.y + 12.0),
            b.width as i32,
            b.height as i32 - 20,
            306,
            0.0,
            0.0,
            100,
            Color::default(),
            1.0,
        );
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let d = app.dust.slot_mut(idx);
        d.velocity *= 1.5;
        d.scale *= 1.0 + rng.next_max(40) as f32 * 0.01;
        d.fade_in = 0.5 + rng.next_max(20) as f32 * 0.01;
        d.no_gravity = true;
        d.velocity.x += b.facing as f32 * 1.5;
        let num38 = rng.next_float();
        d.color = lerp_color(base, Color::WHITE, num38 * num38 * num38);
        mount_dash_adjust(app, b, idx, num36);
    }
}

/// The dash-start burst's shared post-arms (`:21584-21587`, `:21639-21642`):
/// the ±5 position jitter (two draws), `velocity *= 0.2`, the scale roll.
fn start_jitter(app: &mut App, idx: usize) {
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    let d = app.dust.slot_mut(idx);
    d.position.x += rng.next_range(-5, 6) as f32;
    d.position.y += rng.next_range(-5, 6) as f32;
    d.velocity *= 0.2;
    d.scale *= 1.0 + rng.next_max(20) as f32 * 0.01;
}

/// `:21581-21588` — the Tabi start: 20 type-31 puffs over the whole body box,
/// scale 2. Then the two type-31 gore siblings (`:21589-21596`): type
/// `Next(61,64)` + the two `NewGore` kicks + the two `Next(-50,51)` velocity
/// post-writes per gore; the gore bodies are deferred.
///
/// RETIRED (W4-g17 keep-one): the live replay is
/// `player_gore_b::dash_launch_gores`; this copy is kept as the port record.
#[allow(dead_code)]
fn dash_start_tabi(app: &mut App, b: &DashDust) {
    for _ in 0..20 {
        let idx = nd(
            app,
            Vec2::new(b.x, b.y),
            b.width as i32,
            b.height as i32,
            31,
            0.0,
            0.0,
            100,
            Color::default(),
            2.0,
        );
        start_jitter(app, idx);
    }
    for _ in 0..2 {
        gore_type_draws(app, 61, 64);
        // `:21590-21591` — `velocity.X/Y = Next(-50,51) * 0.01` post-writes.
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let _ = rng.next_range(-50, 51);
        let _ = rng.next_range(-50, 51);
    }
}

/// `:21636-21646` — the Solar start: 20 type-6 puffs, the Tabi shape plus
/// `noGravity` and a flat `fadeIn = 0.5` (no draws beyond the jitter).
fn dash_start_solar(app: &mut App, b: &DashDust) {
    for _ in 0..20 {
        let idx = nd(
            app,
            Vec2::new(b.x, b.y),
            b.width as i32,
            b.height as i32,
            6,
            0.0,
            0.0,
            100,
            Color::default(),
            2.0,
        );
        start_jitter(app, idx);
        let d = app.dust.slot_mut(idx);
        d.no_gravity = true;
        d.fade_in = 0.5;
    }
}

/// `Vector2.Normalize` (FNA/MonoGame): `1f / (float)Math.Sqrt(X*X + Y*Y)` then
/// the two component products — the `bow_launch::safe_normalize` sequence but
/// WITHOUT the zero/NaN fallback, so the zero vector yields `0 * +inf = NaN`
/// exactly like `Entity.DirectionTo` (`Entity.cs:205-208`).
#[inline]
fn vector2_normalize(v: Vec2) -> Vec2 {
    let inv = 1.0 / ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
    Vec2::new(v.x * inv, v.y * inv)
}

/// `:21662-21673` — the Vortex start: 20 puffs, type rolled per puff from
/// `{68, 69, 70}`, scale 1.5. Post: the ±5 jitter, then the velocity REPLACED
/// by `base.DirectionTo(dust.position) * 2` (`Entity.cs:205-208` — the
/// centre-relative normalise), the scale roll, `fadeIn = 0.5 + Next(20)*0.01`,
/// `noGravity`.
fn dash_start_vortex(app: &mut App, b: &DashDust) {
    let center = Vec2::new(b.x + b.width * 0.5, b.y + b.height * 0.5);
    for _ in 0..20 {
        let ty = {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            [68, 69, 70][rng.next_max(3) as usize]
        };
        let idx = nd(
            app,
            Vec2::new(b.x, b.y),
            b.width as i32,
            b.height as i32,
            ty,
            0.0,
            0.0,
            100,
            Color::default(),
            1.5,
        );
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let d = app.dust.slot_mut(idx);
        d.position.x += rng.next_range(-5, 6) as f32;
        d.position.y += rng.next_range(-5, 6) as f32;
        // `Entity.DirectionTo` is `Vector2.Normalize(dst - Center)`; the zero
        // vector gives `0 * (1/0) = NaN` (`Entity.cs:205-208`, `:21668`). The
        // ±5 jitter CAN land exactly on `Center` (for the 20x42 box the spawn
        // is `Next(16)+4+j` / `Next(38)+4+j`, so P = 1/608 per puff), so the
        // NaN arm is kept, matching the C#.
        let delta = d.position - center;
        d.velocity = vector2_normalize(delta) * 2.0;
        d.scale *= 1.0 + rng.next_max(20) as f32 * 0.01;
        d.fade_in = 0.5 + rng.next_max(20) as f32 * 0.01;
        d.no_gravity = true;
    }
}

/// Drain the fast-run trail (`Player.SpawnFastRunParticles`,
/// `Player.cs:20336-20430`). The tick picked the arm and snapshotted the
/// box/velocity; the foot-line offset is `y + height` (the gravDir == -1
/// fold collapses to 0). Called right after the footstep sound drain so the
/// sound-then-dust order matches the source.
pub(crate) fn drain_fast_run(app: &mut App, b: FastRunDust) {
    match b.arm {
        FastRunArm::WingsRocket => fast_run_wings_rocket(app, &b),
        FastRunArm::Sail => fast_run_sail(app, &b),
        FastRunArm::Desert => fast_run_desert(app, &b),
        FastRunArm::Cold => fast_run_cold(app, &b),
        FastRunArm::Fairy => fast_run_fairy(app, &b),
        FastRunArm::Hellfire => fast_run_hellfire(app, &b),
        FastRunArm::Plain => fast_run_plain(app, &b),
    }
}

/// The foot-line spawn box shared by most arms: `(x-4, y+height)`,
/// `width+8 × 4`, speed `(-vx*0.5, vy*0.5)`.
fn foot_pos(b: &FastRunDust) -> Vec2 {
    Vec2::new(b.x - 4.0, b.y + b.height)
}

/// `:20348-20356` — wings-3 / rocket-6: two type-186 puffs, alpha 50, scale
/// 1.5; the first's velocity ×0.025, the second's ×0.2.
fn fast_run_wings_rocket(app: &mut App, b: &FastRunDust) {
    for fold in [0.025f32, 0.2] {
        let idx = nd(
            app,
            foot_pos(b),
            b.width as i32 + 8,
            4,
            186,
            -b.vx * 0.5,
            b.vy * 0.5,
            50,
            Color::default(),
            1.5,
        );
        app.dust.slot_mut(idx).velocity *= fold;
    }
}

/// `:20357-20371` — sailDash: four type-253 puffs over the whole body box at
/// `(x-4, y)`, alpha 100, scale 1.5. Post: `noGravity`, velocity ×0.2 per
/// axis, `scale += Next(-5,3)*0.1`, then the DEAD `vector` draws
/// (`Next(-100,101)`×2 + `Next(81)` — normalised/scaled, never read).
fn fast_run_sail(app: &mut App, b: &FastRunDust) {
    for _ in 0..4 {
        let idx = nd(
            app,
            Vec2::new(b.x - 4.0, b.y),
            b.width as i32 + 8,
            b.height as i32,
            253,
            -b.vx * 0.5,
            b.vy * 0.5,
            100,
            Color::default(),
            1.5,
        );
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let d = app.dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity.x *= 0.2;
        d.velocity.y *= 0.2;
        d.scale += rng.next_range(-5, 3) as f32 * 0.1;
        let _ = rng.next_range(-100, 101);
        let _ = rng.next_range(-100, 101);
        let _ = rng.next_max(81);
    }
}

/// `:20372-20378` — desertDash: one type-32 `NewDustDirect` at the foot line,
/// default alpha/scale. Post: velocity ×0.2, `velocity.Y -= gravDir*2`
/// (gravDir 1 → −2). The Direct wrapper zeroes a NaN velocity (never here).
fn fast_run_desert(app: &mut App, b: &FastRunDust) {
    let ctx = app.spawn_ctx();
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    let idx = app.dust.new_dust_direct(
        rng,
        &ctx,
        &app.world,
        foot_pos(b),
        b.width as i32 + 8,
        4,
        32,
        -b.vx * 0.5,
        b.vy * 0.5,
        0,
        Color::default(),
        1.0,
    );
    let d = app.dust.slot_mut(idx);
    d.velocity *= 0.2;
    d.velocity.y -= 2.0;
}

/// `:20379-20391` — coldDash: two type-76 puffs, alpha 0, scale 1.35. The
/// first spawns at `(x, y+height+gfxOffY)` box `width/2 × 6`, the second at
/// `(x+width/2, …)`. Post: `scale *= 1 + Next(20,40)*0.01`, `noGravity`,
/// `noLight`, velocity ×0.001 then `velocity.Y -= 0.003`.
fn fast_run_cold(app: &mut App, b: &FastRunDust) {
    for j in 0..2 {
        // `:20383` — `(float)(base.width / 2)`: an INTEGER half (F8-7).
        let px = if j != 0 {
            b.x + int_half(b.width)
        } else {
            b.x
        };
        let idx = nd(
            app,
            Vec2::new(px, b.y + b.height + b.gfx_off_y),
            (b.width / 2.0) as i32,
            6,
            76,
            0.0,
            0.0,
            0,
            Color::default(),
            1.35,
        );
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let d = app.dust.slot_mut(idx);
        d.scale *= 1.0 + rng.next_range(20, 40) as f32 * 0.01;
        d.no_gravity = true;
        d.no_light = true;
        d.velocity *= 0.001;
        d.velocity.y -= 0.003;
    }
}

/// `:20392-20413` — fairyBoots: ONE type roll from `{61,61,61,242,64,63}`
/// (`NextFromList`, `Next(6)`) before the loop, then two puffs (k=1 scale 1.5,
/// k=2 scale 1.0), alpha 0. Post: velocity ×1.5; on k=2 `position += velocity`;
/// `noGravity`, `noLightEmittance`.
fn fast_run_fairy(app: &mut App, b: &FastRunDust) {
    let ty = {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        [61, 61, 61, 242, 64, 63][rng.next_max(6) as usize]
    };
    for k in 1..3 {
        let scale = if k == 2 { 1.0 } else { 1.5 };
        let idx = nd(
            app,
            foot_pos(b),
            b.width as i32 + 8,
            4,
            ty,
            -b.vx * 0.5,
            b.vy * 0.5,
            0,
            Color::default(),
            scale,
        );
        let d = app.dust.slot_mut(idx);
        d.velocity *= 1.5;
        if k == 2 {
            d.position += d.velocity;
        }
        d.no_gravity = true;
        d.no_light_emittance = true;
    }
}

/// `:20414-20422` — hellfireTreads: one type-6 puff, alpha 50, scale 2. Post:
/// `velocity.X *= 0.2`, `velocity.Y = -1.5 - NextFloat*0.5`, `fadeIn = 0.5`,
/// `noGravity`. The type-6 tweak chain rides inside `new_dust`.
fn fast_run_hellfire(app: &mut App, b: &FastRunDust) {
    let idx = nd(
        app,
        foot_pos(b),
        b.width as i32 + 8,
        4,
        6,
        -b.vx * 0.5,
        b.vy * 0.5,
        50,
        Color::default(),
        2.0,
    );
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    let d = app.dust.slot_mut(idx);
    d.velocity.x *= 0.2;
    d.velocity.y = -1.5 - rng.next_float() * 0.5;
    d.fade_in = 0.5;
    d.no_gravity = true;
}

/// `:20423-20429` — the plain foot puff: one type-16, alpha 50, scale 1.5.
/// Post: velocity ×0.2 per axis.
fn fast_run_plain(app: &mut App, b: &FastRunDust) {
    let idx = nd(
        app,
        foot_pos(b),
        b.width as i32 + 8,
        4,
        16,
        -b.vx * 0.5,
        b.vy * 0.5,
        50,
        Color::default(),
        1.5,
    );
    let d = app.dust.slot_mut(idx);
    d.velocity.x *= 0.2;
    d.velocity.y *= 0.2;
}

// ---- W4-f3: the DoubleJumpVisuals per-tick trail (`Player.cs:22057-22186`) --

/// Drain the `DoubleJumpVisuals` dust trail (`Player.cs:22057-22186`). Called
/// after the dash dust on the `UpdatePlayers` stream (the C# runs
/// `DoubleJumpVisuals` at `:26952`, right after `DashMovement` `:26942`). The
/// tick snapshotted the box/velocity/jump-counter at the C# read moment; each
/// arm replays its `Dust.NewDust` chain in source order. The queued arms are
/// drained in order: A01-0001, the `isPerformingJump_*` flags are independent
/// sticky bools, so several arms can fire in the same tick.
pub(crate) fn drain_double_jump_dust(app: &mut App, b: DoubleJumpDust) {
    match b.kind {
        ExtraJump::Cloud => dj_cloud(app, &b),
        ExtraJump::Sandstorm => dj_sandstorm(app, &b),
        ExtraJump::Fart => dj_fart(app, &b),
        ExtraJump::Unicorn => dj_unicorn(app, &b),
        ExtraJump::Sail => dj_sail(app, &b),
        ExtraJump::Blizzard => dj_blizzard(app, &b),
        // Santank / WallOfFleshGoat / Basilisk have no DoubleJumpVisuals arm.
        _ => {}
    }
}

/// `:22059-22069` — the Cloud's one type-16 puff, box `(width+8)×4` at
/// `(x-4, y+height)`, speed `(-vx*0.5, vy*0.5)`, alpha 100, scale 1.5. Post:
/// the Fart-style velocity arms (no RNG).
fn dj_cloud(app: &mut App, b: &DoubleJumpDust) {
    let pos = Vec2::new(b.x - 4.0, b.y + b.height);
    let idx = nd(
        app,
        pos,
        b.width as i32 + 8,
        4,
        16,
        -b.vx * 0.5,
        b.vy * 0.5,
        100,
        Color::default(),
        1.5,
    );
    let d = app.dust.slot_mut(idx);
    d.velocity.x = d.velocity.x * 0.5 - b.vx * 0.1;
    d.velocity.y = d.velocity.y * 0.5 - b.vy * 0.3;
}

/// `:22070-22091` — the Sandstorm's 3 type-124 puffs, box `width×32` at
/// `(x, y+height/2)`, speed `(vx*0.3, vy*0.3)`, alpha 150, scale `1*num4`
/// where `num4 = (jump/75 + 1)/2`. Post: `velocity *= 0.5*num4`,
/// `fadeIn = 1.5*num4`. The `Gore.NewGore` sibling (`:22085-22090`, the
/// `miscCounter % 3 == 0` arm) spawns its 220-222 body through
/// `GorePool::new_gore` (a08-pd02-1) with the type draw `Next(220,223)`
/// on this stream.
fn dj_sandstorm(app: &mut App, b: &DoubleJumpDust) {
    let num4 = (b.jump as f32 / 75.0 + 1.0) / 2.0;
    // `:22080`: `(float)(num3 / 2)` — INTEGER half (the wall-corner class;
    // gravDir 1 so num3 = height). KEEP-E1's int form (W4-f3 seal).
    let pos = Vec2::new(b.x, b.y + int_half(b.height));
    for _ in 0..3 {
        let idx = nd(
            app,
            pos,
            b.width as i32,
            32,
            124,
            b.vx * 0.3,
            b.vy * 0.3,
            150,
            Color::default(),
            num4,
        );
        let d = app.dust.slot_mut(idx);
        d.velocity *= 0.5 * num4;
        d.fade_in = 1.5 * num4;
    }
    // W4-f3 seal (KEEP-E1) — `:22085-22090`: the Sandstorm gore sibling. When
    // the `miscCounter % 3 == 0` gate fires, `Gore.NewGore` spawns at
    // `(x + width/2 - 18, y + height/2)` (integer halves) with velocity
    // `(-vx, -vy)`, type `Next(220, 223)`, scale `num4`; then
    // `velocity = velocity * 0.3f * num4` and `alpha = 100` (a08-pd02-1).
    // Routing through `GorePool::new_gore` also spends the two `NewGore`
    // velocity kicks (`Gore.cs:1401-1402`), so the draw count/order is
    // unchanged (the pre-fix replay drew only the two kicks).
    if b.sandstorm_gore_gate {
        let ty = app
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .next_range(220, 223);
        let gpos = Vec2::new(b.x + int_half(b.width) - 18.0, b.y + int_half(b.height));
        let gi = app.gore.new_gore(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            &app.world,
            gpos,
            Vec2::new(-b.vx, -b.vy),
            ty,
            num4,
        );
        let g = app.gore.slot_mut(gi);
        g.velocity = Vec2::new(b.vx, b.vy) * 0.3 * num4;
        g.alpha = 100;
    }
}

/// `:22092-22103` — the Fart's one type-188 puff, the Cloud shape plus a final
/// `velocity *= 0.5` (no RNG).
fn dj_fart(app: &mut App, b: &DoubleJumpDust) {
    let pos = Vec2::new(b.x - 4.0, b.y + b.height);
    let idx = nd(
        app,
        pos,
        b.width as i32 + 8,
        4,
        188,
        -b.vx * 0.5,
        b.vy * 0.5,
        100,
        Color::default(),
        1.5,
    );
    let d = app.dust.slot_mut(idx);
    d.velocity.x = d.velocity.x * 0.5 - b.vx * 0.1;
    d.velocity.y = d.velocity.y * 0.5 - b.vy * 0.3;
    d.velocity *= 0.5;
}

/// `:22104-22112` — the Unicorn's one puff of a rolled type
/// (`SelectRandom(176,177,179)` — a `Next(3)` BEFORE the `NewDust` internals),
/// box `width×height` at `position`. Post: `velocity = Zero`, `noGravity`,
/// `scale = 0.5 + NextFloat*0.8`, `fadeIn = 1 + NextFloat*2`.
fn dj_unicorn(app: &mut App, b: &DoubleJumpDust) {
    let ty = {
        let r = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        [176, 177, 179][r.next_max(3) as usize]
    };
    let idx = nd(
        app,
        Vec2::new(b.x, b.y),
        b.width as i32,
        b.height as i32,
        ty,
        0.0,
        0.0,
        0,
        Color::default(),
        1.0,
    );
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    let d = app.dust.slot_mut(idx);
    d.velocity = Vec2::ZERO;
    d.no_gravity = true;
    d.scale = 0.5 + rng.next_float() * 0.8;
    d.fade_in = 1.0 + rng.next_float() * 2.0;
}

/// `:22113-22142` — the Sail's 1-or-2 type-253 puffs (`num9 = 2` while
/// `jump > 0`, else 1), box `width×12` at `(x, y+height-6)`, speed
/// `(vx*0.3, vy*0.3)`, alpha 100, scale 1.5. Per puff: `scale += Next(-5,3)*0.1`,
/// then `scale *= 0.8` (jump <= 0) or `velocity -= base.velocity/5` (jump > 0),
/// `noGravity`, then the DEAD `vector` draws `Next(-100,101)`×2 + `Next(81)`.
fn dj_sail(app: &mut App, b: &DoubleJumpDust) {
    let num9 = if b.jump > 0 { 2 } else { 1 };
    let pos = Vec2::new(b.x, b.y + b.height - 6.0);
    for _ in 0..num9 {
        let idx = nd(
            app,
            pos,
            b.width as i32,
            12,
            253,
            b.vx * 0.3,
            b.vy * 0.3,
            100,
            Color::default(),
            1.5,
        );
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let d = app.dust.slot_mut(idx);
        d.scale += rng.next_range(-5, 3) as f32 * 0.1;
        if b.jump <= 0 {
            d.scale *= 0.8;
        } else {
            d.velocity -= Vec2::new(b.vx, b.vy) / 5.0;
        }
        d.no_gravity = true;
        // The dead `vector` local (`:22138-22140`): three draws, no effect.
        let _ = rng.next_range(-100, 101);
        let _ = rng.next_range(-100, 101);
        let _ = rng.next_max(81);
    }
}

/// `:22143-22185` — the Blizzard's three type-76 loops (2 + 3 + 3), box
/// `width×12` at `(x, y+height-6)`, speed `(vx*0.3, vy*0.3)`. Loop 1:
/// `velocity *= 0.1`, `± base.velocity*0.03` (k==0 add / else subtract),
/// `- base.velocity*0.1`, `noGravity`, `noLight`. Loops 2/3: `fadeIn = 1.5`,
/// `velocity *= 0.6`, `± base.velocity*0.8`, `noGravity`, `noLight`.
fn dj_blizzard(app: &mut App, b: &DoubleJumpDust) {
    let pos = Vec2::new(b.x, b.y + b.height - 6.0);
    let v = Vec2::new(b.vx, b.vy);
    for k in 0..2 {
        let idx = nd(app, pos, b.width as i32, 12, 76, b.vx * 0.3, b.vy * 0.3, 0, Color::default(), 1.0);
        let d = app.dust.slot_mut(idx);
        d.velocity *= 0.1;
        if k == 0 {
            d.velocity += v * 0.03;
        } else {
            d.velocity -= v * 0.03;
        }
        d.velocity -= v * 0.1;
        d.no_gravity = true;
        d.no_light = true;
    }
    for _ in 0..3 {
        let idx = nd(app, pos, b.width as i32, 12, 76, b.vx * 0.3, b.vy * 0.3, 0, Color::default(), 1.0);
        let d = app.dust.slot_mut(idx);
        d.fade_in = 1.5;
        d.velocity *= 0.6;
        d.velocity += v * 0.8;
        d.no_gravity = true;
        d.no_light = true;
    }
    for _ in 0..3 {
        let idx = nd(app, pos, b.width as i32, 12, 76, b.vx * 0.3, b.vy * 0.3, 0, Color::default(), 1.0);
        let d = app.dust.slot_mut(idx);
        d.fade_in = 1.5;
        d.velocity *= 0.6;
        d.velocity -= v * 0.8;
        d.no_gravity = true;
        d.no_light = true;
    }
}

// ---- W4-f3: the petrify-transition burst (`Player.cs:25406-25413`) ----------

// ---- W4-f3: the wall-climb/wallslide dust (`Player.cs:21819-21991`) ---------

/// Drain the wall-climb/wallslide puff (`Player.WallClimbMovement`
/// `Player.cs:21819`/`:21843`/`:21894`, `WallslideMovement` `:21955`/`:21991` —
/// all five sites share the same chain). One type-31 `Dust.NewDust`, box 8×8
/// at the wall-side body corner `(x + width/2 + (width/2 - 4)*slideDir,
/// y + height/2 + (height/2 - 4)*gravDir)` — INTEGER halves (`:21819` casts
/// the int division; the g66 keep-one form), gravDir 1. Post-arms in source
/// order: `slideDir < 0 → position.X -= 10`, the `gravDir < 0 → Y -= 12` fold
/// (dead, gravDir 1), `velocity *= 0.1`, `scale *= 1.2`, `noGravity`, the
/// dropped `cShoe` shader, then the Rat's `scale *= 0.5` (`flag`). The
/// suppression probe (the Rat climbing into a ceiling) ran on the tick side.
pub(crate) fn drain_wall_dust(app: &mut App, b: WallDust) {
    // W4-f3 retire keep-one (g66 248f0ff4d verdict): the C# corner uses
    // INTEGER halves (`(float)(base.width / 2)`, `:21819`) — float halves
    // drift 0.5 px on odd hitboxes. g66's form adopted.
    let hw = b.width as i32 / 2;
    let hh = b.height as i32 / 2;
    let pos = Vec2::new(
        b.x + hw as f32 + (hw - 4) as f32 * b.slide_dir as f32,
        b.y + hh as f32 + (hh - 4) as f32,
    );
    let idx = nd(app, pos, 8, 8, 31, 0.0, 0.0, 0, Color::default(), 1.0);
    let d = app.dust.slot_mut(idx);
    if b.slide_dir < 0 {
        d.position.x -= 10.0;
    }
    d.velocity *= 0.1;
    d.scale *= 1.2;
    d.no_gravity = true;
    if b.rat_mount {
        d.scale *= 0.5;
    }
}

// ---- W4-f3: the Vortex-stealth transition ring (`Player.cs:26056-26075`) ----

/// Drain the Vortex-stealth transition ring (`Player.cs:26056-26075`). TWO
/// independent `Next(2)` gates, each drawing only on a 0:
/// * the type-229 outer ring (`:26056-26065`): `UnitY.RotatedByRandom(2π)`
///   (TWO `NextDouble`, left first — `Utils.cs:1777-1780`), `NewDust` at
///   `Center - vector*30` (box 0×0), then `noGravity`, `position = Center -
///   vector*Next(5,11)`, `velocity = vector.RotatedBy(π/2)*4`,
///   `scale = 0.5 + NextFloat`, `fadeIn = 0.5`;
/// * the type-240 inner ring (`:26066-26075`): a fresh spin, `NewDust` at
///   `Center - vector2*30`, `noGravity`, `position = Center - vector2*12`,
///   `velocity = vector2.RotatedBy(-π/2)*2`, `scale = 0.5 + NextFloat`,
///   `fadeIn = 0.5`.
/// The `flag11` gate (the stealth value changed without clamping) ran on the
/// tick side; a refused gate spends NO draws (the C# `if` short-circuits).
pub(crate) fn drain_vortex_stealth(app: &mut App, b: VortexStealthDust) {
    let center = Vec2::new(b.cx, b.cy);
    let tau = 6.2831854820251465f64;
    let half_pi = 1.5707963705062866f64;
    // `:26056`: the outer gate.
    if app.rngs.stream(crate::app::RngKey::UpdatePlayers).next_max(2) == 0 {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let angle = rng.next_double() * tau - rng.next_double() * tau;
        let vector = crate::bow_launch::rotated_by(Vec2::new(0.0, 1.0), angle);
        let idx = nd(app, center - vector * 30.0, 0, 0, 229, 0.0, 0.0, 0, Color::default(), 1.0);
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let radius = rng.next_range(5, 11) as f32;
        let scale = 0.5 + rng.next_float();
        let d = app.dust.slot_mut(idx);
        d.no_gravity = true;
        d.position = center - vector * radius;
        d.velocity = crate::bow_launch::rotated_by(vector, half_pi) * 4.0;
        d.scale = scale;
        d.fade_in = 0.5;
    }
    // `:26066`: the inner gate.
    if app.rngs.stream(crate::app::RngKey::UpdatePlayers).next_max(2) == 0 {
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let angle = rng.next_double() * tau - rng.next_double() * tau;
        let vector2 = crate::bow_launch::rotated_by(Vec2::new(0.0, 1.0), angle);
        let idx = nd(app, center - vector2 * 30.0, 0, 0, 240, 0.0, 0.0, 0, Color::default(), 1.0);
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let scale = 0.5 + rng.next_float();
        let d = app.dust.slot_mut(idx);
        d.no_gravity = true;
        d.position = center - vector2 * 12.0;
        d.velocity = crate::bow_launch::rotated_by(vector2, -half_pi) * 2.0;
        d.scale = scale;
        d.fade_in = 0.5;
    }
}

/// Drain the Stardust Guardian rest-spot dust ring (`Player.cs:57767-57781`):
/// `if (stardustGuardian && HasMinionRestTarget)` emits three type-135 dusts
/// around `MinionRestTargetPoint` at
/// `(miscCounter/150 * 2π + 2π/3 * i).ToRotationVector2() * 4f`, each with
/// `noGravity`, zero velocity, `noLight`, alpha 100 and scale 1.5. Each
/// `Dust.NewDust` rolls the six default draws plus the type-135 extra
/// `Next(-10, 6)` (`Dust.cs:221-224`) = 7 `UpdatePlayers` draws × 3. The
/// `cPet` secondary shader is a dropped draw-side field (`particles.rs:125`).
pub(crate) fn drain_stardust_guardian_dust(app: &mut App, b: StardustGuardianDust) {
    let point = Vec2::new(b.x, b.y);
    let num = b.misc_counter as f32 / 150.0;
    let num2 = std::f32::consts::PI * 2.0 / 3.0;
    for i in 0..3 {
        let idx = nd(app, point, 0, 0, 135, 0.0, 0.0, 100, Color::default(), 1.5);
        let d = app.dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity = Vec2::ZERO;
        d.no_light = true;
        let angle = num * (std::f32::consts::PI * 2.0) + num2 * i as f32;
        // `ToRotationVector2` (`Utils.cs:1733-1736`): double cos/sin of the
        // widened f32 angle, cast back (A01-0057).
        d.position = point + crate::orchestrator_dust::to_rotation_vector2(angle) * 4.0;
    }
}

/// Drain the petrify-transition burst (`Player.cs:25406-25413`): 20 type-1
/// puffs over the player box, each followed by a `Next(2)` that sets
/// `noGravity` on a 0. The C# plays `PlaySound(0)` at `position` (`:25405`)
/// BEFORE the loop; the sound is a cited seam (the port's stoned hurt rides
/// `hurt_inner`'s own cue), so the drain replays only the dust chain.
pub(crate) fn drain_stoned_dust(app: &mut App, b: StonedDust) {
    let pos = Vec2::new(b.x, b.y);
    for _ in 0..20 {
        let idx = nd(
            app,
            pos,
            b.width as i32,
            b.height as i32,
            1,
            0.0,
            0.0,
            0,
            Color::default(),
            1.0,
        );
        let roll = app
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .next_max(2);
        if roll == 0 {
            app.dust.slot_mut(idx).no_gravity = true;
        }
    }
}

// ---- W4-f3: the CheckDrowning bubble (`Player.cs:23454-23487`) --------------

/// Replays the six inline `Dust.NewDust` default-block draws (`pre`) of a
/// queued `StickyDust` without letting the pressure-band roll (`Dust.cs:121-
/// 155`) consume them. The old `ReplayDustRng` fed `pre` to every `next_max`/
/// `next_range`, so a crowded pool spent `pre[0]` on the band roll and then
/// served the remaining values under foreign bounds (AUDIT-5 C0344). Here the
/// (optional) band roll draws from the live `UpdatePlayers` stream at its own
/// bound, and `pre` is consumed only by the six default-block calls; any
/// further draw (ChildSafety / per-type tweak) falls through to the live
/// stream, matching the C# order.
struct StickyReplayRng<'a> {
    pre: [i32; 6],
    idx: usize,
    band_draw_pending: bool,
    live: &'a mut tr_core::UnifiedRandom,
}

impl<'a> StickyReplayRng<'a> {
    fn new(pre: [i32; 6], band_draw_pending: bool, live: &'a mut tr_core::UnifiedRandom) -> Self {
        Self {
            pre,
            idx: 0,
            band_draw_pending,
            live,
        }
    }

    fn next_pre(&mut self) -> Option<i32> {
        if self.idx < self.pre.len() {
            let v = self.pre[self.idx];
            self.idx += 1;
            Some(v)
        } else {
            None
        }
    }
}

impl tr_core::particles::DustRng for StickyReplayRng<'_> {
    fn next_max(&mut self, max: i32) -> i32 {
        if self.band_draw_pending {
            self.band_draw_pending = false;
            return self.live.next_max(max);
        }
        match self.next_pre() {
            Some(v) => v,
            None => self.live.next_max(max),
        }
    }

    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        // The pressure bands only ever call `Next(max)`; `pre` values are
        // already bound to the default-block ranges.
        match self.next_pre() {
            Some(v) => v,
            None => self.live.next_range(min, max),
        }
    }

    fn next_float(&mut self) -> f32 {
        self.live.next_float()
    }
}

/// Whether `DustPool::new_dust` will roll a pressure-band draw for the puff's
/// first free slot (`Dust.cs:121-155`). `Honey/new_dust` walks the same slot
/// list from index 0 and takes the first inactive slot; the band applies when
/// that index is above `0.5 * maxDustToDraw` (the `<= 0.5` arm only resets
/// `dCount` and draws nothing).
fn sticky_band_draw_pending(app: &App, ctx: &tr_core::particles::SpawnCtx) -> bool {
    let n = app
        .dust
        .slots()
        .len()
        .saturating_sub(1)
        .min(tr_core::particles::DUST_SENTINEL);
    let first_free = app.dust.slots()[..n].iter().position(|d| !d.active);
    match first_free {
        Some(i) => i as f64 > ctx.max_dust_to_draw as f64 * 0.5,
        None => false,
    }
}

/// Drain one queued `StickyMovement` / `CheckDrowning` dust puff
/// (`Player.cs:23079-23170`, `:23487`): the `NewDust` on `UpdatePlayers`, then
/// — only for the honey-puff arm (`post_arms`) — the `Next(0,6)` scale,
/// `velocity *= 0.1` and `noGravity` (`Player.cs:23080-23100`). The live sticky
/// drain (`world_sim/player.rs`) calls this, so the `CheckDrowning` bubble
/// (`kind: 34`, `(width-8)×8`, scale 1.2, `post_arms: false`) and the honey
/// puffs share ONE implementation.
pub(crate) fn drain_sticky_dust(app: &mut App, puff: crate::player::StickyDust) {
    let idx = if let Some(pre) = puff.draws {
        // c4946: the six `Dust.NewDust` default-block draws were taken inline at
        // the C# call site (`Collision.cs:3414-3416`, `Player.cs:23205-23213`);
        // replay them here while the pressure-band roll (`Dust.cs:121-155`)
        // stays on the live `UpdatePlayers` stream with its own bound (C0344).
        let ctx = app.spawn_ctx();
        let band_pending = sticky_band_draw_pending(app, &ctx);
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let mut replay = StickyReplayRng::new(pre, band_pending, rng);
        app.dust.new_dust(
            &mut replay,
            &ctx,
            &app.world,
            puff.pos,
            puff.w,
            puff.h,
            puff.kind,
            0.0,
            0.0,
            if puff.post_arms { 50 } else { 0 },
            Color::default(),
            puff.scale,
        )
    } else {
        nd(
            app,
            puff.pos,
            puff.w,
            puff.h,
            puff.kind,
            0.0,
            0.0,
            if puff.post_arms { 50 } else { 0 },
            Color::default(),
            puff.scale,
        )
    };
    if !puff.post_arms {
        return;
    }
    // `Player.cs:23206`/`:23213`: the `Next(0,6)` scale, the ×0.1 velocity and
    // `noGravity` (the roll was taken inline alongside `draws` when present).
    let roll = if puff.draws.is_some() {
        puff.post_roll as f32 * 0.1
    } else {
        app.rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .next_range(0, 6) as f32
            * 0.1
    };
    let slot = app.dust.slot_mut(idx);
    slot.scale += roll;
    slot.velocity *= 0.1;
    slot.no_gravity = true;
}

// ---- W4-f3: MakeFloorDust (`Player.cs:23966-24219`) -------------------------

/// The floor-tile → dust-type map (`Player.cs:24012-24096`), default 76.
fn floor_dust_type(kind: i32, frame_y: i32) -> i32 {
    let platform49 = kind == 19 && frame_y / 18 == 49;
    match kind {
        666 | 712 => 322,
        53 => 32,
        189 => 16,
        19 if platform49 => 16,
        717 => 326,
        718 => 327,
        719 => 328,
        0 => 0,
        123 => 53,
        57 => 36,
        112 => 14,
        234 => 122,
        116 => 51,
        196 | 460 => 108,
        193 | 197 => 4,
        195 | 199 => 5,
        229 => 153,
        371 => 243,
        25 => 37,
        _ => 76,
    }
}

/// The floor-dust allow-list (`Player.cs:23995-23999`): the kinds that spawn
/// dust at all (the platform-49 carve-out included).
fn floor_dust_allowed(kind: i32, frame_y: i32) -> bool {
    let platform49 = kind == 19 && frame_y / 18 == 49;
    matches!(
        kind,
        147 | 25 | 53 | 189 | 0 | 123 | 57 | 112 | 116 | 196 | 193 | 195 | 197
            | 199 | 229 | 234 | 371 | 460 | 666 | 712 | 717 | 718 | 719
    ) || platform49
}

/// `Player.cs:23984-23988` — the ShimmerBlock `movementVector`:
/// `NextVector2Circular(0.8, 0.8)` (`NextVector2Unit`'s `NextFloat` angle
/// times the magnitude `NextFloat`, `Utils.cs:1288-1296`) with the Y flip
/// into `<= 0` (`if (movementVector.Y > 0f) movementVector.Y *= -1f`).
fn shimmer_block_movement(app: &mut App) -> Vec2 {
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    let angle = rng.next_float() * std::f32::consts::TAU;
    // `Utils.cs:1733-1736` — `(float)Math.Cos(f)` / `(float)Math.Sin(f)`:
    // double trig cast down to f32, not f32 trig.
    let c = (angle as f64).cos() as f32;
    let s = (angle as f64).sin() as f32;
    let mut movement = Vec2::new(c, s) * 0.8 * rng.next_float();
    if movement.y > 0.0 {
        movement.y *= -1.0;
    }
    movement
}

/// Drain the `MakeFloorDust` request (`Player.cs:23966-24219`). The shimmer-block
/// orchestrator arm (`:23968-23994`, tiles 659/667) draws its gates here and
/// dispatches `ParticleOrchestraType.ShimmerBlock` to
/// `orchestrator_dust::shimmer_block` (`Spawn_ShimmerBlock`, `:2358-2377`); its
/// `FadingParticle` is the documented particle-renderer skip, its three
/// `NextFloat` draws are consumed here. The `Item177` landing cue (`:24006`) is
/// an audio seam. The per-iteration gate rolls + the `Dust.NewDust` chain ride
/// the `UpdatePlayers` stream in source order.
pub(crate) fn drain_floor_dust(app: &mut App, b: FloorDust) {
    // a08-pd02-2 — `:23968-23994`: the 659/667 shimmer-block arm runs BEFORE
    // the allow-list (the C# order) and then falls into that allow-list, which
    // rejects both kinds (so no MakeFloorDust dust ever follows).
    if b.kind == 659 || b.kind == 667 {
        let flag = if b.falling {
            true
        } else {
            // `:23974`: `Next(100) > |vx|/3 * 50` refuses the particle.
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            (rng.next_max(100) as f32) <= (b.vx.abs() / 3.0) * 50.0
        };
        if flag {
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            // `:23983`: `positionInWorld` = the bottom position + two
            // `NextFloat()` offsets (width ×, 6 ×).
            let _pos = Vec2::new(
                b.x + b.width * rng.next_float(),
                b.y + b.height - 2.0 + 6.0 * rng.next_float(),
            );
            // `:23984-23988`: `NextVector2Circular(0.8, 0.8)` =
            // `NextVector2Unit`'s `NextFloat` (one) times the magnitude
            // `NextFloat` (one) (`Utils.cs:1288-1296`), then the Y flip into
            // the upper half-plane.
            let _movement = shimmer_block_movement(app);
            // `:23989-23993` -> `RequestParticleSpawn(clientOnly: true,
            // ShimmerBlock, { PositionInWorld = _pos, MovementVector =
            // _movement }, whoAmI)` -> `SpawnParticlesDirect` -> the ported
            // `Spawn_ShimmerBlock` arm (`orchestrator_dust::shimmer_block`,
            // `ParticleOrchestrator.cs:2358-2377`): its hue (`:2370`),
            // rotation (`:2374`) and scale (`:2375`) `NextFloat` draws are the
            // stream contract; the FadingParticle renderer is the skip.
            let _settings = crate::orchestrator_dust::OrchestraSettings {
                position: _pos,
                movement: _movement,
                info: 0,
                invoker: app.local_id as u8,
            };
            crate::orchestrator_dust::shimmer_block(
                &_settings,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
        }
        return;
    }
    if !floor_dust_allowed(b.kind, b.frame_y) {
        return;
    }
    let num2 = if b.falling { 20 } else { 1 };
    for _ in 0..num2 {
        // `:24013-24020`: the 666/712 painted-tile break (no draws).
        if (b.kind == 666 || b.kind == 712) && b.paint != 0 {
            break;
        }
        let num3 = floor_dust_type(b.kind, b.frame_y);
        let mut flag3 = true;
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        // `:24097-24120`: the per-type gate rolls (only the matching arm draws).
        if num3 == 32 && rng.next_max(2) == 0 {
            flag3 = false;
        }
        if num3 == 14 && rng.next_max(2) == 0 {
            flag3 = false;
        }
        if num3 == 51 && rng.next_max(2) == 0 {
            flag3 = false;
        }
        if num3 == 36 && rng.next_max(2) == 0 {
            flag3 = false;
        }
        if num3 == 0 && rng.next_max(3) != 0 {
            flag3 = false;
        }
        if num3 == 53 && rng.next_max(3) != 0 {
            flag3 = false;
        }
        // `:24121-24133`: the per-kind colour.
        let color = match b.kind {
            193 => Color::new(30, 100, 255, 100),
            197 => Color::new(97, 200, 255, 100),
            460 => Color::new(100, 150, 130, 100),
            _ => Color::default(),
        };
        // `:24134-24141`: the walking gate (not falling) — `Next(100)`.
        if !b.falling {
            let num4 = b.vx.abs() / 3.0;
            if rng.next_max(100) as f32 > num4 * 100.0 {
                flag3 = false;
            }
        }
        if !flag3 {
            continue;
        }
        // `:24146-24158`: the clamped vx + the walking-effects gate (no draws).
        let num5 = b.vx.clamp(-6.0, 6.0);
        let walking = b.vx.abs() + b.vy.abs() > 1.0;
        if !(walking || b.falling) {
            continue;
        }
        // `:24159`: the NewDust (6 default draws), then the post-arms.
        let pos = Vec2::new(b.x, b.y + b.height - 2.0);
        let idx = nd(app, pos, b.width as i32, 6, num3, 0.0, 0.0, 50, color, 1.0);
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let d = app.dust.slot_mut(idx);
        if num3 == 76 {
            d.scale += rng.next_max(3) as f32 * 0.1;
            d.no_light = true;
        }
        if matches!(num3, 16 | 108 | 153 | 326 | 327 | 328) {
            d.scale += rng.next_max(6) as f32 * 0.1;
        }
        if num3 == 37 {
            d.scale += 0.25;
            d.alpha = 50;
        }
        if num3 == 5 {
            d.scale += rng.next_range(2, 8) as f32 * 0.1;
        }
        d.no_gravity = true;
        if num3 == 322 {
            if rng.next_max(4) == 0 {
                d.no_gravity = false;
                d.scale *= 1.1;
            } else {
                d.scale *= 1.2;
            }
        }
        if num2 > 1 {
            d.velocity.x *= 1.2;
            d.velocity.y *= 0.8;
            d.velocity.y -= 1.0;
            d.velocity *= 0.8;
            d.scale += rng.next_max(3) as f32 * 0.1;
            // `:24202`: `(float)(base.width / 2)` — INTEGER half (the same
            // int-division class as the wall-puff corner, g66 248f0ff4d). f3's
            // float half drifted 0.5 px on odd widths; e1's make_floor_dust
            // already uses the int form. KEEP-E1's form (W4-f3 seal).
            d.velocity.x = (d.position.x - (b.x + int_half(b.width))) * 0.2;
            if d.velocity.y > 0.0 {
                d.velocity.y *= -1.0;
            }
            d.velocity.x += num5 * 0.3;
        } else {
            d.velocity *= 0.2;
        }
        d.position.x -= num5;
    }
}

// ---- W4-f3: the wing-glide dust trail (`Player.cs:27226-27523`) -------------

/// Drain the wing-glide dust trail (`Player.cs:27226-27523`). The per-wing arms
/// run in source order; the gate rolls ride the `UpdatePlayers` stream even when
/// they refuse. `noLightEmittance = wingsLogic != wings` (`:27222`) is written to
/// the dust by the 34/51/9/29/6/5/4 arms (`:27251`, `:27266`, `:27288`, `:27301`,
/// `:27318`, `:27332`, `:27365`); the 10/26/37 arms leave the `Dust.NewDust`
/// default `false`. The `cWings` shader is a dropped field.
/// The wings-4 arm's `wingFrame` machine (`:27335-27377`) runs in the tick
/// (`wing_glide_frames`); its `Item13` cue is queued on `pending_rocket_sound`
/// and played by the world-sim drain BEFORE this drain (c13841) so its case-2
/// pitch draw precedes the `Next(2)`/`Dust.NewDust` draws.
pub(crate) fn drain_wing_glide(app: &mut App, b: WingGlideDust) {
    // `:27226`: wings 10 — `Next(3) == 0`, one type-76 puff.
    if b.wings == 10 && glide_draw(app, 3) == 0 {
        glide_puff(app, &b, 4, -40, -15.0, 30, 30, 76, 50, 0.6, Color::default(), GlidePost::Fade03, false);
    }
    // `:27240`: wings 34 — the `ShouldDrawWingsThatAreAlwaysAnimated()` gate
    // (`velocity.Y != 0 && grappling[0] <= -1 && (!wet || !ShouldFloatInWater())`
    // + the mount's `CanUseWings`, snapshotted as `always_animated` on the
    // tick) BEFORE the `Next(3) == 0` roll, one type-261 puff. F8-3: the
    // pre-fix gate tested only `vy != 0`, which let a grappling/in-water
    // glide puff spawn and spent the roll the C# short-circuits.
    if b.wings == 34 && b.always_animated && glide_draw(app, 3) == 0 {
        glide_puff(app, &b, 4, -40, -15.0, 30, 30, 261, 50, 0.6, Color::default(), GlidePost::Fade03, true);
    }
    // `:27255`: wings 51 — `Next(5) == 0`, one type-261 puff, colour (230,130,55).
    if b.wings == 51 && glide_draw(app, 5) == 0 {
        glide_puff(app, &b, 4, -40, -15.0, 30, 30, 261, 50, 0.6, Color::new(230, 130, 55, 255), GlidePost::Fade03, true);
    }
    // `:27278`: wings 9 — `Next(3) == 0`, one type-6 puff (offset 8/-40).
    if b.wings == 9 && glide_draw(app, 3) == 0 {
        glide_puff(app, &b, 8, -40, -15.0, 30, 30, 6, 200, 2.0, Color::default(), GlidePost::NoGrav03, true);
    }
    // `:27291`: wings 29 — `Next(3) == 0`, one type-6 puff + the `Next(10)` fade.
    if b.wings == 29 && glide_draw(app, 3) == 0 {
        let idx = glide_spawn(app, &b, 8, -40, -15.0, 30, 30, 6, 100, 2.4, Color::default());
        let fade = glide_draw(app, 10) == 0;
        let d = app.dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 0.3;
        d.no_light_emittance = b.no_light_emittance;
        if fade {
            d.fade_in = 2.0;
        }
    }
    // `:27308-27334`: wings 6 (the `Next(10)` gate) / else wings 5 (the `Next(6)`
    // gate) — the else-if pair.
    if b.wings == 6 {
        if glide_draw(app, 10) == 0 {
            glide_puff(app, &b, 4, -40, -12.0, 30, 20, 55, 200, 1.0, Color::default(), GlidePost::Plain03, true);
        }
    } else if b.wings == 5 && glide_draw(app, 6) == 0 {
        // F8-4 — `:27330`: the wings-5 puff spawns at `base.position.Y`
        // (the TOP of the hitbox), not the shared helper's mid-body line;
        // the C# X is `(float)(base.width / 2)` (INTEGER half).
        let off = if b.facing == 1 { -30.0 } else { 6.0 };
        let pos = Vec2::new(b.x + int_half(b.width) + off, b.y);
        let idx = nd(app, pos, 18, b.height as i32, 58, 0.0, 0.0, 255, Color::default(), 1.2);
        let d = app.dust.slot_mut(idx);
        d.velocity *= 0.3;
        d.no_light_emittance = b.no_light_emittance;
    }
    // `:27335`: wings 4 — the rocket-boots glide puff (the tick queued the
    // `rocketDelay2` Item13 cue on `pending_rocket_sound`; the world-sim drain
    // plays it BEFORE this drain — c13841). The `Next(2)` position pick draws
    // always.
    if b.wings == 4 {
        let mut x3 = b.x + int_half(b.width) + 16.0;
        if b.facing > 0 {
            x3 = b.x + int_half(b.width) - 26.0;
        }
        let mut y3 = b.y + b.height - 18.0;
        if glide_draw(app, 2) == 1 {
            x3 = b.x + int_half(b.width) + 8.0;
            if b.facing > 0 {
                x3 = b.x + int_half(b.width) - 20.0;
            }
            y3 += 6.0;
        }
        let idx = nd(app, Vec2::new(x3, y3), 8, 8, 6, 0.0, 0.0, 100, Color::default(), 1.5);
        let d = app.dust.slot_mut(idx);
        d.velocity.x *= 0.3;
        d.velocity.y += 10.0;
        d.no_gravity = true;
        // `:27222`/`:27251` — `noLightEmittance = wingsLogic != wings`.
        d.no_light_emittance = b.no_light_emittance;
    }
    // `:27426`: wings 26 — one type-217 puff + the `Next(2)` second puff.
    if b.wings == 26 {
        glide_217(app, &b, 6, -30, 217, 18, b.height as i32, 100, 1.4);
        if glide_draw(app, 2) == 0 {
            glide_217(app, &b, -24, 12, 217, 12, (b.height / 2.0) as i32, 100, 1.4);
        }
    }
    // `:27460`: wings 37 — the colour `NextFloat` + the `SelectRandom(31,31,31)`
    // roll, one type-31 puff + the `Next(3)` second puff.
    if b.wings == 37 {
        let t = glide_draw_float(app);
        // `:27462` — `Color.Lerp(Color.Black, Color.White, NextFloat())`: the
        // same per-channel truncation as `lerp_color` (`Color.Lerp` does not
        // round; `MonoGame Color.cs` truncates through the ctor's cast).
        let color = lerp_color(Color::new(0, 0, 0, 255), Color::WHITE, t);
        let _ty = [31, 31, 31][glide_draw(app, 3) as usize]; // the SelectRandom roll
        glide_217(app, &b, 6, -30, 31, 24, b.height as i32, 100, 0.7);
        let _ = color; // the type-55 colour arm is dead (the type is always 31)
        if glide_draw(app, 3) == 0 {
            let _ty2 = [31, 31, 31][glide_draw(app, 3) as usize];
            glide_217(app, &b, -24, 12, 31, 12, (b.height / 2.0) as i32, 140, 0.7);
        }
    }
}

/// One `UpdatePlayers` draw for the wing-glide gates (`Main.rand`), taken
/// without holding the stream borrow across an `app` mutation.
fn glide_draw(app: &mut App, n: i32) -> i32 {
    app.rngs
        .stream(crate::app::RngKey::UpdatePlayers)
        .next_max(n)
}

/// One `UpdatePlayers` float draw (the wings-37 colour lerp).
fn glide_draw_float(app: &mut App) -> f32 {
    app.rngs
        .stream(crate::app::RngKey::UpdatePlayers)
        .next_float()
}

/// The wing-glide post-arm shapes.
#[derive(Clone, Copy)]
enum GlidePost {
    /// `fadeIn = 1.1`, `noGravity`, `noLight`, `velocity *= 0.3`.
    Fade03,
    /// `noGravity`, `velocity *= 0.3`.
    NoGrav03,
    /// `velocity *= 0.3`.
    Plain03,
}

/// Spawn one wing-glide puff at the facing-mirrored offset and apply the post-arm.
/// `emit` carries the C# `dust.noLightEmittance = noLightEmittance` write
/// (`Player.cs:27251`, `:27266`, `:27288`; off for wings 10).
#[allow(clippy::too_many_arguments)]
fn glide_puff(app: &mut App, b: &WingGlideDust, off_l: i32, off_r: i32, dy: f32, w: i32, h: i32, ty: i32, alpha: i32, scale: f32, color: Color, post: GlidePost, emit: bool) {
    let idx = glide_spawn(app, b, off_l, off_r, dy, w, h, ty, alpha, scale, color);
    let d = app.dust.slot_mut(idx);
    match post {
        GlidePost::Fade03 => {
            d.fade_in = 1.1;
            d.no_gravity = true;
            d.no_light = true;
            d.velocity *= 0.3;
        }
        GlidePost::NoGrav03 => {
            d.no_gravity = true;
            d.velocity *= 0.3;
        }
        GlidePost::Plain03 => {
            d.velocity *= 0.3;
        }
    }
    if emit {
        d.no_light_emittance = b.no_light_emittance;
    }
}

/// Spawn one wing-glide puff at `(x + width/2 + offset, y + height/2 + dy)`,
/// the offset mirrored by facing (`direction == 1` takes the right value).
#[allow(clippy::too_many_arguments)]
fn glide_spawn(app: &mut App, b: &WingGlideDust, off_l: i32, off_r: i32, dy: f32, w: i32, h: i32, ty: i32, alpha: i32, scale: f32, color: Color) -> usize {
    let off = if b.facing == 1 { off_r } else { off_l };
    // `:27233`/`:27247` — `(float)(base.width / 2)` and
    // `(float)(base.height / 2)`: INTEGER halves (F8-7).
    let pos = Vec2::new(
        b.x + int_half(b.width) + off as f32,
        b.y + int_half(b.height) + dy,
    );
    nd(app, pos, w, h, ty, 0.0, 0.0, alpha, color, scale)
}

/// The wings-26/37 type-217/31 puff at `(x + width/2 + offset, y)` (the second
/// puff's `y + height/2` gravDir fold collapses to `y`), `noGravity`/`noLight`,
/// `velocity /= 4` then `- base.velocity`.
#[allow(clippy::too_many_arguments)]
fn glide_217(app: &mut App, b: &WingGlideDust, off_l: i32, off_r: i32, ty: i32, w: i32, h: i32, alpha: i32, scale: f32) {
    let off = if b.facing == 1 { off_r } else { off_l };
    // `:27233`/`:27247` — `(float)(base.width / 2)` INTEGER half (F8-7).
    let pos = Vec2::new(b.x + int_half(b.width) + off as f32, b.y);
    let idx = nd(app, pos, w, h, ty, 0.0, 0.0, alpha, Color::default(), scale);
    let d = app.dust.slot_mut(idx);
    d.no_gravity = true;
    d.no_light = true;
    d.velocity /= 4.0;
    d.velocity -= Vec2::new(b.vx, b.vy);
}

// ---- W4-f3: the liquid entry/exit splash dust (`Player.cs:27977-28134`) -----

/// Drain the liquid entry/exit splash dust burst (`Player.cs:27977-28134`). The
/// C# runs the dust loop BEFORE `PlaySound(19)`, so the drain precedes the splash
/// sound on the `UpdatePlayers` stream. The shimmer arms roll a `Next(6)` colour
/// pick per puff; the water arms use `Dust.dustWater()` (the biome water style).
pub(crate) fn drain_splash_dust(app: &mut App, b: SplashDust) {
    match b.arm {
        SplashArm::ShimmerEntry => splash_shimmer(app, &b, 0.8),
        SplashArm::ShimmerExit => splash_shimmer(app, &b, 0.75),
        SplashArm::HoneyEntry | SplashArm::HoneyExit => splash_simple(app, &b, 152, 20, -8.0, -1.0, 1.3, true),
        SplashArm::LavaEntry | SplashArm::LavaExit => splash_simple(app, &b, 35, 20, -8.0, -1.5, 1.3, true),
        SplashArm::WaterEntry => {
            let ty = tr_core::particles::dust_water(b.water_style);
            splash_simple(app, &b, ty, 50, -8.0, -3.0, 0.8, true);
        }
        SplashArm::WaterExit => {
            let ty = tr_core::particles::dust_water(b.water_style);
            splash_simple(app, &b, ty, 50, 0.0, -4.0, 0.8, true);
        }
    }
}

/// The shimmer splash (`:27977-27999` entry / `:28071-28093` exit): 50 type-308
/// puffs at `(x-6, y+height/2)`, box `(width+12)×24`, `velocity.Y -= 4`,
/// `velocity.X *= 2.5`, scale 0.8 (entry) / 0.75 (exit), noGravity, then a
/// `Next(6)` colour pick (0 → (255,255,210), 1 → (190,245,255), 2 → (255,150,255),
/// else (190,175,255)).
fn splash_shimmer(app: &mut App, b: &SplashDust, scale: f32) {
    // `:27979`: `(float)(base.height / 2)` — INTEGER half (the wall-corner
    // int-division class). f3's float half drifted 0.5 px on odd heights;
    // e1's liquid_splash already uses the int form. KEEP-E1 (W4-f3 seal).
    let pos = Vec2::new(b.x - 6.0, b.y + int_half(b.height));
    for _ in 0..50 {
        let idx = nd(app, pos, b.width as i32 + 12, 24, 308, 0.0, 0.0, 0, Color::default(), 1.0);
        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
        let d = app.dust.slot_mut(idx);
        d.velocity.y -= 4.0;
        d.velocity.x *= 2.5;
        d.scale = scale;
        d.no_gravity = true;
        d.color = match rng.next_max(6) {
            0 => Color::new(255, 255, 210, 255),
            1 => Color::new(190, 245, 255, 255),
            2 => Color::new(255, 150, 255, 255),
            _ => Color::new(190, 175, 255, 255),
        };
    }
}

/// The honey/lava/water splash (`:28004-28040` / `:28098-28134`): `count` puffs
/// of `ty` at `(x-6, y+height/2+dy)`, box `(width+12)×24`, `velocity.Y += y_sub`,
/// `velocity.X *= 2.5`, scale set, alpha 100 (when `alpha100`), noGravity.
#[allow(clippy::too_many_arguments)]
fn splash_simple(app: &mut App, b: &SplashDust, ty: i32, count: i32, dy: f32, y_sub: f32, scale: f32, alpha100: bool) {
    // `:28006`/`:28019`/`:28033` et al.: `(float)(base.height / 2)` — INTEGER
    // half (the wall-corner class). KEEP-E1's int form (W4-f3 seal).
    let pos = Vec2::new(b.x - 6.0, b.y + int_half(b.height) + dy);
    for _ in 0..count {
        let idx = nd(app, pos, b.width as i32 + 12, 24, ty, 0.0, 0.0, 0, Color::default(), 1.0);
        let d = app.dust.slot_mut(idx);
        d.velocity.y += y_sub;
        d.velocity.x *= 2.5;
        d.scale = scale;
        if alpha100 {
            d.alpha = 100;
        }
        d.no_gravity = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;
    use tr_core::{UnifiedRandom, World};

    /// A drain rig: an empty world, the dust budget pinned to the full 6000
    /// (no pressure-band draws below slot 3000), the camera parked on the
    /// burst position so the off-screen cull never fires, and the
    /// `UpdatePlayers` stream pinned to `seed`.
    fn rig(seed: i32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("dust".into(), 64, 128);
        app.gfx_quality.max_dust_to_draw = 6000;
        app.camera = Vec2::new(320.0, 640.0);
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = UnifiedRandom::new(seed);
        app
    }

    fn burst(kind: ExtraJump) -> JumpDust {
        JumpDust {
            kind,
            x: 300.0,
            y: 600.0,
            width: 20.0,
            height: 42.0,
            vx: 3.0,
            vy: -5.01,
            cx: 310.0,
            cy: 621.0,
        }
    }

    fn live(app: &App) -> Vec<&tr_core::particles::Dust> {
        app.dust.slots().iter().filter(|d| d.active).collect()
    }

    fn stream_of(app: &mut App) -> UnifiedRandom {
        app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone()
    }

    /// The stream state after `n` draws from `seed` — the draw-count contract
    /// (the `bow_launch` witness pattern). Every `NewDust` here spends the six
    /// default draws (`Dust.cs:177-198`); no pressure band below slot 3000.
    fn draws_after(seed: i32, n: usize) -> UnifiedRandom {
        let mut rng = UnifiedRandom::new(seed);
        for _ in 0..n {
            rng.next();
        }
        rng
    }

    /// The tick-side snapshot (`player.rs`'s jump chain): a triggered arm
    /// queues one [`JumpDust`] taken AFTER the ascent write (`vy` = the
    /// negative jump speed, `Player.cs:20816` et al.), one-shot on the take;
    /// the ground jump and the unarmed fall-through stay silent.
    #[test]
    fn w4_d51_the_jump_chain_queues_the_post_velocity_snapshot() {
        let w = World::new("t".into(), 64, 128);
        let mut p = Player::spawn(&w);
        // The pin keeps the option through `clear_stale_jumps`; one idle
        // airborne tick sets the release latch (`Player.cs:21186-21191`).
        p.pinned_jumps[ExtraJump::Cloud.index()] = true;
        p.update(&w, crate::player::PlayerInput::default());
        p.can_jump_again[ExtraJump::Cloud.index()] = true;
        p.update(&w, crate::player::PlayerInput { jump: true, ..Default::default() });
        let b = p.take_jump_dust().expect("the Cloud arm queues its burst");
        assert_eq!(b.kind, ExtraJump::Cloud);
        // The box/centre ride the tick-moment position (the integration
        // after the jump section moves the body before the assert).
        assert_eq!(b.cx - b.x, b.width * 0.5);
        assert_eq!(b.cy - b.y, b.height * 0.5);
        assert!(b.width > 0.0 && b.height > 0.0);
        assert!(b.vy < 0.0, "the snapshot rides the ascent write: {}", b.vy);
        assert!(p.take_jump_dust().is_none(), "one-shot");
        // The unarmed fall-through (`:20906`) clears the flag silently.
        let mut p = Player::spawn(&w);
        p.update(&w, crate::player::PlayerInput::default());
        p.update(&w, crate::player::PlayerInput { jump: true, ..Default::default() });
        assert!(p.take_jump_dust().is_none(), "no option, no burst");
    }

    /// `:20947-20966` — Sandstorm / Blizzard play no dust: zero draws, zero
    /// slots.
    #[test]
    fn w4_d51_the_storm_jumps_spend_no_draws() {
        for kind in [ExtraJump::Sandstorm, ExtraJump::Blizzard] {
            let mut app = rig(0x5EED);
            drain_jump_dust(&mut app, burst(kind));
            assert!(live(&app).is_empty());
            assert_eq!(stream_of(&mut app), draws_after(0x5EED, 0));
        }
    }

    /// `:20978-20996` — the Sail: 30 type-253 puffs, 12 draws each (6 default
    /// + 3 post + 3 dead `vector` draws), the even/odd X arms and the
    /// `scale*0.7` velocity fold.
    #[test]
    fn w4_d51_the_sail_replays_thirty_puffs_in_order() {
        let mut app = rig(0x5EED);
        let b = burst(ExtraJump::Sail);
        drain_jump_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 30);
        // The mirror: an independent stream walks the same draw sequence.
        let mut rng = UnifiedRandom::new(0x5EED);
        for (l, d) in slots.iter().enumerate() {
            assert_eq!(d.dust_type, 253);
            assert_eq!(d.alpha, 100);
            assert!(d.no_gravity);
            let px = b.x + rng.next_max(20 - 4) as f32 + 4.0;
            let py = b.y + b.height + rng.next_max(12 - 4) as f32 + 4.0;
            assert_eq!(d.position, Vec2::new(px, py));
            let mut vx = rng.next_range(-20, 21) as f32 * 0.1 + b.vx * 0.3;
            let mut vy = rng.next_range(-20, 21) as f32 * 0.1 + b.vy * 0.3;
            let _ = rng.next_max(3);
            let mut scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.5;
            if l % 2 == 0 {
                vx += rng.next_range(30, 71) as f32 * 0.1;
            } else {
                vx -= rng.next_range(30, 71) as f32 * 0.1;
            }
            vy += rng.next_range(-10, 31) as f32 * 0.1;
            scale += rng.next_range(-10, 41) as f32 * 0.01;
            assert_eq!(d.scale, scale);
            assert_eq!(d.velocity, Vec2::new(vx, vy) * (scale * 0.7));
            let _ = rng.next_range(-100, 101);
            let _ = rng.next_range(-100, 101);
            let _ = rng.next_max(81);
        }
        assert_eq!(stream_of(&mut app), rng, "the mirror walks the stream");
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 30 * 12));
    }

    /// `:21025-21052` / `:21053-21080` / `:21081-21108` — the mount rings:
    /// one phase draw, then 5×14 dusts; the Unicorn rolls its type per dust
    /// (9 draws), Goat is fixed type 6 (9 draws - the `:221-226` tweak) and
    /// Basilisk fixed (8 draws). The rotated ring
    /// position/velocity is deterministic; scale/fadeIn ride the stream.
    #[test]
    fn w4_d51_the_mount_rings_rotate_from_one_phase_draw() {
        for (kind, fixed_ty, per_dust) in [
            (ExtraJump::Unicorn, None, 9usize),
            // Type 6 is in the `Dust.cs:221-226` tweak set: one extra
            // Next(-10,6) per dust inside NewDust -> 9 draws.
            (ExtraJump::WallOfFleshGoat, Some(6), 9),
            (ExtraJump::Basilisk, Some(31), 8),
        ] {
            let mut app = rig(0x5EED);
            let b = burst(kind);
            drain_jump_dust(&mut app, b);
            let slots = live(&app);
            assert_eq!(slots.len(), 70);
            let mut rng = UnifiedRandom::new(0x5EED);
            let phase = std::f32::consts::PI * 2.0 * rng.next_float();
            let center = Vec2::new(b.cx, b.cy);
            let mut k = 0;
            for n in 0..5 {
                for num13 in 0..14 {
                    let d = slots[k];
                    k += 1;
                    let ty = match fixed_ty {
                        Some(t) => t,
                        None => [176, 177, 179][rng.next_max(3) as usize],
                    };
                    assert_eq!(d.dust_type, ty);
                    // The six default draws (0×0 box folds to 5×5).
                    let _ = rng.next_max(1);
                    let _ = rng.next_max(1);
                    let _ = rng.next_range(-20, 21);
                    let _ = rng.next_range(-20, 21);
                    let _ = rng.next_max(3);
                    let _ = rng.next_range(-20, 21);
                    // The Goat's fixed type 6 is in the `Dust.cs:221-226`
                    // tweak set: the extra Next(-10,6) draw rides inside
                    // NewDust before the scale/fadeIn rolls (the ring then
                    // overwrites velocity/scale, so only the draw matters).
                    if ty == 6 {
                        let _ = rng.next_range(-10, 6);
                    }
                    let angle =
                        (num13 as f32) * (std::f32::consts::PI * 2.0) / 14.0 + phase;
                    let mut v3 =
                        crate::bow_launch::rotated_by(Vec2::new(0.0, 1.0), angle as f64);
                    v3 *= 0.2 * n as f32;
                    assert_eq!(d.position, center + v3 * Vec2::new(50.0, 20.0));
                    assert_eq!(d.velocity, v3 + Vec2::new(0.0, 4.0));
                    assert!(d.no_gravity);
                    assert_eq!(d.scale, 1.0 + rng.next_float() * 0.8);
                    assert_eq!(d.fade_in, rng.next_float() * 2.0);
                }
            }
            assert_eq!(stream_of(&mut app), rng);
            assert_eq!(stream_of(&mut app), draws_after(0x5EED, 1 + 70 * per_dust));
        }
    }

    // ---- the DashMovement lane (`Player.cs:21419-21675`) ------------------

    fn dash_burst(dash: i32, active: bool) -> DashDust {
        DashDust {
            dash,
            active,
            x: 300.0,
            y: 600.0,
            width: 20.0,
            height: 42.0,
            vx: 16.9,
            vy: 0.0,
            facing: 1,
            mount: -1,
        }
    }

    /// The tick-side queue: the double-tap start snapshots AFTER the launch
    /// writes (`vx = 16.9*dir`, `Player.cs:21573`), the next tick's trail
    /// queues `active`; the dash-2 loops are dead — no queue either tick.
    #[test]
    fn w4_d51_the_dash_ticks_queue_start_then_trail() {
        let w = World::new("t".into(), 64, 128);
        let tap = |p: &mut Player, right: bool| {
            p.update(&w, crate::player::PlayerInput { right, ..Default::default() });
        };
        let mut p = Player::spawn(&w);
        for _ in 0..120 {
            tap(&mut p, false);
        }
        p.pinned_dash = 1;
        tap(&mut p, true);
        tap(&mut p, false);
        tap(&mut p, true);
        let b = p.take_dash_dust().expect("the Tabi start queues its burst");
        assert_eq!((b.dash, b.active), (1, false));
        assert_eq!(b.vx, 16.9, "the snapshot rides the launch write");
        assert_eq!(b.mount, -1);
        tap(&mut p, false);
        let b = p.take_dash_dust().expect("the active tick queues the trail");
        assert_eq!((b.dash, b.active), (1, true));
        // The shield's start/trail loops are `m < 0` — dead.
        let mut p = Player::spawn(&w);
        for _ in 0..120 {
            tap(&mut p, false);
        }
        p.pinned_dash = 2;
        tap(&mut p, true);
        tap(&mut p, false);
        tap(&mut p, true);
        assert!(p.take_dash_dust().is_none(), "the dash-2 start is dead");
        assert_eq!(p.eoc_dash, 15, "the grace still arms");
        tap(&mut p, false);
        assert!(p.take_dash_dust().is_none(), "the dash-2 trail is dead");
    }

    /// `:21419-21430` — the Tabi trail: 2 type-31 puffs, the airborne/grounded
    /// box fold (`num18 = height/42`), `velocity *= 0.1` + the scale roll. The
    /// airborne Y is `(float)(height / 2)` — an INTEGER half (`:21425`), so the
    /// 43 px case pins it (float half → 21.5, int half → 21).
    #[test]
    fn w4_d51_the_tabi_trail_folds_the_box_by_vy() {
        for (height, vy) in [(42.0f32, 0.0f32), (42.0, 3.0), (43.0, 3.0)] {
            let mut app = rig(0x5EED);
            let mut b = dash_burst(1, true);
            b.height = height;
            b.vy = vy;
            drain_dash_dust(&mut app, b);
            let slots = live(&app);
            assert_eq!(slots.len(), 2);
            let mut rng = UnifiedRandom::new(0x5EED);
            let num19 = 4.0 * dash_num18(b.height);
            let num20 = (16.0 * dash_num18(b.height)) as i32;
            let (py, h) = if vy != 0.0 {
                (b.y + int_half(b.height) - num19 * 2.0, num20)
            } else {
                (b.y + b.height - num19, num20 / 2)
            };
            for d in &slots {
                assert_eq!(d.dust_type, 31);
                assert_eq!(d.alpha, 100);
                let px = b.x + rng.next_max(16) as f32 + 4.0;
                let py2 = py + rng.next_max((h - 4).max(1)) as f32 + 4.0;
                assert_eq!(d.position, Vec2::new(px, py2));
                let vx = rng.next_range(-20, 21) as f32 * 0.1;
                let vyy = rng.next_range(-20, 21) as f32 * 0.1;
                let _ = rng.next_max(3);
                let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.4;
                assert_eq!(d.velocity, Vec2::new(vx, vyy) * 0.1);
                assert_eq!(d.scale, scale * (1.0 + rng.next_max(20) as f32 * 0.01));
            }
            assert_eq!(stream_of(&mut app), rng);
            assert_eq!(stream_of(&mut app), draws_after(0x5EED, 2 * 7));
        }
    }

    /// F8-6/F8-7 — the two C# INT divisions the port's dust anchors ride:
    /// `float num18 = base.height / 42;` (`:21417`) and
    /// `(float)(base.width / 2)` (`:20383`/`:27233`/`:27247`). The old float
    /// forms drift for mount-sized boxes (34 px → 0.81 vs the C# 0).
    #[test]
    fn f8_6_f8_7_the_dust_anchors_use_integer_division() {
        assert_eq!(dash_num18(42.0), 1.0);
        assert_eq!(dash_num18(34.0), 0.0, "C# 34/42 == 0");
        assert_eq!(dash_num18(84.0), 2.0);
        assert_eq!(dash_num18(41.0), 0.0);
        assert_eq!(int_half(20.0), 10.0);
        assert_eq!(int_half(21.0), 10.0, "C# 21/2 == 10");
        assert_eq!(int_half(43.0), 21.0);
    }

    /// `:21446-21462` — the Solar trail: 4 type-6 puffs (the tweak draw rides
    /// `new_dust`), the scale roll, `noGravity`, the `Next(2)` fadeIn gate.
    #[test]
    fn w4_d51_the_solar_trail_gates_the_fade() {
        let mut app = rig(0x5EED);
        let b = dash_burst(3, true);
        drain_dash_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 4);
        let mut rng = UnifiedRandom::new(0x5EED);
        let num25 = 4.0 * dash_num18(b.height);
        for d in &slots {
            assert_eq!(d.dust_type, 6);
            let px = b.x + rng.next_max(16) as f32 + 4.0;
            let py = b.y + num25 + rng.next_max(34 - 4) as f32 + 4.0;
            assert_eq!(d.position, Vec2::new(px, py));
            let mut vx = rng.next_range(-20, 21) as f32 * 0.1;
            let _ = rng.next_range(-20, 21);
            let _ = rng.next_max(3);
            let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.7;
            let tweak_y = rng.next_range(-10, 6) as f32 * 0.1;
            vx *= 0.3;
            assert_eq!(d.velocity, Vec2::new(vx, tweak_y) * 0.1);
            assert_eq!(d.scale, scale * 0.7 * (1.0 + rng.next_max(20) as f32 * 0.01));
            assert!(d.no_gravity);
            let fade = if rng.next_max(2) == 0 { 0.5 } else { 0.0 };
            assert_eq!(d.fade_in, fade);
        }
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 4 * 9));
    }

    /// `:21488-21503` — the Vortex trail: the per-puff `{68,69,70}` roll, the
    /// Tabi box fold (`(float)(height / 2)` — INTEGER half, `:21495`), `velocity
    /// *= 0.2`, the scale + fadeIn rolls. The 43 px case pins the int half.
    #[test]
    fn w4_d51_the_vortex_trail_rolls_the_type_per_puff() {
        for height in [42.0f32, 43.0] {
            let mut app = rig(0x5EED);
            let mut b = dash_burst(5, true);
            b.vy = 2.0;
            b.height = height;
            drain_dash_dust(&mut app, b);
            let slots = live(&app);
            assert_eq!(slots.len(), 2);
            let mut rng = UnifiedRandom::new(0x5EED);
            let num32 = 4.0 * dash_num18(b.height);
            let num33 = (16.0 * dash_num18(b.height)) as i32;
            for d in &slots {
                let ty = [68, 69, 70][rng.next_max(3) as usize];
                assert_eq!(d.dust_type, ty);
                let px = b.x + rng.next_max(16) as f32 + 4.0;
                let py =
                    b.y + int_half(b.height) - num32 * 2.0 + rng.next_max(num33 - 4) as f32 + 4.0;
                assert_eq!(d.position, Vec2::new(px, py));
                let vx = rng.next_range(-20, 21) as f32 * 0.1;
                let vyy = rng.next_range(-20, 21) as f32 * 0.1;
                let _ = rng.next_max(3);
                let scale = 1.0 + rng.next_range(-20, 21) as f32 * 0.01;
                assert_eq!(d.velocity, Vec2::new(vx, vyy) * 0.2);
                assert_eq!(d.scale, scale * (1.0 + rng.next_max(20) as f32 * 0.01));
                assert_eq!(d.fade_in, 0.5 + rng.next_max(20) as f32 * 0.01);
                assert!(d.no_gravity);
            }
            assert_eq!(stream_of(&mut app), rng);
            assert_eq!(stream_of(&mut app), draws_after(0x5EED, 2 * 9));
        }
    }

    /// `:21504-21532` — the Chillet trail: the centre light (no draws), 8
    /// type-306 puffs at `(x + facing*80, y + 12)`, the colour cube-lerp; the
    /// warm base on mounts 63/65.
    #[test]
    fn w4_d51_the_chillet_trail_lights_and_cube_lerps() {
        for (mount, warm) in [(-1i32, false), (63, true), (65, true)] {
            let mut app = rig(0x5EED);
            let mut b = dash_burst(6, true);
            b.mount = mount;
            drain_dash_dust(&mut app, b);
            app.entity_lights.end_frame();
            let lights = app.entity_lights.visible();
            assert_eq!(lights.len(), 1);
            let rgb = if warm { [0.6, 0.3, 0.1] } else { [0.5, 0.1, 0.6] };
            assert_eq!((lights[0].x, lights[0].y, lights[0].rgb), (19, 38, rgb));
            let slots = live(&app);
            assert_eq!(slots.len(), 8);
            let base = if warm {
                Color::new(255, 178, 128, 255)
            } else {
                Color::new(230, 178, 255, 255)
            };
            let mut rng = UnifiedRandom::new(0x5EED);
            for d in &slots {
                assert_eq!(d.dust_type, 306);
                let px = b.x + 80.0 + rng.next_max(16) as f32 + 4.0;
                let py = b.y + 12.0 + rng.next_max(22 - 4) as f32 + 4.0;
                assert_eq!(d.position, Vec2::new(px, py));
                let vx = rng.next_range(-20, 21) as f32 * 0.1;
                let vyy = rng.next_range(-20, 21) as f32 * 0.1;
                let _ = rng.next_max(3);
                let scale = 1.0 + rng.next_range(-20, 21) as f32 * 0.01;
                assert_eq!(d.velocity, Vec2::new(vx, vyy) * 1.5 + Vec2::new(1.5, 0.0));
                assert_eq!(d.scale, scale * (1.0 + rng.next_max(40) as f32 * 0.01));
                assert_eq!(d.fade_in, 0.5 + rng.next_max(20) as f32 * 0.01);
                assert!(d.no_gravity);
                let t = rng.next_float();
                assert_eq!(d.color, lerp_color(base, Color::WHITE, t * t * t));
            }
            assert_eq!(stream_of(&mut app), rng);
            assert_eq!(stream_of(&mut app), draws_after(0x5EED, 8 * 9));
        }
    }

    /// `DelegateMethods.cs:151-189` — the Bat/Pixie delegate: even iterations
    /// deactivate (no draws), odd ones re-roll the hitbox position (two
    /// NextFloat draws) and shrink ×0.75. The live `PlayerSize` delegates
    /// (`:165-175`: Bat 20×18, Pixie 8×14) make `height/42` 0, so the
    /// `NewDust` height box clamps to 5 (`Next(1)`) and the width box is
    /// `Next(16)` (Bat) / `Next(4)` (Pixie); the fractional fixture pins the
    /// `Entity.Hitbox` origin truncation (`(int)position.X/Y`).
    #[test]
    fn w4_d51_the_bat_delegate_halves_the_trail() {
        for (mount, w, h) in [(56, 20.0f32, 18.0f32), (61, 8.0, 14.0)] {
            let mut app = rig(0x5EED);
            let mut b = dash_burst(1, true);
            b.mount = mount;
            b.width = w;
            b.height = h;
            b.x = 300.75;
            b.y = 600.25;
            drain_dash_dust(&mut app, b);
            let slots = live(&app);
            assert_eq!(slots.len(), 1, "the even puff deactivates");
            // The freed slot 0 is reused by the odd puff (`Dust.NewDust`
            // scans the lowest free slot), so only slot 1 never gets used.
            assert!(app.dust.slot(0).active, "the odd puff reuses slot 0");
            assert!(!app.dust.slot(1).active, "the even puff never survives");
            let mut rng = UnifiedRandom::new(0x5EED);
            // Puff 0: six default draws + the scale roll, then deactivated.
            for _ in 0..6 {
                rng.next();
            }
            let _ = rng.next_max(20);
            // Puff 1: six default + scale roll + the two hitbox floats.
            let d = slots[0];
            let _ = rng.next_max((b.width as i32).max(5) - 4);
            let _ = rng.next_max(5 - 4); // the height box clamps to 5 → Next(1)
            let vx = rng.next_range(-20, 21) as f32 * 0.1;
            let vyy = rng.next_range(-20, 21) as f32 * 0.1;
            let _ = rng.next_max(3);
            let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.4;
            assert_eq!(d.velocity, Vec2::new(vx, vyy) * 0.1);
            let scale = scale * (1.0 + rng.next_max(20) as f32 * 0.01);
            // `Entity.Hitbox` (`Entity.cs:175`) truncates the origin per axis.
            let px = (b.x as i32) as f32 + rng.next_float() * b.width;
            let py = (b.y as i32) as f32 + rng.next_float() * b.height;
            assert_eq!(d.position, Vec2::new(px, py));
            assert_eq!(d.scale, scale * 0.75);
            assert_eq!(stream_of(&mut app), rng);
        }
    }

    /// `:21636-21646` — the Solar start: the Tabi shape on type 6 (the tweak
    /// draw included), the ±5 position jitter, `velocity *= 0.2`, the scale
    /// roll, `noGravity` and the flat fadeIn 0.5. The mirror recomputes every
    /// write so a wrong fold (0.2 → 0.1) or scale argument stays visible.
    #[test]
    fn w4_d51_the_solar_start_fades_flat() {
        let mut app = rig(0x5EED);
        let b = dash_burst(3, false);
        drain_dash_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 20);
        let mut rng = UnifiedRandom::new(0x5EED);
        for d in &slots {
            assert_eq!(d.dust_type, 6);
            assert!(d.no_gravity);
            assert_eq!(d.fade_in, 0.5);
            // The six default draws (`Dust.cs:177-198`), box width × height.
            let mut px = b.x + rng.next_max(16) as f32 + 4.0;
            let mut py = b.y + rng.next_max(38) as f32 + 4.0;
            let mut vx = rng.next_range(-20, 21) as f32 * 0.1;
            let _ = rng.next_range(-20, 21);
            let _ = rng.next_max(3);
            let mut scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 2.0;
            // The type-6 tweak (`Dust.cs:221-226`): velocity.y = Next(-10,6)*0.1,
            // velocity.x *= 0.3, scale *= 0.7.
            let tweak_y = rng.next_range(-10, 6) as f32 * 0.1;
            vx *= 0.3;
            scale *= 0.7;
            // `:21639-21642`: the ±5 jitter, then velocity *= 0.2 and the roll.
            px += rng.next_range(-5, 6) as f32;
            py += rng.next_range(-5, 6) as f32;
            vx *= 0.2;
            scale *= 1.0 + rng.next_max(20) as f32 * 0.01;
            assert_eq!(d.position, Vec2::new(px, py));
            assert_eq!(d.velocity, Vec2::new(vx, tweak_y * 0.2));
            assert_eq!(d.scale, scale);
        }
        assert_eq!(stream_of(&mut app), rng);
        // 6 default + 1 tweak + 2 jitter + 1 scale per puff.
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 20 * 10));
    }

    /// `:21662-21673` — the Vortex start: the per-puff type roll, the jitter,
    /// then the velocity REPLACED by the centre-relative direction ×2.
    #[test]
    fn w4_d51_the_vortex_start_aims_from_the_centre() {
        let mut app = rig(0x5EED);
        let b = dash_burst(5, false);
        drain_dash_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 20);
        let center = Vec2::new(b.x + b.width * 0.5, b.y + b.height * 0.5);
        let mut rng = UnifiedRandom::new(0x5EED);
        for d in &slots {
            let ty = [68, 69, 70][rng.next_max(3) as usize];
            assert_eq!(d.dust_type, ty);
            let mut px = b.x + rng.next_max(16) as f32 + 4.0;
            let mut py = b.y + rng.next_max(38) as f32 + 4.0;
            let _ = rng.next_range(-20, 21);
            let _ = rng.next_range(-20, 21);
            let _ = rng.next_max(3);
            let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.5;
            px += rng.next_range(-5, 6) as f32;
            py += rng.next_range(-5, 6) as f32;
            assert_eq!(d.position, Vec2::new(px, py));
            let delta = Vec2::new(px, py) - center;
            if delta == Vec2::ZERO {
                // `Vector2.Normalize(0)` = `0 * (1/0)` = NaN (`Entity.cs:205-208`).
                assert!(d.velocity.x.is_nan() && d.velocity.y.is_nan());
            } else {
                assert_eq!(d.velocity, vector2_normalize(delta) * 2.0);
            }
            assert_eq!(d.scale, scale * (1.0 + rng.next_max(20) as f32 * 0.01));
            assert_eq!(d.fade_in, 0.5 + rng.next_max(20) as f32 * 0.01);
            assert!(d.no_gravity);
        }
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 20 * 11));
    }

    /// c13826/c13827/c13828/c13829 — `Entity.DirectionTo` is `Vector2.Normalize`:
    /// the zero vector yields NaN (not `Vec2::ZERO`), and the unit vector uses
    /// the f32 sum + f64 sqrt + f32 reciprocal sequence.
    #[test]
    fn c13826_vector2_normalize_is_xna_exact_and_nan_on_zero() {
        let z = vector2_normalize(Vec2::ZERO);
        assert!(z.x.is_nan() && z.y.is_nan(), "Normalize(0) is NaN");
        assert_eq!(vector2_normalize(Vec2::new(3.0, 4.0)), Vec2::new(0.6, 0.8));
        // Same non-zero sequence as `bow_launch::safe_normalize`.
        assert_eq!(
            vector2_normalize(Vec2::new(1.0, 2.0)),
            crate::bow_launch::safe_normalize(Vec2::new(1.0, 2.0), Vec2::ZERO)
        );
    }

    // ---- the fast-run trail (`Player.cs:20348-20429`) ---------------------

    fn run_burst(arm: FastRunArm) -> FastRunDust {
        FastRunDust {
            arm,
            x: 300.0,
            y: 600.0,
            width: 20.0,
            height: 42.0,
            vx: 6.5,
            vy: 0.0,
            gfx_off_y: 2.0,
        }
    }

    /// The tick-side arm picker (`Player.cs:20348-20429`): the else-if chain
    /// in source order — wings-3/rocket-6 first, then sail, desert, cold,
    /// fairy, hellfire, plain. The tail arms two competing grants at once and
    /// asserts the QUEUED `FastRunDust.arm`, so the precedence (not just the
    /// grants) is sealed.
    ///
    /// The queued-arm half needs a GROUNDED tick: both call sites gate on
    /// `velocity.Y == 0f` (`Player.cs:20101` / `:20131`) and the boot rows set
    /// `accRunSpeed = 6f` around `maxRunSpeed = 3f` (`:15117-15120` Sailfish,
    /// `:15498-15501` Hellfire), so the over-max band `(6 + 3) / 2 < vx < 6`
    /// only exists on the floor. A bare `World::new` has no terrain, so the
    /// player would fall and `velocity.Y != 0` would suppress the trail.
    #[test]
    fn w4_d51_the_fast_run_picker_follows_the_chain() {
        let mut w = World::new("t".into(), 64, 128);
        for x in 0..64 {
            for y in 60..128 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let mut p = Player::spawn(&w);
        // Feet on the row-60 floor: the tick's gravity add is resolved by the
        // landing collision (`velocity.Y` zeroed), so the run block reads
        // `velocity.Y == 0` like the C#.
        p.x = 30.0 * 16.0;
        p.y = 60.0 * 16.0 - p.height;
        // The picker is private; drive it through the flags + a fast-run
        // tick is heavy — assert the grant chain instead: each boot arms its
        // own visual flag through `apply_equip_functional`'s per-slot pass.
        p.equipped[3] = 3200; // Sailfish
        p.update(&w, crate::player::PlayerInput::default());
        assert!(p.sail_dash, "the Sailfish arms sailDash");
        assert!(!p.cold_dash && !p.desert_dash);
        p.equipped[3] = 1579; // Flurry
        p.update(&w, crate::player::PlayerInput::default());
        assert!(p.cold_dash, "the Flurry arms coldDash (and cancels sail)");
        assert!(!p.sail_dash);
        p.equipped[3] = 4874; // Hellfire Treads
        p.update(&w, crate::player::PlayerInput::default());
        assert!(p.hellfire_treads && p.vanity_rocket_boots == 5);
        assert!(!p.cold_dash);
        p.equipped[3] = 3993; // Fairy
        p.update(&w, crate::player::PlayerInput::default());
        assert!(p.fairy_boots && p.vanity_rocket_boots == 2);
        assert!(!p.hellfire_treads);
        p.equipped[3] = 4055; // Sand Boots
        p.update(&w, crate::player::PlayerInput::default());
        assert!(p.desert_dash && !p.fairy_boots);
        // Unequip: ResetEffects clears them all.
        p.equipped[3] = 0;
        p.update(&w, crate::player::PlayerInput::default());
        assert!(!p.desert_dash && p.vanity_rocket_boots == 0);

        // a08-pd03-2: arm TWO competing flags in one tick and read the QUEUED
        // arm. Red's Leggings (668, leg slot) force `vanityRocketBoots = 6`,
        // which the picker tests BEFORE `sailDash` (`Player.cs:20348` vs
        // `:20357`), so an inverted chain can no longer pass this witness.
        p.equipped[2] = 668; // Red's Leggings → vanityRocketBoots = 6
        p.equipped[3] = 3200; // Sailfish → sailDash
        // The over-max band: `(accRunSpeed + maxRunSpeed)/2 < vx < accRunSpeed`
        // (Sailfish 6.0 / max 3.0 → 4.5 < 5.0 < 6.0) while grounded (`vy == 0`).
        p.vy = 0.0;
        p.vx = 5.0;
        p.update(
            &w,
            crate::player::PlayerInput { right: true, ..Default::default() },
        );
        assert!(p.sail_dash && p.vanity_rocket_boots == 6, "both flags armed");
        let queued = p.take_fast_run_dust().expect("the fast run queues its trail");
        assert_eq!(queued.arm, FastRunArm::WingsRocket, "wings-6 wins over sail");
        assert!(p.take_fast_run_dust().is_none(), "one arm per fast-run tick");
        // Hellfire Treads (`:20414`, below every other arm) lose too.
        p.equipped[3] = 4874;
        p.vy = 0.0;
        p.vx = 5.0;
        p.update(
            &w,
            crate::player::PlayerInput { right: true, ..Default::default() },
        );
        assert!(p.hellfire_treads && p.vanity_rocket_boots == 6);
        assert_eq!(
            p.take_fast_run_dust().expect("the fast run queues its trail").arm,
            FastRunArm::WingsRocket
        );
        // With the competitor gone the same tick picks Sail (not hellfire: the
        // slot re-arms Sailfish only).
        p.equipped[2] = 0;
        p.equipped[3] = 3200;
        p.vy = 0.0;
        p.vx = 5.0;
        p.update(
            &w,
            crate::player::PlayerInput { right: true, ..Default::default() },
        );
        assert_eq!(
            p.take_fast_run_dust().expect("the fast run queues its trail").arm,
            FastRunArm::Sail
        );
    }

    /// `:20348-20356` — wings-3/rocket-6: two type-186 puffs, ×0.025 then
    /// ×0.2 velocity folds.
    #[test]
    fn w4_d51_the_wings_rocket_trail_folds_twice() {
        let mut app = rig(0x5EED);
        let b = run_burst(FastRunArm::WingsRocket);
        drain_fast_run(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 2);
        let mut rng = UnifiedRandom::new(0x5EED);
        for (d, fold) in slots.iter().zip([0.025f32, 0.2]) {
            assert_eq!(d.dust_type, 186);
            assert_eq!(d.alpha, 50);
            let px = b.x - 4.0 + rng.next_max(28 - 4) as f32 + 4.0;
            let py = b.y + b.height + rng.next_max(1) as f32 + 4.0;
            assert_eq!(d.position, Vec2::new(px, py));
            let vx = rng.next_range(-20, 21) as f32 * 0.1 - b.vx * 0.5;
            let vyy = rng.next_range(-20, 21) as f32 * 0.1 + b.vy * 0.5;
            let _ = rng.next_max(3);
            let _ = rng.next_range(-20, 21);
            assert_eq!(d.velocity, Vec2::new(vx, vyy) * fold);
        }
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 2 * 6));
    }

    /// `:20357-20371` — sailDash: four type-253 puffs, the ×0.2 folds, the
    /// scale roll and the three dead `vector` draws.
    #[test]
    fn w4_d51_the_sail_trail_keeps_the_dead_draws() {
        let mut app = rig(0x5EED);
        let b = run_burst(FastRunArm::Sail);
        drain_fast_run(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 4);
        let mut rng = UnifiedRandom::new(0x5EED);
        for d in &slots {
            assert_eq!(d.dust_type, 253);
            assert!(d.no_gravity);
            let px = b.x - 4.0 + rng.next_max(24) as f32 + 4.0;
            let py = b.y + rng.next_max(38) as f32 + 4.0;
            assert_eq!(d.position, Vec2::new(px, py));
            let vx = (rng.next_range(-20, 21) as f32 * 0.1 - b.vx * 0.5) * 0.2;
            let vyy = (rng.next_range(-20, 21) as f32 * 0.1 + b.vy * 0.5) * 0.2;
            let _ = rng.next_max(3);
            let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.5;
            assert_eq!(d.velocity, Vec2::new(vx, vyy));
            assert_eq!(d.scale, scale + rng.next_range(-5, 3) as f32 * 0.1);
            let _ = rng.next_range(-100, 101);
            let _ = rng.next_range(-100, 101);
            let _ = rng.next_max(81);
        }
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 4 * 10));
    }

    /// `:20372-20378` — desertDash: one type-32 Direct puff, ×0.2 then Y−2.
    #[test]
    fn w4_d51_the_desert_trail_kicks_up() {
        let mut app = rig(0x5EED);
        let b = run_burst(FastRunArm::Desert);
        drain_fast_run(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        let mut rng = UnifiedRandom::new(0x5EED);
        let d = slots[0];
        assert_eq!(d.dust_type, 32);
        let _ = rng.next_max(24);
        let _ = rng.next_max(1);
        let vx = (rng.next_range(-20, 21) as f32 * 0.1 - b.vx * 0.5) * 0.2;
        let vyy = (rng.next_range(-20, 21) as f32 * 0.1 + b.vy * 0.5) * 0.2 - 2.0;
        let _ = rng.next_max(3);
        let _ = rng.next_range(-20, 21);
        assert_eq!(d.velocity, Vec2::new(vx, vyy));
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 6));
    }

    /// `:20379-20391` — coldDash: two type-76 puffs on the gfxOffY foot line,
    /// the left/right box split, the scale roll and the ×0.001/Y−0.003 fold.
    /// The right puff's X is `(float)(width / 2)` — an INTEGER half (`:20383`);
    /// the 21 px case pins 310.0, not the float 310.5.
    #[test]
    fn w4_d51_the_cold_trail_splits_the_box() {
        for width in [20.0f32, 21.0] {
            let mut app = rig(0x5EED);
            let mut b = run_burst(FastRunArm::Cold);
            b.width = width;
            drain_fast_run(&mut app, b);
            let slots = live(&app);
            assert_eq!(slots.len(), 2);
            let mut rng = UnifiedRandom::new(0x5EED);
            let bw = (b.width / 2.0) as i32;
            for (j, d) in slots.iter().enumerate() {
                assert_eq!(d.dust_type, 76);
                assert_eq!(d.alpha, 0);
                assert!(d.no_gravity && d.no_light);
                let px0 = if j != 0 { b.x + int_half(b.width) } else { b.x };
                let px = px0 + rng.next_max(bw.max(5) - 4) as f32 + 4.0;
                let py = b.y + b.height + b.gfx_off_y + rng.next_max(2) as f32 + 4.0;
                assert_eq!(d.position, Vec2::new(px, py));
                let vx = rng.next_range(-20, 21) as f32 * 0.1;
                let vyy = rng.next_range(-20, 21) as f32 * 0.1;
                let _ = rng.next_max(3);
                let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.35;
                assert_eq!(d.scale, scale * (1.0 + rng.next_range(20, 40) as f32 * 0.01));
                assert_eq!(d.velocity, Vec2::new(vx, vyy) * 0.001 - Vec2::new(0.0, 0.003));
            }
            assert_eq!(stream_of(&mut app), rng);
            assert_eq!(stream_of(&mut app), draws_after(0x5EED, 2 * 7));
        }
    }

    /// `:20392-20413` — fairyBoots: ONE type roll before the loop, two puffs
    /// (scale 1.5 then 1.0), the k=2 position ride. The rolled type may hit
    /// the tweak chain (242/64/63) — the mirror walks it conditionally.
    #[test]
    fn w4_d51_the_fairy_trail_rolls_one_type() {
        let mut app = rig(0x5EED);
        let b = run_burst(FastRunArm::Fairy);
        drain_fast_run(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 2);
        let mut rng = UnifiedRandom::new(0x5EED);
        let ty = [61, 61, 61, 242, 64, 63][rng.next_max(6) as usize];
        // Every fairy type hits the tweak chain: 61/63/64 in `59..=65`, 242
        // listed (`Dust.cs:221-226`).
        let tweaked = matches!(ty, 61 | 242 | 64 | 63);
        for (k, d) in slots.iter().enumerate() {
            assert_eq!(d.dust_type, ty);
            let scale_arg = if k == 1 { 1.0 } else { 1.5 };
            let px = b.x - 4.0 + rng.next_max(24) as f32 + 4.0;
            let py = b.y + b.height + rng.next_max(1) as f32 + 4.0;
            let mut vx = rng.next_range(-20, 21) as f32 * 0.1 - b.vx * 0.5;
            let mut vyy = rng.next_range(-20, 21) as f32 * 0.1 + b.vy * 0.5;
            let _ = rng.next_max(3);
            let mut scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * scale_arg;
            if tweaked {
                vyy = rng.next_range(-10, 6) as f32 * 0.1;
                vx *= 0.3;
                scale *= 0.7;
            }
            let vel = Vec2::new(vx, vyy) * 1.5;
            assert_eq!(d.velocity, vel);
            let pos = Vec2::new(px, py) + if k == 1 { vel } else { Vec2::ZERO };
            assert_eq!(d.position, pos);
            assert_eq!(d.scale, scale);
            assert!(d.no_gravity && d.no_light_emittance);
        }
        assert_eq!(stream_of(&mut app), rng);
        let n = 1 + 2 * 6 + if tweaked { 2 } else { 0 };
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, n));
    }

    /// `:20414-20422` — hellfireTreads: one type-6 puff (the tweak draw
    /// included), X ×0.2, Y replaced by the −1.5−NextFloat*0.5 rise.
    #[test]
    fn w4_d51_the_hellfire_trail_rises() {
        let mut app = rig(0x5EED);
        let b = run_burst(FastRunArm::Hellfire);
        drain_fast_run(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        let mut rng = UnifiedRandom::new(0x5EED);
        let d = slots[0];
        assert_eq!(d.dust_type, 6);
        assert_eq!(d.fade_in, 0.5);
        assert!(d.no_gravity);
        let _ = rng.next_max(24);
        let _ = rng.next_max(1);
        let mut vx = rng.next_range(-20, 21) as f32 * 0.1 - b.vx * 0.5;
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_max(3);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_range(-10, 6); // the type-6 tweak draw
        vx *= 0.3;
        assert_eq!(d.velocity.x, vx * 0.2);
        assert_eq!(d.velocity.y, -1.5 - rng.next_float() * 0.5);
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 8));
    }

    /// `:20423-20429` — the plain foot puff: one type-16, ×0.2 per axis.
    #[test]
    fn w4_d51_the_plain_trail_damps() {
        let mut app = rig(0x5EED);
        let b = run_burst(FastRunArm::Plain);
        drain_fast_run(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        let mut rng = UnifiedRandom::new(0x5EED);
        let d = slots[0];
        assert_eq!(d.dust_type, 16);
        assert_eq!(d.alpha, 50);
        let _ = rng.next_max(24);
        let _ = rng.next_max(1);
        let vx = (rng.next_range(-20, 21) as f32 * 0.1 - b.vx * 0.5) * 0.2;
        let vyy = (rng.next_range(-20, 21) as f32 * 0.1 + b.vy * 0.5) * 0.2;
        let _ = rng.next_max(3);
        let _ = rng.next_range(-20, 21);
        assert_eq!(d.velocity, Vec2::new(vx, vyy));
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 6));
    }

    // ---- W4-f3: DoubleJumpVisuals / stoned / drowning-bubble witnesses ------

    fn dj_burst(kind: ExtraJump) -> DoubleJumpDust {
        DoubleJumpDust {
            kind,
            x: 300.0,
            y: 600.0,
            width: 20.0,
            height: 42.0,
            vx: 3.0,
            vy: -5.01,
            jump: 30,
            sandstorm_gore_gate: false,
        }
    }

    /// The six default `NewDust` draws (`Dust.cs:177-198`): position X/Y,
    /// velocity X/Y, frame row, scale. Returns the rolled velocity + scale.
    fn default_six(rng: &mut UnifiedRandom, w: i32, h: i32, sx: f32, sy: f32, scale_arg: f32) -> (Vec2, f32) {
        let _ = rng.next_max(w.max(5) - 4);
        let _ = rng.next_max(h.max(5) - 4);
        let vx = rng.next_range(-20, 21) as f32 * 0.1 + sx;
        let vy = rng.next_range(-20, 21) as f32 * 0.1 + sy;
        let _ = rng.next_max(3);
        let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * scale_arg;
        (Vec2::new(vx, vy), scale)
    }

    /// `:22059-22069` — the Cloud visual: one type-16, the Fart-style velocity
    /// post-arms, 6 draws.
    #[test]
    fn w4_f3_the_cloud_visual_mirrors_the_fart_shape() {
        let mut app = rig(0x5EED);
        let b = dj_burst(ExtraJump::Cloud);
        drain_double_jump_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        let mut rng = UnifiedRandom::new(0x5EED);
        let d = slots[0];
        assert_eq!(d.dust_type, 16);
        assert_eq!(d.alpha, 100);
        let px = b.x - 4.0 + rng.next_max((b.width as i32 + 8).max(5) - 4) as f32 + 4.0;
        let py = b.y + b.height + rng.next_max(5 - 4) as f32 + 4.0;
        let vx = rng.next_range(-20, 21) as f32 * 0.1 - b.vx * 0.5;
        let vyy = rng.next_range(-20, 21) as f32 * 0.1 + b.vy * 0.5;
        let _ = rng.next_max(3);
        let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.5;
        assert_eq!(d.position, Vec2::new(px, py));
        assert_eq!(d.velocity.x, vx * 0.5 - b.vx * 0.1);
        assert_eq!(d.velocity.y, vyy * 0.5 - b.vy * 0.3);
        assert_eq!(d.scale, scale);
        assert_eq!(d.fade_in, 0.0);
        assert!(!d.no_gravity);
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 6));
    }

    /// `:22070-22083` — the Sandstorm visual: 3 type-124 puffs, scale arg
    /// `num4 = (jump/75+1)/2`, post `velocity *= 0.5*num4` / `fadeIn = 1.5*num4`.
    #[test]
    fn w4_f3_the_sandstorm_visual_scales_by_the_jump_counter() {
        let mut app = rig(0x5EED);
        let b = dj_burst(ExtraJump::Sandstorm);
        drain_double_jump_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 3);
        let num4 = (b.jump as f32 / 75.0 + 1.0) / 2.0;
        let mut rng = UnifiedRandom::new(0x5EED);
        for d in &slots {
            assert_eq!(d.dust_type, 124);
            assert_eq!(d.alpha, 150);
            let (v, _) = default_six(&mut rng, b.width as i32, 32, b.vx * 0.3, b.vy * 0.3, num4);
            assert_eq!(d.velocity, v * (0.5 * num4));
            assert_eq!(d.fade_in, 1.5 * num4);
        }
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 3 * 6));
    }

    /// W4-f3 seal (KEEP-E1) — `:22085-22087`: when the `miscCounter % 3 == 0`
    /// gate fires, the Sandstorm gore sibling's type ARGUMENT `Next(220,223)`
    /// draws on `UpdatePlayers` AFTER the three puffs' 18 default draws. The
    /// gore body itself IS spawned (`dj_sandstorm` → `GorePool::new_gore`,
    /// a08-pd02-1); the type roll + the two `NewGore` velocity draws still
    /// ride the stream. The dust records are unchanged; the stream advances
    /// three extra steps (`Next(220,223)` + `Next(10,31)` + `Next(-20,21)`).
    #[test]
    fn w4_f3_the_sandstorm_gore_gate_draws_the_argument() {
        let mut app = rig(0x5EED);
        let mut b = dj_burst(ExtraJump::Sandstorm);
        b.sandstorm_gore_gate = true;
        drain_double_jump_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 3, "the dust chain is unchanged");
        let num4 = (b.jump as f32 / 75.0 + 1.0) / 2.0;
        let mut rng = UnifiedRandom::new(0x5EED);
        for d in &slots {
            let (v, _) = default_six(&mut rng, b.width as i32, 32, b.vx * 0.3, b.vy * 0.3, num4);
            assert_eq!(d.velocity, v * (0.5 * num4));
            assert_eq!(d.fade_in, 1.5 * num4);
        }
        // The gore type argument `Next(220,223)` rides after the 18 default
        // draws, followed by `Gore.NewGore`'s two velocity kicks
        // (`Gore.cs:1401-1402`) — the body is spawned in `dj_sandstorm`
        // (a08-pd02-1); this witness pins the three draws.
        let _ = rng.next_range(220, 223);
        let _ = rng.next_range(10, 31);
        let _ = rng.next_range(-20, 21);
        assert_eq!(stream_of(&mut app), rng);
    }

    /// a08-pd01-2 — `Gore.cs:1391-1402`: `NewGore` draws its two velocity kicks
    /// only AFTER it found a free slot. A paused world (`:1366-1369`), a
    /// generating one (`:1370-1373`) or the full 600-slot pool (`:1391-1394`)
    /// returns 600 BEFORE the kicks, so a refused spawn spends just the type
    /// roll (`gore_type_draws`).
    #[test]
    fn a08_pd01_the_gore_kicks_gate_on_the_pool() {
        // Accepted: the type roll + the two kicks.
        let mut app = rig(0x5EED);
        gore_type_draws(&mut app, 61, 64);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 3));
        // Paused: `return 600` at `:1366-1369` — no kicks.
        let mut app = rig(0x5EED);
        app.gore.game_paused = true;
        gore_type_draws(&mut app, 61, 64);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 1));
        // Full pool: `num == 600` at `:1391-1394` — no kicks either.
        let mut app = rig(0x5EED);
        for i in 0..tr_core::gore::GORE_SLOTS {
            app.gore.slot_mut(i).active = true;
        }
        gore_type_draws(&mut app, 61, 64);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 1));
        // One free slot: accepted again (the all() probe is not off by one).
        app.gore.slot_mut(tr_core::gore::GORE_SLOTS - 1).active = false;
        gore_type_draws(&mut app, 61, 64);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 4));
    }

    /// A05-0093 — `Gore.cs:1362-1365`: on a server/host (`Main.netMode == 2`,
    /// `GorePool::net_mode == 2`) `NewGore` returns 600 before the two
    /// velocity kicks; the deferred replay spends only the type roll.
    #[test]
    fn a05_0093_host_gore_replay_skips_the_velocity_kicks() {
        let mut app = rig(0x5EED);
        app.gore.net_mode = 2;
        gore_type_draws(&mut app, 61, 64);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 1));
        // A client (1) still gets the kicks.
        let mut app = rig(0x5EED);
        app.gore.net_mode = 1;
        gore_type_draws(&mut app, 61, 64);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 3));
    }

    /// a08-pd02-1 — the Sandstorm gore body now SPAWNS (`:22085-22090`):
    /// type `Next(220,223)`, integer-half corner, velocity `*0.3*num4`,
    /// alpha 100. The type-220-222 rows take no extra `NewGore` draws, so the
    /// stream is still the type roll + the two velocity kicks.
    #[test]
    fn a08_pd02_the_sandstorm_gore_gate_spawns_the_body() {
        let mut app = rig(0x5EED);
        let mut b = dj_burst(ExtraJump::Sandstorm);
        b.sandstorm_gore_gate = true;
        drain_double_jump_dust(&mut app, b);
        let num4 = (b.jump as f32 / 75.0 + 1.0) / 2.0;
        let gore = app
            .gore
            .slots()
            .iter()
            .find(|g| g.active && (220..=222).contains(&g.gore_type))
            .expect("the Sandstorm gore body spawned");
        assert_eq!(
            gore.position,
            Vec2::new(b.x + int_half(b.width) - 18.0, b.y + int_half(b.height)),
            "the integer-half corner (:22087)"
        );
        assert_eq!(gore.alpha, 100, "the :22089 alpha write");
        assert_eq!(
            gore.velocity,
            Vec2::new(b.vx, b.vy) * 0.3 * num4,
            "the :22088 velocity overwrite"
        );
    }

    /// `:22092-22103` — the Fart visual: the Cloud shape plus `velocity *= 0.5`.
    #[test]
    fn w4_f3_the_fart_visual_halves_again() {
        let mut app = rig(0x5EED);
        let b = dj_burst(ExtraJump::Fart);
        drain_double_jump_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        let mut rng = UnifiedRandom::new(0x5EED);
        let d = slots[0];
        assert_eq!(d.dust_type, 188);
        assert_eq!(d.alpha, 100);
        let px = b.x - 4.0 + rng.next_max((b.width as i32 + 8).max(5) - 4) as f32 + 4.0;
        let py = b.y + b.height + rng.next_max(5 - 4) as f32 + 4.0;
        let vx = rng.next_range(-20, 21) as f32 * 0.1 - b.vx * 0.5;
        let vyy = rng.next_range(-20, 21) as f32 * 0.1 + b.vy * 0.5;
        let _ = rng.next_max(3);
        let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.5;
        let post = Vec2::new(vx * 0.5 - b.vx * 0.1, vyy * 0.5 - b.vy * 0.3) * 0.5;
        assert_eq!(d.position, Vec2::new(px, py));
        assert_eq!(d.velocity, post);
        assert_eq!(d.scale, scale);
        assert_eq!(d.fade_in, 0.0);
        assert!(!d.no_gravity);
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 6));
    }

    /// `:22104-22112` — the Unicorn visual: one rolled type (`Next(3)` before
    /// the internals), zero velocity, `scale = 0.5 + NextFloat*0.8`,
    /// `fadeIn = 1 + NextFloat*2`. 9 draws.
    #[test]
    fn w4_f3_the_unicorn_visual_rolls_one_type() {
        let mut app = rig(0x5EED);
        let b = dj_burst(ExtraJump::Unicorn);
        drain_double_jump_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        let mut rng = UnifiedRandom::new(0x5EED);
        let ty = [176, 177, 179][rng.next_max(3) as usize];
        let d = slots[0];
        assert_eq!(d.dust_type, ty);
        let _ = default_six(&mut rng, b.width as i32, b.height as i32, 0.0, 0.0, 1.0);
        assert_eq!(d.velocity, Vec2::ZERO);
        assert!(d.no_gravity);
        assert_eq!(d.scale, 0.5 + rng.next_float() * 0.8);
        assert_eq!(d.fade_in, 1.0 + rng.next_float() * 2.0);
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 9));
    }

    /// `:22113-22142` — the Sail visual: 2 puffs while `jump > 0`, 10 draws each
    /// (6 default + 1 scale + 3 dead vector); `velocity -= base.velocity/5`.
    #[test]
    fn w4_f3_the_sail_visual_keeps_the_dead_draws() {
        let mut app = rig(0x5EED);
        let b = dj_burst(ExtraJump::Sail);
        drain_double_jump_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 2, "jump > 0 → two puffs");
        let mut rng = UnifiedRandom::new(0x5EED);
        for d in &slots {
            assert_eq!(d.dust_type, 253);
            assert!(d.no_gravity);
            let (v, mut scale) = default_six(&mut rng, b.width as i32, 12, b.vx * 0.3, b.vy * 0.3, 1.5);
            scale += rng.next_range(-5, 3) as f32 * 0.1;
            assert_eq!(d.scale, scale);
            assert_eq!(d.velocity, v - Vec2::new(b.vx, b.vy) / 5.0);
            let _ = rng.next_range(-100, 101);
            let _ = rng.next_range(-100, 101);
            let _ = rng.next_max(81);
        }
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 2 * 10));
    }

    /// `:22143-22185` — the Blizzard visual: 2+3+3 type-76 puffs, noLight, the
    /// three velocity loops. 8×6 = 48 draws.
    #[test]
    fn w4_f3_the_blizzard_visual_runs_three_loops() {
        let mut app = rig(0x5EED);
        let b = dj_burst(ExtraJump::Blizzard);
        drain_double_jump_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 8);
        let v = Vec2::new(b.vx, b.vy);
        let mut rng = UnifiedRandom::new(0x5EED);
        for (i, d) in slots.iter().enumerate() {
            assert_eq!(d.dust_type, 76);
            assert!(d.no_gravity);
            assert!(d.no_light);
            let (vel, _) = default_six(&mut rng, b.width as i32, 12, b.vx * 0.3, b.vy * 0.3, 1.0);
            let expect = if i < 2 {
                let mut x = vel * 0.1;
                x += if i == 0 { v * 0.03 } else { -v * 0.03 };
                x -= v * 0.1;
                x
            } else if i < 5 {
                assert_eq!(d.fade_in, 1.5);
                vel * 0.6 + v * 0.8
            } else {
                assert_eq!(d.fade_in, 1.5);
                vel * 0.6 - v * 0.8
            };
            assert_eq!(d.velocity, expect);
        }
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 8 * 6));
    }

    /// `:25406-25413` — the petrify burst: 20 type-1 puffs, each + a `Next(2)`
    /// noGravity roll. 20×7 = 140 draws.
    #[test]
    fn w4_f3_the_stoned_burst_rolls_no_gravity_per_puff() {
        let mut app = rig(0x5EED);
        let b = StonedDust { x: 300.0, y: 600.0, width: 20.0, height: 42.0 };
        drain_stoned_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 20);
        let mut rng = UnifiedRandom::new(0x5EED);
        for d in &slots {
            assert_eq!(d.dust_type, 1);
            let _ = default_six(&mut rng, b.width as i32, b.height as i32, 0.0, 0.0, 1.0);
            let roll = rng.next_max(2);
            assert_eq!(d.no_gravity, roll == 0);
        }
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 20 * 7));
    }

    /// `:23454-23487` — the drowning bubble: one type-34 puff, box `(width-8)×8`,
    /// scale 1.2. The `CheckDrowning` tick queues this `StickyDust`
    /// (`Player.cs:25683-25690`) and the live sticky drain replays it. The
    /// type-34 wet-probe kill rides the pool (the rig's world is dry, so the
    /// slot deactivates but the 6 default draws still ride).
    #[test]
    fn w4_f3_the_drowning_bubble_spends_six_draws() {
        let mut app = rig(0x5EED);
        drain_sticky_dust(
            &mut app,
            crate::player::StickyDust {
                pos: Vec2::new(312.0, 604.0),
                kind: 34,
                w: 20 - 8,
                h: 8,
                post_arms: false,
                scale: 1.2,
                draws: None,
                post_roll: 0,
            },
        );
        let mut rng = UnifiedRandom::new(0x5EED);
        let _ = default_six(&mut rng, 20 - 8, 8, 0.0, 0.0, 1.2);
        // The dry world's type-34 wet probe deactivates the slot (`Dust.cs:255-258`).
        assert!(live(&app).is_empty(), "the dry probe kills the type-34 bubble");
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 6));
    }

    // ---- W4-f3: MakeFloorDust witnesses -------------------------------------

    fn floor_burst(kind: i32, falling: bool, vx: f32) -> FloorDust {
        FloorDust {
            kind,
            frame_x: 0,
            frame_y: 0,
            paint: 0,
            falling,
            x: 300.0,
            y: 600.0,
            width: 20.0,
            height: 42.0,
            vx,
            vy: 0.0,
        }
    }

    /// `:24012` + `:24159-24213` — a plain snow floor (147 → type 76), walking:
    /// one puff, the `Next(100)` walking gate + the `Next(3)` scale arm.
    #[test]
    fn w4_f3_the_snow_floor_puffs_one_type_76() {
        let mut app = rig(0x5EED);
        let b = floor_burst(147, false, 3.0);
        drain_floor_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        let mut rng = UnifiedRandom::new(0x5EED);
        // The walking gate: Next(100) > |vx|/3*100 = 100 → never refuses at vx 3.
        let _ = rng.next_max(100);
        let d = slots[0];
        assert_eq!(d.dust_type, 76);
        assert!(d.no_light);
        assert!(d.no_gravity);
        let (v, mut scale) = default_six(&mut rng, b.width as i32, 6, 0.0, 0.0, 1.0);
        scale += rng.next_max(3) as f32 * 0.1;
        assert_eq!(d.scale, scale);
        assert_eq!(d.velocity, v * 0.2);
        assert_eq!(stream_of(&mut app), rng);
    }

    /// `:24021-24024` + `:24097` — a sand floor (53 → type 32): the `Next(2)`
    /// gate can refuse the puff; the walking gate still draws.
    #[test]
    fn w4_f3_the_sand_floor_gates_on_next_two() {
        let mut app = rig(0x5EED);
        let b = floor_burst(53, false, 3.0);
        drain_floor_dust(&mut app, b);
        let mut rng = UnifiedRandom::new(0x5EED);
        let gate = rng.next_max(2);
        let _ = rng.next_max(100); // the walking gate draws regardless
        if gate == 0 {
            assert!(live(&app).is_empty(), "Next(2)==0 refuses the sand puff");
        } else {
            let slots = live(&app);
            assert_eq!(slots.len(), 1);
            assert_eq!(slots[0].dust_type, 32);
            let _ = default_six(&mut rng, b.width as i32, 6, 0.0, 0.0, 1.0);
        }
        assert_eq!(stream_of(&mut app), rng);
    }

    /// `:24001-24003` + `:24195-24207` — a falling landing on snow: 20 puffs,
    /// the falling velocity post-arms (no walking gate).
    #[test]
    fn w4_f3_the_falling_landing_bursts_twenty() {
        let mut app = rig(0x5EED);
        let b = floor_burst(147, true, 3.0);
        drain_floor_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 20);
        let mut rng = UnifiedRandom::new(0x5EED);
        let num5 = b.vx.clamp(-6.0, 6.0);
        for d in &slots {
            assert_eq!(d.dust_type, 76);
            // Recover the spawn X exactly: the first two NewDust draws are the
            // box jitter (`Dust.cs:177-178`), then default_six replays the rest.
            let mut probe = rng.clone();
            let spawn_x = b.x + probe.next_max((b.width as i32).max(5) - 4) as f32 + 4.0;
            let (v, mut scale) = default_six(&mut rng, b.width as i32, 6, 0.0, 0.0, 1.0);
            scale += rng.next_max(3) as f32 * 0.1; // the 76 arm
            // The falling post-arms (`:24195-24207`).
            let mut vel = v;
            vel.x *= 1.2;
            vel.y *= 0.8;
            vel.y -= 1.0;
            vel *= 0.8;
            scale += rng.next_max(3) as f32 * 0.1;
            // `:24202` reads `dust.position.X` BEFORE the trailing
            // `position.X -= num5` (`:24213`), i.e. the spawn X.
            vel.x = (spawn_x - (b.x + int_half(b.width))) * 0.2;
            if vel.y > 0.0 {
                vel.y *= -1.0;
            }
            vel.x += num5 * 0.3;
            assert_eq!(d.scale, scale);
            assert_eq!(d.velocity, vel);
        }
        assert_eq!(stream_of(&mut app), rng);
    }

    /// `:24013-24020` — a painted shimmer-adjacent tile (666, paint != 0) breaks
    /// the loop before any draw.
    #[test]
    fn w4_f3_the_painted_666_breaks_without_draws() {
        let mut app = rig(0x5EED);
        let mut b = floor_burst(666, true, 3.0);
        b.paint = 5;
        drain_floor_dust(&mut app, b);
        assert!(live(&app).is_empty());
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 0));
    }

    /// a08-pd02-2 — the 659/667 shimmer arm runs BEFORE the allow-list: a
    /// falling landing spends the two position `NextFloat`s + the two
    /// `NextVector2Circular` floats + `Spawn_ShimmerBlock`'s hue/rotation/scale
    /// `NextFloat`s (`ParticleOrchestrator.cs:2370,2374,2375`, 7 draws; the
    /// `Next(100)` walking gate is skipped) and never reaches the MakeFloorDust
    /// dust table.
    #[test]
    fn a08_pd02_the_shimmer_floor_requests_the_particle_first() {
        let mut app = rig(0x5EED);
        drain_floor_dust(&mut app, floor_burst(659, true, 3.0));
        assert!(live(&app).is_empty(), "659 never reaches the dust table");
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 7));
        let mut app = rig(0x5EED);
        drain_floor_dust(&mut app, floor_burst(667, true, 3.0));
        assert!(live(&app).is_empty(), "667 never reaches the dust table");
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 7));
    }

    /// a08-pd02-2 — the walked 667 draws its `Next(100)` gate first; on a pass
    /// the four `NextFloat`s + `Spawn_ShimmerBlock`'s three `NextFloat`s follow
    /// (8 draws), on a refusal nothing else does.
    #[test]
    fn a08_pd02_the_shimmer_floor_walking_gate_draws_next_100() {
        let mut app = rig(0x5EED);
        let b = floor_burst(667, false, 3.0);
        drain_floor_dust(&mut app, b);
        assert!(live(&app).is_empty());
        let mut rng = UnifiedRandom::new(0x5EED);
        let pass = (rng.next_max(100) as f32) <= (b.vx.abs() / 3.0) * 50.0;
        if pass {
            let _ = rng.next_float(); // position X
            let _ = rng.next_float(); // position Y
            let _ = rng.next_float(); // NextVector2Unit
            let _ = rng.next_float(); // the magnitude
            let _ = rng.next_float(); // Spawn_ShimmerBlock hue (`:2370`)
            let _ = rng.next_float(); // rotation (`:2374`)
            let _ = rng.next_float(); // scale (`:2375`)
        }
        assert_eq!(stream_of(&mut app), rng);
    }

    /// c1434 — `Player.cs:23984-23988`: `Vector2 movementVector =
    /// Main.rand.NextVector2Circular(0.8f, 0.8f); if (movementVector.Y > 0f)
    /// movementVector.Y *= -1f;` — two `NextFloat` draws, Y always `<= 0`.
    /// The unit direction is `(float)Math.Cos/Sin` (`Utils.cs:1733-1736`): double
    /// trig cast to f32.
    #[test]
    fn c1434_the_shimmer_block_movement_flips_y_into_the_upper_half() {
        let mut saw_up = false;
        for seed in 0..64 {
            let mut app = rig(seed);
            let movement = shimmer_block_movement(&mut app);
            let mut rng = UnifiedRandom::new(seed);
            let angle = rng.next_float() * std::f32::consts::TAU;
            let c = (angle as f64).cos() as f32;
            let s = (angle as f64).sin() as f32;
            let mut expect = Vec2::new(c, s) * 0.8 * rng.next_float();
            if expect.y > 0.0 {
                saw_up = true;
                expect.y *= -1.0;
            }
            assert!(movement.y <= 0.0, "seed {seed}: movement.y = {}", movement.y);
            assert_eq!(movement, expect);
            assert_eq!(stream_of(&mut app), rng);
        }
        assert!(saw_up, "at least one seed must exercise the Y flip");
    }

    // ---- W4-f3: wing-glide witnesses ----------------------------------------

    fn glide_burst(wings: i32) -> WingGlideDust {
        WingGlideDust {
            wings,
            x: 300.0,
            y: 600.0,
            width: 20.0,
            height: 42.0,
            vx: 3.0,
            vy: 2.0,
            facing: 1,
            always_animated: false,
            no_light_emittance: false,
        }
    }

    /// `:27226-27239` — wings 10: the `Next(3)` gate, then one type-76 puff with
    /// the fadeIn/noGravity/noLight/×0.3 post-arms.
    #[test]
    fn w4_f3_the_wings_10_glide_gates_on_next_three() {
        let mut app = rig(0x5EED);
        let b = glide_burst(10);
        drain_wing_glide(&mut app, b);
        let mut rng = UnifiedRandom::new(0x5EED);
        let gate = rng.next_max(3);
        if gate == 0 {
            let slots = live(&app);
            assert_eq!(slots.len(), 1);
            let d = slots[0];
            assert_eq!(d.dust_type, 76);
            assert!(d.no_gravity);
            assert!(d.no_light);
            assert_eq!(d.fade_in, 1.1);
            let (v, _) = default_six(&mut rng, 30, 30, 0.0, 0.0, 0.6);
            assert_eq!(d.velocity, v * 0.3);
        } else {
            assert!(live(&app).is_empty());
        }
        assert_eq!(stream_of(&mut app), rng);
    }

    /// `:27335-27377` — wings 4: the `Next(2)` position pick draws always, one
    /// type-6 puff with `velocity.X *= 0.3`, `velocity.Y += 10`, noGravity. The
    /// X rides `(float)(width / 2)` — an INTEGER half (`:27346`/`:27349`); the
    /// 21 px case pins 284/290, not the float 284.5/290.5.
    #[test]
    fn w4_f3_the_wings_4_rocket_puff_always_draws() {
        for width in [20.0f32, 21.0] {
            let mut app = rig(0x5EED);
            let mut b = glide_burst(4);
            b.width = width;
            drain_wing_glide(&mut app, b);
            let slots = live(&app);
            assert_eq!(slots.len(), 1);
            let mut rng = UnifiedRandom::new(0x5EED);
            let pick = rng.next_max(2);
            let d = slots[0];
            assert_eq!(d.dust_type, 6);
            assert!(d.no_gravity);
            // The position pick: facing 1, pick==1 → x = hw - 20, y + 6.
            let px = if pick == 1 {
                b.x + int_half(b.width) - 20.0
            } else {
                b.x + int_half(b.width) - 26.0
            };
            let py = if pick == 1 {
                b.y + b.height - 18.0 + 6.0
            } else {
                b.y + b.height - 18.0
            };
            let ex = px + rng.next_max(8 - 4) as f32 + 4.0;
            let ey = py + rng.next_max(8 - 4) as f32 + 4.0;
            assert_eq!(d.position, Vec2::new(ex, ey));
            let vx = rng.next_range(-20, 21) as f32 * 0.1;
            let _vy = rng.next_range(-20, 21) as f32 * 0.1;
            let _ = rng.next_max(3);
            let scale_roll = rng.next_range(-20, 21) as f32;
            // The type-6 tweak (`Dust.cs:221-226`): velocity.y = Next(-10,6)*0.1,
            // velocity.x *= 0.3, scale *= 0.7 — then the glide post-arms.
            let tweak_vy = rng.next_range(-10, 6) as f32 * 0.1;
            assert_eq!(d.velocity, Vec2::new(vx * 0.3 * 0.3, tweak_vy + 10.0));
            // `(1 + roll*0.01) * Scale(1.5) * 0.7` (`Dust.cs:177-198`, `:221-226`).
            assert_eq!(d.scale, (1.0 + scale_roll * 0.01) * 1.5 * 0.7);
            assert_eq!(d.fade_in, 0.0);
            assert_eq!(d.alpha, 100);
            assert_eq!(stream_of(&mut app), rng);
        }
    }

    /// `:27426-27459` — wings 26: one type-217 puff + the `Next(2)` second puff,
    /// `velocity /= 4` then `- base.velocity`.
    #[test]
    fn w4_f3_the_wings_26_glide_trails_217() {
        let mut app = rig(0x5EED);
        let b = glide_burst(26);
        drain_wing_glide(&mut app, b);
        let slots = live(&app);
        let mut rng = UnifiedRandom::new(0x5EED);
        let v = Vec2::new(b.vx, b.vy);
        // The first puff (always).
        assert!(!slots.is_empty());
        let d = slots[0];
        assert_eq!(d.dust_type, 217);
        assert!(d.no_gravity);
        assert!(d.no_light);
        let (vel, _) = default_six(&mut rng, 18, b.height as i32, 0.0, 0.0, 1.4);
        assert_eq!(d.velocity, vel / 4.0 - v);
        // The second puff gates on Next(2).
        let second = rng.next_max(2);
        if second == 0 {
            assert_eq!(slots.len(), 2);
            let d2 = slots[1];
            let (vel2, _) = default_six(&mut rng, 12, (b.height / 2.0) as i32, 0.0, 0.0, 1.4);
            assert_eq!(d2.velocity, vel2 / 4.0 - v);
        } else {
            assert_eq!(slots.len(), 1);
        }
        assert_eq!(stream_of(&mut app), rng);
    }

    /// F8-3 — `:27240`: the wings-34 arm is gated by
    /// `ShouldDrawWingsThatAreAlwaysAnimated()` (the snapshot's
    /// `always_animated`), not the bare `vy != 0`; a refused gate spends NO
    /// `Next(3)` draw, exactly as the C# short-circuits.
    #[test]
    fn w4_f8_the_wings_34_gate_requires_always_animated() {
        let mut app = rig(0x5EED);
        let mut b = glide_burst(34);
        b.always_animated = false;
        drain_wing_glide(&mut app, b);
        assert!(live(&app).is_empty(), "grounded/grappling/wet refuses");
        assert_eq!(stream_of(&mut app), UnifiedRandom::new(0x5EED));
        // A true predicate reaches the roll; a 0 spawns the type-261 puff.
        let mut seed = 1;
        while UnifiedRandom::new(seed).next_max(3) != 0 {
            seed += 1;
        }
        let mut app = rig(seed);
        let mut b = glide_burst(34);
        b.always_animated = true;
        drain_wing_glide(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].dust_type, 261);
        assert_eq!(slots[0].fade_in, 1.1);
        assert!(slots[0].no_gravity && slots[0].no_light);
        let mut rng = UnifiedRandom::new(seed);
        let _ = rng.next_max(3);
        let (vel, sc) = default_six(&mut rng, 30, 30, 0.0, 0.0, 0.6);
        assert_eq!(slots[0].velocity, vel * 0.3);
        assert_eq!(slots[0].scale, sc);
        assert_eq!(stream_of(&mut app), rng);
    }

    /// c1435 — `Player.cs:27222` `bool noLightEmittance = wingsLogic != wings;`
    /// is written to the dust by the glide arms 34 (`:27251`), 51 (`:27266`),
    /// 9 (`:27288`), 29 (`:27301`), 6 (`:27318`), 5 (`:27332`) and 4 (`:27365`);
    /// the 10 (`:27233-27238`), 26 and 37 arms leave the `Dust.NewDust` default
    /// `false` (`Dust.cs:185`).
    #[test]
    fn c1435_the_glide_arms_propagate_no_light_emittance() {
        for (wings, gate_n) in [(34, 3), (51, 5), (9, 3), (29, 3), (6, 10), (5, 6)] {
            let seed = (1..500)
                .find(|&s| UnifiedRandom::new(s).next_max(gate_n) == 0)
                .expect("a seed with the glide gate open");
            let mut app = rig(seed);
            let mut b = glide_burst(wings);
            b.always_animated = true;
            b.no_light_emittance = true;
            drain_wing_glide(&mut app, b);
            let slots = live(&app);
            assert_eq!(slots.len(), 1, "wings {wings} spawns one puff");
            assert!(
                slots[0].no_light_emittance,
                "wings {wings} writes noLightEmittance"
            );
        }
        // Wings 4 has no gate: the Next(2) position pick always spawns.
        let mut app = rig(0x5EED);
        let mut b = glide_burst(4);
        b.no_light_emittance = true;
        drain_wing_glide(&mut app, b);
        assert!(
            live(&app)[0].no_light_emittance,
            "wings 4 writes noLightEmittance"
        );
        // The arms that do not write it keep the NewDust default even when
        // wingsLogic != wings.
        let seed = (1..500)
            .find(|&s| UnifiedRandom::new(s).next_max(3) == 0)
            .expect("a seed with the wings-10 gate open");
        let mut app = rig(seed);
        let mut b = glide_burst(10);
        b.no_light_emittance = true;
        drain_wing_glide(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        assert!(
            !slots[0].no_light_emittance,
            "wings 10 has no noLightEmittance write"
        );
    }

    /// F8-4 — `:27330`: the wings-5 puff spawns at `base.position.Y` (the TOP
    /// of the hitbox), not the shared helper's `height/2` centre line.
    #[test]
    fn w4_f8_the_wings_5_puff_spawns_at_the_hitbox_top() {
        let mut seed = 1;
        while UnifiedRandom::new(seed).next_max(6) != 0 {
            seed += 1;
        }
        let mut app = rig(seed);
        let b = glide_burst(5);
        drain_wing_glide(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].dust_type, 58);
        let mut rng = UnifiedRandom::new(seed);
        let _ = rng.next_max(6);
        // x = (int)(width/2) - 30 (facing 1), y = position.Y; then the
        // NewDust default block adds Next(w-4)+4 / Next(h-4)+4.
        let ex = b.x + int_half(b.width) - 30.0
            + rng.next_max(18 - 4) as f32
            + 4.0;
        let ey = b.y + rng.next_max(42 - 4) as f32 + 4.0;
        assert_eq!(slots[0].position, Vec2::new(ex, ey));
        // The old centre-line helper would have started at y + height/2; the
        // exact top-line mirror above is the discriminator. The spawn's
        // remaining default-block draws follow (velocity X/Y, frame row, scale).
        let vx = rng.next_range(-20, 21) as f32 * 0.1;
        let vy = rng.next_range(-20, 21) as f32 * 0.1;
        let _ = rng.next_max(3);
        let sc = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.2;
        assert_eq!(slots[0].velocity, Vec2::new(vx, vy) * 0.3);
        assert_eq!(slots[0].scale, sc);
        assert_eq!(stream_of(&mut app), rng);
    }

    // ---- W4-f3: liquid splash witnesses -------------------------------------

    fn splash_burst(arm: SplashArm) -> SplashDust {
        SplashDust {
            arm,
            x: 300.0,
            y: 600.0,
            width: 20.0,
            height: 42.0,
            water_style: 0,
        }
    }

    /// `:27977-27999` — the shimmer entry: 50 type-308 puffs, the `Next(6)`
    /// colour pick per puff, scale 0.8. The type-308 tweak (`velocity *= 0.5`,
    /// `Y += 1`) rides the pool before the post-arms.
    #[test]
    fn w4_f3_the_shimmer_entry_rolls_six_colours() {
        let mut app = rig(0x5EED);
        let b = splash_burst(SplashArm::ShimmerEntry);
        drain_splash_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 50);
        let mut rng = UnifiedRandom::new(0x5EED);
        for d in &slots {
            assert_eq!(d.dust_type, 308);
            assert!(d.no_gravity);
            assert_eq!(d.scale, 0.8);
            let (v, _) = default_six(&mut rng, b.width as i32 + 12, 24, 0.0, 0.0, 1.0);
            // The type-308 tweak, then the post-arms.
            let mut vel = v * 0.5;
            vel.y += 1.0;
            vel.y -= 4.0;
            vel.x *= 2.5;
            assert_eq!(d.velocity, vel);
            let pick = rng.next_max(6);
            let expect = match pick {
                0 => Color::new(255, 255, 210, 255),
                1 => Color::new(190, 245, 255, 255),
                2 => Color::new(255, 150, 255, 255),
                _ => Color::new(190, 175, 255, 255),
            };
            assert_eq!(d.color, expect);
        }
        assert_eq!(stream_of(&mut app), rng);
    }

    /// `:28004-28012` — the honey entry: 20 type-152 puffs, alpha 100, scale 1.3.
    /// The type-152 tweak (`velocity *= 0.1`, `Y = -0.5`) rides the pool.
    #[test]
    fn w4_f3_the_honey_entry_puffs_152() {
        let mut app = rig(0x5EED);
        let b = splash_burst(SplashArm::HoneyEntry);
        drain_splash_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 20);
        let mut rng = UnifiedRandom::new(0x5EED);
        for d in &slots {
            assert_eq!(d.dust_type, 152);
            assert_eq!(d.alpha, 100);
            assert!(d.no_gravity);
            assert_eq!(d.scale, 1.3);
            let (v, _) = default_six(&mut rng, b.width as i32 + 12, 24, 0.0, 0.0, 1.0);
            let mut vel = v * 0.1;
            vel.y = -0.5;
            vel.y -= 1.0;
            vel.x *= 2.5;
            assert_eq!(d.velocity, vel);
        }
        assert_eq!(stream_of(&mut app), rng);
    }

    /// `:28017-28025` — the water entry: 50 `dustWater()` puffs (style 0 → 33),
    /// alpha 100, scale 0.8. The type-33 tweak (`alpha = 170`, `velocity *= 0.5`,
    /// `Y += 1`) rides the pool before the post-arms re-set alpha 100.
    #[test]
    fn w4_f3_the_water_entry_uses_dust_water() {
        let mut app = rig(0x5EED);
        let b = splash_burst(SplashArm::WaterEntry);
        drain_splash_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 50);
        let mut rng = UnifiedRandom::new(0x5EED);
        for d in &slots {
            assert_eq!(d.dust_type, 33, "water style 0 → dustWater 33");
            assert_eq!(d.alpha, 100);
            assert!(d.no_gravity);
            assert_eq!(d.scale, 0.8);
            let (v, _) = default_six(&mut rng, b.width as i32 + 12, 24, 0.0, 0.0, 1.0);
            let mut vel = v * 0.5;
            vel.y += 1.0;
            vel.y -= 3.0;
            vel.x *= 2.5;
            assert_eq!(d.velocity, vel);
        }
        assert_eq!(stream_of(&mut app), rng);
    }

    /// `:28031-28039` — the lava entry: 20 type-35 puffs, alpha 100, scale 1.3.
    #[test]
    fn w4_f3_the_lava_entry_puffs_35() {
        let mut app = rig(0x5EED);
        let b = splash_burst(SplashArm::LavaEntry);
        drain_splash_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 20);
        let mut rng = UnifiedRandom::new(0x5EED);
        for d in &slots {
            assert_eq!(d.dust_type, 35);
            assert_eq!(d.alpha, 100);
            assert_eq!(d.scale, 1.3);
            let (v, _) = default_six(&mut rng, b.width as i32 + 12, 24, 0.0, 0.0, 1.0);
            let mut vel = v * 0.1;
            vel.y = -0.5;
            vel.y -= 1.5;
            vel.x *= 2.5;
            assert_eq!(d.velocity, vel);
        }
        assert_eq!(stream_of(&mut app), rng);
    }

    // ---- W4-f3: wall-climb/wallslide dust witnesses -------------------------

    fn wall_burst(slide_dir: i32, rat_mount: bool) -> WallDust {
        WallDust {
            x: 300.0,
            y: 600.0,
            width: 20.0,
            height: 42.0,
            slide_dir,
            rat_mount,
        }
    }

    /// `:21819`/`:21894`/`:21991` — the wall puff: one type-31, box 8×8 at the
    /// wall-side corner, `velocity *= 0.1`, `scale *= 1.2`, `noGravity`. The
    /// right wall (slideDir 1) keeps the X; 6 draws, no post-roll. The corner is
    /// `x + (float)(width / 2) + (float)((width / 2 - 4) * slideDir)`,
    /// `y + (float)(height / 2) + (float)(height / 2 - 4)` (`:21819`, INTEGER
    /// halves), then the pool's `Next(w-4) + 4`.
    #[test]
    fn w4_f3_the_wall_puff_mirrors_the_type_31_chain() {
        let mut app = rig(0x5EED);
        let b = wall_burst(1, false);
        drain_wall_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        let d = slots[0];
        assert_eq!(d.dust_type, 31);
        assert!(d.no_gravity);
        let mut rng = UnifiedRandom::new(0x5EED);
        let hw = b.width as i32 / 2;
        let hh = b.height as i32 / 2;
        let corner_x = b.x + hw as f32 + (hw - 4) as f32 * b.slide_dir as f32;
        let corner_y = b.y + hh as f32 + (hh - 4) as f32;
        let px = rng.next_max(8.max(5) - 4);
        let py = rng.next_max(8.max(5) - 4);
        let vx = rng.next_range(-20, 21) as f32 * 0.1;
        let vyy = rng.next_range(-20, 21) as f32 * 0.1;
        let _ = rng.next_max(3);
        let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.0;
        assert_eq!(d.position.x, corner_x + px as f32 + 4.0, "the exact corner X");
        assert_eq!(d.position.y, corner_y + py as f32 + 4.0);
        assert_eq!(d.velocity, Vec2::new(vx, vyy) * 0.1);
        assert_eq!(d.scale, scale * 1.2);
        assert_eq!(stream_of(&mut app), rng);
        assert_eq!(stream_of(&mut app), draws_after(0x5EED, 6));
    }

    /// `:21820-21823` — the left wall (slideDir -1) shifts the puff X by -10
    /// AFTER the NewDust; the Rat (`flag`) halves the scale (`:21834`).
    #[test]
    fn w4_f3_the_left_wall_shifts_x_and_the_rat_halves_scale() {
        let mut app = rig(0x5EED);
        let b = wall_burst(-1, true);
        drain_wall_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 1);
        let d = slots[0];
        let mut rng = UnifiedRandom::new(0x5EED);
        // The default position draws land in the 8×8 box at the corner; the
        // -10 shift is on top. Recompute the corner the drain used (INTEGER
        // halves — the g66 keep-one form; even hitbox here, same value).
        let hw = b.width as i32 / 2;
        let corner_x = b.x + hw as f32 + (hw - 4) as f32 * -1.0;
        let px = rng.next_max(8.max(5) - 4);
        let _ = rng.next_max(8.max(5) - 4);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_max(3);
        let scale = (1.0 + rng.next_range(-20, 21) as f32 * 0.01) * 1.0;
        // The pool's default position is `corner + Next(w-4) + 4` (`Dust.cs:177-178`).
        assert_eq!(d.position.x, corner_x + px as f32 + 4.0 - 10.0);
        assert_eq!(d.scale, scale * 1.2 * 0.5, "the Rat halves the scale");
        assert_eq!(stream_of(&mut app), rng);
    }

    /// W4-f3 retire keep-one — the ODD-hitbox corner: the C# halves are
    /// INTEGER divisions (`(float)(base.width / 2)`, `:21819`); a 21×43 box
    /// corners at hw=10/hh=21, NOT the float 10.5/21.5 (the g66 248f0ff4d
    /// verdict — f3's float halves drifted 0.5 px on odd hitboxes).
    #[test]
    fn w4_f3_the_odd_hitbox_corner_uses_integer_halves() {
        let mut app = rig(0x5EED);
        let b = WallDust {
            x: 300.0,
            y: 600.0,
            width: 21.0,
            height: 43.0,
            slide_dir: 1,
            rat_mount: false,
        };
        drain_wall_dust(&mut app, b);
        let d = live(&app)[0];
        let mut rng = UnifiedRandom::new(0x5EED);
        // hw = 21/2 = 10, hh = 43/2 = 21: corner = (300+10+6, 600+21+17).
        let px = rng.next_max(8.max(5) - 4);
        let py = rng.next_max(8.max(5) - 4);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_max(3);
        let _ = rng.next_range(-20, 21);
        assert_eq!(d.position.x, 316.0 + px as f32 + 4.0, "hw=10 not 10.5");
        assert_eq!(d.position.y, 638.0 + py as f32 + 4.0, "hh=21 not 21.5");
        assert_eq!(stream_of(&mut app), rng);
    }

    // ---- W4-f3: Vortex-stealth transition ring witnesses --------------------

    fn vortex_burst() -> VortexStealthDust {
        VortexStealthDust { cx: 310.0, cy: 621.0 }
    }

    /// `:26056-26075` — both gates pass: the type-229 outer ring (spin + 6
    /// default + Next(5,11) + NextFloat) then the type-240 inner ring (spin +
    /// 6 default + NextFloat). Draw order: gate, 2×NextDouble, 6, Next(5,11),
    /// NextFloat, gate, 2×NextDouble, 6, NextFloat.
    #[test]
    fn w4_f3_the_vortex_ring_replays_both_gates_in_order() {
        // Find a seed where both Next(2) gates pass (the first and the one
        // after the outer ring's draws).
        let seed = (0..200i32)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                if r.next_max(2) != 0 {
                    return false;
                }
                let _ = r.next_double();
                let _ = r.next_double();
                for _ in 0..6 {
                    r.next();
                }
                let _ = r.next_range(5, 11);
                let _ = r.next_float();
                r.next_max(2) == 0
            })
            .expect("a seed with both gates open");
        let mut app = rig(seed);
        let b = vortex_burst();
        drain_vortex_stealth(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 2);
        assert_eq!(slots[0].dust_type, 229);
        assert_eq!(slots[1].dust_type, 240);
        let center = Vec2::new(b.cx, b.cy);
        let tau = 6.2831854820251465f64;
        let half_pi = 1.5707963705062866f64;
        let mut rng = UnifiedRandom::new(seed);
        // Outer ring.
        assert_eq!(rng.next_max(2), 0);
        let a1 = rng.next_double() * tau - rng.next_double() * tau;
        let v1 = crate::bow_launch::rotated_by(Vec2::new(0.0, 1.0), a1);
        let _ = default_six(&mut rng, 0, 0, 0.0, 0.0, 1.0);
        let radius = rng.next_range(5, 11) as f32;
        let s1 = 0.5 + rng.next_float();
        assert!(slots[0].no_gravity);
        assert_eq!(slots[0].position, center - v1 * radius);
        assert_eq!(slots[0].velocity, crate::bow_launch::rotated_by(v1, half_pi) * 4.0);
        assert_eq!(slots[0].scale, s1);
        assert_eq!(slots[0].fade_in, 0.5);
        // Inner ring.
        assert_eq!(rng.next_max(2), 0);
        let a2 = rng.next_double() * tau - rng.next_double() * tau;
        let v2 = crate::bow_launch::rotated_by(Vec2::new(0.0, 1.0), a2);
        let _ = default_six(&mut rng, 0, 0, 0.0, 0.0, 1.0);
        let s2 = 0.5 + rng.next_float();
        assert!(slots[1].no_gravity);
        assert_eq!(slots[1].position, center - v2 * 12.0);
        assert_eq!(slots[1].velocity, crate::bow_launch::rotated_by(v2, -half_pi) * 2.0);
        assert_eq!(slots[1].scale, s2);
        assert_eq!(slots[1].fade_in, 0.5);
        assert_eq!(stream_of(&mut app), rng);
    }

    /// `:26056`/`:26066` — a refused gate spends NO draws beyond the gate
    /// itself. Both gates refuse → 2 draws, zero slots.
    #[test]
    fn w4_f3_the_vortex_gates_refuse_without_dust() {
        let seed = (0..200i32)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                r.next_max(2) != 0 && r.next_max(2) != 0
            })
            .expect("a seed with both gates closed");
        let mut app = rig(seed);
        drain_vortex_stealth(&mut app, vortex_burst());
        assert!(live(&app).is_empty());
        assert_eq!(stream_of(&mut app), draws_after(seed, 2));
    }

    /// A01-0056 — FNA `new Color(float, float, float)` rounds with
    /// `Math.Round(Clamp(v, 0, 1) * 255f)` (banker's), not truncation:
    /// `(0.9, 0.7, 1.0)` → (230, 178, 255), `(1.0, 0.7, 0.5)` →
    /// (255, 178, 128) (`Player.cs:21527-21530`, `:45512-45515`).
    #[test]
    fn a01_0056_chillet_color_base_rounds_like_fna() {
        assert_eq!(chillet_base_color(false), Color::new(230, 178, 255, 255));
        assert_eq!(chillet_base_color(true), Color::new(255, 178, 128, 255));
    }

    /// A01-0057 — the Stardust Guardian ring applies `ToRotationVector2`
    /// (`Utils.cs:1733-1736`): double cos/sin of the widened f32 angle.
    /// miscCounter 33 puts `i = 0` on an angle where f32 `cosf` is one ulp
    /// away from `(float)Math.Cos` (`Player.cs:57778`).
    #[test]
    fn a01_0057_stardust_ring_uses_double_trig() {
        let mut app = rig(0x5EED);
        let b = StardustGuardianDust { x: 310.0, y: 621.0, misc_counter: 33 };
        drain_stardust_guardian_dust(&mut app, b);
        let slots = live(&app);
        assert_eq!(slots.len(), 3);
        let point = Vec2::new(310.0, 621.0);
        let num = 33.0f32 / 150.0;
        let num2 = std::f32::consts::PI * 2.0 / 3.0;
        for (i, d) in slots.iter().enumerate() {
            let angle = num * (std::f32::consts::PI * 2.0) + num2 * i as f32;
            let unit = Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32);
            assert_eq!(d.dust_type, 135);
            assert_eq!(d.position, point + unit * 4.0);
        }
        // `(float)Math.Cos(33f / 150f * 2πf)` = 0x3e3fe0dd (f32 cosf: ...de).
        let angle0 = num * (std::f32::consts::PI * 2.0);
        let cos0 = f32::from_bits(0x3e3fe0dd);
        assert_eq!((angle0 as f64).cos() as f32, cos0);
        let sin0 = (angle0 as f64).sin() as f32;
        assert_eq!(slots[0].position, point + Vec2::new(cos0, sin0) * 4.0);
    }

    /// AUDIT-5 C0344 / `Dust.cs:121-155,177-197`: a `StickyDust` whose six
    /// default-block draws were snapshotted inline replays them ONLY in the
    /// default block. On a crowded pool the pressure-band roll must use the
    /// live `UpdatePlayers` stream at its own bound (never consume `pre[0]`
    /// and shift the rest under foreign bounds); off the band no live draw
    /// happens; a refused band roll writes no slot and still spends its one
    /// live draw.
    #[test]
    fn a5_c0344_sticky_pressure_band_rolls_live_and_keeps_pre_for_defaults() {
        let puff_at = |x: f32, y: f32| crate::player::StickyDust {
            pos: Vec2::new(x, y),
            kind: 153,
            w: 4,
            h: 16,
            post_arms: true,
            scale: 1.0,
            draws: None,
            post_roll: 0,
        };
        // The 8th stream draw (`Next(4)` after the 6 default + post-roll)
        // decides the >0.9 pressure band.
        let find_seed = |want_accept: bool| -> i32 {
            for seed in 0..1000 {
                let mut r = UnifiedRandom::new(seed);
                let _ = r.next_max(1);
                let _ = r.next_max(12);
                let _ = r.next_range(-20, 21);
                let _ = r.next_range(-20, 21);
                let _ = r.next_max(3);
                let _ = r.next_range(-20, 21);
                let _ = r.next_range(0, 6);
                if (r.next_max(4) == 0) == want_accept {
                    return seed;
                }
            }
            panic!("no seed with accept={want_accept}");
        };

        // Accepted band roll: slot 2 is the first free slot (> 0.9 * max 2).
        let seed = find_seed(true);
        let mut tick = UnifiedRandom::new(seed);
        let pre = [
            tick.next_max(1),
            tick.next_max(12),
            tick.next_range(-20, 21),
            tick.next_range(-20, 21),
            tick.next_max(3),
            tick.next_range(-20, 21),
        ];
        let post_roll = tick.next_range(0, 6);
        let mut after_pressure = tick.clone();
        assert_eq!(after_pressure.next_max(4), 0, "band roll accepts");
        let mut app = rig(seed);
        app.gfx_quality.max_dust_to_draw = 2;
        app.dust.slot_mut(0).active = true;
        app.dust.slot_mut(1).active = true;
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = tick.clone();
        let mut puff = puff_at(300.0, 600.0);
        puff.draws = Some(pre);
        puff.post_roll = post_roll;
        drain_sticky_dust(&mut app, puff);
        let slot = app.dust.slot(2).clone();
        assert!(slot.active && slot.dust_type == 153, "accepted band spawns at slot 2");
        assert_eq!(
            slot.position,
            Vec2::new(300.0 + pre[0] as f32 + 4.0, 600.0 + pre[1] as f32 + 4.0)
        );
        assert_eq!(
            slot.velocity,
            Vec2::new(pre[2] as f32 * 0.1, pre[3] as f32 * 0.1) * 0.1
        );
        // Type 153 >= 100 folds one row of the frame (`Dust.cs:187-193`).
        assert_eq!(slot.frame_y, 10 * pre[4] + 30);
        assert_eq!(
            slot.scale,
            1.0 + pre[5] as f32 * 0.01 + post_roll as f32 * 0.1
        );
        assert_eq!(
            stream_of(&mut app),
            after_pressure,
            "the band roll is the only live draw"
        );

        // Refused band roll: no slot is written, one live band draw.
        let seed_bad = find_seed(false);
        let mut tick_bad = UnifiedRandom::new(seed_bad);
        let pre_bad = [
            tick_bad.next_max(1),
            tick_bad.next_max(12),
            tick_bad.next_range(-20, 21),
            tick_bad.next_range(-20, 21),
            tick_bad.next_max(3),
            tick_bad.next_range(-20, 21),
        ];
        let post_bad = tick_bad.next_range(0, 6);
        let mut after_bad = tick_bad.clone();
        assert_ne!(after_bad.next_max(4), 0, "band roll refuses");
        let mut app = rig(seed_bad);
        app.gfx_quality.max_dust_to_draw = 2;
        app.dust.slot_mut(0).active = true;
        app.dust.slot_mut(1).active = true;
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = tick_bad.clone();
        let mut puff = puff_at(300.0, 600.0);
        puff.draws = Some(pre_bad);
        puff.post_roll = post_bad;
        drain_sticky_dust(&mut app, puff);
        assert!(!app.dust.slot(2).active, "refused band writes nothing");
        assert_eq!(stream_of(&mut app), after_bad, "one live band draw");

        // Off the band (slot 0 <= 0.5 * max): `pre` only, the live stream is
        // untouched (no pressure draw exists in Dust.cs:156-159).
        let seed2 = 0x5EED;
        let mut tick2 = UnifiedRandom::new(seed2);
        let pre2 = [
            tick2.next_max(12),
            tick2.next_max(12),
            tick2.next_range(-20, 21),
            tick2.next_range(-20, 21),
            tick2.next_max(3),
            tick2.next_range(-20, 21),
        ];
        let mut app = rig(seed2);
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = tick2.clone();
        drain_sticky_dust(
            &mut app,
            crate::player::StickyDust {
                pos: Vec2::new(300.0, 600.0),
                kind: 30,
                w: 16,
                h: 16,
                post_arms: false,
                scale: 1.0,
                draws: Some(pre2),
                post_roll: 0,
            },
        );
        let d = app.dust.slot(0).clone();
        assert!(d.active && d.dust_type == 30);
        assert_eq!(
            d.position,
            Vec2::new(300.0 + pre2[0] as f32 + 4.0, 600.0 + pre2[1] as f32 + 4.0)
        );
        assert_eq!(stream_of(&mut app), tick2, "no pressure draw off-band");
    }
}
